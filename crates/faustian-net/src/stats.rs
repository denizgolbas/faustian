//! Pure summary of one probe run. No I/O here, so it is unit-tested.

use serde::Serialize;

/// Kind of the path that carries application data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PathKind {
    Relay,
    DirectV4,
    DirectV6,
    Other,
}

impl PathKind {
    pub fn is_direct(self) -> bool {
        matches!(self, PathKind::DirectV4 | PathKind::DirectV6)
    }
}

/// The selected path changed at `t_ms` (since connect).
#[derive(Clone, Debug, Serialize)]
pub struct Switch {
    pub t_ms: f64,
    pub to: PathKind,
}

/// One echo that came back.
#[derive(Clone, Copy, Debug)]
pub struct Echo {
    /// Time the echo arrived, ms since connect.
    pub recv_ms: f64,
    /// Round trip of this frame in ms.
    pub rtt_ms: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Gap {
    /// Arrival time of the echo that ended the gap.
    pub t_ms: f64,
    /// Silence between two echoes, minus one tick (0 when nothing was late).
    pub gap_ms: f64,
    /// Path selected when the gap ended.
    pub path: PathKind,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Percentiles {
    pub n: usize,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub first_path: Option<PathKind>,
    /// First time a direct path was selected, ms since connect.
    pub time_to_direct_ms: Option<f64>,
    /// Share of echoes that arrived while a direct path was selected.
    pub direct_share: f64,
    pub switches: Vec<Switch>,
    /// Silences longer than `gap_threshold_ms` beyond the tick.
    pub gaps: Vec<Gap>,
    pub max_gap_ms: f64,
    pub rtt_direct: Percentiles,
    pub rtt_relay: Percentiles,
    pub sent: u64,
    pub received: u64,
}

/// Linear-interpolated percentile of an unsorted slice. `q` in 0..=1.
pub fn percentile(values: &[f64], q: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let pos = q.clamp(0.0, 1.0) * (v.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    Some(v[lo] + (v[hi] - v[lo]) * (pos - lo as f64))
}

fn pct(values: &[f64]) -> Percentiles {
    Percentiles {
        n: values.len(),
        p50: percentile(values, 0.5),
        p95: percentile(values, 0.95),
    }
}

/// Which path was selected at time `t`.
pub fn path_at(switches: &[Switch], t: f64) -> Option<PathKind> {
    switches.iter().rev().find(|s| s.t_ms <= t).map(|s| s.to)
}

pub fn summarize(
    switches: &[Switch],
    echoes: &[Echo],
    tick_ms: f64,
    gap_threshold_ms: f64,
    sent: u64,
) -> Summary {
    let mut gaps = Vec::new();
    let mut max_gap: f64 = 0.0;
    let mut direct_n = 0usize;
    let mut rtt_direct = Vec::new();
    let mut rtt_relay = Vec::new();
    for (i, e) in echoes.iter().enumerate() {
        let kind = path_at(switches, e.recv_ms).unwrap_or(PathKind::Other);
        if kind.is_direct() {
            direct_n += 1;
            rtt_direct.push(e.rtt_ms);
        } else if kind == PathKind::Relay {
            rtt_relay.push(e.rtt_ms);
        }
        if i > 0 {
            let gap = (e.recv_ms - echoes[i - 1].recv_ms - tick_ms).max(0.0);
            max_gap = max_gap.max(gap);
            if gap > gap_threshold_ms {
                gaps.push(Gap {
                    t_ms: e.recv_ms,
                    gap_ms: gap,
                    path: kind,
                });
            }
        }
    }
    Summary {
        first_path: switches.first().map(|s| s.to),
        time_to_direct_ms: switches.iter().find(|s| s.to.is_direct()).map(|s| s.t_ms),
        direct_share: if echoes.is_empty() {
            0.0
        } else {
            direct_n as f64 / echoes.len() as f64
        },
        switches: switches.to_vec(),
        gaps,
        max_gap_ms: max_gap,
        rtt_direct: pct(&rtt_direct),
        rtt_relay: pct(&rtt_relay),
        sent,
        received: echoes.len() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn echo(t: f64) -> Echo {
        Echo {
            recv_ms: t,
            rtt_ms: 5.0,
        }
    }

    #[test]
    fn percentile_interpolates() {
        let v = [4.0, 1.0, 3.0, 2.0];
        assert_eq!(percentile(&v, 0.0), Some(1.0));
        assert_eq!(percentile(&v, 1.0), Some(4.0));
        assert_eq!(percentile(&v, 0.5), Some(2.5));
        assert_eq!(percentile(&[], 0.5), None);
    }

    #[test]
    fn relay_then_direct_with_one_gap() {
        let switches = vec![
            Switch {
                t_ms: 0.0,
                to: PathKind::Relay,
            },
            Switch {
                t_ms: 25.0,
                to: PathKind::DirectV4,
            },
        ];
        // ticks every 10 ms, one 200 ms silence at the switch
        let echoes: Vec<Echo> = [0.0, 10.0, 20.0, 220.0, 230.0].map(echo).to_vec();
        let s = summarize(&switches, &echoes, 10.0, 50.0, 6);
        assert_eq!(s.first_path, Some(PathKind::Relay));
        assert_eq!(s.time_to_direct_ms, Some(25.0));
        assert_eq!(s.gaps.len(), 1);
        assert!((s.max_gap_ms - 190.0).abs() < 1e-9);
        assert_eq!(s.gaps[0].path, PathKind::DirectV4);
        assert!((s.direct_share - 0.4).abs() < 1e-9);
        assert_eq!(s.rtt_relay.n, 3);
        assert_eq!(s.sent - s.received, 1);
    }

    #[test]
    fn no_switches_means_no_direct() {
        let s = summarize(&[], &[echo(0.0), echo(10.0)], 10.0, 50.0, 2);
        assert_eq!(s.first_path, None);
        assert_eq!(s.time_to_direct_ms, None);
        assert_eq!(s.max_gap_ms, 0.0);
        assert!(s.gaps.is_empty());
    }
}
