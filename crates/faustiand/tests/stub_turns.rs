//! The stand-in agent's turns, as Claude's adapter would send them, come out of `chat.subscribe`
//! as the right items: thinking, tool calls that start, run, end or fail, an edit with its diff,
//! a long output cut, a plan, and a turn that fails midway (or whose agent dies midway), its
//! open tool call ended. The items rebuilt from the subscription's deltas are the page's, and
//! each is one of the schema's.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::{EventStream, StreamItem};
use faustian_proto::generated::types::Item;
use serde_json::{Value, json};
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
    fn new(page: &Value) -> Self {
        assert_eq!(page["first"], 0, "the whole chat in the page");
        Kept {
            items: page["items"].as_array().unwrap().clone(),
            meta: page["meta"].clone(),
        }
    }

    fn apply(&mut self, d: &Value) {
        for op in d["ops"].as_array().unwrap() {
            match op["op"].as_str() {
                Some("upsert") => {
                    let n = op["item"]["n"].as_u64().unwrap() as usize;
                    assert!(n <= self.items.len(), "an item after the last: {op}");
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
                    assert_eq!(
                        op["at"].as_u64().unwrap(),
                        was.encode_utf16().count() as u64,
                        "text added at its end"
                    );
                    self.items[n][field] = json!(format!("{was}{}", op["add"].as_str().unwrap()));
                }
                other => panic!("an op this test does not know: {other:?}"),
            }
        }
        assert_eq!(d["total"].as_u64().unwrap() as usize, self.items.len());
        if let Some(m) = d.get("meta") {
            self.meta = m.clone();
        }
    }

    /// Applies deltas until `done` holds.
    async fn until(&mut self, events: &mut EventStream, done: impl Fn(&Kept) -> bool) {
        tokio::time::timeout(Duration::from_secs(20), async {
            while !done(self) {
                match events.next().await.expect("the stream goes on") {
                    StreamItem::Event(ev) => self.apply(&Value::Object(ev.data)),
                    other => panic!("only deltas here: {other:?}"),
                }
            }
        })
        .await
        .expect("in time")
    }

    fn turn(&self, from: usize) -> Vec<&str> {
        self.items[from..]
            .iter()
            .map(|i| i["kind"].as_str().unwrap())
            .collect()
    }

    fn tool(&self, id: &str) -> &Value {
        self.items
            .iter()
            .find(|i| i["kind"] == "tool" && i["toolId"] == id)
            .unwrap_or_else(|| panic!("tool {id}"))
    }
}

