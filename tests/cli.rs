use std::process::Command;

fn wid() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wid"))
}

#[test]
fn version_flag_prints_crate_version() {
    let out = wid().arg("--version").output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.trim(), format!("wid {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn unknown_flag_is_rejected() {
    let out = wid().arg("--no-such-flag").output().unwrap();
    assert!(!out.status.success());
}
