//! What the CLI says about itself: `version`, `help`, `schema`, and `call`, the raw way to any
//! op (plan/11 §3.3 "Introspection and escape").

use crate::ctx::Ctx;
use crate::docs::{self, CallDoc, HelpDoc, SchemaDoc, VersionDoc, VersionHub};
use crate::exit::{CliError, code};
use crate::output::SCHEMA_V;
use crate::tree;
use clap::ArgMatches;
use faustian_hub_life::{HubStatus, SystemClock};
use serde_json::{Map, Value};
use std::io::Read;

/// The channel this build belongs to (its data root is `~/.faustian-preview`).
pub const CHANNEL: &str = "preview";

/// `faustian --version`'s line: the version first, as v2 gave it (scripts match `^\d+\.\d+`).
pub fn version_line() -> String {
    format!(
        "{} (faustian, protocol {}, schema v{SCHEMA_V}, {CHANNEL})\n",
        env!("CARGO_PKG_VERSION"),
        faustian_proto::PROTOCOL
    )
}

/// `faustian version`: this CLI, and the hub as its `hub.json` says (no connection, so it answers
/// also when the hub does not).
pub fn version(ctx: &mut Ctx, _: &ArgMatches) -> Result<i32, CliError> {
    let hub = ctx
        .global
        .root()
        .ok()
        .and_then(|r| HubStatus::read(&r, &SystemClock).ok());
    let doc = VersionDoc {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: faustian_proto::PROTOCOL,
        min_protocol: faustian_proto::MIN_PROTOCOL,
        schema: SCHEMA_V,
        channel: CHANNEL.into(),
        hub: VersionHub {
            running: hub.as_ref().is_some_and(|h| h.running),
            version: hub
                .as_ref()
                .filter(|h| h.running)
                .and_then(|h| h.version.clone()),
            protocol: hub.as_ref().filter(|h| h.running).and_then(|h| h.protocol),
        },
    };
    ctx.out.doc(&doc, |w| {
        w.write_all(version_line().as_bytes())?;
        match (&doc.hub.version, doc.hub.protocol) {
            (Some(v), Some(p)) => writeln!(w, "hub {v} (protocol {p})"),
            (Some(v), None) => writeln!(w, "hub {v}"),
            _ if doc.hub.running => writeln!(w, "hub running"),
            _ => writeln!(w, "hub not running"),
        }
    })?;
    Ok(code::OK)
}

fn strings(m: &ArgMatches, id: &str) -> Vec<String> {
    m.get_many::<String>(id)
        .map(|v| v.cloned().collect())
        .unwrap_or_default()
}

/// `faustian help [words]... [--all] [--agents]`; with `--json`, the tree as data.
pub fn help(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let words = strings(m, "words");
    if ctx.global.json {
        let prefix = words.join(" ");
        let commands: Vec<_> = tree::tree_commands()
            .into_iter()
            .filter(|c| {
                prefix.is_empty() || c.name == prefix || c.name.starts_with(&format!("{prefix} "))
            })
            .collect();
        if commands.is_empty() {
            return Err(unknown_words(&words));
        }
        let doc = HelpDoc {
            name: "faustian".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            globals: tree::global_specs(),
            nouns: tree::tree_nouns()
                .into_iter()
                .filter(|n| prefix.is_empty() || words.first().is_some_and(|w| w == n.word))
                .collect(),
            commands,
            exit_codes: crate::exit::EXITS
                .iter()
                .map(|(code, _, meaning)| (code.to_string(), Value::String((*meaning).into())))
                .collect(),
        };
        ctx.out.doc(&doc, |_| Ok(()))?;
        return Ok(code::OK);
    }
    let text = if m.get_flag("agents") {
        AGENTS.to_string()
    } else if m.get_flag("all") {
        all_text()
    } else {
        help_text(&words, ctx.out.color).ok_or_else(|| unknown_words(&words))?
    };
    ctx.out.text(&text)?;
    Ok(code::OK)
}

fn unknown_words(words: &[String]) -> CliError {
    CliError::usage(format!(
        "no command `faustian {}`; `faustian help --all` lists them",
        words.join(" ")
    ))
}

/// The help of the node at `words` (the root for none), as clap renders it.
pub fn help_text(words: &[String], color: bool) -> Option<String> {
    let mut node = tree::command().color(if color {
        clap::ColorChoice::Always
    } else {
        clap::ColorChoice::Never
    });
    node.build();
    let mut at = &mut node;
    for w in words {
        at = at.find_subcommand_mut(w)?;
    }
    let mut at = at.clone();
    Some(if color {
        at.render_long_help().ansi().to_string()
    } else {
        at.render_long_help().to_string()
    })
}

/// Every command, one a line.
fn all_text() -> String {
    let cmds: Vec<_> = tree::tree_commands()
        .into_iter()
        .filter(|c| !c.hidden)
        .collect();
    let width = cmds.iter().map(|c| c.name.len()).max().unwrap_or(0);
    let mut s = String::new();
    for c in cmds {
        let mark = if c.implemented { ' ' } else { '·' };
        s.push_str(&format!("{mark} faustian {:width$}  {}\n", c.name, c.about));
    }
    s.push_str("\n· not in this build yet (it says not-available, exit 1)\n");
    s
}

