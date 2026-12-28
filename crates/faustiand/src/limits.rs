//! The hub's rows of the limit registry (plan/18-limitler-tr.md §3) that its accounts follow:
//!
//! | Key | Default | Range | Unit | Class |
//! |---|---|---|---|---|
//! | `accounts.parallelPerAccount` | none (no limit) | 1–32 | agents | K |
//! | `accounts.quotaWarn` | 80, 95 | 50–99, one to four of them | percent | K |
//! | `accounts.usageInterval` | 5 | 1–60 | min | N |
//! | `chats.sleepAfterMinutes` | 15 | 0 (off)–1440 | min | N |
//! | `projects.closeFinishedChats` | 1 (on) | 0 (off)–1 | choice | N |
//! | `chat.dropMax` | 50 | 1–500 | MB | N |
//!
//! `accounts.quotaWarn`: the shares of a usage window (what an agent said of it) at which the
//! account is warned, once each in a window's period (`Hub::quota_heard`).
//!
//! `accounts.usageInterval` is v2's interval between reads of an account's usage (usage.js). The
//! hub reads no usage on a timer: what it shows is what each agent said
//! ([`crate::limit::usage_windows`]), so the row is kept, set and checked like the others, and
//! nothing uses it yet.
//!
//! Every row of plan/18 is in [`registry::ROWS`] (its default, range, unit and class), and
//! `limits.list` says them all with their values ([`list`]); the rows above are the ones the hub
//! applies today. Setting them from everywhere, their history and the owner's approval are
//! item 0zx3k0's next steps. The hub reads them only through
//! [`LimitSource`], as the island manager does (`fa-islands`' `limits`), so the registry plugs in
//! without a change to what reads it; [`MemLimits`] is the stand-in the hub keeps until then
//! (empty: every default), set by the tests through `test.limit`. Plan/18 §1: a value out of its
//! range is refused with the range, never clipped; a change applies at once, without a restart.

pub mod registry;

use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub key: &'static str,
    /// `None`: no limit until one is set.
    pub default: Option<i64>,
    pub min: i64,
    pub max: i64,
    pub unit: &'static str,
}

/// The most agents of one account at work at once (starting, in a turn, or asking): a start
/// past it is refused. No limit by default (plan/18: "sınırsız").
pub const PARALLEL_PER_ACCOUNT: Spec = Spec {
    key: "accounts.parallelPerAccount",
    default: None,
    min: 1,
    max: 32,
    unit: "agents",
};

/// v2's interval between reads of an account's usage, in minutes: kept, and not used (see the
/// module text).
pub const USAGE_INTERVAL: Spec = Spec {
    key: "accounts.usageInterval",
    default: Some(5),
    min: 1,
    max: 60,
    unit: "min",
};

/// The shares of a usage window, in percent, at which its account is warned. A list: its
/// default is [`QUOTA_WARN_DEFAULT`], each value in the range, at most [`QUOTA_WARN_MOST`].
pub const QUOTA_WARN: Spec = Spec {
    key: "accounts.quotaWarn",
    default: None,
    min: 50,
    max: 99,
    unit: "percent",
};
/// Plan/18's 80% and 95%.
pub const QUOTA_WARN_DEFAULT: [i64; 2] = [80, 95];
pub const QUOTA_WARN_MOST: usize = 4;

/// How long an idle chat stays awake before its agent is stopped ([`crate::sleep`]); 0: never.
pub const SLEEP_AFTER: Spec = Spec {
    key: "chats.sleepAfterMinutes",
    default: Some(15),
    min: 0,
    max: 1440,
    unit: "min",
};

/// The most CPU an idle chat's agent may use while its sleep is weighed ([`crate::sleep`]), in
/// percent of one core over the window (v2's `CPU_LIMIT`): more keeps it awake.
pub const SLEEP_CPU: Spec = Spec {
    key: "chats.sleepCpuLimit",
    default: Some(2),
    min: 0,
    max: 100,
    unit: "percent",
};

/// The most a file dropped or pasted into a message may be (v2's `MAX_DROP`), in MB of
/// 1024 × 1024 bytes: one past it is refused, naming this row ([`crate::attach`]).
pub const DROP_MAX: Spec = Spec {
    key: "chat.dropMax",
    default: Some(50),
    min: 1,
    max: 500,
    unit: "MB",
};

/// Whether a finished item's worker chat is closed on its own ([`crate::projects::close`]),
/// v2's `faustian.projects.closeFinishedChats` (on by default): 1 on, 0 off.
pub const CLOSE_FINISHED_CHATS: Spec = Spec {
    key: "projects.closeFinishedChats",
    default: Some(1),
    min: 0,
    max: 1,
    unit: "choice",
};

