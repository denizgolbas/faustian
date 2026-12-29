//! ED-S4-13 probe (j42x8a): how long a key takes to reach the screen in a GPUI window, from OS
//! timestamps: the key event's own timestamp to the time the system says the frame showing it was
//! presented. The window opens only on a GitHub-hosted runner ([`on_runner`]); the macOS part is
//! in `mac.rs`. What is here is the pairing of keys with frames, which needs no window.

use faustian_bench::result::{BenchResult, Metric};

/// The probe shows a window, so it runs on its own only on a GitHub-hosted runner: never on a
/// desk machine, where the window would come up in front of its owner.
pub fn on_runner(get: impl Fn(&str) -> Option<String>) -> bool {
    get("GITHUB_ACTIONS").as_deref() == Some("true")
        && get("RUNNER_ENVIRONMENT").as_deref() == Some("github-hosted")
}

/// Exit code when the probe refuses to run off a runner.
pub const REFUSED: i32 = 4;

/// What a key was in the pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// On its own, 30–50 ms after the one before.
    Single,
    /// The first of two keys sent back to back.
    BurstFirst,
    /// The second of two keys sent back to back: in the same refresh as the first.
    BurstSecond,
}

/// One key: how many keys the view had counted once it was handled, and its event timestamp
/// (seconds, the host clock that `CACurrentMediaTime` and `presentedTime` use).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub n: u64,
    pub t: f64,
    pub kind: Kind,
}

/// One frame handed to the GPU: the key count its view drew, when the present was asked for, and
/// when the system says it was presented (0 when it never was).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub tag: u64,
    pub call_t: f64,
    pub presented_t: f64,
}

/// One key's times, in ms: to the present call and to the frame presented. `None` when no frame
/// showing the key was asked for, or none was presented.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Latency {
    pub kind: Kind,
    pub to_call_ms: Option<f64>,
    pub to_presented_ms: Option<f64>,
}

/// Pairs each key with the first frame that drew it (for the present call) and the first such
/// frame that was presented (for the screen). Frames are in the order they were handed over.
pub fn pair(keys: &[Key], frames: &[Frame]) -> Vec<Latency> {
    keys.iter()
        .map(|k| {
            let mut drew = frames.iter().filter(|f| f.tag >= k.n);
            let to_call_ms = drew.clone().next().map(|f| (f.call_t - k.t) * 1000.0);
            let to_presented_ms = drew
                .find(|f| f.presented_t > 0.0)
                .map(|f| (f.presented_t - k.t) * 1000.0);
            Latency {
                kind: k.kind,
                to_call_ms,
                to_presented_ms,
            }
        })
        .collect()
}

/// The display's pace while the view redrew every frame: the median interval between presented
/// frames, ms.
pub fn pace_ms(presented: &[f64]) -> Option<f64> {
    let mut d: Vec<f64> = presented
        .windows(2)
        .map(|w| (w[1] - w[0]) * 1000.0)
        .filter(|d| *d > 0.0)
        .collect();
    if d.is_empty() {
        return None;
    }
    d.sort_by(f64::total_cmp);
    Some(d[d.len() / 2])
}

/// Which of a key's two times a result row takes.
type Pick = fn(&Latency) -> Option<f64>;

