//! Ü0 end to end through the app's API (`faustian_hub_client::AppHub`, what faustian-app calls)
//! against this faustiand and its stand-in agent (`faustian-acp-stub`): the hub is started on
//! demand, an account is picked, a chat started and opened, a message sent, and the answer read
//! as it streams; a refused permission shows as a notice; `chat.stop` answers; `hub.stop` ends it.

use faustian_hub_client::{AppHub, HubOpts, HubProgram, OpenChat};
use faustian_hub_life::Root;
use faustian_link::StreamItem;
use faustian_proto::generated::ops::ChatSubscribeArgsForm;
use serde_json::{Value, json};
use std::time::Duration;

/// Kills the hub `hub.json` names when the test ends early (a panic), so a failed run leaves no
/// faustiand behind; its agent ends with it (its stdin closes).
struct KillOnDrop(Root);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Ok(Some(j)) = faustian_hub_life::hub_json::read(&self.0.hub_json())
            && faustian_hub_life::liveness::same_process(j.pid, j.pid_start)
        {
            #[cfg(unix)]
            let _ = std::process::Command::new("kill")
                .args(["-9", &j.pid.to_string()])
                .status();
            #[cfg(windows)]
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/PID", &j.pid.to_string()])
                .status();
        }
    }
}

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fa")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// Reads the chat's deltas until a turn is over (`idle` after the answer began), within 60 s.
/// Returns the agent's text, the kinds of the items that came, and how many deltas carried it.
async fn one_turn(open: &mut OpenChat) -> (String, Vec<String>, usize) {
    let (mut text, mut kinds, mut pieces) = (String::new(), Vec::new(), 0);
    let turn = async {
        loop {
            let item = open.events.next().await.expect("the stream has not ended");
            let StreamItem::Event(e) = item else {
                panic!("expected a delta, got {item:?}")
            };
            assert_eq!(e.event, "chat.delta");
            for op in e
                .data
                .get("ops")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                match op["op"].as_str() {
                    Some("upsert") => {
                        let kind = op["item"]["kind"].as_str().unwrap_or_default();
                        kinds.push(kind.to_string());
                        if kind == "agent" {
                            text.push_str(op["item"]["text"].as_str().unwrap_or_default());
                            pieces += 1;
                        }
                    }
                    Some("text") => {
                        text.push_str(op["add"].as_str().unwrap_or_default());
                        pieces += 1;
                    }
                    _ => {}
                }
            }
            let state = e.data.get("meta").and_then(|m| m.get("state"));
            if !text.is_empty() && state.and_then(Value::as_str) == Some("idle") {
                break;
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(60), turn)
        .await
        .expect("a whole turn within 60 s");
    (text, kinds, pieces)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_talks_to_an_agent_through_faustiand() {
    let dir = scratch();
    let home = dir.path().join("h");
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let _guard = KillOnDrop(Root::new(&home));

    let mut opts =
        HubOpts::new(Root::new(&home), faustian_hub_client::app::APP_NAME).may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let app = AppHub::open_with(opts).await.expect("faustiand starts");
    assert!(app.no_hub().is_none());

    // No account folder yet: the default account, not signed in; agent.start makes another.
    let first = app.accounts().await.unwrap();
    assert_eq!(
        first.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        ["claude"]
    );
    assert_eq!(first[0].raw["signedIn"], false);
    let started = app.start_chat("test", &folder, None).await.unwrap();
    let chat = started.chat;
    assert_eq!(
        app.accounts()
            .await
            .unwrap()
            .iter()
            .map(|a| a.id.as_str())
            .collect::<Vec<_>>(),
        ["claude", "test"],
        "the account agent.start made is listed"
    );

    let mut open = app
        .open_chat_with(&chat, Some(50), Some(ChatSubscribeArgsForm::Full))
        .await
        .unwrap();
    assert_eq!(open.page.chat, chat);
    assert!(open.page.sub.is_some());

    app.send(&chat, "hello there").await.unwrap();
    let (text, kinds, pieces) = one_turn(&mut open).await;
    assert_eq!(text, "echo: hello there");
    assert!(pieces > 1, "the answer streamed in pieces, not at once");
    assert!(
        kinds.iter().any(|k| k == "user"),
        "the message itself is an item: {kinds:?}"
    );

    // The agent's permission question is an item; the app answers it as the chat pane does
    // (`permission.answer`), and the turn goes on.
    app.send(&chat, "please permission").await.unwrap();
    let question = tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            let item = open.events.next().await.expect("the stream has not ended");
            let StreamItem::Event(e) = item else {
                panic!("expected a delta, got {item:?}")
            };
            let ops = e.data.get("ops").and_then(Value::as_array).cloned();
            if let Some(q) = ops.into_iter().flatten().find(|op| {
                op["op"] == "upsert"
                    && op["item"]["kind"] == "permission"
                    && op["item"]["state"] == "open"
            }) {
                break q["item"].clone();
            }
        }
    })
    .await
    .expect("the question within 60 s");
    let reject = question["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["kind"] == "reject_once")
        .expect("a reject option")["id"]
        .clone();
    app.hub()
        .call_raw(
            "permission.answer",
            json!({"chat": chat, "item": question["id"], "option": reject}),
        )
        .await
        .unwrap();
    let (text, kinds, _) = one_turn(&mut open).await;
    assert_eq!(text, "echo: please permission (rejected)");
    assert!(
        kinds.iter().any(|k| k == "permission"),
        "the decided card: {kinds:?}"
    );

    let stopped = app.stop(&chat).await.unwrap();
    assert_eq!(stopped.chat, chat);

    let pid = faustian_hub_life::hub_json::read(&Root::new(&home).hub_json())
        .unwrap()
        .expect("a running hub has hub.json")
        .pid;
    let bye = app.hub().call_raw("hub.stop", json!({})).await.unwrap();
    assert_eq!(bye["stopping"], true);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let gone = tokio::time::timeout(Duration::from_secs(10), async {
        while faustian_hub_life::liveness::pid_alive(pid) {
            check.tick().await;
        }
    })
    .await;
    assert!(
        gone.is_ok(),
        "faustiand {pid} still runs 10 s after hub.stop"
    );
}
