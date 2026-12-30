//! The limit history (plan/18 §1 "Kayıt", item 0zx3k0): every change of a limit is a line with
//! who made it, from where, its old and new value and how it was approved; `limits.history`
//! says them, `limits.undo` takes a line's limit back in one call, and a new hub has them all.
//! An agent can neither read nor undo them. Only a scratch data root.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::Duration;

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1"),
    );
    o
}

async fn call(c: &HubClient, op: &str, args: Value) -> Result<Value, String> {
    c.call_raw(op, args)
        .await
        .inspect(|v| assert_eq!(faustian_proto::check_data(op, Some(v)), "", "{op}"))
        .map_err(|e| e.to_string())
}

async fn lines(c: &HubClient, args: Value) -> Vec<Value> {
    call(c, "limits.history", args).await.unwrap()["changes"]
        .as_array()
        .unwrap()
        .clone()
}

/// A line without its time: what the test can say of it.
fn timeless(mut v: Value) -> Value {
    assert!(v["at"].as_u64().is_some_and(|at| at > 0), "{v}");
    v.as_object_mut().unwrap().remove("at");
    v
}

/// Stops the hub and waits for its process to end.
async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_limit_change_is_a_line_and_each_line_is_undone_in_one_call() {
    let dir = tempfile::Builder::new()
        .prefix("flh")
        .tempdir_in(if cfg!(unix) {
            std::path::PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        })
        .unwrap();
    let dir = guard::Scratch::new(dir);
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();
    assert_eq!(lines(&c, json!({})).await, Vec::<Value>::new());

    call(
        &c,
        "limits.set",
        json!({"key": "chats.sleepAfterMinutes", "value": 30}),
    )
    .await
    .unwrap();
    call(
        &c,
        "limits.set",
        json!({"key": "phone.outbox", "values": [1024, 14]}),
    )
    .await
    .unwrap();
    call(
        &c,
        "limits.set",
        json!({"key": "chats.sleepAfterMinutes", "value": 45}),
    )
    .await
    .unwrap();
    // Refused, or the value it already has: no line.
    assert!(
        call(
            &c,
            "limits.set",
            json!({"key": "chats.sleepAfterMinutes", "value": 2000})
        )
        .await
        .is_err()
    );
    call(
        &c,
        "limits.set",
        json!({"key": "chats.sleepAfterMinutes", "value": 45}),
    )
    .await
    .unwrap();
    call(&c, "limits.reset", json!({"key": "crash.send"}))
        .await
        .unwrap();
    let line = |id: u64, key: &str, old: Value, new: Value| {
        json!({"id": id, "key": key, "who": "owner", "from": "client", "approval": "owner",
            "old": old, "new": new})
    };
    let all: Vec<Value> = lines(&c, json!({}))
        .await
        .into_iter()
        .map(timeless)
        .collect();
    assert_eq!(
        all,
        [
            line(1, "chats.sleepAfterMinutes", json!([]), json!([30])),
            line(2, "phone.outbox", json!([]), json!([1024, 14])),
            line(3, "chats.sleepAfterMinutes", json!([30]), json!([45])),
        ]
    );
    let sleep: Vec<u64> = lines(&c, json!({"key": "chats.sleepAfterMinutes"}))
        .await
        .iter()
        .map(|l| l["id"].as_u64().unwrap())
        .collect();
    assert_eq!(sleep, [1, 3]);
    let err = call(&c, "limits.history", json!({"key": "nope.nothing"}))
        .await
        .unwrap_err();
    assert!(err.contains("no limit"), "{err}");

    // One call takes a line's limit back to its old value, and is a line of its own.
    let back = call(&c, "limits.undo", json!({"id": 3})).await.unwrap()["limit"].clone();
    assert_eq!(back["parts"][0]["value"], 30);
    let back = call(&c, "limits.undo", json!({"id": 2})).await.unwrap()["limit"].clone();
    assert_eq!(back["set"], false, "back to its default");
    let err = call(&c, "limits.undo", json!({"id": 99}))
        .await
        .unwrap_err();
    assert!(err.contains("no change 99"), "{err}");

    // A new hub has the lines and the values they left.
    stop(c, &root).await;
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let all: Vec<Value> = lines(&c, json!({}))
        .await
        .into_iter()
        .map(timeless)
        .collect();
    let mut undo3 = line(4, "chats.sleepAfterMinutes", json!([45]), json!([30]));
    undo3["undoes"] = json!(3);
    let mut undo2 = line(5, "phone.outbox", json!([1024, 14]), json!([]));
    undo2["undoes"] = json!(2);
    assert_eq!(&all[3..], [undo3, undo2]);
    let row = call(&c, "limits.list", json!({"key": "chats.sleepAfterMinutes"}))
        .await
        .unwrap()["limits"][0]
        .clone();
    assert_eq!(row["parts"][0]["value"], 30);
    // The file keeps numbers and fixed words: nothing of the machine it runs on.
    let file = std::fs::read_to_string(root.path().join("limits.json")).unwrap();
    assert!(
        !file.contains('/') && !file.contains('\\'),
        "no path in the file: {file}"
    );
    let _ = c.call_raw("hub.stop", json!({})).await;
}

#[test]
fn an_agent_cannot_read_or_undo_the_limit_history() {
    for name in ["limits.history", "limits.undo"] {
        let op = faustian_proto::op(name).unwrap();
        assert!(!op.agents, "{name}");
        assert!(faustiand::mcp::agent_refusal(op).is_some(), "{name}");
    }
}
