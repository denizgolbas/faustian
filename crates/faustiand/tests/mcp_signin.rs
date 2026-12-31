//! An MCP server's sign-in card (`kind: "signin"`): Claude Code's stand-in tool
//! `mcp__<server>__authenticate` gives the server's sign-in page, and the chat offers it as a
//! card that says the page's host only. Only the app (the ui grant) answers it; "Giriş yap"
//! gives the app the address, once, and the card waits until one of the server's tools is used;
//! "Geç" skips it. The address (an OAuth authorization address, with its one-time `state` and
//! PKCE challenge) is never kept: not in an item, the chat's file, the hub's log or any file of
//! the data root. A card back from disk is expired: its page went with the hub that had it.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, StreamItem};
use faustian_proto::Role;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// The stand-in agent's sign-in page (its `SIGN_IN_URL`).
const URL: &str = "https://mcp.linear.example/authorize?response_type=code&client_id=fa-test-client&code_challenge=ch4llenge-4b1d&code_challenge_method=S256&redirect_uri=http%3A%2F%2Flocalhost%3A7777%2Fcallback&state=st4te-9f3e7c21";

/// Parts of it that must be nowhere: the address, its one-time values, its path and query,
/// and the pieces the agent's words split it into (its `state` is cut after "st4").
const SECRET: [&str; 9] = [
    URL,
    "st4te-9f3e7c21",
    "9f3e7c21",
    "ch4llenge-4b1d",
    "4b1d",
    "fa-test-client",
    "/authorize",
    "response_type",
    "redirect_uri",
];

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fs")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// The app's connection (role `ui`) or another's.
fn opts(root: &Root, role: Role) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = role;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}

/// A chat's items as a subscriber keeps them: the subscribe's page, then each delta's ops.
struct Kept {
    items: Vec<Value>,
    meta: Value,
}

impl Kept {
    fn apply(&mut self, d: &Value) {
        for op in d["ops"].as_array().unwrap() {
            match op["op"].as_str() {
                Some("upsert") => {
                    let n = op["item"]["n"].as_u64().unwrap() as usize;
                    if n == self.items.len() {
                        self.items.push(op["item"].clone());
                    } else {
                        self.items[n] = op["item"].clone();
                    }
                }
                Some("text") => {
                    let n = op["n"].as_u64().unwrap() as usize;
                    let field = op["field"].as_str().unwrap();
                    let was = self.items[n][field].as_str().unwrap_or("").to_string();
                    self.items[n][field] = json!(format!("{was}{}", op["add"].as_str().unwrap()));
                }
                other => panic!("an op this test does not know: {other:?}"),
            }
        }
        if let Some(m) = d.get("meta") {
            self.meta = m.clone();
        }
    }

    /// Applies deltas until `done` holds; every one checked for the address on the way.
    async fn until(&mut self, events: &mut EventStream, done: impl Fn(&Kept) -> bool) {
        tokio::time::timeout(Duration::from_secs(20), async {
            while !done(self) {
                match events.next().await.expect("the stream goes on") {
                    StreamItem::Event(ev) => {
                        let d = Value::Object(ev.data);
                        no_secret(&d.to_string(), "a delta");
                        self.apply(&d);
                    }
                    other => panic!("only deltas here: {other:?}"),
                }
            }
        })
        .await
        .expect("in time")
    }

    async fn turn(&mut self, c: &HubClient, events: &mut EventStream, chat: &str, text: &str) {
        let from = self.items.len();
        c.call_raw("chat.send", json!({"chat": chat, "text": text}))
            .await
            .unwrap();
        let echo = format!("echo: {text}");
        self.until(events, |k| {
            k.meta["state"] == "idle"
                && k.items[from..].iter().any(|i| {
                    i["kind"] == "agent" && i["text"].as_str().is_some_and(|t| t.ends_with(&echo))
                })
        })
        .await;
    }

    fn card(&self, tool: &str) -> &Value {
        self.items
            .iter()
            .find(|i| i["kind"] == "signin" && i["toolId"] == tool)
            .unwrap_or_else(|| panic!("the card of {tool}: {:?}", self.items))
    }
}

fn no_secret(text: &str, what: &str) {
    for part in SECRET {
        assert!(!text.contains(part), "{part:?} in {what}: {text}");
    }
}