const ALL: [Spec; 6] = [
    PARALLEL_PER_ACCOUNT,
    USAGE_INTERVAL,
    SLEEP_AFTER,
    SLEEP_CPU,
    DROP_MAX,
    CLOSE_FINISHED_CHATS,
];
/// The rows whose value is a list.
const LISTS: [Spec; 1] = [QUOTA_WARN];

/// What the hub needs from the limit registry: the current value of a key, or `None` when the
/// user never set it (the default applies).
pub trait LimitSource {
    fn get(&self, key: &str) -> Option<i64>;
    /// A row whose value is a list ([`QUOTA_WARN`]).
    fn get_list(&self, key: &str) -> Option<Vec<i64>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LimitError {
    /// Plan/18 §1: refused with the allowed range; never clipped.
    OutOfRange {
        key: &'static str,
        value: i64,
        min: i64,
        max: i64,
        unit: &'static str,
    },
    /// A list row given none, or more values than it takes.
    Count {
        key: &'static str,
        most: usize,
    },
    UnknownKey(String),
}

impl std::fmt::Display for LimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LimitError::OutOfRange {
                key,
                value,
                min,
                max,
                unit,
            } => write!(f, "{key}: {value} is outside {min}–{max} {unit}"),
            LimitError::Count { key, most } => write!(f, "{key}: one to {most} values"),
            LimitError::UnknownKey(k) => write!(f, "{k}: not a limit the hub's accounts follow"),
        }
    }
}

fn checked(s: Spec, value: i64) -> Result<i64, LimitError> {
    if (s.min..=s.max).contains(&value) {
        Ok(value)
    } else {
        Err(LimitError::OutOfRange {
            key: s.key,
            value,
            min: s.min,
            max: s.max,
            unit: s.unit,
        })
    }
}

/// `spec`'s value in `src`, or its default. A stored value out of range is an error, so the
/// caller says why rather than run on a clipped one.
fn read(src: &dyn LimitSource, spec: Spec) -> Result<Option<i64>, LimitError> {
    match src.get(spec.key) {
        Some(v) => checked(spec, v).map(Some),
        None => Ok(spec.default),
    }
}

/// `accounts.parallelPerAccount`: the most agents of one account at work at once; `None`: no
/// limit.
pub fn parallel_per_account(src: &dyn LimitSource) -> Result<Option<usize>, LimitError> {
    Ok(read(src, PARALLEL_PER_ACCOUNT)?.map(|n| n as usize))
}

/// `chats.sleepAfterMinutes`: how long an idle chat stays awake; 0: it never sleeps.
pub fn sleep_after(src: &dyn LimitSource) -> Result<u64, LimitError> {
    Ok(read(src, SLEEP_AFTER)?.unwrap_or(0) as u64)
}

/// `chats.sleepCpuLimit`: the most CPU (percent of one core) an idle chat's agent may use and
/// still sleep.
pub fn sleep_cpu_limit(src: &dyn LimitSource) -> Result<u64, LimitError> {
    Ok(read(src, SLEEP_CPU)?.unwrap_or(2) as u64)
}

/// `chat.dropMax`: the most bytes a file dropped or pasted into a message may be.
pub fn drop_max(src: &dyn LimitSource) -> Result<u64, LimitError> {
    Ok(read(src, DROP_MAX)?.unwrap_or(50) as u64 * 1024 * 1024)
}

/// `projects.closeFinishedChats`: whether a finished item's chat is closed on its own.
pub fn close_finished_chats(src: &dyn LimitSource) -> Result<bool, LimitError> {
    Ok(read(src, CLOSE_FINISHED_CHATS)? == Some(1))
}

/// `accounts.quotaWarn`: the shares (percent) at which an account is warned, lowest first, each
/// once.
pub fn quota_warn(src: &dyn LimitSource) -> Result<Vec<i64>, LimitError> {
    let mut all = match src.get_list(QUOTA_WARN.key) {
        Some(v) => checked_list(QUOTA_WARN, v)?,
        None => QUOTA_WARN_DEFAULT.to_vec(),
    };
    all.sort_unstable();
    all.dedup();
    Ok(all)
}

fn checked_list(s: Spec, values: Vec<i64>) -> Result<Vec<i64>, LimitError> {
    if values.is_empty() || values.len() > QUOTA_WARN_MOST {
        return Err(LimitError::Count {
            key: s.key,
            most: QUOTA_WARN_MOST,
        });
    }
    values.into_iter().map(|v| checked(s, v)).collect()
}

