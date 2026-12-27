//! The island manager's two limits from the limit registry (plan/18-limitler-tr.md §3), and
//! the window's cap on its panes, whose islands these are:
//!
//! | Key | Default | Range | Unit |
//! |---|---|---|---|
//! | `ui.liveIslands` | 4 | 1–16 | islands |
//! | `ui.islandMemoryBudget` | plan/03's budget, per platform (below) | 128–4096 | MB |
//! | `ui.maxPanes` | 6 | 1–64 | panes |
//!
//! The registry itself is item 0zx3k0 (not written yet). The manager reads it only through
//! [`LimitSource`], so the registry plugs in without a change here; [`MemLimits`] is the
//! in-memory stand-in the tests and the E2E harness use. Plan/18 §1: an out-of-range value is
//! refused with the range, never clipped; a change applies without a restart
//! ([`crate::IslandManager::set_limits`]).
//!
//! **The default budget per platform** (plan/03 §4.8: "defaults to 195 on R-mac and is scaled
//! per platform after S3"). macOS keeps plan/03's 195 MB: S3 did not measure macOS. Windows
//! and Linux get 400 MB, S3's option (a) (`spikes/psd1cs/RAPOR.md` §8.2): on WebView2 five live
//! chat islands are 386–397 MB, so 195 MB cannot hold even the visible ones. This is a proposal
//! for the owner (the registry row says "plan/03 bütçesi"), not a decision; and 400 MB of
//! islands still breaks B14's 500 MB total on Windows once the app (~23 MB), the hub (70 MB)
//! and `faustian-mcp` (25 MB) are added.

use std::collections::HashMap;

/// The cap on live islands (chat panes shown at full speed).
///
/// The default was plan/03's 6 until the coordinator lowered it to 4 (27 Dec, plan/13): each
/// live chat island on macOS is ~56 MB more (Uşak 95's measure of the second pane, +60 MB).
pub const LIVE_ISLANDS: Spec = Spec {
    key: "ui.liveIslands",
    default: 4,
    min: 1,
    max: 16,
    unit: "islands",
};

/// The memory budget of all islands together (the engine's processes), in MB.
pub const MEMORY_BUDGET: Spec = Spec {
    key: "ui.islandMemoryBudget",
    default: 195,
    min: 128,
    max: 4096,
    unit: "MB",
};

/// The most panes a window holds (design/'s rule of six, made a limit: plan/03 "no fixed
/// 6-pane cap", plan/13). With these many, another pane makes the layout a stack instead.
pub const MAX_PANES: Spec = Spec {
    key: "ui.maxPanes",
    default: 6,
    min: 1,
    max: 64,
    unit: "panes",
};

/// At most this many warm islands (plan/03 §4.8; a plan constant, not a registry row).
pub const WARM_MAX: usize = 2;

/// A warm island hidden this long becomes frozen (plan/03 §4.8).
pub const WARM_FOR: std::time::Duration = std::time::Duration::from_secs(120);
/// How long a freezing island's page has to save (`sys.stateSave`) before its web view goes.
pub const FREEZE_GRACE: std::time::Duration = std::time::Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub key: &'static str,
    pub default: i64,
    pub min: i64,
    pub max: i64,
    pub unit: &'static str,
}

/// The platform the default budget is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Win,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(windows) {
            Self::Win
        } else {
            Self::Linux
        }
    }
}

/// The registry's default for `ui.islandMemoryBudget` on `platform` (see the module text).
pub fn default_budget_mb(platform: Platform) -> i64 {
    match platform {
        Platform::Mac => MEMORY_BUDGET.default,
        Platform::Win | Platform::Linux => 400,
    }
}

/// What the island manager needs from the limit registry: the current value of a key, or
/// `None` when the user never set it (the default applies).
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
            LimitError::UnknownKey(k) => write!(f, "{k}: not an island or pane limit"),
        }
    }
}

fn spec(key: &str) -> Option<Spec> {
    [LIVE_ISLANDS, MEMORY_BUDGET, MAX_PANES]
        .into_iter()
        .find(|s| s.key == key)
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

/// The values the manager works with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub live: usize,
    pub budget_kb: u64,
}

