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
//! | `chat.draftMax` | 100,000 | 10,000–1,000,000 | characters | N |
//! | `mcp.sameWorkFree` | 1 (on) | 0 (off)–1 | choice | K |
//! | `agents.sameWorkHourly` | 200 | 10–2000 | messages/h | K |
//! | `agents.sameWorkStarts` | 20 | 0–100 | agents | K |
//! | `agents.waitingReplies` | 4 | 1–20 | messages | K |
//! | `agents.nestedStart` | 0 (ask) | 0 (ask)–1 (no) | choice | G |
//! | `agents.groupRunning` | 12 | 1–64 | agents | K |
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
//! applies today. `limits.set` and `limits.reset` (the app's and the CLI's) set any row:
//! [`MemLimits`] checks the value against its row, [`save`] keeps it in the data root
//! (`limits.json`, [`load`] at the hub's start). Plan/18 §1: a value out of its range is
//! refused with the range, never clipped; a change applies at once, without a restart. An
//! agent reads them with MCP `get_limits` and changes one with `set_limit`, a protective or
//! security one only on the owner's card. Every change is a line of
//! the limit history ([`history`], kept in the same file): `limits.history` says them and
//! `limits.undo` takes a line's limit back. The hub reads the values only through [`LimitSource`], as the island manager does
//! (`fa-islands`' `limits`); the tests also set them through `test.limit` (not kept).

pub mod history;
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

