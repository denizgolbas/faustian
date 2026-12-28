//! A turn stopped by the account's usage limit, and when the limit opens again, from the agent's
//! own words: Claude says it as an ordinary answer ("You've hit your limit · resets 7pm
//! (Europe/Istanbul)", "Claude AI usage limit reached|1767225600") or in a turn's error (a 429,
//! "rate limit", "quota"). Running out of balance or credit is not a limit that opens again.
//!
//! The hub reads no account's usage from the service (that needs its sign-in token), so the
//! time comes from what the agent says only, and is left out when it says none. Claude's
//! adapter says more than words: Claude Code's rate limit events (`_claude/rateLimit` in a
//! `usage_update`'s `_meta`, and `rateLimit` in a turn's error data when the limit refused
//! it): [`rate_limit`] keeps what they say.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use regex::Regex;
use std::sync::LazyLock;

/// A usage limit in an error's words.
static LIMIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)usage limit|rate.?limit|limit reached|reached (your|the) (usage )?limit|hit (your|the) limit|limit (will )?resets?|\bquota\b|\b429\b|too many requests",
    )
    .unwrap()
});

/// Out of balance or credit (a 402, OpenAI's insufficient_quota): not a limit.
static BALANCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)insufficient[\s_]+(?:account[\s_]+)?(?:balance|credits?|funds|quota)|credit balance (?:is )?too low|out of credits?|no (?:remaining )?credits?\b|not enough (?:credits?|balance)|balance (?:is )?(?:insufficient|exhausted|too low|empty|used up|zero)|zero balance|payment required|\b402\b|exceeded your current quota|billing (?:hard limit|details)|top ?up your (?:balance|account|credits?)",
    )
    .unwrap()
});

/// An answer that is only the limit's words.
static REPLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)usage limit reached|you'?ve (hit|reached) your (usage )?limit|limit reached\s*[|·∙]|limit (will )?resets? (at|in)\b",
    )
    .unwrap()
});

/// "|1767225600" (seconds) or 13 digits (ms) after the limit's words.
static EPOCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\|\s*(\d{10}|\d{13})\b").unwrap());

/// "resets 7pm", "resets at 7:30 pm (Europe/Istanbul)", "resets Oct 9, 10am", "resets 19:00".
static RESETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\bresets?\s+(?:at\s+)?(?:(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+(\d{1,2}),?\s+(?:at\s+)?)?(\d{1,2})(?::(\d{2}))?\s*(am|pm)?(?:\s*\(([A-Za-z_]+(?:/[A-Za-z0-9_+\-]+)*)\))?",
    )
    .unwrap()
});

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// What Claude Code said of its account's rate limit (`SDKRateLimitInfo`: `status` allowed,
/// allowed_warning or rejected; `rateLimitType`, `utilization`, `resetsAt`; `unifiedWindows`,
/// each window's `{utilization, resetsAt, status}` by its type), as the hub keeps it:
/// `{status, type?, utilization?, resetsAt? (ms), windows?, seenAt (ms)}`; none without a status.
/// `utilization` is the one it gives, else its type's window's (Claude Code 2 gives the use only
/// in the windows); `windows`: each window by its type, `{utilization?, resetsAt? (ms), status?}`.
pub fn rate_limit(info: &serde_json::Value, now: Timestamp) -> Option<serde_json::Value> {
    let status = info["status"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 40)?;
    let mut v = serde_json::json!({"status": status, "seenAt": now.as_millisecond()});
    let kind = info["rateLimitType"].as_str().filter(|t| t.len() <= 40);
    if let Some(t) = kind {
        v["type"] = serde_json::json!(t);
    }
    let windows: serde_json::Map<String, serde_json::Value> = info["unifiedWindows"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, w)| k.len() <= 40 && w.is_object())
        .take(10)
        .map(|(k, w)| {
            let mut out = serde_json::json!({});
            if let Some(u) = use_of(w) {
                out["utilization"] = serde_json::json!(u);
            }
            if let Some(at) = ms_of(&w["resetsAt"]) {
                out["resetsAt"] = serde_json::json!(at);
            }
            if let Some(st) = w["status"].as_str().filter(|s| s.len() <= 40) {
                out["status"] = serde_json::json!(st);
            }
            (k.clone(), out)
        })
        .collect();
    let utilization = use_of(info).or_else(|| use_of(&info["unifiedWindows"][kind?]));
    if let Some(u) = utilization {
        v["utilization"] = serde_json::json!(u);
    }
    if let Some(at) = ms_of(&info["resetsAt"]) {
        v["resetsAt"] = serde_json::json!(at);
    }
    if !windows.is_empty() {
        v["windows"] = serde_json::Value::Object(windows);
    }
    Some(v)
}

