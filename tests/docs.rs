use wid::redact::Redactor;

/// The first fenced toml block in the README must stay a valid config.
#[test]
fn readme_config_example_parses() {
    let readme = include_str!("../README.md");
    let block = readme
        .split("```toml\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("README has a toml example");
    let redactor = Redactor::from_toml(block).unwrap();
    assert_eq!(
        redactor.redact_str("see ACME-1234"),
        "see [REDACTED:ticket]"
    );
}