/// The most characters a message the user writes may have (v2's `DRAFT_MAX`, the most of a draft
/// it kept): a longer one is refused, naming this row, never cut short (`chat.send`,
/// `agent.start`).
pub const DRAFT_MAX: Spec = Spec {
    key: "chat.draftMax",
    default: Some(100_000),
    min: 10_000,
    max: 1_000_000,
    unit: "characters",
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

/// `agents.treeCheck` (o29j8t, plan/13 decision 3): whether a connection to the hub's socket
/// whose process is an agent's, or cannot be told, gets the agent's rules.
pub const TREE_CHECK: Spec = Spec {
    key: "agents.treeCheck",
    default: Some(1),
    min: 0,
    max: 1,
    unit: "choice",
};

/// The most items one call of an item agent's team tools may make or change (v2's
/// `MAX_PER_CALL`): past it the user is asked ([`crate::projects::agent`]).
pub const ITEMS_PER_CALL: Spec = Spec {
    key: "projects.maxPerCall",
    default: Some(50),
    min: 1,
    max: 500,
    unit: "items",
};

/// The most items one chat's agent may make (v2's `MAX_PER_CHAT`): past it the user is asked.
pub const ITEMS_PER_CHAT: Spec = Spec {
    key: "projects.maxPerChat",
    default: Some(200),
    min: 10,
    max: 2000,
    unit: "items",
};

/// How many draft versions of an item are kept (v2's `MAX_VERSIONS`).
pub const VERSIONS_KEPT: Spec = Spec {
    key: "projects.versionsKept",
    default: Some(30),
    min: 5,
    max: 500,
    unit: "versions",
};

/// The most characters of an item's agent's first message (v2's `contextChars`): longer parts
/// are cut from the middle ([`crate::projects::prompt`]).
pub const CONTEXT_CHARS: Spec = Spec {
    key: "projects.contextChars",
    default: Some(12_000),
    min: 1_000,
    max: 200_000,
    unit: "characters",
};

/// Whether chats on the same work reach each other freely (v2's `faustian.mcp.sameWorkFree`):
/// no question, and of the caps only the loop guards below ([`same_work`]). Off: the same work
/// is like any other.
pub const SAME_WORK_FREE: Spec = Spec {
    key: "mcp.sameWorkFree",
    default: Some(1),
    min: 0,
    max: 1,
    unit: "choice",
};

/// The most messages a chat sends to chats on its work in an hour (v2's `SAME_WORK_HOURLY`):
/// past it more are refused until the user writes to it (a loop).
pub const SAME_WORK_HOURLY: Spec = Spec {
    key: "agents.sameWorkHourly",
    default: Some(200),
    min: 10,
    max: 2000,
    unit: "messages/h",
};

/// The most agents a chat's agent starts on its work in an hour (v2's `SAME_WORK_STARTS`): past
/// it more are refused until the user writes to it.
pub const SAME_WORK_STARTS: Spec = Spec {
    key: "agents.sameWorkStarts",
    default: Some(20),
    min: 0,
    max: 100,
    unit: "agents",
};

/// The most of a chat's messages waiting for their answers (v2's `WAITING`): past it
/// `send_message` is refused until one is answered.
pub const WAITING_REPLIES: Spec = Spec {
    key: "agents.waitingReplies",
    default: Some(4),
    min: 1,
    max: 20,
    unit: "messages",
};

/// Whether an agent's start past the deepest chain asks the user (0, v2's question "mcpMoreNested")
/// or is refused (1).
pub const NESTED_START: Spec = Spec {
    key: "agents.nestedStart",
    default: Some(0),
    min: 0,
    max: 1,
    unit: "choice",
};

/// The most agents at work at once (starting, in a turn, or asking) on the work an agent's start
/// goes into (v2's `GROUP_RUNNING`): past it the start is refused.
pub const GROUP_RUNNING: Spec = Spec {
    key: "agents.groupRunning",
    default: Some(12),
    min: 1,
    max: 64,
    unit: "agents",
};

/// The one-value rows the hub applies (each checked against its registry row in the tests).
#[cfg(test)]
const ALL: [Spec; 18] = [
    PARALLEL_PER_ACCOUNT,
    USAGE_INTERVAL,
    SLEEP_AFTER,
    SLEEP_CPU,
    DROP_MAX,
    DRAFT_MAX,
    CLOSE_FINISHED_CHATS,
    TREE_CHECK,
    ITEMS_PER_CALL,
    ITEMS_PER_CHAT,
    VERSIONS_KEPT,
    CONTEXT_CHARS,
    SAME_WORK_FREE,
    SAME_WORK_HOURLY,
    SAME_WORK_STARTS,
    WAITING_REPLIES,
    NESTED_START,
    GROUP_RUNNING,
];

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
    /// One part of a row of more than one, out of its range.
    PartOutOfRange {
        key: &'static str,
        part: &'static str,
        value: i64,
        min: i64,
        max: i64,
        unit: &'static str,
    },
    /// Not one of a choice's words (or their numbers).
    NotAChoice {
        key: &'static str,
        given: String,
        choices: &'static [&'static str],
    },
    /// Given one value where the row takes its parts, or the other way round: what it takes.
    Takes {
        key: &'static str,
        what: String,
    },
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
            } => write!(f, "{key}: {value} is {}", range(*min, *max, unit)),
            LimitError::PartOutOfRange {
                key,
                part,
                value,
                min,
                max,
                unit,
            } => write!(f, "{key} ({part}): {value} is {}", range(*min, *max, unit)),
            LimitError::NotAChoice {
                key,
                given,
                choices,
            } => write!(f, "{key}: {given} is not one of {}", choices.join(", ")),
            LimitError::Takes { key, what } => write!(f, "{key} takes {what}"),
            LimitError::Count { key, most } => write!(f, "{key}: one to {most} values"),
            LimitError::UnknownKey(k) => write!(f, "{k}: not a limit of the registry"),
        }
    }
}

/// Where a value must be: "outside 1–32 agents", or "below 0 tokens" for a row with no upper
/// bound (its `max` [`i64::MAX`]).
fn range(min: i64, max: i64, unit: &str) -> String {
    if max == i64::MAX {
        format!("below {min} {unit}")
    } else {
        format!("outside {min}–{max} {unit}")
    }
}

/// `value` for part `p` of row `r`, if it is in the part's range.
fn checked_part(r: &registry::Row, p: &registry::Part, value: i64) -> Result<i64, LimitError> {
    let max = p.max.unwrap_or(i64::MAX);
    if (p.min..=max).contains(&value) {
        return Ok(value);
    }
    Err(if !p.choices.is_empty() {
        LimitError::NotAChoice {
            key: r.key,
            given: value.to_string(),
            choices: p.choices,
        }
    } else if p.name.is_empty() {
        LimitError::OutOfRange {
            key: r.key,
            value,
            min: p.min,
            max,
            unit: p.unit,
        }
    } else {
        LimitError::PartOutOfRange {
            key: r.key,
            part: p.name,
            value,
            min: p.min,
            max,
            unit: p.unit,
        }
    })
}

