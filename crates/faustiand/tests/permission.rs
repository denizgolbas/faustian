//! Permission questions end to end with the stand-in agent: the agent's question is a
//! `permission` item (state `open`, the chat's state `permission`); `permission.answer` with an
//! option the item does not have is refused; "allow once" lets the turn go on (the item is
//! `decided`), given by the proven window only (the CLI and a `ui` that only read the cookie are
//! refused `proven_window_only`); a question still open when `chat.stop` comes is answered
//! "cancelled".

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_link::{EventStream, LinkError, StreamItem};
use faustian_proto::{ErrorCode, Role};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fp")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// The chat as its deltas build it: items by `n`, and its state.
#[derive(Default)]
struct View {
    items: BTreeMap<u64, Value>,
    state: String,
}

impl View {
    fn apply(&mut self, d: &Value) {
        for op in d["ops"].as_array().into_iter().flatten() {
            match op["op"].as_str() {
                Some("upsert") => {
                    let n = op["item"]["n"].as_u64().unwrap();
                    self.items.insert(n, op["item"].clone());
                }
                Some("text") => {
                    let n = op["n"].as_u64().unwrap();
                    let it = self.items.get_mut(&n).unwrap();
                    let old = it["text"].as_str().unwrap_or("").to_string();
                    it["text"] = json!(old + op["add"].as_str().unwrap());
                }
                _ => {}
            }
        }
        if let Some(s) = d["meta"]["state"].as_str() {
            self.state = s.to_string();
        }
    }

    fn last(&self, kind: &str) -> Option<&Value> {
        self.items.values().rev().find(|i| i["kind"] == kind)
    }

