use std::collections::HashMap;

use serde_json::Value;

use crate::event::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Failed,
    Interrupted,
    Denied,
    /// Started but no result was recorded (still running, or the session ended).
    Pending,
}

impl Action {
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "tool": self.tool,
            "tool_use_id": self.tool_use_id,
            "agent_id": self.agent_id,
            "start_ms": self.start_ms,
            "duration_ms": self.duration_ms,
            "outcome": self.outcome.label(),
            "input": self.input,
            "result": self.result,
        })
    }
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Failed => "failed",
            Outcome::Interrupted => "interrupted",
            Outcome::Denied => "denied",
            Outcome::Pending => "pending",
        }
    }
}

/// One tool call: a start event joined with its finish event.
#[derive(Debug, Clone)]
pub struct Action {
    pub tool: String,
    pub tool_use_id: Option<String>,
    pub agent_id: Option<String>,
    pub start_ms: i64,
    pub duration_ms: Option<i64>,
    pub outcome: Outcome,
    pub input: String,
    pub result: String,
}

/// Join tool start and finish events of one session, in start order.
pub fn pair(events: &[Event]) -> Vec<Action> {
    let mut actions: Vec<Action> = Vec::new();
    let mut open: HashMap<&str, usize> = HashMap::new();
    for e in events {
        let payload = e.payload_json();
        let input = summarize(&payload["tool_input"]);
        if e.name == "PreToolUse" {
            if let Some(id) = &e.tool_use_id {
                open.insert(id, actions.len());
            }
            actions.push(Action {
                tool: tool_of(e),
                tool_use_id: e.tool_use_id.clone(),
                agent_id: e.agent_id.clone(),
                start_ms: e.ts_ms,
                duration_ms: None,
                outcome: Outcome::Pending,
                input,
                result: String::new(),
            });
            continue;
        }
        if !matches!(
            e.name.as_str(),
            "PostToolUse" | "PostToolUseFailure" | "PermissionDenied"
        ) {
            continue;
        }
        let started = e.tool_use_id.as_deref().and_then(|id| open.remove(id));
        let idx = started.unwrap_or_else(|| {
            actions.push(Action {
                tool: tool_of(e),
                tool_use_id: e.tool_use_id.clone(),
                agent_id: e.agent_id.clone(),
                start_ms: e.ts_ms,
                duration_ms: None,
                outcome: Outcome::Pending,
                input,
                result: String::new(),
            });
            actions.len() - 1
        });
        let a = &mut actions[idx];
        (a.outcome, a.result) = match e.name.as_str() {
            "PostToolUse" if payload["tool_response"]["interrupted"] == true => (
                Outcome::Interrupted,
                summarize_response(&payload["tool_response"]),
            ),
            "PostToolUse" => (Outcome::Ok, summarize_response(&payload["tool_response"])),
            "PermissionDenied" => (Outcome::Denied, summarize(&payload["reason"])),
            _ if payload["is_interrupt"] == true => {
                (Outcome::Interrupted, first_line(&payload["error"]))
            }
            _ => (Outcome::Failed, first_line(&payload["error"])),
        };
        if e.name != "PermissionDenied" {
            a.duration_ms = e
                .duration_ms
                .or(started.map(|_| (e.ts_ms - a.start_ms).max(0)));
        }
    }
    actions
}

fn tool_of(e: &Event) -> String {
    e.tool_name.clone().unwrap_or_else(|| "?".into())
}

const MAX_LEN: usize = 60;

/// One-line, length-limited view of a tool input or other JSON value.
pub fn summarize(v: &Value) -> String {
    const KEYS: [&str; 8] = [
        "command",
        "file_path",
        "path",
        "pattern",
        "url",
        "query",
        "description",
        "prompt",
    ];
    let text = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Object(o) => KEYS
            .iter()
            .find_map(|k| o.get(*k).and_then(Value::as_str))
            .map(str::to_owned)
            .unwrap_or_else(|| v.to_string()),
        other => other.to_string(),
    };
    squash(&text, MAX_LEN)
}

fn summarize_response(v: &Value) -> String {
    if let Some(c) = v.pointer("/file/content").and_then(Value::as_str) {
        return squash(c, MAX_LEN);
    }
    if let Value::Object(o) = v {
        for k in [
            "stdout", "stderr", "output", "content", "filePath", "message",
        ] {
            if let Some(s) = o.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                return squash(s, MAX_LEN);
            }
        }
    }
    summarize(v)
}

fn first_line(v: &Value) -> String {
    squash(
        v.as_str().and_then(|s| s.lines().next()).unwrap_or(""),
        MAX_LEN,
    )
}

/// Collapse whitespace and cut to `max` characters.
pub fn squash(s: &str, max: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max.saturating_sub(3)).collect();
    format!("{cut}...")
}

