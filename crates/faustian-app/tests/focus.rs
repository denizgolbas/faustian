//! Keyboard focus between the top bar, the shell page and the chat island (h5mf9j; the shell
//! page loads the same page side, 6ywhky), answered by the test
//! driver (`t01-driver`, feature `automation`) as in `tests/drive.rs`: the app opens hidden
//! against the real hub and faustiand's stand-in agent. A chat is started from the top bar;
//! when its page is ready the composer has focus, and F6 pressed in the page (a reserved
//! chord, sent back as `key.chord`) hands the keyboard to the top bar's title.
//!
//! The last three tests walk what a person without a mouse meets: the new agent dialog, a
//! list row's menu and a permission card. Keys are dispatched in the pages, on the focused
//! element. A synthetic key does not run the browser's own actions (Tab's move, Enter's click
//! on a button), so where the app leaves those to the browser the test clicks the focused
//! button instead and says so.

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
        // (The click may focus the button's own stop first, when the chat is slow to start.)
        let mut after = before_chat;
        loop {
            let e = call(
                "wait_for",
                json!({"cond": {"event": "focus", "after": after}, "timeout_ms": 20000}),
            )?;
            after = e["event"]["seq"]
                .as_u64()
                .ok_or("a focus event with no seq")?;
            if e["event"]["data"]["owner"] == "chat" {
                break;
            }
        }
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
        // (The click may focus the button's own stop first, when the chat is slow to start.)
        let mut after = before_chat;
        loop {
            let e = call(
                "wait_for",
                json!({"cond": {"event": "focus", "after": after}, "timeout_ms": 20000}),
            )?;
            after = e["event"]["seq"]
                .as_u64()
                .ok_or("a focus event with no seq")?;
            if e["event"]["data"]["owner"] == "chat" {
                break;
            }
        }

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

