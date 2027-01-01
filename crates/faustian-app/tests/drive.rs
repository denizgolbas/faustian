//! "Does the app really work?", answered by the test driver (`t01-driver`, feature
//! `automation`). The app opens hidden on a scratch root, against the real hub and faustiand's
//! stand-in agent (it echoes):
//! - the runner starts a chat with the defaults (`chat.start`, as ⌘J), types a message into the
//!   chat page's composer, presses send, and waits until the agent's streamed answer is on the
//!   page;
//! - after that, it closes the window (as its close button would: the hub and its agent end),
//!   opens the app again, and the last chat comes back with its items on the page; a new
//!   message there is answered by an agent that took up the old session (ACP `session/load`).
//!
//! The scratch root's hub is stopped when a test ends.

#![cfg(any(target_os = "macos", target_os = "linux", windows))]

mod common;

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    thread::JoinHandle,
    time::{Duration, Instant},
};

use common::{Scratch, ends_within};
use serde_json::{Value, json};
use t01_driver::{
    client::{self, Client, Listener},
    proto::Fail,
};

const ACP: &str = env!("CARGO_BIN_EXE_faustian-app-acp-stub");
const CALL: Duration = Duration::from_secs(30);

/// One run of the app under the driver.
struct Run {
    app: Child,
    c: Client,
    /// The app's event lines (stdout), for the failure messages; taken by [`Run::end`] and
    /// [`Run::exited`].
    lines: Option<JoinHandle<Vec<String>>>,
}

/// A run dropped with its app still running: a step failed before [`Run::end`] (an `assert!` or
/// another panic in the steps). The app is ended and waited for here, as `end` does when a step
/// went wrong, not left to see the runner gone and quit by itself after the test: nextest counted
/// that app's open output as a leak ("LK"). A run that `end` or `exited` ended (its app waited
/// for), or whose app the test ended itself, is left as it is.
impl Drop for Run {
    fn drop(&mut self) {
        if matches!(self.app.try_wait(), Ok(None)) {
            let _ = self.app.kill();
            let _ = self.app.wait();
        }
    }
}

impl Run {
    /// For a Turkish user ([`Run::start_with`]).
    fn start(s: &Scratch, drv: &client::Scratch) -> Run {
        Run::start_with(s, drv, &[])
    }

    /// The app started for a Turkish user, whatever the machine's language: these tests read
    /// the pages' Turkish words, and the chat page's follow the user's language (the chat
    /// pane's limit and interrupted lines, the hub's notices). `env` comes on top of that
    /// (another `LC_ALL`, another agent …).
    fn start_with(s: &Scratch, drv: &client::Scratch, env: &[(&str, &str)]) -> Run {
        Run::start_exe(s, drv, env!("CARGO_BIN_EXE_faustian-app").as_ref(), env)
    }

    /// [`Run::start_with`] for the app binary at `exe` (a packaged app's).
    fn start_exe(
        s: &Scratch,
        drv: &client::Scratch,
        exe: &std::path::Path,
        env: &[(&str, &str)],
    ) -> Run {
        Run::spawn(s, drv, exe, env, false)
    }

    /// [`Run::start`] with the app's stdout and stderr closed as soon as it runs (pipes whose
    /// reading end is gone, as when what started it went away): no event line is read.
    fn start_unread(s: &Scratch, drv: &client::Scratch) -> Run {
        Run::spawn(
            s,
            drv,
            env!("CARGO_BIN_EXE_faustian-app").as_ref(),
            &[],
            true,
        )
    }

    fn spawn(
        s: &Scratch,
        drv: &client::Scratch,
        exe: &std::path::Path,
        env: &[(&str, &str)],
        unread: bool,
    ) -> Run {
        drv.write_auth_file().unwrap();
        // For an unread run: a pipe whose reading end is closed before the app starts.
        let closed = || {
            unread.then(|| {
                let (reader, writer) = std::io::pipe().unwrap();
                drop(reader);
                Stdio::from(writer)
            })
        };
        let listener = Listener::bind().unwrap();
        std::fs::create_dir_all(s.work()).unwrap();
        let mut app = Command::new(exe)
            .args([
                "--automation",
                &listener.addr.to_string(),
                "--automation-home",
                drv.dir.to_str().unwrap(),
                "--exit-after-ms",
                "120000",
            ])
            // Another folder than the home: a chat with no folder picked works in the home
            // (`s.user()`), not there; `--chat-check`'s works there.
            .current_dir(s.work())
            .env("FAUSTIAN_HOME", s.home())
            .envs(s.own_env())
            .env("FAUSTIAN_TEST_ACP", ACP)
            .env_remove("FAUSTIAN_HUBD")
            .env("LC_ALL", "tr_TR.UTF-8")
            .envs(env.iter().copied())
            .stdout(closed().unwrap_or_else(Stdio::piped))
            .stderr(closed().unwrap_or_else(Stdio::inherit))
            .spawn()
            .unwrap();
        let lines = match app.stdout.take() {
            Some(stdout) => std::thread::spawn(move || {
                BufReader::new(stdout)
                    .lines()
                    .map_while(Result::ok)
                    .collect::<Vec<_>>()
            }),
            None => std::thread::spawn(Vec::new),
        };
        match listener.accept(drv, Duration::from_secs(30)) {
            Ok((c, hello, _)) => {
                assert_eq!(hello.pid, app.id());
                Run {
                    app,
                    c,
                    lines: Some(lines),
                }
            }
            Err(e) => {
                let _ = app.kill();
                let _ = app.wait();
                panic!("{e}; app said {:#?}", lines.join().unwrap());
            }
        }
    }

    /// A driver call; one to a chat's page (named, or the one in front) or a pane's once the
    /// window draws it ([`shown`]): the driver answers a call to one not drawn at once
    /// ("hidden"), and the window draws a chat just started, or shown again after another
    /// place of the rail, a moment later. Answered "hidden" all the same (the shell's next
    /// layout took its place away for a moment, seen on Windows' CI right after a chat
    /// started), it is asked again once the island is drawn: the driver ran nothing then.
    /// [`Run::raw`] asks at once.
    fn call(&self, m: &str, p: Value) -> Result<Value, String> {
        let page = matches!(
            m,
            "island.wait_for" | "island.eval" | "island.click" | "island.type" | "island.query"
        );
        let island = p["island"].as_str().unwrap_or("chat");
        if !(page && (island == "chat" || island.starts_with("side"))) {
            return self.raw(m, p);
        }
        let island = island.to_string();
        loop {
            shown(self, &island)?;
            match self.c.call(m, p.clone(), CALL) {
                Err(Fail { code, .. }) if code == "hidden" => {}
                done => return done.map_err(|Fail { code, msg }| format!("{m}: {code}: {msg}")),
            }
        }
    }

    /// A driver call as it is.
    fn raw(&self, m: &str, p: Value) -> Result<Value, String> {
        self.c
            .call(m, p, CALL)
            .map_err(|Fail { code, msg }| format!("{m}: {code}: {msg}"))
    }

    /// Waits for app event `event` after event seq `after`; its data.
    fn event(&self, event: &str, after: u64) -> Result<Value, String> {
        let done = self.call(
            "wait_for",
            json!({"cond": {"event": event, "after": after}, "timeout_ms": 20000}),
        )?;
        Ok(done["event"]["data"].clone())
    }

    /// The seq of the last app event so far.
    fn seq(&self) -> Result<u64, String> {
        Ok(self
            .call("events", json!({}))?
            .as_array()
            .and_then(|e| e.last())
            .and_then(|e| e["seq"].as_u64())
            .unwrap_or(0))
    }

    /// Ends a run whose app quits by itself (the steps closed its window): checks that it closed
    /// the driver's connection and exited 0; the event lines it wrote on stdout.
    fn exited(mut self, steps: Result<(), String>) -> Vec<String> {
        let steps = steps.and_then(|()| {
            self.c
                .wait_closed(Duration::from_secs(10))
                .then_some(())
                .ok_or_else(|| "the app did not close the connection".to_string())
        });
        if steps.is_err() {
            let _ = self.app.kill();
        }
        let status = self.app.wait().unwrap();
        let lines = self
            .lines
            .take()
            .map(|l| l.join().unwrap())
            .unwrap_or_default();
        steps.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
        assert!(status.success(), "exit {status:?}; app said {lines:#?}");
        nothing_blocked(&lines);
        lines
    }

    /// Ends the run with `m` (`quit` or `close`) once `steps` went well (else kills the app),
    /// and checks that it exited 0.
    fn end(mut self, steps: Result<(), String>, m: &str) {
        let steps = steps.and_then(|()| {
            self.call(m, json!({}))?;
            self.c
                .wait_closed(Duration::from_secs(10))
                .then_some(())
                .ok_or_else(|| "the app did not close the connection".to_string())
        });
        if steps.is_err() {
            let _ = self.app.kill();
        }
        let status = self.app.wait().unwrap();
        let lines = self
            .lines
            .take()
            .map(|l| l.join().unwrap())
            .unwrap_or_default();
        steps.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
        assert!(status.success(), "exit {status:?}; app said {lines:#?}");
        nothing_blocked(&lines);
    }
}

/// Every run's pages drew what they drew with nothing stopped by their CSP: no style attribute
/// (the island CSP has no 'unsafe-inline' for them), no script or picture from elsewhere. Each
/// page's compat script says what its CSP stopped; the window writes it as `page_log`.
fn nothing_blocked(lines: &[String]) {
    let blocked: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains("\"event\":\"page_log\"") && l.contains("\"msg\":\"csp: "))
        .collect();
    assert!(
        blocked.is_empty(),
        "a page's CSP stopped something: {blocked:#?}"
    );
}

/// Waits until the chat island has its place again after `after` (the first `chat_slot` that
/// is not null: a dialog, or another chat being shown, takes it away for a moment) and its page
/// is of the place said last. A call made to the page before that may be lost (Windows: the page
/// did not answer) or find it laid out for its old size (Linux). Where the place was not taken
/// away (no `chat_slot` comes: Linux, a hand-over), the place it has is the one said last.
///
/// The place may move again a moment after it came back (a hand-over's bar over the chat comes
/// and goes; drive.rs:253 in run 52364256182 waited for the first of two places, and the page
/// had the second): the page is waited for at the last place said, read again each time the
/// page's size changes or a place is said again (the app says a place before the page gets its
/// size, window.rs `PaneApp::Slot`).
fn slot_back(r: &Run, after: u64) -> Result<Value, String> {
    let mut at = after;
    let mut first = true;
    let slot = loop {
        let waited = r.call(
            "wait_for",
            json!({"cond": {"event": "chat_slot", "after": at},
                "timeout_ms": if first { 3000 } else { 20000 }}),
        );
        let done = match waited {
            Ok(done) => done,
            Err(_) if first => {
                let kept = r
                    .call("events", json!({}))?
                    .as_array()
                    .and_then(|e| e.iter().rev().find(|e| e["name"] == "chat_slot").cloned())
                    .map(|e| e["data"]["slot"].clone())
                    .unwrap_or(Value::Null);
                if !kept.is_null() {
                    break kept;
                }
                first = false;
                continue;
            }
            Err(e) => return Err(e),
        };
        first = false;
        at = done["event"]["seq"]
            .as_u64()
            .ok_or("an event without its seq")?;
        let slot = done["event"]["data"]["slot"].clone();
        if !slot.is_null() {
            break slot;
        }
    };
    // The places said after `after` with their seqs (null: none then), and the page's size.
    let said_at = || -> Result<Vec<(u64, Value)>, String> {
        Ok(r.call("events", json!({}))?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["name"] == "chat_slot" && e["seq"].as_u64() > Some(after))
            .map(|e| {
                (
                    e["seq"].as_u64().unwrap_or(after),
                    e["data"]["slot"].clone(),
                )
            })
            .collect())
    };
    let said =
        || -> Result<Vec<Value>, String> { Ok(said_at()?.into_iter().map(|(_, s)| s).collect()) };
    let size = || {
        r.call(
            "island.eval",
            json!({"js": "return [innerWidth, innerHeight];"}),
        )
    };
    let mut slot = slot;
    loop {
        // The last place said is the one the chat has now. Null (taken away again, as the
        // shell's page draws itself anew; macOS under load, run 52454321845): no place yet, so
        // the next one is waited for, not an older one taken for the last (the page may still
        // be of that older place's size, or hidden and answering nothing).
        let places = said_at()?;
        let seen = places.last().map_or(after, |(seq, _)| *seq);
        match places.last() {
            Some((seq, last)) if last.is_null() => {
                r.call(
                    "wait_for",
                    json!({"cond": {"event": "chat_slot", "after": seq}, "timeout_ms": 20000}),
                )
                .map_err(|e| {
                    format!("the chat got no place again: {e}; the places said: {places:?}")
                })?;
                continue;
            }
            Some((_, last)) => slot = last.clone(),
            None => {}
        }
        let now = size()?;
        let (w, h) = (
            now[0].as_f64().unwrap_or(-1.0),
            now[1].as_f64().unwrap_or(-1.0),
        );
        let at = |w: f64, h: f64| {
            (w - slot["w"].as_f64().unwrap_or(0.0)).abs() < 2.0
                && (h - slot["h"].as_f64().unwrap_or(0.0)).abs() < 2.0
        };
        if at(w, h) {
            return Ok(slot);
        }
        // Of the place, or of another size than now, or a place said since (read again): one
        // said again may be of the size the page has, which then never moves (a hand-over's bar
        // shown and gone before the new chat's page took it; stress run 52499063905).
        let got = r.call(
            "island.wait_for",
            json!({"selector": "body", "until": format!(
                "const w = innerWidth, h = innerHeight; \
                 if (Math.abs(w - {}) < 2 && Math.abs(h - {}) < 2) return 'at'; \
                 return w !== {w} || h !== {h} ? 'moved' : null;",
                slot["w"], slot["h"]),
                "until_event": {"event": "chat_slot", "after": seen},
                "timeout_ms": 20000}),
        );
        match got {
            Ok(got) if got["text"] == "at" => return Ok(slot),
            Ok(_) => continue,
            Err(e) => {
                let all = said().map_or_else(|e| e, |a| json!(a).to_string());
                let last = size().map_or_else(|e| e, |v| v.to_string());
                return Err(format!(
                    "the chat's page is not of its place's size {slot}: {e}; the places said \
                     since: {all}; the page's size: {last}"
                ));
            }
        }
    }
}

/// Presses the list's "+ Yeni ajan" once the page has drawn it and waits for its dialog. The
/// list's column draws it a moment after the window is ready, later on a loaded machine: a
/// test that looks for it once right after `ready` misses it. The events' count before the
/// press.
fn new_agent(r: &Run) -> Result<u64, String> {
    new_agent_drawn(r)?;
    let after = r.seq()?;
    let js = format!(
        "const b = {NEW_AGENT_BUTTON}; if (!b) return 'none'; b.click(); return 'pressed';"
    );
    let pressed = r.call("island.eval", json!({"island": "shell", "js": js}))?;
    if pressed != "pressed" {
        return Err(format!(
            "\"Yeni ajan\" went before it was pressed: {pressed}"
        ));
    }
    r.event("new_agent_dialog", after)?;
    Ok(after)
}

/// The shell list's "+ Yeni ajan" button, found by its words.
const NEW_AGENT_BUTTON: &str = "[...document.querySelectorAll('#root button')]\
                    .find(b => b.textContent.includes('Yeni ajan'))";

/// Waits until the shell page's list has drawn its "+ Yeni ajan".
fn new_agent_drawn(r: &Run) -> Result<(), String> {
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": "#root",
            "until": format!("return {NEW_AGENT_BUTTON} ? true : null;"), "timeout_ms": 20000}),
    )
    .map(|_| ())
    .map_err(|e| format!("no \"Yeni ajan\" drawn: {e}"))
}

/// Starts a chat with the defaults on the first account (the driver's `chat.start`, as ⌘J);
/// the chat's key once its page is ready.
fn open_chat(r: &Run) -> Result<String, String> {
    // The hub is there and its accounts are drawn as buttons in the native top bar.
    let ready = r.event("hub_ready", 0)?;
    let account = ready["accounts"][0]
        .as_str()
        .unwrap_or("claude")
        .to_string();
    let after = r.seq()?;
    r.call("chat.start", json!({"account": account}))?;
    let started = r.event("chat_started", after)?;
    r.event("chat_ready", after)
        .map_err(|e| format!("{e}; {}", no_chat_ready(r, after)))?;
    Ok(started["chat"].as_str().unwrap_or_default().to_string())
}

/// What stood beside a `chat_ready` that did not come, for a run that fails where it cannot be
/// watched: the events the app had after `after` and what each page says of itself (Windows CI,
/// run 52476223384: the shell's page never said `ready` in 20 s, the window drew 498 frames).
fn no_chat_ready(r: &Run, after: u64) -> String {
    let events = r
        .call("events", json!({}))
        .map(|e| {
            e.as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["seq"].as_u64() > Some(after))
                .map(|e| e["name"].as_str().unwrap_or("?").to_string())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|e| format!("(events: {e})"));
    let page = |island: &str| {
        r.call(
            "island.eval",
            json!({"island": island, "timeout_ms": 3000,
                "js": "return [document.readyState, location.href, \
                    document.body ? document.body.childElementCount : null];"}),
        )
        .map_or_else(|e| format!("({e})"), |v| v.to_string())
    };
    format!(
        "events after {after}: [{events}]; shell page: {}; chat page: {}",
        page("shell"),
        page("chat")
    )
}

/// Waits until everything the chat page sent so far is with the host: the driver's calls go
/// through the web view's script channel and the page's own messages (its `sys.stateSave`, its
/// `chat.draft`) through its message channel, and the two are not in order (on Windows a reload
/// or a freeze right after `island.type` came before the typing's saves). The page answers on
/// its message channel after a change it makes itself (`island.wait_for` answers so when it is
/// not met at once), after all it sent before.
fn saved_with_host(r: &Run) -> Result<(), String> {
    let until = "const d = document.documentElement; \
        if (window.faSyncWant === undefined) { window.faSyncWant = String(Math.random()); \
          const want = window.faSyncWant; setTimeout(() => d.setAttribute('data-fa-sync', want), 0); \
          return null; } \
        if (d.getAttribute('data-fa-sync') !== window.faSyncWant) return null; \
        delete window.faSyncWant; return 'sent';";
    let got = r.call(
        "island.wait_for",
        json!({"until": until, "timeout_ms": 20000}),
    )?;
    // Not met at once: the answer came through the page's message channel.
    if got["evals"].as_u64() < Some(2) {
        return Err(format!(
            "the wait was met at once, not on the channel: {got}"
        ));
    }
    Ok(())
}

/// Types `text` into the chat page's composer and presses send.
fn send(r: &Run, text: &str) -> Result<(), String> {
    let typed = r.call("island.type", json!({"selector": "#input", "text": text}))?;
    assert_eq!(typed["value"], text);
    r.call("island.click", json!({"selector": "#go"}))?;
    Ok(())
}

/// Once the island `island` is drawn: the driver answers a call to one that is not at once
/// ("hidden"), and the window draws it a moment later (a chat just started, with the shell's
/// next layout; a pane put in its place). An error when it stays hidden for 20 s.
fn shown(r: &Run, island: &str) -> Result<(), String> {
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until {
        if r.raw("island.hidden", json!({"island": island}))? != true {
            return Ok(());
        }
    }
    Err(format!("the {island} island stays hidden (20 s)"))
}

/// Clicks the rail's place `route` ("chat", "review", "projects", "history") once the shell has
/// drawn it, as a user waits for it to show: a slow machine draws the shell's chats view a moment
/// after the chat's page is ready (no element yet, on the CI's).
/// The app's events named one of `names` after seq `after`, each as `name data`: what a
/// failed wait says of how the islands and panes went meanwhile.
fn said_since(r: &Run, after: u64, names: &[&str]) -> Vec<String> {
    r.call("events", json!({}))
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e["seq"].as_u64().unwrap_or(0) > after)
        .filter(|e| names.iter().any(|n| e["name"] == *n))
        .map(|e| format!("{} {}", e["name"].as_str().unwrap_or("?"), e["data"]))
        .collect()
}

/// Waits for the first event `event` after seq `after` whose data holds `key` equal to `want`;
/// its data. Others of that name are passed over, and said when none comes.
fn event_where(r: &Run, event: &str, after: u64, key: &str, want: &Value) -> Result<Value, String> {
    let mut seen = after;
    loop {
        let e = r
            .call(
                "wait_for",
                json!({"cond": {"event": event, "after": seen}, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                format!(
                    "no {event} with {key} {want}: {e}; meanwhile {:?}",
                    said_since(
                        r,
                        after,
                        &[event, "chat_slot", "panes_kept", "chat_ready", "chat_call"]
                    )
                )
            })?;
        seen = e["event"]["seq"].as_u64().ok_or("an event with no seq")?;
        if e["event"]["data"][key] == *want {
            return Ok(e["event"]["data"].clone());
        }
    }
}

fn go_to(r: &Run, route: &str) -> Result<Value, String> {
    let sel = format!("#root .ajan .fa-place[data-route=\"{route}\"]");
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": sel, "timeout_ms": 20000}),
    )?;
    r.call("island.click", json!({"island": "shell", "selector": sel}))
}

/// Waits until the chat page's transcript holds `text`; the transcript. When it does not, the
/// error says what the transcript ends with, or that the page does not answer at all (a wait
/// that ran out says neither).
fn drawn(r: &Run, text: &str) -> Result<String, String> {
    let drawn = r
        .call(
            "island.wait_for",
            json!({"selector": "#log", "text": text, "timeout_ms": 20000}),
        )
        .map_err(|e| {
            // What the page had then, and whether its turn was still running (the button is
            // "cancel" while it runs): a line that never came in a turn that ended is the
            // answer's, one behind in a turn still running is the page's.
            let now = r
                .raw(
                    "island.eval",
                    json!({"js": "const l = document.getElementById('log'); \
                        const go = document.getElementById('go'); \
                        return JSON.stringify({ turn: go ? (go.dataset.act === 'cancel' ? 'running' : 'over') : null, \
                          ends: l ? l.textContent.slice(-300) : null });", "timeout_ms": 5000}),
                )
                .map_or_else(
                    |e| format!("the page then: {e}"),
                    |v| format!("the page then: {}", v.as_str().unwrap_or_default()),
                );
            format!("#log {text:?}: {e}; {now}")
        })?;
    Ok(drawn["text"].as_str().unwrap_or_default().to_string())
}

/// Waits until the chat page's turn is over: its button is "send" again, not "Durdur". An
/// answer drawn is not yet its turn's end (the hub's end comes a moment after the last words,
/// on Windows late enough to be seen): what changes at the end (the box's words, the bar, the
/// account's "Boşta", a quit that stops an idle hub) is read after this.
fn turn_over(r: &Run) -> Result<(), String> {
    r.call(
        "island.wait_for",
        json!({"selector": "#go[data-act=\"send\"]", "timeout_ms": 20000}),
    )
    .map(drop)
    .map_err(|e| format!("the turn did not end: {e}"))
}

/// A chat with the defaults, `text` sent from the chat page, and the agent's streamed echo
/// drawn; the chat's key.
fn chat(r: &Run, text: &str) -> Result<String, String> {
    let key = open_chat(r)?;
    send(r, text)?;
    drawn(r, &format!("echo: {text}"))?;
    Ok(key)
}

/// The window at the size it opens at on a large screen, 1280 × 800, once the shell page has it:
/// on a smaller screen it opens smaller (the CI's macOS: about 1000 px wide), and the panes'
/// grid has room for fewer columns of 360 px.
/// Whether GPUI draws the window into an image here (`window.render`): on macOS and Windows,
/// not on Linux, where its `render_to_image` is not implemented. A test takes no picture of the
/// whole window there.
const RENDERS: bool = !cfg!(target_os = "linux");

fn opening_size(r: &Run) -> Result<(), String> {
    r.event("ready", 0)?;
    r.call("window.resize", json!({"w": 1280.0, "h": 800.0}))?;
    for _ in 0..500 {
        let w = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return innerWidth;"}),
        )?;
        if w.as_f64().is_some_and(|w| (w - 1280.0).abs() < 1.0) {
            return Ok(());
        }
    }
    Err("the shell page did not get the window's 1280 px".into())
}

/// The agent's words keep their lines: an answer whose lines are "1", "2", "3" is drawn on three
/// lines, not as "1 2 3" (v2's Markdown joined a paragraph's lines with a space); a line ended by
/// Markdown's hard break (two spaces, a backslash) is drawn the same, the backslash not shown.
#[test]
fn an_answers_lines_are_drawn_as_lines() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "1\n2\n3  \n4\\\n5")?;
        // The answer's paragraph once its last line came.
        let until = "const ps = [...document.querySelectorAll('#log .md p')]; \
            const p = ps[ps.length - 1]; \
            return p && p.textContent.includes('5') ? p.innerHTML : null;";
        let p = r.call(
            "island.wait_for",
            json!({"until": until, "timeout_ms": 20000}),
        )?;
        assert_eq!(p["text"], "echo: 1<br>2<br>3<br>4<br>5", "{p}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The chat as design/ draws it (ajanlar): your message a bubble on the right, the agent's words
/// and steps with no head over them ("Sen", the agent's name and mark), a tool call a step on a
/// line (its verb and what it worked on, a dot on the line, how long it took at its end), not a
/// chip.
#[test]
fn the_chat_draws_your_message_on_the_right_and_the_agents_steps_on_a_line() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        send(&r, "run-subagent")?;
        drawn(&r, "echo: run-subagent")?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const log = document.getElementById('log').getBoundingClientRect(); \
                const user = document.querySelector('#log > .user'); \
                const box = user.querySelector('.box').getBoundingClientRect(); \
                const step = [...document.querySelectorAll('#log > .step')].find((s) => s.querySelector(':scope > .head:not(.sub-head)') && !s.querySelector(':scope > .diff')); \
                const st = getComputedStyle(step); \
                return JSON.stringify({ \
                  right: Math.round(log.right - parseFloat(getComputedStyle(document.getElementById('log')).paddingRight) - box.right), \
                  left: Math.round(box.left - log.left), \
                  head: [getComputedStyle(user, '::before').content, getComputedStyle(user, '::after').content, getComputedStyle(user.querySelector('time')).display], \
                  step: [st.display, st.borderLeftWidth, Math.round(step.getBoundingClientRect().width) >= Math.round(log.width * 0.8), getComputedStyle(step, '::before').content], \
                  verb: step.querySelector('.head b').textContent, \
                  took: (() => { const t = step.querySelector('.head > .t'); if (!t) return null; \
                    return [t.textContent, Math.round(step.getBoundingClientRect().right - t.getBoundingClientRect().right)]; })() });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        // The bubble ends at the right edge, far from the left.
        assert!(
            seen["right"].as_i64().is_some_and(|d| d.abs() <= 2),
            "{seen}"
        );
        assert!(seen["left"].as_i64().is_some_and(|d| d > 100), "{seen}");
        // No "SN", no agent's name, no time over it.
        assert_eq!(seen["head"], json!(["none", "none", "none"]), "{seen}");
        // A step: a line across, with its dot.
        assert_eq!(seen["step"], json!(["flex", "1px", true, "\"\""]), "{seen}");
        assert_eq!(seen["verb"], "Alt ajan başlattı", "{seen}");
        // How long it took (the hub's `endedAt`), at the line's right end ("<0,1 sn", "0,3 sn").
        let took = seen["took"][0].as_str().unwrap_or("");
        let figure = took.strip_suffix(" sn").unwrap_or("x");
        assert!(
            figure == "<0,1"
                || figure
                    .split_once(',')
                    .is_some_and(|(a, b)| a.parse::<u32>().is_ok() && b.len() == 1)
                || figure.parse::<u32>().is_ok(),
            "{seen}"
        );
        assert!(
            seen["took"][1].as_i64().is_some_and(|d| d.abs() <= 2),
            "{seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

#[test]
fn a_message_typed_into_the_chat_pane_gets_the_agents_answer_on_the_page() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = chat(&r, "merhaba").map(drop);
    r.end(steps, "quit");
}

/// A click on an element that is only out of view (its page not laid out yet for the window, as
/// on Linux a moment after a view changes) waits until it is in view, as a user would, and then
/// clicks it; one that is not seen for another reason fails at once, saying why. The page is
/// asked to look again while it waits (on the Windows runner its MutationObserver did not wake
/// for a change of the element's style).
#[test]
fn a_click_waits_for_its_element_to_come_into_view() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // Two buttons the test adds: one left of the page (no scrolling brings it in), one
        // hidden. Each look at whether the first is seen is counted.
        r.call(
            "island.eval",
            json!({"js": "for (const [id, css] of [['fa-late', 'position: fixed; left: -500px; top: 10px'], \
                ['fa-unseen', 'visibility: hidden']]) { \
                const b = document.createElement('button'); b.id = id; b.textContent = id; \
                b.style.cssText = css; b.onclick = () => { window.__faClicked = id; }; \
                document.body.append(b); } \
              const why = window.__faWhy; \
              window.__faWhy = (e) => { if (e.id === 'fa-late') window.__faLooked = (window.__faLooked || 0) + 1; \
                return why(e); }; return true;"}),
        )?;
        // (Its time is the test's: a hidden window on a loaded runner is slow to answer.)
        let sent = std::time::Instant::now();
        let click = r.c.send(
            "island.click",
            json!({"selector": "#fa-late", "timeout_ms": CALL.as_millis() as u64}),
        );
        // (The page runs the click's script before this one: it has looked, and waits, where
        // the driver can ask it to look again.)
        let then = r.call(
            "island.eval",
            json!({"js": "return [window.__faLooked > 0, window.__faClicked || null, \
                window.__faAgain ? window.__faAgain.size : null];"}),
        )?;
        assert_eq!(then, json!([true, null, 1]), "the click did not wait");
        // Where it was and the page's size are kept, for a wait that runs out to say.
        let unseen = r.call(
            "island.eval",
            json!({"js": "const u = window.__faUnseen; \
                return [u.what, u.at[0] < 0, u.view[0] === innerWidth && u.view[1] === innerHeight];"}),
        )?;
        assert_eq!(unseen, json!(["button#fa-late", true, true]));
        // In view now: the button is drawn anew where it is seen, as a page drawn again for its
        // window's size would. (Not moved: a hidden page on the macOS runner never laid a
        // moved button out again, by its style or by a rule.) The click is made.
        r.call(
            "island.eval",
            json!({"js": "const old = document.getElementById('fa-late'); \
                const b = old.cloneNode(true); b.style.left = '10px'; \
                b.onclick = () => { window.__faClicked = 'fa-late'; }; \
                old.replaceWith(b); return true;"}),
        )?;
        click.wait(CALL).map_err(|Fail { code, msg }| {
            // What the page says of the button then, for a run that fails where it cannot be
            // watched (macOS and Windows CI).
            let page = r.call(
                "island.eval",
                json!({"js": "const e = document.getElementById('fa-late'); \
                    const r = e && e.getBoundingClientRect(); \
                    return {why: e ? window.__faWhy(e) : 'gone', \
                      at: r ? [r.left, r.top, r.width, r.height].map(Math.round) : null, \
                      view: [innerWidth, innerHeight], clicked: window.__faClicked || null, \
                      looked: window.__faLooked || 0, unseen: window.__faUnseen || null, \
                      hidden: document.hidden, now: Math.round(performance.now())};"}),
            );
            format!(
                "the waiting click: {code}: {msg} after {:?}; the page then: {page:?}",
                sent.elapsed()
            )
        })?;
        assert_eq!(
            r.call(
                "island.eval",
                json!({"js": "return [window.__faClicked, window.__faAgain.size];"})
            )?,
            json!(["fa-late", 0])
        );
        // Hidden: no waiting.
        let hidden = r
            .call("island.click", json!({"selector": "#fa-unseen"}))
            .expect_err("a hidden button was clicked");
        assert!(hidden.contains("is hidden"), "{hidden}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A page's wait with `until_event` ends when the app says that event after `after`, though the
/// page has not what it waits for (a place said again may be of the size a page has: it never
/// moves then); one said already ends it at once; without the event the page's answer is the
/// wait's, as before.
#[test]
fn a_pages_wait_ends_when_the_app_says_its_event() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let after = r.seq()?;
        let never = |after: u64| {
            json!({"selector": "body", "until": "return null;",
                "until_event": {"event": "chat_slot", "after": after},
                "timeout_ms": CALL.as_millis() as u64})
        };
        let wait = r.c.send("island.wait_for", never(after));
        r.call("window.resize", json!({"w": 1100.0, "h": 720.0}))?;
        let ended = wait
            .wait(CALL)
            .map_err(|Fail { code, msg }| format!("the wait did not end: {code}: {msg}"))?;
        let seq = ended["event"]["seq"].as_u64().unwrap_or(0);
        assert_eq!(ended["event"]["name"], json!("chat_slot"), "{ended}");
        assert!(seq > after, "{ended}");
        // Said already: at once, with the first one said after `after`.
        let first = r
            .call("events", json!({}))?
            .as_array()
            .into_iter()
            .flatten()
            .find(|e| e["name"] == "chat_slot" && e["seq"].as_u64() > Some(after))
            .cloned();
        assert_eq!(
            r.call("island.wait_for", never(after))?["event"],
            json!(first)
        );
        // The page has what it waits for: its answer, no event.
        let got = r.call(
            "island.wait_for",
            json!({"selector": "body", "until": "return 'here';",
                "until_event": {"event": "no_such_event", "after": 0}, "timeout_ms": 20000}),
        )?;
        assert_eq!(got["event"], Value::Null, "{got}");
        assert_eq!(got["text"], json!("here"), "{got}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The chat page as the user sees it: the agent's mark before its answer (its initials and
/// Claude's logo, drawn from the chat's header), the composer's buttons no hub op answers
/// hidden ("/" while the agent named no commands; "+" and the work mode are shown, wired) and
/// v2's strings in Turkish for a Turkish user.
#[test]
fn the_chat_page_draws_the_agents_mark_hides_the_unwired_buttons_and_speaks_turkish() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        // The turn's end, after its answer is drawn: while it runs the box says v2's busy words
        // ("… sıraya girer"), read too early on Windows (drive.rs:691:9, run 52306526369).
        turn_over(&r)?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const css = getComputedStyle(document.documentElement); \
                const av = css.getPropertyValue('--agent-av'); \
                const b64 = (av.match(/base64,([^\"')]+)/) || [])[1]; \
                const shown = (a) => { const b = document.querySelector(`#bar [data-act=\"${a}\"]`); \
                  return b ? getComputedStyle(b).display : 'missing'; }; \
                return JSON.stringify({ name: css.getPropertyValue('--agent-name').trim(), \
                  mark: b64 ? atob(b64) : '', attach: shown('attach'), commands: shown('commands'), \
                  mode: shown('mode'), go: getComputedStyle(document.getElementById('go')).display, \
                  placeholder: document.getElementById('input').placeholder, \
                  bar: [...document.querySelectorAll('#bar button')].filter((b) => b.offsetParent !== null) \
                    .map((b) => b.dataset.act || b.id) });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        let name = seen["name"]
            .as_str()
            .unwrap_or("")
            .trim_matches('"')
            .to_string();
        assert!(!name.is_empty(), "no agent name: {seen}");
        let mark = seen["mark"].as_str().unwrap_or("");
        let initials: String = name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        assert!(
            mark.contains(&format!(">{initials}</text>")),
            "no initials in {mark}"
        );
        assert!(mark.contains("<image"), "no logo in the mark: {mark}");
        // "/" with no commands named; "+" is wired (attach.pick): shown.
        assert_eq!(seen["commands"], "none", "commands is shown: {seen}");
        assert_ne!(
            seen["attach"], "none",
            "the attach button is hidden: {seen}"
        );
        // The work mode is wired (chat.option): shown, the agent offering its modes.
        assert_ne!(seen["mode"], "none", "the work mode is hidden: {seen}");
        assert_ne!(seen["go"], "none", "the send button stays: {seen}");
        assert_eq!(seen["placeholder"], "Ajana yaz…", "v2's Turkish strings");
        // design/'s bar: the clip, the model (and its effort), the mode, then send at the end.
        assert_eq!(
            seen["bar"],
            json!(["attach", "settings", "mode", "send"]),
            "{seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat on an account that is not signed in never starts: under the hub's notice (the
/// command to sign in, then send again) the page offers nothing else, neither "Yarım kaldı ·
/// Devam et" nor "Yeniden başlat" (no work had begun), and its row in the list says "Başlamadı ·
/// giriş gerekli" (the hub's outcome not_started). With no stand-in agent: the hub checks
/// the sign-in only for the real one, and never gets as far as starting it. What the agent
/// runs on is installed ([`Scratch::tools`]): the sign-in is the step missing.
#[test]
fn a_chat_waiting_for_a_sign_in_offers_only_to_sign_in() {
    let s = Scratch::new();
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let tools: Vec<(&str, String)> = s
        .tools()
        .into_iter()
        .map(|(k, v)| (k, v.to_string_lossy().into_owned()))
        .collect();
    let mut env = vec![("FAUSTIAN_TEST_ACP", "")];
    env.extend(tools.iter().map(|(k, v)| (*k, v.as_str())));
    let r = Run::start_with(&s, &drv, &env);
    let steps = (|| {
        open_chat(&r)?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .notice.fa-failed", "text": "giriş yapmamış",
                "timeout_ms": 20000}),
        )?;
        let offered = r.call(
            "island.eval",
            json!({"js": "return JSON.stringify({ \
                tail: (document.querySelector('#log .tail') || {}).className || '', \
                goOn: !!document.querySelector('[data-act=\"continueTurn\"]'), \
                restart: !!document.querySelector('[data-act=\"restart\"]'), \
                words: document.body.innerText.includes('Yarım kaldı') });"}),
        )?;
        let offered: Value = serde_json::from_str(offered.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {offered}"))?;
        assert_eq!(offered["goOn"], false, "{offered}");
        assert_eq!(offered["restart"], false, "{offered}");
        assert_eq!(offered["words"], false, "{offered}");
        assert!(
            !offered["tail"].as_str().unwrap_or("").contains("outcome"),
            "{offered}"
        );
        // Its row in the list says it never started and why, with nothing to go on with.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l3",
                "text": "Başlamadı · giriş gerekli", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the row does not say it never started: {e}"))?;
        let row = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const l = document.querySelector('#root .ajan .list .it .l3'); \
                return JSON.stringify({ text: l.textContent, onward: !!l.querySelector('.onward') });"}),
        )?;
        let row: Value = serde_json::from_str(row.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {row}"))?;
        assert_eq!(row["onward"], false, "{row}");
        assert!(
            !row["text"].as_str().unwrap_or("").contains("Yarım kaldı"),
            "{row}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A file dropped on the chat or pasted into its message box is not taken by v2's own page (which
/// would read it whole in the same event and post it as `dropFile`, which nothing carries): the
/// app's tray takes it instead, of any type, and it goes with the next message as data, the agent
/// getting a link to the copy the hub kept in the chat's folder (named by its path from it, a
/// second of the same name `-2`). The page looks as if it takes it (v2's "dropping"); a paste of
/// files alone pastes no text, one with text still pastes. One larger than the limit
/// `chat.dropMax` (5 MB here) comes back, and the box names the most and the setting. (Images:
/// `a_pasted_image_goes_with_the_message`.)
#[test]
fn the_chat_page_takes_no_dropped_or_pasted_file() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_OPS", "1")]);
    let steps = (|| {
        open_chat(&r)?;
        let seen = r.call(
            "island.eval",
            json!({"js": "window.__read = 0; \
                class Watched extends File { arrayBuffer() { window.__read++; return super.arrayBuffer(); } } \
                const dt = new DataTransfer(); dt.items.add(new Watched(['x'], 'a.txt', {type: 'text/plain'})); \
                const fire = (kind) => { const e = new DragEvent(kind, {bubbles: true, cancelable: true, dataTransfer: dt}); \
                  document.getElementById('log').dispatchEvent(e); return e; }; \
                fire('dragenter'); fire('dragover'); \
                const dropping = document.body.classList.contains('dropping'); \
                fire('drop'); \
                const input = document.getElementById('input'); \
                const paste = new ClipboardEvent('paste', {bubbles: true, cancelable: true, clipboardData: dt}); \
                input.dispatchEvent(paste); \
                const both = new DataTransfer(); both.setData('text/plain', 'metin'); \
                both.items.add(new Watched(['y'], 'b.pdf', {type: 'application/pdf'})); \
                const withText = new ClipboardEvent('paste', {bubbles: true, cancelable: true, clipboardData: both}); \
                input.dispatchEvent(withText); \
                return JSON.stringify({ files: dt.files.length, dropping, \
                  pasteFiles: paste.clipboardData ? paste.clipboardData.files.length : -1, \
                  pastePrevented: paste.defaultPrevented, textPrevented: withText.defaultPrevented, \
                  textFiles: withText.clipboardData ? withText.clipboardData.files.length : -1, \
                  read: window.__read, \
                  note: (document.querySelector('#composer .fa-attach-note') || {}).textContent || '' });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        assert_eq!(seen["files"], 1, "the test's drag has its file: {seen}");
        assert_eq!(seen["dropping"], true, "{seen}");
        // A paste of files alone does nothing; one with text pastes the text.
        assert_eq!(
            (&seen["pasteFiles"], &seen["textFiles"]),
            (&json!(1), &json!(1)),
            "the test's pastes have their files: {seen}"
        );
        assert_eq!(seen["pastePrevented"], true, "{seen}");
        assert_eq!(seen["textPrevented"], false, "{seen}");
        // v2 starts reading a file it takes at once, in the same event (to send it on); the
        // tray reads it only once the host gave it a token.
        assert_eq!(
            seen["read"], 0,
            "v2's page read the file to send it on: {seen}"
        );
        assert_eq!(seen["note"], "", "the box refuses nothing: {seen}");
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach",
                "until": "return document.querySelectorAll('#composer .fa-attach .fa-chip.ready').length === 3 || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the dropped and pasted files are not ready to go: {e}"))?;
        send(&r, "dosyalar")?;
        drawn(&r, "[link .faustian/attachments/b.pdf ")?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const u = [...document.querySelectorAll('#log .user')].pop(); \
                return JSON.stringify({ sent: [...u.querySelectorAll('.fa-sent .fa-chip')].map(c => c.textContent), \
                  echo: [...document.querySelectorAll('#log .step .md')].map(n => n.textContent).join('\\n') });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        assert_eq!(
            seen["sent"],
            json!([
                "▤@.faustian/attachments/a.txt",
                "▤@.faustian/attachments/a-2.txt",
                "▤@.faustian/attachments/b.pdf"
            ]),
            "{seen}"
        );
        let echo = seen["echo"].as_str().unwrap_or_default();
        for name in ["a.txt", "a-2.txt"] {
            let link = format!("[link .faustian/attachments/{name} file://");
            assert_eq!(echo.matches(&link).count(), 1, "{echo}");
        }
        assert!(echo.contains(".pdf application/pdf]"), "{echo}");
        // One larger than the limit comes back, and the box says the most and its setting.
        let hub = s.client(&rt);
        rt.block_on(hub.call_raw("test.limit", json!({"key": "chat.dropMax", "value": 5})))
            .map_err(|e| format!("test.limit: {e}"))?;
        r.call(
            "island.eval",
            json!({"js": "const dt = new DataTransfer(); \
                dt.items.add(new File([new Uint8Array(6 * 1024 * 1024)], 'big.pdf', {type: 'application/pdf'})); \
                document.getElementById('input').dispatchEvent(new ClipboardEvent('paste', \
                  {bubbles: true, cancelable: true, clipboardData: dt})); return true;"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-chip.ready", "text": "big.pdf",
                "timeout_ms": 30000}),
        )?;
        send(&r, "büyük")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-attach-note[role=status]",
                "text": "\"big.pdf\" 6.0 MB; en çok 5 MB olabilir (ayar: chat.dropMax).",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the box does not say the hub's most: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message longer than the hub's `chat.draftMax` (set here as the user sets it, `limits.set`)
/// comes back to the box whole, and the box names the limit; a draft longer than a frozen page's
/// state carries (15,000 characters, v3's old cut) comes back whole with the page.
#[test]
fn a_message_longer_than_chat_draft_max_comes_back_whole_and_the_box_names_the_limit() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let hub = s.client(&rt);
        rt.block_on(hub.call_raw(
            "limits.set",
            json!({"key": "chat.draftMax", "value": 10_000}),
        ))
        .map_err(|e| format!("limits.set: {e}"))?;
        r.call(
            "island.eval",
            json!({"js": "const i = document.getElementById('input'); i.value = 'a'.repeat(10001); \
                i.dispatchEvent(new Event('input')); return true;"}),
        )?;
        r.call("island.click", json!({"selector": "#go"}))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-attach-note[role=status]",
                "text": "Mesaj 10001 karakter; en çok 10000 karakter olabilir (ayar: chat.draftMax).",
                "timeout_ms": 20000}),
        )
        .map_err(|e| {
            let now = r.raw("island.eval", json!({"js": "return JSON.stringify({ v: document.getElementById('input').value.length, \
                n: (document.querySelector('#composer .fa-attach-note') || {}).textContent || null, \
                log: document.getElementById('log').textContent.slice(-300) });"}));
            format!("the box does not name the limit: {e}; {now:?}")
        })?;
        let back = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('input').value.length;"}),
        )?;
        assert_eq!(back, 10_001, "the whole message back in the box");
        // A draft longer than a frozen page's state carries (15,000 characters) comes back
        // whole when the page is made again: from the pane's copy, not cut short.
        r.call(
            "island.eval",
            json!({"js": "const i = document.getElementById('input'); i.value = 'b'.repeat(20001); \
                i.dispatchEvent(new Event('input')); return true;"}),
        )?;
        let after = r.seq()?;
        r.call("chat.freeze", json!({}))?;
        let frozen = r.event("chat_frozen", after)?;
        assert_eq!(frozen["saved"], true, "{frozen}");
        let after = r.seq()?;
        r.call("chat.thaw", json!({}))?;
        r.event("chat_ready", after)?;
        let back = r.call(
            "island.wait_for",
            json!({"selector": "#log", "timeout_ms": 10000, "until":
                "const v = document.getElementById('input').value; \
                 return v.length === 20001 && /^b+$/.test(v) ? 'whole' : null;"}),
        );
        let now = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('input').value.length;"}),
        );
        assert!(back.is_ok(), "the long draft back whole: {now:?}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message typed past the hub's `chat.draftMax` (set before the chat opens, as the user sets
/// it) is said beside the box while it is, before anything is sent, and nothing is cut; back at
/// the limit the words go.
#[test]
fn a_message_typed_past_chat_draft_max_is_said_beside_the_box_until_it_is_back_at_the_limit() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        let hub = s.client(&rt);
        rt.block_on(hub.call_raw(
            "limits.set",
            json!({"key": "chat.draftMax", "value": 10_000}),
        ))
        .map_err(|e| format!("limits.set: {e}"))?;
        open_chat(&r)?;
        let note = "#composer .fa-attach .fa-attach-note[role=status]";
        let type_in = |n: usize| {
            r.call(
                "island.eval",
                json!({"js": format!("const i = document.getElementById('input'); \
                    i.value = 'a'.repeat({n}); i.dispatchEvent(new Event('input')); return true;")}),
            )
        };
        let now = || {
            r.raw("island.eval", json!({"js": "return JSON.stringify({ v: document.getElementById('input').value.length, \
                n: (document.querySelector('#composer .fa-attach-note') || {}).textContent || null });"}))
        };
        type_in(10_001)?;
        r.call(
            "island.wait_for",
            json!({"selector": note,
                "text": "Mesaj 10001 karakter; en çok 10000 karakter olabilir (ayar: chat.draftMax).",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the box does not say the limit while typing: {e}; {:?}", now()))?;
        let kept = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('input').value.length;"}),
        )?;
        assert_eq!(kept, 10_001, "nothing cut");
        type_in(10_000)?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer", "timeout_ms": 10000, "until":
                "const n = document.querySelector('#composer .fa-attach-note'); \
                 return n && n.isConnected && !n.closest('[hidden]') ? null : 'gone';"}),
        )
        .map_err(|e| format!("the words stay at the limit: {e}; {:?}", now()))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Every request the chat page asks the host (`req: true`: `clip.readFiles` from
/// chat-compat.js, `attach.*` from the tray, `chat.fetchEarlier`) gets an answer on every system:
/// after `ANSWERED_WAIT` the requests still unanswered are counted, and there may be none.
/// `clip.readFiles` with no paste key is refused with `clip_no_paste_key`, on macOS
/// and Windows at once (the page asks for it on Linux only, but one asked is answered there too).
/// The count is read by the window, not by the page's own timeout: a hidden window's page timers
/// run late.
#[test]
fn every_request_of_the_chat_page_is_answered() {
    /// How long the requests have for their answers, together.
    const ANSWERED_WAIT: u64 = 20_000;
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        r.call(
            "island.eval",
            json!({"js": "const ask = [['clip.readFiles', {}], \
                  ['attach.begin', {}], ['attach.chunk', {token: 'none', seq: 0, data: ''}], \
                  ['attach.end', {token: 'none'}], ['chat.fetchEarlier', {before: 'none', count: 1}]]; \
                window.__asked = ask.map(([t]) => t); window.__answered = {}; \
                for (const [t, b] of ask) { \
                  window.faustianBridge.request(t, b, 600000).then( \
                    (r) => { window.__answered[t] = r.ok ? 'ok' : (r.err && r.err.msg) || 'refused'; }, \
                    (e) => { window.__answered[t] = 'failed: ' + String(e); }); } \
                return true;"}),
        )?;
        // No answer within the wait is the check's answer: the count below says which.
        let _ = r.call(
            "island.wait_for",
            json!({"selector": "body", "timeout_ms": ANSWERED_WAIT,
                "until": "return Object.keys(window.__answered).length === window.__asked.length || null;"}),
        );
        let seen = r.call(
            "island.eval",
            json!({"js": "return JSON.stringify({ answered: window.__answered, \
                unanswered: window.__asked.filter((t) => !(t in window.__answered)) });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        let unanswered = seen["unanswered"].as_array().map_or(usize::MAX, Vec::len);
        assert_eq!(
            unanswered, 0,
            "requests of the chat page left unanswered for {ANSWERED_WAIT} ms: {seen}"
        );
        assert_eq!(
            seen["answered"]["clip.readFiles"], "clip_no_paste_key",
            "the clipboard read with no paste key: {seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An image pasted into the message box (or dropped on the chat) is shown as a chip above it and
/// goes with the next message: the agent gets it as an image (the stand-in says so after its
/// echo), the sent message shows it as a chip under its text, and the box is empty again. Its ✕
/// takes one off before it goes.
#[test]
fn a_pasted_image_goes_with_the_message() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let paste = |name: &str| {
            r.call(
                "island.eval",
                json!({"js": format!("const dt = new DataTransfer(); \
                    dt.items.add(new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], {}, {{type: 'image/png'}})); \
                    const e = new ClipboardEvent('paste', {{bubbles: true, cancelable: true, clipboardData: dt}}); \
                    document.getElementById('input').dispatchEvent(e); return e.defaultPrevented;", json!(name))}),
            )
        };
        assert_eq!(paste("shot.png")?, true, "an image alone pastes no text");
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-chip.ready", "text": "shot.png",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no chip for the pasted image: {e}"))?;
        // A second one, taken off with its ✕.
        paste("other.png")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach",
                "until": "return document.querySelectorAll('#composer .fa-attach .fa-chip.ready').length === 2 || null;",
                "timeout_ms": 20000}),
        )?;
        r.call(
            "island.eval",
            json!({"js": "[...document.querySelectorAll('#composer .fa-chip')]\
                .find(c => c.textContent.includes('other.png')).querySelector('.fa-chip-x').click(); return true;"}),
        )?;
        send(&r, "bak")?;
        drawn(&r, "[image image/png, 8 bytes]")?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const u = [...document.querySelectorAll('#log .user')].pop(); \
                return JSON.stringify({ sent: [...u.querySelectorAll('.fa-sent .fa-chip')].map(c => c.textContent), \
                  left: document.querySelectorAll('#composer .fa-attach .fa-chip').length });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        // By its path from the chat's folder, where the hub copied it (v2's saveDropped).
        assert_eq!(
            seen["sent"],
            json!(["▣@.faustian/attachments/shot.png"]),
            "{seen}"
        );
        assert_eq!(seen["left"], 0, "{seen}");
        let echo = r.call(
            "island.eval",
            json!({"js": "return [...document.querySelectorAll('#log .step .md')].map(n => n.textContent).join('\\n');"}),
        )?;
        let echo = echo.as_str().unwrap_or_default();
        assert_eq!(echo.matches("[image ").count(), 1, "one image went: {echo}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The composer's "+" (shown) opens the system's file picker (`attach.pick`, reported as
/// `pick_files`); under the driver no panel opens and `files.pick` gives the paths instead. A
/// picker closed with nothing picked changes nothing. Each file picked is a chip at once, of
/// any size (it goes by its path: the hub reads it), and goes with the next message: the agent
/// gets each as a link to it (the hub gives a file by its path so, an image too). A folder
/// picked is not taken, and the box says why.
#[test]
fn files_picked_with_the_plus_go_with_the_message_by_their_path() {
    let s = Scratch::new();
    std::fs::create_dir_all(s.work()).unwrap();
    let big = s.work().join("big.pdf");
    std::fs::write(&big, vec![0u8; 20 * 1024 * 1024]).unwrap();
    let shot = s.work().join("shot.png");
    std::fs::write(&shot, [137, 80, 78, 71, 13, 10, 26, 10]).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let after = r.seq()?;
        let pressed = r.call(
            "island.eval",
            json!({"js": "const b = document.querySelector('#bar [data-act=attach]'); \
                if (!b) return 'none'; if (b.offsetParent === null) return 'hidden'; \
                b.click(); return 'pressed';"}),
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_files", after)?;
        r.call("files.pick", json!({"paths": []}))?;
        let picked = r.event("files_picked", after)?;
        assert_eq!(picked["count"], 0, "{picked}");
        let after = r.seq()?;
        let folder = s.work().display().to_string();
        r.call(
            "files.pick",
            json!({"paths": [big.display().to_string(), shot.display().to_string(), folder]}),
        )?;
        let picked = r.event("files_picked", after)?;
        assert_eq!(picked["count"], 3, "{picked}");
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach",
                "until": "return document.querySelectorAll('#composer .fa-attach .fa-chip.ready').length === 2 || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no chips for the picked files: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-attach-note[role=status]",
                "text": "Klasör eklenemez", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the box does not say a folder is not taken: {e}"))?;
        let chips = r.call(
            "island.eval",
            json!({"js": "return JSON.stringify([...document.querySelectorAll('#composer .fa-attach .fa-chip')]\
                .map(c => c.textContent));"}),
        )?;
        assert_eq!(chips, json!("[\"▤big.pdf✕\",\"▤shot.png✕\"]"));
        send(&r, "seçtim")?;
        // From outside the chat's folder: copied into it, each link named by its path from it.
        let echo = drawn(&r, "[link .faustian/attachments/shot.png file://")?;
        assert!(
            echo.contains("echo: seçtim [link .faustian/attachments/big.pdf file://"),
            "{echo}"
        );
        let left = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#composer .fa-attach .fa-chip').length;"}),
        )?;
        assert_eq!(left, 0);
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A file dropped on the chat island (macOS and Linux: the host takes the drop, the page sees no
/// `drop`; `island.drop` is what the engine's drag handler does on one) goes by its path, as a
/// picked one does: a chip at once, of any size, sent with the next message as a link to it,
/// wherever on the page it fell (here on the conversation, not the message box). A folder dropped
/// is not taken, and the box says why. The page's drop look ("dropping", from the drag coming
/// in) ends with the files added. On Windows the island takes no drop and the page reads it as
/// data (`the_chat_page_takes_no_dropped_or_pasted_file`).
#[test]
fn files_dropped_on_the_chat_go_with_the_message_by_their_path() {
    let s = Scratch::new();
    std::fs::create_dir_all(s.work()).unwrap();
    let big = s.work().join("big.pdf");
    std::fs::write(&big, vec![0u8; 20 * 1024 * 1024]).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // The drag comes in: the page shows it takes it.
        let dropping = r.call(
            "island.eval",
            json!({"js": "const dt = new DataTransfer(); \
                dt.items.add(new File(['x'], 'big.pdf', {type: 'application/pdf'})); \
                for (const kind of ['dragenter', 'dragover']) document.getElementById('log')\
                  .dispatchEvent(new DragEvent(kind, {bubbles: true, cancelable: true, dataTransfer: dt})); \
                return document.body.classList.contains('dropping');"}),
        )?;
        assert_eq!(dropping, true);
        let after = r.seq()?;
        let folder = s.work().display().to_string();
        let taken = r.call(
            "island.drop",
            json!({"island": "chat", "x": 40, "y": 40,
                "paths": [big.display().to_string(), folder]}),
        )?;
        assert_eq!(taken["taken"], !cfg!(windows), "{taken}");
        if cfg!(windows) {
            return Ok(());
        }
        let dropped = r.event("files_dropped", after)?;
        assert_eq!(dropped["island"], "chat", "{dropped}");
        assert_eq!(dropped["count"], 2, "{dropped}");
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-chip.ready", "text": "big.pdf",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no chip for the dropped file: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-attach-note[role=status]",
                "text": "Klasör eklenemez", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the box does not say a folder is not taken: {e}"))?;
        let still = r.call(
            "island.eval",
            json!({"js": "return document.body.classList.contains('dropping');"}),
        )?;
        assert_eq!(
            still, false,
            "the page still looks as if a drag were over it"
        );
        send(&r, "bıraktım")?;
        // From outside the chat's folder: copied into it, the link named by its path from it.
        drawn(
            &r,
            "echo: bıraktım [link .faustian/attachments/big.pdf file://",
        )
        .map_err(|e| format!("the message went without the dropped file: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// v2's saveDropped (9m2nc5): a file dropped on the chat from outside the chat's folder, and an
/// image pasted with a name that tries to leave it, are copied into the folder, under
/// `.faustian/attachments`: only the file dropped (nothing beside it is read), each named safely
/// (no folder, no `..`, no invisible character), in a folder git ignores by its own
/// `.gitignore` (the project's is left as it was). The agent's link and the sent message's chip
/// say the copy's path from the folder (`@.faustian/attachments/…`). The chat deleted, its copies
/// go, and nothing else in that folder does. (On Windows the island takes no drop: the file is
/// pasted.) A picture of the sent message goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn a_dropped_or_pasted_file_is_copied_into_the_chats_folder_which_git_ignores() {
    let s = Scratch::new();
    let folder = s.user();
    s.git(&folder, &["init", "-q"]);
    std::fs::write(folder.join(".gitignore"), "target\n").unwrap();
    let outside = s.dir.path().join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    let notes = outside.join("my notes\u{200b}.txt");
    std::fs::write(&notes, "remember").unwrap();
    std::fs::write(outside.join("beside.txt"), "not this").unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let key = open_chat(&r)?;
        let paste = |name: &str, bytes: &str, mime: &str| {
            r.call(
                "island.eval",
                json!({"js": format!("const dt = new DataTransfer(); \
                    dt.items.add(new File([new Uint8Array({bytes})], {}, {{type: {}}})); \
                    document.getElementById('input').dispatchEvent(new ClipboardEvent('paste', \
                      {{bubbles: true, cancelable: true, clipboardData: dt}})); return true;",
                    json!(name), json!(mime))}),
            )
        };
        if cfg!(windows) {
            paste(
                "my notes\u{200b}.txt",
                "[114,101,109,101,109,98,101,114]",
                "text/plain",
            )?;
        } else {
            let after = r.seq()?;
            r.call(
                "island.drop",
                json!({"island": "chat", "x": 40, "y": 40,
                    "paths": [notes.display().to_string()]}),
            )?;
            r.event("files_dropped", after)?;
        }
        paste(
            "../../evil shot.png",
            "[137,80,78,71,13,10,26,10]",
            "image/png",
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach",
                "until": "return document.querySelectorAll('#composer .fa-attach .fa-chip.ready').length === 2 || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the dropped and pasted files are not ready to go: {e}"))?;
        send(&r, "kopyala")?;
        let echo = drawn(&r, "[image image/png, 8 bytes]")?;
        let copies = folder.join(".faustian").join("attachments");
        // file:///…/my-notes.txt (forward slashes on Windows too; the scratch path has no
        // character a URI escapes). Pasted on Windows, it has the type the page gave it.
        let at = copies
            .join("my-notes.txt")
            .display()
            .to_string()
            .replace('\\', "/");
        let link = format!(
            "[link .faustian/attachments/my-notes.txt file://{}{at}{}]",
            if at.starts_with('/') { "" } else { "/" },
            if cfg!(windows) { " text/plain" } else { "" }
        );
        assert!(echo.contains(&link), "{link} in {echo}");
        let sent = r.call(
            "island.eval",
            json!({"js": "const u = [...document.querySelectorAll('#log .user')].pop(); \
                return JSON.stringify([...u.querySelectorAll('.fa-sent .fa-chip')].map(c => c.textContent).sort());"}),
        )?;
        assert_eq!(
            sent,
            json!(
                "[\"▣@.faustian/attachments/evil-shot.png\",\"▤@.faustian/attachments/my-notes.txt\"]"
            ),
            "each by its path from the chat's folder"
        );
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("attachments-copied.png")}),
            )?;
        }
        let names = |dir: &std::path::Path| {
            let mut n: Vec<String> = std::fs::read_dir(dir)
                .map(|d| {
                    d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            n.sort();
            n
        };
        assert_eq!(
            names(&copies),
            [".gitignore", "evil-shot.png", "my-notes.txt"]
        );
        assert_eq!(
            std::fs::read_to_string(copies.join("my-notes.txt")).unwrap(),
            "remember"
        );
        assert_eq!(
            std::fs::read_to_string(copies.join(".gitignore")).unwrap(),
            "*\n"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join(".gitignore")).unwrap(),
            "target\n",
            "the project's own .gitignore is not touched"
        );
        assert_eq!(names(&folder.join(".faustian")), ["attachments"]);
        let seen = s.git(&folder, &["status", "--porcelain", "--untracked-files=all"]);
        assert!(
            seen.contains("?? .gitignore") && !seen.contains(".faustian"),
            "git sees no copy (the stand-in's own files aside): {seen}"
        );
        s.git(
            &folder,
            &["check-ignore", "-q", ".faustian/attachments/my-notes.txt"],
        );
        assert_eq!(names(&outside), ["beside.txt", "my notes\u{200b}.txt"]);
        // The chat deleted: its copies go, the user's file beside them stays.
        std::fs::write(copies.join("mine.txt"), "the user's").unwrap();
        let hub = s.client(&rt);
        rt.block_on(hub.call_raw("chat.forget", json!({"chat": key})))
            .map_err(|e| format!("chat.forget: {e}"))?;
        assert_eq!(names(&copies), [".gitignore", "mine.txt"]);
        assert!(notes.exists(), "the dropped file itself is the user's");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message with an image the hub cannot keep (the chat's folder for copies is a file here) comes
/// back to the message box, and the box says why in the user's language (chat.draft {note}).
#[test]
fn a_message_whose_image_the_hub_cannot_keep_comes_back_with_why() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // The chat's folder for copies is a file here.
        let kept = s.user().join(".faustian").join("attachments");
        std::fs::create_dir_all(s.user().join(".faustian")).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&kept);
        std::fs::write(&kept, b"not a folder").map_err(|e| e.to_string())?;
        r.call(
            "island.eval",
            json!({"js": "const dt = new DataTransfer(); \
                dt.items.add(new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], 'shot.png', {type: 'image/png'})); \
                document.getElementById('input').dispatchEvent(new ClipboardEvent('paste', \
                  {bubbles: true, cancelable: true, clipboardData: dt})); return true;"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-chip.ready", "text": "shot.png",
                "timeout_ms": 20000}),
        )?;
        send(&r, "bak")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-attach-note[role=status]",
                "text": "\"shot.png\" saklanamadı", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the box does not say why the message came back: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#input",
                "until": "return document.getElementById('input').value.includes('bak') || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the text did not come back to the box: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat whose agent cannot start ends failed with the hub's reason and what to do in its last
/// notice; the page draws that one as an error (not v2's small faint notice), selectable.
#[test]
fn a_chat_whose_agent_cannot_start_shows_why_as_an_error() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let missing = s.dir.path().join("no-such-agent");
    let missing = missing.to_str().unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_ACP", missing)]);
    let steps = (|| {
        open_chat(&r)?;
        let failed = r.call(
            "island.wait_for",
            json!({"selector": "#log > .notice.fa-failed", "text": "mesajını yeniden gönder",
                "timeout_ms": 20000}),
        )?;
        let text = failed["text"].as_str().unwrap_or_default().to_string();
        let seen = r.call(
            "island.eval",
            json!({"js": "const ns = document.querySelectorAll('#log > .notice'); \
                const n = ns[ns.length - 1]; const c = getComputedStyle(n); \
                return JSON.stringify({ marked: n.classList.contains('fa-failed'), \
                  others: document.querySelectorAll('#log > .notice.fa-failed').length, \
                  color: c.color, border: c.borderTopStyle, select: c.userSelect || c.webkitUserSelect, \
                  size: c.fontSize });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        assert_eq!(seen["marked"], true, "the last notice: {seen}; {text}");
        assert_eq!(seen["others"], 1, "only the reason: {seen}");
        assert_eq!(seen["border"], "solid", "{seen}");
        assert_eq!(seen["size"], "13px", "{seen}");
        assert_ne!(seen["select"], "none", "{seen}");
        // Not v2's faint notice colour: red more than anything else.
        let rgb: Vec<u32> = seen["color"]
            .as_str()
            .unwrap_or("")
            .trim_start_matches("rgb(")
            .trim_end_matches(')')
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        assert!(
            rgb.len() >= 3 && rgb[0] > rgb[1] + 40 && rgb[0] > rgb[2] + 40,
            "{seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The work mode ("Kip") on the chat page: shown once the agent offers its modes,
/// its menu holds the ones that ask (not those that act without asking), then Faustian's auto
/// approval in a section of its own, and a pick reaches the agent (`chat.option`).
#[test]
fn the_work_mode_is_picked_on_the_chat_page_and_reaches_the_agent() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        // Its turn over: the bar is drawn again at the end, and a click before it can land on
        // the button it replaces.
        turn_over(&r)?;
        r.call(
            "island.wait_for",
            json!({"selector": "html:not(.fa-no-mode) #bar [data-act=\"mode\"]", "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"selector": "#bar [data-act=\"mode\"]"}),
        )?;
        let menu = r.call(
            "island.eval",
            json!({"js": "const shown = (e) => getComputedStyle(e).display !== 'none'; \
                const m = document.getElementById('menu'); \
                return JSON.stringify({ open: !m.hidden, \
                  heads: [...m.querySelectorAll('h6')].filter(shown).map((e) => e.textContent.trim()), \
                  items: [...m.querySelectorAll('.it')].filter(shown).map((e) => e.textContent.trim()) });"}),
        )?;
        let menu: Value = serde_json::from_str(menu.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {menu}"))?;
        assert_eq!(menu["open"], true, "{menu}");
        assert_eq!(menu["heads"], json!(["Kip", "Faustian"]), "{menu}");
        let items: Vec<String> = menu["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| i.as_str().map(str::to_string))
            .collect();
        assert!(items.iter().any(|i| i.contains("Her şeyi sor")), "{menu}");
        assert!(items.iter().any(|i| i.contains("Önce plan")), "{menu}");
        assert!(
            items.iter().any(|i| i.contains("İzinleri otomatik onayla")),
            "{menu}"
        );
        assert_eq!(
            items.len(),
            3,
            "only the modes that ask, and the auto approval: {menu}"
        );

        r.call(
            "island.eval",
            json!({"js": "const it = [...document.querySelectorAll('#menu .it')] \
                .find((e) => e.textContent.includes('Önce plan')); it.click(); return 'ok';"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#bar [data-act=\"mode\"]", "text": "Önce plan", "timeout_ms": 20000}),
        )?;
        send(&r, "options?")?;
        drawn(&r, "mode=plan")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// What a real agent's turn holds, drawn as v2 draws it: a command's card with its purpose, its
/// input and output, an edit's card with its diff (file name, counts, the changed lines), and a code block
/// in the answer with its own copy button.
#[test]
fn tool_cards_diffs_and_code_blocks_are_drawn_as_v2_draws_them() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // How a change's lines are first drawn (the first line number the log has).
        r.call(
            "island.eval",
            json!({"js": "window.faFirstLn = null; \
                new MutationObserver(() => { if (window.faFirstLn !== null) return; \
                  const n = document.querySelector('#log .diff .lines .l .ln'); \
                  if (n) window.faFirstLn = n.textContent; }) \
                  .observe(document.getElementById('log'), { childList: true, subtree: true }); \
                return true;"}),
        )?;
        send(&r, "run-tools\n```rust\nfn main() {}\n```")?;
        drawn(&r, "echo: run-tools")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .step.ok .diff", "timeout_ms": 20000}),
        )?;
        let page = r.call(
            "island.eval",
            json!({"js": "const steps = [...document.querySelectorAll('#log > .step')] \
                  .filter((n) => n.querySelector(':scope > .head')); \
                const card = (n) => ({ cls: n.className, \
                  verb: (n.querySelector('.head b') || {}).textContent || '', \
                  what: (n.querySelector('.head .sum, .head .path') || {}).textContent || '', \
                  io: [...n.querySelectorAll('.io .row')].map((r) => r.textContent), \
                  diff: n.querySelector('.diff') ? { name: n.querySelector('.diff .dh span').textContent, \
                    add: n.querySelector('.diff .add').textContent, del: n.querySelector('.diff .del').textContent, \
                    lines: [...n.querySelectorAll('.diff .l')].map((l) => l.className + '|' + l.textContent) } : null }); \
                const pre = document.querySelector('#log .md pre'); \
                return JSON.stringify({ cards: steps.map(card), \
                  code: pre ? { text: pre.querySelector('code') ? pre.querySelector('code').textContent : pre.textContent, \
                    copy: !!pre.querySelector('button.copy') } : null });"}),
        )?;
        let page: Value = serde_json::from_str(page.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {page}"))?;
        let cards = page["cards"].as_array().cloned().unwrap_or_default();
        // A command's card says what it is for (the agent's description) on its line; the
        // command itself is its input.
        let ls = cards
            .iter()
            .find(|c| c["io"].to_string().contains("ls -la"))
            .ok_or(format!("the command's card: {page}"))?;
        assert!(
            ls["what"].as_str().unwrap_or("").contains("List the files"),
            "{ls}"
        );
        let io = ls["io"].to_string();
        assert!(io.contains("IN") && io.contains("ls -la"), "{ls}");
        assert!(io.contains("OUT") && io.contains("file-a"), "{ls}");
        let edit = cards
            .iter()
            .find(|c| !c["diff"].is_null())
            .ok_or(format!("the edit's card: {page}"))?;
        assert!(
            edit["what"].as_str().unwrap_or("").contains("notes.md"),
            "{edit}"
        );
        let d = &edit["diff"];
        assert_eq!(
            (d["name"].as_str(), d["add"].as_str(), d["del"].as_str()),
            (Some("notes.md"), Some("+1"), Some("−1")),
            "{edit}"
        );
        // v2's skin (chat-skin.js) draws the lines with their numbers, marked by class: from the
        // line the agent said the edit is at (its `locations`, line 2), as v2's shell told it,
        // numbered when first drawn (not drawn without numbers and numbered a moment later).
        let first = r.call("island.eval", json!({"js": "return window.faFirstLn;"}))?;
        assert_eq!(first, "2", "the change's first drawing: {first}");
        let lines = d["lines"].to_string();
        assert!(lines.contains("l d|2old"), "{edit}");
        assert!(lines.contains("l a|2new"), "{edit}");
        let code = &page["code"];
        assert!(
            code["text"].as_str().unwrap_or("").contains("fn main() {}"),
            "{page}"
        );
        assert_eq!(code["copy"], true, "{page}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// MCP servers the agent says did not start are one line of the chat, as v2 draws it: how
/// many and their names, and when opened what each needs (a sign-in, or it did not start), in
/// v2's own words. The agent's words on why are not shown: they may carry a path.
#[test]
fn the_mcp_line_names_the_servers_that_did_not_start() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "say-mcp")?;
        drawn(&r, "echo: say-mcp")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .mcpline .thought", "timeout_ms": 20000}),
        )?;
        let line = r.call(
            "island.eval",
            json!({"js": "const l = [...document.querySelectorAll('#log .mcpline')]; \
                const t = l[0].querySelector('.thought'); \
                return JSON.stringify({ n: l.length, head: t.firstChild.textContent, \
                  rows: [...t.querySelectorAll('.body > div')].map((d) => d.textContent), \
                  all: l[0].textContent });"}),
        )?;
        let line: Value = serde_json::from_str(line.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {line}"))?;
        assert_eq!(line["n"], 1, "{line}");
        assert_eq!(
            line["head"], "4 MCP sunucusu bu sohbette kullanılamıyor: pg, db, web, linear",
            "{line}"
        );
        assert_eq!(
            line["rows"],
            json!([
                "pg: başlatılamadı (hizmeti çalışıyor mu?)",
                "db: başlatılamadı (hizmeti çalışıyor mu?)",
                "web: başlatılamadı (hizmeti çalışıyor mu?)",
                "linear: giriş istiyor; ajan kullanacağı zaman sorulacak"
            ]),
            "{line}"
        );
        let all = line["all"].as_str().unwrap_or("");
        for word in ["/home", "spawn", "127.0.0.1", "unavailable", "/mcp"] {
            assert!(!all.contains(word), "{word} in the line: {line}");
        }
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An MCP server's sign-in card, as v2 draws it, says where its page is by host only, so the
/// user sees where "Giriş yap" goes: no part of the address's path or query (its one-time
/// `state`, the PKCE challenge, the client's id) is on the page, nor in the tool's output or the
/// agent's words. "Giriş yap" has the window open the page (the address never reaches the page)
/// and the card waits for the sign-in; one of the server's tools used, it is done. "Geç" on
/// another skips it, and nothing opens. One left asking when its agent ends is expired, in
/// words v2 has none for: "Süresi doldu; /mcp ile yeniden dene."
#[test]
fn an_mcp_sign_in_card_shows_its_pages_host_only_and_the_window_opens_it() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "mcp-sign-in")?;
        drawn(&r, "echo: mcp-sign-in")?;
        let card = "#log .perm button[data-act=\"signin\"][data-accept=\"1\"]";
        r.call(
            "island.wait_for",
            json!({"selector": card, "timeout_ms": 20000}),
        )?;
        let look = |what: &str| -> Result<Value, String> {
            let page = r.call(
                "island.eval",
                json!({"js": "const b = document.querySelector('#log .perm button[data-act=\"signin\"]'); \
                    const c = b ? b.closest('.perm') : [...document.querySelectorAll('#log .perm')].pop(); \
                    return JSON.stringify({ card: c ? c.textContent : '', \
                      host: [...document.querySelectorAll('#log .fa-signin-host')].map((n) => n.textContent), \
                      buttons: c ? [...c.querySelectorAll('button')].map((n) => n.textContent) : [], \
                      log: document.getElementById('log').textContent, \
                      html: document.getElementById('log').innerHTML });"}),
            )?;
            serde_json::from_str(page.as_str().unwrap_or("{}"))
                .map_err(|e| format!("{what}: {e}: {page}"))
        };
        let page = look("the card")?;
        assert_eq!(
            page["host"],
            json!(["Giriş sayfası: mcp.linear.example"]),
            "{page}"
        );
        let card_text = page["card"].as_str().unwrap_or("");
        assert!(
            card_text.contains("MCP girişi") && card_text.contains("linear"),
            "{page}"
        );
        assert!(
            card_text.contains("varsayılan tarayıcında açar"),
            "v3's words, not v2's own window: {page}"
        );
        assert_eq!(page["buttons"], json!(["Giriş yap", "Geç"]), "{page}");
        let all = format!("{}{}", page["log"], page["html"]);
        for part in [
            "/authorize",
            "st4te",
            "ch4llenge",
            "fa-test-client",
            "client_id",
            "code_challenge",
            "redirect_uri",
            "localhost",
            "response_type",
            "?state",
        ] {
            assert!(!all.contains(part), "{part} on the page: {page}");
        }
        assert!(
            page["log"]
                .as_str()
                .unwrap_or("")
                .contains("https://mcp.linear.example/…"),
            "the agent's words say the host: {page}"
        );

        // "Giriş yap": the window opens it (under the driver it only says so), by host.
        let after = r.seq()?;
        r.call("island.click", json!({"selector": card}))?;
        let opened = r.event("sign_in_opened", after)?;
        assert_eq!(
            opened,
            json!({"host": "mcp.linear.example", "opened": false})
        );
        drawn(&r, "Tarayıcıdaki giriş bekleniyor")?;
        let events = r.call("events", json!({}))?;
        let said = events.to_string();
        assert!(
            !said.contains("st4te") && !said.contains("/authorize"),
            "{said}"
        );
        // The window opened it: the page never had it, in its document or its strings.
        let whole = r.call(
            "island.eval",
            json!({"js": "return document.documentElement.outerHTML + JSON.stringify(window.STR || {});"}),
        )?;
        let whole = whole.as_str().unwrap_or("");
        for part in [
            "st4te",
            "/authorize",
            "ch4llenge",
            "fa-test-client",
            "redirect_uri",
        ] {
            assert!(!whole.contains(part), "{part} in the page after Giriş yap");
        }

        // One of the server's tools used: signed in.
        send(&r, "use-linear")?;
        drawn(&r, "Giriş yapıldı; araçları hazır.")?;

        // "Geç" on another: skipped, nothing opens.
        send(&r, "mcp-sign-in-again")?;
        drawn(&r, "echo: mcp-sign-in-again")?;
        r.call(
            "island.wait_for",
            json!({"selector": card, "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        r.call(
            "island.click",
            json!({"selector": "#log .perm button[data-act=\"signin\"]:not([data-accept])"}),
        )?;
        drawn(&r, "Geçildi; araçları bu sohbette kullanılamaz.")?;
        let events = r.call("events", json!({}))?;
        let opened_since = events
            .as_array()
            .map(|l| {
                l.iter()
                    .filter(|e| {
                        e["seq"].as_u64().unwrap_or(0) > after && e["name"] == "sign_in_opened"
                    })
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(opened_since, 0, "nothing opens on Geç");

        // One left asking when its agent ends: its page went with it, and the card says so.
        send(&r, "mcp-sign-in-later")?;
        drawn(&r, "echo: mcp-sign-in-later")?;
        send(&r, "exit")?;
        drawn(&r, "Süresi doldu; /mcp ile yeniden dene.")?;
        let left = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#log .perm button[data-act=\"signin\"]').length;"}),
        )?;
        assert_eq!(left, 0, "no card asks any more");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Nothing opens a file yet and nothing undoes an edit: a change's card keeps its lines but
/// shows no button ("Kodda aç", "Geri al", "Farkı aç"), and its file path is not drawn as a
/// link. A change too long to draw says only that, not v2's "Uzun bir değişiklik: Kodda aç.";
/// one whose line the agent did not say has its lines with no numbers.
#[test]
fn a_changes_card_shows_no_button_that_does_nothing() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "run-tools long-edit")?;
        drawn(&r, "echo: run-tools long-edit")?;
        let long = r
            .call(
                "island.wait_for",
                json!({"until": "const g = [...document.querySelectorAll('#log .diff')] \
                      .find((b) => b.textContent.includes('long.md')); \
                    const gap = g && g.querySelector('.lines.skin > .gap'); \
                    const here = [...document.querySelectorAll('#log .diff')] \
                      .find((b) => b.textContent.includes('where.md')); \
                    const rows = here ? [...here.querySelectorAll('.lines.skin .l')] : []; \
                    return gap && rows.length ? JSON.stringify({ gap: gap.textContent, \
                      numbers: rows.map((l) => l.querySelector('.ln').textContent), \
                      kodda: document.getElementById('log').innerText.includes('Kodda aç') }) : null;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the long change and the one with no line: {e}"))?;
        let long: Value = serde_json::from_str(long["text"].as_str().unwrap_or(""))
            .map_err(|e| format!("{e}: {long}"))?;
        assert_eq!(long["gap"], "Uzun bir değişiklik.", "{long}");
        assert_eq!(long["numbers"], json!(["", ""]), "{long}");
        assert_eq!(long["kodda"], false, "{long}");
        r.call(
            "island.wait_for",
            json!({"selector": "#log .step.ok .diff .lines .l", "timeout_ms": 20000}),
        )?;
        let page = r.call(
            "island.eval",
            json!({"js": "const shown = (e) => getComputedStyle(e).display !== 'none' && e.getClientRects().length > 0; \
                const box = document.querySelector('#log .step.ok .diff'); \
                const path = box.closest('.step').querySelector('.head [data-act=\"file\"]'); \
                return JSON.stringify({ \
                  buttons: [...box.querySelectorAll('.dh button, .dh a')].map((b) => b.textContent), \
                  shown: [...box.querySelectorAll('.dh button, .dh a')].filter(shown).map((b) => b.textContent), \
                  lines: box.querySelectorAll('.lines .l').length, \
                  path: path ? { text: path.textContent, cursor: getComputedStyle(path).cursor, \
                    line: getComputedStyle(path).textDecorationLine } : null });"}),
        )?;
        let page: Value = serde_json::from_str(page.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {page}"))?;
        // v2's skin draws the buttons; the pane's rules hide every one of them.
        assert!(page["buttons"].to_string().contains("Kodda aç"), "{page}");
        assert_eq!(page["shown"], json!([]), "{page}");
        assert!(page["lines"].as_u64().unwrap_or(0) >= 2, "{page}");
        let path = &page["path"];
        assert!(
            path["text"].as_str().unwrap_or("").contains("notes.md"),
            "{page}"
        );
        assert_ne!(path["cursor"], "pointer", "{page}");
        assert_eq!(path["line"], "none", "{page}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The shown chat's header says whom its agent may write to, as v2's head did: "Konuşabilir: N
/// ajan", the names in its tip, "(önce sana sorulur)" beside one the user is asked about first
/// (the hub's reach rules, its row's `peers`); no chip with no one. It follows the user's
/// setting, changed in Ayarlar (only the window that started the hub changes it). Outside the
/// team its menu only lists them: nothing there is a button.
#[test]
fn the_header_says_whom_the_agent_may_write_to_and_follows_the_setting() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "hello")?;
        drawn(&r, "echo: hello")?;
        // Another chat, on another work (a folder beside this one's).
        let far = s.work().join("peers-far");
        std::fs::create_dir_all(&far).unwrap();
        let hub = s.client(&rt);
        let started = rt
            .block_on(hub.call_raw(
                "agent.start",
                json!({"account": "claude", "folder": far.display().to_string(),
                    "prompt": "merhaba"}),
            ))
            .map_err(|e| format!("agent.start: {e}"))?;
        let other = started["nickname"].as_str().unwrap_or("").to_string();
        assert!(!other.is_empty(), "{started}");
        rt.block_on(hub.close());
        // Only the window that started the hub changes the user's setting (plan/19 §3): as the
        // user does, in Ayarlar' "Ajanlar arası erişim", then back to the chat.
        let set_reach = |to: &str| -> Result<(), String> {
            r.call("menu.run", json!({"name": "Ayarlar…"}))?;
            let choice = format!("#root .ajan.fa-sxpage .fa-sx .fa-sx-opt input[value={to}]");
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": choice, "timeout_ms": 20000}),
            )?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": choice}),
            )?;
            r.call(
                "island.wait_for",
                json!({"island": "shell",
                    "selector": format!("#root .fa-sx .fa-sx-opt.on input[value={to}]:not(:disabled)"),
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("reach {to}: {e}"))?;
            go_to(&r, "chat").map(drop)
        };
        let chip = "const c = document.querySelector('#root .ajan .chead .fa-team'); ";
        // The chip as it is once it says `text` with the tip `tip` (no chip: both empty).
        let says = |text: &str, tip: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "until": format!(
                    "{chip} const t = c ? c.textContent : ''; const h = c ? c.title : ''; \
                     return t === {} && h === {} ? 'yes' : null;", json!(text), json!(tip)),
                    "timeout_ms": 20000}),
            )
            .map(|_| ())
            .map_err(|e| format!("the header does not say {text:?} ({tip:?}): {e}"))
        };

        // The user is asked about other work (the default): the other one, asked first.
        says(
            "Konuşabilir: 1 ajan",
            &format!("{other} (önce sana sorulur)"),
        )?;
        // Only its own work: no one, no chip.
        set_reach("linked")?;
        says("", "")?;
        // Every chat without asking.
        set_reach("all")?;
        says("Konuşabilir: 1 ajan", &other)?;
        // Its menu lists them only.
        let menu = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("{chip} c.click(); \
                const m = document.querySelector('.fa-team-menu'); \
                const seen = m ? {{ names: [...m.querySelectorAll('.o')].map((o) => o.textContent), \
                  buttons: m.querySelectorAll('button').length }} : null; \
                c.click(); return JSON.stringify({{ seen, closed: !document.querySelector('.fa-team-menu') }});")}),
        )?;
        let menu: Value = serde_json::from_str(menu.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {menu}"))?;
        assert_eq!(
            menu,
            json!({"seen": {"names": [other], "buttons": 0}, "closed": true})
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A subagent is one box with its head line ("Alt ajan · Find the start", its type, how it
/// ended); clicked, it opens in the chat with its task and its report (v2 showed it in a
/// preview panel). The bar counts the chat's subagents. One still running when its agent
/// exits is drawn as stopped.
#[test]
fn a_subagent_is_one_box_that_opens_in_the_chat() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // No subagent yet: no pill (v2 draws it only in a chat that has some).
        send(&r, "hello")?;
        drawn(&r, "echo: hello")?;
        let pill_now = || {
            r.call(
                "island.eval",
                json!({"js": "const p = document.querySelector('#bar [data-act=\"subs\"]'); \
                    return p ? JSON.stringify({ text: p.textContent, live: !!p.querySelector('.dot.live') }) : null;"}),
            )
        };
        assert_eq!(pill_now()?, Value::Null, "a pill with no subagent");
        send(&r, "run-subagent")?;
        drawn(&r, "echo: run-subagent")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.ok > .sub-head", "timeout_ms": 20000}),
        )?;
        let look = |r: &Run| -> Result<Value, String> {
            let page = r.call(
                "island.eval",
                json!({"js": "const boxes = [...document.querySelectorAll('#log > .step')] \
                    .filter((n) => n.querySelector(':scope > .sub-head')); \
                  const pill = document.querySelector('#bar [data-act=\"subs\"]'); \
                  return JSON.stringify({ boxes: boxes.map((n) => { const sub = n.querySelector(':scope > .sub'); \
                    return { cls: n.className, head: n.querySelector('.sub-head').textContent, \
                      open: getComputedStyle(sub).display !== 'none', body: sub.textContent }; }), \
                    pill: pill && getComputedStyle(pill).display !== 'none' ? pill.textContent : null, \
                    reads: [...document.querySelectorAll('#log > .step > .head .path')].map((p) => p.textContent) });"}),
            )?;
            serde_json::from_str(page.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {page}"))
        };
        let page = look(&r)?;
        let boxes = page["boxes"].as_array().cloned().unwrap_or_default();
        assert_eq!(boxes.len(), 1, "{page}");
        let head = boxes[0]["head"].as_str().unwrap_or("");
        assert!(
            head.contains("Alt ajan") && head.contains("Find the start"),
            "{page}"
        );
        assert!(head.contains("Explore"), "{page}");
        assert_eq!(boxes[0]["open"], false, "{page}");
        // Its own tool call is inside it, not a card of the chat's.
        assert!(!page["reads"].to_string().contains("main.rs"), "{page}");
        // The agent's tool call that started it ("Task", of the kind `think`) says so in its own
        // verb, not "Düşündü Task".
        let starts = r.call(
            "island.eval",
            json!({"js": "return JSON.stringify([...document.querySelectorAll('#log > .step > .head')] \
                .filter((h) => !h.classList.contains('sub-head')).map((h) => h.textContent));"}),
        )?;
        let starts = starts.as_str().unwrap_or("");
        assert!(starts.contains("Alt ajan başlattı"), "{starts}");
        assert!(
            !starts.contains("Düşündü") && !starts.contains("Task"),
            "{starts}"
        );
        let pill = page["pill"].as_str().unwrap_or("");
        assert!(
            pill.contains("1 alt ajan") && pill.contains("bitti"),
            "{page}"
        );

        r.call(
            "island.click",
            json!({"selector": "#log > .step.ok > .sub-head"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.shown > .sub", "timeout_ms": 10000}),
        )?;
        let page = look(&r)?;
        let b = &page["boxes"][0];
        assert_eq!(b["open"], true, "{page}");
        let body = b["body"].as_str().unwrap_or("");
        assert!(
            body.contains("Görev") && body.contains("Find where the hub starts"),
            "{page}"
        );
        assert!(
            body.contains("Sonuç") && body.contains("It starts in main.rs"),
            "{page}"
        );

        // Left running, then its agent exits: stopped.
        send(&r, "run-subagent leave-running")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.run > .sub-head", "timeout_ms": 20000}),
        )?;
        // While one runs: a live dot and how many still run.
        let pill = pill_now()?;
        let pill: Value = serde_json::from_str(pill.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {pill}"))?;
        let text = pill["text"].as_str().unwrap_or("");
        assert!(
            text.contains("2 alt ajan") && text.contains("1 çalışıyor") && pill["live"] == true,
            "{pill}"
        );
        send(&r, "exit")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.bad > .sub-head", "timeout_ms": 20000}),
        )?;
        let page = look(&r)?;
        assert_eq!(page["boxes"].as_array().map(Vec::len), Some(2), "{page}");
        let pill = page["pill"].as_str().unwrap_or("");
        assert!(
            pill.contains("2 alt ajan") && pill.contains("bitti"),
            "{page}"
        );
        let pill = pill_now()?;
        let pill: Value = serde_json::from_str(pill.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {pill}"))?;
        assert_eq!(pill["live"], false, "a live dot once none runs: {pill}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The page's own style changes (v2 sizes the message box as it is typed in, sets its accent on
/// the root) are not drawn again: chat-compat.js takes out of the layout and puts back only an
/// element whose style attribute the CSP left unused (macOS 15's WebKit; the bar's icons, a
/// menu's marks), never the page, the box, the log or what streams into it. So the box keeps its
/// focus and caret, and the log stays where it was scrolled to.
#[test]
fn a_style_the_page_sets_itself_keeps_the_boxs_focus_and_caret_and_the_logs_scroll() {
    const STOP: &str = "#go[data-act=\"cancel\"]";
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // An element taken out of the layout and put back (its style said `display: none` just
        // before) that is the page itself, holds the box or the log, or is in the log.
        r.call(
            "island.eval",
            json!({"js": "window.__faOut = []; new MutationObserver((rs) => { for (const m of rs) \
                if ((m.oldValue || '').includes('display: none')) { const t = m.target; \
                  const log = document.getElementById('log'), box = document.getElementById('input'); \
                  if (t === document.documentElement || t === document.body || t.contains(log) \
                    || t.contains(box) || log.contains(t)) window.__faOut.push(t.tagName + '#' + t.id); } }) \
              .observe(document.documentElement, { subtree: true, attributes: true, \
                attributeOldValue: true, attributeFilter: ['style'] }); return true;"}),
        )?;
        send(&r, "slow")?;
        drawn(&r, "slow line 40")?;
        r.call("island.click", json!({"selector": STOP}))?;
        turn_over(&r)?;
        // Scrolled to the middle, then typed in: the box grows (v2's `grow`, its style's height).
        r.call(
            "island.eval",
            json!({"js": "const l = document.getElementById('log'); \
                l.scrollTop = Math.floor((l.scrollHeight - l.clientHeight) / 2); \
                const i = document.getElementById('input'); i.focus(); \
                i.value = 'one\\ntwo\\nthree'; i.setSelectionRange(4, 4); \
                i.dispatchEvent(new Event('input')); \
                window.__faTop = l.scrollTop; return l.scrollTop;"}),
        )?;
        // Read in a call of its own: chat-compat.js answers a style change a moment after it.
        let v = r.call(
            "island.eval",
            json!({"js": "const l = document.getElementById('log'), i = document.getElementById('input'); \
                return JSON.stringify({ out: window.__faOut, focus: document.activeElement === i, \
                  caret: [i.selectionStart, i.selectionEnd], top: l.scrollTop, was: window.__faTop, \
                  room: l.scrollHeight - l.clientHeight, height: i.style.height });"}),
        )?;
        let seen: Value =
            serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}"))?;
        assert!(
            seen["room"].as_f64().unwrap_or(0.0) > 100.0,
            "a log to scroll: {seen}"
        );
        assert_ne!(seen["height"], "", "the box was sized: {seen}");
        assert_eq!(
            seen["out"],
            json!([]),
            "neither the page, the box nor the log taken out of the layout: {seen}"
        );
        assert_eq!(seen["focus"], true, "{seen}");
        assert_eq!(seen["caret"], json!([4, 4]), "{seen}");
        assert_eq!(
            seen["top"], seen["was"],
            "the log stays where it was: {seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A recorded subagent turn (the stand-in plays `tests/fixtures/streams/subagent-turn.json` of
/// faustiand): its box says its whole title and its tags, its type and how many tools it used;
/// while it runs its state, the bar's dot and count are green and the subagent list draws it
/// green, once done grey. The subagent's own modes, model and commands (it sends only some) leave
/// the chat's mode, settings and command menus as they were. A picture of the running box goes to
/// `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn a_recorded_subagent_is_one_whole_box_green_while_it_runs_and_leaves_the_chats_menus() {
    const TITLE: &str = "Map every caller of the hub's start path across all of the crates";
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // The stand-in sends the chat's commands when asked.
        send(&r, "commands?")?;
        drawn(&r, "echo: commands?")?;
        // The items of a menu of the bar, opened by its button and closed again. They are read in
        // a call of their own: the page sets a mark's colour once the menu is drawn (chat-compat.js
        // gives the style attributes again, the CSP letting none through).
        let menu = |act: &str| -> Result<Value, String> {
            let js = format!(
                "const b = document.querySelector('#bar [data-act=\"{act}\"]'); \
                 if (b) {{ b.click(); }} return b ? 'open' : 'none';"
            );
            let open = r.call("island.eval", json!({ "js": js }))?;
            if open != "open" {
                return Err(format!("no {act} button: {open}"));
            }
            let v = r.call(
                "island.eval",
                json!({"js": "const m = document.getElementById('menu'); \
                    const out = JSON.stringify([...m.querySelectorAll('h6, .it')].map((e) => ({ \
                      text: e.textContent.trim(), \
                      color: e.querySelector('.chk') ? getComputedStyle(e.querySelector('.chk')).color : null }))); \
                    m.hidden = true; return out;"}),
            )?;
            serde_json::from_str(v.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {v}"))
        };
        let modes = menu("mode")?;
        let settings = menu("settings")?;
        let commands = menu("commands")?;
        assert!(commands.to_string().contains("/review"), "{commands}");
        assert!(modes.to_string().contains("Önce plan"), "{modes}");
        assert!(
            settings.as_array().is_some_and(|s| !s.is_empty()),
            "{settings}"
        );

        send(&r, "play-subagent-start")?;
        drawn(&r, "echo: play-subagent-start")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.run > .sub-head", "timeout_ms": 20000}),
        )?;
        // The colours the page names, as the page draws them.
        let look = || -> Result<Value, String> {
            let v = r.call(
                "island.eval",
                json!({"js": "const paint = (c) => { const t = document.createElement('i'); t.style.color = c; \
                    document.body.append(t); const v = getComputedStyle(t).color; t.remove(); return v; }; \
                  const boxes = [...document.querySelectorAll('#log > .step')].filter((n) => n.querySelector(':scope > .sub-head')); \
                  const pill = document.querySelector('#bar [data-act=\"subs\"]'); \
                  const dot = pill && pill.querySelector('.dot'); const count = pill && pill.querySelector('.dim'); \
                  return JSON.stringify({ ok: paint('var(--ok)'), muted: paint('var(--muted)'), \
                    boxes: boxes.map((n) => { const h = n.querySelector('.sub-head'), sum = h.querySelector('.sum'); \
                      return { cls: n.className, sum: sum.textContent, clipped: sum.scrollWidth > sum.clientWidth, \
                        state: { text: getComputedStyle(h, '::after').content, color: getComputedStyle(h, '::after').color }, \
                        tags: [...h.querySelectorAll('.tag')].map((t) => t.textContent) }; }), \
                    pill: pill ? pill.textContent : null, \
                    dot: dot ? { live: dot.classList.contains('live'), bg: getComputedStyle(dot).backgroundColor } : null, \
                    count: count ? { text: count.textContent, color: getComputedStyle(count).color } : null, \
                    tops: [...document.querySelectorAll('#log > .step > .head:not(.sub-head)')].map((h) => h.textContent), \
                    text: document.getElementById('log').textContent });"}),
            )?;
            serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}"))
        };
        let page = look()?;
        let boxes = page["boxes"].as_array().cloned().unwrap_or_default();
        assert_eq!(boxes.len(), 1, "{page}");
        assert_eq!(boxes[0]["sum"], TITLE, "{page}");
        assert_eq!(boxes[0]["clipped"], false, "the whole title: {page}");
        assert_eq!(
            boxes[0]["tags"],
            json!(["general-purpose", "2 araç"]),
            "{page}"
        );
        assert_eq!(boxes[0]["state"]["text"], "\"ÇALIŞIYOR\"", "{page}");
        // The subagent's own words and tool calls are in its box, not the chat's.
        let text = page["text"].as_str().unwrap_or("");
        assert!(!text.contains("Looking for the hub's start."), "{page}");
        assert!(!page["tops"].to_string().contains("grep"), "{page}");
        // Green while it works: its state, the dot and how many still run.
        let ok = page["ok"].clone();
        assert_eq!(boxes[0]["state"]["color"], ok, "{page}");
        assert_eq!(page["dot"]["live"], true, "{page}");
        assert_eq!(page["dot"]["bg"], ok, "{page}");
        assert_eq!(page["count"]["text"], "1 çalışıyor", "{page}");
        assert_eq!(page["count"]["color"], ok, "{page}");
        let subs = menu("subs")?;
        assert_eq!(subs[0]["text"], "Çalışıyor", "{subs}");
        assert!(
            subs[1]["text"].as_str().unwrap_or("").contains(TITLE),
            "{subs}"
        );
        assert_eq!(subs[1]["color"], ok, "{subs}");
        assert_eq!(
            menu("mode")?,
            modes,
            "the subagent's modes are not the chat's"
        );
        assert_eq!(
            menu("settings")?,
            settings,
            "the subagent's model is not the chat's"
        );
        assert_eq!(
            menu("commands")?,
            commands,
            "the subagent's commands are not the chat's"
        );
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("subagent-running.png")}),
            )?;
        }

        send(&r, "play-subagent-end")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.ok > .sub-head", "timeout_ms": 20000}),
        )?;
        drawn(&r, "echo: play-subagent-end")?;
        let page = look()?;
        assert_eq!(page["boxes"].as_array().map(Vec::len), Some(1), "{page}");
        assert_eq!(page["boxes"][0]["sum"], TITLE, "{page}");
        assert_eq!(page["dot"], Value::Null, "no dot once none runs: {page}");
        assert_eq!(page["count"]["text"], "bitti", "{page}");
        let state = &page["boxes"][0]["state"];
        assert_eq!(state["text"], "\"BİTTİ\"", "{page}");
        assert_eq!(state["color"], page["muted"], "grey once done: {page}");
        let subs = menu("subs")?;
        assert_eq!(subs[0]["text"], "Bitti", "{subs}");
        assert_eq!(subs[1]["color"], page["muted"], "grey once done: {subs}");
        assert_eq!(
            menu("mode")?,
            modes,
            "the subagent's modes are not the chat's"
        );
        assert_eq!(
            menu("settings")?,
            settings,
            "the subagent's model is not the chat's"
        );
        assert_eq!(
            menu("commands")?,
            commands,
            "the subagent's commands are not the chat's"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// What Claude's adapter sends besides answers (faustiand's stand-in, #314): its reasoning in two
/// chunks is one thought box; a command that fails is a failed card with the compiler's error;
/// a long output is cut where the hub cuts it and says how much more there was; a turn that
/// fails midway leaves its tool call failed, says why and ends as interrupted ("Yarım kaldı").
#[test]
fn a_thought_a_failed_and_a_long_tool_call_and_a_failed_turn_are_drawn() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "think tool-error long-output")?;
        drawn(&r, "echo: think tool-error long-output")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.bad", "text": "cargo build", "timeout_ms": 20000}),
        )?;
        // (The echo comes after the turn's tool calls; no wait on the long card, whose text
        // the driver's answer would carry.)
        let look = |r: &Run| -> Result<Value, String> {
            let page = r.call(
                "island.eval",
                json!({"js": "const steps = [...document.querySelectorAll('#log > .step')]; \
                  const thoughts = steps.map((n) => n.querySelector(':scope > .thought .body')) \
                    .filter(Boolean).map((b) => b.textContent); \
                  const cards = steps.filter((n) => n.querySelector(':scope > .head')) \
                    .map((n) => ({ cls: n.className, text: n.textContent.slice(0, 300), \
                      len: n.textContent.length, tail: n.textContent.slice(-60) })); \
                  const notices = [...document.querySelectorAll('#log > .notice')].map((n) => n.textContent); \
                  return JSON.stringify({ thoughts, cards, notices });"}),
            )?;
            serde_json::from_str(page.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {page}"))
        };
        let page = look(&r)?;
        assert_eq!(
            page["thoughts"],
            json!(["Let me look at the code."]),
            "{page}"
        );
        let cards = page["cards"].as_array().cloned().unwrap_or_default();
        let card = |what: &str| {
            cards
                .iter()
                .find(|c| c["text"].as_str().unwrap_or("").contains(what))
                .cloned()
                .ok_or(format!("no card with {what}: {page}"))
        };
        let failed = card("cargo build")?;
        assert!(
            failed["cls"].as_str().unwrap_or("").contains("bad"),
            "{failed}"
        );
        assert!(
            failed["text"]
                .as_str()
                .unwrap_or("")
                .contains("cannot find value `x` in this scope"),
            "{failed}"
        );
        let long = card("cat big.log")?;
        assert!(
            long["tail"]
                .as_str()
                .unwrap_or("")
                .ends_with("… (5000 more characters)"),
            "{long}"
        );
        assert!(
            long["len"].as_u64().unwrap_or(u64::MAX) < 21_000,
            "the output is cut: {long}"
        );
        assert!(
            !long["cls"].as_str().unwrap_or("").contains("bad"),
            "{long}"
        );

        // A turn that fails midway.
        send(&r, "fail-midway")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .tail.outcome.interrupted", "text": "Yarım kaldı",
                "timeout_ms": 20000}),
        )?;
        let page = look(&r)?;
        let transcript = drawn(&r, "Working on it")?;
        assert!(transcript.contains("Working on it"), "{transcript}");
        assert!(
            page["notices"].to_string().contains("Connection error"),
            "{page}"
        );
        let bad = page["cards"]
            .as_array()
            .map(|c| {
                c.iter()
                    .filter(|c| c["cls"].as_str().unwrap_or("").contains("bad"))
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(bad, 2, "the turn's tool call failed too: {page}");
        let running = page["cards"]
            .as_array()
            .map(|c| {
                c.iter()
                    .filter(|c| {
                        c["cls"]
                            .as_str()
                            .unwrap_or("")
                            .split(' ')
                            .any(|k| k == "run")
                    })
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(running, 0, "no card left running: {page}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The agent compacting the conversation (faustiand's compaction item, #323): done, it is one
/// line ("Sohbet sıkıştırıldı") whose summary opens from its button; failed, it says why.
#[test]
fn a_compaction_is_one_line_whose_summary_opens_and_a_failed_one_says_why() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "compact-now compact-fail")?;
        drawn(&r, "echo: compact-now compact-fail")?;
        let look = |r: &Run| -> Result<Value, String> {
            let page = r.call(
                "island.eval",
                json!({"js": "return JSON.stringify([...document.querySelectorAll('#log > .compaction')].map((n) => { \
                    const b = n.querySelector('button.fa-fold-head'); const body = n.querySelector('.body'); \
                    return { cls: n.className, text: n.textContent, button: b ? b.textContent : null, \
                      expanded: b ? b.getAttribute('aria-expanded') : null, \
                      open: !!body && getComputedStyle(body).display !== 'none', \
                      body: body ? body.textContent : null }; }));"}),
            )?;
            serde_json::from_str(page.as_str().unwrap_or("[]")).map_err(|e| format!("{e}: {page}"))
        };
        let page = look(&r)?;
        let lines = page.as_array().cloned().unwrap_or_default();
        assert_eq!(lines.len(), 2, "{page}");
        let done = &lines[0];
        assert_eq!(done["cls"], "notice compaction", "{page}");
        assert_eq!(done["button"], "Sohbet sıkıştırıldı", "{page}");
        assert_eq!(
            done["body"], "The user asked for a plan.\nTwo steps are done.",
            "{page}"
        );
        assert_eq!(
            (&done["open"], &done["expanded"]),
            (&json!(false), &json!("false")),
            "{page}"
        );
        let failed = &lines[1];
        assert_eq!(failed["cls"], "notice compaction", "{page}");
        assert_eq!(
            failed["text"], "Sıkıştırma başarısız: The context could not be summarized",
            "{page}"
        );
        // No compaction left drawn as running.
        let running = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#log > .working.compaction').length;"}),
        )?;
        assert_eq!(running, 0);

        // Its summary opens from its button.
        r.call(
            "island.click",
            json!({"selector": "#log > .compaction button.fa-fold-head"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .compaction .thought.open", "timeout_ms": 10000}),
        )?;
        let page = look(&r)?;
        assert_eq!(
            (&page[0]["open"], &page[0]["expanded"]),
            (&json!(true), &json!("true")),
            "{page}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Three chats at work at once, with the defaults: the shell's list says how each one stands
/// (writing, waiting on a permission: "İzin: …", done), and follows one that is not shown: stopped, it is
/// "Yarım kaldı"; its row's "Devam et" sends it on while another chat is shown, and its row
/// says "Bitti" once it has answered.
#[test]
fn the_list_follows_several_chats_at_work_and_one_not_shown() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let shell_wait = |selector: &str, text: Option<&str>| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{selector} {text:?}: {e}"))
        };
        // Each row: its name, its status line and its mark, and whether it is the shown one.
        let rows = || -> Result<Value, String> {
            let v = shell(
                "return JSON.stringify(Object.fromEntries([...document.querySelectorAll('#root .ajan .list .it')] \
                   .map((r) => [r.querySelector('.nm').textContent, { \
                     line: (r.querySelector('.l3') || {}).textContent || '', \
                     dot: ((r.querySelector('.l3 .dot') || {}).className || ''), \
                     on: r.classList.contains('on') }])));",
            )?;
            serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}"))
        };
        let click_row = |name: &str, what: &str| -> Result<(), String> {
            let clicked = shell(&format!(
                "const r = [...document.querySelectorAll('#root .ajan .list .it')]\
                   .find((r) => r.querySelector('.nm').textContent === {}); \
                 const t = r && {what}; if (!t) return 'none'; t.click(); return 'clicked';",
                json!(name)
            ))?;
            assert_eq!(clicked, "clicked", "{name} {what}");
            Ok(())
        };

        // Sohbet 1 writes a long answer; Sohbet 2 asks a permission; Sohbet 3 answers and is done.
        let first = open_chat(&r)?;
        send(&r, "slow")?;
        drawn(&r, "slow line 2")?;
        let second = open_chat(&r)?;
        send(&r, "permission")?;
        drawn(&r, "touch a file")?;
        let third = chat(&r, "merhaba")?;
        assert!(first != second && second != third && first != third);
        shell_wait("#root .ajan .list", Some("İzin:"))?;
        shell_wait("#root .ajan .list .it .l3 .dot.run", None)?;
        shell_wait("#root .ajan .list .it.on .l3", Some("Bitti"))?;
        let list = rows()?;
        assert!(
            list["Sohbet 1"]["dot"]
                .as_str()
                .unwrap_or("")
                .contains("run"),
            "{list}"
        );
        assert!(
            list["Sohbet 2"]["dot"]
                .as_str()
                .unwrap_or("")
                .contains("wait"),
            "{list}"
        );
        assert!(
            list["Sohbet 2"]["line"]
                .as_str()
                .unwrap_or("")
                .starts_with("İzin: touch a file"),
            "{list}"
        );
        assert_eq!(list["Sohbet 3"]["line"], "✓ Bitti", "{list}");
        assert_eq!(list["Sohbet 3"]["on"], true, "{list}");

        // Sohbet 1, shown again, is stopped: "Yarım kaldı" with its "Devam et".
        let after = r.seq()?;
        click_row("Sohbet 1", "r")?;
        let shown = r.event("chat_ready", after)?;
        assert_eq!(shown["chat"].as_str(), Some(first.as_str()), "{shown}");
        const STOP: &str = "#go[data-act=\"cancel\"]";
        r.call(
            "island.wait_for",
            json!({"selector": STOP, "timeout_ms": 10000}),
        )?;
        r.call("island.click", json!({"selector": STOP}))?;
        shell_wait("#root .ajan .list .it .onward", Some("Devam et"))?;
        let list = rows()?;
        assert!(
            list["Sohbet 1"]["line"]
                .as_str()
                .unwrap_or("")
                .starts_with("Yarım kaldı"),
            "{list}"
        );

        // Sohbet 3 shown; Sohbet 1's row sends it on, and its row follows it to the end.
        let after = r.seq()?;
        click_row("Sohbet 3", "r")?;
        let shown = r.event("chat_ready", after)?;
        assert_eq!(shown["chat"].as_str(), Some(third.as_str()), "{shown}");
        let after = r.seq()?;
        click_row("Sohbet 1", "r.querySelector('.onward')")?;
        let call = r.event("chat_call", after)?;
        assert_eq!(
            (
                call["method"].as_str(),
                call["chat"].as_str(),
                &call["error"]
            ),
            (Some("chat.send"), Some(first.as_str()), &Value::Null),
            "{call}"
        );
        shell_wait("#root .ajan .list:not(:has(.onward))", None)?;
        shell_wait("#root .ajan .list:not(:has(.dot.run))", None)?;
        let list = rows()?;
        assert_eq!(list["Sohbet 1"]["line"], "✓ Bitti", "{list}");
        assert_eq!(list["Sohbet 1"]["on"], false, "{list}");
        assert_eq!(list["Sohbet 3"]["on"], true, "{list}");
        assert!(
            list["Sohbet 2"]["line"]
                .as_str()
                .unwrap_or("")
                .starts_with("İzin: touch a file"),
            "{list}"
        );
        // The shown chat stayed Sohbet 3.
        drawn(&r, "echo: merhaba")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// How a chat whose turn is over stands in the list and the chat's head, as v2's `outcomeOf`
/// says it (2mwct1): one the user stopped mid-turn is "Yarım kaldı" with its "Devam et"; one
/// whose agent died after its turn had finished is "Hata", with no "Devam et" (there is nothing
/// to go on with), in its row and in the head's badge.
#[test]
fn a_chat_that_ended_in_an_error_says_hata_and_a_stopped_one_yarim_kaldi() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        // A row's status line, and whether it offers "Devam et".
        let row = |name: &str| -> Result<Value, String> {
            let v = shell(&format!(
                "const r = [...document.querySelectorAll('#root .ajan .list .it')]\
                   .find((r) => r.querySelector('.nm').textContent === {}); \
                 if (!r) return 'null'; \
                 return JSON.stringify({{ line: (r.querySelector('.l3') || {{}}).textContent || '', \
                   go: [...r.querySelectorAll('.onward')].some((b) => b.textContent.trim() === 'Devam et') }});",
                json!(name)
            ))?;
            serde_json::from_str(v.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {v}"))
        };
        let row_until = |name: &str, start: &str| -> Result<Value, String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .list",
                    "until": format!("const r = [...document.querySelectorAll('#root .ajan .list .it')]\
                        .find((r) => r.querySelector('.nm').textContent === {}); \
                        const l = r && r.querySelector('.l3'); \
                        return l && l.textContent.startsWith({}) ? true : null;", json!(name), json!(start)),
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{name} {start:?}: {e}; the row: {:?}", row(name)))?;
            row(name)
        };

        // Sohbet 1: the user stops its turn. "Yarım kaldı", with "Devam et".
        open_chat(&r)?;
        send(&r, "slow")?;
        drawn(&r, "slow line 2")?;
        const STOP: &str = "#go[data-act=\"cancel\"]";
        r.call(
            "island.wait_for",
            json!({"selector": STOP, "timeout_ms": 10000}),
        )?;
        r.call("island.click", json!({"selector": STOP}))?;
        turn_over(&r)?;
        let stopped = row_until("Sohbet 1", "Yarım kaldı")?;
        assert_eq!(stopped["go"], true, "{stopped}");

        // Sohbet 2: its turn ends as it should, then its agent dies while it waits.
        chat(&r, "merhaba")?;
        turn_over(&r)?;
        row_until("Sohbet 2", "✓ Bitti")?;
        let agent = s.stub_pid().ok_or("no agent")?;
        assert!(Scratch::kill(agent), "the agent {agent} was not ended");
        let failed = row_until("Sohbet 2", "Hata")?;
        assert_eq!(failed["go"], false, "no Devam et: {failed}");
        let head = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-st", "text": "Hata",
                "timeout_ms": 20000}),
        )?;
        assert_eq!(head["text"].as_str().map(str::trim), Some("Hata"), "{head}");
        // Sohbet 1 stays as it was.
        let stopped = row("Sohbet 1")?;
        assert!(
            stopped["line"]
                .as_str()
                .unwrap_or("")
                .starts_with("Yarım kaldı")
                && stopped["go"] == true,
            "{stopped}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message waiting behind the running turn is taken back with its ✕ (faustiand's
/// `chat.unqueue`, #331): it leaves the queue and is never sent; the one after it still goes
/// once the turn is over.
#[test]
fn a_waiting_message_is_taken_back_with_its_x() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "slow")?;
        drawn(&r, "slow line 1")?;
        send(&r, "geri al")?;
        send(&r, "kalsın")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#queue .q + .q", "text": "kalsın", "timeout_ms": 10000}),
        )?;
        let queued = |r: &Run| -> Result<Value, String> {
            r.call(
                "island.eval",
                json!({"js": "return [...document.querySelectorAll('#queue .q span')].map((s) => s.textContent);"}),
            )
        };
        assert_eq!(queued(&r)?, json!(["geri al", "kalsın"]));
        // Something typed meanwhile; then the first one's ✕.
        let typed = r.call("island.type", json!({"selector": "#input", "text": "yeni"}))?;
        assert_eq!(typed["value"], "yeni");
        r.call(
            "island.click",
            json!({"selector": "#queue .q button[data-act=\"unqueue\"]"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#queue .q:only-child", "text": "kalsın", "timeout_ms": 10000}),
        )?;
        assert_eq!(queued(&r)?, json!(["kalsın"]));
        // It comes back in the message box, before what was typed (as v2), and the chat shows
        // no message of it (#390).
        let back = r.call(
            "island.wait_for",
            json!({"timeout_ms": 10000, "until": "const v = document.querySelector('#input').value; \
                     return v.startsWith('geri al') ? v : null;"}),
        );
        let value = r.call(
            "island.eval",
            json!({"js": "return document.querySelector('#input').value;"}),
        )?;
        assert!(back.is_ok(), "the box holds {value}");
        assert_eq!(value, "geri al\n\nyeni");
        let mine = r.call(
            "island.eval",
            json!({"js": "return [...document.querySelectorAll('#log .user')].map((u) => u.textContent);"}),
        )?;
        assert!(
            !mine.to_string().contains("geri al"),
            "it is not a message in the chat: {mine}"
        );
        r.call("island.type", json!({"selector": "#input", "text": ""}))?;
        // Stopped: the one left goes next; the one taken back never does.
        r.call(
            "island.click",
            json!({"selector": "#go[data-act=\"cancel\"]"}),
        )?;
        let log = drawn(&r, "echo: kalsın")?;
        assert!(!log.contains("echo: geri al"), "{log}");
        r.call(
            "island.wait_for",
            json!({"selector": "#queue:empty", "timeout_ms": 10000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An agent that dies in the middle of a turn: the page says why as the error box (the
/// chat's last notice), the turn's working line goes, and the next message starts the agent
/// again and is answered.
#[test]
fn an_agent_that_dies_mid_turn_is_shown_as_an_error_and_the_next_message_is_answered() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        send(&r, "exit")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .notice.fa-failed", "timeout_ms": 20000}),
        )?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const f = document.querySelectorAll('#log > .notice.fa-failed'); \
                const t = document.querySelector('#log > .tail'); \
                return JSON.stringify({ failed: f.length, text: f.length ? f[f.length - 1].textContent : '', \
                  working: !!(t && t.classList.contains('working')) });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        assert_eq!(seen["failed"], 1, "{seen}");
        assert!(!seen["text"].as_str().unwrap_or("").is_empty(), "{seen}");
        assert_eq!(seen["working"], false, "the turn is over: {seen}");
        send(&r, "tekrar")?;
        drawn(&r, "echo: tekrar")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// While a turn runs, the working mark at the log's end (its spinning ✱, its shimmering words)
/// keeps its animations through the answer's updates: the same two, started when they were,
/// the tail still the log's last row. Moved at each update, it started them anew each time, and
/// each one cancelled was kept with its keyframes until the page drew again: a chat not drawn
/// (another tab, a hidden window) grew by megabytes in a long turn. Where the system asks for
/// less motion the two are cut short and none plays (the test says which it checked).
#[test]
fn the_working_mark_keeps_its_animations_through_a_turns_updates() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        // An answer of 200 lines, however long they take: line 60 comes while the turn still
        // runs on a busy runner too (one that wrote 56 to 59 lines in a turn of 10 s failed
        // here, drive.rs:254).
        send(&r, "slow 200 lines")?;
        drawn(&r, "slow line 2")?;
        let marks = |keep: bool| -> Result<Value, String> {
            let js = format!(
                "const log = document.getElementById('log'); \
                 const t = log.querySelector(':scope > .tail.working'); \
                 const an = document.getAnimations().filter((a) => t && a.effect && a.effect.target && t.contains(a.effect.target)); \
                 if ({keep}) {{ window.faMarks = an; }} \
                 const styled = t ? [t, ...t.querySelectorAll('*')].map((e) => getComputedStyle(e)).filter((c) => c.animationName !== 'none') \
                   .map((c) => [c.animationName, parseFloat(c.animationDuration) * (c.animationDuration.endsWith('ms') ? 1 : 1000), c.animationIterationCount]) : []; \
                 return JSON.stringify({{ reduce: matchMedia('(prefers-reduced-motion: reduce)').matches, styled, \
                   names: an.map((a) => a.animationName), starts: an.map((a) => a.startTime), \
                   same: !!window.faMarks && an.length === window.faMarks.length && an.every((a, i) => a === window.faMarks[i]), \
                   timing: an.map((a) => [a.animationName ?? a.transitionProperty ?? null, a.effect.getComputedTiming().activeDuration, a.playState]), \
                   long: an.filter((a) => !(a.effect.getComputedTiming().activeDuration <= 0.011)).length, \
                   fresh: window.faMarks ? an.filter((a) => !window.faMarks.includes(a)).length : null, \
                   last: !!t && log.lastElementChild === t, tail: t ? t.className : null }});"
            );
            let v = r.call("island.eval", json!({ "js": js }))?;
            serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}"))
        };
        let first = marks(true)?;
        // The system asks for less motion (the CI runners of Windows and macOS have their
        // animations off): the page makes every animation and transition a hundredth of a
        // millisecond, once (chat/a11y.js), so the mark's two are over at their first frame and
        // none plays. Then that is what is checked: the two cut short, none in the tail that
        // lasts longer, none started anew through the updates, the tail the log's last row. A
        // window that draws no frame (hidden, on macOS) keeps them pending, not over, so they
        // are counted by how long they last, not by being gone. Windows' step that turns the
        // system's animations on asks for the other path (`FAUSTIAN_TEST_WANT_MOTION`), so
        // neither is left out unsaid.
        let reduce = first["reduce"] == true;
        if std::env::var("FAUSTIAN_TEST_WANT_MOTION").is_ok_and(|v| v == "1") {
            assert!(!reduce, "the system's animations were turned on: {first}");
        }
        eprintln!(
            "the working mark: the {} path ({first})",
            if reduce { "reduced motion" } else { "motion" }
        );
        if reduce {
            let cut = |v: &Value| {
                v["styled"].as_array().is_some_and(|s| {
                    s.iter().map(|x| x[0].clone()).collect::<Vec<_>>()
                        == [json!("spin"), json!("shimmer")]
                        && s.iter()
                            .all(|x| x[1].as_f64().is_some_and(|ms| ms <= 0.011) && x[2] == "1")
                })
            };
            assert!(cut(&first), "the mark's animations cut short: {first}");
            assert_eq!(first["long"], 0, "none plays: {first}");
            assert_eq!(first["last"], true, "{first}");
            drawn(&r, "slow line 60")?;
            let later = marks(false)?;
            assert_eq!(later["tail"], "tail working", "{later}");
            assert!(cut(&later), "the mark's animations cut short: {later}");
            assert_eq!(later["long"], 0, "none plays through the updates: {later}");
            assert_eq!(
                later["fresh"], 0,
                "none started anew through the updates: {first} then {later}"
            );
            assert_eq!(
                later["last"], true,
                "the tail is still the log's last row: {later}"
            );
            // Which way none played: gone (over at their first frame), or pending in a window
            // that draws no frame, none longer than 0.01 ms and none new (by identity).
            let gone = |v: &Value| v["timing"].as_array().is_some_and(Vec::is_empty);
            eprintln!(
                "the working mark: reduced motion checked as {} ({later})",
                if gone(&first) && gone(&later) {
                    "the list empty"
                } else {
                    "pending, none longer than 0.01 ms and none new"
                }
            );
            return Ok(());
        }
        assert_eq!(first["names"], json!(["spin", "shimmer"]), "{first}");
        assert_eq!(first["last"], true, "{first}");
        // Many updates later (a line every 50 ms), the turn still running.
        drawn(&r, "slow line 60")?;
        let later = marks(false)?;
        assert_eq!(later["tail"], "tail working", "{later}");
        assert_eq!(
            later["same"], true,
            "the same animations: {first} then {later}"
        );
        // Started when they were: one that had started keeps its start time; one still pending
        // (no frame drawn yet: a window not drawn never draws one) may have got its first since.
        let starts = |v: &Value| v["starts"].as_array().cloned().unwrap_or_default();
        assert_eq!(starts(&later).len(), starts(&first).len(), "{later}");
        for (was, now) in starts(&first).iter().zip(starts(&later).iter()) {
            if !was.is_null() {
                assert_eq!(now, was, "started when they were: {first} then {later}");
            }
        }
        assert_eq!(
            later["last"], true,
            "the tail is still the log's last row: {later}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat whose agent died offers "Yeniden başlat" (faustiand's `chat.restart`, #335): it starts
/// the agent again on the same chat, the offer goes, and the next message is answered.
#[test]
fn a_failed_chats_start_again_brings_its_agent_back() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        // Not offered while the agent is there.
        let none = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#bar .pill.restart').length;"}),
        )?;
        assert_eq!(none, 0);
        send(&r, "exit")?;
        let pill = r.call(
            "island.wait_for",
            json!({"selector": "#bar .pill.restart", "text": "Yeniden başlat", "timeout_ms": 20000}),
        )?;
        assert!(
            pill["text"]
                .as_str()
                .unwrap_or("")
                .contains("Yeniden başlat"),
            "{pill}"
        );
        r.call("island.click", json!({"selector": "#bar .pill.restart"}))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#bar:not(:has(.pill.restart))", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the offer stays: {e}"))?;
        send(&r, "tekrar")?;
        drawn(&r, "echo: tekrar")?;
        // The same chat: its earlier messages are still there.
        let log = drawn(&r, "echo: merhaba")?;
        assert!(log.contains("echo: tekrar"), "{log}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A turn out of balance shows v2's card ("Bakiye yetmedi", faustiand's `balance` item, HUB-15)
/// with its title and v2's line of what happened and the way on, and its buttons reach the hub. With a free model the agent lists (the stand-in's in a folder
/// named `with-free`): "Ücretsiz modelle devam et" puts it on (`chat.balanceFree`), the chat
/// says so in Turkish and the message goes again, now answered; the card says it went on so, and
/// asked again (a button gone, from the bridge) the page says in its words that it was answered
/// already, not the hub's. With none: only "Başka hesap seç", whose account picked hands the
/// chat over (`chat.handover`), which answers the card. A picture of the card with its free
/// model goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn a_balance_cards_buttons_go_on_with_the_free_model_or_another_account() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    // The stand-in lists a free model only in a folder named so.
    let folder = s.work().join("with-free");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let card = |r: &Run| -> Result<Value, String> {
            let v = r.call(
                "island.eval",
                json!({"js": "const c = [...document.querySelectorAll('#log .perm.balance')].pop(); \
                    if (!c) return null; \
                    const b = c.querySelector('.head b'); \
                    return JSON.stringify({ title: getComputedStyle(b).display !== 'none' ? b.textContent : 'hidden', \
                      free: c.querySelector('.head .sum').textContent, \
                      buttons: [...c.querySelectorAll('button')].map((b) => ({ act: b.dataset.act, \
                        text: b.textContent, pri: b.classList.contains('pri'), item: b.dataset.item })), \
                      said: [...c.querySelectorAll(':scope > .dec')].map((d) => d.textContent) });"}),
            )?;
            serde_json::from_str(v.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {v}"))
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;

        // No free model (a chat in the home folder): only another account, as the first way.
        let plain = chat(&r, "merhaba")?;
        send(&r, "no-balance")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm.balance button[data-act=\"balanceOther\"]", "timeout_ms": 20000}),
        )?;
        let c = card(&r)?;
        assert_eq!(c["title"], "Bakiye yetmedi", "{c}");
        assert_eq!(c["free"], "", "{c}");
        assert_eq!(
            c["said"][0],
            "Hesabın bu model için bakiyesi ya da kredisi kalmadı. Bu ajan ücretsiz model sunmuyor: \
             sohbeti başka bir hesaba devredebilirsin.",
            "{c}"
        );
        let buttons = c["buttons"].as_array().cloned().unwrap_or_default();
        assert_eq!(buttons.len(), 1, "only another account: {c}");
        assert_eq!(
            (&buttons[0]["text"], &buttons[0]["pri"]),
            (&json!("Başka hesap seç"), &json!(true)),
            "{c}"
        );
        let offered = r.call(
            "island.eval",
            json!({"js": "document.querySelector('#log .perm.balance button[data-act=\"balanceOther\"]').click(); \
                return [...document.querySelectorAll('#menu [data-pick]')].map(i => i.textContent);"}),
        )?;
        assert_eq!(
            offered,
            json!(["●claude-2"]),
            "the other account, not the chat's own"
        );
        let after = r.seq()?;
        r.call(
            "island.click",
            json!({"selector": "#menu [data-pick=\"0\"]"}),
        )?;
        let handed = r.event("chat_handed_over", after)?;
        assert_eq!(handed["from"], json!(plain), "{handed}");
        let hub = s.client(&rt);
        let state = rt
            .block_on(hub.call_raw("chat.page", json!({"chat": plain, "tail": 200})))
            .map_err(|e| format!("chat.page: {e}"))?["items"]
            .as_array()
            .and_then(|i| i.iter().rev().find(|i| i["kind"] == "balance").cloned())
            .unwrap_or(Value::Null);
        assert_eq!(
            state["state"], "other",
            "the handover answers the card: {state}"
        );

        // A free model: "Ücretsiz modelle devam et" first, another account beside it.
        new_agent(&r)?;
        let after = r.seq()?;
        let pressed = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": folder}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "with-free", "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'merhaba'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;
        send(&r, "no-balance")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm.balance button[data-act=\"balanceFree\"]", "timeout_ms": 20000}),
        )?;
        let c = card(&r)?;
        assert_eq!(c["free"], "Zen (free)", "{c}");
        assert_eq!(c["title"], "Bakiye yetmedi", "{c}");
        assert_eq!(
            c["said"][0],
            "Hesabın bu model için bakiyesi ya da kredisi kalmadı. Ücretsiz bir modelle devam \
             edebilir ya da sohbeti başka bir hesaba devredebilirsin.",
            "{c}"
        );
        let texts: Vec<(&Value, &Value, &Value)> = c["buttons"]
            .as_array()
            .map(|b| {
                b.iter()
                    .map(|b| (&b["act"], &b["text"], &b["pri"]))
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(
            texts,
            [
                (
                    &json!("balanceFree"),
                    &json!("Ücretsiz modelle devam et"),
                    &json!(true)
                ),
                (
                    &json!("balanceOther"),
                    &json!("Başka hesap seç"),
                    &json!(false)
                ),
            ],
            "{c}"
        );
        let item = c["buttons"][0]["item"].as_str().unwrap_or("").to_string();
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("balance-card.png")}),
            )?;
        }
        r.call(
            "island.click",
            json!({"selector": "#log .perm.balance button[data-act=\"balanceFree\"]"}),
        )?;
        drawn(
            &r,
            "Ücretsiz model Zen (free) seçildi; son mesaj yeniden gönderiliyor.",
        )?;
        drawn(&r, "echo: no-balance")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm.balance", "text": "Ücretsiz modelle devam edildi.", "timeout_ms": 20000}),
        )?;
        let c = card(&r)?;
        assert_eq!(c["buttons"], json!([]), "answered: {c}");
        r.call(
            "island.wait_for",
            json!({"selector": "#bar [data-act=\"settings\"]", "text": "Zen (free)", "timeout_ms": 20000}),
        )?;

        // Asked again (its button is gone; the bridge asks as the page would): answered already,
        // in the page's words.
        r.call(
            "island.eval",
            json!({"js": format!("window.faustianBridge.send('chat.balanceFree', {{ item: {} }}); return 'sent';", json!(item))}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": ".fa-attach-note", "text": "Bu kart zaten cevaplandı.", "timeout_ms": 20000}),
        )?;
        let note = r.call(
            "island.eval",
            json!({"js": "return document.querySelector('.fa-attach-note').textContent + '|' + document.getElementById('input').value;"}),
        )?;
        assert_eq!(
            note, "Bu kart zaten cevaplandı.|",
            "nothing typed is touched"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat at its usage limit goes on with another signed-in account (faustiand's
/// `chat.handover`, #352) only when the user picks it: "Başka hesapla" on the limit line and the
/// account pill offer the other accounts, not the chat's own; the one picked gets a new chat,
/// which the window shows, while the old one stays.
#[test]
fn a_chat_at_its_limit_goes_on_with_the_account_picked_for_it() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let old = chat(&r, "merhaba")?;
        // The account pill: a menu of the other account only.
        let pill = r.call(
            "island.eval",
            json!({"js": "const p = document.querySelector('#bar [data-act=\"account\"]'); \
                return p ? (p.disabled ? 'disabled' : 'enabled') : 'none';"}),
        )?;
        assert_eq!(pill, "enabled", "another account is signed in");
        send(&r, "hit-limit")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .tail.outcome.limit button[data-act=\"balanceOtherAccount\"]",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no \"Başka hesapla\": {e}"))?;
        let offered = r.call(
            "island.eval",
            json!({"js": "document.querySelector('#log > .tail.outcome.limit button[data-act=\"balanceOtherAccount\"]').click(); \
                return [...document.querySelectorAll('#menu [data-pick]')].map(i => i.textContent);"}),
        )?;
        assert_eq!(
            offered,
            json!(["●claude-2"]),
            "the other account, not the chat's own"
        );
        let after = r.seq()?;
        r.call(
            "island.click",
            json!({"selector": "#menu [data-pick=\"0\"]"}),
        )?;
        let handed = r.event("chat_handed_over", after)?;
        assert_eq!(handed["from"], json!(old), "{handed}");
        let new = handed["chat"].as_str().unwrap_or_default().to_string();
        assert!(!new.is_empty() && new != old, "{handed}");
        let shown = r.event("chat_ready", after)?;
        assert_eq!(shown["chat"], json!(new), "the new chat is shown: {shown}");
        // The old account is at its limit now: the new chat offers it nothing to go back to.
        r.call(
            "island.wait_for",
            json!({"selector": "#bar [data-act=\"account\"][disabled]", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the account at its limit is still offered: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Whether two places (`{x, y, w, h}`, as the shell says them) are one, to a pixel.
fn same_place(a: &Value, b: &Value) -> bool {
    ["x", "y", "w", "h"]
        .iter()
        .all(|k| match (a[k].as_f64(), b[k].as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 1.0,
            _ => false,
        })
}

/// The chat's place once the shell's page has the size `size` (a resized window's, less its top
/// bar), and once the app was told it after `after`. The page gets its size a moment after the
/// window's: on macOS's hidden window late enough that the place of the size before is told
/// after the resize (run 52512689248: 737 × 542, then the first resize's 713 × 593 after the
/// second resize, then the second's), so the first place told after a resize may be another's.
/// The shell's place is read once its page is laid out for that size (its `.fa-viewport`, 100vw
/// × 100vh, is of it: compat.js `fresh`), as the shell reads it.
fn place_for(r: &Run, size: [f64; 2], after: u64) -> Result<Value, String> {
    let js = format!(
        "if (Math.abs(innerWidth - {}) >= 1 || Math.abs(innerHeight - {}) >= 1) return null; \
         const v = document.querySelector('body > .fa-viewport'); \
         const f = v && v.getBoundingClientRect(); \
         if (f && (Math.abs(f.width - innerWidth) > 1 || Math.abs(f.height - innerHeight) > 1)) \
           return null; \
         const s = document.querySelector('#root .ajan.fa-panes .fa-focus > .slot') \
           || document.querySelector('#root .ajan .slot'); \
         if (!s) return null; const b = s.getBoundingClientRect(); \
         return JSON.stringify({{x: Math.round(b.left), y: Math.round(b.top), \
           w: Math.round(b.width), h: Math.round(b.height)}});",
        size[0], size[1]
    );
    let got = r
        .call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "until": js, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the shell's page did not get {size:?}: {e}"))?;
    let place: Value = serde_json::from_str(got["text"].as_str().unwrap_or_default())
        .map_err(|e| format!("the shell's place {got}: {e}"))?;
    loop {
        let told: Vec<(u64, Value)> = r
            .call("events", json!({}))?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["name"] == "chat_slot" && e["seq"].as_u64() > Some(after))
            .map(|e| {
                (
                    e["seq"].as_u64().unwrap_or(after),
                    e["data"]["slot"].clone(),
                )
            })
            .collect();
        if told.iter().any(|(_, p)| same_place(p, &place)) {
            return Ok(place);
        }
        let last = told.last().map_or(after, |(seq, _)| *seq);
        r.call(
            "wait_for",
            json!({"cond": {"event": "chat_slot", "after": last}, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the shell's place {place} was not told: {e}; told: {told:?}"))?;
    }
}

/// A chat whose place moves twice in a row (the window made smaller, then larger again) has
/// its page at the last place, and [`slot_back`] waits for that one, not for the first (the
/// hand-over's red in run 52364256182: the bar over the chat came and went).
#[test]
fn a_chat_moved_twice_has_its_page_at_the_last_place() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // What of the window's height the shell's page does not have (the window's top bar).
        let window = r.call("window.place", json!({}))?;
        let page = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return innerHeight;"}),
        )?;
        let top = window["h"].as_f64().unwrap_or(0.0) - page.as_f64().unwrap_or(0.0);
        let after = r.seq()?;
        r.call("window.resize", json!({"w": 1000.0, "h": 700.0}))?;
        let first = place_for(&r, [1000.0, 700.0 - top], after)?;
        let mid = r.seq()?;
        r.call("window.resize", json!({"w": 1200.0, "h": 780.0}))?;
        let second = place_for(&r, [1200.0, 780.0 - top], mid)?;
        assert!(
            !same_place(&first, &second),
            "the place moved twice: {first} {second}"
        );
        let slot = slot_back(&r, after)?;
        let now = r.call(
            "island.eval",
            json!({"js": "return [innerWidth, innerHeight];"}),
        )?;
        let events = r.call("events", json!({}))?;
        let places: Vec<Value> = events
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["name"] == "chat_slot" && e["seq"].as_u64() > Some(after))
            .map(|e| json!([e["seq"], e["data"]["slot"]]))
            .collect();
        let last = events
            .as_array()
            .and_then(|e| e.iter().rev().find(|e| e["name"] == "chat_slot").cloned())
            .map(|e| e["data"]["slot"].clone())
            .unwrap_or(Value::Null);
        assert!(
            same_place(&slot, &last) && same_place(&slot, &second),
            "the place said last, the second resize's: {slot}, last {last}, the second's \
             {second}; the places said after {after} (the second resize after {mid}): {places:?}"
        );
        assert!(
            (now[0].as_f64().unwrap_or(0.0) - last["w"].as_f64().unwrap_or(-9.0)).abs() < 2.0
                && (now[1].as_f64().unwrap_or(0.0) - last["h"].as_f64().unwrap_or(-9.0)).abs()
                    < 2.0,
            "the page is of the last place: {now} {last}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

#[test]
fn the_shells_handover_opens_the_chats_account_menu() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        // The menu's rows as "name|why|disabled"; the menu is not where the chat's island lies
        // over the shell (it would be covered).
        let menu = || -> Result<Value, String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".fa-handover button.o", "timeout_ms": 20000}),
            )
            .map_err(|e| format!("no hand-over menu: {e}"))?;
            let clear = shell(
                "const m = document.querySelector('.fa-handover').getBoundingClientRect(); \
                 const slot = document.querySelector('#root .ajan .slot'); \
                 const s = slot ? slot.getBoundingClientRect() : null; \
                 if (!s || s.width < 1) return 'no chat place'; \
                 return m.left < s.right && m.right > s.left && m.top < s.bottom && m.bottom > s.top \
                   ? 'under the chat' : 'clear';",
            )?;
            assert_eq!(clear, "clear");
            shell(
                "return [...document.querySelectorAll('.fa-handover button.o')].map((o) => \
                   [o.querySelector('.fa-h-name').textContent, \
                    (o.querySelector('.fa-h-why') || {}).textContent || '', o.disabled].join('|'));",
            )
        };
        let old = chat(&r, "merhaba")?;
        send(&r, "hit-limit")?;
        // "Başka hesapla" on the row stopped by its limit: the other account, to pick.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l3 .onward",
                "text": "Başka hesapla", "timeout_ms": 20000}),
        )?;
        shell("document.querySelector('#root .ajan .list .it .l3 .onward').click(); return true;")?;
        assert_eq!(menu()?, json!(["claude-2||false"]));
        shell(
            "document.querySelector('.fa-handover button.o[data-account=\"claude-2\"]').click(); \
             return true;",
        )?;
        // Then how (v2's "Özetle" / "Dökümle"), in the same menu; nothing is handed over yet.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".fa-handover .fa-h-title",
                "text": "claude-2 hesabına nasıl devredilsin", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the menu does not ask how: {e}"))?;
        let ways = shell(
            "return [...document.querySelectorAll('.fa-handover button.o')].map((o) => \
               [o.dataset.way, o.querySelector('.fa-h-name').textContent, \
                (o.querySelector('.fa-h-why') || {}).textContent || '', o.disabled].join('|'));",
        )?;
        let name = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return document.querySelector('#root .ajan .list .it .nm').textContent;"}),
        )?;
        let name = name.as_str().unwrap_or_default().to_string();
        assert_eq!(
            ways,
            json!([
                format!("summary|Özetle|{name} yazar; bu hesabın kullanımından düşer|false"),
                "transcript|Dökümle|kullanım harcamaz; bu hesap limitteyken de çalışır|false",
            ])
        );
        let after = r.seq()?;
        shell(
            "document.querySelector('.fa-handover button.o[data-way=\"summary\"]').click(); \
             return true;",
        )?;
        let called = r.event("chat_call", after)?;
        assert_eq!(
            (&called["method"], &called["chat"], &called["error"]),
            (&json!("chat.handover"), &json!(old), &Value::Null),
            "{called}"
        );
        let shown = r.event("chat_ready", after)?;
        let new = shown["chat"].as_str().unwrap_or_default().to_string();
        assert!(
            !new.is_empty() && new != old,
            "the new chat is shown: {shown}"
        );
        // (Its page is asked once the chat island has its place again: on Windows a call made
        // while the old chat gives way to it went unanswered.)
        slot_back(&r, after)?;
        // A summary was asked for: the old account is at its limit, so the new chat says it
        // summarizes the transcript itself (the hub's handover_way, way summary_by_next, in the
        // chat pane's Turkish words).
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .notice",
                "until": "return [...document.querySelectorAll('#log > .notice')]\
                   .map(n => n.textContent).find(t => t.includes('Dökümü bu sohbet kendisi özetliyor')) || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the new chat does not say how it was handed over: {e}"))?;
        // The new chat's "Devret": the account at its limit is there but cannot be picked.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .row button.sm.ghost",
                "text": "Devret", "timeout_ms": 20000}),
        )?;
        shell(
            "document.querySelector('#root .ajan .chead .row button.sm.ghost').click(); return true;",
        )?;
        let rows = menu()?;
        let row = rows[0].as_str().unwrap_or_default();
        assert!(
            row.starts_with("claude|Limit doldu") && row.ends_with("|true"),
            "{rows}"
        );
        // Escape shuts it; nothing was handed over.
        let after = r.seq()?;
        shell(
            "document.querySelector('.fa-handover button.o').dispatchEvent(\
               new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); \
             return !!document.querySelector('.fa-handover');",
        )
        .and_then(|v| {
            (v == json!(false))
                .then_some(())
                .ok_or(format!("still open: {v}"))
        })?;
        let since = r.call("events", json!({ "after": after }))?;
        assert!(!since.to_string().contains("chat_call"), "{since}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The history's search box looks in the closed chats' messages too (the hub's `chats.search`):
/// a word only the agent's answer has finds the chat, its quote under its name.
#[test]
fn the_historys_search_finds_a_closed_chat_by_what_its_agent_said() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let in_shell = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("shell {selector} {text:?}: {e}"))
        };
        chat(&r, "merhaba")?;
        drawn(&r, "echo: merhaba")?;
        in_shell("#root .ajan .list .it", "Sohbet 1")?;
        // Its turn over first: a chat at work is asked about before it closes.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it[aria-label*=\"Bitti\"]",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("its turn did not end: {e}"))?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .list .it button.x"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan",
                "until": "return document.querySelectorAll('#root .ajan .list .it').length === 0 || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("it is not closed: {e}"))?;
        go_to(&r, "history")?;
        in_shell("#root .hs-list .items", "merhaba")?;
        // "echo" is in the agent's answer only: not the chat's title or name.
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#root .hs .srch input", "text": "echo"}),
        )?;
        let found = in_shell("#root .hs-list .items .hc .fa-found", "echo")?;
        assert_eq!(found["text"], "Ajan: echo: merhaba", "{found}");
        let rows = shell("return document.querySelectorAll('#root .hs-list .items .hc').length;")?;
        assert_eq!(rows, 1);
        // A word in no chat: none left.
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#root .hs .srch input", "text": "yokbusöz"}),
        )?;
        in_shell("#root .hs-list .items .empty", "Uyan sohbet yok.")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A closed chat opens again from the history after the app was started again, its hub running
/// on (the same process): its row is listed, a double click shows the chat with what was said
/// in it, each item once, and its next message starts its agent again and is answered.
#[test]
fn a_closed_chat_opens_from_the_history_after_the_app_is_started_again() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut first = Run::start(&s, &drv);
    let mut hub = None;
    let steps = (|| {
        chat(&first, "merhaba")?;
        // Its turn over first: a chat at work is asked about before it closes.
        first
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .list .it[aria-label*=\"Bitti\"]",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("its turn did not end: {e}"))?;
        first.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .list .it button.x"}),
        )?;
        first
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan",
                    "until": "return document.querySelectorAll('#root .ajan .list .it').length === 0 || null;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("it is not closed: {e}"))?;
        hub = Some(s.hub_pid().ok_or("no hub")?);
        Ok(())
    })();
    // Ended at once: the hub it started runs on.
    let _ = first.app.kill();
    let _ = first.app.wait();
    steps.unwrap_or_else(|e: String| panic!("{e}"));

    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        assert_eq!(s.hub_pid(), hub, "the same hub");
        go_to(&r, "history")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .hs-list .items", "text": "merhaba",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the closed chat is not in the history: {e}"))?;
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "document.querySelector('#root .hs-list .items .hc')\
                .dispatchEvent(new MouseEvent('dblclick', { bubbles: true })); return true;"}),
        )?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;
        let count = |text: &str| {
            r.call(
                "island.eval",
                json!({"js": format!("return [...document.querySelectorAll('#log > *')]\
                    .filter((e) => e.textContent.includes({text:?})).length;")}),
            )
        };
        assert_eq!(count("echo: merhaba")?, 1, "the answer once");
        send(&r, "tekrar")?;
        drawn(&r, "echo: tekrar")?;
        assert_eq!(count("echo: merhaba")?, 1, "the answer still once");
        assert_eq!(count("echo: tekrar")?, 1);
        // Its agent took up its session; what that replays (the stand-in's "replayed") is
        // the chat's already and is not added again.
        assert_eq!(
            count("replayed")?,
            0,
            "the replayed history is not drawn again"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The history's period ("Bugün", "7 gün", "30 gün") filters its list: a closed chat last at
/// work ten days ago is listed in 30 days only, one from today in all three, and "Hepsi" counts
/// what is listed. The hub keeps no spending or turn counts yet, so no tiles of zeros are drawn:
/// one line says so instead.
#[test]
fn the_historys_period_filters_its_list_and_draws_no_figures_it_does_not_have() {
    let s = Scratch::new();
    s.sign_in("claude");
    let chats = s.home().join("chats");
    std::fs::create_dir_all(&chats).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let day = 86_400_000;
    for (n, text, at) in [(1, "eski iş", now - 10 * day), (2, "bugünkü iş", now)] {
        let saved = json!({
            "v": 1, "key": format!("hub:{n}"), "nickname": format!("Chat {n}"),
            "account": "claude", "folder": s.dir.path(), "lastActivity": at, "closed": true,
            "items": [{"kind": "user", "id": "u1", "text": text}],
        });
        std::fs::write(chats.join(format!("{n}.json")), saved.to_string()).unwrap();
    }
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        // The listed chats' titles once they are `want`.
        let listed = |want: Value| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .hs-list .items",
                    "until": format!("return JSON.stringify([...document.querySelectorAll('#root .hs-list .items .hc .n')]\
                        .map((n) => n.textContent)) === {:?} || null;", want.to_string()),
                    "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let had = shell("return [...document.querySelectorAll('#root .hs-list .items .hc .n')].map((n) => n.textContent);");
                format!("the list is not {want}: {e}; it has {had:?}")
            })
        };
        let hepsi =
            || shell("return document.querySelector('#root .hs-list .flt > span').textContent;");
        go_to(&r, "history")?;
        // 7 days at first.
        listed(json!(["bugünkü iş"]))?;
        assert_eq!(hepsi()?, "Hepsi · 1");
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .hs .seg > a:last-child"}),
        )?;
        listed(json!(["bugünkü iş", "eski iş"]))?;
        assert_eq!(hepsi()?, "Hepsi · 2");
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .hs .seg > a:first-child"}),
        )?;
        listed(json!(["bugünkü iş"]))?;
        let on = shell("return document.querySelector('#root .hs .seg > a.on').textContent;")?;
        assert_eq!(on, "Bugün");
        // No turn logged: no tiles, chart or tables of zeros; the empty state says so.
        let figures = shell(
            "return JSON.stringify({ drawn: document.querySelectorAll('#root .hs-cen .tiles, #root .hs-cen .chart, #root .hs-cen .two').length, \
               note: (document.querySelector('#root .hs-cen > .fa-hs-empty h3') || {}).textContent || null });",
        )?;
        let figures: Value =
            serde_json::from_str(figures.as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
        assert_eq!(figures["drawn"], 0, "{figures}");
        assert!(
            figures["note"]
                .as_str()
                .is_some_and(|t| t == "Bugün kayıtlı tur yok"),
            "{figures}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The shell's hand-over buttons (#386) are shown when another signed-in account can take the
/// chat: "Devret" in the chat header, "Başka hesapla" on a row stopped by its limit, and the
/// history's "Başka hesapla devam et" with its note. "Kodda aç" and "İş olarak kaydet" stay
/// hidden (nothing behind them yet). With one account they are all hidden (`list.rs`,
/// `the_panes_wiring_works_in_the_window`).
#[test]
fn the_shells_handover_buttons_are_shown_when_another_account_can_take_the_chat() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let in_shell = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("shell {selector} {text:?}: {e}"))
        };
        // The names of the shown buttons under `selector`, as a screen reader says them: without
        // a key hint (a11y.js hides "⌘." / "Ctrl+." and gives it as aria-keyshortcuts).
        let shown = |selector: &str| -> Result<Vec<String>, String> {
            let v = shell(&format!(
                "return [...document.querySelectorAll({})]\
                   .filter(b => b.offsetParent !== null).map(b => {{ const c = b.cloneNode(true); \
                     c.querySelectorAll('[aria-hidden=\"true\"]').forEach(h => h.remove()); \
                     return c.textContent.trim(); }});",
                json!(selector)
            ))?;
            serde_json::from_value(v).map_err(|e| e.to_string())
        };
        chat(&r, "merhaba")?;
        in_shell("#root .ajan .chead h1", "")?;
        // The turn over in the shell too: its "Durdur" (shown while the chat works) gone. The
        // shell is told a moment after the page drew the answer (Windows read it before, run
        // 52274678680).
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead", "timeout_ms": 20000,
                "until": "const s = document.querySelector('#root .ajan .chead .fa-stop'); \
                    return s && s.offsetParent !== null ? null : 'idle';"}),
        )
        .map_err(|e| format!("the chat still works in the shell: {e}"))?;
        assert_eq!(
            shown("#root .ajan .chead > .row:first-child > button")?,
            ["Devret"]
        );

        // The limit: the row's "Başka hesapla".
        send(&r, "hit-limit")?;
        in_shell("#root .ajan .list .it .l3", "Limit doldu")?;
        assert_eq!(shown("#root .ajan .list .it .onward")?, ["Başka hesapla"]);

        // The history's card of the chat, once its row's X closed it (the history has the
        // closed chats).
        let closed = shell(
            "const r = [...document.querySelectorAll('#root .ajan .list .it')]\
               .find(r => r.textContent.includes('Sohbet 1')); \
             const x = r && r.querySelector('button.x'); if (!x) return 'none'; \
             x.click(); return 'closed';",
        )?;
        assert_eq!(closed, "closed");
        let opened = shell(
            "const b = document.querySelector('#root .ajan button.fa-place[data-route=\"history\"]'); \
             if (!b) return 'none'; b.click(); return 'opened';",
        )?;
        assert_eq!(opened, "opened", "no history button");
        in_shell("#root .hs-list .items", "Sohbet 1")?;
        shell(
            "[...document.querySelectorAll('#root .hs-list .items .hc')]\
               .find(h => h.textContent.includes('Sohbet 1')).click(); return 'ok';",
        )?;
        in_shell("#root .hs .acts", "devam et")?;
        let acts = shown("#root .hs .acts > button")?;
        assert_eq!(acts.len(), 2, "{acts:?}");
        assert!(acts[1].starts_with("Başka hesapla devam et"), "{acts:?}");
        assert_eq!(shown("#root .hs .end > .aj-note")?.len(), 1);
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Waits for a `focus` event after seq `after` whose owner `want` takes; that owner.
fn focus_owner(r: &Run, mut after: u64, want: impl Fn(&str) -> bool) -> Result<String, String> {
    loop {
        let e = r.call(
            "wait_for",
            json!({"cond": {"event": "focus", "after": after}, "timeout_ms": 20000}),
        )?;
        after = e["event"]["seq"]
            .as_u64()
            .ok_or("a focus event with no seq")?;
        let owner = e["event"]["data"]["owner"].as_str().unwrap_or_default();
        if want(owner) {
            return Ok(owner.to_string());
        }
    }
}

/// The shell list's rows as (name, shown), in their order.
fn list_rows(r: &Run) -> Result<Vec<(String, bool)>, String> {
    let v = r.call(
        "island.eval",
        json!({"island": "shell", "js": "return JSON.stringify([...document.querySelectorAll('#root .ajan .list .it')] \
            .map((r) => [(r.querySelector('.nm') || {}).textContent || '', r.classList.contains('on')]));"}),
    )?;
    serde_json::from_str(v.as_str().unwrap_or("[]")).map_err(|e| format!("{e}: {v}"))
}

/// Waits (20 s, the page's MutationObserver) until `want`, a script condition on `rows` (the
/// shell list's rows as `[name, shown]`), holds; those rows.
fn list_until(r: &Run, what: &str, want: &str) -> Result<Vec<(String, bool)>, String> {
    let done = r
        .call(
            "island.wait_for",
            json!({"island": "shell", "timeout_ms": 20000, "until": format!(
                "const rows = [...document.querySelectorAll('#root .ajan .list .it')] \
                   .map((r) => [(r.querySelector('.nm') || {{}}).textContent || '', r.classList.contains('on')]); \
                 return ({want}) ? rows : null;"
            )}),
        )
        .map_err(|e| format!("the list never {what}: {e}; it is {:?}", list_rows(r)))?;
    let text = done["text"].as_str().unwrap_or("[]");
    serde_json::from_str(text).map_err(|e| format!("{e}: {done}"))
}

/// Hands the shown chat over as its user does: the shell's "Devret" in the chat's header, the
/// account, then its transcript ("Dökümle"); the accounts it offered.
fn hand_over_by_transcript(r: &Run, account: &str) -> Result<Value, String> {
    let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": "#root section.panel.chat .chead",
            "until": "return [...document.querySelectorAll('#root section.panel.chat .chead button')]\
              .some((b) => b.textContent.trim() === 'Devret') || null;",
            "timeout_ms": 20000}),
    )?;
    shell(
        "[...document.querySelectorAll('#root section.panel.chat .chead button')]\
           .find((b) => b.textContent.trim() === 'Devret').click(); return true;",
    )?;
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": ".fa-handover button.o[data-account]", "timeout_ms": 20000}),
    )?;
    let offered = shell(
        "return [...document.querySelectorAll('.fa-handover button.o[data-account]')]\
           .map((o) => o.dataset.account);",
    )?;
    shell(&format!(
        "document.querySelector('.fa-handover button.o[data-account={}]').click(); return true;",
        json!(account)
    ))?;
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": ".fa-handover button.o[data-way=\"transcript\"]",
            "timeout_ms": 20000}),
    )?;
    shell(
        "document.querySelector('.fa-handover button.o[data-way=\"transcript\"]').click(); \
         return true;",
    )?;
    Ok(offered)
}

/// The shell asked the hub to hand the chat `old` over (`chat.handover`, with no error) and the
/// new chat is shown: its key.
fn handed_over(r: &Run, after: u64, old: &str) -> Result<String, String> {
    let called = r.event("chat_call", after)?;
    assert_eq!(
        (&called["method"], &called["chat"], &called["error"]),
        (&json!("chat.handover"), &json!(old), &Value::Null),
        "{called}"
    );
    let shown = r.event("chat_ready", after)?;
    let new = shown["chat"].as_str().unwrap_or_default().to_string();
    assert!(
        !new.is_empty() && new != old,
        "the new chat is shown: {shown}"
    );
    Ok(new)
}

/// A chat handed over from the shell's "Devret" (the chat page's own account pill is not shown:
/// chat-skin.js) closes by itself once the new chat is at work (faustiand, #365): the new chat, with the other account, is shown and takes
/// the work from the old one's transcript; when its first turn is over, the old chat leaves the
/// shell's list and only the new one is left, shown.
#[test]
fn a_chat_handed_over_leaves_the_list_once_the_new_one_is_at_work() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let old = chat(&r, "fix the login page")?;
        let rows = list_until(&r, "showed the chat", "rows.length === 1")?;
        let old_name = rows[0].0.clone();
        let after = r.seq()?;
        let offered = hand_over_by_transcript(&r, "claude-2")?;
        assert_eq!(offered, json!(["claude-2"]), "the other account only");
        handed_over(&r, after, &old)?;
        // The new chat's agent works on the old one's transcript.
        let page = drawn(&r, "fix the login page")?;
        assert!(page.contains("echo: "), "{page}");
        // Then the old chat goes: one row is left, the new one, shown.
        let rows = list_until(
            &r,
            "lost the old chat",
            &format!("rows.length === 1 && rows[0][0] !== {}", json!(old_name)),
        )?;
        assert!(rows[0].1, "the new chat is the shown one: {rows:?}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat shown again is drawn where it was left (v2's `view`, which the pane keeps for the
/// chat's next page): scrolled up to its start, its thought opened, then another chat shown
/// and this one again, the page is still at its start and the thought still open (it was drawn
/// from the end, every box closed). Left at its end, it comes back at its end, and a new answer
/// keeps it there.
#[test]
fn a_chat_shown_again_is_drawn_where_it_was_left() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    const STOP: &str = "#go[data-act=\"cancel\"]";
    let steps = (|| {
        let a = open_chat(&r)?;
        send(&r, "think slow please")?;
        drawn(&r, "slow line 60")?;
        r.call(
            "island.wait_for",
            json!({"selector": STOP, "timeout_ms": 10000}),
        )?;
        r.call("island.click", json!({"selector": STOP}))?;
        turn_over(&r)?;
        let a_name = list_until(&r, "showed the chat", "rows.length === 1")?[0]
            .0
            .clone();
        r.call(
            "island.click",
            json!({"selector": ".thought[data-act=\"toggle-thought\"]"}),
        )?;
        r.call(
            "island.eval",
            json!({"js": "const l = document.getElementById('log'); l.scrollTop = 0; \
                l.dispatchEvent(new Event('scroll')); return l.scrollHeight - l.clientHeight;"}),
        )?;
        // The page tells the pane where it is at once on a change in its box (v2's
        // `saveView(true)`; on a scroll it waits 250 ms).
        r.call(
            "island.eval",
            json!({"js": "document.getElementById('input').dispatchEvent(new Event('input')); \
                return true;"}),
        )?;
        // Another chat, then this one again.
        let after = r.seq()?;
        r.call("chat.start", json!({"account": "claude"}))?;
        let b = r.event("chat_ready", after)?;
        assert_ne!(b["chat"], json!(a), "{b}");
        list_until(&r, "showed the other chat", "rows.length === 2")?;
        let after = r.seq()?;
        let clicked = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!(
                "const r = [...document.querySelectorAll('#root .ajan .list .it')]\
                   .find((r) => r.querySelector('.nm').textContent === {}); \
                 if (!r) return 'none'; r.click(); return 'clicked';",
                json!(a_name)
            )}),
        )?;
        assert_eq!(clicked, "clicked");
        let back = r.event("chat_ready", after)?;
        assert_eq!(back["chat"], json!(a), "{back}");
        drawn(&r, "slow line 60")?;
        let at = r.call(
            "island.wait_for",
            json!({"selector": "#log", "timeout_ms": 10000, "until":
                "const l = document.getElementById('log'); \
                 return l.scrollHeight - l.clientHeight > 400 ? JSON.stringify({top: l.scrollTop, \
                   room: l.scrollHeight - l.clientHeight, \
                   open: !!document.querySelector('.thought.open')}) : null;"}),
        )?;
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("chat-shown-again.png")}),
            )?;
        }
        let at: Value = serde_json::from_str(at["text"].as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {at}"))?;
        assert!(
            at["top"].as_f64().unwrap_or(f64::MAX) < 100.0,
            "back at its start, not its end: {at}"
        );
        assert_eq!(at["open"], json!(true), "its thought still open: {at}");

        // Left at its end, it comes back at its end, and stays there as a new answer comes.
        r.call(
            "island.eval",
            json!({"js": "const l = document.getElementById('log'); l.scrollTop = l.scrollHeight; \
                document.getElementById('input').dispatchEvent(new Event('input')); return true;"}),
        )?;
        let b_name = list_rows(&r)?
            .into_iter()
            .find(|(n, _)| *n != a_name)
            .map(|(n, _)| n)
            .ok_or("no other row")?;
        for (name, key) in [(&b_name, &b["chat"]), (&a_name, &json!(a))] {
            let after = r.seq()?;
            r.call(
                "island.eval",
                json!({"island": "shell", "js": format!(
                    "[...document.querySelectorAll('#root .ajan .list .it')]\
                       .find((r) => r.querySelector('.nm').textContent === {}).click(); return true;",
                    json!(name)
                )}),
            )?;
            let shown = r.event("chat_ready", after)?;
            assert_eq!(&shown["chat"], key, "{shown}");
        }
        drawn(&r, "slow line 60")?;
        send(&r, "one more")?;
        drawn(&r, "echo: one more")?;
        let end = r.call(
            "island.wait_for",
            json!({"selector": "#log", "timeout_ms": 10000, "until":
                "const l = document.getElementById('log'); \
                 return l.scrollHeight - l.clientHeight - l.scrollTop < 2 ? 'end' : null;"}),
        );
        let gap = r.call(
            "island.eval",
            json!({"js": "const l = document.getElementById('log'); \
                return l.scrollHeight - l.clientHeight - l.scrollTop;"}),
        );
        assert!(end.is_ok(), "the new answer is drawn at the end: {gap:?}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message half typed, the box still focused, and another chat shown by its key (⌘1…⌘9, the
/// key table's `agent.goto`) before the page's second has passed: shown again, the chat has it
/// in its box (the page keeps its draft 1 s after the last key, at once when the box empties or
/// loses focus; a key the window takes leaves the focus where it was). Emptied the same way, it
/// comes back empty: the draft before is not given back.
#[test]
fn a_draft_typed_just_before_another_chat_is_shown_by_its_key_is_there_when_it_comes_back() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let goto = |n: usize| {
        let keys = if cfg!(target_os = "macos") {
            format!("cmd-{n}")
        } else {
            format!("ctrl-{n}")
        };
        r.call("key", json!({ "keys": keys }))
    };
    let steps = (|| {
        let a = open_chat(&r)?;
        let after = r.seq()?;
        r.call("chat.start", json!({"account": "claude"}))?;
        let b = r.event("chat_ready", after)?["chat"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert_ne!(b, a);
        send(&r, "merhaba")?;
        drawn(&r, "echo: merhaba")?;
        turn_over(&r)?;
        // The rows as drawn: which one is each chat (the shown one is B).
        let rows = list_until(
            &r,
            "showed both chats",
            "rows.length === 2 && rows.some((r) => r[1])",
        )?;
        let at_b = rows.iter().position(|(_, on)| *on).unwrap_or(0) + 1;
        let at_a = 3 - at_b;
        let draft = "yarım kalmış bir mesaj";
        r.call("island.type", json!({"selector": "#input", "text": draft}))?;
        let focused = r.call(
            "island.eval",
            json!({"js": "const i = document.getElementById('input'); i.focus(); \
                return document.activeElement === i;"}),
        )?;
        assert_eq!(focused, true, "the box has the focus");
        // At once, well within the page's second.
        let after = r.seq()?;
        goto(at_a)?;
        let shown = r.event("chat_ready", after)?;
        assert_eq!(shown["chat"], json!(a), "{shown}");
        let after = r.seq()?;
        goto(at_b)?;
        let back = r.event("chat_ready", after)?;
        assert_eq!(back["chat"], json!(b), "{back}");
        let kept = r
            .call(
                "island.wait_for",
                json!({"selector": "#input", "timeout_ms": 10000, "until":
                    "const v = document.getElementById('input').value; return v ? v : null;"}),
            )
            .map_err(|e| format!("the draft is gone: {e}"))?;
        assert_eq!(kept["text"], draft, "{kept}");

        // Emptied, the focus still in the box, and away at once: back, the box is empty.
        let emptied = r.call(
            "island.eval",
            json!({"js": "const i = document.getElementById('input'); i.focus(); i.value = ''; \
                i.dispatchEvent(new Event('input', { bubbles: true })); \
                return document.activeElement === i && i.value === '';"}),
        )?;
        assert_eq!(emptied, true, "the box is empty and has the focus");
        let after = r.seq()?;
        goto(at_a)?;
        r.event("chat_ready", after)?;
        // The pane's copy is gone (an emptied box goes there at once).
        assert!(
            draft_gone_within(&s.home(), draft, Duration::from_secs(10)),
            "the draft is still kept on disk"
        );
        let after = r.seq()?;
        goto(at_b)?;
        let back = r.event("chat_ready", after)?;
        assert_eq!(back["chat"], json!(b), "{back}");
        drawn(&r, "echo: merhaba")?;
        let boxed = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('input').value;"}),
        )?;
        assert_eq!(boxed, "", "the draft before came back");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat handed over says at its head which chat it took the work over from, with v2's
/// "Sohbeti aç": once the old chat has closed, the click opens it again and shows it, listed
/// beside the new one, its agent not started by it. One deleted meanwhile: the shell's alert
/// line says why nothing opened.
#[test]
fn a_handed_over_chats_note_opens_the_chat_it_took_the_work_over_from() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    const OPEN: &str = "button[data-act=\"openHandedFrom\"]";
    let steps = (|| {
        let old = chat(&r, "fix the login page")?;
        let old_name = list_until(&r, "showed the chat", "rows.length === 1")?[0]
            .0
            .clone();
        let after = r.seq()?;
        hand_over_by_transcript(&r, "claude-2")?;
        let new = handed_over(&r, after, &old)?;
        drawn(&r, "fix the login page")?;
        list_until(
            &r,
            "lost the old chat",
            &format!("rows.length === 1 && rows[0][0] !== {}", json!(old_name)),
        )?;
        let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
        if let Some(dir) = &look {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            r.call(
                "island.wait_for",
                json!({"selector": "#log > .notice", "timeout_ms": 20000}),
            )?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("handed-from-note.png")}),
            )?;
        }
        r.call(
            "island.wait_for",
            json!({"selector": OPEN, "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        r.call("island.click", json!({"selector": OPEN}))?;
        let back = r.event("chat_ready", after)?;
        assert_eq!(back["chat"], json!(old), "{back}");
        let rows = list_until(&r, "listed the old chat again", "rows.length === 2")?;
        assert!(
            rows.iter().any(|(n, shown)| *n == old_name && *shown),
            "the old chat is the shown one: {rows:?} (new {new})"
        );
        if let Some(dir) = &look {
            r.call(
                "island.wait_for",
                json!({"selector": "#log", "timeout_ms": 20000}),
            )?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("handed-from-opened.png")}),
            )?;
        }
        let new_name = rows
            .iter()
            .find(|(n, _)| *n != old_name)
            .map(|(n, _)| n.clone())
            .unwrap_or_default();
        // Only shown: its agent is not started again by it.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let hub = s.client(&rt);
        let listed = rt.block_on(hub.call_raw("chats.list", json!({})));
        let row = listed
            .as_ref()
            .ok()
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|c| c["key"] == json!(old)).cloned())
            .unwrap_or_default();
        assert_eq!(
            (&row["state"], &row["sleeping"]),
            (&json!("idle"), &json!(true)),
            "the old chat's agent is not started: {row}"
        );
        // Deleted meanwhile: the click says why nothing opened. The shown chat deleted, the
        // app shows the new one by itself; its page is the one clicked.
        let after = r.seq()?;
        let forgot = rt.block_on(hub.call_raw("chat.forget", json!({"chat": old})));
        rt.block_on(hub.close());
        forgot.map_err(|e| e.to_string())?;
        let shown = r.event("chat_ready", after)?;
        assert_eq!(shown["chat"], json!(new), "{shown} ({new_name})");
        r.call(
            "island.wait_for",
            json!({"selector": OPEN, "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        r.call("island.click", json!({"selector": OPEN}))?;
        let asked = r.event("chat_open_asked", after)?;
        assert_eq!(asked["chat"], json!(old), "{asked}");
        let said = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".fa-notice[role=alert]", "timeout_ms": 20000}),
        )?;
        if let Some(dir) = &look {
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("handed-from-gone.png")}),
            )?;
        }
        let said = said["text"].as_str().unwrap_or_default();
        assert!(
            said.starts_with("Sohbet yeniden açılmadı: o sohbet silinmiş."),
            "{said}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat handed over whose new chat did not get going stays open and says so (#365): the old
/// chat's transcript asks for a long answer, so the new chat's first turn is one; stopped from
/// its page, the old chat stays in the list past the close delay, and shown again its page says
/// that the new chat did not get going.
#[test]
fn a_chat_handed_over_stays_when_the_new_ones_first_turn_is_stopped() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    const STOP: &str = "#go[data-act=\"cancel\"]";
    let stop = |r: &Run| -> Result<(), String> {
        r.call(
            "island.wait_for",
            json!({"selector": STOP, "timeout_ms": 10000}),
        )?;
        r.call("island.click", json!({"selector": STOP}))?;
        turn_over(r)
    };
    let steps = (|| {
        let old = open_chat(&r)?;
        send(&r, "slow please")?;
        drawn(&r, "slow line 2")?;
        stop(&r)?;
        let old_name = list_until(&r, "showed the chat", "rows.length === 1")?[0]
            .0
            .clone();
        let after = r.seq()?;
        hand_over_by_transcript(&r, "claude-2")?;
        handed_over(&r, after, &old)?;
        // The new chat's first turn is a long answer; it is stopped.
        drawn(&r, "slow line 2")?;
        stop(&r)?;
        let rows = list_until(&r, "showed both chats", "rows.length === 2")?;
        let new_name = rows
            .iter()
            .find(|(n, _)| *n != old_name)
            .map(|(n, _)| n.clone())
            .ok_or_else(|| format!("no new row: {rows:?}"))?;
        // Shown again, its page says why it stays.
        let after = r.seq()?;
        let clicked = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!(
                "const r = [...document.querySelectorAll('#root .ajan .list .it')]\
                   .find((r) => r.querySelector('.nm').textContent === {}); \
                 if (!r) return 'none'; r.click(); return 'clicked';",
                json!(old_name)
            )}),
        )?;
        assert_eq!(clicked, "clicked");
        let back = r.event("chat_ready", after)?;
        assert_eq!(back["chat"], json!(old), "{back}");
        drawn(
            &r,
            &format!("{new_name} işe koyulamadı; bu sohbet açık kalıyor."),
        )?;
        // The hub writes that notice when it gives up the close (faustiand's handover step
        // `Failed`), so from here on the old chat can no longer close: it is still listed.
        let rows = list_rows(&r)?;
        assert!(
            rows.iter().any(|(n, _)| *n == old_name),
            "the old chat closed: {rows:?}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The shell's right panel lists the files the shown chat's edits changed, with the lines
/// added and removed (v2's "Değişen dosyalar"), read from the chat once its turn is over.
#[test]
fn the_right_panel_lists_the_files_the_chats_edits_changed() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        // A single account: nowhere to hand the chat to, no "Devret" (handover.js, app.css). The
        // chat's header is drawn first (the shell's page may draw it after the chat's page is
        // ready), then its "Devret" is hidden.
        let devret = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root",
                "until": "const b = [...document.querySelectorAll('#root .ajan .chead button')] \
                    .find((b) => b.textContent.trim() === 'Devret'); return b ? getComputedStyle(b).display : null;",
                "timeout_ms": 20000}),
        )?;
        assert_eq!(devret["text"], "none", "{devret}");
        // The panel says that no file changed yet, under design/'s "Değişen dosyalar".
        let none = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ctxp .pane .empty", "timeout_ms": 20000}),
        )?;
        assert!(
            none["text"]
                .as_str()
                .unwrap_or("")
                .contains("Bu sohbette değişen dosya yok"),
            "{none}"
        );
        send(&r, "run-tools")?;
        let file = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ctxp .pane .file", "text": "notes.md",
                "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the edited file is not listed: {e}"))?;
        assert_eq!(file["text"], "/work/notes.md+1−1", "{file}");
        // Seen, not only drawn: the panel is not hidden.
        let shown = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const f = document.querySelector('#root .ctxp .pane .file'); \
                return f.getBoundingClientRect().width > 0;"}),
        )?;
        assert_eq!(shown, true);
        // Its tip says what a click does (the card of its last change), not v2's "Kodda aç".
        let tip = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return document.querySelector('#root .ctxp .pane .file').title;"}),
        )?;
        assert_eq!(tip, "Son düzenlemesine git");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The chat page's script that says where its focus is and whether the card `item` is in
/// sight in its log: it begins "focused, in sight" when all is well (", page unfocused" after
/// it where the web view does not have the system's focus).
fn card_state_js(item: &str) -> String {
    format!(
        "const a = document.activeElement; \
         const c = [...document.querySelectorAll('#log > [data-id]')].find((n) => n.dataset.id === {item:?}); \
         if (!c) return 'no card ' + {item:?} + ' among ' + document.querySelectorAll('#log > [data-id]').length; \
         const l = document.getElementById('log').getBoundingClientRect(), r = c.getBoundingClientRect(); \
         const seen = !(r.bottom < l.top || r.top > l.bottom); \
         return (a === c ? 'focused' : 'focus on ' + (a ? a.tagName + '#' + a.id + '.' + a.className : 'none')) \
           + (seen ? ', in sight' : ', out of sight (card ' + Math.round(r.top) + '..' + Math.round(r.bottom) \
             + ', log ' + Math.round(l.top) + '..' + Math.round(l.bottom) + ', scrollTop ' \
             + Math.round(document.getElementById('log').scrollTop) + ')') \
           + (document.hasFocus() ? '' : ', page unfocused');"
    )
}

/// Where the chat page's focus is and whether the card `item` is in sight: what a failed wait
/// for the card says, to read in a CI log; with what moved the focus since [`trace_focus`].
fn card_state(r: &Run, item: &str) -> String {
    let state = match r.call("island.eval", json!({ "js": card_state_js(item) })) {
        Ok(v) => v.as_str().unwrap_or_default().to_string(),
        Err(e) => format!("not read: {e}"),
    };
    format!("{state}; {}", focus_trace(r))
}

/// The chat page notes from now on each element that takes focus and when the page itself
/// gains or loses it: the time, the element, whether the page has the keyboard, and the calls
/// that led there (a script's `focus()` shows its caller; the web view's own focus shows only
/// this listener). For the CI log of a card that did not keep the focus ([`focus_trace`]).
fn trace_focus(r: &Run) -> Result<(), String> {
    r.call(
        "island.eval",
        json!({"js": "if (window.__faFocus) return true; const t0 = performance.now(); \
            const seen = []; window.__faFocus = seen; \
            const note = (kind, el) => { \
              const at = (new Error().stack || '').split('\\n').slice(2, 7).map((l) => l.trim()).join(' < '); \
              const what = el && el.tagName ? el.tagName + '#' + el.id : String(el); \
              seen.push(Math.round(performance.now() - t0) + 'ms ' + kind + ' ' + what \
                + (document.hasFocus() ? '' : ' (page unfocused)') + (at ? ' at ' + at : '')); \
              if (seen.length > 40) seen.shift(); }; \
            document.addEventListener('focusin', (e) => note('focusin', e.target), true); \
            window.addEventListener('focus', (e) => { if (e.target === window) note('page focus', window); }, true); \
            window.addEventListener('blur', (e) => { if (e.target === window) note('page blur', window); }, true); \
            return true;"}),
    )
    .map(drop)
    .map_err(|e| format!("the focus trace: {e}"))
}

/// What [`trace_focus`] noted, oldest first.
fn focus_trace(r: &Run) -> String {
    match r.call(
        "island.eval",
        json!({"js": "return (window.__faFocus || ['no trace']).join(' ; ');"}),
    ) {
        Ok(v) => format!("focus trace: {}", v.as_str().unwrap_or_default()),
        Err(e) => format!("focus trace not read: {e}"),
    }
}

/// Keeps the chats of the shell page's last few states as v2 got them (`[id, state, under,
/// kids]`), for [`fold_note`] when a fold is not drawn.
fn keep_states(r: &Run) -> Result<(), String> {
    r.call(
        "island.eval",
        json!({"island": "shell", "js": "window.__faStates = []; \
            window.addEventListener('message', (e) => { const d = e.data; \
              if (!d || d.type !== 'state') return; \
              window.__faStates.push(JSON.stringify([Math.round(performance.now()), \
                (d.chats || []).map((c) => [c.id, c.state, c.under, c.kids])])); \
              if (window.__faStates.length > 6) window.__faStates.shift(); }); \
            return true;"}),
    )
    .map(drop)
}

/// What a fold that was not drawn had to go on, for the failure's message: the page's last
/// states ([`keep_states`]), the hub's own rows (`startedBy` each), and whether the app that ran
/// is older than the shell pane's sources (a stale build of it) or not (a race).
fn fold_note(r: &Run, s: &Scratch) -> String {
    let states = r
        .call(
            "island.eval",
            json!({"island": "shell", "js": "return (window.__faStates || ['none kept']).join(' ; ');"}),
        )
        .map_or_else(|e| format!("not read: {e}"), |v| v.as_str().unwrap_or("").to_string());
    let rows = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())
        .and_then(|rt| {
            let hub = s.client(&rt);
            let listed = rt.block_on(hub.call_raw("chats.list", json!({})));
            rt.block_on(hub.close());
            listed.map_err(|e| e.to_string())
        })
        .map_or_else(
            |e| format!("not read: {e}"),
            |v| {
                let rows = v.get("chats").or_else(|| v.get("list")).unwrap_or(&v);
                rows.as_array()
                    .map(|a| {
                        a.iter()
                            .map(|c| format!("{} startedBy {}", c["key"], c["startedBy"]))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default()
            },
        );
    format!("page states: {states}; hub rows: {rows}; {}", build_note())
}

/// Whether the app binary that ran is as new as the shell pane's sources: older means a stale
/// build of it ran (its path and times said), not the code under test.
fn build_note() -> String {
    let at = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let app = std::path::Path::new(env!("CARGO_BIN_EXE_faustian-app"));
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fa-shell-pane/src");
    let newest = std::fs::read_dir(&sources)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((at(&e.path())?, e.path())))
        .max();
    let secs = |t: std::time::SystemTime| {
        t.duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    };
    match (at(app), newest) {
        (Some(built), Some((changed, file))) => format!(
            "app {} built at {}, {} changed at {}: {}",
            app.display(),
            secs(built),
            file.display(),
            secs(changed),
            if built < changed {
                "the app is older than its sources (a stale build ran)"
            } else {
                "the app is as new as its sources (not a stale build)"
            }
        ),
        _ => format!("app {}: its time or its sources' not read", app.display()),
    }
}

/// The shell's right panel lists the shown chat's subagents ("Alt ajanlar"), each with its title,
/// steps and state, the tab counting them.
#[test]
fn a_changed_files_row_shows_the_card_of_its_last_change_in_the_chat() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        send(&r, "run-tools")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ctxp .pane .file", "text": "notes.md",
                "timeout_ms": 20000}),
        )?;
        // Later messages push the card up, out of sight.
        let sight = "const c = [...document.querySelectorAll('#log > [data-id]')]\
               .filter((n) => n.textContent.includes('notes.md')).pop(); if (!c) return 'none'; \
             const l = document.getElementById('log').getBoundingClientRect(), r = c.getBoundingClientRect(); \
             return r.bottom < l.top || r.top > l.bottom ? 'out' : 'in';";
        for i in 0..30 {
            if r.call("island.eval", json!({ "js": sight }))? == "out" {
                break;
            }
            let text = format!("mesaj {i}\n{}", "satır\n".repeat(6));
            send(&r, &text)?;
            drawn(&r, &format!("mesaj {i}"))?;
        }
        assert_eq!(r.call("island.eval", json!({ "js": sight }))?, "out");
        // The keyboard on the shell, as after a click there (F6 from the chat page).
        let t = r.seq()?;
        r.call(
            "island.eval",
            json!({"js": "(document.activeElement || document.body).dispatchEvent(new KeyboardEvent('keydown', \
                { key: 'F6', code: 'F6', bubbles: true, cancelable: true })); return true;"}),
        )?;
        focus_owner(&r, t, |o| o.starts_with("shell") || o == "title")?;
        trace_focus(&r)?;
        let after = r.seq()?;
        // Clicked where a person would: the row is what a click on its middle hits (the driver's
        // click is the page's own, which no stylesheet stops).
        let hit = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const f = document.querySelector('#root .ctxp .pane .file'); \
                const b = f.getBoundingClientRect(); \
                const at = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); \
                if (getComputedStyle(f).pointerEvents === 'none' || !at || !f.contains(at)) return 'not hit'; \
                f.click(); return 'hit';"}),
        )?;
        assert_eq!(hit, "hit", "the row takes no click");
        let asked = r.event("chat_reveal", after)?;
        let item = asked["item"].as_str().unwrap_or_default().to_string();
        assert!(!item.is_empty(), "{asked}");
        // The card has the focus, in sight in the log, and it is the edit of the file.
        let js = format!(
            "const a = document.activeElement; if (!a || a.dataset.id !== {item:?}) return null; \
             const l = document.getElementById('log').getBoundingClientRect(), r = a.getBoundingClientRect(); \
             if (r.bottom < l.top || r.top > l.bottom) return null; \
             return a.textContent.includes('notes.md') ? 'shown' : 'another card';"
        );
        let shown = r
            .call("island.wait_for", json!({"timeout_ms": 10000, "until": js}))
            .map_err(|e| format!("the card is not shown ({}): {e}", card_state(&r, &item)))?;
        assert_eq!(shown["text"], "shown", "{shown}");
        // The keyboard went to the chat page with it.
        focus_owner(&r, after, |o| o == "chat")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A changed file's row clicked while the agent's answer still streams: the card of its last
/// change is shown and focused, and stays so as the answer goes on (the log drawn again on each
/// piece does not take it out of sight nor the focus off it).
#[test]
fn a_changed_files_row_shows_its_card_while_an_answer_streams() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        send(&r, "run-tools")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ctxp .pane .file", "text": "notes.md",
                "timeout_ms": 20000}),
        )?;
        let sight = "const c = [...document.querySelectorAll('#log > [data-id]')]\
               .filter((n) => n.textContent.includes('notes.md')).pop(); if (!c) return 'none'; \
             const l = document.getElementById('log').getBoundingClientRect(), r = c.getBoundingClientRect(); \
             return r.bottom < l.top || r.top > l.bottom ? 'out' : 'in';";
        for i in 0..30 {
            if r.call("island.eval", json!({ "js": sight }))? == "out" {
                break;
            }
            let text = format!("mesaj {i}\n{}", "satır\n".repeat(6));
            send(&r, &text)?;
            drawn(&r, &format!("mesaj {i}"))?;
        }
        assert_eq!(r.call("island.eval", json!({ "js": sight }))?, "out");
        // A long answer streams (a line every 50 ms).
        send(&r, "slow")?;
        drawn(&r, "slow line 3")?;
        trace_focus(&r)?;
        let after = r.seq()?;
        let hit = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const f = document.querySelector('#root .ctxp .pane .file'); \
                f.click(); return 'hit';"}),
        )?;
        assert_eq!(hit, "hit");
        let asked = r.event("chat_reveal", after)?;
        let item = asked["item"].as_str().unwrap_or_default().to_string();
        let held = card_state_js(&item);
        r.call(
            "island.wait_for",
            json!({"timeout_ms": 10000,
                "until": format!("const h = (() => {{ {held} }})(); return h.startsWith('focused, in sight') ? h : null;")}),
        )
        .map_err(|e| format!("the card is not shown ({}): {e}", card_state(&r, &item)))?;
        // The answer goes on, many pieces later.
        let line = drawn(&r, "slow line 40").map(|_| ()).and_then(|_| {
            r.call("island.eval", json!({ "js": held }))
                .map_err(|e| e.to_string())
        })?;
        let line = line.as_str().unwrap_or_default();
        assert!(
            line.starts_with("focused, in sight"),
            "while the answer streams: {line}; {}",
            focus_trace(&r)
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

#[test]
fn the_right_panel_lists_the_chats_subagents() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        send(&r, "run-subagent")?;
        let head = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ctxp .fa-subs .fa-sec",
                "text": "Alt ajanlar· 1", "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the subagent is not counted: {e}"))?;
        assert_eq!(head["text"], "Alt ajanlar· 1", "{head}");
        let rows = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return [...document.querySelectorAll('#root .ctxp .fa-subs .file')].map(f => f.textContent);"}),
        )?;
        assert_eq!(
            rows,
            json!(["AAlt ajan · Find the startExplore1 araçBİTTİ"])
        );
        // Its row shows its box in the chat (its tip says so): focused, in sight in the log.
        let tip = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root",
                "until": "const f = document.querySelector('#root .ctxp .pane .file.fa-sub'); return f && f.title || null;",
                "timeout_ms": 10000}),
        )?;
        assert_eq!(tip["text"], "Sohbetteki kutusuna git", "{tip}");
        let after = r.seq()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ctxp .pane .file.fa-sub"}),
        )?;
        let asked = r.event("chat_reveal", after)?;
        let item = asked["item"].as_str().unwrap_or_default().to_string();
        assert!(!item.is_empty(), "{asked}");
        let js = format!(
            "const a = document.activeElement; if (!a || a.dataset.id !== {item:?}) return null; \
             const l = document.getElementById('log').getBoundingClientRect(), r = a.getBoundingClientRect(); \
             if (r.bottom < l.top || r.top > l.bottom) return null; \
             return a.textContent.includes('Find the start') ? 'shown' : 'another card';"
        );
        let shown = r
            .call("island.wait_for", json!({"timeout_ms": 10000, "until": js}))
            .map_err(|e| format!("its box is not shown: {e}"))?;
        assert_eq!(shown["text"], "shown", "{shown}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The right panel follows the shown chat (#366, #367, #373): a chat that edited a file and ran
/// a subagent lists them; another chat shown, the panel says it has no changed file and counts
/// no subagent; the first one shown again, its file and subagent are back.
#[test]
fn the_right_panel_follows_the_shown_chat() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let shell_wait = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{selector} {text:?}: {e}"))
        };
        const FILES: &str = "#root .ctxp .fa-files";
        const SUBS: &str = "#root .ctxp .fa-subs";
        // A section's rows (or its line when it has none); none when the section is not drawn.
        let tab = |sel: &str| -> Result<Value, String> {
            shell(&format!(
                "return [...document.querySelectorAll({0} + ' .file, ' + {0} + ' .empty')] \
                   .map(f => f.textContent);",
                json!(sel)
            ))
        };
        let first = chat(&r, "merhaba")?;
        send(&r, "run-tools")?;
        shell_wait("#root .ctxp .fa-files .file", "notes.md")?;
        send(&r, "run-subagent")?;
        shell_wait(SUBS, "Alt ajanlar· 1")?;
        let rows = list_until(&r, "showed the chat", "rows.length === 1")?;
        let first_name = rows[0].0.clone();

        let second = chat(&r, "merhaba")?;
        assert_ne!(first, second);
        // The second chat's panel, once read: no changed file.
        tab(FILES)?;
        shell_wait("#root .ctxp .pane .empty", "Bu sohbette değişen dosya yok.")?;
        let files = tab(FILES)?;
        assert_eq!(
            files,
            json!(["Bu sohbette değişen dosya yok."]),
            "the second chat's panel"
        );
        let subs = tab(SUBS)?;
        assert_eq!(
            subs,
            json!([]),
            "the first chat's subagent on the second's panel: {subs}"
        );

        let after = r.seq()?;
        let clicked = shell(&format!(
            "const r = [...document.querySelectorAll('#root .ajan .list .it')]\
               .find((r) => r.querySelector('.nm').textContent === {}); \
             if (!r) return 'none'; r.click(); return 'clicked';",
            json!(first_name)
        ))?;
        assert_eq!(clicked, "clicked");
        let back = r.event("chat_ready", after)?;
        assert_eq!(back["chat"], json!(first), "{back}");
        shell_wait(SUBS, "Alt ajanlar· 1")?;
        let subs = tab(SUBS)?;
        assert_eq!(
            subs,
            json!(["AAlt ajan · Find the startExplore1 araçBİTTİ"])
        );
        tab(FILES)?;
        let file = shell_wait("#root .ctxp .fa-files .file", "notes.md")?;
        assert_eq!(file["text"], "/work/notes.md+1−1", "{file}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An account whose folder Claude Code has run with (its `.claude.json` says
/// `hasCompletedOnboarding`) but that shows no sign-in may still be signed in by a key in the
/// keychain: the new agent dialog offers "Başlat" beside "Giriş yap", and "Başlat" starts the
/// chat (the hub tries; without a key the agent says so). A fresh folder's account offers only
/// "Giriş yap" (`the_panes_wiring_works_in_the_window`).
#[test]
fn a_used_account_folder_without_a_sign_in_may_still_start() {
    let s = Scratch::new();
    let folder = s.home().join("accounts").join("claude");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(".claude.json"),
        json!({"hasCompletedOnboarding": true}).to_string(),
    )
    .unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .foot .err",
                "text": "oturum görünmüyor", "timeout_ms": 20000}),
        )?;
        let foot = shell(
            "return [...document.querySelectorAll('.na-modal .foot button')]\
               .map((b) => [b.textContent.trim(), b.classList.contains('primary')]);",
        )?;
        assert_eq!(
            foot,
            json!([
                ["İptal Esc", false],
                ["Giriş yap", false],
                // (Its key as this computer writes it.)
                [
                    if cfg!(target_os = "macos") {
                        "Başlat ⌘↵"
                    } else {
                        "Başlat Ctrl+↵"
                    },
                    true
                ]
            ]),
            "{foot}"
        );
        let after = r.seq()?;
        shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); ta.value = 'merhaba'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); \
             document.querySelector('.na-modal .foot button.primary').click(); return 'ok';",
        )?;
        let started = r.event("chat_started", after)?;
        assert!(started["chat"].as_str().is_some(), "{started}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// What the shell and chat panes wire, end to end in the window (what `tests/list.rs` does not
/// cover): the new agent dialog's "Giriş yap" for a signed-out account shows the hub's sign-in
/// command as a line to copy; a model picked on the chat page reaches the agent; a chat whose
/// agent died mid-turn is "Yarım kaldı" in the list and its "Devam et" goes on; one a usage
/// limit stopped is "Limit doldu" with no "Başka hesapla".
#[test]
fn the_panes_wiring_works_in_the_window() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let in_shell = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("shell {selector} {text:?}: {e}"))
        };
        // A chat with the defaults: its account's folder is made, with no sign-in in it.
        chat(&r, "merhaba")?;
        in_shell("#root .ajan .list", "Sohbet 1")?;

        // "Giriş yap": the dialog's foot says how, the command on its own line, selectable.
        new_agent(&r)?;
        in_shell(".na-modal .foot button.primary", "Giriş yap")?;
        shell("document.querySelector('.na-modal .foot button.primary').click(); return 'ok';")?;
        in_shell(".na-modal .foot .err", "CLAUDE_CONFIG_DIR=")?;
        let foot = shell(
            "const e = document.querySelector('.na-modal .foot .err'); \
             const c = getComputedStyle(e); \
             return JSON.stringify({ text: e.textContent, select: c.userSelect || c.webkitUserSelect, \
               lines: e.getClientRects().length, ws: c.whiteSpace });",
        )?;
        let foot: Value = serde_json::from_str(foot.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {foot}"))?;
        let text = foot["text"].as_str().unwrap_or("");
        // The account's folder is new: Claude opens its sign-in by itself (the hub's `signIn`
        // has no `then`), nothing to type in it.
        assert!(
            text.contains("Claude giriş ekranını açar")
                && !text.contains("/login")
                && text.contains("claude"),
            "{foot}"
        );
        assert!(
            text.contains(&*s.home().join("accounts").join("claude").to_string_lossy())
                || text.contains("$HOME/"),
            "the account's folder: {foot}"
        );
        assert_ne!(
            foot["select"], "none",
            "the command can be selected: {foot}"
        );
        assert_eq!(
            foot["ws"], "pre-line",
            "the command stays on a line of its own: {foot}"
        );
        let closed = r.seq()?;
        shell(
            "[...document.querySelectorAll('button')]\
               .find(b => b.textContent.trim().startsWith('İptal')).click(); return 'ok';",
        )?;
        // The dialog took the chat's place; once that is given back, the chat's page has its size
        // again before its menu opens (a menu placed before the page is resized stays where it
        // was: on Linux the resize comes a moment later).
        slot_back(&r, closed)?;

        // A model picked from the chat page's settings pill reaches the agent.
        r.call(
            "island.click",
            json!({"selector": "#bar [data-act=\"settings\"]"}),
        )?;
        r.call(
            "island.eval",
            json!({"js": "const it = [...document.querySelectorAll('#menu .it')] \
                .find((e) => e.textContent.trim().startsWith('Opus')); it.click(); return 'ok';"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#bar [data-act=\"settings\"]", "text": "Opus", "timeout_ms": 20000}),
        )?;
        send(&r, "options?")?;
        drawn(&r, "model=opus")?;

        // The agent dies mid-turn: "Yarım kaldı" in the list; its "Devam et" goes on.
        send(&r, "exit")?;
        in_shell("#root .ajan .list .it .l3", "Yarım kaldı")?;
        let go = shell(
            "const b = [...document.querySelectorAll('#root .ajan .list .it .onward')]\
               .find(b => b.textContent.trim() === 'Devam et'); \
             if (!b || b.offsetParent === null) return 'hidden'; b.click(); return 'pressed';",
        )?;
        assert_eq!(go, "pressed");
        drawn(&r, "echo: Devam et")?;

        // A usage limit: "Limit doldu" (with when it opens), no "Başka hesapla".
        send(&r, "hit-limit")?;
        let line = in_shell("#root .ajan .list .it .l3", "Limit doldu")?;
        let line = line["text"].as_str().unwrap_or_default().to_string();
        assert!(line.contains("'de açılır"), "the hub knew when: {line}");
        let other = shell(
            "const b = [...document.querySelectorAll('#root .ajan .list .it .onward')]\
               .find(b => b.textContent.includes('Başka hesapla')); \
             return b ? (b.offsetParent === null ? 'hidden' : 'shown') : 'none';",
        )?;
        assert_eq!(other, "hidden");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A folded box (v2's thought, MCP line, compaction summary) opens from the keyboard: its label
/// is a button (Tab reaches it, Enter and Space click it) that says whether the box is open, and
/// its click opens and closes the box through v2's own handler. The stand-in has no thoughts
/// yet, so v2's thought markup is put into the log as v2's `paint` draws it.
#[test]
fn a_thought_box_opens_from_the_keyboard() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        r.call(
            "island.eval",
            json!({"js": "const n = document.createElement('div'); n.className = 'step'; \
                n.dataset.id = 'fa-test-thought'; \
                n.innerHTML = '<div class=\"thought \" data-act=\"toggle-thought\" data-key=\"fa-test-thought\">Düşünce<div class=\"body\">gizli düşünce</div></div>'; \
                document.getElementById('log').append(n); return 'ok';"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .thought > button.fa-fold-head", "text": "Düşünce", "timeout_ms": 10000}),
        )?;
        let look = "const b = document.querySelector('#log .thought > button.fa-fold-head'); \
            const body = document.getElementById(b.getAttribute('aria-controls')); \
            return JSON.stringify({ tag: b.tagName, type: b.type, tab: b.tabIndex, expanded: b.getAttribute('aria-expanded'), \
              shown: !!body && getComputedStyle(body).display !== 'none', body: body ? body.textContent : null, \
              label: b.textContent });";
        let seen = |js: &str| -> Result<Value, String> {
            let v = r.call("island.eval", json!({ "js": js }))?;
            serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}"))
        };
        let closed = seen(look)?;
        assert_eq!(
            (
                closed["tag"].as_str(),
                closed["type"].as_str(),
                closed["tab"].as_i64()
            ),
            (Some("BUTTON"), Some("button"), Some(0)),
            "a button the keyboard reaches: {closed}"
        );
        assert_eq!(closed["label"], "Düşünce", "{closed}");
        assert_eq!(closed["body"], "gizli düşünce", "{closed}");
        assert_eq!(
            (closed["expanded"].as_str(), closed["shown"].as_bool()),
            (Some("false"), Some(false)),
            "{closed}"
        );
        r.call(
            "island.click",
            json!({"selector": "#log .thought > button.fa-fold-head"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .thought.open > button.fa-fold-head[aria-expanded=\"true\"]", "timeout_ms": 10000}),
        )?;
        let open = seen(look)?;
        assert_eq!(open["shown"], true, "{open}");
        r.call(
            "island.click",
            json!({"selector": "#log .thought > button.fa-fold-head"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .thought:not(.open) > button.fa-fold-head[aria-expanded=\"false\"]", "timeout_ms": 10000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A turn's plan (faustiand's one `plan` item, changed in place) is drawn as v2 draws it: its
/// title and its steps, the one done struck through, once in the log however often it changed.
#[test]
fn a_turns_plan_is_drawn_once_with_its_done_step_struck_through() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "make-plan")?;
        drawn(&r, "echo: make-plan")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .plan div.done", "text": "Read the code", "timeout_ms": 20000}),
        )?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const plans = document.querySelectorAll('#log .plan'); const p = plans[plans.length - 1]; \
                return JSON.stringify({ plans: plans.length, title: (p.querySelector('b') || {}).textContent || '', \
                  steps: [...p.querySelectorAll('div')].map((d) => ({ text: d.textContent.trim(), done: d.classList.contains('done'), \
                    struck: getComputedStyle(d).textDecorationLine })) });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        assert_eq!(seen["plans"], 1, "one item, changed in place: {seen}");
        assert!(!seen["title"].as_str().unwrap_or("").is_empty(), "{seen}");
        let steps = seen["steps"].as_array().cloned().unwrap_or_default();
        let said: Vec<(String, bool)> = steps
            .iter()
            .map(|d| {
                (
                    d["text"].as_str().unwrap_or("").to_string(),
                    d["done"] == true,
                )
            })
            .collect();
        assert_eq!(
            said,
            vec![
                ("✓ Read the code".to_string(), true),
                ("○ Change it".to_string(), false),
                ("○ Test it".to_string(), false)
            ],
            "{seen}"
        );
        assert!(
            steps[0]["struck"]
                .as_str()
                .unwrap_or("")
                .contains("line-through"),
            "{seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// What the chat's header (faustiand's meta, #300) says, where v2's page shows it: how full the
/// context is in the bar, a message waiting for the running turn above the composer (no ✕ yet;
/// gone with the turn's stop),
/// a turn the agent died in as "Yarım kaldı" with "Devam et" on the last line, and a usage
/// limit as "Limit doldu · …'de açılır" there, with no "Başka hesapla".
#[test]
fn the_chat_page_shows_the_context_the_queue_and_how_the_turn_ended() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let wait = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{selector} {text:?}: {e}"))
        };
        chat(&r, "merhaba")?;
        // The context: 52 000 of 200 000 tokens.
        send(&r, "usage?")?;
        drawn(&r, "echo: usage?")?;
        wait("#bar .ctx", "Bağlam %26")?;

        // A message sent while a turn runs waits above the composer, then goes.
        send(&r, "slow")?;
        drawn(&r, "slow line 1")?;
        send(&r, "sonraki")?;
        wait("#queue .q", "sonraki")?;
        let x = r.call(
            "island.eval",
            json!({"js": "const b = document.querySelector('#queue .q button[data-act=\"unqueue\"]'); \
                return b ? (b.offsetParent === null ? 'hidden' : 'shown') : 'none';"}),
        )?;
        assert_eq!(x, "shown", "its ✕ takes it back (chat.unqueue)");
        // No ↑: this agent takes no message into a running turn (the meta's canSteer).
        let up = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#queue button[data-act=\"steerQueued\"]').length;"}),
        )?;
        assert_eq!(up, 0, "no ↑ for an agent that cannot take it");
        // Stopped: what waited is kept (`chat.stop`, as v2) and goes once the stopped turn is
        // over; it leaves the queue and is answered.
        r.call(
            "island.click",
            json!({"selector": "#go[data-act=\"cancel\"]"}),
        )?;
        drawn(&r, "echo: sonraki")?;
        turn_over(&r)?;
        r.call(
            "island.wait_for",
            json!({"selector": "#queue:empty", "timeout_ms": 10000}),
        )
        .map_err(|e| format!("the queue left: {e}"))?;

        // The agent dies mid-turn: the last line says so, and its "Devam et" goes on.
        send(&r, "exit")?;
        wait("#log > .tail.outcome.interrupted", "Yarım kaldı")?;
        r.call(
            "island.click",
            json!({"selector": "#log > .tail.outcome.interrupted button[data-act=\"continueTurn\"]"}),
        )?;
        drawn(&r, "echo: Devam et")?;

        // The usage limit: when it opens, and no other account offered.
        send(&r, "hit-limit")?;
        let tail = wait("#log > .tail.outcome.limit", "Limit doldu")?;
        let tail = tail["text"].as_str().unwrap_or_default().to_string();
        assert!(tail.contains("'de açılır"), "{tail}");
        let other = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#log > .tail button[data-act=\"balanceOtherAccount\"]').length;"}),
        )?;
        assert_eq!(other, 0, "no \"Başka hesapla\"");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's "Klasör seç…" (shown) reaches the window (the shell pane's
/// `App::PickFolder`, reported as `pick_folder`), which opens the system's folder picker; under
/// the driver no panel opens and `folder.pick` gives the folder instead. The dialog lists it,
/// picks it, and the chat "Başlat" starts works there (`agent.start`'s folder).
#[test]
fn the_dialogs_pick_folder_reaches_the_window() {
    let s = Scratch::new();
    s.sign_in("claude");
    let picked = s.work().join("proje");
    std::fs::create_dir_all(&picked).unwrap();
    let picked = picked.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        let after = r.seq()?;
        let pressed = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')); \
             if (!b) return 'none'; if (b.offsetParent === null) return 'hidden'; \
             b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": picked}))?;
        let chosen = r.event("folder_picked", after)?;
        assert_eq!(chosen["path"], picked);
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "proje", "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'merhaba'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        let chat = r.event("chat_started", after)?;
        assert_eq!(chat["folder"], picked, "{chat}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message waiting for a running turn goes into it with its ↑ (faustiand's `chat.steer`,
/// #342) when the agent can take one (the meta's `canSteer`): it leaves the queue and the agent
/// answers it within the turn. (One typed on the page joins the turn by itself; this one was
/// sent to wait, `chat.send {queue: true}`.)
/// One with an image has no ↑ (the hub does not take it into the turn, the meta's
/// `queuedAttachments`); one without it beside it keeps its own.
#[test]
fn a_waiting_messages_up_arrow_sends_it_into_the_running_turn() {
    let s = Scratch::new();
    s.sign_in("claude");
    // The stand-in takes messages into a running turn only in a folder named so.
    let folder = s.work().join("can-steer");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        let wait = |chat: &str, text: &str| {
            rt.block_on(hub.call_raw(
                "chat.send",
                json!({"chat": chat, "text": text, "queue": true}),
            ))
            .map_err(|e| format!("chat.send: {e}"))
        };
        new_agent(&r)?;
        let after = r.seq()?;
        let pressed = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": folder}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "can-steer", "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'merhaba'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        let chat = r.event("chat_started", after)?["chat"]
            .as_str()
            .unwrap_or("")
            .to_string();
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;
        // "merhaba"'s turn over: "slow" starts a turn of its own, not one typed into the turn
        // that is ending (the folder's agent takes those in).
        turn_over(&r)?;
        send(&r, "slow")?;
        drawn(&r, "slow line 1")?;
        wait(&chat, "araya gir")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#queue .q button[data-act=\"steerQueued\"]", "timeout_ms": 10000}),
        )
        .map_err(|e| format!("no ↑ on the waiting message: {e}"))?;
        r.call(
            "island.click",
            json!({"selector": "#queue .q button[data-act=\"steerQueued\"]"}),
        )?;
        drawn(&r, "steered: araya gir")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#queue:empty", "timeout_ms": 10000}),
        )
        .map_err(|e| format!("it stays in the queue: {e}"))?;

        // Another long turn: a message with an image waits without ↑, a plain one with it.
        r.call(
            "island.click",
            json!({"selector": "#go[data-act=\"cancel\"]"}),
        )?;
        turn_over(&r)?;
        send(&r, "slow again")?;
        drawn(&r, "slow line 1")?;
        r.call(
            "island.eval",
            json!({"js": "const dt = new DataTransfer(); \
                dt.items.add(new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], 'shot.png', {type: 'image/png'})); \
                document.getElementById('input').dispatchEvent(new ClipboardEvent('paste', \
                  {bubbles: true, cancelable: true, clipboardData: dt})); return true;"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#composer .fa-attach .fa-chip.ready", "text": "shot.png",
                "timeout_ms": 20000}),
        )?;
        send(&r, "resimli")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#queue .q", "text": "resimli", "timeout_ms": 20000}),
        )?;
        wait(&chat, "düz")?;
        let ups = r
            .call(
                "island.wait_for",
                json!({"until": "const q = [...document.querySelectorAll('#queue .q')]; \
                  return q.length === 2 && q[1].querySelector('[data-act=\"steerQueued\"]') \
                    ? q.map((r) => r.querySelector('span').textContent + ':' + \
                        !!r.querySelector('[data-act=\"steerQueued\"]')).join(',') : null;",
                "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the two waiting messages: {e}"))?;
        assert_eq!(
            ups["text"], "resimli:false,düz:true",
            "no ↑ on the one with an image: {ups}"
        );
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message typed while a turn runs joins that turn when the agent can take it in (v2's
/// `send`, faustiand's `chat.send` without `queue`): it never waits in the queue, its line shows
/// once, and the agent answers it within the same turn. One the agent does not take waits with
/// its ↑ and goes in a turn of its own after it.
#[test]
fn a_message_typed_while_a_turn_runs_joins_it() {
    let s = Scratch::new();
    s.sign_in("claude");
    // The stand-in takes messages into a running turn only in a folder named so; it does not
    // take one whose text says "decline".
    let folder = s.work().join("can-steer");
    std::fs::create_dir_all(&folder).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        let a = rt
            .block_on(hub.call_raw(
                "agent.start",
                json!({"account": "claude", "folder": folder.display().to_string(),
                    "prompt": "merhaba"}),
            ))
            .map_err(|e| format!("agent.start: {e}"))?;
        rt.block_on(hub.close());
        let name = a["nickname"].as_str().unwrap_or("").to_string();
        assert!(!name.is_empty(), "{a}");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l1 .nm", "text": name,
                "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        let shown = shell(&format!(
            "const it = [...document.querySelectorAll('#root .ajan .list .it')]\
               .find(i => i.querySelector('.l1 .nm').textContent === {}); \
             if (!it) return 'none'; it.click(); return 'shown';",
            json!(name)
        ))?;
        assert_eq!(shown, "shown");
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;

        send(&r, "slow")?;
        drawn(&r, "slow line 1")?;
        // The queue shows what waits: watched from now on, it never shows this one.
        r.call(
            "island.eval",
            json!({"js": "window.__queued = []; \
                new MutationObserver(() => { const t = document.getElementById('queue').textContent; \
                  if (t) window.__queued.push(t); }) \
                  .observe(document.getElementById('queue'), {childList: true, subtree: true, characterData: true}); \
                return true;"}),
        )?;
        send(&r, "araya gir")?;
        drawn(&r, "steered: araya gir")?;
        let seen = r.call(
            "island.eval",
            json!({"js": "return {queued: window.__queued, \
                running: !!document.querySelector('#go[data-act=\"cancel\"]'), \
                lines: [...document.querySelectorAll('#log .user')] \
                  .filter((u) => u.textContent.includes('araya gir')).length};"}),
        )?;
        assert_eq!(
            seen,
            json!({"queued": [], "running": true, "lines": 1}),
            "it joined the running turn"
        );
        if let Ok(dir) = std::env::var("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("message-joins-turn.png")}),
            )?;
        }

        // Not taken in: it waits, with its ↑, and goes after the turn in one of its own.
        send(&r, "decline bu")?;
        r.call(
            "island.wait_for",
            json!({"until": "const q = [...document.querySelectorAll('#queue .q')]; \
                return q.length === 1 && q[0].textContent.includes('decline bu') \
                  && !!q[0].querySelector('button[data-act=\"steerQueued\"]') || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the message the agent did not take does not wait: {e}"))?;
        r.call(
            "island.eval",
            json!({"js": "const b = document.querySelector('#go[data-act=\"cancel\"]'); \
                if (!b) return 'ended'; b.click(); return 'stopped';"}),
        )?;
        drawn(&r, "echo: decline bu")?;
        let echoed = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('log').textContent.includes('echo: araya gir');"}),
        )?;
        assert_eq!(echoed, false, "what joined is not sent again");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat whose agent did not start says why in short on the chat page ("Ajan başlamadı: 1 koduyla
/// kapandı.", the hub's `kind` and `code`) and what to do; the agent's own words are
/// under a closed "Ayrıntı", shown when it is opened.
#[test]
fn an_agent_that_did_not_start_says_why_in_short_and_its_words_under_ayrinti() {
    let s = Scratch::new();
    s.sign_in("claude");
    // The stand-in writes a Node.js-like error and exits with 1 in a folder named so.
    let folder = s.work().join("exit-at-start");
    std::fs::create_dir_all(&folder).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        let started = rt
            .block_on(hub.call_raw(
                "agent.start",
                json!({"account": "claude", "folder": folder.display().to_string(),
                    "prompt": "merhaba"}),
            ))
            .map_err(|e| format!("agent.start: {e}"))?;
        rt.block_on(hub.close());
        let name = started["nickname"].as_str().unwrap_or("").to_string();
        assert!(!name.is_empty(), "{started}");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l1 .nm", "text": name,
                "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        let shown = shell(&format!(
            "const it = [...document.querySelectorAll('#root .ajan .list .it')]\
               .find(i => i.querySelector('.l1 .nm').textContent === {}); \
             if (!it) return 'none'; it.click(); return 'shown';",
            json!(name)
        ))?;
        assert_eq!(shown, "shown");
        // The click opens the chat through the shell's message; the waits below are on the
        // island in front, so the chat must be up first (as in the other tests here).
        r.event("chat_ready", after)?;
        let notice = r
            .call(
                "island.wait_for",
                json!({"selector": "#log .notice", "text": "Ajan başlamadı: 1 koduyla kapandı.",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("no short line: {e}"))?;
        let said = notice["text"].as_str().unwrap_or("");
        assert!(
            said.contains("bağdaştırıcısını aşağıdaki komutla yeniden kur"),
            "{said}"
        );
        // (The message waits: it goes once the agent starts.)
        assert!(
            said.contains("Mesajın sırada; ajan başlayınca gönderilecek."),
            "{said}"
        );
        // The command to reinstall the adapter on its own, not in the line, with "Kopyala"
        // always shown.
        let cmd = r.call(
            "island.eval",
            json!({"js": "const p = document.querySelector('#log .notice pre.cmd'); \
                if (!p) return 'none'; const b = p.querySelector('button.copy'); \
                return [p.querySelector('code').textContent, b && b.textContent, \
                  b && getComputedStyle(b).opacity, b && b.dataset.act, \
                  p.parentElement.firstChild.textContent];"}),
        )?;
        let command = cmd[0].as_str().unwrap_or("");
        assert!(
            command.ends_with("@agentclientprotocol/claude-agent-acp@0.116.0"),
            "{cmd}"
        );
        let line = cmd[4].as_str().unwrap_or("");
        assert!(!line.contains("npm install"), "not in the line: {cmd}");
        assert_eq!(
            cmd,
            json!([command, "Kopyala", "1", "copyCode", line]),
            "{cmd}"
        );
        // The agent's words: under "Ayrıntı", closed until it is opened.
        let words = "Cannot find module";
        let more = "#log .notice .thought[data-act=\"toggle-thought\"]";
        // (Its words may come in a later update than the line: waited for.)
        let state = r
            .call(
                "island.wait_for",
                json!({"selector": "#log .notice", "until": format!("const m = document.querySelector({}); \
                    const b = m && m.querySelector('.body'); \
                    return b && b.textContent.includes({}) ? JSON.stringify([m.firstChild.textContent, true, \
                      getComputedStyle(b).display]) : null;", json!(more), json!(words)),
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the agent's words are not under Ayrıntı: {e}"))?;
        let state: Value = serde_json::from_str(state["text"].as_str().unwrap_or("null"))
            .map_err(|e| format!("{e}: {state}"))?;
        assert_eq!(state, json!(["Ayrıntı", true, "none"]), "closed at first");
        let line = said.split("Ayrıntı").next().unwrap_or("");
        assert!(
            !line.contains(words),
            "the agent's words are not in the line: {said}"
        );
        r.call("island.click", json!({"selector": more}))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .notice .thought.open .body", "text": words,
                "timeout_ms": 10000}),
        )
        .map_err(|e| format!("the words are not shown when opened: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A computer without what an agent runs on (no `claude`, no Node.js, no adapter; no stand-in
/// agent): the chat says the step to install first, its command not in the line but on its own
/// with "Kopyala", as it is to paste (no stop after it); once that step is done and the message
/// sent again, the next step's notice is the only one shown, Node.js's with its page too, then
/// the adapter's, whose command "Kopyala" copies as it is (it ends with the version).
#[cfg(unix)]
#[test]
fn a_step_to_install_has_its_command_on_its_own_and_the_done_one_goes() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new();
    let bin = s.dir.path().join("bin");
    let adapters = s.dir.path().join("adapters");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&adapters).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(
        &s,
        &drv,
        &[
            ("FAUSTIAN_TEST_ACP", ""),
            ("FAUSTIAN_TEST_PROGRAM_DIRS", bin.to_str().unwrap()),
            ("FAUSTIAN_ACP_ADAPTERS", adapters.to_str().unwrap()),
        ],
    );
    // The setup notices shown: `[what the line says, its command, its button]`.
    let shown = "return JSON.stringify([...document.querySelectorAll('#log > .notice[data-code=\"setup_needed\"]')] \
          .filter((n) => getComputedStyle(n).display !== 'none') \
          .map((n) => [n.firstChild.textContent, (n.querySelector('pre.cmd code') || {}).textContent || null, \
            (n.querySelector('pre.cmd button.copy') || {}).textContent || null]));";
    let steps = (|| {
        open_chat(&r)?;
        let first = r
            .call(
                "island.wait_for",
                json!({"selector": "#log", "until": format!("const v = (() => {{ {shown} }})(); \
                    return JSON.parse(v).length ? v : null;"), "timeout_ms": 20000}),
            )
            .map_err(|e| format!("no step to install: {e}"))?;
        let first: Value = serde_json::from_str(first["text"].as_str().unwrap_or("[]"))
            .map_err(|e| e.to_string())?;
        let command = "curl -fsSL https://claude.ai/install.sh | bash";
        assert_eq!(first.as_array().map(Vec::len), Some(1), "{first}");
        let line = first[0][0].as_str().unwrap_or("");
        assert!(
            line.starts_with("Claude Code (`claude` komutu) kurulu değil"),
            "{first}"
        );
        assert!(
            !line.contains("install.sh"),
            "the command is not in the line: {first}"
        );
        assert_eq!(first[0][1], command, "as it is to paste: {first}");
        assert_eq!(first[0][2], "Kopyala", "{first}");

        // `claude` installed (a file the search takes for it; never run here); sent again.
        let claude = bin.join("claude");
        std::fs::write(&claude, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        send(&r, "merhaba")?;
        let next = r
            .call(
                "island.wait_for",
                json!({"selector": "#log", "until": format!("const v = (() => {{ {shown} }})(); \
                    return v.includes('Node.js') ? v : null;"), "timeout_ms": 20000}),
            )
            .map_err(|e| {
                format!(
                    "no next step: {e} {:?}",
                    r.call("island.eval", json!({"js": shown}))
                )
            })?;
        let next: Value = serde_json::from_str(next["text"].as_str().unwrap_or("[]"))
            .map_err(|e| e.to_string())?;
        assert_eq!(
            next.as_array().map(Vec::len),
            Some(1),
            "the done step goes: {next}"
        );
        let line = next[0][0].as_str().unwrap_or("");
        assert!(line.contains("https://nodejs.org"), "its page too: {next}");
        if cfg!(target_os = "macos") {
            assert_eq!(next[0][1], "brew install node", "{next}");
            assert!(!line.contains("brew install"), "{next}");
        }

        // Node.js there too: the adapter is next, its install command ends with its version
        // (`…@0.116.0`), and "Kopyala" copies it as it is: no stop after it.
        let node = bin.join("node");
        std::fs::write(&node, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).unwrap();
        send(&r, "merhaba")?;
        let last = r
            .call(
                "island.wait_for",
                json!({"selector": "#log", "until": format!("const v = (() => {{ {shown} }})(); \
                    return v.includes('bağdaştırıcısı kurulu değil') ? v : null;"), "timeout_ms": 20000}),
            )
            .map_err(|e| format!("no adapter step: {e}"))?;
        let last: Value = serde_json::from_str(last["text"].as_str().unwrap_or("[]"))
            .map_err(|e| e.to_string())?;
        assert_eq!(last.as_array().map(Vec::len), Some(1), "{last}");
        let command = last[0][1].as_str().unwrap_or("").to_string();
        assert!(
            command.starts_with("npm install --prefix ")
                && command.ends_with("@agentclientprotocol/claude-agent-acp@0.116.0"),
            "{last}"
        );
        assert!(
            !last[0][0].as_str().unwrap_or("").contains("npm install"),
            "{last}"
        );
        r.call(
            "island.eval",
            json!({"js": "window.faCopied = []; document.execCommand = (c) => { \
                if (c === 'copy') { const e = document.activeElement; \
                  window.faCopied.push(e && 'value' in e ? e.value.slice(e.selectionStart, e.selectionEnd) : String(getSelection())); } \
                return true; }; \
                const ns = [...document.querySelectorAll('#log > .notice[data-code=\"setup_needed\"]')] \
                  .filter((n) => getComputedStyle(n).display !== 'none'); \
                ns[ns.length - 1].querySelector('pre.cmd button.copy').click(); return 'ok';"}),
        )?;
        let copied = r.call(
            "island.eval",
            json!({"js": "return JSON.stringify(window.faCopied);"}),
        )?;
        let copied: Vec<String> =
            serde_json::from_str(copied.as_str().unwrap_or("[]")).map_err(|e| e.to_string())?;
        assert_eq!(copied, vec![command], "copied as it is");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Notices that no longer hold are not left in the chat: how to sign in, once signed in and the
/// agent started (the hub's `resolved`), and the note that the installed adapter is another
/// version than Faustian is tried with, said at each start of the agent: only the last of those.
#[cfg(unix)]
#[test]
fn a_notice_that_no_longer_holds_is_not_shown() {
    let s = Scratch::new();
    let mut env = s.bare();
    env.push(("FAUSTIAN_TEST_ACP", "".into()));
    for what in ["claude", "node", "adapter"] {
        s.install(what, std::path::Path::new(ACP));
    }
    let env: Vec<(&str, String)> = env
        .iter()
        .map(|(k, v)| (*k, v.to_string_lossy().into_owned()))
        .collect();
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &env);
    // The notices of `code` in the chat, and which of them are shown.
    let notices = |code: &str| {
        r.call(
            "island.eval",
            json!({"js": format!("const ns = [...document.querySelectorAll('#log > .notice[data-code=\"{code}\"]')]; \
                return JSON.stringify(ns.map((n) => getComputedStyle(n).display !== 'none'));")}),
        )
        .and_then(|v| serde_json::from_str::<Value>(v.as_str().unwrap_or("[]")).map_err(|e| e.to_string()))
    };
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "merhaba")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .notice[data-code=\"sign_in_needed\"]", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no notice to sign in: {e}"))?;
        assert_eq!(notices("sign_in_needed")?, json!([true]));
        // Signed in: the message that waited goes, and the agent answers.
        s.sign_in("claude");
        drawn(&r, "echo: merhaba")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .notice[data-code=\"sign_in_needed\"][data-resolved]",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the sign-in notice is not said to be past: {e}"))?;
        assert_eq!(notices("sign_in_needed")?, json!([false]));
        assert_eq!(notices("adapter_version")?, json!([true]));

        // Closed and opened again from the history: its agent starts again on the next
        // message, and the adapter's note is said again.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it[aria-label*=\"Bitti\"]",
                "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .list .it button.x"}),
        )?;
        go_to(&r, "history")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .hs-list .items .hc", "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "document.querySelector('#root .hs-list .items .hc')\
                .dispatchEvent(new MouseEvent('dblclick', { bubbles: true })); return true;"}),
        )?;
        r.event("chat_ready", after)?;
        send(&r, "tekrar")?;
        drawn(&r, "echo: tekrar")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log", "until": "return document.querySelectorAll('#log > .notice[data-code=\"adapter_version\"]').length === 2 || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the adapter's note is not said again: {e} {:?}", notices("adapter_version")))?;
        assert_eq!(
            notices("adapter_version")?,
            json!([false, true]),
            "only the last"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A message another agent of the team sent waits in the chat's queue saying who sent it
/// ("Sırada · <name>", the hub's `queuedFrom`), with no ↑ (`queuedSteerable` false: it goes in a
/// turn of its own); the user's beside it keeps its ↑. Once it goes, its line in the chat says who
/// sent it.
#[test]
fn a_team_agents_message_waits_saying_who_sent_it_and_without_its_up_arrow() {
    let s = Scratch::new();
    s.sign_in("claude");
    // The stand-in takes messages into a running turn only in a folder named so.
    let folder = s.work().join("can-steer");
    std::fs::create_dir_all(&folder).unwrap();
    let other = s.work().join("other");
    std::fs::create_dir_all(&other).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        let start = |folder: &std::path::Path, prompt: &str| {
            rt.block_on(hub.call_raw(
                "agent.start",
                json!({"account": "claude", "folder": folder.display().to_string(),
                    "prompt": prompt, "team": true}),
            ))
            .map_err(|e| format!("agent.start: {e}"))
        };
        // Its slow turn starts once its chat is shown (below): the stand-in streams for 30 s at
        // most, and a slow machine takes a part of that to show it.
        let a = start(&folder, "merhaba")?;
        let (key, name) = (
            a["chat"].as_str().unwrap_or("").to_string(),
            a["nickname"].as_str().unwrap_or("").to_string(),
        );
        assert!(!key.is_empty() && !name.is_empty(), "{a}");
        // Shown from the list.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l1 .nm", "text": name,
                "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        let shown = shell(&format!(
            "const it = [...document.querySelectorAll('#root .ajan .list .it')]\
               .find(i => i.querySelector('.l1 .nm').textContent === {}); \
             if (!it) return 'none'; it.click(); return 'shown';",
            json!(name)
        ))?;
        assert_eq!(shown, "shown");
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;
        // "merhaba"'s turn over: "slow" starts a turn of its own, not one typed into the turn
        // that is ending (the folder's agent takes those in).
        turn_over(&r)?;
        send(&r, "slow")?;
        drawn(&r, "slow line 1")?;

        let b = start(
            &other,
            &format!(
                "team-call send_message {}",
                json!({"chat": key, "text": "selam"})
            ),
        )?;
        let sender = b["nickname"].as_str().unwrap_or("").to_string();
        assert!(!sender.is_empty(), "{b}");
        let line = r
            .call(
                "island.wait_for",
                json!({"selector": "#queue .q", "text": "selam", "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the team message does not wait: {e}"))?;
        let said = line["text"].as_str().unwrap_or("");
        assert!(said.contains(&format!("Sırada · {sender}")), "{said}");
        let ups = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#queue .q button[data-act=\"steerQueued\"]').length;"}),
        )?;
        assert_eq!(ups, 0, "no ↑ on another agent's message");

        // The user's own, beside it (sent to wait: typed, it would join the turn), has its ↑.
        rt.block_on(hub.call_raw(
            "chat.send",
            json!({"chat": key, "text": "araya gir", "queue": true}),
        ))
        .map_err(|e| format!("chat.send: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"until": "const q = [...document.querySelectorAll('#queue .q')]; \
                return q.length === 2 \
                  && !q[0].querySelector('button[data-act=\"steerQueued\"]') \
                  && !!q[1].querySelector('button[data-act=\"steerQueued\"]') \
                  && !q[1].querySelector('.from') || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the user's message has no ↑ beside the agent's: {e}"))?;

        // Stopped: the agent's message goes in a turn of its own; its line says who sent it. (On a
        // slow machine the slow turn may have ended by itself by now: what waited goes all the
        // same.)
        r.call(
            "island.eval",
            json!({"js": "const b = document.querySelector('#go[data-act=\"cancel\"]'); \
                if (!b) return 'ended'; b.click(); return 'stopped';"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .user time b", "text": sender, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("its line does not say who sent it: {e}"))?;
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The home has one card in the new agent dialog, v2's "Ev klasörü": the app's folder (now the
/// home) is not listed again as a card of the home's name, nor the home the hub knows once a chat
/// worked there, nor the home picked with "Klasör seç…" (that picks "Ev klasörü"). The dialog
/// opens on what came first, as before: "Ev klasörü" when that is the home (started as it opens,
/// the chat works in the home), another folder picked last when that is it.
#[test]
fn the_new_agent_dialog_opens_on_ev_klasoru() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let open = || -> Result<Value, String> {
            new_agent(&r)?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm", "timeout_ms": 20000}),
            )?;
            shell(
                "const cards = () => { const open = () => document.querySelector('.na-modal .na-proj > .menu'); \
                   const was = !!open(); if (!was) document.querySelector('.na-modal .na-proj > button').click(); \
                   const c = [...document.querySelectorAll('.na-modal .where .proj .nm')].map(n => n.textContent); \
                   if (!was) document.querySelector('.na-modal .na-proj > button').click(); return c; }; \
                 return JSON.stringify({on: [...document.querySelectorAll('.na-modal .na-proj > button .nm')]\
                   .map(n => n.textContent), \
                 cards: cards()});",
            )
            .and_then(|v| serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}")))
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let seen = open()?;
        assert_eq!(seen["on"], json!(["Ev klasörü"]), "{seen}");
        assert_eq!(seen["cards"], json!(["Ev klasörü"]), "{seen}");
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'first'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: first")?;
        assert!(
            s.user().join("stub.pid").is_file(),
            "the agent works in the home"
        );
        // The hub knows the home as a place now; the next dialog still opens on "Ev klasörü".
        let seen = open()?;
        assert_eq!(seen["on"], json!(["Ev klasörü"]), "{seen}");
        assert_eq!(seen["cards"], json!(["Ev klasörü"]), "{seen}");
        // Another folder picked: its card comes first, picked; "Ev klasörü" stays where it is.
        std::fs::create_dir_all(s.work()).map_err(|e| e.to_string())?;
        let work = s.work().file_name().unwrap().to_string_lossy().to_string();
        let picked = || -> Result<Value, String> {
            let v = shell(
                "const cards = () => { const open = () => document.querySelector('.na-modal .na-proj > .menu'); \
                   const was = !!open(); if (!was) document.querySelector('.na-modal .na-proj > button').click(); \
                   const c = [...document.querySelectorAll('.na-modal .where .proj .nm')].map(n => n.textContent); \
                   if (!was) document.querySelector('.na-modal .na-proj > button').click(); return c; }; \
                 return JSON.stringify({on: [...document.querySelectorAll('.na-modal .na-proj > button .nm')]\
                   .map(n => n.textContent), \
                 cards: cards()});",
            )?;
            serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}"))
        };
        let until_on = |name: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm", "text": name,
                    "timeout_ms": 20000}),
            )
        };
        r.call(
            "folder.pick",
            json!({"path": s.work().display().to_string()}),
        )?;
        until_on(&work)?;
        assert_eq!(picked()?["cards"], json!([work, "Ev klasörü"]));
        // The home picked with "Klasör seç…": "Ev klasörü" is picked, no card of its own.
        r.call(
            "folder.pick",
            json!({"path": s.user().display().to_string()}),
        )?;
        until_on("Ev klasörü")?;
        let seen = picked()?;
        assert_eq!(seen["on"], json!(["Ev klasörü"]), "{seen}");
        assert_eq!(seen["cards"], json!([work, "Ev klasörü"]), "{seen}");
        // Picked last, the home comes first: the next dialog opens on "Ev klasörü", with the
        // other folder still listed.
        shell(
            "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); \
             return 'ok';",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body:not(.na-open)", "timeout_ms": 10000}),
        )?;
        let seen = open()?;
        assert_eq!(seen["on"], json!(["Ev klasörü"]), "{seen}");
        assert_eq!(seen["cards"], json!([work, "Ev klasörü"]), "{seen}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat with no folder picked works in the home folder, wherever the app was started: the
/// app here runs in another folder (`s.work()`); the new agent dialog's "Ev klasörü" (no
/// folder: `cwd` null) and a chat with the defaults (`chat.start`) both start the agent in the home (the test's,
/// `s.user()`), as the hub keeps the chat and as the agent writes its `stub.pid`.
#[test]
fn a_chat_with_no_folder_picked_works_in_the_home_folder() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let home = std::fs::canonicalize(s.user()).unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        let chosen = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const h = [...document.querySelectorAll('.na-modal .where .proj')]\
               .find(c => c.querySelector('.nm') && c.querySelector('.nm').textContent === 'Ev klasörü'); \
             if (!h) return 'none'; h.click(); \
             const c = document.querySelector('.na-modal .na-proj > button .nm'); \
             return c ? c.textContent : 'none';",
        )?;
        assert_eq!(chosen, "Ev klasörü");
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'first'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: first")?;
        assert!(
            s.user().join("stub.pid").is_file() && !s.work().join("stub.pid").exists(),
            "the agent works in the home, not where the app was started"
        );
        // A chat with the defaults: the home too.
        open_chat(&r)?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let hub = s.client(&rt);
        let listed = rt
            .block_on(hub.call_raw("chats.list", json!({})))
            .map_err(|e| e.to_string())?;
        rt.block_on(hub.close());
        let rows = listed
            .get("chats")
            .or_else(|| listed.get("list"))
            .unwrap_or(&listed)
            .as_array()
            .cloned()
            .unwrap_or_default();
        let folders: Vec<std::path::PathBuf> = rows
            .iter()
            .filter_map(|c| c["folder"].as_str().or_else(|| c["cwd"].as_str()))
            .map(|f| std::fs::canonicalize(f).unwrap_or_else(|_| f.into()))
            .collect();
        assert_eq!(folders.len(), 2, "two chats: {listed}");
        assert!(
            folders.iter().all(|f| *f == home),
            "{folders:?} not {home:?}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's "Çalıştığı yer" says "Bu bilgisayarda", as design/ does; the choice's
/// title names this computer.
#[test]
fn the_dialog_names_this_computer() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        let here = shell(
            "const a = document.querySelector('.na-modal .fld-where .seg a.on'); \
             return a ? JSON.stringify({ text: a.textContent, title: a.title, \
               label: a.closest('.fld').querySelector('.lbl').textContent }) : 'none';",
        )?;
        let here: Value = serde_json::from_str(here.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {here}"))?;
        assert_eq!(here["label"], "Çalıştığı yer", "{here}");
        assert_eq!(here["text"], "Bu bilgisayarda", "{here}");
        let title = here["title"].as_str().unwrap_or_default();
        assert!(!title.is_empty() && title != "bilgisayar", "{here}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An account whose last turn stopped at its usage limit (faustiand's `accounts.list` `limit`,
/// #355) is "Limit doldu" in the new agent dialog, with when it opens: under "Hesap", where
/// "Otomatik" could find no other.
#[test]
fn the_dialog_says_an_account_at_its_limit_is_full() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        send(&r, "hit-limit")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l3", "text": "Limit doldu",
                "timeout_ms": 20000}),
        )?;
        new_agent(&r)?;
        // (The accounts are read again as the dialog opens.)
        let card = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".na-modal .fld-account .help", "text": "Limit doldu",
                "timeout_ms": 10000}),
            )
            .map_err(|e| format!("the dialog does not say the limit: {e}"))?;
        let text = card["text"].as_str().unwrap_or_default();
        assert!(text.contains(':'), "when it opens: {text:?}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's folders are the hub's (`places.list`, #346): a folder a chat works in
/// is offered as the hub knows it, with its branch and how many open chats work in it; a git
/// folder is offered a new worktree (agent.start makes it, #426).
#[test]
fn the_dialog_offers_the_folders_chats_work_in_with_their_agents() {
    let s = Scratch::new();
    s.sign_in("claude");
    let folder = s.work().join("placed");
    // A repository's top folder, on a branch (what the hub reads of it).
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    std::fs::write(folder.join(".git/HEAD"), "ref: refs/heads/feat/x\n").unwrap();
    let folder = folder.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let open_dialog = || -> Result<(), String> {
            new_agent(&r)?;
            Ok(())
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        open_dialog()?;
        let after = r.seq()?;
        let pressed = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": folder}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "placed", "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'first'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        // The next dialog: the hub's card of the folder, an agent at work in it.
        // (The cards are in "Proje"'s list.)
        let card = |js_name: &str| {
            shell(&format!(
                "if (!document.querySelector('.na-modal .na-proj > .menu')) \
                   document.querySelector('.na-modal .na-proj > button').click(); \
                 const c = [...document.querySelectorAll('.na-modal .where .proj')]\
                   .find(c => c.querySelector('.nm') && c.querySelector('.nm').textContent === {js_name}); \
                 return c ? c.querySelector('.s').textContent : 'none';"
            ))
        };
        // (Read again once the agent started: its page came after that answer.)
        open_dialog()?;
        let seen = card("'placed'")?;
        assert_eq!(seen, "feat/x · 1 ajan");
        let picked = shell(
            "const c = [...document.querySelectorAll('.na-modal .where .proj')]\
               .find(c => c.querySelector('.nm') && c.querySelector('.nm').textContent === 'placed'); \
             c.click(); const wt = document.querySelector('.na-modal .na-wt'); \
             return wt ? [...wt.querySelectorAll('.opt')].map(o => o.textContent).join(' | ') : 'not drawn';",
        )?;
        // A git folder offers a new worktree (agent.start makes it, #426); with a chat open
        // in it, "Otomatik" makes one. No worktree of it stands yet: no "Var olan worktree".
        // ("Aynı klasör" shows the folder's path.)
        let picked = picked.as_str().unwrap_or_default();
        assert!(
            picked.starts_with(
                "Otomatikvarsayılan→ yeni worktree (bu klasörde 1 açık sohbet var) | Aynı klasör"
            ) && picked
                .ends_with("placed | Yeni worktreefeat/x'den yeni dal; adını Faustian verir"),
            "a git folder offers a new worktree: {picked}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's "Model" and "Efor" (faustiand's `accounts.list` `models`, `levels`,
/// #326): before any agent of the account they only say what is used; once one offered its
/// settings each opens a list of them, and what is picked there is what "Başlat" starts with:
/// the new chat runs on it.
#[test]
fn the_dialogs_model_chip_offers_the_models_and_levels_the_accounts_agents_had() {
    let s = Scratch::new();
    s.sign_in("claude");
    // The stand-in offers a reasoning level only in a folder named so.
    let folder = s.work().join("with-effort");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let open_dialog = || -> Result<(), String> {
            new_agent(&r)?;
            Ok(())
        };
        let start = |task: &str| -> Result<Value, String> {
            let after = r.seq()?;
            let started = shell(&format!(
                "const ta = document.querySelector('.na-modal textarea.txt'); \
                 const go = [...document.querySelectorAll('.na-modal .foot button')]\
                   .find(b => b.textContent.trim().startsWith('Başlat')); \
                 if (!ta || !go) return 'none'; ta.value = {}; \
                 ta.dispatchEvent(new Event('input', {{ bubbles: true }})); go.click(); \
                 return 'started';",
                json!(task)
            ))?;
            assert_eq!(started, "started");
            let chat = r.event("chat_started", after)?;
            r.event("chat_ready", after)?;
            Ok(chat)
        };
        // design/'s "Model" and "Efor": each a field whose button opens its list.
        let field = |id: &str| format!("document.querySelector('.na-modal .fld-{id} button.sel')");
        let model = field("model");
        let effort = field("effort");
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;

        // No agent yet: "Varsayılan model", no list; no effort. The first one works in the
        // folder picked.
        open_dialog()?;
        let label = shell(&format!(
            "const m = {model}, e = {effort}; \
             return [m.className, m.textContent, e.className, e.textContent].join('|');"
        ))?;
        assert_eq!(label, "sel still|Varsayılan model|sel still|Varsayılan");
        let after = r.seq()?;
        let pressed = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": folder}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "with-effort", "timeout_ms": 10000}),
        )?;
        start("first")?;
        // Its settings are known once its page shows them.
        r.call(
            "island.wait_for",
            json!({"selector": "#bar [data-act=\"settings\"]", "text": "efor orta", "timeout_ms": 20000}),
        )?;

        // The next dialog offers them: the current ones on the fields, all in their lists.
        open_dialog()?;
        // (The accounts are read again as the dialog opens: the fields open lists once they came.)
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .fld-effort button.sel:not(.still)",
                "timeout_ms": 10000}),
        )?;
        let now = shell(&format!(
            "return {model}.textContent + '|' + {effort}.textContent;"
        ))?;
        assert_eq!(now, "Varsayılan model▾|orta▾");
        let pick = |sel: &str, name: &str| -> Result<(), String> {
            let picked = shell(&format!(
                "{sel}.click(); \
                 const o = [...document.querySelectorAll('.na-modal .menu .o')]\
                   .find(o => o.querySelector('.grow').textContent === {}); \
                 if (!o) return 'none: ' + [...document.querySelectorAll('.na-modal .menu .o')]\
                   .map(o => o.textContent).join(', '); \
                 o.click(); return 'picked';",
                json!(name)
            ))?;
            assert_eq!(picked, "picked", "{name}");
            Ok(())
        };
        // (Opening a list draws the dialog again: the button is found again to close it.)
        let list = |sel: &str| {
            shell(&format!(
                "{sel}.click(); \
                 const m = [...document.querySelectorAll('.na-modal .menu .o')].map(o => o.querySelector('.grow').textContent); \
                 {sel}.click(); return m;"
            ))
        };
        assert_eq!(list(&model)?, json!(["Varsayılan model", "Opus", "Haiku"]));
        // The agent's efforts as levels (it says "Low", "Medium", "High").
        assert_eq!(list(&effort)?, json!(["düşük", "orta", "yüksek"]));
        // faustiand applies the pick (#363): the open list has no note saying it does not.
        let note = shell(&format!(
            "{model}.click(); \
             const m = document.querySelector('.na-modal .fld-model .menu'); \
             const n = m ? getComputedStyle(m, '::after').content : 'no menu'; \
             {model}.click(); return n;"
        ))?;
        assert_eq!(note, "none", "{note}");
        pick(&model, "Opus")?;
        pick(&effort, "yüksek")?;
        let label = shell(&format!(
            "return {model}.textContent + '|' + {effort}.textContent;"
        ))?;
        assert_eq!(label, "Opus▾|yüksek▾");
        let chat = start("second")?;
        assert!(chat["chat"].is_string(), "{chat}");
        // The new chat runs on them: its page's settings pill says so.
        let pill = r
            .call(
                "island.wait_for",
                json!({"selector": "#bar [data-act=\"settings\"]", "text": "Opus", "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the new chat is not on Opus: {e}"))?;
        let pill = pill["text"].as_str().unwrap_or_default().to_string();
        assert!(pill.contains("yüksek"), "{pill}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's mode ("Kip") is the one the new chat starts in: "Önce plan" starts in
/// Claude Code's plan mode (the hub sets it before the first message, so the first turn already
/// runs in it), "Her şeyi sor" in its default one: each mode it offers. It does not offer
/// "Otomatik" nor "Düzenlemeleri onayla" (they act without asking, so the hub would not start in
/// them); what the hub does with a chat asked for in one is faustiand's to test.
#[test]
fn the_dialogs_work_mode_is_the_one_the_chat_starts_in() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let start_in = |mode: &str, task: &str| -> Result<(), String> {
            let after = new_agent(&r)?;
            // The modes offered: no "Otomatik" nor "Düzenlemeleri onayla".
            let kip = "document.querySelector('.na-modal .fld-mode button.sel')";
            let shown = shell(&format!(
                "{kip}.click(); \
                 const m = [...document.querySelectorAll('.na-modal .fld-mode .menu .o')]\
                   .map(o => o.querySelector('.grow').textContent); \
                 {kip}.click(); return m;"
            ))?;
            assert_eq!(
                shown,
                json!(["Her şeyi sor", "Önce plan"]),
                "the dialog offers a mode the hub does not start in"
            );
            let picked = shell(&format!(
                "{kip}.click(); \
                 const o = [...document.querySelectorAll('.na-modal .fld-mode .menu .o')]\
                   .find(o => o.querySelector('.grow').textContent === {}); \
                 if (!o) return 'none'; o.click(); \
                 return document.querySelector('.na-modal .fld-mode .v').textContent;",
                json!(mode)
            ))?;
            assert_eq!(picked, json!(mode));
            let started = shell(&format!(
                "const ta = document.querySelector('.na-modal textarea.txt'); \
                 const go = [...document.querySelectorAll('.na-modal .foot button')]\
                   .find(b => b.textContent.trim().startsWith('Başlat')); \
                 if (!ta || !go) return 'none'; ta.value = {}; \
                 ta.dispatchEvent(new Event('input', {{ bubbles: true }})); go.click(); \
                 return 'started';",
                json!(task)
            ))?;
            assert_eq!(started, "started");
            r.event("chat_started", after)?;
            r.event("chat_ready", after)?;
            Ok(())
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        // The stand-in says the mode its turn ran in ("options?").
        start_in("Önce plan", "options? planla")?;
        // (Streamed: what is drawn may stop in the middle of the word, so the whole one.)
        drawn(&r, "[mode=plan ")
            .map_err(|e| format!("the first turn does not run in plan mode: {e}"))?;
        start_in("Her şeyi sor", "options? sor")?;
        drawn(&r, "[mode=default ")
            .map_err(|e| format!("the first turn does not run in the default mode: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A new agent on the account picked in the dialog (F-CHAT-1): with two accounts signed in, the
/// one not offered first is picked in "Hesap" and "Başlat" starts the chat on it: its agent runs
/// with that account's folder (the stand-in's "account?"), a long answer is drawn as it streams
/// in (more lines each time it is looked at), and the hub has the chat on that account.
#[test]
fn a_new_agent_starts_on_the_account_picked_and_its_answer_streams_in() {
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let lines = || -> Result<u64, String> {
            let n = r.call(
                "island.eval",
                json!({"js": "return document.getElementById('log').textContent.split('slow line').length - 1;"}),
            )?;
            n.as_u64().ok_or_else(|| format!("not a count: {n}"))
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        let accounts = rt
            .block_on(hub.call_raw("accounts.list", json!({})))
            .map_err(|e| e.to_string())?;
        let label_of = |id: &str| {
            accounts["accounts"]
                .as_array()
                .and_then(|a| a.iter().find(|a| a["id"] == id))
                .and_then(|a| a["label"].as_str())
                .map(str::to_string)
                .ok_or_else(|| format!("no account {id}: {accounts}"))
        };
        let after = new_agent(&r)?;
        // The account offered first, then the other one picked.
        let field = ".na-modal .fld-account .v";
        let offered = shell(&format!(
            "return document.querySelector('{field}').textContent;"
        ))?;
        let offered = offered.as_str().unwrap_or_default().to_string();
        let (pick, label) = ["claude", "claude-2"]
            .into_iter()
            .map(|id| Ok((id, label_of(id)?)))
            .collect::<Result<Vec<_>, String>>()?
            .into_iter()
            // (The field says the label, then " · %<5-hour use>" when it is known.)
            .find(|(_, label)| offered.split(" · ").next() != Some(label.as_str()))
            .ok_or_else(|| format!("both accounts are offered first: {offered:?}"))?;
        let picked = shell(&format!(
            "document.querySelector('.na-modal .fld-account button.sel').click(); \
             const c = [...document.querySelectorAll('.na-modal .fld-account .menu .nacc')]\
               .find((c) => c.querySelector('.ell').textContent === {label:?}); \
             if (!c) return 'none'; c.click(); \
             return document.querySelector('{field}').textContent;"
        ))?;
        assert!(
            picked
                .as_str()
                .is_some_and(|p| p.split(" · ").next() == Some(label.as_str())),
            "{label:?} is not picked: {picked}"
        );
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'account?'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        let chat = r.event("chat_started", after)?["chat"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        r.event("chat_ready", after)?;
        // Its agent runs with the picked account's folder (`CLAUDE_CONFIG_DIR`, the stand-in
        // says its name), one under the test's own root.
        drawn(&r, &format!("[account={pick}]"))
            .map_err(|e| format!("the agent does not run on {pick}: {e}"))?;
        turn_over(&r)?;
        // Streamed: a few lines drawn first, more later, while the turn runs on.
        send(&r, "slow please")?;
        drawn(&r, "slow line 3")?;
        let first = lines()?;
        drawn(&r, &format!("slow line {}", first + 3))?;
        assert!(lines()? > first, "the answer does not grow");
        const STOP: &str = "#go[data-act=\"cancel\"]";
        r.call("island.click", json!({"selector": STOP}))?;
        turn_over(&r)?;
        let listed = rt
            .block_on(hub.call_raw("chats.list", json!({})))
            .map_err(|e| e.to_string())?;
        rt.block_on(hub.close());
        let row = listed
            .as_array()
            .and_then(|a| a.iter().find(|c| c["key"] == json!(chat)).cloned())
            .unwrap_or_default();
        assert_eq!(row["account"], json!(pick), "{row}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An image pasted into the new agent dialog's text is one of its files (v2's chip, with ✕) and
/// goes with the first message: the new chat's agent gets it as an image (the stand-in says so
/// after its echo). A file of another type is taken as well and goes beside it (a link to the copy
/// the hub kept).
#[test]
fn an_image_pasted_in_the_new_agent_dialog_goes_with_its_first_message() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let after = new_agent(&r)?;
        let paste = |name: &str, kind: &str| {
            shell(&format!(
                "const dt = new DataTransfer(); \
                 dt.items.add(new File([new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10])], {}, {{type: {}}})); \
                 const e = new ClipboardEvent('paste', {{bubbles: true, cancelable: true, clipboardData: dt}}); \
                 document.querySelector('.na-modal textarea.txt').dispatchEvent(e); return e.defaultPrevented;",
                json!(name),
                json!(kind)
            ))
        };
        assert_eq!(
            paste("shot.png", "image/png")?,
            true,
            "an image alone pastes no text"
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att > .chip", "text": "shot.png",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the dialog has no chip for the pasted image: {e}"))?;
        paste("notes.pdf", "application/pdf")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att",
                "until": "return [...document.querySelectorAll('.na-modal .att > .chip')]\
                  .some(c => c.textContent.includes('notes.pdf')) || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the dialog has no chip for the pasted file: {e}"))?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'bak'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(&r, "[image image/png, 8 bytes]")
            .map_err(|e| format!("the first message went without its image: {e}"))?;
        // Copied into the new chat's folder: the link is named by its path from it.
        drawn(&r, "[link .faustian/attachments/notes.pdf file://")
            .map_err(|e| format!("the first message went without its file: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's "+ Dosya ya da görsel ekle" (shown) opens the system's file picker
/// (reported as `pick_files` for the shell); under the driver `files.pick` gives the paths. A
/// file picked is one of the dialog's files (v2's chip) and goes with the first message by its
/// path (the agent gets a link to it); a folder picked is not taken, and the dialog says why.
#[test]
fn files_picked_in_the_new_agent_dialog_go_with_its_first_message() {
    let s = Scratch::new();
    s.sign_in("claude");
    std::fs::create_dir_all(s.work()).unwrap();
    let big = s.work().join("big.pdf");
    std::fs::write(&big, vec![0u8; 20 * 1024 * 1024]).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        let after = r.seq()?;
        let pressed = shell(
            "const b = [...document.querySelectorAll('.na-modal .att > button.chip')]\
               .find(b => b.textContent.includes('Dosya ya da görsel ekle')); \
             if (!b) return 'none'; if (b.offsetParent === null) return 'hidden'; \
             b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        let asked = r.event("pick_files", after)?;
        assert_eq!(asked["for"], "shell", "{asked}");
        r.call(
            "files.pick",
            json!({"paths": [big.display().to_string(), s.work().display().to_string()]}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att",
                "until": "return [...document.querySelectorAll('.na-modal .att > .chip')]\
                  .some(c => c.textContent.includes('big.pdf')) || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the dialog has no chip for the picked file: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att > .fa-attach-note",
                "text": "Klasör eklenemez", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the dialog does not say a folder is not taken: {e}"))?;
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'bak'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(&r, "[link .faustian/attachments/big.pdf file://")
            .map_err(|e| format!("the first message went without its file: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A file dropped on the shell island (macOS and Linux: the host takes it) goes to the new agent
/// dialog while it is open, wherever on the page it fell: one of the dialog's files (v2's chip),
/// sent with the first message by its path. With no dialog open, a drop is kept nowhere: the
/// next dialog has no files. On Windows the island takes no drop and the dialog reads it as data.
#[test]
fn files_dropped_on_the_shell_go_to_the_open_new_agent_dialog() {
    let s = Scratch::new();
    s.sign_in("claude");
    std::fs::create_dir_all(s.work()).unwrap();
    let notes = s.work().join("notes.txt");
    std::fs::write(&notes, b"notlar").unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let drop = |at: i64| {
            r.call(
                "island.drop",
                json!({"island": "shell", "x": at, "y": at,
                    "paths": [notes.display().to_string()]}),
            )
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let after = r.seq()?;
        let taken = drop(60)?;
        assert_eq!(taken["taken"], !cfg!(windows), "{taken}");
        if cfg!(windows) {
            return Ok(());
        }
        let dropped = r.event("files_dropped", after)?;
        assert_eq!(dropped["island"], "shell", "{dropped}");
        new_agent(&r)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal textarea.txt", "timeout_ms": 20000}),
        )?;
        let chips = shell(
            "return document.querySelectorAll('.na-modal .att > .chip:not(button)').length;",
        )?;
        assert_eq!(chips, 0, "the drop before the dialog was kept");
        let after = r.seq()?;
        drop(20)?;
        r.event("files_dropped", after)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att",
                "until": "return [...document.querySelectorAll('.na-modal .att > .chip')]\
                  .some(c => c.textContent.includes('notes.txt')) || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the dialog has no chip for the dropped file: {e}"))?;
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'oku'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(&r, "[link .faustian/attachments/notes.txt file://")
            .map_err(|e| format!("the first message went without its file: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A sign-in done in a terminal while the app runs (Claude Code's `/login` writes the account's
/// `.claude.json`) is seen as it happens (the hub's `accounts.changed`): with the new agent
/// dialog open, its "Giriş yap" becomes "Başlat" and the account is no longer "Oturum kapalı",
/// with no need to come back to the window (nothing activates it here).
#[test]
fn a_sign_in_in_a_terminal_turns_the_open_dialogs_sign_in_into_start() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        // The foot's main button: "Giriş yap" for an account signed out, else "Başlat".
        let foot = |text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".na-modal .foot",
                    "until": format!("return [...document.querySelectorAll('.na-modal .foot button')]\
                      .some(b => b.textContent.trim().startsWith({})) || null;", json!(text)),
                    "timeout_ms": 20000}),
            )
        };
        foot("Giriş yap").map_err(|e| format!("the dialog does not ask to sign in: {e}"))?;
        // ⌘⏎ (Ctrl+Enter elsewhere) with the account signed out starts nothing: the dialog says
        // why (v2's words), its button still "Giriş yap".
        let after = r.seq()?;
        shell(
            "document.querySelector('.na-modal').dispatchEvent(new KeyboardEvent('keydown', \
               { key: 'Enter', metaKey: true, ctrlKey: true, bubbles: true, cancelable: true })); \
             return true;",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .foot .err",
                "text": "Bu hesabın oturumu kapalı: önce giriş yap.", "timeout_ms": 20000}),
        )?;
        foot("Giriş yap")?;
        let since = r.call("events", json!({ "after": after }))?;
        assert!(!since.to_string().contains("chat_call"), "{since}");
        let after = r.seq()?;
        s.sign_in("claude");
        foot("Başlat").map_err(|e| format!("the open dialog still asks to sign in: {e}"))?;
        let changed = r.event("accounts_changed", after)?;
        assert_eq!(changed["signedIn"], json!(["claude"]), "{changed}");
        let off = shell(
            "return document.querySelector('.na-modal').textContent.includes('Oturum kapalı');",
        )?;
        assert_eq!(off, false, "the account is still said to be signed out");
        // The top bar has no account buttons: the dialog and the rail have the accounts.
        let buttons = r.call("query", json!({"test_id": "app.button.account-claude"}))?;
        assert_eq!(buttons, json!([]), "an account button in the top bar");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's "Ekip" is off when it opens, and says what it gives: "Açıkken bu ajan
/// ekipteki bütün ajanlarla sormadan, aynı işteymiş gibi konuşur. …" Turned on, the agent
/// starts with its team (`agent.start {team: true}`): it has the team's tools (the stand-in's
/// "team-tools" lists them). A picture of the dialog goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_dialogs_team_switch_is_off_until_turned_on_and_then_gives_the_agent_its_team() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .team [role=switch]", "timeout_ms": 20000}),
        )?;
        let team = shell(
            "const t = document.querySelector('.na-modal .team'); \
             return JSON.stringify({on: t.querySelector('[role=switch]').getAttribute('aria-checked'), \
               text: t.textContent});",
        )?;
        let team: Value = serde_json::from_str(team.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {team}"))?;
        assert_eq!(team["on"], "false", "{team}");
        assert!(
            team["text"].as_str().unwrap_or_default().contains(
                "Açıkken bu ajan ekipteki bütün ajanlarla sormadan, aynı işteymiş gibi konuşur. Kapalıyken yalnız aynı klasördeki ajanlarla, kendi başlattıklarıyla ve onu başlatanla konuşur; ötekiler için Ayarlar'daki seçim geçer."
            ),
            "{team}"
        );
        if let Some(look) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": std::path::Path::new(&look).join("dialog-team.png")}),
            )?;
        }
        let on = shell(
            "document.querySelector('.na-modal .team [role=switch]').click(); \
             return document.querySelector('.na-modal .team [role=switch]').getAttribute('aria-checked');",
        )?;
        assert_eq!(on, "true");
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'team-tools'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(
            &r,
            "echo: team-tools [tools list_chats,read_chat,send_message,start_agent,wait_reply,stop,set_chat_flag,list_accounts,list_projects,set_chat_option,create_items,update_items,get_limits,set_limit]",
        )
        .map_err(|e| format!("the agent started without its team: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A team chat's header says its team is on: "Ekip açık" alone, "Konuşabilir: N ajan" once others
/// it may write to are open (the team's, and as v2 says it, the chats in its folder); its menu
/// turns it off or stops it. "Ekibi kapat": the chip goes, the header says the team is off, and
/// the agent's team tools open nothing (the stand-in's `team-call` is refused, `team_off`).
/// "Ekibi durdur" on a chat whose agent started another: the header says how many chats stopped
/// (both), and its chip is no longer the team's (the chats it may write to are still open).
#[test]
fn a_team_chats_header_turns_its_team_off_or_stops_it() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let in_shell = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("shell {selector} {text:?}: {e}"))
        };
        // A team chat started from the dialog with `task`, shown.
        let start = |task: &str| -> Result<(), String> {
            let after = new_agent(&r)?;
            in_shell(".na-modal .team [role=switch]", "")?;
            let js = format!(
                "document.querySelector('.na-modal .team [role=switch]').click(); \
                 const ta = document.querySelector('.na-modal textarea.txt'); \
                 const go = [...document.querySelectorAll('.na-modal .foot button')]\
                   .find(b => b.textContent.trim().startsWith('Başlat')); \
                 if (!ta || !go) return 'none'; ta.value = {}; \
                 ta.dispatchEvent(new Event('input', {{ bubbles: true }})); go.click(); \
                 return 'started';",
                json!(task)
            );
            assert_eq!(shell(&js)?, "started");
            r.event("chat_started", after)?;
            r.event("chat_ready", after)?;
            Ok(())
        };
        let pick = |chip: &str, item: &str| -> Result<(), String> {
            in_shell("#root .ajan .chead .fa-team", chip)?;
            let js = format!(
                "document.querySelector('#root .ajan .chead .fa-team').click(); \
                 const b = [...document.querySelectorAll('.fa-team-menu [role=menuitem]')]\
                   .find(b => b.textContent.startsWith({})); \
                 if (!b) return 'none'; b.click(); return 'picked';",
                json!(item)
            );
            assert_eq!(shell(&js)?, "picked");
            Ok(())
        };
        let chip_gone = || {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .chead",
                    "until": "return document.querySelector('#root .ajan .chead .fa-team') ? null : true;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the chip is still there: {e}"))
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;

        start("bir")?;
        drawn(&r, "echo: bir")?;
        pick("Ekip açık", "Ekibi kapat")?;
        in_shell(
            "#root .ajan .chead .fa-team-note[role=status]",
            "Ekip kapatıldı.",
        )?;
        chip_gone()?;
        send(&r, "team-call list_chats {}")?;
        drawn(&r, "[team list_chats refused: team_off")
            .map_err(|e| format!("the agent's team tools still open: {e}"))?;

        start(r#"team-call start_agent {"account": "claude", "folder": ".", "prompt": "yardım"}"#)?;
        drawn(&r, "[team start_agent: ")?;
        // The helper its agent started is on the team, and the first chat in its folder: it may
        // write to both.
        pick("Konuşabilir: 2 ajan", "Ekibi durdur")?;
        in_shell(
            "#root .ajan .chead .fa-team-note[role=status]",
            "Ekip durduruldu: 2 sohbet.",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead",
                "until": "const c = document.querySelector('#root .ajan .chead .fa-team'); \
                    return c && !c.title.startsWith('Bu ajan ekipteki') ? true : null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the chip is still the team's: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat a team agent started folds under the chat that started it ("1 alt ajan"); shown, its
/// header says who started it ("↳ <name> başlattı"), a button to that chat. Once the starter is
/// closed, the chat goes to the agents' own group ("Ajanların açtığı sohbetler"), and its header
/// and its line in the list say "başlatanı kapandı".
#[test]
fn a_chat_an_agent_started_shows_under_its_starter_and_says_when_it_is_closed() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let in_shell = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("shell {selector} {text:?}: {e}"))
        };
        let click = |selector: &str, text: &str| -> Result<(), String> {
            let js = format!(
                "const e = [...document.querySelectorAll({})].find(e => e.textContent.includes({})); \
                 if (!e) return 'none'; e.click(); return 'clicked';",
                json!(selector),
                json!(text)
            );
            match shell(&js)?.as_str() {
                Some("clicked") => Ok(()),
                _ => Err(format!("nothing to click: {selector} {text:?}")),
            }
        };
        let shown = || -> Result<String, String> {
            let v = shell(
                "const b = document.querySelector('#root .ajan .chead h1'); \
                return b ? b.textContent : '';",
            )?;
            Ok(v.as_str().unwrap_or("").to_string())
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let after = new_agent(&r)?;
        keep_states(&r)?;
        in_shell(".na-modal .team [role=switch]", "")?;
        let js = format!(
            "document.querySelector('.na-modal .team [role=switch]').click(); \
             const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             ta.value = {}; ta.dispatchEvent(new Event('input', {{ bubbles: true }})); go.click(); \
             return 'started';",
            json!(
                r#"team-call start_agent {"account": "claude", "folder": ".", "prompt": "yardım"}"#
            )
        );
        assert_eq!(shell(&js)?, "started");
        r.event("chat_started", after)?;
        r.event("chat_ready", after)?;
        drawn(&r, "[team start_agent: ")?;
        // The helper's answer comes back: the starter's turn is over after it.
        drawn(&r, "[The answer from")?;
        // (Its name in the shell's head: drawn there on its own time, not with the chat page.)
        let starter = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .chead h1",
                    "until": "const b = document.querySelector('#root .ajan .chead h1'); \
                        return b && b.textContent || null;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the starter's name is not in the head: {e}"))?;
        let starter = starter["text"].as_str().unwrap_or_default().to_string();
        assert!(!starter.is_empty());

        // Folded under its starter; unfolded and shown, its header says who started it.
        in_shell("#root .ajan .list .fold", "1 alt ajan")
            .map_err(|e| format!("{e}; {}", fold_note(&r, &s)))?;
        click("#root .ajan .list .fold", "1 alt ajan")?;
        in_shell("#root .ajan .list .it.kid", "")?;
        click("#root .ajan .list .it.kid", "")?;
        in_shell(
            "#root .ajan .chead .fa-started-by",
            &format!("↳ {starter} başlattı"),
        )?;
        let helper = shown()?;
        assert_ne!(helper, starter);
        // A button to the starter: its chat page is made again (`chat_ready`), and what the
        // test asks the page waits for it (a wait in flight goes with the page it asked).
        let back = r.seq()?;
        click("#root .ajan .chead .fa-started-by", "")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead",
                "until": format!("const b = document.querySelector('#root .ajan .chead h1'); \
                    return b && b.textContent === {} || null;", json!(starter)),
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the starter is not shown: {e}"))?;
        r.event("chat_ready", back)?;
        // Its turn is over (the helper's answer drawn is not yet its end): a chat at work would
        // be asked about first ("Durdur ve kapat"), not closed.
        turn_over(&r)?;

        // The starter closed: the helper is in the agents' own group; its starter is closed.
        let closed = shell(&format!(
            "const it = [...document.querySelectorAll('#root .ajan .list .it')]\
               .find(i => i.querySelector('.l1 .nm').textContent === {}); \
             if (!it) return 'none'; it.querySelector('button.x').click(); return 'closed';",
            json!(starter)
        ))?;
        assert_eq!(closed, "closed");
        in_shell("#root .ajan .list .fold", "Ajanların açtığı sohbetler").map_err(|e| {
            let asked = shell("return !!document.querySelector('.st-dialog');")
                .map_or_else(|e| format!("not read: {e}"), |v| v.to_string());
            format!(
                "{e}; asked to close a chat at work: {asked}; {}",
                fold_note(&r, &s)
            )
        })?;
        let showing = shown()?;
        if showing != helper {
            click("#root .ajan .list .fold", "Ajanların açtığı sohbetler")?;
            click("#root .ajan .list .it.kid", &helper)?;
        }
        let closed_text = format!("↳ {starter} başlattı · başlatanı kapandı");
        in_shell("#root .ajan .chead .fa-started-by", &closed_text)
            .map_err(|e| format!("the header does not say the starter is closed: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list",
                "until": format!("return [...document.querySelectorAll('#root .ajan .list .it .l4')]\
                    .some(l => l.textContent === {}) || null;", json!(closed_text)),
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the list does not say the starter is closed: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's "Worktree: Yeni worktree" (a git folder; a folder in no repository
/// has no worktree cards): the hub makes a new worktree of the folder's repository, with a
/// branch of its own naming, and the chat works there; its card names the repository and that
/// branch, and its row in the list the branch. Opened again on the repository, "Var olan
/// worktree" lists the worktree still standing (its branch, its work not committed, its chat),
/// and a chat started on it works there; nothing there removes it. Nothing the pages sent on
/// the way was dropped.
#[test]
fn the_dialogs_new_worktree_is_where_the_chat_works() {
    let s = Scratch::new();
    s.sign_in("claude");
    // A repository with a commit (a worktree needs one), in the test's own folder.
    let repo = s.work().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    // (Git off the user's own settings: `Scratch::git`.)
    let git = |args: &[&str]| s.git(&repo, args);
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "first"]);
    let plain = s.work().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        let after = r.seq()?;
        let pressed = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_folder", after)?;
        // A folder in no repository first: no worktree cards (a worktree is of a repository).
        r.call("folder.pick", json!({"path": plain.display().to_string()}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "plain", "timeout_ms": 10000}),
        )?;
        let wt = shell("return !!document.querySelector('.na-modal .na-wt');")?;
        assert_eq!(
            wt, false,
            "a folder in no repository offers no new worktree"
        );
        r.call("folder.pick", json!({"path": repo.display().to_string()}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-wt", "timeout_ms": 10000}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "repo", "timeout_ms": 10000}),
        )?;
        // No chat works in it yet: "Otomatik" would use the folder itself.
        let auto = shell("return document.querySelector('.na-modal .na-wt .opt.on').textContent;")?;
        assert_eq!(
            auto,
            "Otomatikvarsayılan→ aynı klasör (bu klasörde açık sohbet yok)"
        );
        let picked = shell(
            "const c = [...document.querySelectorAll('.na-modal .na-wt .opt')]\
               .find(c => c.querySelector('b').textContent === 'Yeni worktree'); \
             if (!c) return 'none'; c.click(); \
             return document.querySelector('.na-modal .foot .na-sum').textContent;",
        )?;
        let picked = picked.as_str().unwrap_or_default();
        assert!(picked.ends_with("·yeni worktree"), "{picked}");
        let after = r.seq()?;
        // "Başlat" pressed: it must be enabled, and the dialog says "Başlıyor…" at once (its
        // newStart has left the page then, in the same click).
        let pressed = shell(&format!(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return JSON.stringify({{ none: true }}); ta.value = {}; \
             ta.dispatchEvent(new Event('input', {{ bubbles: true }})); \
             const disabled = go.disabled; go.click(); \
             const foot = document.querySelector('.na-modal .foot'); \
             return JSON.stringify({{ disabled, foot: foot ? foot.textContent : null }});",
            json!("burada")
        ))?;
        let pressed: Value = serde_json::from_str(pressed.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {pressed}"))?;
        if pressed["none"] == true || pressed["disabled"] != false {
            return Err(format!(
                "\"Başlat\" was not there to press, or disabled: {pressed}"
            ));
        }
        if !pressed["foot"].as_str().unwrap_or("").contains("Başlıyor") {
            return Err(format!("the dialog did not start: {pressed}"));
        }
        // Then the start's end, as the dialog has it: it closes (the chat started), or its foot
        // says why not (the hub refused, or another start was on its way).
        let foot = "const m = document.querySelector('.na-modal'); \
            const f = m && m.querySelector('.foot'); \
            const go = f && [...f.querySelectorAll('button')].find(b => /^Başla/.test(b.textContent.trim())); \
            const said = { open: !!m, foot: f ? f.textContent : null, err: f && f.querySelector('.err') ? f.querySelector('.err').textContent : null, \
              disabled: go ? go.disabled : null };";
        let ended = r.call(
            "island.wait_for",
            json!({"island": "shell", "until": format!("{foot} return !said.open || said.err ? JSON.stringify(said) : null;"),
                "timeout_ms": 20000}),
        );
        let ended = match ended {
            Ok(v) => v,
            Err(e) => {
                let now = shell(&format!("{foot} return JSON.stringify(said);"))
                    .unwrap_or_else(|e| json!(e));
                return Err(format!("the start did not end: {e}; the dialog: {now}"));
            }
        };
        let said: Value = ended["text"]
            .as_str()
            .and_then(|t| serde_json::from_str(t).ok())
            .ok_or_else(|| format!("the start's end is not the dialog's: {ended}"))?;
        if said["open"] == true {
            return Err(format!("the dialog says the start failed: {said}"));
        }
        let chat = r.event("chat_started", after)?;
        let folder = chat["folder"].as_str().unwrap_or_default().to_string();
        assert!(
            s.is_worktree_of(&folder, "repo"),
            "the chat works in the hub's new worktree: {chat}"
        );
        r.event("chat_ready", after)?;
        drawn(&r, "echo: burada")?;
        let branches = git(&["branch", "--list", "faustian/*"]);
        assert!(branches.contains("faustian/repo-"), "{branches}");
        // Its head names the repository and the worktree's branch.
        let chip = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .chead",
                    "until": "const c = [...document.querySelectorAll('#root .ajan .chead .fa-wt')]\
                       .map(c => c.textContent).find(t => t.includes('faustian/repo-')); return c || null;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the card does not name the worktree's branch: {e}"))?;
        assert!(
            chip["text"].as_str().is_some_and(|t| t.starts_with("repo")),
            "{chip}"
        );
        // Its row in the list says the branch too, on a line of its own; the plain folder's
        // chats have none.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l4.fa-branch",
                "text": "faustian/repo-", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the row does not say the worktree's branch: {e}"))?;
        let lines = shell(
            "return String(document.querySelectorAll('#root .ajan .list .it .fa-branch').length);",
        )?;
        assert_eq!(lines, "1", "one chat works in a worktree");

        // The dialog again, on the repository: the worktree still stands, under "Var olan
        // worktree" with its branch, its work not committed and its open chat. The file is
        // written just before the dialog opens, on what the hub said before; what it says as
        // the dialog opens puts its card again.
        std::fs::write(std::path::Path::new(&folder).join("draft.txt"), "x").unwrap();
        new_agent(&r)?;
        let after = r.seq()?;
        shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')).click(); return 'pressed';",
        )?;
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": repo.display().to_string()}))?;
        // (The folder picked comes as the hub reads it then: "Var olan worktree" is picked again
        // until the card says the work not committed.)
        let row = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".na-modal .na-wt",
                    "until": "const c = [...document.querySelectorAll('.na-modal .na-wt .opt')]\
                       .find(c => c.querySelector('b').textContent === 'Var olan worktree'); \
                     if (c && !c.disabled && !c.classList.contains('on')) c.click(); \
                     const r = document.querySelector('.na-modal .fa-wts .fa-wt.on'); \
                     return r && r.textContent.includes('kaydedilmemiş iş var') ? r.textContent : null;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the dialog does not offer the worktree still standing: {e}"))?;
        let row = row["text"].as_str().unwrap_or_default().to_string();
        assert!(
            row.starts_with("repo-")
                && row.contains("faustian/repo-")
                && row.contains("kaydedilmemiş iş var")
                && row.contains("1 sohbet"),
            "{row}"
        );
        let others = shell(
            "return document.querySelectorAll('.na-modal .fa-wts button:not(.fa-wt)').length;",
        )?;
        assert_eq!(others, 0, "nothing there removes a worktree");
        // A chat started on it works there.
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             ta.value = 'orada'; ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        let again = r.event("chat_started", after)?;
        let there = |f: &str| std::fs::canonicalize(f).ok();
        assert_eq!(
            there(again["folder"].as_str().unwrap_or_default()),
            there(&folder),
            "the chat works in the worktree picked: {again}"
        );
        r.event("chat_ready", after)?;
        new_agent(&r)?;
        let after = r.seq()?;
        shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')).click(); return 'pressed';",
        )?;
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": repo.display().to_string()}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-wt", "text": "1 worktree var",
                "timeout_ms": 20000}),
        )?;
        shell(
            "[...document.querySelectorAll('.na-modal .na-wt .opt')]\
               .find(c => c.querySelector('b').textContent === 'Var olan worktree').click(); return 'ok';",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .fa-wts", "timeout_ms": 10000}),
        )?;
        // A folder in no repository: no list.
        let after = r.seq()?;
        shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')).click(); return 'pressed';",
        )?;
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": plain.display().to_string()}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "plain", "timeout_ms": 10000}),
        )?;
        let listed = shell("return !!document.querySelector('.na-modal .fa-wts');")?;
        assert_eq!(listed, false, "{listed}");
        // Nothing the pages sent (the shell's, two chats') was dropped: each said hello before
        // anything else, and took its answer once its scripts ran (#1158).
        let dropped: Vec<Value> = r
            .call("events", json!({}))?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["name"] == "dropped")
            .cloned()
            .collect();
        assert_eq!(dropped, Vec::<Value>::new(), "a page's message was dropped");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An account in the new agent dialog's "Hesap" list whose use its agents never said (no
/// `rateLimit`): its bars say "—", its line what it does ("Boşta"), not "kullanımı okunamıyor";
/// its name and the model it starts on are shown.
#[test]
fn the_dialogs_account_cards_say_an_unread_use_as_bars_of_dashes() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        shell("document.querySelector('.na-modal .fld-account button.sel').click(); return 'ok';")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .fld-account .menu .nacc .m", "timeout_ms": 10000}),
        )?;
        let card = shell(
            "const shown = (e) => !!e && getComputedStyle(e).display !== 'none' && e.getClientRects().length > 0; \
             const c = document.querySelector('.na-modal .nacc'); \
             const seen = (e) => shown(e) ? e.textContent : null; \
             return JSON.stringify({ \
               bars: [...c.querySelectorAll('.b')].map(shown), \
               pc: [...c.querySelectorAll('.b .pc')].map(seen), \
               m: [...c.querySelectorAll('.m > span')].map(seen), \
               title: seen(c.querySelector('.t')), \
               drawn: c.textContent });",
        )?;
        let card: Value = serde_json::from_str(card.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {card}"))?;
        assert!(
            !card["drawn"].as_str().unwrap_or("").contains("okunamıyor"),
            "{card}"
        );
        assert_eq!(card["bars"], json!([true]), "{card}");
        assert_eq!(card["pc"], json!(["—", "—"]), "{card}");
        assert_eq!(card["m"][0], "Boşta", "{card}");
        assert_eq!(card["m"][1], "varsayılan model", "{card}");
        assert!(
            card["title"].as_str().unwrap_or("").contains("claude"),
            "{card}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A computer without what an agent runs on (its programs folder, the whole search for `node`
/// and `claude`, and its adapters folder both empty; no stand-in agent), the account not signed
/// in: the new agent dialog says what to install first in the hub's order, `claude` (the
/// sign-in command runs it), with its command and its "Kopyala", and "Yeniden denetle" in place
/// of "Giriş yap"; the account's card says what is lacking, not that it is signed out. With
/// `claude` there, looking again says Node.js is next; with Node.js too, the adapter, and the
/// card's words for it and its model both stay in the card.
#[cfg(unix)]
#[test]
fn the_dialog_says_what_to_install_first_instead_of_how_to_sign_in() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new();
    let bin = s.dir.path().join("bin");
    let adapters = s.dir.path().join("adapters");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&adapters).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(
        &s,
        &drv,
        &[
            ("FAUSTIAN_TEST_ACP", ""),
            ("FAUSTIAN_TEST_PROGRAM_DIRS", bin.to_str().unwrap()),
            ("FAUSTIAN_ACP_ADAPTERS", adapters.to_str().unwrap()),
        ],
    );
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        let foot = || {
            shell(
                "const f = document.querySelector('.na-modal .foot'); \
                 return JSON.stringify({ \
                   step: (f.querySelector('.fa-setup-step') || {}).textContent || null, \
                   cmd: (f.querySelector('.fa-setup-step .fa-cmd') || {}).textContent || null, \
                   buttons: [...f.querySelectorAll('button')].map((b) => b.textContent) });",
            )
            .and_then(|v| {
                serde_json::from_str::<Value>(v.as_str().unwrap_or("{}")).map_err(|e| e.to_string())
            })
        };
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .foot .fa-setup-step",
                "text": "Claude Code kurulmalı", "timeout_ms": 10000}),
        )
        .map_err(|e| format!("the dialog does not say what to install: {e}"))?;
        let f = foot()?;
        // Its command on its own, as it is to paste.
        assert_eq!(
            f["cmd"], "curl -fsSL https://claude.ai/install.sh | bash",
            "{f}"
        );
        assert!(f["buttons"].to_string().contains("Yeniden denetle"), "{f}");
        assert!(!f["buttons"].to_string().contains("Giriş yap"), "{f}");
        // (Under "Hesap", the account "Otomatik" picked: the only one.)
        let card =
            shell("return document.querySelector('.na-modal .fld-account .help').textContent;")?;
        let card = card.as_str().unwrap_or("");
        assert!(
            card.contains("Kurulum gerekli · Claude Code") && !card.contains("Oturum kapalı"),
            "{card}"
        );
        // Its "Kopyala" copies the command as it is, and says so to a reader.
        let copy = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .fa-setup-step .fa-cmd-box > button.copy",
                "timeout_ms": 10000}),
        )?;
        assert_eq!(copy["text"], "Kopyala", "{copy}");
        shell(
            "window.faCopied = []; document.execCommand = (c) => { \
               if (c === 'copy') { const e = document.activeElement; \
                 window.faCopied.push(e && 'value' in e ? e.value.slice(e.selectionStart, e.selectionEnd) : String(getSelection())); } \
               return true; }; return true;",
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": ".na-modal .fa-setup-step .fa-cmd-box > button.copy"}),
        )?;
        let said = shell(
            "const b = document.querySelector('.na-modal .fa-setup-step .fa-cmd-box > button.copy'); \
             return JSON.stringify({ copied: window.faCopied, button: b.textContent, \
               name: b.getAttribute('aria-label'), live: document.getElementById('fa-live').textContent });",
        )?;
        let said: Value =
            serde_json::from_str(said.as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
        assert_eq!(
            said,
            json!({"copied": ["curl -fsSL https://claude.ai/install.sh | bash"], "button": "Kopyalandı",
                "name": "Komutu kopyala", "live": "Kopyalandı"}),
        );

        // `claude` installed (a file the search takes for it; never run here), then looked at
        // again: Node.js is next.
        let claude = bin.join("claude");
        std::fs::write(&claude, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
        shell(
            "[...document.querySelectorAll('.na-modal .foot button')]\
               .find((b) => b.textContent === 'Yeniden denetle').click(); return true;",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .foot .fa-setup-step",
                "text": "Node.js kurulmalı", "timeout_ms": 10000}),
        )
        .map_err(|e| format!("looking again does not go on to Node.js: {e} {:?}", foot()))?;

        // Node.js there too: the adapter is next. In the "Hesap" list, the card's longest
        // "Kurulum gerekli · …" and its model both stay in the card (the model goes under it when they do not fit side by
        // side), neither cut.
        let node = bin.join("node");
        std::fs::write(&node, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).unwrap();
        shell(
            "[...document.querySelectorAll('.na-modal .foot button')]\
               .find((b) => b.textContent === 'Yeniden denetle').click(); return true;",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .fld-account .help.err",
                "text": "Kurulum gerekli · bağdaştırıcı", "timeout_ms": 10000}),
        )
        .map_err(|e| {
            format!(
                "the card does not say the adapter is lacking: {e} {:?}",
                foot()
            )
        })?;
        let fits = shell(
            "document.querySelector('.na-modal .fld-account button.sel').click(); \
             const c = document.querySelector('.na-modal .fld-account .menu .nacc'); const r = c.getBoundingClientRect(); \
             const m = [...c.querySelectorAll('.m > span')].filter((s) => getComputedStyle(s).display !== 'none'); \
             return JSON.stringify({ text: m.map((s) => s.textContent), \
               out: m.filter((s) => { const q = s.getBoundingClientRect(); return q.right > r.right || q.left < r.left; }) \
                 .map((s) => s.textContent), \
               cut: m.filter((s) => s.scrollWidth > s.clientWidth).map((s) => s.textContent) });",
        )?;
        let fits: Value =
            serde_json::from_str(fits.as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
        assert_eq!(
            fits,
            json!({"text": ["Kurulum gerekli · bağdaştırıcı", "varsayılan model"], "out": [], "cut": []}),
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A folder that will not do (faustiand's `agent.start` says why, #328): picked, then gone
/// before "Başlat", the dialog stays open and its foot says why, and no chat starts.
#[test]
fn the_dialog_says_why_a_picked_folder_will_not_do() {
    let s = Scratch::new();
    s.sign_in("claude");
    let gone = s.work().join("gitti");
    std::fs::create_dir_all(&gone).unwrap();
    let path = gone.display().to_string();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        let after = r.seq()?;
        let pressed = shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             const b = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.includes('Klasör seç')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        r.event("pick_folder", after)?;
        r.call("folder.pick", json!({"path": path}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm",
                "text": "gitti", "timeout_ms": 10000}),
        )?;
        // Gone before the start.
        std::fs::remove_dir(&gone).map_err(|e| e.to_string())?;
        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'merhaba'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); \
             return 'started';",
        )?;
        assert_eq!(started, "started");
        let failed = r.event("chat_start_failed", after)?;
        assert!(failed.to_string().contains("klasörü yok"), "{failed}");
        let foot = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .foot .err", "text": "klasörü yok",
                "timeout_ms": 10000}),
        )?;
        assert!(
            foot["text"].as_str().unwrap_or("").contains("gitti"),
            "{foot}"
        );
        let events = r.call("events", json!({}))?;
        let started = events
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["seq"].as_u64().unwrap_or(0) > after && e["name"] == "chat_started")
            .count();
        assert_eq!(started, 0, "{events}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's "Şuradan devam" (v2's `newEarlier`): it lists the account's closed
/// chats in the dialog's folder, and starting with one picked opens that chat again (no new
/// agent) with the task as its next message. Its chip is seen in the dialog (#345), not only
/// drawn.
#[test]
fn the_dialog_goes_on_with_an_earlier_chat_picked_there() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let first = chat(&r, "first task")?;
        r.event("ready", 0)?;
        // Closed from its row's X once its turn is over (else v2 asks first).
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l3", "text": "Bitti",
                "timeout_ms": 20000}),
        )?;
        let after = r.seq()?;
        let closed = shell(
            "const r = [...document.querySelectorAll('#root .ajan .list .it')]\
               .find(r => (r.querySelector('.nm') || {}).textContent === 'Sohbet 1'); \
             const x = r && r.querySelector('button.x'); if (!x) return 'none'; x.click(); \
             return 'closed';",
        )?;
        assert_eq!(closed, "closed");
        let call = r.event("chat_call", after)?;
        assert_eq!(
            (call["method"].as_str(), call["chat"].as_str()),
            (Some("chat.close"), Some(first.as_str())),
            "{call}"
        );

        new_agent(&r)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att > .menuwrap > button.chip",
                "text": "Şuradan devam", "timeout_ms": 10000}),
        )?;
        let opened = shell(
            "const b = document.querySelector('.na-modal .att > .menuwrap > button.chip'); \
             const seen = b.getBoundingClientRect().width > 0 && getComputedStyle(b).visibility !== 'hidden'; \
             b.click(); return seen ? 'opened' : 'hidden';",
        )?;
        assert_eq!(opened, "opened", "the chip is drawn but not seen");
        let menu = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att > .menuwrap > .menu",
                "text": "first task", "timeout_ms": 10000}),
        )?;
        assert!(
            menu["text"].as_str().unwrap_or("").contains("Yeni sohbet"),
            "{menu}"
        );
        let picked = shell(
            "const o = [...document.querySelectorAll('.na-modal .menuwrap .menu .o')]\
               .find(o => o.textContent.includes('first task')); \
             if (!o) return 'none'; o.click(); return 'picked';",
        )?;
        assert_eq!(picked, "picked");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .att > .menuwrap > button.chip",
                "text": "first task", "timeout_ms": 10000}),
        )?;

        let after = r.seq()?;
        let started = shell(
            "const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; ta.value = 'go on'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); return 'started';",
        )?;
        assert_eq!(started, "started");
        let call = r.event("chat_call", after)?;
        assert_eq!(
            (
                call["method"].as_str(),
                call["chat"].as_str(),
                &call["error"]
            ),
            (Some("chat.resume"), Some(first.as_str()), &Value::Null),
            "{call}"
        );
        let ready = r.event("chat_ready", after)?;
        assert_eq!(ready["chat"].as_str(), Some(first.as_str()), "{ready}");
        drawn(&r, "echo: go on")?;
        // No new agent was started for it.
        let events = r.call("events", json!({}))?;
        let started_after = events
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["seq"].as_u64().unwrap_or(0) > after && e["name"] == "chat_started")
            .count();
        assert_eq!(started_after, 0, "{events}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The agent's commands (faustiand's meta `commands`): "/" shows only once the agent named some;
/// its menu lists them with their descriptions (not login or logout), and a picked one goes into
/// the composer, then to the agent as the message.
#[test]
fn the_agents_commands_are_offered_behind_the_slash_button() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shown = |r: &Run| -> Result<Value, String> {
            r.call(
                "island.eval",
                json!({"js": "const b = document.querySelector('#bar [data-act=\"commands\"]'); \
                    return b ? getComputedStyle(b).display !== 'none' : null;"}),
            )
        };
        chat(&r, "merhaba")?;
        assert_eq!(shown(&r)?, false, "no commands named yet");
        send(&r, "commands?")?;
        drawn(&r, "echo: commands?")?;
        r.call(
            "island.wait_for",
            json!({"selector": "html:not(.fa-no-commands) #bar [data-act=\"commands\"]", "timeout_ms": 20000}),
        )?;
        assert_eq!(shown(&r)?, true);
        r.call(
            "island.click",
            json!({"selector": "#bar [data-act=\"commands\"]"}),
        )?;
        let menu = r.call(
            "island.eval",
            json!({"js": "return JSON.stringify([...document.querySelectorAll('#menu .it')].map((e) => e.textContent.trim()));"}),
        )?;
        let menu: Vec<String> = serde_json::from_str(menu.as_str().unwrap_or("[]"))
            .map_err(|e| format!("{e}: {menu}"))?;
        assert_eq!(menu.len(), 2, "{menu:?}");
        assert!(
            menu[0].starts_with("/review") && menu[0].contains("Review the changes"),
            "{menu:?}"
        );
        assert!(menu[1].starts_with("/compact"), "{menu:?}");
        r.call(
            "island.eval",
            json!({"js": "[...document.querySelectorAll('#menu .it')].find((e) => e.textContent.trim().startsWith('/review')).click(); return 'ok';"}),
        )?;
        let value = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('input').value;"}),
        )?;
        assert_eq!(value, "/review ");
        r.call("island.click", json!({"selector": "#go"}))?;
        drawn(&r, "echo: /review")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// v2's copy buttons put their text on the clipboard (the page asks its host, `copy`; the shim
/// copies itself): an answer's "Kopyala" its text, a code block's its code. The web view's copy
/// is recorded here rather than run, so the Mac's clipboard is left alone.
#[test]
fn the_copy_buttons_copy_the_answer_and_the_code() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "kod\n```\nlet x = 1;\n```")?;
        drawn(&r, "echo: kod")?;
        // The answer whole, its turn over: its "Kopyala" copies the text as it is at the click
        // (as v2's does, while it still comes too), and the code block and its button are
        // there as soon as its fence opens (Windows clicked mid-answer, drive.rs:7176:9 in run
        // 52298473284).
        turn_over(&r)?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log", "timeout_ms": 20000, "until":
                "const pres = document.querySelectorAll('#log .md pre'); const pre = pres[pres.length - 1]; \
                 const code = pre && pre.querySelector('code'); \
                 return pre && pre.querySelector('button.copy') && code && code.textContent.trim() === 'let x = 1;' \
                   ? 'whole' : null;"}),
        )
        .map_err(|e| format!("the answer and its code's copy button: {e}"))?;
        // What the web view would copy: the selected text when "copy" runs.
        r.call(
            "island.eval",
            json!({"js": "window.faCopied = []; document.execCommand = (c) => { \
                if (c === 'copy') { const e = document.activeElement; \
                  window.faCopied.push(e && 'value' in e ? e.value.slice(e.selectionStart, e.selectionEnd) : String(getSelection())); } \
                return true; }; return 'ok';"}),
        )?;
        let copied = |r: &Run| -> Result<Vec<String>, String> {
            let v = r.call(
                "island.eval",
                json!({"js": "return JSON.stringify(window.faCopied);"}),
            )?;
            serde_json::from_str(v.as_str().unwrap_or("[]")).map_err(|e| format!("{e}: {v}"))
        };
        r.call(
            "island.eval",
            json!({"js": "const ns = document.querySelectorAll('#log > .step button.copy[data-act=\"copy\"]'); \
                ns[ns.length - 1].click(); return 'ok';"}),
        )?;
        let got = copied(&r)?;
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].starts_with("echo: kod") && got[0].contains("let x = 1;"),
            "{got:?}"
        );
        r.call(
            "island.eval",
            json!({"js": "const ns = document.querySelectorAll('#log .md pre button.copy'); \
                ns[ns.length - 1].click(); return 'ok';"}),
        )?;
        let got = copied(&r)?;
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[1].trim(), "let x = 1;", "{got:?}");
        // The focus goes back where it was (the composer: a script's click moves none), not to
        // the body the shim's hidden box left.
        let focus = r.call(
            "island.eval",
            json!({"js": "document.getElementById('input').focus(); \
                const ns = document.querySelectorAll('#log .md pre button.copy'); ns[ns.length - 1].click(); \
                const a = document.activeElement; return a && a.isConnected ? a.id : '';"}),
        )?;
        assert_eq!(focus, "input");
        let left = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('body > textarea').length;"}),
        )?;
        assert_eq!(left, 0, "the hidden box goes");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A web link in an answer: v2's menu on it, "Tarayıcıda aç" asks the window to open it
/// (`link.open`); the window opens it in the default browser, under the driver only says so.
/// The menu has no "Önizlemede aç" (the app has no preview beside the chat).
#[test]
fn a_link_in_an_answer_is_handed_to_the_browser() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "bak [site](https://example.com/sayfa)")?;
        drawn(&r, "echo: bak")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .md a[href=\"https://example.com/sayfa\"]", "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"selector": "#log .md a[href=\"https://example.com/sayfa\"]"}),
        )?;
        let items = r.call(
            "island.eval",
            json!({"js": "return [...document.querySelectorAll('#menu .it')].map((e) => e.textContent.trim());"}),
        )?;
        let items: Vec<&str> = items
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        assert!(
            items.iter().any(|i| i.contains("Tarayıcıda aç")),
            "{items:?}"
        );
        assert!(
            !items.iter().any(|i| i.contains("Önizleme")),
            "no preview in the menu: {items:?}"
        );
        let after = r.seq()?;
        let picked = r.call(
            "island.eval",
            json!({"js": "const it = [...document.querySelectorAll('#menu .it')] \
                .find((e) => e.textContent.includes('Tarayıcı')); if (!it) return 'none'; it.click(); return 'ok';"}),
        )?;
        assert_eq!(picked, "ok");
        let opened = r.event("open_link", after)?;
        assert_eq!(opened["url"], "https://example.com/sayfa", "{opened}");
        assert_eq!(
            opened["opened"], false,
            "no browser under the driver: {opened}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// 9m2nc5: what becomes a link in a chat, as v2's md.js makes it, and that nothing opens without
/// a click. A plain web address (`http`, `https`) is a link, without the full stop after it, and
/// one in `<…>` too; a Markdown link to `javascript:` or `data:`, and a `mailto:` address, stay
/// plain text (v2 links only web addresses); a Markdown link to a `file:` is v2's link to open the
/// file (no address, no browser); an address in a code block or in inline code stays code. Drawn,
/// nothing opened. A click asks where it goes (v2's menu: "Tarayıcıda aç", "Adresi kopyala"; no
/// "Önizlemede aç", the app has no preview beside the chat, and v2 remembers no choice); a click
/// elsewhere closes it and "Adresi kopyala" opens nothing; only "Tarayıcıda aç" asks the window.
#[test]
fn a_plain_web_address_is_a_link_that_asks_before_it_opens_and_no_other_scheme_is() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let opened_since = |seq: u64| -> Result<Vec<Value>, String> {
            let all = r.call("events", json!({}))?;
            Ok(all
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| {
                    e["seq"].as_u64() > Some(seq)
                        && matches!(e["name"].as_str(), Some("open_link" | "open_link_refused"))
                })
                .cloned()
                .collect())
        };
        let menu = || -> Result<Value, String> {
            r.call(
                "island.eval",
                json!({"js": "const m = document.getElementById('menu'); \
                    return [m.hidden, [...m.querySelectorAll('.it')].map((e) => e.textContent.trim())];"}),
            )
        };
        let click = |href: &str| {
            r.call(
                "island.click",
                json!({"selector": format!("#log .step .md a[href=\"{href}\"]")}),
            )
        };
        open_chat(&r)?;
        let start = r.seq()?;
        send(
            &r,
            "bak https://example.com/a. ve <https://example.com/b>\n\
             [js](javascript:alert(1)) [veri](data:text/html,hi) mailto:biri@example.com \
             [dosya](file:///tmp/notlar.txt) `https://example.com/satir-ici`\n\
             ```\nhttps://example.com/blok\n```",
        )?;
        // The agent's echo whole: its last address drawn in its own answer, not only in the
        // message sent (Windows read the answer while it was still coming, run 52256288664).
        r.call(
            "island.wait_for",
            json!({"selector": "#log", "timeout_ms": 20000, "until":
                "const md = [...document.querySelectorAll('#log .step .md')].pop(); \
                 return md && md.textContent.includes('https://example.com/blok') ? 'whole' : null;"}),
        )
        .map_err(|e| {
            let now = r.raw(
                "island.eval",
                json!({"js": "const md = [...document.querySelectorAll('#log .step .md')].pop(); \
                    return md ? md.textContent.slice(-300) : null;"}),
            );
            format!("the agent's answer is not whole: {e}; it ends {now:?}")
        })?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const md = [...document.querySelectorAll('#log .step .md')].pop(); \
                return JSON.stringify({ \
                  links: [...md.querySelectorAll('a[href]')].map((a) => a.getAttribute('href')), \
                  path: [...md.querySelectorAll('a.path')].map((a) => [a.dataset.path, a.hasAttribute('href')]), \
                  text: md.textContent, \
                  code: [...md.querySelectorAll('code')].map((c) => [c.textContent, c.querySelectorAll('a').length]), \
                  user: [...[...document.querySelectorAll('#log .user')].pop().querySelectorAll('a[href]')] \
                    .map((a) => a.getAttribute('href')) });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        assert_eq!(
            seen["links"],
            json!(["https://example.com/a", "https://example.com/b"]),
            "only the web addresses: {seen}"
        );
        let text = seen["text"].as_str().unwrap_or_default();
        for plain in [
            "[js](javascript:alert(1))",
            "[veri](data:text/html,hi)",
            "mailto:biri@example.com",
            "https://example.com/a. ve",
        ] {
            assert!(text.contains(plain), "{plain:?} as text: {seen}");
        }
        assert_eq!(
            seen["path"],
            json!([["/tmp/notlar.txt", false]]),
            "a file is v2's link to open it, no address: {seen}"
        );
        assert_eq!(
            seen["code"],
            json!([
                ["https://example.com/satir-ici", 0],
                ["https://example.com/blok", 0]
            ]),
            "code stays code: {seen}"
        );
        let user: Vec<&str> = seen["user"]
            .as_array()
            .map(|l| l.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        assert!(
            user.iter()
                .all(|h| h.starts_with("https://") && !h.contains('<')),
            "the message's own line links only web addresses, each once: {seen}"
        );
        assert_eq!(
            user.iter()
                .filter(|h| **h == "https://example.com/b")
                .count(),
            1,
            "an address in <…> is one link: {seen}"
        );
        assert_eq!(
            opened_since(start)?,
            Vec::<Value>::new(),
            "drawn, nothing opened"
        );

        // A click asks; a click elsewhere closes it, and nothing opened.
        click("https://example.com/a")?;
        assert_eq!(
            menu()?,
            json!([false, ["Tarayıcıda aç", "Adresi kopyala"]]),
            "v2's menu, no preview"
        );
        r.call("island.click", json!({"selector": "#log"}))?;
        assert_eq!(menu()?[0], true, "a click elsewhere closes it");
        // "Adresi kopyala": copied, nothing opened.
        click("https://example.com/a")?;
        let picked = r.call(
            "island.eval",
            json!({"js": "const it = [...document.querySelectorAll('#menu .it')] \
                .find((e) => e.textContent.includes('Adresi kopyala')); if (!it) return 'none'; it.click(); return 'ok';"}),
        )?;
        assert_eq!(picked, "ok");
        assert_eq!(
            opened_since(start)?,
            Vec::<Value>::new(),
            "nothing opened without asking"
        );
        // "Tarayıcıda aç": the window opens it (under the driver it only says so).
        click("https://example.com/b")?;
        let after = r.seq()?;
        let picked = r.call(
            "island.eval",
            json!({"js": "const it = [...document.querySelectorAll('#menu .it')] \
                .find((e) => e.textContent.includes('Tarayıcıda aç')); if (!it) return 'none'; it.click(); return 'ok';"}),
        )?;
        assert_eq!(picked, "ok");
        let opened = r.event("open_link", after)?;
        assert_eq!(
            (&opened["url"], &opened["from"]),
            (&json!("https://example.com/b"), &json!("chat")),
            "{opened}"
        );
        assert_eq!(opened_since(start)?.len(), 1, "once, the one picked");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat the hub says is at work though its row did not ask first (`chat.close` without stop:
/// the hub's NEEDS_CONFIRM) asks as v2 does, "Durdur ve kapat" or "Vazgeç", not a warning that
/// it did not close: "Vazgeç" keeps it, "Durdur ve kapat" closes it with its turn stopped.
#[test]
fn a_chat_the_hub_says_is_at_work_closes_after_durdur_ve_kapat() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let key = chat(&r, "merhaba")?;
        send(&r, "slow")?;
        drawn(&r, "slow line 1")?;
        // Its row is drawn first: "Vazgeç keeps it" counts it (the chat may be there before it).
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no row: {e}"))?;
        // As a ✕ that did not ask (the row not at work by its look): close without stop.
        let close = format!(
            "window.faustianShell.post({{type: 'areaMsg', area: 'ajanlar', \
               msg: {{op: 'close', chat: {}}}}}); return true;",
            json!(key)
        );
        let asked = |r: &Run| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".st-dialog", "text": "Durdur ve kapat",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("no question: {e}"))
        };
        shell(&close)?;
        let q = asked(&r)?;
        let said = q["text"].as_str().unwrap_or("");
        assert!(said.contains("Ajan çalışıyor, kapatılsın mı?"), "{said}");
        let pick = |word: &str| {
            shell(&format!(
                "const b = [...document.querySelectorAll('.st-dialog .st-d-acts button')]\
                   .find((b) => b.textContent.trim() === {}); \
                 if (!b) return 'none'; b.click(); return 'picked';",
                json!(word)
            ))
        };
        assert_eq!(pick("Vazgeç")?, "picked");
        let warned = shell("return document.body.textContent.includes('Sohbet kapanmadı');")?;
        assert_eq!(warned, false, "no warning that it did not close");
        let open = r.call(
            "island.query",
            json!({"island": "shell", "selector": "#root .ajan .list .it"}),
        )?;
        assert_eq!(
            open.as_array().map(Vec::len),
            Some(1),
            "Vazgeç keeps it: {open}"
        );

        shell(&close)?;
        asked(&r)?;
        assert_eq!(pick("Durdur ve kapat")?, "picked");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan",
                "until": "return document.querySelectorAll('#root .ajan .list .it').length === 0 || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("it is not closed: {e}"))?;
        let warned = shell("return document.body.textContent.includes('Sohbet kapanmadı');")?;
        assert_eq!(warned, false, "no warning that it did not close");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The chat page's right click is the web view's own (the system's menu): nothing here draws the
/// editor's menu v2's chat-clip.js asks for. Its composer has no "↻" (MCP servers again) for an
/// agent that named no `/mcp` command (v2's `canRefreshMcp`).
#[test]
fn the_chat_pages_right_click_is_the_systems_and_its_mcp_refresh_is_left_out() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        let taken = r.call(
            "island.eval",
            json!({"js": "const e = new MouseEvent('contextmenu', {bubbles: true, cancelable: true}); \
                document.getElementById('log').dispatchEvent(e); return e.defaultPrevented;"}),
        )?;
        assert_eq!(taken, false, "the right click is left to the system");
        let shown = r.call(
            "island.eval",
            json!({"js": "return !!document.querySelector('#bar [data-act=\"mcpRefresh\"]');"}),
        )?;
        assert_eq!(shown, false, "no ↻");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The composer's "↻" for an agent that names the `/mcp` command (v2's `canRefreshMcp`): it
/// reconnects the agent's MCP servers (faustiand's `chat.mcpRefresh`: Claude Code's
/// `/mcp reconnect all`). While a turn runs it waits in the queue, with no ↑ (a message of
/// Faustian's own goes as its own turn); after the turn it goes, its line labelled
/// "MCP Yenileme", and the agent answers it. The agent compacting the conversation meanwhile
/// shows as v2 draws it ("Sohbet sıkıştırılıyor…"), and its end as one line.
#[test]
fn the_mcp_refresh_button_reconnects_the_servers_after_the_running_turn() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "mcp?")?;
        let button = "#bar [data-act=\"mcpRefresh\"]";
        r.call(
            "island.wait_for",
            json!({"selector": button, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no ↻ for an agent with /mcp: {e}"))?;
        let shown = r.call(
            "island.eval",
            json!({"js": format!("const b = document.querySelector('{button}'); \
                return [getComputedStyle(b).display, b.title];")}),
        )?;
        assert_ne!(shown[0], "none", "the ↻ shows: {shown}");
        assert!(
            shown[1].as_str().unwrap_or("").contains("MCP"),
            "it says what it does: {shown}"
        );

        // The agent busy compacting the conversation (its turn runs meanwhile): the chat says so.
        send(&r, "compact-slow")?;
        drawn(&r, "slow line 1")?;
        let compacting = r
            .call(
                "island.wait_for",
                json!({"selector": "#log > .working.compaction", "timeout_ms": 20000}),
            )
            .map_err(|e| format!("no compaction shown: {e}"))?;
        assert_eq!(
            compacting["text"], "✱Sohbet sıkıştırılıyor…",
            "{compacting}"
        );
        r.call("island.click", json!({"selector": button}))?;
        let waits = r
            .call(
                "island.wait_for",
                json!({"until": "const q = [...document.querySelectorAll('#queue .q')]; \
                    return q.length === 1 && q[0].textContent.includes('/mcp reconnect all') \
                      ? (q[0].querySelector('[data-act=\"steerQueued\"]') ? 'up' : 'no up') : null;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("it does not wait for the turn: {e}"))?;
        assert_eq!(waits["text"], "no up", "no ↑ on it: {waits}");
        if let Ok(dir) = std::env::var("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("mcp-refresh-waits.png")}),
            )?;
        }
        assert!(
            !drawn(&r, "slow line 1")?.contains("echo: /mcp reconnect all"),
            "not before the turn is over"
        );

        r.call(
            "island.eval",
            json!({"js": "const b = document.querySelector('#go[data-act=\"cancel\"]'); \
                if (!b) return 'ended'; b.click(); return 'stopped';"}),
        )?;
        drawn(&r, "echo: /mcp reconnect all")?;
        // The compaction stopped with the turn: one line says so, none left running.
        let ended = r.call(
            "island.eval",
            json!({"js": "return [document.querySelectorAll('#log > .working.compaction').length, \
                [...document.querySelectorAll('#log > .notice.compaction')].map((n) => n.textContent)];"}),
        )?;
        assert_eq!(ended, json!([0, ["Sıkıştırma yarıda kaldı"]]), "{ended}");
        let line = r
            .call(
                "island.wait_for",
                json!({"until": "const u = [...document.querySelectorAll('#log .user')] \
                    .filter((n) => n.querySelector('.box').textContent === '/mcp reconnect all'); \
                    return u.length ? u.map((n) => (n.querySelector('time b') || {}).textContent) : null;",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("its line: {e}"))?;
        assert_eq!(
            line["text"], r#"["MCP Yenileme"]"#,
            "once, labelled: {line}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A frozen chat island keeps the half-written message: the page saves it when told it
/// freezes, its web view goes, and the island made again has the draft back in the composer
/// and the chat drawn again (from the same pane, which kept following the chat). A page too
/// busy to answer in time (a loaded machine) still has it back: what it saved as it was typed.
/// A page hidden behind another place answers the freeze too: the driver says a hidden island
/// is hidden to a test's call at once, and holds back nothing the app sends it.
#[test]
fn a_frozen_chat_island_comes_back_with_its_draft_and_its_chat() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        let draft = "yarım kalan mesaj ğüşiöç";
        let typed = r.call("island.type", json!({"selector": "#input", "text": draft}))?;
        assert_eq!(typed["value"], draft);
        let after = r.seq()?;
        r.call("chat.freeze", json!({}))?;
        let frozen = r.event("chat_frozen", after)?;
        assert_eq!(
            frozen["saved"], true,
            "the page saved before its web view went: {frozen}"
        );
        // No web view while frozen.
        assert!(
            r.call("island.query", json!({"selector": "#input"}))
                .is_err()
        );
        let after = r.seq()?;
        r.call("chat.thaw", json!({}))?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;
        let input = r.call("island.query", json!({"selector": "#input"}))?;
        assert_eq!(input[0]["value"], draft, "the draft is back: {input}");

        // Too busy to answer the freeze (its script runs 3 s): kept as it was typed.
        let typed = format!("{draft} ve başka bir yarım mesaj");
        let got = r.call("island.type", json!({"selector": "#input", "text": typed}))?;
        assert_eq!(got["value"], typed.as_str());
        // What it saved as it was typed is with the host before it is too busy (Windows froze it
        // first, drive.rs:7674:9 in run 52295460953).
        saved_with_host(&r)?;
        // Busy before the freeze is sent: the page's 3 s script answers the wait as it starts
        // (the wait's own answer, sent on the message channel before the script runs on), so
        // the freeze reaches a page that is busy. One set off by a timer and not waited for
        // could start after the freeze came, which the page then answered (drive.rs:7972:9,
        // answered true, in a loaded local run).
        r.call(
            "island.wait_for",
            json!({"until": "const d = document.documentElement; \
                if (d.dataset.faBusy === 'now') return 'busy'; \
                if (!d.dataset.faBusy) { d.dataset.faBusy = 'soon'; setTimeout(() => { \
                  d.dataset.faBusy = 'now'; \
                  for (const again of [...(window.__faAgain || new Map()).values()]) again(); \
                  const t = Date.now(); while (Date.now() - t < 3000) {} }, 0); } \
                return null;", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the page did not say it is busy: {e}"))?;
        let after = r.seq()?;
        r.call("chat.freeze", json!({}))?;
        let frozen = r.event("chat_frozen", after)?;
        assert_eq!(
            (&frozen["saved"], &frozen["answered"]),
            (&json!(true), &json!(false)),
            "{frozen}"
        );
        let after = r.seq()?;
        r.call("chat.thaw", json!({}))?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;
        let input = r.call("island.query", json!({"selector": "#input"}))?;
        assert_eq!(
            input[0]["value"],
            typed.as_str(),
            "the draft is back: {input}"
        );

        // Hidden behind another place of the rail: the driver's calls to it are answered at
        // once ("hidden"), the app's own message is not held back. Told it freezes, the page
        // answers with its draft (`answered`), and has it back when shown again.
        let hidden = format!("{draft}, gizliyken");
        let got = r.call("island.type", json!({"selector": "#input", "text": hidden}))?;
        assert_eq!(got["value"], hidden.as_str());
        let before = r.seq()?;
        go_to(&r, "projects")?;
        // The chat has no place once the shell said so (Windows once answered 2000 calls as
        // drawn, drive.rs:8896 in the 44mkbl probe; this says how its place went then).
        event_where(&r, "chat_slot", before, "slot", &Value::Null)?;
        let mut call = Err(String::new());
        for _ in 0..2000 {
            let t = std::time::Instant::now();
            call = r
                .raw(
                    "island.eval",
                    json!({"island": "chat", "js": "return true;", "timeout_ms": 20000}),
                )
                .map(|_| t.elapsed());
            if call.is_err() {
                assert!(t.elapsed().as_millis() < 2000, "answered at once: {call:?}");
                break;
            }
        }
        assert!(
            call.as_ref().is_err_and(|e| e.contains(": hidden: ")),
            "the chat is hidden behind the projects: {call:?}"
        );
        let after = r.seq()?;
        r.call("chat.freeze", json!({}))?;
        let frozen = r.event("chat_frozen", after)?;
        assert_eq!(
            (&frozen["saved"], &frozen["answered"]),
            (&json!(true), &json!(true)),
            "the hidden page answered the freeze: {frozen}"
        );
        go_to(&r, "chat")?;
        let after = r.seq()?;
        r.call("chat.thaw", json!({}))?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: merhaba")?;
        let input = r.call("island.query", json!({"selector": "#input"}))?;
        assert_eq!(
            input[0]["value"],
            hidden.as_str(),
            "the draft is back: {input}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat page loaded again in the same web view, as one is when its web content process
/// ended (fa-island-host loads its start page again), has the half-written message back: the
/// page saves it as it changes, not only when it freezes. A message sent is not put back.
///
/// The driver types and reloads through the web view's script channel; the page saves
/// through its message channel, and the two are not in order (Windows reloaded before the
/// saves came, drive.rs:7762:9 in run 52268615706). Before each reload the test waits for an
/// answer that comes on the message channel after them: all the page saved is then with the
/// host. (A test cannot hold the page's messages back to make the race happen: the web view's
/// `window.ipc` cannot be changed.)
#[test]
fn a_chat_page_loaded_again_has_its_draft_back_and_not_a_message_sent() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    // Loads the page again and waits until the new one said ready and has drawn the chat; its
    // box's text. (A request to the old page while it goes gets no answer.)
    let again = |seen: &str| -> Result<String, String> {
        saved_with_host(&r)?;
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"js": "window.faOld = true; setTimeout(() => location.reload(), 0); return true;"}),
        )?;
        r.event("chat_ready", after)?;
        let until = format!(
            "return !window.faOld && document.getElementById('log') \
             && document.getElementById('log').textContent.includes({seen:?}) || null;"
        );
        r.call(
            "island.wait_for",
            json!({"until": until, "timeout_ms": 20000}),
        )?;
        let input = r.call("island.query", json!({"selector": "#input"}))?;
        Ok(input[0]["value"].as_str().unwrap_or("").to_string())
    };
    let steps = (|| {
        chat(&r, "merhaba")?;
        let draft = "yarım kalan mesaj ğüşiöç";
        let typed = r.call("island.type", json!({"selector": "#input", "text": draft}))?;
        assert_eq!(typed["value"], draft);
        assert_eq!(again("echo: merhaba")?, draft, "the draft is back");
        // Sent from the page loaded again: the box is empty after another load.
        r.call("island.click", json!({"selector": "#go"}))?;
        drawn(&r, &format!("echo: {draft}"))?;
        assert_eq!(
            again(&format!("echo: {draft}"))?,
            "",
            "a message sent is not a draft"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Whether no draft file under `home` holds `text` within `limit` ([`draft_kept_within`]'s).
fn draft_gone_within(home: &std::path::Path, text: &str, limit: Duration) -> bool {
    draft_on_disk_within(home, text, limit, false)
}

/// Whether a draft file under `home` (`app/drafts/*.txt`, `fa_chat_pane::drafts`) holds `text`
/// within `limit`.
fn draft_kept_within(home: &std::path::Path, text: &str, limit: Duration) -> bool {
    draft_on_disk_within(home, text, limit, true)
}

/// Waits until a draft file holds `text` (`kept`), or none does, at most `limit`; whether it
/// came to that.
fn draft_on_disk_within(home: &std::path::Path, text: &str, limit: Duration, kept: bool) -> bool {
    let dir = home.join("app").join("drafts");
    let there = || {
        std::fs::read_dir(&dir).ok().is_some_and(|files| {
            files.flatten().any(|f| {
                f.path().extension().is_some_and(|e| e == "txt")
                    && std::fs::read_to_string(f.path()).is_ok_and(|t| t == text)
            })
        })
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(limit, async {
            while there() != kept {
                tick.tick().await;
            }
        })
        .await
        .is_ok()
    })
}

/// Görünüm's "Yazı boyutu" (design/: a slider from 12 to 18 px, "13 px · varsayılan 13"): the
/// size let go on the slider is the limit registry's `ui.fontSize`, kept by the hub, and every
/// page is drawn at it over 13 at once (the shell has as many fewer CSS px). Set past the
/// slider's ends by another hand (10, as the CLI may: the hub keeps 9 to 32), the next start
/// draws the pages at it from the first; the knob rests at the nearest end, the size beside
/// it is the one kept. A picture goes to `FAUSTIAN_LOOK_DIR` when it is set
/// (`settings-font-size.png`).
#[test]
fn the_text_size_set_in_the_settings_is_kept_and_comes_back_after_a_reopen() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let slider = "#root .fa-sx .fa-sx-font input[type=range]";
    let now = "#root .fa-sx .fa-sx-font .fa-sx-now";
    let open = |r: &Run| -> Result<(), String> {
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        let section = "#root .fa-sx .fa-sx-nav [data-k=\"section:appearance\"]";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": section, "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": section}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{slider}:not(:disabled)"), "timeout_ms": 20000}),
        )
        .map(drop)
    };
    // The shell drawn at `px` over 13: as wide as the window over that, in its CSS px (a zoom
    // changes no element: its width is read again until it is the new one).
    let drawn_at = |r: &Run, px: f64| -> Result<(), String> {
        let w = r.call("window.place", json!({}))?["w"]
            .as_f64()
            .ok_or("no window width")?;
        let want = w * 13.0 / px;
        let mut seen = Value::Null;
        for _ in 0..500 {
            seen = r.call(
                "island.eval",
                json!({"island": "shell", "js": "return innerWidth;"}),
            )?;
            if seen.as_f64().is_some_and(|x| (x - want).abs() <= 1.0) {
                return Ok(());
            }
        }
        Err(format!(
            "the shell is {seen} CSS px wide in a window {w} wide, not {want} (drawn at {px} over 13)"
        ))
    };
    let first = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        // The page is asked nothing before it is ready (a slow start runs past an eval's time).
        first.event("ready", 0)?;
        first.event("hub_ready", 0)?;
        first.event("font_size", 0)?;
        drawn_at(&first, 13.0)?;
        open(&first)?;
        let shown = first.call(
            "island.eval",
            json!({"island": "shell", "js": format!("const i = document.querySelector('{slider}'); \
                return [i.min, i.max, i.value, document.querySelector('{now}').textContent, \
                document.querySelector('#root .fa-sx .fa-sx-font .nm').textContent];")}),
        )?;
        assert_eq!(
            shown,
            json!(["12", "18", "13", "13 px · varsayılan 13", "Yazı boyutu"])
        );
        // Let go at 16: said at once, kept by the hub, every page drawn at it.
        let before = first.seq()?;
        first.call(
            "island.eval",
            json!({"island": "shell", "js": format!("const i = document.querySelector('{slider}'); \
                i.value = '16'; i.dispatchEvent(new Event('input', {{bubbles: true}})); \
                i.dispatchEvent(new Event('change', {{bubbles: true}})); return true;")}),
        )?;
        first
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": format!("{slider}:not(:disabled)"),
                    "until": format!("return document.querySelector('{now}').textContent === '16 px · varsayılan 13' \
                        && document.querySelector('{slider}').value === '16' || null;"),
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("16 not said: {e}"))?;
        let told = first.event("font_size", before)?;
        assert_eq!(told["px"], 16, "{told}");
        drawn_at(&first, 16.0)?;
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            first.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("settings-font-size.png")}),
            )?;
        }
        let hub = s.client(&rt);
        let kept = rt
            .block_on(hub.call_raw("limits.list", json!({"key": "ui.fontSize"})))
            .map_err(|e| format!("limits.list: {e}"))?;
        assert_eq!(kept["limits"][0]["parts"][0]["value"], 16, "{kept}");
        // Another hand sets it below the slider's end.
        rt.block_on(hub.call_raw("limits.set", json!({"key": "ui.fontSize", "value": 10})))
            .map_err(|e| format!("limits.set: {e}"))?;
        rt.block_on(hub.close());
        Ok(())
    })();
    first.end(steps, "quit");

    let again = Run::start(&s, &drv);
    let steps = (|| {
        again.event("ready", 0)?;
        again.event("hub_ready", 0)?;
        let told = again.event("font_size", 0)?;
        assert_eq!(told["px"], 10, "{told}");
        drawn_at(&again, 10.0)?;
        open(&again)?;
        let shown = again.call(
            "island.eval",
            json!({"island": "shell", "js": format!("return [document.querySelector('{slider}').value, \
                document.querySelector('{now}').textContent];")}),
        )?;
        assert_eq!(
            shown,
            json!(["12", "10 px · varsayılan 13"]),
            "not back after a reopen, or not as it was kept"
        );
        Ok(())
    })();
    again.end(steps, "quit");
}

/// The half-written message outlives the app: the page hands it to the app, which keeps it on
/// disk, so an app ended outright (as a crash would) and started again has it back in the
/// chat's message box.
#[test]
fn a_draft_comes_back_after_the_app_was_killed() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let draft = "yarım kalan\nmesaj ğüşiöç";
    let mut first = Run::start(&s, &drv);
    let steps = (|| {
        chat(&first, "merhaba")?;
        let typed = first.call("island.type", json!({"selector": "#input", "text": draft}))?;
        assert_eq!(typed["value"], draft);
        if !draft_kept_within(&s.home(), draft, Duration::from_secs(10)) {
            return Err("the draft was not kept on disk".into());
        }
        Ok(())
    })();
    // Ended at once, as a crash would: nothing is saved on the way out.
    let _ = first.app.kill();
    let _ = first.app.wait();
    steps.unwrap_or_else(|e: String| panic!("{e}"));

    let again = Run::start(&s, &drv);
    let steps = (|| {
        again.event("chat_ready", 0)?;
        drawn(&again, "echo: merhaba")?;
        let until = format!("return document.getElementById('input').value === {draft:?} || null;");
        again
            .call(
                "island.wait_for",
                json!({"until": until, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let input = again.call("island.query", json!({"selector": "#input"}));
                format!("the draft is not back: {e}; the box: {input:?}")
            })?;
        Ok(())
    })();
    again.end(steps, "quit");
}

/// b3's reach question as the page draws it (the pane gives it its words: fa_chat_pane::reach):
/// what the other agent wants is the card's head, a message's words in its box, its three
/// answers with their letters; once closed with no answer, why, and no buttons.
#[test]
fn a_reach_question_is_drawn_with_its_own_head_and_answers() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        r.call(
            "island.eval",
            json!({"js": "window.addEventListener('message', (e) => { \
                if (e.data && e.data.type === 'update') window.faLast = e.data; }); return true;"}),
        )?;
        send(&r, "merhaba")?;
        drawn(&r, "echo: merhaba")?;
        turn_over(&r)?;
        let card = |state: &str, decision: &str| {
            json!({"id": "reach-1", "n": 99, "rev": 0, "kind": "permission", "code": "reach_ask",
                "ask": "Sohbet 1 bu sohbete mesaj göndermek istiyor.", "title": "",
                "detail": "Testleri koştur…", "state": state, "decision": decision,
                "options": [
                    {"id": "allow_hour", "kind": "allow_once", "label": "1 saat izin ver"},
                    {"id": "allow_always", "kind": "allow_always", "label": "Her zaman izin ver"},
                    {"id": "reject", "kind": "reject_once", "label": "Reddet"}]})
        };
        let show = |item: Value| -> Result<Value, String> {
            let js = format!(
                "const u = window.faLast, item = {item}; \
                 const order = u.order.includes(item.id) ? u.order : [...u.order, item.id]; \
                 window.dispatchEvent(new MessageEvent('message', \
                   {{ data: {{ ...u, full: false, order, items: [item] }} }})); \
                 const c = document.querySelector('#log > [data-id=\"reach-1\"] .perm'); \
                 return JSON.stringify(c ? {{ head: c.querySelector('.head .sum').textContent, \
                   why: !!c.querySelector('.why'), io: c.querySelector('.io') ? c.querySelector('.io').textContent : '', \
                   buttons: [...c.querySelectorAll('.btns button')].map((b) => b.textContent), \
                   dec: (c.querySelector('.dec') || {{}}).textContent || '' }} : null);"
            );
            let got = r.call("island.eval", json!({ "js": js }))?;
            serde_json::from_str(got.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {got}"))
        };
        let open = show(card("open", ""))?;
        assert_eq!(
            open["head"], "Sohbet 1 bu sohbete mesaj göndermek istiyor.",
            "{open}"
        );
        assert_eq!(open["why"], false, "{open}");
        assert!(
            open["io"]
                .as_str()
                .unwrap_or("")
                .contains("Testleri koştur…"),
            "{open}"
        );
        assert_eq!(
            open["buttons"],
            json!(["1 saat izin verY", "Her zaman izin verA", "ReddetN"]),
            "{open}"
        );
        let closed = show(card("expired", "Reddedildi (cevap gelmedi)"))?;
        assert_eq!(closed["buttons"], json!([]), "{closed}");
        assert_eq!(
            closed["dec"], "Karar: Reddedildi (cevap gelmedi)",
            "{closed}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The hub's page of `chat` (its last 200 items) once `want` holds for it, within 20 s.
fn hub_page_until(
    rt: &tokio::runtime::Runtime,
    hub: &faustian_hub_client::HubClient,
    chat: &str,
    want: impl Fn(&Value) -> bool,
) -> Result<Value, String> {
    rt.block_on(async {
        let mut check = tokio::time::interval(Duration::from_millis(100));
        let mut last = Value::Null;
        let got = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                check.tick().await;
                let p = hub
                    .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
                    .await
                    .map_err(|e| format!("chat.page: {e}"))?;
                if want(&p) {
                    return Ok(p);
                }
                last = p;
            }
        })
        .await;
        got.unwrap_or_else(|_| Err(format!("not in time; {chat}'s page: {last}")))
    })
}

fn hub_items(p: &Value) -> Vec<Value> {
    p["items"].as_array().cloned().unwrap_or_default()
}

/// Waits for the answer of the stand-in in `chat` to `prompt`, sent to it (the chat idle again,
/// its echo there); that answer.
fn hub_turn_answer(
    rt: &tokio::runtime::Runtime,
    hub: &faustian_hub_client::HubClient,
    chat: &str,
    prompt: &str,
) -> Result<String, String> {
    let echo = format!("echo: {prompt}");
    let is =
        |i: &Value| i["kind"] == "agent" && i["text"].as_str().unwrap_or("").starts_with(&echo);
    let p = hub_page_until(rt, hub, chat, |p| {
        p["meta"]["state"] == "idle" && hub_items(p).iter().any(is)
    })?;
    Ok(hub_items(&p).iter().rev().find(|i| is(i)).unwrap()["text"]
        .as_str()
        .unwrap_or_default()
        .to_string())
}

/// An agent on a work of its own (`team`, in its own folder), started through the hub and not
/// shown; its chat's key once it has answered its first prompt.
fn team_agent(
    s: &Scratch,
    rt: &tokio::runtime::Runtime,
    hub: &faustian_hub_client::HubClient,
    account: &str,
) -> Result<String, String> {
    let folder = s.dir.path().join("team");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let started = rt
        .block_on(hub.call_raw(
            "agent.start",
            json!({"account": account, "folder": folder.display().to_string(),
                "prompt": "merhaba", "team": true}),
        ))
        .map_err(|e| format!("agent.start: {e}"))?;
    let a = started["chat"].as_str().unwrap_or_default().to_string();
    hub_page_until(rt, hub, &a, |p| {
        p["meta"]["state"] == "idle"
            && hub_items(p)
                .iter()
                .any(|i| i["kind"] == "agent" && i["text"] == "echo: merhaba")
    })?;
    Ok(a)
}

/// The reach card in the chat in front as it is drawn: its head, its buttons (their options)
/// and its decision line; null while there is none.
const REACH_CARD_JS: &str = "const c = document.querySelector('#log .perm'); \
    return JSON.stringify(c ? { head: c.querySelector('.head .sum').textContent, \
      options: [...c.querySelectorAll('.btns button')].map((b) => b.dataset.option), \
      dec: (c.querySelector('.dec') || {}).textContent || '' } : null);";

fn reach_card(r: &Run) -> Result<Value, String> {
    let got = r.call("island.eval", json!({ "js": REACH_CARD_JS }))?;
    serde_json::from_str(got.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {got}"))
}

/// The reach card in the chat in front once it is answered (its buttons gone, a decision
/// line under it), as [`reach_card`] gives it.
fn reach_card_decided(r: &Run) -> Result<Value, String> {
    let until = "const c = document.querySelector('#log .perm'); \
        return c && c.querySelector('.dec') && !c.querySelector('.btns button') || null;";
    if let Err(e) = r.call(
        "island.wait_for",
        json!({"selector": "#log", "until": until, "timeout_ms": 20000}),
    ) {
        return Err(format!("the card is not answered: {e}; {}", reach_card(r)?));
    }
    reach_card(r)
}

/// A real hub's reach card (g19yb1): an agent on its own work that would send a message to a
/// chat not on it asks there, on the chat's page. "1 saat izin ver" lets the message go; "Reddet"
/// in another chat keeps it from going, and the agent is told no.
#[test]
fn an_agent_reaching_a_chat_outside_its_work_is_let_or_refused_on_that_chats_card() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_REACH_ASK_SECONDS", "120")]);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let b = open_chat(&r)?;
        let hub = s.client(&rt);
        let a = team_agent(&s, &rt, &hub, &account)?;

        // A would send B a message: B, in front, asks with its card.
        let to_b = format!(
            "team-call send_message {}",
            json!({"chat": b, "text": "selam b"})
        );
        rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": to_b})))
            .map_err(|e| format!("chat.send: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm .btns button[data-option=allow_hour]",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no card in B: {e}"))?;
        let card = reach_card(&r)?;
        assert!(
            card["head"]
                .as_str()
                .unwrap_or("")
                .ends_with(" bu sohbete mesaj göndermek istiyor."),
            "{card}"
        );
        assert_eq!(
            card["options"],
            json!(["allow_hour", "allow_always", "reject"]),
            "{card}"
        );
        r.call(
            "island.click",
            json!({"selector": "#log .perm .btns button[data-option=allow_hour]"}),
        )?;
        // The message goes: B has it, from A.
        hub_page_until(&rt, &hub, &b, |p| {
            hub_items(p)
                .iter()
                .any(|i| i["kind"] == "user" && i["text"] == "selam b")
        })?;
        let answer = hub_turn_answer(&rt, &hub, &a, &to_b)?;
        assert!(!answer.contains("refused"), "{answer}");
        let card = reach_card_decided(&r)?;
        assert_eq!(card["dec"], "Karar: 1 saat izin ver", "{card}");

        // A would send C a message: "Reddet" keeps it from going.
        let c = open_chat(&r)?;
        let to_c = format!(
            "team-call send_message {}",
            json!({"chat": c, "text": "selam c"})
        );
        rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": to_c})))
            .map_err(|e| format!("chat.send: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm .btns button[data-option=reject]",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no card in C: {e}"))?;
        r.call(
            "island.click",
            json!({"selector": "#log .perm .btns button[data-option=reject]"}),
        )?;
        let answer = hub_turn_answer(&rt, &hub, &a, &to_c)?;
        assert!(answer.contains("refused: reach_denied: "), "{answer}");
        let p = hub_page_until(&rt, &hub, &c, |_| true)?;
        assert!(
            !hub_items(&p)
                .iter()
                .any(|i| i["kind"] == "user" && i["text"] == "selam c"),
            "nothing went to C: {p}"
        );
        let card = reach_card_decided(&r)?;
        assert_eq!(card["dec"], "Karar: Reddet", "{card}");
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings with a real hub (g19yb1): opened with Faustian > "Ayarlar…" (⌘,), beside the
/// rail, with one section, "Ajanlar ve hesaplar", and in it
/// "Ajanlar arası erişim". A pair a card let "Her zaman" is in their list by the chats' names; a
/// choice changes the hub's setting; "Kaldır" takes the pair away, and the page says it will be
/// asked again. A picture goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_settings_change_whom_agents_may_reach_and_remove_a_pair_always_allowed() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_REACH_ASK_SECONDS", "120")]);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let b = open_chat(&r)?;
        let hub = s.client(&rt);
        let a = team_agent(&s, &rt, &hub, &account)?;
        // A would send B a message; B's card lets it "Her zaman".
        let to_b = format!(
            "team-call send_message {}",
            json!({"chat": b, "text": "selam b"})
        );
        rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": to_b})))
            .map_err(|e| format!("chat.send: {e}"))?;
        let always = "#log .perm .btns button[data-option=allow_always]";
        r.call(
            "island.wait_for",
            json!({"selector": always, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no card in B: {e}"))?;
        r.call("island.click", json!({ "selector": always }))?;
        let answer = hub_turn_answer(&rt, &hub, &a, &to_b)?;
        assert!(!answer.contains("refused"), "{answer}");
        let reach = || {
            rt.block_on(hub.call_raw("reach.get", json!({})))
                .map_err(|e| format!("reach.get: {e}"))
        };
        let had = reach()?;
        assert_eq!(had["always"].as_array().map_or(0, Vec::len), 1, "{had}");
        let name = |chat: &str| {
            had["chats"]
                .as_array()
                .and_then(|c| c.iter().find(|x| x["chat"] == chat))
                .and_then(|x| x["nickname"].as_str())
                .map(str::to_string)
                .ok_or(format!("no name for {chat}: {had}"))
        };
        let (name_a, name_b) = (name(&a)?, name(&b)?);

        // Faustian > "Ayarlar…" (⌘,): the settings beside the rail.
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let wait = |selector: &str, text: Option<&str>| {
            let mut w = json!({"island": "shell", "selector": selector, "timeout_ms": 20000});
            if let Some(t) = text {
                w["text"] = json!(t);
            }
            r.call("island.wait_for", w).map_err(|e| {
                let page = r
                    .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-sx'); return f ? f.innerText : document.querySelector('#root').className;"}))
                    .unwrap_or_default();
                format!("{selector} {text:?}: {e}; the view: {page}")
            })
        };
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        wait("#root .ajan.fa-sxpage .fa-sx .fa-sx-pair", None)?;
        let seen = shell(
            "const f = document.querySelector('#root .fa-sx'); \
             return {title: f.querySelector('.fa-sx-bar h1').textContent, \
               nav: [...f.querySelectorAll('.fa-sx-nav button')].map(b => [b.textContent, b.getAttribute('aria-current')]), \
               sets: [...f.querySelectorAll('.fa-sx-set > .nm')].map(n => n.textContent), \
               options: [...f.querySelectorAll('.fa-sx-opt')].map(o => [o.querySelector('input').value, o.querySelector('.nm').textContent, o.querySelector('input').checked]), \
               pairs: [...f.querySelectorAll('.fa-sx-pair')].map(p => [p.dataset.pair, p.querySelector('.ell').textContent, p.querySelector('button').textContent])};",
        )?;
        assert_eq!(seen["title"], "Ayarlar", "{seen}");
        assert_eq!(
            seen["nav"],
            json!([
                ["Görünüm", null],
                ["Ajanlar ve hesaplar", "page"],
                ["MCP sunucuları", null],
                ["MCP istemcileri", null]
            ]),
            "{seen}"
        );
        assert_eq!(
            seen["sets"],
            json!(["Hesap başına varsayılan model", "Ajanlar arası erişim"]),
            "{seen}"
        );
        let options = seen["options"].as_array().cloned().unwrap_or_default();
        let names: Vec<_> = options
            .iter()
            .map(|o| [o[0].clone(), o[1].clone()])
            .collect();
        assert_eq!(
            json!(names),
            json!([
                ["ask", "Her seferinde sor"],
                ["linked", "Yalnız aynı işteki ajanlar"],
                ["all", "Tüm ajanlar"]
            ]),
            "{seen}"
        );
        let now: Vec<_> = options
            .iter()
            .filter(|o| o[2] == true)
            .map(|o| o[0].clone())
            .collect();
        assert_eq!(
            json!(now),
            json!([had["reach"]]),
            "the hub's setting is chosen: {seen}"
        );
        let pair = had["always"][0].clone();
        let shown = |c: &Value| {
            if c == &json!(a) {
                name_a.clone()
            } else {
                name_b.clone()
            }
        };
        assert_eq!(
            seen["pairs"],
            json!([[
                format!(
                    "{} {}",
                    pair[0].as_str().unwrap_or(""),
                    pair[1].as_str().unwrap_or("")
                ),
                format!("{} ↔ {}", shown(&pair[0]), shown(&pair[1])),
                "Kaldır"
            ]]),
            "{seen}"
        );

        // A choice changes the hub's setting.
        let to = if had["reach"] == "all" { "ask" } else { "all" };
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("#root .fa-sx input[value={to}]")}),
        )?;
        wait(
            &format!("#root .fa-sx .fa-sx-opt.on input[value={to}]:not(:disabled)"),
            None,
        )?;
        assert_eq!(reach()?["reach"], to);
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("settings-reach.png")}),
            )?;
        }

        // "Kaldır": the pair goes, in the hub and on the page, which says it is asked again.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .fa-sx .fa-sx-pair button"}),
        )?;
        wait(
            "#root .fa-sx .fa-sx-said",
            Some("Kaldırıldı; bu iki sohbet arasında bir daha sorulur."),
        )?;
        wait(
            "#root .fa-sx .fa-sx-none",
            Some(
                "Henüz yok. Bir kartta \"Her zaman izin ver\" dersen o iki sohbet burada görünür.",
            ),
        )?;
        let after = reach()?;
        assert_eq!(
            (&after["reach"], &after["always"]),
            (&json!(to), &json!([])),
            "{after}"
        );
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings' "Hesap başına varsayılan model" with a real hub (g19yb1): the account whose agent
/// ran offers the models it said; a pick is written to the account's card (`accounts.update`),
/// the page says so, and a new chat of that account that asks for no model starts on it. "Aracın
/// varsayılanı" takes it away. A picture goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_settings_pick_the_model_an_accounts_new_chats_start_on() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        // A chat of the account: its agent says which models it offers (the hub has them once
        // its session is open; the settings read the accounts when they open).
        let first = open_chat(&r)?;
        let hub = s.client(&rt);
        hub_page_until(&rt, &hub, &first, |p| {
            p["meta"]["options"].as_array().is_some_and(|o| {
                o.iter().any(|x| {
                    x["choices"]
                        .as_array()
                        .is_some_and(|c| c.iter().any(|c| c["value"] == "haiku"))
                })
            })
        })?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let wait = |selector: &str, text: Option<&str>| {
            let mut w = json!({"island": "shell", "selector": selector, "timeout_ms": 20000});
            if let Some(t) = text {
                w["text"] = json!(t);
            }
            r.call("island.wait_for", w).map_err(|e| {
                let page = r
                    .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-sx'); return f ? f.innerText : document.querySelector('#root').className;"}))
                    .unwrap_or_default();
                format!("{selector} {text:?}: {e}; the view: {page}")
            })
        };
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        let row = format!("#root .fa-sx .fa-sx-models tr[data-account=\"{account}\"]");
        wait(&format!("{row} select option[value=haiku]"), None)?;
        let offered = shell(&format!(
            "const s = document.querySelector('{} select'); \
             return [...s.options].map(o => [o.value, o.textContent, o.selected]);",
            row.replace('"', "\\\"")
        ))?;
        assert_eq!(
            offered[0],
            json!(["", "Aracın varsayılanı", true]),
            "{offered}"
        );
        assert!(
            offered
                .as_array()
                .unwrap()
                .iter()
                .any(|o| o[0] == "haiku" && o[2] == false),
            "{offered}"
        );

        // A pick: written to the card, said on the page.
        let pick = |value: &str| {
            shell(&format!(
                "const s = document.querySelector('{} select'); s.value = '{value}'; \
                 s.dispatchEvent(new Event('change')); return true;",
                row.replace('"', "\\\"")
            ))
        };
        pick("haiku")?;
        wait(
            "#root .fa-sx .fa-sx-models .fa-sx-said",
            Some("ile başlar."),
        )?;
        let card = || -> Result<Value, String> {
            let list = rt
                .block_on(hub.call_raw("accounts.list", json!({})))
                .map_err(|e| format!("accounts.list: {e}"))?;
            list["accounts"]
                .as_array()
                .and_then(|a| a.iter().find(|x| x["id"] == account.as_str()))
                .cloned()
                .ok_or(format!("no {account}: {list}"))
        };
        assert_eq!(card()?["defaultModel"], "haiku");
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("settings-models.png")}),
            )?;
        }

        // A new chat of the account that asks for no model starts on it.
        let folder = s.dir.path().join("models");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let started = rt
            .block_on(hub.call_raw(
                "agent.start",
                json!({"account": account, "folder": folder.display().to_string(),
                    "prompt": "options?"}),
            ))
            .map_err(|e| format!("agent.start: {e}"))?;
        let chat = started["chat"].as_str().unwrap_or_default().to_string();
        let page = hub_page_until(&rt, &hub, &chat, |p| {
            hub_items(p).iter().any(|i| i["kind"] == "agent")
        })?;
        let said: Vec<_> = hub_items(&page)
            .iter()
            .filter(|i| i["kind"] == "agent")
            .map(|i| i["text"].clone())
            .collect();
        assert_eq!(
            said,
            [json!("echo: options? [mode=default model=haiku]")],
            "{page}"
        );

        // "Aracın varsayılanı": taken away.
        pick("")?;
        wait(
            "#root .fa-sx .fa-sx-models .fa-sx-said",
            Some("aracın varsayılanıyla başlar."),
        )?;
        assert_eq!(card()?.get("defaultModel"), None);
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings' "Ajanlar ajan başlatabilsin" with a real hub (g19yb1): on, as v2; off, the hub
/// keeps it (`reach.set {mayStart: false}`) and a team agent's `start_agent` is refused
/// `team_start_off`; on again, it is let. A picture goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_settings_switch_keeps_agents_from_starting_agents() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        open_chat(&r)?;
        let hub = s.client(&rt);
        let a = team_agent(&s, &rt, &hub, &account)?;
        let wait = |selector: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let page = r
                    .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-sx'); return f ? f.innerText : document.querySelector('#root').className;"}))
                    .unwrap_or_default();
                format!("{selector}: {e}; the view: {page}")
            })
        };
        let switch = "#root .fa-sx .fa-sx-start button[role=switch]";
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        wait(&format!("{switch}[aria-checked=true]:not(:disabled)"))?;
        let mut n = 0;
        let mut try_start = |what: &str| -> Result<String, String> {
            n += 1;
            let ask = format!(
                "team-call start_agent {}",
                json!({"account": "claude", "folder": ".", "prompt": format!("{what} {n}")})
            );
            rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": ask})))
                .map_err(|e| format!("chat.send: {e}"))?;
            hub_turn_answer(&rt, &hub, &a, &ask)
        };

        // Off: kept by the hub; an agent starts none.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": switch}),
        )?;
        wait(&format!("{switch}[aria-checked=false]:not(:disabled)"))?;
        let got = rt
            .block_on(hub.call_raw("reach.get", json!({})))
            .map_err(|e| format!("reach.get: {e}"))?;
        assert_eq!(got["mayStart"], false, "{got}");
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("settings-maystart.png")}),
            )?;
        }
        let answer = try_start("off")?;
        assert!(answer.contains("refused: team_start_off"), "{answer}");

        // On again: it starts.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": switch}),
        )?;
        wait(&format!("{switch}[aria-checked=true]:not(:disabled)"))?;
        let answer = try_start("on")?;
        assert!(!answer.contains("refused"), "{answer}");
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings' "Biten maddenin sohbeti kapansın" with a real hub (v2's
/// `faustian.projects.closeFinishedChats`): on until turned off, its words; turned off, the hub
/// keeps it (`limits.list` says 0), and a new hub (the first one ended as a crash would) has
/// it off too, as the switch shows when the settings open there; on again, 1. A picture goes
/// to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_settings_switch_keeps_finished_items_chats_open() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let switch = "#root .fa-sx .fa-sx-close button[role=switch]";
    let wait = |r: &Run, selector: &str| {
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": selector, "timeout_ms": 20000}),
        )
        .map_err(|e| {
            let page = r
                .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-sx'); return f ? f.innerText : document.querySelector('#root').className;"}))
                .unwrap_or_default();
            format!("{selector}: {e}; the view: {page}")
        })
    };
    let value = |hub: &faustian_hub_client::HubClient| -> Result<Value, String> {
        let got = rt
            .block_on(hub.call_raw("limits.list", json!({"key": "projects.closeFinishedChats"})))
            .map_err(|e| format!("limits.list: {e}"))?;
        Ok(got["limits"][0]["parts"][0]["value"].clone())
    };

    let mut first = Run::start(&s, &drv);
    let mut hub_pid = None;
    let steps = (|| {
        first.event("hub_ready", 0)?;
        first.call("menu.run", json!({"name": "Ayarlar…"}))?;
        wait(
            &first,
            &format!("{switch}[aria-checked=true]:not(:disabled)"),
        )?;
        let words = first.call(
            "island.eval",
            json!({"island": "shell", "js": "const g = document.querySelector('#root .fa-sx .fa-sx-projects'); return [g.querySelector('h3').textContent, g.querySelector('.nm').textContent, g.querySelector('.hl').textContent, g.querySelector('.fa-sx-now').textContent];"}),
        )?;
        assert_eq!(
            words,
            json!([
                "Projeler",
                "Biten maddenin sohbeti kapansın",
                "Madde incelemeye ya da bitti durumuna geçince, son turu bitmiş ve senden bir şey beklemeyen sohbeti kapanır; konuşma saklanır. Senin kendi sohbetlerin hiç kapanmaz.",
                "Açık"
            ])
        );
        let hub = s.client(&rt);
        assert_eq!(value(&hub)?, json!(1), "on until turned off");
        first.call(
            "island.click",
            json!({"island": "shell", "selector": switch}),
        )?;
        wait(
            &first,
            &format!("{switch}[aria-checked=false]:not(:disabled)"),
        )?;
        assert_eq!(value(&hub)?, json!(0), "the hub keeps it");
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            first.call(
                "island.eval",
                json!({"island": "shell", "js": "document.querySelector('#root .fa-sx-projects').scrollIntoView({block: 'end'}); return true;"}),
            )?;
            first.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("settings-closefinished.png")}),
            )?;
        }
        hub_pid = Some(s.hub_pid().ok_or("no hub")?);
        Ok(())
    })();
    // The app and its hub end at once, as a crash would: the next hub reads what was kept.
    let _ = first.app.kill();
    let _ = first.app.wait();
    steps.unwrap_or_else(|e: String| panic!("{e}"));
    let pid = hub_pid.unwrap();
    assert!(Scratch::kill(pid) && ends_within(pid, Duration::from_secs(10)));

    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        assert_ne!(s.hub_pid(), Some(pid), "a new hub");
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        wait(&r, &format!("{switch}[aria-checked=false]:not(:disabled)"))?;
        let hub = s.client(&rt);
        assert_eq!(value(&hub)?, json!(0), "kept by the new hub");
        r.call(
            "island.click",
            json!({"island": "shell", "selector": switch}),
        )?;
        wait(&r, &format!("{switch}[aria-checked=true]:not(:disabled)"))?;
        assert_eq!(value(&hub)?, json!(1));
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings' "Ajanlar proje açabilsin" with a real hub (v2's
/// `faustian.projects.agentsMayCreate`): off until the user turns it on, and while it is off a
/// team agent's `create_project` is refused `project_create_off`; on, the hub keeps it
/// (`reach.set {mayCreateProjects: true}`) and the agent makes a project in a folder inside its
/// own, but not in one outside it (`project_create_outside`); off again, refused again. A picture
/// goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_settings_switch_lets_agents_create_projects() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        open_chat(&r)?;
        let hub = s.client(&rt);
        let a = team_agent(&s, &rt, &hub, &account)?;
        let inside = s.dir.path().join("team/inner");
        let outside = s.dir.path().join("elsewhere");
        for d in [&inside, &outside] {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let wait = |selector: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let page = r
                    .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-sx'); return f ? f.innerText : document.querySelector('#root').className;"}))
                    .unwrap_or_default();
                format!("{selector}: {e}; the view: {page}")
            })
        };
        let switch = "#root .fa-sx .fa-sx-create button[role=switch]";
        let mut n = 0;
        let mut create = |folder: &std::path::Path| -> Result<String, String> {
            n += 1;
            let ask = format!(
                "team-call create_project {}",
                json!({"folder": folder.display().to_string(), "title": format!("İş {n}")})
            );
            rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": ask})))
                .map_err(|e| format!("chat.send: {e}"))?;
            hub_turn_answer(&rt, &hub, &a, &ask)
        };
        let refused = |answer: &str, code: &str| {
            answer.contains(&format!("[team create_project refused: {code}: "))
        };

        // Off until turned on: its words, and an agent makes none.
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        wait(&format!("{switch}[aria-checked=false]:not(:disabled)"))?;
        let words = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const g = document.querySelector('#root .fa-sx .fa-sx-create'); return [g.querySelector('.nm').textContent, g.querySelector('.hl').textContent, g.querySelector('.fa-sx-now').textContent];"}),
        )?;
        assert_eq!(
            words,
            json!([
                "Ajanlar proje açabilsin",
                "Yalnız var olan bir klasörde: kendi klasöründe, onun içindeki bir klasörde ya da ulaşabildiği bir sohbetin klasöründe",
                "Kapalı"
            ])
        );
        let answer = create(&inside)?;
        assert!(refused(&answer, "project_create_off"), "{answer}");

        // On: kept by the hub; a folder inside its own, yes; one outside it, no.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": switch}),
        )?;
        wait(&format!("{switch}[aria-checked=true]:not(:disabled)"))?;
        let got = rt
            .block_on(hub.call_raw("reach.get", json!({})))
            .map_err(|e| format!("reach.get: {e}"))?;
        assert_eq!(
            (&got["mayCreateProjects"], &got["mayStart"]),
            (&json!(true), &json!(true)),
            "{got}"
        );
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("settings-maycreate.png")}),
            )?;
        }
        let answer = create(&inside)?;
        assert!(
            answer.contains("[team create_project: ") && !answer.contains("refused"),
            "{answer}"
        );
        assert!(inside.join(".faustian/project/project.json").is_file());
        let answer = create(&outside)?;
        assert!(refused(&answer, "project_create_outside"), "{answer}");
        assert!(!outside.join(".faustian").exists());

        // Off again: refused again. The project made is told over the page's foot, over the
        // switch: closed first, as a user would.
        wait("body > .fa-made .fa-made-close")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "body > .fa-made .fa-made-close"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('body > .fa-made') ? null : true;"}),
        )
        .map_err(|e| format!("the notice stays after Kapat: {e}"))?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": switch}),
        )?;
        wait(&format!("{switch}[aria-checked=false]:not(:disabled)"))?;
        let other = s.dir.path().join("team/second");
        std::fs::create_dir_all(&other).map_err(|e| e.to_string())?;
        let answer = create(&other)?;
        assert!(refused(&answer, "project_create_off"), "{answer}");
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings' "Ajanlar proje açabilsin" turned on (only the app may), then the chats shown.
fn agents_may_make_projects(r: &Run) -> Result<(), String> {
    let switch = "#root .fa-sx .fa-sx-create button[role=switch]";
    r.call("menu.run", json!({"name": "Ayarlar…"}))?;
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": format!("{switch}[aria-checked=false]:not(:disabled)"),
            "timeout_ms": 20000}),
    )?;
    r.call(
        "island.click",
        json!({"island": "shell", "selector": switch}),
    )?;
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": format!("{switch}[aria-checked=true]:not(:disabled)"),
            "timeout_ms": 20000}),
    )?;
    go_to(r, "chat").map(drop)
}

/// The stub agent `a` makes a project (its `create_project`, in its own words) in `folder`,
/// made first; the project's id.
fn agent_makes_project(
    rt: &tokio::runtime::Runtime,
    hub: &faustian_hub_client::HubClient,
    a: &str,
    folder: &std::path::Path,
    title: &str,
    personal: bool,
) -> Result<String, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let ask = format!(
        "team-call create_project {}",
        json!({"folder": folder.display().to_string(), "title": title, "personal": personal})
    );
    rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": ask})))
        .map_err(|e| format!("chat.send: {e}"))?;
    let answer = hub_turn_answer(rt, hub, a, &ask)?;
    assert!(
        answer.contains("[team create_project: ") && !answer.contains("refused"),
        "{answer}"
    );
    let key = "[team create_project: ";
    let at = answer.find(key).unwrap() + key.len();
    let made: Value = serde_json::Deserializer::from_str(&answer[at..])
        .into_iter::<Value>()
        .next()
        .and_then(Result::ok)
        .unwrap_or_default();
    let id = made["id"].as_str().unwrap_or_default().to_string();
    assert!(!id.is_empty(), "{answer}");
    Ok(id)
}

/// A project an agent made, told as v2 tells it (`projects.created`, with the settings'
/// "Ajanlar proje açabilsin" on): "{agent}, {folder} klasöründe {title} projesini oluşturdu."
/// at the page's foot, on any page, with "Aç", "Sil" and "Kapat". "Kapat" takes one away and
/// nothing else; "Aç" shows the projects view on the other, picked ("Sil":
/// `a_made_projects_delete_asks_first_and_deletes_only_its_own_files`). (None for a project
/// the user makes: the hub sends no event then, `faustiand/tests/agent_projects.rs`.) A picture
/// goes to `FAUSTIAN_LOOK_DIR` when it is set (`projects-made-notice.png`).
#[test]
fn a_project_an_agent_made_is_told_with_open_and_close() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        open_chat(&r)?;
        let hub = s.client(&rt);
        agents_may_make_projects(&r)?;
        let a = team_agent(&s, &rt, &hub, &account)?;
        let listed = rt
            .block_on(hub.call_raw("chats.list", json!({})))
            .map_err(|e| format!("chats.list: {e}"))?;
        let nickname = listed
            .as_array()
            .and_then(|l| l.iter().find(|c| c["key"] == json!(a)))
            .and_then(|c| c["nickname"].as_str())
            .unwrap_or_default()
            .to_string();
        assert!(!nickname.is_empty(), "{listed}");
        let create = |folder: &std::path::Path, title: &str| {
            agent_makes_project(&rt, &hub, &a, folder, title, false)
        };
        // Each part joined on its own: "team/birinci" is said as `…\team/birinci` on Windows,
        // and the hub's notice has `…\team\birinci`.
        let first_dir = s.dir.path().join("team").join("birinci");
        let second_dir = s.dir.path().join("team").join("ikinci");
        // What the page did between the notices being drawn and read (told when they were not
        // clear at once): its size and state changes, and where the chat's place was at each.
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "window.__madeSeen = []; \
                const at = (e) => { const s = document.querySelector('#root .ajan .slot'); \
                  const r = s && s.getBoundingClientRect(); \
                  if (__madeSeen.length < 40) __madeSeen.push([e, Math.round(performance.now()), innerWidth, \
                    r ? [Math.round(r.left), Math.round(r.right)] : null]); }; \
                addEventListener('resize', () => at('resize')); \
                addEventListener('faustian-state', () => at('state')); return true;"}),
        )?;
        let first = create(&first_dir, "Birinci iş")?;
        let second = create(&second_dir, "İkinci iş")?;
        assert!(!first.is_empty() && !second.is_empty() && first != second);

        // Both told, in the order made, in v2's words, on the chats' view.
        let notice = |id: &str| format!("body > .fa-made .fa-made-it[data-project=\"{id}\"]");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": notice(&second), "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no notice of the project made: {e}"))?;
        let said = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return [...document.querySelectorAll('body > .fa-made .fa-made-it')].map(n => [n.dataset.project, n.querySelector('.fa-made-said').textContent, [...n.querySelectorAll('button')].map(b => b.textContent)]);"}),
        )?;
        let folder = |d: &std::path::Path| {
            std::fs::canonicalize(d)
                .unwrap_or_else(|_| d.to_path_buf())
                .display()
                .to_string()
        };
        let words = |d: &std::path::Path, title: &str| {
            [
                format!(
                    "{nickname}, {} klasöründe {title} projesini oluşturdu.",
                    d.display()
                ),
                format!(
                    "{nickname}, {} klasöründe {title} projesini oluşturdu.",
                    folder(d)
                ),
            ]
        };
        let rows = said.as_array().cloned().unwrap_or_default();
        assert_eq!(rows.len(), 2, "{said}");
        for (row, (id, d, title)) in rows.iter().zip([
            (&first, &first_dir, "Birinci iş"),
            (&second, &second_dir, "İkinci iş"),
        ]) {
            assert_eq!(row[0], json!(id), "{said}");
            let text = row[1].as_str().unwrap_or_default();
            assert!(words(d, title).iter().any(|w| w == text), "{text}");
            assert_eq!(row[2], json!(["Aç", "Sil", "Kapat"]), "{said}");
        }
        // Out of the chat's place (the chat lies over the page there): right of it where there
        // is room for it (240 px and a margin), else left of it, over the rail (a window as
        // small as a macos-15 runner's screen gives, 1024 wide).
        // And drawn as wide as their style says: macOS 15's WebKit kept a hidden page's box at
        // its old width, its style set (made.js `fit` lays a changed place out at once).
        const CLEAR: &str = "const b = document.querySelector('body > .fa-made'); \
            const n = b.getBoundingClientRect(); \
            const s = document.querySelector('#root .ajan .slot').getBoundingClientRect(); \
            const right = innerWidth - s.right - 24 >= 240; \
            const w = parseFloat(b.style.width); \
            return [right ? n.left >= s.right : n.right <= s.left, n.left >= 0 && n.right <= innerWidth, \
              n.width >= (right ? 240 : 200), !(w > 0) || Math.abs(n.width - w) <= 1];";
        // A short wait: the notices fit themselves again when the page's state or size changes
        // (made.js `fit`), and on a slow page the chat's place may be laid out just after they
        // were drawn.
        let clear = || -> Result<(), String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body > .fa-made",
                    "until": format!("return JSON.stringify((() => {{ {CLEAR} }})()) === '[true,true,true,true]' || null;"),
                    "timeout_ms": 2000}),
            )
            .map(drop)
            .map_err(|e| {
                let seen = r.call("island.eval", json!({"island": "shell", "js": CLEAR}));
                format!("the notices over the chat: {seen:?}: {e}")
            })
        };
        const PLACES: &str = "const b = document.querySelector('body > .fa-made'); \
            const s = document.querySelector('#root .ajan .slot'); \
            const f = (e) => { const r = e.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.right)]; }; \
            return {t: Math.round(performance.now()), width: innerWidth, chat: f(s), notices: f(b), \
              style: [b.style.left, b.style.right, b.style.width], seen: window.__madeSeen};";
        let at_once = r.call("island.eval", json!({"island": "shell", "js": CLEAR}))?;
        if at_once != json!([true, true, true, true]) {
            let first = r.call("island.eval", json!({"island": "shell", "js": PLACES}));
            let waited = clear();
            let then = r.call("island.eval", json!({"island": "shell", "js": PLACES}));
            eprintln!(
                "the notices were not clear of the chat at once: {at_once} {first:?}; then {then:?}"
            );
            waited?;
        }
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("projects-made-notice.png")}),
            )?;
        }

        // "Kapat": that one goes; the view stays the chats'.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{} .fa-made-close", notice(&second))}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("return document.querySelector({}) ? null : true;", json!(notice(&second)))}),
        )
        .map_err(|e| format!("the closed notice stays: {e}"))?;
        let left = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return [document.querySelectorAll('body > .fa-made .fa-made-it').length, !!document.querySelector('#root .ajan.fa-pjpage')];"}),
        )?;
        assert_eq!(left, json!([1, false]));

        // "Aç": the projects view on it (picked; only its goal yet: "0 madde"); the notice goes.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{} .fa-made-open", notice(&first))}),
        )?;
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{pj} .fa-pj-bar .meta"),
                "text": "Birinci iş · 0 madde", "timeout_ms": 20000}),
        )
        .map_err(|e| {
            let page = r
                .call("island.eval", json!({"island": "shell", "js": "const p = document.querySelector('#root .fa-pj'); return p ? p.innerText.slice(0, 400) : document.querySelector('#root').className;"}))
                .unwrap_or_default();
            format!("the project made was not shown: {e}; the view: {page}")
        })?;
        let picked = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("return document.querySelector('{pj} .fa-pj-pick').value;")}),
        )?;
        assert_eq!(picked, json!(first));
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('body > .fa-made') ? null : true;"}),
        )
        .map_err(|e| format!("the opened notice stays: {e}"))?;
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A made project's "Sil", as v2's: asked first ("{title} projesi silinsin mi?", what goes from
/// where and what stays; the safe answer has the focus, and the chat, which would lie over the
/// question, is away while it is asked). "Vazgeç": nothing goes. "Projeyi Sil": the hub deletes
/// only the project's own files, its notice goes. In a folder: its `.faustian/project` (the
/// `.faustian` around it stays while something else is in it, goes when not) and its runtime
/// folder in the home; the folder and its other files stay. A personal one: its folder in the
/// home; the folder it is for gets none and stays. A picture of the question goes to
/// `FAUSTIAN_LOOK_DIR` when it is set (`projects-made-delete-ask.png`).
#[test]
fn a_made_projects_delete_asks_first_and_deletes_only_its_own_files() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        open_chat(&r)?;
        let hub = s.client(&rt);
        agents_may_make_projects(&r)?;
        let a = team_agent(&s, &rt, &hub, &account)?;
        let team = s.dir.path().join("team");
        let (kept, alone, mine) = (
            team.join("birinci"),
            team.join("ikinci"),
            team.join("kendi"),
        );
        for d in [&kept, &alone, &mine] {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            std::fs::write(d.join("notes.txt"), "kept").map_err(|e| e.to_string())?;
        }
        // Something else of Faustian's beside the project: its `.faustian` stays.
        std::fs::create_dir_all(kept.join(".faustian/attachments")).map_err(|e| e.to_string())?;
        std::fs::write(kept.join(".faustian/attachments/a.txt"), "kept")
            .map_err(|e| e.to_string())?;
        let first = agent_makes_project(&rt, &hub, &a, &kept, "Birinci iş", false)?;
        let second = agent_makes_project(&rt, &hub, &a, &alone, "İkinci iş", false)?;
        let third = agent_makes_project(&rt, &hub, &a, &mine, "Kendi işim", true)?;
        let runtime = |id: &str| s.user().join(".faustian/projects").join(id);
        for d in [&kept, &alone] {
            assert!(
                d.join(".faustian/project/project.json").is_file(),
                "{}",
                d.display()
            );
        }
        assert!(
            !mine.join(".faustian").exists(),
            "a personal project's are in the home"
        );
        for id in [&first, &second, &third] {
            assert!(runtime(id).is_dir(), "{id}");
        }

        let notice = |id: &str| format!("body > .fa-made .fa-made-it[data-project=\"{id}\"]");
        // Each told, with where its files are known (for the question).
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("const m = window.faustianShell.made(); \
                    return [{}].every(id => m.some(x => x.project === id && x.dir)) || null;",
                    [&first, &second, &third].map(|i| json!(i).to_string()).join(","))}),
        )
        .map_err(|e| format!("not told with where its files are: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": notice(&third), "timeout_ms": 20000}),
        )?;
        let dirs = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return Object.fromEntries(window.faustianShell.made().map(m => [m.project, m.dir]));"}),
        )?;
        let canon = |p: std::path::PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
        let dir_of = |id: &str| {
            canon(std::path::PathBuf::from(
                dirs[id].as_str().unwrap_or_default(),
            ))
        };
        assert_eq!(
            dir_of(&first),
            canon(kept.join(".faustian/project")),
            "{dirs}"
        );
        assert_eq!(dir_of(&third), canon(runtime(&third)), "{dirs}");

        // "Sil": asked first; the chat away while it is.
        let ask = "body > .st-scrim .st-dialog[role=alertdialog]";
        let press_delete = |id: &str| -> Result<u64, String> {
            let at = r.seq()?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("{} .fa-made-delete", notice(id))}),
            )?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ask, "timeout_ms": 20000}),
            )?;
            Ok(at)
        };
        let at = press_delete(&first)?;
        let said = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("const d = document.querySelector('{ask}'); \
                return [d.querySelector('.st-d-title').textContent, d.querySelector('.st-d-text').textContent, \
                [...d.querySelectorAll('.st-d-acts button')].map(b => b.textContent), \
                document.activeElement && document.activeElement.textContent];")}),
        )?;
        let text = said[1].as_str().unwrap_or_default();
        assert_eq!(said[0], "Birinci iş projesi silinsin mi?", "{said}");
        assert!(
            text.starts_with("İşleri ve kayıtları ")
                && text.ends_with(
                    " içinden silinir. Klasörün kendisi ve içindeki diğer dosyalar kalır."
                )
                && text.contains(".faustian"),
            "{said}"
        );
        assert_eq!(said[2], json!(["Vazgeç", "Projeyi Sil"]), "{said}");
        assert_eq!(said[3], "Vazgeç", "the safe answer has the focus: {said}");
        let hidden = r.call(
            "wait_for",
            json!({"cond": {"event": "chat_slot", "after": at}, "timeout_ms": 20000}),
        )?;
        assert_eq!(
            hidden["event"]["data"]["slot"],
            Value::Null,
            "the chat over the question: {hidden}"
        );
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("projects-made-delete-ask.png")}),
            )?;
        }

        // "Vazgeç": nothing goes; the notice and the chat are back.
        let back = r.seq()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{ask} .st-d-acts button:first-child")}),
        )?;
        slot_back(&r, back)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": notice(&first), "timeout_ms": 20000,
                "until": "return document.querySelector('body > .st-scrim') ? null : true;"}),
        )?;
        assert!(kept.join(".faustian/project/project.json").is_file());
        assert!(runtime(&first).is_dir());

        // "Projeyi Sil", each: its notice goes once the hub deleted it.
        let delete = |id: &str| -> Result<(), String> {
            press_delete(id)?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("{ask} .st-d-acts button.danger")}),
            )?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector({}) ? null : true;", json!(notice(id)))}),
            )
            .map_err(|e| format!("{id}'s notice stays: {e}"))?;
            Ok(())
        };
        delete(&first)?;
        assert!(!kept.join(".faustian/project").exists());
        assert!(
            kept.join(".faustian/attachments/a.txt").is_file(),
            "the rest of .faustian stays"
        );
        assert!(!runtime(&first).exists());
        delete(&second)?;
        assert!(
            !alone.join(".faustian").exists(),
            "a .faustian it alone was in goes"
        );
        assert!(!runtime(&second).exists());
        delete(&third)?;
        assert!(!runtime(&third).exists());
        assert!(!mine.join(".faustian").exists());
        // The folders and their own files stay, every one.
        for d in [&kept, &alone, &mine] {
            assert_eq!(
                std::fs::read_to_string(d.join("notes.txt")).map_err(|e| e.to_string())?,
                "kept",
                "{}",
                d.display()
            );
        }
        let left = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return [!!document.querySelector('body > .fa-made'), !!document.querySelector('body > .st-scrim')];"}),
        )?;
        assert_eq!(left, json!([false, false]));
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects bar's "Projeyi kaldır" asks first (v2's "… projesi kaldırılsın mı?", its
/// "Dosyaları da sil" unticked, "Vazgeç" with the focus). Yes, unticked: the project is off
/// Faustian's list (the hub's `project.forget`) and its files stay where they are; ticked: its
/// `.faustian/project` is deleted too (`project.delete`) and the folder's own files stay. Each
/// is said under the bar in v2's words, the project gone from the page. A picture of the
/// question goes to `FAUSTIAN_LOOK_DIR` when it is set (`projects-remove-ask.png`).
#[test]
fn the_projects_view_takes_a_project_off_the_list_or_deletes_its_files() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    // A second project as the fixture's first: in a folder of its own with a file of its own,
    // another id and title, its runtime in the home.
    let other = s.dir.path().join("ikinci");
    common::copy_tree(&fixture.join("repo"), &other);
    std::fs::write(other.join("notes.txt"), "kept").unwrap();
    let json = other.join(".faustian/project/project.json");
    let text = std::fs::read_to_string(&json).unwrap();
    std::fs::write(
        &json,
        text.replace("\"fixt01\"", "\"fixt02\"")
            .replace("\"Örnek proje: v2 ile aynı okuma\"", "\"İkinci iş\""),
    )
    .unwrap();
    let second = "fixt02";
    let other_at = std::fs::canonicalize(&other).unwrap();
    let home = s.user().join(".faustian/projects");
    common::copy_tree(&home.join("fixt01"), &home.join(second));
    for (id, at) in [("fixt01", &work), (second, &other_at)] {
        let runtime = home.join(id).join("runtime.json");
        let text = std::fs::read_to_string(&runtime).unwrap();
        std::fs::write(
            &runtime,
            text.replace("@REPO@", &at.to_string_lossy().replace('\\', "\\\\")),
        )
        .unwrap();
    }
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        open_chat(&r)?;
        let hub = s.client(&rt);
        go_to(&r, "projects")?;
        let pick = "#root .ajan.fa-pjpage .fa-pj select.fa-pj-pick";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{pick} option[value=\"{second}\"]"),
                "timeout_ms": 20000}),
        )?;
        // The project `title` shown, its "Projeyi kaldır" there to press.
        let shown = |title: &str| -> Result<(), String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .fa-pj .fa-pj-remove:not(:disabled)",
                    "timeout_ms": 20000,
                    "until": format!("const b = document.querySelector('#root .fa-pj .fa-pj-remove'); \
                        return b && !b.disabled && b.getAttribute('aria-label') === {} || null;",
                        json!(format!("{title}: Projeyi kaldır")))}),
            )
            .map(drop)
            .map_err(|e| format!("{title} not shown: {e}"))
        };
        shown("Örnek proje: v2 ile aynı okuma")?;
        let listed = || -> Result<Vec<String>, String> {
            let all = rt
                .block_on(hub.call_raw("project.list", json!({})))
                .map_err(|e| format!("project.list: {e}"))?;
            Ok(all
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["id"].as_str().map(str::to_string))
                .collect())
        };
        assert!(listed()?.contains(&"fixt01".to_string()));

        // Asked first.
        let ask = "body > .st-scrim .st-dialog[role=alertdialog]";
        let press = || -> Result<(), String> {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": "#root .fa-pj .fa-pj-remove"}),
            )?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ask, "timeout_ms": 20000}),
            )
            .map(drop)
        };
        press()?;
        let said = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("const d = document.querySelector('{ask}'); \
                const c = d.querySelector('.st-d-check input'); \
                return [d.querySelector('.st-d-title').textContent, d.querySelector('.st-d-check').textContent, c.checked, \
                [...d.querySelectorAll('.st-d-acts button')].map(b => b.textContent), \
                document.activeElement && document.activeElement.textContent];")}),
        )?;
        assert_eq!(
            said[0], "Örnek proje: v2 ile aynı okuma projesi kaldırılsın mı?",
            "{said}"
        );
        assert!(
            said[1].as_str().is_some_and(
                |t| t.starts_with("Dosyaları da sil") && t.contains(".faustian/project")
            ),
            "{said}"
        );
        assert_eq!(said[2], false, "the box unticked: {said}");
        assert_eq!(said[3], json!(["Vazgeç", "Projeyi kaldır"]), "{said}");
        assert_eq!(said[4], "Vazgeç", "the safe answer has the focus: {said}");
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("projects-remove-ask.png")}),
            )?;
        }

        // Yes, unticked: off the list, its files where they were.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{ask} .st-d-acts button.danger")}),
        )?;
        let note = "#root .fa-pj .fa-pj-removed[role=status]";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": note, "timeout_ms": 20000,
                "text": "Örnek proje: v2 ile aynı okuma listeden kaldırıldı. Dosyaları yerinde; aynı klasörde yeni proje açarsan geri gelir."}),
        )
        .map_err(|e| format!("not said: {e}"))?;
        assert!(!listed()?.contains(&"fixt01".to_string()), "still listed");
        assert!(
            s.work().join(".faustian/project/project.json").is_file(),
            "its files stay"
        );
        assert!(s.work().join(".faustian/project/items/h7j8k9.md").is_file());

        // The other one shown now; yes, ticked: its project files go, the folder's own stay.
        shown("İkinci iş")?;
        let alone = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("return !document.querySelector('{pick}');")}),
        )?;
        assert_eq!(alone, true, "the picker with one project left");
        assert!(other.join(".faustian/project/project.json").is_file());
        press()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{ask} .st-d-check input")}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{ask} .st-d-acts button.danger")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": note, "timeout_ms": 20000,
                "text": "İkinci iş kaldırıldı ve iş dosyaları silindi. Klasördeki kod yerinde."}),
        )
        .map_err(|e| format!("not said: {e}"))?;
        assert!(
            !other.join(".faustian/project").exists(),
            "its project files are still there"
        );
        assert_eq!(
            std::fs::read_to_string(other.join("notes.txt")).map_err(|e| e.to_string())?,
            "kept"
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .fa-pj", "timeout_ms": 20000,
                "text": "Bu bilgisayarda proje yok"}),
        )
        .map_err(|e| format!("a project still drawn: {e}"))?;
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A real hub's reach card left unanswered closes on the chat's page with no buttons, saying
/// why; the agent is told no.
#[test]
fn a_reach_card_left_unanswered_is_drawn_closed_with_no_buttons() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_REACH_ASK_SECONDS", "1")]);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let b = open_chat(&r)?;
        let hub = s.client(&rt);
        let a = team_agent(&s, &rt, &hub, &account)?;
        let to_b = format!(
            "team-call send_message {}",
            json!({"chat": b, "text": "selam b"})
        );
        rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": to_b})))
            .map_err(|e| format!("chat.send: {e}"))?;
        let answer = hub_turn_answer(&rt, &hub, &a, &to_b)?;
        assert!(answer.contains("refused: reach_no_answer: "), "{answer}");
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm .dec", "text": "Reddedildi (cevap gelmedi)",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no closed card in B: {e}"))?;
        let card = reach_card(&r)?;
        assert_eq!(card["options"], json!([]), "{card}");
        assert_eq!(card["dec"], "Karar: Reddedildi (cevap gelmedi)", "{card}");
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Where the reach card in front is in its log: its top from the log's top, the log's scroll and
/// the log's height (a page laid out at another size has another one).
const CARD_PLACE_JS: &str = "const l = document.getElementById('log'); \
    const c = l.querySelector('.perm'); \
    return JSON.stringify([Math.round(c.getBoundingClientRect().top - l.getBoundingClientRect().top), \
      Math.round(l.scrollTop), l.clientHeight]);";

/// What sets the log's height: the page's height and what stands beside the log, each with its
/// height ("dock:122" and below it "composer:94", …), so a log of another height says why.
const LOG_ROOM_JS: &str = "const l = document.getElementById('log'); \
    const name = (e) => (e.id || e.tagName.toLowerCase()) + ':' + e.offsetHeight \
      + (getComputedStyle(e).display === 'none' ? '(none)' : ''); \
    const tree = (e, d) => d > 0 && e.children.length \
      ? name(e) + ' [' + [...e.children].map((c) => tree(c, d - 1)).join(', ') + ']' : name(e); \
    return 'page ' + innerHeight + ', ' + [...l.parentElement.children] \
      .filter((e) => e.tagName !== 'SCRIPT').map((e) => tree(e, e === l ? 0 : 3)).join(', ');";

/// The asking chat's name in a reach card's head ("Sohbet 2 bu sohbete mesaj göndermek istiyor.").
fn card_head_name(card: &Value) -> String {
    let head = card["head"].as_str().unwrap_or_default();
    head.strip_suffix(" bu sohbete mesaj göndermek istiyor.")
        .unwrap_or(head)
        .to_string()
}

/// A real hub's reach card says who asks with v2's "Sohbeti aç": the click shows the chat that
/// asks, so the user can look before answering. It neither answers the card nor closes it: back
/// in the chat, the card waits where it was.
#[test]
fn a_reach_cards_open_shows_the_chat_that_asks() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_REACH_ASK_SECONDS", "120")]);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    const OPEN: &str = "#log .perm .head button[data-act=\"openFrom\"]";
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let b = open_chat(&r)?;
        let hub = s.client(&rt);
        let before_a = r.seq()?;
        let a = team_agent(&s, &rt, &hub, &account)?;
        let to_b = format!(
            "team-call send_message {}",
            json!({"chat": b, "text": "selam b"})
        );
        rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": to_b})))
            .map_err(|e| format!("chat.send: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"selector": OPEN, "text": "Sohbeti aç", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no open button on B's card: {e}"))?;
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("reach-open.png")}),
            )?;
        }
        // A screen reader hears which chat it opens.
        let label = r.call(
            "island.eval",
            json!({"js": format!("return document.querySelector({}).getAttribute('aria-label');",
                json!(OPEN))}),
        )?;
        let asks = card_head_name(&reach_card(&r)?);
        assert_eq!(label, json!(format!("Sohbeti aç: {asks}")), "{label}");
        let b_name = list_until(&r, "showed B", "rows.some((r) => r[1])")?
            .into_iter()
            .find(|(_, shown)| *shown)
            .map(|(n, _)| n)
            .unwrap_or_default();
        // With A open, B's head says whom B may write to ("Konuşabilir: 1 ajan", team.js), in
        // its first row (s928ih; it was a row under it that moved the chat down by 34 px:
        // Windows, run 52520094965, 693 px then 659). It comes with the hub's list (its tick
        // makes B's peers again), not with the card, so B is measured once its head has the
        // chip (shown, or folded into "+N") and its page is of the place said last, as it is
        // when B comes back.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-team",
                "until": HEAD_CHIP_SHOWN_JS, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("B's head never said whom B may write to: {e}"))?;
        slot_back(&r, before_a)?;
        let card = reach_card(&r)?;
        let place = r.call("island.eval", json!({ "js": CARD_PLACE_JS }))?;
        let room = r.call("island.eval", json!({ "js": LOG_ROOM_JS }))?;
        let read = |p: &Value| {
            p.as_str()
                .and_then(|p| serde_json::from_str::<Vec<i64>>(p).ok())
                .filter(|p| p.len() == 3)
                .ok_or_else(|| format!("no card place: {p}"))
        };
        let (at, log_height) = {
            let p = read(&place)?;
            ([p[0], p[1]], p[2])
        };
        assert!(log_height > 0, "B's log has no height: {place}; {room}");
        let after = r.seq()?;
        r.call("island.click", json!({"selector": OPEN}))?;
        let shown = r.event("chat_ready", after)?;
        assert_eq!(shown["chat"], json!(a), "{shown}");
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            r.call(
                "island.wait_for",
                json!({"selector": "#log", "timeout_ms": 20000}),
            )?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join("reach-opened.png")}),
            )?;
        }
        // Opening it neither answers the card nor closes it: in B it still waits.
        let p = hub_page_until(&rt, &hub, &b, |_| true)?;
        assert!(
            hub_items(&p)
                .iter()
                .any(|i| i["code"] == "reach_ask" && i["state"] == "open"),
            "{p}"
        );
        // Back in B, the card waits where it was, its answers there. B comes back in a new web
        // view: in a window that is never shown (macOS 15), its page is laid out again for the
        // window's size at its first frame (drive.rs `resized`), or its log keeps no height.
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": format!(
                "[...document.querySelectorAll('#root .ajan .list .it')]\
                   .find((r) => r.querySelector('.nm').textContent === {}).click(); return true;",
                json!(b_name)
            )}),
        )?;
        let back = r.event("chat_ready", after)?;
        assert_eq!(back["chat"], json!(b), "{back}");
        r.call(
            "island.wait_for",
            json!({"selector": OPEN, "timeout_ms": 20000}),
        )?;
        assert_eq!(reach_card(&r)?, card);
        let again = r.call("island.eval", json!({ "js": CARD_PLACE_JS }))?;
        let room_again = r.call("island.eval", json!({ "js": LOG_ROOM_JS }))?;
        let p = read(&again)?;
        // Where the card is and how high the log is are told apart: a log of another height
        // (a page laid out for another size, or something beside the log of another height)
        // says what stood beside it each time.
        assert_eq!(
            [p[0], p[1]],
            at,
            "the card moved: top and scroll {at:?} then {:?}",
            [p[0], p[1]]
        );
        assert_eq!(
            p[2], log_height,
            "B's log changed height: {log_height} then {}; before: {room}; after: {room_again}",
            p[2]
        );
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Whether the chip `sel` (a selector in the shown chat's head) is shown, or folded into the
/// head's "+N" (team.js, s928ih): `island.wait_for`'s `until`.
const HEAD_CHIP_SHOWN_JS: &str = "const e = document.querySelector(sel); if (!e) return null; \
    const more = document.querySelector('#root .ajan .chead .fa-hc-more'); \
    return e.offsetHeight > 0 || (more && more.offsetHeight > 0) ? 'shown' : null;";

/// The shown chat's head: its height, its rows shown, the chips shown in it and what its name's
/// description says (null without one); a JSON string.
const HEAD_JS: &str = "const h = document.querySelector('#root .ajan .chead'); if (!h) return 'null'; \
    const n = h.querySelector('h1'); const d = n && n.getAttribute('aria-describedby'); \
    const said = d && document.getElementById(d); \
    return JSON.stringify({ height: h.offsetHeight, \
      rows: [...h.children].filter((r) => r.offsetHeight > 0).length, \
      chips: [...h.querySelectorAll('.chip')].filter((c) => c.offsetHeight > 0) \
        .map((c) => c.textContent.replace(/\\s+/g, ' ').trim()), \
      said: said ? said.textContent : null });";

/// How the shown chat's "Bağlam N%" is: "whole", "cut" (its words past its box), "folded"
/// (under the head's "+N") or "none".
const CONTEXT_CHIP_JS: &str = "const c = document.querySelector('#root .ajan .chead .chip.fa-ctx'); \
    if (!c) return 'none'; if (c.hidden || c.offsetHeight === 0) return 'folded'; \
    return c.scrollWidth > c.clientWidth + 1 ? 'cut' : 'whole';";

/// Whether the shown chat's head has a chip saying `want` (shown, or folded under its "+N").
const HEAD_CHIP_SAYS_JS: &str = "return [...document.querySelectorAll('#root .ajan .chead .chip')] \
    .some((c) => c.textContent.replace(/\\s+/g, ' ').trim() === want) ? 'there' : null;";

/// What may come to the shown chat's head after it is drawn: its MCP servers ("MCP 1", 98k3ly,
/// once they are read), whom its agent may write to
/// ("Konuşabilir: N ajan", once an agent on a team opens), how full its context is (v2's
/// "Bağlam N%") and who started it ("↳ X başlattı", with the chat itself). Each stands in the
/// head's first row (s928ih), so the head keeps its height and the chat its place and its
/// page's size; before, the first chip opened a second row under the name and the page went
/// from 693 px to 659 (Windows, run 52520094965). What the chips say is the name's description.
#[test]
fn a_chip_that_comes_to_a_chats_head_does_not_move_the_chat() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let opened = r.seq()?;
        let b = open_chat(&r)?;
        let hub = s.client(&rt);
        let head = || -> Result<Value, String> {
            let v = r.call("island.eval", json!({"island": "shell", "js": HEAD_JS}))?;
            serde_json::from_str(v.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {v}"))
        };
        let page = || r.call("island.eval", json!({"js": "return innerHeight;"}));
        // A place to the pixel (the app says it in points, maybe with a fraction).
        let round = |p: &Value| {
            ["x", "y", "w", "h"].map(|k| p[k].as_f64().map_or(i64::MIN, |v| v.round() as i64))
        };
        // B as it is drawn first, with no chip.
        let place = round(&slot_back(&r, opened)?);
        let (head0, page0) = (head()?, page()?);
        // No chip, or "MCP 1" already (mcp.js: Faustian's own server, once its servers are
        // read; it may come before the head is read).
        assert!(
            head0["chips"] == json!([]) || head0["chips"] == json!(["MCP 1"]),
            "{head0}"
        );
        // After a chip came (`after`: before it was asked for): the head, the chat's place and
        // its page are as they were.
        let same = |what: &str, after: u64| -> Result<Value, String> {
            let now = round(&slot_back(&r, after)?);
            let (h, p) = (head()?, page()?);
            assert_eq!(
                p, page0,
                "{what}: the chat's page was {page0} px high, then {p}; the head: {head0}, then {h}"
            );
            assert_eq!(
                h["height"], head0["height"],
                "{what}: the head grew: {head0}, then {h}"
            );
            assert_eq!(
                now, place,
                "{what}: the chat moved: {place:?}, then {now:?}"
            );
            Ok(h)
        };
        let chip = |sel: &str, what: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "until": HEAD_CHIP_SHOWN_JS,
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{what}: no chip in the head: {e}; {:?}", head()))
        };
        let says = |h: &Value, want: &str| {
            assert!(
                h["said"].as_str().is_some_and(|t| t.contains(want)),
                "the name's description does not say {want:?}: {h}"
            );
        };

        // "MCP 1": B's servers, read once it is shown (the last place said since B opened).
        chip("#root .ajan .chead .fa-mcp", "MCP")?;
        let h = same("MCP", opened)?;
        says(&h, "MCP 1");

        // "Konuşabilir: 1 ajan": an agent on a team opens (A), and B may write to it.
        let mark = r.seq()?;
        let a = team_agent(&s, &rt, &hub, &account)?;
        chip("#root .ajan .chead .fa-team", "Konuşabilir")?;
        let h = same("Konuşabilir", mark)?;
        says(&h, "Konuşabilir: 1 ajan");

        // v2's "Bağlam N%" (drawn from the row's `ctx`): B's agent says it used 52 000 of
        // 200 000 tokens ("usage?"), then 1 000 ("spend"). The chip says what B's bar has (its
        // `.ctx`, which the app's skin hides as v2's does: the chip says it), and a new value
        // takes the old one's place.
        let context = |chat: &str, cue: &str, pct: u64| -> Result<(), String> {
            rt.block_on(hub.call_raw("chat.send", json!({"chat": chat, "text": cue})))
                .map_err(|e| format!("chat.send: {e}"))?;
            hub_turn_answer(&rt, &hub, chat, cue)?;
            let want = format!("Bağlam {pct}%");
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .chead",
                    "until": format!("const want = {}; {HEAD_CHIP_SAYS_JS}", json!(want)),
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{cue}: no {want:?} in the head: {e}; {:?}", head()))?;
            Ok(())
        };
        // Its number is not cut: it is shown whole, or folded under "+N" with the others.
        let whole = |what: &str| -> Result<(), String> {
            let v = r.call(
                "island.eval",
                json!({"island": "shell", "js": CONTEXT_CHIP_JS}),
            )?;
            assert!(
                v == "whole" || v == "folded",
                "{what}: Bağlam is {v}; {:?}",
                head()
            );
            Ok(())
        };
        for (cue, pct, old) in [("usage?", 26, None), ("spend", 1, Some(26))] {
            let mark = r.seq()?;
            context(&b, cue, pct)?;
            r.call(
                "island.wait_for",
                json!({"selector": "#bar .ctx", "text": format!("Bağlam %{pct}"),
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{cue}: the bar does not say {pct}%: {e}"))?;
            let h = same(&format!("Bağlam {pct}%"), mark)?;
            says(&h, &format!("Bağlam {pct}%"));
            whole(cue)?;
            if let Some(old) = old {
                let old = format!("Bağlam {old}%");
                assert!(
                    !h["said"].as_str().unwrap_or("").contains(&old),
                    "the old value stays: {h}"
                );
            }
        }

        // "↳ <A> başlattı": a chat A starts, shown.
        let mark = r.seq()?;
        let ask = format!(
            "team-call start_agent {}",
            json!({"account": account, "folder": ".", "prompt": "yardım"})
        );
        rt.block_on(hub.call_raw("chat.send", json!({"chat": a, "text": ask})))
            .map_err(|e| format!("chat.send: {e}"))?;
        let answer = hub_turn_answer(&rt, &hub, &a, &ask)?;
        assert!(!answer.contains("refused"), "{answer}");
        let listed = rt
            .block_on(hub.call_raw("chats.list", json!({})))
            .map_err(|e| format!("chats.list: {e}"))?;
        let helper = listed
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["key"].as_str())
            .find(|k| *k != a && *k != b)
            .ok_or_else(|| format!("no chat started by A: {listed}"))?
            .to_string();
        r.call(
            "island.eval",
            json!({"island": "shell", "js": format!(
                "window.faustianShell.post({{type: 'areaMsg', area: 'ajanlar', \
                   msg: {{op: 'show', chat: {}}}}}); return true;",
                json!(helper)
            )}),
        )?;
        let shown = r.event("chat_ready", mark)?;
        assert_eq!(shown["chat"], json!(helper), "{shown}");
        chip("#root .ajan .chead .fa-started-by", "başlattı")?;
        let h = same("başlattı", mark)?;
        says(&h, "başlattı");
        // A look, wide and narrow (FAUSTIAN_LOOK_DIR: the PR's pictures): the shell's page, the
        // head with its three chips.
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            context(&helper, "usage?", 26)?;
            whole("wide")?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("head-chips-wide.png")}),
            )?;
            r.call("window.resize", json!({"w": 640.0, "h": 760.0}))?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .chead",
                    "until": "return innerWidth <= 641 ? true : null;", "timeout_ms": 20000}),
            )?;
            whole("narrow")?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("head-chips-narrow.png")}),
            )?;
        }
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat whose agent is at work: a slow answer (the stand-in streams it for 30 s) under way.
fn a_working_chat(r: &Run) -> Result<String, String> {
    let key = open_chat(r)?;
    send(r, "slow")?;
    drawn(r, "slow line 3")?;
    Ok(key)
}

/// The close question as it is shown: its first line, or why it is not there.
fn leave_question(r: &Run, after: u64) -> Result<Value, String> {
    let asked = r.event("leave_asked", after)?;
    r.call(
        "wait_for",
        json!({"cond": {"test_id": "app.label.leave", "exists": true}, "timeout_ms": 10000}),
    )?;
    for b in ["finish", "stop", "cancel"] {
        r.call(
            "wait_for",
            json!({"cond": {"test_id": format!("app.button.leave-{b}"), "exists": true},
                "timeout_ms": 10000}),
        )?;
    }
    Ok(asked)
}

/// Closing the window (its ✕, the menu's "Pencereyi kapat") while an agent works asks first, in
/// the window: "1 ajan çalışıyor." with "Arka planda bitsin", "Durdur ve çık" and "Vazgeç", in
/// a band under the top bar. The pages stay in sight under it, a little shorter. In a narrow
/// window its words wrap and its answers stay in the window. "Vazgeç" (Escape) leaves
/// everything as it was: the window stays, its chat goes on, the pages are as tall as before.
#[test]
fn closing_while_an_agent_works_asks_first_and_cancel_keeps_everything() {
    let s = Scratch::new();
    s.sign_in("claude");
    // A narrow window (it fits a runner's 1024 x 768 screen): the band's words give way, its
    // answers stay in the window.
    let file = s.home().join("app").join("window.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        r#"{"x": 0, "y": 40, "w": 900, "h": 640, "maximized": false}"#,
    )
    .unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        a_working_chat(&r)?;
        let tall = || -> Result<f64, String> {
            r.call(
                "island.eval",
                json!({"island": "shell", "js": "return window.innerHeight;"}),
            )?
            .as_f64()
            .ok_or("no height".into())
        };
        let before = tall()?;
        // The close button: kept.
        let after = r.seq()?;
        let closed = r.call("window.close_button", json!({}))?;
        assert_eq!(
            closed["closed"], false,
            "the window closed with an agent at work"
        );
        let asked = leave_question(&r, after)?;
        assert_eq!(asked["working"], 1, "{asked}");
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.leave", "text": "1 ajan çalışıyor."},
                "timeout_ms": 10000}),
        )?;
        // The shell's page is still laid out, under the band.
        let under = tall()?;
        assert!(
            under < before - 30.0,
            "the page is {under} px tall under the question, {before} before"
        );
        // Escape: "Vazgeç".
        let after = r.seq()?;
        r.call("key", json!({"keys": "escape"}))?;
        assert_eq!(r.event("leave_chosen", after)?["choice"], "cancel");
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.leave", "exists": false}, "timeout_ms": 10000}),
        )?;
        // The chat is still at work, and the page as tall as before.
        let lines = drawn(&r, "slow line")?.matches("slow line").count();
        drawn(&r, &format!("slow line {}", lines + 5))
            .map_err(|e| format!("the turn did not go on: {e}"))?;
        assert_eq!(tall()?, before, "the page did not get its room back");
        // The menu's "Pencereyi kapat" asks too; the mouse answers "Vazgeç".
        let after = r.seq()?;
        r.call("menu.run", json!({"name": "Pencereyi kapat"}))?;
        leave_question(&r, after)?;
        let wide = r.call("window.place", json!({}))?["w"]
            .as_f64()
            .ok_or("no width")?;
        for b in ["finish", "stop", "cancel"] {
            let at = r.call("query", json!({"test_id": format!("app.button.leave-{b}")}))?;
            let bounds = &at[0]["bounds"];
            let right = bounds[0].as_f64().unwrap_or(f64::MAX) + bounds[2].as_f64().unwrap_or(0.0);
            assert!(
                right <= wide,
                "the {b} answer is out of the {wide} px window: {at}"
            );
        }
        let after = r.seq()?;
        r.call("click", json!({"test_id": "app.button.leave-cancel"}))?;
        assert_eq!(r.event("leave_chosen", after)?["choice"], "cancel");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// "Durdur ve çık" (Tab to it, then Enter), asked when the Dock's "Çık" comes (macOS) or the
/// menu's "Faustian'dan Çık" while an agent works: the turn stops and the hub ends now; within
/// 10 s neither the agent nor the hub runs.
#[test]
fn stop_and_quit_ends_the_agent_and_the_hub_at_once() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let mut pids = None;
    let steps = (|| {
        a_working_chat(&r)?;
        pids = Some((
            s.stub_pid().ok_or("no agent")?,
            s.hub_pid().ok_or("no hub")?,
        ));
        let after = r.seq()?;
        if cfg!(target_os = "macos") {
            r.call("app.terminate", json!({}))?;
        } else {
            r.call("menu.run", json!({"name": "Faustian'dan Çık"}))?;
        }
        leave_question(&r, after)?;
        r.call("key", json!({"keys": "tab"}))?;
        // The app goes with the answer: what it chose is read from its lines.
        let _ = r.call("key", json!({"keys": "enter"}));
        Ok(())
    })();
    let lines = r.exited(steps);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("leave_chosen") && l.contains("\"stop\"")),
        "{lines:#?}"
    );
    let (agent, hub) = pids.expect("the chat was at work");
    assert!(
        ends_within(agent, Duration::from_secs(10)),
        "agent {agent} still runs 10 s after \"Durdur ve çık\""
    );
    assert!(
        ends_within(hub, Duration::from_secs(10)),
        "hub {hub} still runs 10 s after \"Durdur ve çık\""
    );
}

/// A window whose hub another program started (with a key of its own) is not the hub's proven
/// window (plan/19-pencere-kaniti-tr.md §2c). It says so under the top bar, "Hub'ı bu pencere
/// başlatmadı.", with "Ajanları durdurup hub'ı yeniden başlat". It allows no permission (§3):
/// the hub refuses, the chat says why beside the box and the card still asks; a reject it may
/// give. "Ajanları durdurup hub'ı yeniden başlat" pressed asks first and
/// says how many agents work; "Vazgeç" (Escape) leaves everything as it was. "Durdur ve yeniden
/// başlat" only stops: the hub ends with its agent, the window's connection starts a new hub
/// with the window's key, and the window is its proven one, the band gone: its "allow once"
/// now goes through.
#[test]
fn an_unproven_window_stops_the_hub_and_is_proven_once_it_started_it_again() {
    let s = Scratch::new();
    s.sign_in("claude");
    // Another program (this test) starts the hub with a key of its own.
    let key = faustian_link::auth::UiKey::new().unwrap();
    let mut other = s
        .program(
            env!("CARGO_BIN_EXE_faustian-app").as_ref(),
            &["--hubd", "--ui-key-stdin"],
            &[("FAUSTIAN_TEST_ACP", ACP)],
        )
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let mut stdin = other.stdin.take().expect("the hub's stdin");
        stdin.write_all(key.to_line().as_bytes()).unwrap();
    }
    let old = s.hub_ready(Duration::from_secs(30));
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let mut agent = None;
    let steps = (|| {
        let ready = r.event("hub_ready", 0)?;
        assert_eq!(ready["provenUi"], false, "{ready}");
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.unproven", "text": "Hub'ı bu pencere başlatmadı."},
                "timeout_ms": 10000}),
        )?;
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.button.unproven-restart",
                    "text": "Ajanları durdurup hub'ı yeniden başlat"}, "timeout_ms": 10000}),
        )?;
        // A permission question: "allow once" is refused (plan/19 §3), why beside the box,
        // the card still asks; "reject" stays open to this window and the agent goes on.
        open_chat(&r)?;
        send(&r, "permission please")?;
        const ALLOW: &str = "button[data-act=\"decide\"].pri";
        r.call(
            "island.wait_for",
            json!({"selector": ALLOW, "timeout_ms": 20000}),
        )?;
        r.call("island.click", json!({"selector": ALLOW}))?;
        r.call(
            "island.wait_for",
            json!({"selector": ".fa-attach-note",
                "text": "Bunu yalnız hub'ı başlatan Faustian penceresi yapabilir. Faustian penceresinden onaylayın.",
                "timeout_ms": 20000}),
        )?;
        let open = r.call("island.query", json!({"selector": ALLOW}))?;
        assert_eq!(
            open.as_array().map(Vec::len),
            Some(1),
            "the card was answered: {open}"
        );
        let seen = drawn(&r, "permission please")?;
        assert!(
            !seen.contains("echo:"),
            "allowed from an unproven window: {seen:?}"
        );
        r.call(
            "island.click",
            json!({"selector": "button[data-act=\"decide\"][data-kind=\"reject_once\"]"}),
        )?;
        drawn(&r, "echo: permission please (rejected)")?;
        send(&r, "slow")?;
        drawn(&r, "slow line 3")?;
        agent = Some(s.stub_pid().ok_or("no agent")?);
        let ask = |r: &Run| -> Result<Value, String> {
            let after = r.seq()?;
            r.call("click", json!({"test_id": "app.button.unproven-restart"}))?;
            let asked = r.event("restart_asked", after)?;
            r.call(
                "wait_for",
                json!({"cond": {"test_id": "app.label.restart", "text": "1 ajan çalışıyor."},
                    "timeout_ms": 10000}),
            )?;
            for b in ["stop", "cancel"] {
                r.call(
                    "wait_for",
                    json!({"cond": {"test_id": format!("app.button.restart-{b}"), "exists": true},
                        "timeout_ms": 10000}),
                )?;
            }
            Ok(asked)
        };
        assert_eq!(ask(&r)?["working"], 1);
        // Escape: "Vazgeç". The hub and the turn go on; the band offers the restart again.
        let after = r.seq()?;
        r.call("key", json!({"keys": "escape"}))?;
        assert_eq!(r.event("restart_chosen", after)?["choice"], "cancel");
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.restart", "exists": false}, "timeout_ms": 10000}),
        )?;
        let lines = drawn(&r, "slow line")?.matches("slow line").count();
        drawn(&r, &format!("slow line {}", lines + 2))
            .map_err(|e| format!("the turn did not go on: {e}"))?;
        assert_eq!(s.hub_pid(), Some(old), "the hub was stopped on \"Vazgeç\"");
        // "Durdur ve yeniden başlat".
        ask(&r)?;
        let after = r.seq()?;
        r.call("click", json!({"test_id": "app.button.restart-stop"}))?;
        assert_eq!(r.event("restart_chosen", after)?["choice"], "stop");
        let back = r.event("hub_back", after)?;
        assert_eq!(
            back["provenUi"], true,
            "the hub the window started again takes it as its proven window: {back}"
        );
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.unproven", "exists": false},
                "timeout_ms": 10000}),
        )?;
        let new = s.hub_pid().ok_or("no hub after the restart")?;
        assert_ne!(new, old, "the hub was not started again");
        // Proven now: the same chat's next question is allowed from this window.
        send(&r, "permission please")?;
        r.call(
            "island.wait_for",
            json!({"selector": ALLOW, "timeout_ms": 20000}),
        )?;
        r.call("island.click", json!({"selector": ALLOW}))?;
        drawn(&r, "echo: permission please (allowed)")?;
        Ok(())
    })();
    r.end(steps, "quit");
    let agent = agent.expect("the chat was at work");
    assert!(
        ends_within(agent, Duration::from_secs(10)),
        "agent {agent} still runs after \"Durdur ve yeniden başlat\""
    );
    let status = other.wait().unwrap();
    assert!(
        status.success(),
        "the other program's hub ended with {status}"
    );
}

/// The quit chord (⌘Q) typed while an agent is still starting (its `session/new` not answered
/// yet) asks too: a starting agent is at work. "Durdur ve çık" then ends it and the hub within
/// 10 s: no agent is left behind half started.
#[test]
fn the_quit_chord_while_an_agent_still_starts_asks_and_stop_ends_it() {
    use s1_bridge::origin::Platform;
    use s1_focus::keymap::{DEFAULT, KeyTable};
    let table = KeyTable::builtin(DEFAULT).unwrap();
    let quit = table
        .chord_for(Platform::current(), "app.quit")
        .expect("the table binds app.quit")
        .to_string();
    let s = Scratch::new();
    s.sign_in("claude");
    // The stand-in never answers `session/new` in a folder named so: it stays starting.
    let folder = s.work().join("no-answer");
    std::fs::create_dir_all(&folder).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut pids = None;
    let steps = (|| {
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        let started = rt
            .block_on(hub.call_raw(
                "agent.start",
                json!({"account": "claude", "folder": folder.display().to_string()}),
            ))
            .map_err(|e| format!("agent.start: {e}"))?;
        assert_eq!(started["state"], "starting", "{started}");
        // The agent runs (it wrote its pid at `session/new`) and is not ready.
        let agent = rt
            .block_on(async {
                let mut tick = tokio::time::interval(Duration::from_millis(20));
                tokio::time::timeout(Duration::from_secs(20), async {
                    loop {
                        tick.tick().await;
                        let pid = std::fs::read_to_string(folder.join("stub.pid"));
                        if let Some(pid) = pid.ok().and_then(|p| p.trim().parse::<u32>().ok()) {
                            return pid;
                        }
                    }
                })
                .await
            })
            .map_err(|_| "the agent wrote no pid in 20 s")?;
        let status = rt
            .block_on(hub.call_raw("hub.status", json!({})))
            .map_err(|e| format!("hub.status: {e}"))?;
        assert_eq!(
            status["working"], 1,
            "the starting agent is at work: {status}"
        );
        rt.block_on(hub.close());
        pids = Some((agent, s.hub_pid().ok_or("no hub")?));
        let after = r.seq()?;
        r.call("key", json!({"keys": quit}))?;
        let asked = leave_question(&r, after)?;
        assert_eq!(asked["working"], 1, "{asked}");
        r.call("key", json!({"keys": "tab"}))?;
        // The app goes with the answer: what it chose is read from its lines.
        let _ = r.call("key", json!({"keys": "enter"}));
        Ok(())
    })();
    let lines = r.exited(steps);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("leave_chosen") && l.contains("\"stop\"")),
        "{lines:#?}"
    );
    let (agent, hub) = pids.expect("the agent was starting");
    assert!(
        ends_within(agent, Duration::from_secs(10)),
        "agent {agent} still runs 10 s after \"Durdur ve çık\""
    );
    assert!(
        ends_within(hub, Duration::from_secs(10)),
        "hub {hub} still runs 10 s after \"Durdur ve çık\""
    );
}

/// "Arka planda bitsin" (Enter: the default), asked for ⌘Q's "Faustian'dan Çık" while an agent
/// works: the app ends now, the hub lets the turn finish; the app opened again shows the chat
/// with the whole answer. With nothing at work then, closing asks nothing.
#[test]
fn let_them_finish_quits_now_and_the_turn_finishes_behind() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let (mut hub_pid, mut key) = (None, String::new());
    let steps = (|| {
        key = a_working_chat(&r)?;
        hub_pid = s.hub_pid();
        let after = r.seq()?;
        r.call("menu.run", json!({"name": "Faustian'dan Çık"}))?;
        leave_question(&r, after)?;
        let _ = r.call("key", json!({"keys": "enter"}));
        Ok(())
    })();
    let lines = r.exited(steps);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("leave_chosen") && l.contains("\"finish\"")),
        "{lines:#?}"
    );
    // The hub goes on with the turn, until it is done (the stand-in's: 30 s).
    let hub = hub_pid.expect("a hub ran");
    assert!(
        !ends_within(hub, Duration::from_secs(1)),
        "the hub ended with the turn under way"
    );
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let c = s.client(&rt);
    let done = rt.block_on(async {
        let mut tick = tokio::time::interval(Duration::from_millis(200));
        tokio::time::timeout(Duration::from_secs(45), async {
            loop {
                tick.tick().await;
                let st = c
                    .call_raw("hub.status", json!({}))
                    .await
                    .unwrap_or_default();
                if st["working"] == 0 {
                    return;
                }
            }
        })
        .await
    });
    assert!(
        done.is_ok(),
        "the turn did not finish behind the closed window"
    );
    // The answer's last line as the hub keeps it: the stand-in streams for 30 s, so how many
    // lines that is depends on the machine's load.
    let read = rt
        .block_on(c.call_raw("chat.page", json!({"chat": key, "tail": 5})))
        .expect("chat.page");
    rt.block_on(c.close());
    let last = read["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["text"].as_str())
        .flat_map(|t| t.split("slow line ").skip(1))
        .filter_map(|n| {
            n.split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse::<u32>()
                .ok()
        })
        .max()
        .expect("the hub kept the answer's lines");
    assert!(last > 3, "{read}");
    let end = format!("slow line {last}");
    // Opened again: the chat, with the answer's end.
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("chat_ready", 0)?;
        // The answer's end is drawn on the chat page. That page may still be loaded again just
        // after `chat_ready`, and a wait watches the page it was asked on: asked in rounds,
        // each looking again first.
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            let asked = r.call(
                "island.wait_for",
                json!({"island": "chat", "selector": "#log", "text": end,
                       "timeout_ms": 2000}),
            );
            match asked {
                Ok(_) => break,
                Err(e) if Instant::now() > until => {
                    return Err(format!("the answer's end ({end}) is not there: {e}"));
                }
                Err(_) => {}
            }
        }
        // Nothing at work: the close button closes, asking nothing.
        let closed = r.call("window.close_button", json!({}))?;
        assert_eq!(closed["closed"], true, "{closed}");
        Ok(())
    })();
    let lines = r.exited(steps);
    assert!(lines.iter().any(|l| l.contains("\"closed\"")), "{lines:#?}");
    assert!(
        !lines.iter().any(|l| l.contains("leave_asked")),
        "{lines:#?}"
    );
}

/// Quitting the app (⌘Q, the menu's or the Dock's "Çık": not the window's close button) with no
/// agent at work tells the hub as closing the window does: the hub and its agent end at once,
/// not after the hub's idle time (30 s) with nothing shown of them meanwhile.
#[test]
fn quitting_the_app_ends_an_idle_hub_and_its_agent_at_once() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    // Idle: its turn over (a quit while the agent is at work leaves the hub up).
    let key = chat(&r, "merhaba").and_then(|k| turn_over(&r).map(|()| k));
    // Both read while they run, before the quit: it ends the hub at once (its `hub.json` goes
    // with it) and the agent with it.
    let (agent, hub) = (s.stub_pid(), s.hub_pid());
    let folders = [s.user(), s.work()].map(|d| {
        let names = std::fs::read_dir(&d)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect::<Vec<_>>();
        format!("{}: {names:?}", d.display())
    });
    let quit = key.and_then(|_| r.call("quit", json!({})).map(drop));
    let lines = r.exited(quit);
    let agent = agent.unwrap_or_else(|| panic!("the agent wrote no pid: {folders:?}"));
    let hub = hub.expect("the hub runs");
    // What the hub answered to stopping (on the closed line): with the hub up, it says whether
    // another client or an agent at work kept it.
    let closed = lines
        .iter()
        .find(|l| l.contains("\"closed\""))
        .cloned()
        .unwrap_or_default();
    assert!(
        closed.contains("\"stopping\":true"),
        "the hub did not stop: {closed}"
    );
    // The hub first: a hub that stays up keeps its agent too.
    assert!(
        ends_within(hub, Duration::from_secs(10)),
        "hub {hub} still runs 10 s after the app quit: {closed}"
    );
    assert!(
        ends_within(agent, Duration::from_secs(10)),
        "agent {agent} still runs 10 s after the app quit, its hub gone: {closed}"
    );
}

#[test]
fn after_the_window_is_closed_the_next_start_brings_the_last_chat_back() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();

    // First run: a chat, an answer, then the window's close button.
    let first = Run::start(&s, &drv);
    let chat_key = chat(&first, "merhaba").and_then(|k| turn_over(&first).map(|()| k));
    let key = chat_key.clone().unwrap_or_default();
    // Read while they run: the close ends the hub at once, its `hub.json` with it.
    let (agent, hub) = (s.stub_pid(), s.hub_pid());
    first.end(chat_key.map(drop), "close");

    // Closed with no agent at work and no other client: the hub and its agent end, so what
    // comes back next is read from the disk, not from a hub that stayed up.
    let agent = agent.expect("the agent wrote its pid");
    assert!(
        ends_within(agent, Duration::from_secs(10)),
        "agent {agent} still runs"
    );
    if let Some(hub) = hub {
        assert!(
            ends_within(hub, Duration::from_secs(10)),
            "hub {hub} still runs"
        );
    }

    // Second run: no click, no message; the last chat opens with its items on the page.
    let again = Run::start(&s, &drv);
    let steps = (|| {
        let started = again.event("chat_started", 0)?;
        assert_eq!(started["chat"], key.as_str(), "another chat came back");
        again.event("chat_ready", 0)?;
        let text = drawn(&again, "echo: merhaba")?;
        // The user's message is on the page too, not only the answer.
        let asked = text.replace("echo: merhaba", "");
        assert!(asked.contains("merhaba"), "no user message in {text:?}");

        // A new message wakes the chat: its agent takes up the saved session and answers.
        send(&again, "again")?;
        let text = drawn(&again, "echo: again")?;
        assert!(
            text.contains("echo: merhaba"),
            "the old items went: {text:?}"
        );
        assert!(
            !text.contains("replayed"),
            "the agent's replayed history was added again: {text:?}"
        );
        let loaded = std::fs::read_to_string(s.user().join("loaded"))
            .map_err(|e| format!("the agent did not load a session: {e}"))?;
        assert_eq!(
            loaded, "stub-1",
            "session/load with the first run's session"
        );
        Ok(())
    })();
    again.end(steps, "quit");
}

/// The agent asks for a permission (the stand-in does for a message with "permission"): the
/// question is drawn on the chat page as a card, the runner presses its "allow once" button,
/// the hub carries the answer to the agent (`permission.answer`), and the agent goes on and
/// writes its answer, which says it was allowed.
#[test]
fn a_permission_question_is_answered_on_the_page_and_the_agent_goes_on() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "permission please")?;
        // The card and its "allow once" button.
        const ALLOW: &str = "button[data-act=\"decide\"].pri";
        r.call(
            "island.wait_for",
            json!({"selector": ALLOW, "timeout_ms": 20000}),
        )?;
        let open = r.call("island.query", json!({"selector": ALLOW}))?;
        assert_eq!(open.as_array().map(Vec::len), Some(1), "{open}");
        // The question is to write a file: its input is not said as a shell command ("$"),
        // which only a command's is (a tool of the kind `execute`); a "›" opens its box.
        let mark = |kind: Option<&str>| -> Result<String, String> {
            let set = kind.map_or(String::new(), |k| format!("card.dataset.kind = '{k}';"));
            let seen = r.call(
                "island.eval",
                json!({"js": format!("const card = document.querySelector('#log .perm'); {set} \
                    const lab = card.querySelector('.io .lab'); \
                    return JSON.stringify([card.dataset.kind, getComputedStyle(lab, '::before').content]);")}),
            )?;
            Ok(seen.as_str().unwrap_or("").to_string())
        };
        let edit = mark(None)?;
        assert!(
            edit.starts_with("[\"edit\",") && edit.contains('›') && !edit.contains('$'),
            "{edit}"
        );
        let command = mark(Some("execute"))?;
        assert!(command.contains('$'), "{command}");
        mark(Some("edit"))?;
        // design/'s card: its head says what the agent wants in words, the tool's own title
        // under it; each answer's key letter is in its button (allow once Y, reject N).
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm .btns .keys", "timeout_ms": 20000}),
        )?;
        let card = r.call(
            "island.eval",
            json!({"js": "const card = document.querySelector('#log .perm'); \
                return JSON.stringify([card.querySelector('.head .sum').textContent, \
                  (card.querySelector('.why') || {}).textContent || '', \
                  [...card.querySelectorAll('button[data-act=\"decide\"]')].map((b) => \
                    [b.dataset.kind, (b.querySelector('kbd.fa-key') || {}).textContent || '']), \
                  getComputedStyle(card.querySelector('.btns .keys')).display]);"}),
        )?;
        let card: Value = serde_json::from_str(card.as_str().unwrap_or("")).unwrap_or_default();
        assert_eq!(card[0], "Dosya düzenlemek istiyor", "{card}");
        assert_eq!(card[1], "touch a file", "{card}");
        assert_eq!(
            card[2],
            json!([["allow_once", "Y"], ["reject_once", "N"]]),
            "{card}"
        );
        // ↵/esc stay, but no separate row of key hints: the letters are in the buttons.
        assert_eq!(card[3], "none", "{card}");
        // No answer before the decision.
        let before = drawn(&r, "permission please")?;
        assert!(
            !before.contains("echo:"),
            "answered before the decision: {before:?}"
        );
        r.call("island.click", json!({"selector": ALLOW}))?;
        drawn(&r, "echo: permission please (allowed)")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A permission question waiting, ↵ answers it ("allow once") only from the message box or the
/// page itself (v2's shell-ajanlar: "Enter on a button of the chat is the button's"): ↵ on a
/// button of the chat (its mode button, the card's own "Reddet") is that button's and answers
/// nothing, and a letter of the card's keys (Y) pressed in the message box is a letter of the
/// message. Esc from the page then rejects it: had any of the keys before allowed it, the agent
/// would have said "(allowed)" and the Esc found nothing to answer.
#[test]
fn enter_on_a_button_of_the_chat_is_that_buttons_and_never_allows_the_question() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "permission please")?;
        r.call(
            "island.wait_for",
            json!({"selector": "button[data-act=\"decide\"].pri", "timeout_ms": 20000}),
        )?;
        let key = |selector: &str, key: &str, cmd: bool| -> Result<Value, String> {
            r.call(
                "island.eval",
                json!({"js": format!("const t = document.querySelector({sel}); if (!t) return 'none'; \
                    t.focus(); t.dispatchEvent(new KeyboardEvent('keydown', \
                      {{ key: {key}, metaKey: {cmd}, ctrlKey: {cmd}, bubbles: true, cancelable: true }})); \
                    return 'pressed';", sel = json!(selector), key = json!(key))}),
            )
        };
        for (at, k, cmd) in [
            ("#bar [data-act=\"mode\"]", "Enter", false),
            ("#bar [data-act=\"mode\"]", "Enter", true),
            (
                "#log .perm button[data-act=\"decide\"]:not(.pri)",
                "Enter",
                false,
            ),
            ("#input", "y", false),
        ] {
            assert_eq!(key(at, k, cmd)?, "pressed", "{at}");
        }
        let card = r.call(
            "island.eval",
            json!({"js": "return document.querySelectorAll('#log .perm button[data-act=\"decide\"]:not([disabled])').length;"}),
        )?;
        assert_eq!(
            card, 2,
            "the card is still open: nothing was answered on the page"
        );
        // Esc from the page itself (the message box empty): "reject once".
        key("body", "Escape", false)?;
        let seen = drawn(&r, "echo: permission please (")?;
        assert!(
            seen.contains("echo: permission please (rejected)") && !seen.contains("(allowed)"),
            "{seen:?}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Esc leaves the history for the chats, but not from a box being written in (its search box:
/// v2's shell-ajanlar, "Esc leaves the review and the history, not from a box being written
/// in"; the review's note box is `the_review_shows_a_chats_changes_and_sends_a_note_to_its_agent`).
/// The page's asks go to the shell pane in order, so a period picked after the Esc in the box is
/// drawn on the history only if that Esc took the page nowhere.
#[test]
fn esc_leaves_the_history_but_not_from_its_search_box() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        go_to(&r, "history")?;
        let srch = "#root .hs .srch input";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": srch, "timeout_ms": 20000}),
        )?;
        let esc = |selector: &str| {
            r.call(
                "island.eval",
                json!({"island": "shell", "js": format!("const t = document.querySelector({}); t.focus(); \
                    t.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Escape', bubbles: true, cancelable: true }})); \
                    return true;", json!(selector))}),
            )
        };
        esc(srch)?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .hs .seg > a:last-child"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root > .hs .seg > a.on", "text": "30 gün",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("Esc in the search box left the history: {e}"))?;
        // Esc on the page: back to the chats.
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "if (document.activeElement) document.activeElement.blur(); return true;"}),
        )?;
        esc("body")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell",
                "selector": "#root > .ajan .fa-place[data-route=\"chat\"][aria-current=\"page\"]",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("Esc on the history did not leave it: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Faustian's automatic approval on the chat page ("Kip" menu, "İzinleri otomatik onayla"):
/// turning it on asks first in a dialog ("Vazgeç" leaves it off); on, the mode button says
/// "Otomatik onay", a line in the chat says it, and a permission question is answered by itself,
/// its card staying with "Karar: Otomatik onaylandı". Turned off from the same menu (no
/// question), a line says so and the next question is the user's again. Pictures go to
/// `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_auto_approval_is_turned_on_after_asking_and_each_answer_stays_in_the_chat() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    const MODE: &str = "#bar [data-act=\"mode\"]";
    const DIALOG: &str = "dialog.fa-confirm[open]";
    // On, the mode button says so (the skin draws it "⚡ Otomatik", v2's `auto`).
    const TAG: &str = "#bar [data-act=\"mode\"].auto";
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    let snap = |name: &str| -> Result<(), String> {
        if let Some(dir) = &look {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join(name)}),
            )?;
        }
        Ok(())
    };
    let pick = || -> Result<Value, String> {
        r.call("island.click", json!({ "selector": MODE }))?;
        r.call(
            "island.wait_for",
            json!({"selector": "#menu", "text": "İzinleri otomatik onayla", "timeout_ms": 20000}),
        )?;
        r.call(
            "island.eval",
            json!({"js": "const it = [...document.querySelectorAll('#menu .it')] \
                .find((e) => e.textContent.includes('İzinleri otomatik onayla')); it.click(); return 'ok';"}),
        )
    };
    let there = |sel: &str| -> Result<bool, String> {
        let got = r.call(
            "island.eval",
            json!({"js": format!("return !!document.querySelector({});", json!(sel))}),
        )?;
        Ok(got == json!(true))
    };
    let steps = (|| {
        chat(&r, "merhaba")?;
        // Its turn over: the bar is drawn again at the end, and a click before it can land on
        // the button it replaces.
        turn_over(&r)?;
        r.call(
            "island.wait_for",
            json!({"selector": format!("html:not(.fa-no-mode) {MODE}"), "timeout_ms": 20000}),
        )?;
        // Asked first; "Vazgeç" leaves it off.
        pick()?;
        let asked = r.call(
            "island.wait_for",
            json!({"selector": DIALOG, "text": "İzinler otomatik onaylansın mı?", "timeout_ms": 20000}),
        )?;
        snap("auto-approve-ask.png")?;
        r.call(
            "island.click",
            json!({"selector": format!("{DIALOG} button[data-answer=no]")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": "body", "until": format!(
                "return !document.querySelector({}) || null;", json!(DIALOG)),
                "timeout_ms": 20000}),
        )?;
        assert!(!there(TAG)?, "still off after Vazgeç: {asked}");
        let log = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('log').textContent;"}),
        )?;
        assert!(
            !log.as_str().unwrap_or("").contains("otomatik onaylanıyor"),
            "{log}"
        );

        // "Otomatik onayla": on, said in the chat and on the mode button.
        pick()?;
        r.call(
            "island.wait_for",
            json!({"selector": DIALOG, "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"selector": format!("{DIALOG} button[data-answer=yes]")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"selector": TAG, "text": "Otomatik", "timeout_ms": 20000}),
        )?;
        drawn(
            &r,
            "Bu sohbette izin istekleri artık otomatik onaylanıyor (bir kez izin ver).",
        )?;

        // A question: answered by itself, its card left in the chat saying so.
        send(&r, "permission please")?;
        drawn(&r, "echo: permission please (allowed)")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#log .perm .dec", "text": "Karar: Otomatik onaylandı",
                "timeout_ms": 20000}),
        )?;
        assert!(
            !there("#log .perm button[data-act=\"decide\"]")?,
            "no buttons: nothing was asked"
        );
        snap("auto-approve-on.png")?;

        // Off from the same menu, no question: the next one is the user's.
        pick()?;
        r.call(
            "island.wait_for",
            json!({"selector": "body", "until": format!(
                "return !document.querySelector({}) || null;", json!(TAG)),
                "timeout_ms": 20000}),
        )?;
        assert!(!there(DIALOG)?, "turning it off asks nothing");
        drawn(&r, "Bu sohbette izin istekleri yeniden soruluyor.")?;
        send(&r, "permission again")?;
        const ALLOW: &str = "button[data-act=\"decide\"].pri";
        r.call(
            "island.wait_for",
            json!({"selector": ALLOW, "timeout_ms": 20000}),
        )?;
        snap("auto-approve-off.png")?;
        r.call("island.click", json!({ "selector": ALLOW }))?;
        drawn(&r, "echo: permission again (allowed)")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The chat's head as design/ draws it: the agent's mark and name (not the first message),
/// "tool · account", its state as a badge; while the agent works, "Durdur" (with ⌘. or Ctrl+.
/// beside it: its title and aria-keyshortcuts, the chip not read as its name) in it, which ends
/// the turn (`chat.stop`) as the composer's stop button does.
#[test]
fn the_chat_head_names_the_agent_says_its_state_and_its_durdur_ends_the_turn() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let head = |r: &Run| -> Result<Value, String> {
        let v = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const h = document.querySelector('#root .ajan .chead'); \
                const t = (s) => { const e = h && h.querySelector(s); return e ? e.textContent : null; }; \
                const b = h && h.querySelector('.fa-stop'); \
                const named = b && b.cloneNode(true); \
                if (named) named.querySelectorAll('[aria-hidden=\"true\"]').forEach((e) => e.remove()); \
                return JSON.stringify({ name: t('h1'), meta: t('.fa-meta'), state: t('.st'), \
                  av: !!(h && h.querySelector('.av')), stop: t('.fa-stop'), \
                  stopName: named && named.textContent.trim(), stopTitle: b && b.title, \
                  stopKeys: b && b.getAttribute('aria-keyshortcuts') });"}),
        )?;
        serde_json::from_str(v.as_str().unwrap_or("{}")).map_err(|e| format!("{e}: {v}"))
    };
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "slow please")?;
        drawn(&r, "slow line 3")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-stop",
                "text": "Durdur", "timeout_ms": 10000}),
        )?;
        let working = head(&r)?;
        assert_eq!(
            working["name"], "Sohbet 1",
            "the agent's name, not its message: {working}"
        );
        assert_eq!(working["av"], true, "{working}");
        assert!(
            working["meta"]
                .as_str()
                .is_some_and(|m| m.contains("claude")),
            "{working}"
        );
        assert_eq!(working["state"], "Çalışıyor", "{working}");
        assert!(
            working["stop"]
                .as_str()
                .is_some_and(|t| t.starts_with("Durdur") && t.contains('.')),
            "{working}"
        );
        let (key, keys) = if cfg!(target_os = "macos") {
            ("⌘.", "Meta+.")
        } else {
            ("Ctrl+.", "Control+.")
        };
        assert_eq!(
            working["stopName"], "Durdur",
            "the key is no part of its name: {working}"
        );
        assert_eq!(working["stopTitle"], format!("Durdur ({key})"), "{working}");
        assert_eq!(working["stopKeys"], keys, "{working}");
        // "Durdur" ends the turn: the composer takes a message again, the badge and the button go.
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "document.querySelector('#root .ajan .chead .fa-stop').click(); return true;"}),
        )?;
        turn_over(&r)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead",
                "until": "return document.querySelector('#root .ajan .chead .fa-stop') ? null : true;",
                "timeout_ms": 10000}),
        )?;
        let stopped = head(&r)?;
        assert_ne!(stopped["state"], "Çalışıyor", "{stopped}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A permission question is answered with the letter its button shows (design/'s card: Y allow
/// once, N reject), pressed on the page; a "y" in the message box is a letter of the message,
/// not an answer. Each answer says its letter as its shortcut.
#[test]
fn a_permission_question_is_answered_with_its_buttons_letter() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "permission please")?;
        let keys = r.call(
            "island.wait_for",
            json!({"selector": "#log .perm .btns",
                "until": "const k = [...document.querySelectorAll('#log .perm button[data-act=\"decide\"]')] \
                    .map((b) => b.getAttribute('aria-keyshortcuts')); \
                  return k.length && k.every(Boolean) ? JSON.stringify(k) : null;",
                "timeout_ms": 20000}),
        )?;
        assert_eq!(keys["text"], "[\"Y\",\"N\"]", "{keys}");
        let open = |js: &str| -> Result<Value, String> {
            r.call(
                "island.eval",
                json!({"js": format!("{js} return !!document.querySelector('#log .perm .btns');")}),
            )
        };
        let key = |k: &str| {
            format!(
                "new KeyboardEvent('keydown', {{ key: '{k}', bubbles: true, cancelable: true }})"
            )
        };
        // Typed in the message box: still asked.
        let typed = open(&format!(
            "const i = document.getElementById('input'); i.focus(); i.dispatchEvent({});",
            key("y")
        ))?;
        assert_eq!(
            typed, true,
            "a \"y\" in the message box answered the question"
        );
        // On the page: "n" rejects, and the agent says so.
        open(&format!(
            "document.activeElement.blur(); document.body.dispatchEvent({});",
            key("n")
        ))?;
        drawn(&r, "echo: permission please (rejected)")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Stopping a long answer from the page: while the agent writes, the composer's button is the
/// stop button; pressing it ends the turn (`chat.stop`, ACP `session/cancel`), the answer stops
/// growing, the button is send again, and the next message gets its answer.
#[test]
fn the_stop_button_ends_a_long_answer_and_the_next_message_is_answered() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let lines = |r: &Run| -> Result<u64, String> {
        let n = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('log').textContent.split('slow line').length - 1;"}),
        )?;
        n.as_u64().ok_or_else(|| format!("not a count: {n}"))
    };
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "slow please")?;
        // The agent is writing, and the button is the stop button.
        drawn(&r, "slow line 3")?;
        const STOP: &str = "#go[data-act=\"cancel\"]";
        r.call(
            "island.wait_for",
            json!({"selector": STOP, "timeout_ms": 10000}),
        )?;
        r.call("island.click", json!({"selector": STOP}))?;
        // The turn is over: the button is send again and the composer takes text.
        turn_over(&r)?;
        let open = r.call(
            "island.eval",
            json!({"js": "return !document.getElementById('input').disabled;"}),
        )?;
        assert_eq!(open, true, "the composer is still closed");
        let stopped_at = lines(&r)?;
        assert!((3..400).contains(&stopped_at), "{stopped_at} lines");
        // The next message is answered, and the long answer did not go on meanwhile.
        send(&r, "merhaba")?;
        drawn(&r, "echo: merhaba")?;
        assert_eq!(lines(&r)?, stopped_at, "the stopped answer went on");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Stopping a turn its agent does not end (F-CHAT-2, the stand-in's "hang-turn": it ignores
/// `session/cancel`): the stop button stays while the hub waits for it, and once the hub has
/// given the turn up (its `STOP_GRACE`) the chat says so in v2's words, the command that ran
/// in it is failed, the button is send again, and the next message is answered. A picture of
/// the chat then goes to `FAUSTIAN_LOOK_DIR` when it is set (`stop-forced.png`).
#[test]
fn a_hanging_turn_is_given_up_after_its_stop_and_the_next_message_is_answered() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let key = open_chat(&r)?;
        send(&r, "hang-turn")?;
        drawn(&r, "hanging")?;
        const STOP: &str = "#go[data-act=\"cancel\"]";
        r.call(
            "island.wait_for",
            json!({"selector": STOP, "timeout_ms": 10000}),
        )?;
        r.call("island.click", json!({"selector": STOP}))?;
        // Given up: said in the chat, in Turkish.
        let notice = r
            .call(
                "island.wait_for",
                json!({"selector": "#log > .notice[data-code=\"stop_forced\"]",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| {
                format!(
                    "the turn is not given up: {e}; {}",
                    stop_not_given_up(&s, &r, &key)
                )
            })?;
        assert!(
            notice["text"].as_str().is_some_and(
                |t| t.contains("Ajan durdurma isteğine cevap vermedi; sohbet yeniden serbest.")
            ),
            "{notice}"
        );
        turn_over(&r)?;
        // The command that ran in it is failed (a card drawn as one that went wrong).
        r.call(
            "island.wait_for",
            json!({"selector": "#log > .step.bad", "text": "sleep 1000", "timeout_ms": 10000}),
        )
        .map_err(|e| format!("the command is not failed: {e}"))?;
        if let Some(l) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&l).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": l.join("stop-forced.png"), "timeout_ms": 20000}),
            )?;
        }
        send(&r, "merhaba")?;
        drawn(&r, "echo: merhaba")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// What stood when a stopped turn was not given up, to tell where the stop was lost: whether
/// the stand-in took a `session/cancel` (its `stub.cancels`), the hub log's lines of a stop, the
/// chat as the hub has it (its state and last items), and the page now (its button, whether the
/// notice came after the wait, the log's last parts).
fn stop_not_given_up(s: &Scratch, r: &Run, key: &str) -> String {
    let cancels = [s.user(), s.work()]
        .iter()
        .find_map(|d| std::fs::read_to_string(d.join("stub.cancels")).ok())
        .unwrap_or_else(|| "none".into());
    let log = std::fs::read_to_string(faustian_hub_life::Root::new(s.home()).log_file())
        .unwrap_or_default();
    let stops: Vec<&str> = log.lines().filter(|l| l.contains("stop")).collect();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let hub = rt
        .block_on(faustian_hub_client::HubClient::connect(
            faustian_hub_client::HubOpts::new(faustian_hub_life::Root::new(s.home()), "test"),
        ))
        .map_err(|e| format!("no hub: {e}"))
        .and_then(|c| {
            let page = rt.block_on(c.call_raw("chat.page", json!({"chat": key, "tail": 6})));
            rt.block_on(c.close());
            page.map_err(|e| format!("chat.page: {e}"))
        })
        .map_or_else(
            |e| e,
            |p| {
                let items: Vec<String> = p["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|i| {
                        let text = i["text"].as_str().unwrap_or_default();
                        format!(
                            "{} {} {} {:?}",
                            i["kind"],
                            i.get("state").or(i.get("status")).unwrap_or(&Value::Null),
                            i["code"],
                            text.chars().take(40).collect::<String>()
                        )
                    })
                    .collect();
                format!(
                    "state {} outcome {} queued {}; items {items:?}",
                    p["meta"]["state"], p["meta"]["outcome"], p["meta"]["queued"]
                )
            },
        );
    let page = r
        .raw(
            "island.eval",
            json!({"js": "const g = document.getElementById('go'), l = document.getElementById('log'); \
                return JSON.stringify({go: g && g.dataset.act, \
                  notice: !!document.querySelector('#log > .notice[data-code=\"stop_forced\"]'), \
                  last: l ? [...l.children].slice(-5).map((e) => e.className \
                    + (e.dataset.code ? '[' + e.dataset.code + ']' : '') + ' ' \
                    + e.textContent.slice(0, 40)) : null});", "timeout_ms": 5000}),
        )
        .map_or_else(|e| format!("no answer: {e}"), |v| v.to_string());
    format!(
        "the stand-in's cancels: {cancels}; the hub log's stops: {stops:?}; the hub's chat: {hub}; the page now: {page}"
    )
}

/// The first screen, no chat yet: while no account is signed in, the middle column says how to
/// sign in (the hub's command, on a line of its own to copy, broken at a space and not inside a
/// word) instead of "+ Yeni ajan"; once the account signed in and the window is active again
/// (`window.activated`, as a hidden window is never activated), the accounts are read again and
/// "+ Yeni ajan" is back. A picture of each
/// goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_first_screen_says_how_to_sign_in_until_an_account_is_signed_in() {
    let s = Scratch::new();
    // An account the hub lists, not signed in (its folder made, no sign-in in it).
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let picture = |name: &str| {
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": look.join(name)}),
            )
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root section.panel.chat > .none.fa-signin .fa-cmd",
                "text": "CLAUDE_CONFIG_DIR=", "timeout_ms": 20000}),
        )?;
        let first = shell(
            "const n = document.querySelector('#root section.panel.chat > .none'); \
             const c = n.querySelector('.fa-cmd'); const st = getComputedStyle(c); \
             return JSON.stringify({ text: n.textContent, cmd: c.textContent, \
               select: st.userSelect || st.webkitUserSelect, \
               buttons: [...n.querySelectorAll('button')].map((b) => b.textContent), \
               wrap: [st.overflowWrap, st.wordBreak] });",
        )?;
        let first: Value = serde_json::from_str(first.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {first}"))?;
        let text = first["text"].as_str().unwrap_or("");
        assert!(
            // (A fresh account folder: Claude Code opens on its sign-in, nothing to type.)
            text.contains("Önce giriş yap")
                && !text.contains("/login")
                && text.contains("Claude giriş ekranını açar"),
            "{first}"
        );
        assert!(
            first["cmd"].as_str().unwrap_or("").contains("claude"),
            "{first}"
        );
        assert_ne!(
            first["select"], "none",
            "the command can be selected: {first}"
        );
        assert_eq!(
            first["wrap"],
            json!(["anywhere", "normal"]),
            "the command breaks at a space, not inside a word: {first}"
        );
        assert_eq!(
            first["buttons"],
            json!(["Claude ile giriş yap"]),
            "the sign-in's button, no \"+ Yeni ajan\" yet: {first}"
        );
        picture("first-signed-out.png")?;

        s.sign_in("claude");
        let after = r.seq()?;
        r.call("window.activated", json!({}))?;
        r.event("accounts_read", after)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root section.panel.chat > .none button",
                "text": "Ajana iş ver", "timeout_ms": 20000}),
        )?;
        let signs = shell("return document.querySelectorAll('.fa-signin').length;")?;
        assert_eq!(signs, 0, "the sign-in text is gone");
        picture("first-signed-in.png")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The native menu bar: Faustian, Dosya, Düzen, Pencere. The app's items have the key table's
/// chords (`app.quit`, `agent.new`, `pane.close`) and do what those do ("Yeni ajan" opens the
/// new agent dialog); Düzen's send the system's cut/copy/paste/select-all to the page being
/// typed in. "Hakkında" is only reported under the driver (no alert comes up). The chords do
/// the same when typed: "Yeni ajan"'s, and the quit chord quits.
#[test]
fn the_menu_bar_has_the_key_tables_chords_and_does_what_they_do() {
    use s1_bridge::origin::Platform;
    use s1_focus::keymap::{DEFAULT, KeyTable};
    let table = KeyTable::builtin(DEFAULT).unwrap();
    // The table's chords for the system the app runs on (cmd on macOS, ctrl elsewhere).
    let chord = |action: &str| {
        table
            .chord_for(Platform::current(), action)
            .map(str::to_string)
    };
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("ready", 0)?;
        let menus = r.call("menu.items", json!({}))?;
        let item = |menu: &str, name: &str| -> Result<Value, String> {
            menus
                .as_array()
                .and_then(|m| m.iter().find(|m| m["name"] == menu))
                .and_then(|m| m["items"].as_array())
                .and_then(|i| i.iter().find(|i| i["name"] == name))
                .cloned()
                .ok_or_else(|| format!("no {menu} > {name}: {menus}"))
        };
        let names: Vec<&str> = menus
            .as_array()
            .map(|m| m.iter().filter_map(|m| m["name"].as_str()).collect())
            .unwrap_or_default();
        assert_eq!(names, ["Faustian", "Dosya", "Düzen", "Pencere"], "{menus}");
        assert_eq!(
            item("Faustian", "Faustian'dan Çık")?["chord"],
            json!(chord("app.quit"))
        );
        assert_eq!(
            item("Dosya", "Yeni ajan")?["chord"],
            json!(chord("agent.new"))
        );
        assert_eq!(
            item("Dosya", "Pencereyi kapat")?["chord"],
            json!(chord("pane.close"))
        );
        assert!(chord("agent.new").is_some(), "the table binds agent.new");
        for (name, system, key) in [
            ("Kes", "cut", "cmd-x"),
            ("Kopyala", "copy", "cmd-c"),
            ("Yapıştır", "paste", "cmd-v"),
            ("Tümünü seç", "selectAll", "cmd-a"),
        ] {
            let it = item("Düzen", name)?;
            assert_eq!(it["system"], system, "{it}");
            // The menu binds these chords on macOS only (`window/menus.rs`): elsewhere the
            // page being typed in takes ctrl-x and the others itself.
            if cfg!(target_os = "macos") {
                assert_eq!(it["chord"], key, "{it}");
            } else {
                assert!(it["chord"].is_null(), "{it}");
            }
        }
        item("Pencere", "Küçült")?;
        item("Faustian", "Faustian Hakkında")?;

        let after = r.seq()?;
        r.call("menu.run", json!({"name": "Yeni ajan"}))?;
        // The key table's `action` line, as a chord's, from the menu.
        let ran = r.event("action", after)?;
        assert_eq!(ran["id"], "agent.new", "{ran}");
        assert_eq!(ran["source"], "menu", "{ran}");
        r.event("new_agent_dialog", after)?;

        let after = r.seq()?;
        r.call("menu.run", json!({"name": "Faustian Hakkında"}))?;
        let about = r.event("menu", after)?;
        assert_eq!(about["action"], "about", "{about}");
        assert!(
            about["version"].as_str().is_some_and(|v| !v.is_empty()),
            "{about}"
        );

        // The items' chords typed, not picked: a chord is dispatched inside the window, and
        // its item runs once that is done (it did nothing before, though taken).
        let after = r.seq()?;
        let new = chord("agent.new").ok_or("no agent.new chord")?;
        r.call("key", json!({"keys": new}))?;
        let ran = r.event("action", after)?;
        assert_eq!(ran["id"], "agent.new", "{ran}");
        assert_eq!(ran["source"], "menu", "{ran}");
        // The quit chord quits (no agent at work: nothing is asked).
        let quit = chord("app.quit").ok_or("no app.quit chord")?;
        r.call("key", json!({"keys": quit}))?;
        Ok(())
    })();
    let lines = r.exited(steps);
    assert!(lines.iter().any(|l| l.contains("\"closed\"")), "{lines:#?}");
}

/// An app whose stdout and stderr were closed (the terminal or the runner that started it
/// gone) goes on: its event lines and its notes go nowhere, nothing panics. A chat is started
/// and answered and the app quits with 0; then, in a second run, the runner itself goes away
/// (its note to stderr is the app's last word) and the app still ends with 0, not aborted.
#[test]
fn an_app_whose_stdout_and_stderr_are_closed_goes_on_and_ends_cleanly() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_unread(&s, &drv);
    let steps = (|| {
        r.event("ready", 0)?;
        chat(&r, "merhaba")?;
        Ok(())
    })();
    r.end(steps, "quit");

    let r = Run::start_unread(&s, &drv);
    r.event("ready", 0).unwrap();
    r.c.close();
    let mut r = r;
    let pid = r.app.id();
    let until = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = r.app.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < until,
            "the app (pid {pid}) did not end once the runner went away"
        );
        std::thread::sleep(Duration::from_millis(50)); // sleep-ok: a child's exit has no wait with a time limit in std; it is looked at every 50 ms
    };
    assert!(status.success(), "exit {status:?}");
}

/// A step that fails before [`Run::end`] (a panic, as an `assert!` in the steps): the run is
/// dropped as the test unwinds, and its app is ended and waited for then (`Run`'s `Drop`), not
/// left running to see the runner gone and quit by itself after the test has ended (nextest
/// counted that app's open output as a leak, "LK", on fifty's failures). Right after the drop
/// the app's process is gone.
#[test]
fn a_run_dropped_by_a_failed_step_leaves_no_app_behind() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let pid = std::cell::Cell::new(0);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let r = Run::start(&s, &drv);
        r.event("ready", 0).unwrap();
        pid.set(r.app.id());
        panic!("a step failed (on purpose)");
    }));
    assert!(failed.is_err(), "the steps did not fail");
    let pid = pid.get();
    assert_ne!(pid, 0, "the app did not start");
    assert!(
        !faustian_hub_life::liveness::pid_alive(pid),
        "the app (pid {pid}) is still there after its run was dropped"
    );
}

/// The window opens where it was when it last closed (`<root>/app/window.json`): the first run
/// opens 1280 × 800 and keeps that when closed; a kept place is where the next run opens, and
/// quitting keeps it again; a place on no display is not used. Each is fitted to the visible
/// part of the screen (`Place::fit`, the driver's `screen`): on a runner's 1024 × 768 screen
/// the window opens smaller, its title bar on the screen, and that is what is kept.
#[test]
fn the_window_opens_where_it_was_when_it_closed() {
    use faustian_app::place::{BAR_H, FIRST_H, FIRST_W, Place};
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let file = s.home().join("app").join("window.json");
    let kept = || -> Value { serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap() };
    let place = |v: &Value| -> Place { serde_json::from_value(v.clone()).unwrap() };
    let screen = |at: &Value| -> Result<(f32, f32, f32, f32), String> {
        let n = |k: &str| at["screen"][k].as_f64().map(|n| n as f32);
        match (n("x"), n("y"), n("w"), n("h")) {
            (Some(x), Some(y), Some(w), Some(h)) => Ok((x, y, w, h)),
            _ => Err(format!("no screen: {at}")),
        }
    };
    // The window, title bar included, on the screen's visible part.
    let on = |p: &Place, (x, y, w, h): (f32, f32, f32, f32)| {
        p.x >= x && p.y >= y && p.x + p.w <= x + w && p.y + BAR_H + p.h <= y + h
    };

    // First run: the default size, or as much of it as the screen has room for; closing keeps
    // it.
    let r = Run::start(&s, &drv);
    let mut first = None;
    let steps = (|| {
        r.event("ready", 0)?;
        let at = r.call("window.place", json!({}))?;
        let area = screen(&at)?;
        let p = place(&at);
        let room = (FIRST_W.min(area.2), FIRST_H.min(area.3 - BAR_H));
        assert_eq!((p.w, p.h), room, "{at}");
        assert!(on(&p, area), "the window is off the screen: {at}");
        first = Some(p);
        Ok(())
    })();
    r.end(steps, "close");
    let first = first.unwrap();
    assert_eq!(place(&kept()), first);

    // A place kept somewhere else: the next run opens there, fitted to the screen; quitting
    // keeps that.
    let kept_at = json!({"x": 90.0, "y": 110.0, "w": 1000.0, "h": 700.0, "maximized": false});
    std::fs::write(&file, kept_at.to_string()).unwrap();
    let r = Run::start(&s, &drv);
    let mut opened = None;
    let steps = (|| {
        r.event("ready", 0)?;
        let at = r.call("window.place", json!({}))?;
        let area = screen(&at)?;
        let want = place(&kept_at).fit(area);
        assert_eq!(place(&at), want, "fitted to {area:?}");
        if on(&place(&kept_at), area) {
            assert_eq!(want, place(&kept_at), "a place on the screen is not moved");
        }
        opened = Some(want);
        Ok(())
    })();
    r.end(steps, "quit");
    assert_eq!(place(&kept()), opened.unwrap());

    // A place on no display (one unplugged since): the default again.
    let gone = json!({"x": -90000.0, "y": -90000.0, "w": 1000.0, "h": 700.0, "maximized": false});
    std::fs::write(&file, gone.to_string()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("ready", 0)?;
        let at = r.call("window.place", json!({}))?;
        let p = place(&at);
        assert_eq!((p.w, p.h), (first.w, first.h), "{at}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The app's own files that cannot be read (`app/window.json`, `app/panes.json`,
/// `app/last-chat.json`) are moved aside to `<name>.bak`, their bytes kept, and the app opens
/// clean for each: the first run's place, no pane and no chat opened again. The next close
/// writes good files anew, the `.bak` beside them as it was.
#[test]
fn files_of_the_app_that_cannot_be_read_are_moved_aside_and_the_app_opens_clean() {
    use faustian_app::place::{BAR_H, FIRST_H, FIRST_W, Place};
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let app = s.home().join("app");
    std::fs::create_dir_all(&app).unwrap();
    let bad: [(&str, &[u8]); 3] = [
        ("window.json", b"{\"x\": 90, \"y\""),
        ("panes.json", b"{not json"),
        ("last-chat.json", b"\x00\xffnot a chat"),
    ];
    for (name, bytes) in bad {
        std::fs::write(app.join(name), bytes).unwrap();
    }
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("ready", 0)?;
        // No pane and no chat came back, and the window is at the first run's place.
        r.event("nothing_to_reopen", 0)?;
        // Why no pane, the word only.
        let why = r.event("panes_not_reopened", 0)?;
        assert_eq!(why, json!({"ms": why["ms"], "why": "broken"}), "{why}");
        let at = r.call("window.place", json!({}))?;
        let n = |k: &str| at["screen"][k].as_f64().map(|n| n as f32);
        let (w, h) = n("w").zip(n("h")).ok_or(format!("no screen: {at}"))?;
        let p: Place = serde_json::from_value(at.clone()).map_err(|e| format!("{e}: {at}"))?;
        assert_eq!((p.w, p.h), (FIRST_W.min(w), FIRST_H.min(h - BAR_H)), "{at}");
        for (name, bytes) in bad {
            let bak = app.join(format!("{name}.bak"));
            assert_eq!(
                std::fs::read(&bak).ok().as_deref(),
                Some(bytes),
                "{name}'s bytes moved aside"
            );
        }
        // A chat, kept as the last one and as the panes.
        let after = r.seq()?;
        let chat = open_chat(&r)?;
        let mut at = after;
        loop {
            let got = r.call(
                "wait_for",
                json!({"cond": {"event": "panes_kept", "after": at}, "timeout_ms": 20000}),
            )?;
            if got["event"]["data"]["panes"] == json!([chat]) {
                break;
            }
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
        }
        Ok(chat)
    })();
    let chat = steps.clone().unwrap_or_default();
    r.end(steps.map(|_| ()), "close");
    let read = |name: &str| -> Value {
        let bytes = std::fs::read(app.join(name)).unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            panic!(
                "{name} written anew: {e}: {:?}",
                String::from_utf8_lossy(&bytes)
            )
        })
    };
    let place: Place = serde_json::from_value(read("window.json")).unwrap();
    assert!(place.w >= 640.0 && place.h >= 400.0, "{place:?}");
    assert_eq!(read("panes.json")["panes"][0]["chat"], json!(chat));
    assert_eq!(read("last-chat.json")["chat"], json!(chat));
    for (name, bytes) in bad {
        assert_eq!(
            std::fs::read(app.join(format!("{name}.bak"))).unwrap(),
            bytes,
            "{name}.bak kept"
        );
    }
}

/// `cargo run` has no `.app` around the binary: the Dock and the menu bar still say
/// "Faustian" (the process and the bundle name) and show v2's icon, not
/// `faustian-app` and a command-line tool's icon.
#[cfg(target_os = "macos")]
#[test]
fn the_dock_and_the_menu_bar_say_faustian_with_v2s_icon() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("ready", 0)?;
        let id = r.call("app.identity", json!({}))?;
        assert_eq!(id["process"], "Faustian", "{id}");
        assert_eq!(id["bundle"], "Faustian", "{id}");
        assert_eq!(id["gaveIcon"], true, "{id}");
        // AppKit's own icon for a command-line tool is far from v2's (tens); v2's, scaled by
        // AppKit and drawn again, is within a few steps of it.
        let distance = id["iconDistance"]
            .as_f64()
            .ok_or(format!("no icon: {id}"))?;
        assert!(distance < 4.0, "the Dock's icon is not v2's: {id}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The preview app `ci/mac_preview_app.sh` builds (plan/13), here around this build's binary:
/// its `Info.plist` names it and gives it v2's icon, so the app leaves both alone; the hub runs
/// from the app's one binary as before. The binary is named as the app, so its processes (the
/// window's and the hub's) are "Faustian Preview" in Activity Monitor and `ps` too, never
/// `faustian-app`, and never the installed Faustian's "Faustian".
#[cfg(target_os = "macos")]
#[test]
fn the_preview_app_takes_its_name_and_icon_from_its_info_plist() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let out = s.dir.path().join("preview");
    let made = Command::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ci/mac_preview_app.sh"
    ))
    .args(["--exe", env!("CARGO_BIN_EXE_faustian-app"), "--out"])
    .arg(&out)
    .envs(s.own_env())
    .output()
    .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let app = out.join("Faustian Preview.app");
    assert!(app.join("Contents/Resources/icon.icns").is_file());
    let r = Run::start_exe(
        &s,
        &drv,
        &app.join("Contents/MacOS/Faustian Preview"),
        &[("LANG", "tr_TR.UTF-8"), ("LC_ALL", "")],
    );
    let steps = (|| {
        r.event("ready", 0)?;
        let id = r.call("app.identity", json!({}))?;
        assert_eq!(id["bundle"], "Faustian Preview", "{id}");
        assert_eq!(id["process"], "Faustian Preview", "{id}");
        assert_eq!(id["id"], "dev.faustian.preview", "{id}");
        assert_eq!(
            id["gaveIcon"], false,
            "the app put its own icon over the bundle's: {id}"
        );
        // The bundle's icon.icns is v2's icon too (its own small drawing: a few steps further
        // than the PNG scaled down, far from the generic icon's tens).
        let distance = id["iconDistance"]
            .as_f64()
            .ok_or(format!("no icon: {id}"))?;
        assert!(distance < 8.0, "the Dock's icon is not v2's: {id}");
        // The hub, started from the app's own binary (`--hubd`), answers, under its name.
        r.event("hub_ready", 0)?;
        let hub = s.hub_pid().ok_or("no hub")?;
        let ps = Command::new("ps")
            .args(["-o", "comm=", "-p", &hub.to_string()])
            .output()
            .map_err(|e| e.to_string())?;
        let comm = String::from_utf8_lossy(&ps.stdout).trim().to_string();
        assert!(
            comm.ends_with("/Contents/MacOS/Faustian Preview"),
            "the hub runs as {comm:?}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// How often the window made the island of `kind` anew after seq `after`.
#[cfg(any(target_os = "macos", windows))]
fn remade_of(r: &Run, after: u64, kind: &str) -> Result<usize, String> {
    Ok(r.call("events", json!({}))?
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["seq"].as_u64().unwrap_or(0) > after)
        .filter(|e| e["name"] == "island_remade" && e["data"]["island"] == kind)
        .count())
}

/// The shell's page answers a script and has its agents area.
#[cfg(any(target_os = "macos", windows))]
fn shell_answers(r: &Run) -> Result<(), String> {
    r.call(
        "island.wait_for",
        json!({"island": "shell", "selector": "#root", "text": "Yeni ajan", "timeout_ms": 20000}),
    )
    .map(drop)
    .map_err(|e| format!("the shell's page does not answer: {e}"))
}

/// The names of the app's events after seq `after`, in order.
#[cfg(any(target_os = "macos", windows))]
fn event_names(r: &Run, after: u64) -> Result<Vec<String>, String> {
    Ok(r.call("events", json!({}))?
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["seq"].as_u64().unwrap_or(0) > after)
        .filter_map(|e| e["name"].as_str().map(str::to_string))
        .collect())
}

/// The shell's page never asks for its first file (a web view that loads nothing, seen on
/// macOS; on Windows a build that holds its island thread, as a WebView2 controller that never
/// came did on a runner): the host gives it up and the window makes the island anew, once, which is said
/// (`island_remade`); that one is given up too. The window does not keep saying "yükleniyor"
/// over an empty pane: it says the page did not open, under the top bar, and its "Yeniden
/// dene" makes the island again, which starts.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_shell_page_that_never_starts_is_said_and_tried_again() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_ISLAND_NEVER", "shell")]);
    let steps = (|| {
        let gave_up = r.event("island_gave_up", 0)?;
        assert_eq!(gave_up["island"], "shell", "{gave_up}");
        assert_eq!(gave_up["remade"], 1, "{gave_up}");
        let remade = r.event("island_remade", 0)?;
        assert_eq!(
            (&remade["island"], &remade["n"]),
            (&json!("shell"), &json!(1))
        );
        let said: Vec<String> = event_names(&r, 0)?;
        let count = |name: &str| said.iter().filter(|e| *e == name).count();
        assert_eq!(count("island_remade"), 1, "made anew once: {said:?}");
        assert_eq!(count("island_gave_up"), 1, "{said:?}");
        assert_eq!(count("island_restarted"), 0, "never loaded again: {said:?}");
        assert!(!said.iter().any(|e| e == "ready"), "{said:?}");
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.page-failure", "text": "Faustian'ın sayfası açılamadı: bir kez yeniden denendi, yine başlamadı."}, "timeout_ms": 10000}),
        )
        .map_err(|e| format!("the window does not say the page did not open: {e}"))?;
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.button.page-retry", "text": "Yeniden dene"}, "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        r.call("click", json!({"test_id": "app.button.page-retry"}))?;
        assert_eq!(r.event("island_retried", after)?["island"], "shell");
        r.event("ready", after)
            .map_err(|e| format!("the page made again did not start: {e}"))?;
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.page-failure", "exists": false}, "timeout_ms": 10000}),
        )
        .map_err(|e| format!("the failure is still said after the page started: {e}"))?;
        // The shell works as any other: its agents area is there.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root", "text": "Yeni ajan", "timeout_ms": 20000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The shell's first web view never asks for its page, and the one the window makes in its
/// place does: the user is told nothing, the page is ready and works as any other.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_shell_page_that_did_not_start_is_made_anew_by_the_window() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_ISLAND_NEVER", "shell:once")]);
    let steps = (|| {
        let remade = r.event("island_remade", 0)?;
        assert_eq!(
            (&remade["island"], &remade["n"]),
            (&json!("shell"), &json!(1))
        );
        let before: Vec<String> = event_names(&r, 0)?;
        let at = |name: &str| before.iter().position(|e| e == name);
        assert!(
            at("ready").is_none_or(|ready| at("island_remade") < Some(ready)),
            "the first web view never started: {before:?}"
        );
        r.event("ready", 0)
            .map_err(|e| format!("the island made anew did not start: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root", "text": "Yeni ajan", "timeout_ms": 20000}),
        )?;
        let said: Vec<String> = event_names(&r, 0)?;
        assert!(
            !said
                .iter()
                .any(|e| e == "island_gave_up" || e == "announced"),
            "nothing is said of a page that opened: {said:?}"
        );
        assert_eq!(
            said.iter().filter(|e| *e == "island_remade").count(),
            1,
            "{said:?}"
        );
        let failure = r.call("query", json!({"test_id": "app.label.page-failure"}))?;
        assert_eq!(failure, json!([]), "no failure line");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Windows: a live chat's island thread is held by another island's build (the terminal's,
/// which never ends) and left. The chat's page is given up with it and made anew on the next
/// generation's thread, with the draft typed a moment before: the page sends its box to the
/// pane a second after the last key, too late here; what it saved as the box changed goes to
/// the new page. The shell, on the same thread, answers again too.
#[cfg(windows)]
#[test]
fn a_chat_made_anew_when_its_island_thread_is_left_has_its_draft_back() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_ISLAND_NEVER", "term:once")]);
    let steps = (|| {
        chat(&r, "merhaba")?;
        let draft = "yarım kalan mesaj ğüşiöç";
        let typed = r.call("island.type", json!({"selector": "#input", "text": draft}))?;
        assert_eq!(typed["value"], draft);
        // What the page saved as it was typed is with the host.
        saved_with_host(&r)?;
        let after = r.seq()?;
        r.call("key", json!({"keys": "ctrl-`"}))?;
        let gave_up = r.event("island_gave_up", after)?;
        assert_eq!(gave_up["island"], "term", "{gave_up}");
        r.event("chat_ready", after)?;
        assert_eq!(remade_of(&r, after, "chat")?, 1, "the chat made anew once");
        drawn(&r, "echo: merhaba")?;
        let input = r.call("island.query", json!({"selector": "#input"}))?;
        assert_eq!(input[0]["value"], draft, "the draft is back: {input}");
        shell_answers(&r)?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The same for a chat's page: the chat opens, its page never starts, not in the island the
/// window makes anew either, and the window says so; "Yeniden dene" makes the chat's island
/// again, bound to the same chat, and it is ready.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_chat_page_that_never_starts_is_said_and_tried_again() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_ISLAND_NEVER", "chat")]);
    let steps = (|| {
        let ready = r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let account = ready["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let after = r.seq()?;
        r.call("chat.start", json!({"account": account}))?;
        let chat = r.event("chat_started", after)?["chat"].clone();
        let gave_up = r.event("island_gave_up", after)?;
        assert_eq!(gave_up["island"], "chat", "{gave_up}");
        assert_eq!(gave_up["remade"], 1, "{gave_up}");
        let said = event_names(&r, after)?;
        assert!(
            !said.iter().any(|e| e == "chat_ready"),
            "the page never started"
        );
        // The chat's island alone (on Windows the shell is made anew too: its island thread
        // is the one the chat's build held).
        assert_eq!(
            remade_of(&r, after, "chat")?,
            1,
            "made anew once before it is said: {said:?}"
        );
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.page-failure", "text": "Sohbetin sayfası açılamadı: bir kez yeniden denendi, yine başlamadı."}, "timeout_ms": 10000}),
        )?;
        let again = r.seq()?;
        r.call("click", json!({"test_id": "app.button.page-retry"}))?;
        assert_eq!(r.event("island_retried", again)?["island"], "chat");
        let ready = r.event("chat_ready", again)?;
        assert_eq!(ready["chat"], chat, "{ready}");
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.page-failure", "exists": false}, "timeout_ms": 10000}),
        )?;
        shell_answers(&r)?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A chat's first web view never asks for its page, and the one the window makes in its
/// place does: it is bound to the same chat and ready, and the user is told nothing.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_chat_page_that_did_not_start_is_made_anew_by_the_window() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_ISLAND_NEVER", "chat:once")]);
    let steps = (|| {
        let ready = r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let account = ready["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let after = r.seq()?;
        r.call("chat.start", json!({"account": account}))?;
        let chat = r.event("chat_started", after)?["chat"].clone();
        let remade = r.event("island_remade", after)?;
        assert_eq!(
            (&remade["island"], &remade["n"]),
            (&json!("chat"), &json!(1))
        );
        let ready = r
            .event("chat_ready", after)
            .map_err(|e| format!("the chat's island made anew did not start: {e}"))?;
        assert_eq!(ready["chat"], chat, "bound to the same chat: {ready}");
        let said = event_names(&r, 0)?;
        assert!(
            !said
                .iter()
                .any(|e| e == "island_gave_up" || e == "announced"),
            "nothing is said of a page that opened: {said:?}"
        );
        let failure = r.call("query", json!({"test_id": "app.label.page-failure"}))?;
        assert_eq!(failure, json!([]), "no failure line");
        // The chat works: a message is answered in it.
        send(&r, "selam")?;
        drawn(&r, "selam")?;
        // So does the shell, though the chat's first build held the island thread it was on
        // (Windows).
        shell_answers(&r)?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Whether file `path` holds `text` within `limit`.
fn holds_within(path: &std::path::Path, text: &str, limit: Duration) -> bool {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut tick = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(limit, async {
            while !std::fs::read_to_string(path).is_ok_and(|s| s.contains(text)) {
                tick.tick().await;
            }
        })
        .await
        .is_ok()
    })
}

/// A streamed answer comes in tens of updates a second; the chat page gives them to v2 at most
/// once every 100 ms (the web view's memory grew with every drawing, and was not given back), and
/// an update that changes only the answer leaves the composer's bar as it was drawn. The answer is
/// whole at the end.
#[test]
fn a_streamed_answer_is_drawn_at_most_every_100_ms_and_leaves_the_bar_as_it_was() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        // When each update reached v2, from here on.
        r.call(
            "island.eval",
            json!({"js": "window.faGot = []; window.addEventListener('message', (e) => { \
                if (e.data && e.data.type === 'update') window.faGot.push(performance.now()); }); return true;"}),
        )?;
        // An answer of 60 lines, ended by itself (the stand-in's plain "slow" runs 30 s, as long
        // as one driver call may wait: on Windows its end came after it, run 52300296578); by
        // lines, not seconds, so line 12 comes before its end on a busy runner too.
        send(&r, "slow 60 lines")?;
        drawn(&r, "slow line 3")?;
        // The bar as drawn now, marked; still the same elements some pieces later.
        r.call(
            "island.eval",
            json!({"js": "document.querySelector('#bar .left').faMark = true; return true;"}),
        )?;
        drawn(&r, "slow line 12")?;
        let kept = r.call(
            "island.eval",
            json!({"js": "const l = document.querySelector('#bar .left'); return !!(l && l.faMark);"}),
        )?;
        assert_eq!(
            kept, true,
            "the bar was drawn again for a piece of the answer"
        );
        // The turn's end: the last line is there.
        turn_over(&r)?;
        let got = r.call(
            "island.eval",
            json!({"js": "const t = window.faGot; const gaps = t.slice(1).map((x, i) => x - t[i]); \
                return JSON.stringify({ n: t.length, least: gaps.length ? Math.min(...gaps) : null });"}),
        )?;
        let got: Value =
            serde_json::from_str(got.as_str().unwrap_or("{}")).map_err(|e| e.to_string())?;
        assert!(got["n"].as_u64().unwrap_or(0) > 5, "{got}");
        assert!(
            got["least"].as_f64().is_some_and(|g| g >= 80.0),
            "two updates reached v2 less than 100 ms apart: {got}"
        );
        let last = r.call(
            "island.eval",
            json!({"js": "const md = [...document.querySelectorAll('#log > .step > .md')].pop(); \
                return md ? md.innerText.trim().split(/\\s+/).slice(-3).join(' ') : null;"}),
        )?;
        assert!(
            last.as_str().is_some_and(|t| t.starts_with("slow line")),
            "{last}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An answer that grows is drawn again only from its first block that changed (a streaming
/// answer changes its last): the blocks before it keep their elements, a code block among them
/// its one copy button; one that only grew at its end ("iki" → "iki üç") keeps its element too,
/// what it got added to it; a change in an earlier block draws again from there.
#[test]
fn a_growing_answer_draws_again_only_its_blocks_that_changed() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // The chat's last update, and its answer, as they reached v2.
        r.call(
            "island.eval",
            json!({"js": "window.addEventListener('message', (e) => { const m = e.data; \
                if (!m || m.type !== 'update') return; window.faLast = m; \
                const a = (m.items || []).find((i) => i.kind === 'agent'); if (a) window.faAnswer = a; }); \
                return true;"}),
        )?;
        send(&r, "merhaba")?;
        drawn(&r, "echo: merhaba")?;
        turn_over(&r)?;
        let seen = r.call(
            "island.eval",
            json!({"js": "const u = window.faLast, a = window.faAnswer; \
                const say = (text) => window.dispatchEvent(new MessageEvent('message', \
                  { data: { ...u, full: false, items: [{ ...a, text }] } })); \
                const md = () => document.querySelector(`#log > [data-id=\"${a.id}\"] > .md`); \
                const marked = () => [...md().children].map((n) => !!n.faMark); \
                const mark = () => { for (const n of md().children) n.faMark = true; }; \
                say('bir\\n\\n```\\nx\\n```\\n\\niki'); mark(); \
                say('bir\\n\\n```\\nx\\n```\\n\\niki üç\\n\\n- dört'); \
                const grown = { marked: marked(), copies: md().querySelectorAll('pre > button.copy').length, \
                  text: [...md().children].map((n) => n.tagName + ':' + n.textContent) }; \
                mark(); say('BİR\\n\\n```\\nx\\n```\\n\\niki üç\\n\\n- dört'); \
                return JSON.stringify({ grown, first: marked() });"}),
        )?;
        let seen: Value = serde_json::from_str(seen.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {seen}"))?;
        assert_eq!(
            seen["grown"]["marked"],
            json!([true, true, true, false]),
            "only the new block is drawn; the one that grew keeps its element: {seen}"
        );
        assert_eq!(seen["grown"]["copies"], 1, "{seen}");
        assert_eq!(
            seen["grown"]["text"],
            json!(["P:bir", "PRE:Kopyalax", "P:iki üç", "UL:dört"]),
            "{seen}"
        );
        assert_eq!(
            seen["first"],
            json!([false, false, false, false]),
            "a change in the first block draws again from there: {seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A wait begun while the page has no element at all (a web view early in its load: WebView2 runs
/// the driver's script then) waits for one instead of failing: the driver watched the
/// `documentElement`, null then, and the browser threw "parameter 1 is not of type 'Node'".
#[test]
fn a_wait_begun_on_a_page_with_no_element_yet_waits_for_it() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // The page takes its element out; it puts it back itself a moment later.
        r.call(
            "island.eval",
            json!({"js": "const root = document.documentElement; document.removeChild(root); \
                setTimeout(() => document.appendChild(root), 300); return true;"}),
        )?;
        let got = r.call(
            "island.wait_for",
            json!({"selector": "#log", "timeout_ms": 10000,
                "until": "return document.getElementById('log') ? 'back' : null;"}),
        )?;
        assert_eq!(got["text"], json!("back"), "{got}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A streaming answer's lines (the stand-in's "slow": a numbered line every 50 ms, one paragraph)
/// are added to the page as they come: what the page builds over a turn grows with its lines, not
/// with its lines times its updates. v2 built the whole paragraph again at each update (every
/// line, every break), and the web view's memory grew by megabytes a turn. (The answer's lines
/// are read back by its breaks: a copy not in the page has no layout, so its `innerText` has no
/// line ends in Chromium's web view, Windows'.)
#[test]
fn a_streaming_answer_adds_its_new_lines_and_builds_nothing_again() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // Every node the log gets from now on, with all it holds.
        r.call(
            "island.eval",
            json!({"js": "window.faBuilt = 0; \
                const count = (n) => { let k = 1; const w = document.createTreeWalker(n); while (w.nextNode()) k++; return k; }; \
                new MutationObserver((rs) => { for (const r of rs) for (const n of r.addedNodes) window.faBuilt += count(n); }) \
                  .observe(document.getElementById('log'), { childList: true, subtree: true }); return true;"}),
        )?;
        send(&r, "slow")?;
        // A hundred lines (5 s of the stand-in's stream): enough to tell lines from lines times
        // updates, and well inside the wait on a loaded machine.
        drawn(&r, "slow line 100")?;
        let built = r.call("island.eval", json!({"js": "return window.faBuilt;"}))?;
        let built = built.as_u64().ok_or(format!("not a count: {built}"))?;
        let lines = r.call(
            "island.eval",
            json!({"js": "return (document.querySelector('#log .md').innerText.match(/slow line/g) || []).length;"}),
        )?;
        let lines = lines.as_u64().ok_or(format!("not a count: {lines}"))?;
        // What was added piece by piece is what the whole answer drawn at once is.
        let same = r.call(
            "island.eval",
            json!({"js": "const md = document.querySelector('#log .md'); \
                const c = md.cloneNode(true); c.querySelectorAll('button.copy').forEach((b) => b.remove()); \
                const t = c.cloneNode(true); t.querySelectorAll('br').forEach((b) => b.replaceWith('\\n')); \
                const text = t.textContent.trim().split('\\n'); \
                const fresh = document.createElement('div'); fresh.innerHTML = window.FaustianMarkdown.markdown(text.join('\\n')); \
                return c.innerHTML === fresh.innerHTML || ('drawn ' + c.innerHTML.slice(-120) + ' / fresh ' + fresh.innerHTML.slice(-120));"}),
        )?;
        assert_eq!(same, json!(true), "{same}");
        r.call("island.click", json!({"selector": "#go[data-act=cancel]"}))?;
        // A line is its text and its break; the user's message, the answer's frame, the bar and
        // the tail a few hundred more.
        assert!(
            built < 4 * lines + 400,
            "{built} nodes built for {lines} lines"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Updates that come together (a loaded machine hands the page several at once): a change of the
/// chat's state is not joined away. A turn that ran is drawn at work before its end, however fast
/// it ended, so its end is said ("Yarım kaldı" was not, under load: a11y.js tells a turn's end
/// only after it saw the turn at work).
#[test]
fn updates_that_come_together_still_draw_the_turn_at_work_before_its_end() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "merhaba")?;
        // From here on the page gets the chat's updates in bursts, every 300 ms; whether its
        // log ever showed the turn at work is noted.
        r.call(
            "island.eval",
            json!({"js": "const f = window.__faustian; const recv = f.receive.bind(f); let held = []; \
                f.receive = (env) => { if (!env || env.t !== 'chat.update') return recv(env); \
                  held.push(env); if (held.length === 1) setTimeout(() => { const h = held; held = []; h.forEach(recv); }, 300); }; \
                window.faAtWork = false; \
                new MutationObserver(() => { if (document.querySelector('#log > .tail.working')) window.faAtWork = true; }) \
                  .observe(document.getElementById('log'), { childList: true, subtree: true }); \
                return true;"}),
        )?;
        send(&r, "ikinci")?;
        drawn(&r, "echo: ikinci")?;
        turn_over(&r)?;
        let seen = r.call("island.eval", json!({"js": "return window.faAtWork;"}))?;
        assert_eq!(seen, true, "the turn was never drawn at work");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The hub dies in the middle of a turn: once it is back, the chat says that turn was cut short
/// ("Yarım kaldı" with "Devam et" on its last line, the hub's #383) instead of leaving the
/// half answer as if it were whole; so does its row in the list.
#[test]
fn a_turn_the_hub_died_in_says_it_was_cut_short() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "slow")?;
        drawn(&r, "slow line 2")?;
        // The hub writes a turn that starts (#383): one it dies in reads back cut short.
        assert!(
            holds_within(
                &s.home().join("chats").join("1.json"),
                "\"interrupted\"",
                Duration::from_secs(10)
            ),
            "the hub wrote the running turn"
        );
        let old = s.hub_pid().ok_or("no hub runs")?;
        let after = r.seq()?;
        // (Ended at once, as a crash would: `kill -9`, `taskkill /F` on Windows.)
        assert!(Scratch::kill(old), "the hub {old} was not ended");
        r.event("hub_back", after)?;
        let tail = r
            .call(
                "island.wait_for",
                json!({"selector": "#log .tail.outcome.interrupted", "text": "Yarım kaldı",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the cut turn's last line: {e}"))?;
        assert!(
            tail["text"]
                .as_str()
                .is_some_and(|t| t.contains("Devam et")),
            "{tail}"
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it", "text": "Yarım kaldı",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the list's row: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// ⌘\ (`pane.split`, Pencere > "Yan yana böl"): the chat shown before goes beside the shown
/// one, in its own island: the shown one on the left, the other on its right, neither under
/// the other, each at least 360 px wide, as tall as each other. Each has its own chat and
/// answers its own messages. The shell page lays them out (`areaData.panes`): the right panel
/// goes, design/'s layout bar is over them ("Izgara" pressed), each has design/'s pane head (its
/// name, tool and account, state, "Odakta aç", "Yan sohbeti kapat"), the one at work marked, and
/// each island is laid where the page said (`layout`'s `slots`). Showing the one on the right
/// (its row) focuses it where it is: the panes stay, the orange edge and the keyboard go to it;
/// ⌘W closes the shown one's pane, the other alone. Split again, the one beside's "Yan sohbeti
/// kapat" closes it, and its "Odakta aç" shows it alone. Split again: the bar's "Yığın" goes to
/// the window, which lays the stack out (the page shows the shown one alone) until ⌥⌘1; a click
/// on the one beside's head takes it to work (the panes stay); the shown one's "Yan sohbeti kapat" leaves the other alone; the
/// bar's "Böl" is ⌘\ (with the one shown before beside already: nothing). Pictures of each go
/// to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn two_chats_are_shown_side_by_side() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let steps = (|| {
        opening_size(&r)?;
        let first = chat(&r, "birinci")?;
        let second = chat(&r, "ikinci")?;
        assert_ne!(first, second);
        let picture = |island: &str, step: &str| {
            r.call(
                "island.snapshot",
                json!({"island": island, "path": look.join(format!("split-{step}-{island}.png")),
                    "timeout_ms": 20000}),
            )
        };
        let place = |island: &str, step: &str| -> Result<[f64; 4], String> {
            let got = picture(island, step)?;
            got["place"]
                .as_array()
                .and_then(|p| p.iter().map(Value::as_f64).collect::<Option<Vec<_>>>())
                .map(|p| [p[0], p[1], p[2], p[3]])
                .ok_or_else(|| format!("{island} has no place: {got}"))
        };
        let alone = place("chat", "1")?;
        // Alone again: the page says the shown one's place is the whole column once more (a
        // `chat_slot` as wide as it was alone), after the split's.
        let whole_again = |after: u64| -> Result<(), String> {
            let mut at = after;
            loop {
                let done = r.call(
                    "wait_for",
                    json!({"cond": {"event": "chat_slot", "after": at}, "timeout_ms": 20000}),
                )?;
                if done["event"]["data"]["slot"]["w"].as_f64() == Some(alone[2]) {
                    return Ok(());
                }
                at = done["event"]["seq"]
                    .as_u64()
                    .ok_or("an event without its seq")?;
            }
        };

        let after = r.seq()?;
        r.call("menu.run", json!({"name": "Yan yana böl"}))?;
        let side = r.event("chat_side", after)?;
        assert_eq!(side["chat"], first.as_str(), "{side}");
        let ready = r.event("chat_ready", after)?;
        assert_eq!(
            (ready["chat"].as_str(), ready["side"].as_bool()),
            (Some(first.as_str()), Some(true)),
            "{ready}"
        );
        r.call(
            "island.wait_for",
            json!({"island": "side", "selector": "#log", "text": "echo: birinci",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the chat beside has not its own: {e}"))?;
        let (left, right) = (place("chat", "2")?, place("side", "2")?);
        picture("shell", "2")?;
        if RENDERS {
            r.call(
                "window.render",
                json!({"path": look.join("split-2-window.png")}),
            )?;
        }
        assert_eq!(
            left[0], alone[0],
            "the shown one starts where it did: {left:?}"
        );
        assert!(
            left[0] + left[2] <= right[0],
            "side by side: {left:?} {right:?}"
        );
        assert!(left[2] >= 360.0 && right[2] >= 360.0, "{left:?} {right:?}");
        assert_eq!(
            (left[1], left[3]),
            (right[1], right[3]),
            "as tall as each other"
        );
        // The page's two columns, each with its head; no right panel. The islands are where it
        // laid them: the same widths, as far apart.
        let page = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const m = document.querySelector('#root .ajanlar.ajan'); \
                const at = (e) => { const b = e.getBoundingClientRect(); return [Math.round(b.left), Math.round(b.width)]; }; \
                const side = m.querySelector('.fa-pane:not(.fa-focus)'); \
                return { split: m.classList.contains('fa-panes'), ctxp: !!m.querySelector('.ctxp'), \
                  over: document.documentElement.scrollHeight - innerHeight, \
                  bar: [...m.querySelectorAll('.fa-pn-bar h2, .fa-pn-bar .meta, .fa-seg [aria-pressed=\"true\"]')].map(e => e.textContent), \
                  slots: [...m.querySelectorAll('.fa-pn-grid > .panel.chat > .slot')].map(at), \
                  head: side && [side.dataset.chat, side.querySelector('.pane-head h2').textContent, \
                    side.querySelector('.pane-head .fa-meta').textContent, \
                    side.querySelector('.pane-head .st').textContent, \
                    [...side.querySelectorAll('.pane-head .acts button')].map(b => b.getAttribute('aria-label'))], \
                  focus: [...m.querySelectorAll('.fa-pane.fa-focus h2')].map(h => h.textContent) };"}),
        )?;
        assert_eq!(
            (&page["split"], &page["ctxp"]),
            (&json!(true), &json!(false)),
            "{page}"
        );
        // As tall as the window, not a pixel more: a page that could be scrolled has a 15 px
        // scrollbar on macOS and Windows (classic ones), and its columns are narrower by that.
        assert_eq!(
            page["over"], 0,
            "the page is taller than the window: {page}"
        );
        assert_eq!(
            page["bar"],
            json!(["Ajanlar", "2 bölme", "Izgara"]),
            "{page}"
        );
        assert_eq!(
            page["head"],
            json!([
                first,
                "Sohbet 1",
                "Claude Code · claude",
                "Bitti",
                ["Odakta aç", "Yan sohbeti kapat"]
            ]),
            "{page}"
        );
        assert_eq!(
            page["focus"],
            json!(["Sohbet 2"]),
            "the shown one is at work: {page}"
        );
        let slots = page["slots"].as_array().cloned().unwrap_or_default();
        assert_eq!(slots.len(), 2, "{page}");
        let x = |i: usize, k: usize| slots[i][k].as_f64().unwrap_or(-1.0);
        assert_eq!(
            (left[2], right[2], right[0] - left[0]),
            (x(0, 1), x(1, 1), x(1, 0) - x(0, 0)),
            "where the page laid them: {page} {left:?} {right:?}"
        );
        assert!(
            !r.call("island.eval", json!({"island": "chat", "js": "return document.getElementById('log').textContent;"}))?
                .as_str()
                .unwrap_or_default()
                .contains("echo: birinci"),
            "the shown one keeps its own chat"
        );
        // The page's next state is kept, to draw more panes from it below.
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "window.addEventListener('message', (e) => { \
                if (e.data && e.data.type === 'state' && !e.data.__u93) window.__lastState = e.data; }); return true;"}),
        )?;
        // Each answers its own.
        r.call(
            "island.type",
            json!({"island": "side", "selector": "#input", "text": "yandaki"}),
        )?;
        r.call("island.click", json!({"island": "side", "selector": "#go"}))?;
        r.call(
            "island.wait_for",
            json!({"island": "side", "selector": "#log", "text": "echo: yandaki",
                "timeout_ms": 20000}),
        )?;
        send(&r, "soldaki")?;
        drawn(&r, "echo: soldaki")?;

        // More panes than the window has yet, and the other layouts, as the page draws them
        // from the pane's state (its last one, with four more chats like the first): each
        // state drawn and read in one go, then the last one again.
        let more = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const s0 = window.__lastState; if (!s0) return 'no state'; \
                const chats = [...s0.chats, ...Array.from({ length: 11 }, (_, k) => k + 3).map(i => ({ ...s0.chats[0], id: 'fake:' + i, name: 'Sohbet ' + i }))]; \
                const check = (n, layout) => { \
                  const ids = chats.slice(0, n).map(c => c.id); \
                  window.dispatchEvent(new MessageEvent('message', { data: { ...s0, __u93: true, chats, \
                    areaData: { ...s0.areaData, panes: { chats: ids, focused: ids[1], layout } } }, origin: location.origin })); \
                  const m = document.querySelector('#root .ajanlar.ajan.fa-panes'); if (!m) return 'not drawn'; \
                  const g = m.querySelector('.fa-pn-grid'); \
                  const box = (e) => { const b = e.getBoundingClientRect(); return [Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height)]; }; \
                  return { layout: m.querySelector('.fa-pn').dataset.layout, \
                    bar: [...m.querySelectorAll('.fa-pn-bar .meta, .fa-seg [aria-pressed=\"true\"]')].map(e => e.textContent), \
                    panes: [...g.querySelectorAll(':scope > .panel.chat')].map(p => [p.querySelector('h1, h2').textContent, p.classList.contains('fa-focus'), ...box(p)]), \
                    strips: [...m.querySelectorAll('.fa-strip b')].map(b => b.textContent), \
                    slots: [...g.querySelectorAll('.slot[data-pane]')].map(s => Number(s.dataset.pane)) }; }; \
                const out = { names: chats.slice(0, 3).map(c => c.name), grid3: check(3, 'grid'), grid4: check(4, 'grid'), grid6: check(6, 'grid'), \
                  grid7: check(7, 'grid'), grid9: check(9, 'grid'), grid10: check(10, 'grid'), grid13: check(13, 'grid'), stack9: check(9, 'stack'), \
                  stack: check(3, 'stack'), focus: check(3, 'focus') }; \
                window.dispatchEvent(new MessageEvent('message', { data: s0, origin: location.origin })); return out;"}),
        )?;
        let panes = |k: &str| more[k]["panes"].as_array().cloned().unwrap_or_default();
        let n = |p: &Value, i: usize| p[i].as_f64().unwrap_or(-1.0);
        // Three: the first two rows tall beside the other two, the second at work.
        let g3 = panes("grid3");
        assert_eq!(g3.len(), 3, "{more}");
        assert_eq!(
            (&more["grid3"]["bar"], g3[1][1].as_bool()),
            (&json!(["3 bölme", "Izgara"]), Some(true)),
            "{more}"
        );
        assert!(
            n(&g3[0], 5) > n(&g3[1], 5) * 1.8
                && n(&g3[1], 2) == n(&g3[2], 2)
                && n(&g3[1], 3) < n(&g3[2], 3),
            "{more}"
        );
        // Four: two by two. Six: three columns, two rows.
        let tops_lefts = |k: &str| {
            let p = panes(k);
            let mut l: Vec<i64> = p.iter().map(|x| n(x, 2) as i64).collect();
            let mut t: Vec<i64> = p.iter().map(|x| n(x, 3) as i64).collect();
            l.sort();
            l.dedup();
            t.sort();
            t.dedup();
            (p.len(), l.len(), t.len())
        };
        assert_eq!(tops_lefts("grid4"), (4, 2, 2), "{more}");
        assert_eq!(tops_lefts("grid6"), (6, 3, 2), "{more}");
        // Seven to nine: three by three; ten to twelve: four columns; more: ⌈√n⌉ (`ui.maxPanes`
        // raised). A stack of nine is still one pane and its strips.
        assert_eq!(tops_lefts("grid7"), (7, 3, 3), "{more}");
        assert_eq!(tops_lefts("grid9"), (9, 3, 3), "{more}");
        assert_eq!(tops_lefts("grid10"), (10, 4, 3), "{more}");
        assert_eq!(tops_lefts("grid13"), (13, 4, 4), "{more}");
        assert_eq!(
            (
                panes("stack9").len(),
                more["stack9"]["strips"].as_array().map(Vec::len)
            ),
            (1, Some(8)),
            "{more}"
        );
        // In a window under 1120 px, two columns: nine in five rows.
        r.call("window.resize", json!({"w": 1000.0, "h": 800.0}))?;
        let mut narrow = Value::Null;
        for _ in 0..500 {
            narrow = r.call(
                "island.eval",
                json!({"island": "shell", "js": "if (innerWidth > 1000) return null; const s0 = window.__lastState; \
                    const chats = [...s0.chats, ...Array.from({ length: 7 }, (_, k) => k + 3).map(i => ({ ...s0.chats[0], id: 'fake:' + i, name: 'Sohbet ' + i }))]; \
                    const ids = chats.slice(0, 9).map(c => c.id); \
                    window.dispatchEvent(new MessageEvent('message', { data: { ...s0, __u93: true, chats, \
                      areaData: { ...s0.areaData, panes: { chats: ids, focused: ids[0], layout: 'grid' } } }, origin: location.origin })); \
                    const g = document.querySelector('#root .ajanlar.ajan.fa-panes .fa-pn-grid'); \
                    const b = [...g.querySelectorAll(':scope > .panel.chat')].map(p => p.getBoundingClientRect()); \
                    const out = [b.length, new Set(b.map(x => Math.round(x.left))).size, new Set(b.map(x => Math.round(x.top))).size]; \
                    window.dispatchEvent(new MessageEvent('message', { data: s0, origin: location.origin })); return out;"}),
            )?;
            if !narrow.is_null() {
                break;
            }
        }
        assert_eq!(narrow, json!([9, 2, 5]), "nine panes under 1120 px");
        opening_size(&r)?;
        // A stack: the one at work, the others as strips; only it has a place.
        assert_eq!(
            (
                &more["stack"]["layout"],
                &more["stack"]["strips"],
                &more["stack"]["slots"],
                &more["stack"]["bar"][1]
            ),
            (
                &json!("stack"),
                &json!([more["names"][0], more["names"][2]]),
                &json!([1]),
                &json!("Yığın")
            ),
            "{more}"
        );
        assert_eq!(panes("stack").len(), 1, "{more}");
        // Focus: the one at work alone, under the chat's own head.
        assert_eq!(
            (&more["focus"]["panes"][0][0], &more["focus"]["slots"]),
            (&more["names"][1], &json!([1])),
            "{more}"
        );

        // Their pictures, when they are asked for.
        if std::env::var_os("FAUSTIAN_LOOK_DIR").is_some() {
            for (n, layout) in [
                (4, "grid"),
                (6, "grid"),
                (9, "grid"),
                (3, "stack"),
                (3, "focus"),
            ] {
                r.call(
                    "island.eval",
                    json!({"island": "shell", "js": format!("const s0 = window.__lastState; \
                        const chats = [...s0.chats, ...Array.from({{ length: 7 }}, (_, k) => k + 3).map(i => ({{ ...s0.chats[0], id: 'fake:' + i, name: 'Sohbet ' + i }}))]; \
                        const ids = chats.slice(0, {n}).map(c => c.id); \
                        window.dispatchEvent(new MessageEvent('message', {{ data: {{ ...s0, __u93: true, chats, \
                          areaData: {{ ...s0.areaData, panes: {{ chats: ids, focused: ids[1], layout: '{layout}' }} }} }}, origin: location.origin }})); return true;")}),
                )?;
                picture("shell", &format!("{layout}{n}"))?;
            }
            r.call(
                "island.eval",
                json!({"island": "shell", "js": "window.dispatchEvent(new MessageEvent('message', { data: window.__lastState, origin: location.origin })); return true;"}),
            )?;
        }

        // The row of the one on the right (of the two, the one not shown): it is focused where
        // it is, no island is made; the panes stay (its island on the right, the other's left).
        let after = r.seq()?;
        let clicked = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const rows = document.querySelectorAll('#root .ajan .inbox .list .it:not(.on)'); \
                if (rows.length !== 1) return rows.length; rows[0].click(); return 'clicked';"}),
        )?;
        assert_eq!(clicked, "clicked", "one row not shown");
        let swapped = r.event("chat_side", after)?;
        assert_eq!(
            (swapped["chat"].as_str(), swapped["swapped"].as_bool()),
            (Some(second.as_str()), Some(true)),
            "{swapped}"
        );
        drawn(&r, "echo: yandaki")?;
        assert_eq!(swapped["panes"], json!([second, first]), "{swapped}");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane.fa-focus .pane-head h2",
                "text": "Sohbet 1", "timeout_ms": 10000}),
        )?;
        assert_eq!(
            (place("chat", "2b")?, place("side", "2b")?),
            (right, left),
            "the panes stay where they were"
        );

        // ⌘W (`pane.close`): the shown one's pane goes (Sohbet 1, on the right); the other is
        // shown alone.
        let after = r.seq()?;
        let chord = if cfg!(target_os = "macos") {
            "cmd-\\"
        } else {
            "ctrl-\\"
        };
        let close = if cfg!(target_os = "macos") {
            "cmd-w"
        } else {
            "ctrl-w"
        };
        r.call("key", json!({"keys": close}))?;
        let gone = r.event("chat_side", after)?;
        assert_eq!(
            (&gone["chat"], &gone["closed"], &gone["panes"]),
            (&Value::Null, &json!(first), &json!([second])),
            "{gone}"
        );
        drawn(&r, "echo: soldaki")?;
        whole_again(after)?;
        assert_eq!(place("chat", "3")?, alone);
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajanlar.ajan:not(.fa-panes) > .ctxp",
                "timeout_ms": 10000}),
        )?;

        // Split again (Sohbet 2 shown, Sohbet 1 beside it): the one beside's "Yan sohbeti kapat"
        // closes it.
        let head = |op: &str| -> Result<(), String> {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("#root .ajan .fa-pane:not(.fa-focus) .pane-head .fa-{op}")}),
            )?;
            Ok(())
        };
        let after = r.seq()?;
        r.call("key", json!({"keys": chord}))?;
        assert_eq!(r.event("chat_side", after)?["chat"], first.as_str());
        let after = r.seq()?;
        head("paneClose")?;
        assert!(r.event("chat_side", after)?["chat"].is_null());
        drawn(&r, "echo: soldaki")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajanlar.ajan:not(.fa-panes) > .ctxp",
                "timeout_ms": 10000}),
        )?;

        // And again: its "Odakta aç" shows it alone (focus) where it is in the order, the layout
        // is focus and the other is not drawn; ⌥⌘1 the grid again, and the other's "Yan sohbeti
        // kapat" leaves the shown one alone.
        let after = r.seq()?;
        r.call("key", json!({"keys": chord}))?;
        assert_eq!(r.event("chat_side", after)?["chat"], first.as_str());
        let after = r.seq()?;
        head("paneExpand")?;
        let swapped = r.event("chat_side", after)?;
        assert_eq!(swapped["swapped"], true, "{swapped}");
        assert_eq!(r.event("pane_layout", after)?["layout"], "focus");
        drawn(&r, "echo: yandaki")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-panes .fa-pn[data-layout=\"focus\"]",
                "timeout_ms": 10000}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it.on .nm", "text": "Sohbet 1",
                "timeout_ms": 10000}),
        )?;
        let mut at = after;
        loop {
            let got = r.call(
                "wait_for",
                json!({"cond": {"event": "chat_slots", "after": at}, "timeout_ms": 20000}),
            )?;
            // Only the shown one has a place (where it is in the order: second).
            let slots = &got["event"]["data"]["slots"];
            if slots[0].is_null() && !slots[1].is_null() {
                break;
            }
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
        }
        assert!(place("side", "f").is_err(), "focus: the other not drawn");
        // Its head has v2's "Bağlam N%" here too once its agent says it (52 000 of 200 000
        // tokens), as the chat's bar has it, its number not cut.
        send(&r, "usage?")?;
        drawn(&r, "echo: usage?")?;
        r.call(
            "island.wait_for",
            json!({"selector": "#bar .ctx", "text": "Bağlam %26", "timeout_ms": 20000}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-panes .fa-pn[data-layout=\"focus\"] .chead .chip.fa-ctx",
                "text": "Bağlam 26%", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("focus: no \"Bağlam 26%\" in the head: {e}"))?;
        let ctx = r.call(
            "island.eval",
            json!({"island": "shell", "js": CONTEXT_CHIP_JS}),
        )?;
        assert!(ctx == "whole" || ctx == "folded", "focus: Bağlam is {ctx}");
        turn_over(&r)?;
        let after = r.seq()?;
        r.call(
            "key",
            json!({"keys": if cfg!(target_os = "macos") { "alt-cmd-1" } else { "alt-shift-1" }}),
        )?;
        assert_eq!(r.event("pane_layout", after)?["layout"], "grid");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane:not(.fa-focus) .pane-head .fa-paneClose",
                "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        head("paneClose")?;
        assert!(r.event("chat_side", after)?["chat"].is_null());
        whole_again(after)?;
        assert_eq!(place("chat", "4")?, alone);

        // Split again (Sohbet 1 shown, Sohbet 2 beside it): the bar's "Yığın" is the window's,
        // which tells the page: it draws the shown one large, the other as a strip, until ⌥⌘1.
        let after = r.seq()?;
        r.call("key", json!({"keys": chord}))?;
        assert_eq!(r.event("chat_side", after)?["chat"], second.as_str());
        let bar = |what: &str| {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("#root .ajan.fa-panes .fa-pn-bar {what}")}),
            )
        };
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-panes .fa-pn-bar .fa-seg-stack",
                "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        bar(".fa-seg-stack")?;
        assert_eq!(r.event("pane_layout", after)?["layout"], "stack");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-panes .fa-pn[data-layout=\"stack\"] .fa-pn-strips .fa-strip",
                "text": "Sohbet 2", "timeout_ms": 10000}),
        )?;
        let grid = if cfg!(target_os = "macos") {
            "alt-cmd-1"
        } else {
            "alt-shift-1"
        };
        let after = r.seq()?;
        r.call("key", json!({"keys": grid}))?;
        assert_eq!(r.event("pane_layout", after)?["layout"], "grid");
        // A click on the one beside's head: it is at work where it is; the panes stay.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane:not(.fa-focus) .pane-head h2",
                "text": "Sohbet 2", "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane:not(.fa-focus) .pane-head h2"}),
        )?;
        assert_eq!(r.event("pane_focus", after)?["chat"], second.as_str());
        let swapped = r.event("chat_side", after)?;
        assert_eq!(swapped["swapped"], true, "{swapped}");
        drawn(&r, "echo: soldaki")?;
        // The bar's "Böl" is ⌘\: the one shown before is beside already, so nothing.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane.fa-focus .pane-head h2",
                "text": "Sohbet 2", "timeout_ms": 10000}),
        )?;
        let after = r.seq()?;
        bar(".fa-pn-split")?;
        let none = r.event("chat_side", after)?;
        assert_eq!(
            (&none["chat"], &none["why"]),
            (&Value::Null, &json!("nothing")),
            "{none}"
        );
        // The shown one's (Sohbet 2's) "Yan sohbeti kapat": the other one alone.
        let after = r.seq()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane.fa-focus .pane-head .fa-paneClose"}),
        )?;
        r.event("chat_side", after)?;
        drawn(&r, "echo: yandaki")?;
        whole_again(after)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it.on .nm", "text": "Sohbet 1",
                "timeout_ms": 10000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// More than two panes (⌘\ once a chat beside each other): in the grid the shown chat's pane is
/// as tall as the two beside it, which are one over the other on its right, none under another.
/// ⌥⌘→ focuses the next pane where it is (the panes stay; it is shown, the orange edge and the
/// keyboard go to it), and ⌥⌘← the one before.
/// ⌥⌘2 (stack) and ⌥⌘3 (focus) draw the shown one alone at the slot, the others not; ⌥⌘1 is the
/// grid again. Six panes at most: a seventh makes it a stack instead. All six are kept live here.
/// Pictures of each go to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn more_panes_share_the_window_as_a_grid_a_stack_or_one_in_focus() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    let mac = cfg!(target_os = "macos");
    let chord = |mac_keys: &str, other: &str| {
        if mac {
            mac_keys.to_string()
        } else {
            other.to_string()
        }
    };
    let steps = (|| {
        opening_size(&r)?;
        let place = |island: &str, step: &str| -> Result<Option<[f64; 4]>, String> {
            let path = match look.as_ref() {
                Some(l) => {
                    std::fs::create_dir_all(l).map_err(|e| e.to_string())?;
                    l.join(format!("panes-{step}-{}.png", island.replace(':', "")))
                }
                None => s
                    .dir
                    .path()
                    .join(format!("{}.png", island.replace(':', ""))),
            };
            // A pane not drawn: the driver says it is hidden (no picture, no place).
            let got = match r.call(
                "island.snapshot",
                json!({"island": island, "path": path, "timeout_ms": 20000}),
            ) {
                Err(e) if e.contains(": hidden: ") => return Ok(None),
                got => got?,
            };
            Ok(got["place"].as_array().and_then(|p| {
                let p: Vec<f64> = p.iter().filter_map(Value::as_f64).collect();
                (p.len() == 4).then(|| [p[0], p[1], p[2], p[3]])
            }))
        };
        // Every pane live: this is about where they go, not which sleep (`ui.liveIslands` is
        // 4 by default; see `panes_over_the_live_islands_sleep_and_wake_when_shown`).
        r.call("limits.set", json!({"key": "ui.liveIslands", "value": 6}))?;
        // A new chat shown, then ⌘\: the one shown before gets a pane after the others.
        let split = || -> Result<Value, String> {
            let after = r.seq()?;
            r.call("key", json!({"keys": chord("cmd-\\", "ctrl-\\")}))?;
            let side = r.event("chat_side", after)?;
            if !side["chat"].is_null() {
                r.call(
                    "wait_for",
                    json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
                )?;
            }
            Ok(side)
        };
        // The page's places for the panes after event `after`, once they are `n` and drawn
        // (`Some`) or not as `shown` says, in order.
        let laid = |after: u64, shown: &[bool]| -> Result<Vec<Value>, String> {
            let mut at = after;
            loop {
                let got = r.call(
                    "wait_for",
                    json!({"cond": {"event": "chat_slots", "after": at}, "timeout_ms": 20000}),
                )?;
                let slots = got["event"]["data"]["slots"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                if slots.len() == shown.len()
                    && slots.iter().zip(shown).all(|(s, on)| s.is_null() != *on)
                {
                    return Ok(slots);
                }
                at = got["event"]["seq"].as_u64().ok_or("no seq")?;
            }
        };
        let c1 = chat(&r, "bir")?;
        let c2 = chat(&r, "iki")?;
        let c3 = chat(&r, "üç")?;
        assert_eq!(split()?["panes"], json!([c3, c2]));
        // Sohbet 1's row: it is shown in Sohbet 3's place; ⌘\ gives Sohbet 3 a pane again.
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "const it = [...document.querySelectorAll('#root .ajan .list .it')] \
                .find((i) => i.querySelector('.nm').textContent === 'Sohbet 1'); it.click(); return true;"}),
        )?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: bir")?;
        let after = r.seq()?;
        assert_eq!(split()?["panes"], json!([c1, c2, c3]));
        // The page lays the three out, each under its head.
        laid(after, &[true, true, true])?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-panes .fa-pn[data-layout=\"grid\"] .fa-pane:nth-child(3) .pane-head h2",
                "text": "Sohbet 3", "timeout_ms": 20000}),
        )?;
        let (a, b, c) = (
            place("chat", "1")?.ok_or("the shown one has no place")?,
            place("side", "1")?.ok_or("the second has no place")?,
            place("side:2", "1")?.ok_or("the third has no place")?,
        );
        if let Some(l) = look.as_ref() {
            if RENDERS {
                r.call(
                    "window.render",
                    json!({"path": l.join("panes-1-window.png")}),
                )?;
            }
            place("shell", "1")?;
            std::fs::write(
                l.join("panes-1-places.json"),
                json!({"chat": a, "side": b, "side:2": c}).to_string(),
            )
            .map_err(|e| e.to_string())?;
        }
        // The first two rows tall: its top the second's, its bottom the third's (to a pixel:
        // the page's places are each rounded).
        assert!(
            a[1] == b[1] && (a[1] + a[3] - (c[1] + c[3])).abs() <= 1.0,
            "the shown one as tall as the two: {a:?} {b:?} {c:?}"
        );
        assert!(a[0] + a[2] <= b[0], "side by side: {a:?} {b:?}");
        assert_eq!(
            (b[0], b[2]),
            (c[0], c[2]),
            "one over the other: {b:?} {c:?}"
        );
        assert!(b[1] + b[3] <= c[1], "{b:?} {c:?}");
        assert!(a[2] >= 360.0 && b[2] >= 360.0, "{a:?} {b:?}");
        for (island, text) in [("side", "echo: iki"), ("side:2", "echo: üç")] {
            r.call(
                "island.wait_for",
                json!({"island": island, "selector": "#log", "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{island} has not its own chat: {e}"))?;
        }

        // ⌥⌘→: Sohbet 2 is focused in its own cell, the panes stay; ⌥⌘←: back.
        let turn = |keys: String| -> Result<(Value, Value), String> {
            let after = r.seq()?;
            r.call("key", json!({"keys": keys}))?;
            loop {
                let side = r.event("chat_side", after)?;
                if side["swapped"] == true {
                    return Ok((side["panes"].clone(), side["focused"].clone()));
                }
            }
        };
        assert_eq!(
            turn(chord("alt-cmd-right", "alt-shift-right"))?,
            (json!([c1, c2, c3]), json!(c2))
        );
        drawn(&r, "echo: iki")?;
        assert_eq!(
            (place("chat", "2")?, place("side", "2")?),
            (Some(b), Some(a)),
            "the shown one in its own cell, the first where it was"
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-pane.fa-focus .pane-head h2",
                "text": "Sohbet 2", "timeout_ms": 10000}),
        )?;
        assert_eq!(
            turn(chord("alt-cmd-left", "alt-shift-left"))?,
            (json!([c1, c2, c3]), json!(c1))
        );
        drawn(&r, "echo: bir")?;
        assert_eq!(place("chat", "2b")?, Some(a));

        // ⌥⌘2, ⌥⌘3: the page draws the stack (the shown one large, the others as strips) and
        // focus (the shown one alone): the shown one where it laid it, the others not drawn;
        // ⌥⌘1: the grid again.
        for (keys, layout, step, page) in [
            (
                chord("alt-cmd-2", "alt-shift-2"),
                "stack",
                "3",
                ".fa-pn-strips .fa-strip",
            ),
            (
                chord("alt-cmd-3", "alt-shift-3"),
                "focus",
                "4",
                ".fa-pn-grid > .panel.chat",
            ),
        ] {
            let after = r.seq()?;
            r.call("key", json!({"keys": keys}))?;
            let said = r.event("pane_layout", after)?;
            assert_eq!(
                (&said["layout"], &said["panes"]),
                (&json!(layout), &json!([c1, c2, c3])),
                "{said}"
            );
            let slots = laid(after, &[true, false, false])?;
            let at = |k: &str| slots[0][k].as_f64().unwrap_or(-1.0);
            let page_at = [at("x"), at("y"), at("w"), at("h")];
            let drawn_in = r.call(
                "island.eval",
                json!({"island": "shell", "js": format!("return document.querySelectorAll('#root .ajan.fa-panes .fa-pn[data-layout=\"{layout}\"] {page}').length;")}),
            )?;
            assert_eq!(
                drawn_in,
                json!(if layout == "stack" { 2 } else { 1 }),
                "{layout}: the page's own"
            );
            assert_eq!(
                place("chat", step)?,
                Some(page_at),
                "{layout}: the shown one where the page laid it"
            );
            assert!(
                page_at[2] > a[2],
                "{layout}: larger than a cell: {page_at:?} {a:?}"
            );
            assert_eq!(place("side", step)?, None, "{layout}: the others not drawn");
            // One not drawn has no picture, and the driver says so at once, as it does for any
            // call to it: WebView2 never answers a hidden web view's `CapturePreview`.
            let none = r.call(
                "island.snapshot",
                json!({"island": "side", "path": s.dir.path().join("none.png"), "timeout_ms": 2000}),
            );
            assert!(
                none.as_ref().is_err_and(|e| e.contains(": hidden: ")),
                "{layout}: {none:?}"
            );
            let none = r.raw(
                "island.eval",
                json!({"island": "side", "js": "return 1;", "timeout_ms": 2000}),
            );
            assert!(
                none.as_ref().is_err_and(|e| e.contains(": hidden: ")),
                "{layout}: {none:?}"
            );
        }
        let after = r.seq()?;
        r.call("key", json!({"keys": chord("alt-cmd-1", "alt-shift-1")}))?;
        assert_eq!(r.event("pane_layout", after)?["layout"], "grid");
        laid(after, &[true, true, true])?;
        assert_eq!(place("chat", "5")?, Some(a));

        // Up to six panes; a seventh makes it a stack, no pane is added.
        for (n, text) in ["dört", "beş", "altı"].into_iter().enumerate() {
            chat(&r, text)?;
            let side = split()?;
            assert_eq!(
                side["panes"].as_array().map(Vec::len),
                Some(n + 4),
                "{side}"
            );
        }
        chat(&r, "yedi")?;
        let after = r.seq()?;
        let limit = split()?;
        assert_eq!(
            (
                &limit["why"],
                &limit["layout"],
                limit["panes"].as_array().map(Vec::len)
            ),
            (&json!("limit"), &json!("stack"), Some(6)),
            "{limit}"
        );
        laid(after, &[true, false, false, false, false, false])?;
        assert_eq!(place("side", "6")?, None, "a stack: the others not drawn");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Six chats side by side, each on its own account (F-CHAT-5): six accounts signed in under the
/// test's own root, a chat started on each and put beside the others (⌘\), the grid lays out six
/// panes, each drawn; in each pane its chat's agent says the account folder it runs with (the
/// stand-in's "account?"), six different ones, and the hub has each chat on its account.
#[test]
fn six_chats_side_by_side_each_run_on_their_own_account() {
    const ACCOUNTS: [&str; 6] = [
        "claude", "claude-2", "claude-3", "claude-4", "claude-5", "claude-6",
    ];
    let s = Scratch::new();
    for account in ACCOUNTS {
        s.sign_in(account);
    }
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        opening_size(&r)?;
        // Every pane live (`ui.liveIslands` is 4 by default).
        r.call("limits.set", json!({"key": "ui.liveIslands", "value": 6}))?;
        let ready = r.event("hub_ready", 0)?;
        assert_eq!(ready["accounts"], json!(ACCOUNTS), "{ready}");
        let keys = if cfg!(target_os = "macos") {
            "cmd-\\"
        } else {
            "ctrl-\\"
        };
        let mut chats = Vec::new();
        for (n, account) in ACCOUNTS.into_iter().enumerate() {
            let after = r.seq()?;
            r.call("chat.start", json!({ "account": account }))?;
            let chat = r.event("chat_started", after)?["chat"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            r.event("chat_ready", after)?;
            send(&r, "account?")?;
            drawn(&r, &format!("[account={account}]"))?;
            chats.push((chat, account));
            if n == 0 {
                continue;
            }
            // ⌘\: the one shown before gets a pane beside it.
            let after = r.seq()?;
            r.call("key", json!({ "keys": keys }))?;
            let side = r.event("chat_side", after)?;
            assert_eq!(
                side["panes"].as_array().map(Vec::len),
                Some(n + 1),
                "{side}"
            );
            // Its page is ready again where it goes.
            if !side["chat"].is_null() {
                r.call(
                    "wait_for",
                    json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
                )?;
            }
        }
        // The page lays the six out, each drawn.
        let mut at = 0;
        loop {
            let got = r.call(
                "wait_for",
                json!({"cond": {"event": "chat_slots", "after": at}, "timeout_ms": 20000}),
            )?;
            let slots = &got["event"]["data"]["slots"];
            if slots
                .as_array()
                .is_some_and(|s| s.len() == 6 && s.iter().all(|x| !x.is_null()))
            {
                break;
            }
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
        }
        // In each pane's page, the account its agent runs with: six different ones.
        let mut seen = Vec::new();
        for island in ["chat", "side", "side:2", "side:3", "side:4", "side:5"] {
            let log = r
                .call(
                    "island.wait_for",
                    json!({"island": island, "selector": "#log", "text": "[account=",
                        "timeout_ms": 20000}),
                )
                .map_err(|e| format!("{island}: {e}"))?;
            let text = log["text"].as_str().unwrap_or_default();
            let account = text
                .split("[account=")
                .nth(1)
                .and_then(|t| t.split(']').next())
                .unwrap_or_default()
                .to_string();
            assert_eq!(
                text.matches("[account=").count(),
                1,
                "{island}: one chat's answer: {text}"
            );
            seen.push(account);
        }
        seen.sort();
        assert_eq!(seen, ACCOUNTS, "each pane on its own account");
        let hub = s.client(&rt);
        let listed = rt.block_on(hub.call_raw("chats.list", json!({})));
        rt.block_on(hub.close());
        let listed = listed.map_err(|e| e.to_string())?;
        for (chat, account) in &chats {
            let row = listed
                .as_array()
                .and_then(|a| a.iter().find(|c| c["key"] == json!(chat)).cloned())
                .unwrap_or_default();
            assert_eq!(row["account"], json!(account), "{row}");
        }
        Ok(())
    })();
    r.end(steps, "quit");
}

/// More panes than `ui.liveIslands` (here 2, set as the limit registry will): the one used
/// longest ago sleeps. Its picture is taken, its page saves its draft, its web view goes, and its
/// place shows the picture with "duraklatıldı" (the window's own layer draws it). ⌥⌘→ shows it: it
/// wakes with its chat and its draft, and the one used longest ago now sleeps instead. A limit
/// out of range is refused with the range; raised again, every pane is live.
#[test]
fn panes_over_the_live_islands_sleep_and_wake_when_shown() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    let mac = cfg!(target_os = "macos");
    let chord = |mac_keys: &str, other: &str| {
        if mac {
            mac_keys.to_string()
        } else {
            other.to_string()
        }
    };
    let steps = (|| {
        let split = || -> Result<Value, String> {
            let after = r.seq()?;
            r.call("key", json!({"keys": chord("cmd-\\", "ctrl-\\")}))?;
            let side = r.event("chat_side", after)?;
            r.call(
                "wait_for",
                json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
            )?;
            Ok(side)
        };
        // The pane_sleep event for `chat` after `after`.
        let sleep_of = |chat: &str, after: u64| -> Result<Value, String> {
            let mut at = after;
            loop {
                let got = r.call(
                    "wait_for",
                    json!({"cond": {"event": "pane_sleep", "after": at}, "timeout_ms": 20000}),
                )?;
                if got["event"]["data"]["chat"] == chat {
                    return Ok(got["event"]["data"].clone());
                }
                at = got["event"]["seq"].as_u64().ok_or("no seq")?;
            }
        };
        let c1 = chat(&r, "bir")?;
        let c2 = chat(&r, "iki")?;
        let c3 = chat(&r, "üç")?;
        split()?;
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "const it = [...document.querySelectorAll('#root .ajan .list .it')] \
                .find((i) => i.querySelector('.nm').textContent === 'Sohbet 1'); it.click(); return true;"}),
        )?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: bir")?;
        assert_eq!(split()?["panes"], json!([c1, c2, c3]));

        // Out of range: refused, with the range.
        let refused = r
            .call("limits.set", json!({"key": "ui.liveIslands", "value": 0}))
            .expect_err("0 is out of range");
        assert!(refused.contains("1–16"), "{refused}");

        // Sohbet 2's half-written message; then two live: Sohbet 2 (used longest ago) sleeps.
        let draft = "yarım kalan ikinci";
        r.call(
            "island.type",
            json!({"island": "side", "selector": "#input", "text": draft}),
        )?;
        let after = r.seq()?;
        r.call("limits.set", json!({"key": "ui.liveIslands", "value": 2}))?;
        let slept = sleep_of(&c2, after)?;
        assert_eq!(
            (&slept["asleep"], &slept["pictured"]),
            (&json!(true), &json!(true)),
            "{slept}"
        );
        let mut at = after;
        let frozen = loop {
            let f = r.call(
                "wait_for",
                json!({"cond": {"event": "chat_frozen", "after": at}, "timeout_ms": 20000}),
            )?;
            if f["event"]["data"]["chat"] == c2.as_str() {
                break f["event"]["data"].clone();
            }
            at = f["event"]["seq"].as_u64().ok_or("no seq")?;
        };
        assert_eq!(frozen["saved"], true, "its draft saved: {frozen}");
        assert!(
            r.call(
                "island.query",
                json!({"island": "side", "selector": "#input"})
            )
            .is_err(),
            "no web view while asleep"
        );
        r.call(
            "island.wait_for",
            json!({"island": "side:2", "selector": "#log", "text": "echo: üç", "timeout_ms": 20000}),
        )?;
        // Its place keeps its picture: the window's layer is drawn there, not a bare ground.
        // Looked at in a picture of the whole window, which GPUI cannot take on Linux
        // (`render_to_image` is not implemented there, [`RENDERS`]): there the events above
        // (asleep, its draft saved, no web view) are all this step checks.
        if RENDERS {
            let place = r.call(
                "island.snapshot",
                json!({"island": "side:2", "path": s.dir.path().join("c.png")}),
            )?["place"]
                .clone();
            let shot = look
                .clone()
                .unwrap_or_else(|| s.dir.path().to_path_buf())
                .join("sleep-1-window.png");
            if let Some(l) = look.as_ref() {
                std::fs::create_dir_all(l).map_err(|e| e.to_string())?;
            }
            r.call("window.render", json!({"path": shot}))?;
            let pic = image::open(&shot).map_err(|e| e.to_string())?.to_rgba8();
            let scale = f64::from(pic.width()) / 1280.0;
            let (x0, y0) = (
                place[0].as_f64().unwrap_or(0.0),
                place[1].as_f64().unwrap_or(0.0),
            );
            // Sohbet 2's place: over Sohbet 3's, as tall again (the grid's right column).
            let mut colours = std::collections::HashSet::new();
            for dy in (0..300).step_by(3) {
                for dx in (0..400).step_by(3) {
                    let (x, y) = (
                        ((x0 + f64::from(dx)) * scale) as u32,
                        ((y0 - 340.0 + f64::from(dy)) * scale) as u32,
                    );
                    if x < pic.width() && y < pic.height() {
                        colours.insert(pic.get_pixel(x, y).0);
                    }
                }
            }
            assert!(
                colours.len() >= 6,
                "the sleeping pane's picture is drawn ({} colours)",
                colours.len()
            );
        }
        if let Some(l) = look.as_ref() {
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": l.join("sleep-1-shell.png")}),
            )?;
            r.call(
                "island.snapshot",
                json!({"island": "chat", "path": l.join("sleep-1-chat.png")}),
            )?;
            r.call(
                "island.snapshot",
                json!({"island": "side:2", "path": l.join("sleep-1-side2.png")}),
            )?;
        }

        // ⌥⌘→: Sohbet 2 is shown and wakes with its chat and its draft; Sohbet 3 sleeps.
        let after = r.seq()?;
        r.call(
            "key",
            json!({"keys": chord("alt-cmd-right", "alt-shift-right")}),
        )?;
        let woke = sleep_of(&c2, after)?;
        assert_eq!(woke["asleep"], false, "{woke}");
        drawn(&r, "echo: iki")?;
        let input = r.call("island.query", json!({"selector": "#input"}))?;
        assert_eq!(input[0]["value"], draft, "the draft is back: {input}");
        let next = sleep_of(&c3, after)?;
        assert_eq!(next["asleep"], true, "{next}");

        // Six live again: every pane wakes (Sohbet 3 in its own pane, the third).
        let after = r.seq()?;
        r.call("limits.set", json!({"key": "ui.liveIslands", "value": 6}))?;
        assert_eq!(sleep_of(&c3, after)?["asleep"], false);
        r.call(
            "island.wait_for",
            json!({"island": "side:2", "selector": "#log", "text": "echo: üç", "timeout_ms": 20000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The panes and their layout come back when the app opens again: three chats side by side,
/// the second focused (⌥⌘→), in a stack, the window closed; the next start lays the three out in
/// their order as a stack with the second focused (the page draws the other two as strips),
/// each chat's answer there. Pictures
/// after the start, as a stack and as the grid, go to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_panes_and_their_layout_come_back_when_the_app_opens_again() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    let mac = cfg!(target_os = "macos");
    let chord = |mac_keys: &str, other: &str| {
        if mac {
            mac_keys.to_string()
        } else {
            other.to_string()
        }
    };
    let mut chats = Vec::new();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let split = || -> Result<Value, String> {
            let after = r.seq()?;
            r.call("key", json!({"keys": chord("cmd-\\", "ctrl-\\")}))?;
            let side = r.event("chat_side", after)?;
            r.call(
                "wait_for",
                json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
            )?;
            Ok(side)
        };
        let c1 = chat(&r, "bir")?;
        let c2 = chat(&r, "iki")?;
        let c3 = chat(&r, "üç")?;
        split()?;
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "const it = [...document.querySelectorAll('#root .ajan .list .it')] \
                .find((i) => i.querySelector('.nm').textContent === 'Sohbet 1'); it.click(); return true;"}),
        )?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: bir")?;
        assert_eq!(split()?["panes"], json!([c1, c2, c3]));
        // The second focused where it is.
        let after = r.seq()?;
        r.call(
            "key",
            json!({"keys": chord("alt-cmd-right", "alt-shift-right")}),
        )?;
        loop {
            let side = r.event("chat_side", after)?;
            if side["swapped"] == true {
                assert_eq!(side["focused"], c2.as_str(), "{side}");
                break;
            }
        }
        drawn(&r, "echo: iki")?;
        let after = r.seq()?;
        r.call("key", json!({"keys": chord("alt-cmd-2", "alt-shift-2")}))?;
        // On disk once the stack is: the three in their order.
        let mut at = after;
        loop {
            let got = r.call(
                "wait_for",
                json!({"cond": {"event": "panes_kept", "after": at}, "timeout_ms": 20000}),
            )?;
            let kept = &got["event"]["data"];
            if kept["layout"] == "stack" {
                assert_eq!(kept["panes"], json!([c1, c2, c3]), "{kept}");
                break;
            }
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
        }
        chats = vec![c1, c2, c3];
        Ok(())
    })();
    r.end(steps, "close");

    let r = Run::start(&s, &drv);
    let steps = (|| {
        // The islands' pictures, the window's and where each island is (`again-<step>-*`).
        let shoot = |step: &str, islands: &[&str]| -> Result<(), String> {
            let Some(l) = look.as_ref() else {
                return Ok(());
            };
            std::fs::create_dir_all(l).map_err(|e| e.to_string())?;
            let mut places = json!({});
            for island in islands {
                let path = l.join(format!("again-{step}-{}.png", island.replace(':', "")));
                let got = r.call(
                    "island.snapshot",
                    json!({"island": island, "path": path, "timeout_ms": 20000}),
                )?;
                places[*island] = got["place"].clone();
            }
            if RENDERS {
                r.call(
                    "window.render",
                    json!({"path": l.join(format!("again-{step}-window.png"))}),
                )?;
            }
            std::fs::write(
                l.join(format!("again-{step}-places.json")),
                places.to_string(),
            )
            .map_err(|e| e.to_string())
        };
        let again = r.event("panes_reopened", 0)?;
        assert_eq!(
            (&again["panes"], &again["layout"], &again["focused"]),
            (&json!(chats), &json!("stack"), &json!(chats[1])),
            "{again}"
        );
        // The second is shown, its answer drawn; the page draws the stack with the others as
        // its two strips, in their order.
        drawn(&r, "echo: iki")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".fa-pn[data-layout=\"stack\"] .fa-pn-strips .fa-strip", "text": "Sohbet 1", "timeout_ms": 20000}),
        )?;
        let names = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return [...document.querySelectorAll('.fa-pn-strips .fa-strip')].map((s) => s.textContent.includes('Sohbet 1') ? 1 : s.textContent.includes('Sohbet 3') ? 3 : 0);"}),
        )?;
        assert_eq!(names, json!([1, 3]));
        shoot("1", &["shell", "chat"])?;
        // ⌥⌘1: the grid again, each beside chat in its pane with its answer.
        let after = r.seq()?;
        r.call("key", json!({"keys": chord("alt-cmd-1", "alt-shift-1")}))?;
        let said = r.event("pane_layout", after)?;
        assert_eq!(said["panes"], json!(chats), "{said}");
        // The page laid the three out as a grid: each in its cell, the shown one where it says.
        let mut at = after;
        let slots = loop {
            let got = r.call(
                "wait_for",
                json!({"cond": {"event": "chat_slots", "after": at}, "timeout_ms": 20000}),
            )?;
            let slots = got["event"]["data"]["slots"].clone();
            if slots
                .as_array()
                .is_some_and(|s| s.len() == 3 && s.iter().all(|x| !x.is_null()))
            {
                break slots;
            }
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
        };
        // The shown chat's island goes to the second cell (it is moved with the next frames).
        let want = json!([slots[1]["x"], slots[1]["y"], slots[1]["w"], slots[1]["h"]]);
        let mut place = Value::Null;
        for _ in 0..50 {
            let path = s.dir.path().join("chat.png");
            place = r.call(
                "island.snapshot",
                json!({"island": "chat", "path": path, "timeout_ms": 20000}),
            )?["place"]
                .clone();
            if place == want {
                break;
            }
        }
        assert_eq!(place, want, "the shown chat where the page laid it");
        for (island, text) in [("side", "echo: bir"), ("side:2", "echo: üç")] {
            r.call(
                "island.wait_for",
                json!({"island": island, "selector": "#log", "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{island} {text:?}: {e}"))?;
        }
        shoot("2", &["shell", "chat", "side", "side:2"])?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// No empty pane comes back (v2's ghost tabs): three chats side by side, the app ended and the
/// second chat deleted meanwhile (by another client of the hub, which kept running). The next
/// start lays out the other two only, each in its pane with its chat; with those deleted too,
/// the start after it reopens no pane at all.
#[test]
fn a_pane_whose_chat_was_deleted_while_the_app_was_closed_does_not_come_back_empty() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let forget = |chats: &[&str]| {
        let hub = s.client(&rt);
        for chat in chats {
            let forgot = rt.block_on(hub.call_raw("chat.forget", json!({"chat": chat})));
            assert!(forgot.is_ok(), "{chat}: {forgot:?}");
        }
        rt.block_on(hub.close());
    };
    let kill = |mut r: Run, steps: Result<(), String>| {
        // Ended at once: what it keeps is on disk already, and the hub runs on.
        let _ = r.app.kill();
        let _ = r.app.wait();
        steps.unwrap_or_else(|e| panic!("{e}"));
    };
    let mut chats = Vec::new();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let split = || -> Result<Value, String> {
            let after = r.seq()?;
            let keys = if cfg!(target_os = "macos") {
                "cmd-\\"
            } else {
                "ctrl-\\"
            };
            r.call("key", json!({ "keys": keys }))?;
            let side = r.event("chat_side", after)?;
            r.call(
                "wait_for",
                json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
            )?;
            Ok(side)
        };
        let c1 = chat(&r, "bir")?;
        let c2 = chat(&r, "iki")?;
        let c3 = chat(&r, "üç")?;
        split()?;
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "const it = [...document.querySelectorAll('#root .ajan .list .it')] \
                .find((i) => i.querySelector('.nm').textContent === 'Sohbet 1'); it.click(); return true;"}),
        )?;
        r.event("chat_ready", after)?;
        drawn(&r, "echo: bir")?;
        let after = r.seq()?;
        assert_eq!(split()?["panes"], json!([c1, c2, c3]));
        // On disk once the three are.
        let mut at = after;
        loop {
            let got = r.call(
                "wait_for",
                json!({"cond": {"event": "panes_kept", "after": at}, "timeout_ms": 20000}),
            )?;
            if got["event"]["data"]["panes"] == json!([c1, c2, c3]) {
                break;
            }
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
        }
        chats = vec![c1, c2, c3];
        Ok(())
    })();
    kill(r, steps);
    forget(&[chats[1].as_str()]);

    let r = Run::start(&s, &drv);
    let steps = (|| {
        let again = r.event("panes_reopened", 0)?;
        assert_eq!(
            again["panes"],
            json!([chats[0], chats[2]]),
            "the deleted chat's pane is not reopened: {again}"
        );
        // The page lays out two panes, each with its chat and its answer; none empty.
        let until = format!(
            "const p = [...document.querySelectorAll('#root .ajan .fa-pane')].map((p) => p.dataset.chat); \
             return JSON.stringify(p) === {:?} || null;",
            json!([chats[0], chats[2]]).to_string()
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root", "until": until, "timeout_ms": 20000}),
        )
        .map_err(|e| {
            let panes = r.call(
                "island.eval",
                json!({"island": "shell", "js": "return [...document.querySelectorAll('#root .ajan .fa-pane')].map((p) => p.dataset.chat || '');"}),
            );
            format!("the page's panes are not the two chats: {e} {panes:?}")
        })?;
        drawn(&r, "echo: bir")?;
        r.call(
            "island.wait_for",
            json!({"island": "side", "selector": "#log", "text": "echo: üç", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the pane beside has no chat: {e}"))?;
        Ok(())
    })();
    kill(r, steps);
    forget(&[chats[0].as_str(), chats[2].as_str()]);

    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("nothing_to_reopen", 0)?;
        // The panes were kept, their chats are gone.
        assert_eq!(r.event("panes_not_reopened", 0)?["why"], "gone");
        let since = r.call("events", json!({"after": 0}))?;
        assert!(
            !since.to_string().contains("chat_started"),
            "no chat is shown: {since}"
        );
        // Once the shell page has drawn its list ("+ Yeni ajan"): no pane in it.
        new_agent_drawn(&r)?;
        let panes = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return document.querySelectorAll('#root .fa-pane').length;"}),
        )?;
        assert_eq!(panes, 0, "no pane is drawn");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// With the window split, ⌥⌘→ (`pane.focusNext`; alt-shift-→ off the Mac) gives the keyboard to
/// the other pane: the shell page shows it where it is (the panes stay, its edge marked as the
/// one at work), and its composer has the keyboard. A click in the one beside (its page takes the keyboard) gives it back. Pictures
/// before and after the key go to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_keyboard_goes_from_pane_to_pane() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    // Pictures of the shell and the two chats when `FAUSTIAN_LOOK_DIR` is set.
    let pictures = |step: &str| -> Result<(), String> {
        let Some(look) = look.as_ref() else {
            return Ok(());
        };
        std::fs::create_dir_all(look).map_err(|e| e.to_string())?;
        for island in ["shell", "chat", "side"] {
            let got = r.call(
                "island.snapshot",
                json!({"island": island, "path": look.join(format!("pane-focus-{step}-{island}.png")),
                    "timeout_ms": 20000}),
            )?;
            std::fs::write(
                look.join(format!("pane-focus-{step}-{island}.json")),
                got.to_string(),
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    let steps = (|| {
        let first = chat(&r, "birinci")?;
        let second = chat(&r, "ikinci")?;
        let after = r.seq()?;
        r.call("menu.run", json!({"name": "Yan yana böl"}))?;
        r.event("chat_ready", after)?;
        // The page's column marked as at work, once it is `name`'s.
        let at_work = |name: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajanlar.ajan.fa-panes", "timeout_ms": 20000,
                    "until": format!("const h = [...document.querySelectorAll('#root .ajanlar.ajan.fa-panes .fa-pane.fa-focus h2')]\
                        .map(h => h.textContent); return h.length === 1 && h[0] === {name:?} ? h[0] : null;")}),
            )
            .map_err(|e| format!("{name} is not marked as at work: {e}"))
        };
        at_work("Sohbet 2")?;
        pictures("1")?;
        // The composer beside is not focused: the move focuses it.
        r.call(
            "island.eval",
            json!({"island": "side", "js": "document.activeElement && document.activeElement.blur(); return true;"}),
        )?;

        let after = r.seq()?;
        let next = if cfg!(target_os = "macos") {
            "alt-cmd-right"
        } else {
            "alt-shift-right"
        };
        r.call("key", json!({"keys": next}))?;
        let moved = r.event("pane_focus", after)?;
        assert_eq!(moved["chat"], first.as_str(), "{moved}");
        let swapped = r.event("chat_side", after)?;
        assert_eq!(
            (swapped["chat"].as_str(), swapped["swapped"].as_bool()),
            (Some(second.as_str()), Some(true)),
            "{swapped}"
        );
        assert_eq!(
            swapped["panes"],
            json!([second, first]),
            "the panes stay: {swapped}"
        );
        at_work("Sohbet 1")?;
        drawn(&r, "echo: birinci")?;
        r.call(
            "island.wait_for",
            json!({"selector": "body", "timeout_ms": 10000,
                "until": "return document.activeElement && document.activeElement.id === 'input' \
                    ? 'composer' : null;"}),
        )
        .map_err(|e| format!("the composer of the pane has not the keyboard: {e}"))?;
        pictures("2")?;

        // A click in the one beside: its page took the keyboard.
        let after = r.seq()?;
        r.call(
            "island.eval",
            json!({"island": "side", "js": "window.faustianBridge.send('focus.changed', \
                {has: true, editable: true}); return true;"}),
        )?;
        let back = r.event("chat_side", after)?;
        assert_eq!(
            (back["chat"].as_str(), back["swapped"].as_bool()),
            (Some(first.as_str()), Some(true)),
            "{back}"
        );
        at_work("Sohbet 2")?;
        drawn(&r, "echo: ikinci")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A wait whose condition never holds ends with `island_timeout` saying the page answered all
/// along, and how it stood: not "the page did not answer", which is kept for a silent page.
/// How it stood comes from the page's answers to the call's looks; under load the page's first
/// answer can come so late that none is answered before the deadline (seen on Linux: "0 of 0
/// looks answered"), so that part is checked only when one was.
#[test]
fn an_island_wait_that_never_holds_says_the_page_answered() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("ready", 0)?;
        let e = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .no-such-thing", "timeout_ms": 5000}),
            )
            .err()
            .ok_or("a wait for nothing was answered")?;
        let mut parts = vec![
            "island_timeout: the page answered, but what the call waits for did not come",
            "looks answered",
        ];
        if !e.contains("(0 of ") {
            parts.extend([
                "the page has its wait",
                "the selector matches {",
                r#""n":0"#,
            ]);
        }
        for part in parts {
            if !e.contains(part) {
                return Err(format!("{part:?} not in {e}"));
            }
        }
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The shell page hears where the hub is, for its rail (`shell.pageMsg {page: "hub", msg:
/// {type: "hubStatus", state, note?}}`, a `faustian-page` event): ready once the hub is; when
/// the hub dies, lost with what the rail says while the link brings a new one, then ready
/// again. The rail's foot says it; the top bar says nothing of the hub.
#[test]
fn the_shell_page_hears_where_the_hub_is() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        // Told once the page is ready (the page may be ready before the hub, then told again).
        let mut after = 0;
        loop {
            let said = r.call(
                "wait_for",
                json!({"cond": {"event": "hub_status_said", "after": after}, "timeout_ms": 20000}),
            )?;
            after = said["event"]["seq"].as_u64().ok_or("no seq")?;
            if said["event"]["data"]["status"]["state"] == "ready" {
                break;
            }
        }
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "window.__hub = []; \
                window.addEventListener('faustian-page', (e) => { \
                  if (e.detail.page === 'hub') window.__hub.push(e.detail.msg); }); return true;"}),
        )?;
        let old = s.hub_pid().ok_or("no hub runs")?;
        assert!(Scratch::kill(old), "the hub {old} was not ended");
        let heard = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 30000,
                "until": "const s = window.__hub.map((m) => m.type + ':' + m.state + \
                    (m.note ? ' (' + m.note + ')' : '')).join(' | '); \
                    return s.endsWith('hubStatus:ready') ? s : null;"}),
        )?;
        assert_eq!(
            heard["text"],
            "hubStatus:lost (hub bağlantısı koptu, yeniden bağlanıyor…) | hubStatus:ready",
            "what the page heard: {heard}"
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .inbox .fa-hub.ready",
                "text": "hub hazır", "timeout_ms": 10000}),
        )?;
        let label = r.call("query", json!({"test_id": "app.label.hub"}))?;
        assert_eq!(label, json!([]), "the top bar says nothing of the hub");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The hub dies under the open app (killed outright, as a crash would): the rail says the
/// connection dropped and that it is connecting again; the link starts a new hub on its own,
/// the rail says it is ready again, the list still has the chat, and the chat, read back from the
/// disk, shows its earlier answer and answers a new message.
#[test]
fn a_hub_that_dies_under_the_open_app_comes_back_with_its_chats() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "önce")?;
        let row = "#root .ajan .list .it .nm";
        let name = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": row, "text": "", "timeout_ms": 20000}),
        )?["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert!(!name.is_empty(), "the chat is in the list");
        // The hub writes a changed chat within half a second (`save_dirty`); what comes back
        // is what it wrote.
        assert!(
            holds_within(
                &s.home().join("chats").join("1.json"),
                "echo: önce",
                Duration::from_secs(10)
            ),
            "the hub wrote the chat"
        );
        let old = s.hub_pid().ok_or("no hub runs")?;
        let after = r.seq()?;
        // (Ended at once, as a crash would: `kill -9`, `taskkill /F` on Windows.)
        assert!(Scratch::kill(old), "the hub {old} was not ended");
        // Said in the rail while it lasts (the restart takes a moment, but may be quick).
        let lost = r.event("hub_lost", after)?;
        assert_eq!(
            lost["says"], "hub bağlantısı koptu, yeniden bağlanıyor…",
            "{lost}"
        );
        let back = r.event("hub_back", after)?;
        assert!(
            back["accounts"].as_array().is_some_and(|a| !a.is_empty()),
            "{back}"
        );
        let new = s.hub_pid().ok_or("no hub runs after the crash")?;
        assert_ne!(new, old, "a new hub was started");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .inbox .fa-hub.ready",
                "text": "hub hazır", "timeout_ms": 10000}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": row, "text": name, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the list after the crash: {e}"))?;
        drawn(&r, "echo: önce")?;
        send(&r, "sonra")?;
        drawn(&r, "echo: sonra")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A shown chat whose agent went to sleep and woke again keeps its log, each item once
/// (F-CHAT-4). It sleeps the way a chat does today: the hub the test started ends under the open
/// app (by its pid) and the next one reads the chat back from the disk with no agent behind it.
/// The page then has the same items as before, in their order, none twice, one to one with the
/// hub's `chat.page`, and its half-written message back; the next message wakes it (its agent
/// takes up the session, `session/load`) with the settings the chat had (mode, model), and what
/// that replays is not drawn again. (The sleep rule's own sleep:
/// `a_chat_left_idle_sleeps_by_the_rule_and_wakes_as_it_was`.)
#[test]
fn a_chat_that_slept_and_woke_keeps_its_log_with_no_item_twice() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        // The page's items as [id, text], in their order.
        let items = || -> Result<Vec<(String, String)>, String> {
            let got = r.call(
                "island.eval",
                json!({"js": "return JSON.stringify([...document.querySelectorAll('#log > [data-id]')]\
                    .map((n) => [n.dataset.id, n.textContent]));"}),
            )?;
            serde_json::from_str(got.as_str().unwrap_or("[]")).map_err(|e| e.to_string())
        };
        let once = |list: &[(String, String)]| {
            let mut ids: Vec<&String> = list.iter().map(|(id, _)| id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), list.len(), "an item twice: {list:?}");
        };
        // The hub's items of the chat, by their ids, in their order.
        let hub_ids = |chat: &str| -> Result<Vec<String>, String> {
            let hub = s.client(&rt);
            let page = rt.block_on(hub.call_raw("chat.page", json!({"chat": chat})));
            rt.block_on(hub.close());
            let page = page.map_err(|e| e.to_string())?;
            Ok(page["items"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|i| i["id"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default())
        };
        let page_ids = |list: &[(String, String)]| -> Vec<String> {
            list.iter().map(|(id, _)| id.clone()).collect()
        };
        // A log of several kinds: messages, a thought, two tool cards, the answers.
        let chat_key = chat(&r, "önce")?;
        send(&r, "think run-tools sonra")?;
        drawn(&r, "echo: think run-tools sonra")?;
        turn_over(&r)?;
        let before = items()?;
        once(&before);
        assert!(before.len() >= 6, "{before:?}");
        assert_eq!(
            page_ids(&before),
            hub_ids(&chat_key)?,
            "the page is the hub's"
        );
        // Its settings, as the user picks them.
        set_options(&s, &rt, &chat_key, &[("mode", "plan"), ("model", "opus")])?;
        // A half-written message.
        let draft = "yarım kalan mesaj";
        r.call("island.type", json!({"selector": "#input", "text": draft}))?;
        if !draft_kept_within(&s.home(), draft, Duration::from_secs(10)) {
            return Err("the draft was not kept on disk".into());
        }
        assert!(
            holds_within(
                &s.home().join("chats").join("1.json"),
                "\"opus\"",
                Duration::from_secs(10)
            ),
            "the hub wrote the chat with its settings"
        );
        // Asleep: its hub ends (as a crash would) and the next one has it from the disk.
        let old = s.hub_pid().ok_or("no hub runs")?;
        let after = r.seq()?;
        assert!(Scratch::kill(old), "the hub {old} was not ended");
        r.event("hub_lost", after)?;
        r.event("hub_back", after)?;
        let hub = s.client(&rt);
        let listed = rt.block_on(hub.call_raw("chats.list", json!({})));
        rt.block_on(hub.close());
        let listed = listed.map_err(|e| e.to_string())?;
        assert_eq!(listed[0]["sleeping"], json!(true), "{listed}");
        // The page has the items it had, once each, in their order.
        let want = serde_json::to_string(&before).map_err(|e| e.to_string())?;
        let until = format!(
            "return JSON.stringify([...document.querySelectorAll('#log > [data-id]')]\
               .map((n) => [n.dataset.id, n.textContent])) === {want:?} || null;"
        );
        r.call(
            "island.wait_for",
            json!({"selector": "#log", "until": until, "timeout_ms": 20000}),
        )
        .map_err(|e| {
            format!(
                "the log after its sleep is not as it was: {e} {:?}",
                items()
            )
        })?;
        assert_eq!(
            page_ids(&before),
            hub_ids(&chat_key)?,
            "the new hub's are the same"
        );
        let until = format!("return document.getElementById('input').value === {draft:?} || null;");
        r.call(
            "island.wait_for",
            json!({"until": until, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the draft is not back: {e}"))?;
        // Woken by the next message, its agent set as the chat was: the items before, then the
        // new ones, none twice, and nothing the agent replayed.
        r.call("island.type", json!({"selector": "#input", "text": ""}))?;
        send(&r, "options? uyan")?;
        drawn(&r, "echo: options? uyan [mode=plan model=opus]")
            .map_err(|e| format!("woken without its settings: {e}"))?;
        turn_over(&r)?;
        let woke = items()?;
        once(&woke);
        assert_eq!(&woke[..before.len()], &before[..], "{woke:?}");
        assert_eq!(
            page_ids(&woke),
            hub_ids(&chat_key)?,
            "the page is the hub's"
        );
        assert!(
            woke.iter().all(|(_, text)| !text.contains("replayed")),
            "the replayed history is drawn again: {woke:?}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Sets the chat's `options` (`chat.option`, as the page's menus do) through the hub.
fn set_options(
    s: &Scratch,
    rt: &tokio::runtime::Runtime,
    chat: &str,
    options: &[(&str, &str)],
) -> Result<(), String> {
    let hub = s.client(rt);
    for (option, value) in options {
        rt.block_on(hub.call_raw(
            "chat.option",
            json!({"chat": chat, "option": option, "value": value}),
        ))
        .map_err(|e| format!("chat.option {option}: {e}"))?;
    }
    rt.block_on(hub.close());
    Ok(())
}

/// The hub's `chats.list` row of `chat`, once `done` holds of it (within 20 s).
fn listed_until(
    s: &Scratch,
    rt: &tokio::runtime::Runtime,
    chat: &str,
    what: &str,
    done: impl Fn(&Value) -> bool,
) -> Result<Value, String> {
    let hub = s.client(rt);
    let found = rt.block_on(async {
        let mut check = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                check.tick().await;
                let list = hub.call_raw("chats.list", json!({})).await.ok()?;
                let row = list
                    .as_array()
                    .and_then(|a| a.iter().find(|r| r["key"] == chat).cloned());
                if let Some(row) = row.filter(|r| done(r)) {
                    return Some(row);
                }
            }
        })
        .await
        .ok()
        .flatten()
    });
    rt.block_on(hub.close());
    found.ok_or_else(|| format!("{chat} is not {what} in time"))
}

/// The sleep rule itself (srgfc4, #906) under the open app (F-CHAT-4, its timed case): a shown
/// chat left idle as long as `chats.sleepAfterMinutes` says (a minute made 100 ms here) goes to
/// sleep, its agent ended, the shell's list and the chat's head saying so (v2's "Uyuyor"), the page
/// marked from the meta (v2's "☾ uyuyor", gone once it wakes); the page keeps its log as it was,
/// each item once and one to one with the hub's `chat.page`, and its half-written message. The
/// next message wakes it: its agent takes up the session with the settings the chat had (mode,
/// model), and what that replays is not drawn again. While that agent starts the page says the
/// chat wakes ("uyanıyor", the meta's `waking`); a new chat's says it starts ("başlıyor").
#[test]
fn a_chat_left_idle_sleeps_by_the_rule_and_wakes_as_it_was() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = Run::start_with(
        &s,
        &drv,
        &[
            ("FAUSTIAN_TEST_OPS", "1"),
            ("FAUSTIAN_SLEEP_MINUTE_MS", "100"),
        ],
    );
    let steps = (|| {
        let limit = |minutes: i64| -> Result<(), String> {
            let hub = s.client(&rt);
            let set = rt.block_on(hub.call_raw(
                "test.limit",
                json!({"key": "chats.sleepAfterMinutes", "value": minutes}),
            ));
            rt.block_on(hub.close());
            set.map(|_| ()).map_err(|e| format!("test.limit: {e}"))
        };
        let items = || -> Result<Vec<(String, String)>, String> {
            let got = r.call(
                "island.eval",
                json!({"js": "return JSON.stringify([...document.querySelectorAll('#log > [data-id]')]\
                    .map((n) => [n.dataset.id, n.textContent]));"}),
            )?;
            serde_json::from_str(got.as_str().unwrap_or("[]")).map_err(|e| e.to_string())
        };
        let hub_ids = |chat: &str| -> Result<Vec<String>, String> {
            let hub = s.client(&rt);
            let page = rt.block_on(hub.call_raw("chat.page", json!({"chat": chat})));
            rt.block_on(hub.close());
            let page = page.map_err(|e| e.to_string())?;
            Ok(page["items"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|i| i["id"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default())
        };
        let ids = |list: &[(String, String)]| -> Vec<String> {
            list.iter().map(|(id, _)| id.clone()).collect()
        };
        r.event("hub_ready", 0)?;
        // Awake while the log is made (the default 15 minutes are 1.5 s here).
        limit(0)?;
        // Its agent is held at its start (the stand-in's `hold-start`) until the page's tail is
        // read: a chat starting for the first time says "başlıyor", not "uyanıyor".
        let hold = s.user().join("hold-start");
        std::fs::write(&hold, "").map_err(|e| e.to_string())?;
        let key = open_chat(&r)?;
        let tail = r.call(
            "island.wait_for",
            json!({"selector": "#log > .tail.working", "timeout_ms": 20000}),
        );
        std::fs::remove_file(&hold).map_err(|e| e.to_string())?;
        let tail = tail.map_err(|e| format!("the new chat's tail: {e}"))?;
        let said = tail["text"].as_str().unwrap_or_default();
        assert!(
            said.contains("başlıyor") && !said.contains("uyanıyor"),
            "a new chat: {tail}"
        );
        send(&r, "önce")?;
        drawn(&r, "echo: önce")?;
        send(&r, "think run-tools sonra")?;
        drawn(&r, "echo: think run-tools sonra")?;
        turn_over(&r)?;
        set_options(&s, &rt, &key, &[("mode", "plan"), ("model", "opus")])?;
        let before = items()?;
        assert!(before.len() >= 6, "{before:?}");
        assert_eq!(ids(&before), hub_ids(&key)?, "the page is the hub's");
        let agent = s.stub_pid().ok_or("the stand-in wrote no pid")?;
        let draft = "yarım kalan mesaj";
        r.call("island.type", json!({"selector": "#input", "text": draft}))?;

        // One minute (100 ms) idle, and the rule, by itself, puts it to sleep.
        limit(1)?;
        let row = listed_until(&s, &rt, &key, "asleep", |r| r["sleeping"] == true)?;
        assert_eq!(row["state"], "idle", "{row}");
        if !ends_within(agent, Duration::from_secs(10)) {
            return Err(format!("its agent {agent} did not end"));
        }
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "text": "Uyuyor", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the list does not show it asleep: {e}"))?;
        // The chat's head says so (the shell's state, v2's shell), and the page has its mark from
        // the meta's `sleeping` (v2's "☾ uyuyor" and why; the shell's skin leaves it to the head).
        let head = r
            .call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".fa-st", "text": "Uyuyor",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the chat's head does not show it asleep: {e}"))?;
        assert_eq!(head["text"], "Uyuyor", "{head}");
        let pill = r
            .call(
                "island.wait_for",
                json!({"selector": ".pill.still.sleep", "timeout_ms": 20000}),
            )
            .map_err(|e| format!("the page does not show it asleep: {e}"))?;
        assert_eq!(pill["text"], "☾ uyuyor", "{pill}");
        let tip = r.call(
            "island.eval",
            json!({"js": "return document.querySelector('.pill.still.sleep').title;"}),
        )?;
        assert_eq!(
            tip, "Uykuda: bellek boşalsın diye ajanı durduruldu. Yazınca uyanır.",
            "its tip"
        );
        if let Ok(dir) = std::env::var("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("chat-asleep.png")}),
            )?;
        }
        // Asleep, the page is as it was.
        assert_eq!(items()?, before, "the log while it sleeps");
        assert_eq!(ids(&before), hub_ids(&key)?, "the hub's are the same");
        let kept = r.call(
            "island.eval",
            json!({"js": "return document.getElementById('input').value;"}),
        )?;
        assert_eq!(kept, draft, "the half-written message");

        // Woken by the next message, its agent set as the chat was; awake from here on.
        limit(0)?;
        r.call("island.type", json!({"selector": "#input", "text": ""}))?;
        // While its agent starts again (held, as above), the page says it wakes: "uyanıyor",
        // the hub's `waking`, not "başlıyor".
        std::fs::write(&hold, "").map_err(|e| e.to_string())?;
        send(&r, "options? uyan")?;
        let tail = r.call(
            "island.wait_for",
            json!({"selector": "#log > .tail.working", "timeout_ms": 20000}),
        );
        std::fs::remove_file(&hold).map_err(|e| e.to_string())?;
        let tail = tail.map_err(|e| format!("the waking chat's tail: {e}"))?;
        let said = tail["text"].as_str().unwrap_or_default();
        assert!(
            said.contains("uyanıyor") && !said.contains("başlıyor"),
            "a chat that slept: {tail}"
        );
        drawn(&r, "echo: options? uyan [mode=plan model=opus]")
            .map_err(|e| format!("woken without its settings: {e}"))?;
        turn_over(&r)?;
        let woke = items()?;
        let mut seen: Vec<&String> = woke.iter().map(|(id, _)| id).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), woke.len(), "an item twice: {woke:?}");
        assert_eq!(&woke[..before.len()], &before[..], "{woke:?}");
        assert_eq!(ids(&woke), hub_ids(&key)?, "the page is the hub's");
        assert!(
            woke.iter().all(|(_, text)| !text.contains("replayed")),
            "the replayed history is drawn again: {woke:?}"
        );
        let row = listed_until(&s, &rt, &key, "awake", |r| r["sleeping"] == false)?;
        assert_eq!(row["state"], "idle", "{row}");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body",
                "until": "return !document.body.textContent.includes('Uyuyor') || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the list still shows it asleep: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"until": "return !document.querySelector('.pill.sleep') || null;",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the page still shows it asleep: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog's error for a start that failed (a folder gone by "Başlat") goes once
/// another folder is picked: it was about the other try (the app's `dialog.js`; v2 kept it
/// until "Başlat"). Picking the failed folder again shows it again; the next start goes on.
#[test]
fn the_dialogs_error_goes_once_another_folder_is_picked() {
    let s = Scratch::new();
    s.sign_in("claude");
    let gone = s.work().join("gitti");
    let stays = s.work().join("burada");
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::create_dir_all(&stays).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let pick = |folder: &std::path::Path, name: &str| -> Result<(), String> {
            let after = r.seq()?;
            shell(
                "document.querySelector('.na-modal .na-proj > button').click(); \
                 [...document.querySelectorAll('.na-modal button')]\
                   .find((b) => b.textContent.includes('Klasör seç')).click(); return true;",
            )?;
            r.event("pick_folder", after)?;
            r.call("folder.pick", json!({"path": folder.display().to_string()}))?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm", "text": name,
                    "timeout_ms": 10000}),
            )?;
            Ok(())
        };
        // The error lines a person sees.
        let seen = || -> Result<Value, String> {
            shell(
                "return [...document.querySelectorAll('.na-modal .foot .err')]\
                   .filter((e) => e.offsetParent !== null).map((e) => e.textContent);",
            )
        };
        let start = || -> Result<u64, String> {
            let after = r.seq()?;
            shell(
                "const ta = document.querySelector('.na-modal textarea.txt'); ta.value = 'merhaba'; \
                 ta.dispatchEvent(new Event('input', { bubbles: true })); \
                 [...document.querySelectorAll('.na-modal .foot button')]\
                   .find((b) => b.textContent.trim().startsWith('Başlat')).click(); return true;",
            )?;
            Ok(after)
        };
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        new_agent(&r)?;
        pick(&gone, "gitti")?;
        std::fs::remove_dir(&gone).unwrap();
        let after = start()?;
        r.event("chat_start_failed", after)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .foot .err", "text": "gitti",
                "timeout_ms": 10000}),
        )?;
        assert_eq!(seen()?.as_array().map(Vec::len), Some(1));
        // Another folder: the line about the gone one goes.
        pick(&stays, "burada")?;
        assert_eq!(seen()?, json!([]), "the old folder's error is still shown");
        // The gone one picked again (its card): the line is back.
        shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             [...document.querySelectorAll('.na-modal .where .proj')]\
               .find((c) => c.querySelector('.nm').textContent === 'gitti').click(); return true;",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .na-proj > button .nm", "text": "gitti",
                "timeout_ms": 10000}),
        )?;
        let back = seen()?;
        assert!(
            back[0].as_str().is_some_and(|t| t.contains("gitti")),
            "{back}"
        );
        // The folder that is there: the chat starts.
        shell(
            "document.querySelector('.na-modal .na-proj > button').click(); \
             [...document.querySelectorAll('.na-modal .where .proj')]\
               .find((c) => c.querySelector('.nm').textContent === 'burada').click(); return true;",
        )?;
        let after = start()?;
        r.event("chat_started", after)?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The use an account's agents last said of its rate limit (faustiand's `accounts.list`
/// `rateLimit`, #499; the stand-in agent's "rate-warning": the 5-hour window, 80% used) is the
/// bar of its card in the new agent dialog's "Hesap" list, and its percentage beside its name in
/// the field; the week it said nothing of is "—".
#[test]
fn the_dialogs_account_card_shows_the_use_its_agents_last_said() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        chat(&r, "rate-warning")?;
        // Its turn over: the card says "Boşta" only when none of the account's chats is at work.
        turn_over(&r)?;
        new_agent(&r)?;
        shell("document.querySelector('.na-modal .fld-account button.sel').click(); return 'ok';")?;
        // (The accounts are read again as the dialog opens.)
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .nacc .b", "text": "%80",
                "timeout_ms": 10000}),
        )
        .map_err(|e| format!("the card has no bar of the use: {e}"))?;
        let card = shell(
            "const shown = (e) => !!e && getComputedStyle(e).display !== 'none' && e.getClientRects().length > 0; \
             const c = document.querySelector('.na-modal .nacc'); \
             const seen = (e) => shown(e) ? e.textContent : null; \
             return JSON.stringify({ \
               bars: [...c.querySelectorAll('.b')].map(shown), \
               pc: [...c.querySelectorAll('.b .pc')].map(seen), \
               width: (c.querySelector('.b .bar i') || {style: {}}).style.width, \
               field: document.querySelector('.na-modal .fld-account .v').textContent, \
               m: [...c.querySelectorAll('.m > span')].map(seen) });",
        )?;
        let card: Value = serde_json::from_str(card.as_str().unwrap_or("{}"))
            .map_err(|e| format!("{e}: {card}"))?;
        assert_eq!(card["bars"], json!([true]), "{card}");
        assert_eq!(card["pc"], json!(["%80", "—"]), "{card}");
        assert_eq!(card["width"], "80%", "{card}");
        assert_eq!(card["field"], "claude · %80", "{card}");
        // Said just now: no "son okuma".
        assert_eq!(card["m"][0], "Boşta", "{card}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The accounts' bars read the use the hub lists for them (`accounts.list` `usage`, #822): before
/// its agents said any, an account's 5-hour and week bars say it is not known ("bilinmiyor"),
/// no number guessed; once a turn of the stand-in agent said it as Claude Code 2 does
/// ("rate-windows": the 5-hour window 50%, the week 23%), the bars say those, each row as v2's
/// (name and share on one line, the bar under them its whole width). Pictures go to
/// `FAUSTIAN_LOOK_DIR` when it is set (`accounts-usage-unknown.png`, `accounts-usage.png`).
#[test]
fn the_accounts_bars_say_the_use_the_hub_lists_and_not_known_before() {
    let s = Scratch::new();
    s.sign_in("claude");
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let card = "#root .ajan .fa-ac-card[data-account=\"claude\"]";
        let accounts = || -> Result<(), String> {
            // The rail's use is drawn a moment after the chat's page is ready (none yet, seen
            // on Linux' CI); a user clicks it once it shows.
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .inbox .fa-use", "timeout_ms": 20000}),
            )?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": "#root .ajan .inbox .fa-use"}),
            )?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": format!("{card} .fa-ac-m"), "timeout_ms": 20000}),
            )?;
            Ok(())
        };
        let meters = || {
            shell(&format!(
                "return [...document.querySelectorAll('{card} .fa-ac-m')].map((m) => [m.firstChild.textContent, m.querySelector('b').textContent]);"
            ))
        };
        accounts()?;
        assert_eq!(
            meters()?,
            json!([["5 saatlik", "bilinmiyor"], ["Haftalık", "bilinmiyor"]]),
            "no number before its agents said one"
        );
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("accounts-usage-unknown.png")}),
        )?;

        // A turn that says the use; the accounts are read again as it ends.
        go_to(&r, "chat")?;
        send(&r, "rate-windows")?;
        drawn(&r, "echo: rate-windows")?;
        accounts()?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{card} .fa-ac-m b"), "text": "%50",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the bars did not say the use: {e}; they say {:?}", meters()))?;
        assert_eq!(
            meters()?,
            json!([["5 saatlik", "%50"], ["Haftalık", "%23"]])
        );
        // Each limit's row as v2's: its name and its share on one line, the bar under them the
        // row's whole width; the name wraps when long, never cut short.
        let rows = shell(&format!(
            "return [...document.querySelectorAll('{card} .fa-ac-m')].map((m) => {{ \
               const [n, p, bar] = [m.firstChild, m.querySelector('b'), m.querySelector('.fa-bar')]; \
               const [a, b, c, w] = [n, p, bar, m].map((e) => e.getBoundingClientRect()); \
               const cs = getComputedStyle(n); \
               return {{ line: Math.abs(a.top - b.top) < 4, under: c.top >= Math.max(a.bottom, b.bottom) - 1, \
                 whole: Math.abs(c.width - w.width) <= 1, \
                 wraps: cs.whiteSpace !== 'nowrap' && cs.textOverflow !== 'ellipsis' }}; }});"
        ))?;
        let want = json!({"line": true, "under": true, "whole": true, "wraps": true});
        assert_eq!(rows, json!([want, want]), "the limits' rows");
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("accounts-usage.png")}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An account past a share of its limit (srgfc4's `quotaWarn`, `quota_warn`): once a turn of
/// the stand-in agent said the 5-hour window at 80% ("rate-warning"), the chat says so in its
/// notice ("\"claude\" hesabı, kullanım yüksek: …") and the account's card under its bars.
/// A picture goes to `FAUSTIAN_LOOK_DIR` when it is set (`accounts-quota.png`).
#[test]
fn a_use_past_a_share_of_the_limit_is_said_in_the_chat_and_on_the_card() {
    let s = Scratch::new();
    s.sign_in("claude");
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        opening_size(&r)?;
        send(&r, "rate-warning")?;
        drawn(&r, "echo: rate-warning")?;
        drawn(
            &r,
            "\"claude\" hesabı, kullanım yüksek: 5 saatlik sınırın %80 kadarı kullanıldı.",
        )?;
        let card = "#root .ajan .fa-ac-card[data-account=\"claude\"]";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .inbox .fa-use", "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .inbox .fa-use"}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{card} .fa-ac-warn"),
                "text": "Kullanım yüksek: 5 saatlik sınırın %80 kadarı kullanıldı.",
                "timeout_ms": 20000}),
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("accounts-quota.png")}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The rail (design/'s `rail()`): "+ Yeni ajan" and the search on top, the places "Ajanlar"
/// (here), "İnceleme", "Projeler" and "Geçmiş", the chats under their project's name with its count, each signed-in
/// account's use at the foot ("bilinmiyor" before its agents said it), and the hub's line once the
/// window said where it is (`shell.pageMsg {page: "hub"}`): ready, or lost with the window's
/// words.
#[test]
fn the_rail_has_the_places_the_projects_the_use_and_the_hub() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        // (The list draws the chat a moment after it opened.)
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .inbox .list .grp + .it",
                "timeout_ms": 20000}),
        )?;
        let rail = shell(
            "const c = document.querySelector('#root .ajan .inbox'); \
             return { top: c.querySelector('.fa-rail-top .fa-new').firstChild.textContent.trim(), \
               places: [...c.querySelectorAll('.fa-places .fa-place')].map(p => [p.textContent, p.getAttribute('aria-current')]), \
               group: c.querySelector('.list .grp .h-label').textContent, \
               row: !!c.querySelector('.list .grp + .it .nm'), \
               use: [...c.querySelectorAll('.fa-rail-foot .fa-u')].map(u => [u.querySelector('.nm').textContent, u.querySelector('.pc').textContent]), \
               hub: (() => { const h = c.querySelector('.fa-rail-foot .fa-hub'); return h.hidden ? null : h.textContent; })() };",
        )?;
        assert_eq!(rail["top"], "+ Yeni ajan", "{rail}");
        assert_eq!(
            rail["places"],
            json!([
                ["Bekleyenler", null],
                ["Ajanlar", "page"],
                ["İnceleme", null],
                ["Projeler", null],
                ["Geçmiş", null]
            ]),
            "{rail}"
        );
        // The chat is under its project, with the project's count.
        assert!(
            rail["group"].as_str().is_some_and(|g| g.ends_with(" · 1")) && rail["row"] == true,
            "{rail}"
        );
        assert_eq!(rail["use"], json!([["claude", "bilinmiyor"]]), "{rail}");
        // The window said where the hub is once the page was ready (#694): ready.
        assert_eq!(rail["hub"], "hub hazır", "{rail}");
        // The window says where the hub is: ready, then lost with its words.
        let hub = |msg: Value| {
            shell(&format!(
                "window.dispatchEvent(new CustomEvent('faustian-page', {{ detail: {{ page: 'hub', msg: {msg} }} }})); \
                 const h = document.querySelector('#root .ajan .inbox .fa-hub'); \
                 return [h.hidden, h.className, h.textContent];"
            ))
        };
        assert_eq!(
            hub(json!({"type": "hubStatus", "state": "ready"}))?,
            json!([false, "fa-hub ready", "hub hazır"])
        );
        assert_eq!(
            hub(json!({"type": "hubStatus", "state": "lost", "note": "hizmet bağlantısı koptu"}))?,
            json!([false, "fa-hub lost", "hizmet bağlantısı koptu"])
        );
        // "Geçmiş" opens the history.
        go_to(&r, "history")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .hs", "timeout_ms": 20000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The new agent dialog keeps the worktree card the owner picked when the hub reads the same
/// folder again (its answer after the pick comes as `newPlace` once more); another folder
/// picked starts anew at "Otomatik". (A late answer used to put "Otomatik" back, and the chat
/// started in the folder, not in the worktree picked.)
#[test]
fn the_dialog_keeps_the_worktree_picked_when_its_folder_is_read_again() {
    let s = Scratch::new();
    s.sign_in("claude");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        new_agent(&r)?;
        // A git folder comes as the hub read it.
        let place = |path: &str| {
            format!(
                "window.dispatchEvent(new MessageEvent('message', {{ origin: location.origin, \
                   data: {{ type: 'areaMsg', area: 'ajanlar', msg: {{ op: 'newPlace', \
                   place: {{ path: '{path}', name: 'repo', shown: '{path}', branch: 'main', agents: 0 }} }} }} }})); \
                 return true;"
            )
        };
        let picked = |want: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": ".na-modal .na-wt",
                    "until": "const on = document.querySelector('.na-modal .na-wt .opt.on > b'); \
                       return on ? on.firstChild.textContent : null;",
                    "text": want, "timeout_ms": 20000}),
            )
        };
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        shell(&place("/w/repo"))?;
        picked("Otomatik")?;
        assert_eq!(
            shell(
                "const c = [...document.querySelectorAll('.na-modal .na-wt .opt')]\
                   .find(c => c.querySelector('b').textContent === 'Yeni worktree'); \
                 c.click(); return true;"
            )?,
            true
        );
        picked("Yeni worktree")?;
        // Read again (the page handles it as it comes): still the one picked.
        shell(&place("/w/repo"))?;
        let on = shell(
            "return document.querySelector('.na-modal .na-wt .opt.on > b').firstChild.textContent;",
        )?;
        assert_eq!(on, "Yeni worktree", "the folder read again kept the pick");
        // Another folder: anew.
        shell(&place("/w/other"))?;
        picked("Otomatik")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The rail's row says what its chat is about: the title the agent gave it once it gave one
/// (the stand-in's "titled" cue, as Claude's adapter's `session_info_update`), in place of the
/// first message; the name stays "Sohbet N".
#[test]
fn a_rows_second_line_is_the_title_its_agent_gave() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        chat(&r, "titled")?;
        let row = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .inbox .list .it .l2",
                "text": "Fix the login page", "timeout_ms": 20000}),
        )?;
        let shown = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const it = [...document.querySelectorAll('#root .ajan .inbox .list .it')]\
                .find((i) => i.querySelector('.l2').textContent === 'Fix the login page'); \
                return it ? it.querySelector('.nm').textContent : null;"}),
        )?;
        assert!(
            shown.as_str().is_some_and(|n| n.starts_with("Sohbet ")),
            "{shown:?} {row:?}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The rail's use at its foot is design/'s button to the accounts: beside the rail, a card for
/// each account and "Hesap ekle". A name typed there adds a Claude account of its own through
/// the hub (`accounts.add`): its card is new, not signed in, with the command to sign it in.
/// The same name again is refused, in the page's words, and nothing is added; "Vazgeç" closes
/// the box. A card's "Kaldır" asks first: the account of the open chat is refused (its chats are
/// not closed), in the page's words; the one added goes, and the view says where its folder
/// went (the data root's trash, where it is). Escape goes back to the chats. Pictures go to
/// `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_rails_use_opens_the_accounts_where_one_is_added_by_its_name() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let wait = |selector: &str, text: Option<&str>| {
            let mut a = json!({"island": "shell", "selector": selector, "timeout_ms": 20000});
            if let Some(t) = text {
                a["text"] = json!(t);
            }
            r.call("island.wait_for", a).map_err(|e| {
                let page = r
                    .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-ac'); return f ? f.innerText : document.querySelector('#root').className;"}))
                    .unwrap_or_default();
                format!("{selector} {text:?}: {e}; the view: {page}")
            })
        };
        // The use is at the rail's foot once the hub's accounts came (a click does not wait for
        // its element: on Linux it was not there yet).
        wait("#root .ajan .fa-rail-foot .fa-use", None)?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .fa-rail-foot .fa-use"}),
        )?;
        wait("#root .ajan.fa-acpage .fa-ac .fa-ac-card", None)?;
        let cards = || {
            shell(
                "return [...document.querySelectorAll('#root .fa-ac .fa-ac-card')].map(c => \
                   [c.querySelector('h2').textContent, c.querySelector('.fa-tag').textContent, \
                    c.classList.contains('fa-new'), !!c.querySelector('.cmd code')]);",
            )
        };
        let before = cards()?;
        let first = before.as_array().map_or(0, Vec::len);
        assert!(first >= 1, "{before}");
        let current = shell(
            "return [document.querySelector('#root .fa-rail-foot .fa-use').getAttribute('aria-current'), \
               [...document.querySelectorAll('#root .ajan .fa-place[aria-current]')].length];",
        )?;
        assert_eq!(
            current,
            json!(["page", 0]),
            "the use is where the view is: {current}"
        );

        // "Hesap ekle" with a name.
        let add = |name: &str| -> Result<(), String> {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": "#root .fa-ac button.fa-ac-add"}),
            )?;
            wait("#root .fa-ac .fa-ac-form #fa-ac-name", None)?;
            r.call(
                "island.type",
                json!({"island": "shell", "selector": "#fa-ac-name", "text": name}),
            )?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": "#root .fa-ac .fa-ac-form .fa-ac-go"}),
            )?;
            Ok(())
        };
        add("İş")?;
        wait("#root .fa-ac .fa-ac-card.fa-new h2", Some("İş"))?;
        let after = cards()?;
        assert_eq!(after.as_array().map_or(0, Vec::len), first + 1, "{after}");
        assert!(
            after
                .as_array()
                .unwrap()
                .contains(&json!(["İş", "Oturum kapalı", true, true])),
            "new, not signed in, with its command: {after}"
        );
        assert_eq!(
            shell("return !!document.querySelector('#root .fa-ac .fa-ac-form');")?,
            false,
            "the box closed"
        );
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("accounts-added.png")}),
            )?;
        }

        // The same name: refused, said in the box, nothing added.
        add("İş")?;
        wait(
            "#root .fa-ac .fa-ac-form .err",
            Some("Bu adla bir hesap zaten var. Başka bir ad seç."),
        )?;
        assert_eq!(
            cards()?.as_array().map_or(0, Vec::len),
            first + 1,
            "nothing added"
        );
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .fa-ac .fa-ac-form .fa-ac-no"}),
        )?;
        wait("#root .fa-ac button.fa-ac-add", None)?;

        // "Kaldır" asks first; the open chat's account is not removed.
        let ids = shell(
            "return [...document.querySelectorAll('#root .fa-ac .fa-ac-card')].map(c => [c.dataset.account, c.querySelector('h2').textContent]);",
        )?;
        let id_of = |name: &str| {
            ids.as_array()
                .and_then(|a| a.iter().find(|c| c[1] == name))
                .and_then(|c| c[0].as_str())
                .map(str::to_string)
                .ok_or(format!("no card {name}: {ids}"))
        };
        let work = id_of("İş")?;
        let busy = ids[0][0].as_str().unwrap_or_default().to_string();
        let card = |id: &str, part: &str| {
            format!("#root .fa-ac .fa-ac-card[data-account=\"{id}\"] {part}")
        };
        let click = |selector: String| {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": selector}),
            )
        };
        click(card(&busy, ".fa-ac-rm"))?;
        wait(&card(&busy, ".fa-ac-ask p"), None)?;
        assert_eq!(
            shell("return document.activeElement && document.activeElement.textContent;")?,
            "Vazgeç",
            "the question takes the keyboard on its Vazgeç"
        );
        click(card(&busy, ".fa-ac-ask .fa-ac-yes"))?;
        wait(
            &card(&busy, ".fa-ac-ask .err"),
            Some("Bu hesabın kapanmamış bir sohbeti var. Önce onu kapat, sonra kaldır."),
        )?;
        assert_eq!(
            cards()?.as_array().map_or(0, Vec::len),
            first + 1,
            "nothing removed"
        );
        click(card(&busy, ".fa-ac-ask .fa-ac-no"))?;
        wait(&card(&busy, ".fa-ac-rm"), None)?;

        // The one added goes; its folder is in the data root's trash.
        click(card(&work, ".fa-ac-rm"))?;
        let asked = wait(&card(&work, ".fa-ac-ask p"), None)?;
        assert!(
            asked["text"]
                .as_str()
                .unwrap_or_default()
                .starts_with("İş kaldırılsın mı?"),
            "{asked}"
        );
        assert_eq!(
            shell("return document.querySelectorAll('#root .fa-ac .fa-ac-ask .err').length;")?,
            0,
            "the other card's refusal is not this one's"
        );
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": std::path::Path::new(&dir).join("accounts-remove-asks.png")}),
            )?;
        }
        click(card(&work, ".fa-ac-ask .fa-ac-yes"))?;
        let note = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .fa-ac .fa-ac-note",
                "until": "const n = document.querySelector('#root .fa-ac .fa-ac-note'); \
                    const there = [...document.querySelectorAll('#root .fa-ac .fa-ac-card h2')].some(h => h.textContent === 'İş'); \
                    return n && !there ? n.textContent : null;",
                "timeout_ms": 20000}),
        )?;
        let said = note["text"].as_str().unwrap_or_default();
        let trash = said
            .strip_prefix("İş kaldırıldı. Klasörü Faustian'ın veri klasöründe ")
            .and_then(|t| t.strip_suffix(" altında; oradan geri alabilirsin."))
            .ok_or(format!("{note}"))?;
        assert!(
            trash.starts_with(&format!("trash/accounts/{work}-")),
            "{note}"
        );
        assert!(
            s.home().join(trash).is_dir(),
            "its folder is where the view says, in the hub's data root: {note}"
        );
        assert_eq!(cards()?.as_array().map_or(0, Vec::len), first, "{note}");
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": std::path::Path::new(&dir).join("accounts-removed.png")}),
            )?;
        }

        // Escape: back to the chats.
        shell(
            "document.activeElement && document.activeElement.blur(); \
             document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); return true;",
        )?;
        wait(
            "#root > .ajan:not(.fa-acpage) .fa-place[data-route=\"chat\"][aria-current=\"page\"]",
            None,
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The rail's "Projeler": the projects view beside the rail. The hub here has no project, and the
/// view says so. A project's items as the pane gives them
/// (`common::PROJECTS`) are drawn as design/ does: the phases and views with their counts, the
/// items under their phase with their status, criteria and PR, one that could not be read with
/// its error, and the picked one's details. A row picks its item; a view in the tree keeps its
/// items; another project goes to the pane; Escape goes back to the chats.
#[test]
fn the_projects_place_shows_the_projects_beside_the_rail() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // At the size it opens at on a large screen: the CI's macOS opens it smaller, where
        // the projects' columns leave the rows and the buttons out of sight.
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let said = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-pjpage .fa-pj .fa-pj-empty h3",
                "until": "const h = document.querySelector('#root .ajan.fa-pjpage .fa-pj .fa-pj-empty h3'); \
                    return h && !/okunuyor/.test(h.textContent) ? h.textContent : null;",
                "timeout_ms": 20000}),
        )?;
        assert_eq!(said["text"], "Bu bilgisayarda proje yok", "{said}");
        let places = shell(
            "return [...document.querySelectorAll('#root .ajan .fa-places .fa-place')].map(p => [p.textContent, p.getAttribute('aria-current')]);",
        )?;
        assert_eq!(
            places,
            json!([
                ["Bekleyenler", null],
                ["Ajanlar", null],
                ["İnceleme", null],
                ["Projeler", "page"],
                ["Geçmiş", null]
            ])
        );

        // A project's items, drawn where the view is.
        let draw = format!(
            "window.__posted = []; \
             const el = window.FaustianProjects.screen({}, (m) => window.__posted.push(m)); \
             document.querySelector('#root .ajan.fa-pjpage .fa-pj').replaceWith(el); \
             const q = (s) => [...el.querySelectorAll(s)]; \
             const det = el.querySelector('.fa-pj-det'); \
             return {{ meta: el.querySelector('.fa-pj-bar .meta').textContent, \
               pick: q('.fa-pj-pick option').map(o => [o.value, o.selected]), \
               tree: q('.fa-pj-row').map(b => [b.dataset.view, b.querySelector('.ell').textContent, b.querySelector('.end').textContent, b.getAttribute('aria-current')]), \
               groups: q('.fa-pj-grp td').map(t => t.textContent), \
               rows: q('tbody tr[data-item]').map(t => [t.dataset.item, t.querySelector('.nm').textContent, t.querySelector('.fa-st').textContent, t.children[2].textContent, t.children[3].textContent]), \
               subs: q('tbody tr[data-item] .fa-pj-sub').map(t => t.textContent), \
               sel: q('tbody tr.sel').map(t => t.dataset.item), \
               banner: (el.querySelector('.fa-pj-banner') || {{}}).textContent || null, \
               det: [det.querySelector('h2').textContent, det.querySelectorAll('.crit').length, det.querySelectorAll('.crit[aria-checked=\"true\"]').length, \
                 (det.querySelector('.fa-pj-who .nm') || {{}}).textContent || null, [...det.querySelectorAll('.fa-pj-deps')].map(d => d.textContent)] }};",
            common::PROJECTS
        );
        let seen = shell(&draw)?;
        assert_eq!(
            seen["meta"], "kumbara · 9 madde · 2 çalışıyor · 1 incelemede · 1 okunamadı",
            "{seen}"
        );
        assert_eq!(
            seen["pick"],
            json!([["kumbara", true], ["harita", false]]),
            "{seen}"
        );
        assert_eq!(
            seen["tree"],
            json!([
                ["all", "Hepsi", "9", "true"],
                ["phase:ph0001", "Ödeme yenileme", "4", null],
                ["phase:ph0002", "Erişilebilirlik", "3", null],
                ["phase:ph0003", "Sürüm 2.4", "1", null],
                ["review", "İncelemem gereken", "1", null],
                ["agent", "Ajanda olan", "3", null],
                ["unassigned", "Atanmamış", "1", null]
            ]),
            "{seen}"
        );
        assert_eq!(
            seen["groups"],
            json!([
                "Ödeme yenileme",
                "Erişilebilirlik",
                "Sürüm 2.4",
                "Okunamayanlar"
            ]),
            "{seen}"
        );
        assert_eq!(
            seen["rows"],
            json!([
                [
                    "k3x9pa",
                    "Sepet toplamı tek yuvarlama",
                    "Çalışıyor",
                    "2/5",
                    "#212"
                ],
                [
                    "v8m2qe",
                    "Ödeme testi ara sıra düşüyor",
                    "İncelemede",
                    "3/3",
                    "#209"
                ],
                ["p4c7wz", "İndirim kodu olayları", "Yapılacak", "0/4", "—"],
                [
                    "g1h6tn",
                    "Fatura PDF'inde kuruş sapması",
                    "Yeniden açıldı",
                    "3/4",
                    "#198"
                ],
                ["r5d2kf", "Ödeme formu etiketleri", "Bitti", "4/4", "#211"],
                [
                    "m7q3sb",
                    "Odak sırası denetimi CI'da",
                    "Kabul edildi",
                    "2/2",
                    "#204"
                ],
                ["z2w8yh", "Yüksek kontrast teması", "Bırakıldı", "0/3", "—"],
                ["b6n1ux", "Bağımlılıkları yükselt", "Çalışıyor", "1/3", "—"],
                ["h9e4ld", "h9e4ld", "Okunamadı", "—", "—"]
            ]),
            "{seen}"
        );
        let subs = seen["subs"].as_array().unwrap();
        assert_eq!(subs[0], "k3x9paÖdeme akışı", "{seen}");
        assert_eq!(subs[2], "p4c7wzAtanmadı· 1 maddeyi bekliyor", "{seen}");
        // One that could not be read: where (its file and line) and why, in the page's words.
        assert_eq!(
            subs[8],
            "items/h9e4ld.md · satır 7Bilinmeyen durum \"review\". Olabilecekler: todo, \
             running, done, toReview, accepted, reopened, dropped.",
            "{seen}"
        );
        assert_eq!(seen["sel"], json!(["k3x9pa"]), "{seen}");
        assert!(
            seen["banner"]
                .as_str()
                .is_some_and(|b| b.starts_with("1 madde okunamadı.")),
            "{seen}"
        );
        assert_eq!(
            seen["det"],
            json!([
                "Sepet toplamı tek yuvarlama",
                5,
                2,
                "Ödeme akışı",
                ["Bunu bekleyen: p4c7wz İndirim kodu olayları"]
            ]),
            "{seen}"
        );

        // A row picks its item; a view keeps its items (each a click, then drawn again).
        let after = |js: &str| -> Result<Value, String> {
            shell(&format!(
                "{js} \
                 const el = window.FaustianProjects.screen({}, () => {{}}); \
                 document.querySelector('#root .ajan.fa-pjpage .fa-pj').replaceWith(el); \
                 return {{ sel: [...el.querySelectorAll('tbody tr.sel')].map(t => t.dataset.item), \
                   rows: [...el.querySelectorAll('tbody tr[data-item]')].map(t => t.dataset.item), \
                   h2: el.querySelector('.fa-pj-det h2').textContent }};",
                common::PROJECTS
            ))
        };
        let picked =
            after("document.querySelector('#root .fa-pj tr[data-item=\"v8m2qe\"] .nm').click();")?;
        assert_eq!(
            (&picked["sel"], &picked["h2"]),
            (&json!(["v8m2qe"]), &json!("Ödeme testi ara sıra düşüyor")),
            "{picked}"
        );
        let viewed = after(
            "document.querySelector('#root .fa-pj .fa-pj-row[data-view=\"unassigned\"]').click();",
        )?;
        assert_eq!(viewed["rows"], json!(["p4c7wz"]), "{viewed}");
        assert_eq!(viewed["h2"], "İndirim kodu olayları", "{viewed}");
        let phase = after(
            "document.querySelector('#root .fa-pj .fa-pj-row[data-view=\"phase:ph0002\"]').click();",
        )?;
        assert_eq!(
            phase["rows"],
            json!(["r5d2kf", "m7q3sb", "z2w8yh"]),
            "{phase}"
        );
        // From as wide as the design to as narrow as the window goes (c98tv5 saw no names at
        // 900 px): each item's name keeps a column of its own and the picked one's details are
        // seen, beside the table or under it. A picture of each goes to `FAUSTIAN_LOOK_DIR` when
        // it is set. The window is as wide as it was again.
        let was = r.call("window.place", json!({}))?;
        let mut names = Vec::new();
        for w in [900.0, 1000.0, 1100.0, 1200.0, 1300.0, 1440.0, 1600.0] {
            r.call("window.resize", json!({"w": w, "h": 640.0}))?;
            // A resize changes no element: its width is read again until it is the new one.
            for _ in 0..500 {
                if shell("return innerWidth;")?
                    .as_f64()
                    .is_some_and(|x| (x - w).abs() < 1.0)
                {
                    break;
                }
            }
            let seen = shell(
                "const tds = [...document.querySelectorAll('#root .fa-pj tbody tr[data-item] td.ttl')]; \
                 return [innerWidth, Math.round(Math.min(...tds.map(t => t.getBoundingClientRect().width))), \
                   (({width, height}) => [Math.round(width), Math.round(height)])(document.querySelector('#root .fa-pj-det').getBoundingClientRect())];",
            )?;
            names.push(seen);
            if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
                r.call(
                    "island.snapshot",
                    json!({"island": "shell", "path": std::path::Path::new(&dir).join(format!("projects-{w}.png"))}),
                )?;
            }
        }
        r.call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;
        assert!(
            names
                .iter()
                .all(|n| n[1].as_f64().is_some_and(|x| x >= 180.0)
                    && n[2][0].as_f64().is_some_and(|x| x >= 280.0)
                    && n[2][1].as_f64().is_some_and(|x| x >= 200.0)),
            "each width's [innerWidth, narrowest name, details' width and height]: {names:?}"
        );

        // Another project goes to the pane.
        let posted = shell(&format!(
            "window.__posted = []; \
             const el = window.FaustianProjects.screen({}, (m) => window.__posted.push(m)); \
             const s = el.querySelector('.fa-pj-pick'); s.value = 'harita'; s.dispatchEvent(new Event('change')); \
             return window.__posted;",
            common::PROJECTS
        ))?;
        assert_eq!(posted, json!([{"op": "projectPick", "project": "harita"}]));

        // Escape: back to the chats.
        shell(
            "document.activeElement && document.activeElement.blur(); \
             document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); return true;",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root > .ajan:not(.fa-pjpage) .fa-place[data-route=\"chat\"][aria-current=\"page\"]",
                "timeout_ms": 10000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view follows the project's files (dvvkc0's `projects.changed`): an item's file
/// changed by hand (as v2, git or another window would) is drawn as it is now, with no click, its
/// row and its detail. It runs in a window as small as a macos-15 runner's screen gives (1024
/// wide): the item's row is then cut off below the table's part in view, above the details,
/// and is scrolled to as a user would. A picture goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_projects_view_follows_an_items_file_changed_by_hand() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        r.call("window.resize", json!({"w": 1024.0, "h": 640.0}))?;
        go_to(&r, "projects")?;
        let row = "#root .ajan.fa-pjpage .fa-pj tbody tr[data-item=\"h7j8k9\"]";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{row} .fa-st"), "text": "Yapılacak",
                "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{row} .nm")}),
        )?;
        // The file changed by hand: done, a revision on, a new title.
        let text = std::fs::read_to_string(&file).unwrap();
        let changed = text
            .replace("\nstatus: todo\n", "\nstatus: done\n")
            .replace("\nrev: 1\n", "\nrev: 2\n")
            .replace(
                "title: \"Read only: list, overview, item\"",
                "title: \"Read only: changed by hand\"",
            );
        assert_ne!(changed, text, "the fixture is as this test reads it");
        std::fs::write(&file, changed).unwrap();
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{row} .fa-st"), "text": "Bitti",
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the row did not follow its file: {e}"))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-pjpage .fa-pj .fa-pj-det h2",
                "text": "Read only: changed by hand", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the detail did not follow its file: {e}"))?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-changed-by-hand.png")}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view drawn again while the user is down its list (the project read again: an
/// item's file changed, as an agent at work changes it) keeps the list where it was scrolled to,
/// and the item's panel too; another view starts at its top.
#[test]
fn the_projects_list_keeps_its_scroll_when_the_project_is_read_again() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects/plan");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/plid01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    // A list longer than the window: twenty more items to do in phase A, each with a long
    // description (the item's panel scrolls too).
    let items = s.work().join(".faustian/project/items");
    let one = std::fs::read_to_string(items.join("pn0005.md")).unwrap();
    let long = "Bir satır daha. ".repeat(80);
    for n in 0..20 {
        let id = format!("pz{n:04}");
        let text = one
            .replace("id: pn0005", &format!("id: {id}"))
            .replace("title: Not a draft", &format!("title: Long list {n:02}"))
            .replace("order: x", &format!("order: z{n:02}"));
        assert_ne!(text, one, "the fixture is as this test reads it");
        std::fs::write(items.join(format!("{id}.md")), format!("{text}\n{long}\n")).unwrap();
    }
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        opening_size(&r)?;
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        let shell = |js: String| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let last = format!("{pj} tbody tr[data-item=\"pz0019\"]");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": last, "text": "Long list 19", "timeout_ms": 20000}),
        )?;
        let first = format!("{pj} tbody tr[data-item=\"pz0000\"] .nm");
        shell(format!(
            "document.querySelector({}).scrollIntoView({{block: 'center'}}); return true;",
            json!(first)
        ))?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": first}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{pj} .fa-pj-det h2"), "text": "Long list 00",
                "timeout_ms": 20000}),
        )?;
        // Down the list and down the item's panel; the elements marked, to know them drawn anew.
        let down = shell(format!(
            "const l = document.querySelector('{pj} .fa-pj-scroll'), d = document.querySelector('{pj} .fa-pj-det'); \
             l.scrollTop = l.scrollHeight; d.scrollTop = d.scrollHeight; l.dataset.old = d.dataset.old = '1'; \
             return [l.scrollHeight > l.clientHeight + 100, d.scrollHeight > d.clientHeight + 100, l.scrollTop, d.scrollTop];"
        ))?;
        assert_eq!(
            (&down[0], &down[1]),
            (&json!(true), &json!(true)),
            "both scroll: {down}"
        );
        let (list_at, det_at) = (down[2].as_f64().unwrap(), down[3].as_f64().unwrap());
        assert!(list_at > 100.0 && det_at > 100.0, "{down}");

        // An item's file changed (another than the one picked): the project read again.
        let file = items.join("pz0010.md");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace("Long list 10", "Long list ten")).unwrap();
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{pj} tbody tr[data-item=\"pz0010\"]"),
                "text": "Long list ten", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("the list did not follow the file: {e}"))?;
        let now = shell(format!(
            "const l = document.querySelector('{pj} .fa-pj-scroll'), d = document.querySelector('{pj} .fa-pj-det'); \
             return [l.dataset.old || null, d.dataset.old || null, l.scrollTop, d.scrollTop];"
        ))?;
        assert_eq!(
            (&now[0], &now[1]),
            (&Value::Null, &Value::Null),
            "drawn anew: {now}"
        );
        assert!(
            (now[2].as_f64().unwrap() - list_at).abs() < 2.0
                && (now[3].as_f64().unwrap() - det_at).abs() < 2.0,
            "kept where they were ({list_at}, {det_at}): {now}"
        );

        // Another view ("Yapılacak" in the tree) and another item: from their tops.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{pj} [data-view=\"phase:pa0001\"]")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("const l = document.querySelector('{pj} .fa-pj-scroll'); return l && !l.dataset.old && l.scrollTop === 0 ? true : null;")}),
        )
        .map_err(|e| format!("another view did not start at its top: {e}"))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view's detail writes the picked item's title, description and acceptance
/// criteria through the real hub (dvvkc0's `item.edit`), into the item's file, each opened by a
/// click on it and saved with "Kaydet": the title (not with none), the description where there
/// was one, the criteria one per line where there were none, then one done by hand kept done as
/// the criteria are written again. "İptal" and Esc write nothing. Pictures of an editor and the
/// written item go to `FAUSTIAN_LOOK_DIR` when it is set (`projects-item-edit.png`,
/// `projects-item-edited.png`).
#[test]
fn the_projects_detail_writes_an_items_title_description_and_criteria_into_its_file() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let read = || {
        std::fs::read_to_string(&file)
            .unwrap_or_default()
            .replace("\r\n", "\n")
    };
    let field = |key: &str| -> Option<String> {
        read()
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let row = "#root .ajan.fa-pjpage .fa-pj tbody tr[data-item=\"h7j8k9\"]";
        let det = "#root .ajan.fa-pjpage .fa-pj .fa-pj-det";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": row, "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{row} .nm")}),
        )?;
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
        };
        // The part's editor, opened by a click on what it shows; its text typed in.
        let open = |part: &str| -> Result<(), String> {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("{det} .fa-pj-ed-{part} > :first-child")}),
            )?;
            wait(format!("{det} .fa-pj-editor"), "")?;
            Ok(())
        };
        let typed = |text: &str| -> Result<(), String> {
            r.call(
                "island.type",
                json!({"island": "shell", "selector": format!("{det} .fa-pj-editor :is(input, textarea)"),
                    "text": text}),
            )?;
            Ok(())
        };
        let save = || -> Result<(), String> {
            // Where a user scrolls to: the detail is taller than the window here.
            shell(&format!(
                "document.querySelector('{det} .fa-pj-editor .fa-pj-save').scrollIntoView({{block: 'nearest'}}); return true;"
            ))?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("{det} .fa-pj-editor .fa-pj-save")}),
            )?;
            // Written: the editor is gone.
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector('{det} .fa-pj-editor') ? null : true;")}),
            )
            .map_err(|e| {
                let note = shell(&format!(
                    "const n = document.querySelector('{det} .fa-pj-note'); return n ? n.textContent : null;"
                ))
                .unwrap_or_default();
                format!("the editor did not close: {e}; it said {note}")
            })?;
            Ok(())
        };
        wait(format!("{det} h2"), "Read only")?;

        // The title: not saved empty; "İptal" writes nothing; then it is written.
        open("title")?;
        typed("   ")?;
        let off = shell(&format!(
            "return document.querySelector('{det} .fa-pj-editor .fa-pj-save').disabled;"
        ))?;
        assert_eq!(off, true, "an empty title is not saved");
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{det} .fa-pj-editor .fa-pj-no")}),
        )?;
        wait(format!("{det} h2"), "Read only")?;
        open("title")?;
        typed("Read only: list and overview")?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-edit.png")}),
        )?;
        save()?;
        wait(format!("{det} h2"), "Read only: list and overview")?;
        wait(format!("{row} .nm"), "Read only: list and overview")?;
        assert_eq!(
            (field("title").as_deref(), field("rev").as_deref()),
            (Some("\"Read only: list and overview\""), Some("2"))
        );

        // The description, where there was one; Esc writes nothing.
        open("description")?;
        typed("Lists the projects.")?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("document.querySelector('{det} .fa-pj-editor textarea').dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}})); return true;")}),
        )?;
        wait(
            format!("{det} .fa-pj-ed-description"),
            "A draft: not counted in progress.",
        )?;
        open("description")?;
        typed("Lists the projects and their items.")?;
        save()?;
        wait(
            format!("{det} .fa-pj-ed-description"),
            "Lists the projects and their items.",
        )?;
        assert!(
            read().contains("Lists the projects and their items."),
            "{}",
            read()
        );
        assert!(!read().contains("A draft: not counted"), "{}", read());

        // The criteria, where there were none ("Henüz ölçüt yok…"), one per line.
        wait(
            format!("{det} .fa-pj-ed-criteria .fa-pj-none"),
            "Henüz ölçüt yok",
        )?;
        open("criteria")?;
        typed("Lists every project\n\nShows an item's file")?;
        save()?;
        wait(format!("{det} .fa-pj-ed-criteria"), "Shows an item's file")?;
        let crits = shell(&format!(
            "return [...document.querySelectorAll('{det} .crit')].map(c => [c.textContent, c.getAttribute('aria-checked')]);"
        ))?;
        assert_eq!(
            crits,
            json!([
                ["Lists every project", "false"],
                ["Shows an item's file", "false"]
            ])
        );
        assert_eq!(field("rev").as_deref(), Some("4"));
        // One done by hand: written again with one more, it stays done.
        let text = read();
        std::fs::write(
            &file,
            text.replace("- [ ] Lists every project", "- [x] Lists every project"),
        )
        .unwrap();
        wait(
            format!("{det} .crit[aria-checked=\"true\"]"),
            "Lists every project",
        )?;
        open("criteria")?;
        typed("Lists every project\nShows an item's file\nSays an unreadable one")?;
        save()?;
        wait(
            format!("{det} .fa-pj-ed-criteria"),
            "Says an unreadable one",
        )?;
        assert!(read().contains("- [x] Lists every project"), "{}", read());
        assert!(
            read().contains("- [ ] Says an unreadable one"),
            "{}",
            read()
        );
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-edited.png")}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view's detail sets the picked item's agent settings through the real hub
/// (dvvkc0's `item.set`), into the item's file: "Ajan ayarları" shows the seven (araç, model,
/// efor, mod, hesap, inceleme modeli, inceleme hesabı), "Varsayılan" where the item writes none,
/// and opens by a click on them. A model that is not right is refused: the editor stays open
/// with why in Turkish under the model's field, and nothing is written. A right one, an effort
/// and the reviewer's model are written, and shown; an effort emptied is taken out
/// ("Varsayılan" again). Pictures go to `FAUSTIAN_LOOK_DIR` when it
/// is set (`projects-item-settings-refused.png`, `projects-item-settings.png`).
#[test]
fn the_projects_detail_sets_an_items_agent_settings_into_its_file() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let read = || {
        std::fs::read_to_string(&file)
            .unwrap_or_default()
            .replace("\r\n", "\n")
    };
    let field = |key: &str| -> Option<String> {
        read()
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let row = "#root .ajan.fa-pjpage .fa-pj tbody tr[data-item=\"h7j8k9\"]";
        let det = "#root .ajan.fa-pjpage .fa-pj .fa-pj-det";
        let ed = format!("{det} .fa-pj-setting");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": row, "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{row} .nm")}),
        )?;
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
        };
        wait(format!("{det} h2"), "Read only")?;
        // What the panel shows of each setting.
        let shown = || {
            shell(&format!(
                "return [...document.querySelectorAll('{det} .fa-pj-setgrid dd')].map(d => d.textContent);"
            ))
        };
        wait(format!("{det} .fa-pj-ed-settings"), "Ajan ayarları")?;
        assert_eq!(shown()?, json!(vec!["Varsayılan"; 7]));
        let open = || -> Result<(), String> {
            shell(&format!(
                "document.querySelector('{det} .fa-pj-ed-settings').scrollIntoView({{block: 'nearest'}}); return true;"
            ))?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("{det} .fa-pj-ed-settings > :first-child")}),
            )?;
            wait(ed.clone(), "")?;
            Ok(())
        };
        let typed = |k: &str, text: &str| -> Result<(), String> {
            // Where a user scrolls to: the editor is taller than the window here.
            shell(&format!(
                "document.querySelector('{ed} #fa-pj-set-{k}').scrollIntoView({{block: 'center'}}); return true;"
            ))?;
            r.call(
                "island.type",
                json!({"island": "shell", "selector": format!("{ed} #fa-pj-set-{k}"), "text": text}),
            )?;
            Ok(())
        };
        let save = || -> Result<(), String> {
            shell(&format!(
                "document.querySelector('{ed} .fa-pj-save').scrollIntoView({{block: 'nearest'}}); return true;"
            ))?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("{ed} .fa-pj-save")}),
            )?;
            Ok(())
        };
        let closed = || -> Result<(), String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector('{ed}') ? null : true;")}),
            )
            .map_err(|e| {
                let note = shell(&format!(
                    "const n = document.querySelector('{det} .fa-pj-note'); return n ? n.textContent : null;"
                ))
                .unwrap_or_default();
                format!("the editor did not close: {e}; it said {note}")
            })?;
            Ok(())
        };

        // A model that is not right: refused, said under its field; nothing written.
        let before = read();
        open()?;
        typed("model", "gpt-9")?;
        save()?;
        wait(
            format!("{ed} .fa-pj-set-model .fa-pj-fieldnote"),
            "model \"gpt-9\" bu araçta yok; olabilecekler: fable, opus, sonnet, haiku",
        )?;
        let said = shell(&format!(
            "const m = document.querySelector('{ed} #fa-pj-set-model'); \
             return [m.value, m.getAttribute('aria-invalid'), \
               document.querySelector('{ed} [role=alert]').textContent, \
               document.querySelectorAll('{ed} .fa-pj-fieldnote').length];"
        ))?;
        assert_eq!(
            said,
            json!([
                "gpt-9",
                "true",
                "Ayarlar kaydedilmedi: uygun olmayanlar alanlarının altında yazıyor.",
                1
            ])
        );
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-settings-refused.png")}),
        )?;
        assert_eq!(read(), before, "nothing written when refused");

        // A right model, an effort and the reviewer's model: written, and shown.
        typed("model", "opus")?;
        typed("effort", "high")?;
        typed("reviewModel", "haiku")?;
        save()?;
        closed()?;
        wait(format!("{det} .fa-pj-setgrid .fa-pj-set-model"), "opus")?;
        assert_eq!(
            (
                field("model").as_deref(),
                field("effort").as_deref(),
                field("reviewModel").as_deref()
            ),
            (Some("opus"), Some("high"), Some("haiku"))
        );
        assert_eq!(
            shown()?,
            json!([
                "Varsayılan",
                "opus",
                "high",
                "Varsayılan",
                "Varsayılan",
                "haiku",
                "Varsayılan"
            ])
        );
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-settings.png")}),
        )?;

        // The effort emptied: taken out of the file, the default again.
        open()?;
        typed("effort", "")?;
        save()?;
        closed()?;
        wait(
            format!("{det} .fa-pj-setgrid .fa-pj-set-effort"),
            "Varsayılan",
        )?;
        assert_eq!(
            (field("model").as_deref(), field("effort")),
            (Some("opus"), None)
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view's bar commits the project's own files through the real hub
/// (`project.commit`, v2's "Proje Değişikliklerini İşle"): "Değişiklikleri işle" commits only
/// `.faustian/project/`, with v2's message, and says "İşlendi: <its first line>" under the bar;
/// the file the user staged stays staged and out of it. Asked again with nothing changed, it
/// says "İşlenecek proje değişikliği yok." and makes no commit. A picture goes to
/// `FAUSTIAN_LOOK_DIR` when it is set (`projects-commit.png`).
#[test]
fn the_projects_view_commits_a_projects_own_files_from_its_bar() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    s.git(&work, &["init", "-q"]);
    s.git(&work, &["add", "-A"]);
    s.git(&work, &["commit", "-q", "-m", "first"]);
    // Who commits, as the user's repository says it: the hub reads no settings of the machine's.
    for (k, v) in [
        ("user.name", "Tester"),
        ("user.email", "t@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        s.git(&work, &["config", k, v]);
    }
    let item = work.join(".faustian/project/items/m0n1p2.md");
    let text = std::fs::read_to_string(&item).unwrap();
    std::fs::write(&item, text.replace("status: done", "status: accepted")).unwrap();
    std::fs::write(work.join("mine.txt"), "mine\n").unwrap();
    s.git(&work, &["add", "mine.txt"]);
    let commits = || {
        s.git(&work, &["rev-list", "--count", "HEAD"])
            .trim()
            .to_string()
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        go_to(&r, "projects")?;
        let page = "#root .ajan.fa-pjpage .fa-pj";
        let button = format!("{page} .fa-pj-bar .fa-pj-commit");
        let said = format!("{page} .fa-pj-committed");
        let wait = |sel: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
        };
        wait(&button, "Değişiklikleri işle")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": button}),
        )?;
        wait(&said, "İşlendi: Write the status: accepted")?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-commit.png")}),
        )?;
        assert_eq!(commits(), "2");
        assert_eq!(
            s.git(&work, &["log", "-1", "--format=%s"]).trim(),
            "Write the status: accepted"
        );
        assert_eq!(
            s.git(&work, &["show", "--name-only", "--format=", "HEAD"])
                .trim(),
            ".faustian/project/items/m0n1p2.md"
        );
        assert_eq!(
            s.git(&work, &["diff", "--cached", "--name-only"]).trim(),
            "mine.txt"
        );

        // Nothing changed since: said so, no commit.
        wait(&button, "Değişiklikleri işle")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": button}),
        )?;
        wait(&said, "İşlenecek proje değişikliği yok.")?;
        assert_eq!(commits(), "2");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view's detail writes the picked item's flags and what it waits for through the
/// real hub (`item.edit`), into the item's file, with v2's words: "Etiketler" written with
/// commas (the hub keeps them its way: "Risky" is "risky"), and "Neyi Bekliyor…" ticked among
/// the project's other items, the one that waits for it already not to be ticked (the two would
/// wait for each other). Untick one and Enter: the rest is written; all of them done, the
/// detail says what it waited for. An id the project has not is said and left out. Pictures
/// go to `FAUSTIAN_LOOK_DIR` when it is set (`projects-item-waits-pick.png`,
/// `projects-item-flags.png`).
#[test]
fn the_projects_detail_writes_an_items_flags_and_what_it_waits_for_into_its_file() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let field = |key: &str| -> Option<String> {
        std::fs::read_to_string(&file)
            .unwrap_or_default()
            .replace("\r\n", "\n")
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let row = "#root .ajan.fa-pjpage .fa-pj tbody tr[data-item=\"h7j8k9\"]";
        let det = "#root .ajan.fa-pjpage .fa-pj .fa-pj-det";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": row, "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{row} .nm")}),
        )?;
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
        };
        // A click where a user scrolls to first: the detail is taller than the window here.
        let click = |sel: String| {
            shell(&format!(
                "const e = document.querySelector({}); if (e) e.scrollIntoView({{block: 'nearest'}}); return true;",
                json!(sel)
            ))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        let closed = || -> Result<(), String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector('{det} .fa-pj-editor') ? null : true;")}),
            )
            .map_err(|e| {
                let note = shell(&format!(
                    "const n = document.querySelector('{det} .fa-pj-note'); return n ? n.textContent : null;"
                ))
                .unwrap_or_default();
                format!("the editor did not close: {e}; it said {note}")
            })?;
            Ok(())
        };
        wait(format!("{det} .fa-pj-ed-flags"), "#p1#hub")?;

        // The flags, with commas, as v2 asks for them.
        click(format!("{det} .fa-pj-ed-flags > :first-child"))?;
        let value = shell(&format!(
            "return document.querySelector('{det} .fa-pj-editor input').value;"
        ))?;
        assert_eq!(value, "p1, hub");
        r.call(
            "island.type",
            json!({"island": "shell", "selector": format!("{det} .fa-pj-editor input"),
                "text": "p1, needs-design, Risky"}),
        )?;
        click(format!("{det} .fa-pj-editor .fa-pj-save"))?;
        closed()?;
        wait(format!("{det} .fa-pj-ed-flags"), "#p1#needs-design#risky")?;
        assert_eq!(field("flags").as_deref(), Some("[p1, needs-design, risky]"));

        // What it waits for: nothing yet; d4e5f6 waits for it, so it cannot be ticked.
        wait(
            format!("{det} .fa-pj-ed-blockedBy .fa-pj-none"),
            "Neyi Bekliyor…",
        )?;
        click(format!("{det} .fa-pj-ed-blockedBy .fa-pj-none"))?;
        wait(
            format!("{det} .fa-pj-editor legend"),
            "Read only: list, overview, item öncesinde hangi işler bitmeli?",
        )?;
        let picks = shell(&format!(
            "return [...document.querySelectorAll('{det} .fa-pj-wait input')].map(i => [i.value, i.checked, i.disabled]);"
        ))?;
        let picks = picks.as_array().cloned().unwrap_or_default();
        assert!(picks.contains(&json!(["d4e5f6", false, true])), "{picks:?}");
        assert!(
            !picks.iter().any(|p| p[0] == "h7j8k9" || p[0] == "g0al00"),
            "neither itself nor the goal: {picks:?}"
        );
        click(format!("{det} .fa-pj-wait input[value=\"m0n1p2\"]"))?;
        click(format!("{det} .fa-pj-wait input[value=\"r9s8t7\"]"))?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-waits-pick.png")}),
        )?;
        click(format!("{det} .fa-pj-editor .fa-pj-save"))?;
        closed()?;
        // m0n1p2 is done, not accepted: it is still waited for.
        wait(
            format!("{det} .fa-pj-ed-blockedBy"),
            "Bunu bekliyor: m0n1p2 Write the status",
        )?;
        assert_eq!(field("blockedBy").as_deref(), Some("[m0n1p2, r9s8t7]"));

        // Unticked and Enter: the rest is written; all of it accepted, what it waited for.
        click(format!("{det} .fa-pj-ed-blockedBy > :first-child"))?;
        click(format!("{det} .fa-pj-wait input[value=\"m0n1p2\"]"))?;
        shell(&format!(
            "document.querySelector('{det} .fa-pj-wait input[value=\"r9s8t7\"]').dispatchEvent(new KeyboardEvent('keydown', {{key: 'Enter', bubbles: true}})); return true;"
        ))?;
        closed()?;
        wait(
            format!("{det} .fa-pj-ed-blockedBy"),
            "Bekledikleri: r9s8t7 Accepted leaf",
        )?;
        assert_eq!(field("blockedBy").as_deref(), Some("[r9s8t7]"));
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-flags.png")}),
        )?;

        // An id the project has not (written in by hand): said, not ticked; saved, it is left
        // out, as the hub would refuse it.
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            text.replace("blockedBy: [r9s8t7]", "blockedBy: [r9s8t7, gone00]"),
        )
        .unwrap();
        wait(
            format!("{det} .fa-pj-ed-blockedBy"),
            "Bunu bekliyor: gone00",
        )?;
        click(format!("{det} .fa-pj-ed-blockedBy > :first-child"))?;
        wait(format!("{det} .fa-pj-editor legend"), "öncesinde")?;
        let picks = shell(&format!(
            "return [...document.querySelectorAll('{det} .fa-pj-wait')].filter(l => ['r9s8t7', 'gone00'].includes(l.querySelector('input').value)).map(l => [l.querySelector('input').value, l.querySelector('input').checked, l.querySelector('input').disabled, l.lastChild.textContent]);"
        ))?;
        assert_eq!(
            picks,
            json!([
                ["r9s8t7", true, false, "Kabul edildi"],
                ["gone00", false, true, "Projede yok"]
            ])
        );
        click(format!("{det} .fa-pj-editor .fa-pj-save"))?;
        closed()?;
        assert_eq!(field("blockedBy").as_deref(), Some("[r9s8t7]"));
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view adds and deletes items through the real hub (`items.create`,
/// `item.delete`), as files: "Yeni madde" in the bar adds one under the goal (v2's "… altındaki
/// yeni işin başlığı"), picked once made; the detail's "Alt iş ekle" one under the item picked.
/// "Sil" asks first (v2's "… silinsin mi?", with how many items go with it; "İptal" and Esc
/// delete nothing), then deletes the file and its log, the items under it too; one that could
/// not be read is deleted the same way. One the hub refuses to delete stays, the list as it
/// was, why said over the question. Pictures go to `FAUSTIAN_LOOK_DIR` when it is set
/// (`projects-item-add.png`, `projects-item-delete.png`).
#[test]
fn the_projects_view_adds_and_deletes_items_as_files() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let items = s.work().join(".faustian/project/items");
    // The id of the item file whose title is `title`, if there is one.
    let file_of = |title: &str| -> Option<String> {
        std::fs::read_dir(&items).ok()?.flatten().find_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let id = name.strip_suffix(".md")?.to_string();
            let text = std::fs::read_to_string(e.path()).ok()?;
            text.lines()
                .any(|l| l.starts_with("title: ") && l.trim_matches(|c| c == '"').ends_with(title))
                .then_some(id)
        })
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        let det = format!("{pj} .fa-pj-det");
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
        };
        // A click where a user scrolls to first.
        let click = |sel: String| {
            shell(&format!(
                "const e = document.querySelector({}); if (e) e.scrollIntoView({{block: 'nearest'}}); return true;",
                json!(sel)
            ))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        let pick = |id: &str| click(format!("{pj} tbody tr[data-item=\"{id}\"] .nm"));
        let gone = |sel: String| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector({}) ? null : true;", json!(sel))}),
            )
        };
        wait(format!("{pj} tbody tr[data-item=\"h7j8k9\"]"), "")?;

        // "Yeni madde": under the goal, picked once made.
        click(format!("{pj} .fa-pj-bar .fa-pj-new"))?;
        wait(
            format!("{pj} .fa-pj-main > .fa-pj-adder label"),
            "Örnek proje: v2 ile aynı okuma altındaki yeni işin başlığı",
        )?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": format!("{pj} .fa-pj-main > .fa-pj-adder input"),
                "text": "Yeni bir iş"}),
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-add.png")}),
        )?;
        shell(&format!(
            "document.querySelector('{pj} .fa-pj-main > .fa-pj-adder input').dispatchEvent(new KeyboardEvent('keydown', {{key: 'Enter', bubbles: true}})); return true;"
        ))?;
        wait(format!("{det} h2"), "Yeni bir iş")?;
        gone(format!("{pj} .fa-pj-adder"))?;
        let top = file_of("Yeni bir iş").ok_or("no file for the new item")?;
        let parent = |id: &str| -> Option<String> {
            std::fs::read_to_string(items.join(format!("{id}.md")))
                .ok()?
                .lines()
                .find_map(|l| l.strip_prefix("parent: ").map(str::to_string))
        };
        assert_eq!(parent(&top).as_deref(), Some("g0al00"));

        // "Alt iş ekle" under it, and one under that.
        click(format!("{det} .fa-pj-child"))?;
        wait(
            format!("{det} .fa-pj-adder label"),
            "Yeni bir iş altındaki yeni işin başlığı",
        )?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": format!("{det} .fa-pj-adder input"), "text": "Onun altı"}),
        )?;
        click(format!("{det} .fa-pj-adder .fa-pj-go"))?;
        wait(format!("{det} h2"), "Onun altı")?;
        let mid = file_of("Onun altı").ok_or("no file for the child")?;
        assert_eq!(parent(&mid).as_deref(), Some(top.as_str()));
        click(format!("{det} .fa-pj-child"))?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": format!("{det} .fa-pj-adder input"), "text": "En alt"}),
        )?;
        click(format!("{det} .fa-pj-adder .fa-pj-go"))?;
        wait(format!("{det} h2"), "En alt")?;
        let low = file_of("En alt").ok_or("no file for the grandchild")?;
        assert_eq!(parent(&low).as_deref(), Some(mid.as_str()));

        // "Sil" asks, with what goes with it; "İptal" and Esc delete nothing.
        pick(&mid)?;
        wait(format!("{det} h2"), "Onun altı")?;
        click(format!("{det} .fa-pj-del"))?;
        wait(
            format!("{det} .fa-pj-deleting .fa-pj-q"),
            "Onun altı ve altındaki 1 iş silinsin mi?",
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-delete.png")}),
        )?;
        click(format!("{det} .fa-pj-deleting .fa-pj-no"))?;
        gone(format!("{det} .fa-pj-deleting"))?;
        click(format!("{det} .fa-pj-del"))?;
        shell(&format!(
            "document.querySelector('{det} .fa-pj-deleting').dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}})); return true;"
        ))?;
        gone(format!("{det} .fa-pj-deleting"))?;
        assert!(items.join(format!("{mid}.md")).exists());
        // Deleted with the one under it.
        click(format!("{det} .fa-pj-del"))?;
        click(format!("{det} .fa-pj-deleting .fa-pj-go"))?;
        gone(format!("{pj} tbody tr[data-item=\"{mid}\"]"))?;
        gone(format!("{pj} tbody tr[data-item=\"{low}\"]"))?;
        for id in [&mid, &low] {
            assert!(!items.join(format!("{id}.md")).exists(), "{id}.md");
            assert!(
                !items.join(format!("{id}.log.jsonl")).exists(),
                "{id}.log.jsonl"
            );
        }

        // The first, with nothing under it now; then one that could not be read.
        pick(&top)?;
        wait(format!("{det} h2"), "Yeni bir iş")?;
        // Refused by the hub first (its log is a folder: nothing is deleted): why, over the
        // question still open; the list and the files as they were.
        let rows = || {
            shell(&format!(
                "return [...document.querySelectorAll('{pj} tbody tr[data-item]')].map((r) => r.dataset.item + ' ' + r.querySelector('.nm').textContent).join('\\n');"
            ))
        };
        let log = items.join(format!("{top}.log.jsonl"));
        let _ = std::fs::remove_file(&log);
        std::fs::create_dir(&log).map_err(|e| e.to_string())?;
        let before = rows()?;
        click(format!("{det} .fa-pj-del"))?;
        wait(
            format!("{det} .fa-pj-deleting .fa-pj-q"),
            "Yeni bir iş silinsin mi?",
        )?;
        click(format!("{det} .fa-pj-deleting .fa-pj-go"))?;
        wait(format!("{det} .fa-pj-note"), "not a plain file")?;
        wait(format!("{det} .fa-pj-deleting .fa-pj-go"), "Sil")?;
        assert_eq!(rows()?, before);
        assert!(items.join(format!("{top}.md")).exists());
        click(format!("{det} .fa-pj-deleting .fa-pj-no"))?;
        gone(format!("{det} .fa-pj-deleting"))?;
        std::fs::remove_dir(&log).map_err(|e| e.to_string())?;
        click(format!("{det} .fa-pj-del"))?;
        click(format!("{det} .fa-pj-deleting .fa-pj-go"))?;
        gone(format!("{pj} tbody tr[data-item=\"{top}\"]"))?;
        assert!(!items.join(format!("{top}.md")).exists());
        pick("bad001")?;
        click(format!("{det} .fa-pj-del"))?;
        wait(
            format!("{det} .fa-pj-deleting .fa-pj-q"),
            "bad001 silinsin mi?",
        )?;
        click(format!("{det} .fa-pj-deleting .fa-pj-go"))?;
        gone(format!("{pj} tbody tr[data-item=\"bad001\"]"))?;
        assert!(!items.join("bad001.md").exists());
        wait(format!("{pj} .fa-pj-banner"), "1 madde okunamadı")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view's detail moves an item through the real hub (`item.move`), into its file:
/// v2's "Şunun altına taşı…" opens the goal and the project's other items, its own place
/// ticked; "Aşağı" puts it after the item beside it at once and stays open; "Taşı" puts it
/// under the item ticked. Esc moves nothing; nor does a move the hub refuses (the tree and the
/// file as they were, why said over the places). A picture goes to `FAUSTIAN_LOOK_DIR` when it
/// is set (`projects-item-move.png`).
#[test]
fn the_projects_detail_moves_an_item_in_its_file() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let field = |key: &str| -> Option<String> {
        std::fs::read_to_string(&file)
            .unwrap_or_default()
            .replace("\r\n", "\n")
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        let det = format!("{pj} .fa-pj-det");
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
        };
        // A click where a user scrolls to first.
        let click = |sel: String| {
            shell(&format!(
                "const e = document.querySelector({}); if (e) e.scrollIntoView({{block: 'nearest'}}); return true;",
                json!(sel)
            ))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        let gone = |sel: String| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector({}) ? null : true;", json!(sel))}),
            )
        };
        // The rows' items in the list's order.
        let rows = || {
            shell(&format!(
                "return [...document.querySelectorAll('{pj} tbody tr[data-item]')].map(t => t.dataset.item);"
            ))
        };
        wait(format!("{pj} tbody tr[data-item=\"h7j8k9\"]"), "")?;
        click(format!("{pj} tbody tr[data-item=\"h7j8k9\"] .nm"))?;
        wait(format!("{det} h2"), "Read only")?;
        click(format!("{det} .fa-pj-move"))?;
        wait(
            format!("{det} .fa-pj-moving legend"),
            "Read only: list, overview, item şunun altına taşınsın…",
        )?;
        let places = shell(&format!(
            "return [...document.querySelectorAll('{det} .fa-pj-moving .fa-pj-wait')].filter(l => ['g0al00', 'd4e5f6', 'r9s8t7', 'h7j8k9'].includes(l.querySelector('input').value)).map(l => [l.querySelector('input').value, l.querySelector('input').checked, l.lastChild.textContent]);"
        ))?;
        assert_eq!(
            places,
            json!([
                ["g0al00", false, "Projenin hedefi"],
                ["d4e5f6", true, "Şu anki yeri"],
                ["r9s8t7", false, ""]
            ])
        );
        let off = shell(&format!(
            "return ['.fa-pj-up', '.fa-pj-down', '.fa-pj-go'].map(c => document.querySelector('{det} .fa-pj-moving ' + c).disabled);"
        ))?;
        assert_eq!(
            off,
            json!([true, false, true]),
            "first of three; already there"
        );
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-move.png")}),
        )?;

        // "Aşağı": after m0n1p2, and the question stays.
        let before = rows()?;
        let at =
            |list: &Value, id: &str| list.as_array().and_then(|l| l.iter().position(|x| x == id));
        assert!(at(&before, "h7j8k9") < at(&before, "m0n1p2"), "{before}");
        click(format!("{det} .fa-pj-moving .fa-pj-down"))?;
        wait(
            format!("{det} .fa-pj-moving .fa-pj-order"),
            "Yanındakiler arasında 2. sırada (3 iş)",
        )?;
        let after = rows()?;
        assert!(at(&after, "m0n1p2") < at(&after, "h7j8k9"), "{after}");
        assert!(at(&after, "h7j8k9") < at(&after, "t6v7w8"), "{after}");
        assert_eq!(field("parent").as_deref(), Some("d4e5f6"));

        // Esc moves nothing; "Taşı" under r9s8t7.
        shell(&format!(
            "document.querySelector('{det} .fa-pj-moving').dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}})); return true;"
        ))?;
        gone(format!("{det} .fa-pj-moving"))?;
        assert_eq!(rows()?, after);
        // Refused by the hub first (its log is a folder: nothing is written): why, over the
        // places still open; the tree and the file as they were. Then "Taşı" again.
        let log = file.with_file_name("h7j8k9.log.jsonl");
        let _ = std::fs::remove_file(&log);
        std::fs::create_dir(&log).map_err(|e| e.to_string())?;
        click(format!("{det} .fa-pj-move"))?;
        click(format!("{det} .fa-pj-moving input[value=\"r9s8t7\"]"))?;
        click(format!("{det} .fa-pj-moving .fa-pj-go"))?;
        wait(
            format!("{det} .fa-pj-moving .fa-pj-note"),
            "not a plain file",
        )?;
        let open = shell(&format!(
            "return [document.querySelector('{det} .fa-pj-moving input[value=\"r9s8t7\"]').checked, document.querySelector('{det} .fa-pj-moving .fa-pj-go').disabled];"
        ))?;
        assert_eq!(open, json!([true, false]), "still ticked, \"Taşı\" again");
        assert_eq!(rows()?, after);
        assert_eq!(field("parent").as_deref(), Some("d4e5f6"));
        std::fs::remove_dir(&log).map_err(|e| e.to_string())?;
        click(format!("{det} .fa-pj-moving .fa-pj-go"))?;
        gone(format!("{det} .fa-pj-moving"))?;
        wait(format!("{pj} .fa-pj-tree"), "Accepted leaf")?;
        assert_eq!(field("parent").as_deref(), Some("r9s8t7"));
        wait(format!("{det} h2"), "Read only")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// "Yeni proje" through the real hub (`project.create`), as files: with no project yet the
/// empty view offers it; v2's questions ("Proje hangi klasörde?" with the window's picker,
/// "Projenin başlığı", the goal, the branch, where its files are kept) make the project in
/// the folder picked, shown at once with v2's "… projesi hazır.". Refused, it says why under the
/// questions still open, by the hub's code (dvvkc0's `project_folder_missing`, `project_exists`):
/// a folder gone since it was picked; the same folder again, which offers to open the project
/// there ("Projeyi aç"). Pictures go to `FAUSTIAN_LOOK_DIR` when it is set (`projects-new.png`,
/// `projects-new-exists.png`).
#[test]
fn the_projects_view_makes_a_project_in_a_folder() {
    let s = Scratch::new();
    let folder = s.work().join("deneme");
    std::fs::create_dir_all(&folder).unwrap();
    let folder = std::fs::canonicalize(&folder).unwrap();
    let path = folder.to_string_lossy().to_string();
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        let mk = format!("{pj} .fa-pj-maker");
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{sel} with {text:?}: {e}"))
        };
        // A click where a user scrolls to first.
        let click = |sel: String| {
            shell(&format!(
                "const e = document.querySelector({}); if (e) e.scrollIntoView({{block: 'nearest'}}); return true;",
                json!(sel)
            ))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        let pick_at = |path: &str| -> Result<(), String> {
            let after = r.seq()?;
            click(format!("{mk} .fa-pj-mkpick"))?;
            r.event("pick_folder", after)?;
            r.call("folder.pick", json!({"path": path}))?;
            wait(format!("{mk} .fa-pj-path"), path)?;
            Ok(())
        };
        let pick = || pick_at(&path);
        let go_off = || {
            shell(&format!(
                "return document.querySelector('{mk} .fa-pj-go').disabled;"
            ))
        };

        // No project yet: the empty view's "Yeni proje".
        wait(format!("{pj} .fa-pj-empty .fa-pj-first"), "Yeni proje")?;
        click(format!("{pj} .fa-pj-empty .fa-pj-first"))?;
        wait(format!("{mk} h2"), "Yeni proje")?;
        let words = shell(&format!(
            "return [...document.querySelectorAll('{mk} label, {mk} .fa-pj-mkl, {mk} legend')].map(l => (l.querySelector('.grow > span') || l).firstChild.textContent);"
        ))?;
        assert_eq!(
            words,
            json!([
                "Proje hangi klasörde?",
                "Projenin başlığı",
                "Hedef, bir iki cümleyle (kök iş olur)",
                "İşlerin başlayacağı dal",
                "Projenin dosyaları nerede tutulsun?",
                "Depoda",
                "Kişisel"
            ])
        );
        assert_eq!(go_off()?, true, "no folder, no title");
        pick()?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#fa-pj-mk-title", "text": "Deneme"}),
        )?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#fa-pj-mk-goal", "text": "Bir iki cümlelik hedef."}),
        )?;
        assert_eq!(go_off()?, false);
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-new.png")}),
        )?;
        click(format!("{mk} .fa-pj-go"))?;
        wait(format!("{pj} .fa-pj-made"), "Deneme projesi hazır.")?;
        wait(format!("{pj} .fa-pj-bar .meta"), "Deneme")?;
        wait(format!("{pj} .fa-pj-empty .fa-pj-first"), "Madde ekle")?;
        // Only its goal: the goal is no item of the list (v2), so "0 madde" and v2's words for
        // an empty project (no tree with nothing in it).
        let empty = shell(&format!(
            "return [document.querySelector('{pj} .fa-pj-bar .meta').textContent, \
               document.querySelector('{pj} .fa-pj-empty').textContent.includes('Bu projede iş maddesi yok')];"
        ))?;
        assert_eq!(empty, json!(["Deneme · 0 madde", true]));
        let made = folder.join(".faustian/project");
        assert!(made.join("project.json").exists(), "the project's file");
        let goal = std::fs::read_dir(made.join("items"))
            .map_err(|e| e.to_string())?
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".md"))
            .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
            .collect::<Vec<_>>();
        assert_eq!(goal.len(), 1, "the goal, its root item: {goal:?}");
        assert!(
            goal[0].contains("Deneme") && goal[0].contains("Bir iki cümlelik hedef."),
            "{}",
            goal[0]
        );

        let closed = || {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector({}) ? null : true;", json!(mk))}),
            )
        };
        let open_offered = || {
            shell(&format!(
                "const b = document.querySelector('{mk} .fa-pj-open'); return b ? b.textContent : null;"
            ))
        };

        // A folder gone since it was picked: refused by its code, why under the questions still
        // open; nothing to open. "İptal" closes.
        let gone = folder.with_file_name("gitti");
        std::fs::create_dir_all(&gone).unwrap();
        click(format!("{pj} .fa-pj-bar .fa-pj-newp"))?;
        wait(format!("{mk} h2"), "Yeni proje")?;
        pick_at(&gone.to_string_lossy())?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#fa-pj-mk-title", "text": "İkinci"}),
        )?;
        std::fs::remove_dir(&gone).unwrap();
        click(format!("{mk} .fa-pj-go"))?;
        wait(
            format!("{mk} .fa-pj-note"),
            "Bu klasör yok. Başka bir klasör seç.",
        )?;
        assert_eq!(open_offered()?, Value::Null);
        let kept = shell("return document.querySelector('#fa-pj-mk-title').value;")?;
        assert_eq!(kept, "İkinci");
        click(format!("{mk} .fa-pj-no"))?;
        closed()?;

        // The same folder again: refused (`project_exists`), and the project there is offered:
        // "Projeyi aç" shows it and closes the questions.
        click(format!("{pj} .fa-pj-bar .fa-pj-newp"))?;
        wait(format!("{mk} h2"), "Yeni proje")?;
        pick()?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#fa-pj-mk-title", "text": "Üçüncü"}),
        )?;
        click(format!("{mk} .fa-pj-go"))?;
        wait(
            format!("{mk} .fa-pj-note"),
            "Bu klasörde zaten bir proje var. Listeden seç ya da başka bir klasör seç.",
        )?;
        wait(format!("{mk} .fa-pj-open"), "Projeyi aç")?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-new-exists.png")}),
        )?;
        click(format!("{mk} .fa-pj-open"))?;
        closed()?;
        wait(format!("{pj} .fa-pj-bar .meta"), "Deneme")?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A planner's drafts through the real hub (dvvkc0's `plan.accept`, `plan.discard`), as files:
/// "Hepsi" says how many drafts the project has over the list; a phase in view says its own,
/// with v2's "Planı kabul et" (each to do) and "Taslakları sil", which asks first (v2's "…
/// altındaki bütün taslaklar silinsin mi?"; "İptal" deletes nothing), then deletes each draft
/// with the drafts under it; an item that is no draft under one ("Kept under a draft") moves up
/// to the phase, not deleted (v3's, not v2's). A picture goes to `FAUSTIAN_LOOK_DIR` when it is
/// set (`projects-plan.png`).
#[test]
fn the_projects_view_accepts_or_discards_a_plans_drafts_as_files() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects/plan");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/plid01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let items = s.work().join(".faustian/project/items");
    let draft = |id: &str| -> Option<bool> {
        let text = std::fs::read_to_string(items.join(format!("{id}.md"))).ok()?;
        Some(text.lines().any(|l| l.trim() == "draft: true"))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        let plan = format!("{pj} .fa-pj-main > .fa-pj-plan");
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{sel} with {text:?}: {e}"))
        };
        // A click where a user scrolls to first.
        let click = |sel: String| {
            shell(&format!(
                "const e = document.querySelector({}); if (e) e.scrollIntoView({{block: 'nearest'}}); return true;",
                json!(sel)
            ))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        let gone = |sel: String| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector({}) ? null : true;", json!(sel))}),
            )
        };

        // "Hepsi": the project's drafts, under the goal.
        wait(format!("{plan} .fa-pj-draftn"), "5 taslak iş")?;

        // Phase B's: taken, each to do.
        click(format!("{pj} [data-view=\"phase:pb0001\"]"))?;
        wait(format!("{plan} .fa-pj-draftn"), "2 taslak iş")?;
        click(format!("{plan} .fa-pj-accept"))?;
        gone(plan.clone())?;
        assert_eq!(
            (draft("pe0001"), draft("pe0002")),
            (Some(false), Some(false))
        );

        // Phase A's: asked first; "İptal" deletes nothing; then each with what is under it.
        click(format!("{pj} [data-view=\"phase:pa0001\"]"))?;
        wait(format!("{plan} .fa-pj-draftn"), "3 taslak iş")?;
        click(format!("{plan} .fa-pj-discard"))?;
        wait(
            format!("{plan} .fa-pj-q"),
            "Phase A altındaki bütün taslaklar silinsin mi?",
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-plan.png")}),
        )?;
        click(format!("{plan} .fa-pj-no"))?;
        gone(format!("{plan} .fa-pj-q"))?;
        assert_eq!(draft("pd0001"), Some(true));
        click(format!("{plan} .fa-pj-discard"))?;
        click(format!("{plan} .fa-pj-go"))?;
        gone(plan.clone())?;
        for id in ["pd0001", "pd0002", "pd0004"] {
            assert_eq!(draft(id), None, "{id} deleted");
        }
        assert_eq!(draft("pn0005"), Some(false), "not a draft: kept");
        let kept = std::fs::read_to_string(items.join("pk0003.md")).unwrap_or_default();
        assert!(
            kept.contains("\nparent: pa0001\n"),
            "not a draft under one: moved up to the phase, not deleted: {kept}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A planner's draft versions on the projects view through the real hub (dvvkc0's
/// `plan.versions`, `plan.saveVersion`, `plan.dropVersion`), as v2's Planla keeps them: Phase A's
/// drafts are its first version ("1. sürüm"); a draft written meanwhile (as a planner writes
/// one) makes the second, marked "YENİ" in the list and in "önceki sürümle karşılaştır"; "Geri
/// al" puts the drafts back as they were in the first, and the second is forgotten, unasked as
/// v2's: an item that is no draft under a draft ("Kept under a draft") is not deleted but moves
/// up to the phase (v3's, not v2's). Pictures go to `FAUSTIAN_LOOK_DIR` when it is set
/// (`projects-plan-versions.png`).
#[test]
fn the_projects_view_keeps_a_plans_versions_and_goes_back_one() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects/plan");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/plid01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let items = work.join(".faustian/project/items");
    // The drafts' titles under Phase A, as their files say.
    let drafts = || -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(&items)
            .unwrap()
            .filter_map(|e| std::fs::read_to_string(e.ok()?.path()).ok())
            .filter(|t| t.contains("\ndraft: true\n") && t.contains("\nparent: pa0001\n"))
            .filter_map(|t| {
                t.lines().find_map(|l| {
                    l.strip_prefix("title: ")
                        .map(|v| v.trim_matches('"').to_string())
                })
            })
            .collect();
        out.sort();
        out
    };
    assert_eq!(drafts(), ["Draft one", "Draft two"]);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        let plan = format!("{pj} .fa-pj-main > .fa-pj-plan");
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let box_ = shell(&format!(
                    "const b = document.querySelector({}); return b ? b.innerText : null;",
                    json!(plan)
                ))
                .unwrap_or_default();
                format!("{sel} with {text:?}: {e}; the box: {box_}")
            })
        };
        let click = |sel: String| {
            shell(&format!(
                "const e = document.querySelector({}); if (e) e.scrollIntoView({{block: 'nearest'}}); return true;",
                json!(sel)
            ))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        let gone = |sel: String| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector({}) ? null : true;", json!(sel))}),
            )
            .map_err(|e| format!("{sel} still there: {e}"))
        };
        go_to(&r, "projects")?;
        wait(format!("{pj} [data-view=\"phase:pa0001\"]"), "Phase A")?;
        click(format!("{pj} [data-view=\"phase:pa0001\"]"))?;
        // Its drafts now: the first version.
        wait(format!("{plan} .fa-pj-ver"), "1. sürüm")?;
        assert_eq!(
            shell(&format!(
                "return !!document.querySelector('{plan} .fa-pj-undo');"
            ))?,
            false,
            "nothing before the first"
        );

        // A draft written meanwhile, as a planner writes one: the second.
        let mut three = std::fs::read_to_string(items.join("pd0004.md")).unwrap();
        three = three
            .replace("id: pd0004", "id: pd0009")
            .replace("title: Draft two", "title: Draft three")
            .replace("order: v", "order: w");
        std::fs::write(items.join("pd0009.md"), three).unwrap();
        wait(format!("{plan} .fa-pj-ver"), "2. sürüm")?;
        wait(
            format!("{pj} tbody tr[data-item=\"pd0009\"] .fa-pj-pmark"),
            "YENİ",
        )?;
        click(format!("{plan} .fa-pj-compare"))?;
        wait(format!("{plan} .fa-pj-changes"), "Draft three")?;
        wait(format!("{plan} .fa-pj-changes .fa-pj-pmark"), "YENİ")?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-plan-versions.png")}),
        )?;

        // "Geri al", unasked though "Kept under a draft", no draft, is under one: as they were in
        // the first; the second forgotten; it moves up to the phase.
        let kept = items.join("pk0003.md");
        assert_eq!(drafts(), ["Draft one", "Draft three", "Draft two"]);
        wait(format!("{plan} .fa-pj-undo:not([disabled])"), "Geri al")?;
        click(format!("{plan} .fa-pj-undo"))?;
        wait(format!("{plan} .fa-pj-ver"), "1. sürüm")?;
        gone(format!("{plan} .fa-pj-undo"))?;
        gone(format!("{pj} tbody tr[data-item=\"pd0009\"]"))?;
        assert_eq!(drafts(), ["Draft one", "Draft two"]);
        let text = std::fs::read_to_string(&kept).unwrap_or_default();
        assert!(
            text.contains("\nparent: pa0001\n"),
            "not a draft under one: moved up, not deleted: {text}"
        );

        // Phase B's: only drafts, gone back unasked (as v2's).
        click(format!("{pj} [data-view=\"phase:pb0001\"]"))?;
        wait(format!("{plan} .fa-pj-ver"), "1. sürüm")?;
        let mut more = std::fs::read_to_string(items.join("pe0002.md")).unwrap();
        more = more
            .replace("id: pe0002", "id: pe0009")
            .replace("title: \"Draft in B, too\"", "title: Draft in B, three");
        std::fs::write(items.join("pe0009.md"), more).unwrap();
        wait(format!("{plan} .fa-pj-ver"), "2. sürüm")?;
        wait(format!("{plan} .fa-pj-undo:not([disabled])"), "Geri al")?;
        click(format!("{plan} .fa-pj-undo"))?;
        wait(format!("{plan} .fa-pj-ver"), "1. sürüm")?;
        assert!(!items.join("pe0009.md").exists(), "the new draft is gone");
        assert_eq!(
            shell(&format!(
                "return !!document.querySelector('{plan} .fa-pj-q');"
            ))?,
            false,
            "nothing asked"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An item's planner and reviewer started from the projects view through the real hub
/// (dvvkc0's `plan.start`, `review.start`), with v2's words: "Bir ajanla planla" over the list
/// (the goal's; "Parçala" a phase's in view, which "İptal" closes) asks "Hangi hesap
/// planlasın?", and "Bir ajana incelet" on a done item asks "Hangi hesap incelesin?" and
/// whether it may accept or reopen; an item that writes its own reviewer account
/// (`reviewAccount`, "Ajan ayarları") has it first, picked, and sent as none (the hub takes the
/// item's). Each starts its chat, which is shown; the hub keeps it in the item's runtime entry
/// with its role and account, and the done item goes to review. Pictures go to
/// `FAUSTIAN_LOOK_DIR` when it is set (`projects-planner.png`, `projects-reviewer.png`).
#[test]
fn the_projects_view_starts_an_items_planner_and_reviewer() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects/plan");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/plid01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    // A repository of its own (the reviewer is told what changed), with none of the machine's
    // git settings.
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .current_dir(&work)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "start"]);
    let chats = |id: &str| -> Vec<Value> {
        let text = std::fs::read_to_string(&runtime).unwrap_or_default();
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        v["items"][id]["chats"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    let status = |id: &str| -> Option<String> {
        let text =
            std::fs::read_to_string(work.join(format!(".faustian/project/items/{id}.md"))).ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix("status: ").map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let pj = "#root .ajan.fa-pjpage .fa-pj";
        let wait = |sel: String, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": sel, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{sel} with {text:?}: {e}"))
        };
        // Scrolled to and seen where it is (no other part over its middle), then clicked.
        let click = |sel: String| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!(
                    "const e = document.querySelector({}); if (!e) return null; \
                     e.scrollIntoView({{block: 'center'}}); const b = e.getBoundingClientRect(); \
                     const at = document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2); \
                     return at && (at === e || e.contains(at)) ? true : null;",
                    json!(sel)
                )}),
            )
            .map_err(|e| format!("{sel} not seen: {e}"))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        let gone = |sel: String| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelector({}) ? null : true;", json!(sel))}),
            )
            .map_err(|e| format!("{sel} still there: {e}"))
        };
        // Started: its chat is shown, in the chats' view (else what the box said).
        let shown = |t: u64| -> Result<(), String> {
            gone("#root .fa-pjpage".into()).map_err(|e| {
                let note = shell(&format!(
                    "const n = document.querySelector('{pj} .fa-pj-helper .fa-pj-note'); return n ? n.textContent : null;"
                ))
                .unwrap_or_default();
                format!("the chats' view did not come back: {e}; the box said {note}")
            })?;
            r.event("chat_ready", t).map(|_| ())
        };
        let helper = format!("{pj} .fa-pj-helper");

        // A phase's: "Parçala"; "İptal" starts nothing.
        go_to(&r, "projects")?;
        wait(format!("{pj} [data-view=\"phase:pa0001\"]"), "Phase A")?;
        click(format!("{pj} [data-view=\"phase:pa0001\"]"))?;
        wait(format!("{pj} .fa-pj-bar .fa-pj-plan-agent"), "Parçala")?;
        click(format!("{pj} .fa-pj-bar .fa-pj-plan-agent"))?;
        wait(format!("{helper} label"), "Hangi hesap planlasın?")?;
        click(format!("{helper} .fa-pj-no"))?;
        gone(helper.clone())?;
        assert!(chats("pa0001").is_empty(), "nothing started");

        // The goal's: "Bir ajanla planla", with the account picked.
        click(format!("{pj} [data-view=\"all\"]"))?;
        wait(
            format!("{pj} .fa-pj-bar .fa-pj-plan-agent"),
            "Bir ajanla planla",
        )?;
        click(format!("{pj} .fa-pj-bar .fa-pj-plan-agent"))?;
        wait(format!("{helper} label"), "Hangi hesap planlasın?")?;
        let account = shell(&format!(
            "return document.querySelector('{helper} select').value;"
        ))?;
        let account = account.as_str().unwrap_or_default().to_string();
        assert!(!account.is_empty(), "an account to pick");
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-planner.png")}),
        )?;
        let t = r.seq()?;
        click(format!("{helper} .fa-pj-go"))?;
        shown(t)?;
        let planner = chats("pl0000");
        assert_eq!(planner.len(), 1, "{planner:?}");
        assert_eq!(
            (planner[0]["role"].as_str(), planner[0]["account"].as_str()),
            (Some("planner"), Some(account.as_str()))
        );

        // An item to do has no reviewer (v2: only one done or in review).
        go_to(&r, "projects")?;
        let det = format!("{pj} .fa-pj-det");
        let todo = format!("{pj} tbody tr[data-item=\"pn0005\"]");
        wait(todo.clone(), "Not a draft")?;
        click(format!("{todo} .nm"))?;
        wait(format!("{det} h2"), "Not a draft")?;
        let reviewer = shell(&format!(
            "return !!document.querySelector('{det} .fa-pj-review-agent');"
        ))?;
        assert_eq!(reviewer, false, "a reviewer for an item to do");

        // A done item's: "Bir ajana incelet", which may decide; the item writes its own
        // reviewer account.
        let item = work.join(".faustian/project/items/pc0001.md");
        let text = std::fs::read_to_string(&item).unwrap();
        std::fs::write(
            &item,
            text.replacen(
                "\nstatus: done\n",
                &format!("\nstatus: done\nreviewAccount: {account}\n"),
                1,
            ),
        )
        .unwrap();
        let row = format!("{pj} tbody tr[data-item=\"pc0001\"]");
        wait(row.clone(), "Phase C, done")?;
        click(format!("{row} .nm"))?;
        wait(format!("{det} .fa-pj-review-agent"), "Bir ajana incelet")?;
        click(format!("{det} .fa-pj-review-agent"))?;
        wait(
            format!("{det} .fa-pj-helper label"),
            "Hangi hesap incelesin? (çalışandan başka biri)",
        )?;
        wait(
            format!("{det} .fa-pj-helper legend"),
            "Bu inceleyen kabul edebilsin ya da geri gönderebilsin mi?",
        )?;
        click(format!("{det} .fa-pj-helper input[value=\"yes\"]"))?;
        wait(
            format!("{det} .fa-pj-helper select option:first-child"),
            "Maddenin inceleme hesabı:",
        )?;
        let picked = shell(&format!(
            "return document.querySelector('{det} .fa-pj-helper select').value;"
        ))?;
        assert_eq!(picked, "", "the item's own, picked");
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-reviewer.png")}),
        )?;
        let t = r.seq()?;
        click(format!("{det} .fa-pj-helper .fa-pj-go"))?;
        shown(t)?;
        let reviewer = chats("pc0001");
        assert_eq!(reviewer.len(), 1, "{reviewer:?}");
        assert_eq!(
            (
                reviewer[0]["role"].as_str(),
                &reviewer[0]["mayAccept"],
                reviewer[0]["account"].as_str()
            ),
            (Some("reviewer"), &json!(true), Some(account.as_str()))
        );
        assert_eq!(status("pc0001").as_deref(), Some("toReview"));
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The projects view's detail writes the picked item's status through the real hub (dvvkc0's
/// `item.*` ops), into the item's file: "İncelemeye gönder" (toReview), "Kabul et" (accepted),
/// "Yeniden aç" with what must change (reopened), "Bırak" (dropped) and "Geri al" (todo), each
/// row then as the file says. A file changed meanwhile (its revision raised by hand) is not
/// written over: "Madde bu arada değişti", the item read again, and the next "Kabul et" goes.
/// A picture goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_projects_detail_writes_an_items_status_into_its_file() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let field = |key: &str| -> Option<String> {
        let text = std::fs::read_to_string(&file).ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    // The page hears of the file changed by hand only when its write is refused: the hub's
    // watch would else tell it first when the click comes late (a loaded runner), and the
    // page would write at the new revision.
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_TEST_NO_PROJECT_WATCH", "1")]);
    let steps = (|| {
        open_chat(&r)?;
        // The window as it opens for a user: a small one puts the buttons under the page.
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        // A click where a user scrolls to first.
        let click = |sel: &str| {
            shell(&format!(
                "const e = document.querySelector({}); if (e) e.scrollIntoView({{block: 'nearest'}}); return true;",
                json!(sel)
            ))?;
            r.call("island.click", json!({"island": "shell", "selector": sel}))
        };
        go_to(&r, "projects")?;
        let row = "#root .ajan.fa-pjpage .fa-pj tbody tr[data-item=\"h7j8k9\"]";
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": row, "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{row} .nm")}),
        )?;
        let det = "#root .ajan.fa-pjpage .fa-pj .fa-pj-det";
        // The row's status once the hub's answer is drawn, and the detail's status buttons then.
        let status_is = |words: &str| -> Result<Value, String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": format!("{row} .fa-st"), "text": words,
                    "timeout_ms": 20000}),
            )?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": format!("{det} h2"), "text": "Read only",
                    "timeout_ms": 20000}),
            )?;
            shell(&format!(
                "return [...document.querySelectorAll('{det} .fa-pj-acts .fa-pj-btn[data-to]')].map(b => [b.dataset.to, b.textContent, b.disabled]);"
            ))
        };
        let press = |to: &str| -> Result<(), String> {
            click(&format!("{det} .fa-pj-acts .fa-pj-btn[data-to=\"{to}\"]"))?;
            Ok(())
        };
        assert_eq!(
            status_is("Yapılacak")?,
            json!([
                ["toReview", "İncelemeye gönder", false],
                ["dropped", "Bırak", false]
            ])
        );

        // "İncelemeye gönder": the file says toReview, one revision on.
        press("toReview")?;
        assert_eq!(
            status_is("İncelemede")?,
            json!([
                ["accepted", "Kabul et", false],
                ["reopened", "Yeniden aç", false],
                ["dropped", "Bırak", false]
            ])
        );
        assert_eq!(
            (field("status").as_deref(), field("rev").as_deref()),
            (Some("toReview"), Some("2"))
        );

        // Someone else wrote it meanwhile: "Kabul et" is refused, said so, and the item read
        // again; then it goes.
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text.replace("\nrev: 2\n", "\nrev: 3\n")).unwrap();
        press("accepted")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{det} .fa-pj-note"),
                "text": "Madde bu arada değişti", "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no word of the change: {e}"))?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-changed.png")}),
        )?;
        assert_eq!(
            (field("status").as_deref(), field("rev").as_deref()),
            (Some("toReview"), Some("3"))
        );
        press("accepted")?;
        status_is("Kabul edildi")?;
        assert_eq!(
            (field("status").as_deref(), field("rev").as_deref()),
            (Some("accepted"), Some("4"))
        );
        assert!(
            shell(&format!(
                "return !document.querySelector('{det} .fa-pj-note');"
            ))? == true,
            "the word of the change went with the next one"
        );

        // "Yeniden aç" asks what must change; not without it.
        press("reopened")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#fa-pj-reason", "timeout_ms": 10000}),
        )?;
        // Where a user sees it, the keyboard in it: in the window as it opens the panel's fold
        // is above where it opens.
        let seen = shell(
            "const t = document.querySelector('#fa-pj-reason'); const b = t.getBoundingClientRect(); \
             const at = document.elementFromPoint(b.x + b.width / 2, b.y + b.height / 2); \
             return [at === t, document.activeElement === t];",
        )?;
        assert_eq!(
            seen,
            json!([true, true]),
            "the reason's box: [seen, focused]"
        );
        let go = format!("{det} .fa-pj-ask .fa-pj-go");
        assert_eq!(
            shell(&format!("return document.querySelector('{go}').disabled;"))?,
            true
        );
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#fa-pj-reason", "text": "Testler eksik"}),
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-reopen.png")}),
        )?;
        click(&go)?;
        status_is("Yeniden açıldı")?;
        assert_eq!(field("status").as_deref(), Some("reopened"));
        let log =
            std::fs::read_to_string(s.work().join(".faustian/project/items/h7j8k9.log.jsonl"))
                .unwrap_or_default();
        assert!(
            log.lines()
                .last()
                .is_some_and(|l| l.contains("\"to\":\"reopened\"") && l.contains("Testler eksik")),
            "{log}"
        );

        // "Bırak", then "Geri al".
        press("dropped")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#fa-pj-reason", "timeout_ms": 10000}),
        )?;
        click(&go)?;
        assert_eq!(status_is("Bırakıldı")?, json!([["todo", "Geri al", false]]));
        press("todo")?;
        status_is("Yapılacak")?;
        assert_eq!(
            (field("status").as_deref(), field("rev").as_deref()),
            (Some("todo"), Some("7"))
        );
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-status.png")}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// "Ajan başlat" in the projects view's detail starts the item's agent through the real hub
/// (dvvkc0's `item.start`), in a git repository: the item gets its worktree and its branch, its
/// file says running and its branch, and the new chat is shown in the chats' view. Back in the
/// projects view the row says "Çalışıyor", "Ajan başlat" is gone, and "Sohbete git" shows the
/// item's chat again (the hub's `item.continue`). Its chat closed and the item sent to review,
/// "Sürdür" opens that same chat again and shows it; that chat deleted, it takes the item's
/// session up in a new chat, which the item's row names from then on. Pictures of the detail before the start
/// and before "Sürdür" go to `FAUSTIAN_LOOK_DIR` when it is set (`projects-item-start.png`,
/// `projects-item-continue.png`).
#[test]
fn the_projects_detail_starts_an_items_agent_in_its_own_worktree() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    // h7j8k9 is to do and waits for nothing; in the fixture it is a draft, which is not started.
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let item = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, item.replace("draft: true\n", "")).unwrap();
    // A repository of its own, with none of the machine's git settings.
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .current_dir(&work)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "start"]);
    let field = |key: &str| -> Option<String> {
        let text = std::fs::read_to_string(&file).ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        // At the size it opens at on a large screen: the CI's macOS opens it smaller, where
        // the projects' columns leave the rows and the buttons out of sight.
        opening_size(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let projects = || go_to(&r, "projects");
        let row = "#root .ajan.fa-pjpage .fa-pj tbody tr[data-item=\"h7j8k9\"]";
        let det = "#root .ajan.fa-pjpage .fa-pj .fa-pj-det";
        let pick = || -> Result<(), String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": row, "timeout_ms": 20000}),
            )?;
            r.call(
                "island.click",
                json!({"island": "shell", "selector": format!("{row} .nm")}),
            )?;
            Ok(())
        };
        projects()?;
        pick()?;
        let go = format!("{det} .fa-pj-start .fa-pj-go-agent");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": go, "text": "Ajan başlat", "timeout_ms": 20000}),
        )?;
        // The test's one account is signed out: no list, and the line beside the button says so.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{det} .fa-pj-start .meta"),
                "text": "oturum kapalı", "timeout_ms": 5000}),
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-start.png")}),
        )?;
        let t = r.seq()?;
        r.call("island.click", json!({"island": "shell", "selector": go}))?;
        // Its chat is shown, in the chats' view (else what the detail said).
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('#root .fa-pjpage') ? null : true;"}),
        )
        .map_err(|e| {
            let note = shell(&format!(
                "const n = document.querySelector('{det} .fa-pj-note'); return n ? n.textContent : null;"
            ))
            .unwrap_or_default();
            format!("the chats' view did not come back: {e}; the detail said {note}")
        })?;
        r.event("chat_ready", t)?;
        // The item's file says so, and its worktree and branch are there.
        assert_eq!(field("status").as_deref(), Some("running"));
        let branch = field("branch").unwrap_or_default();
        assert!(branch.ends_with("h7j8k9"), "the item's branch: {branch:?}");
        assert!(
            work.join(".faustian/worktrees/h7j8k9").is_dir(),
            "the item's worktree"
        );
        assert_eq!(
            git(&["branch", "--list", &branch]).trim_start_matches(['*', '+', ' ']),
            branch,
            "the branch is in the repository"
        );

        // Back in the projects view: at work, its chat a click away.
        projects()?;
        pick()?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{row} .fa-st"), "text": "Çalışıyor",
                "timeout_ms": 20000}),
        )?;
        let chat = format!("{det} .fa-pj-who .fa-pj-chat");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": chat, "text": "Sohbete git", "timeout_ms": 20000}),
        )?;
        let starts = shell(&format!(
            "return document.querySelectorAll('{det} .fa-pj-go-agent').length;"
        ))?;
        assert_eq!(starts, 0, "no second start");
        r.call("island.click", json!({"island": "shell", "selector": chat}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('#root .fa-pjpage') ? null : true;"}),
        )
        .map_err(|e| format!("\"Sohbete git\" did not show the chat: {e}"))?;

        // Its chat closed once its agent answered, as a row's ✕ closes it.
        drawn(&r, "echo: You are working on item")?;
        let item_chat = || -> String {
            let text = std::fs::read_to_string(&runtime).unwrap_or_default();
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            v["items"]["h7j8k9"]["chats"]
                .as_array()
                .and_then(|l| l.last())
                .and_then(|c| c["chat"].as_str())
                .unwrap_or_default()
                .to_string()
        };
        let key = item_chat();
        assert!(!key.is_empty(), "the item's row names its chat");
        let rows = "#root .ajan .list .it";
        let open = shell(&format!(
            "return document.querySelectorAll('{rows}').length;"
        ))?
        .as_u64()
        .unwrap_or(0);
        shell(&format!(
            "window.faustianShell.post({{type: 'areaMsg', area: 'ajanlar', \
               msg: {{op: 'close', chat: {}}}}}); return true;",
            json!(key)
        ))?;
        // Still at work by the hub's word: it asks first, and is stopped and closed.
        let closed = r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("if (document.querySelector('.st-dialog')) return 'asked'; \
                   return document.querySelectorAll('{rows}').length === {} ? 'closed' : null;",
                   open - 1)}),
        )?;
        if closed["text"] == "asked" {
            shell(
                "const b = [...document.querySelectorAll('.st-dialog .st-d-acts button')]\
                   .find((b) => b.textContent.trim() === 'Durdur ve kapat'); b.click(); return 1;",
            )?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                    "until": format!("return document.querySelectorAll('{rows}').length === {} \
                       ? true : null;", open - 1)}),
            )?;
        }

        // Sent to review: "Sürdür" opens the item's chat again, and shows it.
        projects()?;
        pick()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{det} .fa-pj-acts button[data-to=\"toReview\"]")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{row} .fa-st"), "text": "İncelemede",
                "timeout_ms": 20000}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": chat, "text": "Sürdür", "timeout_ms": 20000}),
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-item-continue.png")}),
        )?;
        let t = r.seq()?;
        r.call("island.click", json!({"island": "shell", "selector": chat}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('#root .fa-pjpage') ? null : true;"}),
        )
        .map_err(|e| {
            let note = shell(&format!(
                "const n = document.querySelector('{det} .fa-pj-note'); return n ? n.textContent : null;"
            ))
            .unwrap_or_default();
            format!("\"Sürdür\" did not show the chat: {e}; the detail said {note}")
        })?;
        // The item's own chat made ready, not another's (the one shown before was taken for it
        // once, and the item's chat was gone again: the 44mkbl probe on Windows).
        event_where(&r, "chat_ready", t, "chat", &json!(key))?;
        drawn(&r, "echo: You are working on item")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("return document.querySelectorAll('{rows}').length === {open} \
                   ? true : null;")}),
        )
        .map_err(|e| format!("the chat is not listed again: {e}"))?;
        assert_eq!(item_chat(), key, "the same chat, opened again");

        // Deleted: "Sürdür" takes the item's session up in a new chat, which its row names.
        shell(&format!(
            "window.faustianShell.post({{type: 'areaMsg', area: 'ajanlar', \
               msg: {{op: 'forget', chat: {}}}}}); return true;",
            json!(key)
        ))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("return document.querySelectorAll('{rows}').length === {} \
                   ? true : null;", open - 1)}),
        )
        .map_err(|e| format!("the chat was not deleted: {e}"))?;
        projects()?;
        pick()?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": chat, "text": "Sürdür", "timeout_ms": 20000}),
        )?;
        let t = r.seq()?;
        r.call("island.click", json!({"island": "shell", "selector": chat}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('#root .fa-pjpage') ? null : true;"}),
        )
        .map_err(|e| {
            let note = shell(&format!(
                "const n = document.querySelector('{det} .fa-pj-note'); return n ? n.textContent : null;"
            ))
            .unwrap_or_default();
            format!("\"Sürdür\" did not show a new chat: {e}; the detail said {note}")
        })?;
        r.event("chat_ready", t)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("return document.querySelectorAll('{rows}').length === {open} \
                   ? true : null;")}),
        )
        .map_err(|e| format!("the new chat is not listed: {e}"))?;
        let new = item_chat();
        assert!(
            !new.is_empty() && new != key,
            "a new chat: {new:?}, not {key:?}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The rail's "Projeler" against the real hub (dvvkc0): a project in the app's folder, kept as
/// v2 keeps one (`.faustian/project` there, and its runtime file under the home's
/// `.faustian/projects`), the files faustiand's own tests read
/// (`crates/faustiand/tests/fixtures/projects`). The page reads it through the hub's
/// `project.list` and `project.snapshot`: the phases, the items under them with their status,
/// the ones that could not be read, and the picked one's details; never "Projeler okunamadı".
/// A picture goes to `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_projects_place_shows_a_project_the_hub_reads_from_its_files() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        go_to(&r, "projects")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-pjpage .fa-pj",
                "until": "const e = document.querySelector('#root .ajan.fa-pjpage .fa-pj .fa-pj-empty h3'); \
                    if (e && !/okunuyor/.test(e.textContent)) return 'empty: ' + e.textContent; \
                    return document.querySelector('#root .ajan.fa-pjpage .fa-pj tbody tr[data-item]') ? 'items' : null;",
                "timeout_ms": 20000}),
        )?;
        let seen = shell(
            "const el = document.querySelector('#root .ajan.fa-pjpage .fa-pj'); \
             const q = (s) => [...el.querySelectorAll(s)]; \
             const det = el.querySelector('.fa-pj-det'); \
             return { empty: (el.querySelector('.fa-pj-empty h3') || {}).textContent || null, \
               meta: (el.querySelector('.fa-pj-bar .meta') || {}).textContent || null, \
               pick: q('.fa-pj-pick option').map(o => [o.value, o.selected]), \
               tree: q('.fa-pj-row').map(b => [b.dataset.view, b.querySelector('.ell').textContent, b.querySelector('.end').textContent]), \
               groups: q('.fa-pj-grp td').map(t => t.textContent), \
               rows: q('tbody tr[data-item]').map(t => [t.dataset.item, t.querySelector('.nm').textContent, t.querySelector('.fa-st').textContent, t.children[2].textContent, t.children[3].textContent]), \
               banner: (el.querySelector('.fa-pj-banner') || {}).textContent || null, \
               bad: q('tbody tr[data-item^=\"bad\"] .fa-pj-sub').map(m => [m.querySelector('.mono').textContent, m.querySelector('.err').textContent]), \
               det: det ? [det.querySelector('h2').textContent, det.querySelectorAll('.crit').length, (det.querySelector('.fa-pj-who .nm') || {}).textContent || null] : null };",
        )?;
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("projects-from-hub.png")}),
        )?;
        assert_eq!(
            seen["empty"],
            Value::Null,
            "no \"Projeler okunamadı\": {seen}"
        );
        assert_eq!(
            seen["meta"], "Örnek proje: v2 ile aynı okuma · 8 madde · 1 incelemede · 2 okunamadı",
            "{seen}"
        );
        // The goal's children: the one with items is a phase; the others are items of their own.
        assert_eq!(
            seen["tree"][1],
            json!(["phase:d4e5f6", "Hub: projects service", "3"]),
            "{seen}"
        );
        assert_eq!(
            seen["groups"],
            json!(["Hub: projects service", "Okunamayanlar"]),
            "{seen}"
        );
        // Each item with the status its file says, its criteria as the hub read them, its PR.
        let rows: Vec<Value> = seen["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| json!([r[0], r[2], r[3], r[4]]))
            .collect();
        assert_eq!(
            rows,
            vec![
                json!(["a1b2c3", "Kabul edildi", "2/2", "#165"]),
                json!(["r9s8t7", "Kabul edildi", "—", "—"]),
                json!(["q3r4s5", "Bırakıldı", "—", "—"]),
                json!(["h7j8k9", "Yapılacak", "—", "—"]),
                json!(["m0n1p2", "Bitti", "—", "—"]),
                json!(["t6v7w8", "İncelemede", "0/1", "—"]),
                json!(["bad001", "Okunamadı", "—", "—"]),
                json!(["bad002", "Okunamadı", "—", "—"]),
            ],
            "{seen}"
        );
        assert!(
            seen["banner"]
                .as_str()
                .is_some_and(|b| b.starts_with("2 madde okunamadı.")),
            "{seen}"
        );
        // Where one that could not be read went wrong (its file from the project's folder on,
        // the line) and why, in the page's words from the hub's code.
        assert_eq!(
            seen["bad"],
            json!([
                [
                    "items/bad001.md · satır 5",
                    "Bilinmeyen durum \"later\". Olabilecekler: todo, running, done, toReview, \
                     accepted, reopened, dropped."
                ],
                [
                    "items/bad002.md · satır 3",
                    "\"title\" alanındaki liste kapanmamış: \"]\" eksik."
                ]
            ]),
            "{seen}"
        );
        assert_eq!(
            seen["det"],
            json!([
                "Tasarım sistemi: belirteçler (tokens) ve bileşenler",
                2,
                "agent Sonnet (a1b2c3)"
            ]),
            "{seen}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Faustian > "Ayarlar…" and ⌘, (`settings.open`, pressed with the keyboard in a chat) ask the
/// shell pane for its settings page, with the message the page sends for a place of its rail
/// (`route: "settings"`), and the keyboard goes to the shell: the settings page is shown beside
/// the rail (g19yb1's `shell/settings.js`), with no place of the rail marked, and the rail's
/// "Ajanlar" goes back to the chats.
#[test]
fn the_settings_item_and_cmd_comma_ask_the_shell_for_its_settings_page() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let place = |route: &str| format!("#root .ajan .fa-place[data-route=\"{route}\"]");
        let current = |route: &str| -> Result<(), String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": format!("{}[aria-current=\"page\"]", place(route)),
                    "timeout_ms": 20000}),
            )
            .map(drop)
            .map_err(|e| format!("not on {route}: {e}"))
        };
        current("chat")?;
        let keys = if cfg!(target_os = "macos") {
            "cmd-,"
        } else {
            "ctrl-,"
        };
        for how in ["menu", "key"] {
            let after = r.seq()?;
            match how {
                "menu" => r.call("menu.run", json!({"name": "Ayarlar…"}))?,
                _ => r.call("key", json!({"keys": keys}))?,
            };
            let mut at = after;
            loop {
                let got = r.call(
                    "wait_for",
                    json!({"cond": {"event": "action", "after": at}, "timeout_ms": 20000}),
                )?;
                if got["event"]["data"]["id"] == "settings.open" {
                    break;
                }
                at = got["event"]["seq"].as_u64().ok_or("no seq")?;
            }
            r.event("settings_asked", after)?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan.fa-sxpage .fa-sx .fa-sx-nav [aria-current=\"page\"]",
                    "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{how}: no settings page: {e}"))?;
            assert_eq!(
                r.call(
                    "island.eval",
                    json!({"island": "shell", "js": "return [document.querySelectorAll('#root .ajan .fa-place[aria-current]').length, document.querySelectorAll('[role=\"alert\"]:not(:empty)').length];"}),
                )?,
                json!([0, 0]),
                "{how}: no place marked, nothing said"
            );
            r.call(
                "island.click",
                json!({"island": "shell", "selector": place("chat")}),
            )?;
            current("chat")?;
        }
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The top bar's gear, at its right end (the design's `ib('gear', 'Ayarlar', {kbd: '⌘,'})`),
/// asks the shell pane for its settings page as ⌘, does, clicked or from the keyboard: it is a
/// stop of the bar after the title and the account buttons, and Enter on it asks too. The
/// keyboard goes to the shell after it. While the page has no settings (no `settings.js`),
/// the ask comes to nothing and the page answers the next one; once it has them, they show
/// beside the rail (`.fa-sxpage .fa-sx`).
#[test]
fn the_top_bars_gear_asks_the_shell_for_its_settings_page() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        let place = |route: &str| format!("#root .ajan .fa-place[data-route=\"{route}\"]");
        let known = || -> Result<bool, String> {
            Ok(r.call(
                "island.eval",
                json!({"island": "shell", "js": "return !!document.querySelector('script[src=\"/shell/settings.js\"]');"}),
            )? == true)
        };
        r.call(
            "wait_for",
            json!({"cond": {"test_id": "app.button.settings", "exists": true}, "timeout_ms": 20000}),
        )?;
        // From the keyboard: Tab along the bar to the gear, then Enter.
        let mut t = r.seq()?;
        let mut owner = String::new();
        for _ in 0..6 {
            r.call("key", json!({"keys": "tab"}))?;
            owner = focus_owner(&r, t, |_| true)?;
            t = r.seq()?;
            if owner == "settings" || !owner.starts_with("account:") && owner != "title" {
                break;
            }
        }
        assert_eq!(
            owner, "settings",
            "Tab along the bar did not reach the gear"
        );
        let after = r.seq()?;
        r.call("key", json!({"keys": "enter"}))?;
        r.event("settings_asked", after)?;
        focus_owner(&r, after, |o| o.starts_with("shell"))?;
        // Clicked, with a chat open.
        open_chat(&r)?;
        let after = r.seq()?;
        r.call("click", json!({"test_id": "app.button.settings"}))?;
        r.event("settings_asked", after)?;
        focus_owner(&r, after, |o| o.starts_with("shell"))?;
        let current = |route: &str| -> Result<(), String> {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": format!("{}[aria-current=\"page\"]", place(route)),
                    "timeout_ms": 20000}),
            )
            .map(drop)
            .map_err(|e| format!("not on {route}: {e}"))
        };
        if known()? {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan.fa-sxpage .fa-sx", "timeout_ms": 20000}),
            )?;
        } else {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": place("projects")}),
            )?;
            current("projects")?;
        }
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The rail's "İnceleme" (v2's review page; the shell pane's `areaData.queue` and `review` from
/// the open chats' `chat.page`): a chat whose agent edited a file in its folder is in the
/// queue, its changes drawn line by line within its folder; a note left on a line goes to its
/// agent with "Ajana gönder" (`chat.send`), and "Sohbete dön" shows the chat again, the note in
/// its transcript. Esc in a note's box closes the box only; Esc on the page leaves the review
/// for the chat (v2's keys). A picture of the review goes to `FAUSTIAN_LOOK_DIR` when it is set
/// (`review.png`).
#[test]
fn the_review_shows_a_chats_changes_and_sends_a_note_to_its_agent() {
    let s = Scratch::new();
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let chat = open_chat(&r)?;
        send(&r, "edit-here")?;
        drawn(&r, "topla.py")?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let wait = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{selector} with {text:?}: {e}"))
        };
        let place = |route: &str| format!("#root .ajan .fa-place[data-route=\"{route}\"]");
        go_to(&r, "review")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{}[aria-current=\"page\"]", place("review")),
                "timeout_ms": 20000}),
        )?;
        let page = "#root .ajan.rv.fa-rvpage";
        // The queue: the chat, its one file; the review: the file within the chat's folder,
        // its new lines.
        wait(&format!("{page} .rv-list .qi.on"), "1 dosya")?;
        wait(&format!("{page} .rv-cen .aj-dh .f"), "src/topla.py")?;
        wait(
            &format!("{page} .rv-cen .diff .code .add"),
            "def topla(a, b):",
        )?;
        let marked = shell(&format!(
            "return document.querySelector('{}').getAttribute('aria-current');",
            place("chat").replace('"', "\\\"")
        ))?;
        assert!(marked.is_null(), "\"Ajanlar\" is not marked: {marked}");
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("review.png")}),
        )?;

        // A note on its first line, then "Ajana gönder": the agent gets it.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{page} .rv-cen .diff .code .add")}),
        )?;
        let note_box = || {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": format!("{page} .thread.edit textarea"),
                    "timeout_ms": 20000}),
            )
        };
        note_box()?;
        // Esc in the note's box closes the box only: the review stays.
        shell(&format!(
            "const t = document.querySelector('{page} .thread.edit textarea'); t.focus(); \
             t.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Escape', bubbles: true, cancelable: true }})); \
             return true;"
        ))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": format!("return document.querySelector('{page} .thread.edit textarea') ? null : true;")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{}[aria-current=\"page\"]", place("review")),
                "timeout_ms": 20000}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{page} .rv-cen .diff .code .add")}),
        )?;
        note_box()?;
        let added = shell(&format!(
            "const t = document.querySelector('{page} .thread.edit textarea'); \
             t.value = 'Türünü de yaz'; \
             const b = [...document.querySelectorAll('{page} .thread.edit button')] \
               .find(b => b.textContent === 'Yorum ekle'); \
             if (!b) return 'none'; b.click(); return 'added';"
        ))?;
        assert_eq!(added, "added");
        wait(&format!("{page} .rv-cen .thread"), "Türünü de yaz")?;
        let after = r.seq()?;
        let sent = shell(&format!(
            "const b = [...document.querySelectorAll('{page} .decide button')] \
               .find(b => b.textContent.startsWith('Ajana gönder')); \
             if (!b || b.disabled) return b ? 'disabled' : 'none'; \
             const said = b.textContent; b.click(); return said;"
        ))?;
        assert_eq!(sent, "Ajana gönder · 1 yorum");
        let call = r.event("chat_call", after)?;
        assert_eq!(call["method"], "chat.send", "{call}");
        assert_eq!(call["chat"], chat.as_str(), "{call}");
        assert!(call["error"].is_null(), "{call}");

        // "Sohbete dön": the chats' view, the chat shown with the note.
        let back = shell(&format!(
            "const b = [...document.querySelectorAll('{page} .decide button')] \
               .find(b => b.textContent === 'Sohbete dön'); \
             if (!b) return 'none'; b.click(); return 'back';"
        ))?;
        assert_eq!(back, "back");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{}[aria-current=\"page\"]", place("chat")),
                "timeout_ms": 20000}),
        )?;
        drawn(&r, "topla.py:1 — Türünü de yaz")?;

        // The review again; Esc on the page (no box being written in) leaves it for the chat.
        go_to(&r, "review")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{}[aria-current=\"page\"]", place("review")),
                "timeout_ms": 20000}),
        )?;
        shell(
            "if (document.activeElement) document.activeElement.blur(); \
             document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); \
             return true;",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{}[aria-current=\"page\"]", place("chat")),
                "timeout_ms": 20000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The review of a chat a work item's agent works in, against the real hub: the item's project
/// (faustiand's fixture, `crates/faustiand/tests/fixtures/projects`) has the chat in its runtime
/// file, as `item.start` writes it. The review says the item, its status and its criteria, the
/// rail counts the file waiting, and "Yeniden aç" needs a comment: with one, the item's file
/// says reopened and the hub sends the comment to the agent (#853); once its agent has answered it
/// the item runs again, as v2's `turnEnded` sets it. Set to review again by hand, "Kabul et"
/// accepts it. A picture goes to `FAUSTIAN_LOOK_DIR` when it is set (`review-decide.png`).
#[test]
fn the_review_accepts_or_reopens_the_item_a_chats_agent_works_on() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    // h7j8k9 waits for review, with two criteria, one met.
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let item = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        item.replace("draft: true\n", "")
            .replace("status: todo", "status: toReview")
            .replace(
                "A draft: not counted in progress.",
                "Okur.\n\n## Acceptance\n\n- [x] Listeyi okur\n- [ ] Testi var\n",
            ),
    )
    .unwrap();
    let field = |key: &str| -> Option<String> {
        let text = std::fs::read_to_string(&file).ok()?;
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{key}: ")).map(str::to_string))
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let chat = open_chat(&r)?;
        send(&r, "edit-here")?;
        drawn(&r, "topla.py")?;
        // The item's agent works in this chat (as `item.start` writes it).
        let mut rt: Value =
            serde_json::from_str(&std::fs::read_to_string(&runtime).unwrap()).unwrap();
        rt["items"]["h7j8k9"] = json!({"machine": "local", "account": "", "worktree": "",
            "base": "", "chats": [{"sessionId": "", "account": "", "nickname": "Sohbet",
            "role": "worker", "started": 1, "ended": null, "chat": chat}],
            "question": null, "queued": false, "auto": false});
        std::fs::write(&runtime, rt.to_string()).unwrap();

        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let wait = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{selector} with {text:?}: {e}"))
        };
        let place = |route: &str| format!("#root .ajan .fa-place[data-route=\"{route}\"]");
        go_to(&r, "review")?;
        let page = "#root .ajan.rv.fa-rvpage";
        wait(
            &format!("{page} .rv-cen .aj-ph h1"),
            "Read only: list, overview, item",
        )
        .map_err(|e| {
            let seen = shell(&format!(
                "const p = document.querySelector('{page} .rv-cen .aj-ph'); return p ? p.textContent : document.querySelector('{page}') ? 'no head' : 'no page';"
            ));
            format!("{e}; the head said {seen:?}")
        })?;
        wait(&format!("{page} .rv-cen .aj-ph .tag"), "İNCELEMEDE")?;
        wait(&format!("{page} .rv-list .qi.on .cr"), "1/2 ölçüt")?;
        wait(&format!("{} .fa-count", place("review")), "1")?;
        let buttons = format!(
            "return [...document.querySelectorAll('{page} .decide button')].map((b) => [b.textContent, b.disabled]);"
        );
        assert_eq!(
            shell(&buttons)?,
            json!([["Yeniden aç", true], ["Kabul et", false]]),
            "no reopening without a comment"
        );
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("review-decide.png")}),
        )?;

        // A comment on its first line, then "Yeniden aç": the file says so, the agent gets it.
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("{page} .rv-cen .diff .code .add")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{page} .thread.edit textarea"),
                "timeout_ms": 20000}),
        )?;
        let added = shell(&format!(
            "const t = document.querySelector('{page} .thread.edit textarea'); \
             t.value = 'Türünü de yaz'; \
             const b = [...document.querySelectorAll('{page} .thread.edit button')] \
               .find(b => b.textContent === 'Yorum ekle'); \
             if (!b) return 'none'; b.click(); return 'added';"
        ))?;
        assert_eq!(added, "added");
        wait(&format!("{page} .rv-cen .thread"), "Türünü de yaz")?;
        let reopen = shell(&format!(
            "const b = [...document.querySelectorAll('{page} .decide button')] \
               .find(b => b.textContent.startsWith('Yeniden aç')); \
             if (!b || b.disabled) return b ? 'disabled' : 'none'; \
             const said = b.textContent; b.click(); return said;"
        ))?;
        assert_eq!(reopen, "Yeniden aç · 1 yorumla");
        // The hub sent the comment to the item's chat (#853; the pane sends nothing, its test
        // says): its agent answered it, and the review says nothing of it. The chat's page is
        // read where it is shown: under the review it is hidden, and a hidden page on Windows
        // does not answer. Then the review again. The answer ends the agent's turn without an
        // `ITEM:` line, so the reopened item runs again (v2's `turnEnded`). How long the review
        // says "YENİDEN AÇILDI" is the echo's speed, so the log says it was reopened.
        go_to(&r, "chat")?;
        drawn(&r, "echo: topla.py:1 — Türünü de yaz")?;
        go_to(&r, "review")?;
        wait(&format!("{page} .rv-cen .aj-ph .tag"), "ÇALIŞIYOR")?;
        let note = shell(&format!(
            "const n = document.querySelector('{page} .fa-rv-note'); return n ? n.textContent : null;"
        ))?;
        assert_eq!(note, Value::Null, "nothing said of the comment");
        assert_eq!(field("status").as_deref(), Some("running"));
        let log =
            std::fs::read_to_string(s.work().join(".faustian/project/items/h7j8k9.log.jsonl"))
                .unwrap_or_default();
        let went: Vec<String> = log
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter_map(|e| e["to"].as_str().map(str::to_string))
            .collect();
        assert!(
            went.ends_with(&["reopened".to_string(), "running".to_string()]),
            "reopened, then running again: {log}"
        );
        assert!(log.contains("topla.py:1 — Türünü de yaz"), "the log: {log}");
        let buttons_now = shell(&buttons)?;
        assert!(
            buttons_now
                .as_array()
                .unwrap()
                .iter()
                .all(|b| b[0] != "Kabul et"),
            "no decision on an item at work: {buttons_now}"
        );

        // To review again (its agent's word, by hand here): "Kabul et" accepts it.
        let item = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, item.replace("status: running", "status: toReview")).unwrap();
        wait(&format!("{page} .rv-cen .aj-ph .tag"), "İNCELEMEDE")?;
        let accept = shell(&format!(
            "const b = [...document.querySelectorAll('{page} .decide button')] \
               .find(b => b.textContent === 'Kabul et'); \
             if (!b || b.disabled) return b ? 'disabled' : 'none'; b.click(); return 'clicked';"
        ))?;
        assert_eq!(accept, "clicked");
        wait(&format!("{page} .rv-cen .aj-ph .tag"), "KABUL EDİLDİ")?;
        assert_eq!(field("status").as_deref(), Some("accepted"));
        // Decided: what is said of reopening and "Yeniden aç" go (v2: only while it can be).
        let decided = shell(&format!(
            "const d = document.querySelector('{page} .decide'); \
             return [/Yeniden açılırsa|Yeniden açmak için/.test(d.textContent), \
               [...d.querySelectorAll('button')].some(b => b.textContent.startsWith('Yeniden aç'))];"
        ))?;
        assert_eq!(
            decided,
            json!([false, false]),
            "reopening offered once accepted"
        );
        let notes = shell(&format!(
            "return document.querySelectorAll('{page} .decide .fa-rv-note').length;"
        ))?;
        assert_eq!(notes, 0, "nothing refused");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The window crossing 960 px while the rail's search has the keyboard (the grid around the rail
/// laid out anew, as macOS 15's WebKit needs: `ajanlar.js` `regrid`): the search keeps it, its
/// words and their selection (the rail drawn anew: `columns`), and the rail's list stays where it
/// was scrolled to, the same chat at its top (the narrow rail's rows are lower), narrowed and
/// widened again.
#[test]
fn the_rails_search_and_its_lists_scroll_stay_as_the_window_crosses_the_narrow_line() {
    const N: usize = 14;
    let s = Scratch::new();
    s.sign_in("claude");
    std::fs::create_dir_all(s.work()).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        for i in 1..=N {
            rt.block_on(hub.call_raw(
                "agent.start",
                json!({"account": "claude", "folder": s.work().display().to_string(),
                    "prompt": format!("ajan {i}")}),
            ))
            .map_err(|e| format!("agent.start {i}: {e}"))?;
        }
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("#root .ajan .inbox .list .it:nth-child({N} of .it)"),
                "timeout_ms": 60000}),
        )?;
        // Every agent done with its answer: the list's order (by the last word) stays as it is.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .inbox .list:not(:has(.dot.run))",
                "timeout_ms": 60000}),
        )?;
        let was = r.call("window.place", json!({}))?;
        // The window at `w` px, the page's width read again until it is the new one, and the
        // rail drawn for it (its places named only when narrow).
        let at = |w: f64| -> Result<(), String> {
            r.call("window.resize", json!({"w": w, "h": 520.0}))?;
            let narrow = w < 960.0;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "until": format!(
                    "return Math.abs(innerWidth - {w}) < 1 && document.body.classList.contains('fa-narrowrail') === {narrow};"),
                    "timeout_ms": 20000}),
            )
            .map(|_| ())
        };
        // Narrow, the list scrolled to its seventh chat, then the search given the keyboard: the rail is wide
        // again with no list drawn anew (`fa-railwide`, the grid laid out anew alone).
        at(900.0)?;
        let set = shell(
            "const l = document.querySelector('#root .ajan .inbox .list'); \
             if (l.scrollHeight <= l.clientHeight + 40) return { short: [l.scrollHeight, l.clientHeight] }; \
             const seventh = l.querySelectorAll(':scope > .it')[6]; \
             l.scrollTop += seventh.getBoundingClientRect().top - l.getBoundingClientRect().top; \
             const atTop = (l) => { const t = l.getBoundingClientRect().top + 4; const r = [...l.children].find((x) => x.getBoundingClientRect().bottom > t); return r ? (r.querySelector('.nm') || r).textContent : null; }; \
             const top = l.scrollTop; const first = atTop(l); \
             const i = document.querySelector('#root .ajan .search input'); \
             i.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); i.focus(); \
             return { top, first, same: l === document.querySelector('#root .ajan .inbox .list'), \
               wide: document.body.classList.contains('fa-railwide') };",
        )?;
        assert_eq!(
            (&set["same"], &set["wide"]),
            (&json!(true), &json!(true)),
            "{set}"
        );
        set["top"]
            .as_f64()
            .ok_or(format!("the list does not scroll: {set}"))?;
        // The chat at the list's top (the narrow rail's rows are lower than the wide rail's: the
        // same row, not the same pixels).
        let first = set["first"].clone();
        let now = "const l = document.querySelector('#root .ajan .inbox .list'); \
            const atTop = (l) => { const t = l.getBoundingClientRect().top + 4; const r = [...l.children].find((x) => x.getBoundingClientRect().bottom > t); return r ? (r.querySelector('.nm') || r).textContent : null; }; \
            const a = document.activeElement; \
            return { top: l ? l.scrollTop : null, first: l ? atTop(l) : null, search: !!(a && a.matches('#root .ajan .search input')), \
              words: a && a.value, sel: a && typeof a.selectionStart === 'number' ? [a.selectionStart, a.selectionEnd] : null, \
              rail: Math.round(document.querySelector('#root .ajan .inbox').getBoundingClientRect().width) };";
        let check = |at_w: &str, words: &str| -> Result<(), String> {
            let seen = shell(now)?;
            assert_eq!(
                seen["search"], true,
                "the search keeps the keyboard {at_w}: {seen}"
            );
            assert_eq!(seen["words"], words, "and its words {at_w}: {seen}");
            if !words.is_empty() {
                assert_eq!(
                    seen["sel"],
                    json!([0, 1]),
                    "and its selection {at_w}: {seen}"
                );
            }
            assert_eq!(
                seen["first"], first,
                "the list keeps its scroll, the same chat at its top {at_w}: {seen}"
            );
            assert!(
                seen["top"].as_f64() > Some(0.0),
                "and it is not at its top {at_w}: {seen}"
            );
            assert_eq!(
                seen["rail"], 240,
                "the rail is wide with its search in use {at_w}: {seen}"
            );
            Ok(())
        };
        check("as it is given the keyboard", "")?;
        // Words typed in the search (every chat still found) and selected, the list where it was.
        shell(
            "const top = document.querySelector('#root .ajan .inbox .list').scrollTop; \
             const i = document.querySelector('#root .ajan .search input'); \
             i.value = 'a'; i.dispatchEvent(new Event('input', { bubbles: true })); \
             document.querySelector('#root .ajan .inbox .list').scrollTop = top; \
             document.activeElement.setSelectionRange(0, 1);",
        )?;
        check("with words typed", "a")?;
        for w in [1000.0, 900.0] {
            at(w)?;
            check(&format!("at {w} px"), "a")?;
        }
        r.call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The window resized: the chat's island is told its new place once, the right one: where the
/// page has the chat's column when it has gone quiet. No place the page had not laid out yet
/// goes out first (macOS 15's WebKit and Windows' WebView2 lay a resized page out with its old
/// viewport height until their next frame: the chat was told a place a frame old, and on macOS
/// 15 none after it). Taller and shorter, twice each; the time from the resize to the place told
/// is printed.
#[test]
fn a_resize_tells_the_chat_its_new_place_once_and_the_right_one() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        opening_size(&r)?;
        open_chat(&r)?;
        let was = r.call("window.place", json!({}))?;
        // The page's own place for the chat now (compat.js's `slotNow`).
        let settled = || -> Result<Value, String> {
            r.call(
                "island.eval",
                json!({"island": "shell", "js": "const s = document.querySelector('#root .ajan.fa-panes .fa-focus > .slot') || document.querySelector('#root .ajan .slot'); const b = s && s.getBoundingClientRect(); return b ? {x: Math.round(b.left), y: Math.round(b.top), w: Math.round(b.width), h: Math.round(b.height)} : null;"}),
            )
        };
        let same = |a: &Value, b: &Value| {
            ["x", "y", "w", "h"]
                .iter()
                .all(|k| a[k].as_f64().is_some() && a[k].as_f64() == b[k].as_f64())
        };
        let mut wrong = Vec::new();
        for h in [640.0, 800.0, 640.0, 800.0] {
            // Nothing comes in for a while: the window and its pages go quiet.
            std::thread::sleep(std::time::Duration::from_millis(1000)); // sleep-ok: a page goes quiet only as time passes with nothing coming to it
            let t = r.seq()?;
            let resized = std::time::Instant::now();
            r.call("window.resize", json!({"w": 1280.0, "h": h}))?;
            // Every place told until none comes for a second.
            let mut told = Vec::new();
            let mut at = t;
            while let Ok(got) = r.call(
                "wait_for",
                json!({"cond": {"event": "chat_slot", "after": at}, "timeout_ms": 1000}),
            ) {
                told.push((
                    resized.elapsed().as_secs_f64() * 1000.0,
                    got["event"]["data"]["slot"].clone(),
                ));
                at = got["event"]["seq"].as_u64().ok_or("no seq")?;
            }
            let right = settled()?;
            assert_eq!(
                right["h"].as_f64().map(|x| x > 0.0),
                Some(true),
                "to {h} px: the page has the chat at {right}"
            );
            let times: Vec<String> = told.iter().map(|(ms, _)| format!("{ms:.0}")).collect();
            eprintln!(
                "to {h} px: {} told, at {} ms after the resize; the page has it at {right}",
                told.len(),
                times.join(", ")
            );
            let last = told
                .last()
                .map(|(_, s)| s.clone())
                .ok_or(format!("to {h} px: no place told"))?;
            if !same(&last, &right) {
                wrong.push(format!(
                    "to {h} px: the last place told {last}, the page at {right}"
                ));
            }
            wrong.extend(
                told[..told.len() - 1]
                    .iter()
                    .filter(|(_, s)| !same(s, &right))
                    .map(|(ms, s)| format!("to {h} px at {ms:.0} ms: {s}, the page at {right}")),
            );
        }
        assert!(
            wrong.is_empty(),
            "places told that were not where the page had the chat: {wrong:?}"
        );
        r.call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A page that is not laid out for its viewport after a resize (the check behind the test above,
/// made to fail by a sheet that keeps its element half as high): after half a second the place is
/// told all the same, as the page has it, once (whatever else comes to the page meanwhile: the
/// driver lays its hidden window's pages out again, a resize), and the page counts it late
/// (`data-late`, and a line on its console), not silently.
#[test]
fn a_place_not_laid_out_in_half_a_second_is_told_as_it_is_and_counted_late() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        opening_size(&r)?;
        open_chat(&r)?;
        let was = r.call("window.place", json!({}))?;
        let late = || -> Result<u64, String> {
            let n = r.call(
                "island.eval",
                json!({"island": "shell", "js": "const v = document.querySelector('body > .fa-viewport'); return v ? Number(v.dataset.late || 0) : -1;"}),
            )?;
            n.as_u64().ok_or(format!("no viewport element: {n}"))
        };
        let before = late()?;
        r.call(
            "island.eval",
            json!({"island": "shell", "js": "const s = new CSSStyleSheet(); s.replaceSync('body > .fa-viewport { height: 50vh !important; }'); document.adoptedStyleSheets = [...document.adoptedStyleSheets, s]; return true;"}),
        )?;
        std::thread::sleep(std::time::Duration::from_millis(1000)); // sleep-ok: a page goes quiet only as time passes with nothing coming to it
        let t = r.seq()?;
        let resized = std::time::Instant::now();
        r.call("window.resize", json!({"w": 1280.0, "h": 640.0}))?;
        // Every place told until none comes for a second.
        let mut told = Vec::new();
        let mut at = t;
        let mut wait = 5000;
        while let Ok(got) = r.call(
            "wait_for",
            json!({"cond": {"event": "chat_slot", "after": at}, "timeout_ms": wait}),
        ) {
            told.push((
                resized.elapsed().as_secs_f64() * 1000.0,
                got["event"]["data"]["slot"].clone(),
            ));
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
            wait = 1000;
        }
        let right = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const s = document.querySelector('#root .ajan.fa-panes .fa-focus > .slot') || document.querySelector('#root .ajan .slot'); const b = s.getBoundingClientRect(); return {x: Math.round(b.left), y: Math.round(b.top), w: Math.round(b.width), h: Math.round(b.height)};"}),
        )?;
        let now = late()?;
        eprintln!(
            "told {told:?} (ms after the resize, place); the page at {right}; late {before} → {now}"
        );
        let [(ms, place)] = told.as_slice() else {
            return Err(format!("not one place told: {told:?}, the page at {right}"));
        };
        assert!(
            ["x", "y", "w", "h"]
                .iter()
                .all(|k| place[k].as_f64().is_some() && place[k].as_f64() == right[k].as_f64()),
            "told {place}, the page has the chat at {right}"
        );
        assert!(
            *ms >= 400.0,
            "told {ms:.0} ms after the resize, before half a second"
        );
        assert!(now > before, "not counted late: {before} → {now}");
        r.call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A window under 960 px wide has design/'s narrow rail (`assets/shell/rail.css`): a 56 px strip
/// with "+ Yeni ajan" as its +, the places as their icons (their words are their names), each chat
/// as its avatar with its state's dot, and the chat beside it. A click in its search widens it
/// again while the search has focus. At 960 px and over the rail is as wide as before, with its
/// words, and no dot.
#[test]
fn the_rail_is_a_strip_of_icons_in_a_narrow_window() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        send(&r, "bir")?;
        drawn(&r, "echo: bir")?;
        // The turn's end reached the list too (the chat's page draws its answer first).
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .list .it .l3", "text": "Bitti",
                "timeout_ms": 20000}),
        )?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let was = r.call("window.place", json!({}))?;
        let rail = |w: f64| -> Result<Value, String> {
            r.call("window.resize", json!({"w": w, "h": 700.0}))?;
            // A resize changes no element: the width is read again until it is the new one.
            for _ in 0..500 {
                if shell("return innerWidth;")?
                    .as_f64()
                    .is_some_and(|x| (x - w).abs() < 1.0)
                {
                    break;
                }
            }
            // The page draws the rail again as the window crosses 960 px (none while it draws
            // it: `null`, read again).
            for _ in 0..500 {
                let seen = shell(
                    "const c = document.querySelector('#root .ajan .inbox'); if (!c) return null; \
                     const p = [...c.querySelectorAll('.fa-place')]; const d = c.querySelector('.it .fa-rdot'); \
                     return { w: Math.round(c.getBoundingClientRect().width), \
                       chat: Math.round(document.querySelector('#root .ajan .panel.chat').getBoundingClientRect().left), \
                       words: p.map((x) => getComputedStyle(x.querySelector('span')).display !== 'none'), \
                       names: p.map((x) => x.getAttribute('aria-label')), \
                       dot: d ? getComputedStyle(d).display + ' ' + d.className : null, \
                       row: (c.querySelector('.it') || {}).title || null };",
                )?;
                let narrow = w < 960.0;
                if !seen.is_null() && seen["names"][0].is_string() == narrow {
                    return Ok(seen);
                }
            }
            Err(format!("the rail was not drawn again at {w} px"))
        };
        // The rail as it was, and how many of its parts were built (`FaustianRail.partsBuilt`).
        let parts = |js: &str| shell(&format!("{js} return window.FaustianRail.partsBuilt();"));
        let before = parts("window.__wideRail = document.querySelector('#root .ajan .inbox');")?;
        let t = r.seq()?;
        let narrow = rail(900.0)?;
        assert_eq!(narrow["w"], 56, "{narrow}");
        // Its places and foot are drawn from the narrow line too: the whole rail went in anew, its
        // top, search, places and foot built again (none kept as the wide rail drew them).
        let after = parts("")?;
        let anew = shell("return !window.__wideRail.isConnected;")?;
        assert!(
            anew == json!(true)
                && after
                    .as_u64()
                    .zip(before.as_u64())
                    .is_some_and(|(a, b)| a >= b + 4),
            "the rail across the narrow line: anew {anew}, parts built {before} then {after}"
        );
        assert!(narrow["chat"].as_i64().is_some_and(|x| x < 90), "{narrow}");
        // The chat island goes where the page has its column now, beside the strip.
        let mut at = t;
        loop {
            let got = r.call(
                "wait_for",
                json!({"cond": {"event": "chat_slot", "after": at}, "timeout_ms": 20000}),
            )?;
            if got["event"]["data"]["slot"]["x"]
                .as_f64()
                .is_some_and(|x| x < 90.0)
            {
                break;
            }
            at = got["event"]["seq"].as_u64().ok_or("no seq")?;
        }
        assert_eq!(
            narrow["words"],
            json!([false, false, false, false, false]),
            "{narrow}"
        );
        assert_eq!(
            narrow["names"],
            json!(["Bekleyenler", "Ajanlar", "İnceleme", "Projeler", "Geçmiş"]),
            "{narrow}"
        );
        assert_eq!(narrow["dot"], "block fa-rdot dot done", "{narrow}");
        assert_eq!(narrow["row"], "Sohbet 1 · ✓ Bitti", "{narrow}");
        // The rail's width after `js`, read again until it is `want` (or the last one read): the
        // page's classes change at once, but WebView2 lays out a hidden page's change later (the
        // CI's Windows read 56 px in the same script, 240 px the next time).
        let width_after = |js: &str, want: i64| -> Result<Value, String> {
            shell(js)?;
            let mut w = Value::Null;
            for _ in 0..200 {
                w = shell(
                    "return Math.round(document.querySelector('#root .ajan .inbox').getBoundingClientRect().width);",
                )?;
                if w == want {
                    break;
                }
            }
            Ok(w)
        };
        // Its search widens it while in use: pressed, then focused, as a click does (a window
        // without the system's focus gives its page no focus event: the press widens it).
        let wide = width_after(
            "const i = document.querySelector('#root .ajan .search input'); \
             i.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); i.focus(); return true;",
            240,
        )?;
        assert_eq!(wide, 240, "the rail with its search in use");
        // Left: its blur, sent too where the window has no focus to lose.
        let back = width_after(
            "const i = document.querySelector('#root .ajan .search input'); \
             i.blur(); i.dispatchEvent(new FocusEvent('blur')); return true;",
            56,
        )?;
        assert_eq!(back, 56, "the rail once its search is left");
        let wide = rail(1000.0)?;
        assert_eq!(wide["w"], 240, "{wide}");
        assert_eq!(
            wide["words"],
            json!([true, true, true, true, true]),
            "{wide}"
        );
        assert_eq!(wide["dot"], "none fa-rdot dot done", "{wide}");
        assert_eq!(wide["row"], Value::Null, "{wide}");
        r.call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A long streamed answer does not draw the shell's page again with each of its parts (the
/// hub's list comes every 150 ms then, each row's `lastActivity` new): the nodes added to the
/// page's `#root` while 100 lines stream stay few (Uşak 95's measure: the page grew from 48 MB to
/// 55–83 MB; Uşak 101's count: 3 360 nodes for 200 lines).
#[test]
fn a_streaming_answer_does_not_draw_the_shells_page_again() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        // Each added node counted, under the page's column it went into.
        shell(
            "window.__added = {}; \
             const count = (n) => { let k = 1; const w = document.createTreeWalker(n, NodeFilter.SHOW_ELEMENT); while (w.nextNode()) k++; return k; }; \
             window.__obs = new MutationObserver((ms) => { for (const m of ms) for (const n of m.addedNodes) { \
               if (n.nodeType !== 1) continue; \
               const page = n.closest ? n.closest('#root > .ajanlar') : null; \
               let col = 'root'; \
               if (page) { const c = [...page.children].find((x) => x === n || x.contains(n)); \
                 col = c ? (c.className || c.tagName).split(' ').slice(0, 2).join('.') : 'page'; } \
               window.__added[col] = (window.__added[col] || 0) + count(n); } }); \
             window.__obs.observe(document.querySelector('#root'), { childList: true, subtree: true }); \
             return true;",
        )?;
        let total = |added: &Value| -> u64 {
            added
                .as_object()
                .map(|o| o.values().filter_map(Value::as_u64).sum())
                .unwrap_or(0)
        };
        // The turn's start is drawn (its row at work, its title); then 60 lines more add
        // nothing to the page but what a row's time or state change would.
        send(&r, "slow")?;
        drawn(&r, "slow line 40")?;
        let start = shell("const a = window.__added; window.__added = {}; return a;")?;
        drawn(&r, "slow line 100")?;
        let added = shell("window.__obs.disconnect(); return window.__added;")?;
        eprintln!(
            "added: to line 40 {} {start}; lines 40 to 100 {} {added}",
            total(&start),
            total(&added)
        );
        assert!(
            total(&added) < 200,
            "the page was drawn again as the answer streamed: {added} (to line 40: {start})"
        );
        r.call("key", json!({"keys": "escape"}))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A window that is not on screen (the driver's is hidden) resized after a while with nothing
/// coming in: the chat island goes where the shell page now has its column, each time. Such a
/// page has its new size but gets its `resize` event only with a rendering update, which a page
/// not on screen does not get until something comes to it: the page said no new place, and the
/// chat stayed where it was until the next call reached the page (the window now tells its
/// pages they were resized, `nudge_islands`).
#[test]
fn a_resize_after_a_quiet_while_moves_the_chat_where_the_page_has_it() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        open_chat(&r)?;
        for _ in 0..2 {
            let after = r.seq()?;
            r.call("chat.start", json!({"account": "claude"}))?;
            r.event("chat_ready", after)?;
        }
        let was = r.call("window.place", json!({}))?;
        // From 1100 px (the rail 240 px wide) to 900 (the narrow rail) and back, twice.
        for (w, x) in [
            (1100.0, 261.0),
            (900.0, 77.0),
            (1100.0, 261.0),
            (900.0, 77.0),
        ] {
            // Nothing comes in for a while: the window and its pages go quiet.
            std::thread::sleep(std::time::Duration::from_millis(1500)); // sleep-ok: a page goes quiet only as time passes with nothing coming to it
            let before = r.call(
                "island.eval",
                json!({"island": "shell", "js": "return innerWidth;"}),
            )?;
            let t = r.seq()?;
            r.call("window.resize", json!({"w": w, "h": 700.0}))?;
            let mut at = t;
            loop {
                let got = r
                    .call(
                        "wait_for",
                        json!({"cond": {"event": "chat_slot", "after": at}, "timeout_ms": 8000}),
                    )
                    .map_err(|e| format!("from {before} px to {w}: no place for the chat: {e}"))?;
                if got["event"]["data"]["slot"]["x"] == json!(x) {
                    break;
                }
                at = got["event"]["seq"].as_u64().ok_or("no seq")?;
            }
        }
        r.call("window.resize", json!({"w": was["w"], "h": was["h"]}))?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The most panes is the limit `ui.maxPanes` (here set as the limit registry will): with 3, a
/// fourth makes it a stack and no pane is added; raised to 4, the grid and a fourth pane again.
/// Lowered to 2 with four open, none of them closes: the grid becomes the stack, and ⌥⌘1 keeps
/// it a stack (focus, one alone, is let); raised again, the grid. Out of range it is refused
/// with the range.
#[test]
fn the_pane_limit_is_ui_max_panes_and_lowering_it_closes_no_pane() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    let mac = cfg!(target_os = "macos");
    let chord = |mac_keys: &str, other: &str| {
        if mac {
            mac_keys.to_string()
        } else {
            other.to_string()
        }
    };
    let steps = (|| {
        r.call("limits.set", json!({"key": "ui.liveIslands", "value": 6}))?;
        let split = || -> Result<Value, String> {
            let after = r.seq()?;
            r.call("key", json!({"keys": chord("cmd-\\", "ctrl-\\")}))?;
            let side = r.event("chat_side", after)?;
            if !side["chat"].is_null() {
                r.call(
                    "wait_for",
                    json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
                )?;
            }
            Ok(side)
        };
        // The page's places for the panes after event `after`, once they are drawn (`Some`) or
        // not as `shown` says, in order.
        let laid = |after: u64, shown: &[bool]| -> Result<(), String> {
            let mut at = after;
            loop {
                let got = r.call(
                    "wait_for",
                    json!({"cond": {"event": "chat_slots", "after": at}, "timeout_ms": 20000}),
                )?;
                let slots = got["event"]["data"]["slots"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                if slots.len() == shown.len()
                    && slots.iter().zip(shown).all(|(s, on)| s.is_null() != *on)
                {
                    return Ok(());
                }
                at = got["event"]["seq"].as_u64().ok_or("no seq")?;
            }
        };
        let layout = |keys: String| -> Result<Value, String> {
            let after = r.seq()?;
            r.call("key", json!({"keys": keys}))?;
            r.event("pane_layout", after)
        };
        let limit = |n: i64| -> Result<u64, String> {
            let after = r.seq()?;
            r.call("limits.set", json!({"key": "ui.maxPanes", "value": n}))?;
            let set = r.event("limit_set", after)?;
            assert_eq!(set["panes"], json!(n), "{set}");
            Ok(after)
        };
        let grid = || chord("alt-cmd-1", "alt-shift-1");
        // Pictures of the islands and their places, to `FAUSTIAN_LOOK_DIR` when it is set.
        let shots = |step: &str, islands: &[&str]| -> Result<(), String> {
            let Some(l) = look.as_ref() else {
                return Ok(());
            };
            std::fs::create_dir_all(l).map_err(|e| e.to_string())?;
            let mut places = serde_json::Map::new();
            for island in islands {
                let got = r.call(
                    "island.snapshot",
                    json!({"island": island, "timeout_ms": 20000,
                        "path": l.join(format!("max-panes-{step}-{}.png", island.replace(':', "")))}),
                )?;
                places.insert(island.to_string(), got["place"].clone());
            }
            std::fs::write(
                l.join(format!("max-panes-{step}.json")),
                Value::Object(places).to_string(),
            )
            .map_err(|e| e.to_string())
        };

        limit(3)?;
        chat(&r, "bir")?;
        chat(&r, "iki")?;
        assert_eq!(split()?["panes"].as_array().map(Vec::len), Some(2));
        chat(&r, "üç")?;
        assert_eq!(split()?["panes"].as_array().map(Vec::len), Some(3));
        chat(&r, "dört")?;
        let after = r.seq()?;
        let side = split()?;
        assert_eq!(
            (
                &side["why"],
                &side["layout"],
                side["panes"].as_array().map(Vec::len)
            ),
            (&json!("limit"), &json!("stack"), Some(3)),
            "{side}"
        );
        laid(after, &[true, false, false])?;

        // Raised to 4: the grid again, and a fourth pane.
        limit(4)?;
        let said = layout(grid())?;
        assert_eq!(
            (&said["layout"], &said["why"]),
            (&json!("grid"), &Value::Null),
            "{said}"
        );
        chat(&r, "beş")?;
        let after = r.seq()?;
        let side = split()?;
        assert_eq!(side["panes"].as_array().map(Vec::len), Some(4), "{side}");
        laid(after, &[true, true, true, true])?;

        // Lowered to 2 with four open: all four stay, as a stack.
        let after = limit(2)?;
        let said = r.event("pane_layout", after)?;
        assert_eq!(
            (
                &said["layout"],
                &said["why"],
                said["panes"].as_array().map(Vec::len)
            ),
            (&json!("stack"), &json!("limit"), Some(4)),
            "{said}"
        );
        laid(after, &[true, false, false, false])?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan.fa-panes .fa-pn[data-layout=\"stack\"] .fa-pn-strips li:nth-child(3) .fa-strip",
                "timeout_ms": 20000}),
        )?;
        shots("lowered", &["shell", "chat"])?;
        let said = layout(grid())?;
        assert_eq!(
            (&said["layout"], &said["why"]),
            (&json!("stack"), &json!("limit")),
            "{said}"
        );
        let said = layout(chord("alt-cmd-3", "alt-shift-3"))?;
        assert_eq!(said["layout"], "focus", "{said}");
        let said = layout(chord("alt-cmd-2", "alt-shift-2"))?;
        assert_eq!(said["layout"], "stack", "{said}");

        // Out of range: refused, with the range.
        let refused = r
            .call("limits.set", json!({"key": "ui.maxPanes", "value": 0}))
            .expect_err("0 is out of range");
        assert!(refused.contains("1–64"), "{refused}");

        // Raised again: the grid, all four drawn.
        limit(6)?;
        let after = r.seq()?;
        let said = layout(grid())?;
        assert_eq!(
            (&said["layout"], said["panes"].as_array().map(Vec::len)),
            (&json!("grid"), Some(4)),
            "{said}"
        );
        laid(after, &[true, true, true, true])?;
        shots("raised", &["shell", "chat", "side", "side:2", "side:3"])?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// Fifty agents in the rail (UI-1.7): all fifty rows are in its list, which scrolls through
/// them, each step laid out well within a frame (16.7 ms; the median of three tries of the
/// step, as one try may be held up by the machine) and the page doing nothing else as it
/// scrolls. An agent that starts working while the list is scrolled to its end shows it in its
/// row in the same turn of the page as the hub's word comes (within a frame: the least of five
/// agents, one after the other, against a frame scaled by the runner's speed; see the bound
/// below), and the list stays where it was scrolled to (it is drawn anew for a row's state). Only the rows that
/// changed are built for it (`FaustianRail.rowsBuilt`): the fifty built anew took longer than
/// a frame on Linux' CI.
#[test]
fn fifty_agents_scroll_in_the_rail_and_a_state_shows_in_its_row_at_once() {
    // The fixed work's time (see `speed` below) on CI's runner of each OS when the row's time
    // was well within the bound (faustian-app's run 52706069836: the row in 7 to 28 ms on Linux,
    // load 23): what the bound scales the frame against. The shared Mac does it in 12 to 13 ms.
    const USUAL_SPEED_MS: f64 = if cfg!(target_os = "macos") {
        43.0
    } else if cfg!(windows) {
        54.0
    } else {
        94.0
    };
    const N: usize = 50;
    // The agents whose row's change is timed, one after the other.
    const TRIES: usize = 5;
    let s = Scratch::new();
    s.sign_in("claude");
    std::fs::create_dir_all(s.work()).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        r.event("hub_ready", 0)?;
        r.event("ready", 0)?;
        let hub = s.client(&rt);
        let mut agents = Vec::new();
        for i in 1..=N {
            let started = rt
                .block_on(hub.call_raw(
                    "agent.start",
                    json!({"account": "claude", "folder": s.work().display().to_string(),
                        "prompt": format!("ajan {i}")}),
                ))
                .map_err(|e| format!("agent.start {i}: {e}"))?;
            let chat = started["chat"].as_str().ok_or("no chat")?.to_string();
            let name = started["nickname"]
                .as_str()
                .ok_or("no nickname")?
                .to_string();
            agents.push((chat, name));
        }
        // All fifty in the list, each done with its first turn.
        let count = "const l = document.querySelector('#root .ajan .inbox .list'); \
            if (!l) return null; const rows = [...l.querySelectorAll('.it')]; \
            return { rows: rows.length, done: rows.filter((it) => it.querySelector('.l3').textContent === '✓ Bitti').length, \
              scroll: l.scrollHeight, view: l.clientHeight };";
        for selector in [
            format!("#root .ajan .inbox .list .it:nth-child({N} of .it)"),
            "#root .ajan .inbox .list:not(:has(.dot.run))".to_string(),
        ] {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "timeout_ms": 60000}),
            )?;
        }
        let seen = shell(count)?;
        assert_eq!(
            (&seen["rows"], &seen["done"]),
            (&json!(N), &json!(N)),
            "{seen}"
        );
        assert!(
            seen["scroll"].as_f64() > seen["view"].as_f64().map(|v| v * 2.0),
            "the list is longer than its view: {seen}"
        );

        // Scrolled through in steps of 40 px, as a wheel does: each step laid out (its rows'
        // places read) in well under a frame, the median of three tries of the step (from the
        // step's start again each time; the worst step's three are said, `worstTries`, with
        // which step it is and where it starts, `worstStep` and `worstFrom`), the
        // page's nodes untouched by the scrolling, and the last row in view at the end.
        let scrolled = shell(
            "const l = document.querySelector('#root .ajan .inbox .list'); let changed = 0; \
             const o = new MutationObserver((ms) => { changed += ms.length; }); \
             o.observe(document.querySelector('#root'), { childList: true, subtree: true, attributes: true }); \
             let worst = 0, worstTries = [], worstStep = -1, worstFrom = -1, steps = 0; l.scrollTop = 0; \
             const laid = () => { for (const it of l.querySelectorAll('.it')) { it.getBoundingClientRect(); } }; \
             while (l.scrollTop + l.clientHeight < l.scrollHeight - 1) { \
               const from = l.scrollTop, tries = []; \
               for (let k = 0; k < 3; k++) { l.scrollTop = from; laid(); \
                 const t = performance.now(); l.scrollTop = from + 40; laid(); tries.push(performance.now() - t); } \
               const mid = [...tries].sort((a, b) => a - b)[1]; if (mid >= worst) { worst = mid; worstTries = tries; worstStep = steps; worstFrom = from; } steps++; if (steps > 1000) break; } \
             changed += o.takeRecords().length; o.disconnect(); \
             const last = [...l.querySelectorAll('.it')].pop().getBoundingClientRect(), box = l.getBoundingClientRect(); \
             return { worst, worstTries, worstStep, worstFrom, steps, changed, end: l.scrollTop, lastIn: last.bottom <= box.bottom + 1 && last.top >= box.top - 1 };",
        )?;
        eprintln!("scrolled: {scrolled}");
        assert!(
            scrolled["steps"].as_u64().is_some_and(|n| n >= 10),
            "{scrolled}"
        );
        assert!(
            scrolled["worst"].as_f64().is_some_and(|ms| ms < 16.7),
            "a step of the scroll took longer than a frame: {scrolled}"
        );
        assert_eq!(scrolled["changed"], 0, "{scrolled}");
        assert_eq!(scrolled["lastIn"], true, "{scrolled}");
        let end = scrolled["end"].clone();

        // One of them works again while the list is at its end: the hub's word (the shell's
        // state with that chat running) and its row's change are timed in the page, from the
        // page's own receipt of the word: when the bridge hands it to the shell
        // (`window.dispatchEvent` in compat.js), before any listener of the page hears it. A
        // listener the test adds runs after the shell's own on Windows, so the shell's draw was
        // not in the time there (1s3vbw). The keyboard is on another row in view (the list's last),
        // which is not drawn again (the same element after it) and keeps focus. Five of them,
        // one after the other (each stopped before the next): the least of the five is held to a
        // frame (see the bound below), and each of the five is drawn as one row's change.
        // Each is one whose row is above the view, picked from the list as it is then: the rows
        // are in the order their first turns ended (`lastActivity`), which the machine decides,
        // and a row in view that goes to the top moves every row below it (Windows' CI once
        // picked the list's last row, and the kept row moved one row, 74 px).
        let mut tries = Vec::new();
        let mut speeds = Vec::new();
        let mut loads = Vec::new();
        let mut picked: Vec<String> = Vec::new();
        for k in 0..TRIES {
            let pick = shell(&format!(
                "const l = document.querySelector('#root .ajan .inbox .list'), top = l.getBoundingClientRect().top; \
                 const rows = [...l.querySelectorAll('.it')].map((i) => [i.querySelector('.nm').textContent, i.getBoundingClientRect().bottom <= top]); \
                 const done = {done}; const above = rows.filter(([n, a]) => a && !done.includes(n)).map(([n]) => n); \
                 return {{ order: rows.map(([n]) => n), above: above.length, pick: above[Math.floor(above.length / 2)] ?? null }};",
                done = json!(picked)
            ))?;
            let name = pick["pick"]
                .as_str()
                .ok_or(format!("no row above the view to pick: {pick}"))?
                .to_string();
            let chat = agents
                .iter()
                .find(|(_, n)| *n == name)
                .map(|(c, _)| c.clone())
                .ok_or(format!("the picked row is none of the fifty: {pick}"))?;
            picked.push(name.clone());
            shell(&format!(
                "if (window.__stObs) {{ window.__stObs.disconnect(); }} \
                 const tok = {k}; window.__stTok = tok; \
                 window.__st = {{ word: null, row: null }}; const id = {chat}, nm = {name}; \
                 const lines = () => new Map([...document.querySelectorAll('#root .ajan .inbox .list .it')].map((i) => [i.querySelector('.nm').textContent, i.textContent])); \
                 if (!window.__stDispatch) {{ window.__stDispatch = window.dispatchEvent; \
                   window.dispatchEvent = (e) => {{ if (e && e.type === 'message' && window.__stWord) {{ window.__stWord(e.data); }} return window.__stDispatch.call(window, e); }}; }} \
                 window.__stWord = (d) => {{ const cs = d && d.chats; \
                   if (window.__stTok === tok && window.__st.word === null && Array.isArray(cs) && cs.some((c) => c.id === id && c.state === 'running')) \
                     {{ window.__st.word = performance.now(); }} }}; \
                 const now = () => ({{ built: window.FaustianRail.rowsBuilt(), parts: window.FaustianRail.partsBuilt(), lines: lines() }}); \
                 let before = now(); \
                 window.__stObs = new MutationObserver(() => {{ if (window.__st.row !== null) return; \
                   const it = [...document.querySelectorAll('#root .ajan .inbox .list .it')].find((i) => i.querySelector('.nm').textContent === nm); \
                   if (it && it.querySelector('.l3 .dot.run')) {{ window.__st.row = performance.now(); \
                     window.__st.built = window.FaustianRail.rowsBuilt() - before.built; \
                     window.__st.parts = window.FaustianRail.partsBuilt() - before.parts; \
                     window.__st.changed = [...lines()].filter(([n, t]) => before.lines.get(n) !== t).length; }} \
                   else {{ before = now(); }} }}); \
                 window.__stObs.observe(document.querySelector('#root'), {{ childList: true, subtree: true }}); \
                 window.__kept = [...document.querySelectorAll('#root .ajan .inbox .list .it')].reverse().find((i) => i.querySelector('.nm').textContent !== nm); \
                 window.__kept.focus({{ preventScroll: true }}); \
                 const lt = document.querySelector('#root .ajan .inbox .list'); \
                 window.__keptY = window.__kept.getBoundingClientRect().top - lt.getBoundingClientRect().top; \
                 window.__keptTop = lt.scrollTop; \
                 return true;",
                chat = json!(chat),
                name = json!(name)
            ))?;
            rt.block_on(hub.call_raw("chat.send", json!({"chat": chat, "text": "slow"})))
                .map_err(|e| format!("chat.send: {e}"))?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .inbox .list .it:has(.l3 .dot.run) .nm",
                    "text": name, "timeout_ms": 20000}),
            )?;
            let st = shell(
                "const l = document.querySelector('#root .ajan .inbox .list'); \
                 return { ...window.__st, top: l ? l.scrollTop : null, kept: !!(window.__kept && window.__kept.isConnected), \
                   focused: document.activeElement === window.__kept, keptWas: window.__keptY, topWas: window.__keptTop, \
                   keptName: window.__kept ? window.__kept.querySelector('.nm').textContent : null, \
                   keptY: l && window.__kept ? window.__kept.getBoundingClientRect().top - l.getBoundingClientRect().top : null };",
            )?;
            // The list's order when it was picked, the pick and the row kept, for a red to say.
            eprintln!("pick {k}: {pick}");
            eprintln!("state {k}: {st}");
            let (Some(word), Some(row)) = (st["word"].as_f64(), st["row"].as_f64()) else {
                return Err(format!("no word or no row change: {st}"));
            };
            assert!(row >= word, "the row changed before the hub's word: {st}");
            // Built in the draw that showed it: its row, and any other whose words changed in that
            // draw (a time that went from "şimdi" to "1 dk"); none the same as it was (a row that
            // only moved, as one at work goes to its project's top, is the same row). Counted from
            // the page's last change before that draw, not from the word's receipt: on Windows the
            // shell hears the word, and draws it, before a listener the test adds.
            assert!(
                st["changed"].as_u64().is_some_and(|n| n >= 1) && st["built"] == st["changed"],
                "rows built for one row's change: {st}"
            );
            // The rest of the rail (its top, search, places and foot) is not built for it at all.
            assert_eq!(
                st["parts"], 0,
                "parts of the rail built for one row's change: {st}"
            );
            // The rows in view stay where they were: the kept row (the list's last) where it was in
            // the list, within a few pixels. A row above that changed its height moves them that
            // much in WebKit, which keeps the pixel; WebView2's scroll anchoring keeps the rows and
            // moves the pixel (3 px on Windows' CI).
            let moved = st["keptY"]
                .as_f64()
                .zip(st["keptWas"].as_f64())
                .map(|(y, was)| (y - was).abs());
            assert!(
                moved.is_some_and(|d| d <= 4.0) && st["top"].as_f64() > Some(0.0),
                "the list stays where it was scrolled to (at its end, {end}): {st}; picked: {pick}"
            );
            assert_eq!(
                st["kept"], true,
                "a row that did not change was drawn again: {st}"
            );
            assert_eq!(
                st["focused"], true,
                "the row with the keyboard lost it: {st}"
            );
            tries.push(row - word);
            // The runner's speed then, to tell a slow runner from a slower page: the same fixed
            // work in the same page (strings made, sorted and joined, and 1500 elements built off
            // the page), timed right after the try, and the machine's load where it is known. The
            // bound below scales the frame by it; the load is only said.
            let speed = shell(
                "const t = performance.now(); const a = []; \
                 for (let i = 0; i < 100000; i++) { a.push('r' + ((i * 7919) % 100000)); } a.sort(); \
                 const joined = a.join(',').length; const box = document.createElement('div'); \
                 for (let i = 0; i < 1500; i++) { const e = document.createElement('div'); e.className = 'it'; e.textContent = a[i]; box.append(e); } \
                 return { ms: performance.now() - t, size: joined + box.childElementCount };",
            )?;
            speeds.push((speed["ms"].as_f64().unwrap_or(f64::NAN) * 10.0).round() / 10.0);
            loads.push(load_average());
            // Its turn stopped, and its row no longer at work, before the next one starts: one
            // row at work at a time, as the first try has it.
            rt.block_on(hub.call_raw("chat.stop", json!({"chat": chat})))
                .map_err(|e| format!("chat.stop: {e}"))?;
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .ajan .inbox .list:not(:has(.it .l3 .dot.run))",
                    "timeout_ms": 20000}),
            )?;
        }
        shell("window.__stObs.disconnect(); return true;")?;
        rt.block_on(hub.close());
        if let Some(l) = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&l).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": l.join("fifty-shell.png"), "timeout_ms": 20000}),
            )?;
        }
        // The bound (decided 30 Dec 2026, from the runs read in this change's PR, #1257:
        // its table of Linux CI's tries since #1206): the least of the five tries is held to a
        // frame (16.7 ms, plan/09) times the runner's speed against its usual, between 1 and 2:
        // `min of 5 < 16.7 × clamp(speed / usual, 1, 2)`. The median and each try are only said.
        // The least is what the row's own draw costs: a try held up once by the runner (a GC, the
        // compositor, another process) is one try, and the median of three was over a frame on a
        // runner at its usual speed in 3 of 6 such runs, at 1.5× slower or more in 5 of 5. A
        // slower draw makes every try slower, the least too; a slower runner is allowed at most
        // twice the frame (33.4 ms).
        let mut sorted = tries.clone();
        sorted.sort_by(f64::total_cmp);
        let mut fast = speeds.clone();
        fast.sort_by(f64::total_cmp);
        let speed = fast[TRIES / 2];
        let scale = (speed / USUAL_SPEED_MS).clamp(1.0, 2.0);
        let (least, median) = (sorted[0], sorted[TRIES / 2]);
        let bound = 16.7 * scale;
        let runner = format!(
            "the runner's speed: the same work took {speed} ms (the median of {speeds:?}; {USUAL_SPEED_MS} ms on CI's usual {} runner), so the frame is scaled by {scale:.2} to {bound:.1} ms; load {loads:?}",
            std::env::consts::OS
        );
        eprintln!(
            "a row changed after the hub's word in {tries:?} ms: the least {least}, the median {median}; {runner}"
        );
        assert!(
            least < bound,
            "a row changed {least} ms after the hub's word at the least of five tries ({tries:?}, the median {median}), over {bound:.1} ms; {runner}"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The machine's load averages (1, 5 and 15 minutes) where the OS tells them (`/proc/loadavg`),
/// else "unknown".
fn load_average() -> String {
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .map(|l| l.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| "unknown".into())
}

/// A question a work item's agent asked (`ITEM: ask`, the item's `runtime.question`, as the hub
/// writes it) is in Bekleyenler (⌘I) against the real hub: "Bir soru soruyor", the item's title
/// and the question with its lines. Y answers it "Evet": the row goes, the hub's `item.answer`
/// gives the answer to the item's chat under the item's title ("▣ …"), and its agent answers.
/// A second question is answered in its box: "Gönder" stays off while the answer is empty or
/// over 4000 (its white space around it not counted, as it is sent trimmed), and ⌘↵ sends it; a
/// third, 4000 with white space around it, ⌘↵ sends too. The item's log has the three answers, no
/// more. A picture goes to `FAUSTIAN_LOOK_DIR` when it is set (`pending-question.png`).
#[test]
fn bekleyenler_answers_a_work_items_question_and_the_answer_goes_to_its_agent() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let item = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        item.replace("draft: true\n", "")
            .replace("status: todo", "status: running"),
    )
    .unwrap();
    let log = s.work().join(".faustian/project/items/h7j8k9.log.jsonl");
    let answers = || {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains("\"kind\":\"answer\""))
            .count()
    };
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    let open = if cfg!(target_os = "macos") {
        "cmd-i"
    } else {
        "ctrl-i"
    };
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let chat = open_chat(&r)?;
        send(&r, "first")?;
        drawn(&r, "echo: first")?;
        // The item's agent works in this chat and asked (as `item.start` and `ITEM: ask` write it).
        let ask = |text: &str| {
            let mut rt: Value =
                serde_json::from_str(&std::fs::read_to_string(&runtime).unwrap()).unwrap();
            rt["items"]["h7j8k9"] = json!({"machine": "local", "account": "", "worktree": "",
                "base": "", "chats": [{"sessionId": "", "account": "", "nickname": "Eski ad",
                "role": "worker", "started": 1, "ended": null, "chat": chat}],
                "question": {"text": text, "by": chat, "at": 1_700_000_000_000u64},
                "queued": false, "auto": false});
            std::fs::write(&runtime, rt.to_string()).unwrap();
        };
        ask("Hangi dosyayı okusun?\nİkisi de olur mu?");

        let shell = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let wait = |selector: &str, text: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
            )
            .map_err(|e| format!("{selector} with {text:?}: {e}"))
        };
        const ROW: &str = "#root .ajan.fa-wqpage .fa-wq-lb .fa-wq-it";
        const CARD: &str = "#root .fa-wq .fa-wq-card";
        let gone = || -> Result<(), String> {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            let mut rows = Value::Null;
            while std::time::Instant::now() < until {
                rows = shell(&format!(
                    "return [...document.querySelectorAll('{ROW} .sub')].map(s => s.textContent);"
                ))?;
                if rows == json!(["▣ Write the status"]) {
                    return Ok(());
                }
                r.call(
                    "island.wait_for",
                    json!({"island": "shell", "selector": "#root .fa-wq", "timeout_ms": 20000}),
                )?;
            }
            Err(format!("the rows left: {rows}"))
        };
        r.call("key", json!({"keys": open}))?;
        wait(ROW, "Bir soru soruyor")?;
        // Its chat is open: "Sohbeti aç" opens it.
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .fa-wq [data-k=\"open\"]:not(:disabled)",
                "timeout_ms": 20000}),
        )
        .map_err(|e| {
            let seen = shell(
                "return [...document.querySelectorAll('#root .fa-wq [data-k]')].map(b => [b.dataset.k, b.disabled, b.textContent]);",
            );
            format!("the chat's button: {e}; {seen:?}")
        })?;
        let seen = shell(&format!(
            "const t = (s) => {{ const e = document.querySelector(s); return e ? e.textContent : null; }}; \
             const b = (k) => {{ const e = document.querySelector(`{CARD} [data-k=\"${{k}}\"]`); return e ? [e.textContent, e.disabled] : null; }}; \
             return {{ sub: t('{ROW} .sub'), what: t('{CARD} .fa-wq-what'), why: t('{CARD} .fa-wq-why'), \
               q: t('{CARD} .fa-wq-q'), qp: document.querySelector('{CARD} .fa-wq-q').tagName, \
               y: b('y'), n: b('n'), send: b('send'), box: document.querySelector('{CARD} textarea').placeholder, \
               count: t('#root .ajan .fa-place[data-route=\"pending\"] .fa-count'), \
               open: document.querySelector('#root .fa-wq [data-k=\"open\"]').disabled, \
               who: t('#root .fa-wq-who h2') }};"
        ))?;
        assert_eq!(
            seen,
            json!({"sub": "Sohbet 1 · ▣ Read only: list, overview, item", "open": false,
                "who": "Sohbet 1",
                "what": "Bir soru soruyor", "why": "▣ Read only: list, overview, item",
                "q": "Hangi dosyayı okusun?\nİkisi de olur mu?", "qp": "P",
                "y": ["EvetY", false], "n": ["HayırN", false],
                "send": [if cfg!(target_os = "macos") { "Gönder⌘↵" } else { "GönderCtrl↵" }, true],
                "box": "Cevap yaz…", "count": "2"}),
            "{seen}"
        );
        if let Some(l) = look.as_ref() {
            std::fs::create_dir_all(l).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": l.join("pending-question.png"), "timeout_ms": 20000}),
            )?;
        }

        // Y on the list: "Evet". The row goes; the item's chat gets it under the item's title.
        let after = r.seq()?;
        shell(
            "const lb = document.querySelector('#root .fa-wq .fa-wq-lb'); lb.focus(); \
             lb.dispatchEvent(new KeyboardEvent('keydown', { key: 'y', bubbles: true, cancelable: true })); \
             return true;",
        )?;
        let call = r.event("chat_call", after)?;
        assert_eq!(
            (&call["method"], &call["chat"], &call["error"]),
            (&json!("item.answer"), &json!(chat), &Value::Null),
            "{call}"
        );
        // Its row went; the fixture's own question ("Which branch?", m0n1p2) is left.
        gone()?;
        go_to(&r, "chat")?;
        drawn(&r, "echo: Evet")?;
        drawn(&r, "▣ Read only: list, overview, item")?;
        assert_eq!(answers(), 1);

        // A second question, answered in its box: not empty, not over 4000; ⌘↵ sends it.
        ask("Testi de yazsın mı?");
        r.call("key", json!({"keys": open}))?;
        // The picked one stays the fixture's; this one is picked from the list.
        wait(ROW, "▣ Read only: list, overview, item")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#fa-wq-q_fixt01_h7j8k9"}),
        )?;
        wait(&format!("{CARD} .fa-wq-q"), "Testi de yazsın mı?")?;
        let send_off = |value: &str| {
            shell(&format!(
                "const t = document.querySelector('{CARD} textarea'); t.value = {value}; \
                 t.dispatchEvent(new Event('input', {{ bubbles: true }})); \
                 return [document.querySelector('{CARD} [data-k=\"send\"]').disabled, \
                   (document.querySelector('{CARD} .fa-wq-long') || {{}}).textContent || ''];"
            ))
        };
        assert_eq!(send_off("'   '")?, json!([true, ""]), "empty");
        assert_eq!(
            send_off("'x'.repeat(4001)")?,
            json!([true, "En çok 4000 karakter"]),
            "too long"
        );
        // Its own white space around it is not counted: it is sent trimmed.
        assert_eq!(
            send_off("'x'.repeat(4000) + '   '")?,
            json!([false, ""]),
            "4000 and spaces"
        );
        assert_eq!(
            send_off("'x'.repeat(4001)")?,
            json!([true, "En çok 4000 karakter"]),
            "too long again"
        );
        // ⌘↵ with it too long sends nothing (the pane would not either).
        shell(&format!(
            "document.querySelector('{CARD} textarea').dispatchEvent(new KeyboardEvent('keydown', \
               {{ key: 'Enter', metaKey: true, ctrlKey: true, bubbles: true, cancelable: true }})); return true;"
        ))?;
        assert_eq!(send_off("'  Evet, testiyle.  '")?, json!([false, ""]));
        let after = r.seq()?;
        shell(&format!(
            "document.querySelector('{CARD} textarea').dispatchEvent(new KeyboardEvent('keydown', \
               {{ key: 'Enter', metaKey: true, ctrlKey: true, bubbles: true, cancelable: true }})); return true;"
        ))?;
        let call = r.event("chat_call", after)?;
        assert_eq!(
            (&call["method"], &call["error"]),
            (&json!("item.answer"), &Value::Null),
            "{call}"
        );
        // Its row went; the fixture's own question ("Which branch?", m0n1p2) is left.
        gone()?;
        go_to(&r, "chat")?;
        drawn(&r, "echo: Evet, testiyle.")?;
        assert_eq!(answers(), 2, "the two answers, no more");
        let text = drawn(&r, "echo: Evet, testiyle.")?;
        assert!(!text.contains("xxxx"), "the long one was not sent");

        // A third: 4000 with white space around it, ⌘↵ sends it (the pane sends it trimmed).
        ask("Uzun yazsın mı?");
        r.call("key", json!({"keys": open}))?;
        wait(ROW, "▣ Read only: list, overview, item")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#fa-wq-q_fixt01_h7j8k9"}),
        )?;
        wait(&format!("{CARD} .fa-wq-q"), "Uzun yazsın mı?")?;
        assert_eq!(
            send_off("'  ' + 'y'.repeat(4000) + '  \\n'")?,
            json!([false, ""]),
            "4000 and white space"
        );
        let after = r.seq()?;
        shell(&format!(
            "document.querySelector('{CARD} textarea').dispatchEvent(new KeyboardEvent('keydown', \
               {{ key: 'Enter', metaKey: true, ctrlKey: true, bubbles: true, cancelable: true }})); return true;"
        ))?;
        let call = r.event("chat_call", after)?;
        assert_eq!(
            (&call["method"], &call["error"]),
            (&json!("item.answer"), &Value::Null),
            "{call}"
        );
        gone()?;
        assert_eq!(answers(), 3, "the three answers, no more");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// A reviewer agent's verdict, its reply's closing `ITEM: verdict: reopen: …` line (dvvkc0's
/// `review.submit`), against the real hub: its own chat says "İnceleme uygulandı: Geri
/// gönderildi." (v2's words), the item goes back, and the comment is in the worker's chat as
/// Faustian's message, labelled "Review → <the worker's nickname>", which its agent answers. The
/// item's log keeps the review, applied.
#[test]
fn the_review_verdict_of_an_items_reviewer_reopens_it_and_its_comment_goes_to_the_worker() {
    let s = Scratch::new();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../faustiand/tests/fixtures/projects");
    common::copy_tree(&fixture.join("repo"), &s.work());
    common::copy_tree(&fixture.join("home"), &s.user());
    let work = std::fs::canonicalize(s.work()).unwrap();
    let runtime = s.user().join(".faustian/projects/fixt01/runtime.json");
    let text = std::fs::read_to_string(&runtime).unwrap();
    std::fs::write(
        &runtime,
        text.replace("@REPO@", &work.to_string_lossy().replace('\\', "\\\\")),
    )
    .unwrap();
    let file = s.work().join(".faustian/project/items/h7j8k9.md");
    let item = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        item.replace("draft: true\n", "")
            .replace("status: todo", "status: toReview"),
    )
    .unwrap();
    let status = || {
        std::fs::read_to_string(&file)
            .unwrap_or_default()
            .lines()
            .find_map(|l| l.strip_prefix("status: ").map(str::to_string))
    };
    let log = s.work().join(".faustian/project/items/h7j8k9.log.jsonl");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        let worker = open_chat(&r)?;
        send(&r, "first")?;
        drawn(&r, "echo: first")?;
        let reviewer = open_chat(&r)?;
        // The item's worker and its reviewer, who may accept or reopen it (as `item.start` and
        // `review.start` write them).
        let mut rt: Value =
            serde_json::from_str(&std::fs::read_to_string(&runtime).unwrap()).unwrap();
        rt["items"]["h7j8k9"] = json!({"machine": "local", "account": "", "worktree": "",
            "base": "", "chats": [
                {"sessionId": "", "account": "", "nickname": "Yapan", "role": "worker",
                 "started": 1, "ended": null, "chat": worker},
                {"sessionId": "", "account": "", "nickname": "Bakan", "role": "reviewer",
                 "started": 2, "ended": null, "chat": reviewer, "mayAccept": true}],
            "question": null, "queued": false, "auto": false});
        std::fs::write(&runtime, rt.to_string()).unwrap();

        // The reviewer's reply ends with its verdict.
        send(
            &r,
            "Bak.\nITEM: verdict: reopen: Hata alanın altında görünsün.",
        )?;
        drawn(&r, "İnceleme uygulandı: Geri gönderildi.")?;

        // The worker's chat has the comment under its label, and its agent's answer.
        go_to(&r, "chat")?;
        let after = r.seq()?;
        let clicked = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const t = [...document.querySelectorAll('#root .ajan .list .it')] \
                .find((x) => x.querySelector('.nm').textContent === 'Sohbet 1'); \
              if (!t) return 'none'; t.click(); return 'clicked';"}),
        )?;
        assert_eq!(clicked, "clicked");
        let shown = r.event("chat_ready", after)?;
        assert_eq!(shown["chat"].as_str(), Some(worker.as_str()), "{shown}");
        drawn(&r, "Review → Yapan")?;
        drawn(&r, "echo: Hata alanın altında görünsün.")?;
        // Taken up by its worker: running again once its turn is over (each look a call to the
        // page, no fixed wait).
        let until = Instant::now() + Duration::from_secs(20);
        while status().as_deref() != Some("running") && Instant::now() < until {
            r.call("island.eval", json!({"js": "return true;"}))?;
        }
        Ok(())
    })();
    r.end(steps, "quit");
    assert_eq!(status().as_deref(), Some("running"));
    let said: Vec<Value> = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let review = said.iter().rfind(|e| e["kind"] == "review").unwrap();
    assert_eq!(
        (&review["verdict"], &review["comment"], &review["applied"]),
        (
            &json!("reopen"),
            &json!("Hata alanın altında görünsün."),
            &json!(true)
        )
    );
    let kinds: Vec<&str> = said.iter().filter_map(|e| e["kind"].as_str()).collect();
    assert!(
        kinds.ends_with(&["review", "status", "status"]),
        "{kinds:?}"
    );
}

/// F-PERM (UI-1.21): a permission question is in its chat as a card and in Bekleyenler (⌘I) at
/// once, and answering it in either one closes the other. ⌘I opens Bekleyenler with the keyboard
/// on its list, the question there in design/'s words ("Dosya yazmak istiyor") with its chat,
/// what it would do and its answers; Y answers it (allow once): the row goes, and back in the
/// chat its card is answered and the agent goes on. Then a second question, answered on its
/// card in the chat: the rail's count beside "Bekleyenler" goes, and Bekleyenler says nothing
/// waits ("Her şey yolunda").
///
/// With `FAUSTIAN_LOOK_DIR` set, the shell page with the question in Bekleyenler and after it
/// was answered are saved there (`pending-0-before.png`, `pending-1-after.png`).
#[test]
fn an_answer_in_bekleyenler_closes_the_chats_card_and_one_on_the_card_takes_its_row_away() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR").map(std::path::PathBuf::from);
    let open = if cfg!(target_os = "macos") {
        "cmd-i"
    } else {
        "ctrl-i"
    };
    let shell = |js: &str| -> Result<Value, String> {
        let v = r.call("island.eval", json!({"island": "shell", "js": js}))?;
        serde_json::from_str(v.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {v}"))
    };
    let picture = |name: &str| -> Result<(), String> {
        if let Some(l) = look.as_ref() {
            std::fs::create_dir_all(l).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": l.join(name), "timeout_ms": 20000}),
            )?;
        }
        Ok(())
    };
    const ALLOW: &str = "button[data-act=\"decide\"].pri";
    const ROW: &str = "#root .ajan.fa-wqpage .fa-wq-lb .fa-wq-it";
    let steps = (|| {
        let chat = open_chat(&r)?;
        send(&r, "permission one")?;
        r.call(
            "island.wait_for",
            json!({"selector": ALLOW, "timeout_ms": 20000}),
        )?;
        // The rail counts it beside "Bekleyenler".
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-place[data-route=\"pending\"] .fa-count",
                "text": "1", "timeout_ms": 20000}),
        )?;

        // ⌘I: Bekleyenler, its list with the keyboard, the question in it.
        let after = r.seq()?;
        r.call("key", json!({"keys": open}))?;
        r.event("pending_asked", after)?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ROW, "text": "Dosya yazmak istiyor", "timeout_ms": 20000}),
        )?;
        let mut seen = Value::Null;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < until {
            seen = shell(
                "const lb = document.querySelector('#root .fa-wq .fa-wq-lb'); \
                 const row = lb.querySelector('[role=option]'); \
                 const btn = (k) => { const b = document.querySelector(`#root .fa-wq [data-k=\"${k}\"]`); return b ? [b.textContent, b.disabled, b.title] : null; }; \
                 return JSON.stringify({ focus: document.activeElement === lb, rows: lb.querySelectorAll('[role=option]').length, \
                   active: lb.getAttribute('aria-activedescendant') === row.id, selected: row.getAttribute('aria-selected'), \
                   sub: row.querySelector('.sub').textContent, who: document.querySelector('#root .fa-wq-who h2').textContent, \
                   cmd: (document.querySelector('#root .fa-wq-cmd') || {}).textContent || null, \
                   y: btn('y'), a: btn('a'), n: btn('n'), s: btn('s'), \
                   place: document.querySelector('#root .ajan .fa-place[data-route=\"pending\"]').getAttribute('aria-current') });",
            )?;
            if seen["focus"] == true {
                break;
            }
        }
        assert_eq!(
            (
                &seen["focus"],
                &seen["rows"],
                &seen["active"],
                &seen["selected"]
            ),
            (&json!(true), &json!(1), &json!(true), &json!("true")),
            "{seen}"
        );
        assert_eq!(seen["place"], "page", "{seen}");
        assert_eq!(seen["cmd"], "/tmp/stub-file", "{seen}");
        assert!(
            seen["sub"]
                .as_str()
                .is_some_and(|t| t.ends_with(" · /tmp/stub-file"))
                && seen["who"].as_str().is_some_and(|t| !t.is_empty()),
            "{seen}"
        );
        assert_eq!(seen["y"], json!(["Bir kez izin verY", false, ""]), "{seen}");
        assert_eq!(seen["n"], json!(["ReddetN", false, ""]), "{seen}");
        for off in ["a", "s"] {
            assert_eq!(seen[off][1], true, "the hub takes it not yet: {seen}");
            assert!(
                seen[off][2].as_str().is_some_and(|t| !t.is_empty()),
                "{seen}"
            );
        }
        picture("pending-0-before.png")?;

        // Y on the list: allowed once. The row goes; nothing waits.
        let after = r.seq()?;
        shell(
            "const lb = document.querySelector('#root .fa-wq .fa-wq-lb'); \
             lb.dispatchEvent(new KeyboardEvent('keydown', { key: 'y', bubbles: true, cancelable: true })); \
             return 'true';",
        )?;
        let call = r.event("chat_call", after)?;
        assert_eq!(
            (&call["method"], &call["chat"], &call["error"]),
            (&json!("permission.answer"), &json!(chat), &Value::Null),
            "{call}"
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .fa-wq .fa-wq-none", "timeout_ms": 20000}),
        )?;
        picture("pending-1-after.png")?;
        // Back in the chat (Escape, as from the other places): its card is answered, the agent
        // went on.
        shell(
            "document.querySelector('#root .fa-wq').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); \
             return 'true';",
        )?;
        drawn(&r, "echo: permission one (allowed)")?;
        let left = r.call("island.query", json!({"selector": ALLOW}))?;
        assert_eq!(
            left.as_array().map(Vec::len),
            Some(0),
            "the card is answered: {left}"
        );

        // A second question, answered on its card: the rail's count goes, and Bekleyenler is
        // empty.
        send(&r, "permission two")?;
        r.call(
            "island.wait_for",
            json!({"selector": ALLOW, "timeout_ms": 20000}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-place[data-route=\"pending\"] .fa-count",
                "text": "1", "timeout_ms": 20000}),
        )?;
        r.call("island.click", json!({"selector": ALLOW}))?;
        drawn(&r, "echo: permission two (allowed)")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .fa-place[data-route=\"pending\"]:not(:has(.fa-count))",
                "timeout_ms": 20000}),
        )?;
        r.call("key", json!({"keys": open}))?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .fa-wq .fa-wq-none", "text": "Her şey yolunda",
                "timeout_ms": 20000}),
        )?;
        Ok(())
    })();
    r.end(steps, "quit");
}

/// `name` (`list_chats`, say) called through the command a client keeps (`R/bin/faustian-mcp`,
/// which runs this app's `mcp`), with `token`: the call's MCP result. Its failure says no token.
fn through_command(home: &std::path::Path, token: &str, name: &str) -> Result<Value, String> {
    use std::io::Write as _;
    let command = home.join("bin").join(if cfg!(windows) {
        "faustian-mcp.cmd"
    } else {
        "faustian-mcp"
    });
    let mut child = Command::new(&command)
        .env("FAUSTIAN_MCP_TOKEN", token)
        .env_remove("FAUSTIAN_TEAM_TOKEN")
        .env_remove("FAUSTIAN_TEAM_ADDRESS")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{}: {e}", command.display()))?;
    {
        let mut input = child.stdin.take().ok_or("no stdin")?;
        for line in [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": {"protocolVersion": "2025-06-18"}}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": {"name": name, "arguments": {}}}),
        ] {
            writeln!(input, "{line}").map_err(|e| e.to_string())?;
        }
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let last = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["id"] == 2)
        .ok_or("no answer to the call")?;
    Ok(last["result"].clone())
}

/// The chat head's MCP panel (98k3ly, mcp.js) with the app as its own hub: the shown chat's
/// "MCP N" chip opens it; a server that goes only to the chats it is given to says it is not
/// given to this one, and its switch gives it. The agent is at rest, so it takes its session up
/// again at once with it (the panel says so, then has it running and the chip one more); the
/// draft typed in the chat's box is still there after, and the conversation too. An agent that
/// cannot take up its session again (the stand-in in a `cannot-load` folder) has a panel that
/// says it cannot be changed in that chat, its switches off. Pictures go to `FAUSTIAN_LOOK_DIR`
/// when it is set.
#[test]
fn the_chats_mcp_panel_gives_a_server_and_the_draft_stays_through_the_restart() {
    let s = Scratch::new();
    // A server added in Faustian, given only to the chats it is given to (its command is this
    // test's own program: found, never run by the stand-in agent).
    let program = std::env::current_exe().unwrap().display().to_string();
    std::fs::create_dir_all(s.home()).unwrap();
    std::fs::write(
        s.home().join("mcp.json"),
        json!({"servers": [{"name": "notlar", "type": "stdio", "command": program}],
            "choices": {"faustian::notlar": {"onlyChats": true}}})
        .to_string(),
    )
    .unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let steps = (|| {
        let wait = |selector: &str, what: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let panel = r
                    .call("island.eval", json!({"island": "shell", "js": "const p = document.querySelector('.fa-mcp-panel'); return p ? p.innerText : null;"}))
                    .unwrap_or_default();
                format!("{what}: {selector}: {e}; the panel: {panel}")
            })
        };
        let eval = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let look = |name: &str| -> Result<(), String> {
            if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
                let dir = std::path::PathBuf::from(dir);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                r.call(
                    "island.snapshot",
                    json!({"island": "shell", "path": dir.join(name)}),
                )?;
            }
            Ok(())
        };
        let row = "li[data-server=\"faustian::notlar\"]";
        chat(&r, "merhaba")?;
        wait("#root .ajan .chead .fa-mcp", "the chip")?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-mcp", "text": "MCP 1",
                "timeout_ms": 20000}),
        )?;
        let draft = "taslak kalsın ğüşiöç";
        let typed = r.call("island.type", json!({"selector": "#input", "text": draft}))?;
        assert_eq!(typed["value"], draft);

        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-mcp"}),
        )?;
        wait(
            &format!(
                ".fa-mcp-panel {row} [data-k=\"mcp-on:faustian::notlar\"][aria-checked=\"false\"]"
            ),
            "not given yet",
        )?;
        assert_eq!(
            eval(&format!(
                "return document.querySelector('.fa-mcp-panel {row} .fa-mcp-meta').textContent;"
            ))?,
            "Yalnız izin verilen sohbetlere · bu sohbete verilmedi"
        );
        look("mcp-panel.png")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!(".fa-mcp-panel {row} [data-k=\"mcp-on:faustian::notlar\"]")}),
        )?;
        // At rest: it goes now; the agent takes its session up again with it, running.
        wait(".fa-mcp-panel .fa-mcp-band.ok", "applies now")?;
        assert_eq!(
            eval("return document.querySelector('.fa-mcp-panel .fa-mcp-band.ok').textContent;")?,
            "Ajan oturumunu kaldığı yerden yeniden açıyor. Yazdığın taslak kalır."
        );
        wait(
            &format!(".fa-mcp-panel {row} .fa-mcp-st.on"),
            "running after the restart",
        )?;
        wait(
            &format!(".fa-mcp-panel {row} [aria-checked=\"true\"]"),
            "given",
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-mcp", "text": "MCP 2",
                "timeout_ms": 20000}),
        )?;
        look("mcp-panel-given.png")?;
        // The draft and the conversation are where they were.
        let input = r.call("island.query", json!({"selector": "#input"}))?;
        assert_eq!(
            input[0]["value"], draft,
            "the draft is gone after the restart"
        );
        drawn(&r, "echo: merhaba")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": ".fa-mcp-panel [data-k=\"mcp-close\"]"}),
        )?;
        wait("body:not(:has(.fa-mcp-panel))", "closed")?;

        // An agent that cannot take up its session again: the panel says so, its switches off.
        let account = r.event("hub_ready", 0)?["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let hub = s.client(&rt);
        let folder = s.dir.path().join("cannot-load");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let started = rt
            .block_on(hub.call_raw(
                "agent.start",
                json!({"account": account, "folder": folder.display().to_string(),
                    "prompt": "merhaba"}),
            ))
            .map_err(|e| format!("agent.start: {e}"))?;
        let locked = started["chat"].as_str().unwrap_or_default().to_string();
        hub_page_until(&rt, &hub, &locked, |p| p["meta"]["state"] == "idle")?;
        let mark = r.seq()?;
        eval(&format!(
            "window.faustianShell.post({{type: 'areaMsg', area: 'ajanlar', \
               msg: {{op: 'show', chat: {}}}}}); return true;",
            json!(locked)
        ))?;
        let shown = r.event("chat_ready", mark)?;
        assert_eq!(shown["chat"], json!(locked), "{shown}");
        wait("#root .ajan .chead .fa-mcp", "the locked chat's chip")?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-mcp"}),
        )?;
        wait(".fa-mcp-panel .fa-mcp-band.halt", "cannot be changed")?;
        assert!(
            eval("return document.querySelector('.fa-mcp-panel .fa-mcp-band.halt').textContent;")?
                .as_str()
                .is_some_and(|t| t.starts_with("Bu sohbette değiştirilemez.")),
        );
        assert_eq!(
            eval(
                "return [...document.querySelectorAll('.fa-mcp-panel .fa-mcp-sw')].every((b) => b.disabled);"
            )?,
            true,
            "a switch can be used"
        );
        look("mcp-panel-locked.png")?;
        rt.block_on(hub.close());
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings' "MCP sunucuları" (98k3ly) with the app as its own hub: "Sunucu ekle" adds a
/// server with a variable whose value is typed in a password field; saved, the field is empty
/// and the value is nowhere on the page nor in the pane's state (only in the hub's file). The
/// row's choice gives it only to the chats it is given to ("Yalnız izin verdiklerim", with the
/// note that the v2 window does not know it; the hub's file says so), then turns it off, the
/// row opens with its variable's name, "Klasörde göster" is
/// asked of the window (not carried out under the driver: no Finder window in a test), and
/// "Kaldır", asked on the app's own card, takes it away. Pictures go to `FAUSTIAN_LOOK_DIR`
/// when it is set.
#[test]
fn the_settings_add_turn_off_and_remove_an_mcp_server_whose_value_is_never_shown() {
    const VALUE: &str = "typed-value-of-this-test-0b4c";
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        let wait = |selector: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let page = r
                    .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-sx'); return f ? [...f.querySelectorAll('[class]')].map(e => e.className).slice(0, 60).join(' ') : document.querySelector('#root').className;"}))
                    .unwrap_or_default();
                format!("{selector}: {e}; the classes: {page}")
            })
        };
        let click = |selector: &str| {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": selector}),
            )
        };
        let eval = |js: &str| r.call("island.eval", json!({"island": "shell", "js": js}));
        let look = |name: &str| -> Result<(), String> {
            if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
                let dir = std::path::PathBuf::from(dir);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                r.call(
                    "island.snapshot",
                    json!({"island": "shell", "path": dir.join(name)}),
                )?;
            }
            Ok(())
        };
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        wait("#root .fa-sx-nav .fa-sx-sect[aria-current=\"page\"]")?;
        look("settings-open.png")?;
        wait("#root .fa-sx [data-k=\"section:servers\"]")?;
        // Its place in the nav: above "MCP istemcileri".
        let nav = eval(
            "return [...document.querySelectorAll('#root .fa-sx-nav .fa-sx-sect')].map(b => b.dataset.k);",
        )?;
        assert_eq!(
            nav,
            json!([
                "section:appearance",
                "section:agents",
                "section:servers",
                "section:mcp"
            ])
        );
        click("#root .fa-sx [data-k=\"section:servers\"]")?;
        wait("#root .fa-sx-servers li[data-server=\"builtin::faustian\"]")?;

        // Added: the value typed in a password field, gone from it once saved.
        click("#root .fa-sx-servers [data-k=\"srv-add\"]")?;
        wait("#fa-sx-srv-name")?;
        for (field, text) in [
            ("#fa-sx-srv-name", "notlar"),
            ("#fa-sx-srv-command", "notlar-mcp --dizin notlar"),
            ("#fa-sx-srv-pn-0", "NOTLAR_ANAHTARI"),
            ("#fa-sx-srv-pv-0", VALUE),
        ] {
            r.call(
                "island.type",
                json!({"island": "shell", "selector": field, "text": text}),
            )?;
        }
        assert_eq!(
            eval(
                "return [document.querySelector('#fa-sx-srv-pv-0').type, document.querySelector('#fa-sx-srv-how').textContent];"
            )?,
            json!(["password", "Nasıl ulaşılır"])
        );
        look("settings-mcp-servers-add.png")?;
        click("#root .fa-sx-sform [data-k=\"srv-save\"]")?;
        let emptied = eval(
            "return [...document.querySelectorAll('#root input[type=password]')].map(i => i.value);",
        )?;
        assert!(
            emptied
                .as_array()
                .is_some_and(|l| l.iter().all(|v| v == "")),
            "the value fields are empty once saved: {}",
            emptied.as_array().map_or(0, Vec::len)
        );
        wait("#root .fa-sx-servers li[data-server=\"faustian::notlar\"]")?;
        let said = eval(
            "const p = document.querySelector('#root .fa-sx-servers .fa-sx-said'); return p ? p.textContent : null;",
        )?;
        assert_eq!(said, "notlar eklendi.");
        assert_eq!(
            eval("return !!document.querySelector('#root .fa-sx-sform');")?,
            false,
            "the form closes once added"
        );
        let anywhere = format!(
            "const v = {}; const inputs = [...document.querySelectorAll('input')].some(i => i.value.includes(v)); \
             return {{ dom: document.documentElement.outerHTML.includes(v) || document.body.innerText.includes(v), \
               inputs, state: JSON.stringify(window.__lastState || null).includes(v) }};",
            json!(VALUE)
        );
        assert_eq!(
            eval(&anywhere)?,
            json!({"dom": false, "inputs": false, "state": false}),
            "the value is not on the page nor in the pane's state"
        );
        let kept = std::fs::read_to_string(s.home().join("mcp.json")).map_err(|e| e.to_string())?;
        assert!(kept.contains(VALUE), "the hub keeps the value in its file");

        // Only to the chats it is given to: the note says the v2 window does not know it.
        click("#root [data-k=\"srv-mode:faustian::notlar:only\"]")?;
        wait(
            "#root [data-k=\"srv-mode:faustian::notlar:only\"][aria-checked=\"true\"]:not(:disabled)",
        )?;
        let note = eval(
            "const p = document.querySelector('#root li[data-server=\"faustian::notlar\"] .fa-sx-snote'); return p ? p.textContent : null;",
        )?;
        assert!(
            note.as_str()
                .is_some_and(|t| t.starts_with("v2 penceresi bu ayarı bilmez")),
            "{note}"
        );
        let kept = std::fs::read_to_string(s.home().join("mcp.json")).map_err(|e| e.to_string())?;
        let kept: Value = serde_json::from_str(&kept).map_err(|e| e.to_string())?;
        assert_eq!(
            kept["choices"]["faustian::notlar"]["onlyChats"],
            json!(true),
            "the hub's file keeps it"
        );
        look("settings-mcp-servers-only.png")?;
        // Off: the choice, as the hub kept it.
        click("#root [data-k=\"srv-mode:faustian::notlar:off\"]")?;
        wait(
            "#root [data-k=\"srv-mode:faustian::notlar:off\"][aria-checked=\"true\"]:not(:disabled)",
        )?;
        assert_eq!(
            eval(
                "return !!document.querySelector('#root li[data-server=\"faustian::notlar\"] .fa-sx-snote');"
            )?,
            false,
            "the note goes with the choice"
        );

        // Opened: where it is from and its variable's name, never its value.
        click("#root [data-k=\"srv-open:faustian::notlar\"]")?;
        wait("#root li[data-server=\"faustian::notlar\"] .fa-sx-sdet")?;
        let detail = eval(
            "const b = document.querySelector('#root [data-k=\"srv-open:faustian::notlar\"]'); \
             const d = document.getElementById(b.getAttribute('aria-controls')); \
             return { open: b.getAttribute('aria-expanded'), text: d ? d.textContent : null };",
        )?;
        assert_eq!(detail["open"], "true");
        let text = detail["text"].as_str().unwrap_or_default();
        assert!(
            text.contains("NOTLAR_ANAHTARI") && text.contains("mcp.json") && !text.contains(VALUE),
            "{text}"
        );
        look("settings-mcp-servers-open.png")?;

        // "Klasörde göster": the window is asked for the file; under the driver it opens nothing.
        let after = r.seq()?;
        click("#root [data-k=\"srv-show:faustian::notlar\"]")?;
        let shown = r.event("show_in_folder", after)?;
        assert_eq!(shown["opened"], false, "{shown}");
        assert!(
            shown["file"]
                .as_str()
                .is_some_and(|f| f.ends_with("mcp.json")),
            "{shown}"
        );

        // "Kaldır": asked on the app's card; yes, and it is gone.
        click("#root [data-k=\"srv-remove:faustian::notlar\"]")?;
        wait("body > .st-scrim .st-dialog[role=alertdialog]")?;
        let card = eval(
            "const q = document.querySelector('.st-dialog'); return { name: q.getAttribute('aria-label'), \
               modal: q.getAttribute('aria-modal'), on: document.activeElement.textContent };",
        )?;
        assert_eq!(
            card,
            json!({"name": "notlar kaldırılsın mı?", "modal": "true", "on": "Vazgeç"})
        );
        look("settings-mcp-servers-remove.png")?;
        click(".st-dialog .btn.danger")?;
        wait("#root .fa-sx-servers:not(:has(li[data-server=\"faustian::notlar\"])) .fa-sx-said")?;
        let said =
            eval("return document.querySelector('#root .fa-sx-servers .fa-sx-said').textContent;")?;
        assert_eq!(said, "notlar kaldırıldı.");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The settings' "MCP istemcileri" with the app as its own hub: "İstemci bağla" connects a client
/// (`mcpClients.add`) and shows the settings to paste, its token in them this once, the command
/// in them the one the hub wrote; through that command the token reads the chats. "Tamam" and
/// the token is not on the page any more; its "MCP sunucularını değiştirme" (98k3ly) is off, says
/// that turning it on loosens things, and ticked the hub keeps it; "Kaldır", asked once more, and
/// the token opens nothing.
/// No "Kopyala" is clicked (it would write to the computer's clipboard). A picture goes to
/// `FAUSTIAN_LOOK_DIR` when it is set.
#[test]
fn the_settings_connect_an_mcp_client_whose_token_works_until_it_is_removed() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = (|| {
        r.event("hub_ready", 0)?;
        open_chat(&r)?;
        // A failure says where the page is, never what it shows (a token may be on it).
        let wait = |selector: &str| {
            r.call(
                "island.wait_for",
                json!({"island": "shell", "selector": selector, "timeout_ms": 20000}),
            )
            .map_err(|e| {
                let page = r
                    .call("island.eval", json!({"island": "shell", "js": "const f = document.querySelector('#root .fa-sx'); return f ? [...f.querySelectorAll('[class]')].map(e => e.className).slice(0, 60).join(' ') : document.querySelector('#root').className;"}))
                    .unwrap_or_default();
                format!("{selector}: {e}; the classes: {page}")
            })
        };
        let click = |selector: &str| {
            r.call(
                "island.click",
                json!({"island": "shell", "selector": selector}),
            )
        };
        r.call("menu.run", json!({"name": "Ayarlar…"}))?;
        wait("#root .fa-sx [data-k=\"section:mcp\"]")?;
        click("#root .fa-sx [data-k=\"section:mcp\"]")?;
        wait("#root .fa-sx-mcp .fa-sx-none")?;
        click("#root .fa-sx-mcp .fa-sx-connect")?;
        wait("#fa-sx-client-name")?;
        r.call(
            "island.type",
            json!({"island": "shell", "selector": "#fa-sx-client-name", "text": "Desk"}),
        )?;
        // v2's defaults are ticked: reading and messaging.
        let ticked = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return [...document.querySelectorAll('#root .fa-sx-form input[type=checkbox]')].filter(b => b.checked).map(b => b.dataset.grant);"}),
        )?;
        assert_eq!(ticked, json!(["read", "message"]), "{ticked}");
        click("#root .fa-sx-form .fa-sx-go:not(:disabled)")?;
        wait("#root .fa-sx-mcp .fa-sx-made .fa-sx-cmd")?;
        let shown = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const m = document.querySelector('#root .fa-sx-made'); return {title: m.querySelector('h3').textContent, once: m.querySelector('.fa-sx-once').textContent, heads: [...m.querySelectorAll('.fa-sx-snip-h .ell')].map(e => e.textContent), copies: m.querySelectorAll('.fa-sx-snip-h button.copy').length, texts: [...m.querySelectorAll('.fa-sx-cmd')].map(e => e.textContent)};"}),
        )?;
        assert_eq!(shown["title"], "Desk bağlandı");
        assert!(
            shown["once"]
                .as_str()
                .is_some_and(|t| t.contains("bir daha gösterilmeyecek")),
            "said once: {}",
            shown["once"]
        );
        assert_eq!(shown["copies"], 4, "each with Kopyala");
        assert_eq!(
            shown["heads"][0],
            "Claude Desktop: claude_desktop_config.json"
        );
        let desktop: Value = serde_json::from_str(shown["texts"][0].as_str().unwrap_or(""))
            .map_err(|e| format!("the Claude Desktop settings are not JSON: {e}"))?;
        let server = &desktop["mcpServers"]["faustian"];
        let command = s.home().join("bin").join(if cfg!(windows) {
            "faustian-mcp.cmd"
        } else {
            "faustian-mcp"
        });
        if cfg!(windows) {
            assert_eq!(server["command"], "cmd");
            assert_eq!(server["args"], json!(["/c", command.to_string_lossy()]));
        } else {
            assert_eq!(server["command"], json!(command.to_string_lossy()));
        }
        let token = server["env"]["FAUSTIAN_MCP_TOKEN"]
            .as_str()
            .filter(|t| t.starts_with("fmcp_"))
            .ok_or("no token in the Claude Desktop settings")?
            .to_string();
        let texts = shown["texts"].to_string();
        assert!(
            texts.contains(&format!(
                "claude mcp add faustian -e FAUSTIAN_MCP_TOKEN={token} -- "
            )),
            "the Claude Code line has the token"
        );
        if let Some(dir) = std::env::var_os("FAUSTIAN_LOOK_DIR") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            r.call(
                "island.snapshot",
                json!({"island": "shell", "path": dir.join("settings-mcp-connected.png")}),
            )?;
        }
        let read = through_command(&s.home(), &token, "list_chats")?;
        assert!(
            read["isError"] != true && read["structuredContent"]["chats"].is_array(),
            "the token reads the chats through the command"
        );

        // "Tamam": the token is not on the page any more.
        click("#root .fa-sx-made .fa-sx-ok")?;
        wait("#root .fa-sx-mcp:not(:has(.fa-sx-made)) .fa-sx-client[data-client]")?;
        let left = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return document.body.innerText.includes('fmcp_') || document.body.innerHTML.includes('fmcp_');"}),
        )?;
        assert_eq!(left, false, "the token is not shown again");

        // "MCP sunucularını değiştirme" (98k3ly): off, saying that turning it on loosens things;
        // ticked, the hub keeps it.
        let id = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return document.querySelector('#root .fa-sx-client').dataset.client;"}),
        )?;
        let id = id.as_str().ok_or("no client row")?.to_string();
        let servers = format!("#root .fa-sx-client input[data-k=\"grant:{id}:mcpServers\"]");
        let grant = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("const b = document.querySelector({}); \
                const d = document.getElementById(b.getAttribute('aria-describedby')); \
                return [b.checked, b.closest('label').querySelector('.nm').textContent, d && d.textContent];",
                json!(servers))}),
        )?;
        assert_eq!(grant[0], false, "off until turned on: {grant}");
        assert_eq!(grant[1], "MCP sunucularını değiştirmegüvenlik", "{grant}");
        assert!(
            grant[2]
                .as_str()
                .is_some_and(|t| t.starts_with("Açmak bir gevşetmedir")),
            "{grant}"
        );
        click(&servers)?;
        wait("#root .fa-sx-client .fa-sx-said")?;
        // Read again from the hub: another section, then this one.
        click("#root .fa-sx [data-k=\"section:servers\"]")?;
        wait("#root .fa-sx .fa-sx-servers")?;
        click("#root .fa-sx [data-k=\"section:mcp\"]")?;
        wait(&format!("{servers}:checked"))?;

        // "Kaldır", asked once more: gone, and the token opens nothing.
        click(&format!("#root .fa-sx-client [data-k=\"remove:{id}\"]"))?;
        wait(&format!("#root .fa-sx-client [data-k=\"remove-yes:{id}\"]"))?;
        click(&format!("#root .fa-sx-client [data-k=\"remove-yes:{id}\"]"))?;
        wait("#root .fa-sx-mcp .fa-sx-none")?;
        let note = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return document.querySelector('#root .fa-sx-mcp .fa-sx-said').textContent;"}),
        )?;
        assert_eq!(note, "Desk kaldırıldı.");
        let gone = through_command(&s.home(), &token, "list_chats")?;
        assert_eq!(
            gone["isError"], true,
            "a removed client's token opens nothing"
        );
        Ok(())
    })();
    r.end(steps, "quit");
}

/// The owner layer's card (98k3ly), as `island.wait_for` finds it: its first card in `state`.
const OWNER_CARD: &str = "body > .st-scrim.fa-owner .fa-owner-d[role=alertdialog] .fa-oc";

/// What the owner layer shows: its title, each card's state, who asks, what it wants, its rows
/// and buttons (with whether each is off), and where the focus is.
const OWNER_JS: &str = "const d = document.querySelector('body > .fa-owner .fa-owner-d'); \
    if (!d) return null; \
    const a = document.activeElement; \
    return { title: d.querySelector('h2').textContent, \
      cards: [...d.querySelectorAll('.fa-oc')].map(c => ({ card: c.dataset.card, state: c.dataset.state, \
        op: c.querySelector('.fa-oc-op').textContent, by: c.querySelector('.fa-oc-by b').textContent, \
        rows: [...c.querySelectorAll('dt')].map(t => [t.textContent, t.nextElementSibling.textContent]), \
        buttons: [...c.querySelectorAll('.fa-oc-acts button')].map(b => [b.firstChild.textContent, b.getAttribute('aria-disabled') === 'true']) })), \
      focus: a && d.contains(a) ? a.dataset.k : null };";

/// Where the two chats in panes are drawn now: each island's place, or none when it is not
/// drawn (the driver says it is hidden).
fn pane_places(r: &Run, dir: &std::path::Path, step: &str) -> Result<Vec<Option<Value>>, String> {
    ["chat", "side"]
        .iter()
        .map(|island| {
            match r.call(
                "island.snapshot",
                json!({"island": island, "path": dir.join(format!("owner-{step}-{island}.png")),
                    "timeout_ms": 20000}),
            ) {
                Err(e) if e.contains(": hidden: ") => Ok(None),
                got => Ok(Some(got?["place"].clone())),
            }
        })
        .collect()
}

/// The owner card in the window (98k3ly box 5b, design/app/screens/sahip-karti.js): the user's
/// terminal asks to add an MCP server and the hub asks the owner; the card comes in a layer of
/// its own over the page, saying who asks ("Terminal"), what (the server, masked: the key's
/// value is never there, its variable by name) and with "Reddet" focused. "Onayla" is off until
/// the hub says the card is armed (the page drew it off first, on) — a click before does
/// nothing. While the layer is open the two chats in panes are not drawn over it; once it closes
/// both are drawn where they were. "Reddet": the terminal is refused `owner_card_rejected` and
/// nothing is added; asked again, "Onayla": it is added, and the terminal gets the hub's answer.
#[test]
fn the_users_terminal_asks_the_owner_on_a_card_in_the_window() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_REACH_ASK_SECONDS", "120")]);
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let look = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&look).unwrap();
    let steps = (|| {
        opening_size(&r)?;
        let first = chat(&r, "birinci")?;
        chat(&r, "ikinci")?;
        let after = r.seq()?;
        r.call("menu.run", json!({"name": "Yan yana böl"}))?;
        assert_eq!(r.event("chat_side", after)?["chat"], first.as_str());
        r.call(
            "island.wait_for",
            json!({"island": "side", "selector": "#log", "text": "echo: birinci",
                "timeout_ms": 20000}),
        )?;
        let live = pane_places(&r, &look, "before")?;
        assert!(live.iter().all(Option::is_some), "{live:?}");
        let add = json!({"name": "notlar", "command": "notlar-mcp",
            "args": ["--key", "sk-secret-value-123456"],
            "env": [{"name": "NOTLAR_ANAHTARI", "value": "not-a-shown-value"}]});

        // Asked: the card, "Onayla" off until armed.
        let asked = r.seq()?;
        let got = s.terminal_asks("mcpServers.add", add.clone());
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{OWNER_CARD}[data-state=\"armed\"]"),
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no armed owner card: {e}"))?;
        let drawn = r.call(
            "island.eval",
            json!({"island": "shell", "js": "return window.faustianOwner.drawn();"}),
        )?;
        let states: Vec<(Value, Value)> = drawn
            .as_array()
            .into_iter()
            .flatten()
            .map(|d| (d["state"].clone(), d["approve"].clone()))
            .collect();
        assert_eq!(
            states.first(),
            Some(&(json!("open"), json!(false))),
            "drawn off before armed: {drawn}"
        );
        assert_eq!(
            states.last(),
            Some(&(json!("armed"), json!(true))),
            "{drawn}"
        );
        assert!(
            states.iter().all(|(s, on)| (s == "armed") == (on == true)),
            "Onayla on only when armed: {drawn}"
        );
        let shown = r.call("island.eval", json!({"island": "shell", "js": OWNER_JS}))?;
        let text = shown.to_string();
        assert!(
            !text.contains("sk-secret") && !text.contains("not-a-shown-value"),
            "a value shown: {shown}"
        );
        let card = &shown["cards"][0];
        assert_eq!(
            (&shown["title"], &card["op"], &card["by"]),
            (
                &json!("Onayın gerekiyor"),
                &json!("MCP sunucusu eklemek istiyor"),
                &json!("Terminal")
            ),
            "{shown}"
        );
        assert_eq!(
            card["rows"],
            json!([
                ["Ad", "notlar"],
                ["Nasıl ulaşılır", "Komut"],
                ["Komut", "notlar-mcp --key ••••"],
                ["Ortam değişkenleri", "NOTLAR_ANAHTARI (yalnız adı)"],
                ["Nerede", "Her yerde"]
            ]),
            "{shown}"
        );
        assert_eq!(
            card["buttons"],
            json!([["Reddet", false], ["Onayla", false]]),
            "{shown}"
        );
        let id = card["card"].as_str().unwrap_or_default().to_string();
        assert_eq!(shown["focus"], format!("owner-reject:{id}"), "{shown}");
        // The chats are not drawn over the layer.
        let hidden = r.call(
            "wait_for",
            json!({"cond": {"event": "chat_slot", "after": asked}, "timeout_ms": 20000}),
        )?;
        assert_eq!(hidden["event"]["data"]["slot"], Value::Null, "{hidden}");
        assert_eq!(pane_places(&r, &look, "open")?, [None, None]);
        r.call(
            "island.snapshot",
            json!({"island": "shell", "path": look.join("owner-open-shell.png"), "timeout_ms": 20000}),
        )?;

        // "Reddet": refused, nothing added; the layer goes and both chats are drawn again.
        let back = r.seq()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("[data-k=\"owner-reject:{id}\"]")}),
        )?;
        assert_eq!(
            common::terminal_got(&got)?,
            Err("owner_card_rejected".to_string())
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('body > .fa-owner') ? null : true;"}),
        )?;
        slot_back(&r, back)?;
        let again = pane_places(&r, &look, "closed")?;
        assert_eq!(again, live, "both drawn where they were");
        let list = rt
            .block_on(s.client(&rt).call_raw("mcpServers.list", json!({})))
            .map_err(|e| e.to_string())?;
        assert!(!list.to_string().contains("notlar"), "{list}");

        // Asked again, "Onayla": added; the terminal has the hub's answer.
        let back = r.seq()?;
        let got = s.terminal_asks("mcpServers.add", add);
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{OWNER_CARD}[data-state=\"armed\"]"),
                "timeout_ms": 20000}),
        )?;
        let id = r.call(
            "island.eval",
            json!({"island": "shell", "js": format!("return document.querySelector('{OWNER_CARD}').dataset.card;")}),
        )?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("[data-k=\"owner-approve:{}\"]", id.as_str().unwrap_or_default())}),
        )?;
        let added = common::terminal_got(&got)?.map_err(|e| format!("not added: {e}"))?;
        assert!(added.to_string().contains("notlar"), "{added}");
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('body > .fa-owner') ? null : true;"}),
        )?;
        slot_back(&r, back)?;
        assert_eq!(pane_places(&r, &look, "after")?, live);
        let list = rt
            .block_on(s.client(&rt).call_raw("mcpServers.list", json!({})))
            .map_err(|e| e.to_string())?;
        assert!(list.to_string().contains("notlar"), "{list}");
        assert!(!list.to_string().contains("not-a-shown-value"), "{list}");
        Ok(())
    })();
    r.end(steps, "quit");
}

/// An owner card left unanswered (its time, `FAUSTIAN_REACH_ASK_SECONDS`, is short here): the
/// terminal is refused `owner_card_expired` and the card stays in the layer saying so, with no
/// "Onayla", until "Kapat"; then the layer goes and the chat is drawn again. A window that did
/// not listen to the hub's cards would show nothing and the terminal would be refused all the
/// same: this test fails there.
#[test]
fn an_owner_card_left_unanswered_is_refused_and_says_so_until_closed() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start_with(&s, &drv, &[("FAUSTIAN_REACH_ASK_SECONDS", "2")]);
    let steps = (|| {
        open_chat(&r)?;
        // The window hears the hub's events once its chat is in the shell's list (the list
        // comes by the same subscription): a card that opened and expired before that is not
        // the window's to show (stress, Linux under load, run 53137241933: the chat was ready
        // at 8.9 s, the shell's hub at 14.5 s).
        list_until(&r, "shows the chat", "rows.length === 1")?;
        let got = s.terminal_asks(
            "mcpServers.add",
            json!({"name": "notlar", "command": "notlar-mcp"}),
        );
        assert_eq!(
            common::terminal_got(&got)?,
            Err("owner_card_expired".to_string())
        );
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{OWNER_CARD}[data-state=\"expired\"]"),
                "timeout_ms": 20000}),
        )
        .map_err(|e| format!("no expired card in the window: {e}"))?;
        let shown = r.call("island.eval", json!({"island": "shell", "js": OWNER_JS}))?;
        let card = &shown["cards"][0];
        assert_eq!(card["buttons"], json!([["Kapat", false]]), "{shown}");
        let id = card["card"].as_str().unwrap_or_default().to_string();
        assert_eq!(shown["focus"], format!("owner-close:{id}"), "{shown}");
        let said = r.call(
            "island.eval",
            json!({"island": "shell", "js": "const c = document.querySelector('body > .fa-owner .fa-oc'); \
                return [c.querySelector('.fa-oc-st').textContent, c.querySelector('.fa-oc-ended').textContent];"}),
        )?;
        assert_eq!(
            said,
            json!([
                "Süresi doldu",
                "2 saniye içinde cevap gelmedi; istek reddedildi, hiçbir şey değişmedi."
            ])
        );
        let back = r.seq()?;
        r.call(
            "island.click",
            json!({"island": "shell", "selector": format!("[data-k=\"owner-close:{id}\"]")}),
        )?;
        r.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": 20000,
                "until": "return document.querySelector('body > .fa-owner') ? null : true;"}),
        )?;
        slot_back(&r, back)?;
        Ok(())
    })();
    r.end(steps, "quit");
}