/// A window's `utilization`, a finite number.
fn use_of(w: &serde_json::Value) -> Option<f64> {
    w["utilization"].as_f64().filter(|u| u.is_finite())
}

/// A `resetsAt` in ms: seconds, as Claude Code gives it (a time in ms is taken as it is).
fn ms_of(at: &serde_json::Value) -> Option<i64> {
    let at = at.as_f64().filter(|a| *a > 0.0 && a.is_finite())?;
    Some(if at < 1e11 { at * 1000.0 } else { at } as i64)
}

/// A kept [`rate_limit`] as of `now` (ms): once its reset has passed, what it said of the
/// window is over, so it is `allowed` again, without the use it measured then (its `resetsAt`
/// and `seenAt` stay, to say when).
pub fn rate_limit_as_of(rl: &serde_json::Value, now: i64) -> serde_json::Value {
    let mut rl = rl.clone();
    if rl["resetsAt"].as_i64().is_some_and(|at| at <= now)
        && let Some(o) = rl.as_object_mut()
    {
        o.insert("status".into(), serde_json::json!("allowed"));
        o.remove("utilization");
    }
    // Each window the same, on its own reset.
    if let Some(ws) = rl.get_mut("windows").and_then(|w| w.as_object_mut()) {
        for w in ws.values_mut() {
            if w["resetsAt"].as_i64().is_some_and(|at| at <= now)
                && let Some(o) = w.as_object_mut()
            {
                o.insert("status".into(), serde_json::json!("allowed"));
                o.remove("utilization");
            }
        }
    }
    rl
}

/// A kept [`rate_limit`] (as of now, [`rate_limit_as_of`]) as Faustian 2's usage bars list an
/// account's limits (`usage.js` `claudeWindows`): `[{name, group?, percent, resetsAt}]`, `name`
/// `win5h` (the five-hour window, or another by its words "five", "5h", "session", "hour") or
/// `winWeek` (the week and the rest), `group` the model a window is of (`seven_day_opus` is the
/// week's limit of "Opus", as v2 has a model's limit from the service's `limits` list),
/// `percent` the use (0 to 100) and `resetsAt` when it resets (ms), null when not said. Each
/// window its agent said with a use, the five-hour one first, then the week, then a model's
/// (by its type); the top limit too where the windows do not say its type. A window without
/// a use, and `overage` (extra use past the plan, no window of v2's), are not listed: no use
/// is guessed. Empty when the agent said no use.
pub fn usage_windows(rl: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut said: Vec<(&str, &serde_json::Value)> = rl["windows"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, w)| (k.as_str(), w))
        .collect();
    if let Some(top) = rl["type"].as_str()
        && !said.iter().any(|(k, _)| *k == top)
    {
        said.push((top, rl));
    }
    let mut out: Vec<(u8, String, serde_json::Value)> = Vec::new();
    for (kind, w) in said {
        let Some(used) = use_of(w) else {
            continue;
        };
        if kind == "overage" {
            continue;
        }
        let lower = kind.to_ascii_lowercase();
        let hour = ["five", "5h", "session", "hour"]
            .iter()
            .any(|k| lower.contains(k));
        let model = ["seven_day_", "five_hour_"]
            .iter()
            .find_map(|p| lower.strip_prefix(p))
            .filter(|m| !m.is_empty())
            .map(|m| {
                let mut c = m.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect::<String>())
                    .unwrap_or_default()
            });
        let mut row = serde_json::json!({
            "name": if hour { "win5h" } else { "winWeek" },
            "percent": (used * 100.0 * 1e6).round() / 1e6,
            "resetsAt": ms_of(&w["resetsAt"]),
        });
        if let Some(m) = &model {
            row["group"] = serde_json::json!(m);
        }
        let rank = match (hour, model.is_some()) {
            (true, false) => 0,
            (false, false) => 1,
            _ => 2,
        };
        out.push((rank, lower, row));
    }
    out.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    out.into_iter().map(|(_, _, row)| row).collect()
}

