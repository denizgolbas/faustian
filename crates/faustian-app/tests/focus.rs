//! Keyboard focus between the top bar, the shell page and the chat island (h5mf9j; the shell
//! page loads the same page side, 6ywhky), answered by the test
//! driver (`t01-driver`, feature `automation`) as in `tests/drive.rs`: the app opens hidden
//! against the real hub and faustiand's stand-in agent. A chat is started with the defaults (`chat.start`);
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
#[path = "keys/driven.rs"]
mod driven;

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    time::Duration,
};

use common::Scratch;
use driven::{Driven, WAIT_MS, driven, driven_with, press};
use serde_json::{Value, json};
use t01_driver::client::{self, Listener};

const ACP: &str = env!("CARGO_BIN_EXE_faustian-app-acp-stub");
/// How long a call may take, and a wait may last (see `driven::WAIT_MS`: every wait is for an
/// event or a state, these only bound it).
const CALL: Duration = Duration::from_secs(120);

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
fn a_chat_opens_with_its_composer_focused_and_f6_walks_on_to_the_top_bar() {
    driven(|d| {
        // Before a chat, the island is the shell's; its page has the focus script started.
        d.call(
            "wait_for",
            json!({"cond": {"event": "ready"}, "timeout_ms": WAIT_MS}),
        )?;
        let shell = d.shell(SHELL_FOCUS_JS)?;
        assert_eq!(
            shell,
            json!(["object", 2, true]),
            "the shell page has no focus script"
        );
        // The title is a stop of the top bar from the start.
        let title = d.call("query", json!({"test_id": "app.label.title"}))?;
        assert_eq!(title.as_array().map(Vec::len), Some(1), "{title}");

        // The chat page is ready: the chat owns the keyboard and the composer has focus.
        let t = d.start_chat()?;
        assert_eq!(d.chat(FOCUSED_JS)?, "input", "the composer is not focused");

        // F6 in the page: reserved, so the page keeps its hands off and sends it back. The
        // next region is the shell's context panel when it has something to focus (a changed
        // file, a subagent: none in a new chat), else the top bar.
        assert_eq!(
            d.chat(PRESS_F6_JS)?,
            true,
            "the page did not take F6 as a reserved chord"
        );

        // The top bar: its title, the one stop there.
        let mut after = t;
        let owner = loop {
            let e = d.call(
                "wait_for",
                json!({"cond": {"event": "focus", "after": after}, "timeout_ms": WAIT_MS}),
            )?;
            after = e["event"]["seq"]
                .as_u64()
                .ok_or("a focus event with no seq")?;
            let owner = e["event"]["data"]["owner"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if owner != "shell:ctx" {
                break owner;
            }
        };
        assert_eq!(owner, "title", "F6 did not reach the top bar");
        Ok(())
    });
}

/// The chat page put focus somewhere itself, on something that is no Tab stop (as it does for
/// a card the shell's right panel asks it to show: `tabindex="-1"`, focused from script), and
/// the host's "enter where focus was last" comes after that: focus stays where the page put
/// it. It used to go back to the composer, so a card shown from the panel was scrolled to
/// while the keyboard stayed in the message box.
#[test]
fn the_chat_page_keeps_the_focus_it_took_itself_when_the_keyboard_comes_back() {
    /// What has focus in the chat page: the id of a message of the log, or of an element.
    const AT_JS: &str = "const a = document.activeElement; \
         return a ? (a.dataset.id ? 'item ' + a.dataset.id : a.id || a.tagName) : null;";
    driven(|d| {
        let t = d.start_chat()?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": WAIT_MS}),
        )?;
        // The keyboard goes to the shell's list.
        assert_eq!(d.chat(&press("F6", "F6", "shiftKey: true,"))?, true);
        let t = d.owner(t, "shell:inbox")?;
        // The page shows one of its messages, as for a card: no Tab stop, focused from script.
        let shown = d.chat(
            "const c = document.querySelector('#log > [data-id]'); c.tabIndex = -1; \
             c.focus({ preventScroll: true }); return 'item ' + c.dataset.id;",
        )?;
        assert_eq!(
            d.chat(AT_JS)?,
            shown,
            "the page could not focus its message"
        );
        // The keyboard comes back to the chat, where focus was last (F6 from the list).
        assert_eq!(d.shell(&press("F6", "F6", ""))?, true);
        d.owner(t, "chat")?;
        assert_eq!(
            d.chat(AT_JS)?,
            shown,
            "the composer took the focus the page had put on its message"
        );
        Ok(())
    });
}

