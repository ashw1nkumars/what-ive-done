mod common;

use common::synthetic_project;
use serde_json::Value;
use wid::api::{self, ApiError};
use wid::store::Store;

fn store() -> Store {
    Store::open_read_only(&synthetic_project().join(".wid/events.db")).unwrap()
}

fn get(path: &str) -> Value {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    api::get(&store(), path, query).unwrap()
}

const SESSION: &str = "synth-0001-acme-api-retry";

#[test]
fn the_synthetic_session_has_a_realistic_shape() {
    let v = get("/api/sessions");
    let s = &v["sessions"][0];
    assert_eq!(s["id"], SESSION);
    assert!(s["events"].as_i64().unwrap() >= 200);
    assert!(s["failed"].as_i64().unwrap() >= 5);
    assert!(s["first_prompt"].as_str().unwrap().contains("retries"));
    assert_eq!(s["cwd"], "/work/acme-api");
}

#[test]
fn events_page_through_the_whole_session() {
    let first = get(&format!("/api/sessions/{SESSION}/events?limit=50"));
    let total = first["total"].as_i64().unwrap();
    assert_eq!(first["events"].as_array().unwrap().len(), 50);
    assert!(first["events"][0]["payload"].is_null());

    let mut seen = 0;
    let mut offset = 0;
    while offset < total {
        let page = get(&format!(
            "/api/sessions/{SESSION}/events?limit=70&offset={offset}"
        ));
        let rows = page["events"].as_array().unwrap();
        assert_eq!(rows[0]["index"], offset);
        seen += rows.len() as i64;
        offset += 70;
    }
    assert_eq!(seen, total);
    let past = get(&format!("/api/sessions/{SESSION}/events?offset={total}"));
    assert!(past["events"].as_array().unwrap().is_empty());
    let full = get(&format!("/api/sessions/{SESSION}/events?limit=1&payload=1"));
    assert_eq!(
        full["events"][0]["payload"]["hook_event_name"],
        "SessionStart"
    );
}

#[test]
fn bad_paging_and_unknown_sessions_are_rejected() {
    let st = store();
    let bad = api::get(
        &st,
        &format!("/api/sessions/{SESSION}/events"),
        "limit=5000",
    );
    assert!(matches!(bad, Err(ApiError::BadRequest(_))));
    let missing = api::get(&st, "/api/sessions/nope/events", "");
    assert!(matches!(missing, Err(ApiError::NotFound(_))));
    let route = api::get(&st, "/api/other", "");
    assert!(matches!(route, Err(ApiError::NotFound(_))));
    // A unique prefix resolves.
    assert_eq!(get("/api/sessions/synth-0001/stats")["session"], SESSION);
}

#[test]
fn actions_list_and_detail_expose_edits_failures_and_denials() {
    let list = get(&format!("/api/sessions/{SESSION}/actions"));
    let acts = list["actions"].as_array().unwrap();
    let find = |pred: &dyn Fn(&Value) -> bool| acts.iter().find(|a| pred(a)).unwrap().clone();

    let edit = find(&|a| a["tool"] == "Edit" && a["outcome"] == "ok");
    let id = edit["tool_use_id"].as_str().unwrap();
    let d = get(&format!("/api/sessions/{SESSION}/actions/{id}"));
    assert!(d["tool_input"]["old_string"].is_string());
    assert!(d["tool_input"]["new_string"].is_string());
    assert_eq!(d["action"]["tool"], "Edit");

    let failed = find(&|a| a["tool"] == "Bash" && a["outcome"] == "failed");
    let id = failed["tool_use_id"].as_str().unwrap();
    let d = get(&format!("/api/sessions/{SESSION}/actions/{id}"));
    assert!(d["error"].as_str().unwrap().starts_with("Exit code"));

    let denied = find(&|a| a["outcome"] == "denied");
    let id = denied["tool_use_id"].as_str().unwrap();
    let d = get(&format!("/api/sessions/{SESSION}/actions/{id}"));
    assert!(d["denied_reason"].is_string());

    let write = find(&|a| a["tool"] == "Write");
    assert!(get(&format!(
        "/api/sessions/{SESSION}/actions/{}",
        write["tool_use_id"].as_str().unwrap()
    ))["tool_input"]["content"]
        .is_string());

    assert!(find(&|a| a["agent_id"].is_string())["tool"].is_string());
}

#[test]
fn stats_cover_every_action_and_list_the_slowest() {
    let acts = get(&format!("/api/sessions/{SESSION}/actions"));
    let n = acts["actions"].as_array().unwrap().len() as i64;
    let v = get(&format!("/api/sessions/{SESSION}/stats"));
    let calls: i64 = v["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["calls"].as_i64().unwrap())
        .sum();
    assert_eq!(calls, n);
    assert_eq!(v["actions"], n);
    let bash = v["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tool"] == "Bash")
        .unwrap();
    assert!(bash["failed"].as_i64().unwrap() >= 3);
    assert!(bash["p95_ms"].as_i64().unwrap() >= bash["median_ms"].as_i64().unwrap());

    let slow = v["slowest"].as_array().unwrap();
    assert_eq!(slow.len(), 10);
    let ds: Vec<i64> = slow
        .iter()
        .map(|a| a["duration_ms"].as_i64().unwrap())
        .collect();
    assert!(ds.windows(2).all(|w| w[0] >= w[1]));
    assert!(v["span_ms"].as_i64().unwrap() > 60_000);
}

#[test]
fn the_seeded_secret_never_appears_in_any_response() {
    // Same assembly as the generator, so the literal is not in the repository.
    let secret = format!("gh{}{}Z", "p_", "q7Lm2".repeat(7));
    let events = get(&format!(
        "/api/sessions/{SESSION}/events?limit=1000&payload=1"
    ));
    assert!(!events.to_string().contains(&secret));
    assert!(events.to_string().contains("[REDACTED:"));
}
