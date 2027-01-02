//! ED-S4-12, headless: replay a review ledger and reject a hunk with no app and no hub.
//!
//! ```text
//! replay <review dir> <path> list   [--disk <file>]
//! replay <review dir> <path> text   [--disk <file>]
//! replay <review dir> <path> reject <hunk id> [--mode refuse|cascade|keep-later]
//!                                   [--disk <file>] [--out <file>]
//! ```
//!
//! `list` prints one line per hunk; `text` prints the file as the ledger leaves it. `reject`
//! prints the file after the reject (or writes it to `--out`) and, on stderr, the `hunk.decided`
//! records the hub would append. Exit codes follow the table in plan/11 §4.4 where this
//! prototype has the case: 0 done, 2 usage, 9 the hunk cannot be decided (not pending, disk
//! diverged), 11 conflict (later hunks depend on it), 1 anything else.

use std::path::Path;
use std::process::ExitCode;

use kod_review::{HunkId, Ledger, Replay, ReviewError};
use kod_text::RejectMode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(why)) => {
            eprintln!("replay: {why}");
            eprintln!(
                "usage: replay <review dir> <path> list|text|reject <hunk id> [--mode M] [--disk F] [--out F]"
            );
            ExitCode::from(2)
        }
        Err(Failure::Review(err)) => {
            eprintln!("replay: {err}");
            ExitCode::from(match err {
                ReviewError::DependsOnLater(_) => 11,
                ReviewError::NotPending(..) | ReviewError::HunkChanged(_) => 9,
                _ => 1,
            })
        }
    }
}

enum Failure {
    Usage(String),
    Review(ReviewError),
}

impl From<ReviewError> for Failure {
    fn from(err: ReviewError) -> Self {
        Failure::Review(err)
    }
}

fn run(args: &[String]) -> Result<(), Failure> {
    let usage = |why: &str| Failure::Usage(why.to_string());
    let mut positional: Vec<&str> = Vec::new();
    let (mut mode, mut disk, mut out) = (RejectMode::Refuse, None, None);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |name: &str| {
            rest.next()
                .ok_or_else(|| usage(&format!("{name} needs a value")))
        };
        match arg.as_str() {
            "--mode" => {
                mode = match value("--mode")?.as_str() {
                    "refuse" => RejectMode::Refuse,
                    "cascade" => RejectMode::Cascade,
                    "keep-later" => RejectMode::KeepLater,
                    other => return Err(usage(&format!("unknown mode {other}"))),
                }
            }
            "--disk" => disk = Some(value("--disk")?.clone()),
            "--out" => out = Some(value("--out")?.clone()),
            other => positional.push(other),
        }
    }
    let [dir, path, command, target @ ..] = positional.as_slice() else {
        return Err(usage("too few arguments"));
    };
    let io = |err: std::io::Error, path: &str| ReviewError::Io(format!("{path}: {err}"));
    let disk_now = match &disk {
        Some(file) => Some(std::fs::read_to_string(file).map_err(|err| io(err, file))?),
        None => None,
    };
    let ledger = Ledger::open(Path::new(dir))?;
    let mut replay = Replay::new(&ledger, path, disk_now.as_deref())?;
    match (*command, target) {
        ("list", []) => print!("{}", replay.listing()),
        ("text", []) => print!("{}", replay.text()),
        ("reject", [id]) => {
            let id: HunkId = id.parse()?;
            let outcome = replay.reject(&id, mode)?;
            for record in &outcome.records {
                eprintln!("{record}");
            }
            match &out {
                Some(file) => std::fs::write(file, replay.text()).map_err(|err| io(err, file))?,
                None => print!("{}", replay.text()),
            }
        }
        _ => return Err(usage("unknown command")),
    }
    Ok(())
}
