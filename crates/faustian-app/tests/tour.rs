//! One long way through the app as its user goes it (h5mf9j), with the test driver in the
//! hidden window, against the real hub and faustiand's stand-in agent: the first start with no
//! account signed in, signing in, the new agent dialog (a folder, then a model), two chats, a
//! permission, a stop, closing a chat and opening it again from the history, renaming,
//! deleting, closing the window, and the next start, which brings the window's size and the
//! last chat back.
//!
//! A second way goes through what goes wrong on it (a folder that is gone, an agent that dies,
//! a limit, a refused turn, a queued message taken back, the hub dying), and a third starts a
//! chat on an account that is not signed in: at each, what the window says to do.
//!
//! Each step has a test of its own elsewhere (`tests/drive.rs`, `tests/list.rs`, `tests/
//! focus.rs`); this one is for what only shows when they follow one another on one home.

#![cfg(all(feature = "automation", feature = "test-acp-stub"))]

mod common;
#[allow(dead_code)]
#[path = "keys/driven.rs"]
mod driven;

use std::cell::RefCell;

use common::Scratch;
use driven::{Driven, WAIT_MS, driven_on, driven_on_machine, driven_with, press};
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
/// end. (Once the composer is in view: a chat shown again after another view may be laid out
/// a moment later, on Linux.)
fn say(d: &Driven, text: &str, answer: &str) -> Result<(), String> {
    until_in(
        d,
        "chat",
        "(() => { const i = document.getElementById('input'); if (!i) return false; \
           const r = i.getBoundingClientRect(); \
           return r.height > 0 && r.top >= 0 && r.bottom <= innerHeight; })()",
    )?;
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

/// Chat `n`'s name as the hub gives it in the user's language: "Sohbet 1", "Chat 1".
fn chat(w: &Words, n: u32) -> String {
    format!("{} {n}", w.chat)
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
    d.new_agent()?;
    d.there("shell", ".na-modal textarea.txt")?;
    Ok(())
}

/// Writes the task and presses "Başlat"; the new chat's key, once its page is ready.
fn start(d: &Driven, task: &str) -> Result<Value, String> {
    let t = d.last_seq()?;
    let started = d.shell(&format!(
        "const ta = document.querySelector('.na-modal textarea.txt'); \
         const go = [...document.querySelectorAll('.na-modal .foot button')]\
           .find((b) => /^(Başlat|Start)/.test(b.textContent.trim())); \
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
    from_the_first_start_to_the_next_one(&TR);
}

/// The same ways for a user whose language is English: the chat page, the top bar and the
/// hub's notices speak English; v2's shell page has only Turkish.
#[test]
fn an_english_user_goes_from_the_first_start_to_the_next_one() {
    from_the_first_start_to_the_next_one(&EN);
}

fn from_the_first_start_to_the_next_one(w: &Words) {
    // The chats' names, as the hub names them in the user's language.
    let (c1, c2) = (chat(w, 1), chat(w, 2));
    let s = Scratch::new();
    // An account the hub lists, not signed in yet (its folder made, no sign-in in it).
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    // The stand-in offers a reasoning level only in a folder named so.
    let project = s.work().join("with-effort");
    std::fs::create_dir_all(&project).unwrap();
    let project = project.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let second: RefCell<String> = RefCell::new(String::new());
    let language = Some(w.locale);

    driven_on(&s, &drv, language, "close", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;

        // 1. The first screen: nobody is signed in, so it says how to sign in.
        d.there(
            "shell",
            "#root section.panel.chat > .none.fa-signin .fa-cmd",
        )?;
        let first = d.shell(
            "const n = document.querySelector('#root section.panel.chat > .none'); \
             return [n.textContent, n.querySelectorAll('button').length, \
               n.querySelector('button.fa-signin-go').textContent];",
        )?;
        assert!(
            first[0]
                .as_str()
                .is_some_and(|t| t.contains(sh(w.lang, "Önce giriş yap")))
                && first[1] == 1
                && first[2] == sh(w.lang, "Claude ile giriş yap"),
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
            sh(w.lang, "Ajana iş ver"),
        )?;

        // 3. The new agent dialog: a folder is picked, the task written, "Başlat".
        open_dialog(d)?;
        let t = d.last_seq()?;
        d.shell(
            "const p = document.querySelector('.na-modal .na-proj > button'); p.focus(); p.click(); \
         const b = [...document.querySelectorAll('.na-modal button')]\
             .find((x) => /Klasör seç|Choose a folder/.test(x.textContent)); b.focus(); b.click(); return true;",
        )?;
        event(d, "pick_folder", t)?;
        d.call("folder.pick", json!({"path": project}))?;
        event(d, "folder_picked", t)?;
        text_in(d, "shell", ".na-modal .na-proj > button .nm", "with-effort")?;
        let chat = start(d, "merhaba")?;
        assert_eq!(chat["folder"], project.as_str(), "{chat}");
        let first_key = chat["chat"].as_str().unwrap_or_default().to_string();
        text_in(d, "chat", "#log", "echo: merhaba")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        // (The list is another page: its row comes when the hub's list does.)
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", &c1)?;
        assert_eq!(rows(d)?, (vec![c1.clone()], Some(c1.clone())));

        // 4. A second agent, on another model: the dialog offers what the first one had.
        // (The agent's "Medium" is a level, "orta", in Turkish.)
        text_in(
            d,
            "chat",
            "#bar [data-act=\"settings\"]",
            sh(w.lang, "orta"),
        )?;
        open_dialog(d)?;
        d.there("shell", ".na-modal .fld-model button.sel:not(.still)")?;
        // A field's list: its button opens it, a choice in it is picked. (Just drawn, its words
        // may be the Turkish ones still: the English is put in a moment later.)
        let pick = |field: &str, tr: &str, name: &str| {
            d.shell(&format!(
                "const b = document.querySelector('.na-modal .fld-{field} button.sel'); b.focus(); b.click(); \
                 const o = [...document.querySelectorAll('.na-modal .fld-{field} .menu .o')]\
                   .find((x) => ['{tr}', '{name}'].includes(x.querySelector('.grow').textContent)); \
                 if (!o) return 'no {name}'; o.click(); return 'picked';"
            ))
        };
        assert_eq!(pick("model", "Opus", "Opus")?, "picked");
        text_in(d, "shell", ".na-modal .fld-model button.sel", "Opus")?;
        // And another mode ("Kip"): plan first.
        assert_eq!(
            pick("mode", "Önce plan", sh(w.lang, "Önce plan"))?,
            "picked"
        );
        text_in(
            d,
            "shell",
            ".na-modal .fld-mode .v",
            sh(w.lang, "Önce plan"),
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
        // It runs on the model picked in the dialog, in the way of working picked there.
        text_in(d, "chat", "#bar [data-act=\"settings\"]", "Opus")?;
        text_in(d, "chat", "#bar button.mode", w.plan_mode)?;
        d.there("shell", "#root .inbox .list > .it ~ .it")?;
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", &c2)?;
        let (names, shown) = rows(d)?;
        assert_eq!(names.len(), 2, "{names:?}");
        assert_eq!(shown.as_deref(), Some(c2.as_str()));

        // 5. Back in the first chat, the agent asks for a permission and gets it.
        let t = d.last_seq()?;
        d.shell(&format!(
            "{} row.focus(); row.click(); return true;",
            row(&c1)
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
            row(&c1)
        ))?;
        d.there(
            "shell",
            ".st-dialog, #root .inbox .list:has(.it):not(:has(.it ~ .it))",
        )?;
        d.shell("const b = document.querySelector('.st-dialog .btn.danger'); if (b) b.click(); return !!b;")?;
        d.there("shell", "#root .inbox .list:has(.it):not(:has(.it ~ .it))")?;
        assert_eq!(rows(d)?.0, [c2.as_str()]);
        // As in v2, the open chat left is shown in its place, not an empty middle column.
        let next = event(d, "chat_ready", t)?;
        assert_eq!(next["chat"], second.borrow().as_str(), "{next}");
        d.there("shell", "#root .inbox .list > .it.on")?;
        assert_eq!(rows(d)?.1.as_deref(), Some(c2.as_str()));
        text_in(d, "chat", "#log", "echo: ikinci")?;

        // 8. The rail's places are in the user's language.
        let places = d.shell(
            "return [...document.querySelectorAll('#root .inbox .fa-place > span')].map((s) => s.textContent.trim());",
        )?;
        let want: Vec<&str> = ["Bekleyenler", "Ajanlar", "İnceleme", "Projeler", "Geçmiş"]
            .iter()
            .map(|p| sh(w.lang, p))
            .collect();
        assert_eq!(places, json!(want), "the rail's places");
        // The history has it; "Kaldığı yerden devam et" opens it again, with what was said.
        d.shell(
            "const b = document.querySelector('#root .inbox .fa-place[data-route=\"history\"]'); \
             b.focus(); b.click(); return true;",
        )?;
        text_in(d, "shell", "#root .hs .hs-list .items > .hc", "merhaba")?;
        d.shell("document.querySelector('#root .hs-list .items > .hc').click(); return true;")?;
        text_in(
            d,
            "shell",
            "#root .hs-rp .acts button.primary",
            sh(w.lang, "Kaldığı yerden devam et"),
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
        d.there("shell", "#root .inbox .list > .it ~ .it")?;
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", &c1)?;
        let (names, shown) = rows(d)?;
        assert_eq!(names.len(), 2, "{names:?}");
        assert_eq!(shown.as_deref(), Some(c1.as_str()));

        // 9. It is renamed from its row's menu, opened with the keyboard.
        d.shell(&format!("{} row.focus(); return true;", row(&c1)))?;
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        d.there("shell", "#root .rowmenu .o.fa-o")?;
        d.shell(&format!(
            "[...document.querySelectorAll('#root .rowmenu .o')]\
             .find((o) => o.textContent.trim() === '{}').click(); return true;",
            sh(w.lang, "Yeniden adlandır")
        ))?;
        d.there("shell", ".fa-rename input")?;
        // The other chat's name first: the hub refuses it. The box stays open and says why
        // as an alert, in the page's language and without the hub call's name; the name can
        // be written again.
        d.shell(&format!(
            "const i = document.querySelector('.fa-rename input'); i.value = '{c2}'; \
             i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
             [...document.querySelectorAll('.fa-rename button')]\
               .find((b) => b.textContent.trim() === '{}').click(); return true;",
            sh(w.lang, "Kaydet")
        ))?;
        let refused = text_in(d, "shell", ".fa-rename [role=\"alert\"]", &c2)?;
        assert_eq!(
            refused,
            sh(
                w.lang,
                "\"Sohbet 2\" başka bir sohbetin adı. Başka bir ad seç."
            ),
            "the rename box says why"
        );
        let seen = d.call("tree", json!({}))?.to_string();
        assert!(
            !seen.contains("chat.rename"),
            "the top bar shows the hub call's name: {seen}"
        );
        assert_eq!(
            d.shell(
                "const a = document.activeElement; \
                 return [a.tagName, !!a.closest('.fa-rename'), \
                   [...document.querySelectorAll('#root .inbox .list > .it .nm')]\
                     .map((n) => n.textContent).sort()];"
            )?,
            json!(["INPUT", true, [c1, c2]]),
            "focus is in the box again and no name changed"
        );
        d.shell(&format!(
            "const i = document.querySelector('.fa-rename input'); i.value = 'Ödeme akışı'; \
             i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
             [...document.querySelectorAll('.fa-rename button')]\
               .find((b) => b.textContent.trim() === '{}').click(); return true;",
            sh(w.lang, "Kaydet")
        ))?;
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", "Ödeme akışı")?;

        // 10. And deleted, after v2's question: the other chat is what is left.
        d.shell(&format!("{} row.focus(); return true;", row("Ödeme akışı")))?;
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        d.there("shell", "#root .rowmenu .o.fa-o")?;
        d.shell(&format!(
            "[...document.querySelectorAll('#root .rowmenu .o')]\
             .find((o) => o.textContent.trim() === '{}').click(); return true;",
            sh(w.lang, "Sil")
        ))?;
        d.there("shell", ".st-dialog .btn.danger")?;
        let t = d.last_seq()?;
        d.shell("document.querySelector('.st-dialog .btn.danger').click(); return true;")?;
        d.there("shell", "#root .inbox .list:has(.it):not(:has(.it ~ .it))")?;
        assert_eq!(rows(d)?.0, [c2.as_str()]);
        // The chat that is left is shown by itself (as at 7), to be the one the next start
        // brings back.
        let next = event(d, "chat_ready", t)?;
        assert_eq!(next["chat"], second.borrow().as_str(), "{next}");
        d.there("shell", "#root .inbox .list > .it.on")?;
        assert_eq!(rows(d)?.1.as_deref(), Some(c2.as_str()));
        text_in(d, "chat", "#log", "echo: ikinci")?;

        // 11. The window is made smaller, then closed with its close button. (900 × 600 fits
        // the smallest screen a test runs on, CI's 1024 × 681 under the menu bar, with the
        // title bar: a window that does not fit its screen is opened smaller the next time.)
        d.call("window.resize", json!({"w": 900.0, "h": 600.0}))?;
        let mut at = Value::Null;
        for _ in 0..500 {
            at = d.call("window.place", json!({}))?;
            if at["w"].as_f64() == Some(900.0) {
                break;
            }
        }
        assert_eq!(
            (at["w"].as_f64(), at["h"].as_f64()),
            (Some(900.0), Some(600.0)),
            "{at}"
        );
        Ok(())
    });

    // 12. The next start: the window is as large as it was, and the last chat is back with
    // what was said in it; the deleted chat is nowhere, in the list or in the history.
    driven_on(&s, &drv, language, "quit", |d| {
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
            (Some(900.0), Some(600.0)),
            "{at}"
        );
        d.there("shell", "#root .inbox .list > .it.on")?;
        assert_eq!(rows(d)?, (vec![c2.clone()], Some(c2.clone())));
        d.shell(
            "const b = document.querySelector('#root .inbox .fa-place[data-route=\"history\"]'); \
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
            json!(["BUTTON", sh(w.lang, "Sohbetlere dön")]),
            "focus in the empty history"
        );
        d.shell(&press("Escape", "Escape", ""))?;
        d.there("shell", "#root > .ajan")?;
        say(d, "yine", "echo: yine")?;
        Ok(())
    });
}

/// What a page's element says, without line breaks (`null` when it is not there).
fn text_of(d: &Driven, island: &str, selector: &str) -> Result<String, String> {
    let js = format!(
        "const n = document.querySelector({}); \
         return n ? n.textContent.replace(/\\s+/g, ' ').trim() : null;",
        json!(selector)
    );
    let v = if island == "shell" {
        d.shell(&js)?
    } else {
        d.chat(&js)?
    };
    v.as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("the {island} page has no {selector}"))
}

/// The shell page's words the scenarios read, in the user's language: v2's Turkish, made English
/// on an English page by `assets/shell/words.js`, and the app's own scripts' (both languages).
fn sh(lang: &str, tr: &'static str) -> &'static str {
    if lang != "en" {
        return tr;
    }
    match tr {
        "Önce giriş yap" => "Sign in first",
        "Claude ile giriş yap" => "Sign in with Claude",
        "Önce kurulum" => "Install first",
        "Başlamadı" => "Not started",
        "Başlamadı · giriş gerekli" => "Not started · sign-in needed",
        "Başlamadı · kurulum gerekli" => "Not started · setup needed",
        "Düşünüyor" => "Thinking",
        "Yarım kaldı" => "Interrupted",
        "Bitti" => "Done",
        "Ekip" => "Team",
        "Ekip açık" => "Team on",
        "Ekibi durdur" => "Stop the team",
        "Ekip durduruldu: 2 sohbet." => "Team stopped: 2 chats.",
        "Giriş yap" => "Sign in",
        "Dökümle" => "With the transcript",
        "Özetle" => "With a summary",
        "Sohbet kapanmadı: " => "The chat did not close: ",
        "Kaldığı yerden devam et" => "Go on where it left off",
        "Yeniden başlat" => "Start again",
        "Kopyalandı" => "Copied",
        "Sohbet 1 başlattı" => "started by Chat 1",
        "orta" => "Medium",
        "Claude Code kurulmalı" => "Claude Code comes first",
        "klasörü yok" => "does not exist",
        "Başka bir klasör seç" => "Pick another one",
        "Otomatik" => "Automatic",
        "Aynı klasör" => "Same folder",
        "Yeni worktree" => "New worktree",
        "Sohbet çalışırken yazılamaz" => "Not while the chat is at work",
        "Terminal komutu" => "Terminal command",
        "Komutu kopyala" => "Copy the command",
        "Yeni ajan" => "New agent",
        "Ajana iş ver" => "Give an agent a task",
        "1 alt ajan" => "1 subagent",
        "Limit doldu" => "Limit reached",
        "Önce plan" => "Plan first",
        "Yeniden adlandır" => "Rename",
        "Kaydet" => "Save",
        "Sil" => "Delete",
        "\"Sohbet 2\" başka bir sohbetin adı. Başka bir ad seç." => {
            // The hub's own line: the pane says its codes in Turkish only.
            "another chat is named \"Chat 2\""
        }
        "Sohbetlere dön" => "Back to the chats",
        "Bekleyenler" => "Waiting on you",
        "Ajanlar" => "Agents",
        "İnceleme" => "Review",
        "Projeler" => "Projects",
        "Geçmiş" => "History",
        _ => panic!("the tour has no English for the shell's {tr:?}"),
    }
}

/// The words the scenarios read that follow the user's language: the chat page's, the top
/// bar's, the hub's notices (said in Turkish by the chat pane, the hub's own English line
/// otherwise). The shell page's are [`sh`]'s.
struct Words {
    /// `LC_ALL` for the app.
    locale: &'static str,
    /// The chat page's `<html lang>`.
    lang: &'static str,
    /// A new chat's name before its number, as the hub names it in the user's language.
    chat: &'static str,
    /// In the notice of an agent that died.
    died: &'static str,
    interrupted: &'static str,
    restart: &'static str,
    /// The work mode the stand-in agent starts in, and its button's name for a reader.
    mode: &'static str,
    mode_name: &'static str,
    /// The work mode "Önce plan" of the dialog, on the chat page.
    plan_mode: &'static str,
    /// In the limit's line.
    limit: [&'static str; 2],
    /// The notice of a turn the agent refused at the account's limit: how it begins, and how
    /// it ends after the time the limit opens.
    refused: [&'static str; 2],
    queued: &'static str,
    unqueued: &'static str,
    /// Said when a message taken back is in the message box again.
    back: &'static str,
    /// The notices of a chat that took another over: from whom (after the old chat's name, and
    /// ending in its "Sohbeti aç" button, which shows that chat again),
    /// that the old chat's agent wrote the summary, and that it could not (both after the old
    /// chat's name too).
    taken: [&'static str; 2],
    summary: [&'static str; 2],
    no_summary: &'static str,
    /// Attachments on the chat page: the tray's name, an image's ✕, what a reader is told when
    /// one is ready or taken off, and what the ones that went with a message are called.
    tray: &'static str,
    remove: &'static str,
    attached: &'static str,
    detached: &'static str,
    sent: &'static str,
    image: &'static str,
    file: &'static str,
    /// After an image's name, when the hub could not keep it (the system's words follow).
    not_kept: &'static str,
    /// A message that waited when the hub ended: its word, and its ↑'s name.
    held: &'static str,
    send_now: &'static str,
    /// The rail while the hub is gone.
    lost: &'static str,
    /// In the notice of an account that is not signed in.
    signed_out: &'static str,
    /// How the notices of what is still to install begin (the `claude` command, Node.js, the
    /// adapter), and how each ends: send it again when nothing waits; else the message waits
    /// and goes by itself once the install, or the sign-in, is done.
    setup: [&'static str; 3],
    again: &'static str,
    waits_install: &'static str,
    waits_sign_in: &'static str,
    /// How the notice of a chat another agent of the team started begins.
    started: &'static str,
    /// A notice's command's copy button, as a reader hears it, and what it says once it copied.
    copy_command: &'static str,
    copied: &'static str,
    /// The sign-in notice of a fresh account folder: Claude Code opens on its sign-in.
    opens_sign_in: &'static str,
    /// How the notice of an adapter of another version (0.100.0) begins.
    old_adapter: &'static str,
}

const TR: Words = Words {
    locale: "tr_TR.UTF-8",
    lang: "tr",
    chat: "Sohbet",
    died: "Yeniden başlatmak için mesajını yeniden gönder",
    interrupted: "Yarım kaldı",
    restart: "Yeniden başlat",
    mode: "Her şeyi sor",
    mode_name: "Kip: Her şeyi sor",
    plan_mode: "Önce plan",
    limit: ["Limit doldu", "açılır"],
    refused: ["Hesabın kullanım limiti doldu; ", "'de açılır."],
    queued: "Sıraya eklendi",
    unqueued: "Sıradan çıkarıldı",
    back: "Metni yazı kutusunda",
    taken: ["", " (claude) sohbetinden devralındı: merhaba Sohbeti aç"],
    summary: ["Devir, ", " sohbetinin yazdığı özetle yapıldı."],
    no_summary: " özet yazamadı. Dökümü bu sohbet kendisi özetliyor.",
    tray: "Eklenen dosyalar",
    remove: "Kaldır",
    attached: "Eklendi",
    detached: "Kaldırıldı",
    sent: "Eklenen dosyalar",
    image: "Resim",
    file: "Dosya",
    not_kept: " saklanamadı: ",
    held: "Gönderilmedi",
    send_now: "Şimdi gönder",
    lost: "hub bağlantısı koptu, yeniden bağlanıyor…",
    signed_out: "henüz giriş yapmamış",
    setup: [
        "Claude Code (`claude` komutu) kurulu değil; giriş için gerekli.",
        "Node.js (`node`) bulunamadı; Claude Code'un bağdaştırıcısı onunla çalışıyor.",
        "Claude Code'un ACP bağdaştırıcısı kurulu değil.",
    ],
    again: "Sonra mesajını yeniden gönder.",
    waits_install: "Mesajın sırada; kurulum bitince kendiliğinden gönderilecek.",
    waits_sign_in: "Mesajın sırada; giriş bitince kendiliğinden gönderilecek.",
    started: "Bu sohbeti Sohbet 1 başlattı",
    copy_command: "Komutu kopyala",
    copied: "Kopyalandı",
    opens_sign_in: "Claude giriş ekranını açar.",
    old_adapter: "Claude Code'un kurulu ACP bağdaştırıcısı 0.100.0 sürümünde;",
};

const EN: Words = Words {
    locale: "en_US.UTF-8",
    lang: "en",
    chat: "Chat",
    died: "Send your message again to start it anew",
    interrupted: "Interrupted",
    restart: "Start again",
    mode: "Ask every time",
    mode_name: "Mode: Ask every time",
    plan_mode: "Plan first",
    limit: ["Limit reached", "opens"],
    refused: ["The account's usage limit is reached; it opens at ", "."],
    queued: "Queued",
    unqueued: "Taken out of the queue",
    back: "Its text is in the message box",
    taken: ["Taken over from ", " (claude): merhaba Open Chat"],
    summary: ["The handover is a summary ", " wrote."],
    no_summary: " could not write a summary. This chat summarizes the transcript itself.",
    tray: "Attached files",
    remove: "Remove",
    attached: "Attached",
    detached: "Removed",
    sent: "Attached files",
    image: "Image",
    file: "File",
    not_kept: " could not be kept: ",
    held: "Not sent",
    send_now: "Send now",
    lost: "the hub connection dropped, connecting again…",
    signed_out: "is not signed in",
    setup: [
        "Claude Code (the `claude` command) is not installed; signing in needs it.",
        "Node.js (`node`) was not found; Claude Code's adapter runs on it.",
        "Claude Code's ACP adapter is not installed.",
    ],
    again: "Then send your message again.",
    waits_install: "Your message waits and goes by itself once it is installed.",
    waits_sign_in: "Your message waits and goes by itself once you are signed in.",
    started: "Chat 1 started this chat",
    copy_command: "Copy the command",
    copied: "Copied",
    opens_sign_in: "Claude opens on its sign-in.",
    old_adapter: "Claude Code's ACP adapter 0.100.0 is installed;",
};

/// Waits until the hub wrote down that exactly `texts` wait in a chat (`queued` in one of
/// `<root>/chats/<n>.json`). The hub writes a chat a moment after it answered: one killed
/// before that comes back without the messages, so a test that kills it waits for this first.
/// Only a chat's own file counts: the hub writes `<n>.json.<pid>.tmp` first and renames it, and
/// one killed between the two comes back with what `<n>.json` had.
fn waits_on_disk(s: &Scratch, texts: &[&str]) -> Result<(), String> {
    let chats = s.home().join("chats");
    let written = || {
        std::fs::read_dir(&chats)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|x| x == "json"))
            .any(|f| {
                std::fs::read_to_string(f.path())
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .is_some_and(|v| v["queued"] == json!(texts))
            })
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let limit = std::time::Duration::from_millis(WAIT_MS);
    rt.block_on(async {
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(50));
        tokio::time::timeout(limit, async {
            while !written() {
                tick.tick().await;
            }
        })
        .await
        .map_err(|_| format!("the hub did not write that {texts:?} wait"))
    })
}

/// On an English chat page nothing the user sees or a reader is told is left in Turkish: no
/// shown text, name, title or placeholder has a Turkish letter (what the user and the agent
/// wrote is theirs, and is not looked at).
fn no_turkish_left(d: &Driven, w: &Words, at: &str) -> Result<(), String> {
    if w.lang != "en" {
        return Ok(());
    }
    let left = d.chat(
        "const tr = /[çğıöşüÇĞİÖŞÜ]/; const seen = new Set(); \
         const take = (t) => { t = String(t || '').replace(/\\s+/g, ' ').trim(); \
           if (t && tr.test(t)) seen.add(t.slice(0, 120)); }; \
         const theirs = '#said, script, style, #log > .user, #log > .step > .md, #queue .q > span'; \
         const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); let n; \
         while ((n = walk.nextNode())) { const p = n.parentElement; \
           if (p && !p.closest(theirs) && p.getClientRects().length) take(n.nodeValue); } \
         for (const el of document.querySelectorAll('[aria-label], [title], [placeholder]')) { \
           if (!el.getClientRects().length) continue; take(el.getAttribute('aria-label')); \
           take(el.title); take(el.getAttribute('placeholder')); } \
         for (const id of ['fa-live', 'fa-alert']) take(document.getElementById(id).textContent); \
         return [...seen];",
    )?;
    assert_eq!(
        left,
        json!([]),
        "Turkish left on the English chat page {at}"
    );
    Ok(())
}

/// Keeps every line the chat page's polite region says, from now on, in a hidden element of
/// the page: a line can be replaced by the next one before the test looks.
fn hear(d: &Driven) -> Result<(), String> {
    d.chat(
        "if (document.getElementById('said')) return false; \
         const log = document.createElement('div'); log.id = 'said'; log.hidden = true; \
         document.body.appendChild(log); \
         const keep = (text) => { if (!text) return; const line = document.createElement('p'); \
           line.textContent = text; log.appendChild(line); }; \
         const live = document.getElementById('fa-live'); keep(live.textContent); \
         new MutationObserver((records) => { for (const r of records) \
           for (const n of r.addedNodes) keep(n.textContent); }) \
           .observe(live, { childList: true }); return true;",
    )?;
    Ok(())
}

/// Waits until the chat page's polite region said `want` (since [`hear`]).
fn heard(d: &Driven, want: &str) -> Result<(), String> {
    d.call(
        "island.wait_for",
        json!({"island": "chat", "selector": "#said", "text": want, "timeout_ms": WAIT_MS}),
    )
    .map_err(|e| format!("waiting for the chat page to say {want:?}: {e}"))?;
    Ok(())
}

/// The same way's wrong turns, each followed by what the user does next: a folder that is gone,
/// an agent that dies in the middle of a turn, a limit, a turn the agent refuses, a queued
/// message taken back, and the hub dying under the open window. At each one the test reads
/// what the window says to do, where a sighted user reads it and where a screen reader is told.
#[test]
fn a_user_meets_what_goes_wrong_and_goes_on() {
    what_goes_wrong(&TR);
}

#[test]
fn an_english_user_meets_what_goes_wrong_and_goes_on() {
    what_goes_wrong(&EN);
}

fn what_goes_wrong(w: &Words) {
    // The chats' names, as the hub names them in the user's language.
    let c1 = chat(w, 1);
    let s = Scratch::new();
    s.sign_in("claude");
    let gone = s.work().join("gitti");
    let stays = s.work().join("burada");
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::create_dir_all(&stays).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let pick = |d: &Driven, folder: &std::path::Path, name: &str| -> Result<(), String> {
        let t = d.last_seq()?;
        d.shell(
            "const p = document.querySelector('.na-modal .na-proj > button'); p.focus(); p.click(); \
         const b = [...document.querySelectorAll('.na-modal button')]\
             .find((x) => /Klasör seç|Choose a folder/.test(x.textContent)); b.focus(); b.click(); return true;",
        )?;
        event(d, "pick_folder", t)?;
        d.call("folder.pick", json!({"path": folder.display().to_string()}))?;
        event(d, "folder_picked", t)?;
        text_in(d, "shell", ".na-modal .na-proj > button .nm", name)?;
        Ok(())
    };

    driven_on(&s, &drv, Some(w.locale), "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;

        // 1. A folder that is gone by the time "Başlat" is pressed: the dialog stays, says why
        // and what to do, and starts once another folder is picked.
        open_dialog(d)?;
        pick(d, &gone, "gitti")?;
        std::fs::remove_dir(&gone).unwrap();
        let t = d.last_seq()?;
        d.shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); ta.value = 'merhaba'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); \
             [...document.querySelectorAll('.na-modal .foot button')]\
               .find((b) => /^(Başlat|Start)/.test(b.textContent.trim())).click(); return true;",
        )?;
        let why = event(d, "chat_start_failed", t)?;
        let err = text_in(d, "shell", ".na-modal .foot .err", "gitti")?;
        assert!(
            err.contains(sh(w.lang, "klasörü yok"))
                && err.contains(sh(w.lang, "Başka bir klasör seç")),
            "the dialog says what to do: {err}; {why}"
        );
        assert_eq!(rows(d)?.0.len(), 0, "no chat was started");
        assert_eq!(
            text_of(d, "shell", "#fa-alert")?,
            err,
            "a reader is told why"
        );
        // Another folder is picked: the line about the old one goes.
        pick(d, &stays, "burada")?;
        d.there("shell", ".na-modal .foot .err[style*=\"display: none\"]")?;
        start(d, "merhaba")?;
        hear(d)?;
        assert_eq!(
            d.chat("return document.documentElement.lang;")?,
            w.lang,
            "the chat page says its language"
        );
        text_in(d, "chat", "#log", "echo: merhaba")?;
        d.there("chat", "#go[data-act=\"send\"]")?;

        // 2. The agent dies in the middle of a turn: the log says so as an error, a reader is
        // told at once, and "Yeniden başlat" brings the chat back.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "exit now"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        let died = text_in(d, "chat", "#log > .notice.fa-failed", w.died)?;
        assert_eq!(
            text_of(d, "chat", "#fa-alert")?,
            died,
            "a reader is told why"
        );
        text_in(d, "chat", "#log > .tail.outcome", w.interrupted)?;
        heard(d, w.interrupted)?;
        text_in(
            d,
            "shell",
            "#root .inbox .list > .it .l3",
            sh(w.lang, "Yarım kaldı"),
        )?;
        text_in(d, "chat", "#bar .pill.restart", w.restart)?;
        d.call("island.click", json!({"selector": "#bar .pill.restart"}))?;
        d.there("chat", "#bar:not(:has(.pill.restart))")?;
        say(d, "tekrar", "echo: tekrar")?;
        // (The work mode, which v2 writes in Turkish, is in the page's language.)
        text_in(d, "chat", "#bar button.mode", w.mode)?;
        assert_eq!(
            d.chat(
                "return document.querySelector('#bar button.mode').getAttribute('aria-label');"
            )?,
            w.mode_name,
            "the work mode's name for a reader"
        );
        d.chat("document.querySelector('#bar button.mode').click(); return true;")?;
        d.there("chat", "#menu:not([hidden]) .it")?;
        let modes = text_of(d, "chat", "#menu")?;
        let title = w.mode_name.split(':').next().unwrap_or_default();
        assert!(
            modes.contains(title) && modes.contains(w.mode),
            "the work mode's menu: {modes}"
        );
        no_turkish_left(d, w, "with the work mode's menu open")?;
        d.chat(&press("Escape", "Escape", ""))?;
        d.there("chat", "#menu[hidden]")?;

        // 3. The account's limit: the chat and its row say when it opens again, and a reader
        // hears it after the agent's own words.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "hit-limit"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        let limit = text_in(d, "chat", "#log > .tail.outcome.limit", w.limit[1])?;
        assert!(limit.contains(w.limit[0]), "{limit}");
        text_in(
            d,
            "shell",
            "#root .inbox .list > .it .l3",
            sh(w.lang, "Limit doldu"),
        )?;
        heard(d, w.limit[0])?;
        d.there("chat", "#go[data-act=\"send\"]")?;

        // 4. A turn the agent refuses at the account's limit: the log says the limit and when
        // it opens (the hub's `usage_limit` notice, in the user's language), and a reader is
        // told.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "quota-error"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "#log > .notice ~ .notice")?;
        let refused = text_of(d, "chat", "#log > .notice ~ .notice")?;
        assert!(
            refused.starts_with(w.refused[0]) && refused.ends_with(w.refused[1]),
            "the notice of the refused turn: {refused}"
        );
        // (Not the agent's raw words, which end in the time as a number.)
        assert!(!refused.contains('|'), "{refused}");
        heard(d, &refused)?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        no_turkish_left(d, w, "at the limit")?;

        // 5. A message written while the agent works waits in the queue; ✕ takes it back,
        // and the keyboard is in the composer again.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "slow please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        text_in(d, "chat", "#log", "slow line 1")?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "sirada bekle"}),
        )?;
        d.chat("document.getElementById('input').focus(); return true;")?;
        d.chat(&press("Enter", "Enter", ""))?;
        text_in(d, "chat", "#queue .q", "sirada bekle")?;
        heard(d, &format!("{}: sirada bekle", w.queued))?;
        d.chat(
            "const b = document.querySelector('#queue .q button[data-act=\"unqueue\"]'); \
             b.focus(); b.click(); return true;",
        )?;
        d.there("chat", "#queue:not(:has(.q))")?;
        heard(d, w.unqueued)?;
        // Its text is in the message box again, and a reader is told.
        heard(d, w.back)?;
        assert_eq!(
            d.chat("return document.getElementById('input').value;")?,
            "sirada bekle"
        );
        d.chat(
            "const i = document.getElementById('input'); i.value = ''; \
             i.dispatchEvent(new Event('input', { bubbles: true })); return true;",
        )?;
        no_turkish_left(d, w, "while a turn runs")?;

        // 6. The hub dies under the open window, in the middle of that turn and with a message
        // waiting behind it: the rail says that the connection dropped and is being made
        // again, then that it is ready. The window stays; the message that waited is in the
        // queue still, held: it says that it was not sent, a reader is told, and its ↑ sends it
        // now (✕ would take it back). After that the next message is answered too, and a new
        // agent can be started.
        // (The stand-in's slow answer lasts 30 s at most; on a slow machine step 5 can take
        // longer. A message waits only behind a turn that runs: one is started again if it
        // ended, before the message is written.)
        if d.chat("return !!document.querySelector('#go[data-act=\"cancel\"]');")? != true {
            d.call(
                "island.type",
                json!({"selector": "#input", "text": "slow please"}),
            )?;
            d.call("island.click", json!({"selector": "#go"}))?;
            d.there("chat", "#go[data-act=\"cancel\"]")?;
        }
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "bekleyen"}),
        )?;
        d.chat("document.getElementById('input').focus(); return true;")?;
        d.chat(&press("Enter", "Enter", ""))?;
        text_in(d, "chat", "#queue .q", "bekleyen")?;
        text_in(d, "chat", "#log", "slow line 2")?;
        waits_on_disk(&s, &["bekleyen"])?;
        let hub = s.hub_pid().ok_or("no hub runs")?;
        let t = d.last_seq()?;
        assert!(Scratch::kill(hub), "the hub {hub} was not ended");
        let lost = event(d, "hub_lost", t)?;
        assert_eq!(lost["says"], w.lost, "{lost}");
        let back = event(d, "hub_back", t)?;
        assert!(
            back["accounts"].as_array().is_some_and(|a| !a.is_empty()),
            "{back}"
        );
        d.there("chat", "#go[data-act=\"send\"]")?;
        // The turn the hub died in says that it was cut short.
        text_in(d, "chat", "#log > .tail.outcome.interrupted", w.interrupted)?;
        let kept = text_in(d, "chat", "#queue .q[data-fa-held]", "bekleyen")?;
        assert!(kept.contains(w.held), "the held message says so: {kept}");
        heard(d, &format!("{}: bekleyen", w.held))?;
        let buttons = d.chat(
            "return [...document.querySelectorAll('#queue .q[data-fa-held] button')]\
             .map((b) => [b.dataset.act, b.getAttribute('aria-label')]);",
        )?;
        assert_eq!(buttons[0], json!(["steerQueued", w.send_now]), "{buttons}");
        assert_eq!(buttons[1][0], "unqueue", "{buttons}");
        no_turkish_left(d, w, "with a held message")?;
        d.chat(
            "const b = document.querySelector('#queue .q button[data-act=\"steerQueued\"]'); \
             b.focus(); b.click(); return true;",
        )?;
        d.there("chat", "#queue:not(:has(.q))")?;
        text_in(d, "chat", "#log", "echo: bekleyen")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        say(d, "hub yokken", "echo: hub yokken")?;
        assert!(
            s.hub_pid().is_some_and(|now| now != hub),
            "another hub runs"
        );
        open_dialog(d)?;
        pick(d, &stays, "burada")?;
        start(d, "ikinci")?;
        text_in(d, "chat", "#log", "echo: ikinci")?;
        d.there("shell", "#root .inbox .list > .it ~ .it")?;
        assert_eq!(rows(d)?.0.len(), 2, "both chats are in the list");

        // 7. A call on a chat that the hub refuses (closing one it does not have, as a chat
        // another window closed meanwhile): an alert line at the page's foot says what did not
        // happen, in the page's words and then the hub's, without the hub call's name. It takes
        // no focus; Escape closes it, and focus is where it was.
        d.shell(&format!("{} row.focus(); return true;", row(&c1)))?;
        let t = d.last_seq()?;
        d.shell(
            "window.faustianShell.post({ type: 'areaMsg', area: 'ajanlar', \
               msg: { op: 'close', chat: 'hub:999' } }); return true;",
        )?;
        event(d, "chat_call", t)?;
        let refused = text_in(
            d,
            "shell",
            ".fa-notice[role=\"alert\"] span",
            sh(w.lang, "Sohbet kapanmadı: "),
        )?;
        assert!(
            !refused.contains("chat.close") && refused.len() > "Sohbet kapanmadı: ".len(),
            "what did not happen, then the hub's words: {refused}"
        );
        let focus = "const a = document.activeElement; \
             return [a.matches('#root .inbox .list > .it'), a.querySelector('.nm').textContent];";
        assert_eq!(d.shell(focus)?, json!([true, c1]), "the line took focus");
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        d.there("shell", "body:not(:has(.fa-notice))")?;
        assert_eq!(d.shell(focus)?, json!([true, c1]), "focus was lost");
        Ok(())
    });
}