/// Nearest-rank percentile of an ascending slice.
pub fn percentile(sorted: &[i64], p: f64) -> Option<i64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = ((p / 100.0) * sorted.len() as f64).ceil().max(1.0) as usize;
    Some(sorted[rank.min(sorted.len()) - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ev(name: &str, ts: i64, id: Option<&str>, extra: Value) -> Event {
        let mut p = json!({"session_id": "s", "hook_event_name": name, "tool_name": "Bash"});
        if let Some(id) = id {
            p["tool_use_id"] = json!(id);
        }
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        Event::from_value(p, ts).unwrap()
    }

    #[test]
    fn pairs_start_and_finish_by_tool_use_id() {
        let events = [
            ev(
                "PreToolUse",
                100,
                Some("a"),
                json!({"tool_input": {"command": "ls -la"}}),
            ),
            ev(
                "PreToolUse",
                110,
                Some("b"),
                json!({"tool_input": {"command": "pwd"}}),
            ),
            ev(
                "PostToolUse",
                150,
                Some("b"),
                json!({"tool_response": {"stdout": "/x\n"}}),
            ),
            ev(
                "PostToolUse",
                400,
                Some("a"),
                json!({"tool_response": "done"}),
            ),
        ];
        let acts = pair(&events);
        assert_eq!(acts.len(), 2);
        assert_eq!(
            (acts[0].input.as_str(), acts[0].duration_ms),
            ("ls -la", Some(300))
        );
        assert_eq!(acts[0].result, "done");
        assert_eq!(
            (acts[1].input.as_str(), acts[1].duration_ms),
            ("pwd", Some(40))
        );
        assert_eq!(acts[1].result, "/x");
    }

    #[test]
    fn reported_duration_wins_over_clock_difference() {
        let events = [
            ev("PreToolUse", 0, Some("a"), json!({})),
            ev("PostToolUse", 900, Some("a"), json!({"duration_ms": 12})),
        ];
        assert_eq!(pair(&events)[0].duration_ms, Some(12));
    }

    #[test]
    fn failure_interrupt_denied_and_pending_outcomes() {
        let events = [
            ev("PreToolUse", 0, Some("f"), json!({})),
            ev(
                "PostToolUseFailure",
                5,
                Some("f"),
                json!({"error": "Exit code 1\nboom"}),
            ),
            ev("PreToolUse", 6, Some("i"), json!({})),
            ev(
                "PostToolUseFailure",
                9,
                Some("i"),
                json!({"error": "aborted", "is_interrupt": true}),
            ),
            ev("PreToolUse", 10, Some("d"), json!({})),
            ev("PermissionDenied", 11, Some("d"), json!({"reason": "nope"})),
            ev("PreToolUse", 12, Some("p"), json!({})),
        ];
        let acts = pair(&events);
        let got: Vec<_> = acts.iter().map(|a| a.outcome).collect();
        assert_eq!(
            got,
            [
                Outcome::Failed,
                Outcome::Interrupted,
                Outcome::Denied,
                Outcome::Pending
            ]
        );
        assert_eq!(acts[0].result, "Exit code 1");
        assert_eq!(acts[2].result, "nope");
        assert_eq!(acts[2].duration_ms, None);
    }

    #[test]
    fn bash_responses_use_stdout_then_stderr_and_flag_interrupts() {
        let events = [
            ev("PreToolUse", 0, Some("a"), json!({})),
            ev(
                "PostToolUse",
                5,
                Some("a"),
                json!({"tool_response": {"stdout": "", "stderr": "warn: x", "interrupted": false, "isImage": false}}),
            ),
            ev("PreToolUse", 6, Some("b"), json!({})),
            ev(
                "PostToolUse",
                9,
                Some("b"),
                json!({"tool_response": {"stdout": "partial", "stderr": "", "interrupted": true}}),
            ),
        ];
        let acts = pair(&events);
        assert_eq!(
            (acts[0].outcome, acts[0].result.as_str()),
            (Outcome::Ok, "warn: x")
        );
        assert_eq!(
            (acts[1].outcome, acts[1].result.as_str()),
            (Outcome::Interrupted, "partial")
        );
    }

    #[test]
    fn actions_carry_tool_use_and_agent_ids() {
        let events = [ev("PreToolUse", 0, Some("a"), json!({"agent_id": "ag1"}))];
        let acts = pair(&events);
        assert_eq!(acts[0].tool_use_id.as_deref(), Some("a"));
        assert_eq!(acts[0].agent_id.as_deref(), Some("ag1"));
    }

    #[test]
    fn a_finish_without_a_start_still_shows_up() {
        let events = [ev("PostToolUse", 50, Some("x"), json!({"duration_ms": 7}))];
        let acts = pair(&events);
        assert_eq!(acts.len(), 1);
        assert_eq!(acts[0].duration_ms, Some(7));
    }

    #[test]
    fn summaries_are_one_line_and_bounded() {
        let long = format!("echo {}\nsecond line", "x".repeat(200));
        let s = summarize(&json!({"command": long}));
        assert_eq!(s.chars().count(), MAX_LEN);
        assert!(s.ends_with("..."));
        assert!(!s.contains('\n'));
        assert_eq!(summarize(&json!({"odd": 1})), r#"{"odd":1}"#);
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let v: Vec<i64> = (1..=100).collect();
        assert_eq!(percentile(&v, 50.0), Some(50));
        assert_eq!(percentile(&v, 95.0), Some(95));
        assert_eq!(percentile(&[7], 95.0), Some(7));
        assert_eq!(percentile(&[], 50.0), None);
    }
}
