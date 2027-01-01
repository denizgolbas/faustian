//! The shell's chat list, driven as a person would (test driver, `t01-driver`, as in
//! `tests/focus.rs`; the app hidden, the real hub and faustiand's stand-in agent), through the
//! shell pane (`fa-shell-pane`, run by `fa-shell-live`): a chat with the defaults, a second one
//! from the shell's "+ Yeni ajan" dialog, then
//! - the buttons the app has nothing behind yet are there but not shown;
//! - a click on the first one's row shows it again (its island opens anew);
//! - the row's X closes it (`chat.close`): it leaves the list, and Sohbet 2, still open, is shown
//!   in its place (as v2 does);
//! - the row menu's "Yeniden adlandır" (the app's, `assets/shell/rowmenu.js`) renames Sohbet 2:
//!   first to Sohbet 1's name, which the hub refuses (the box stays open and says why, as an
//!   alert), then to a free one, and the box closes;
//! - the history (the clock) has the closed chat, and a double click opens it again
//!   (`chat.resume`);
//! - the row menu's "Sil", after v2's question, deletes both (`chat.forget`): the list is empty.

#![cfg(target_os = "macos")]

mod common;
#[path = "keys/driven.rs"]
#[allow(dead_code)] // `press` is the keyboard tests'
mod driven;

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

/// The list row whose name is `name`, as a script expression.
fn row(name: &str) -> String {
    format!(
        "[...document.querySelectorAll('#root .ajan .list .it')]\
         .find(r => (r.querySelector('.nm') || {{}}).textContent === {})",
        json!(name)
    )
}

/// Buttons hidden by `assets/shell/app.css` ("Kodda aç"; "Devret" while one account is signed
/// in, as here): how many there are and how many are shown.
const HIDDEN_JS: &str = "const all = [...document.querySelectorAll(\
     '#root .ajan .chead > .row:first-child > button.sm')]; \
     return [all.length, all.filter(e => e.offsetParent !== null).length];";

