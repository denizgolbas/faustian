//! `FAUSTIAN_TEST_OPS=1`: the ops faustian-hub-client's suite drives this hub with. A chat named
//! in `chat.subscribe` is made, `test.emit` sends deltas, `test.drop` cuts a connection with no
//! bye (the client resumes exactly), and the subscribe's `form` comes back in the page.

mod guard;

use faustian_hub_client::app::{APP_NAME, AppHub};
use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_link::StreamItem;
use faustian_proto::generated::ops::ChatSubscribeArgsForm;
use faustian_proto::generated::types::ChatPageForm;
use serde_json::json;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fa")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

async fn next(events: &mut faustian_link::EventStream) -> StreamItem {
    tokio::time::timeout(Duration::from_secs(20), events.next())
        .await
        .expect("an item in time")
        .expect("the stream goes on")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_ops_emit_drop_and_echo_the_form() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut opts = HubOpts::new(root.clone(), APP_NAME).may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1"),
    );
    let app = AppHub::open_with(opts).await.unwrap();
    let other = HubClient::connect(HubOpts::new(root, "faustian-cli"))
        .await
        .unwrap();

    let mut open = app
        .open_chat_with("c1", Some(5), Some(ChatSubscribeArgsForm::Full))
        .await
        .expect("an unknown chat is made in test mode");
    assert_eq!(open.page.form, Some(ChatPageForm::Full));
    assert_eq!(open.page.seq, 0);

    let r = other
        .call_raw("test.emit", json!({"chat": "c1", "n": 2, "text": "d"}))
        .await
        .unwrap();
    assert_eq!(r, json!({"seq": 2, "live": 2}));
    for want in ["d 1", "d 2"] {
        match next(&mut open.events).await {
            StreamItem::Event(ev) => assert_eq!(ev.data["ops"][0]["add"], want),
            other => panic!("expected a delta, got {other:?}"),
        }
    }

    let dropped = other
        .call_raw("test.drop", json!({"client": app.hub().welcome().client}))
        .await
        .unwrap();
    assert_eq!(dropped["dropped"], true);
    match next(&mut open.events).await {
        StreamItem::Disconnected(_) => {}
        other => panic!("expected Disconnected, got {other:?}"),
    }
    match next(&mut open.events).await {
        StreamItem::Resumed { data, .. } => assert_eq!(data["form"], "full"),
        other => panic!("expected Resumed, got {other:?}"),
    }
    let gone = other
        .call_raw("test.drop", json!({"client": "c999"}))
        .await
        .unwrap();
    assert_eq!(gone["dropped"], false);

    // The app's link would start a new hub once this one stops; it goes first. `other` may not
    // start one.
    drop(open);
    drop(app);
    other.call_raw("hub.stop", json!({})).await.unwrap();
}
