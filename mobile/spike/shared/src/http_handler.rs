//! Executes `Http` effects in Rust with reqwest, on a tokio runtime owned by this handler.

use std::{sync::Weak, thread, time::Duration};

use crux_core::{Request, effects::ResolveSink};
use crux_http::{
    HttpError,
    protocol::{HttpHeader, HttpRequest, HttpResponse, HttpResult},
};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

pub struct HttpHandler {
    jobs: UnboundedSender<Request<HttpRequest>>,
}

impl HttpHandler {
    pub fn new<R>(sink: Weak<R>) -> Self
    where
        R: ResolveSink<HttpRequest> + Send + Sync + 'static,
    {
        let (jobs, mut rx) = unbounded_channel::<Request<HttpRequest>>();

        thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!(error = %e, "tokio runtime failed; HTTP disabled");
                    return;
                }
            };
            let client = match reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .build()
            {
                Ok(c) => c,
                Err(e) => {
                    tracing::error!(error = %e, "reqwest client failed; HTTP disabled");
                    return;
                }
            };

            runtime.block_on(async move {
                while let Some(mut request) = rx.recv().await {
                    let client = client.clone();
                    let sink = sink.clone();
                    tokio::spawn(async move {
                        let out = perform(&client, &request.operation).await;
                        // Router dropped (app closing): drop the answer.
                        if let Some(sink) = sink.upgrade()
                            && let Err(e) = sink.resolve_request(&mut request, out)
                        {
                            tracing::error!(error = %e, "resolve http failed");
                        }
                    });
                }
            });
        });

        Self { jobs }
    }

    pub fn process(&self, request: Request<HttpRequest>) {
        if self.jobs.send(request).is_err() {
            tracing::error!("http worker is gone; request dropped");
        }
    }
}

async fn perform(client: &reqwest::Client, req: &HttpRequest) -> HttpResult {
    let Ok(method) = reqwest::Method::from_bytes(req.method.as_bytes()) else {
        return HttpResult::Err(HttpError::Url(format!("bad method {}", req.method)));
    };
    let mut builder = client.request(method, &req.url).body(req.body.clone());
    for h in &req.headers {
        builder = builder.header(&h.name, &h.value);
    }
    tracing::debug!(url = %req.url, "http start");
    let response = match builder.send().await {
        Ok(r) => r,
        Err(e) if e.is_timeout() => return HttpResult::Err(HttpError::Timeout),
        Err(e) => return HttpResult::Err(HttpError::Io(e.to_string())),
    };
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            value.to_str().ok().map(|v| HttpHeader {
                name: name.as_str().to_string(),
                value: v.to_string(),
            })
        })
        .collect();
    match response.bytes().await {
        Ok(body) => HttpResult::Ok(HttpResponse {
            status,
            headers,
            body: body.to_vec(),
        }),
        Err(e) => HttpResult::Err(HttpError::Io(e.to_string())),
    }
}
