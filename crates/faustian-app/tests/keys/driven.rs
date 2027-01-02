//! The app, hidden, with the test driver connected: what `tests/focus.rs` and `tests/a11y.rs`
//! share. The app runs against the real hub and faustiand's stand-in agent, in a scratch home.

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    time::Duration,
};

use serde_json::{Value, json};
use t01_driver::client::{self, Listener};

use crate::common::Scratch;

const ACP: &str = env!("CARGO_BIN_EXE_faustian-app-acp-stub");
/// Every wait below is for an event or a state of a page, never for time to pass. These are
/// only how long a wait may last before the test gives up; long, because the machine may be
/// very busy (other agents build and test on it), and a met condition returns at once.
pub const WAIT_MS: u64 = 90_000;
const CALL: Duration = Duration::from_secs(120);

/// The app, hidden, with the test driver connected.
pub struct Driven<'a> {
    pub c: &'a client::Client,
}

impl Driven<'_> {
    /// A driver call; one to a chat's page (named, or the one in front) or a pane's once the
    /// window draws it ([`Driven::shown`]).
    pub fn call(&self, m: &str, p: Value) -> Result<Value, String> {
        let page = matches!(
            m,
            "island.wait_for" | "island.eval" | "island.click" | "island.type" | "island.query"
        );
        let name = p["island"].as_str().unwrap_or("chat");
        if !(page && (name == "chat" || name.starts_with("side"))) {
            return self.raw(m, p);
        }
        // Answered "hidden" all the same (the shell's next layout took its place away for a
        // moment), it is asked again once the island is drawn: the driver ran nothing then.
        let name = name.to_string();
        loop {
            self.shown(&name)?;
            match self.c.call(m, p.clone(), CALL) {
                Err(f) if f.code == "hidden" => {}
                done => return done.map_err(|f| self.said(m, &p, &f)),
            }
        }
    }

    /// A driver call as it is.
    pub fn raw(&self, m: &str, p: Value) -> Result<Value, String> {
        self.c
            .call(m, p.clone(), CALL)
            .map_err(|f| self.said(m, &p, &f))
    }

    /// The failure of call `m` with `p`, in words.
    fn said(&self, m: &str, p: &Value, f: &t01_driver::proto::Fail) -> String {
        // A click or typing that waited for its element to come into view and timed out:
        // where the element was, and the page's size, when it was last seen out of view.
        let unseen = if matches!(m, "island.click" | "island.type") {
            self.c
                .call(
                    "island.eval",
                    json!({"island": p["island"], "js": "return window.__faUnseen || null;"}),
                    CALL,
                )
                .map_or_else(|_| String::new(), |v| format!(" (last out of view: {v})"))
        } else {
            String::new()
        };
        format!("{m}: {f:?}{unseen}")
    }

    pub fn last_seq(&self) -> Result<u64, String> {
        Ok(self
            .call("events", json!({}))?
            .as_array()
            .and_then(|e| e.last())
            .and_then(|e| e["seq"].as_u64())
            .unwrap_or(0))
    }

    /// Runs a function body in the shell page.
    pub fn shell(&self, js: &str) -> Result<Value, String> {
        self.call("island.eval", json!({"island": "shell", "js": js}))
    }

    /// Runs a function body in the chat page.
    pub fn chat(&self, js: &str) -> Result<Value, String> {
        self.call("island.eval", json!({"island": "chat", "js": js}))
    }

    /// Once `island` is drawn: the driver answers a call to one that is not at once ("hidden"),
    /// and the window draws it a moment later (a chat shown again after another place of the
    /// rail, or just started). An error when it stays hidden.
    pub fn shown(&self, island: &str) -> Result<(), String> {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < until {
            if self.raw("island.hidden", json!({"island": island}))? != true {
                return Ok(());
            }
        }
        Err(format!("the {island} island stays hidden (20 s)"))
    }

    /// Waits for an element of `island`'s page.
    pub fn there(&self, island: &str, selector: &str) -> Result<Value, String> {
        self.call(
            "island.wait_for",
            json!({"island": island, "selector": selector, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for {selector} in the {island} page: {e}"))
    }

    /// Waits for an event after `after`; its sequence number.
    pub fn event(&self, name: &str, after: u64) -> Result<u64, String> {
        let e = self
            .call(
                "wait_for",
                json!({"cond": {"event": name, "after": after}, "timeout_ms": WAIT_MS}),
            )
            .map_err(|e| format!("waiting for the event {name}: {e}"))?;
        e["event"]["seq"]
            .as_u64()
            .ok_or(format!("{name} with no seq"))
    }

    /// Waits until the keyboard's owner is `want`; other owners on the way are passed over.
    pub fn owner(&self, mut after: u64, want: &str) -> Result<u64, String> {
        loop {
            let e = self
                .call(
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
    }

    /// A key at a stop of the top bar, as GPUI dispatches a typed one (`tab`, `enter`); whether
    /// something took it. A page's keys are pressed in the page ([`press`]).
    pub fn key(&self, keys: &str) -> Result<Value, String> {
        Ok(self.call("key", json!({"keys": keys}))?["taken"].clone())
    }

    /// Starts a chat from the top bar and waits until its composer has the keyboard.
    pub fn start_chat(&self) -> Result<u64, String> {
        let ready = self.call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": WAIT_MS}),
        )?;
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let t = self.last_seq()?;
        self.call("chat.start", json!({"account": account}))?;
        self.event("chat_ready", t)?;
        let t = self.owner(t, "chat")?;
        self.there("shell", "#root .inbox .list > .it.on")?;
        Ok(t)
    }
}

impl Driven<'_> {
    /// Presses the list's "+ Yeni ajan" ("New agent") once the page has drawn it, as a user
    /// does with the keyboard (focused, then Enter: a click), and waits for its dialog; the
    /// events' count before the press. The list's column draws the button a moment after the
    /// window is ready, later on a loaded machine.
    pub fn new_agent(&self) -> Result<u64, String> {
        self.press_new_agent("b.focus(); ")
    }

    /// [`Self::new_agent`] with the mouse: the button is clicked and does not take focus (as
    /// WebKit does with a pressed button).
    pub fn new_agent_clicked(&self) -> Result<u64, String> {
        self.press_new_agent("")
    }

    fn press_new_agent(&self, before: &str) -> Result<u64, String> {
        const FIND: &str = "[...document.querySelectorAll('#root .inbox button')]\
                            .find((x) => /Yeni ajan|New agent/.test(x.textContent))";
        self.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root",
                "until": format!("return {FIND} ? true : null;"), "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("no \"Yeni ajan\" drawn: {e}"))?;
        let t = self.last_seq()?;
        let js = format!(
            "const b = {FIND}; if (!b) return 'none'; {before}b.click(); return 'pressed';"
        );
        let pressed = self.shell(&js)?;
        if pressed != "pressed" {
            return Err(format!(
                "\"Yeni ajan\" went before it was pressed: {pressed}"
            ));
        }
        self.event("new_agent_dialog", t)?;
        Ok(t)
    }

    /// A chat that said something and was closed, then the history view opened from the
    /// rail's "Geçmiş" (a click is the browser's Enter on a focused button): the view
    /// shows that chat's card.
    pub fn open_history(&self) -> Result<(), String> {
        self.start_chat()?;
        self.call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba gecmis"}),
        )?;
        self.call("island.click", json!({"selector": "#go"}))?;
        self.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": WAIT_MS}),
        )?;
        // Its turn is over in the list too: closing it asks nothing.
        self.there("shell", "#root .inbox .list > .it.on .l3:not(:has(.dot))")?;
        self.shell(
            "const b = document.querySelector('#root .inbox .list > .it button.x'); \
             b.focus(); b.click(); return true;",
        )?;
        self.there("shell", "#root .inbox .list:not(:has(.it))")?;
        self.shell(
            "const b = document.querySelector('#root .inbox .fa-place[data-route=\"history\"]'); \
             b.focus(); b.click(); return true;",
        )?;
        self.there("shell", "#root .hs .hs-list .items > .hc")?;
        Ok(())
    }
}

