//! `faustian ui …`: the app's UI. `ui keymap check` reads files only, so it runs whether or not
//! the app does (it never exits 9 `no-window`).

use crate::ctx::Ctx;
use crate::docs::{KeymapBinding, KeymapCheckDoc, KeymapConflict, KeymapDropped, KeymapInvalid};
use crate::exit::{CliError, code};
use clap::ArgMatches;
use fa_actions::conflicts::Conflict;
use fa_actions::keymap::{Binding, Layer, Os};
use std::io::Write;

fn this_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Mac
    } else if cfg!(windows) {
        Os::Win
    } else {
        Os::Linux
    }
}

fn os_word(os: Os) -> &'static str {
    match os {
        Os::Mac => "mac",
        Os::Win => "win",
        Os::Linux => "linux",
    }
}

fn binding(b: &Binding) -> KeymapBinding {
    KeymapBinding {
        action: b.action.clone(),
        args: b.args.clone(),
        when: b.when_text.clone(),
        layer: b.layer.name().to_string(),
    }
}

fn conflict(c: &Conflict) -> KeymapConflict {
    KeymapConflict {
        keys: c.keys.join(" "),
        loser: binding(&c.loser),
        winner: binding(&c.winner),
    }
}

/// `faustian ui keymap check [file]`: the file (the data root's keymap.json when none is given;
/// none there is the defaults alone) over VS Code's base and Faustian's keys on this OS.
/// Exit 0 when clean, 1 when not; a file given that does not exist is 4 `not-found`.
pub fn keymap_check(ctx: &mut Ctx, m: &ArgMatches) -> Result<i32, CliError> {
    let path = match m.get_one::<String>("file") {
        Some(f) => Some(std::path::PathBuf::from(f)),
        None => {
            let p = ctx.global.root()?.path().join("keymap.json");
            p.exists().then_some(p)
        }
    };
    let text = match &path {
        Some(p) => Some(std::fs::read_to_string(p).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CliError::new(
                    "not-found",
                    code::NOT_FOUND,
                    format!("no file {}", p.display()),
                )
            } else {
                CliError::new(
                    "io",
                    code::FAILED,
                    format!("cannot read {}: {e}", p.display()),
                )
            }
        })?),
        None => None,
    };
    let os = this_os();
    let check = fa_actions::layers::check_user(text.as_deref(), os)
        .map_err(|e| CliError::failed(format!("the shipped key maps do not read: {e}")))?;
    let doc = KeymapCheckDoc {
        file: path.as_ref().map(|p| p.display().to_string()),
        os: os_word(os).into(),
        clean: check.clean(),
        invalid: check.invalid.as_ref().map(|i| KeymapInvalid {
            line: i.line,
            column: i.column,
            message: i.message.clone(),
        }),
        taken: check.taken,
        dropped: check
            .dropped
            .iter()
            .map(|d| KeymapDropped {
                key: d.key.clone(),
                command: d.command.clone(),
                reason: d.why.reason(),
            })
            .collect(),
        bindings: check.bindings,
        duplicates: check.conflicts.duplicates.iter().map(conflict).collect(),
        shadowed: check.conflicts.shadowed.iter().map(conflict).collect(),
    };
    // The sentence the app's notice says too.
    let notice = check
        .invalid
        .as_ref()
        .map(|i| i.notice(fa_actions::Locale::En));
    ctx.out
        .doc(&doc, |w| text_form(w, &doc, notice.as_deref()))?;
    Ok(if doc.clean { code::OK } else { code::FAILED })
}

fn text_form(w: &mut dyn Write, d: &KeymapCheckDoc, notice: Option<&str>) -> std::io::Result<()> {
    match &d.file {
        Some(f) => writeln!(w, "{f}: {}", if d.clean { "clean" } else { "not clean" })?,
        None => writeln!(
            w,
            "No keymap.json: the default keys, {}",
            if d.clean { "clean" } else { "not clean" }
        )?,
    }
    if let Some(n) = notice {
        writeln!(w, "  {n}")?;
    }
    writeln!(
        w,
        "  {} entries taken, {} not; {} bindings in force ({})",
        d.taken,
        d.dropped.len(),
        d.bindings,
        d.os
    )?;
    for x in &d.dropped {
        writeln!(w, "  not taken: {} {}: {}", x.key, x.command, x.reason)?;
    }
    for c in &d.duplicates {
        writeln!(
            w,
            "  duplicate: {}: {} ({}) never runs, {} does",
            c.keys, c.loser.action, c.loser.layer, c.winner.action
        )?;
    }
    // The user's own shadowing is listed; the Faustian keys over VS Code's are counted.
    let user = Layer::User.name();
    let (mine, rest): (Vec<_>, Vec<_>) = d
        .shadowed
        .iter()
        .partition(|c| c.loser.layer == user || c.winner.layer == user);
    for c in mine {
        writeln!(
            w,
            "  shadowed: {}: {} ({}) gives way to {} ({})",
            c.keys, c.loser.action, c.loser.layer, c.winner.action, c.winner.layer
        )?;
    }
    if !rest.is_empty() {
        writeln!(
            w,
            "  {} default bindings give way to Faustian's keys (--json lists them)",
            rest.len()
        )?;
    }
    Ok(())
}
