//! Keyboard focus between the top bar and the chat island (h5mf9j; the shell page loads the
//! same page side, 6ywhky), answered by the test
//! driver (`t01-driver`, feature `automation`) as in `tests/drive.rs`: the app opens hidden
//! against the real hub and faustiand's stand-in agent. A chat is started from the top bar;
//! when its page is ready the composer has focus, and F6 pressed in the page (a reserved
//! chord, sent back as `key.chord`) hands the keyboard to the top bar's title.

#![cfg(target_os = "macos")]

mod common;

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    time::Duration,
};

use common::Scratch;
use serde_json::{Value, json};
use t01_driver::client::{self, Listener};

const ACP: &str = env!("CARGO_BIN_EXE_faustian-app-acp-stub");
const CALL: Duration = Duration::from_secs(30);

/// The id of the page's focused element. The page runs scripts in the order the host posted
/// them, and `focus.enter` was posted before the `focus` event this test waits for, so no
/// waiting is needed here (the driver's `island.eval` takes a synchronous function body).
const FOCUSED_JS: &str = "const el = document.activeElement; \
     return el ? (el.id || el.tagName) : null;";

/// The shell page takes part in the handover: `focus.js` started, its two sentinels around
/// the page (Tab past either end leaves the island), and v2's shell drawn between them.
const SHELL_FOCUS_JS: &str = "return [typeof window.faustianFocus, \
     document.querySelectorAll('[data-faustian-sentinel]').length, \
     document.querySelector('#root').childElementCount > 0];";

/// A keydown for F6 where a real one would arrive: on the focused element, bubbling.
const PRESS_F6_JS: &str = "const e = new KeyboardEvent('keydown', \
     { key: 'F6', code: 'F6', bubbles: true, cancelable: true }); \
     document.activeElement.dispatchEvent(e); return e.defaultPrevented;";

#[test]
fn a_chat_opens_with_its_composer_focused_and_f6_goes_to_the_top_bar() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    drv.write_auth_file().unwrap();
    let listener = Listener::bind().unwrap();
    // In the scratch folder: the chat's agent works there (and writes its stub.pid there).
    std::fs::create_dir_all(s.work()).unwrap();
    let mut app = Command::new(env!("CARGO_BIN_EXE_faustian-app"))
        .current_dir(s.work())
        .args([
            "--automation",
            &listener.addr.to_string(),
            "--automation-home",
            drv.dir.to_str().unwrap(),
            "--exit-after-ms",
            "120000",
        ])
        .env("FAUSTIAN_HOME", s.home())
        .env("FAUSTIAN_TEST_ACP", ACP)
        .env_remove("FAUSTIAN_HUBD")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = app.stdout.take().unwrap();
    let lines = std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect::<Vec<_>>()
    });

    let run = || -> Result<(), String> {
        let (c, _, _) = listener.accept(&drv, Duration::from_secs(30))?;
        let call = |m: &str, p: Value| c.call(m, p, CALL).map_err(|f| format!("{m}: {f:?}"));
        let last_seq = || -> Result<u64, String> {
            Ok(call("events", json!({}))?
                .as_array()
                .and_then(|e| e.last())
                .and_then(|e| e["seq"].as_u64())
                .unwrap_or(0))
        };

        let ready = call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": 20000}),
        )?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let button = format!("app.button.account-{account}");
        call(
            "wait_for",
            json!({"cond": {"test_id": button, "exists": true}, "timeout_ms": 10000}),
        )?;
        // Before a chat, the island is the shell's; its page has the focus script started.
        call(
            "wait_for",
            json!({"cond": {"event": "ready"}, "timeout_ms": 20000}),
        )?;
        let shell = call("island.eval", json!({"js": SHELL_FOCUS_JS}))?;
        assert_eq!(
            shell,
            json!(["object", 2, true]),
            "the shell page has no focus script"
        );
        // The title is a stop of the top bar from the start.
        let title = call("query", json!({"test_id": "app.label.title"}))?;
        assert_eq!(title.as_array().map(Vec::len), Some(1), "{title}");

        let before_chat = last_seq()?;
        call("click", json!({"test_id": button}))?;
        call(
            "wait_for",
            json!({"cond": {"event": "chat_ready", "after": before_chat}, "timeout_ms": 20000}),
        )?;
        // The chat page is ready: the island owns the keyboard and the composer has focus.
        let to_island = call(
            "wait_for",
            json!({"cond": {"event": "focus", "after": before_chat}, "timeout_ms": 10000}),
        )?;
        assert_eq!(to_island["event"]["data"]["owner"], "island", "{to_island}");
        let focused = call("island.eval", json!({"js": FOCUSED_JS}))?;
        assert_eq!(focused, "input", "the composer is not focused");

        // F6 in the page: reserved, so the page keeps its hands off and sends it back; the
        // next region is the top bar, whose stop is the title.
        let before_f6 = last_seq()?;
        let prevented = call("island.eval", json!({"js": PRESS_F6_JS}))?;
        assert_eq!(
            prevented, true,
            "the page did not take F6 as a reserved chord"
        );
        let to_bar = call(
            "wait_for",
            json!({"cond": {"event": "focus", "after": before_f6}, "timeout_ms": 10000}),
        )?;
        assert_eq!(to_bar["event"]["data"]["owner"], "title", "{to_bar}");

        call("quit", json!({}))?;
        assert!(
            c.wait_closed(Duration::from_secs(10)),
            "the app did not close"
        );
        Ok(())
    };
    let result = run();
    if result.is_err() {
        let _ = app.kill();
    }
    let status = app.wait().unwrap();
    let lines = lines.join().unwrap();
    result.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
    assert!(status.success(), "exit {status:?}; app said {lines:#?}");
}