/// Opens the app hidden against the real hub and the stand-in agent, runs `run` with the
/// driver, then quits it.
pub fn driven(run: impl FnOnce(&Driven) -> Result<(), String>) {
    driven_in(None, true, run);
}

/// [`driven`] with the user's language given (`LC_ALL`, as `en_US.UTF-8`; `None`: Turkish, as
/// every test's own environment has it, whatever the machine speaks), and with the stand-in's
/// account signed in or not.
pub fn driven_in(
    language: Option<&str>,
    signed_in: bool,
    run: impl FnOnce(&Driven) -> Result<(), String>,
) {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    // The new agent dialog asks `accounts.list`: the stand-in's account reads as signed in.
    if signed_in {
        s.sign_in("claude");
    }
    driven_on(&s, &drv, language, "quit", run);
}

/// One run of the app on a home that is kept (`s`), so that a next run finds what this one
/// left. It ends with the driver's `end`: `quit`, or `close` (the window's close button).
pub fn driven_on(
    s: &Scratch,
    drv: &client::Scratch,
    language: Option<&str>,
    end: &str,
    run: impl FnOnce(&Driven) -> Result<(), String>,
) {
    driven_with(s, drv, language, &[], end, run)
}

/// [`driven_on`] with more environment (the hub the app starts inherits it).
pub fn driven_with(
    s: &Scratch,
    drv: &client::Scratch,
    language: Option<&str>,
    env: &[(&str, &str)],
    end: &str,
    run: impl FnOnce(&Driven) -> Result<(), String>,
) {
    driven_on_machine(&[], s, drv, language, env, end, run)
}