/// With two chats in the shell's list: Shift+F6 from the chat lands on the list's row of the
/// shown chat, an arrow key and Enter there open the other chat, ⌘ and a digit in the chat go
/// to that chat of the list, and Tab on the last element of the shell's chat header goes on to
/// the chat. Keys are dispatched in the pages, where real ones would arrive; a reserved chord
/// comes back as `key.chord`.
#[test]
fn f6_reaches_the_list_arrows_and_cmd_digits_switch_chats() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    drv.write_auth_file().unwrap();
    // The second chat comes from the new agent dialog, which asks `accounts.list`.
    s.sign_in("claude");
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
    // A keydown on the focused element, bubbling; true if the page kept it from the browser.
    let press = |key: &str, code: &str, mods: &str| {
        format!(
            "const e = new KeyboardEvent('keydown', {{ key: '{key}', code: '{code}', {mods} \
             bubbles: true, cancelable: true }}); \
             document.activeElement.dispatchEvent(e); return e.defaultPrevented;"
        )
    };
    // The list's rows by name: which one has focus, which is the shown chat's, which is the
    // list's Tab stop.
    const ROWS_JS: &str = "const rows = [...document.querySelectorAll('#root .inbox .list > .it')]; \
         const name = (r) => (r ? r.querySelector('.nm').textContent : null); \
         return { names: rows.map(name), focused: name(rows.find((r) => r === document.activeElement)), \
           on: name(rows.find((r) => r.classList.contains('on'))), \
           stop: rows.filter((r) => r.tabIndex === 0).map(name), \
           role: rows[0] ? rows[0].getAttribute('role') : null };";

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
        let shell = |js: &str| call("island.eval", json!({"island": "shell", "js": js}));
        let chat = |js: &str| call("island.eval", json!({"island": "chat", "js": js}));
        // Waits until the keyboard's owner is `want`; other owners on the way are passed over.
        let owner = |mut after: u64, want: &str| -> Result<u64, String> {
            loop {
                let e = call(
                    "wait_for",
                    json!({"cond": {"event": "focus", "after": after}, "timeout_ms": 20000}),
                )
                .map_err(|e| format!("waiting for owner {want}: {e}"))?;
                after = e["event"]["seq"]
                    .as_u64()
                    .ok_or("a focus event with no seq")?;
                if e["event"]["data"]["owner"] == want {
                    return Ok(after);
                }
            }
        };
        let chat_ready = |after: u64| -> Result<String, String> {
            let e = call(
                "wait_for",
                json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
            )?;
            Ok(e["event"]["data"]["chat"]
                .as_str()
                .unwrap_or_default()
                .to_string())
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
        // The first chat, from the top bar.
        let t0 = last_seq()?;
        call("click", json!({"test_id": button}))?;
        let first = chat_ready(t0)?;
        owner(t0, "chat")?;

        // The second, from the shell's new agent dialog (⌘Enter starts it).
        let t1 = last_seq()?;
        shell(
            "const b = [...document.querySelectorAll('#root button')]\
             .find((x) => x.textContent.includes('Yeni ajan')); b.click(); return true;",
        )?;
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "textarea.txt", "timeout_ms": 10000}),
        )?;
        shell(
            "const ta = document.querySelector('textarea.txt'); ta.value = 'ikinci'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); \
             ta.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', \
               metaKey: true, bubbles: true, cancelable: true })); return true;",
        )?;
        let second = chat_ready(t1)?;
        assert_ne!(first, second, "the dialog did not start another chat");
        let t2 = owner(t1, "chat")?;
        // Its agent answered: nothing changes the list's order (last activity) from here on.
        call(
            "island.wait_for",
            json!({"island": "chat", "selector": "#log", "text": "echo: ikinci", "timeout_ms": 20000}),
        )?;
        // Both are listed; the second is the one shown. The list is one Tab stop: its row.
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .inbox .list > .it.on", "timeout_ms": 10000}),
        )?;
        let rows = shell(ROWS_JS)?;
        let names = rows["names"].as_array().cloned().unwrap_or_default();
        assert_eq!(names.len(), 2, "{rows}");
        assert_eq!(rows["role"], "option", "{rows}");
        assert_eq!(rows["stop"], json!([rows["on"]]), "{rows}");
        let second_name = rows["on"].clone();
        let first_name = names
            .iter()
            .find(|n| **n != second_name)
            .cloned()
            .ok_or("two rows with one name")?;

        // Shift+F6 in the chat: the region before the chat column is the list.
        assert_eq!(chat(&press("F6", "F6", "shiftKey: true,"))?, true);
        let t3 = owner(t2, "shell:inbox")?;
        let rows = shell(ROWS_JS)?;
        assert_eq!(
            rows["focused"], second_name,
            "F6 did not land on the shown chat's row: {rows}"
        );
        // Up or Down: the other row. Enter there: its chat opens, with its composer focused.
        let arrow = if names[0] == second_name {
            "ArrowDown"
        } else {
            "ArrowUp"
        };
        assert_eq!(shell(&press(arrow, arrow, ""))?, true);
        let rows = shell(ROWS_JS)?;
        assert_eq!(rows["focused"], first_name, "{rows}");
        assert_eq!(rows["stop"], json!([first_name]), "{rows}");
        assert_eq!(shell(&press("Enter", "Enter", ""))?, true);
        assert_eq!(chat_ready(t3)?, first, "Enter did not open the row's chat");
        let t4 = owner(t3, "chat")?;
        assert_eq!(chat(FOCUSED_JS)?, "input", "the composer is not focused");

        // ⌘ and the number of the chat that is not shown: that chat.
        let rows = shell(ROWS_JS)?;
        let at = rows["names"]
            .as_array()
            .and_then(|n| n.iter().position(|n| *n == second_name))
            .ok_or("the second chat is not listed")?;
        let digit = (at + 1).to_string();
        assert_eq!(
            chat(&press(&digit, &format!("Digit{digit}"), "metaKey: true,"))?,
            true,
            "the page did not take ⌘{digit} as a reserved chord"
        );
        assert_eq!(
            chat_ready(t4)?,
            second,
            "⌘{digit} did not show the other chat"
        );
        // The keyboard stays the chat's: the new page's composer has it.
        assert_eq!(chat(FOCUSED_JS)?, "input", "the composer is not focused");
        let t5 = last_seq()?;

        // Shift+Tab before the chat's first element (its start sentinel takes focus): the
        // shell's chat header. Tab on the header's last element goes on to the chat.
        chat(
            "const all = [...document.querySelectorAll('button, input, select, textarea, [tabindex]')]\
             .filter((e) => !e.disabled && e.tabIndex >= 0 && e.getClientRects().length \
               && !e.hasAttribute('data-faustian-sentinel')); all[0].focus(); \
             document.querySelector('[data-faustian-sentinel]').focus(); return all.length;",
        )?;
        let t6 = owner(t5, "shell:head")?;
        let head = shell(
            "const el = document.activeElement; \
             return !!(el && el.closest('#root section.panel.chat .chead'));",
        )?;
        assert_eq!(head, true, "focus is not in the chat's header");
        assert_eq!(shell(&press("Tab", "Tab", ""))?, true);
        owner(t6, "chat")?;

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

