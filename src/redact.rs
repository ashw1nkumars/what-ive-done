use std::path::Path;

use regex::{Captures, Regex};
use serde_json::Value;

use crate::Result;

/// Token formats with a recognisable shape. The label ends up in the marker.
const TOKEN_RULES: [(&str, &str); 8] = [
    ("aws-key", r"\b(?:AKIA|ASIA|AGPA|AIDA|AROA)[A-Z0-9]{16}\b"),
    ("google-api-key", r"\bAIza[0-9A-Za-z_-]{35}\b"),
    (
        "github-token",
        r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{22,})\b",
    ),
    ("slack-token", r"\bxox[abprs]-[A-Za-z0-9-]{10,}"),
    (
        "jwt",
        r"\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]*",
    ),
    (
        "private-key",
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)",
    ),
    ("api-key", r"\bsk-[A-Za-z0-9_-]{20,}"),
    ("password-url", r"://[^\s/:@]+:[^\s/@]{3,}@"),
];

/// `NAME=value` where NAME looks like it holds a secret.
const ASSIGNMENT: &str = r#"(?i)(\b[A-Za-z0-9_.-]*(?:secret|token|passw(?:or)?d|api[_-]?key|access[_-]?key|private[_-]?key|credential|authorization)[A-Za-z0-9_.-]*=)("[^"]*"|'[^']*'|[^\s"'&;,]+)"#;

/// JSON object keys whose string values are secrets whatever they look like.
const SECRET_KEY: &str = r"(?i)(^|[_-])(secret|token|password|passwd|api[_-]?key|apikey|private[_-]?key|credentials?|authorization)($|[_-])";

const VALUE_MARKER: &str = "[REDACTED:secret-value]";

pub struct Redactor {
    enabled: bool,
    rules: Vec<(String, Regex)>,
    assignment: Regex,
    secret_key: Regex,
}