/// What a row takes, in words: "one value", "one to 4 values", "2 values: size, age".
fn takes(r: &registry::Row) -> String {
    if r.list_most > 0 {
        format!("one to {} values", r.list_most)
    } else if r.parts.len() > 1 {
        let names: Vec<&str> = r.parts.iter().map(|p| p.name).collect();
        format!("{} values: {}", r.parts.len(), names.join(", "))
    } else {
        "one value".into()
    }
}

fn row(key: &str) -> Result<&'static registry::Row, LimitError> {
    registry::row_of(key).ok_or_else(|| LimitError::UnknownKey(key.into()))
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

/// `chat.draftMax`: the most characters a message the user writes may have.
pub fn draft_max(src: &dyn LimitSource) -> Result<usize, LimitError> {
    Ok(read(src, DRAFT_MAX)?.unwrap_or(100_000) as usize)
}

/// `projects.closeFinishedChats`: whether a finished item's chat is closed on its own.
pub fn close_finished_chats(src: &dyn LimitSource) -> Result<bool, LimitError> {
    Ok(read(src, CLOSE_FINISHED_CHATS)? == Some(1))
}

/// `agents.treeCheck`: whether whose process a connection is decides its rules. A stored value
/// out of range checks (the safe side).
pub fn tree_check(src: &dyn LimitSource) -> bool {
    read(src, TREE_CHECK) != Ok(Some(0))
}

/// The projects' limits as `src` has them now ([`ITEMS_PER_CALL`], [`ITEMS_PER_CHAT`],
/// [`VERSIONS_KEPT`], [`CONTEXT_CHARS`]), read each time one is used so a `limits.set` applies
/// at once; a stored value out of range gives the default (the registry refuses one when set).
pub fn projects(src: &dyn LimitSource) -> crate::projects::Limits {
    let d = crate::projects::Limits::default();
    let of = |s: Spec, default: usize| match read(src, s) {
        Ok(Some(v)) => v as usize,
        _ => default,
    };
    crate::projects::Limits {
        per_call: of(ITEMS_PER_CALL, d.per_call),
        per_chat: of(ITEMS_PER_CHAT, d.per_chat),
        versions: of(VERSIONS_KEPT, d.versions),
        context: of(CONTEXT_CHARS, d.context),
    }
}

/// The same work's rules as `src` has them now ([`SAME_WORK_FREE`], [`SAME_WORK_HOURLY`],
/// [`SAME_WORK_STARTS`]), read at each call so a `limits.set` applies at once; a stored value
/// out of range gives the default (the registry refuses one when set).
pub fn same_work(src: &dyn LimitSource) -> SameWork {
    let of = |s: Spec| match read(src, s) {
        Ok(Some(v)) => v,
        _ => s.default.unwrap_or(0),
    };
    SameWork {
        free: of(SAME_WORK_FREE) == 1,
        hourly: of(SAME_WORK_HOURLY) as usize,
        starts: of(SAME_WORK_STARTS) as usize,
    }
}

/// The team's other caps as `src` has them now ([`WAITING_REPLIES`], [`NESTED_START`],
/// [`GROUP_RUNNING`]), read at each call as [`same_work`].
pub fn team(src: &dyn LimitSource) -> Team {
    let of = |s: Spec| match read(src, s) {
        Ok(Some(v)) => v,
        _ => s.default.unwrap_or(0),
    };
    Team {
        waiting: of(WAITING_REPLIES) as usize,
        nested_ask: of(NESTED_START) == 0,
        group_running: of(GROUP_RUNNING) as usize,
    }
}

/// What [`team`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Team {
    pub waiting: usize,
    pub nested_ask: bool,
    pub group_running: usize,
}

impl Default for Team {
    fn default() -> Self {
        Team {
            waiting: 4,
            nested_ask: true,
            group_running: 12,
        }
    }
}

/// What [`same_work`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SameWork {
    pub free: bool,
    pub hourly: usize,
    pub starts: usize,
}

impl Default for SameWork {
    fn default() -> Self {
        SameWork {
            free: true,
            hourly: 200,
            starts: 20,
        }
    }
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

/// The registry's values: what was set, by key (a row not here has its default). Every set
/// is checked against its row ([`registry::ROWS`]): out of its range it is refused, naming the
/// range. [`load`] and [`save`] keep it in the data root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemLimits {
    values: HashMap<String, i64>,
    lists: HashMap<String, Vec<i64>>,
    /// The limit history, oldest first ([`history`]).
    history: Vec<history::Change>,
}

