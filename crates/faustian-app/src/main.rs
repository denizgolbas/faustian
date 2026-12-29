//! `faustian-app`: the Faustian window (Ü0). `--hidden` never shows it; `--smoke` is hidden
//! and quits when the shell page is ready (exit 0) or at the exit timer (exit 1). One JSON
//! event per line on stdout. `--hub-check` connects to the hub (starting it) without a window;
//! `--hubd` is the hub itself (faustiand), as the app starts it; `mcp` is Faustian's MCP server
//! (faustiand's), as the hub gives it to a team chat's agent and as an outside MCP client runs it.

// Linux and Windows: the run loop and the island host.
#[cfg(any(target_os = "linux", windows))]
mod child;
/// The test driver (`--automation`, cargo feature `automation`).
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod drive;
#[cfg(target_os = "macos")]
mod mac;
/// The window: the top bar and the islands, on the platform's island host (`mac::host`, or
/// `child::host` on Linux and Windows: the same interface).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod window;

use fa_chat_live::PageIn;
use faustian_app::hub::{self, FromHub, HUBD_ARG, ToHub};
use faustian_app::seen::Seen;
use s1_bridge::envelope::Envelope;
use serde_json::json;
use std::time::Duration;

/// `faustian-app --hubd`: this executable as the hub (faustiand), started detached by the
/// app's own `ensure_running`. The root is `FAUSTIAN_HOME` (the starter sets it) or
/// `~/.faustian-preview`, never v2's `~/.faustian`.
fn run_hub() -> i32 {
    let Some(root) = faustian_hub_life::Root::from_env() else {
        faustian_app::errln!("faustian-app --hubd: no data root (FAUSTIAN_HOME or a home folder)");
        return 2;
    };
    let home = faustian_link::discover::home_from_env();
    if let Err(e) = faustian_hub_client::app::refuse_v2(root.path(), home.as_deref()) {
        faustian_app::errln!("faustian-app --hubd: {e}");
        return 1;
    }
    let mut ui_key = None;
    // The app's own starter gives the window's key on stdin (`--ui-key-stdin`).
    for a in std::env::args().skip(2) {
        if a != faustian_hub_client::start::UI_KEY_STDIN_ARG {
            faustian_app::errln!("faustian-app --hubd: unknown argument {a}");
            return 2;
        }
        match faustiand::daemon::read_ui_key(std::io::stdin()) {
            Ok(k) => ui_key = Some(k),
            Err(e) => {
                faustian_app::errln!("faustian-app --hubd: {e}");
                return 2;
            }
        }
    }
    faustiand::daemon::run_keyed(&root, &faustiand::daemon::Opts::default(), ui_key)
}

/// `faustian-app mcp`: Faustian's MCP server (`faustiand::mcp`), on stdin and stdout. The hub
/// runs from this executable (`--hubd`), so the team servers it gives a chat's agent are this
/// executable with `mcp` (`current_exe`, as faustiand gives itself), and so is the command an
/// MCP client outside Faustian runs (`R/bin/faustian-mcp`: `mcp --home R`, its token in
/// `FAUSTIAN_MCP_TOKEN`). Nothing else of the app runs: no window, no Dock icon, nothing written
/// on stdout but the protocol.
fn run_mcp() -> i32 {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let home = match args.iter().position(|a| a == "--home") {
        Some(i) => match args.get(i + 1) {
            Some(h) => Some(h.as_str()),
            None => {
                faustian_app::errln!("faustian-app mcp: --home needs a folder");
                return 2;
            }
        },
        None => None,
    };
    faustiand::mcp::run(home)
}

/// `--hub-check`: the hub connection without a window.
fn hub_check() -> i32 {
    let t = hub::spawn(hub::opts());
    match t.recv() {
        Some(FromHub::Ready {
            accounts,
            proven_ui,
        }) => {
            let ids: Vec<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
            faustian_app::outln!(
                "{}",
                faustian_app::event_line(
                    "hub_ready",
                    json!({"accounts": ids, "provenUi": proven_ui})
                )
            );
            0
        }
        Some(FromHub::Failed { word, why }) => {
            faustian_app::outln!(
                "{}",
                faustian_app::event_line("hub_failed", json!({"word": word, "why": why}))
            );
            1
        }
        _ => 1,
    }
}

