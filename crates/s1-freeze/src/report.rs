//! The freeze test's verdict: named checks, each pass or fail with a detail, and the numbers.

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub pass: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    pub pass: bool,
    pub checks: Vec<Check>,
    pub numbers: serde_json::Map<String, Value>,
}

impl Report {
    pub fn check(&mut self, name: impl Into<String>, pass: bool, detail: impl Into<String>) {
        self.checks.push(Check {
            name: name.into(),
            pass,
            detail: detail.into(),
        });
    }

    pub fn number(&mut self, name: &str, value: impl Into<Value>) {
        self.numbers.insert(name.into(), value.into());
    }

    /// Passes when there is at least one check and every check passed.
    pub fn finish(mut self) -> Self {
        self.pass = !self.checks.is_empty() && self.checks.iter().all(|c| c.pass);
        self
    }
}

/// Minimum, median, 95th percentile and maximum of `v` (sorted copy); `None` when empty.
pub fn spread(v: &[f64]) -> Option<[f64; 4]> {
    if v.is_empty() {
        return None;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let at = |q: f64| s[((s.len() - 1) as f64 * q).round() as usize];
    Some([s[0], at(0.5), at(0.95), s[s.len() - 1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_report_fails() {
        assert!(!Report::default().finish().pass);
        let mut r = Report::default();
        r.check("a", true, "");
        assert!(r.clone().finish().pass);
        r.check("b", false, "");
        assert!(!r.finish().pass);
    }

    #[test]
    fn spread_of_values() {
        assert_eq!(spread(&[]), None);
        assert_eq!(spread(&[3.0]), Some([3.0; 4]));
        let v: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(spread(&v), Some([1.0, 51.0, 95.0, 100.0]));
    }
}