/// The app's shortcuts from the key table, pressed in the chat page (reserved chords, sent
/// back as `key.chord`): ⌘. stops the turn that is running, ⌘W closes the window.
#[test]
fn cmd_period_stops_a_running_turn_and_cmd_w_closes_the_window() {
    not_on_the_desk!();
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
            "600000",
        ])
        .env("FAUSTIAN_HOME", s.home())
        .envs(s.own_env())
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
        let (c, _, _) = listener.accept(&drv, Duration::from_secs(120))?;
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
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": WAIT_MS}),
        )?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let before_chat = last_seq()?;
        call("chat.start", json!({"account": account}))?;
        // (The click may focus the button's own stop first, when the chat is slow to start.)
        let mut after = before_chat;
        loop {
            let e = call(
                "wait_for",
                json!({"cond": {"event": "focus", "after": after}, "timeout_ms": WAIT_MS}),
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
            json!({"selector": "#log", "text": "slow line 3", "timeout_ms": WAIT_MS}),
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
            json!({"cond": {"event": "turn_stop", "after": before_stop}, "timeout_ms": WAIT_MS}),
        )?;
        call(
            "island.wait_for",
            json!({"selector": "#go[data-act=\"send\"]", "timeout_ms": WAIT_MS}),
        )?;
        // ⌘. with no turn running asks for nothing.
        let idle = last_seq()?;
        call("island.eval", json!({"js": press(".", "Period")}))?;
        let action = call(
            "wait_for",
            json!({"cond": {"event": "action", "after": idle}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(action["event"]["data"]["id"], "agent.stop", "{action}");
        let after = call("events", json!({"after": idle}))?;
        assert!(
            !after.to_string().contains("turn_stop"),
            "a stop was asked for with no turn running: {after}"
        );

        // ⌘W: the window closes, and the app ends with it. (It may close the driver's
        // connection before this call is answered: the call's answer is not what is checked.)
        let _ = call("island.eval", json!({"js": press("w", "KeyW")}));
        assert!(
            c.wait_closed(Duration::from_secs(60)),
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
    not_on_the_desk!();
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
            "600000",
        ])
        .env("FAUSTIAN_HOME", s.home())
        .envs(s.own_env())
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
        let (c, _, _) = listener.accept(&drv, Duration::from_secs(120))?;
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
                    json!({"cond": {"event": "focus", "after": after}, "timeout_ms": WAIT_MS}),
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
                json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": WAIT_MS}),
            )?;
            Ok(e["event"]["data"]["chat"]
                .as_str()
                .unwrap_or_default()
                .to_string())
        };

        let ready = call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": WAIT_MS}),
        )?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        // The first chat, with the defaults.
        let t0 = last_seq()?;
        call("chat.start", json!({"account": account}))?;
        let first = chat_ready(t0)?;
        owner(t0, "chat")?;
        // (The shell's page may be ready after the chat's: its list, with the chat's row and
        // "Yeni ajan" over it, is waited for before it is used.)
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .inbox .list > .it.on", "timeout_ms": WAIT_MS}),
        )?;

        // The second, from the shell's new agent dialog (⌘Enter starts it).
        let t1 = Driven { c: &c }.new_agent_clicked()?;
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "textarea.txt", "timeout_ms": WAIT_MS}),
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
            json!({"island": "chat", "selector": "#log", "text": "echo: ikinci", "timeout_ms": WAIT_MS}),
        )?;
        // Both are listed; the second is the one shown. The list is one Tab stop: its row.
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .inbox .list > .it.on", "timeout_ms": WAIT_MS}),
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
        // In a list too short to show both rows, the row the arrow goes to is scrolled into view.
        let seen = shell(&format!(
            "const list = document.querySelector('#root .inbox .list'); \
             Object.assign(list.style, {{ flex: 'none', height: '70px', overflow: 'auto' }}); \
             list.scrollTop = '{arrow}' === 'ArrowDown' ? 0 : list.scrollHeight; \
             const e = new KeyboardEvent('keydown', {{ key: '{arrow}', code: '{arrow}', \
               bubbles: true, cancelable: true }}); \
             document.activeElement.dispatchEvent(e); \
             const box = list.getBoundingClientRect(); \
             const row = document.activeElement.getBoundingClientRect(); \
             const mid = (row.top + row.bottom) / 2; \
             Object.assign(list.style, {{ flex: '', height: '', overflow: '' }}); \
             return [e.defaultPrevented, mid > box.top && mid < box.bottom];"
        ))?;
        assert_eq!(
            seen,
            json!([true, true]),
            "the row is not scrolled into view"
        );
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
            c.wait_closed(Duration::from_secs(60)),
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

/// The focused element of the shell page: its tag, classes, role, text, and whether it is in
/// the new agent dialog.
const ACTIVE_JS: &str = "const a = document.activeElement; \
     const m = document.querySelector('.na-modal'); \
     return { tag: a.tagName, cls: a.className, role: a.getAttribute('role'), \
       text: a.textContent.trim(), checked: a.getAttribute('aria-checked'), \
       inDialog: !!(m && m.contains(a)), dialog: !!m };";

