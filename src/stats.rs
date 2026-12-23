use std::collections::BTreeMap;

use crate::actions::{percentile, Action, Outcome};

#[derive(Debug, PartialEq)]
pub struct ToolStats {
    pub tool: String,
    pub calls: usize,
    /// Failed or interrupted calls.
    pub failed: usize,
    /// Sum of known durations.
    pub total_ms: i64,
    pub median_ms: Option<i64>,
    pub p95_ms: Option<i64>,
}

impl ToolStats {
    pub fn fail_rate(&self) -> f64 {
        self.failed as f64 / self.calls as f64
    }
}

/// Per-tool statistics, ordered by tool name.
pub fn by_tool(actions: &[Action]) -> Vec<ToolStats> {
    let mut groups: BTreeMap<&str, Vec<&Action>> = BTreeMap::new();
    for a in actions {
        groups.entry(&a.tool).or_default().push(a);
    }
    groups
        .into_iter()
        .map(|(tool, acts)| {
            let mut durations: Vec<i64> = acts.iter().filter_map(|a| a.duration_ms).collect();
            durations.sort_unstable();
            ToolStats {
                tool: tool.to_owned(),
                calls: acts.len(),
                failed: acts
                    .iter()
                    .filter(|a| matches!(a.outcome, Outcome::Failed | Outcome::Interrupted))
                    .count(),
                total_ms: durations.iter().sum(),
                median_ms: median(&durations),
                p95_ms: percentile(&durations, 95.0),
            }
        })
        .collect()
}

/// The `n` longest actions, slowest first.
pub fn slowest(actions: &[Action], n: usize) -> Vec<&Action> {
    let mut timed: Vec<&Action> = actions.iter().filter(|a| a.duration_ms.is_some()).collect();
    timed.sort_by_key(|a| std::cmp::Reverse(a.duration_ms));
    timed.truncate(n);
    timed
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
    fn groups_counts_failures_and_percentiles() {
        let list = [
            act("Bash", Outcome::Ok, Some(100)),
            act("Bash", Outcome::Failed, Some(300)),
            act("Bash", Outcome::Ok, Some(200)),
            act("Bash", Outcome::Denied, None),
            act("Read", Outcome::Ok, Some(10)),
        ];
        let stats = by_tool(&list);
        assert_eq!(stats.len(), 2);
        let bash = &stats[0];
        assert_eq!((bash.calls, bash.failed, bash.total_ms), (4, 1, 600));
        assert_eq!((bash.median_ms, bash.p95_ms), (Some(200), Some(300)));
        assert!((bash.fail_rate() - 0.25).abs() < 1e-9);
    }

    #[test]
    fn median_of_an_even_count_averages_the_middle() {
        assert_eq!(median(&[10, 20, 30, 40]), Some(25));
        assert_eq!(median(&[]), None);
    }

    #[test]
    fn slowest_orders_descending_and_skips_untimed() {
        let list = [
            act("A", Outcome::Ok, Some(5)),
            act("B", Outcome::Ok, None),
            act("C", Outcome::Ok, Some(50)),
            act("D", Outcome::Ok, Some(20)),
        ];
        let top: Vec<&str> = slowest(&list, 2).iter().map(|a| a.tool.as_str()).collect();
        assert_eq!(top, ["C", "D"]);
    }
}