/// The in-memory registry stand-in until 0zx3k0 exists. `set` checks the range as the registry
/// will.
#[derive(Debug, Clone, Default)]
pub struct MemLimits {
    values: HashMap<String, i64>,
    lists: HashMap<String, Vec<i64>>,
}

impl MemLimits {
    pub fn set(&mut self, key: &str, value: i64) -> Result<(), LimitError> {
        let s = ALL
            .into_iter()
            .find(|s| s.key == key)
            .ok_or_else(|| LimitError::UnknownKey(key.into()))?;
        self.values.insert(key.into(), checked(s, value)?);
        Ok(())
    }

    /// Sets a row whose value is a list.
    pub fn set_list(&mut self, key: &str, values: Vec<i64>) -> Result<(), LimitError> {
        let s = LISTS
            .into_iter()
            .find(|s| s.key == key)
            .ok_or_else(|| LimitError::UnknownKey(key.into()))?;
        self.lists.insert(key.into(), checked_list(s, values)?);
        Ok(())
    }

    /// Back to the default.
    pub fn reset(&mut self, key: &str) -> Result<(), LimitError> {
        if !ALL.iter().chain(LISTS.iter()).any(|s| s.key == key) {
            return Err(LimitError::UnknownKey(key.into()));
        }
        self.values.remove(key);
        self.lists.remove(key);
        Ok(())
    }

    /// Stores a value without the range check: how a hand-edited or older registry file looks
    /// to the reader (which must refuse it).
    pub fn set_unchecked(&mut self, key: &str, value: i64) {
        self.values.insert(key.into(), value);
    }
}

impl LimitSource for MemLimits {
    fn get(&self, key: &str) -> Option<i64> {
        self.values.get(key).copied()
    }

    fn get_list(&self, key: &str) -> Option<Vec<i64>> {
        self.lists.get(key).cloned()
    }
}

/// The registry's rows as `limits.list` says them, each with its value in `src`: all of them,
/// or `key`'s alone (`None` when there is no such row). A row's `set` is whether a value other
/// than the default was set; a part's `value` is what applies now (its default when not set);
/// what a part does not have (a default, an upper bound, a value) is left out.
pub fn list(src: &dyn LimitSource, key: Option<&str>) -> Option<Vec<Value>> {
    let rows: Vec<&registry::Row> = match key {
        Some(k) => vec![registry::row_of(k)?],
        None => registry::ROWS.iter().collect(),
    };
    Some(rows.into_iter().map(|r| row_json(src, r)).collect())
}