/// Picks `folder` in the open new agent dialog ("Klasör seç…"); its card is the one picked.
fn pick_folder(d: &Driven, folder: &std::path::Path, name: &str) -> Result<(), String> {
    let t = d.last_seq()?;
    d.shell(
        "const p = document.querySelector('.na-modal .na-proj > button'); p.focus(); p.click(); \
         const b = [...document.querySelectorAll('.na-modal button')]\
         .find((x) => /Klasör seç|Choose a folder/.test(x.textContent)); b.focus(); b.click(); return true;",
    )?;
    event(d, "pick_folder", t)?;
    d.call("folder.pick", json!({"path": folder.display().to_string()}))?;
    event(d, "folder_picked", t)?;
    text_in(d, "shell", ".na-modal .na-proj > button .nm", name)?;
    Ok(())
}

/// The dialog's "Worktree: Yeni worktree". A picked folder that is no git repository says so on
/// its card in "Proje" and is offered no worktree cards. In a folder of a repository they are a
/// named group of four; the new chat works in a worktree the hub makes, on a branch of its own,
/// its card names the repository and that branch, and "Proje" then lists the worktree with its
/// branch.
#[test]
fn a_new_agent_works_in_a_new_worktree_of_a_repository() {
    in_a_new_worktree(&TR);
}

