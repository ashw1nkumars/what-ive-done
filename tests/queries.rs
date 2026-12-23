use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn wid(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wid"))
        .args(args)
        .env("CLAUDE_PROJECT_DIR", dir)
        .current_dir(dir)
        .output()
        .unwrap()
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = wid(dir, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A project with every fixture recorded through the real `record` command.
fn recorded_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    stdout(dir.path(), &["init"]);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<_> = std::fs::read_dir(fixtures)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for f in files {
        let mut child = Command::new(env!("CARGO_BIN_EXE_wid"))
            .arg("record")
            .env("CLAUDE_PROJECT_DIR", dir.path())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&std::fs::read(f).unwrap())
            .unwrap();
        child.wait().unwrap();
    }
    dir
}

#[test]
fn sessions_lists_the_recorded_session() {
    let dir = recorded_project();
    let out = stdout(dir.path(), &["sessions"]);
    let row = out.lines().nth(1).unwrap();
    let cols: Vec<&str> = row.split_whitespace().collect();
    assert_eq!(cols[0], "sess-fixture-1");
    assert_eq!(cols[cols.len() - 2..], ["33", "4"]);
}

#[test]
fn timeline_prints_one_line_per_event_in_order() {
    let dir = recorded_project();
    let out = stdout(dir.path(), &["timeline", "sess-fix"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 33);
    assert!(lines[0].contains("Setup"));
    assert!(lines[3].contains("UserPromptSubmit") && lines[3].contains("--verbose"));
    assert!(lines[32].contains("SessionEnd") && lines[32].contains("prompt_input_exit"));
}

#[test]
fn actions_pair_tools_and_report_outcomes() {
    let dir = recorded_project();
    let out = stdout(dir.path(), &["actions", "sess-fixture-1"]);
    let row = |needle: &str| out.lines().find(|l| l.contains(needle)).unwrap().to_owned();
    let read = row("Read");
    assert!(read.contains("8ms") && read.contains("ok"), "{read}");
    let test_run = row("cargo test");
    assert!(
        test_run.contains("4.2s") && test_run.contains("failed"),
        "{test_run}"
    );
    assert!(test_run.contains("Exit code 101"), "{test_run}");
    assert!(row("rm -rf build").contains("denied"));
    assert_eq!(
        out.lines().count(),
        5,
        "header plus four tool calls:\n{out}"
    );
}

#[test]
fn stats_summarise_per_tool_and_per_session() {
    let dir = recorded_project();
    for args in [&["stats"][..], &["stats", "sess-fixture-1"]] {
        let out = stdout(dir.path(), args);
        let bash: Vec<&str> = out
            .lines()
            .find(|l| l.starts_with("Bash"))
            .unwrap()
            .split_whitespace()
            .collect();
        assert_eq!(bash[..4], ["Bash", "2", "1", "50.0%"], "{out}");
    }
}

#[test]
fn errors_are_reported_with_a_nonzero_exit() {
    let dir = recorded_project();
    let out = wid(dir.path(), &["timeline", "does-not-exist"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no session matches"));

    let empty = tempfile::tempdir().unwrap();
    let out = wid(empty.path(), &["sessions"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("wid init"));
}
