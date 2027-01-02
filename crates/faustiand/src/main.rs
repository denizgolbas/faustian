//! `faustiand`: the hub (Ü0 scope; see the crate docs).
//!
//!     faustiand [--detach] [--idle-ms N] [--ui-key-stdin] [--home DIR]     run the hub
//!     faustiand ask [--account ID] [--folder DIR] [--timeout-s N] [--home DIR] TEXT
//!     faustiand mcp                                         a team chat's MCP server (stdio)
//!     faustiand mcp serve [--home DIR]                      every team chat's (local HTTP)
//!
//! The data root is `--home`, else `FAUSTIAN_HOME`, else `~/.faustian-preview`.

use faustian_hub_life::Root;
use std::process::ExitCode;
use std::time::Duration;

fn usage(e: &str) -> ExitCode {
    faustiand::errln!("faustiand: {e}");
    faustiand::errln!(
        "usage: faustiand [--detach] [--idle-ms N] [--ui-key-stdin] [--headless] [--home DIR]"
    );
    faustiand::errln!(
        "       faustiand ask [--account ID] [--folder DIR] [--timeout-s N] [--home DIR] TEXT"
    );
    faustiand::errln!("       faustiand mcp serve [--home DIR]");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Run by a team chat's agent, with only what its environment gives (no data root needed),
    // or by an MCP client outside Faustian (`--home DIR`: its data root, else the usual one).
    let serve = args.get(1).map(String::as_str) == Some("serve");
    if args.first().map(String::as_str) == Some("mcp") && !serve {
        let home = match args.iter().position(|a| a == "--home") {
            Some(i) => match args.get(i + 1) {
                Some(h) => Some(h.as_str()),
                None => return usage("--home needs a folder"),
            },
            None => None,
        };
        return ExitCode::from(faustiand::mcp::run(home) as u8);
    }
    // --home DIR, anywhere.
    let mut home = None;
    if let Some(i) = args.iter().position(|a| a == "--home") {
        if i + 1 >= args.len() {
            return usage("--home needs a folder");
        }
        home = Some(args.remove(i + 1));
        args.remove(i);
    }
    let root = match home {
        Some(h) => Root::from_flag(h),
        None => match Root::from_env() {
            Some(r) => r,
            None => return usage("no data root (FAUSTIAN_HOME or a home folder)"),
        },
    };
    // One local HTTP MCP endpoint for every team chat of the root (mcp/serve.rs).
    if args.first().map(String::as_str) == Some("mcp") {
        let for_hub = args.iter().any(|a| a == "--hub");
        let port = match args.iter().position(|a| a == "--port") {
            Some(i) => match args.get(i + 1).and_then(|p| p.parse().ok()) {
                Some(p) => Some(p),
                None => return usage("--port needs a number"),
            },
            None => None,
        };
        return ExitCode::from(faustiand::mcp::serve::run(&root, for_hub, port) as u8);
    }
    if args.first().map(String::as_str) == Some("ask") {
        return match faustiand::ask::parse(&args[1..]) {
            Ok(o) => ExitCode::from(faustiand::ask::run(root, o) as u8),
            Err(e) => usage(&e),
        };
    }
    let mut opts = faustiand::daemon::Opts::default();
    let mut ui_key = None;
    let mut headless = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            // plan/05 §2.3: the starter has already detached this process.
            "--detach" => {}
            // A server with no screen (460n92 brings its service): `hub.status` says it.
            "--headless" => headless = true,
            "--idle-ms" => match it.next().and_then(|v| v.parse().ok()) {
                Some(ms) => opts.idle = Duration::from_millis(ms),
                None => return usage("--idle-ms needs a number"),
            },
            // The app's starter: the window's key, one line on stdin (`daemon::read_ui_key`).
            "--ui-key-stdin" => match faustiand::daemon::read_ui_key(std::io::stdin()) {
                Ok(k) => ui_key = Some(k),
                Err(e) => return usage(&e),
            },
            other => return usage(&format!("unknown argument {other}")),
        }
    }
    ExitCode::from(faustiand::daemon::run_with(&root, &opts, ui_key, headless) as u8)
}
