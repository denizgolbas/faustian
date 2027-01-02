//! `faustian mcp clients list|add|remove|grants` (CLI-1.13): the MCP clients outside Faustian,
//! in v2's words (its `mcp-server/clients.js` and their texts in `extension/i18n.js`). v2 did
//! this in the window only; here the user's terminal asks, and the hub puts each change on an
//! owner card in the window that started it (plan/19 §3c, "Sahip kartı"): allowed, it is done;
//! rejected or unanswered, the hub refuses it and nothing is written (`refused`, exit 5).
//!
//! The token of a new client is written once: on stdout in `add`'s answer, in one line of its
//! settings; with `--json`, in `add`'s document alone. No other command has it, and no note does.

use super::read::{Paint, ready, value};
use crate::ctx::Ctx;
use crate::docs::{
    McpClientAddDoc, McpClientGrantsDoc, McpClientListDoc, McpClientRemoveDoc, McpClientRow,
};
use crate::exit::{CliError, code};
use clap::ArgMatches;
use serde_json::{Map, Value, json};
use std::time::Duration;

/// The grants an outside client is given (v2's `GRANTS`) and their names (v2's `mcpGrant.*`),
/// in v2's order. `mcpServers` is v3's (98k3ly): a client the hub lists with it shows it; the
/// op table does not take it in `grants` yet, so `--grant` does not.
const GRANTS: [(&str, &str); 8] = [
    ("read", "Read"),
    ("message", "Message"),
    ("autoChats", "Message automatic chats"),
    ("start", "Start agents"),
    ("permissions", "Answer permissions"),
    ("jobs", "Jobs"),
    ("jobsAdmin", "Change jobs"),
    ("mcpServers", "Change MCP servers"),
];

/// The words `--grant` and `--revoke` take: the op table's `grants` (`mcpClients.add`).
pub const GRANT_WORDS: [&str; 7] = [
    "read",
    "message",
    "autoChats",
    "start",
    "permissions",
    "jobs",
    "jobsAdmin",
];

/// What a new client may do when no `--grant` is given (v2's `DEFAULT_GRANTS`).
const DEFAULT_GRANTS: [&str; 2] = ["read", "message"];

/// How long a change waits for the owner's card: the hub ends the card after 2 minutes
/// (`owner_card_expired`) and answers then, so this only outlasts it.
const CARD_WAIT: Duration = Duration::from_secs(300);

/// The note while the owner's card is open (on stderr; none with `-q`).
const ASKING: &str =
    "Waiting for the owner to allow this in the Faustian window (2 minutes at most)…";

fn strings(m: &ArgMatches, id: &str) -> Vec<String> {
    m.try_get_many::<String>(id)
        .ok()
        .flatten()
        .map(|v| v.cloned().collect())
        .unwrap_or_default()
}

/// v2's `grantNames`: the names of the grants on, or "nothing".
fn grant_names(grants: &Map<String, Value>) -> String {
    let on: Vec<&str> = GRANTS
        .iter()
        .filter(|(g, _)| grants.get(*g) == Some(&Value::Bool(true)))
        .map(|(_, name)| *name)
        .collect();
    if on.is_empty() {
        "nothing".into()
    } else {
        on.join(", ")
    }
}

