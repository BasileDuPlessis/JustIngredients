//! The HTTP executor against a server on the loopback: what is sent, what comes back, retries.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use crux_http::{
    HttpError,
    protocol::{HttpHeader, HttpRequest, HttpResult},
};
use effects::{Http, HttpConfig, Runtime};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// What the fake server saw of one request.
#[derive(Debug, Clone)]
struct Seen {
    head: String,
    body: Vec<u8>,
}

type Log = Arc<Mutex<Vec<Seen>>>;

/// Answers each connection with the next of `answers` (raw HTTP), then closes it.
fn serve(answers: Vec<String>) -> Result<(String, Log), std::io::Error> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let origin = format!("http://{}", listener.local_addr()?);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    std::thread::spawn(move || {
        for answer in answers {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap_or(0);
                }
                head.push_str(&line);
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            if let Ok(mut log) = log.lock() {
                log.push(Seen { head, body });
            }
            let mut stream = reader.into_inner();
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    Ok((origin, seen))
}

fn answer(status: &str, headers: &[&str], body: &str) -> String {
    let mut text = format!(
        "HTTP/1.1 {status}\r\nconnection: close\r\ncontent-length: {}\r\n",
        body.len()
    );
    for header in headers {
        text.push_str(header);
        text.push_str("\r\n");
    }
    text.push_str("\r\n");
    text.push_str(body);
    text
}

fn config() -> HttpConfig {
    HttpConfig {
        https_only: false,
        timeout: Duration::from_secs(2),
        backoff: Duration::from_millis(10),
        ..HttpConfig::default()
    }
}

fn request(method: &str, url: String, headers: &[(&str, &str)], body: &[u8]) -> HttpRequest {
    HttpRequest {
        method: method.into(),
        url,
        headers: headers
            .iter()
            .map(|(name, value)| HttpHeader {
                name: (*name).into(),
                value: (*value).into(),
            })
            .collect(),
        body: body.to_vec(),
    }
}

fn send(http: &Http, request: HttpRequest) -> Result<HttpResult, Box<dyn std::error::Error>> {
    let runtime = Runtime::start()?;
    let (tx, rx) = mpsc::channel();
    http.send(&runtime, request, move |result| {
        let _ = tx.send(result);
    });
    Ok(rx.recv_timeout(Duration::from_secs(10))?)
}

fn seen(log: &Log) -> Vec<Seen> {
    log.lock().map(|log| log.clone()).unwrap_or_default()
}

#[test]
fn the_request_goes_as_asked_and_the_answer_comes_back_whole() -> TestResult {
    let (origin, log) = serve(vec![answer(
        "200 OK",
        &["etag: \"v1\"", "content-type: application/json"],
        "{\"ok\":true}",
    )])?;
    let http = Http::new(config());
    let result = send(
        &http,
        request(
            "POST",
            format!("{origin}/oauth/token"),
            &[
                ("authorization", "Bearer abc"),
                ("content-type", "application/x-www-form-urlencoded"),
            ],
            b"grant_type=refresh_token",
        ),
    )?;
    let HttpResult::Ok(response) = result else {
        return Err(format!("no answer: {result:?}").into());
    };
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"{\"ok\":true}");
    assert!(
        response
            .headers
            .iter()
            .any(|h| h.name == "etag" && h.value == "\"v1\"")
    );
    let seen = seen(&log);
    assert_eq!(seen.len(), 1);
    assert!(seen[0].head.starts_with("POST /oauth/token HTTP/1.1"));
    assert!(
        seen[0]
            .head
            .to_ascii_lowercase()
            .contains("authorization: bearer abc")
    );
    assert_eq!(seen[0].body, b"grant_type=refresh_token");
    Ok(())
}

#[test]
fn an_error_status_is_an_answer_not_retried() -> TestResult {
    let (origin, log) = serve(vec![
        answer("401 Unauthorized", &[], "{\"code\":\"unauthorized\"}"),
        answer("200 OK", &[], ""),
    ])?;
    let result = send(
        &Http::new(config()),
        request("GET", format!("{origin}/v1/me"), &[], b""),
    )?;
    assert!(matches!(result, HttpResult::Ok(ref r) if r.status == 401));
    assert_eq!(seen(&log).len(), 1);
    Ok(())
}

#[test]
fn a_busy_server_is_asked_again_up_to_twice() -> TestResult {
    let (origin, log) = serve(vec![
        answer("503 Service Unavailable", &[], ""),
        answer("429 Too Many Requests", &["retry-after: 0"], ""),
        answer("200 OK", &[], "done"),
    ])?;
    let result = send(
        &Http::new(config()),
        request("POST", format!("{origin}/oauth/token"), &[], b"x"),
    )?;
    assert!(matches!(result, HttpResult::Ok(ref r) if r.status == 200 && r.body == b"done"));
    assert_eq!(seen(&log).len(), 3);
    Ok(())
}

#[test]
fn after_two_more_tries_the_busy_answer_goes_back_to_the_core() -> TestResult {
    let busy = answer("503 Service Unavailable", &[], "");
    let (origin, log) = serve(vec![
        busy.clone(),
        busy.clone(),
        busy.clone(),
        answer("200 OK", &[], ""),
    ])?;
    let result = send(
        &Http::new(config()),
        request("GET", format!("{origin}/v1/recipes"), &[], b""),
    )?;
    assert!(matches!(result, HttpResult::Ok(ref r) if r.status == 503));
    assert_eq!(seen(&log).len(), 3);
    Ok(())
}

#[test]
fn redirects_are_not_followed() -> TestResult {
    let (origin, log) = serve(vec![
        answer("302 Found", &["location: https://elsewhere.example/"], ""),
        answer("200 OK", &[], ""),
    ])?;
    let result = send(
        &Http::new(config()),
        request("GET", format!("{origin}/v1/me"), &[], b""),
    )?;
    assert!(matches!(result, HttpResult::Ok(ref r) if r.status == 302));
    assert_eq!(seen(&log).len(), 1);
    Ok(())
}

#[test]
fn no_server_is_a_network_error_after_the_tries() -> TestResult {
    // A port just freed: nothing listens there
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let result = send(
        &Http::new(config()),
        request("GET", format!("http://127.0.0.1:{port}/v1/me"), &[], b""),
    )?;
    assert!(matches!(result, HttpResult::Err(HttpError::Io(_))));
    Ok(())
}

#[test]
fn a_server_that_does_not_answer_is_a_timeout() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let origin = format!("http://{}", listener.local_addr()?);
    // Accepts, reads nothing, never answers
    let held = std::thread::spawn(move || {
        let streams: Vec<_> = listener.incoming().take(1).collect();
        std::thread::sleep(Duration::from_secs(2));
        drop(streams);
    });
    let short = HttpConfig {
        timeout: Duration::from_millis(300),
        ..config()
    };
    // POST: not retried, so one timeout
    let result = send(
        &Http::new(short),
        request("POST", format!("{origin}/oauth/token"), &[], b""),
    )?;
    assert!(matches!(result, HttpResult::Err(HttpError::Timeout)));
    let _ = held.join();
    Ok(())
}

#[test]
fn plain_http_is_refused_by_default() -> TestResult {
    let result = send(
        &Http::new(HttpConfig::default()),
        request("GET", "http://127.0.0.1:9/v1/me".into(), &[], b""),
    )?;
    assert!(matches!(result, HttpResult::Err(HttpError::Url(_))));
    Ok(())
}