/// The app, hidden, with the test driver connected.
struct Driven<'a> {
    c: &'a client::Client,
}

impl Driven<'_> {
    fn call(&self, m: &str, p: Value) -> Result<Value, String> {
        self.c.call(m, p, CALL).map_err(|f| format!("{m}: {f:?}"))
    }

    fn last_seq(&self) -> Result<u64, String> {
        Ok(self
            .call("events", json!({}))?
            .as_array()
            .and_then(|e| e.last())
            .and_then(|e| e["seq"].as_u64())
            .unwrap_or(0))
    }

    /// Runs a function body in the shell page.
    fn shell(&self, js: &str) -> Result<Value, String> {
        self.call("island.eval", json!({"island": "shell", "js": js}))
    }

    /// Runs a function body in the chat page.
    fn chat(&self, js: &str) -> Result<Value, String> {
        self.call("island.eval", json!({"island": "chat", "js": js}))
    }

    /// Waits for an element of `island`'s page.
    fn there(&self, island: &str, selector: &str) -> Result<Value, String> {
        self.call(
            "island.wait_for",
            json!({"island": island, "selector": selector, "timeout_ms": 20000}),
        )
    }

    /// Waits for an event after `after`; its sequence number.
    fn event(&self, name: &str, after: u64) -> Result<u64, String> {
        let e = self.call(
            "wait_for",
            json!({"cond": {"event": name, "after": after}, "timeout_ms": 20000}),
        )?;
        e["event"]["seq"]
            .as_u64()
            .ok_or(format!("{name} with no seq"))
    }

    /// Waits until the keyboard's owner is `want`; other owners on the way are passed over.
    fn owner(&self, mut after: u64, want: &str) -> Result<u64, String> {
        loop {
            let e = self
                .call(
                    "wait_for",
                    json!({"cond": {"event": "focus", "after": after}, "timeout_ms": 20000}),
                )
                .map_err(|e| format!("waiting for owner {want}: {e}"))?;
            after = e["event"]["seq"]
                .as_u64()
                .ok_or("a focus event with no seq")?;
            if e["event"]["data"]["owner"] == want {
                return Ok(after);
            }
        }
    }

    /// Starts a chat from the top bar and waits until its composer has the keyboard.
    fn start_chat(&self) -> Result<u64, String> {
        let ready = self.call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": 20000}),
        )?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let button = format!("app.button.account-{account}");
        self.call(
            "wait_for",
            json!({"cond": {"test_id": button, "exists": true}, "timeout_ms": 10000}),
        )?;
        let t = self.last_seq()?;
        self.call("click", json!({"test_id": button}))?;
        self.event("chat_ready", t)?;
        let t = self.owner(t, "chat")?;
        self.there("shell", "#root .inbox .list > .it.on")?;
        Ok(t)
    }
}

