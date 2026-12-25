//! "Does the app really work?", answered by the test driver (`t01-driver`, feature
//! `automation`). The app opens hidden on a scratch root, against the real hub and faustiand's
//! stand-in agent (it echoes):
//! - the runner presses the account button in the native top bar, types a message into the
//!   chat page's composer, presses send, and waits until the agent's streamed answer is on the
//!   page;
//! - after that, it closes the window (as its close button would: the hub and its agent end),
//!   opens the app again, and the last chat comes back with its items on the page.
//!
//! The scratch root's hub is stopped when a test ends.

#![cfg(target_os = "macos")]

mod common;

use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    thread::JoinHandle,
    time::Duration,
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
    /// The app's event lines (stdout), for the failure messages.
    lines: JoinHandle<Vec<String>>,
}

impl Run {
    fn start(s: &Scratch, drv: &client::Scratch) -> Run {
        drv.write_auth_file().unwrap();
        let listener = Listener::bind().unwrap();
        std::fs::create_dir_all(s.work()).unwrap();
        let mut app = Command::new(env!("CARGO_BIN_EXE_faustian-app"))
            .args([
                "--automation",
                &listener.addr.to_string(),
                "--automation-home",
                drv.dir.to_str().unwrap(),
                "--exit-after-ms",
                "120000",
            ])
            // The chat's agent works there (the stand-in writes its stub.pid in it).
            .current_dir(s.work())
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
        match listener.accept(drv, Duration::from_secs(30)) {
            Ok((c, hello, _)) => {
                assert_eq!(hello.pid, app.id());
                Run { app, c, lines }
            }
            Err(e) => {
                let _ = app.kill();
                let _ = app.wait();
                panic!("{e}; app said {:#?}", lines.join().unwrap());
            }
        }
    }

    fn call(&self, m: &str, p: Value) -> Result<Value, String> {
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
        let lines = self.lines.join().unwrap();
        steps.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
        assert!(status.success(), "exit {status:?}; app said {lines:#?}");
    }
}

/// Starts a chat from the top bar's account button, sends `text` from the chat page, and waits
/// for the echo on the page; the chat's key.
fn chat(r: &Run, text: &str) -> Result<String, String> {
    // The hub is there and its accounts are drawn as buttons in the native top bar.
    let ready = r.event("hub_ready", 0)?;
    let account = ready["accounts"][0]
        .as_str()
        .unwrap_or("claude")
        .to_string();
    let button = format!("app.button.account-{account}");
    r.call(
        "wait_for",
        json!({"cond": {"test_id": button, "exists": true}, "timeout_ms": 10000}),
    )?;
    let after = r.seq()?;
    r.call("click", json!({"test_id": button}))?;
    let started = r.event("chat_started", after)?;
    r.event("chat_ready", after)?;

    // The chat page: type, send, and the agent's streamed answer is drawn.
    let typed = r.call("island.type", json!({"selector": "#input", "text": text}))?;
    assert_eq!(typed["value"], text);
    r.call("island.click", json!({"selector": "#go"}))?;
    let answer = format!("echo: {text}");
    let drawn = r.call(
        "island.wait_for",
        json!({"selector": "#log", "text": answer, "timeout_ms": 20000}),
    )?;
    assert!(drawn["text"].as_str().unwrap().contains(&answer), "{drawn}");
    Ok(started["chat"].as_str().unwrap_or_default().to_string())
}

#[test]
fn a_message_typed_into_the_chat_pane_gets_the_agents_answer_on_the_page() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let r = Run::start(&s, &drv);
    let steps = chat(&r, "merhaba").map(drop);
    r.end(steps, "quit");
}

#[test]
fn after_the_window_is_closed_the_next_start_brings_the_last_chat_back() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();

    // First run: a chat, an answer, then the window's close button.
    let first = Run::start(&s, &drv);
    let chat_key = chat(&first, "merhaba");
    let key = chat_key.clone().unwrap_or_default();
    first.end(chat_key.map(drop), "close");

    // Closed with no agent at work and no other client: the hub and its agent end, so what
    // comes back next is read from the disk, not from a hub that stayed up.
    let agent = s.stub_pid().expect("the agent wrote its pid");
    assert!(
        ends_within(agent, Duration::from_secs(10)),
        "agent {agent} still runs"
    );
    if let Some(hub) = s.hub_pid() {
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
        let drawn = again.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": 20000}),
        )?;
        let text = drawn["text"].as_str().unwrap_or_default();
        // The user's message is on the page too, not only the answer.
        let asked = text.replace("echo: merhaba", "");
        assert!(asked.contains("merhaba"), "no user message in {text:?}");
        Ok(())
    })();
    again.end(steps, "quit");
}
