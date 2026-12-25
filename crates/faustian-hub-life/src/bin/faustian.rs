//! Stand-in for the `faustian` CLI until `faustian-cli` exists. It has one command:
//!
//! ```text
//! faustian hub status [--json] [--home DIR]
//! ```
//!
//! Exit codes follow plan/11 §5.2: 0 running, 3 not running, 2 usage, 1 failure. It never
//! starts anything and never takes the lock.

use faustian_hub_life::{HubStatus, Root, SystemClock};
use std::process::ExitCode;

const USAGE: &str = "usage: faustian hub status [--json] [--home DIR]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut json = false;
    let mut home: Option<String> = None;
    let mut words = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json = true,
            "--home" => match it.next() {
                Some(v) => home = Some(v),
                None => return usage(),
            },
            s if s.starts_with("--home=") => home = Some(s["--home=".len()..].to_string()),
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            s if s.starts_with('-') => return usage(),
            _ => words.push(a),
        }
    }
    if words != ["hub", "status"] {
        return usage();
    }
    let root = match home.map(Root::from_flag).or_else(Root::from_env) {
        Some(r) => r,
        None => {
            eprintln!("faustian: no home folder; pass --home or set FAUSTIAN_HOME");
            return ExitCode::from(1);
        }
    };
    let status = match HubStatus::read(&root, &SystemClock) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("faustian: cannot read {}: {e}", root.hub_json().display());
            return ExitCode::from(1);
        }
    };
    if json {
        match serde_json::to_string(&status) {
            Ok(s) => println!("{s}"),
            Err(e) => {
                eprintln!("faustian: {e}");
                return ExitCode::from(1);
            }
        }
    } else {
        print!("{}", status.text());
    }
    if status.running {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}
