//! v2's shell page in the window (macOS, hidden), against the real hub and faustiand's
//! stand-in agent: what a person does in it, done the way their clicks would.

#![cfg(target_os = "macos")]

mod common;

use common::{Scratch, events};

const ACP: &str = env!("CARGO_BIN_EXE_faustian-app-acp-stub");

/// "+ Yeni ajan", a task in the dialog, "Başlat": the agent starts with the task as its first
/// message, the chat is listed in the shell, its island takes the agents area's middle column,
/// and the agent's answer is drawn on the chat page.
#[test]
fn the_new_agent_dialog_starts_a_chat_that_is_listed_and_answered() {
    not_on_the_desk!();
    let s = Scratch::new();
    // Signed in, so the dialog offers "Başlat" for the default account.
    s.sign_in("claude");
    let out = s.app_with(
        &["--smoke-shell", "merhaba", "--exit-after-ms", "60000"],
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
        "ready",
        "new_agent_pressed",
        "new_agent_dialog",
        "dialog_started",
        "chat_started",
        "chat_ready",
        "shell_listed",
        "shell_chat_drawn",
    ] {
        assert!(names.contains(&want), "no {want} in {names:?}");
    }
    let drawn = ev
        .iter()
        .find(|e| e["event"] == "shell_chat_drawn")
        .unwrap();
    assert_eq!(drawn["answer"], "echo: merhaba");
    // The shell made room for the chat: a place inside the island area, under its list.
    let slot = ev
        .iter()
        .filter(|e| e["event"] == "chat_slot")
        .filter_map(|e| e["slot"].as_object())
        .next_back()
        .unwrap_or_else(|| panic!("no chat_slot with a place in {ev:?}"));
    let n = |k: &str| slot[k].as_f64().unwrap();
    assert!(n("w") > 100.0 && n("h") > 100.0, "{slot:?}");
    assert!(n("x") > 0.0, "the list is left of the chat: {slot:?}");
}