#[test]
fn a_row_shows_its_chat_and_its_x_closes_it() {
    not_on_the_desk!();
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    drv.write_auth_file().unwrap();
    // The stand-in agent needs no sign-in; the dialog asks `accounts.list`, which reads it.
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

    let run = || -> Result<(), String> {
        let (c, _, _) = listener.accept(&drv, Duration::from_secs(30))?;
        let call = |m: &str, p: Value| c.call(m, p, CALL).map_err(|f| format!("{m}: {f:?}"));
        let in_shell = |js: String| call("island.eval", json!({"island": "shell", "js": js}));
        let last_seq = || -> Result<u64, String> {
            Ok(call("events", json!({}))?
                .as_array()
                .and_then(|e| e.last())
                .and_then(|e| e["seq"].as_u64())
                .unwrap_or(0))
        };
        let event = |name: &str, after: u64| {
            call(
                "wait_for",
                json!({"cond": {"event": name, "after": after}, "timeout_ms": 20000}),
            )
        };
        let listed = |text: &str| {
            call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .list", "text": text,
                    "timeout_ms": 10000}),
            )
        };

        // `chat_hidden` after `after`; if it does not come, what the shell shows then (a
        // question v2 asked instead, the row's state).
        let hidden_after = |after: u64| {
            event("chat_hidden", after).map_err(|e| {
                let page = in_shell(
                    "const d = document.querySelector('.st-dialog'); \
                     const l = document.querySelector('#root .ajan .list'); \
                     return { dialog: d ? d.textContent : null, list: l ? l.textContent : null };"
                        .into(),
                );
                format!("{e}; the shell then: {page:?}")
            })
        };
        let ready = event("hub_ready", 0)?;
        event("ready", 0)?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();

        // Sohbet 1, with the defaults.
        let before = last_seq()?;
        call("chat.start", json!({"account": account}))?;
        let first = event("chat_ready", before)?["event"]["data"]["chat"]
            .as_str()
            .ok_or("chat_ready names no chat")?
            .to_string();
        listed("Sohbet 1")?;
        // With a chat open the top bar keeps the app's name; it has no account buttons.
        let found = call("query", json!({"test_id": "app.label.title"}))?;
        assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
        let found = call(
            "query",
            json!({"test_id": format!("app.button.account-{account}")}),
        )?;
        assert_eq!(found, json!([]), "an account button in the top bar");

        // The right panel, with a chat shown: design/'s sections, here only "Değişen dosyalar"
        // (no subagent yet) with its quiet line, no tabs, no editor preview, and file
        // rows that take no click (no editor to open them in). Where it is goes by the width,
        // as v2 drew it: beside the chat from 1120 px, a row of its own under the chat below
        // that. The window opens 1280 wide where the screen has room (a runner's 1024 × 768
        // has not), so both are seen: as it opened, then 1000 × 640, which any screen holds.
        let side = || {
            in_shell(
                "const p = document.querySelector('#root .ajan .ctxp'); \
                 const shown = (e) => !!e && getComputedStyle(e).display !== 'none'; \
                 const tabs = [...p.querySelectorAll('.fa-sec h3')].filter(shown).map(h => h.textContent) \
                   .concat([...p.querySelectorAll('.aj-tabs > a')].filter(shown).map(a => a.textContent)); \
                 const c = document.querySelector('#root .ajan .panel.chat').getBoundingClientRect(); \
                 const b = p.getBoundingClientRect(); \
                 return [getComputedStyle(p).display, tabs, shown(p.querySelector('.pvslot')), \
                   p.querySelector('.pane .empty')?.textContent ?? null, \
                   Math.round(b.left - c.right), Math.round(b.top - c.bottom), innerWidth];"
                    .into(),
            )
        };
        let placed = |side: &Value| {
            assert_ne!(side[0], "none", "the right panel: {side}");
            assert_eq!(side[1], json!(["Değişen dosyalar"]), "{side}");
            assert_eq!(side[2], false, "the editor preview's slot: {side}");
            assert_eq!(side[3], "Bu sohbette değişen dosya yok.", "{side}");
            let gap = |i: usize| side[i].as_i64().is_some_and(|gap| gap >= 0);
            if side[6].as_f64().is_some_and(|w| w > 1120.0) {
                assert!(gap(4), "the panel is beside the chat: {side}");
            } else {
                assert!(gap(5), "the panel is under the chat: {side}");
            }
        };
        let wide = side()?;
        placed(&wide);
        let was = call("window.place", json!({}))?;
        call("window.resize", json!({"w": 1000.0, "h": 640.0}))?;
        // A resize changes no element, so nothing the page observes says when it is laid out
        // anew: its width is read again until it is the new one.
        for _ in 0..500 {
            let w = in_shell("return innerWidth;".into())?;
            if w.as_f64().is_some_and(|w| w <= 1000.0) {
                break;
            }
        }
        let narrow = side()?;
        assert!(narrow[6].as_f64().is_some_and(|w| w <= 1000.0), "{narrow}");
        placed(&narrow);
        call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;

        // Sohbet 2 from the shell's dialog; it is shown when it starts. (Its button is waited for:
        // the list's column draws it in its own time.)
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root",
                "until": "return [...document.querySelectorAll('#root button')]\
                    .some(b => b.textContent.includes('Yeni ajan')) || null;",
                "timeout_ms": 20000}),
        )?;
        let before = last_seq()?;
        let pressed = in_shell(
            "const b = [...document.querySelectorAll('#root button')]\
               .find(b => b.textContent.includes('Yeni ajan')); \
             if (!b) return 'none'; b.click(); return 'pressed';"
                .into(),
        )?;
        assert_eq!(pressed, "pressed");
        event("new_agent_dialog", before)?;
        // The dialog shows only what the app can do: the folder picker, adding files (the
        // window's file picker) and earlier chats, no saved jobs yet.
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .foot", "text": "Başlat",
                "timeout_ms": 10000}),
        )?;
        let shown = in_shell(
            "return [...document.querySelectorAll('.na-modal button')]\
               .filter(b => b.offsetParent !== null).map(b => b.textContent.trim());"
                .into(),
        )?;
        let shown: Vec<String> = serde_json::from_value(shown).map_err(|e| e.to_string())?;
        assert!(
            !shown.iter().any(|b| b.contains("İş olarak kaydet")),
            "İş olarak kaydet is shown: {shown:?}"
        );
        // The folder picker is in "Proje"'s list.
        let picker = in_shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal .na-proj .menu button')]\
               .some(b => b.textContent.includes('Klasör seç')); \
             document.querySelector('.na-modal .na-proj > button').click(); return b;"
                .into(),
        )?;
        assert_eq!(picker, true, "{shown:?}");
        assert!(
            shown.iter().any(|b| b.contains("Dosya ya da görsel ekle")),
            "{shown:?}"
        );
        // The "Ekip" switch is shown (a chat started with it gets its team: tests/drive.rs and
        // tests/tour.rs); an empty "Ajanın adı:" is not.
        let unwired = in_shell(
            "return [...document.querySelectorAll('.na-modal .opts > .k, .na-modal .opts > .team, \
               .na-modal .foot .nm')]\
               .filter(e => e.offsetParent !== null).map(e => e.textContent.trim())\
               .filter(t => /Ekip|aynı işteymiş gibi|Ajanın adı/.test(t));"
                .into(),
        )?;
        let unwired: Vec<String> = serde_json::from_value(unwired).map_err(|e| e.to_string())?;
        assert!(
            unwired.iter().any(|t| t == "Ekip")
                && unwired.iter().any(|t| t.contains("aynı işteymiş gibi")),
            "the Ekip switch is not shown: {unwired:?}"
        );
        assert!(
            !unwired.iter().any(|t| t.contains("Ajanın adı")),
            "an empty name is shown: {unwired:?}"
        );
        assert!(
            shown.iter().any(|b| b.contains("Şuradan devam")),
            "{shown:?}"
        );
        assert!(shown.iter().any(|b| b.starts_with("Başlat")), "{shown:?}");
        let started = in_shell(
            "const ta = document.querySelector('textarea.txt'); \
             const go = [...document.querySelectorAll('button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'ikinci'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); return 'started';"
                .into(),
        )?;
        assert_eq!(started, "started");
        let second = event("chat_ready", before)?["event"]["data"]["chat"]
            .as_str()
            .ok_or("chat_ready names no chat")?
            .to_string();
        assert_ne!(second, first);
        listed("Sohbet 2")?;

        // What has nothing behind it yet (or no other account to go to) is drawn by v2 but not
        // shown.
        let hidden = in_shell(HIDDEN_JS.into())?;
        assert!(hidden[0].as_u64().unwrap_or(0) >= 2, "{hidden}");
        assert_eq!(hidden[1], 0, "dead buttons are shown: {hidden}");

        // 900 × 640: the rail is a row above the chat; its list still has room for its rows
        // under "Yeni ajan", the search and the places, and the use at its foot is under them:
        // each row is seen whole and a click at its middle lands on it.
        let was = call("window.place", json!({}))?;
        call("window.resize", json!({"w": 900.0, "h": 640.0}))?;
        // The page has the width, and has drawn its rail for it: the narrow rail is the body's
        // class, which the page sets as `matchMedia` says the width changed (shell/rail.css),
        // a moment after `innerWidth` is the new one.
        for _ in 0..500 {
            let w = in_shell(
                "return document.body.classList.contains('fa-narrowrail') ? innerWidth : null;"
                    .into(),
            )?;
            if w.as_f64().is_some_and(|w| w <= 900.0) {
                break;
            }
        }
        let rail = in_shell(
            "const l = document.querySelector('#root .ajan .inbox .list').getBoundingClientRect(); \
             const f = document.querySelector('#root .ajan .inbox .fa-rail-foot').getBoundingClientRect(); \
             return [innerWidth, Math.round(f.top - l.bottom), \
               [...document.querySelectorAll('#root .ajan .inbox .list .it')].map(r => { \
                 const b = r.getBoundingClientRect(); \
                 const at = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); \
                 return [r.querySelector('.nm').textContent, b.top >= l.top && b.bottom <= l.bottom, \
                   !!at && at.closest('.it') === r]; })];"
                .into(),
        )?;
        assert!(rail[0].as_f64().is_some_and(|w| w <= 900.0), "{rail}");
        assert!(
            rail[1].as_i64().is_some_and(|gap| gap >= 0),
            "the foot is over the list: {rail}"
        );
        assert_eq!(
            rail[2],
            json!([["Sohbet 2", true, true], ["Sohbet 1", true, true]]),
            "{rail}"
        );
        call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;

        // A click on Sohbet 1's row shows it again.
        let before = last_seq()?;
        let clicked = in_shell(format!(
            "const r = {}; if (!r) return 'none'; r.click(); return 'clicked';",
            row("Sohbet 1")
        ))?;
        assert_eq!(clicked, "clicked");
        let shown = event("chat_ready", before)?;
        assert_eq!(shown["event"]["data"]["chat"], first.as_str(), "{shown}");

        // Its X closes it: the hub took `chat.close`, and Sohbet 2, the open one left, is shown in
        // its place (v2's shell shows the newest one left). Once its agent is up: X on one still
        // starting asks "Durdur ve kapat" first (v2's `atWork`).
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it.on:not(:has(.l3 .dot.run)) .nm",
                "text": "Sohbet 1", "timeout_ms": 20000}),
        )?;
        let before = last_seq()?;
        let closed = in_shell(format!(
            "const r = {}; const x = r && r.querySelector('button.x'); \
             if (!x) return 'none'; x.click(); return 'closed';",
            row("Sohbet 1")
        ))?;
        assert_eq!(closed, "closed");
        let next = event("chat_ready", before)?;
        assert_eq!(next["event"]["data"]["chat"], second.as_str(), "{next}");
        call(
            "island.wait_for",
            json!({"island": "chat", "selector": "#log", "text": "echo: ikinci",
                "timeout_ms": 20000}),
        )?;
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it.on .nm",
                "text": "Sohbet 2", "timeout_ms": 10000}),
        )?;

        // The row menu, opened as a right click would; the app's options are in it.
        let menu = |name: &str| -> Result<(), String> {
            let opened = in_shell(format!(
                "const r = {}; if (!r) return 'none'; const b = r.getBoundingClientRect(); \
                 r.dispatchEvent(new MouseEvent('contextmenu', {{ bubbles: true, cancelable: true, \
                   clientX: b.left + 20, clientY: b.top + 10 }})); return 'opened';",
                row(name)
            ))?;
            assert_eq!(opened, "opened", "no row {name}");
            call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .rowmenu", "text": "Sil",
                    "timeout_ms": 10000}),
            )?;
            Ok(())
        };
        let choose = |text: &str| -> Result<(), String> {
            let chosen = in_shell(format!(
                "const o = [...document.querySelectorAll('#root .ajan .rowmenu .o')]\
                   .find(o => o.textContent === {}); if (!o) return 'none'; o.click(); return 'chosen';",
                json!(text)
            ))?;
            assert_eq!(chosen, "chosen", "no menu option {text}");
            Ok(())
        };
        // With `FAUSTIAN_LOOK_DIR` set (as in `tests/look.rs`): a picture of the shell page.
        let look_dir = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
        let look = |file: &str| -> Result<(), String> {
            if let Some(dir) = &look_dir {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                call(
                    "island.snapshot",
                    json!({"island": "shell", "path": dir.join(file), "timeout_ms": 20000}),
                )?;
            }
            Ok(())
        };

        // Rename Sohbet 2: Sohbet 1's name is refused, said in the box; a free one is taken.
        menu("Sohbet 2")?;
        choose("Yeniden adlandır")?;
        look("3-rename.png")?;
        let save = |name: &str| -> Result<(), String> {
            let saved = in_shell(format!(
                "const i = document.querySelector('.fa-rename input'); \
                 const go = [...document.querySelectorAll('.fa-rename button')]\
                   .find(b => b.textContent === 'Kaydet'); \
                 if (!i || !go) return 'none'; i.value = {}; go.click(); return 'saved';",
                json!(name)
            ))?;
            assert_eq!(saved, "saved");
            Ok(())
        };
        save("Sohbet 1")?;
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".fa-rename .fa-why[role=alert]",
                "text": "Sohbet 1", "timeout_ms": 10000}),
        )?;
        let why = in_shell(
            "return JSON.stringify({ why: document.querySelector('.fa-rename .fa-why').textContent, \
               input: document.activeElement && document.activeElement.value, \
               save: [...document.querySelectorAll('.fa-rename button')].find(b => b.textContent === 'Kaydet').disabled });"
                .into(),
        )?;
        let why: Value =
            serde_json::from_str(why.as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
        assert!(
            !why["why"].as_str().unwrap_or("").starts_with("chat.rename"),
            "the hub's words, not the op's name: {why}"
        );
        assert_eq!(
            why["input"], "Sohbet 1",
            "the name is there to change: {why}"
        );
        assert_eq!(why["save"], false, "it can be saved again: {why}");
        look("3-rename-refused.png")?;
        save("ikinci iş")?;
        listed("ikinci iş")?;
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body:not(:has(.fa-rename))", "timeout_ms": 10000}),
        )?;

        // The history has the closed Sohbet 1; a double click opens it again.
        let opened = in_shell(
            "const b = document.querySelector('#root .ajan button.fa-place[data-route=\"history\"]'); \
             if (!b) return 'none'; b.click(); return 'opened';"
                .into(),
        )?;
        assert_eq!(opened, "opened", "no history button");
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .hs-list .items", "text": "Sohbet 1",
                "timeout_ms": 10000}),
        )?;
        // A click shows the chat's card: only its own way back is shown, not the hand-over (no
        // other account here) or "İş olarak kaydet", which has nothing behind it yet.
        let picked = in_shell(
            "const h = [...document.querySelectorAll('#root .hs-list .items .hc')]\
               .find(h => h.textContent.includes('Sohbet 1')); if (!h) return 'none'; \
             h.click(); return 'picked';"
                .into(),
        )?;
        assert_eq!(picked, "picked");
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .hs .acts", "text": "devam et",
                "timeout_ms": 10000}),
        )?;
        let shown = in_shell(
            "return [...document.querySelectorAll('#root .hs .acts > button, #root .hs .end > .aj-note')]\
               .filter(e => e.offsetParent !== null).map(e => e.textContent);"
                .into(),
        )?;
        assert_eq!(shown, json!(["Kaldığı yerden devam et"]), "{shown}");
        // Its first message keeps its line breaks and scrolls when long, not cut off.
        let first_box = in_shell(
            "const f = document.querySelector('#root .ajanlar.hs .first'); \
             const c = f && getComputedStyle(f); \
             return c ? [c.whiteSpace, c.overflowY] : null;"
                .into(),
        )?;
        assert_eq!(first_box, json!(["pre-wrap", "auto"]), "{first_box}");
        look("5-history.png")?;
        let before = last_seq()?;
        let resumed = in_shell(
            "const h = [...document.querySelectorAll('#root .hs-list .items .hc')]\
               .find(h => h.textContent.includes('Sohbet 1')); if (!h) return 'none'; \
             h.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })); return 'resumed';"
                .into(),
        )?;
        assert_eq!(resumed, "resumed");
        let back = event("chat_ready", before)?;
        assert_eq!(back["event"]["data"]["chat"], first.as_str(), "{back}");
        listed("Sohbet 1")?;

        // Delete it, then Sohbet 1 (shown: its island goes): v2's question, then the hub forgets.
        for name in ["ikinci iş", "Sohbet 1"] {
            menu(name)?;
            let before = last_seq()?;
            choose("Sil")?;
            if name == "Sohbet 1" {
                look("4-forget.png")?;
            }
            let yes = in_shell(
                "const y = document.querySelector('.st-dialog .btn.danger'); \
                 if (!y) return 'none'; y.click(); return 'yes';"
                    .into(),
            )?;
            assert_eq!(yes, "yes", "no question before deleting {name}");
            if name == "Sohbet 1" {
                let hidden = hidden_after(before)?;
                assert_eq!(hidden["event"]["data"]["chat"], first.as_str(), "{hidden}");
            }
        }
        listed("Henüz sohbet yok")?;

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