/// The warning an account's usage windows ([`usage_windows`]) call for at the shares `warn`
/// (percent, `accounts.quotaWarn`): of the windows at or past a share, the one past the
/// highest share (the more used one where two are past the same), as `{at, name, group?,
/// percent, resetsAt}` with `at` that share. `None` when no window is past one: a use not said
/// is no warning.
pub fn quota_warning(usage: &[serde_json::Value], warn: &[i64]) -> Option<serde_json::Value> {
    usage
        .iter()
        .filter_map(|w| {
            let percent = w["percent"].as_f64()?;
            let at = warn
                .iter()
                .copied()
                .filter(|s| percent >= *s as f64)
                .max()?;
            Some((at, percent, w))
        })
        .max_by(|a, b| {
            (a.0, a.1)
                .partial_cmp(&(b.0, b.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(at, percent, w)| {
            let mut out = w.clone();
            out["at"] = serde_json::json!(at);
            // A whole percent, as the warning says it (never more than was used).
            out["percent"] = serde_json::json!(percent.floor() as i64);
            out
        })
}

/// Whether a turn's error is the usage limit (its last line: what comes before is often
/// retries that later passed).
pub fn is_limit_error(text: &str) -> bool {
    let last = text
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("");
    !BALANCE.is_match(last) && LIMIT.is_match(last)
}

/// Whether a turn's error (or its agent's last words) is about money: a used-up balance, too
/// little credit, a payment needed, as the agent or its provider said it (v2's
/// `balance.isBalanceError`). A usage or rate limit is not.
pub fn is_balance_error(text: &str) -> bool {
    BALANCE.is_match(text)
}

/// Whether a turn's answer is the limit's words (a short answer saying so).
pub fn is_limit_reply(text: &str) -> bool {
    let t = text.trim();
    t.chars().count() < 300 && REPLY.is_match(t) && !BALANCE.is_match(t)
}

/// When the limit opens again (ms since 1970), as `text` says it; the next such time after
/// `now`. A time of day without a zone is in this computer's zone.
pub fn resets_at(text: &str, now: Timestamp) -> Option<i64> {
    if let Some(c) = EPOCH.captures(text) {
        let n: i64 = c[1].parse().ok()?;
        return Some(if c[1].len() == 10 { n * 1000 } else { n });
    }
    let c = RESETS.captures(text)?;
    let minute: i8 = c.get(4).map_or(Some(0), |m| m.as_str().parse().ok())?;
    let ampm = c.get(5).map(|m| m.as_str().to_lowercase());
    if ampm.is_none() && c.get(4).is_none() {
        // "resets 5 times": no time of day.
        return None;
    }
    let hour: i8 = c[3].parse().ok()?;
    let hour = match ampm.as_deref() {
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some("am") => hour % 12,
        Some(_) => hour % 12 + 12,
        None => hour,
    };
    let tz = c
        .get(6)
        .and_then(|z| TimeZone::get(z.as_str()).ok())
        .unwrap_or_else(TimeZone::system);
    let today = now.to_zoned(tz.clone()).date();
    let at = |d: Date| d.at(hour, minute, 0, 0).to_zoned(tz.clone()).ok();
    let when = match (c.get(1), c.get(2)) {
        (Some(m), Some(d)) => {
            let month = MONTHS
                .iter()
                .position(|x| m.as_str().eq_ignore_ascii_case(x))? as i8
                + 1;
            let day: i8 = d.as_str().parse().ok()?;
            let this_year = at(Date::new(today.year(), month, day).ok()?)?;
            // A date just gone (a day or more) is next year's.
            if this_year.timestamp() < now - 24.hours() {
                at(Date::new(today.year() + 1, month, day).ok()?)?
            } else {
                this_year
            }
        }
        _ => {
            let z = at(today)?;
            if z.timestamp() <= now {
                at(today.tomorrow().ok()?)?
            } else {
                z
            }
        }
    };
    Some(when.timestamp().as_millisecond())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_limit_event_is_kept_as_it_says_with_its_reset_in_ms() {
        let now = Timestamp::from_millisecond(1_800_000_000_000).unwrap();
        let info = serde_json::json!({"status": "allowed_warning", "rateLimitType": "five_hour",
            "utilization": 0.8, "resetsAt": 1830297600, "overageStatus": "allowed"});
        assert_eq!(
            rate_limit(&info, now),
            Some(
                serde_json::json!({"status": "allowed_warning", "type": "five_hour",
                "utilization": 0.8, "resetsAt": 1830297600000i64, "seenAt": 1_800_000_000_000i64})
            )
        );
        assert_eq!(
            rate_limit(
                &serde_json::json!({"status": "rejected", "resetsAt": 1830297600000i64}),
                now
            )
            .unwrap()["resetsAt"],
            1830297600000i64,
            "a time in ms stays"
        );
        // As Claude Code 2 says it: the use only in its windows; its type's is the use.
        let info = serde_json::json!({"status": "allowed", "rateLimitType": "seven_day",
            "resetsAt": 1830297600, "overageStatus": "rejected", "isUsingOverage": false,
            "unifiedWindows": {"seven_day": {"utilization": 0.23, "resetsAt": 1830297600,
                "status": "allowed"}, "five_hour": {"utilization": 0.5, "resetsAt": 1800003600}}});
        assert_eq!(
            rate_limit(&info, now),
            Some(serde_json::json!({"status": "allowed", "type": "seven_day",
                "utilization": 0.23, "resetsAt": 1830297600000i64,
                "windows": {
                    "seven_day": {"utilization": 0.23, "resetsAt": 1830297600000i64,
                        "status": "allowed"},
                    "five_hour": {"utilization": 0.5, "resetsAt": 1800003600000i64}},
                "seenAt": 1_800_000_000_000i64}))
        );
        for none in [
            serde_json::json!(null),
            serde_json::json!({"resetsAt": 5}),
            serde_json::json!({"status": ""}),
        ] {
            assert_eq!(rate_limit(&none, now), None, "{none}");
        }
    }

    #[test]
    fn a_rate_limit_whose_reset_has_passed_is_allowed_again() {
        let said = serde_json::json!({"status": "rejected", "type": "seven_day",
            "utilization": 1.0, "resetsAt": 1000, "seenAt": 500});
        assert_eq!(rate_limit_as_of(&said, 999), said, "not yet");
        assert_eq!(
            rate_limit_as_of(&said, 1000),
            serde_json::json!({"status": "allowed", "type": "seven_day", "resetsAt": 1000,
                "seenAt": 500})
        );
        // Each window on its own reset.
        let windows = serde_json::json!({"status": "allowed", "resetsAt": 3000, "seenAt": 500,
            "windows": {"five_hour": {"utilization": 0.9, "resetsAt": 1000, "status": "rejected"},
                "seven_day": {"utilization": 0.2, "resetsAt": 3000}}});
        assert_eq!(
            rate_limit_as_of(&windows, 2000)["windows"],
            serde_json::json!({"five_hour": {"resetsAt": 1000, "status": "allowed"},
                "seven_day": {"utilization": 0.2, "resetsAt": 3000}})
        );
        let open = serde_json::json!({"status": "rejected", "seenAt": 500});
        assert_eq!(
            rate_limit_as_of(&open, i64::MAX),
            open,
            "no reset said: as it said"
        );
    }

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    fn ms(s: &str) -> i64 {
        ts(s).as_millisecond()
    }

    #[test]
    fn limits_are_told_from_other_errors_and_answers() {
        assert!(is_limit_error("429 Too Many Requests"));
        assert!(is_limit_error(
            "retrying…\nClaude AI usage limit reached|1767225600"
        ));
        assert!(is_limit_error("rate_limit_error: slow down"));
        assert!(
            !is_limit_error("429 earlier\nconnection reset"),
            "last line"
        );
        assert!(!is_limit_error("Credit balance is too low"));
        assert!(
            !is_limit_error("insufficient_quota: add funds"),
            "a balance"
        );
        assert!(!is_limit_error("the agent process exited"));
        // Money, not a limit: a balance card (v2's isBalanceError).
        assert!(is_balance_error(
            "402 Insufficient Balance: top up your account"
        ));
        assert!(is_balance_error("Credit balance is too low"));
        assert!(is_balance_error("insufficient_quota: add funds"));
        assert!(!is_balance_error(
            "Claude AI usage limit reached|1767225600"
        ));
        assert!(!is_balance_error("429 Too Many Requests"));

        assert!(is_limit_reply(
            "You've hit your limit · resets 7pm (Europe/Istanbul)"
        ));
        assert!(is_limit_reply("5-hour limit reached ∙ resets 3pm"));
        assert!(is_limit_reply("Claude AI usage limit reached|1767225600"));
        assert!(!is_limit_reply("Here is the rate limiter you asked for."));
        assert!(
            !is_limit_reply(&format!(
                "{} usage limit reached",
                "long answer ".repeat(40)
            )),
            "a long answer is the answer"
        );
    }

    #[test]
    fn the_reset_time_is_read_from_the_words() {
        let now = ts("2026-12-25T12:00:00Z");
        assert_eq!(
            resets_at("Claude AI usage limit reached|1767225600", now),
            Some(1_767_225_600_000)
        );
        // 7pm in Istanbul (UTC+3) is 16:00 UTC, still today.
        assert_eq!(
            resets_at("You've hit your limit · resets 7pm (Europe/Istanbul)", now),
            Some(ms("2026-12-25T16:00:00Z"))
        );
        // 2:30 pm there has gone: tomorrow.
        assert_eq!(
            resets_at("limit reached · resets at 2:30 pm (Europe/Istanbul)", now),
            Some(ms("2026-12-26T11:30:00Z"))
        );
        assert_eq!(
            resets_at("resets 12am (UTC)", now),
            Some(ms("2026-12-26T00:00:00Z"))
        );
        assert_eq!(
            resets_at("Weekly limit reached ∙ resets Jan 2, 10am (UTC)", now),
            Some(ms("2027-01-02T10:00:00Z")),
            "a date gone this year is next year's"
        );
        assert_eq!(
            resets_at("Weekly limit reached ∙ resets Dec 31, 10am (UTC)", now),
            Some(ms("2026-12-31T10:00:00Z"))
        );
        assert_eq!(
            resets_at("resets 19:00 (UTC)", now),
            Some(ms("2026-12-25T19:00:00Z"))
        );
        assert!(
            resets_at("resets 3pm", now).is_some(),
            "this computer's zone"
        );
        assert_eq!(resets_at("usage limit reached", now), None);
        assert_eq!(resets_at("it resets 5 times", now), None);
        assert_eq!(resets_at("resets 13pm (UTC)", now), None);
    }

    #[test]
    fn a_window_past_a_share_calls_for_a_warning_at_the_highest_share_it_passed() {
        use serde_json::json;
        let w = |name: &str, percent: f64| json!({"name": name, "percent": percent, "resetsAt": 1});
        let warn = [80, 95];
        assert_eq!(quota_warning(&[], &warn), None, "no use said");
        assert_eq!(quota_warning(&[w("win5h", 79.999)], &warn), None);
        assert_eq!(
            quota_warning(&[w("win5h", 80.0)], &warn),
            Some(json!({"name": "win5h", "percent": 80, "resetsAt": 1, "at": 80}))
        );
        // A whole percent, never more than was used.
        assert_eq!(
            quota_warning(&[w("win5h", 82.9)], &warn).unwrap()["percent"],
            82
        );
        assert_eq!(
            quota_warning(&[w("win5h", 96.0), w("winWeek", 85.0)], &warn).unwrap()["at"],
            95
        );
        // Two past the same share: the more used one.
        let mut opus = w("winWeek", 90.0);
        opus["group"] = json!("Opus");
        let got = quota_warning(&[w("win5h", 82.0), opus.clone(), w("winWeek", 20.0)], &warn);
        assert_eq!(got.as_ref().unwrap()["group"], "Opus");
        assert_eq!(got.unwrap()["at"], 80);
        // Other shares, as accounts.quotaWarn sets them.
        assert_eq!(
            quota_warning(&[w("win5h", 60.0)], &[50, 70]).unwrap()["at"],
            50
        );
    }
}
