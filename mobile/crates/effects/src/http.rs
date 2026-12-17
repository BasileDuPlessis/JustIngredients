//! `Http`: the core's requests, sent with reqwest.
//!
//! The core decides everything about a request (token, renewal on 401, what an answer means);
//! this executor only sends it, with a timeout, and tries again on what is worth it:
//! - 429 and 503, for any method: the server did not do the work;
//! - a network error or a timeout, for `GET` and `HEAD` only: a token renewal or an account
//!   deletion may have reached the server, and must not be sent twice.
//!
//! Two more tries at most, after a random wait (0.5 to 1 s, then 1 to 2 s), or the server's
//! `Retry-After` if it is short; a longer one goes back to the core ("busy"). Redirects are
//! not followed, and the server must be `https://` unless the config says otherwise (dev).

use std::time::Duration;

use crux_http::{
    HttpError,
    protocol::{HttpHeader, HttpRequest, HttpResponse, HttpResult},
};
use reqwest::{
    Client, Method, Url,
    header::{HeaderMap, HeaderName, HeaderValue},
};

use crate::{random, runtime::Runtime};

#[derive(Clone, Debug)]
pub struct HttpConfig {
    /// `false` only in development builds (`dev-http`), for a server on the laptop.
    pub https_only: bool,
    /// For one try, connection included.
    pub timeout: Duration,
    pub retries: u32,
    /// The first wait; doubled at each try, plus up to as much at random.
    pub backoff: Duration,
    /// The longest `Retry-After` waited for.
    pub max_retry_after: Duration,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            https_only: true,
            timeout: Duration::from_secs(10),
            retries: 2,
            backoff: Duration::from_millis(500),
            max_retry_after: Duration::from_secs(5),
        }
    }
}

pub struct Http {
    /// `None` if the client could not be built: every request then fails as offline.
    client: Option<Client>,
    config: HttpConfig,
}

impl Http {
    #[must_use]
    pub fn new(config: HttpConfig) -> Self {
        let client = Client::builder()
            .https_only(config.https_only)
            .timeout(config.timeout)
            .connect_timeout(config.timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .inspect_err(|error| tracing::error!(%error, "the HTTP client could not be built"))
            .ok();
        Self { client, config }
    }

    /// Sends `request` on `runtime`; `done` gets the answer, or why there is none.
    pub fn send(
        &self,
        runtime: &Runtime,
        request: HttpRequest,
        done: impl FnOnce(HttpResult) + Send + 'static,
    ) {
        let client = self.client.clone();
        let config = self.config.clone();
        runtime.run(
            async move {
                match client {
                    Some(client) => execute(&client, &config, request).await,
                    None => HttpResult::Err(HttpError::Io("no HTTP client".into())),
                }
            },
            || HttpResult::Err(HttpError::Io("the request failed".into())),
            done,
        );
    }
}

async fn execute(client: &Client, config: &HttpConfig, request: HttpRequest) -> HttpResult {
    let prepared = match prepare(config, &request) {
        Ok(prepared) => prepared,
        Err(error) => {
            tracing::error!(%error, "a request could not be sent");
            return HttpResult::Err(error);
        }
    };
    let mut attempt = 0;
    loop {
        let outcome = once(client, &prepared, &request.body).await;
        let Some(wait) = wait_before_retry(&outcome, &prepared.method, attempt, config) else {
            return outcome;
        };
        tracing::info!(attempt, wait_ms = wait.as_millis(), "trying again");
        tokio::time::sleep(wait).await;
        attempt += 1;
    }
}

struct Prepared {
    method: Method,
    url: Url,
    headers: HeaderMap,
}

fn prepare(config: &HttpConfig, request: &HttpRequest) -> Result<Prepared, HttpError> {
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|_| HttpError::Url("bad method".into()))?;
    let url = Url::parse(&request.url).map_err(|error| HttpError::Url(error.to_string()))?;
    if config.https_only && url.scheme() != "https" {
        return Err(HttpError::Url("not https".into()));
    }
    let mut headers = HeaderMap::new();
    for header in &request.headers {
        let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(header.name.as_bytes()),
            HeaderValue::from_str(&header.value),
        ) else {
            // Never the value in the log: it may be the token
            return Err(HttpError::Io(format!("bad header {}", header.name)));
        };
        headers.append(name, value);
    }
    Ok(Prepared {
        method,
        url,
        headers,
    })
}

async fn once(client: &Client, prepared: &Prepared, body: &[u8]) -> HttpResult {
    let sent = client
        .request(prepared.method.clone(), prepared.url.clone())
        .headers(prepared.headers.clone())
        .body(body.to_vec())
        .send()
        .await;
    let response = match sent {
        Ok(response) => response,
        Err(error) => return HttpResult::Err(transport(error)),
    };
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            Some(HttpHeader {
                name: name.as_str().to_string(),
                value: value.to_str().ok()?.to_string(),
            })
        })
        .collect();
    match response.bytes().await {
        Ok(body) => HttpResult::Ok(HttpResponse {
            status,
            headers,
            body: body.to_vec(),
        }),
        Err(error) => HttpResult::Err(transport(error)),
    }
}

