//! The token log: one line per finished turn, under `<root>/usage/<YYYY-MM>.jsonl` (the month
//! in local time), and `usage.history`, what each account spent per day from it. A line holds
//! sums only: when, which account and chat, how the turn ended, its tokens and its cost; no
//! prompt, title, folder or email. The folder is the owner's alone (0700), each file too (0600);
//! files older than [`KEEP_MONTHS`] months are deleted when a new month's file is begun, so the
//! log does not grow without end. Nothing is written outside the data root, and v2's
//! `~/.faustian/usage` is neither read nor written.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Zoned};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// How many months of files are kept: this one and the two before it.
pub const KEEP_MONTHS: i32 = 3;
/// The spans `usage.history` gives: today, the last 7 days, the last 30 days.
pub const SPANS: [i64; 3] = [1, 7, 30];

/// The log's folder.
pub fn dir(root: &Path) -> PathBuf {
    root.join("usage")
}

fn month_name(d: Date) -> String {
    format!("{:04}-{:02}.jsonl", d.year(), d.month())
}

/// Whether `name` is one of the log's files (`YYYY-MM.jsonl`); its month's first day if so.
fn month_of_file(name: &str) -> Option<Date> {
    let stem = name.strip_suffix(".jsonl")?;
    let (y, m) = stem.split_once('-')?;
    if y.len() != 4 || m.len() != 2 || !y.chars().chain(m.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    Date::new(y.parse().ok()?, m.parse().ok()?, 1).ok()
}

/// The token counts of a turn, as the agent gave them ([`faustian_agent::AgentEvent::TurnEnded`]'s
/// `usage`): `{input, output, cacheRead, cacheWrite, thought, total}`, those it says. Claude's
/// adapter splits them by model in `_meta.quota.model_usage`, which covers the turn's every call
/// (subagents too) while `usage` is the main agent's: the split is used then, with the main
/// agent's total as `main`, unless it adds up to less. None when it says nothing.
pub fn tokens(turn: &Value) -> Option<Value> {
    let main = counts(&turn["usage"]);
    let models: Vec<&Value> = turn["meta"]["quota"]["model_usage"]
        .as_array()
        .map(|a| a.iter().filter(|m| m["token_count"].is_object()).collect())
        .unwrap_or_default();
    if models.is_empty() {
        return main.map(Value::Object);
    }
    let keys = [
        "input",
        "output",
        "cacheRead",
        "cacheWrite",
        "thought",
        "total",
    ];
    let mut sum: BTreeMap<&str, u64> = keys.iter().map(|k| (*k, 0)).collect();
    for m in &models {
        if let Some(c) = counts(&m["token_count"]) {
            for k in keys {
                *sum.get_mut(k).expect("each key") += c.get(k).and_then(Value::as_u64).unwrap_or(0);
            }
        }
    }
    let main_total = main.as_ref().and_then(|m| m["total"].as_u64());
    if main_total.is_some_and(|t| t > sum["total"]) {
        return main.map(Value::Object);
    }
    let mut t: Map<String, Value> = sum.into_iter().map(|(k, v)| (k.into(), json!(v))).collect();
    if let Some(m) = main_total {
        t.insert("main".into(), json!(m));
    }
    Some(Value::Object(t))
}

/// Token counts under common names (agents say them in slightly different shapes); `total`
/// added up when it is not said.
fn counts(u: &Value) -> Option<Map<String, Value>> {
    let u = u.as_object()?;
    let pick = |names: &[&str]| names.iter().find_map(|n| u.get(*n).and_then(Value::as_u64));
    let mut t = Map::new();
    for (k, names) in [
        ("input", &["inputTokens", "input_tokens"][..]),
        ("output", &["outputTokens", "output_tokens"]),
        (
            "cacheRead",
            &[
                "cachedReadTokens",
                "cachedInputTokens",
                "cache_read_input_tokens",
            ],
        ),
        (
            "cacheWrite",
            &[
                "cachedWriteTokens",
                "cacheWriteInputTokens",
                "cache_creation_input_tokens",
            ],
        ),
        ("thought", &["thoughtTokens", "reasoningOutputTokens"]),
        ("total", &["totalTokens", "total_tokens"]),
    ] {
        if let Some(v) = pick(names) {
            t.insert(k.into(), json!(v));
        }
    }
    if t.is_empty() {
        return None;
    }
    if !t.contains_key("total") {
        let sum: u64 = ["input", "output", "cacheRead", "cacheWrite"]
            .iter()
            .filter_map(|k| t.get(*k).and_then(Value::as_u64))
            .sum();
        t.insert("total".into(), json!(sum));
    }
    Some(t)
}

/// One finished turn, to log ([`record`]).
pub struct Turn {
    pub account: String,
    pub chat: String,
    /// How it ended (`end_turn`, `cancelled` …).
    pub stop: String,
    /// [`tokens`]; none when the agent said nothing.
    pub tokens: Option<Value>,
    /// What it cost: the session's cost after it less before it, as the agent says it
    /// (`usage_update`'s `cost`); none when it said none.
    pub cost: Option<(f64, String)>,
}

/// Appends one turn to this month's file, made the owner's alone; begun, the files older than
/// [`KEEP_MONTHS`] months go. Errors are returned for the hub's log; a chat goes on regardless.
pub fn record(root: &Path, turn: &Turn, now: &Zoned) -> std::io::Result<()> {
    let dir = dir(root);
    faustian_hub_life::paths::ensure_private_dir(&dir)?;
    let file = dir.join(month_name(now.date()));
    let begun = !file.exists();
    let mut line = json!({
        "at": now.timestamp().to_string(),
        "account": turn.account.chars().take(200).collect::<String>(),
        "tool": "claude",
        "chat": turn.chat,
        "stop": turn.stop,
    });
    if let Some(t) = &turn.tokens {
        line["tokens"] = t.clone();
    }
    if let Some((amount, currency)) = &turn.cost {
        line["cost"] = json!({"amount": amount, "currency": currency});
    }
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&file)?;
    // One write, so a line is whole or not there.
    f.write_all(format!("{line}\n").as_bytes())?;
    if begun {
        prune(&dir, now.date());
    }
    Ok(())
}

