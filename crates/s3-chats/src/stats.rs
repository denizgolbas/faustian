//! Percentiles for the reports.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
pub struct Spread {
    pub n: usize,
    pub min: f64,
    pub p50: f64,
    pub p95: f64,
    pub max: f64,
}

/// The spread of `values` (any order), rounded to 0.1. Empty input gives zeros.
pub fn spread(values: &[f64]) -> Spread {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        return Spread::default();
    }
    let at = |q: usize| v[((v.len() * q) / 100).min(v.len() - 1)];
    let r = |x: f64| (x * 10.0).round() / 10.0;
    Spread {
        n: v.len(),
        min: r(v[0]),
        p50: r(at(50)),
        p95: r(at(95)),
        max: r(v[v.len() - 1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreads() {
        assert_eq!(spread(&[]), Spread::default());
        let s = spread(&[5.0, 1.0, 3.0, 2.0, 4.0]);
        assert_eq!((s.n, s.min, s.p50, s.max), (5, 1.0, 3.0, 5.0));
        let hundred: Vec<f64> = (1..=100).map(f64::from).collect();
        let s = spread(&hundred);
        assert_eq!((s.p50, s.p95, s.max), (51.0, 96.0, 100.0));
        assert_eq!(spread(&[f64::NAN, 2.04]).p50, 2.0);
    }
}
