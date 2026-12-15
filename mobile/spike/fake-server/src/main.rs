//! Fake `/v1/recipes` for the M0 spike. std only, one thread per connection.
//! `GET /v1/recipes?delay_ms=3000` waits before answering (late-response test).

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::Duration,
};

const RECIPES: &str = r#"[
  {"id": 1, "title": "Tarte aux pommes", "ingredient_count": 6},
  {"id": 2, "title": "Gratin dauphinois", "ingredient_count": 5},
  {"id": 3, "title": "Quiche lorraine", "ingredient_count": 7},
  {"id": 4, "title": "Ratatouille", "ingredient_count": 9},
  {"id": 5, "title": "Crêpes", "ingredient_count": 5}
]"#;

fn main() -> std::io::Result<()> {
    let addr = std::env::var("ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let listener = TcpListener::bind(&addr)?;
    println!("fake-server listening on http://{addr}");
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                thread::spawn(move || {
                    if let Err(e) = handle(s) {
                        eprintln!("connection error: {e}");
                    }
                });
            }
            Err(e) => eprintln!("accept error: {e}"),
        }
    }
    Ok(())
}

fn handle(mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    // Drain the headers.
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
    }

    let target = request_line.split_whitespace().nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let delay_ms: u64 = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("delay_ms="))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    println!("{} delay_ms={delay_ms}", request_line.trim());

    let (status, body) = if path == "/v1/recipes" {
        thread::sleep(Duration::from_millis(delay_ms));
        ("200 OK", RECIPES)
    } else {
        ("404 Not Found", r#"{"error":"not found"}"#)
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}