/// On macOS the top bar is the window's title bar: the app's name comes after the room the
/// window's buttons take at its left. Elsewhere the system's title bar stays, and the name is
/// at the bar's left edge.
#[test]
fn the_top_bar_leaves_the_window_buttons_room_on_macos() {
    driven::driven(|d| {
        let title = d.call("query", json!({"test_id": "app.label.title"}))?;
        let x = title[0]["bounds"][0]
            .as_f64()
            .ok_or(format!("no title: {title}"))?;
        if cfg!(target_os = "macos") {
            assert!(x >= 78.0, "the name at {x}, under the window's buttons");
        } else {
            assert!(x < 30.0, "the name at {x}");
        }
        Ok(())
    });
}

/// The top bar says the shown chat's project and its branch (the design's title bar): before a
/// chat the app's name; a chat in the home folder, a git folder on "deneme", says "Ev klasörü"
/// and "deneme".
#[test]
fn the_top_bar_says_the_shown_chats_project_and_branch() {
    let s = Scratch::new();
    s.sign_in("claude");
    let git = s.user().join(".git");
    std::fs::create_dir_all(&git).unwrap();
    std::fs::write(git.join("HEAD"), "ref: refs/heads/deneme\n").unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    driven::driven_with(&s, &drv, None, &[], "quit", |d| {
        let text = |id: &str| -> Result<Value, String> {
            Ok(d.call("query", json!({"test_id": id}))?[0]["text"].clone())
        };
        d.call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": driven::WAIT_MS}),
        )?;
        assert_eq!(text("app.label.title")?, "Faustian");
        assert_eq!(
            text("app.label.branch")?,
            Value::Null,
            "a branch with no chat"
        );
        d.start_chat()?;
        d.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.title", "text": "Ev klasörü"},
                "timeout_ms": driven::WAIT_MS}),
        )?;
        d.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.branch", "text": "deneme"},
                "timeout_ms": driven::WAIT_MS}),
        )?;
        Ok(())
    });
}

