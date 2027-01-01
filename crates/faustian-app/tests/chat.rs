//! Ü0's chat through the app, against the real hub (`faustian-app --hubd`, faustiand) and
//! faustiand's stand-in agent (it echoes; built here as `faustian-app-acp-stub`):
//! - every OS, no window (`--chat-check`): the hub thread and the chat pane start a chat, send,
//!   and the pane's model holds the agent's whole answer when its turn is over;
//! - macOS, the hidden window (`--smoke-chat`): the chat island opens on v2's chat page, the
//!   message goes, and the streamed answer is drawn on the page; a permission card is drawn
//!   and its answer reaches the agent; closing the window ends the idle hub and its agent;
//!   the next start opens the last chat again (faustiand keeps it across restarts).

mod common;

use common::{Scratch, events};
// Only the hidden window's tests wait for processes to end.
#[cfg(target_os = "macos")]
use {common::ends_within, std::time::Duration};

const ACP: &str = env!("CARGO_BIN_EXE_faustian-app-acp-stub");

#[test]
fn a_chat_through_the_pane_gets_the_agents_whole_answer() {
    let s = Scratch::new();
    let out = s.app_with(
        &["--chat-check", "merhaba dünya"],
        &[("FAUSTIAN_TEST_ACP", ACP)],
    );
    let ev = events(&out);
    assert!(
        out.status.success(),
        "{ev:?} stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let last = ev.last().unwrap();
    assert_eq!(last["event"], "chat_answer", "{ev:?}");
    assert_eq!(last["text"], "echo: merhaba dünya");
}

/// The app starts no agent itself: its chat's agent is the hub's child, and the hub is a process
/// of its own (`faustian-app --hubd`), not the app. (Unix: the stand-in says its parent there.)
#[cfg(unix)]
#[test]
fn the_app_starts_no_agent_itself_its_hub_does() {
    let s = Scratch::new();
    let app = s.app_child(&["--chat-check", "merhaba"], &[("FAUSTIAN_TEST_ACP", ACP)]);
    let app_pid = app.id();
    let out = app.wait_with_output().unwrap();
    let ev = events(&out);
    assert!(
        out.status.success(),
        "{ev:?} stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(ev.last().unwrap()["text"], "echo: merhaba", "{ev:?}");
    let hub = faustian_hub_life::hub_json::read(&faustian_hub_life::Root::new(s.home()).hub_json())
        .unwrap()
        .expect("the hub wrote hub.json")
        .pid;
    assert_ne!(hub, app_pid, "the hub is not the app's own process");
    let parent: u32 = std::fs::read_to_string(s.work().join("stub.ppid"))
        .expect("the agent wrote its parent")
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        parent, hub,
        "the agent's parent is the hub, not the app ({app_pid})"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn the_window_draws_the_streamed_answer_on_the_chat_page() {
    not_on_the_desk!();
    let s = Scratch::new();
    let out = s.app_with(
        &["--smoke-chat", "merhaba", "--exit-after-ms", "60000"],
        &[("FAUSTIAN_TEST_ACP", ACP)],
    );
    let ev = events(&out);
    assert!(
        out.status.success(),
        "{ev:?} stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let names: Vec<&str> = ev.iter().filter_map(|e| e["event"].as_str()).collect();
    for want in [
        "hub_ready",
        "chat_started",
        "chat_ready",
        "chat_drawn",
        "closed",
    ] {
        assert!(names.contains(&want), "no {want} in {names:?}");
    }
    let drawn = ev.iter().find(|e| e["event"] == "chat_drawn").unwrap();
    assert_eq!(drawn["answer"], "echo: merhaba");
    // The window closed with no agent at work and no other client: the hub and its agent end.
    let agent = s.stub_pid().expect("the agent wrote its pid");
    assert!(
        ends_within(agent, Duration::from_secs(10)),
        "agent {agent} still runs"
    );
    if let Some(hub) = s.hub_pid() {
        assert!(
            ends_within(hub, Duration::from_secs(10)),
            "hub {hub} still runs"
        );
    }
    // And no hub came back: the stop went over a connection that cannot start one.
    assert_eq!(s.hub_pid(), None, "a hub runs again after the close");
    // The next start (a new hub; faustiand keeps chats across restarts, #226) opens it again.
    let again = s.app_with(
        &["--smoke-reopen", "--exit-after-ms", "60000"],
        &[("FAUSTIAN_TEST_ACP", ACP)],
    );
    let ev = events(&again);
    assert!(again.status.success(), "{ev:?}");
    let reopened = ev.iter().find(|e| e["event"] == "chat_reopened");
    assert_eq!(
        reopened.map(|e| e["answer"].clone()),
        Some("echo: merhaba".into()),
        "{ev:?}"
    );
}

/// A new data root has no last chat: nothing to open again.
#[cfg(target_os = "macos")]
#[test]
fn a_first_start_has_nothing_to_open_again() {
    not_on_the_desk!();
    let s = Scratch::new();
    let out = s.app_with(
        &["--smoke-reopen", "--exit-after-ms", "60000"],
        &[("FAUSTIAN_TEST_ACP", ACP)],
    );
    let ev = events(&out);
    assert!(out.status.success(), "{ev:?}");
    assert!(
        ev.iter().any(|e| e["event"] == "nothing_to_reopen"),
        "{ev:?}"
    );
    // No panes kept yet.
    assert!(
        ev.iter()
            .any(|e| e["event"] == "panes_not_reopened" && e["why"] == "missing"),
        "{ev:?}"
    );
}

/// While the hub still has the last chat (another client keeps it running), the next start
/// opens it again and draws its answer.
#[cfg(target_os = "macos")]
#[test]
fn the_next_start_opens_the_last_chat_again() {
    not_on_the_desk!();
    let s = Scratch::new();
    let rt = tokio::runtime::Runtime::new().unwrap();
    // The hub (with the stand-in agent), and a client that keeps it running.
    let hub = s.app_with(&["--hub-check"], &[("FAUSTIAN_TEST_ACP", ACP)]);
    assert!(hub.status.success(), "{:?}", events(&hub));
    let client = s.client(&rt);
    let first = s.app_with(
        &["--smoke-chat", "merhaba", "--exit-after-ms", "60000"],
        &[("FAUSTIAN_TEST_ACP", ACP)],
    );
    assert!(first.status.success(), "{:?}", events(&first));
    let again = s.app_with(
        &["--smoke-reopen", "--exit-after-ms", "60000"],
        &[("FAUSTIAN_TEST_ACP", ACP)],
    );
    let ev = events(&again);
    assert!(again.status.success(), "{ev:?}");
    let reopened = ev.iter().find(|e| e["event"] == "chat_reopened");
    assert_eq!(
        reopened.map(|e| e["answer"].clone()),
        Some("echo: merhaba".into()),
        "{ev:?}"
    );
    rt.block_on(client.close());
}

/// faustiand's permission question (the stand-in asks one for a message with "permission"):
/// the card is drawn on the chat page, its "allow once" button sends `permission.answer`, and
/// the agent's answer says it was allowed.
#[cfg(target_os = "macos")]
#[test]
fn the_permission_card_is_drawn_and_its_answer_reaches_the_agent() {
    not_on_the_desk!();
    let s = Scratch::new();
    let out = s.app_with(
        &[
            "--smoke-chat",
            "permission please",
            "--exit-after-ms",
            "60000",
        ],
        &[("FAUSTIAN_TEST_ACP", ACP)],
    );
    let ev = events(&out);
    assert!(
        out.status.success(),
        "{ev:?} stderr {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let names: Vec<&str> = ev.iter().filter_map(|e| e["event"].as_str()).collect();
    for want in ["chat_ready", "permission_allowed", "chat_drawn"] {
        assert!(names.contains(&want), "no {want} in {names:?}");
    }
    let drawn = ev.iter().find(|e| e["event"] == "chat_drawn").unwrap();
    assert_eq!(drawn["answer"], "echo: permission please (allowed)");
}
