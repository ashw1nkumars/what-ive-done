use crate::event::Event;

/// One JSON object per line, payload embedded as an object.
pub fn jsonl(events: &[Event]) -> String {
    events
        .iter()
        .map(|e| format!("{}\n", e.to_json()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_one_parseable_line_per_event() {
        let events = [
            Event::parse(r#"{"session_id":"a","hook_event_name":"Stop"}"#, 1).unwrap(),
            Event::parse(r#"{"session_id":"a","hook_event_name":"SessionEnd"}"#, 2).unwrap(),
        ];
        let out = jsonl(&events);
        let parsed: Vec<serde_json::Value> = out
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1]["event"], "SessionEnd");
    }
}