/// `faustian help --agents`: what an agent needs, short.
const AGENTS: &str = "\
faustian for agents

  Use --json: every command prints one JSON document ({\"v\":1,\"type\":…,\"ok\":…}), a
  stream prints one per line, and an error with --json is a document on stdout too.
  `faustian help --json` is the whole tree; `faustian schema` the documents' JSON Schema.

  Exit codes: 0 ok, 1 failed, 2 usage, 3 not running, 4 not found, 5 not allowed,
  6 permission, 7 skipped, 8 offline, 9 no window, 10 protocol, 11 conflict, 12 limit,
  13 auth, 124 timeout, 130 interrupted.

  Inside a Faustian chat, FAUSTIAN_CHAT and FAUSTIAN_CHAT_TOKEN are set: commands act as
  that chat, with its grants. -m COMPUTER acts on a paired computer; -y confirms.
";

/// `faustian call <op> [--args JSON|-]`: the op's answer as it is.
pub fn call(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let op = m
        .get_one::<String>("op")
        .cloned()
        .ok_or_else(|| CliError::usage("name an op: faustian call <op>"))?;
    if m.get_flag("stream") {
        return Err(CliError::not_available(
            "`faustian call --stream` is not in this build yet",
        ));
    }
    let args = match m.get_one::<String>("args").map(String::as_str) {
        None => Value::Object(Map::new()),
        Some("-") => {
            let mut s = String::new();
            std::io::stdin()
                .read_to_string(&mut s)
                .map_err(|e| CliError::failed(format!("cannot read stdin: {e}")))?;
            parse_args(&s)?
        }
        Some(s) => parse_args(s)?,
    };
    let data = ctx.call(&op, args)?;
    let doc = CallDoc { op, data };
    ctx.out.doc(&doc, |w| {
        let s = serde_json::to_string_pretty(&doc.data).map_err(std::io::Error::other)?;
        writeln!(w, "{s}")
    })?;
    Ok(code::OK)
}

fn parse_args(s: &str) -> Result<Value, CliError> {
    match serde_json::from_str::<Value>(s) {
        Ok(v @ Value::Object(_)) => Ok(v),
        Ok(_) => Err(CliError::usage("--args: give a JSON object")),
        Err(e) => Err(CliError::usage(format!("--args: not JSON: {e}"))),
    }
}

const OPS_JSON: &str = include_str!("../../../../schema/ops.json");
const EVENTS_JSON: &str = include_str!("../../../../schema/hub/events.json");
const ITEMS_JSON: &str = include_str!("../../../../schema/chat-items.json");

/// `faustian schema [command] [--ops|--events|--items]`: the CLI's output schema (or one
/// command's documents), the hub's ops, its events, or chat items.
pub fn schema(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let picked: Vec<(&str, &str)> = [
        ("ops", OPS_JSON),
        ("events", EVENTS_JSON),
        ("items", ITEMS_JSON),
    ]
    .into_iter()
    .filter(|(f, _)| m.get_flag(f))
    .collect();
    let command = Some(strings(m, "command").join(" ")).filter(|c| !c.is_empty());
    if picked.len() + usize::from(command.is_some()) > 1 {
        return Err(CliError::usage(
            "give one of: a command, --ops, --events, --items",
        ));
    }
    let (name, text) = match (picked.first(), command) {
        // The same bytes on every platform: a Windows checkout may give the file CRLF.
        (Some((name, text)), _) => (name.to_string(), text.replace("\r\n", "\n")),
        (None, Some(c)) => {
            // A command (`"chat list"`, `chat list`) or its document's type (`chat.list`).
            let words: Vec<String> = c
                .split(|ch: char| ch.is_whitespace() || ch == '.')
                .filter(|w| !w.is_empty())
                .map(str::to_string)
                .collect();
            let cmd = tree::canonical(&words).ok_or_else(|| unknown_words(&words))?;
            let kind = cmd.path.replace(' ', ".");
            // The whole file with its root naming this command's type: self-contained, since a
            // type's fields refer to other `$defs`.
            let mut all = docs::cli_output_schema();
            if all["$defs"].get(&kind).is_none() {
                return Err(CliError::not_available(format!(
                    "`faustian {}` has no document schema in this build yet",
                    cmd.path
                )));
            }
            let root = all.as_object_mut().expect("the schema is an object");
            root.remove("oneOf");
            root.insert("$ref".into(), Value::String(format!("#/$defs/{kind}")));
            let s = serde_json::to_string_pretty(&all).expect("a value serializes");
            ("cli-output".to_string(), format!("{s}\n"))
        }
        (None, None) => ("cli-output".to_string(), docs::cli_output_schema_text()),
    };
    if ctx.global.json {
        let schema: Value = serde_json::from_str(&text)
            .map_err(|e| CliError::failed(format!("schema {name}: {e}")))?;
        ctx.out.doc(&SchemaDoc { name, schema }, |_| Ok(()))?;
    } else {
        ctx.out.text(&text)?;
    }
    Ok(code::OK)
}
