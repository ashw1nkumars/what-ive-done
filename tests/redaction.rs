use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::json;
use wid::store::Store;

// Assembled at runtime so the repository holds no token-shaped string.
fn fake_github() -> String {
    format!("gh{}_{}", "p", "x".repeat(36))
}
fn fake_aws() -> String {
    format!("AK{}{}", "IA", "B".repeat(16))
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".wid")).unwrap();
    dir
}

fn record(dir: &Path, payload: &serde_json::Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_wid"))
        .arg("record")
        .env("CLAUDE_PROJECT_DIR", dir)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
}

/// Every byte of every file in `.wid`, including the WAL.
fn all_bytes(dir: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    for entry in std::fs::read_dir(dir.join(".wid")).unwrap() {
        bytes.extend(std::fs::read(entry.unwrap().path()).unwrap());
    }
    bytes
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

fn leaky_event() -> serde_json::Value {
    json!({
        "session_id": "s1",
        "hook_event_name": "PostToolUse",
        "tool_name": "Bash",
        "tool_use_id": "toolu_r1",
        "cwd": "/work/demo",
        "tool_input": {"command": format!("curl -H 'Authorization: Bearer {}' x", "q".repeat(24))},
        "tool_response": {"stdout": format!("TOKEN={} and {}", fake_github(), fake_aws())},
    })
}

#[test]
fn seeded_secrets_never_reach_the_database_files() {
    let dir = project();
    record(dir.path(), &leaky_event());
    let bytes = all_bytes(dir.path());
    assert!(!bytes.is_empty());
    for secret in [fake_github(), fake_aws(), "q".repeat(24)] {
        assert!(!contains(&bytes, &secret), "secret found on disk");
    }
}

#[test]
fn stored_payload_carries_typed_markers() {
    let dir = project();
    record(dir.path(), &leaky_event());
    let store = Store::open(&dir.path().join(".wid/events.db")).unwrap();
    let event = store.session_events("s1").unwrap().remove(0);
    assert!(event.payload.contains("[REDACTED:bearer-token]"));
    assert!(event.payload.contains("TOKEN=[REDACTED:"));
    assert!(event.payload.contains("[REDACTED:aws-key]"));
    assert_eq!(event.tool_use_id.as_deref(), Some("toolu_r1"));
}

#[test]
fn config_patterns_extend_the_builtin_rules() {
    let dir = project();
    std::fs::write(
        dir.path().join(".wid/config.toml"),
        "[[redaction.pattern]]\nname = \"ticket\"\nregex = \"ACME-[0-9]{4}\"\n",
    )
    .unwrap();
    let mut e = leaky_event();
    e["tool_input"] = json!({"command": "fix ACME-1234"});
    record(dir.path(), &e);
    let bytes = all_bytes(dir.path());
    assert!(!contains(&bytes, "ACME-1234"));
    assert!(contains(&bytes, "[REDACTED:ticket]"));
}

#[test]
fn a_broken_config_still_redacts_and_is_logged() {
    let dir = project();
    std::fs::write(dir.path().join(".wid/config.toml"), "not = [valid").unwrap();
    record(dir.path(), &leaky_event());
    assert!(!contains(&all_bytes(dir.path()), &fake_github()));
    let log = std::fs::read_to_string(dir.path().join(".wid/errors.log")).unwrap();
    assert!(log.contains("config.toml ignored"));
}

#[test]
fn redaction_can_be_switched_off_in_config() {
    let dir = project();
    std::fs::write(
        dir.path().join(".wid/config.toml"),
        "[redaction]\nenabled = false\n",
    )
    .unwrap();
    record(dir.path(), &leaky_event());
    assert!(contains(&all_bytes(dir.path()), &fake_aws()));
}