#[test]
fn an_english_users_new_agent_works_in_a_new_worktree_of_a_repository() {
    in_a_new_worktree(&EN);
}

fn in_a_new_worktree(w: &Words) {
    let s = Scratch::new();
    s.sign_in("claude");
    // A repository with a commit (a worktree needs one) and a folder that is none, in the
    // test's own folder.
    let repo = s.work().join("repo");
    let plain = s.work().join("duz");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&plain).unwrap();
    s.git(&repo, &["init", "-q"]);
    s.git(&repo, &["commit", "-q", "--allow-empty", "-m", "first"]);
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    // "Worktree" as a reader gets it: the group's name, and its choices (their titles) with
    // the one on.
    let place = |d: &Driven| {
        d.shell(
            "const g = document.querySelector('.na-modal .na-wt[role=\"radiogroup\"]'); \
             return g ? [document.getElementById(g.getAttribute('aria-labelledby')).textContent, \
               [...g.querySelectorAll('[role=\"radio\"]')].map((r) => \
                 [r.querySelector('b').firstChild.textContent, r.getAttribute('aria-checked')])] : null;",
        )
    };
    let new_worktree = |d: &Driven| {
        d.shell(
            "const a = [...document.querySelectorAll('.na-modal .na-wt .opt')]\
               .find((x) => /^(Yeni worktree|New worktree)$/.test(x.querySelector('b').textContent)); \
             if (!a) return 'none'; a.focus(); a.click(); return 'picked';",
        )
    };
    // "Proje"'s list, opened or closed.
    let projects = |d: &Driven| {
        d.shell("document.querySelector('.na-modal .na-proj > button').click(); return true;")
    };

    driven_on(&s, &drv, Some(w.locale), "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;

        // A folder that is no repository: its card says so, and no new worktree is offered.
        open_dialog(d)?;
        pick_folder(d, &plain, "duz")?;
        projects(d)?;
        let plain_card = text_of(d, "shell", ".na-modal .where .proj.on")?;
        assert!(plain_card.contains("git yok"), "{plain_card}");
        projects(d)?;
        let offered = d.shell(
            "const wt = document.querySelector('.na-modal .na-wt'); \
             return !!wt && wt.getClientRects().length > 0;",
        )?;
        assert_eq!(
            offered, false,
            "a new worktree is offered in a plain folder"
        );

        // The repository: the chat works in a new worktree of it, under the hub's own folder.
        pick_folder(d, &repo, "repo")?;
        assert_eq!(new_worktree(d)?, "picked");
        assert_eq!(
            place(d)?,
            json!([
                "Worktree",
                [
                    [sh(w.lang, "Otomatik"), "false"],
                    [sh(w.lang, "Aynı klasör"), "false"],
                    [sh(w.lang, "Yeni worktree"), "true"]
                ]
            ])
        );
        let chat = start(d, "burada")?;
        let folder = chat["folder"].as_str().unwrap_or_default();
        assert!(
            s.is_worktree_of(folder, "repo"),
            "the chat works in a worktree the hub made: {chat}"
        );
        text_in(d, "chat", "#log", "echo: burada")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        // Its card names the repository and the worktree's branch (once the hub's chat list
        // has its row: that comes on its own, not with the answer).
        text_in(
            d,
            "shell",
            "#root section.panel.chat .chead",
            "faustian/repo-",
        )?;
        let head = text_of(d, "shell", "#root section.panel.chat .chead")?;
        assert!(
            head.contains("repo") && head.contains("faustian/repo-"),
            "the chat's card: {head}"
        );

        // "Proje" lists that worktree now, with its branch and its agent.
        open_dialog(d)?;
        projects(d)?;
        text_in(d, "shell", ".na-modal .where", "faustian/repo-")?;
        let card = d.shell(
            "const c = [...document.querySelectorAll('.na-modal .where .proj')]\
               .find((p) => p.textContent.includes('faustian/repo-')); \
             return c ? c.textContent : null;",
        )?;
        assert!(
            card.as_str().is_some_and(|c| c.contains("1 ajan")),
            "the worktree's card: {card}"
        );
        // Escape closes the list, then the dialog.
        d.shell(&press("Escape", "Escape", ""))?;
        d.shell(&press("Escape", "Escape", ""))?;
        Ok(())
    });
}

