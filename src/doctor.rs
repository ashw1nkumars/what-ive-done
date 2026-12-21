use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::init::{self, command_path, EVENTS};
use crate::project::{DB_NAME, DIR_NAME};
use crate::redact::Redactor;
use crate::store::Store;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Fail,
}

#[derive(Debug)]
pub struct Finding {
    pub level: Level,
    pub message: String,
}

fn finding(level: Level, message: impl Into<String>) -> Finding {
    Finding {
        level,
        message: message.into(),
    }
}

/// Check that database, hook configuration and binary path agree.
/// `data_dir` is the `.wid` directory; its parent is the project root.
pub fn check(data_dir: &Path, exe: &Path) -> Vec<Finding> {
    let mut out = Vec::new();
    let root = data_dir.parent().unwrap_or(data_dir);
    check_database(data_dir, &mut out);
    check_config(data_dir, &mut out);
    check_errors_log(data_dir, &mut out);
    check_hooks(root, exe, &mut out);
    check_gitignore(root, &mut out);
    out
}

fn check_database(data_dir: &Path, out: &mut Vec<Finding>) {
    let db = data_dir.join(DB_NAME);
    match Store::open_read_only(&db).and_then(|s| Ok((s.count()?, s.schema_version()?))) {
        Ok((events, version)) => out.push(finding(
            Level::Ok,
            format!(
                "database {} (schema v{version}, {events} events)",
                db.display()
            ),
        )),
        Err(e) => out.push(finding(
            Level::Fail,
            format!("database {}: {e}", db.display()),
        )),
    }
}

fn check_config(data_dir: &Path, out: &mut Vec<Finding>) {
    let path = data_dir.join("config.toml");
    if !path.exists() {
        out.push(finding(
            Level::Ok,
            "no config.toml (built-in redaction only)",
        ));
    } else if let Err(e) = Redactor::from_config(&path) {
        out.push(finding(Level::Fail, format!("config.toml: {e}")));
    } else {
        out.push(finding(Level::Ok, "config.toml parses"));
    }
}

fn check_errors_log(data_dir: &Path, out: &mut Vec<Finding>) {
    let log = std::fs::read_to_string(data_dir.join("errors.log")).unwrap_or_default();
    match log.lines().last() {
        None => out.push(finding(Level::Ok, "errors.log is empty")),
        Some(last) => out.push(finding(
            Level::Warn,
            format!(
                "errors.log has {} entries, last: {last}",
                log.lines().count()
            ),
        )),
    }
}

fn check_hooks(root: &Path, exe: &Path, out: &mut Vec<Finding>) {
    let files: Vec<PathBuf> = [false, true]
        .iter()
        .map(|local| init::settings_path(root, *local))
        .filter(|p| p.exists())
        .collect();
    if files.is_empty() {
        out.push(finding(
            Level::Fail,
            "no .claude/settings(.local).json; run `wid init`",
        ));
        return;
    }
    // Commands found across files; a hook counts if any file provides it.
    let mut commands: Vec<(String, String)> = Vec::new();
    for file in &files {
        let parsed = std::fs::read_to_string(file)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
        match parsed {
            Ok(v) => collect_commands(&v, &mut commands),
            Err(e) => out.push(finding(Level::Fail, format!("{}: {e}", file.display()))),
        }
    }
    let missing: Vec<&str> = EVENTS
        .iter()
        .copied()
        .filter(|ev| !commands.iter().any(|(e, _)| e == ev))
        .collect();
    if missing.is_empty() {
        out.push(finding(
            Level::Ok,
            format!("all {} hooks installed", EVENTS.len()),
        ));
    } else {
        out.push(finding(
            Level::Fail,
            format!("hooks missing for {}; run `wid init`", missing.join(", ")),
        ));
    }
    let mut paths: Vec<PathBuf> = commands
        .iter()
        .filter_map(|(_, c)| command_path(c))
        .collect();
    paths.sort();
    paths.dedup();
    for path in paths {
        if !path.is_file() {
            out.push(finding(
                Level::Fail,
                format!(
                    "hook binary {} does not exist; run `wid init`",
                    path.display()
                ),
            ));
        } else if path != exe {
            out.push(finding(
                Level::Warn,
                format!("hooks use {} but this is {}", path.display(), exe.display()),
            ));
        } else {
            out.push(finding(
                Level::Ok,
                format!("hook binary {} exists", path.display()),
            ));
        }
    }
}

