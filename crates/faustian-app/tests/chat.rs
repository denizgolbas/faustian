//! Ü0's chat through the app, against the real hub (`faustian-app --hubd`, faustiand) and
//! faustiand's stand-in agent (it echoes; built here as `faustian-app-acp-stub`):
//! - every OS, no window (`--chat-check`): the hub thread and the chat pane start a chat, send,
//!   and the pane's model holds the agent's whole answer when its turn is over;
//! - macOS, the hidden window (`--smoke-chat`): the chat island opens on v2's chat page, the
//!   message goes, and the streamed answer is drawn on the page.

mod common;

use common::{Scratch, events};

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

#[cfg(target_os = "macos")]
#[test]
fn the_window_draws_the_streamed_answer_on_the_chat_page() {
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
    for want in ["hub_ready", "chat_started", "chat_ready", "chat_drawn"] {
        assert!(names.contains(&want), "no {want} in {names:?}");
    }
    assert_eq!(ev.last().unwrap()["answer"], "echo: merhaba");
}
