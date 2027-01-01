//! Several chats at once: two chats' agents answer at the same time, each chat's deltas go to
//! its own subscriber only, closing one leaves the other at work, and the hub does not stop
//! while an agent works (`hub.stop {ifIdle}` is refused) but does once none does.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, StreamItem};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fm")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// One chat's stream as it is read: its state and agent text so far.
struct Seen {
    key: String,
    events: EventStream,
    state: String,
    text: String,
    deltas: usize,
}

impl Seen {
    /// Reads deltas until `done` holds; every delta must be this chat's.
    async fn until(&mut self, done: impl Fn(&Seen) -> bool) {
        tokio::time::timeout(Duration::from_secs(20), async {
            while !done(self) {
                let StreamItem::Event(ev) = self.events.next().await.expect("the stream goes on")
                else {
                    continue;
                };
                assert_eq!(ev.data["chat"], self.key.as_str(), "another chat's delta");
                self.deltas += 1;
                for op in ev
                    .data
                    .get("ops")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    match op["op"].as_str() {
                        Some("upsert") if op["item"]["kind"] == "agent" => {
                            self.text = op["item"]["text"].as_str().unwrap_or("").to_string()
                        }
                        Some("text") => self.text.push_str(op["add"].as_str().unwrap_or("")),
                        _ => {}
                    }
                }
                if let Some(s) = ev.data.get("meta").and_then(|m| m["state"].as_str()) {
                    self.state = s.to_string();
                }
            }
        })
        .await
        .expect("in time");
    }
}

async fn ends(pid: u32) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the process ends within 10 s");
}

fn stub_pid(folder: &Path) -> u32 {
    std::fs::read_to_string(folder.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

async fn chat(c: &HubClient, folder: &Path) -> Seen {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    let key = r["chat"].as_str().unwrap().to_string();
    let (_, events) = c.subscribe_chat(&key).await.unwrap();
    Seen {
        key,
        events,
        state: String::new(),
        text: String::new(),
        deltas: 0,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_chats_work_at_once_apart() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let (fa, fb) = (dir.path().join("a"), dir.path().join("b"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let mut a = chat(&c, &fa).await;
    let mut b = chat(&c, &fb).await;
    a.until(|s| s.state == "idle").await;
    b.until(|s| s.state == "idle").await;

    // Both answer at once: each its own long answer, on its own stream.
    for k in [&a.key, &b.key] {
        c.call_raw("chat.send", json!({"chat": k, "text": "slow please"}))
            .await
            .unwrap();
    }
    a.until(|s| s.state == "running" && s.text.contains("slow line 2"))
        .await;
    b.until(|s| s.state == "running" && s.text.contains("slow line 2"))
        .await;
    let list = c.call_raw("chats.list", json!({})).await.unwrap();
    assert!(
        list.as_array()
            .unwrap()
            .iter()
            .all(|r| r["state"] == "running"),
        "both at work: {list}"
    );

    // One is closed: its agent ends; the other goes on writing.
    let agent_a = stub_pid(&fa);
    c.call_raw("chat.close", json!({"chat": a.key, "stop": true}))
        .await
        .unwrap();
    ends(agent_a).await;
    let after = b.deltas;
    b.until(|s| s.deltas >= after + 3).await;
    assert_eq!(b.state, "running", "the other chat is still at work");
    assert!(pid_alive(stub_pid(&fb)));

    // The hub does not stop while an agent works ...
    let r = c
        .call_raw("hub.stop", json!({"ifIdle": true}))
        .await
        .unwrap();
    assert_eq!(
        (&r["stopping"], &r["working"]),
        (&json!(false), &json!(1)),
        "{r}"
    );
    // ... and does once none does.
    c.call_raw("chat.stop", json!({"chat": b.key}))
        .await
        .unwrap();
    b.until(|s| s.state == "idle").await;
    let hub = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    drop((a, b));
    let r = c
        .call_raw("hub.stop", json!({"ifIdle": true}))
        .await
        .unwrap();
    assert_eq!(r["stopping"], true, "{r}");
    c.close().await;
    drop(c);
    ends(hub).await;
}