impl MemLimits {
    /// Sets a row of one value.
    pub fn set(&mut self, key: &str, value: i64) -> Result<(), LimitError> {
        let r = row(key)?;
        if r.parts.len() != 1 || r.list_most > 0 {
            return Err(LimitError::Takes {
                key: r.key,
                what: takes(r),
            });
        }
        self.values
            .insert(key.into(), checked_part(r, &r.parts[0], value)?);
        Ok(())
    }

    /// Sets a row whose value is a list, or one of more than one part (its parts in order).
    pub fn set_list(&mut self, key: &str, values: Vec<i64>) -> Result<(), LimitError> {
        let r = row(key)?;
        let values = if r.list_most > 0 {
            if values.is_empty() || values.len() > r.list_most {
                return Err(LimitError::Count {
                    key: r.key,
                    most: r.list_most,
                });
            }
            values
                .into_iter()
                .map(|v| checked_part(r, &r.parts[0], v))
                .collect::<Result<Vec<_>, _>>()?
        } else if r.parts.len() > 1 && values.len() == r.parts.len() {
            r.parts
                .iter()
                .zip(values)
                .map(|(p, v)| checked_part(r, p, v))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            return Err(LimitError::Takes {
                key: r.key,
                what: takes(r),
            });
        };
        self.lists.insert(key.into(), values);
        Ok(())
    }

    /// Sets a choice by its word.
    pub fn set_choice(&mut self, key: &str, word: &str) -> Result<(), LimitError> {
        let r = row(key)?;
        let p = &r.parts[0];
        if p.choices.is_empty() || r.parts.len() != 1 {
            return Err(LimitError::Takes {
                key: r.key,
                what: takes(r),
            });
        }
        let i =
            p.choices
                .iter()
                .position(|c| *c == word)
                .ok_or_else(|| LimitError::NotAChoice {
                    key: r.key,
                    given: format!("{word:?}"),
                    choices: p.choices,
                })?;
        self.set(key, i as i64)
    }

    /// Back to the default.
    pub fn reset(&mut self, key: &str) -> Result<(), LimitError> {
        row(key)?;
        self.values.remove(key);
        self.lists.remove(key);
        Ok(())
    }

    /// `key`'s value as it is kept: its one value, its parts or its list in order; empty, the
    /// default (nothing set).
    pub fn kept(&self, key: &str) -> Vec<i64> {
        match (self.values.get(key), self.lists.get(key)) {
            (Some(v), _) => vec![*v],
            (None, Some(list)) => list.clone(),
            (None, None) => Vec::new(),
        }
    }

    /// Sets `key` to what [`MemLimits::kept`] said, checked against its row as any set is.
    pub fn put(&mut self, key: &str, values: Vec<i64>) -> Result<(), LimitError> {
        let r = row(key)?;
        match values.as_slice() {
            [] => self.reset(key),
            [v] if r.parts.len() == 1 && r.list_most == 0 => self.set(key, *v),
            _ => self.set_list(key, values),
        }
    }

    /// Adds `change` to the history as its next line (its `id` is given here); the line.
    pub fn record(&mut self, mut change: history::Change) -> &history::Change {
        change.id = self.history.last().map_or(1, |c| c.id + 1);
        self.history.push(change);
        self.history.last().unwrap()
    }

    /// The history, oldest first: all of it, or `key`'s lines.
    pub fn history(&self, key: Option<&str>) -> impl Iterator<Item = &history::Change> {
        self.history
            .iter()
            .filter(move |c| key.is_none_or(|k| c.key == k))
    }

    /// Stores a value without the range check: how a hand-edited or older registry file looks
    /// to the reader (which must refuse it).
    pub fn set_unchecked(&mut self, key: &str, value: i64) {
        self.values.insert(key.into(), value);
    }
}

/// The registry's file in the data root.
pub const FILE: &str = "limits.json";