/// Opens the app hidden against the real hub and the stand-in agent, runs `run` with the
/// driver, then quits it.
fn driven(run: impl FnOnce(&Driven) -> Result<(), String>) {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    drv.write_auth_file().unwrap();
    // The new agent dialog asks `accounts.list`: the stand-in's account reads as signed in.
    s.sign_in("claude");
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
    let all = || -> Result<(), String> {
        let (c, _, _) = listener.accept(&drv, Duration::from_secs(30))?;
        let d = Driven { c: &c };
        run(&d)?;
        d.call("quit", json!({}))?;
        if !c.wait_closed(Duration::from_secs(10)) {
            return Err("the app did not close".into());
        }
        Ok(())
    };
    let result = all();
    if result.is_err() {
        let _ = app.kill();
    }
    let status = app.wait().unwrap();
    let lines = lines.join().unwrap();
    result.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
    assert!(status.success(), "exit {status:?}; app said {lines:#?}");
}

/// A keydown on the focused element, bubbling; true if the page kept it from the browser.
fn press(key: &str, code: &str, mods: &str) -> String {
    format!(
        "const e = new KeyboardEvent('keydown', {{ key: '{key}', code: '{code}', {mods} \
         bubbles: true, cancelable: true }}); \
         (document.activeElement || document.body).dispatchEvent(e); return e.defaultPrevented;"
    )
}

/// The focused element of the shell page: its tag, classes, role, text, and whether it is in
/// the new agent dialog.
const ACTIVE_JS: &str = "const a = document.activeElement; \
     const m = document.querySelector('.na-modal'); \
     return { tag: a.tagName, cls: a.className, role: a.getAttribute('role'), \
       text: a.textContent.trim(), checked: a.getAttribute('aria-checked'), \
       inDialog: !!(m && m.contains(a)), dialog: !!m };";

/// The new agent dialog without a mouse: ⌘J opens it from the chat and it takes the keyboard;
/// Tab goes round inside it and stops at the choices v2 draws as plain elements (the account,
/// the folder, the segments); Enter picks one and focus stays on it though the dialog is
/// drawn again; Escape closes it and the keyboard is back where it was. Opened from its
/// button, focus is back on the button.
#[test]
fn the_new_agent_dialog_is_walked_with_the_keyboard() {
    driven(|d| {
        let t = d.start_chat()?;

        // From its button in the list's column (a click is the browser's Enter on a focused
        // button): Escape puts focus back on the button.
        d.shell(
            "const b = [...document.querySelectorAll('#root .inbox button')]\
             .find((x) => x.textContent.includes('Yeni ajan')); b.focus(); b.click(); return true;",
        )?;
        d.there("shell", "textarea.txt")?;
        let a = d.shell(ACTIVE_JS)?;
        assert_eq!(a["tag"], "TEXTAREA", "the dialog did not take focus: {a}");
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        let a = d.shell(ACTIVE_JS)?;
        assert_eq!(a["dialog"], false, "{a}");
        assert!(
            a["tag"] == "BUTTON" && a["text"].as_str().unwrap_or("").contains("Yeni ajan"),
            "focus is not back on the button that opened the dialog: {a}"
        );
        // The dialog covered the chat, which had the keyboard: it has it again.
        let t = d.owner(t, "chat")?;

        // ⌘J in the chat (the key the button names; ⌘N does the same): the dialog opens in
        // the shell page, which gets the keyboard.
        assert_eq!(d.chat(&press("j", "KeyJ", "metaKey: true,"))?, true);
        d.event("new_agent_dialog", t)?;
        d.there("shell", "textarea.txt")?;
        let t = d.owner(t, "shell:inbox")?;
        let a = d.shell(ACTIVE_JS)?;
        assert!(a["tag"] == "TEXTAREA" && a["inDialog"] == true, "{a}");
        assert_eq!(
            d.shell("return document.querySelector('.na-modal').getAttribute('aria-modal');")?,
            "true"
        );

        // Tab, until it is back on the task: every stop is in the dialog, and the account,
        // the folder and the segments are among them.
        let walk = d.shell(
            "const m = document.querySelector('.na-modal'); const seen = []; \
             for (let i = 0; i < 60; i++) { \
               document.activeElement.dispatchEvent(new KeyboardEvent('keydown', \
                 { key: 'Tab', code: 'Tab', bubbles: true, cancelable: true })); \
               const a = document.activeElement; \
               seen.push({ in: m.contains(a), tag: a.tagName, cls: a.className, role: a.getAttribute('role') }); \
               if (a.tagName === 'TEXTAREA') break; } \
             return seen;",
        )?;
        let stops = walk.as_array().cloned().unwrap_or_default();
        assert!(stops.len() > 8, "{walk}");
        assert!(
            stops.iter().all(|s| s["in"] == true),
            "Tab left the dialog: {walk}"
        );
        assert_eq!(
            stops.last().unwrap()["tag"],
            "TEXTAREA",
            "Tab did not come round: {walk}"
        );
        let has = |cls: &str, role: &str| {
            stops.iter().any(|s| {
                s["cls"].as_str().unwrap_or("").split(' ').any(|c| c == cls) && s["role"] == role
            })
        };
        assert!(has("nacc", "radio"), "the account is no Tab stop: {walk}");
        assert!(has("proj", "radio"), "the folder is no Tab stop: {walk}");
        assert!(
            stops
                .iter()
                .any(|s| s["tag"] == "A" && s["role"] == "radio"),
            "the segments are no Tab stops: {walk}"
        );
        // Shift+Tab from the task: the dialog's last stop, "Başlat".
        assert_eq!(d.shell(&press("Tab", "Tab", "shiftKey: true,"))?, true);
        let a = d.shell(ACTIVE_JS)?;
        assert!(
            a["inDialog"] == true && a["text"].as_str().unwrap_or("").starts_with("Başlat"),
            "{a}"
        );

        // A segment is picked with Enter; v2 draws the dialog again and focus stays on it.
        d.shell(
            "[...document.querySelectorAll('.na-modal .seg > a')]\
             .find((x) => x.textContent === 'Otomatik').focus(); return true;",
        )?;
        assert_eq!(d.shell(&press("Enter", "Enter", ""))?, true);
        let a = d.shell(ACTIVE_JS)?;
        assert!(
            a["text"] == "Otomatik" && a["checked"] == "true" && a["inDialog"] == true,
            "the choice was not made or focus was lost: {a}"
        );

        // Escape closes the dialog; the chat is shown again, its composer has the keyboard.
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        d.owner(t, "chat")?;
        assert_eq!(d.shell(ACTIVE_JS)?["dialog"], false);
        assert_eq!(d.chat(FOCUSED_JS)?, "input", "the composer is not focused");
        Ok(())
    });
}

