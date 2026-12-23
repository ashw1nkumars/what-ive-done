use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

pub fn wid(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_wid"))
        .args(args)
        .env("CLAUDE_PROJECT_DIR", dir)
        .current_dir(dir)
        .output()
        .unwrap()
}

pub fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = wid(dir, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// A project with every fixture recorded through the real `record` command.
pub fn recorded_project() -> tempfile::TempDir {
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