/// The notices of the shown chat, as its page draws them.
fn notices(d: &Driven) -> Result<Vec<String>, String> {
    let v = d.chat(
        "return [...document.querySelectorAll('#log > .notice')].map((n) => n.textContent);",
    )?;
    Ok(v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| n.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

/// "Devret" in the shown chat's head, then the account and the way in the menu that opens
/// ("Özetle": `summary`, "Dökümle": `transcript`).
fn hand_over(d: &Driven, account: &str, way: &str) -> Result<(), String> {
    d.shell(
        "const b = [...document.querySelectorAll('#root section.panel.chat .chead button')]\
           .find((x) => /^(Devret|Hand over)$/.test(x.textContent.trim())); \
         if (!b) throw new Error('no Devret'); b.focus(); b.click(); return true;",
    )?;
    d.there("shell", ".fa-handover button.o[data-account]")?;
    d.shell(&format!(
        "document.querySelector('.fa-handover button.o[data-account={}]').click(); return true;",
        json!(account)
    ))?;
    d.there("shell", ".fa-handover button.o[data-way]")?;
    let pressed = d.shell(&format!(
        "const b = document.querySelector('.fa-handover button.o[data-way={}]'); \
         if (b.disabled) return b.textContent; b.click(); return true;",
        json!(way)
    ))?;
    if pressed != true {
        return Err(format!(
            "the menu does not let {way:?} be pressed: {pressed}"
        ));
    }
    Ok(())
}

/// A chat is handed to another account with a summary ("Devret", then "Özetle"), the three
/// ways it can go. Its own agent writes the summary: the new chat says so. While its turn runs
/// it cannot: the menu says so and does not let "Özetle" be pressed. And when its agent is gone
/// the new chat summarizes the transcript itself, and says that. The new chat's notices are in
/// the user's language, and so is the shell page's menu.
#[test]
fn a_chat_is_handed_over_with_a_summary() {
    handed_over_with_a_summary(&TR);
}

#[test]
fn an_english_users_chat_is_handed_over_with_a_summary() {
    handed_over_with_a_summary(&EN);
}

fn handed_over_with_a_summary(w: &Words) {
    // The chats' names, as the hub names them in the user's language.
    let (c1, c2, c3) = (chat(w, 1), chat(w, 2), chat(w, 3));
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    driven_on(&s, &drv, Some(w.locale), "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;
        d.start_chat()?;
        say(d, "merhaba", "echo: merhaba")?;
        // (The list knows a moment after the chat's page that the turn is over; the menu, which
        // is the list's page's, lets "Özetle" be pressed only then.)
        d.there("shell", "#root .inbox .list > .it.on .l3:not(:has(.dot))")?;

        // 1. Its agent writes the summary: the new chat, on the other account, says whom it
        // took over from and that the summary is that chat's.
        let t = d.last_seq()?;
        hand_over(d, "claude-2", "summary")?;
        let called = event(d, "chat_call", t)?;
        assert_eq!(
            (&called["method"], &called["error"]),
            (&json!("chat.handover"), &Value::Null),
            "{called}"
        );
        event(d, "chat_ready", t)?;
        d.there("chat", "#log > .notice ~ .notice")?;
        assert_eq!(
            notices(d)?,
            [
                format!("{}{c1}{}", w.taken[0], w.taken[1]),
                format!("{}{c1}{}", w.summary[0], w.summary[1]),
            ]
        );
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", &c2)?;
        // The summary is its first message, and it is answered.
        d.there("chat", "#log > .step > .md")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        // (The old chat closes by itself a moment after the new one is at work, so nothing
        // below counts on its row.)

        // 2. While the chat's turn runs it cannot write a summary: the menu says so on
        // "Özetle", which cannot be pressed; "Dökümle" still can. Escape leaves the menu, and
        // nothing was handed over.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "slow please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        text_in(d, "chat", "#log", "slow line 1")?;
        text_in(
            d,
            "shell",
            "#root .inbox .list > .it.on .l3",
            sh(w.lang, "Düşünüyor"),
        )?;
        d.shell(
            "const b = [...document.querySelectorAll('#root section.panel.chat .chead button')]\
               .find((x) => /^(Devret|Hand over)$/.test(x.textContent.trim())); b.focus(); b.click(); return true;",
        )?;
        d.there("shell", ".fa-handover button.o[data-account]")?;
        d.shell(
            "document.querySelector('.fa-handover button.o[data-account=\"claude\"]').click(); \
             return true;",
        )?;
        d.there("shell", ".fa-handover button.o[data-way]")?;
        let ways = d.shell(
            "return [...document.querySelectorAll('.fa-handover button.o[data-way]')].map((o) => \
               [o.dataset.way, o.disabled, (o.querySelector('.fa-h-why') || {}).textContent || '']);",
        )?;
        assert_eq!(
            ways[0],
            json!(["summary", true, sh(w.lang, "Sohbet çalışırken yazılamaz")]),
            "{ways}"
        );
        assert_eq!(
            (&ways[1][0], &ways[1][1]),
            (&json!("transcript"), &json!(false)),
            "{ways}"
        );
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        d.there("shell", "body:not(:has(.fa-handover))")?;
        assert!(
            !rows(d)?.0.contains(&c3),
            "a chat was made though nothing was handed over"
        );
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "#go[data-act=\"send\"]")?;

        // 3. Its agent is gone: the new chat summarizes the transcript itself, and says so.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "exit now"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "#log > .notice.fa-failed")?;
        text_in(
            d,
            "shell",
            "#root .inbox .list > .it.on .l3",
            sh(w.lang, "Yarım kaldı"),
        )?;
        let t = d.last_seq()?;
        hand_over(d, "claude", "summary")?;
        let called = event(d, "chat_call", t)?;
        assert_eq!(called["error"], Value::Null, "{called}");
        event(d, "chat_ready", t)?;
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", &c3)?;
        d.there("chat", "#log > .notice ~ .notice")?;
        let said = notices(d)?;
        assert!(
            said.contains(&format!("{c2}{}", w.no_summary)),
            "the new chat says who summarizes: {said:?}"
        );
        // Its first message, the old chat's words, is answered, and its agent lives on: what
        // ended the old chat's agent ("exit") ends nothing here.
        d.there("chat", "#log > .step > .md")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        assert_eq!(
            d.chat("return document.querySelectorAll('#log > .notice.fa-failed').length;")?,
            0,
            "the chat that took over failed"
        );
        text_in(d, "shell", "#root .inbox .list > .it.on .nm", &c3)?;
        d.there("shell", "#root .inbox .list > .it.on .l3:not(:has(.dot))")?;
        no_turkish_left(d, w, "in a chat that took another over")?;
        Ok(())
    });
}

