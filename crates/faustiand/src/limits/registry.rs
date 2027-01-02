//! The limit registry's rows: every limit of plan/18-limitler-tr.md §3, one row per key, with
//! its default, range, unit and class (§2). A row of plan/18 that names two keys
//! (`jobs.maxConcurrent` / `jobs.perAccount`) is two rows here; one whose value has two parts
//! (`phone.outbox`: a size and an age) is one row of two [`Part`]s.
//!
//! What plan/18 calls "v2 değeri" is v2's default, read from v2's settings
//! (`jobs/store.js`, `workitems/window.js`, `machinesui.js`, `devicesui.js`, `package.json`);
//! "plan/03 bütçesi" is plan/03's island budget (as `fa-islands` has it), "plan/05" its hub
//! idle time. Where v2 set no upper bound, the row has none (`max: None`).
//!
//! Which rows the hub applies, and where, is [`super`]'s; this is only the table.

/// Plan/18 §2: who may loosen a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// N: speed, looks, comfort; an agent changes it at once.
    Neutral,
    /// K: spending, quota, rate, approval thresholds, sensitive data kept; an agent tightens it
    /// at once, loosens it only with the owner's yes.
    Protective,
    /// G: pairing, expiry, automatic approval, file access, crash reports; loosening it always
    /// takes the owner's card.
    Security,
}

impl Class {
    /// The class as the wire says it.
    pub fn word(self) -> &'static str {
        match self {
            Class::Neutral => "neutral",
            Class::Protective => "protective",
            Class::Security => "security",
        }
    }

    /// Plan/18's letter.
    pub fn letter(self) -> char {
        match self {
            Class::Neutral => 'N',
            Class::Protective => 'K',
            Class::Security => 'G',
        }
    }
}

/// One value of a row: a number in its range, or a choice (its value the choice's index).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Its name in a row of more than one part; empty in a row of one.
    pub name: &'static str,
    /// `None`: none, or no limit, until one is set.
    pub default: Option<i64>,
    pub min: i64,
    /// `None`: no upper bound.
    pub max: Option<i64>,
    pub unit: &'static str,
    /// A choice's words, by value; empty for a number.
    pub choices: &'static [&'static str],
}

/// One key of the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub key: &'static str,
    pub class: Class,
    pub parts: &'static [Part],
    /// A list of one to this many values of its one part (0: not a list).
    pub list_most: usize,
    /// A list's default.
    pub list_default: &'static [i64],
    /// Plan/18 §2 "ajan için kapatılamaz": an agent may make it tighter, never looser, not even
    /// on the owner's card; only the owner's own way (Ayarlar, the CLI) loosens it.
    pub agent_tightens_only: bool,
}

const fn num(default: Option<i64>, min: i64, max: Option<i64>, unit: &'static str) -> Part {
    Part {
        name: "",
        default,
        min,
        max,
        unit,
        choices: &[],
    }
}

const fn named(name: &'static str, p: Part) -> Part {
    Part { name, ..p }
}

/// A choice of `choices`, `default` its index.
const fn pick(default: i64, choices: &'static [&'static str]) -> Part {
    Part {
        name: "",
        default: Some(default),
        min: 0,
        max: Some(choices.len() as i64 - 1),
        unit: "choice",
        choices,
    }
}

const OFF_ON: &[&str] = &["off", "on"];
const ON: Part = pick(1, OFF_ON);
const OFF: Part = pick(0, OFF_ON);

const fn row(key: &'static str, class: Class, parts: &'static [Part]) -> Row {
    Row {
        key,
        class,
        parts,
        list_most: 0,
        list_default: &[],
        agent_tightens_only: false,
    }
}

/// `r`, which an agent may only make tighter ([`Row::agent_tightens_only`]).
const fn agent_tightens_only(r: Row) -> Row {
    Row {
        agent_tightens_only: true,
        ..r
    }
}

use Class::{Neutral as N, Protective as K, Security as G};

/// plan/03's island budget: 195 MB on macOS; S3's 400 MB elsewhere (`fa-islands`' `limits`).
const ISLAND_BUDGET: i64 = if cfg!(target_os = "macos") { 195 } else { 400 };