/// The result file: per kind of key, key → presented and key → present call, at the pace seen.
/// A row with no samples is left out and named in a note: its percentiles would be NaN, which
/// JSON writes as null and no reader takes back.
pub fn result(lat: &[Latency], pace: Option<f64>, mut notes: Vec<String>) -> BenchResult {
    let mut r = BenchResult::new("type-present", "gpui-probe");
    let take = |kind: Kind, f: Pick| -> Vec<f64> {
        lat.iter()
            .filter(|l| l.kind == kind)
            .filter_map(f)
            .collect()
    };
    let rows: [(&str, Kind, Pick); 6] = [
        ("key_to_presented_ms", Kind::Single, |l| l.to_presented_ms),
        ("key_to_present_call_ms", Kind::Single, |l| l.to_call_ms),
        ("burst_first_to_presented_ms", Kind::BurstFirst, |l| {
            l.to_presented_ms
        }),
        ("burst_second_to_presented_ms", Kind::BurstSecond, |l| {
            l.to_presented_ms
        }),
        ("burst_first_to_present_call_ms", Kind::BurstFirst, |l| {
            l.to_call_ms
        }),
        ("burst_second_to_present_call_ms", Kind::BurstSecond, |l| {
            l.to_call_ms
        }),
    ];
    for (id, kind, f) in rows {
        let samples = take(kind, f);
        if samples.is_empty() {
            notes.push(format!("{id}: no samples, left out"));
            continue;
        }
        let mut m = Metric::new(id, "", "ms", samples);
        // The pace is the runner's, not 120 or 60 Hz: no plan/09 gate applies.
        m.pass = None;
        r.metrics.push(m);
    }
    if let Some(p) = pace {
        r.metrics
            .push(Metric::one("refresh_interval_ms", "", "ms", p));
    }
    let missing = lat.iter().filter(|l| l.to_presented_ms.is_none()).count();
    r.metrics.push(Metric::one(
        "keys_not_presented",
        "",
        "count",
        missing as f64,
    ));
    r.notes = notes;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn only_a_github_hosted_runner_counts_as_one() {
        assert!(on_runner(env(&[
            ("GITHUB_ACTIONS", "true"),
            ("RUNNER_ENVIRONMENT", "github-hosted")
        ])));
        assert!(!on_runner(env(&[
            ("GITHUB_ACTIONS", "true"),
            ("RUNNER_ENVIRONMENT", "self-hosted")
        ])));
        assert!(!on_runner(env(&[("RUNNER_ENVIRONMENT", "github-hosted")])));
        assert!(!on_runner(env(&[])));
    }

    #[test]
    fn a_key_is_paired_with_the_first_frame_that_drew_it_and_was_presented() {
        let keys = [
            Key {
                n: 1,
                t: 1.000,
                kind: Kind::Single,
            },
            Key {
                n: 2,
                t: 1.040,
                kind: Kind::BurstFirst,
            },
            Key {
                n: 3,
                t: 1.041,
                kind: Kind::BurstSecond,
            },
            Key {
                n: 4,
                t: 1.100,
                kind: Kind::Single,
            },
        ];
        let frames = [
            // Drawn in key 1's handler, presented at the next refresh.
            Frame {
                tag: 1,
                call_t: 1.001,
                presented_t: 1.010,
            },
            // Key 2 drawn early; key 3 waits for the tick.
            Frame {
                tag: 2,
                call_t: 1.0405,
                presented_t: 1.050,
            },
            // Asked for but never shown: key 3's screen time is the next one presented.
            Frame {
                tag: 3,
                call_t: 1.048,
                presented_t: 0.0,
            },
            Frame {
                tag: 3,
                call_t: 1.052,
                presented_t: 1.060,
            },
        ];
        let l = pair(&keys, &frames);
        let ms = |v: Option<f64>| v.map(|v| (v * 10.0).round() / 10.0);
        assert_eq!(ms(l[0].to_presented_ms), Some(10.0));
        assert_eq!(ms(l[0].to_call_ms), Some(1.0));
        assert_eq!(ms(l[1].to_presented_ms), Some(10.0));
        assert_eq!(ms(l[2].to_call_ms), Some(7.0));
        assert_eq!(ms(l[2].to_presented_ms), Some(19.0));
        assert_eq!(l[3].to_presented_ms, None);
        assert_eq!(l[3].to_call_ms, None);
    }

    #[test]
    fn the_pace_is_the_median_interval_between_presented_frames() {
        assert_eq!(
            pace_ms(&[1.0, 1.0333, 1.0667, 1.1333, 1.1667]).map(|p| p.round()),
            Some(33.0)
        );
        assert_eq!(pace_ms(&[1.0]), None);
    }

    #[test]
    fn the_result_has_a_row_per_kind_of_key_and_no_gate() {
        let l = [
            Latency {
                kind: Kind::Single,
                to_call_ms: Some(1.0),
                to_presented_ms: Some(20.0),
            },
            Latency {
                kind: Kind::BurstSecond,
                to_call_ms: Some(9.0),
                to_presented_ms: None,
            },
        ];
        let r = result(&l, Some(16.7), vec![]);
        let m = |id: &str| r.metrics.iter().find(|m| m.id == id).unwrap().clone();
        assert_eq!(m("key_to_presented_ms").n, 1);
        // No burst second was presented: that row is left out and named, not written as null.
        assert!(
            r.metrics
                .iter()
                .all(|m| m.id != "burst_second_to_presented_ms")
        );
        assert!(
            r.notes
                .iter()
                .any(|n| n.starts_with("burst_second_to_presented_ms: no samples"))
        );
        assert_eq!(m("burst_second_to_present_call_ms").p50, 9.0);
        assert_eq!(m("keys_not_presented").p50, 1.0);
        assert_eq!(m("refresh_interval_ms").p50, 16.7);
        assert!(r.metrics.iter().all(|m| m.pass.is_none()));
        // The file the bench reads back parses.
        let text = serde_json::to_string(&r).unwrap();
        serde_json::from_str::<BenchResult>(&text).unwrap();
    }
}
