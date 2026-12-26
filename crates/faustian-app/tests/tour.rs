//! One long way through the app as its user goes it (h5mf9j), with the test driver in the
//! hidden window, against the real hub and faustiand's stand-in agent: the first start with no
//! account signed in, signing in, the new agent dialog (a folder, then a model), two chats, a
//! permission, a stop, closing a chat and opening it again from the history, renaming,
//! deleting, closing the window, and the next start, which brings the window's size and the
//! last chat back.
//!
//! Each step has a test of its own elsewhere (`tests/drive.rs`, `tests/list.rs`, `tests/
//! focus.rs`); this one is for what only shows when they follow one another on one home.

#![cfg(all(target_os = "macos", feature = "automation", feature = "test-acp-stub"))]

mod common;
#[allow(dead_code)]
#[path = "keys/driven.rs"]
mod driven;

use std::cell::RefCell;

use common::Scratch;
use driven::{Driven, WAIT_MS, driven_on, press};
use serde_json::{Value, json};
use t01_driver::client;

/// The data of the first `name` event after `after`.
fn event(d: &Driven, name: &str, after: u64) -> Result<Value, String> {
    let e = d
        .call(
            "wait_for",
            json!({"cond": {"event": name, "after": after}, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for the event {name}: {e}"))?;
    Ok(e["event"]["data"].clone())
}

/// Waits for `text` in the element `selector` of a page.
fn text_in(d: &Driven, island: &str, selector: &str, text: &str) -> Result<String, String> {
    let got = d
        .call(
            "island.wait_for",
            json!({"island": island, "selector": selector, "text": text, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for {text:?} in {selector} of the {island} page: {e}"))?;
    Ok(got["text"].as_str().unwrap_or_default().to_string())
}

/// A message typed into the composer and sent; waits for `answer` on the page and the turn's
/// end.
fn say(d: &Driven, text: &str, answer: &str) -> Result<(), String> {
    d.call("island.type", json!({"selector": "#input", "text": text}))?;
    d.call("island.click", json!({"selector": "#go"}))?;
    text_in(d, "chat", "#log", answer)?;
    d.there("chat", "#go[data-act=\"send\"]")?;
    Ok(())
}

/// The names of the list's rows, and the shown one's.
fn rows(d: &Driven) -> Result<(Vec<String>, Option<String>), String> {
    let v = d.shell(
        "const rows = [...document.querySelectorAll('#root .inbox .list > .it')]; \
         const name = (r) => r.querySelector('.nm').textContent; \
         const on = rows.find((r) => r.classList.contains('on')); \
         return [rows.map(name), on ? name(on) : null];",
    )?;
    let names = v[0]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| n.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Ok((names, v[1].as_str().map(str::to_string)))
}

/// The script that finds the list's row named `name` as `row`.
fn row(name: &str) -> String {
    format!(
        "const row = [...document.querySelectorAll('#root .inbox .list > .it')]\
         .find((r) => r.querySelector('.nm').textContent === {}); \
         if (!row) throw new Error('no row ' + {});",
        json!(name),
        json!(name)
    )
}

/// Opens the new agent dialog from the list's "+ Yeni ajan" (a click is the browser's Enter on
/// a focused button).
fn open_dialog(d: &Driven) -> Result<(), String> {
    let t = d.last_seq()?;
    d.shell(
        "const b = [...document.querySelectorAll('#root button')]\
         .find((x) => x.textContent.includes('Yeni ajan')); b.focus(); b.click(); return true;",
    )?;
    event(d, "new_agent_dialog", t)?;
    d.there("shell", ".na-modal textarea.txt")?;
    Ok(())
}

/// Writes the task and presses "Başlat"; the new chat's key, once its page is ready.
fn start(d: &Driven, task: &str) -> Result<Value, String> {
    let t = d.last_seq()?;
    let started = d.shell(&format!(
        "const ta = document.querySelector('.na-modal textarea.txt'); \
         const go = [...document.querySelectorAll('.na-modal .foot button')]\
           .find((b) => b.textContent.trim().startsWith('Başlat')); \
         if (!ta || !go || go.disabled) return 'none'; ta.value = {}; \
         ta.dispatchEvent(new Event('input', {{ bubbles: true }})); go.click(); return 'started';",
        json!(task)
    ))?;
    if started != "started" {
        return Err(format!("the dialog has no \"Başlat\" to press: {started}"));
    }
    let chat = event(d, "chat_started", t)?;
    event(d, "chat_ready", t)?;
    Ok(chat)
}

#[test]
fn a_user_goes_from_the_first_start_to_the_next_one() {
    let s = Scratch::new();
    // An account the hub lists, not signed in yet (its folder made, no sign-in in it).
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    // The stand-in offers a reasoning level only in a folder named so.
    let project = s.work().join("with-effort");
    std::fs::create_dir_all(&project).unwrap();
    let project = project.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let second: RefCell<String> = RefCell::new(String::new());
    let turkish = Some("tr_TR.UTF-8");

    driven_on(&s, &drv, turkish, "close", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;

        // 1. The first screen: nobody is signed in, so it says how to sign in.
        d.there(
            "shell",
            "#root section.panel.chat > .none.fa-signin .fa-cmd",
        )?;
        let first = d.shell(
            "const n = document.querySelector('#root section.panel.chat > .none'); \
             return [n.textContent, n.querySelectorAll('button').length];",
        )?;
        assert!(
            first[0]
                .as_str()
                .is_some_and(|t| t.contains("Önce giriş yap"))
                && first[1] == 0,
            "the first screen: {first}"
        );

        // 2. The owner signs in in a terminal and comes back to the window.
        s.sign_in("claude");
        let t = d.last_seq()?;
        d.call("window.activated", json!({}))?;
        event(d, "accounts_read", t)?;
        text_in(
            d,
            "shell",
            "#root section.panel.chat > .none button",
            "Yeni ajan",
        )?;

        // 3. The new agent dialog: a folder is picked, the task written, "Başlat".
        open_dialog(d)?;
        let t = d.last_seq()?;
        d.shell(
            "const b = [...document.querySelectorAll('.na-modal button')]\
             .find((x) => x.textContent.includes('Klasör seç')); b.focus(); b.click(); return true;",
        )?;
        event(d, "pick_folder", t)?;
        d.call("folder.pick", json!({"path": project}))?;
        event(d, "folder_picked", t)?;
        text_in(d, "shell", ".na-modal .where .proj.on .nm", "with-effort")?;
        let chat = start(d, "merhaba")?;
        assert_eq!(chat["folder"], project.as_str(), "{chat}");
        let first_key = chat["chat"].as_str().unwrap_or_default().to_string();
        text_in(d, "chat", "#log", "echo: merhaba")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        assert_eq!(
            rows(d)?,
            (vec!["Chat 1".to_string()], Some("Chat 1".into()))
        );

        // 4. A second agent, on another model: the dialog offers what the first one had.
        text_in(d, "chat", "#bar [data-act=\"settings\"]", "Medium")?;
        open_dialog(d)?;
        d.there(
            "shell",
            ".na-modal :not(.att) > .menuwrap > button.chip:not(.still)",
        )?;
        let picked = d.shell(
            "const chip = [...document.querySelectorAll('.na-modal .menuwrap > button.chip')]\
               .find((b) => !b.closest('.att')); chip.focus(); chip.click(); \
             const o = [...document.querySelectorAll('.na-modal .menu .o')]\
               .find((x) => x.querySelector('.grow').textContent === 'Opus'); \
             if (!o) return 'no Opus'; o.click(); return 'picked';",
        )?;
        assert_eq!(picked, "picked");
        text_in(
            d,
            "shell",
            ".na-modal :not(.att) > .menuwrap > button.chip",
            "Opus",
        )?;
        let chat = start(d, "ikinci")?;
        *second.borrow_mut() = chat["chat"].as_str().unwrap_or_default().to_string();
        assert_ne!(
            *second.borrow(),
            first_key,
            "the dialog started no other chat"
        );
        text_in(d, "chat", "#log", "echo: ikinci")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        let (names, shown) = rows(d)?;
        assert_eq!(names.len(), 2, "{names:?}");
        assert_eq!(shown.as_deref(), Some("Chat 2"));

        // 5. Back in the first chat, the agent asks for a permission and gets it.
        let t = d.last_seq()?;
        d.shell(&format!(
            "{} row.focus(); row.click(); return true;",
            row("Chat 1")
        ))?;
        let back = event(d, "chat_ready", t)?;
        assert_eq!(back["chat"], first_key.as_str(), "{back}");
        text_in(d, "chat", "#log", "echo: merhaba")?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "permission please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "button[data-act=\"decide\"][data-option=\"allow\"]")?;
        d.chat(
            "const b = document.querySelector('button[data-act=\"decide\"][data-option=\"allow\"]'); \
             b.focus(); b.click(); return true;",
        )?;
        text_in(d, "chat", "#log", "echo: permission please (allowed)")?;
        d.there("chat", "#go[data-act=\"send\"]")?;

        // 6. A long answer is stopped.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "slow please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        text_in(d, "chat", "#log", "slow line 3")?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        d.there("chat", "#log > .tail.outcome.interrupted")?;

        // 7. The first chat, the one shown, is closed with its row's button.
        let t = d.last_seq()?;
        d.shell(&format!(
            "{} const x = row.querySelector('button.x'); x.focus(); x.click(); return true;",
            row("Chat 1")
        ))?;
        d.there(
            "shell",
            ".st-dialog, #root .inbox .list:has(.it):not(:has(.it ~ .it))",
        )?;
        d.shell("const b = document.querySelector('.st-dialog .btn.danger'); if (b) b.click(); return !!b;")?;
        d.there("shell", "#root .inbox .list:has(.it):not(:has(.it ~ .it))")?;
        assert_eq!(rows(d)?.0, ["Chat 2"]);
        // As in v2, the open chat left is shown in its place, not an empty middle column.
        let next = event(d, "chat_ready", t)?;
        assert_eq!(next["chat"], second.borrow().as_str(), "{next}");
        d.there("shell", "#root .inbox .list > .it.on")?;
        assert_eq!(rows(d)?.1.as_deref(), Some("Chat 2"));
        text_in(d, "chat", "#log", "echo: ikinci")?;

        // 8. The history has it; "Kaldığı yerden devam et" opens it again, with what was said.
        d.shell(
            "const b = document.querySelector('#root .inbox .searchrow .iconbtn'); \
             b.focus(); b.click(); return true;",
        )?;
        text_in(d, "shell", "#root .hs .hs-list .items > .hc", "merhaba")?;
        d.shell("document.querySelector('#root .hs-list .items > .hc').click(); return true;")?;
        text_in(
            d,
            "shell",
            "#root .hs-rp .acts button.primary",
            "Kaldığı yerden devam et",
        )?;
        let t = d.last_seq()?;
        d.shell(
            "const b = document.querySelector('#root .hs-rp .acts button.primary'); \
             b.focus(); b.click(); return true;",
        )?;
        let back = event(d, "chat_ready", t)?;
        assert_eq!(back["chat"], first_key.as_str(), "{back}");
        d.there("shell", "#root > .ajan")?;
        text_in(d, "chat", "#log", "echo: permission please (allowed)")?;
        let (names, shown) = rows(d)?;
        assert_eq!(names.len(), 2, "{names:?}");
        assert_eq!(shown.as_deref(), Some("Chat 1"));

        // 9. It is renamed from its row's menu, opened with the keyboard.
        d.shell(&format!("{} row.focus(); return true;", row("Chat 1")))?;
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        d.there("shell", "#root .rowmenu .o.fa-o")?;
        d.shell(
            "[...document.querySelectorAll('#root .rowmenu .o')]\
             .find((o) => o.textContent.trim() === 'Yeniden adlandır').click(); return true;",
        )?;
        d.there("shell", ".fa-rename input")?;
        d.shell(
            "const i = document.querySelector('.fa-rename input'); i.value = 'Ödeme akışı'; \
             i.dispatchEvent(new Event('input', { bubbles: true })); \
             [...document.querySelectorAll('.fa-rename button')]\
               .find((b) => b.textContent.trim() === 'Kaydet').click(); return true;",
        )?;
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", "Ödeme akışı")?;

        // 10. And deleted, after v2's question: the other chat is what is left.
        d.shell(&format!("{} row.focus(); return true;", row("Ödeme akışı")))?;
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        d.there("shell", "#root .rowmenu .o.fa-o")?;
        d.shell(
            "[...document.querySelectorAll('#root .rowmenu .o')]\
             .find((o) => o.textContent.trim() === 'Sil').click(); return true;",
        )?;
        d.there("shell", ".st-dialog .btn.danger")?;
        let t = d.last_seq()?;
        d.shell("document.querySelector('.st-dialog .btn.danger').click(); return true;")?;
        d.there("shell", "#root .inbox .list:has(.it):not(:has(.it ~ .it))")?;
        assert_eq!(rows(d)?.0, ["Chat 2"]);
        // The chat that is left is shown by itself (as at 7), to be the one the next start
        // brings back.
        let next = event(d, "chat_ready", t)?;
        assert_eq!(next["chat"], second.borrow().as_str(), "{next}");
        d.there("shell", "#root .inbox .list > .it.on")?;
        assert_eq!(rows(d)?.1.as_deref(), Some("Chat 2"));
        text_in(d, "chat", "#log", "echo: ikinci")?;

        // 11. The window is made smaller, then closed with its close button.
        d.call("window.resize", json!({"w": 1000.0, "h": 700.0}))?;
        let mut at = Value::Null;
        for _ in 0..500 {
            at = d.call("window.place", json!({}))?;
            if at["w"].as_f64() == Some(1000.0) {
                break;
            }
        }
        assert_eq!(
            (at["w"].as_f64(), at["h"].as_f64()),
            (Some(1000.0), Some(700.0)),
            "{at}"
        );
        Ok(())
    });

    // 12. The next start: the window is as large as it was, and the last chat is back with
    // what was said in it; the deleted chat is nowhere, in the list or in the history.
    driven_on(&s, &drv, turkish, "quit", |d| {
        let started = event(d, "chat_started", 0)?;
        assert_eq!(
            started["chat"],
            second.borrow().as_str(),
            "another chat came back"
        );
        event(d, "chat_ready", 0)?;
        text_in(d, "chat", "#log", "echo: ikinci")?;
        let at = d.call("window.place", json!({}))?;
        assert_eq!(
            (at["w"].as_f64(), at["h"].as_f64()),
            (Some(1000.0), Some(700.0)),
            "{at}"
        );
        d.there("shell", "#root .inbox .list > .it.on")?;
        assert_eq!(
            rows(d)?,
            (vec!["Chat 2".to_string()], Some("Chat 2".into()))
        );
        d.shell(
            "const b = document.querySelector('#root .inbox .searchrow .iconbtn'); \
             b.focus(); b.click(); return true;",
        )?;
        d.there("shell", "#root .hs .hs-list .items")?;
        let old = d.shell(
            "return [...document.querySelectorAll('#root .hs-list .items > .hc')].map((c) => c.textContent);",
        )?;
        assert!(
            !old.to_string().contains("merhaba"),
            "the deleted chat is still in the history: {old}"
        );
        // The empty history put focus on its "back" button (not in its search box, where
        // Escape would not leave the view); Escape goes back to the chats.
        let at = d.shell("const a = document.activeElement; return [a.tagName, a.title];")?;
        assert_eq!(
            at,
            json!(["BUTTON", "Sohbetlere dön"]),
            "focus in the empty history"
        );
        d.shell(&press("Escape", "Escape", ""))?;
        d.there("shell", "#root > .ajan")?;
        say(d, "yine", "echo: yine")?;
        Ok(())
    });
}