/// [`driven_with`] as on a machine whose own environment is `machine` (its language, its home,
/// its program search): given to the app first, before what the test's own environment sets
/// ([`Scratch::own_env`], then `language` and `env`). For the guard that nothing of the machine
/// reaches the app.
pub fn driven_on_machine(
    machine: &[(&str, &str)],
    s: &Scratch,
    drv: &client::Scratch,
    language: Option<&str>,
    env: &[(&str, &str)],
    end: &str,
    run: impl FnOnce(&Driven) -> Result<(), String>,
) {
    if crate::common::left_off_the_desk() {
        return;
    }
    drv.write_auth_file().unwrap();
    let listener = Listener::bind().unwrap();
    std::fs::create_dir_all(s.work()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_faustian-app"));
    command
        .current_dir(s.work())
        .args([
            "--automation",
            &listener.addr.to_string(),
            "--automation-home",
            drv.dir.to_str().unwrap(),
            "--exit-after-ms",
            "600000",
        ])
        .envs(machine.iter().copied())
        .env("FAUSTIAN_HOME", s.home())
        .envs(s.own_env())
        .env("FAUSTIAN_TEST_ACP", ACP)
        .env_remove("FAUSTIAN_HUBD")
        .stdout(Stdio::piped());
    if let Some(language) = language {
        command.env("LC_ALL", language);
    }
    for (k, v) in env {
        command.env(k, v);
    }
    let mut app = command.spawn().unwrap();
    let stdout = app.stdout.take().unwrap();
    let lines = std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect::<Vec<_>>()
    });
    let all = || -> Result<(), String> {
        let (c, _, _) = listener.accept(drv, Duration::from_secs(120))?;
        let d = Driven { c: &c };
        run(&d)?;
        d.call(end, json!({}))?;
        if !c.wait_closed(Duration::from_secs(60)) {
            return Err("the app did not close".into());
        }
        Ok(())
    };
    // A failed assertion of `run` is told with what the app said too, as an error is.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(all)).unwrap_or_else(|p| {
        Err(p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "a panic".into()))
    });
    if result.is_err() {
        let _ = app.kill();
    }
    let status = app.wait().unwrap();
    let lines = lines.join().unwrap();
    result.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
    assert!(status.success(), "exit {status:?}; app said {lines:#?}");
}

/// A keydown on the focused element, bubbling; true if the page kept it from the browser.
pub fn press(key: &str, code: &str, mods: &str) -> String {
    format!(
        "const e = new KeyboardEvent('keydown', {{ key: '{key}', code: '{code}', {mods} \
         bubbles: true, cancelable: true }}); \
         (document.activeElement || document.body).dispatchEvent(e); return e.defaultPrevented;"
    )
}