/// The owner's first hour, from a computer with nothing installed to the first answer. The
/// first screen says what to install. They start a chat all the same and write: the chat says
/// one thing to install at a time, in the order it is done (the `claude` command, Node.js, the
/// adapter), each with its command alone, then how to sign in. Their message waits meanwhile,
/// once, however often it is sent again. Signed in in a terminal, the chat starts by itself
/// and the message is answered, once. Without a mouse on macOS, and each step said to a
/// screen reader.
///
/// (The real agent's path: no stand-in is given to the hub, which looks for what an agent runs
/// on in the test's own, empty folders. What the test "installs" as `node` is the stand-in
/// agent's program, so the start that goes through at last has an agent that answers.)
#[test]
fn a_bare_computer_gets_to_its_first_answer() {
    from_a_bare_computer(&TR);
}

#[test]
fn an_english_users_bare_computer_gets_to_its_first_answer() {
    from_a_bare_computer(&EN);
}

fn from_a_bare_computer(w: &Words) {
    let s = Scratch::new();
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let bare = s.bare();
    let mut env = vec![("FAUSTIAN_TEST_ACP", "")];
    env.extend(bare.iter().map(|(k, v)| (*k, v.to_str().unwrap())));
    let stand_in = std::path::Path::new(env!("CARGO_BIN_EXE_faustian-app-acp-stub"));
    // The chat's state for the checks below: its notices, the one that says why it has not
    // started, what waits, the user's messages and the agent's answers, and whether it offers
    // to go on or to start again.
    const CHAT_JS: &str = "const all = (q) => [...document.querySelectorAll(q)]\
           .map((n) => n.textContent.replace(/\\s+/g, ' ').trim()); \
         const said = (q, less) => [...document.querySelectorAll(q)].map((n) => { \
           const c = n.cloneNode(true); \
           for (const x of c.querySelectorAll('button, .thought' + less)) x.remove(); \
           for (const x of c.querySelectorAll('pre')) x.before(' '); \
           return c.textContent.replace(/\\s+/g, ' ').trim(); }); \
         return { notices: all('#log > .notice').length, \
           why: said('#log > .notice.fa-failed', ''), \
           line: said('#log > .notice.fa-failed', ', pre'), waits: all('#queue .q > span'), \
           sent: document.querySelectorAll('#log > .user').length, \
           answers: all('#log > .step > .md'), \
           onward: !!document.querySelector('#log > .tail.outcome, #bar .pill.restart'), \
           alert: document.getElementById('fa-alert').textContent };";
    // The message written (again) and sent with Enter.
    let send = |d: &Driven| -> Result<(), String> {
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        // (Back in the message box, where Enter sends: focus may be on a notice's button.)
        d.chat("document.getElementById('input').focus(); return true;")?;
        assert_eq!(
            d.chat(&press("Enter", "Enter", ""))?,
            true,
            "Enter did not send"
        );
        Ok(())
    };
    driven_with(&s, &drv, Some(w.locale), &env, "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;

        // 1. The first screen: what to install, each thing a step for a reader, with its
        // command a Tab stop. (Node.js has no command on Linux, only the page that says how:
        // no command to reach there.)
        text_in(
            d,
            "shell",
            "#root section.panel.chat > .none.fa-setup",
            sh(w.lang, "Önce kurulum"),
        )?;
        let needs = d.shell(
            "return [...document.querySelectorAll('.none.fa-setup .fa-need')].map((n) => \
               [n.dataset.what, n.getAttribute('role'), /^(Adım|Step) \\d\\/3$/.test(n.getAttribute('aria-label')), \
                !!n.querySelector('.fa-cmd[tabindex=\"0\"]')]).sort();",
        )?;
        assert_eq!(
            needs,
            json!([
                ["adapter", "group", true, true],
                ["claude", "group", true, true],
                ["node", "group", true, !cfg!(target_os = "linux")]
            ])
        );
        // Node.js's step says where to read how, on every system: on Linux that is all it
        // has.
        let node = d.shell(
            "return document.querySelector('.none.fa-setup .fa-need[data-what=node]').textContent;",
        )?;
        assert!(
            node.as_str()
                .is_some_and(|t| t.contains("https://nodejs.org")),
            "Node.js's step has no page to read: {node}"
        );

        // 2. A chat all the same, with ⌘J (the defaults, on the account) on macOS, where a
        // key to the window can be pressed in a test; the driver starts it elsewhere.
        let t = d.last_seq()?;
        if cfg!(target_os = "macos") {
            assert_eq!(d.key("cmd-j")?, true);
        } else {
            d.call("chat.start", json!({"account": "claude"}))?;
        }
        event(d, "chat_ready", t)?;
        d.owner(t, "chat")?;
        assert_eq!(
            d.chat("return document.activeElement.id;")?,
            "input",
            "the message box does not have the keyboard"
        );

        // 3. One thing to install at a time. Each notice has its own command and none of the
        // others', is said to a reader at once, and the row says that the chat did not start
        // and why; nothing offers to go on with a chat that never began.
        // What each notice must have to act on, and the others must not: a command, or for
        // Node.js on Linux (no command there) the page that says how.
        let node = if cfg!(target_os = "macos") {
            "brew install node"
        } else if cfg!(windows) {
            "winget install"
        } else {
            "https://nodejs.org"
        };
        let marks = ["claude.ai/install", node, "npm install --prefix"];
        for (i, what) in ["claude", "node", "adapter"].into_iter().enumerate() {
            // (As a reader is told of it: the notice's line, and the command when it stands
            // in a block of its own under the line; not a button beside it.)
            text_in(d, "chat", "#log > .notice.fa-failed", w.setup[i])?;
            let chat = d.chat(CHAT_JS)?;
            let why = chat["why"][0].as_str().unwrap_or_default().to_string();
            let line = chat["line"][0].as_str().unwrap_or_default();
            // Nothing waits at first: send it again; then it waits and goes by itself. (What
            // follows is the hub's to add: where it looked.)
            let end = if i == 0 { w.again } else { w.waits_install };
            assert!(line.starts_with(w.setup[i]) && line.contains(end), "{line}");
            for (j, mark) in marks.iter().enumerate() {
                assert!(
                    why.contains(mark) == (i == j),
                    "{what}'s notice and {mark}: {why}"
                );
            }
            assert!(!why.contains("CLAUDE_CONFIG_DIR"), "{why}");
            assert_eq!(chat["notices"], i + 1, "{chat}");
            assert_eq!(chat["why"].as_array().map(Vec::len), Some(1), "{chat}");
            assert_eq!(chat["alert"], why.as_str(), "{chat}");
            assert_eq!(chat["onward"], false, "{chat}");
            assert_eq!((&chat["sent"], &chat["answers"]), (&json!(0), &json!([])));
            // The message waits from its first sending on, once.
            let waits = if i == 0 {
                json!([])
            } else {
                json!(["merhaba"])
            };
            assert_eq!(chat["waits"], waits, "{chat}");
            let row = text_in(
                d,
                "shell",
                "#root .inbox .list > .it .l3",
                sh(w.lang, "Başlamadı"),
            )?;
            assert_eq!(row, sh(w.lang, "Başlamadı · kurulum gerekli"));
            assert_eq!(
                d.shell(&format!(
                    "const r = document.querySelector('#root .inbox .list > .it'); \
                     return [r.getAttribute('aria-label').includes({}), \
                       !!r.querySelector('.onward')];",
                    json!(sh(w.lang, "Başlamadı · kurulum gerekli"))
                ))?,
                json!([true, false])
            );
            // The first one's command is copied from the keyboard: the button under it, named
            // by what it copies, takes Enter (a click is the browser's Enter on a focused
            // button), and a reader hears that it copied.
            if i == 0 {
                const COPY: &str = "[...document.querySelectorAll('#log > .notice.fa-failed pre.cmd button.copy')].pop()";
                assert_eq!(
                    d.chat(&format!(
                        "const b = {COPY}; return b ? [b.getAttribute('aria-label'), b.tabIndex] : null;"
                    ))?,
                    json!([w.copy_command, 0])
                );
                d.chat(&format!(
                    "const b = {COPY}; b.focus(); b.click(); return true;"
                ))?;
                text_in(d, "chat", "#fa-live", w.copied)?;

                // The new agent dialog, opened all the same, says the same first step with its
                // command, not how to sign in: the line is said to a reader, the command is a
                // stop named for a reader and selected whole as it takes focus, to copy with
                // ⌘C. Escape leaves the dialog.
                open_dialog(d)?;
                let step = text_in(
                    d,
                    "shell",
                    ".na-modal .foot .fa-setup-step",
                    sh(w.lang, "Claude Code kurulmalı"),
                )?;
                let cmd = d.shell(
                    "const f = document.querySelector('.na-modal .foot'); \
                     const c = f.querySelector('.fa-setup-step .fa-cmd'); c.focus(); \
                     return [c.textContent, c.tabIndex, c.getAttribute('role'), \
                       c.getAttribute('aria-label'), \
                       String(getSelection()) === c.textContent || (WINDOWS && !document.hasFocus()), \
                       [...f.querySelectorAll('button')].some((b) => /Giriş yap|Sign in/.test(b.textContent))];"
                        .replace("WINDOWS", if cfg!(windows) { "true" } else { "false" })
                        .as_str(),
                )?;
                // (Selected by the page's focusin. WebView2 sends a page no focus events while
                // its window has no focus, as a hidden test's on Windows: there the selection
                // is looked at only when the page has focus.)
                let install = if cfg!(windows) {
                    "irm https://claude.ai/install.ps1 | iex"
                } else {
                    "curl -fsSL https://claude.ai/install.sh | bash"
                };
                assert_eq!(
                    cmd,
                    json!([
                        install,
                        0,
                        "textbox",
                        sh(w.lang, "Terminal komutu"),
                        true,
                        false
                    ]),
                    "{step}"
                );
                text_in(d, "shell", "#fa-alert", sh(w.lang, "Claude Code kurulmalı"))?;
                // Its "Kopyala", named by what it copies, takes Enter (a focused button's
                // click), and a reader is told it copied.
                assert_eq!(
                    d.shell(
                        "const b = document.querySelector('.na-modal .fa-setup-step button.copy'); \
                         if (!b) return null; b.focus(); b.click(); return b.getAttribute('aria-label');"
                    )?,
                    sh(w.lang, "Komutu kopyala")
                );
                text_in(d, "shell", "#fa-live", sh(w.lang, "Kopyalandı"))?;
                assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
                d.there("shell", "body:not(:has(.na-modal:not([hidden])))")?;
            }
            // Installed. The message is sent (again) while nothing waits; one that waits goes
            // by itself, and the next step is said.
            s.install(what, stand_in);
            if i == 0 {
                send(d)?;
            }
        }

        // 4. Everything is installed: how to sign in, with the account's command.
        text_in(d, "chat", "#log > .notice.fa-failed", w.signed_out)?;
        let chat = d.chat(CHAT_JS)?;
        let why = chat["why"][0].as_str().unwrap_or_default();
        assert!(
            // (A fresh account folder: Claude Code opens on its sign-in by itself, nothing
            // to type in it.)
            why.contains("CLAUDE_CONFIG_DIR=")
                && !why.contains("/login")
                && why.contains(w.opens_sign_in),
            "the notice has the command to run: {why}"
        );
        assert_eq!(chat["alert"], why, "{chat}");
        assert_eq!(chat["waits"], json!(["merhaba"]), "{chat}");
        let line = chat["line"][0].as_str().unwrap_or_default();
        assert!(line.contains(w.waits_sign_in), "{line}");
        assert_eq!(chat["onward"], false, "{chat}");
        text_in(
            d,
            "shell",
            "#root .inbox .list > .it .l3",
            sh(w.lang, "Başlamadı · giriş gerekli"),
        )?;

        // 5. Signed in, in a terminal: the chat starts by itself and the message that waited
        // goes, once, and is answered, once. A reader hears the answer.
        s.sign_in("claude");
        text_in(d, "chat", "#log > .step > .md", "echo: merhaba")?;
        text_in(
            d,
            "shell",
            "#root .inbox .list > .it .l3",
            sh(w.lang, "Bitti"),
        )?;
        let chat = d.chat(CHAT_JS)?;
        assert_eq!(chat["sent"], 1, "the message went more than once: {chat}");
        assert_eq!(chat["answers"], json!(["echo: merhaba"]), "{chat}");
        assert_eq!(chat["waits"], json!([]), "{chat}");
        assert_eq!(chat["why"], json!([]), "{chat}");
        let said = text_of(d, "chat", "#fa-live")?;
        assert!(said.contains("echo: merhaba"), "{said}");
        // The adapter installed is an older one than Faustian is tried with: the chat says so
        // once, in the user's language, with the command that installs the one tried under
        // it to copy (not in the line).
        let old = d.chat(
            "const n = [...document.querySelectorAll('#log > .notice')]\
               .find((n) => n.textContent.includes('0.100.0')); \
             if (!n) return null; const c = n.querySelector('pre.cmd'); \
             const line = n.cloneNode(true); for (const x of line.querySelectorAll('pre')) x.remove(); \
             return [line.textContent.trim(), c ? c.querySelector('code').textContent : null, \
               !!(c && c.querySelector('button.copy'))];",
        )?;
        assert!(
            old[0]
                .as_str()
                .is_some_and(|l| l.starts_with(w.old_adapter) && !l.contains("npm")),
            "{old}"
        );
        assert!(
            old[1]
                .as_str()
                .is_some_and(|c| c.starts_with("npm install --prefix")),
            "{old}"
        );
        assert_eq!(old[2], true, "{old}");
        // The first screen is gone with the chat there.
        assert_eq!(
            d.shell(
                "return !!document.querySelector('#root .none.fa-setup, #root .none.fa-signin');"
            )?,
            false
        );
        no_turkish_left(d, w, "after a first start on a bare computer")?;
        Ok(())
    });
}

