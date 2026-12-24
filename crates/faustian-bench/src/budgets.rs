//! Gate values from plan/09 §3 (the G2 gates, Mac column), keyed by budget row and metric id.
//! A metric passes when its p95 is at or under the gate. Rows with several numbers
//! (B7, B10, B16) are split by metric id.

/// (budget, metric id or "*", gate)
const GATES: &[(&str, &str, f64)] = &[
    ("B1", "*", 300.0),
    ("B2", "*", 500.0),
    ("B3", "*", 600.0),
    ("B4a", "*", 2.0),
    ("B4b", "*", 10.0),
    ("B4c", "*", 18.7),
    ("B5a", "*", 2.0),
    ("B5b", "*", 10.0),
    ("B5c", "*", 18.7),
    ("B6", "*", 16.0),
    ("B7", "dropped_frames", 0.0),
    ("B7", "frame_cpu_ms", 4.0),
    ("B8", "dropped_frames", 0.0),
    ("B9", "*", 500.0),
    ("B10", "jump_last_ms", 300.0),
    ("B10", "search_ms", 2000.0),
    ("B11", "*", 100.0),
    ("B12", "*", 300.0),
    ("B13", "*", 150.0),
    ("B14", "*", 400.0),
    ("B15", "*", 2300.0),
    ("B16", "cpu_pct", 0.5),
    ("B16", "wakeups_per_s", 10.0),
    ("B17", "*", 50.0),
];

/// The gate for `budget` and `metric`, if the row has one.
pub fn gate(budget: &str, metric: &str) -> Option<f64> {
    if budget.is_empty() {
        return None;
    }
    GATES
        .iter()
        .find(|(b, m, _)| *b == budget && (*m == metric || metric.starts_with(m)))
        .or_else(|| GATES.iter().find(|(b, m, _)| *b == budget && *m == "*"))
        .map(|(_, _, g)| *g)
}

#[cfg(test)]
mod tests {
    use super::gate;

    #[test]
    fn split_rows() {
        assert_eq!(gate("B10", "jump_last_ms"), Some(300.0));
        assert_eq!(gate("B10", "search_ms"), Some(2000.0));
        assert_eq!(gate("B16", "wakeups_per_s"), Some(10.0));
        assert_eq!(gate("B13", "idle_mem_mb"), Some(150.0));
        assert_eq!(gate("B7", "other"), None);
        assert_eq!(gate("", "x"), None);
    }
}
