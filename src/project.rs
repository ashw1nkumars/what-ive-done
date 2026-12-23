use std::path::{Path, PathBuf};

pub const DIR_NAME: &str = ".wid";
pub const DB_NAME: &str = "events.db";

/// Nearest `.wid` directory at or above `start`.
pub fn find_wid_dir(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|p| p.join(DIR_NAME))
        .find(|p| p.is_dir())
}

/// Locate the data directory for a hook run: the project dir the agent exports,
/// then the payload's cwd, then the process cwd.
pub fn locate_for_hook(payload_cwd: Option<&str>) -> Option<PathBuf> {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("CLAUDE_PROJECT_DIR") {
        starts.push(dir.into());
    }
    if let Some(cwd) = payload_cwd {
        starts.push(cwd.into());
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    starts.iter().find_map(|s| find_wid_dir(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_directory_in_an_ancestor() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join(".wid")).unwrap();
        std::fs::create_dir_all(root.path().join("a/b")).unwrap();
        let found = find_wid_dir(&root.path().join("a/b")).unwrap();
        assert_eq!(found, root.path().join(".wid"));
    }

    #[test]
    fn returns_none_when_absent() {
        let root = tempfile::tempdir().unwrap();
        assert!(find_wid_dir(root.path()).is_none());
    }
}
