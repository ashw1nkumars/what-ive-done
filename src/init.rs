use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::project::{DB_NAME, DIR_NAME};
use crate::store::Store;
use crate::Result;

/// Events hooked by default. `record` stores any event it is given, so more can
/// be added to the settings by hand.
pub const EVENTS: [&str; 15] = [
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "PermissionDenied",
    "Notification",
    "Stop",
    "StopFailure",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
];

#[derive(Debug)]
pub struct Outcome {
    pub settings_path: PathBuf,
    pub settings_changed: bool,
    pub gitignore_changed: bool,
}

pub fn settings_path(project: &Path, local: bool) -> PathBuf {
    let name = if local {
        "settings.local.json"
    } else {
        "settings.json"
    };
    project.join(".claude").join(name)
}

pub fn run(project: &Path, local: bool, exe: &Path) -> Result<Outcome> {
    // Validate the settings file first so a bad file leaves no side effects.
    let path = settings_path(project, local);
    let mut settings = read_settings(&path)?;
    let settings_changed = merge_hooks(&mut settings, &hook_command(exe))?;

    Store::open(&project.join(DIR_NAME).join(DB_NAME))?;
    let gitignore_changed = ensure_ignored(&project.join(".gitignore"))?;
    if settings_changed {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut text = serde_json::to_string_pretty(&settings)?;
        text.push('\n');
        fs::write(&path, text)?;
    }
    Ok(Outcome {
        settings_path: path,
        settings_changed,
        gitignore_changed,
    })
}

fn read_settings(path: &Path) -> Result<Value> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(e) => return Err(e.into()),
    };
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|e| format!("{} is not valid JSON, not touching it: {e}", path.display()))?;
    if !value.is_object() {
        return Err(format!("{} is not a JSON object", path.display()).into());
    }
    Ok(value)
}

/// The shell command stored in the settings. Quoted because the path may
/// contain spaces.
pub fn hook_command(exe: &Path) -> String {
    let path = exe.to_string_lossy().replace('\'', r"'\''");
    format!("'{path}' record")
}

/// The binary path inside a command written by [`hook_command`].
pub fn command_path(command: &str) -> Option<PathBuf> {
    let head = command.trim().strip_suffix(" record")?;
    let quoted = head.len() >= 2 && head.starts_with('\'') && head.ends_with('\'');
    Some(if quoted {
        head[1..head.len() - 1].replace(r"'\''", "'").into()
    } else {
        head.into()
    })
}

/// True for a command that this tool wrote, whatever binary path it holds.
pub fn is_ours(command: &str) -> bool {
    command_path(command)
        .and_then(|p| p.file_name().map(|n| n == "wid"))
        .unwrap_or(false)
}

/// Add the recorder to every event, updating an existing entry in place.
/// Returns whether anything changed.
pub fn merge_hooks(settings: &mut Value, command: &str) -> Result<bool> {
    let root = settings
        .as_object_mut()
        .ok_or("settings is not an object")?;
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or("\"hooks\" is not an object")?;
    let mut changed = false;
    for event in EVENTS {
        let groups = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(vec![]))
            .as_array_mut()
            .ok_or_else(|| format!("hooks.{event} is not an array"))?;
        let mut found = false;
        for group in groups.iter_mut() {
            let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                continue;
            };
            for hook in list {
                let ours = hook
                    .get("command")
                    .and_then(Value::as_str)
                    .is_some_and(is_ours);
                if ours {
                    found = true;
                    if hook["command"] != command {
                        hook["command"] = json!(command);
                        changed = true;
                    }
                }
            }
        }
        if !found {
            groups.push(json!({
                "hooks": [{"type": "command", "command": command, "timeout": 10}]
            }));
            changed = true;
        }
    }
    Ok(changed)
}

fn ensure_ignored(path: &Path) -> Result<bool> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    let ignored = existing
        .lines()
        .any(|l| matches!(l.trim(), ".wid" | ".wid/" | "/.wid" | "/.wid/"));
    if ignored {
        return Ok(false);
    }
    let mut text = existing;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(".wid/\n");
    fs::write(path, text)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &str = "'/opt/bin/wid' record";

    #[test]
    fn adds_an_entry_for_every_event() {
        let mut s = json!({});
        assert!(merge_hooks(&mut s, CMD).unwrap());
        for event in EVENTS {
            assert_eq!(s["hooks"][event][0]["hooks"][0]["command"], CMD);
            assert_eq!(s["hooks"][event][0]["hooks"][0]["type"], "command");
        }
    }

    #[test]
    fn second_merge_changes_nothing() {
        let mut s = json!({});
        merge_hooks(&mut s, CMD).unwrap();
        let before = s.clone();
        assert!(!merge_hooks(&mut s, CMD).unwrap());
        assert_eq!(s, before);
    }

    #[test]
    fn keeps_unrelated_settings_and_other_hooks() {
        let mut s = json!({
            "permissions": {"allow": ["Bash(ls)"]},
            "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [
                {"type": "command", "command": "./guard.sh"}]}]}
        });
        merge_hooks(&mut s, CMD).unwrap();
        assert_eq!(s["permissions"]["allow"][0], "Bash(ls)");
        let pre = s["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 2);
        assert_eq!(pre[0]["hooks"][0]["command"], "./guard.sh");
    }

    #[test]
    fn a_moved_binary_updates_the_existing_entry() {
        let mut s = json!({});
        merge_hooks(&mut s, CMD).unwrap();
        assert!(merge_hooks(&mut s, "'/new/wid' record").unwrap());
        assert_eq!(s["hooks"]["Stop"].as_array().unwrap().len(), 1);
        assert_eq!(
            s["hooks"]["Stop"][0]["hooks"][0]["command"],
            "'/new/wid' record"
        );
    }

    #[test]
    fn unexpected_shapes_are_errors_not_overwritten() {
        assert!(merge_hooks(&mut json!({"hooks": []}), CMD).is_err());
        assert!(merge_hooks(&mut json!({"hooks": {"Stop": {}}}), CMD).is_err());
    }

    #[test]
    fn recognises_only_its_own_commands() {
        assert!(is_ours("'/a b/wid' record"));
        assert!(is_ours("wid record"));
        assert!(!is_ours("./guard.sh"));
        assert!(!is_ours("other-tool record"));
    }

    #[test]
    fn command_path_reverses_quoting() {
        let exe = Path::new("/it's a/wid");
        assert_eq!(command_path(&hook_command(exe)).unwrap(), exe);
        assert_eq!(command_path("wid record").unwrap(), Path::new("wid"));
        assert!(command_path("./guard.sh").is_none());
    }

    #[test]
    fn command_quotes_awkward_paths() {
        assert_eq!(hook_command(Path::new("/a b/wid")), "'/a b/wid' record");
        assert!(is_ours(&hook_command(Path::new("/it's/wid"))));
    }

    #[test]
    fn gitignore_entry_is_added_once() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(".gitignore");
        fs::write(&p, "target").unwrap();
        assert!(ensure_ignored(&p).unwrap());
        assert!(!ensure_ignored(&p).unwrap());
        assert_eq!(fs::read_to_string(&p).unwrap(), "target\n.wid/\n");
    }
}