/// `--chat-check TEXT`: what the window does with a chat, without one: the hub thread runs the
/// chat's pane (`fa_chat_live`), this plays the page (ready, then the message once the chat is
/// there) and prints the agent's answer, as the page was sent it, when the turn is over.
fn chat_check(text: &str) -> i32 {
    let say = |event: &str, f: serde_json::Value| {
        faustian_app::outln!("{}", faustian_app::event_line(event, f))
    };
    let limit = Duration::from_secs(120);
    let t = hub::spawn(hub::opts());
    let account = match t.recv() {
        Some(FromHub::Ready { accounts, .. }) => accounts
            .first()
            .map_or_else(|| "claude".to_string(), |a| a.id.clone()),
        Some(FromHub::Failed { word, why }) => {
            say("hub_failed", json!({"word": word, "why": why}));
            return 1;
        }
        _ => return 1,
    };
    let folder = std::env::current_dir().unwrap_or_else(|_| "/".into());
    t.ask(ToHub::StartChat {
        account: account.clone(),
        folder,
        prompt: None,
        nickname: None,
    });
    let chat = match t.recv_timeout(limit) {
        Some(FromHub::Chat { chat }) => chat,
        Some(FromHub::StartFailed { why }) => {
            say("chat_start_failed", json!({"why": why}));
            return 1;
        }
        _ => return 1,
    };
    say("chat_started", json!({"chat": chat, "account": account}));
    let (to_pane, page) = tokio::sync::mpsc::unbounded_channel();
    let (post, mut posts) = tokio::sync::mpsc::unbounded_channel();
    t.ask(ToHub::Live {
        chat: chat.clone(),
        page,
        post,
    });
    let _ = to_pane.send(PageIn::Ready);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return 1;
    };
    let answer = rt.block_on(async {
        tokio::time::timeout(limit, async {
            let mut seen = Seen::default();
            let mut sent = false;
            while let Some(env) = posts.recv().await {
                seen.on_post(&env);
                if !sent && seen.full > 0 {
                    sent = true;
                    let send = Envelope::event("chat.send", Some(json!({ "text": text })));
                    let _ = to_pane.send(PageIn::App(send));
                } else if sent
                    && seen.state == "idle"
                    && let Some(answer) = seen.answer()
                {
                    return Some(answer.to_string());
                }
            }
            None
        })
        .await
    });
    match answer {
        Ok(Some(answer)) => {
            say("chat_answer", json!({"chat": chat, "text": answer}));
            0
        }
        _ => {
            say("timeout", json!({"chat": chat}));
            1
        }
    }
}

fn main() {
    // Before anything else of the app (its words, its arguments, a window).
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        std::process::exit(run_mcp());
    }
    if std::env::args().nth(1).as_deref() == Some(HUBD_ARG) {
        std::process::exit(run_hub());
    }
    // The app's own words in the user's language (`faustian_app::lang`).
    faustian_app::lang::apply();
    let args = match faustian_app::parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            faustian_app::errln!("faustian-app: {e}");
            faustian_app::errln!("{}", faustian_app::USAGE);
            std::process::exit(2);
        }
    };
    if args.hub_check {
        std::process::exit(hub_check());
    }
    if let Some(text) = &args.chat_check {
        std::process::exit(chat_check(text));
    }
    #[cfg(target_os = "macos")]
    std::process::exit(mac::run(args));
    #[cfg(any(target_os = "linux", windows))]
    std::process::exit(child::run(args));
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = args;
        faustian_app::outln!(
            "{}",
            faustian_app::event_line(
                "unsupported",
                serde_json::json!({"msg": "no island host for this OS"})
            )
        );
        std::process::exit(3);
    }
}
