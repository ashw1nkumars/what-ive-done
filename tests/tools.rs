mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};

use common::{recorded_project, stdout, wid};
use serde_json::Value;

#[test]
fn export_writes_every_event_as_jsonl() {
    let dir = recorded_project();
    let out = stdout(dir.path(), &["export", "--format", "jsonl"]);
    let rows: Vec<Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows.len(), 35);
    assert_eq!(rows[0]["event"], "Setup");
    assert_eq!(rows[5]["tool_name"], "Read");
    assert_eq!(
        rows[5]["payload"]["tool_input"]["file_path"],
        "/work/demo/src/main.rs"
    );
}

#[test]
fn export_can_be_limited_to_a_session() {
    let dir = recorded_project();
    let one = stdout(dir.path(), &["export", "--session", "sess-fix"]);
    assert_eq!(one.lines().count(), 35);
    let out = wid(dir.path(), &["export", "--session", "nope"]);
    assert!(!out.status.success());
}

#[test]
fn doctor_passes_after_init_and_flags_problems() {
    let dir = recorded_project();
    let out = wid(dir.path(), &["doctor"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("all 15 hooks installed"));

    std::fs::write(dir.path().join(".claude/settings.json"), "{}").unwrap();
    let out = wid(dir.path(), &["doctor"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("FAIL"));
}

#[test]
fn doctor_reports_errors_from_the_recorder() {
    let dir = recorded_project();
    std::fs::write(dir.path().join(".wid/errors.log"), "1 boom\n").unwrap();
    let out = wid(dir.path(), &["doctor"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("warn  errors.log has 1 entries"));
}

struct Server {
    child: Child,
    port: u16,
}

impl Server {
    fn start(dir: &std::path::Path) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_wid"))
            .args(["serve", "--port", "0"])
            .current_dir(dir)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.as_mut().unwrap())
            .read_line(&mut line)
            .unwrap();
        let rest = line
            .split("http://127.0.0.1:")
            .nth(1)
            .unwrap_or_else(|| panic!("unexpected banner: {line}"));
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let port = digits.parse().unwrap();
        Server { child, port }
    }

    fn request(&self, method: &str, path: &str, host: &str) -> (String, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut raw = String::new();
        s.read_to_string(&mut raw).unwrap();
        let (head, body) = raw.split_once("\r\n\r\n").unwrap();
        (head.lines().next().unwrap().to_owned(), body.to_owned())
    }

    fn get(&self, path: &str) -> (String, String) {
        self.request("GET", path, &format!("127.0.0.1:{}", self.port))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn serve_exposes_a_read_only_timeline_on_loopback() {
    let dir = recorded_project();
    let server = Server::start(dir.path());

    let (status, page) = server.get("/");
    assert!(status.contains("200"));
    assert!(page.contains("<title>what-ive-done</title>"));

    let (_, body) = server.get("/api/sessions");
    let sessions: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(sessions["sessions"][0]["id"], "sess-fixture-1");
    assert_eq!(sessions["sessions"][0]["events"], 35);

    let (_, body) = server.get("/api/sessions/sess-fixture-1/events?limit=10&payload=1");
    let page: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(page["total"], 35);
    assert_eq!(page["events"].as_array().unwrap().len(), 10);
    assert!(page["events"][0]["payload"].is_object());

    let (_, body) = server.get("/api/sessions/sess-fixture-1/actions");
    let acts: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(acts["actions"].as_array().unwrap().len(), 5);

    let (status, body) = server.get("/api/sessions/nope/stats");
    assert!(status.contains("404"), "{status}");
    assert!(body.contains("error"));
    let (status, _) = server.get("/api/sessions/sess-fixture-1/events?limit=0");
    assert!(status.contains("400"), "{status}");

    assert!(server.get("/nope").0.contains("404"));
    let (status, _) = server.request(
        "POST",
        "/api/sessions",
        &format!("127.0.0.1:{}", server.port),
    );
    assert!(status.contains("405"));
    let (status, _) = server.request("GET", "/", "evil.example:80");
    assert!(status.contains("403"));
}

#[test]
fn serve_refuses_to_start_without_a_database() {
    let dir = tempfile::tempdir().unwrap();
    let out = wid(dir.path(), &["serve", "--port", "0"]);
    assert!(!out.status.success());
}