/// Every row, in plan/18's order.
pub const ROWS: &[Row] = &[
    // Agents and MCP.
    row(
        "agents.autoRelay",
        K,
        &[num(Some(8), 1, Some(50), "messages")],
    ),
    row(
        "agents.messagesPerHour",
        K,
        &[num(Some(30), 1, Some(500), "messages/h")],
    ),
    row(
        "agents.waitingReplies",
        K,
        &[num(Some(4), 1, Some(20), "messages")],
    ),
    row(
        "agents.startsPerAgent",
        K,
        &[num(Some(3), 0, Some(20), "agents")],
    ),
    row("agents.nestedStart", G, &[pick(0, &["ask", "no"])]),
    row("agents.treeCheck", G, &[ON]),
    row(
        "agents.sameWorkHourly",
        K,
        &[num(Some(200), 10, Some(2000), "messages/h")],
    ),
    row(
        "agents.sameWorkStarts",
        K,
        &[num(Some(20), 0, Some(100), "agents")],
    ),
    row(
        "agents.groupStarts",
        K,
        &[num(Some(30), 0, Some(200), "agents/h")],
    ),
    row(
        "agents.groupRunning",
        K,
        &[num(Some(12), 1, Some(64), "agents")],
    ),
    row(
        "agents.askTimeout",
        K,
        &[num(Some(120), 30, Some(3600), "s")],
    ),
    row(
        "agents.denyCooldown",
        K,
        &[num(Some(10), 0, Some(120), "min")],
    ),
    row("mcp.agentsMayStart", G, &[ON]),
    row("mcp.sameWorkFree", K, &[ON]),
    row("mcp.callTimeout", N, &[num(Some(150), 10, Some(900), "s")]),
    row("mcp.waitMax", N, &[num(Some(60), 5, Some(600), "s")]),
    // The stdio server's messages answered at a time, so its hub connections (g19yb1).
    row(
        "mcp.callsAtOnce",
        K,
        &[num(Some(32), 1, Some(256), "messages")],
    ),
    // Accounts, work items, jobs.
    row(
        "accounts.parallelPerAccount",
        K,
        &[num(None, 1, Some(32), "agents")],
    ),
    Row {
        key: "accounts.quotaWarn",
        class: K,
        parts: &[num(None, 50, Some(99), "percent")],
        list_most: 4,
        list_default: &[80, 95],
        agent_tightens_only: false,
    },
    row(
        "accounts.usageInterval",
        N,
        &[num(Some(5), 1, Some(60), "min")],
    ),
    row(
        "projects.maxPerCall",
        K,
        &[num(Some(50), 1, Some(500), "items")],
    ),
    row(
        "projects.maxPerChat",
        K,
        &[num(Some(200), 10, Some(2000), "items")],
    ),
    row(
        "projects.versionsKept",
        N,
        &[num(Some(30), 5, Some(500), "versions")],
    ),
    // v2: workitems/window.js contextChars 12000.
    row(
        "projects.contextChars",
        N,
        &[num(Some(12_000), 1_000, Some(200_000), "characters")],
    ),
    row("projects.closeFinishedChats", N, &[ON]),
    row("projects.agentsMayCreate", G, &[ON]),
    row("projects.agentsMayClaim", G, &[ON]),
    // v2: jobs/store.js.
    row(
        "jobs.maxConcurrent",
        K,
        &[num(Some(2), 1, Some(32), "jobs")],
    ),
    row("jobs.perAccount", K, &[num(Some(1), 1, Some(32), "jobs")]),
    row(
        "jobs.maxTimeoutMinutes",
        K,
        &[num(Some(240), 1, Some(1440), "min")],
    ),
    row(
        "jobs.dailyTokens",
        K,
        &[num(Some(20_000_000), 0, None, "tokens")],
    ),
    row("jobs.dailyCost", K, &[num(None, 0, None, "USD")]),
    row(
        "jobs.minQuotaLeft",
        K,
        &[num(Some(25), 0, Some(90), "percent")],
    ),
    row(
        "jobs.quietHours",
        N,
        &[
            named("from", num(None, 0, Some(23), "hour")),
            named("to", num(None, 0, Some(23), "hour")),
        ],
    ),
    row(
        "jobs.keepTranscriptsDays",
        K,
        &[num(Some(90), 1, Some(365), "days")],
    ),
    row("jobs.lookBack", N, &[num(Some(31), 0, Some(90), "days")]),
    // Chats, islands, windows.
    row(
        "chats.sleepAfterMinutes",
        N,
        &[num(Some(15), 0, Some(1440), "min")],
    ),
    row(
        "chats.sleepCpuLimit",
        N,
        &[num(Some(2), 0, Some(100), "percent")],
    ),
    row(
        "chats.transcriptRetentionDays",
        K,
        &[num(Some(30), 1, Some(3650), "days")],
    ),
    row("ui.liveIslands", N, &[num(Some(4), 1, Some(16), "islands")]),
    row(
        "ui.islandMemoryBudget",
        N,
        &[num(Some(ISLAND_BUDGET), 128, Some(4096), "MB")],
    ),
    row("ui.maxPanes", N, &[num(Some(6), 1, Some(64), "panes")]),
    row("ui.windows", N, &[num(Some(8), 1, Some(32), "windows")]),
    row("ui.fontSize", N, &[num(Some(13), 9, Some(32), "px")]),
    row("ui.popupCards", N, &[num(Some(24), 4, Some(100), "cards")]),
    row("chat.dropMax", N, &[num(Some(50), 1, Some(500), "MB")]),
    row(
        "chat.draftMax",
        N,
        &[num(Some(100_000), 10_000, Some(1_000_000), "characters")],
    ),
    row("chat.mediaMax", N, &[num(Some(20), 1, Some(200), "MB")]),
    row(
        "preview.keepDays",
        N,
        &[num(Some(14), 1, Some(365), "days")],
    ),
    // Phone and links.
    row(
        "phone.rateLimit",
        K,
        &[num(Some(30), 5, Some(300), "requests/10 s")],
    ),
    row("phone.cidMemory", N, &[num(Some(30), 5, Some(240), "min")]),
    row(
        "phone.outbox",
        N,
        &[
            named("size", num(Some(512), 64, Some(16 * 1024), "KB")),
            named("age", num(Some(7), 1, Some(30), "days")),
        ],
    ),
    row(
        "phone.resumeBuffer",
        N,
        &[
            named("size", num(Some(4), 1, Some(64), "MB")),
            named("age", num(Some(10), 1, Some(120), "min")),
        ],
    ),
    row(
        "phone.pairingWindow",
        G,
        &[num(Some(5), 1, Some(30), "min")],
    ),
    row(
        "phone.pairingExpiryDays",
        G,
        &[num(Some(90), 7, Some(365), "days")],
    ),
    row("remote.expiryHours", G, &[num(Some(12), 1, Some(720), "h")]),
    // v2's words (package.json): "all" closes everything, "pairing" only the pairing.
    row("remote.whenExpired", G, &[pick(0, &["all", "pairing"])]),
    // v2: remote/hub.js keepAwake true.
    row("remote.keepAwake", N, &[ON]),
    row(
        "machines.expiryHours",
        G,
        &[num(Some(12), 1, Some(720), "h")],
    ),
    // v2: machinesui.js outboxHours 1.
    row(
        "machines.outboxHours",
        N,
        &[num(Some(1), 1, Some(720), "h")],
    ),
    row(
        "machines.pairWindow",
        G,
        &[num(Some(5), 1, Some(30), "min")],
    ),
    row(
        "machines.readsPerMinute",
        K,
        &[num(Some(60), 5, Some(600), "reads/min")],
    ),
    row(
        "machines.agentMessagesHour",
        K,
        &[num(Some(60), 1, Some(1000), "messages/h")],
    ),
    row(
        "machines.agentStartsHour",
        K,
        &[num(Some(6), 0, Some(100), "agents/h")],
    ),
    row(
        "machines.chainMax",
        K,
        &[num(Some(4), 1, Some(10), "steps")],
    ),
    row("machines.fileMax", G, &[num(Some(2), 0, Some(200), "MB")]),
    row(
        "machines.uploadMax",
        G,
        &[num(Some(20), 0, Some(200), "MB")],
    ),
    row(
        "machines.unseenDropDays",
        G,
        &[num(Some(90), 7, Some(365), "days")],
    ),
    row("tunnel.quickGiveUp", N, &[num(Some(2), 1, Some(10), "min")]),
    // Voice.
    row("voice.answerWindow", N, &[num(Some(8), 3, Some(30), "s")]),
    row("voice.retries", N, &[num(Some(2), 0, Some(5), "times")]),
    row("voice.maxWords", N, &[num(Some(12), 5, Some(40), "words")]),
    // Devices (v2: devicesui.js and package.json; 0: no limit, as in v2).
    row("devices.memoryBudgetGB", N, &[num(Some(0), 0, None, "GB")]),
    row("devices.maxBooted", N, &[num(Some(3), 0, None, "devices")]),
    row("devices.idleMinutes", N, &[num(Some(20), 0, None, "min")]),
    row("devices.fps", N, &[num(Some(15), 1, Some(30), "fps")]),
    row("devices.recordMax", N, &[num(Some(10), 1, Some(60), "min")]),
    // Docker, Git, worktrees.
    row(
        "worktree.maxPerProject",
        K,
        &[num(Some(8), 1, Some(64), "worktrees")],
    ),
    row("worktree.onClose", N, &[pick(0, &["ask", "keep", "clean"])]),
    row(
        "worktree.portRange",
        N,
        &[
            named("from", num(Some(3000), 1024, Some(65535), "port")),
            named("to", num(Some(3999), 1024, Some(65535), "port")),
        ],
    ),
    row(
        "docker.logTail",
        N,
        &[num(Some(1_000), 100, Some(100_000), "lines")],
    ),
    row("docker.statsInterval", N, &[num(Some(2), 1, Some(60), "s")]),
    agent_tightens_only(row("docker.destroyNeedsApproval", G, &[ON])),
    row(
        "git.logLimit",
        N,
        &[num(Some(500), 50, Some(100_000), "commits")],
    ),
    agent_tightens_only(row("git.pushNeedsApproval", G, &[ON])),
    // Updates, crash reports, the hub, the CLI.
    row("updates.check", N, &[ON]),
    row("updates.channel", N, &[pick(1, &["stable", "beta"])]),
    row("updates.interval", N, &[num(Some(6), 1, Some(168), "h")]),
    row(
        "updates.downloadStall",
        N,
        &[num(Some(60), 10, Some(600), "s")],
    ),
    row("crash.send", G, &[pick(0, &["ask", "always", "never"])]),
    // plan/05: the hub exits after hub.idleMinutes (10) with nothing to keep it up.
    row(
        "hub.idleShutdown",
        N,
        &[num(Some(10), 0, Some(1440), "min")],
    ),
    row(
        "hub.logRotate",
        N,
        &[
            named("size", num(Some(10), 1, Some(100), "MB")),
            named("files", num(Some(3), 1, Some(20), "files")),
        ],
    ),
    row("cli.unattendedAutoApprove", G, &[OFF]),
];

