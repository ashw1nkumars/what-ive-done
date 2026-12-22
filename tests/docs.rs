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

/// Every image the README embeds must exist in the repository.
#[test]
fn readme_images_exist() {
    let readme = include_str!("../README.md");
    let images: Vec<&str> = readme
        .match_indices("](docs/img/")
        .map(|(i, _)| readme[i + 2..].split(')').next().unwrap())
        .collect();
    assert!(images.len() >= 3);
    for path in images {
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        assert!(full.is_file(), "missing {path}");
    }
}