/// The app's shortcuts from the key table, pressed in the chat page (reserved chords, sent
/// back as `key.chord`): ⌘. stops the turn that is running, ⌘W closes the window.
#[test]
fn cmd_period_stops_a_running_turn_and_cmd_w_closes_the_window() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    drv.write_auth_file().unwrap();
    let listener = Listener::bind().unwrap();
    std::fs::create_dir_all(s.work()).unwrap();
    let mut app = Command::new(env!("CARGO_BIN_EXE_faustian-app"))
        .current_dir(s.work())
        .args([
            "--automation",
            &listener.addr.to_string(),
            "--automation-home",
            drv.dir.to_str().unwrap(),
            "--exit-after-ms",
            "120000",
        ])
        .env("FAUSTIAN_HOME", s.home())
        .env("FAUSTIAN_TEST_ACP", ACP)
        .env_remove("FAUSTIAN_HUBD")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = app.stdout.take().unwrap();
    let lines = std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect::<Vec<_>>()
    });
    // A keydown with ⌘ held, on the focused element, bubbling, as a real one would arrive.
    let press = |key: &str, code: &str| {
        format!(
            "const e = new KeyboardEvent('keydown', {{ key: '{key}', code: '{code}', \
             metaKey: true, bubbles: true, cancelable: true }}); \
             document.activeElement.dispatchEvent(e); return e.defaultPrevented;"
        )
    };

    let run = || -> Result<(), String> {
        let (c, _, _) = listener.accept(&drv, Duration::from_secs(30))?;
        let call = |m: &str, p: Value| c.call(m, p, CALL).map_err(|f| format!("{m}: {f:?}"));
        let last_seq = || -> Result<u64, String> {
            Ok(call("events", json!({}))?
                .as_array()
                .and_then(|e| e.last())
                .and_then(|e| e["seq"].as_u64())
                .unwrap_or(0))
        };
        let ready = call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": 20000}),
        )?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let button = format!("app.button.account-{account}");
        call(
            "wait_for",
            json!({"cond": {"test_id": button, "exists": true}, "timeout_ms": 10000}),
        )?;
        let before_chat = last_seq()?;
        call("click", json!({"test_id": button}))?;
        call(
            "wait_for",
            json!({"cond": {"event": "focus", "after": before_chat}, "timeout_ms": 20000}),
        )?;

        // A long answer (the stand-in agent writes a line every 50 ms until it is stopped).
        let typed = call(
            "island.type",
            json!({"selector": "#input", "text": "slow please"}),
        )?;
        assert_eq!(typed["value"], "slow please");
        call("island.click", json!({"selector": "#go"}))?;
        call(
            "island.wait_for",
            json!({"selector": "#log", "text": "slow line 3", "timeout_ms": 20000}),
        )?;
        // ⌘. while the agent writes: the turn is stopped, the composer's button is send again.
        let before_stop = last_seq()?;
        let prevented = call("island.eval", json!({"js": press(".", "Period")}))?;
        assert_eq!(
            prevented, true,
            "the page did not take ⌘. as a reserved chord"
        );
        call(
            "wait_for",
            json!({"cond": {"event": "turn_stop", "after": before_stop}, "timeout_ms": 10000}),
        )?;
        call(
            "island.wait_for",
            json!({"selector": "#go[data-act=\"send\"]", "timeout_ms": 10000}),
        )?;
        // ⌘. with no turn running asks for nothing.
        let idle = last_seq()?;
        call("island.eval", json!({"js": press(".", "Period")}))?;
        let action = call(
            "wait_for",
            json!({"cond": {"event": "action", "after": idle}, "timeout_ms": 10000}),
        )?;
        assert_eq!(action["event"]["data"]["id"], "agent.stop", "{action}");
        let after = call("events", json!({"after": idle}))?;
        assert!(
            !after.to_string().contains("turn_stop"),
            "a stop was asked for with no turn running: {after}"
        );

        // ⌘W: the window closes, and the app ends with it.
        call("island.eval", json!({"js": press("w", "KeyW")}))?;
        assert!(
            c.wait_closed(Duration::from_secs(10)),
            "the app did not close"
        );
        Ok(())
    };
    let result = run();
    if result.is_err() {
        let _ = app.kill();
    }
    let status = app.wait().unwrap();
    let lines = lines.join().unwrap();
    result.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
    assert!(status.success(), "exit {status:?}; app said {lines:#?}");
    assert!(
        lines.iter().any(|l| l.contains("\"event\":\"closed\"")),
        "the window did not close through its own close: {lines:#?}"
    );
}