/// The page now: the same items as the subscriber kept (but `rev`), each one of the schema's.
async fn same_as_page(c: &HubClient, chat: &str, kept: &Kept) {
    let page = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 200}))
        .await
        .unwrap();
    // A text op carries no `rev` (the hub raises it for each append), so `rev` is left out.
    let no_rev = |l: &[Value]| -> Vec<Value> {
        l.iter()
            .map(|i| {
                let mut i = i.clone();
                i.as_object_mut().unwrap().remove("rev");
                i
            })
            .collect()
    };
    assert_eq!(
        no_rev(page["items"].as_array().unwrap()),
        no_rev(&kept.items)
    );
    for i in &kept.items {
        serde_json::from_value::<Item>(i.clone())
            .unwrap_or_else(|e| panic!("not a schema item ({e}): {i}"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_real_agents_turns_come_out_of_the_subscription_as_their_items() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if p["meta"]["state"] == "idle" {
                break;
            }
        }
    })
    .await
    .expect("the first answer");
    let (page, mut events) = c.subscribe_chat(&chat).await.unwrap();
    let mut kept = Kept::new(&page);
    let idle = |k: &Kept| k.meta["state"] == "idle";

    // Thinking, a plan, tool calls (a command, an edit, one that fails, one with a long output,
    // an edit of two diffs whose lines are not said) and the answer.
    let from = kept.items.len();
    let prompt = "think make-plan run-tools tool-error long-output long-edit";
    c.call_raw("chat.send", json!({"chat": chat, "text": prompt}))
        .await
        .unwrap();
    kept.until(&mut events, |k| k.meta["state"] == "running")
        .await;
    kept.until(&mut events, idle).await;
    assert_eq!(
        kept.turn(from),
        [
            "user", "thought", "plan", "tool", "tool", "tool", "tool", "tool", "agent"
        ]
    );
    assert_eq!(kept.items[from + 1]["text"], "Let me look at the code.");
    let plan = &kept.items[from + 2]["entries"];
    assert_eq!(plan.as_array().unwrap().len(), 3);
    assert_eq!(
        plan[0]["done"], true,
        "the plan's update changed it in place"
    );
    let ls = kept.tool("toolu_ls");
    assert_eq!(ls["status"], "completed", "started, ran, ended");
    assert_eq!(ls["output"], "file-a\nfile-b");
    let edit = kept.tool("toolu_edit");
    assert_eq!(
        edit["diffs"],
        json!([{"path": "/work/notes.md", "oldText": "old", "newText": "new"}])
    );
    assert_eq!(
        edit["locations"],
        json!([{"path": "/work/notes.md", "line": 2}])
    );
    let fail = kept.tool("toolu_fail");
    assert_eq!(fail["status"], "failed");
    assert_eq!(
        fail["output"],
        "error[E0425]: cannot find value `x` in this scope"
    );
    let long = kept.tool("toolu_long")["output"].as_str().unwrap();
    assert!(
        long.ends_with("\n… (5000 more characters)"),
        "cut: {}",
        &long[long.len() - 40..]
    );
    assert_eq!(
        long.chars().count(),
        20_000 + "\n… (5000 more characters)".chars().count()
    );
    let unsaid = kept.tool("toolu_long_edit");
    assert_eq!(
        unsaid["locations"],
        json!([{"path": "/work/long.md"}]),
        "no line said"
    );
    let diffs = unsaid["diffs"].as_array().unwrap();
    assert_eq!(diffs.len(), 2);
    assert_eq!(diffs[0]["newText"].as_str().unwrap().lines().count(), 700);
    assert_eq!(diffs[1]["path"], "/work/where.md");
    assert_eq!(kept.items[from + 8]["text"], format!("echo: {prompt}"));
    assert_eq!(kept.meta["outcome"], "done");
    same_as_page(&c, &chat, &kept).await;

    // A notice of the adapter's ("Model fallback"): its own item, not words of the answer (the
    // hub says it takes notices), its words as they came for the window to say.
    let from = kept.items.len();
    c.call_raw("chat.send", json!({"chat": chat, "text": "say-notice"}))
        .await
        .unwrap();
    kept.until(&mut events, |k| k.meta["state"] == "running")
        .await;
    kept.until(&mut events, idle).await;
    assert_eq!(kept.turn(from), ["user", "notice", "agent"]);
    let notice = &kept.items[from + 1];
    assert_eq!(
        (&notice["code"], &notice["args"], &notice["text"]),
        (
            &json!("agent_notice"),
            &json!({"severity": "warning", "title": "Model fallback",
                "description": "Opus is busy, so Sonnet answers."}),
            &json!("Model fallback: Opus is busy, so Sonnet answers.")
        )
    );
    assert_eq!(
        kept.items[from + 2]["text"],
        "echo: say-notice",
        "the answer is its own"
    );
    same_as_page(&c, &chat, &kept).await;

    // MCP servers that did not start: one line, each server once, by name only (the agent's
    // words on why may carry a path), those that need a sign-in apart.
    let from = kept.items.len();
    c.call_raw("chat.send", json!({"chat": chat, "text": "say-mcp"}))
        .await
        .unwrap();
    kept.until(&mut events, |k| k.meta["state"] == "running")
        .await;
    kept.until(&mut events, idle).await;
    assert_eq!(kept.turn(from), ["user", "mcp", "agent"]);
    let line = &kept.items[from + 1];
    assert_eq!(
        (&line["failed"], &line["auth"]),
        (
            &json!([{"name": "pg"}, {"name": "db"}, {"name": "web"}]),
            &json!([{"name": "linear"}])
        ),
        "{line}"
    );
    for word in ["/home", "spawn", "127.0.0.1", "unavailable"] {
        assert!(!line.to_string().contains(word), "{word} in {line}");
    }
    same_as_page(&c, &chat, &kept).await;

    // A turn that fails midway: what came before stays, its tool call is over, a notice says why.
    let from = kept.items.len();
    c.call_raw("chat.send", json!({"chat": chat, "text": "fail-midway"}))
        .await
        .unwrap();
    kept.until(&mut events, |k| k.meta["state"] == "running")
        .await;
    kept.until(&mut events, idle).await;
    assert_eq!(kept.turn(from), ["user", "agent", "tool", "notice"]);
    assert_eq!(kept.items[from + 1]["text"], "Working on it");
    assert_eq!(
        kept.tool("toolu_mid")["status"],
        "failed",
        "not left running"
    );
    assert_eq!(
        kept.items[from + 3]["text"],
        "the turn failed: the agent answered with error -32603: API Error: Connection error."
    );
    // The window can say it in the user's language: a code, and the error as it came.
    assert_eq!(
        (&kept.items[from + 3]["code"], &kept.items[from + 3]["args"]),
        (
            &json!("turn_failed"),
            &json!({"error": "the agent answered with error -32603: API Error: Connection error."})
        )
    );
    assert_eq!(kept.meta["outcome"], "interrupted");
    same_as_page(&c, &chat, &kept).await;

    // An agent that dies midway: the same, and the chat failed.
    let from = kept.items.len();
    c.call_raw("chat.send", json!({"chat": chat, "text": "die-midway"}))
        .await
        .unwrap();
    kept.until(&mut events, |k| k.meta["state"] == "failed")
        .await;
    assert_eq!(kept.turn(from), ["user", "agent", "tool", "notice"]);
    assert_eq!(
        kept.tool("toolu_die")["status"],
        "failed",
        "not left running"
    );
    assert!(
        kept.items[from + 3]["text"]
            .as_str()
            .unwrap()
            .starts_with("the agent process exited (code 3)"),
        "{}",
        kept.items[from + 3]
    );
    assert_eq!(kept.items[from + 3]["code"], "agent_exited");
    assert_eq!(kept.items[from + 3]["args"]["code"], 3);
    same_as_page(&c, &chat, &kept).await;
    drop(events);
    stop(c, &root).await;
}