impl Limits {
    /// Reads both limits from `src`. A stored value out of range is an error, so the caller
    /// keeps its last good limits (and says why) rather than running on a clipped one.
    pub fn read(src: &dyn LimitSource, platform: Platform) -> Result<Self, LimitError> {
        let live = match src.get(LIVE_ISLANDS.key) {
            Some(v) => checked(LIVE_ISLANDS, v)?,
            None => LIVE_ISLANDS.default,
        };
        let budget = match src.get(MEMORY_BUDGET.key) {
            Some(v) => checked(MEMORY_BUDGET, v)?,
            None => default_budget_mb(platform),
        };
        Ok(Self {
            live: live as usize,
            budget_kb: budget as u64 * 1024,
        })
    }
}

/// `ui.maxPanes` from `src` (refused when the stored value is out of range, as [`Limits::read`]
/// refuses its own).
pub fn max_panes(src: &dyn LimitSource) -> Result<usize, LimitError> {
    let n = match src.get(MAX_PANES.key) {
        Some(v) => checked(MAX_PANES, v)?,
        None => MAX_PANES.default,
    };
    Ok(n as usize)
}

/// The in-memory registry stand-in (tests, the E2E harness) until 0zx3k0 exists. `set`
/// checks the range like the registry will.
#[derive(Debug, Clone, Default)]
pub struct MemLimits {
    values: HashMap<String, i64>,
}

impl MemLimits {
    pub fn set(&mut self, key: &str, value: i64) -> Result<(), LimitError> {
        let s = spec(key).ok_or_else(|| LimitError::UnknownKey(key.into()))?;
        self.values.insert(key.into(), checked(s, value)?);
        Ok(())
    }

    pub fn reset(&mut self, key: &str) {
        self.values.remove(key);
    }

    /// Stores a value without the range check: how a hand-edited or older registry file looks
    /// to the reader (the reader must refuse it).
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
    fn defaults_come_from_the_registry_rows() {
        let l = Limits::read(&MemLimits::default(), Platform::Mac).unwrap();
        assert_eq!(
            l,
            Limits {
                live: 4,
                budget_kb: 195 * 1024
            }
        );
        let l = Limits::read(&MemLimits::default(), Platform::Win).unwrap();
        assert_eq!(l.budget_kb, 400 * 1024);
        assert_eq!(max_panes(&MemLimits::default()), Ok(6));
    }

    #[test]
    fn values_are_read_and_ranges_refused_not_clipped() {
        let mut m = MemLimits::default();
        m.set("ui.liveIslands", 3).unwrap();
        m.set("ui.islandMemoryBudget", 256).unwrap();
        assert_eq!(
            Limits::read(&m, Platform::Linux).unwrap(),
            Limits {
                live: 3,
                budget_kb: 256 * 1024
            }
        );
        assert_eq!(
            m.set("ui.liveIslands", 17),
            Err(LimitError::OutOfRange {
                key: "ui.liveIslands",
                value: 17,
                min: 1,
                max: 16,
                unit: "islands"
            })
        );
        assert!(m.set("ui.islandMemoryBudget", 127).is_err());
        assert!(m.set("ui.nope", 1).is_err());
        // A value the registry holds out of range is refused by the reader too.
        m.set_unchecked("ui.liveIslands", 0);
        let e = Limits::read(&m, Platform::Linux).unwrap_err();
        assert_eq!(e.to_string(), "ui.liveIslands: 0 is outside 1–16 islands");
        m.reset("ui.liveIslands");
        assert_eq!(Limits::read(&m, Platform::Linux).unwrap().live, 4);
        // The panes' cap: 1–64.
        m.set("ui.maxPanes", 64).unwrap();
        assert_eq!(max_panes(&m), Ok(64));
        assert_eq!(
            m.set("ui.maxPanes", 0).unwrap_err().to_string(),
            "ui.maxPanes: 0 is outside 1–64 panes"
        );
        m.set_unchecked("ui.maxPanes", 65);
        assert!(max_panes(&m).is_err());
    }
}