/// The keyboard's next owner after event `after`: its name and its focus event's seq.
pub fn next_owner(d: &Driven, after: u64) -> Result<(String, u64), String> {
    let e = d
        .call(
            "wait_for",
            json!({"cond": {"event": "focus", "after": after}, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for the keyboard to move: {e}"))?;
    let owner = e["event"]["data"]["owner"].as_str().unwrap_or_default();
    let seq = e["event"]["seq"]
        .as_u64()
        .ok_or("a focus event with no seq")?;
    Ok((owner.to_string(), seq))
}

/// Whether an owner of the keyboard is a page (an island or a part of one), not a stop of the
/// window's own.
pub fn on_a_page(owner: &str) -> bool {
    owner == "chat" || owner == "term" || owner.starts_with("shell")
}

/// UI-S1.7 in the app, the same on every system: Tab goes from the window's own stops into a
/// page and back out of it, both ways, a chat open.
/// - Tab from the title along the top bar's stops (the account's button, the gear) goes on into
///   the shell page's chat list; Shift+Tab on the list's first stop leaves the page for the
///   gear.
/// - Shift+Tab from the title goes round to the ring's last stop, a page (the shell's side
///   panel, or the chat when the panel has nothing to focus), entered at its last element;
///   Tab there leaves the page and comes round to the title.
///
/// The top bar's keys are typed as GPUI dispatches them; a page's in the page ([`press`]). Tab
/// past a page's last element is the browser's own move onto the page's end sentinel, done
/// here by focusing it from that element (`focus.js`: a sentinel focused from inside the page
/// leaves it); Tab on a part's last element is the page's, pressed there.
pub fn tab_round(d: &Driven) -> Result<(), String> {
    d.start_chat()?;
    let t = d.last_seq()?;
    d.call("click", json!({"test_id": "app.label.title"}))?;
    let mut t = d.owner(t, "title")?;
    // Native → page, forward.
    let mut bar = Vec::new();
    let page = loop {
        if bar.len() > 8 {
            return Err(format!("Tab did not reach a page: {bar:?}"));
        }
        d.key("tab")?;
        let (owner, seq) = next_owner(d, t)?;
        t = seq;
        if on_a_page(&owner) {
            break owner;
        }
        bar.push(owner);
    };
    assert_eq!(page, "shell:inbox", "Tab from the bar's last stop: {bar:?}");
    assert_eq!(
        bar.last().map(String::as_str),
        Some("settings"),
        "the bar's stops in Tab order: {bar:?}"
    );
    // Page → native, backward.
    assert_eq!(
        d.shell(&press("Tab", "Tab", "shiftKey: true,"))?,
        true,
        "Shift+Tab on the list's first stop was not the window's"
    );
    let (back, seq) = next_owner(d, t)?;
    assert_eq!(back, "settings", "Shift+Tab out of the list");
    // Native → page, backward round the ring's end.
    d.call("click", json!({"test_id": "app.label.title"}))?;
    let t = d.owner(seq, "title")?;
    d.key("shift-tab")?;
    let (last, t) = next_owner(d, t)?;
    match last.as_str() {
        "chat" => {
            // Tab past the page's last stop lands on its last sentinel. A hidden window on
            // Windows is never the active one, so its web view has no OS focus and the engine
            // fires no focus event for `focus()`: there the event Tab brings is sent by hand.
            let sentinels = d.chat(
                "const s = document.querySelectorAll('[data-faustian-sentinel]'); \
                 const at = document.activeElement; \
                 if (!at || at === document.body || at.hasAttribute('data-faustian-sentinel')) return 'nothing focused'; \
                 const end = s[s.length - 1]; let fired = false; \
                 end.addEventListener('focus', () => { fired = true; }, { once: true }); \
                 end.focus(); \
                 if (!fired) end.dispatchEvent(new FocusEvent('focus', { relatedTarget: at })); \
                 return s.length;",
            )?;
            assert_eq!(sentinels, 2, "the chat page's sentinels");
        }
        "shell:ctx" => assert_eq!(
            d.shell(&press("Tab", "Tab", ""))?,
            true,
            "Tab on the side panel's last stop was not the window's"
        ),
        other => return Err(format!("Shift+Tab from the title went to {other}")),
    }
    // Page → native, forward round the ring's end.
    let (out, _) = next_owner(d, t)?;
    assert_eq!(out, "title", "Tab out of the ring's last stop ({last})");
    Ok(())
}

/// ⌘ on macOS, Ctrl on Windows and Linux: the chord's spelling, a page keydown's modifier and
/// the key's name in a keymap.json.
fn command_key() -> (&'static str, &'static str) {
    if cfg!(target_os = "macos") {
        ("cmd", "metaKey: true,")
    } else {
        ("ctrl", "ctrlKey: true,")
    }
}

/// The next `action` line after `after`: it is `id` with `args`, from `chord`; its seq. One
/// press is one action, so a step's next line is its own.
pub fn action(d: &Driven, after: u64, id: &str, args: &Value, chord: &str) -> Result<u64, String> {
    let e = d.call(
        "wait_for",
        json!({"cond": {"event": "action", "after": after}, "timeout_ms": WAIT_MS}),
    )?;
    let data = &e["event"]["data"];
    assert_eq!(data["id"], id, "{chord}: {e}");
    assert_eq!(&data["args"], args, "{chord}: {e}");
    assert_eq!(data["chord"], chord, "{e}");
    e["event"]["seq"]
        .as_u64()
        .ok_or(format!("{chord}: an action with no seq"))
}

/// The next `sequel` line after `after` (a sequence waits for its next key, or not); its seq.
fn sequel(d: &Driven, after: u64, waiting: bool) -> Result<u64, String> {
    let e = d.call(
        "wait_for",
        json!({"cond": {"event": "sequel", "after": after}, "timeout_ms": WAIT_MS}),
    )?;
    assert_eq!(e["event"]["data"]["waiting"], waiting, "{e}");
    e["event"]["seq"]
        .as_u64()
        .ok_or("a sequel with no seq".into())
}

/// v2's keys reach the app as the key table's actions (00fyzh, with the layers of
/// plan/03 §3.5): ⌘K the palette at once, then ⌘← the pane before (VS Code's ⌘K ⌘←); ⌘⇧P the
/// palette with ">"; ⌥⌘J the search; ⌘J and ⌘⇧J a new chat. Ctrl for ⌘ on Windows and Linux,
/// Ctrl+Alt+J for ⌥⌘J. Pressed in the chat page (while ⌘K waits the page sends every key) and
/// typed as GPUI dispatches a key; Escape in the page ends the wait with nothing run.
pub fn v2_keys(d: &Driven) -> Result<(), String> {
    let (m, in_page) = command_key();
    let search = if cfg!(target_os = "macos") {
        "alt-cmd-j"
    } else {
        "ctrl-alt-j"
    };
    let none = Value::Null;
    d.start_chat()?;
    let t = d.last_seq()?;
    assert_eq!(
        d.chat(&press("k", "KeyK", in_page))?,
        true,
        "{m}-k in the chat"
    );
    let t = action(d, t, "palette.open", &none, &format!("{m}-k"))?;
    let t = sequel(d, t, true)?;
    assert_eq!(
        d.chat(&press("ArrowLeft", "ArrowLeft", in_page))?,
        true,
        "{m}-left after {m}-k in the chat"
    );
    let t = sequel(d, t, false)?;
    let t = action(d, t, "pane.focusPrev", &none, &format!("{m}-k {m}-left"))?;
    // ⌘K typed, then Escape in the page: the wait ends, nothing runs, ⌘⇧P is itself again.
    d.key(&format!("{m}-k"))?;
    let t = action(d, t, "palette.open", &none, &format!("{m}-k"))?;
    let t = sequel(d, t, true)?;
    assert_eq!(d.chat(&press("Escape", "Escape", ""))?, true, "escape");
    let t = sequel(d, t, false)?;
    let p = if cfg!(target_os = "macos") {
        "shift-cmd-p"
    } else {
        "ctrl-shift-p"
    };
    d.key(p)?;
    let t = action(d, t, "palette.open", &json!({"prefix": ">"}), p)?;
    d.key(search)?;
    let t = action(d, t, "chat.search", &none, search)?;
    d.key(&format!("{m}-j"))?;
    let t = action(d, t, "chat.new", &none, &format!("{m}-j"))?;
    let shift_j = if cfg!(target_os = "macos") {
        "shift-cmd-j"
    } else {
        "ctrl-shift-j"
    };
    d.key(shift_j)?;
    action(d, t, "chat.new", &none, shift_j)?;
    Ok(())
}

/// The data root's keymap.json (00fyzh): read when the window opens (its binding with a
/// `when` dropped and said why), read again when it changes, a file that does not read leaves
/// the defaults and says where (line and column, `Invalid::notice`'s sentence), and the next
/// good one is in force again. The window's own tick looks at the file, not a page's timer.
pub fn keymap_json_is_read_and_read_again() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let (m, _) = command_key();
    let file = s.home().join("keymap.json");
    std::fs::create_dir_all(s.home()).unwrap();
    std::fs::write(
        &file,
        format!(
            r#"[
  // the search on another key
  {{ "key": "{m}+e", "command": "chat.search" }},
  {{ "key": "{m}+u", "command": "agent.new", "when": "editorTextFocus" }}
]"#
        ),
    )
    .unwrap();
    driven_on(&s, &drv, None, "quit", |d| {
        let keymap = |after: u64| -> Result<(Value, u64), String> {
            let e = d.call(
                "wait_for",
                json!({"cond": {"event": "keymap", "after": after}, "timeout_ms": WAIT_MS}),
            )?;
            let seq = e["event"]["seq"].as_u64().ok_or("a keymap with no seq")?;
            Ok((e["event"]["data"].clone(), seq))
        };
        let (read, t) = keymap(0)?;
        assert_eq!(read["file"], file.display().to_string(), "{read}");
        assert_eq!(
            (
                &read["reload"],
                &read["taken"],
                &read["invalid"],
                &read["notice"]
            ),
            (&json!(false), &json!(1), &Value::Null, &Value::Null),
            "{read}"
        );
        assert_eq!(
            read["dropped"],
            json!([{"key": format!("{m}+u"), "command": "agent.new",
                "reason": "when: the app has no context keys yet"}])
        );
        d.key(&format!("{m}-e"))?;
        let t = action(d, t, "chat.search", &Value::Null, &format!("{m}-e"))?;

        std::fs::write(&file, "[\n  {\"key\": \"x\" \"command\": \"chat.new\"}\n]").unwrap();
        let (bad, t) = keymap(t)?;
        assert_eq!(bad["reload"], true, "{bad}");
        assert_eq!(
            bad["invalid"],
            json!({"line": 2, "column": 15, "message": "expected `,` or `}`"})
        );
        // The test's language is Turkish (`driven_in`).
        assert_eq!(
            bad["notice"],
            "keymap.json okunamadı (satır 2, sütun 15): expected `,` or `}`. \
             Varsayılan tuşlar geçerli."
        );

        std::fs::write(
            &file,
            format!(r#"[{{ "key": "{m}+y", "command": "chat.search" }}]"#),
        )
        .unwrap();
        let (good, t) = keymap(t)?;
        assert_eq!(
            (
                &good["reload"],
                &good["taken"],
                &good["invalid"],
                &good["notice"]
            ),
            (&json!(true), &json!(1), &Value::Null, &Value::Null),
            "{good}"
        );
        d.key(&format!("{m}-y"))?;
        action(d, t, "chat.search", &Value::Null, &format!("{m}-y"))?;
        Ok(())
    });
}

/// Hint mode (00fyzh, UI-1.11; design screen 04, state "ipucu"): the command key (⌘; Ctrl on
/// Windows and Linux) held alone in a page for 400 ms, timed by the app (a page's timers
/// sleep in a hidden window), puts each target's key over it in the pages, the shell's search
/// box's among them; letting it go takes them away. Held for a chord (⌘K) it shows nothing.
/// The key is the page's own keydown, so no key of the system.
pub fn hint_mode(d: &Driven) -> Result<(), String> {
    let (key, code, held) = if cfg!(target_os = "macos") {
        ("Meta", "MetaLeft", "metaKey: true,")
    } else {
        ("Control", "ControlLeft", "ctrlKey: true,")
    };
    // The app's next `name` event after `after` whose data has `field` equal to `want`: its
    // seq. Order, not time: the hold's timer is the app's, and a slow runner only delays it.
    let next = |name: &str, after: u64, field: &str, want: Value| -> Result<u64, String> {
        let e = d.call(
            "wait_for",
            json!({"cond": {"event": name, "after": after}, "timeout_ms": WAIT_MS}),
        )?;
        let seq = e["event"]["seq"].as_u64().ok_or("an event with no seq")?;
        let got = &e["event"]["data"][field];
        if *got != want {
            return Err(format!(
                "{name} after {after}: {field} {got}, not {want}: {e}"
            ));
        }
        Ok(seq)
    };
    let up = |k: &str, c: &str| {
        format!(
            "{{ const e = new KeyboardEvent('keyup', {{ key: '{k}', code: '{c}', bubbles: true }}); \
             (document.activeElement || document.body).dispatchEvent(e); }}"
        )
    };
    let down = |k: &str, c: &str, mods: &str| {
        format!(
            "{{ {} }}",
            press(k, c, mods).replace("return e.defaultPrevented;", "")
        )
    };
    d.start_chat()?;
    // The shell page draws its search box with its key (⌥⌘J, Ctrl+Alt+J).
    d.there("shell", "[aria-keyshortcuts]")?;
    let t = d.last_seq()?;
    // Held for a chord: the key goes down, then K while it is down. No hints.
    d.chat(&format!(
        "{} {} return true;",
        down(key, code, held),
        down("k", "KeyK", held)
    ))?;
    let (m, _) = command_key();
    let t = action(d, t, "palette.open", &Value::Null, &format!("{m}-k"))?;
    d.chat(&format!("{} return true;", up(key, code)))?;
    // The key, then Alt while it is down (Windows and Linux: AltGr is Ctrl+Alt): a hold
    // starts and ends at once; no hints.
    let with_alt = held.replace(',', ", altKey: true,");
    let before_alt = t;
    d.chat(&format!(
        "{} {} {} {} return true;",
        down(key, code, held),
        down("Alt", "AltRight", &with_alt),
        up("Alt", "AltRight"),
        up(key, code)
    ))?;
    let t = next("key_mod", t, "alone", json!(true))?;
    let t = next("key_mod", t, "alone", json!(false))?;
    // Held alone: first the page's key.mod, then the app's hints, shown in the shell page as
    // well as in the chat.
    d.chat(&format!("{} return true;", down(key, code, held)))?;
    let held_at = next("key_mod", t, "alone", json!(true))?;
    // The first hints since the key went down with Alt: this hold's, none before it.
    let on = next("hints", before_alt, "on", json!(true))?;
    assert!(
        on > held_at,
        "hints on ({on}) before the key went down alone ({held_at})"
    );
    d.call(
        "island.wait_for",
        json!({"island": "shell", "selector": "[data-faustian-hint]", "timeout_ms": WAIT_MS}),
    )?;
    let badge = d.call(
        "island.eval",
        json!({"island": "shell", "js": "return Array.from(document.querySelectorAll('[data-faustian-hint]')).map((b) => b.textContent);"}),
    )?;
    let want = if cfg!(target_os = "macos") {
        "⌥⌘J"
    } else {
        "Ctrl+Alt+J"
    };
    assert!(
        badge
            .as_array()
            .is_some_and(|all| all.iter().any(|b| b == want)),
        "the search box's key {want} among the badges: {badge}"
    );
    let none_left = |island: &str| {
        d.call(
            "island.wait_for",
            json!({"island": island, "selector": "body",
                "until": "return document.querySelectorAll('[data-faustian-hint]').length === 0 || null;",
                "timeout_ms": WAIT_MS}),
        )
    };
    // Let go: they go, everywhere.
    d.chat(&format!("{} return true;", up(key, code)))?;
    let off = next("hints", on, "on", json!(false))?;
    none_left("shell")?;
    none_left("chat")?;
    // Held again, then a click in the page (a ⌘-click): they go as well.
    d.chat(&format!("{} return true;", down(key, code, held)))?;
    let on = next("hints", off, "on", json!(true))?;
    d.call(
        "island.wait_for",
        json!({"island": "shell", "selector": "[data-faustian-hint]", "timeout_ms": WAIT_MS}),
    )?;
    d.chat(
        "{ const e = new PointerEvent('pointerdown', { bubbles: true }); \
         (document.activeElement || document.body).dispatchEvent(e); } return true;",
    )?;
    next("hints", on, "on", json!(false))?;
    none_left("shell")?;
    d.chat(&format!("{} return true;", up(key, code)))?;
    Ok(())
}

/// F6 and ⇧F6 with the window split (⌘\): each pane is a region of its own, left to right as
/// the layout has them (its reading order, design/KLAVYE.md "Bölgeler ve F6 sırası"). F6 on
/// the shown chat goes to the pane beside it: its page takes the keyboard and the shell page
/// shows that chat (`pane_focus`), the panes staying where they are; the keyboard's owner is
/// the chat island then. A full round each way from the title: the list, the left pane, the
/// right one, the title again; back: the right pane, the left one, the list, the bar. F6 in a
/// page is pressed in it (focus.js sends it to the app).
pub fn f6_through_panes(d: &Driven) -> Result<(), String> {
    let (m, _) = command_key();
    d.start_chat()?;
    // The second chat: shown once its page is ready. Where the keyboard is then depends on
    // the moment (the composer's, or the title while the page was hidden), so no owner is
    // waited for here.
    let t = d.last_seq()?;
    let ready = d.call(
        "wait_for",
        json!({"cond": {"event": "hub_ready"}, "timeout_ms": WAIT_MS}),
    )?;
    let account = ready["event"]["data"]["accounts"][0]
        .as_str()
        .unwrap_or("claude")
        .to_string();
    d.call("chat.start", json!({"account": account}))?;
    d.event("chat_ready", t)?;
    d.there("shell", "#root .inbox .list > .it.on")?;
    let t = d.last_seq()?;
    d.key(&format!("{m}-\\"))?;
    let e = d.call(
        "wait_for",
        json!({"cond": {"event": "chat_side", "after": t}, "timeout_ms": WAIT_MS}),
    )?;
    let panes: Vec<String> = e["event"]["data"]["panes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_string))
        .collect();
    let [left, right] = panes.as_slice() else {
        return Err(format!("two panes after ⌘\\: {e}"));
    };
    if e["event"]["data"]["chat"] != right.as_str() {
        return Err(format!(
            "the chat shown before goes right of the shown one: {e}"
        ));
    }
    // The pane beside is a stop once its page is ready.
    let ready = d.call(
        "wait_for",
        json!({"cond": {"event": "chat_ready", "after": t}, "timeout_ms": WAIT_MS}),
    )?;
    if ready["event"]["data"]["side"] != true || ready["event"]["data"]["chat"] != right.as_str() {
        return Err(format!("the pane beside's page ready: {ready}"));
    }
    let t = ready["event"]["seq"]
        .as_u64()
        .ok_or("chat_ready with no seq")?;
    // The keyboard to the title (the composer of the chat shown last may have taken it).
    let events = d.call("events", json!({}))?;
    let owner = events
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .find(|e| e["name"] == "focus")
        .map(|e| e["data"]["owner"].clone());
    let t = if owner.as_ref().is_some_and(|o| o == "title") {
        t
    } else {
        d.call("click", json!({"test_id": "app.label.title"}))?;
        d.owner(t, "title")?
    };
    // F6 where the keyboard is: at a stop of the top bar as GPUI types it, in a page there.
    let f6 = |owner: &str, back: bool| -> Result<(), String> {
        let mods = if back { "shiftKey: true," } else { "" };
        match owner {
            "chat" => d.chat(&press("F6", "F6", mods)).map(|_| ()),
            o if o.starts_with("shell") => d.shell(&press("F6", "F6", mods)).map(|_| ()),
            _ => d.key(if back { "shift-f6" } else { "f6" }).map(|_| ()),
        }
    };
    // The next owner; a pane beside is the chat island once the shell page shows its chat.
    let step = |from: &str, t: u64, back: bool, want: &str| -> Result<(String, u64), String> {
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root", "timeout_ms": WAIT_MS}),
        )?;
        f6(from, back)?;
        let before = t;
        let (owner, t) = next_owner(d, t)?;
        if owner != want && !(want == "bar" && !on_a_page(&owner) && !owner.starts_with("pane:")) {
            return Err(format!(
                "{} from {from}: {owner}, not {want}",
                if back { "⇧F6" } else { "F6" }
            ));
        }
        let Some(chat) = owner.strip_prefix("pane:") else {
            return Ok((owner, t));
        };
        let p = d.call(
            "wait_for",
            json!({"cond": {"event": "pane_focus", "after": before}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(p["event"]["data"]["chat"], chat, "{p}");
        let t = d.owner(t, "chat")?;
        Ok(("chat".into(), t))
    };
    let shown = |chat: &str| -> Result<(), String> {
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane.fa-focus .pane-head h2",
                "timeout_ms": WAIT_MS}),
        )?;
        let e = d.call("events", json!({}))?;
        let last = e
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .find(|e| e["name"] == "pane_focus")
            .cloned();
        match last {
            Some(p) if p["data"]["chat"] == chat => Ok(()),
            other => Err(format!("{chat} shown: the last pane_focus is {other:?}")),
        }
    };
    // Forward from the title: the list, the left pane (shown), the right one, the bar.
    let (o, t) = step("title", t, false, "shell:inbox")?;
    let (o, t) = step(&o, t, false, "chat")?;
    let (o, t) = step(&o, t, false, &format!("pane:{right}"))?;
    shown(right)?;
    let (o, t) = step(&o, t, false, "bar")?;
    // Back from the bar: the right pane (shown now), the left one, the list, the bar.
    let (o, t) = step(&o, t, true, "chat")?;
    let (o, t) = step(&o, t, true, &format!("pane:{left}"))?;
    shown(left)?;
    let (o, t) = step(&o, t, true, "shell:inbox")?;
    step(&o, t, true, "bar")?;
    Ok(())
}