/// A list row's menu without a mouse: Shift+F10 on the row opens it with focus on its first
/// option, the arrows and Tab stay inside it, Escape closes it and focus is back on the row;
/// after an option was taken it is in the list too (on the row, if the option left it there).
#[test]
fn a_rows_menu_opens_from_the_keyboard() {
    /// The menu, its options that are shown, and which of them has focus.
    const MENU_JS: &str = "const m = document.querySelector('#root .rowmenu'); \
         const o = m ? [...m.querySelectorAll('.o')].filter((x) => x.getClientRects().length) : []; \
         const a = document.activeElement; \
         return { open: !!m, role: m && m.getAttribute('role'), n: o.length, \
           at: o.indexOf(a), item: a.getAttribute('role'), tag: a.tagName, \
           row: a.matches('#root .inbox .list > .it'), \
           column: !!a.closest('#root .inbox') };";
    driven(|d| {
        let t = d.start_chat()?;
        // Shift+F6 from the chat: the list, on the chat's row.
        assert_eq!(d.chat(&press("F6", "F6", "shiftKey: true,"))?, true);
        d.owner(t, "shell:inbox")?;
        let m = d.shell(MENU_JS)?;
        assert!(m["row"] == true && m["open"] == false, "{m}");

        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        let m = d.shell(MENU_JS)?;
        assert!(m["open"] == true && m["role"] == "menu", "{m}");
        assert!(
            m["at"] == 0 && m["item"] == "menuitem" && m["tag"] == "BUTTON",
            "focus is not on the menu's first option: {m}"
        );
        let n = m["n"].as_i64().unwrap();
        assert!(n >= 1, "{m}");
        // Down to the next, End to the last, Down and Tab come round to the first.
        assert_eq!(d.shell(&press("ArrowDown", "ArrowDown", ""))?, true);
        assert_eq!(d.shell(MENU_JS)?["at"], 1 % n);
        assert_eq!(d.shell(&press("End", "End", ""))?, true);
        assert_eq!(d.shell(MENU_JS)?["at"], n - 1);
        assert_eq!(d.shell(&press("ArrowDown", "ArrowDown", ""))?, true);
        assert_eq!(d.shell(MENU_JS)?["at"], 0);
        assert_eq!(d.shell(&press("Tab", "Tab", "shiftKey: true,"))?, true);
        let m = d.shell(MENU_JS)?;
        assert!(
            m["at"] == n - 1 && m["open"] == true,
            "Tab left the menu: {m}"
        );

        // Escape (v2's own key): the menu goes, focus is on the row again.
        d.shell(&press("Escape", "Escape", ""))?;
        let m = d.shell(MENU_JS)?;
        assert!(
            m["open"] == false && m["row"] == true,
            "focus is not back on the row: {m}"
        );
        // An option taken (the click is the browser's Enter on a focused button): the same.
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        assert_eq!(d.shell(MENU_JS)?["at"], 0);
        d.shell("document.activeElement.click(); return true;")?;
        let m = d.shell(MENU_JS)?;
        assert!(
            m["open"] == false && m["column"] == true,
            "focus is not back in the list: {m}"
        );
        Ok(())
    });
}

