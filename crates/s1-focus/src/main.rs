//! `faustian-focus`: UI-S1.7 spike binary. A GPUI window with three native stops and one web
//! island, and the focus handover between them (s1-focus). One JSON object per line on stdout.
//!
//! `--focus-test` runs the scripted test (`s1_focus::test_run`) and exits with its verdict.
//! On Linux and Windows its keys are real key presses through the OS, so it must run in a
//! session of its own and needs `--real-keys`. The key table is data: `--keys <name>` (default
//! `klavye`, the one in force) or `--keys-file <json>`.

mod app;
#[cfg(target_os = "linux")]
#[path = "host/linux.rs"]
mod host;
#[cfg(target_os = "macos")]
#[path = "host/mac.rs"]
mod host;
#[cfg(windows)]
#[path = "host/win.rs"]
mod host;

use s1_focus::{
    args::{Args, Command, parse_args, refuses, usage},
    keymap::{BUILTIN, KeyTable},
};

/// The key table the arguments ask for: a file, or a built-in one by name.
fn key_table(args: &Args) -> Result<KeyTable, String> {
    match &args.keys_file {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            KeyTable::from_json(&text)
        }
        None => KeyTable::builtin(&args.keys).ok_or(format!("unknown key table: {}", args.keys)),
    }
}

fn main() {
    let command = match parse_args(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(e) => {
            eprintln!("faustian-focus: {e}\n{}", usage());
            std::process::exit(2);
        }
    };
    match command {
        Command::ListKeys => {
            for (name, _) in BUILTIN {
                println!("{name}");
            }
        }
        Command::ListFaults => {
            for fault in s1_focus::mutate::Mutation::ALL {
                println!("{}|{}", fault.name(), fault.caught_by());
            }
        }
        Command::Run(args) => {
            if let Some(why) = refuses(&args, !cfg!(target_os = "macos")) {
                eprintln!("faustian-focus: {why}");
                std::process::exit(2);
            }
            let table = match key_table(&args) {
                Ok(table) => table,
                Err(e) => {
                    eprintln!("faustian-focus: {e}");
                    std::process::exit(2);
                }
            };
            #[cfg(feature = "test-hooks")]
            if let Some(fault) = args.mutate {
                s1_focus::mutate::set(fault);
                eprintln!("faustian-focus: fault on purpose: {}", fault.name());
            }
            std::process::exit(app::run(args, table));
        }
    }
}
