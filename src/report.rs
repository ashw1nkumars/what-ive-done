use std::collections::BTreeMap;

use serde_json::Value;

use crate::actions::{percentile, squash, Action, Outcome};
use crate::event::Event;
use crate::store::SessionSummary;
use crate::timefmt;

/// Left-aligned columns separated by two spaces; the last column is not padded.
pub fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = header.iter().map(|h| h.len()).collect();
    for row in rows {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.chars().count());
        }
    }
    let line = |cells: Vec<&str>| {
        let last = cells.len() - 1;
        let parts: Vec<String> = cells
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if i == last {
                    (*c).to_owned()
                } else {
                    format!("{c:<w$}", w = widths[i])
                }
            })
            .collect();
        format!("{}\n", parts.join("  ").trim_end())
    };
    let mut out = line(header.to_vec());
    for row in rows {
        out.push_str(&line(row.iter().map(String::as_str).collect()));
    }
    out
}

pub fn sessions(list: &[SessionSummary]) -> String {
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|s| {
            vec![
                s.id.clone(),
                timefmt::datetime(s.first_ms),
                timefmt::duration(s.last_ms - s.first_ms),
                s.events.to_string(),
                s.tool_calls.to_string(),
            ]
        })
        .collect();
    table(
        &["SESSION", "STARTED (UTC)", "DURATION", "EVENTS", "TOOLS"],
        &rows,
    )
}

pub fn timeline(events: &[Event]) -> String {
    events
        .iter()
        .map(|e| {
            let line = format!("{}  {:<18}  {}", timefmt::clock(e.ts_ms), e.name, detail(e));
            format!("{}\n", line.trim_end())
        })
        .collect()
}

/// The most telling field of an event, for one-line views.
fn detail(e: &Event) -> String {
    let p = e.payload_json();
    let text = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("");
    match e.name.as_str() {
        "PreToolUse" | "PostToolUse" | "PostToolUseFailure" | "PermissionRequest"
        | "PermissionDenied" => format!(
            "{} {}",
            e.tool_name.as_deref().unwrap_or("?"),
            crate::actions::summarize(&p["tool_input"])
        ),
        "UserPromptSubmit" => squash(text("prompt"), 70),
        "Notification" => squash(text("message"), 70),
        "Stop" | "StopFailure" | "SubagentStop" => squash(text("last_assistant_message"), 70),
        "SessionStart" => text("source").to_owned(),
        "SessionEnd" => text("reason").to_owned(),
        "SubagentStart" => text("agent_type").to_owned(),
        _ => String::new(),
    }
}

pub fn actions(list: &[Action]) -> String {
    let rows: Vec<Vec<String>> = list
        .iter()
        .map(|a| {
            vec![
                timefmt::clock(a.start_ms),
                a.tool.clone(),
                a.duration_ms
                    .map(timefmt::duration)
                    .unwrap_or_else(|| "-".into()),
                a.outcome.label().to_owned(),
                a.input.clone(),
                a.result.clone(),
            ]
        })
        .collect();
    table(
        &["TIME", "TOOL", "TOOK", "OUTCOME", "INPUT", "RESULT"],
        &rows,
    )
}

/// Per-tool counts. Failure rate is failed or interrupted calls over all calls.
pub fn stats(list: &[Action]) -> String {
    let mut by_tool: BTreeMap<&str, Vec<&Action>> = BTreeMap::new();
    for a in list {
        by_tool.entry(&a.tool).or_default().push(a);
    }
    let rows: Vec<Vec<String>> = by_tool
        .iter()
        .map(|(tool, acts)| {
            let failed = acts
                .iter()
                .filter(|a| matches!(a.outcome, Outcome::Failed | Outcome::Interrupted))
                .count();
            let mut durations: Vec<i64> = acts.iter().filter_map(|a| a.duration_ms).collect();
            durations.sort_unstable();
            let show = |v: Option<i64>| v.map(timefmt::duration).unwrap_or_else(|| "-".into());
            vec![
                (*tool).to_owned(),
                acts.len().to_string(),
                failed.to_string(),
                format!("{:.1}%", 100.0 * failed as f64 / acts.len() as f64),
                show(median(&durations)),
                show(percentile(&durations, 95.0)),
            ]
        })
        .collect();
    table(
        &["TOOL", "CALLS", "FAILED", "FAIL%", "MEDIAN", "P95"],
        &rows,
    )
}

fn median(sorted: &[i64]) -> Option<i64> {
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(tool: &str, outcome: Outcome, ms: Option<i64>) -> Action {
        Action {
            tool: tool.into(),
            tool_use_id: None,
            agent_id: None,
            start_ms: 0,
            duration_ms: ms,
            outcome,
            input: String::new(),
            result: String::new(),
        }
    }

    #[test]
    fn table_aligns_columns() {
        let t = table(&["A", "BB"], &[vec!["xxx".into(), "1".into()]]);
        assert_eq!(t, "A    BB\nxxx  1\n");
    }

    #[test]
    fn stats_counts_failures_and_percentiles() {
        let list = [
            act("Bash", Outcome::Ok, Some(100)),
            act("Bash", Outcome::Failed, Some(300)),
            act("Bash", Outcome::Ok, Some(200)),
            act("Bash", Outcome::Denied, None),
            act("Read", Outcome::Ok, Some(10)),
        ];
        let out = stats(&list);
        let bash = out.lines().find(|l| l.starts_with("Bash")).unwrap();
        let cols: Vec<&str> = bash.split_whitespace().collect();
        assert_eq!(cols, ["Bash", "4", "1", "25.0%", "200ms", "300ms"]);
        assert!(out
            .lines()
            .any(|l| l.starts_with("Read") && l.contains("0.0%")));
    }

    #[test]
    fn median_of_an_even_count_averages_the_middle() {
        assert_eq!(median(&[10, 20, 30, 40]), Some(25));
        assert_eq!(median(&[]), None);
    }
}
