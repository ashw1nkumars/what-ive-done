use serde_json::Value;

use crate::actions::{squash, Action};
use crate::event::Event;
use crate::store::SessionSummary;
use crate::{stats, timefmt};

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
pub fn detail(e: &Event) -> String {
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
    let show = |v: Option<i64>| v.map(timefmt::duration).unwrap_or_else(|| "-".into());
    let rows: Vec<Vec<String>> = stats::by_tool(list)
        .iter()
        .map(|s| {
            vec![
                s.tool.clone(),
                s.calls.to_string(),
                s.failed.to_string(),
                format!("{:.1}%", 100.0 * s.fail_rate()),
                show(s.median_ms),
                show(s.p95_ms),
            ]
        })
        .collect();
    table(
        &["TOOL", "CALLS", "FAILED", "FAIL%", "MEDIAN", "P95"],
        &rows,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Outcome;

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
    fn stats_table_formats_rates_and_durations() {
        let list = [
            act("Bash", Outcome::Ok, Some(100)),
            act("Bash", Outcome::Failed, Some(300)),
        ];
        let out = stats(&list);
        let cols: Vec<&str> = out.lines().nth(1).unwrap().split_whitespace().collect();
        assert_eq!(cols, ["Bash", "2", "1", "50.0%", "200ms", "300ms"]);
    }
}