fn read_file(root: &std::path::Path) -> Result<Option<MemLimits>, String> {
    let body = match std::fs::read(root.join(FILE)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.kind().to_string()),
    };
    let v: Value = serde_json::from_slice(&body).map_err(|_| "not JSON".to_string())?;
    if v["v"] != 1 {
        return Err("not version 1".into());
    }
    let mut l = MemLimits::default();
    for (k, n) in v["values"].as_object().into_iter().flatten() {
        let n = n
            .as_i64()
            .ok_or_else(|| format!("{k}: not a whole number"))?;
        l.values.insert(k.clone(), n);
    }
    for (k, list) in v["lists"].as_object().into_iter().flatten() {
        let list = list
            .as_array()
            .and_then(|a| a.iter().map(Value::as_i64).collect::<Option<Vec<_>>>())
            .ok_or_else(|| format!("{k}: not a list of whole numbers"))?;
        l.lists.insert(k.clone(), list);
    }
    for line in v["history"].as_array().into_iter().flatten() {
        l.history.push(history::Change::read(line)?);
    }
    Ok(Some(l))
}

/// The values the file keeps, as written: one out of its range (a hand edit, an older hub) is
/// kept, and refused where it is read. No file: every default. A file that cannot be read:
/// every default, and why (never its content).
pub fn load(root: &std::path::Path) -> (MemLimits, Option<String>) {
    match read_file(root) {
        Ok(l) => (l.unwrap_or_default(), None),
        Err(why) => (MemLimits::default(), Some(why)),
    }
}

/// Writes `limits` to the file, unless one is there that cannot be read (it is left as it is:
/// why, without its content).
pub fn save(root: &std::path::Path, limits: &MemLimits) -> Result<(), String> {
    read_file(root).map_err(|why| format!("{FILE} cannot be read ({why}); it is left as it is"))?;
    let sorted = |m: &HashMap<String, Value>| -> serde_json::Map<String, Value> {
        let mut keys: Vec<&String> = m.keys().collect();
        keys.sort();
        keys.into_iter()
            .map(|k| (k.clone(), m[k].clone()))
            .collect()
    };
    let values = limits
        .values
        .iter()
        .map(|(k, v)| (k.clone(), json!(v)))
        .collect();
    let lists = limits
        .lists
        .iter()
        .map(|(k, v)| (k.clone(), json!(v)))
        .collect();
    let body = serde_json::to_vec_pretty(
        &json!({"v": 1, "values": sorted(&values), "lists": sorted(&lists),
            "history": limits.history.iter().map(history::Change::json).collect::<Vec<_>>()}),
    )
    .map_err(|e| e.to_string())?;
    crate::private_file::write_private(&root.join(FILE), &body).map_err(|e| e.to_string())
}

impl LimitSource for MemLimits {
    fn get(&self, key: &str) -> Option<i64> {
        self.values.get(key).copied()
    }

    fn get_list(&self, key: &str) -> Option<Vec<i64>> {
        self.lists.get(key).cloned()
    }
}

/// `key`'s value as [`MemLimits::kept`] keeps it (empty: its default), in words: a number with
/// its unit, a choice's word, "no limit", the parts by name, a list's values with its unit
/// ("80, 95 percent"). Numbers and the registry's own words only.
pub fn shown(key: &str, kept: &[i64]) -> String {
    let Some(r) = registry::row_of(key) else {
        return String::new();
    };
    let one = |p: &registry::Part, v: Option<i64>| match v {
        None => "no limit".to_string(),
        Some(v) if !p.choices.is_empty() => usize::try_from(v)
            .ok()
            .and_then(|i| p.choices.get(i))
            .map_or_else(|| v.to_string(), |w| w.to_string()),
        Some(v) => format!("{v} {}", p.unit),
    };
    if r.list_most > 0 {
        let list = if kept.is_empty() {
            r.list_default
        } else {
            kept
        };
        let nums: Vec<String> = list.iter().map(i64::to_string).collect();
        return format!("{} {}", nums.join(", "), r.parts[0].unit);
    }
    let parts: Vec<String> = r
        .parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let v = if kept.is_empty() {
                p.default
            } else {
                kept.get(i).copied()
            };
            if p.name.is_empty() {
                one(p, v)
            } else {
                format!("{} {}", p.name, one(p, v))
            }
        })
        .collect();
    parts.join(", ")
}

