use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

fn init(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wid"))
        .arg("init")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn init_creates_database_settings_and_gitignore() {
    let dir = tempfile::tempdir().unwrap();
    let out = init(dir.path(), &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.path().join(".wid/events.db").is_file());
    let gitignore = std::fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(gitignore.lines().any(|l| l == ".wid/"));
    let settings = read_json(&dir.path().join(".claude/settings.json"));
    let cmd = settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(cmd.ends_with("wid' record"), "{cmd}");
}

#[test]
fn init_is_idempotent_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    let files = [".claude/settings.json", ".gitignore"];
    let first: Vec<_> = files
        .iter()
        .map(|f| std::fs::read(dir.path().join(f)).unwrap())
        .collect();
    assert!(init(dir.path(), &[]).status.success());
    for (f, before) in files.iter().zip(first) {
        assert_eq!(std::fs::read(dir.path().join(f)).unwrap(), before, "{f}");
    }
}

#[test]
fn init_preserves_existing_settings_and_key_order() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".claude")).unwrap();
    let existing = r#"{"model":"x","permissions":{"allow":["Bash(ls)"]},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"./notify.sh"}]}]}}"#;
    std::fs::write(dir.path().join(".claude/settings.json"), existing).unwrap();
    assert!(init(dir.path(), &[]).status.success());
    let text = std::fs::read_to_string(dir.path().join(".claude/settings.json")).unwrap();
    assert!(text.find("\"model\"").unwrap() < text.find("\"permissions\"").unwrap());
    let settings: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(settings["permissions"]["allow"][0], "Bash(ls)");
    let stop = settings["hooks"]["Stop"].as_array().unwrap();
    assert_eq!(stop.len(), 2);
    assert_eq!(stop[0]["hooks"][0]["command"], "./notify.sh");
}

#[test]
fn init_refuses_invalid_json_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".claude")).unwrap();
    let path = dir.path().join(".claude/settings.json");
    std::fs::write(&path, "{ not json").unwrap();
    let out = init(dir.path(), &[]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("not valid JSON"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
    assert!(!dir.path().join(".wid").exists());
    assert!(!dir.path().join(".gitignore").exists());
}

#[test]
fn local_flag_writes_settings_local_json() {
    let dir = tempfile::tempdir().unwrap();
    assert!(init(dir.path(), &["--local"]).status.success());
    assert!(dir.path().join(".claude/settings.local.json").is_file());
    assert!(!dir.path().join(".claude/settings.json").exists());
}

#[test]
fn the_installed_command_records_an_event_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), &[]);
    let settings = read_json(&dir.path().join(".claude/settings.json"));
    let cmd = settings["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let mut child = Command::new("sh")
        .args(["-c", cmd])
        .env("CLAUDE_PROJECT_DIR", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(
        &mut child.stdin.take().unwrap(),
        br#"{"session_id":"s9","hook_event_name":"Stop"}"#,
    )
    .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success() && out.stdout.is_empty());
    let store = wid::store::Store::open(&dir.path().join(".wid/events.db")).unwrap();
    assert_eq!(store.session_events("s9").unwrap().len(), 1);
}