/// A team ("Ekip"), without a mouse where a key can be pressed and for a screen reader. Two
/// chats are started with their team on, from the new agent dialog's switch ("Ekip": named so,
/// with what it does as its description). The second one's agent writes to the first; the
/// first shows the message named by who sent it, and its agent answers. The first one's agent
/// starts a third chat: the list folds it under its starter ("1 alt ajan", the arrow not read),
/// its row and its header say who started it, and its first notice too. Back at the first
/// chat, its team is stopped from the header's "Ekip açık" with the keyboard: the chats of its
/// chain stop and a reader is told how many.
#[test]
fn a_team_writes_starts_and_is_stopped() {
    team_tour(&TR);
}

#[test]
fn an_english_users_team_writes_starts_and_is_stopped() {
    team_tour(&EN);
}

fn team_tour(w: &Words) {
    // The chats' names, as the hub names them in the user's language.
    let (c1, c2, c3) = (chat(w, 1), chat(w, 2), chat(w, 3));
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    /// The dialog's "Ekip" switch as the page has it: shown, its role, name, description and
    /// whether it is on.
    const SWITCH_JS: &str = "const s = document.querySelector('.na-modal .team [role=switch]'); \
         const by = s && document.getElementById(s.getAttribute('aria-describedby')); \
         return s ? [s.getClientRects().length > 0, s.getAttribute('aria-label'), \
           !!by && /^(Açıkken bu ajan ekipteki bütün ajanlarla|When on, this agent talks with every agent on the team)/.test(by.textContent), \
           s.getAttribute('aria-checked')] : null;";
    // A chat started from the dialog with its team on: the switch is focused and pressed (a
    // click is the browser's Space on a focused button).
    let with_team = |d: &Driven, task: &str| -> Result<Value, String> {
        open_dialog(d)?;
        d.there("shell", ".na-modal .team [role=switch]")?;
        assert_eq!(
            d.shell(SWITCH_JS)?,
            json!([true, sh(w.lang, "Ekip"), true, "false"]),
            "the switch is not there for a user and a reader"
        );
        d.shell(
            "const s = document.querySelector('.na-modal .team [role=switch]'); \
             s.focus(); s.click(); return true;",
        )?;
        d.there(
            "shell",
            ".na-modal .team [role=switch][aria-checked=\"true\"]",
        )?;
        start(d, task)
    };
    driven_on(&s, &drv, Some(w.locale), "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;

        // 1. The first chat, its team on: the header says so.
        let first = with_team(d, "merhaba")?;
        let first = first["chat"].as_str().unwrap_or_default().to_string();
        text_in(d, "chat", "#log", "echo: merhaba")?;
        text_in(
            d,
            "shell",
            "#root .ajan .chead .fa-team",
            sh(w.lang, "Ekip açık"),
        )?;
        assert_eq!(
            d.shell("return document.querySelector('#root .ajan .chead .fa-team').getAttribute('aria-expanded');")?,
            "false"
        );

        // 2. The second one's agent writes to the first.
        with_team(
            d,
            &format!(
                "team-call send_message {}",
                json!({"chat": first, "text": "selam"})
            ),
        )?;
        text_in(d, "chat", "#log", "[team send_message")?;

        // 3. The first, shown from its row: the message is named by who sent it, not "Sen",
        // and its agent answered it.
        let t = d.last_seq()?;
        d.shell(&format!("{} row.click(); return true;", row(&c1)))?;
        event(d, "chat_ready", t)?;
        // (A wait looks at the first element a selector finds: the log as a whole.)
        until_in(
            d,
            "chat",
            "[...document.querySelectorAll('#log > .user')].some((m) => m.textContent.includes('selam'))",
        )?;
        let from = d.chat(
            "const u = [...document.querySelectorAll('#log > .user')]\
               .find((m) => m.textContent.includes('selam')); return u.getAttribute('aria-label');",
        )?;
        assert!(
            from.as_str()
                .is_some_and(|n| n.starts_with(&format!("{c2} · "))),
            "the message is not named by who sent it: {from}"
        );
        until_in(
            d,
            "chat",
            "[...document.querySelectorAll('#log > .step')].some((m) => m.textContent.includes('selam'))",
        )?;

        // 4. Its agent starts a third chat: folded under it, which a reader hears as a button
        // that opens, without the arrow drawn before it.
        say_team(
            d,
            "team-call start_agent {\"account\": \"claude\", \"folder\": \".\", \"prompt\": \"yardım\"}",
        )?;
        text_in(d, "chat", "#log", "[team start_agent")?;
        text_in(
            d,
            "shell",
            "#root .inbox .list > button.fold",
            sh(w.lang, "1 alt ajan"),
        )?;
        let fold = d.shell(
            "const f = document.querySelector('#root .inbox .list > button.fold'); \
             const chev = f.querySelector('.chev'); \
             return [f.getAttribute('aria-expanded'), !!chev && chev.getAttribute('aria-hidden')];",
        )?;
        assert_eq!(fold, json!(["false", "true"]), "{fold}");
        d.shell(
            "document.querySelector('#root .inbox .list > button.fold').click(); return true;",
        )?;
        text_in(d, "shell", "#root .inbox .list > .it.kid", &c3)?;

        // 5. The third chat, shown: its row says who started it (to a reader without the
        // arrow), and so do its first notice and its header.
        let t = d.last_seq()?;
        d.shell("document.querySelector('#root .inbox .list > .it.kid').click(); return true;")?;
        event(d, "chat_ready", t)?;
        text_in(
            d,
            "shell",
            "#root .inbox .list > .it.on",
            sh(w.lang, "Sohbet 1 başlattı"),
        )?;
        let name = d.shell(
            "return document.querySelector('#root .inbox .list > .it.on').getAttribute('aria-label');",
        )?;
        // Its avatar's letters first, then its name: what the row shows, in its order (WCAG
        // 2.5.3, label in name; mciqm9).
        assert!(
            name.as_str().is_some_and(|n| n
                .split_once(", ")
                .is_some_and(|(_, rest)| rest.starts_with(&format!("{c3}, ")))
                && n.contains(sh(w.lang, "Sohbet 1 başlattı"))
                && !n.contains('↳')),
            "{name}"
        );
        text_in(d, "chat", "#log > .notice", w.started)?;
        assert_eq!(
            d.shell("return document.querySelector('#root .ajan .chead .fa-started-by').getAttribute('aria-label');")?,
            sh(w.lang, "Sohbet 1 başlattı")
        );
        no_turkish_left(d, w, "in a chat another agent started")?;

        // 6. Back to its starter from the header, then its team stopped with the keyboard:
        // Enter on its team chip opens its menu, Down goes to "Ekibi durdur", Enter takes it.
        let t = d.last_seq()?;
        d.shell(
            "document.querySelector('#root .ajan .chead .fa-started-by').click(); return true;",
        )?;
        event(d, "chat_ready", t)?;
        text_in(d, "shell", "#root .ajan .chead h1", &c1)?;
        // With other team chats open, the chip says whom it may write to: "Konuşabilir: N ajan".
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-team",
                "until": "return /^(Konuşabilir: \\d+ ajan|Talks with: \\d+ agents?)$/\
                    .test(document.querySelector('#root .ajan .chead .fa-team').textContent) || null;",
                "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("the team chip says no count: {e}"))?;
        d.shell(
            "const c = document.querySelector('#root .ajan .chead .fa-team'); \
             c.focus(); c.click(); return true;",
        )?;
        d.there("shell", ".fa-team-menu [role=menuitem]")?;
        assert_eq!(d.shell(&press("ArrowDown", "ArrowDown", ""))?, true);
        assert_eq!(
            d.shell(
                "return /^(Ekibi durdur|Stop the team)/.test(document.activeElement.textContent);"
            )?,
            true
        );
        d.shell("document.activeElement.click(); return true;")?;
        text_in(
            d,
            "shell",
            "#fa-live",
            sh(w.lang, "Ekip durduruldu: 2 sohbet."),
        )?;
        // Its chip is no longer the team's: the chats it may write to are still open.
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead",
                "until": "const c = document.querySelector('#root .ajan .chead .fa-team'); \
                    return !c || !/^(Bu ajan ekipteki|This agent talks with every agent on the team)/.test(c.title) \
                    ? true : null;",
                "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("the chip is still the team's: {e}"))?;
        Ok(())
    });
}

