//! The hub's rows of the limit registry (plan/18-limitler-tr.md §3) that its accounts follow:
//!
//! | Key | Default | Range | Unit | Class |
//! |---|---|---|---|---|
//! | `accounts.parallelPerAccount` | none (no limit) | 1–32 | agents | K |
//! | `accounts.usageInterval` | 5 | 1–60 | min | N |
//!
//! `accounts.usageInterval` is v2's interval between reads of an account's usage (usage.js). The
//! hub reads no usage on a timer: what it shows is what each agent said
//! ([`crate::limit::usage_windows`]), so the row is kept, set and checked like the others, and
//! nothing uses it yet.
//!
//! The registry itself is item 0zx3k0 (not written yet). The hub reads it only through
//! [`LimitSource`], as the island manager does (`fa-islands`' `limits`), so the registry plugs in
//! without a change to what reads it; [`MemLimits`] is the stand-in the hub keeps until then
//! (empty: every default), set by the tests through `test.limit`. Plan/18 §1: a value out of its
//! range is refused with the range, never clipped; a change applies at once, without a restart.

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

const ALL: [Spec; 2] = [PARALLEL_PER_ACCOUNT, USAGE_INTERVAL];

/// What the hub needs from the limit registry: the current value of a key, or `None` when the
/// user never set it (the default applies).
pub trait LimitSource {
    fn get(&self, key: &str) -> Option<i64>;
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

/// The in-memory registry stand-in until 0zx3k0 exists. `set` checks the range as the registry
/// will.
#[derive(Debug, Clone, Default)]
pub struct MemLimits {
    values: HashMap<String, i64>,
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

    /// Back to the default.
    pub fn reset(&mut self, key: &str) -> Result<(), LimitError> {
        if !ALL.iter().any(|s| s.key == key) {
            return Err(LimitError::UnknownKey(key.into()));
        }
        self.values.remove(key);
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