/// The words a part's `unit` may be in [`shown_parts`], a closed list for a window's own words
/// (one it does not know: it says the hub's English text instead). The registry's units as
/// words (`messages/h` is `messages_per_hour`), a choice's own word (`ask`, `never`), and
/// `no_limit` for a part with no value.
pub const PART_UNITS: &[&str] = &[
    "agents",
    "cards",
    "characters",
    "commits",
    "devices",
    "files",
    "islands",
    "items",
    "jobs",
    "lines",
    "messages",
    "panes",
    "steps",
    "times",
    "tokens",
    "versions",
    "windows",
    "words",
    "worktrees",
    "kb",
    "mb",
    "gb",
    "px",
    "seconds",
    "minutes",
    "hours",
    "hour_of_day",
    "days",
    "fps",
    "agents_per_hour",
    "messages_per_hour",
    "reads_per_minute",
    "requests_per_10_seconds",
    "usd",
    "percent",
    "port",
    "no_limit",
    "ask",
    "always",
    "never",
    "off",
    "on",
    "all",
    "pairing",
    "no",
    "stable",
    "beta",
    "keep",
    "clean",
];

/// The words a part's `of` may be in [`shown_parts`]: which part of a value of more than one.
pub const PART_OF: &[&str] = &["size", "age", "files", "from", "to"];

/// A registry unit as its [`PART_UNITS`] word.
fn part_unit(unit: &str) -> &str {
    match unit {
        "KB" => "kb",
        "MB" => "mb",
        "GB" => "gb",
        "s" => "seconds",
        "min" => "minutes",
        "h" => "hours",
        "hour" => "hour_of_day",
        "agents/h" => "agents_per_hour",
        "messages/h" => "messages_per_hour",
        "reads/min" => "reads_per_minute",
        "requests/10 s" => "requests_per_10_seconds",
        "USD" => "usd",
        other => other,
    }
}