/// Deletes the log's files of months before the last [`KEEP_MONTHS`] (this one included).
fn prune(dir: &Path, today: Date) {
    let first = today.first_of_month();
    let Ok(oldest) = first.checked_sub((KEEP_MONTHS - 1).months()) else {
        return;
    };
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        if let Some(m) = name.to_str().and_then(month_of_file)
            && m < oldest
        {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// What each account spent per day over the last `days` days (1, 7 or 30; else 7), today
/// included, in local days: `{span, days: [{day, accounts: [{account, cost, tokens, turns}]}],
/// accounts: [{id, name, tool}], total: {cost, tokens, turns, chats}}`. Costs are summed in
/// dollars only (a turn in another currency adds its tokens, not its cost), rounded to cents.
/// Only the months that hold the span are read.
pub fn history(root: &Path, days: Option<i64>, now: &Zoned) -> Value {
    let span = days.filter(|d| SPANS.contains(d)).unwrap_or(7);
    let today = now.date();
    let first = today.checked_sub((span - 1).days()).unwrap_or(today);
    let tz = now.time_zone().clone();
    let keys: Vec<Date> = (0..span)
        .filter_map(|i| first.checked_add(i.days()).ok())
        .collect();
    let mut by_day: BTreeMap<Date, BTreeMap<String, (f64, u64, u64)>> =
        keys.iter().map(|d| (*d, BTreeMap::new())).collect();
    let mut accounts = BTreeSet::new();
    let mut chats = BTreeSet::new();
    let (mut cost, mut tokens, mut turns) = (0f64, 0u64, 0u64);
    let months: BTreeSet<String> = keys.iter().map(|d| month_name(*d)).collect();
    for name in months {
        let Ok(text) = std::fs::read_to_string(dir(root).join(&name)) else {
            continue;
        };
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(r) = serde_json::from_str::<Value>(line) else {
                continue; // a half-written line
            };
            let Some(day) = day_of(&r, &tz) else { continue };
            let Some(account) = r["account"].as_str().filter(|a| !a.is_empty()) else {
                continue;
            };
            let Some(row) = by_day.get_mut(&day) else {
                continue;
            };
            let c = if r["cost"]["currency"] == "USD" {
                r["cost"]["amount"]
                    .as_f64()
                    .filter(|a| a.is_finite())
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            let t = r["tokens"]["total"].as_u64().unwrap_or(0);
            let a = row.entry(account.to_string()).or_default();
            a.0 += c;
            a.1 += t;
            a.2 += 1;
            cost += c;
            tokens += t;
            turns += 1;
            if let Some(chat) = r["chat"].as_str() {
                chats.insert(chat.to_string());
            }
            accounts.insert(account.to_string());
        }
    }
    let round = |v: f64| (v * 100.0).round() / 100.0;
    json!({
        "span": span,
        "days": by_day.iter().map(|(d, a)| json!({
            "day": d.to_string(),
            "accounts": a.iter().map(|(id, (c, t, n))| json!({
                "account": id, "cost": round(*c), "tokens": t, "turns": n,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "accounts": accounts.iter().map(|id| json!({"id": id, "name": id, "tool": "claude"})).collect::<Vec<_>>(),
        "total": {"cost": round(cost), "tokens": tokens, "turns": turns, "chats": chats.len()},
    })
}

/// The local day of a line's `at`.
fn day_of(r: &Value, tz: &TimeZone) -> Option<Date> {
    let at: Timestamp = r["at"].as_str()?.parse().ok()?;
    Some(at.to_zoned(tz.clone()).date())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_split_by_model_counts_subagents_unless_it_adds_up_to_less() {
        let plain = json!({"usage": {"inputTokens": 10, "outputTokens": 5}});
        assert_eq!(
            tokens(&plain),
            Some(json!({"input": 10, "output": 5, "total": 15}))
        );
        let split = json!({"usage": {"totalTokens": 15},
            "meta": {"quota": {"model_usage": [
                {"model": "a", "token_count": {"input_tokens": 10, "output_tokens": 5}},
                {"model": "b", "token_count": {"input_tokens": 4, "output_tokens": 1}}]}}});
        let t = tokens(&split).unwrap();
        assert_eq!((&t["total"], &t["main"]), (&json!(20), &json!(15)));
        let less = json!({"usage": {"totalTokens": 50},
            "meta": {"quota": {"model_usage": [{"token_count": {"total_tokens": 3}}]}}});
        assert_eq!(tokens(&less), Some(json!({"total": 50})));
        assert_eq!(tokens(&Value::Null), None);
    }

    #[test]
    fn only_the_log_s_files_are_months() {
        assert_eq!(month_of_file("2026-12.jsonl"), Date::new(2026, 12, 1).ok());
        assert_eq!(month_of_file("2026-12.json"), None);
        assert_eq!(month_of_file("notes.jsonl"), None);
        assert_eq!(month_of_file("2026-1.jsonl"), None);
    }
}
