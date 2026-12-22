use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use wid::store::Store;

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
}

/// Run `wid record` with the project pointed at `project`.
fn record(project: &Path, stdin: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wid"))
        .arg("record")
        .env("CLAUDE_PROJECT_DIR", project)
        .current_dir(project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".wid")).unwrap();
    dir
}

fn db(project: &Path) -> Store {
    Store::open(&project.join(".wid/events.db")).unwrap()
}

#[test]
fn every_fixture_is_recorded_silently_with_exit_zero() {
    let p = project();
    let files = fixtures();
    assert!(files.len() >= 30, "expected a fixture per documented event");
    for f in &files {
        let out = record(p.path(), &std::fs::read(f).unwrap());
        assert_eq!(out.status.code(), Some(0), "{f:?}");
        assert!(out.stdout.is_empty(), "{f:?} wrote to stdout");
    }
    let events = db(p.path()).session_events("sess-fixture-1").unwrap();
    assert_eq!(events.len(), files.len());
    for (event, file) in events.iter().zip(&files) {
        let stem = file.file_stem().unwrap().to_str().unwrap();
        assert!(stem.ends_with(&event.name), "{stem} vs {}", event.name);
    }
    assert!(!p.path().join(".wid/errors.log").exists());
}

#[test]
fn tool_columns_and_duration_are_extracted() {
    let p = project();
    for name in ["06_PreToolUse.json", "07_PostToolUse.json"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        record(p.path(), &std::fs::read(path).unwrap());
    }
    let events = db(p.path()).session_events("sess-fixture-1").unwrap();
    assert_eq!(events[0].tool_name.as_deref(), Some("Read"));
    assert_eq!(events[0].tool_use_id.as_deref(), Some("toolu_fx01"));
    assert_eq!(events[1].duration_ms, Some(8));
    assert_eq!(events[1].cwd.as_deref(), Some("/work/demo"));
}

#[test]
fn subagent_and_prompt_ids_are_extracted() {
    let p = project();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/17_PreToolUse.json");
    record(p.path(), &std::fs::read(path).unwrap());
    let event = db(p.path())
        .session_events("sess-fixture-1")
        .unwrap()
        .remove(0);
    assert_eq!(event.agent_id.as_deref(), Some("agent-1"));
    assert_eq!(event.prompt_id.as_deref(), Some("prompt-1"));
}

#[test]
fn malformed_input_exits_zero_and_is_logged() {
    let p = project();
    for bad in [&b"not json"[..], b"", b"{\"session_id\":\"s\"}"] {
        let out = record(p.path(), bad);
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stdout.is_empty());
    }
    let log = std::fs::read_to_string(p.path().join(".wid/errors.log")).unwrap();
    assert_eq!(log.lines().count(), 3, "{log}");
}

#[test]
fn an_unusable_database_exits_zero_and_is_logged() {
    let p = project();
    std::fs::create_dir(p.path().join(".wid/events.db")).unwrap();
    let out = record(p.path(), br#"{"session_id":"s","hook_event_name":"Stop"}"#);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert!(p.path().join(".wid/errors.log").exists());
}

#[test]
fn without_an_initialised_project_nothing_happens() {
    let dir = tempfile::tempdir().unwrap();
    let out = record(
        dir.path(),
        br#"{"session_id":"s","hook_event_name":"Stop"}"#,
    );
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
    assert!(!dir.path().join(".wid").exists());
}