/// [`shown`]'s value in parts, for a window to say in its own words: one entry per part (or per
/// value of a list), `{n?, unit, of?}`. `unit` is a [`PART_UNITS`] word: a number's unit with
/// `n`, a choice's word with no `n`, `no_limit` with no `n`; `of` is a [`PART_OF`] word.
pub fn shown_parts(key: &str, kept: &[i64]) -> Vec<Value> {
    let Some(r) = registry::row_of(key) else {
        return Vec::new();
    };
    let part = |p: &registry::Part, v: Option<i64>| {
        let mut o = match v {
            None => json!({"unit": "no_limit"}),
            Some(v) if !p.choices.is_empty() => {
                let word = usize::try_from(v).ok().and_then(|i| p.choices.get(i));
                json!({"unit": word.copied().unwrap_or("no_limit")})
            }
            Some(v) => json!({"n": v, "unit": part_unit(p.unit)}),
        };
        if !p.name.is_empty() {
            o["of"] = json!(p.name);
        }
        o
    };
    if r.list_most > 0 {
        let list = if kept.is_empty() {
            r.list_default
        } else {
            kept
        };
        return list.iter().map(|v| part(&r.parts[0], Some(*v))).collect();
    }
    r.parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let v = if kept.is_empty() {
                p.default
            } else {
                kept.get(i).copied()
            };
            part(p, v)
        })
        .collect()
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
    let parted = (r.parts.len() > 1).then(|| src.get_list(r.key)).flatten();
    let parts: Vec<Value> = r
        .parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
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
            let set = if one {
                value
            } else {
                parted.as_ref().and_then(|v| v.get(i).copied())
            };
            if r.list_most == 0
                && let Some(v) = set.or(p.default)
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
        "set": value.is_some() || parted.is_some() || list.as_ref().is_some_and(Option::is_some),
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
            l.set(QUOTA_WARN.key, 80).map_err(|e| e.to_string()),
            Err("accounts.quotaWarn takes one to 4 values".into()),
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
    fn a_message_may_have_100_000_characters_until_another_most_is_set() {
        let mut l = MemLimits::default();
        assert_eq!(draft_max(&l), Ok(100_000), "v2's DRAFT_MAX");
        l.set(DRAFT_MAX.key, 10_000).unwrap();
        assert_eq!(draft_max(&l), Ok(10_000));
        for out in [9_999, 1_000_001] {
            assert!(
                l.set(DRAFT_MAX.key, out).is_err(),
                "{out}: refused, not clipped"
            );
        }
        assert_eq!(draft_max(&l), Ok(10_000));
        l.set_unchecked(DRAFT_MAX.key, 5);
        assert!(
            draft_max(&l).is_err(),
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

    #[test]
    fn every_row_is_set_by_its_kind_and_refused_out_of_its_range_in_words() {
        let mut l = MemLimits::default();
        let err = |r: Result<(), LimitError>| r.unwrap_err().to_string();
        // One value.
        l.set("agents.autoRelay", 12).unwrap();
        assert_eq!(
            err(l.set("agents.autoRelay", 51)),
            "agents.autoRelay: 51 is outside 1–50 messages"
        );
        // No upper bound.
        l.set("jobs.dailyTokens", 1_000_000_000).unwrap();
        assert_eq!(
            err(l.set("jobs.dailyTokens", -1)),
            "jobs.dailyTokens: -1 is below 0 tokens"
        );
        // A choice, by word or number.
        l.set_choice("crash.send", "never").unwrap();
        assert_eq!(l.get("crash.send"), Some(2));
        assert_eq!(
            err(l.set_choice("crash.send", "maybe")),
            "crash.send: \"maybe\" is not one of ask, always, never"
        );
        assert_eq!(
            err(l.set("crash.send", 3)),
            "crash.send: 3 is not one of ask, always, never"
        );
        assert_eq!(
            err(l.set_choice("agents.autoRelay", "on")),
            "agents.autoRelay takes one value"
        );
        // Parts, in order.
        l.set_list("phone.outbox", vec![1024, 14]).unwrap();
        assert_eq!(
            err(l.set_list("phone.outbox", vec![32, 14])),
            "phone.outbox (size): 32 is outside 64–16384 KB"
        );
        assert_eq!(
            err(l.set_list("phone.outbox", vec![1024])),
            "phone.outbox takes 2 values: size, age"
        );
        assert_eq!(
            err(l.set("phone.outbox", 1024)),
            "phone.outbox takes 2 values: size, age"
        );
        let outbox = &list(&l, Some("phone.outbox")).unwrap()[0];
        assert_eq!(
            (
                &outbox["set"],
                &outbox["parts"][0]["value"],
                &outbox["parts"][1]["value"]
            ),
            (&json!(true), &json!(1024), &json!(14))
        );
        // A list.
        assert_eq!(
            err(l.set_list(QUOTA_WARN.key, vec![60, 70, 80, 90, 95])),
            "accounts.quotaWarn: one to 4 values"
        );
        // Not a row.
        assert_eq!(
            err(l.set("nope.nothing", 1)),
            "nope.nothing: not a limit of the registry"
        );
        // Back to the default.
        l.reset("phone.outbox").unwrap();
        assert_eq!(list(&l, Some("phone.outbox")).unwrap()[0]["set"], false);
    }

    #[test]
    fn the_values_set_are_kept_in_the_data_root_and_an_unreadable_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert_eq!(
            load(root),
            (MemLimits::default(), None),
            "no file: defaults"
        );
        let mut l = MemLimits::default();
        l.set(SLEEP_AFTER.key, 30).unwrap();
        l.set_list("phone.outbox", vec![1024, 14]).unwrap();
        save(root, &l).unwrap();
        assert_eq!(load(root), (l.clone(), None));
        // A value out of its range, as a hand edit leaves it: kept, and refused where read.
        std::fs::write(
            root.join(FILE),
            r#"{"v": 1, "values": {"chats.sleepAfterMinutes": 5000}, "lists": {}}"#,
        )
        .unwrap();
        let (kept, why) = load(root);
        assert_eq!(why, None);
        assert!(sleep_after(&kept).is_err());
        // Unreadable: defaults, why without its content, and not written over.
        std::fs::write(root.join(FILE), "secret {").unwrap();
        let (none, why) = load(root);
        assert_eq!(
            (none, why.as_deref()),
            (MemLimits::default(), Some("not JSON"))
        );
        let refused = save(root, &l).unwrap_err();
        assert!(
            refused.contains("cannot be read") && !refused.contains("secret"),
            "{refused}"
        );
        assert_eq!(
            std::fs::read_to_string(root.join(FILE)).unwrap(),
            "secret {"
        );
    }

    #[test]
    fn every_change_is_a_line_of_the_history_kept_with_the_values() {
        let line = |key: &'static str, old: Vec<i64>, new: Vec<i64>| history::Change {
            id: 0,
            at_ms: 1,
            key,
            who: "owner",
            from: "cli",
            approval: "owner",
            old,
            new,
            undoes: None,
        };
        let mut l = MemLimits::default();
        assert_eq!(l.kept(SLEEP_AFTER.key), Vec::<i64>::new(), "the default");
        l.set(SLEEP_AFTER.key, 30).unwrap();
        l.set_list("phone.outbox", vec![1024, 14]).unwrap();
        l.set_list(QUOTA_WARN.key, vec![70]).unwrap();
        assert_eq!(l.kept(SLEEP_AFTER.key), [30]);
        assert_eq!(l.kept("phone.outbox"), [1024, 14]);
        assert_eq!(l.kept(QUOTA_WARN.key), [70]);
        // What `kept` said puts it back, checked as a set is.
        let mut m = MemLimits::default();
        for k in [SLEEP_AFTER.key, "phone.outbox", QUOTA_WARN.key] {
            m.put(k, l.kept(k)).unwrap();
        }
        assert_eq!(m, l);
        m.put(SLEEP_AFTER.key, vec![]).unwrap();
        assert_eq!(m.get(SLEEP_AFTER.key), None);
        assert!(m.put(SLEEP_AFTER.key, vec![5000]).is_err());
        // Lines are numbered in order, read by key, and kept in the file with the values.
        assert_eq!(l.record(line(SLEEP_AFTER.key, vec![], vec![30])).id, 1);
        assert_eq!(l.record(line("phone.outbox", vec![], vec![1024, 14])).id, 2);
        let ids: Vec<u64> = l.history(Some("phone.outbox")).map(|c| c.id).collect();
        assert_eq!(ids, [2]);
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &l).unwrap();
        assert_eq!(load(dir.path()), (l.clone(), None));
        // A line the hub could not have written: the file is unreadable, and left alone.
        let body = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        std::fs::write(dir.path().join(FILE), body.replace("\"cli\"", "\"/x\"")).unwrap();
        let (none, why) = load(dir.path());
        assert_eq!(none, MemLimits::default());
        assert!(why.unwrap().contains("from"));
    }

    #[test]
    fn a_value_is_shown_in_its_units_words_or_as_no_limit() {
        assert_eq!(shown(SLEEP_AFTER.key, &[]), "15 min", "the default");
        assert_eq!(shown(SLEEP_AFTER.key, &[30]), "30 min");
        assert_eq!(
            shown("ui.fontSize", &[15]),
            "15 px",
            "as the settings say it"
        );
        assert_eq!(shown("crash.send", &[2]), "never");
        assert_eq!(shown(PARALLEL_PER_ACCOUNT.key, &[]), "no limit");
        assert_eq!(
            shown("phone.outbox", &[1024, 14]),
            "size 1024 KB, age 14 days"
        );
        assert_eq!(shown(QUOTA_WARN.key, &[]), "80, 95 percent");
        assert_eq!(shown(QUOTA_WARN.key, &[70]), "70 percent");
    }

    #[test]
    fn a_value_in_parts_has_its_number_unit_name_and_choice() {
        assert_eq!(
            shown_parts(SLEEP_AFTER.key, &[]),
            [json!({"n": 15, "unit": "minutes"})]
        );
        assert_eq!(shown_parts("crash.send", &[2]), [json!({"unit": "never"})]);
        assert_eq!(
            shown_parts(PARALLEL_PER_ACCOUNT.key, &[]),
            [json!({"unit": "no_limit"})]
        );
        assert_eq!(
            shown_parts("phone.outbox", &[1024, 14]),
            [
                json!({"n": 1024, "unit": "kb", "of": "size"}),
                json!({"n": 14, "unit": "days", "of": "age"})
            ]
        );
        assert_eq!(
            shown_parts(QUOTA_WARN.key, &[]),
            [
                json!({"n": 80, "unit": "percent"}),
                json!({"n": 95, "unit": "percent"})
            ]
        );
        // Every unit, choice and part name of the registry is a word of the closed lists.
        for r in registry::ROWS {
            for p in r.parts {
                let unit = part_unit(p.unit);
                assert!(
                    !p.choices.is_empty() || PART_UNITS.contains(&unit),
                    "{} {unit}",
                    r.key
                );
                for c in p.choices {
                    assert!(PART_UNITS.contains(c), "{} {c}", r.key);
                }
                assert!(p.name.is_empty() || PART_OF.contains(&p.name), "{}", r.key);
            }
        }
    }
}