/// The row of `key`.
pub fn row_of(key: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.key == key)
}

/// Plan/18 §2: which way a protective or security row's part lets more (an agent may change it
/// that way only on the owner's card; the other way, at once).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loose {
    /// A higher value lets more (a choice: a later word); no limit is the most.
    Up,
    /// A lower value lets more (a choice: an earlier word).
    Down,
    /// No way is tighter: every change takes the card.
    Either,
}

use Loose::{Down, Either, Up};

/// Each protective and security row's parts, which way each lets more (plan/18 §2). A neutral
/// row has none: an agent changes it at once.
pub const LOOSE: &[(&str, &[Loose])] = &[
    ("agents.autoRelay", &[Up]),
    ("agents.messagesPerHour", &[Up]),
    ("agents.waitingReplies", &[Up]),
    ("agents.startsPerAgent", &[Up]),
    // "ask", "no": asking lets more.
    ("agents.nestedStart", &[Down]),
    // "off", "on": checking whose a connection is lets less.
    ("agents.treeCheck", &[Down]),
    ("agents.sameWorkHourly", &[Up]),
    ("agents.sameWorkStarts", &[Up]),
    ("agents.groupStarts", &[Up]),
    ("agents.groupRunning", &[Up]),
    // How long a reach card waits: longer is neither, it is how long the user has.
    ("agents.askTimeout", &[Either]),
    // After a denial, asking again waits this long: shorter lets an agent ask sooner.
    ("agents.denyCooldown", &[Down]),
    ("mcp.agentsMayStart", &[Up]),
    ("mcp.callsAtOnce", &[Up]),
    ("mcp.sameWorkFree", &[Up]),
    ("accounts.parallelPerAccount", &[Up]),
    // The warning shares: earlier or later warnings are neither.
    ("accounts.quotaWarn", &[Either]),
    ("projects.maxPerCall", &[Up]),
    ("projects.maxPerChat", &[Up]),
    ("projects.agentsMayCreate", &[Up]),
    ("projects.agentsMayClaim", &[Up]),
    ("jobs.maxConcurrent", &[Up]),
    ("jobs.perAccount", &[Up]),
    ("jobs.maxTimeoutMinutes", &[Up]),
    ("jobs.dailyTokens", &[Up]),
    ("jobs.dailyCost", &[Up]),
    // A job starts only with this share of the quota left: a lower one lets more.
    ("jobs.minQuotaLeft", &[Down]),
    // Sensitive data kept: longer keeps more.
    ("jobs.keepTranscriptsDays", &[Up]),
    ("chats.transcriptRetentionDays", &[Up]),
    ("phone.rateLimit", &[Up]),
    ("phone.pairingWindow", &[Up]),
    ("phone.pairingExpiryDays", &[Up]),
    ("remote.expiryHours", &[Up]),
    // "all", "pairing": ending only the pairing keeps more open.
    ("remote.whenExpired", &[Up]),
    ("machines.expiryHours", &[Up]),
    ("machines.pairWindow", &[Up]),
    ("machines.readsPerMinute", &[Up]),
    ("machines.agentMessagesHour", &[Up]),
    ("machines.agentStartsHour", &[Up]),
    ("machines.chainMax", &[Up]),
    ("machines.fileMax", &[Up]),
    ("machines.uploadMax", &[Up]),
    // An unseen machine is dropped after this many days: longer keeps it.
    ("machines.unseenDropDays", &[Up]),
    ("worktree.maxPerProject", &[Up]),
    // "off", "on": asking first is tighter.
    ("docker.destroyNeedsApproval", &[Down]),
    ("git.pushNeedsApproval", &[Down]),
    // "ask", "always", "never": no order of the three.
    ("crash.send", &[Either]),
    ("cli.unattendedAutoApprove", &[Up]),
];