/// How the new agent dialog says to sign in while its account is signed out: its "Giriş yap"
/// pressed (a click is the browser's Enter on a focused button), its foot's line read, in the
/// user's language; Escape leaves the dialog. (It is the foot's main button for a fresh folder;
/// for one Claude Code has run with it is beside "Başlat", which tries a key the folder does
/// not show.)
fn dialog_sign_in(d: &Driven, lang: &str) -> Result<String, String> {
    open_dialog(d)?;
    let find = format!(
        "[...document.querySelectorAll('.na-modal .foot button')]\
           .find((b) => b.textContent.trim() === {})",
        json!(sh(lang, "Giriş yap"))
    );
    until_in(d, "shell", &find)?;
    d.shell(&format!(
        "const b = {find}; b.focus(); b.click(); return true;"
    ))?;
    let line = text_in(d, "shell", ".na-modal .foot .err", "CLAUDE_CONFIG_DIR=")?;
    assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
    d.there("shell", "body:not(:has(.na-modal:not([hidden])))")?;
    Ok(line)
}

/// Waits until `cond` (an expression) holds in a page.
fn until_in(d: &Driven, island: &str, cond: &str) -> Result<(), String> {
    d.call(
        "island.wait_for",
        json!({"island": island, "selector": "body",
            "until": format!("return ({cond}) || null;"), "timeout_ms": WAIT_MS}),
    )
    .map(drop)
    .map_err(|e| format!("waiting for {cond} in the {island} page: {e}"))
}

/// A message typed into the composer and sent.
fn say_team(d: &Driven, text: &str) -> Result<(), String> {
    d.call("island.type", json!({"selector": "#input", "text": text}))?;
    d.call("island.click", json!({"selector": "#go"}))?;
    Ok(())
}

/// A guard for the tests themselves: nothing of the machine a test runs on reaches the app.
/// The app is started as on a machine that speaks English, whose home has v2's adapter
/// installed (`~/.faustian/adapters`) and whose program search has `node` and `claude`; the
/// test's own environment comes after it, as in every test. On the real agent's path the app
/// must still speak Turkish and say that all three are missing: the language, the home and the
/// programs are the test's, not the machine's.
#[test]
fn nothing_of_the_machine_reaches_the_app_of_a_test() {
    let s = Scratch::new();
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    // The "machine": its home with the adapter in it, and its programs.
    let machine_home = s.dir.path().join("machine");
    let entry = machine_home
        .join(".faustian/adapters/node_modules/@agentclientprotocol/claude-agent-acp/dist");
    std::fs::create_dir_all(&entry).unwrap();
    std::fs::write(entry.join("index.js"), "").unwrap();
    let installed = s.tools();
    let programs = installed
        .iter()
        .find(|(k, _)| *k == "FAUSTIAN_TEST_PROGRAM_DIRS")
        .map(|(_, v)| v.to_str().unwrap().to_string())
        .unwrap();
    let home = machine_home.to_str().unwrap();
    let machine = [
        ("LANG", "en_US.UTF-8"),
        ("LC_ALL", "en_US.UTF-8"),
        ("LC_MESSAGES", "en_US.UTF-8"),
        ("HOME", home),
        ("USERPROFILE", home),
        ("FAUSTIAN_TEST_PROGRAM_DIRS", programs.as_str()),
    ];
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let no_stand_in = [("FAUSTIAN_TEST_ACP", "")];
    driven_on_machine(&machine, &s, &drv, None, &no_stand_in, "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;
        // Turkish, in the page and in the rail's foot.
        text_in(
            d,
            "shell",
            "#root section.panel.chat > .none.fa-setup",
            "Önce kurulum",
        )?;
        text_in(d, "shell", "#root .ajan .inbox .fa-hub.ready", "hub hazır")?;
        // Nothing an agent runs on is found: not the machine's programs, not its adapter.
        let lacks = d.shell(
            "return [...document.querySelectorAll('.none.fa-setup .fa-need')]\
             .map((n) => n.dataset.what);",
        )?;
        assert_eq!(lacks, json!(["claude", "node", "adapter"]));
        Ok(())
    });
}

/// An image goes with a message, and so does a file that is no image (the agent gets a link to
/// the hub's copy of it). A file pasted into the box, or dropped on the chat, is a chip above
/// it, named, with a ✕ that says what it takes off;
/// a reader is told when it is ready and when one is taken off. Sent, the agent gets the image,
/// and the message shows it as a list of what went with it, each named with what it is.
#[test]
fn a_message_takes_an_image_with_it() {
    an_image_with_a_message(&TR);
}

#[test]
fn an_english_users_message_takes_an_image_with_it() {
    an_image_with_a_message(&EN);
}

fn an_image_with_a_message(w: &Words) {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    // A file of `kind` named `name` pasted into the message box (eight bytes of it).
    let paste = |d: &Driven, name: &str, kind: &str| {
        d.chat(&format!(
            "const dt = new DataTransfer(); \
             dt.items.add(new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], {}, \
               {{ type: {} }})); \
             const e = new ClipboardEvent('paste', \
               {{ bubbles: true, cancelable: true, clipboardData: dt }}); \
             document.getElementById('input').dispatchEvent(e); return true;",
            json!(name),
            json!(kind)
        ))
    };
    // The tray as a reader gets it: its role and name, and each chip's role, text and ✕.
    let tray = |d: &Driven| {
        d.chat(
            "const t = document.querySelector('#composer .fa-attach'); \
             return [t.getAttribute('role'), t.getAttribute('aria-label'), \
               [...t.querySelectorAll('.fa-chip')].map((c) => [c.getAttribute('role'), \
                 c.querySelector('.fa-chip-nm').textContent, \
                 c.querySelector('.fa-chip-ic').getAttribute('aria-hidden'), \
                 c.querySelector('.fa-chip-x').getAttribute('aria-label')])];",
        )
    };
    driven_on(&s, &drv, Some(w.locale), "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;
        d.start_chat()?;
        hear(d)?;

        // A file that is no image: a named chip with a file's mark, and a reader is told.
        // Sent, the agent gets a link to the hub's copy in the chat's folder, and the message
        // lists it as a file, by its path from the folder.
        let off = |name: &str| format!("{}: {name}", w.remove);
        paste(d, "notes.pdf", "application/pdf")?;
        d.there("chat", "#composer .fa-attach .fa-chip.ready")?;
        assert_eq!(
            tray(d)?,
            json!([
                "list",
                w.tray,
                [["listitem", "notes.pdf", "true", off("notes.pdf")]]
            ])
        );
        assert_eq!(
            d.chat("return document.querySelector('#composer .fa-chip-ic').textContent;")?,
            "▤"
        );
        heard(d, &format!("{}: notes.pdf", w.attached))?;
        say(d, "dosya", "[link .faustian/attachments/notes.pdf file://")?;
        assert_eq!(
            d.chat(
                "const u = [...document.querySelectorAll('#log .user')].pop(); \
                 return [...u.querySelectorAll('.fa-sent .fa-chip')].map((c) => \
                   c.getAttribute('aria-label'));"
            )?,
            json!([format!("{}: @.faustian/attachments/notes.pdf", w.file)])
        );

        // An image: a named chip, and a reader is told.
        paste(d, "shot.png", "image/png")?;
        d.there("chat", "#composer .fa-attach .fa-chip.ready")?;
        assert_eq!(
            tray(d)?,
            json!([
                "list",
                w.tray,
                [["listitem", "shot.png", "true", off("shot.png")]]
            ])
        );
        heard(d, &format!("{}: shot.png", w.attached))?;

        // A second one, taken off with its ✕: the keyboard is in the message box again.
        paste(d, "other.png", "image/png")?;
        d.there(
            "chat",
            "#composer .fa-attach .fa-chip.ready ~ .fa-chip.ready",
        )?;
        heard(d, &format!("{}: other.png", w.attached))?;
        d.chat(
            "const x = [...document.querySelectorAll('#composer .fa-chip')]\
               .find((c) => c.textContent.includes('other.png')).querySelector('.fa-chip-x'); \
             x.focus(); x.click(); return true;",
        )?;
        heard(d, &format!("{}: other.png", w.detached))?;
        assert_eq!(
            d.chat(
                "return [document.querySelectorAll('#composer .fa-chip').length, \
                 document.activeElement.id];"
            )?,
            json!([1, "input"])
        );

        // An image dropped on the chat is taken the same way.
        d.chat(
            "const dt = new DataTransfer(); \
             dt.items.add(new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], \
               'dropped.png', { type: 'image/png' })); \
             for (const kind of ['dragenter', 'dragover', 'drop']) \
               document.getElementById('log').dispatchEvent(new DragEvent(kind, \
                 { bubbles: true, cancelable: true, dataTransfer: dt })); return true;",
        )?;
        d.there(
            "chat",
            "#composer .fa-attach .fa-chip.ready ~ .fa-chip.ready",
        )?;
        heard(d, &format!("{}: dropped.png", w.attached))?;
        assert_eq!(
            tray(d)?[2],
            json!([
                ["listitem", "shot.png", "true", off("shot.png")],
                ["listitem", "dropped.png", "true", off("dropped.png")]
            ])
        );

        // Sent: the agent got the two images, and the message lists what went with it.
        say(d, "bak", "[image image/png, 8 bytes]")?;
        let went = d.chat(
            "const u = [...document.querySelectorAll('#log .user')].pop(); \
             const row = u.querySelector('.fa-sent'); \
             return [row.getAttribute('role'), row.getAttribute('aria-label'), \
               [...row.querySelectorAll('.fa-chip')].map((c) => \
                 [c.getAttribute('role'), c.getAttribute('aria-label')]), \
               document.querySelectorAll('#composer .fa-attach .fa-chip').length];",
        )?;
        assert_eq!(
            went,
            json!([
                "list",
                w.sent,
                [
                    [
                        "listitem",
                        format!("{}: @.faustian/attachments/shot.png", w.image)
                    ],
                    [
                        "listitem",
                        format!("{}: @.faustian/attachments/dropped.png", w.image)
                    ]
                ],
                0
            ])
        );
        no_turkish_left(d, w, "with an image sent")?;

        // An image the hub cannot keep (the chat's folder for copies is gone, a file stands in
        // its place): the message comes back into the box, and the box says why, as a status.
        let kept = s.user().join(".faustian").join("attachments");
        std::fs::remove_dir_all(&kept).map_err(|e| e.to_string())?;
        std::fs::write(&kept, "").map_err(|e| e.to_string())?;
        paste(d, "again.png", "image/png")?;
        d.there("chat", "#composer .fa-attach .fa-chip.ready")?;
        d.call("island.type", json!({"selector": "#input", "text": "yine"}))?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "#composer .fa-attach-note[role=\"status\"]")?;
        let why = text_of(d, "chat", "#composer .fa-attach-note")?;
        assert!(
            why.starts_with(&format!("\"again.png\"{}", w.not_kept)) && why.len() > 30,
            "the box says why, with the system's own words after: {why}"
        );
        // The message is in the box again, where the keyboard is, and not in the chat.
        assert_eq!(
            d.chat(
                "return [document.getElementById('input').value, document.activeElement.id, \
                 [...document.querySelectorAll('#log .user')].filter((u) => \
                   u.textContent.includes('yine')).length];"
            )?,
            json!(["yine", "input", 0])
        );
        no_turkish_left(d, w, "with a refused image")?;
        Ok(())
    });
}