impl Redactor {
    /// Built-in rules plus any extra patterns from `.wid/config.toml`.
    pub fn from_config(path: &Path) -> Result<Redactor> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.into()),
        };
        Redactor::from_toml(&text)
    }

    pub fn from_toml(text: &str) -> Result<Redactor> {
        let config: toml::Table = text.parse()?;
        let section = config.get("redaction").and_then(toml::Value::as_table);
        let enabled = section
            .and_then(|s| s.get("enabled"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(true);
        let mut redactor = Redactor::builtin();
        redactor.enabled = enabled;
        let extra = section
            .and_then(|s| s.get("pattern"))
            .and_then(toml::Value::as_array);
        for entry in extra.into_iter().flatten() {
            let field = |k: &str| entry.get(k).and_then(toml::Value::as_str);
            let (Some(name), Some(pattern)) = (field("name"), field("regex")) else {
                return Err("each [[redaction.pattern]] needs a name and a regex".into());
            };
            let re = Regex::new(pattern).map_err(|e| format!("pattern \"{name}\": {e}"))?;
            redactor.rules.push((name.to_owned(), re));
        }
        Ok(redactor)
    }

    pub fn builtin() -> Redactor {
        Redactor {
            enabled: true,
            rules: TOKEN_RULES
                .iter()
                .map(|(label, re)| ((*label).to_owned(), Regex::new(re).expect("built-in rule")))
                .collect(),
            assignment: Regex::new(ASSIGNMENT).expect("built-in rule"),
            secret_key: Regex::new(SECRET_KEY).expect("built-in rule"),
        }
    }

    /// Redact every string in a payload in place.
    pub fn apply(&self, value: &mut Value) {
        if !self.enabled {
            return;
        }
        match value {
            Value::String(s) => *s = self.redact_str(s),
            Value::Array(items) => items.iter_mut().for_each(|v| self.apply(v)),
            Value::Object(map) => {
                for (key, v) in map.iter_mut() {
                    match v {
                        Value::String(s) if !s.is_empty() && self.secret_key.is_match(key) => {
                            *s = VALUE_MARKER.to_owned();
                        }
                        _ => self.apply(v),
                    }
                }
            }
            _ => {}
        }
    }

    pub fn redact_str(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (label, re) in &self.rules {
            if re.is_match(&out) {
                let marker = if label == "password-url" {
                    "://[REDACTED:url-credentials]@".to_owned()
                } else {
                    format!("[REDACTED:{label}]")
                };
                out = re.replace_all(&out, regex::NoExpand(&marker)).into_owned();
            }
        }
        let bearer = &*BEARER;
        if bearer.is_match(&out) {
            out = bearer
                .replace_all(&out, "${1}[REDACTED:bearer-token]")
                .into_owned();
        }
        if self.assignment.is_match(&out) {
            out = self
                .assignment
                .replace_all(&out, |c: &Captures| {
                    if c[2].contains("[REDACTED:") {
                        c[0].to_owned()
                    } else {
                        format!("{}{VALUE_MARKER}", &c[1])
                    }
                })
                .into_owned();
        }
        out
    }
}

static BEARER: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
    Regex::new(r"(?i)(\bbearer\s+)[A-Za-z0-9._~+/=-]{8,}").expect("built-in rule")
});

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Fake secrets are assembled from pieces so no token-shaped literal is committed.
    fn gh() -> String {
        format!("gh{}_{}", "p", "x".repeat(36))
    }
    fn aws() -> String {
        format!("AK{}{}", "IA", "A".repeat(16))
    }
    fn slack() -> String {
        format!("xo{}-{}", "xb", "1234567890-abcdef")
    }
    fn jwt() -> String {
        format!(
            "eyJ{}.eyJ{}.{}",
            "a".repeat(10),
            "b".repeat(10),
            "c".repeat(12)
        )
    }

    fn redact(s: &str) -> String {
        Redactor::builtin().redact_str(s)
    }

    #[test]
    fn token_formats_get_typed_markers() {
        assert_eq!(
            redact(&format!("clone {}", gh())),
            "clone [REDACTED:github-token]"
        );
        assert_eq!(redact(&aws()), "[REDACTED:aws-key]");
        assert_eq!(redact(&slack()), "[REDACTED:slack-token]");
        assert_eq!(redact(&format!("jwt={}", jwt())), "jwt=[REDACTED:jwt]");
        let key = format!("sk{}{}", "-", "q".repeat(30));
        assert_eq!(
            redact(&format!("use {key} now")),
            "use [REDACTED:api-key] now"
        );
    }

    #[test]
    fn private_key_blocks_are_removed_whole() {
        let begin = format!("-----BEGIN {} KEY-----", "RSA PRIVATE");
        let end = format!("-----END {} KEY-----", "RSA PRIVATE");
        let text = format!("before\n{begin}\nMIIBabc\ndef==\n{end}\nafter");
        assert_eq!(redact(&text), "before\n[REDACTED:private-key]\nafter");
        let truncated = format!("{begin}\nMIIBabc");
        assert_eq!(redact(&truncated), "[REDACTED:private-key]");
    }

    #[test]
    fn bearer_headers_keep_the_scheme() {
        let h = format!("Authorization: Bearer {}", "t".repeat(24));
        assert_eq!(redact(&h), "Authorization: Bearer [REDACTED:bearer-token]");
    }

    #[test]
    fn secret_looking_names_lose_their_values() {
        assert_eq!(redact("API_KEY=abc123"), "API_KEY=[REDACTED:secret-value]");
        assert_eq!(
            redact("export DB_PASSWORD='hunter two' && run"),
            "export DB_PASSWORD=[REDACTED:secret-value] && run"
        );
        assert_eq!(
            redact("curl -H x GITHUB_TOKEN=abc&other=1"),
            "curl -H x GITHUB_TOKEN=[REDACTED:secret-value]&other=1"
        );
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        for s in [
            "author=ashwin",
            "PATH=/usr/bin",
            "cargo test --all",
            "tokens: 12",
            "ask-me",
        ] {
            assert_eq!(redact(s), s);
        }
    }

    #[test]
    fn typed_markers_are_not_overwritten_by_the_assignment_rule() {
        let text = format!("GITHUB_TOKEN={}", gh());
        assert_eq!(redact(&text), "GITHUB_TOKEN=[REDACTED:github-token]");
    }

    #[test]
    fn url_credentials_are_removed() {
        assert_eq!(
            redact("git clone https://bob:s3cretpw@example.com/r.git"),
            "git clone https://[REDACTED:url-credentials]@example.com/r.git"
        );
    }

    #[test]
    fn redaction_is_idempotent() {
        let once = redact(&format!("{} API_KEY=zzz Bearer {}", gh(), "k".repeat(20)));
        assert_eq!(redact(&once), once);
    }

    #[test]
    fn applies_through_nested_json_and_secret_keys() {
        let mut v = json!({
            "tool_input": {"command": format!("echo {}", gh()), "env": {"api_key": "plain-looking"}},
            "list": [format!("Bearer {}", "z".repeat(20)), 5, null],
            "tool_name": "Bash"
        });
        Redactor::builtin().apply(&mut v);
        assert_eq!(v["tool_input"]["command"], "echo [REDACTED:github-token]");
        assert_eq!(v["tool_input"]["env"]["api_key"], VALUE_MARKER);
        assert_eq!(v["list"][0], "Bearer [REDACTED:bearer-token]");
        assert_eq!(v["tool_name"], "Bash");
    }

    #[test]
    fn config_adds_patterns_and_can_disable() {
        let cfg = "[[redaction.pattern]]\nname = \"ticket\"\nregex = \"ACME-[0-9]{4}\"\n";
        let r = Redactor::from_toml(cfg).unwrap();
        assert_eq!(r.redact_str("see ACME-1234"), "see [REDACTED:ticket]");
        assert_eq!(r.redact_str(&aws()), "[REDACTED:aws-key]");

        let off = Redactor::from_toml("[redaction]\nenabled = false\n").unwrap();
        let mut v = json!({"a": aws()});
        off.apply(&mut v);
        assert_eq!(v["a"], aws());
    }

    #[test]
    fn bad_config_is_an_error() {
        assert!(
            Redactor::from_toml("[[redaction.pattern]]\nname = \"x\"\nregex = \"(\"\n").is_err()
        );
        assert!(Redactor::from_toml("[[redaction.pattern]]\nname = \"x\"\n").is_err());
        assert!(Redactor::from_toml("not = [toml").is_err());
    }
}
