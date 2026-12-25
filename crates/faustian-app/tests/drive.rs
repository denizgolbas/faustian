//! "Does the app really work?", answered by the test driver (`t01-driver`, feature
//! `automation`): the app opens hidden against the real hub and faustiand's stand-in agent; the
//! runner presses the account button in the native top bar, types a message into the chat
//! page's composer, presses send, and waits until the agent's streamed answer is on the page.
//! Then it quits the app; the scratch root's hub is stopped when the test ends.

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

#[test]
fn a_message_typed_into_the_chat_pane_gets_the_agents_answer_on_the_page() {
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
    // The app's event lines, for the failure messages.
    let stdout = app.stdout.take().unwrap();
    let lines = std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect::<Vec<_>>()
    });

    let run = || -> Result<(), String> {
        let (c, hello, _) = listener.accept(&drv, Duration::from_secs(30))?;
        assert_eq!(hello.pid, app.id());
        let call = |m: &str, p: Value| c.call(m, p, CALL).map_err(|f| format!("{m}: {f:?}"));

        // The hub is there and its accounts are drawn as buttons in the native top bar.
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
        let after = call("events", json!({}))?
            .as_array()
            .and_then(|e| e.last())
            .and_then(|e| e["seq"].as_u64())
            .unwrap_or(0);
        call("click", json!({"test_id": button}))?;
        call(
            "wait_for",
            json!({"cond": {"event": "chat_ready", "after": after}, "timeout_ms": 20000}),
        )?;

        // The chat page: type, send, and the agent's streamed answer is drawn.
        let typed = call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        assert_eq!(typed["value"], "merhaba");
        call("island.click", json!({"selector": "#go"}))?;
        let drawn = call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": 20000}),
        )?;
        assert!(
            drawn["text"].as_str().unwrap().contains("echo: merhaba"),
            "{drawn}"
        );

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