/// A permission card without a mouse: its buttons are Tab stops before the composer; answered
/// with one of them, focus goes to the composer though the card is drawn again (it used to be
/// lost); and with the composer empty, Enter there allows once (v2's key).
#[test]
fn a_permission_is_answered_from_the_keyboard() {
    /// The page's Tab stops in order, as `allow`, `other` (another answer), `input` or `-`.
    const STOPS_JS: &str = "return [...document.querySelectorAll('button, input, select, textarea, [tabindex]')]\
         .filter((e) => !e.disabled && e.tabIndex >= 0 && e.getClientRects().length \
           && !e.hasAttribute('data-faustian-sentinel'))\
         .map((e) => e.id === 'input' ? 'input' : e.dataset.act !== 'decide' ? '-' \
           : e.dataset.option === 'allow' ? 'allow' : 'other');";
    driven(|d| {
        d.start_chat()?;
        let ask = |text: &str| -> Result<(), String> {
            d.call("island.type", json!({"selector": "#input", "text": text}))?;
            d.call("island.click", json!({"selector": "#go"}))?;
            d.there("chat", "button[data-act=\"decide\"]")?;
            Ok(())
        };
        ask("permission please")?;
        let stops = d.chat(STOPS_JS)?;
        let at = |what: &str| {
            stops
                .as_array()
                .and_then(|s| s.iter().position(|x| x == what))
                .unwrap_or_else(|| panic!("no {what} among the Tab stops: {stops}"))
        };
        assert!(
            at("allow") < at("input") && at("other") < at("input"),
            "the card's buttons are not before the composer: {stops}"
        );
        // Answered with the button (a click is the browser's Enter on a focused button): the
        // card is drawn again without it, and the composer has focus.
        d.chat(
            "const b = document.querySelector('button[data-act=\"decide\"][data-option=\"allow\"]'); \
             b.focus(); b.click(); return true;",
        )?;
        d.there("chat", ".perm .dec")?;
        assert_eq!(
            d.chat(FOCUSED_JS)?,
            "input",
            "focus was lost when the card was answered"
        );
        d.there("chat", "#go[data-act=\"send\"]")?;

        // The next one, answered with Enter in the empty composer.
        ask("permission again")?;
        d.chat("document.getElementById('input').focus(); return true;")?;
        assert_eq!(d.chat(&press("Enter", "Enter", ""))?, true);
        d.there("chat", "#go[data-act=\"send\"]")?;
        let decided = d.chat("return document.querySelectorAll('.perm .dec').length;")?;
        assert_eq!(decided, 2, "Enter in the composer did not answer the card");
        Ok(())
    });
}