/// The new agent dialog without a mouse: ⌘N opens it from the chat and it takes the keyboard;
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
        d.new_agent()?;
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

        // ⌘⌥J in the chat (the key the search box names): the keyboard goes to the shell page,
        // into that box; Escape there is the page's, and ⌘N from the chat goes on below.
        assert_eq!(
            d.chat(&press("j", "KeyJ", "metaKey: true, altKey: true,"))?,
            true
        );
        let t = d.owner(t, "shell:inbox")?;
        assert_eq!(
            d.shell("return document.activeElement.matches('#root .ajan .search input');")?,
            true,
            "focus is not in the search box"
        );
        // F6 from the list column: the chat again.
        assert_eq!(d.shell(&press("F6", "F6", ""))?, true);
        let t = d.owner(t, "chat")?;

        // ⌘N in the chat (the key the button names, as design/KLAVYE.md has it; ⌘J does the
        // same for now): the dialog opens in the shell page, which gets the keyboard.
        assert_eq!(d.chat(&press("n", "KeyN", "metaKey: true,"))?, true);
        d.event("new_agent_dialog", t)?;
        d.there("shell", "textarea.txt")?;
        let t = d.owner(t, "shell:inbox")?;
        let a = d.shell(ACTIVE_JS)?;
        assert!(a["tag"] == "TEXTAREA" && a["inDialog"] == true, "{a}");
        assert_eq!(
            d.shell("return document.querySelector('.na-modal').getAttribute('aria-modal');")?,
            "true"
        );

        // Tab, until it is back on the task: every stop is in the dialog, and the project,
        // the fields that open a list and the segments are among them.
        let walk = d.shell(
            "const m = document.querySelector('.na-modal'); const seen = []; \
             for (let i = 0; i < 60; i++) { \
               document.activeElement.dispatchEvent(new KeyboardEvent('keydown', \
                 { key: 'Tab', code: 'Tab', bubbles: true, cancelable: true })); \
               const a = document.activeElement; \
               seen.push({ in: m.contains(a), tag: a.tagName, cls: a.className, role: a.getAttribute('role'), \
                 pop: a.getAttribute('aria-haspopup'), name: a.getAttribute('aria-labelledby') }); \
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
        let lists: Vec<&str> = stops
            .iter()
            .filter(|s| s["pop"] == "listbox")
            .filter_map(|s| s["name"].as_str())
            // ("Model" has a list once an agent of the account said its models: the chat's
            // may have by now, or not.)
            .filter(|n| !n.starts_with("na-l-model "))
            .collect();
        assert_eq!(
            lists,
            // (From the task on: "Proje", in the head, comes round last.)
            [
                "na-l-tool na-v-tool na-t-tool",
                "na-l-account na-v-account na-t-account",
                "na-l-mode na-v-mode",
                "na-l-proj na-v-proj"
            ],
            "the project and the fields are no Tab stops: {walk}"
        );
        assert!(
            stops
                .iter()
                .any(|s| s["tag"] == "A" && s["role"] == "radio"),
            "the segments are no Tab stops: {walk}"
        );
        // Shift+Tab from the task: the head's stops ("Kapat", then "Proje"), then round to the
        // dialog's last one, "Başlat".
        assert_eq!(d.shell(&press("Tab", "Tab", "shiftKey: true,"))?, true);
        assert_eq!(
            d.shell("return document.activeElement.getAttribute('aria-label');")?,
            "Kapat"
        );
        assert_eq!(d.shell(&press("Tab", "Tab", "shiftKey: true,"))?, true);
        assert_eq!(
            d.shell("return document.activeElement.getAttribute('aria-labelledby');")?,
            "na-l-proj na-v-proj"
        );
        assert_eq!(d.shell(&press("Tab", "Tab", "shiftKey: true,"))?, true);
        let a = d.shell(ACTIVE_JS)?;
        assert!(
            a["inDialog"] == true && a["text"].as_str().unwrap_or("").starts_with("Başlat"),
            "{a}"
        );

        // A field's list: its button opens it (a click is the browser's Enter on a button),
        // Tab goes into it, Enter picks a choice; the list closes and focus is back on the
        // button, which says the choice.
        d.shell(
            "const b = document.querySelector('.na-modal .fld-mode button.sel'); b.focus(); b.click(); \
             return true;",
        )?;
        assert_eq!(d.shell(&press("Tab", "Tab", ""))?, true);
        let a = d.shell(ACTIVE_JS)?;
        assert!(
            a["inDialog"] == true && a["text"].as_str().unwrap_or("").contains("Her şeyi sor"),
            "Tab did not go into the list: {a}"
        );
        assert_eq!(d.shell(&press("Tab", "Tab", ""))?, true);
        assert_eq!(d.shell(&press("Enter", "Enter", ""))?, true);
        let a = d.shell(
            "const a = document.activeElement; \
             return JSON.stringify({ text: a.textContent, open: a.getAttribute('aria-expanded'), \
               list: !!document.querySelector('.na-modal .menu') });",
        )?;
        let a: Value =
            serde_json::from_str(a.as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
        assert_eq!(
            a,
            json!({"text": "Önce plan▾", "open": "false", "list": false}),
            "the choice was not made or focus was lost"
        );
        // Escape closes an open list first, focus back on its button; the dialog stays.
        d.shell("document.querySelector('.na-modal .fld-mode button.sel').click(); return true;")?;
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        let a = d.shell(
            "const a = document.activeElement; \
             return JSON.stringify({ text: a.textContent, list: !!document.querySelector('.na-modal .menu'), \
               dialog: !!document.querySelector('.na-modal') });",
        )?;
        let a: Value =
            serde_json::from_str(a.as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
        assert_eq!(
            a,
            json!({"text": "Önce plan▾", "list": false, "dialog": true})
        );

        // Escape closes the dialog; the chat is shown again, its composer has the keyboard.
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        d.owner(t, "chat")?;
        assert_eq!(d.shell(ACTIVE_JS)?["dialog"], false);
        assert_eq!(d.chat(FOCUSED_JS)?, "input", "the composer is not focused");
        Ok(())
    });
}

/// ⌘J from a chat starts another one with the defaults (design/KLAVYE.md: a new chat, as in
/// v2), not the new agent dialog (⌘N): the new chat is shown in the list, and its composer has
/// the keyboard.
#[test]
fn cmd_j_starts_a_chat_with_the_defaults() {
    driven(|d| {
        let t = d.start_chat()?;
        assert_eq!(d.chat(&press("j", "KeyJ", "metaKey: true,"))?, true);
        let started = said(d, "chat_started", t)?;
        d.event("chat_ready", t)?;
        // The keyboard goes back to the chat, before or after the new one started or is ready
        // (or never leaves it): what counts is its owner now.
        back_to(d, t, "chat")?;
        let since = d.call("events", json!({"after": t}))?;
        assert!(
            !since.to_string().contains("new_agent_dialog"),
            "⌘J opened the dialog: {started}"
        );
        // Both chats are listed; the new one is shown.
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .inbox", "until":
                "return document.querySelectorAll('#root .inbox .list > .it').length === 2 || null;",
                "timeout_ms": WAIT_MS}),
        )?;
        back_to(d, t, "chat")?;
        Ok(())
    });
}

/// Waits until the keyboard's owner is `want` again, as it was at event `after`: the last owner
/// said since then is `want` (or none was: it never left), else a later one is. The owner is
/// said only when it changes, so one that came back before a later event is not missed.
fn back_to(d: &Driven, after: u64, want: &str) -> Result<(), String> {
    let last = d
        .call("events", json!({}))?
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .find(|e| e["seq"].as_u64().unwrap_or(0) > after && e["name"] == "focus")
        .map(|e| (e["seq"].as_u64().unwrap_or(0), e["data"]["owner"] == want));
    match last {
        None | Some((_, true)) => Ok(()),
        Some((seq, false)) => d.owner(seq, want).map(|_| ()),
    }
}

