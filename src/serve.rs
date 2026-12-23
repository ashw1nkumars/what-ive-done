use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::json;

use crate::api::{self, ApiError};
use crate::store::Store;
use crate::Result;

const PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/index.html"));

/// Serve the read-only timeline on 127.0.0.1 until the process is stopped.
/// Port 0 picks a free port. `ready` is called once with the bound port.
pub fn run(db: &Path, port: u16, ready: impl FnOnce(u16)) -> Result<()> {
    // Fail early on a missing or outdated database.
    Store::open_read_only(db)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let port = listener.local_addr()?.port();
    ready(port);
    let db = Arc::new(db.to_path_buf());
    for stream in listener.incoming().flatten() {
        let db = Arc::clone(&db);
        thread::spawn(move || {
            let _ = handle(stream, &db, port);
        });
    }
    Ok(())
}

struct Response {
    status: &'static str,
    content_type: &'static str,
    body: String,
}

fn reply(status: &'static str, content_type: &'static str, body: impl Into<String>) -> Response {
    Response {
        status,
        content_type,
        body: body.into(),
    }
}

fn handle(stream: TcpStream, db: &Path, port: u16) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream.try_clone()?.take(16 * 1024));
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut host = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some(v) = line.to_ascii_lowercase().strip_prefix("host:") {
            host = v.trim().to_owned();
        }
    }
    let response = route(&request_line, &host, db, port);
    let mut out = stream;
    write!(
        out,
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'none'; connect-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'\r\n\
         Connection: close\r\n\r\n{}",
        response.status,
        response.content_type,
        response.body.len(),
        response.body
    )
}

fn route(request_line: &str, host: &str, db: &Path, port: u16) -> Response {
    // Rejecting foreign Host headers stops DNS-rebinding reads from a browser.
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return reply("403 Forbidden", "text/plain", "forbidden host");
    }
    let mut parts = request_line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method != "GET" {
        return reply("405 Method Not Allowed", "text/plain", "read-only");
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let result = if path.starts_with("/api/") {
        Store::open_read_only(db)
            .map_err(|e| ApiError::Internal(e.to_string()))
            .and_then(|store| api::get(&store, path, query))
    } else {
        Err(ApiError::NotFound(String::new()))
    };
    match (path, result) {
        ("/", _) => reply("200 OK", "text/html; charset=utf-8", PAGE),
        (_, Ok(v)) => reply("200 OK", "application/json", v.to_string()),
        (_, Err(ApiError::NotFound(m))) => error_reply("404 Not Found", &m),
        (_, Err(ApiError::BadRequest(m))) => error_reply("400 Bad Request", &m),
        (_, Err(ApiError::Internal(m))) => error_reply("500 Internal Server Error", &m),
    }
}

fn error_reply(status: &'static str, message: &str) -> Response {
    reply(
        status,
        "application/json",
        json!({"error": message}).to_string(),
    )
}