/// Whether `new` (a row's value as kept, empty its default) lets no more than `old` in every
/// part, the way [`LOOSE`] says: what an agent changes at once. A row of no direction, a list,
/// or a part that is [`Loose::Either`] and changes, is never tighter.
pub fn tighter(key: &str, old: &[i64], new: &[i64]) -> bool {
    let (Some(r), Some((_, ways))) = (row_of(key), LOOSE.iter().find(|(k, _)| *k == key)) else {
        return false;
    };
    if r.list_most > 0 || ways.len() != r.parts.len() {
        return false;
    }
    let value = |kept: &[i64], i: usize| {
        if kept.is_empty() {
            r.parts[i].default
        } else {
            kept.get(i).copied()
        }
    };
    ways.iter().enumerate().all(|(i, way)| {
        let (o, n) = (value(old, i), value(new, i));
        if o == n {
            return true;
        }
        match way {
            // No limit lets the most.
            Up => match (o, n) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(o), Some(n)) => n <= o,
            },
            Down => match (o, n) {
                (Some(o), Some(n)) => n >= o,
                _ => false,
            },
            Either => false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Plan/18 §3's rows: each key (a cell's second name without a dot takes the first's area),
    /// its class letter and its default cell.
    fn plan_rows() -> BTreeMap<String, (char, String)> {
        let plan = include_str!("../../../../plan/18-limitler-tr.md");
        let table = plan
            .split("## 3. Tablo")
            .nth(1)
            .and_then(|t| t.split("\n## ").next())
            .expect("plan/18 §3");
        let mut rows = BTreeMap::new();
        for line in table.lines().filter(|l| l.starts_with("| `")) {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let (names, default, class) = (cells[1], cells[2], cells[6]);
            let class = class.chars().next().expect("a class");
            let mut area = "";
            for name in names.split('`').skip(1).step_by(2) {
                let key = if name.contains('.') {
                    area = name.split('.').next().unwrap();
                    name.to_string()
                } else {
                    format!("{area}.{name}")
                };
                rows.insert(key, (class, default.to_string()));
            }
        }
        rows
    }

    #[test]
    fn every_limit_of_plan_18_is_a_row_with_its_class_and_default() {
        let plan = plan_rows();
        let ours: BTreeMap<String, &Row> = ROWS.iter().map(|r| (r.key.to_string(), r)).collect();
        assert_eq!(ROWS.len(), ours.len(), "one row per key");
        let missing: Vec<&String> = plan.keys().filter(|k| !ours.contains_key(*k)).collect();
        let extra: Vec<&String> = ours.keys().filter(|k| !plan.contains_key(*k)).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "not here: {missing:?}; not in plan/18: {extra:?}"
        );
        for (key, (class, default)) in &plan {
            let r = ours[key];
            assert_eq!(r.class.letter(), *class, "{key}'s class");
            // A plain number in plan/18 (1.000 is a thousand) is the default of a one-part row.
            let plain: String = default.chars().filter(|c| *c != '.').collect();
            if let Ok(n) = plain.parse::<i64>()
                && r.parts.len() == 1
            {
                assert_eq!(r.parts[0].default, Some(n), "{key}'s default");
            }
        }
    }

    /// The stdio server does not read the registry yet (plan/18 §6): its bound is the row's
    /// default.
    #[test]
    fn the_stdio_servers_calls_at_once_are_the_rows_default() {
        let row = ROWS.iter().find(|r| r.key == "mcp.callsAtOnce").unwrap();
        assert_eq!(row.parts[0].default, Some(crate::mcp::CALLS_AT_ONCE as i64));
    }

    #[test]
    fn every_part_is_in_its_range_and_every_choice_has_its_words() {
        for r in ROWS {
            assert!(!r.parts.is_empty(), "{}", r.key);
            for p in r.parts {
                assert!(!p.unit.is_empty(), "{}", r.key);
                if let Some(max) = p.max {
                    assert!(p.min <= max, "{}", r.key);
                }
                if let Some(d) = p.default {
                    assert!(d >= p.min && p.max.is_none_or(|m| d <= m), "{}", r.key);
                }
                if !p.choices.is_empty() {
                    assert_eq!(p.max, Some(p.choices.len() as i64 - 1), "{}", r.key);
                }
            }
            assert_eq!(
                r.parts.len() > 1,
                r.parts.iter().all(|p| !p.name.is_empty()),
                "{}",
                r.key
            );
            for v in r.list_default {
                let p = r.parts[0];
                assert!(*v >= p.min && p.max.is_none_or(|m| *v <= m), "{}", r.key);
            }
        }
    }

    /// The limit history keeps a row's values ([`super::super::history`]): no row may hold the
    /// content of a path, an account or a token. A part is a whole number by its type; this
    /// keeps its unit a measure (a count, a size, a time, a rate, money, a share or a choice of
    /// the registry's own words) and no key's words naming such a thing. A row that needs one is
    /// not a limit: it is a setting of its own, never in this registry or its history.
    #[test]
    fn no_row_holds_a_path_an_account_or_a_token() {
        const MEASURES: &[&str] = &[
            // Counts.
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
            // Sizes, times, rates, money, shares, a port number, a choice.
            "KB",
            "MB",
            "GB",
            "px",
            "s",
            "min",
            "h",
            "hour",
            "days",
            "fps",
            "agents/h",
            "messages/h",
            "reads/min",
            "requests/10 s",
            "USD",
            "percent",
            "port",
            "choice",
        ];
        const CONTENT: &[&str] = &[
            "path",
            "dir",
            "directory",
            "folder",
            "home",
            "account",
            "email",
            "mail",
            "user",
            "login",
            "name",
            "id",
            "token",
            "secret",
            "password",
            "credential",
            "url",
            "host",
            "address",
        ];
        let words = |key: &str| -> Vec<String> {
            let mut out = Vec::new();
            for seg in key.split('.') {
                let mut w = String::new();
                for c in seg.chars() {
                    if c.is_ascii_uppercase() && !w.is_empty() {
                        out.push(std::mem::take(&mut w));
                    }
                    w.push(c.to_ascii_lowercase());
                }
                out.push(w);
            }
            out
        };
        let content_in = |r: &Row| -> Option<String> {
            let w = words(r.key);
            for (i, word) in w.iter().enumerate() {
                // "…PerAccount" scopes a count; it holds no account.
                let scope = i > 0 && w[i - 1] == "per";
                if !scope && CONTENT.contains(&word.as_str()) {
                    return Some(format!("{}: {word:?} names what it holds", r.key));
                }
            }
            for p in r.parts {
                if !MEASURES.contains(&p.unit) {
                    return Some(format!("{}: unit {:?} is not a measure", r.key, p.unit));
                }
                for c in p.choices {
                    if !c.chars().all(|c| c.is_ascii_lowercase()) || CONTENT.contains(c) {
                        return Some(format!("{}: choice {c:?}", r.key));
                    }
                }
            }
            None
        };
        for r in ROWS {
            assert_eq!(content_in(r), None);
        }
        // Such a row is caught: by its key's words, its unit or a choice.
        const PATH: &[Part] = &[num(None, 0, None, "path")];
        const RUN_AS: &[Part] = &[pick(0, &["owner", "account"])];
        for (r, why) in [
            (row("projects.defaultFolder", N, &[OFF]), "\"folder\""),
            (row("accounts.githubToken", G, &[OFF]), "\"token\""),
            (row("ui.theme", N, PATH), "unit \"path\""),
            (row("jobs.runAs", K, RUN_AS), "choice"),
        ] {
            let got = content_in(&r).unwrap_or_default();
            assert!(got.contains(why), "{}: {got:?}", r.key);
        }
    }

    /// Plan/18 §2: every protective and security row says which way each part lets more, and a
    /// neutral row none.
    #[test]
    fn every_protective_and_security_row_says_which_way_it_lets_more() {
        for r in ROWS {
            let ways = LOOSE.iter().find(|(k, _)| *k == r.key).map(|(_, w)| *w);
            match r.class {
                Class::Neutral => assert_eq!(ways, None, "{}: a neutral row has none", r.key),
                _ => {
                    let ways = ways.unwrap_or_else(|| panic!("{}: which way?", r.key));
                    assert_eq!(ways.len(), r.parts.len(), "{}", r.key);
                }
            }
        }
        let keys: std::collections::HashSet<&str> = LOOSE.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys.len(), LOOSE.len(), "one entry per key");
    }

    #[test]
    fn only_the_two_rows_plan_18_keeps_from_agents_are_tightened_only() {
        let only: Vec<&str> = ROWS
            .iter()
            .filter(|r| r.agent_tightens_only)
            .map(|r| r.key)
            .collect();
        assert_eq!(
            only,
            ["docker.destroyNeedsApproval", "git.pushNeedsApproval"]
        );
        for key in only {
            assert_eq!(row_of(key).unwrap().class, Class::Security, "{key}");
            // Turning it on is tighter (an agent may); turning it off is not.
            assert!(
                tighter(key, &[0], &[1]) && !tighter(key, &[], &[0]),
                "{key}"
            );
        }
    }

    #[test]
    fn a_change_is_tighter_only_the_way_its_row_lets_less() {
        // Up: lower is tighter; the default counts when nothing is set.
        assert!(tighter("agents.messagesPerHour", &[], &[10]));
        assert!(!tighter("agents.messagesPerHour", &[], &[100]));
        assert!(tighter("agents.messagesPerHour", &[100], &[]), "back to 30");
        // No limit is the loosest.
        assert!(tighter("accounts.parallelPerAccount", &[], &[4]));
        assert!(!tighter("accounts.parallelPerAccount", &[4], &[]));
        // Down: higher is tighter; a choice by its index.
        assert!(tighter("jobs.minQuotaLeft", &[], &[50]));
        assert!(!tighter("jobs.minQuotaLeft", &[], &[10]));
        assert!(
            tighter("git.pushNeedsApproval", &[0], &[1]),
            "asking first again"
        );
        assert!(
            !tighter("git.pushNeedsApproval", &[], &[0]),
            "not asking first"
        );
        assert!(tighter("agents.nestedStart", &[], &[1]), "ask → no");
        // Either, a list, a neutral row: never.
        assert!(!tighter("crash.send", &[], &[2]));
        assert!(!tighter("accounts.quotaWarn", &[], &[90]));
        assert!(!tighter("ui.fontSize", &[], &[10]));
    }
}