/// An event after `after`, with what it says.
fn said(d: &Driven, name: &str, after: u64) -> Result<Value, String> {
    let e = d
        .call(
            "wait_for",
            json!({"cond": {"event": name, "after": after}, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for the event {name}: {e}"))?;
    Ok(e["event"]["data"].clone())
}

/// The keyboard's next owner after `after`, which moves on to that event.
fn next_owner(d: &Driven, after: &mut u64) -> Result<String, String> {
    let e = d
        .call(
            "wait_for",
            json!({"cond": {"event": "focus", "after": *after}, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for the keyboard's next owner: {e}"))?;
    *after = e["event"]["seq"]
        .as_u64()
        .ok_or("a focus event with no seq")?;
    Ok(e["event"]["data"]["owner"]
        .as_str()
        .unwrap_or_default()
        .to_string())
}

/// The next line of the window's own that was said to a screen reader after `after` (a `said`
/// event), which moves on to it.
fn next_said(d: &Driven, after: &mut u64) -> Result<Value, String> {
    let e = d
        .call(
            "wait_for",
            json!({"cond": {"event": "said", "after": *after}, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for a line to be said: {e}"))?;
    *after = e["event"]["seq"]
        .as_u64()
        .ok_or("a said event with no seq")?;
    Ok(e["event"]["data"].clone())
}

/// The close question (the window is closed while an agent works: "N ajan çalışıyor." and three
/// buttons, the window's own) without a mouse and for a screen reader: it is said as it opens,
/// with what its answers do and the button that has the keyboard; Tab and Shift+Tab go between
/// the buttons, each said as it takes the keyboard; Escape leaves the question and the
/// keyboard is back where it was, in the chat's composer.
#[test]
fn the_close_question_is_said_and_gives_the_keyboard_back() {
    driven(|d| {
        d.start_chat()?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "slow please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "slow line 3", "timeout_ms": WAIT_MS}),
        )?;

        // ⌘W in the chat while its agent writes.
        let mut t = d.last_seq()?;
        assert_eq!(d.chat(&press("w", "KeyW", "metaKey: true,"))?, true);
        assert_eq!(said(d, "leave_asked", t)?["working"], 1);
        let asked = next_said(d, &mut t)?;
        assert_eq!(
            (&asked["what"], &asked["by"]),
            (&json!("leave"), &json!("system"))
        );
        let text = asked["text"].as_str().unwrap_or("");
        assert!(
            text.starts_with("1 ajan çalışıyor. Arka planda bitsin: ")
                && text.ends_with(" Arka planda bitsin, düğme"),
            "{text}"
        );
        // Tab: the next button, said. Shift+Tab: back.
        assert_eq!(d.key("tab")?, true);
        assert_eq!(next_said(d, &mut t)?["text"], "Durdur ve çık, düğme");
        assert_eq!(d.key("tab")?, true);
        assert_eq!(next_said(d, &mut t)?["text"], "Vazgeç, düğme");
        assert_eq!(d.key("shift-tab")?, true);
        assert_eq!(next_said(d, &mut t)?["text"], "Durdur ve çık, düğme");

        // Escape: nothing is closed, and the keyboard is the chat's again, in its composer.
        assert_eq!(d.key("escape")?, true);
        assert_eq!(said(d, "leave_chosen", t)?["choice"], "cancel");
        assert_eq!(said(d, "focus_again", t)?["owner"], "chat");
        d.there("chat", "#log")?;
        assert_eq!(d.chat(FOCUSED_JS)?, "input", "the composer is not focused");
        // The turn still runs: it is stopped, so that the test's own quit asks nothing.
        assert_eq!(d.chat(&press(".", "Period", "metaKey: true,"))?, true);
        d.event("turn_stop", t)?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        Ok(())
    });
}

/// The shell's page never starts and the window says so under the top bar, with "Yeniden
/// dene" (the host's test hook makes such a page). Without a mouse: the keyboard goes to the
/// button as the line appears, the line is said to a screen reader (by the system: no page is
/// there to say it), Tab and Shift+Tab go between the button and the bar's other stops, and
/// Enter tries again; the page starts, the button is gone and the title has the keyboard.
#[test]
fn a_shell_page_that_did_not_open_is_tried_again_from_the_keyboard() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let never = [("FAUSTIAN_TEST_ISLAND_NEVER", "shell")];
    driven_with(&s, &drv, None, &never, "quit", |d| {
        d.event("island_gave_up", 0)?;
        d.owner(0, "page-retry")?;
        let line = said(d, "announced", 0)?;
        assert_eq!(
            line,
            json!({"text": "Faustian'ın sayfası açılamadı: bir kez yeniden denendi, yine başlamadı.",
                "by": "system"})
        );

        // It is the bar's last stop: Shift+Tab goes to the stop before it (the gear), and
        // Tab from there comes back to it.
        let mut t = d.last_seq()?;
        assert_eq!(d.key("shift-tab")?, true);
        assert_eq!(next_owner(d, &mut t)?, "settings");
        assert_eq!(d.key("tab")?, true);
        assert_eq!(next_owner(d, &mut t)?, "page-retry");

        assert_eq!(d.key("enter")?, true);
        assert_eq!(said(d, "island_retried", t)?["island"], "shell");
        d.event("ready", t)?;
        d.owner(t, "title")?;
        d.call(
            "wait_for",
            json!({"cond": {"test_id": "app.button.page-retry", "exists": false}, "timeout_ms": WAIT_MS}),
        )?;
        Ok(())
    });
}

/// The same for a chat's page, started from its account's button in the top bar: the button
/// under the bar takes the keyboard, the shell's page says the line in its alert region, and
/// Space tries again; the chat's page starts and its composer has the keyboard.
#[test]
fn a_chat_page_that_did_not_open_is_tried_again_from_the_keyboard() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let never = [("FAUSTIAN_TEST_ISLAND_NEVER", "chat")];
    driven_with(&s, &drv, None, &never, "quit", |d| {
        let ready = said(d, "hub_ready", 0)?;
        d.event("ready", 0)?;
        let account = ready["accounts"][0].as_str().unwrap_or("claude");
        let t = d.last_seq()?;
        d.call("chat.start", json!({"account": account}))?;
        d.event("island_gave_up", t)?;
        let t = d.owner(t, "page-retry")?;
        let line = "Sohbetin sayfası açılamadı: bir kez yeniden denendi, yine başlamadı.";
        assert_eq!(
            said(d, "announced", 0)?,
            json!({"text": line, "by": "page"})
        );
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#fa-alert", "text": line, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("the shell page does not say the line: {e}"))?;

        assert_eq!(d.key("space")?, true);
        assert_eq!(said(d, "island_retried", t)?["island"], "chat");
        d.event("chat_ready", t)?;
        d.owner(t, "chat")?;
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

        // The list is drawn anew under the open menu (the chat's turn starts, then ends: its
        // row says so): v2 draws the menu again with its own options and the app adds its two
        // after that. Focus stays on the option it was on, the last one, which is the app's.
        d.shell("document.querySelector('#root .rowmenu').dataset.old = '1'; return true;")?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": WAIT_MS}),
        )?;
        d.there("shell", "#root .rowmenu:not([data-old])")?;
        let m = d.shell(MENU_JS)?;
        assert!(
            m["at"] == n - 1 && m["open"] == true,
            "focus moved in the menu when the list was drawn anew: {m}"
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

/// A team chat's "Ekip açık" without a mouse (the app's team.js draws the chip in the chat's
/// header and its menu on the page's body): Enter on the chip opens the menu with focus on its
/// first option and the chip says that it is open; the arrows, Home and End walk the options
/// and Tab stays among them; Escape closes the menu with focus back on the chip. An option
/// taken: what came of it is said to a screen reader.
#[test]
fn a_team_chats_menu_is_walked_with_the_keyboard() {
    /// The menu's options, which of them has focus, and what the chip says of the menu.
    const TEAM_JS: &str = "const m = document.querySelector('.fa-team-menu'); \
         const o = m ? [...m.querySelectorAll('[role=menuitem]')] : []; \
         const a = document.activeElement; \
         const chip = document.querySelector('#root .ajan .chead .fa-team'); \
         return { open: !!m, n: o.length, at: o.indexOf(a), chip: !!chip && a === chip, \
           expanded: chip ? chip.getAttribute('aria-expanded') : null };";
    driven(|d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        // A chat with its team on, from the new agent dialog.
        let t = d.new_agent_clicked()?;
        d.there("shell", ".na-modal .team [role=switch]")?;
        d.shell(
            "document.querySelector('.na-modal .team [role=switch]').click(); \
             const ta = document.querySelector('.na-modal textarea.txt'); ta.value = 'bir'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); \
             [...document.querySelectorAll('.na-modal .foot button')]\
               .find((b) => b.textContent.trim().startsWith('Başlat')).click(); return true;",
        )?;
        d.event("chat_ready", t)?;
        d.there("shell", "#root .ajan .chead .fa-team")?;
        let m = d.shell(TEAM_JS)?;
        assert!(m["open"] == false && m["expanded"] == "false", "{m}");

        // Enter on the chip (a click is the browser's Enter on a focused button).
        d.shell(
            "const c = document.querySelector('#root .ajan .chead .fa-team'); \
             c.focus(); c.click(); return true;",
        )?;
        let m = d.shell(TEAM_JS)?;
        assert!(
            m["open"] == true && m["at"] == 0 && m["expanded"] == "true",
            "the menu is not open with focus on its first option: {m}"
        );
        let n = m["n"].as_i64().unwrap();
        assert_eq!(n, 2, "{m}");
        assert_eq!(d.shell(&press("ArrowDown", "ArrowDown", ""))?, true);
        assert_eq!(d.shell(TEAM_JS)?["at"], 1);
        assert_eq!(d.shell(&press("ArrowDown", "ArrowDown", ""))?, true);
        assert_eq!(d.shell(TEAM_JS)?["at"], 0, "Down on the last goes round");
        assert_eq!(d.shell(&press("End", "End", ""))?, true);
        assert_eq!(d.shell(TEAM_JS)?["at"], n - 1);
        assert_eq!(d.shell(&press("Home", "Home", ""))?, true);
        assert_eq!(d.shell(TEAM_JS)?["at"], 0);
        assert_eq!(d.shell(&press("ArrowUp", "ArrowUp", ""))?, true);
        assert_eq!(d.shell(TEAM_JS)?["at"], n - 1, "Up on the first goes round");
        // Tab does not leave the open menu.
        assert_eq!(d.shell(&press("Tab", "Tab", ""))?, true);
        let m = d.shell(TEAM_JS)?;
        assert!(m["open"] == true && m["at"] == 0, "Tab left the menu: {m}");
        assert_eq!(d.shell(&press("Tab", "Tab", "shiftKey: true,"))?, true);
        let m = d.shell(TEAM_JS)?;
        assert!(
            m["open"] == true && m["at"] == n - 1,
            "Shift+Tab left the menu: {m}"
        );

        // Escape: the menu goes, focus is on the chip, which says the menu is closed.
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        let m = d.shell(TEAM_JS)?;
        assert!(
            m["open"] == false && m["chip"] == true && m["expanded"] == "false",
            "focus is not back on the chip: {m}"
        );

        // "Ekibi kapat" taken with the keyboard: what came of it is said (the line itself
        // is kept from saying it a second time).
        d.shell("document.activeElement.click(); return true;")?;
        assert_eq!(d.shell(TEAM_JS)?["at"], 0);
        d.shell("document.activeElement.click(); return true;")?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#fa-live", "text": "Ekip kapatıldı.",
                "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("what came of the menu is not said: {e}"))?;
        assert_eq!(
            d.shell(
                "const n = document.querySelector('#root .ajan .chead .fa-team-note'); \
                 return [n.getAttribute('role'), n.getAttribute('aria-live'), n.textContent];"
            )?,
            json!(["status", "off", "Ekip kapatıldı."])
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

        // A third: Enter on one of its buttons is that button's own (v2), the page's key does
        // not answer it; Esc with a menu of the chat open closes the menu only, it never
        // rejects the question; Esc in the empty composer then does.
        ask("permission three")?;
        d.chat(
            "document.querySelector('button[data-act=\"decide\"][data-option=\"reject\"]').focus(); \
             return true;",
        )?;
        assert_eq!(
            d.chat(&press("Enter", "Enter", ""))?,
            false,
            "the page's key answered from a button"
        );
        d.chat(
            "const b = document.querySelector('button[data-act=\"settings\"]'); b.focus(); b.click(); \
             return true;",
        )?;
        assert_eq!(
            d.chat("return !document.getElementById('menu').hidden;")?,
            true
        );
        assert_eq!(d.chat(&press("Escape", "Escape", ""))?, true);
        assert_eq!(
            d.chat("return document.getElementById('menu').hidden;")?,
            true,
            "Esc did not close the menu"
        );
        d.chat("document.getElementById('input').focus(); return true;")?;
        assert_eq!(d.chat(&press("Escape", "Escape", ""))?, true);
        d.there("chat", "#go[data-act=\"send\"]")?;
        let decided = d.chat("return document.querySelectorAll('.perm .dec').length;")?;
        assert_eq!(decided, 3, "one answer for the third card, Esc's");
        Ok(())
    });
}

/// The history view without a mouse: opened from the list's clock button, focus is on its
/// list; Escape (v2's key) closes it and focus is back on the button. Enter on a chat's card
/// picks it and focus stays on the card; the period and the account filter are picked with
/// Enter and keep focus though v2 draws the view anew; "Kaldığı yerden devam et" opens the
/// chat again.
#[test]
fn the_history_is_walked_with_the_keyboard() {
    /// The focused element of the shell page, and what the history shows.
    const HIST_JS: &str = "const a = document.activeElement; \
         return { tag: a.tagName, cls: a.className, role: a.getAttribute('role'), \
           text: a.textContent.trim(), title: a.title, stop: a.tabIndex, \
           checked: a.getAttribute('aria-checked'), selected: a.getAttribute('aria-selected'), \
           card: a.matches('#root .hs-list .items > .hc'), \
           history: !!document.querySelector('#root > .hs'), \
           picked: !!document.querySelector('#root .hs-rp .acts button.primary') };";
    driven(|d| {
        d.open_history()?;
        // Focus went into the view, to its list's card.
        let a = d.shell(HIST_JS)?;
        assert!(
            a["card"] == true && a["role"] == "option" && a["stop"] == 0,
            "focus is not on the history's list: {a}"
        );
        // Escape: back to the chats, focus on the button that opened the history.
        d.shell(&press("Escape", "Escape", ""))?;
        d.there("shell", "#root > .ajan")?;
        let a = d.shell(HIST_JS)?;
        assert!(
            a["tag"] == "BUTTON" && a["text"] == "Geçmiş",
            "focus is not back on the rail's \"Geçmiş\": {a}"
        );
        // Again (a click is the browser's Enter on a focused button).
        d.shell("document.activeElement.click(); return true;")?;
        d.there("shell", "#root .hs .hs-list .items > .hc")?;
        assert_eq!(d.shell(HIST_JS)?["card"], true);

        // Enter on the card picks the chat: its details are shown, focus is still on the card.
        assert_eq!(d.shell(&press("Enter", "Enter", ""))?, true);
        d.there("shell", "#root .hs-rp .acts button.primary")?;
        let a = d.shell(HIST_JS)?;
        assert!(
            a["card"] == true && a["selected"] == "true",
            "focus left the picked card: {a}"
        );

        // The period: a choice picked with Enter; the view is drawn anew, focus stays on it.
        d.shell(
            "[...document.querySelectorAll('#root .hs .seg > a')]\
             .find((x) => x.textContent === '30 gün').focus(); return true;",
        )?;
        assert_eq!(d.shell(&press("Enter", "Enter", ""))?, true);
        d.there("shell", "#root .hs .seg > a.on:last-child")?;
        let a = d.shell(HIST_JS)?;
        assert!(
            a["text"] == "30 gün" && a["role"] == "radio" && a["checked"] == "true",
            "the period was not picked or focus was lost: {a}"
        );
        // The account filter, the same way.
        d.shell("document.querySelector('#root .hs-list .flt > span:nth-child(2)').focus(); return true;")?;
        assert_eq!(d.shell(&press(" ", "Space", ""))?, true);
        let a = d.shell(HIST_JS)?;
        assert!(
            a["role"] == "radio" && a["checked"] == "true" && a["cls"] == "on",
            "the filter was not picked or focus was lost: {a}"
        );

        // "Kaldığı yerden devam et" (the browser's Enter on a focused button): the chat is
        // open again and has the keyboard.
        let t = d.last_seq()?;
        d.shell(
            "const b = document.querySelector('#root .hs-rp .acts button.primary'); \
             b.focus(); b.click(); return true;",
        )?;
        d.event("chat_ready", t)?;
        d.owner(t, "chat")?;
        d.there("shell", "#root > .ajan")?;
        Ok(())
    });
}

/// The chat page's menus without a mouse: opened from its button a menu takes focus (on the
/// choice that is set, else the first row); the arrows, Home, End and Tab stay inside it;
/// Enter picks; Escape (v2's key) closes it; and focus is back on the button, or in the
/// composer when a command was picked. A sub-agent's box opens with Enter on its head line,
/// which keeps focus.
#[test]
fn the_chat_pages_menus_are_walked_with_the_keyboard() {
    /// The menu, its rows that are shown, and where focus is.
    const MENU_JS: &str = "const m = document.getElementById('menu'); \
         const rows = [...m.querySelectorAll('.it[data-pick]')].filter((r) => r.getClientRects().length); \
         const a = document.activeElement; \
         return { open: !m.hidden, n: rows.length, at: rows.indexOf(a), \
           role: a.getAttribute('role'), checked: a.getAttribute('aria-checked'), \
           text: a.textContent.trim(), act: a.dataset ? a.dataset.act || null : null, id: a.id };";
    let open = |act: &str| {
        format!(
            "const b = document.querySelector('button[data-act=\"{act}\"]'); \
             b.focus(); b.click(); return true;"
        )
    };
    driven(|d| {
        d.start_chat()?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "commands? run-subagent"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: commands?", "timeout_ms": WAIT_MS}),
        )?;
        d.there("chat", "#go[data-act=\"send\"]")?;

        // The commands (a click is the browser's Enter on the focused "/" button).
        d.chat(&open("commands"))?;
        let m = d.chat(MENU_JS)?;
        assert!(
            m["open"] == true && m["at"] == 0 && m["role"] == "menuitem",
            "the menu did not take focus: {m}"
        );
        let n = m["n"].as_i64().unwrap();
        assert!(n >= 2, "{m}");
        assert_eq!(d.chat(&press("ArrowDown", "ArrowDown", ""))?, true);
        assert_eq!(d.chat(MENU_JS)?["at"], 1);
        assert_eq!(d.chat(&press("End", "End", ""))?, true);
        assert_eq!(d.chat(MENU_JS)?["at"], n - 1);
        assert_eq!(d.chat(&press("Tab", "Tab", ""))?, true);
        let m = d.chat(MENU_JS)?;
        assert!(m["at"] == 0 && m["open"] == true, "Tab left the menu: {m}");
        // Enter picks "/review": it is written in the composer, which has focus.
        assert_eq!(d.chat(&press("Enter", "Enter", ""))?, true);
        let m = d.chat(MENU_JS)?;
        assert!(m["open"] == false && m["id"] == "input", "{m}");
        assert_eq!(
            d.chat("return document.getElementById('input').value;")?,
            "/review "
        );
        d.call("island.type", json!({"selector": "#input", "text": ""}))?;

        // The model: focus starts on the one that is set; Down and Enter pick the next; the
        // menu closes and focus is on its button again, which names the new model.
        d.chat(&open("settings"))?;
        let m = d.chat(MENU_JS)?;
        assert!(
            m["open"] == true && m["role"] == "menuitemradio" && m["checked"] == "true",
            "focus is not on the model that is set: {m}"
        );
        assert_eq!(d.chat(&press("ArrowDown", "ArrowDown", ""))?, true);
        let next = d.chat(MENU_JS)?["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert_eq!(d.chat(&press(" ", "Space", ""))?, true);
        let m = d.chat(MENU_JS)?;
        assert!(
            m["open"] == false && m["act"] == "settings",
            "focus is not back on the menu's button: {m}"
        );
        d.call(
            "island.wait_for",
            json!({"selector": "button[data-act=\"settings\"]", "text": next, "timeout_ms": WAIT_MS}),
        )?;

        // The work mode, closed with Escape: focus is on its button.
        d.chat(&open("mode"))?;
        assert_eq!(d.chat(MENU_JS)?["open"], true);
        assert_eq!(d.chat(&press("Escape", "Escape", ""))?, true);
        let m = d.chat(MENU_JS)?;
        assert!(m["open"] == false && m["act"] == "mode", "{m}");

        // A web link in a message asks where it opens, in the same menu (a click is the
        // browser's Enter on a focused link): the menu takes focus, and Escape gives it back to
        // the link, not to the button that opened the menu before.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "bak [site](https://example.com/sayfa)"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "#log .md a[href=\"https://example.com/sayfa\"]")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        d.chat(
            "const a = document.querySelector('#log .md a[href=\"https://example.com/sayfa\"]'); \
             a.focus(); a.click(); return true;",
        )?;
        let m = d.chat(MENU_JS)?;
        assert!(
            m["open"] == true && m["at"] == 0 && m["role"] == "menuitem",
            "the link's menu did not take focus: {m}"
        );
        assert_eq!(
            d.chat("return document.getElementById('menu').getAttribute('aria-label');")?,
            "site"
        );
        assert_eq!(d.chat(&press("Escape", "Escape", ""))?, true);
        let back = d.chat(
            "const a = document.activeElement; \
             return [document.getElementById('menu').hidden, a.tagName, a.getAttribute('href')];",
        )?;
        assert_eq!(
            back,
            json!([true, "A", "https://example.com/sayfa"]),
            "{back}"
        );

        // A sub-agent's box: Enter on its head line opens it; v2 draws the item anew and focus
        // is still on the head, which says the box is open.
        d.chat("document.querySelector('#log > .step > .sub-head').focus(); return true;")?;
        assert_eq!(d.chat(&press("Enter", "Enter", ""))?, true);
        d.there("chat", "#log > .step.shown > .sub")?;
        let sub = d.chat(
            "const a = document.activeElement; \
             const body = document.querySelector('#log > .step.shown > .sub'); \
             return [a.matches('#log > .step.shown > .sub-head'), a.getAttribute('role'), \
               a.getAttribute('aria-expanded'), getComputedStyle(body).display !== 'none'];",
        )?;
        assert_eq!(sub, json!([true, "button", "true", true]), "{sub}");
        Ok(())
    });
}

/// The ring on a stop of the top bar is drawn once the keyboard moved focus (Tab from the
/// title to the gear, on into the shell page and Shift+Tab back to the gear), and not after a
/// click, as a page's `:focus-visible`: the window starts on the title, and a ring there before
/// any key was pressed was only noise.
#[test]
fn the_focus_ring_is_drawn_once_the_keyboard_moves_focus() {
    /// The ring's yellow (window.rs's `FOCUS_RING`, #ffd60a) in the window's own frame.
    fn ring_pixels(d: &Driven, name: &str) -> Result<usize, String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let path = dir.path().join(format!("{name}.png"));
        d.call("window.render", json!({"path": path}))?;
        let img = image::open(&path).map_err(|e| e.to_string())?.to_rgba8();
        Ok(img
            .pixels()
            .filter(|p| p[0] > 0xf0 && (0xc8..0xe4).contains(&p[1]) && p[2] < 0x30)
            .count())
    }
    driven(|d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        assert_eq!(ring_pixels(d, "start")?, 0, "a ring before any key");
        let t = d.last_seq()?;
        d.key("tab")?;
        let t = d.owner(t, "settings")?;
        assert!(ring_pixels(d, "tab")? > 0, "no ring after Tab");
        d.key("tab")?;
        let t = d.owner(t, "shell:inbox")?;
        // (Pressed in the page, which has the keyboard: its first stop's Shift+Tab leaves it.)
        assert_eq!(d.shell(&press("Tab", "Tab", "shiftKey: true,"))?, true);
        let t = d.owner(t, "settings")?;
        assert!(ring_pixels(d, "shift-tab")? > 0, "no ring after Shift+Tab");
        d.call("click", json!({"test_id": "app.label.title"}))?;
        d.owner(t, "title")?;
        assert_eq!(ring_pixels(d, "click")?, 0, "a ring after a click");
        Ok(())
    });
}

/// Tab from the window's own stops into a page and back out, both ways and round the ring's
/// end (UI-S1.7 in the app: [`driven::tab_round`]).
#[test]
fn tab_goes_from_the_top_bar_into_a_page_and_back_out_both_ways() {
    driven(driven::tab_round);
}

/// ⌘⇧P (Ctrl+Shift+P on Windows and Linux) reaches the app as the key table's `palette.open`
/// with the prefix ">" from every place the keyboard can be: the chat page, the top bar's title
/// and the shell page. Each time both as GPUI dispatches a typed key (the driver's `key`) and
/// as the page's own keydown, so no key of the system and no mouse. The shell page's v2 command
/// bar (`FaustianShell.commandBar`: its ⌘⇧P/F1 "commands", its ⌘K plain) asks the same action,
/// not another way (source "shell"). One press is one action: each step's next `action` line is
/// its own. That the palette opens is gymy0f's, with the palette.
#[test]
fn cmd_shift_p_reaches_the_app_as_palette_open_from_every_focus_place() {
    driven(|d| {
        let (chord, in_page) = if cfg!(target_os = "macos") {
            ("cmd-shift-p", "metaKey: true, shiftKey: true,")
        } else {
            ("ctrl-shift-p", "ctrlKey: true, shiftKey: true,")
        };
        let commands = json!({"prefix": ">"});
        // The next `action` line after `after`: it is `palette.open` with `args`, from a key
        // (a chord) or not (`source`); its seq.
        let palette = |after: u64, how: &str, args: &Value, key: bool| -> Result<u64, String> {
            let e = d.call(
                "wait_for",
                json!({"cond": {"event": "action", "after": after}, "timeout_ms": WAIT_MS}),
            )?;
            let data = &e["event"]["data"];
            assert_eq!(data["id"], "palette.open", "{how}: {e}");
            assert_eq!(&data["args"], args, "{how}: {e}");
            if key {
                assert!(data["chord"].is_string(), "{how}: from the key: {e}");
            } else {
                assert_eq!(data["source"], "shell", "{how}: {e}");
                assert_eq!(data["chord"], Value::Null, "{how}: {e}");
            }
            e["event"]["seq"]
                .as_u64()
                .ok_or(format!("{how}: an action with no seq"))
        };
        let key = |t: u64, at: &str| -> Result<u64, String> {
            d.key(chord)?;
            palette(t, &format!("{chord} typed at {at}"), &commands, true)
        };

        d.start_chat()?;
        let t = d.last_seq()?;
        assert_eq!(
            d.chat(&press("P", "KeyP", in_page))?,
            true,
            "the chat page gives {chord} to the app"
        );
        let t = palette(t, "in the chat page", &commands, true)?;
        let t = key(t, "the chat")?;

        d.call("click", json!({"test_id": "app.label.title"}))?;
        let t = d.owner(t, "title")?;
        let mut t = key(t, "the title")?;

        // Tab along the top bar into the shell page.
        let mut bar = Vec::new();
        loop {
            if bar.len() > 8 {
                return Err(format!("Tab did not reach the shell page: {bar:?}"));
            }
            d.key("tab")?;
            let (owner, seq) = driven::next_owner(d, t)?;
            t = seq;
            if owner.starts_with("shell") {
                break;
            }
            bar.push(owner);
        }
        assert_eq!(
            d.shell(&press("P", "KeyP", in_page))?,
            true,
            "the shell page gives {chord} to the app"
        );
        let t = palette(t, "in the shell page", &commands, true)?;
        let t = key(t, "the shell page")?;

        d.shell("window.FaustianShell.commandBar('commands'); return true;")?;
        let t = palette(t, "the shell's command bar, commands", &commands, false)?;
        d.shell("window.FaustianShell.commandBar(); return true;")?;
        palette(t, "the shell's command bar", &Value::Null, false)?;
        Ok(())
    });
}

/// F6 and ⇧F6 with the window split: each pane in the layout's order
/// ([`driven::f6_through_panes`]).
#[test]
fn f6_goes_to_each_pane_left_to_right_and_back() {
    driven(driven::f6_through_panes);
}

/// Hint mode, timed by the app ([`driven::hint_mode`]).
#[test]
fn holding_the_command_key_alone_shows_each_targets_key() {
    driven(driven::hint_mode);
}

/// v2's keys, from the key table's layers ([`driven::v2_keys`]).
#[test]
fn v2_keys_reach_the_app_as_the_key_tables_actions() {
    driven(driven::v2_keys);
}

/// The data root's keymap.json, read and read again ([`driven::keymap_json_is_read_and_read_again`]).
#[test]
fn keymap_json_is_read_when_the_window_opens_and_again_when_it_changes() {
    driven::keymap_json_is_read_and_read_again();
}