/// With a chat open, the top bar has no account buttons (design/'s title bar has none: a new
/// agent is the rail's "+ Yeni ajan"); ⌘J starts another chat with the defaults, which is
/// shown.
#[test]
fn the_top_bar_starts_a_chat_while_one_is_open() {
    driven::driven(|d| {
        d.start_chat()?;
        let title = d.call("query", json!({"test_id": "app.label.title"}))?;
        assert_eq!(title.as_array().map(Vec::len), Some(1), "{title}");
        let tree = d.call("tree", json!({}))?;
        let buttons: Vec<&str> = tree["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n["test_id"].as_str())
            .filter(|id| id.starts_with("app.button.account-"))
            .collect();
        assert!(
            buttons.is_empty(),
            "account buttons in the top bar: {buttons:?}"
        );
        let t = d.last_seq()?;
        d.key(if cfg!(target_os = "macos") {
            "cmd-j"
        } else {
            "ctrl-j"
        })?;
        d.event("chat_started", t)?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list", "text": "Sohbet 2",
                "timeout_ms": 20000}),
        )?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it.on .nm", "text": "Sohbet 2",
                "timeout_ms": 20000}),
        )?;
        Ok(())
    });
}

/// A call on a chat the hub refuses (here closing one it does not have) is said in the shell
/// page, read out: an alert line with what did not happen, in the page's words, then the hub's;
/// the op's name is not shown, and "Kapat" takes the line away.
#[test]
fn a_refused_call_is_said_in_the_page_without_the_ops_name() {
    driven::driven_in(Some("tr_TR.UTF-8"), true, |d| {
        d.event("ready", 0)?;
        let after = d.last_seq()?;
        d.shell(
            "window.faustianShell.post({ type: 'areaMsg', area: 'ajanlar', \
               msg: { op: 'close', chat: 'hub:999' } }); return 1;",
        )?;
        d.event("chat_call", after)?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".fa-notice[role=alert]",
                "text": "Sohbet kapanmadı: ", "timeout_ms": 10000}),
        )?;
        let text = d.shell("return document.querySelector('.fa-notice span').textContent;")?;
        let text = text.as_str().unwrap_or("");
        assert!(!text.contains("chat.close"), "no op name: {text}");
        assert!(
            text.len() > "Sohbet kapanmadı: ".len(),
            "the hub's words follow: {text}"
        );
        d.shell(
            "[...document.querySelectorAll('.fa-notice button')]\
               .find((b) => b.textContent === 'Kapat').click(); return 1;",
        )?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body:not(:has(.fa-notice))", "timeout_ms": 10000}),
        )?;
        Ok(())
    });
}