fn row_json(src: &dyn LimitSource, r: &registry::Row) -> Value {
    let one = r.parts.len() == 1 && r.list_most == 0;
    let value = if one { src.get(r.key) } else { None };
    let list = (r.list_most > 0).then(|| src.get_list(r.key));
    let parts: Vec<Value> = r
        .parts
        .iter()
        .map(|p| {
            // What is not there (no default, no upper bound, no value) is left out.
            let mut part = json!({"unit": p.unit, "min": p.min});
            if let Some(d) = p.default {
                part["default"] = json!(d);
            }
            if let Some(m) = p.max {
                part["max"] = json!(m);
            }
            if !p.name.is_empty() {
                part["name"] = json!(p.name);
            }
            if !p.choices.is_empty() {
                part["choices"] = json!(p.choices);
            }
            if r.list_most == 0
                && let Some(v) = value.or(p.default)
            {
                part["value"] = json!(v);
            }
            part
        })
        .collect();
    let mut out = json!({
        "key": r.key,
        "class": r.class.word(),
        "parts": parts,
        "set": value.is_some() || list.as_ref().is_some_and(Option::is_some),
    });
    if let Some(list) = list {
        out["list"] = json!({
            "most": r.list_most,
            "default": r.list_default,
            "value": list.unwrap_or_else(|| r.list_default.to_vec()),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_the_hub_applies_is_the_registrys_row() {
        for s in ALL {
            let r = registry::row_of(s.key).unwrap_or_else(|| panic!("{} in the registry", s.key));
            let p = r.parts[0];
            assert_eq!(r.parts.len(), 1, "{}", s.key);
            assert_eq!(
                (p.default, p.min, p.max, p.unit),
                (s.default, s.min, Some(s.max), s.unit),
                "{}",
                s.key
            );
        }
        let r = registry::row_of(QUOTA_WARN.key).unwrap();
        let p = r.parts[0];
        assert_eq!(
            (p.min, p.max, p.unit, r.list_most, r.list_default),
            (
                QUOTA_WARN.min,
                Some(QUOTA_WARN.max),
                QUOTA_WARN.unit,
                QUOTA_WARN_MOST,
                &QUOTA_WARN_DEFAULT[..]
            )
        );
    }

    #[test]
    fn every_row_is_listed_with_its_range_class_and_value_or_its_default() {
        let mut l = MemLimits::default();
        let all = list(&l, None).unwrap();
        assert_eq!(all.len(), registry::ROWS.len());
        let keys: std::collections::HashSet<&str> =
            all.iter().map(|r| r["key"].as_str().unwrap()).collect();
        assert_eq!(keys.len(), all.len(), "one row per key");
        let sleep = &list(&l, Some(SLEEP_AFTER.key)).unwrap()[0];
        assert_eq!(
            sleep,
            &json!({"key": "chats.sleepAfterMinutes", "class": "neutral", "set": false,
                "parts": [{"unit": "min", "default": 15, "min": 0, "max": 1440, "value": 15}]})
        );
        l.set(SLEEP_AFTER.key, 30).unwrap();
        let sleep = &list(&l, Some(SLEEP_AFTER.key)).unwrap()[0];
        assert_eq!(
            (&sleep["set"], &sleep["parts"][0]["value"]),
            (&json!(true), &json!(30))
        );
        // A choice, by its index; no limit, as null; two parts, by name; a list.
        let crash = &list(&l, Some("crash.send")).unwrap()[0];
        assert_eq!(crash["class"], "security");
        assert_eq!(
            crash["parts"][0]["choices"],
            json!(["ask", "always", "never"])
        );
        assert_eq!(crash["parts"][0]["value"], 0);
        let parallel = &list(&l, Some(PARALLEL_PER_ACCOUNT.key)).unwrap()[0];
        assert_eq!(
            parallel["parts"][0],
            json!({"unit": "agents", "min": 1, "max": 32}),
            "no limit: no default, no value"
        );
        let outbox = &list(&l, Some("phone.outbox")).unwrap()[0];
        let names: Vec<&str> = outbox["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["size", "age"]);
        let warn = &list(&l, Some(QUOTA_WARN.key)).unwrap()[0];
        assert_eq!(
            warn["list"],
            json!({"most": 4, "default": [80, 95], "value": [80, 95]})
        );
        l.set_list(QUOTA_WARN.key, vec![70]).unwrap();
        let warn = &list(&l, Some(QUOTA_WARN.key)).unwrap()[0];
        assert_eq!(
            (&warn["set"], &warn["list"]["value"]),
            (&json!(true), &json!([70]))
        );
        assert_eq!(list(&l, Some("nope.nothing")), None);
    }

    #[test]
    fn a_finished_items_chat_is_closed_until_the_user_turns_it_off() {
        let mut l = MemLimits::default();
        assert_eq!(close_finished_chats(&l), Ok(true), "v2: on by default");
        l.set(CLOSE_FINISHED_CHATS.key, 0).unwrap();
        assert_eq!(close_finished_chats(&l), Ok(false));
        assert!(
            l.set(CLOSE_FINISHED_CHATS.key, 2).is_err(),
            "on or off only"
        );
        l.reset(CLOSE_FINISHED_CHATS.key).unwrap();
        assert_eq!(close_finished_chats(&l), Ok(true));
    }

    #[test]
    fn an_accounts_parallel_agents_are_unlimited_until_set_within_its_range() {
        let mut l = MemLimits::default();
        assert_eq!(parallel_per_account(&l), Ok(None), "plan/18: no limit");
        l.set(PARALLEL_PER_ACCOUNT.key, 2).unwrap();
        assert_eq!(parallel_per_account(&l), Ok(Some(2)));
        for out in [0, 33, -1] {
            assert_eq!(
                l.set(PARALLEL_PER_ACCOUNT.key, out),
                Err(LimitError::OutOfRange {
                    key: PARALLEL_PER_ACCOUNT.key,
                    value: out,
                    min: 1,
                    max: 32,
                    unit: "agents"
                }),
                "refused, not clipped"
            );
        }
        assert_eq!(parallel_per_account(&l), Ok(Some(2)), "the last good value");
        l.set_unchecked(PARALLEL_PER_ACCOUNT.key, 99);
        assert!(
            parallel_per_account(&l).is_err(),
            "a stored value out of range is not run on"
        );
        l.reset(PARALLEL_PER_ACCOUNT.key).unwrap();
        assert_eq!(parallel_per_account(&l), Ok(None), "back to the default");
        // Kept and checked, though nothing reads it yet.
        l.set(USAGE_INTERVAL.key, 60).unwrap();
        assert!(l.set(USAGE_INTERVAL.key, 0).is_err());
        assert_eq!(read(&l, USAGE_INTERVAL), Ok(Some(60)));
        l.reset(USAGE_INTERVAL.key).unwrap();
        assert_eq!(read(&l, USAGE_INTERVAL), Ok(Some(5)), "v2's five minutes");
        assert_eq!(
            l.set("accounts.nope", 1),
            Err(LimitError::UnknownKey("accounts.nope".into()))
        );
        assert_eq!(
            l.set(QUOTA_WARN.key, 80),
            Err(LimitError::UnknownKey(QUOTA_WARN.key.into())),
            "a list row takes a list"
        );
        assert_eq!(
            l.set_list("accounts.nope", vec![1]),
            Err(LimitError::UnknownKey("accounts.nope".into()))
        );
        assert_eq!(
            LimitError::OutOfRange {
                key: PARALLEL_PER_ACCOUNT.key,
                value: 40,
                min: 1,
                max: 32,
                unit: "agents"
            }
            .to_string(),
            "accounts.parallelPerAccount: 40 is outside 1–32 agents"
        );
    }

    #[test]
    fn an_idle_chat_sleeps_after_15_minutes_until_another_time_or_0_is_set() {
        let mut l = MemLimits::default();
        assert_eq!(sleep_after(&l), Ok(15), "v2's default");
        l.set(SLEEP_AFTER.key, 0).unwrap();
        assert_eq!(sleep_after(&l), Ok(0), "0: off");
        l.set(SLEEP_AFTER.key, 1440).unwrap();
        assert!(l.set(SLEEP_AFTER.key, 1441).is_err());
        assert!(l.set(SLEEP_AFTER.key, -1).is_err());
        assert_eq!(sleep_after(&l), Ok(1440));
        l.set_unchecked(SLEEP_AFTER.key, 5000);
        assert!(
            sleep_after(&l).is_err(),
            "a stored value out of range is not run on"
        );
    }

    #[test]
    fn an_idle_chats_agent_may_use_2_percent_of_a_core_until_another_share_is_set() {
        let mut l = MemLimits::default();
        assert_eq!(sleep_cpu_limit(&l), Ok(2), "v2's CPU_LIMIT");
        l.set(SLEEP_CPU.key, 0).unwrap();
        assert_eq!(sleep_cpu_limit(&l), Ok(0));
        l.set(SLEEP_CPU.key, 100).unwrap();
        assert!(l.set(SLEEP_CPU.key, 101).is_err());
        assert!(l.set(SLEEP_CPU.key, -1).is_err());
        assert_eq!(sleep_cpu_limit(&l), Ok(100));
    }

    #[test]
    fn a_dropped_file_may_be_50_mb_until_another_most_is_set() {
        let mut l = MemLimits::default();
        assert_eq!(drop_max(&l), Ok(50 * 1024 * 1024), "v2's MAX_DROP");
        l.set(DROP_MAX.key, 1).unwrap();
        assert_eq!(drop_max(&l), Ok(1024 * 1024));
        l.set(DROP_MAX.key, 500).unwrap();
        for out in [0, 501] {
            assert!(
                l.set(DROP_MAX.key, out).is_err(),
                "{out}: refused, not clipped"
            );
        }
        assert_eq!(drop_max(&l), Ok(500 * 1024 * 1024));
        l.set_unchecked(DROP_MAX.key, 9000);
        assert!(
            drop_max(&l).is_err(),
            "a stored value out of range is not run on"
        );
    }

    #[test]
    fn an_account_is_warned_at_80_and_95_percent_until_other_shares_are_set() {
        let mut l = MemLimits::default();
        assert_eq!(quota_warn(&l), Ok(vec![80, 95]), "plan/18");
        l.set_list(QUOTA_WARN.key, vec![90, 70, 90]).unwrap();
        assert_eq!(quota_warn(&l), Ok(vec![70, 90]), "lowest first, each once");
        for bad in [vec![], vec![60, 70, 80, 90, 95]] {
            assert_eq!(
                l.set_list(QUOTA_WARN.key, bad),
                Err(LimitError::Count {
                    key: QUOTA_WARN.key,
                    most: 4
                })
            );
        }
        assert!(matches!(
            l.set_list(QUOTA_WARN.key, vec![80, 100]),
            Err(LimitError::OutOfRange { value: 100, .. })
        ));
        assert!(matches!(
            l.set_list(QUOTA_WARN.key, vec![49]),
            Err(LimitError::OutOfRange { value: 49, .. })
        ));
        assert_eq!(quota_warn(&l), Ok(vec![70, 90]), "the last good shares");
        l.reset(QUOTA_WARN.key).unwrap();
        assert_eq!(quota_warn(&l), Ok(vec![80, 95]), "back to the default");
    }
}
