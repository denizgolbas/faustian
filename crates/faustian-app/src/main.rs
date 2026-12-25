//! `faustian-app`: the Faustian window (Ü0). `--hidden` never shows it; `--smoke` is hidden
//! and quits when the shell page is ready (exit 0) or at the exit timer (exit 1). One JSON
//! event per line on stdout. `--hub-check` connects to the hub (starting it) without a window;
//! `--hubd` is the hub itself (faustiand), as the app starts it.

#[cfg(target_os = "macos")]
mod mac;

use faustian_app::hub::{self, FromHub, HUBD_ARG};
use serde_json::json;

/// `faustian-app --hubd`: this executable as the hub (faustiand), started detached by the
/// app's own `ensure_running`. The root is `FAUSTIAN_HOME` (the starter sets it) or
/// `~/.faustian-preview`, never v2's `~/.faustian`.
fn run_hub() -> i32 {
    let Some(root) = faustian_hub_life::Root::from_env() else {
        eprintln!("faustian-app --hubd: no data root (FAUSTIAN_HOME or a home folder)");
        return 2;
    };
    let home = faustian_link::discover::home_from_env();
    if let Err(e) = faustian_hub_client::app::refuse_v2(root.path(), home.as_deref()) {
        eprintln!("faustian-app --hubd: {e}");
        return 1;
    }
    faustiand::daemon::run(&root, &faustiand::daemon::Opts::default())
}

/// `--hub-check`: the hub connection without a window.
fn hub_check() -> i32 {
    let t = hub::spawn(hub::opts());
    match t.recv() {
        Some(FromHub::Ready { accounts }) => {
            let ids: Vec<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
            println!(
                "{}",
                faustian_app::event_line("hub_ready", json!({"accounts": ids}))
            );
            0
        }
        Some(FromHub::Failed { word, why }) => {
            println!(
                "{}",
                faustian_app::event_line("hub_failed", json!({"word": word, "why": why}))
            );
            1
        }
        None => 1,
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some(HUBD_ARG) {
        std::process::exit(run_hub());
    }
    let args = match faustian_app::parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-app: {e}");
            eprintln!("{}", faustian_app::USAGE);
            std::process::exit(2);
        }
    };
    if args.hub_check {
        std::process::exit(hub_check());
    }
    #[cfg(target_os = "macos")]
    std::process::exit(mac::run(args));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = args;
        // The Linux (WebKitGTK) and Windows (WebView2) island hosts come from S3's.
        println!(
            "{}",
            faustian_app::event_line(
                "unsupported",
                serde_json::json!({"msg": "the island host is macOS-only so far"})
            )
        );
        std::process::exit(3);
    }
}