/// Collect (event, command) for every wid hook in a settings document.
fn collect_commands(settings: &Value, out: &mut Vec<(String, String)>) {
    let Some(hooks) = settings.get("hooks").and_then(Value::as_object) else {
        return;
    };
    for (event, groups) in hooks {
        for group in groups.as_array().into_iter().flatten() {
            for hook in group["hooks"].as_array().into_iter().flatten() {
                if let Some(cmd) = hook["command"].as_str().filter(|c| init::is_ours(c)) {
                    out.push((event.clone(), cmd.to_owned()));
                }
            }
        }
    }
}

fn check_gitignore(root: &Path, out: &mut Vec<Finding>) {
    let text = std::fs::read_to_string(root.join(".gitignore")).unwrap_or_default();
    let ignored = text
        .lines()
        .any(|l| matches!(l.trim(), ".wid" | ".wid/" | "/.wid" | "/.wid/"));
    if ignored {
        out.push(finding(Level::Ok, format!("{DIR_NAME}/ is git-ignored")));
    } else {
        out.push(finding(
            Level::Warn,
            format!("{DIR_NAME}/ is not in .gitignore"),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in binary named like the real one so its hooks are recognised.
    fn fake_exe() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("wid");
        std::fs::write(&exe, "").unwrap();
        (dir, exe)
    }

    fn setup(exe: &Path) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        init::run(dir.path(), false, exe).unwrap();
        dir
    }

    fn levels(dir: &tempfile::TempDir, exe: &Path) -> Vec<Level> {
        check(&dir.path().join(".wid"), exe)
            .iter()
            .map(|f| f.level)
            .collect()
    }

    #[test]
    fn a_fresh_init_is_healthy() {
        let (_keep, exe) = fake_exe();
        let dir = setup(&exe);
        assert!(levels(&dir, &exe).iter().all(|l| *l == Level::Ok));
    }

    #[test]
    fn a_missing_hook_binary_fails() {
        let dir = setup(Path::new("/nowhere/wid"));
        let found = check(&dir.path().join(".wid"), Path::new("/nowhere/wid"));
        assert!(found
            .iter()
            .any(|f| f.level == Level::Fail && f.message.contains("does not exist")));
    }

    #[test]
    fn a_different_binary_only_warns() {
        let (_keep, exe) = fake_exe();
        let dir = setup(&exe);
        let other = Path::new("/elsewhere/wid");
        let lv = levels(&dir, other);
        assert!(lv.contains(&Level::Warn) && !lv.contains(&Level::Fail));
    }

    #[test]
    fn removing_the_settings_fails() {
        let (_keep, exe) = fake_exe();
        let dir = setup(&exe);
        std::fs::remove_file(dir.path().join(".claude/settings.json")).unwrap();
        assert!(levels(&dir, &exe).contains(&Level::Fail));
    }

    #[test]
    fn a_partly_removed_hook_set_is_reported() {
        let (_keep, exe) = fake_exe();
        let dir = setup(&exe);
        let path = dir.path().join(".claude/settings.json");
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        v["hooks"].as_object_mut().unwrap().remove("Stop");
        std::fs::write(&path, v.to_string()).unwrap();
        let found = check(&dir.path().join(".wid"), &exe);
        assert!(found
            .iter()
            .any(|f| f.level == Level::Fail && f.message.contains("missing for Stop")));
    }
}
