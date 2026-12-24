//! CLI-0.1 (nf7db4): a throwaway Rust `faustian` that joins the hub's socket (Unix socket, or a named
//! pipe on Windows) and prints `status` and `chats` the way v2's cli/faustian.js does.
//! The hidden `__…` commands are test hooks for the Windows and Ctrl+C checks.

mod auth;
mod cmds;
mod codes;
mod hooks;
mod link;
#[cfg(windows)]
mod win;

use link::{Link, LinkError};
use serde_json::json;
use std::path::PathBuf;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn home_dir(flag: Option<String>) -> PathBuf {
    if let Some(h) = flag {
        return PathBuf::from(h);
    }
    #[cfg(windows)]
    let var = "USERPROFILE";
    #[cfg(not(windows))]
    let var = "HOME";
    PathBuf::from(std::env::var_os(var).unwrap_or_default())
}

/// Ctrl+C ends the process with 130 on every OS (plan/11 §4.4).
fn install_ctrl_c() {
    #[cfg(unix)]
    {
        extern "C" fn on_int(_: libc::c_int) {
            // SAFETY: _exit is async-signal-safe.
            unsafe { libc::_exit(130) };
        }
        // SAFETY: installing a plain handler that only calls _exit.
        unsafe { libc::signal(libc::SIGINT, on_int as *const () as libc::sighandler_t) };
    }
    #[cfg(windows)]
    win::install_ctrl_c();
}

fn report(name: &str, json_out: bool, e: &LinkError) -> i32 {
    if json_out {
        println!(
            "{}",
            json!({"v":1,"ok":false,"error":{"code":e.word,"message":e.message,"exit":e.exit}})
        );
    } else {
        let sep = if name.is_empty() { "" } else { " " };
        eprintln!("faustian{sep}{name}: {}", e.message);
    }
    e.exit
}

fn run(args: Vec<String>) -> i32 {
    let mut json_out = false;
    let mut home_flag = None;
    let mut rest: Vec<String> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json_out = true,
            "--home" => home_flag = it.next(),
            _ => rest.push(a),
        }
    }
    let name = rest.first().cloned().unwrap_or_default();
    match name.as_str() {
        "--version" | "-v" => {
            if json_out {
                println!("{}", json!({"v":1,"version":VERSION}));
            } else {
                println!("{VERSION}");
            }
            0
        }
        "status" | "chats" => {
            let home = home_dir(home_flag);
            let result = Link::connect(&home, "faustian-cli", VERSION).and_then(|mut l| {
                if name == "status" {
                    cmds::status(&mut l, json_out)
                } else {
                    cmds::chats(&mut l, &home, json_out)
                }
            });
            match result {
                Ok(code) => code,
                // v2: `status` says "not running" in its own words, and exits 3.
                Err(e) if name == "status" && e.exit == codes::EXIT_NOT_RUNNING => {
                    if json_out {
                        println!("{}", json!({"v":1,"running":false}));
                    } else {
                        println!("Faustian is not running.");
                    }
                    e.exit
                }
                Err(e) => report(&name, json_out, &e),
            }
        }
        "__wait" => {
            let secs: u64 = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(30);
            println!("waiting");
            use std::io::Write;
            let _ = std::io::stdout().flush();
            std::thread::sleep(std::time::Duration::from_secs(secs));
            0
        }
        "__tr" => {
            println!("Çalışıyor: şğüöıİ — Türkçe sohbet, öğleden sonra");
            0
        }
        #[cfg(windows)]
        "__tr-utf8cp" => win::tr_with_utf8_code_page(),
        #[cfg(windows)]
        "__conpty" => win::conpty(&rest[1..]),
        #[cfg(windows)]
        "__spawn-probe" => win::spawn_probe(&rest[1..]),
        #[cfg(windows)]
        "__probe-child" => win::probe_child(&rest[1..]),
        #[cfg(windows)]
        "__whoami" => win::whoami(),
        "" | "help" | "--help" | "-h" => {
            println!("faustian (spike): status | chats | --version   [--json] [--home DIR]");
            if name.is_empty() {
                faustian_proto::ErrorCode::BadArgs.exit()
            } else {
                0
            }
        }
        other => {
            let e = LinkError::coded(
                faustian_proto::ErrorCode::BadArgs,
                format!("unknown command {other}; see faustian --help"),
            );
            report("", json_out, &e)
        }
    }
}

fn main() {
    install_ctrl_c();
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let code = run(args);
    use std::io::Write;
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}
