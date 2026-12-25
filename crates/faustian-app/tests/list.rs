//! The shell's chat list, driven as a person would (test driver, `t01-driver`, as in
//! `tests/focus.rs`; the app hidden, the real hub and faustiand's stand-in agent): a chat from
//! the top bar, a second one from the shell's "+ Yeni ajan" dialog, then
//! - a click on the first one's row shows it again (its island opens anew);
//! - the buttons the app has nothing behind yet are there but not shown;
//! - the row's X closes the chat: `chat.close`, the middle column empties and the row says
//!   "Uyuyor";
//! - the row menu's "Yeniden adlandır" (the app's, `assets/shell/rowmenu.js`) renames Chat 2
//!   (`chat.rename`), and its "Sil", after v2's question, deletes it (`chat.forget`); the
//!   sleeping Chat 1 too, and the list is empty.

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

/// The list row whose name is `name`, as a script expression.
fn row(name: &str) -> String {
    format!(
        "[...document.querySelectorAll('#root .ajan .list .it')]\
         .find(r => (r.querySelector('.nm') || {{}}).textContent === {})",
        json!(name)
    )
}

/// Buttons hidden by `assets/shell/app.css`: how many there are and how many are shown.
const HIDDEN_JS: &str = "const all = [...document.querySelectorAll(\
     '#root .ajan .chead > .row:first-child > button.sm, #root .ajan .hflags, \
      #root .ajan .it > button.star, #root .ajan button.iconbtn')]; \
     return [all.length, all.filter(e => e.offsetParent !== null).length];";

#[test]
fn a_row_shows_its_chat_and_its_x_closes_it() {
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

        let ready = event("hub_ready", 0)?;
        event("ready", 0)?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let button = format!("app.button.account-{account}");
        call(
            "wait_for",
            json!({"cond": {"test_id": button, "exists": true}, "timeout_ms": 10000}),
        )?;

        // Chat 1 from the top bar.
        let before = last_seq()?;
        call("click", json!({"test_id": button}))?;
        let first = event("chat_ready", before)?["event"]["data"]["chat"]
            .as_str()
            .ok_or("chat_ready names no chat")?
            .to_string();
        listed("Chat 1")?;

        // Chat 2 from the shell's dialog; it is shown when it starts.
        let before = last_seq()?;
        let pressed = in_shell(
            "const b = [...document.querySelectorAll('#root button')]\
               .find(b => b.textContent.includes('Yeni ajan')); \
             if (!b) return 'none'; b.click(); return 'pressed';"
                .into(),
        )?;
        assert_eq!(pressed, "pressed");
        event("new_agent_dialog", before)?;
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
        listed("Chat 2")?;

        // What has nothing behind it yet is drawn by v2 but not shown.
        let hidden = in_shell(HIDDEN_JS.into())?;
        assert!(hidden[0].as_u64().unwrap_or(0) >= 3, "{hidden}");
        assert_eq!(hidden[1], 0, "dead buttons are shown: {hidden}");

        // A click on Chat 1's row shows it again.
        let before = last_seq()?;
        let clicked = in_shell(format!(
            "const r = {}; if (!r) return 'none'; r.click(); return 'clicked';",
            row("Chat 1")
        ))?;
        assert_eq!(clicked, "clicked");
        let shown = event("chat_ready", before)?;
        assert_eq!(shown["event"]["data"]["chat"], first.as_str(), "{shown}");

        // Its X closes it: the hub took `chat.close`, the island went, the row sleeps.
        let before = last_seq()?;
        let closed = in_shell(format!(
            "const r = {}; const x = r && r.querySelector('button.x'); \
             if (!x) return 'none'; x.click(); return 'closed';",
            row("Chat 1")
        ))?;
        assert_eq!(closed, "closed");
        let called = event("chat_call", before)?;
        let data = &called["event"]["data"];
        assert_eq!(
            (&data["method"], &data["chat"], &data["error"]),
            (&json!("chat.close"), &json!(first), &Value::Null),
            "{called}"
        );
        listed("Uyuyor")?;
        let gone = call("island.eval", json!({"island": "chat", "js": "return 1;"}));
        assert!(gone.is_err(), "the closed chat's island is still there");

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
        let call_done = |method: &str, after: u64| -> Result<(), String> {
            let called = event("chat_call", after)?;
            let data = &called["event"]["data"];
            assert_eq!(
                (&data["method"], &data["error"]),
                (&json!(method), &Value::Null),
                "{called}"
            );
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

        // Rename Chat 2.
        menu("Chat 2")?;
        let before = last_seq()?;
        choose("Yeniden adlandır")?;
        look("3-rename.png")?;
        let saved = in_shell(
            "const i = document.querySelector('.fa-rename input'); \
             const go = [...document.querySelectorAll('.fa-rename button')]\
               .find(b => b.textContent === 'Kaydet'); \
             if (!i || !go) return 'none'; i.value = 'ikinci iş'; go.click(); return 'saved';"
                .into(),
        )?;
        assert_eq!(saved, "saved");
        call_done("chat.rename", before)?;
        listed("ikinci iş")?;

        // Delete it, then the sleeping Chat 1: v2's question, then the hub forgets each.
        for name in ["ikinci iş", "Chat 1"] {
            menu(name)?;
            let before = last_seq()?;
            choose("Sil")?;
            if name == "Chat 1" {
                look("4-forget.png")?;
            }
            let yes = in_shell(
                "const y = document.querySelector('.st-dialog .btn.danger'); \
                 if (!y) return 'none'; y.click(); return 'yes';"
                    .into(),
            )?;
            assert_eq!(yes, "yes", "no question before deleting {name}");
            call_done("chat.forget", before)?;
        }
        listed("Açık sohbet yok")?;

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