/// `--grant`/`--revoke`'s words, checked.
fn grant_words(m: &ArgMatches, id: &str) -> Result<Vec<&'static str>, CliError> {
    strings(m, id)
        .iter()
        .flat_map(|v| v.split(',').map(str::trim).filter(|w| !w.is_empty()))
        .map(|w| {
            GRANT_WORDS
                .iter()
                .find(|g| g.eq_ignore_ascii_case(w))
                .copied()
                .ok_or_else(|| {
                    CliError::usage(format!(
                        "--{id} must be one of {}, not {w}",
                        GRANT_WORDS.join(", ")
                    ))
                })
        })
        .collect()
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn object(v: &Value, key: &str) -> Map<String, Value> {
    v.get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The hub's clients (`mcpClients.list`), v2's list being a bare array.
fn clients(ctx: &mut Ctx) -> Result<Vec<Value>, CliError> {
    Ok(match ctx.call("mcpClients.list", json!({}))? {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.shift_remove("clients") {
            Some(Value::Array(a)) => a,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    })
}

/// `<client>`: its id, its name (any case), or the start of its id.
fn resolve(list: &[Value], handle: &str) -> Result<Value, CliError> {
    let handle = handle.trim();
    if handle.is_empty() {
        return Err(CliError::usage("which MCP client? Give its name or id"));
    }
    let lower = handle.to_lowercase();
    let tries: [&dyn Fn(&Value) -> bool; 3] = [
        &|c| text(c, "id") == handle,
        &|c| text(c, "name").to_lowercase() == lower,
        &|c| text(c, "id").starts_with(handle),
    ];
    for t in tries {
        let hits: Vec<&Value> = list.iter().filter(|c| t(c)).collect();
        match hits.len() {
            0 => continue,
            1 => return Ok(hits[0].clone()),
            n => {
                let names: Vec<String> = hits
                    .iter()
                    .map(|c| format!("{} ({})", text(c, "name"), text(c, "id")))
                    .collect();
                return Err(CliError::new(
                    "ambiguous",
                    code::NOT_FOUND,
                    format!("{handle} names {n} MCP clients: {}", names.join(", ")),
                ));
            }
        }
    }
    Err(CliError::new(
        "not-found",
        code::NOT_FOUND,
        format!("no MCP client named {handle}"),
    ))
}

/// A time in ms since the epoch, as `2027-01-02 09:30 UTC`.
fn when(ms: u64) -> String {
    let secs = ms / 1000;
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Days since 1970-01-01 to a civil date (proleptic Gregorian), by 400-year eras.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        rest / 3600,
        rest % 3600 / 60
    )
}

fn row(c: &Value) -> McpClientRow {
    let n = |k: &str| c.get(k).and_then(Value::as_u64);
    McpClientRow {
        id: text(c, "id"),
        name: text(c, "name"),
        grants: object(c, "grants"),
        created: n("created"),
        last_seen: n("lastSeen"),
        online: n("online"),
    }
}

/// `faustian mcp clients list`: each client, its grants and when it last connected (v2's
/// `manage` list).
pub fn clients_list(ctx: &mut Ctx, _m: &ArgMatches) -> Result<i32, CliError> {
    ready(ctx, None)?;
    let doc = McpClientListDoc {
        clients: clients(ctx)?.iter().map(row).collect(),
    };
    if doc.clients.is_empty() && !ctx.out.json {
        ctx.out.note("No MCP client is connected yet.");
        return Ok(code::OK);
    }
    let p = Paint(ctx.out.color);
    ctx.out.doc(&doc, |w| {
        for c in &doc.clients {
            let dot = if c.online.unwrap_or(0) > 0 {
                "● "
            } else {
                ""
            };
            let seen = match c.last_seen {
                Some(ms) if ms > 0 => format!("last connected {}", when(ms)),
                _ => "never connected".into(),
            };
            writeln!(
                w,
                "{dot}{} {}  {}  {}",
                p.bold(&c.name),
                p.dim(&format!("({})", c.id)),
                grant_names(&c.grants),
                p.dim(&seen)
            )?;
        }
        Ok(())
    })?;
    Ok(code::OK)
}

/// `faustian mcp clients add --name N [--grant G]...`: the owner allows it on a card, then the
/// settings the client needs, its token once (v2's `connect` and `showSettings`).
pub fn clients_add(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let name = value(m, "name").unwrap_or_default();
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(CliError::usage("Enter a name."));
    }
    let asked = grant_words(m, "grant")?;
    let on: Vec<&str> = if asked.is_empty() {
        DEFAULT_GRANTS.to_vec()
    } else {
        asked
    };
    let grants: Map<String, Value> = GRANT_WORDS
        .iter()
        .map(|g| (g.to_string(), Value::Bool(on.contains(g))))
        .collect();
    ready(ctx, None)?;
    ctx.out.note(ASKING);
    let made = ctx.call_within(
        "mcpClients.add",
        json!({"name": name, "grants": grants}),
        Some(CARD_WAIT),
    )?;
    let args: Vec<String> = made
        .get("args")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let doc = McpClientAddDoc {
        id: text(&made, "id"),
        name: match text(&made, "name") {
            n if n.is_empty() => name,
            n => n,
        },
        token: text(&made, "token"),
        grants,
        command: text(&made, "command"),
        args,
    };
    if doc.token.is_empty() {
        return Err(CliError::failed("the hub gave no token for the new client"));
    }
    let p = Paint(ctx.out.color);
    let shown: Vec<String> = std::iter::once(&doc.command)
        .chain(&doc.args)
        .map(|a| {
            if a.chars().any(char::is_whitespace) {
                serde_json::to_string(a).unwrap_or_else(|_| a.clone())
            } else {
                a.clone()
            }
        })
        .collect();
    ctx.out.doc(&doc, |w| {
        writeln!(w, "{}", p.bold(&format!("Connect {}", doc.name)))?;
        writeln!(
            w,
            "Put these into the client's settings, then restart the client. The token is shown \
             only now and Faustian keeps only a hash of it: copy it now. To cut the client off, \
             remove it with: faustian mcp clients remove {}",
            doc.id
        )?;
        writeln!(w, "It may: {}.", grant_names(&doc.grants))?;
        writeln!(w)?;
        writeln!(
            w,
            "{}",
            p.dim("Cursor and others: this command and variable")
        )?;
        writeln!(w, "command: {}", shown.join(" "))?;
        writeln!(w, "FAUSTIAN_MCP_TOKEN={}", doc.token)
    })?;
    Ok(code::OK)
}

