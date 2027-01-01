//! egt6g1 (CLI-1.2, CLI-1.3): the `faustian` command (plan/11).
//!
//! - [`spec`]: every command as data; [`tree`]: the clap tree built from it, v2's words, the
//!   global flags and what argv with no command runs.
//! - [`ctx`]: the global flags read once, and the hub reached on first use.
//! - [`output`]: documents with `v`/`type`/`ok`, errors, streams, `--fields`, colour, a closed
//!   stdout; [`exit`]: the exit-code table; [`docs`]: the document types and the schema.
//! - [`cmd`]: the handlers, by path.

pub mod cmd;
pub mod ctx;
pub mod docs;
pub mod exit;
pub mod output;
pub mod spec;
pub mod tree;

use crate::ctx::{Ctx, Env, Global};
use crate::exit::{CliError, code};
use crate::output::{BROKEN_PIPE, Output};
use clap::error::ErrorKind;
use std::io::{self, IsTerminal, Write};

/// An environment variable of this process, unless empty.
pub fn process_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Runs `faustian` with `argv` (the program first) on this process's stdio and environment.
pub fn run(argv: Vec<String>) -> i32 {
    let tty = io::stdout().is_terminal();
    run_io(
        argv,
        &process_env,
        tty,
        Box::new(io::stdout()),
        Box::new(io::stderr()),
    )
}

/// Whether argv or the environment asks for colour before the flags are read (clap's own help
/// and errors).
fn early_colour(argv: &[String], env: Env, tty: bool) -> bool {
    let has = |f: &str| argv.iter().take_while(|a| *a != "--").any(|a| a == f);
    output::colour(
        has("--color"),
        has("--no-color"),
        env("NO_COLOR").as_deref(),
        tty,
    )
}

/// Whether argv or the environment asks for JSON, read before the flags parse (a usage error
/// is a document then).
fn early_json(argv: &[String], env: Env) -> bool {
    argv.iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--json")
        || env("FAUSTIAN_JSON").is_some_and(|v| {
            !matches!(
                v.to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off" | "n" | "f"
            )
        })
}

/// [`run`] with the environment and writers given.
pub fn run_io(
    argv: Vec<String>,
    env: Env,
    tty: bool,
    mut out: Box<dyn Write>,
    mut err: Box<dyn Write>,
) -> i32 {
    let argv = tree::prepare(argv);
    let color = early_colour(&argv, env, tty);
    let root = tree::command().color(if color {
        clap::ColorChoice::Always
    } else {
        clap::ColorChoice::Never
    });
    let m = match root.try_get_matches_from(&argv) {
        Ok(m) => m,
        Err(e) => {
            let text = if color {
                e.render().ansi().to_string()
            } else {
                e.render().to_string()
            };
            if matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) {
                return finish_text(&mut out, &text);
            }
            if early_json(&argv, env) {
                let message = usage_message(&text);
                let mut o = Output::with(true, false, false, None, out, err);
                o.error(&CliError::usage(message));
            } else {
                let _ = err.write_all(text.as_bytes());
            }
            return code::USAGE;
        }
    };
    let (words, leaf) = tree::words(&m);
    let global = match Global::read(leaf, env) {
        Ok(g) => g,
        Err(e) => {
            let mut o = Output::with(early_json(&argv, env), false, false, None, out, err);
            o.error(&e);
            return e.exit;
        }
    };
    let color = output::colour(
        global.color,
        global.no_color,
        env("NO_COLOR").as_deref(),
        tty,
    );
    if global.version && !global.json {
        return finish_text(&mut out, &cmd::introspect::version_line());
    }
    let mut cmd = if global.version {
        spec::find("version")
    } else {
        tree::canonical(&words)
    };
    if words.is_empty() && !global.version {
        let help = cmd::introspect::help_text(&[], color).unwrap_or_default();
        return finish_text(&mut out, &help);
    }
    if cmd.is_none() {
        if let Some(argv) = tree::noun_alone(&argv, &words) {
            return run_io(argv, env, tty, out, err);
        }
        // A noun with no default verb: its help.
        match cmd::introspect::help_text(&words, color) {
            Some(help) => return finish_text(&mut out, &help),
            None => cmd = None,
        }
    }
    let output = Output::with(
        global.json,
        color,
        global.quiet,
        global.fields.clone(),
        out,
        err,
    );
    let mut ctx = Ctx::new(global, output);
    let result = match cmd {
        None => Err(CliError::usage(format!(
            "no command `faustian {}`",
            words.join(" ")
        ))),
        Some(c) => match cmd::handler(c.path) {
            None => Err(CliError::not_available(format!(
                "`faustian {}` is not in this build yet",
                c.path
            ))),
            Some(h) => h(&mut ctx, leaf),
        },
    };
    ctx.close();
    match result {
        Ok(code) => code,
        Err(e) if e.code == BROKEN_PIPE => code::OK,
        Err(e) => {
            ctx.out.error(&e);
            e.exit
        }
    }
}

/// The first sentence of a clap error, with the line it announces (`…not provided: <OP>`).
fn usage_message(rendered: &str) -> String {
    let mut lines = rendered.lines().map(str::trim).filter(|l| !l.is_empty());
    let mut msg = lines
        .next()
        .unwrap_or("usage")
        .trim_start_matches("error: ")
        .to_string();
    if msg.ends_with(':')
        && let Some(next) = lines.next()
    {
        msg.push(' ');
        msg.push_str(next);
    }
    msg
}

/// Text on stdout and exit 0, also when stdout was closed.
fn finish_text(out: &mut Box<dyn Write>, text: &str) -> i32 {
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    code::OK
}