/// The URL is left out: the core logs the error.
fn transport(error: reqwest::Error) -> HttpError {
    if error.is_timeout() {
        HttpError::Timeout
    } else {
        HttpError::Io(error.without_url().to_string())
    }
}

/// How long to wait before trying `outcome`'s request again, if it is worth it.
fn wait_before_retry(
    outcome: &HttpResult,
    method: &Method,
    attempt: u32,
    config: &HttpConfig,
) -> Option<Duration> {
    if attempt >= config.retries {
        return None;
    }
    let idempotent = *method == Method::GET || *method == Method::HEAD;
    let retry_after = match outcome {
        HttpResult::Ok(response) if response.status == 429 || response.status == 503 => {
            retry_after(response)
        }
        HttpResult::Err(HttpError::Io(_) | HttpError::Timeout) if idempotent => None,
        _ => return None,
    };
    let base = config.backoff.saturating_mul(1 << attempt.min(16));
    let wait = base + base.mul_f64(random::fraction());
    match retry_after {
        Some(asked) if asked > config.max_retry_after => None,
        Some(asked) => Some(asked.max(wait)),
        None => Some(wait),
    }
}

/// `Retry-After` in seconds (the date form is not used by the server, nor by Fly's proxy).
fn retry_after(response: &HttpResponse) -> Option<Duration> {
    response
        .headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case("retry-after"))
        .and_then(|header| header.value.trim().parse::<u64>().ok())
        .map(Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(status: u16, headers: &[(&str, &str)]) -> HttpResult {
        HttpResult::Ok(HttpResponse {
            status,
            headers: headers
                .iter()
                .map(|(name, value)| HttpHeader {
                    name: (*name).into(),
                    value: (*value).into(),
                })
                .collect(),
            body: Vec::new(),
        })
    }

    fn io() -> HttpResult {
        HttpResult::Err(HttpError::Io("refused".into()))
    }

    #[test]
    fn busy_answers_are_tried_again_whatever_the_method() {
        let config = HttpConfig::default();
        for code in [429, 503] {
            assert!(wait_before_retry(&status(code, &[]), &Method::POST, 0, &config).is_some());
        }
    }

    #[test]
    fn other_answers_are_given_back_at_once() {
        let config = HttpConfig::default();
        for code in [200, 304, 401, 404, 500, 502] {
            assert_eq!(
                wait_before_retry(&status(code, &[]), &Method::GET, 0, &config),
                None
            );
        }
    }

    #[test]
    fn a_network_error_is_tried_again_only_for_a_read() {
        let config = HttpConfig::default();
        let timeout = HttpResult::Err(HttpError::Timeout);
        assert!(wait_before_retry(&io(), &Method::GET, 0, &config).is_some());
        assert!(wait_before_retry(&timeout, &Method::GET, 1, &config).is_some());
        // A token renewal that reached the server rotated the refresh token
        assert_eq!(wait_before_retry(&io(), &Method::POST, 0, &config), None);
        assert_eq!(
            wait_before_retry(&timeout, &Method::DELETE, 0, &config),
            None
        );
        let bad_url = HttpResult::Err(HttpError::Url("x".into()));
        assert_eq!(wait_before_retry(&bad_url, &Method::GET, 0, &config), None);
    }

    #[test]
    fn two_more_tries_at_most_with_growing_random_waits() {
        let config = HttpConfig::default();
        let first = wait_before_retry(&io(), &Method::GET, 0, &config);
        let second = wait_before_retry(&io(), &Method::GET, 1, &config);
        assert!(
            first.is_some_and(|w| w >= Duration::from_millis(500) && w < Duration::from_secs(1))
        );
        assert!(second.is_some_and(|w| w >= Duration::from_secs(1) && w < Duration::from_secs(2)));
        assert_eq!(wait_before_retry(&io(), &Method::GET, 2, &config), None);
    }

    #[test]
    fn a_short_retry_after_is_honoured_a_long_one_is_not_waited_for() {
        let config = HttpConfig::default();
        let short = status(503, &[("Retry-After", "3")]);
        let long = status(429, &[("retry-after", "60")]);
        assert_eq!(
            wait_before_retry(&short, &Method::GET, 0, &config),
            Some(Duration::from_secs(3))
        );
        assert_eq!(wait_before_retry(&long, &Method::GET, 0, &config), None);
    }

    #[test]
    fn a_plain_http_url_is_refused_unless_allowed() {
        let request = HttpRequest {
            method: "GET".into(),
            url: "http://ji.example/v1/me".into(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        assert!(matches!(
            prepare(&HttpConfig::default(), &request),
            Err(HttpError::Url(_))
        ));
        let dev = HttpConfig {
            https_only: false,
            ..HttpConfig::default()
        };
        assert!(prepare(&dev, &request).is_ok());
    }

    #[test]
    fn a_bad_header_is_refused_without_its_value() {
        let request = HttpRequest {
            method: "GET".into(),
            url: "https://ji.example/v1/me".into(),
            headers: vec![HttpHeader {
                name: "authorization".into(),
                value: "Bearer secret\n".into(),
            }],
            body: Vec::new(),
        };
        assert!(matches!(
            prepare(&HttpConfig::default(), &request),
            Err(HttpError::Io(text)) if !text.contains("secret")
        ));
    }
}