/// Every file under `dir`, read whole, checked for the address.
fn no_secret_on_disk(dir: &Path) -> usize {
    let mut files = 0;
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                todo.push(path);
            } else if kind.is_file()
                && let Ok(bytes) = std::fs::read(&path)
            {
                files += 1;
                no_secret(
                    &String::from_utf8_lossy(&bytes),
                    &path.display().to_string(),
                );
            }
        }
    }
    files
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_mcp_sign_in_card_shows_the_host_only_and_its_address_is_never_kept() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let r = app
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let (page, mut events) = app.subscribe_chat(&chat).await.unwrap();
    let mut kept = Kept {
        items: page["items"].as_array().unwrap().clone(),
        meta: page["meta"].clone(),
    };

    // The stand-in tool gives the page, the agent says it too: the card says the host only,
    // and the address shows nowhere, but as its host.
    kept.turn(&app, &mut events, &chat, "mcp-sign-in").await;
    let card = kept.card("toolu_auth").clone();
    assert_eq!(
        (&card["server"], &card["host"], &card["state"]),
        (
            &json!("linear"),
            &json!("mcp.linear.example"),
            &json!("ask")
        ),
        "{card}"
    );
    assert!(card.get("url").is_none(), "{card}");
    let tool = kept
        .items
        .iter()
        .find(|i| i["kind"] == "tool" && i["toolId"] == "toolu_auth")
        .unwrap();
    assert!(
        tool["output"]
            .as_str()
            .unwrap()
            .contains("\n\nhttps://mcp.linear.example/…\n\n"),
        "{tool}"
    );
    let said = kept
        .items
        .iter()
        .rfind(|i| i["kind"] == "agent" && i["text"].as_str().unwrap().contains("linear"))
        .unwrap();
    assert!(
        said["text"]
            .as_str()
            .unwrap()
            .starts_with("Please open https://mcp.linear.example/… to sign in to linear."),
        "{said}"
    );
    let now = app
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    no_secret(&now.to_string(), "the chat's page");

    // Only the app answers it, the hub's proven window: the user's terminal, an outside client,
    // an MCP client or a `ui` that only read the cookie is refused, and the card still asks.
    for role in [Role::Cli, Role::Client, Role::Mcp, Role::Ui] {
        let other = HubClient::connect(opts(&root, role)).await.unwrap();
        let refused = other
            .call_raw(
                "chat.signin",
                json!({"chat": chat, "item": card["id"], "accept": true}),
            )
            .await
            .expect_err("only the app");
        assert!(
            matches!(&refused, faustian_link::LinkError::Hub { detail: Some(d), .. }
                if d["code"] == "proven_window_only"),
            "{role:?}: {refused:?}"
        );
        no_secret(&refused.to_string(), "the refusal");
        other.close().await;
        drop(other);
    }
    assert_eq!(kept.card("toolu_auth")["state"], "ask");

    // "Giriş yap": the app gets the address, once; the card waits for the sign-in.
    let done = app
        .call_raw(
            "chat.signin",
            json!({"chat": chat, "item": card["id"], "accept": true}),
        )
        .await
        .unwrap();
    assert_eq!(
        (&done["state"], &done["url"]),
        (&json!("waiting"), &json!(URL))
    );
    kept.until(&mut events, |k| k.card("toolu_auth")["state"] == "waiting")
        .await;
    let again = app
        .call_raw(
            "chat.signin",
            json!({"chat": chat, "item": card["id"], "accept": true}),
        )
        .await
        .expect_err("answered already");
    assert_eq!(
        again.to_string(),
        "the sign-in card is answered already (waiting)"
    );
    no_secret(&again.to_string(), "the second answer");

    // One of the server's tools used: the sign-in went through.
    kept.turn(&app, &mut events, &chat, "use-linear").await;
    assert_eq!(kept.card("toolu_auth")["state"], "done");

    // "Geç" on another: skipped, no address given.
    kept.turn(&app, &mut events, &chat, "mcp-sign-in-again")
        .await;
    let other = kept.card("toolu_auth_again").clone();
    let skipped = app
        .call_raw(
            "chat.signin",
            json!({"chat": chat, "item": other["id"], "accept": false}),
        )
        .await
        .unwrap();
    assert_eq!(skipped, json!({"chat": chat, "state": "skipped"}));
    let missing = app
        .call_raw(
            "chat.signin",
            json!({"chat": chat, "item": "no-such-card", "accept": false}),
        )
        .await
        .expect_err("no such card");
    assert!(
        missing.to_string().starts_with("no sign-in card"),
        "{missing}"
    );

    // A third, left asking when the hub ends: the hub that comes back has no page for it, so
    // it is expired and asks no more.
    kept.turn(&app, &mut events, &chat, "mcp-sign-in-later")
        .await;
    let later = kept.card("toolu_auth_later").clone();
    assert_eq!(later["state"], "ask");
    drop(events);
    stop(app, &root).await;
    let files = no_secret_on_disk(dir.path());
    assert!(files > 3, "the chat was saved: {files} files");

    let app = HubClient::connect(window::proven(opts(&root, Role::Ui)))
        .await
        .unwrap();
    let back = app
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    no_secret(&back.to_string(), "the chat back from disk");
    let states: Vec<(&str, &str)> = back["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "signin")
        .map(|i| (i["toolId"].as_str().unwrap(), i["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        states,
        [
            ("toolu_auth", "done"),
            ("toolu_auth_again", "skipped"),
            ("toolu_auth_later", "expired")
        ]
    );
    let gone = app
        .call_raw(
            "chat.signin",
            json!({"chat": chat, "item": later["id"], "accept": true}),
        )
        .await
        .expect_err("its page went with the hub");
    assert_eq!(
        gone.to_string(),
        "the sign-in card is answered already (expired)"
    );
    stop(app, &root).await;
    no_secret_on_disk(dir.path());
}
