//! The app's way in, end to end: faustian-hub-client's `AppHub` starts this faustiand (as the app
//! does, with `may_start`), lists accounts, starts a chat, opens it, sends, and reads the streamed
//! answer as `chat.delta`; then stops a turn and closes. The agent is the stand-in
//! (`faustian-acp-stub`, through `FAUSTIAN_TEST_ACP`).

use faustian_hub_client::app::{APP_NAME, AppHub};
use faustian_hub_client::{HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_link::StreamItem;
use faustiand::ask::Printer;
use serde_json::{Value, json};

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

/// Reads the chat's deltas until the turn that is running ends; the agent's text.
async fn answer(events: &mut faustian_link::EventStream) -> (String, Printer) {
    let mut p = Printer::default();
    let mut out = Vec::new();
    while !p.done() {
        match events.next().await.expect("the stream goes on") {
            StreamItem::Event(ev) if ev.event == "chat.delta" => {
                p.delta(&Value::Object(ev.data), &mut out)
            }
            StreamItem::Event(_) => {}
            other => panic!("unexpected {other:?}"),
        }
    }
    (String::from_utf8(out).unwrap(), p)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_starts_faustiand_opens_a_chat_and_reads_the_streamed_answer() {
    let dir = scratch();
    let home = dir.path().join("h");
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();

    let mut opts = HubOpts::new(Root::from_flag(&home), APP_NAME).may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let app = tokio::time::timeout(std::time::Duration::from_secs(30), AppHub::open_with(opts))
        .await
        .expect("started in time")
        .expect("AppHub opens, starting faustiand");
    assert!(app.hub().welcome().protocol >= 4);

    // No account folder yet; agent.start makes the one it is given.
    assert!(app.accounts().await.unwrap().is_empty());
    let chat = app.start_chat("claude", &folder, None).await.unwrap().chat;
    assert_eq!(chat, "hub:1");
    let ids: Vec<String> = app
        .accounts()
        .await
        .unwrap()
        .into_iter()
        .map(|a| a.id)
        .collect();
    assert_eq!(ids, ["claude"]);

    let mut open = app.open_chat(&chat).await.unwrap();
    assert_eq!(open.page.chat, chat);
    assert_eq!(open.page.sub.as_deref().map(|s| !s.is_empty()), Some(true));

    let sent = app.send(&chat, "hello from the app").await.unwrap();
    assert_eq!(sent.chat.as_deref(), Some(chat.as_str()));
    let (text, p) = answer(&mut open.events).await;
    assert_eq!(text, "echo: hello from the app");
    assert_eq!(p.state, "idle");

    // A second message in the same chat, then chat.stop on an idle chat answers its state.
    app.send(&chat, "again").await.unwrap();
    let (text, _) = answer(&mut open.events).await;
    assert_eq!(text, "echo: again");
    let stopped = app.stop(&chat).await.unwrap();
    assert_eq!(stopped.state.as_deref(), Some("idle"));

    // The whole chat reads back as a page: user, agent, user, agent.
    let page = app
        .hub()
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let kinds: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["user", "agent", "user", "agent"]);

    app.hub().call_raw("hub.stop", json!({})).await.unwrap();
    app.close().await;
}