/// Two messages wait when the hub dies. Back, both are held in the order they were written,
/// each with its ↑ and its ✕. ↑ sends only the one it is on (here the second, though the first
/// waits before it), and ✕ takes the other back into the message box: it is never sent.
#[test]
fn held_messages_go_or_come_back_one_by_one() {
    held_messages(&TR);
}

#[test]
fn an_english_users_held_messages_go_or_come_back_one_by_one() {
    held_messages(&EN);
}

fn held_messages(w: &Words) {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    // What waits, as the page draws it: each message's text, whether it is marked held, and its
    // buttons.
    let waiting = |d: &Driven| {
        d.chat(
            "return [...document.querySelectorAll('#queue .q')].map((q) => \
             [q.querySelector('span').textContent, q.hasAttribute('data-fa-held'), \
              [...q.querySelectorAll('button')].map((b) => b.dataset.act)]);",
        )
    };
    let queue = |d: &Driven, text: &str| -> Result<(), String> {
        d.call("island.type", json!({"selector": "#input", "text": text}))?;
        d.chat("document.getElementById('input').focus(); return true;")?;
        d.chat(&press("Enter", "Enter", ""))?;
        text_in(d, "chat", "#queue .q:last-child", text)?;
        Ok(())
    };
    driven_on(&s, &drv, Some(w.locale), "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;
        d.start_chat()?;
        hear(d)?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "slow please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        text_in(d, "chat", "#log", "slow line 1")?;
        queue(d, "bir")?;
        queue(d, "iki")?;
        waits_on_disk(&s, &["bir", "iki"])?;

        let hub = s.hub_pid().ok_or("no hub runs")?;
        let t = d.last_seq()?;
        assert!(Scratch::kill(hub), "the hub {hub} was not ended");
        event(d, "hub_lost", t)?;
        event(d, "hub_back", t)?;
        d.there("chat", "#go[data-act=\"send\"]")?;

        // Both are there, held, in their order, and a reader is told of both.
        d.there("chat", "#queue .q[data-fa-held] ~ .q[data-fa-held]")?;
        let both = ["steerQueued", "unqueue"];
        assert_eq!(
            waiting(d)?,
            json!([["bir", true, both], ["iki", true, both]])
        );
        heard(d, &format!("{}: bir, iki", w.held))?;
        let named = d.chat(
            "return [...document.querySelectorAll('#queue .q')].map((q) => \
             [[...q.childNodes].find((n) => n.nodeType === 3).nodeValue, \
              q.querySelector('button[data-act=\"steerQueued\"]').getAttribute('aria-label')]);",
        )?;
        let held = [w.held, w.send_now];
        assert_eq!(named, json!([held, held]), "each says that it was not sent");
        no_turkish_left(d, w, "with two held messages")?;

        // ↑ on the second: it alone goes, and is answered; the first still waits, held.
        d.chat(
            "const b = document.querySelectorAll('#queue .q button[data-act=\"steerQueued\"]')[1]; \
             b.focus(); b.click(); return true;",
        )?;
        text_in(d, "chat", "#log", "echo: iki")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        assert_eq!(waiting(d)?, json!([["bir", true, both]]));

        // ✕ on the first: back in the message box, the queue is empty, and it was not sent.
        d.chat(
            "const b = document.querySelector('#queue .q button[data-act=\"unqueue\"]'); \
             b.focus(); b.click(); return true;",
        )?;
        d.there("chat", "#queue:not(:has(.q))")?;
        heard(d, w.back)?;
        assert_eq!(
            d.chat("return document.getElementById('input').value;")?,
            "bir"
        );
        let sent = d.chat(
            "return [...document.querySelectorAll('#log > .user')]\
             .map((u) => u.textContent).filter((t) => t.includes('bir')).length;",
        )?;
        assert_eq!(sent, 0, "the message taken back is not in the chat");
        Ok(())
    });
}

/// An account that is not signed in: the first screen says how to sign in, and a chat started
/// anyway (the top bar's button) says it too, as an error with the command to run. (The hub
/// checks the sign-in only for the real agent, so this run has no stand-in; it never gets as
/// far as starting an agent.)
#[test]
fn a_chat_on_an_account_that_is_not_signed_in_says_how_to_sign_in() {
    not_signed_in(&TR);
}

#[test]
fn an_english_users_chat_on_an_account_that_is_not_signed_in_says_how_to_sign_in() {
    not_signed_in(&EN);
}

fn not_signed_in(w: &Words) {
    let s = Scratch::new();
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    // No stand-in: the real agent's path, with what an agent runs on standing installed in the
    // test's own folders (the hub looks nowhere else), so that only the sign-in is missing.
    let tools = s.tools();
    let mut no_stand_in = vec![("FAUSTIAN_TEST_ACP", "")];
    no_stand_in.extend(tools.iter().map(|(k, v)| (*k, v.to_str().unwrap())));
    driven_with(&s, &drv, Some(w.locale), &no_stand_in, "quit", |d| {
        event(d, "hub_ready", 0)?;
        event(d, "ready", 0)?;
        text_in(
            d,
            "shell",
            "#root section.panel.chat > .none.fa-signin",
            sh(w.lang, "Önce giriş yap"),
        )?;
        let t = d.last_seq()?;
        d.call("chat.start", json!({"account": "claude"}))?;
        event(d, "chat_ready", t)?;
        text_in(d, "chat", "#log > .notice.fa-failed", w.signed_out)?;
        // (As a reader is told of it: the notice's line and its command, not a button.)
        let why = d.chat(
            "const c = document.querySelector('#log > .notice.fa-failed').cloneNode(true); \
             for (const x of c.querySelectorAll('button, .thought')) x.remove(); \
             for (const x of c.querySelectorAll('pre')) x.before(' '); \
             return c.textContent.replace(/\\s+/g, ' ').trim();",
        )?;
        let why = why.as_str().unwrap_or_default().to_string();
        assert!(
            // (A fresh account folder: Claude Code opens on its sign-in by itself, nothing
            // to type in it.)
            why.contains("CLAUDE_CONFIG_DIR=")
                && !why.contains("/login")
                && why.contains(w.opens_sign_in),
            "the notice has the command to run: {why}"
        );
        assert_eq!(text_of(d, "chat", "#fa-alert")?, why);
        // Its row says that it did not start and why, to a reader too, and offers nothing to
        // go on with.
        let line = text_in(
            d,
            "shell",
            "#root .inbox .list > .it .l3",
            sh(w.lang, "Başlamadı"),
        )?;
        assert_eq!(line, sh(w.lang, "Başlamadı · giriş gerekli"));
        assert_eq!(
            d.shell(&format!(
                "const r = document.querySelector('#root .inbox .list > .it'); \
                 return [r.getAttribute('aria-label').includes({}), \
                   !!r.querySelector('.onward')];",
                json!(sh(w.lang, "Başlamadı · giriş gerekli"))
            ))?,
            json!([true, false])
        );
        // A chat that never began offers nothing to go on with or to start again: only the
        // notice, and the message box.
        assert_eq!(
            d.chat(
                "return [!!document.querySelector('#log > .tail.outcome'), \
                 !!document.querySelector('#bar .pill.restart'), \
                 !!document.getElementById('input')];"
            )?,
            json!([false, false, true])
        );

        // The new agent dialog says the same of a fresh folder: nothing to type.
        let line = dialog_sign_in(d, w.lang)?;
        assert!(
            line.contains(w.opens_sign_in) && !line.contains("/login"),
            "{line}"
        );

        // The folder has been seen by Claude Code (run with it once, not signed in): the next
        // try's notice says to type /login once it is open, and so does the dialog.
        std::fs::write(
            s.home().join("accounts/claude/.claude.json"),
            r#"{"hasCompletedOnboarding": true}"#,
        )
        .unwrap();
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        d.chat("document.getElementById('input').focus(); return true;")?;
        assert_eq!(d.chat(&press("Enter", "Enter", ""))?, true);
        d.call(
            "island.wait_for",
            json!({"island": "chat", "selector": "#log",
                "until": "const n = [...document.querySelectorAll('#log > .notice.fa-failed')].pop(); \
                  return n && n.textContent.includes('/login') ? n.textContent : null;",
                "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("the notice of a seen folder does not say /login: {e}"))?;
        // The owner comes back from the terminal to the window: the accounts are read again,
        // and the dialog says what they say now (it shows the last list read).
        let t = d.last_seq()?;
        d.call("window.activated", json!({}))?;
        event(d, "accounts_read", t)?;
        let line = dialog_sign_in(d, w.lang)?;
        assert!(line.contains("/login"), "{line}");
        Ok(())
    });
}
