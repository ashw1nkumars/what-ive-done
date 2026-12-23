use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::json;

use crate::store::Store;
use crate::{actions, Result};

const PAGE: &str = include_str!("serve.html");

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
    match path {
        "/" => reply("200 OK", "text/html; charset=utf-8", PAGE),
        "/api/sessions" => json_reply(db, |s| {
            let list: Vec<_> = s
                .sessions()?
                .iter()
                .map(|x| {
                    json!({"id": x.id, "first_ms": x.first_ms, "last_ms": x.last_ms,
                           "events": x.events, "tool_calls": x.tool_calls})
                })
                .collect();
            Ok(json!(list))
        }),
        "/api/session" => {
            let id = query
                .split('&')
                .find_map(|kv| kv.strip_prefix("id="))
                .map(percent_decode)
                .unwrap_or_default();
            json_reply(db, |s| {
                let events = s.session_events(&id)?;
                let acts: Vec<_> = actions::pair(&events).iter().map(|a| a.to_json()).collect();
                let events: Vec<_> = events.iter().map(|e| e.to_json()).collect();
                Ok(json!({"events": events, "actions": acts}))
            })
        }
        _ => reply("404 Not Found", "text/plain", "not found"),
    }
}

fn json_reply(db: &Path, f: impl FnOnce(&Store) -> Result<serde_json::Value>) -> Response {
    match Store::open_read_only(db).and_then(|s| f(&s)) {
        Ok(v) => reply("200 OK", "application/json", v.to_string()),
        Err(e) => reply("500 Internal Server Error", "text/plain", e.to_string()),
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("a%2Fb%20c"), "a/b c");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("plain-id"), "plain-id");
    }
}
