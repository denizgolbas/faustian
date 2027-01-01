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