    /// Reads deltas until `done` holds.
    async fn until(&mut self, events: &mut EventStream, what: &str, done: impl Fn(&View) -> bool) {
        let read = async {
            while !done(self) {
                match events.next().await.expect("the stream goes on") {
                    StreamItem::Event(ev) if ev.event == "chat.delta" => {
                        self.apply(&Value::Object(ev.data))
                    }
                    StreamItem::Event(_) => {}
                    other => panic!("unexpected {other:?}"),
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(20), read)
            .await
            .unwrap_or_else(|_| panic!("{what}: not in 20 s; items {:?}", self.items));
    }
}

fn code(e: &LinkError) -> Option<ErrorCode> {
    match e {
        LinkError::Hub { code, .. } => *code,
        _ => None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_permission_question_is_an_item_answered_by_permission_answer() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let mut opts = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let a = HubClient::connect(window::proven(opts)).await.unwrap();
    let started = a
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = started["chat"].as_str().unwrap().to_string();
    let (_, mut events) = a.subscribe_chat(&chat).await.unwrap();
    let mut v = View::default();

    // The question, then "allow once".
    a.call_raw("chat.send", json!({"chat": chat, "text": "permission one"}))
        .await
        .unwrap();
    v.until(&mut events, "an open question", |v| {
        v.state == "permission" && v.last("permission").is_some_and(|i| i["state"] == "open")
    })
    .await;
    let q = v.last("permission").unwrap().clone();
    assert_eq!(q["title"], "touch a file");
    assert_eq!(q["detail"], "/tmp/stub-file", "the tool input's path");
    assert_eq!(q["toolKind"], "edit");
    assert_eq!(
        q["options"],
        json!([
            {"id": "allow", "name": "Allow", "kind": "allow_once"},
            {"id": "reject", "name": "Reject", "kind": "reject_once"}
        ])
    );
    let item = q["id"].as_str().unwrap();
    // The chat's row says what it asks.
    let row = |list: Value| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == chat)
            .cloned()
            .unwrap()
    };
    let r = row(a.call_raw("chats.list", json!({})).await.unwrap());
    // Enough to answer it from the row (the app's Bekleyenler): what it would do, its
    // options and when it was asked.
    assert_eq!(
        r["permission"],
        json!({"title": "touch a file", "item": item, "askedAt": q["time"],
            "detail": "/tmp/stub-file", "toolKind": "edit", "options": q["options"]})
    );
    let wrong = a
        .call_raw(
            "permission.answer",
            json!({"chat": chat, "item": item, "option": "nope"}),
        )
        .await
        .unwrap_err();
    assert_eq!(code(&wrong), Some(ErrorCode::BadArgs), "{wrong:?}");
    // An allow is the proven window's only (plan/19-pencere-kaniti-tr.md §3): the CLI, and a
    // `ui` that only read the cookie, are refused, and the question stays open.
    let mut cookie_ui = HubOpts::new(root.clone(), "faustian-app");
    cookie_ui.link.role = Role::Ui;
    for (who, o) in [
        ("the CLI", HubOpts::new(root.clone(), "faustian-cli")),
        ("a ui with no window key", cookie_ui),
    ] {
        let c = HubClient::connect(o).await.unwrap();
        let refused = c
            .call_raw(
                "permission.answer",
                json!({"chat": chat, "item": item, "option": "allow"}),
            )
            .await
            .unwrap_err();
        let said = match &refused {
            LinkError::Hub { code, detail, .. } => {
                (*code, detail.as_ref().map(|d| d["code"].clone()))
            }
            _ => (None, None),
        };
        assert_eq!(
            said,
            (Some(ErrorCode::Refused), Some(json!("proven_window_only"))),
            "{who}: {refused:?}"
        );
        c.close().await;
    }
    let r = row(a.call_raw("chats.list", json!({})).await.unwrap());
    assert_eq!(r["permission"]["item"], json!(item), "still open: {r}");
    let r = a
        .call_raw(
            "permission.answer",
            json!({"chat": chat, "item": item, "option": "allow"}),
        )
        .await
        .unwrap();
    assert_eq!(
        r,
        json!({"chat": chat, "decision": "allow_once", "decidedBy": "you"})
    );
    v.until(&mut events, "the allowed turn's end", |v| {
        v.state == "idle"
            && v.last("agent")
                .is_some_and(|i| i["text"] == "echo: permission one (allowed)")
    })
    .await;
    let r = row(a.call_raw("chats.list", json!({})).await.unwrap());
    assert!(r.get("permission").is_none(), "answered: {r}");
    let decided = v.items[&q["n"].as_u64().unwrap()].clone();
    assert_eq!(decided["state"], "decided");
    assert_eq!(decided["chosenId"], "allow");
    assert!(decided["rev"].as_u64().unwrap() > q["rev"].as_u64().unwrap());
    let again = a
        .call_raw(
            "permission.answer",
            json!({"chat": chat, "item": item, "option": "allow"}),
        )
        .await
        .unwrap_err();
    assert_eq!(code(&again), Some(ErrorCode::NotFound), "answered already");

    // A question still open when the turn is stopped: answered "cancelled".
    a.call_raw("chat.send", json!({"chat": chat, "text": "permission two"}))
        .await
        .unwrap();
    v.until(&mut events, "a second open question", |v| {
        v.last("permission")
            .is_some_and(|i| i["state"] == "open" && i["id"] != q["id"])
    })
    .await;
    let n2 = v.last("permission").unwrap()["n"].as_u64().unwrap();
    a.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    v.until(&mut events, "the stopped turn's end", |v| {
        v.state == "idle"
            && v.last("agent")
                .is_some_and(|i| i["text"] == "echo: permission two (cancelled)")
    })
    .await;
    assert_eq!(v.items[&n2]["state"], "cancelled");

    // `a`'s link would start a new hub once this one stops; it goes first.
    drop(events);
    drop(a);
    let b = HubClient::connect(HubOpts::new(root, "faustian-cli"))
        .await
        .unwrap();
    b.call_raw("hub.stop", json!({})).await.unwrap();
}
