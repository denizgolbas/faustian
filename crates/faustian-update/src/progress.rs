//! What `faustian update apply --json` prints (plan/08-deep §4.4) and the app's notice text
//! (§3.9 step 5). Every line is one JSON object with `v`, `type` and `ok`:
//!
//! ```text
//! {"v":1,"type":"update.check","ok":true,"channel":"preview","installed":"3.0.0-beta.7","offer":"3.0.0-beta.8",...}
//! {"v":1,"type":"update.progress","ok":true,"phase":"downloading","done":…,"total":…,"rateBps":…,"etaS":…,"retries":0,"source":"full"}
//! {"v":1,"type":"update.ask","ok":true,"reason":"metered","left":…}
//! {"v":1,"type":"update.staged","ok":true,"version":"3.0.0-beta.8","path":"…","sha256":"…"}
//! {"v":1,"type":"update.error","ok":false,"code":"stalled","exit":1,"message":"…"}
//! ```
//!
//! The hub event `update.progress` (`schema/hub/events.json`) carries the same fields.
//! `schema/update-progress.v1.json` states the lines.

use serde::Serialize;
use serde_json::{Value, json};

use crate::UpdateError;
use crate::download::{Event, Phase, Progress};

/// One JSONL line for a download event; `None` for events the stream does not carry.
pub fn event_line(e: &Event) -> Option<Value> {
    match e {
        Event::Progress(p) => Some(progress_line(p)),
        Event::AskMetered { left } => Some(json!({
            "v": 1, "type": "update.ask", "ok": true, "reason": "metered", "left": left,
        })),
        Event::Retry {
            reason, attempt, ..
        } => Some(json!({
            "v": 1, "type": "update.retry", "ok": true, "reason": reason, "attempt": attempt,
        })),
        Event::Start { .. }
        | Event::Restart { .. }
        | Event::SingleStream
        | Event::Mirror { .. } => None,
    }
}

pub fn progress_line(p: &Progress) -> Value {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Line<'a> {
        v: u32,
        #[serde(rename = "type")]
        kind: &'static str,
        ok: bool,
        #[serde(flatten)]
        p: &'a Progress,
    }
    serde_json::to_value(Line {
        v: 1,
        kind: "update.progress",
        ok: true,
        p,
    })
    .expect("progress serializes")
}

pub fn staged_line(version: &str, path: &str, sha256: &str) -> Value {
    json!({"v": 1, "type": "update.staged", "ok": true, "version": version, "path": path, "sha256": sha256})
}

pub fn error_line(e: &UpdateError) -> Value {
    json!({"v": 1, "type": "update.error", "ok": false, "code": e.code(), "exit": e.exit(), "message": e.to_string()})
}

fn mb(b: u64) -> String {
    let m = b as f64 / 1e6;
    if m < 10.0 {
        format!("{m:.1} MB")
    } else {
        format!("{} MB", m.round() as u64)
    }
}

fn duration(s: u64) -> String {
    match s {
        0..=59 => format!("{s} s"),
        60..=3599 => format!("{} min", s.div_ceil(60)),
        _ => format!("{} h {} min", s / 3600, (s % 3600) / 60),
    }
}

/// The notice line: "Downloading Faustian 3.0.1 · 34 MB of 92 MB · 1.2 MB/s · about 48 s".
pub fn notice_text(product: &str, version: &str, p: &Progress) -> String {
    let amount = format!("{} of {}", mb(p.done), mb(p.total));
    match p.phase {
        Phase::Checking => format!("Checking {product} {version}"),
        Phase::Downloading => {
            let mut s = format!("Downloading {product} {version} · {amount}");
            if p.rate_bps > 0 {
                s += &format!(" · {}/s", mb(p.rate_bps));
            }
            if let Some(eta) = p.eta_s {
                s += &format!(" · about {}", duration(eta));
            }
            s
        }
        Phase::Paused => format!("Paused · {product} {version} · {amount}"),
        Phase::Waiting => {
            format!("Waiting for an unmetered network · {product} {version} · {amount}")
        }
        Phase::Verifying => format!("Checking the download · {product} {version}"),
        Phase::Reconstructing => format!("Preparing {product} {version}"),
        Phase::Staged => format!("{product} {version} is ready · Restart to update"),
        Phase::Failed => format!("The {product} {version} download stopped · {amount} kept"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(phase: Phase, done: u64, rate: u64, eta: Option<u64>) -> Progress {
        Progress {
            phase,
            done,
            total: 92_000_000,
            rate_bps: rate,
            eta_s: eta,
            retries: 0,
            source: "full".into(),
            received: done,
        }
    }

    #[test]
    fn progress_line_has_the_cli_shape() {
        let l = progress_line(&p(Phase::Downloading, 34_000_000, 1_200_000, Some(48)));
        assert_eq!(l["v"], 1);
        assert_eq!(l["type"], "update.progress");
        assert_eq!(l["ok"], true);
        assert_eq!(l["phase"], "downloading");
        assert_eq!(l["done"], 34_000_000);
        assert_eq!(l["total"], 92_000_000);
        assert_eq!(l["rateBps"], 1_200_000);
        assert_eq!(l["etaS"], 48);
        assert_eq!(l["source"], "full");
    }

    #[test]
    fn error_line_carries_code_and_exit() {
        let l = error_line(&UpdateError::Stalled {
            kept: 5,
            detail: "x".into(),
        });
        assert_eq!(
            (l["code"].as_str(), l["exit"].as_u64(), l["ok"].as_bool()),
            (Some("stalled"), Some(1), Some(false))
        );
    }

    #[test]
    fn notice_reads_like_the_plan() {
        assert_eq!(
            notice_text(
                "Faustian",
                "3.0.1",
                &p(Phase::Downloading, 34_000_000, 1_200_000, Some(48))
            ),
            "Downloading Faustian 3.0.1 · 34 MB of 92 MB · 1.2 MB/s · about 48 s"
        );
        assert_eq!(
            notice_text("Faustian", "3.0.1", &p(Phase::Paused, 34_000_000, 0, None)),
            "Paused · Faustian 3.0.1 · 34 MB of 92 MB"
        );
        assert!(
            notice_text(
                "Faustian",
                "3.0.1",
                &p(Phase::Downloading, 0, 125_000, Some(736))
            )
            .ends_with("0.1 MB/s · about 13 min")
        );
    }
}
