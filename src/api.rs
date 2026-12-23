//! The JSON API behind `wid serve`. Pure functions over a read-only store.

use serde_json::{json, Value};

use crate::actions::{self, Action, Outcome};
use crate::event::Event;
use crate::store::Store;
use crate::{report, stats};

#[derive(Debug)]
pub enum ApiError {
    NotFound(String),
    BadRequest(String),
    Internal(String),
}

impl From<Box<dyn std::error::Error>> for ApiError {
    fn from(e: Box<dyn std::error::Error>) -> Self {
        ApiError::Internal(e.to_string())
    }
}

const DEFAULT_LIMIT: i64 = 200;
const MAX_LIMIT: i64 = 1000;
const SLOWEST: usize = 10;

/// Answer `GET <path>?<query>` for any `/api/...` path.
pub fn get(store: &Store, path: &str, query: &str) -> Result<Value, ApiError> {
    let segments: Vec<String> = path
        .trim_matches('/')
        .split('/')
        .map(percent_decode)
        .collect();
    let parts: Vec<&str> = segments.iter().map(String::as_str).collect();
    match parts.as_slice() {
        ["api", "sessions"] => sessions(store),
        ["api", "sessions", id, "events"] => events(store, id, query),
        ["api", "sessions", id, "actions"] => {
            let session = resolve(store, id)?;
            let list = actions::pair(&store.session_events(&session)?);
            Ok(
                json!({"session": session, "actions": list.iter().map(Action::to_json).collect::<Vec<_>>()}),
            )
        }
        ["api", "sessions", id, "actions", tool_use_id] => action_detail(store, id, tool_use_id),
        ["api", "sessions", id, "stats"] => session_stats(store, id),
        _ => Err(ApiError::NotFound(format!("no route for {path}"))),
    }
}

fn resolve(store: &Store, key: &str) -> Result<String, ApiError> {
    store
        .resolve_session(key)
        .map_err(|e| ApiError::NotFound(e.to_string()))
}

fn sessions(store: &Store) -> Result<Value, ApiError> {
    let mut out = Vec::new();
    for s in store.sessions()? {
        let events = store.session_events(&s.id)?;
        let acts = actions::pair(&events);
        let failed = acts
            .iter()
            .filter(|a| matches!(a.outcome, Outcome::Failed | Outcome::Interrupted))
            .count();
        let prompt = events
            .iter()
            .find(|e| e.name == "UserPromptSubmit")
            .map(|e| actions::squash(e.payload_json()["prompt"].as_str().unwrap_or(""), 140));
        out.push(json!({
            "id": s.id,
            "first_ms": s.first_ms,
            "last_ms": s.last_ms,
            "events": s.events,
            "tool_calls": s.tool_calls,
            "failed": failed,
            "first_prompt": prompt,
            "cwd": events.iter().find_map(|e| e.cwd.clone()),
        }));
    }
    Ok(json!({"sessions": out}))
}

fn events(store: &Store, id: &str, query: &str) -> Result<Value, ApiError> {
    let session = resolve(store, id)?;
    let offset = param_int(query, "offset", 0, 0, i64::MAX)?;
    let limit = param_int(query, "limit", DEFAULT_LIMIT, 1, MAX_LIMIT)?;
    let with_payload = param(query, "payload").is_some_and(|v| v == "1");
    let (total, page) = store.session_events_page(&session, offset, limit)?;
    let rows: Vec<Value> = page
        .iter()
        .enumerate()
        .map(|(i, e)| event_json(e, offset + i as i64, with_payload))
        .collect();
    Ok(
        json!({"session": session, "total": total, "offset": offset, "limit": limit, "events": rows}),
    )
}

fn event_json(e: &Event, index: i64, with_payload: bool) -> Value {
    let mut v = json!({
        "index": index,
        "ts_ms": e.ts_ms,
        "event": e.name,
        "tool_name": e.tool_name,
        "tool_use_id": e.tool_use_id,
        "agent_id": e.agent_id,
        "prompt_id": e.prompt_id,
        "duration_ms": e.duration_ms,
        "label": report::detail(e),
    });
    if with_payload {
        v["payload"] = e.payload_json();
    }
    v
}

/// One action with the raw tool input and result, for a detail panel.
fn action_detail(store: &Store, id: &str, tool_use_id: &str) -> Result<Value, ApiError> {
    let session = resolve(store, id)?;
    let events = store.tool_use_events(&session, tool_use_id)?;
    let action = actions::pair(&events)
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::NotFound(format!("no tool call {tool_use_id}")))?;
    let field = |name: &str, key: &str| {
        events
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.payload_json()[key].clone())
    };
    let tool_input = events
        .iter()
        .map(|e| e.payload_json()["tool_input"].clone())
        .find(|v| !v.is_null())
        .unwrap_or(Value::Null);
    Ok(json!({
        "action": action.to_json(),
        "tool_input": tool_input,
        "tool_response": field("PostToolUse", "tool_response"),
        "error": field("PostToolUseFailure", "error"),
        "denied_reason": field("PermissionDenied", "reason"),
    }))
}

fn session_stats(store: &Store, id: &str) -> Result<Value, ApiError> {
    let session = resolve(store, id)?;
    let events = store.session_events(&session)?;
    let acts = actions::pair(&events);
    let tools: Vec<Value> = stats::by_tool(&acts)
        .iter()
        .map(|s| {
            json!({
                "tool": s.tool, "calls": s.calls, "failed": s.failed,
                "fail_rate": s.fail_rate(), "total_ms": s.total_ms,
                "median_ms": s.median_ms, "p95_ms": s.p95_ms,
            })
        })
        .collect();
    let slowest: Vec<Value> = stats::slowest(&acts, SLOWEST)
        .iter()
        .map(|a| a.to_json())
        .collect();
    let (first, last) = (
        events.first().map_or(0, |e| e.ts_ms),
        events.last().map_or(0, |e| e.ts_ms),
    );
    Ok(json!({
        "session": session,
        "events": events.len(),
        "actions": acts.len(),
        "span_ms": last - first,
        "tools": tools,
        "slowest": slowest,
    }))
}

fn param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query
        .split('&')
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

fn param_int(query: &str, key: &str, default: i64, min: i64, max: i64) -> Result<i64, ApiError> {
    match param(query, key) {
        None => Ok(default),
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|n| (min..=max).contains(n))
            .ok_or_else(|| {
                ApiError::BadRequest(format!("{key} must be an integer from {min} to {max}"))
            }),
    }
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("a%2Fb%20c"), "a/b c");
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[test]
    fn query_params_are_parsed_and_bounded() {
        assert_eq!(param("a=1&b=2", "b"), Some("2"));
        assert_eq!(param("ab=1", "b"), None);
        assert_eq!(param_int("", "limit", 5, 1, 10).unwrap(), 5);
        assert_eq!(param_int("limit=7", "limit", 5, 1, 10).unwrap(), 7);
        assert!(param_int("limit=0", "limit", 5, 1, 10).is_err());
        assert!(param_int("limit=x", "limit", 5, 1, 10).is_err());
    }
}
