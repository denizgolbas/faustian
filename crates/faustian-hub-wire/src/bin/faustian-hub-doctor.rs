//! Stand-in for `faustian hub doctor` until `faustian-cli` exists:
//!
//! ```text
//! faustian-hub-doctor [--json] [--home DIR] [--v2-home DIR] [--sidecars DIR]...
//! ```
//!
//! `--home` is the data root (as `faustian hub status --home`); `--v2-home` the home folder whose
//! v2 hub to look for (default: the user's); `--sidecars` replaces where the sidecars are looked
//! for (default: beside this program, then `R/bin`). Exit 0 when no check fails, 1 when one does,
//! 2 for a usage error. It starts nothing and writes nothing.

use faustian_hub_life::Root;
use faustian_hub_wire::doctor::{DoctorOpts, run};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str =
    "usage: faustian-hub-doctor [--json] [--home DIR] [--v2-home DIR] [--sidecars DIR]...";

fn main() -> ExitCode {
    let mut json = false;
    let mut home: Option<String> = None;
    let mut v2_home: Option<PathBuf> = None;
    let mut sidecars: Vec<PathBuf> = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json = true,
            "--home" => match it.next() {
                Some(v) => home = Some(v),
                None => return usage(),
            },
            "--v2-home" => match it.next() {
                Some(v) => v2_home = Some(v.into()),
                None => return usage(),
            },
            "--sidecars" => match it.next() {
                Some(v) => sidecars.push(v.into()),
                None => return usage(),
            },
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            _ => return usage(),
        }
    }
    let root = match home.map(Root::from_flag).or_else(Root::from_env) {
        Some(r) => r,
        None => {
            eprintln!("faustian: no home folder; pass --home or set FAUSTIAN_HOME");
            return ExitCode::from(1);
        }
    };
    let mut opts = DoctorOpts::new(root);
    if v2_home.is_some() {
        opts.home = v2_home;
    }
    if !sidecars.is_empty() {
        opts.sidecar_dirs = sidecars;
    }
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("faustian: {e}");
            return ExitCode::from(1);
        }
    };
    let report = rt.block_on(run(&opts));
    if json {
        match serde_json::to_string(&report) {
            Ok(s) => println!("{s}"),
            Err(e) => {
                eprintln!("faustian: {e}");
                return ExitCode::from(1);
            }
        }
    } else {
        print!("{}", report.text());
    }
    if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}