/// `faustian mcp clients remove <client>`: the owner allows it on a card; its token opens
/// nothing from then on and its connections are cut (v2's `mcpClientRemoved`).
pub fn clients_remove(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    ready(ctx, None)?;
    let list = clients(ctx)?;
    let c = resolve(&list, &value(m, "client").unwrap_or_default())?;
    let doc = McpClientRemoveDoc {
        id: text(&c, "id"),
        name: text(&c, "name"),
    };
    ctx.out.note(format!(
        "Remove {}? It is cut off at once. {ASKING}",
        doc.name
    ));
    ctx.call_within(
        "mcpClients.remove",
        json!({"client": doc.id}),
        Some(CARD_WAIT),
    )?;
    ctx.out
        .doc(&doc, |w| writeln!(w, "{} is removed.", doc.name))?;
    Ok(code::OK)
}

/// `faustian mcp clients grants <client> [--grant G]... [--revoke G]...`: what it may do; with
/// `--grant`/`--revoke`, those change on the owner's card and the others stay (v2's
/// `mcpGrantsSaved`).
pub fn clients_grants(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let give = grant_words(m, "grant")?;
    let take = grant_words(m, "revoke")?;
    if let Some(both) = give.iter().find(|g| take.contains(g)) {
        return Err(CliError::usage(format!(
            "{both} is both in --grant and in --revoke"
        )));
    }
    ready(ctx, None)?;
    let list = clients(ctx)?;
    let c = resolve(&list, &value(m, "client").unwrap_or_default())?;
    let (id, name) = (text(&c, "id"), text(&c, "name"));
    let changed = !give.is_empty() || !take.is_empty();
    let grants = if changed {
        let mut asked = Map::new();
        for g in &give {
            asked.insert(g.to_string(), Value::Bool(true));
        }
        for g in &take {
            asked.insert(g.to_string(), Value::Bool(false));
        }
        ctx.out.note(ASKING);
        let done = ctx.call_within(
            "mcpClients.update",
            json!({"client": id, "grants": asked}),
            Some(CARD_WAIT),
        )?;
        match done.get("grants").and_then(Value::as_object) {
            Some(g) => g.clone(),
            None => {
                let mut g = object(&c, "grants");
                g.extend(asked);
                g
            }
        }
    } else {
        object(&c, "grants")
    };
    let doc = McpClientGrantsDoc {
        id,
        name,
        grants,
        changed,
    };
    ctx.out.doc(&doc, |w| {
        if doc.changed {
            writeln!(
                w,
                "Saved. {} may now: {}.",
                doc.name,
                grant_names(&doc.grants)
            )
        } else {
            writeln!(w, "{} may: {}.", doc.name, grant_names(&doc.grants))
        }
    })?;
    Ok(code::OK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_a_utc_date_and_minute() {
        assert_eq!(when(0), "1970-01-01 00:00 UTC");
        assert_eq!(when(951_782_400_000), "2000-02-29 00:00 UTC");
        assert_eq!(when(1_798_882_200_000), "2027-01-02 09:30 UTC");
    }

    #[test]
    fn grant_names_are_v2s_in_v2s_order() {
        let g = json!({"start": true, "read": true, "jobsAdmin": false});
        assert_eq!(grant_names(g.as_object().unwrap()), "Read, Start agents");
        assert_eq!(grant_names(&Map::new()), "nothing");
    }

    #[test]
    fn a_client_by_id_name_or_id_start() {
        let list = [
            json!({"id": "c1a", "name": "Cursor"}),
            json!({"id": "c1b", "name": "Claude Desktop"}),
        ];
        let name = |h: &str| text(&resolve(&list, h).unwrap(), "name");
        assert_eq!(name("c1b"), "Claude Desktop");
        assert_eq!(name("cursor"), "Cursor");
        assert_eq!(name("c1a"), "Cursor");
        let amb = resolve(&list, "c1").unwrap_err();
        assert_eq!((amb.code.as_str(), amb.exit), ("ambiguous", 4));
        let none = resolve(&list, "Codex").unwrap_err();
        assert_eq!((none.code.as_str(), none.exit), ("not-found", 4));
    }
}
