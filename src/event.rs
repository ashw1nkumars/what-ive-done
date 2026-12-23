use serde_json::Value;

use crate::Result;

/// One recorded hook invocation: extracted columns plus the full payload.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub session_id: String,
    pub name: String,
    pub tool_name: Option<String>,
    pub tool_use_id: Option<String>,
    pub ts_ms: i64,
    pub cwd: Option<String>,
    /// Tool execution time reported by the agent on post-tool events.
    pub duration_ms: Option<i64>,
    /// Set on events that happen inside a subagent.
    pub agent_id: Option<String>,
    /// Groups the events of one user turn.
    pub prompt_id: Option<String>,
    /// The payload as JSON text, already redacted.
    pub payload: String,
}

impl Event {
    pub fn parse(raw: &str, ts_ms: i64) -> Result<Event> {
        Event::from_value(serde_json::from_str(raw)?, ts_ms)
    }

    pub fn from_value(value: Value, ts_ms: i64) -> Result<Event> {
        let name = text(&value, "hook_event_name").ok_or("payload has no hook_event_name")?;
        Ok(Event {
            // Some events can arrive without a session; keep them findable.
            session_id: text(&value, "session_id").unwrap_or_else(|| "unknown".into()),
            name,
            tool_name: text(&value, "tool_name"),
            tool_use_id: text(&value, "tool_use_id"),
            ts_ms,
            cwd: text(&value, "cwd"),
            duration_ms: value
                .get("duration_ms")
                .and_then(Value::as_f64)
                .map(|d| d.round() as i64),
            agent_id: text(&value, "agent_id"),
            prompt_id: text(&value, "prompt_id"),
            payload: value.to_string(),
        })
    }

    /// Flat JSON view used by export and the web timeline.
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "session_id": self.session_id,
            "event": self.name,
            "tool_name": self.tool_name,
            "tool_use_id": self.tool_use_id,
            "ts_ms": self.ts_ms,
            "cwd": self.cwd,
            "duration_ms": self.duration_ms,
            "agent_id": self.agent_id,
            "prompt_id": self.prompt_id,
            "payload": self.payload_json(),
        })
    }

    pub fn payload_json(&self) -> Value {
        serde_json::from_str(&self.payload).unwrap_or(Value::Null)
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_columns_from_a_tool_event() {
        let raw = r#"{"session_id":"s1","hook_event_name":"PreToolUse","tool_name":"Bash",
            "tool_use_id":"toolu_1","cwd":"/work/app","tool_input":{"command":"ls"}}"#;
        let e = Event::parse(raw, 42).unwrap();
        assert_eq!(e.session_id, "s1");
        assert_eq!(e.name, "PreToolUse");
        assert_eq!(e.tool_name.as_deref(), Some("Bash"));
        assert_eq!(e.tool_use_id.as_deref(), Some("toolu_1"));
        assert_eq!(e.cwd.as_deref(), Some("/work/app"));
        assert_eq!(e.ts_ms, 42);
        assert_eq!(e.duration_ms, None);
        assert!(e.agent_id.is_none() && e.prompt_id.is_none());
        assert_eq!(e.payload_json()["tool_input"]["command"], "ls");
    }

    #[test]
    fn json_view_embeds_the_payload_as_an_object() {
        let e = Event::parse(r#"{"session_id":"s","hook_event_name":"Stop","x":1}"#, 5).unwrap();
        let v = e.to_json();
        assert_eq!(v["event"], "Stop");
        assert_eq!(v["ts_ms"], 5);
        assert_eq!(v["payload"]["x"], 1);
        assert!(v["tool_name"].is_null());
    }

    #[test]
    fn reads_the_reported_duration() {
        let raw = r#"{"session_id":"s","hook_event_name":"PostToolUse","duration_ms":12}"#;
        assert_eq!(Event::parse(raw, 1).unwrap().duration_ms, Some(12));
    }

    #[test]
    fn reads_agent_and_prompt_ids() {
        let raw =
            r#"{"session_id":"s","hook_event_name":"PreToolUse","agent_id":"a1","prompt_id":"p1"}"#;
        let e = Event::parse(raw, 1).unwrap();
        assert_eq!(e.agent_id.as_deref(), Some("a1"));
        assert_eq!(e.prompt_id.as_deref(), Some("p1"));
    }

    #[test]
    fn missing_session_falls_back_to_unknown() {
        let e = Event::parse(r#"{"hook_event_name":"Notification"}"#, 1).unwrap();
        assert_eq!(e.session_id, "unknown");
        assert!(e.tool_name.is_none());
    }

    #[test]
    fn rejects_payloads_without_an_event_name() {
        assert!(Event::parse(r#"{"session_id":"s"}"#, 1).is_err());
        assert!(Event::parse("not json", 1).is_err());
    }
}
