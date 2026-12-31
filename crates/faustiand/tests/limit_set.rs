//! Setting the limit registry (plan/18 §1, item 0zx3k0): `limits.set` and `limits.reset` from
//! the app or the CLI. A value out of its range is refused, the words naming the range, never
//! clipped; a value set applies at once and is kept in the data root, so a new hub has it; an
//! agent cannot set one (until the owner's card comes, agents only read). A protective or
//! security row (K, G) is loosened by the proven window only (plan/19-pencere-kaniti-tr.md §3);
//! the CLI, or a window that did not start the hub, tightens it at once and is refused a
//! loosening (`proven_window_only`), by set, reset or undo alike. Only a scratch data root.

mod guard;
mod window;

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

async fn set(c: &HubClient, args: Value) -> Result<Value, String> {
    c.call_raw("limits.set", args)
        .await
        .map(|v| {
            assert_eq!(faustian_proto::check_data("limits.set", Some(&v)), "");
            v["limit"].clone()
        })
        .map_err(|e| e.to_string())
}

async fn row(c: &HubClient, key: &str) -> Value {
    c.call_raw("limits.list", json!({"key": key}))
        .await
        .unwrap()["limits"][0]
        .clone()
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
async fn a_limit_set_in_its_range_applies_at_once_and_a_new_hub_keeps_it() {
    let dir = tempfile::Builder::new()
        .prefix("fls")
        .tempdir_in(if cfg!(unix) {
            std::path::PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        })
        .unwrap();
    let dir = guard::Scratch::new(dir);
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(window::proven(opts(&root)))
        .await
        .unwrap();

    // One value, at once.
    let got = set(&c, json!({"key": "chats.sleepAfterMinutes", "value": 30}))
        .await
        .unwrap();
    assert_eq!(
        (&got["set"], &got["parts"][0]["value"]),
        (&json!(true), &json!(30))
    );
    assert_eq!(row(&c, "chats.sleepAfterMinutes").await, got);
    // Out of its range: refused, naming it, and the value stays.
    let err = set(&c, json!({"key": "chats.sleepAfterMinutes", "value": 2000}))
        .await
        .unwrap_err();
    assert!(
        err.contains("chats.sleepAfterMinutes: 2000 is outside 0–1440 min"),
        "{err}"
    );
    assert_eq!(
        row(&c, "chats.sleepAfterMinutes").await["parts"][0]["value"],
        30
    );
    // Parts, a choice by its word, a list.
    set(&c, json!({"key": "phone.outbox", "values": [1024, 14]}))
        .await
        .unwrap();
    let crash = set(&c, json!({"key": "crash.send", "choice": "never"}))
        .await
        .unwrap();
    assert_eq!(crash["parts"][0]["value"], 2);
    let err = set(&c, json!({"key": "crash.send", "choice": "maybe"}))
        .await
        .unwrap_err();
    assert!(err.contains("is not one of ask, always, never"), "{err}");
    set(&c, json!({"key": "accounts.quotaWarn", "values": [70, 90]}))
        .await
        .unwrap();
    // What it takes, and a key there is not.
    let err = set(&c, json!({"key": "phone.outbox", "value": 1024}))
        .await
        .unwrap_err();
    assert!(
        err.contains("phone.outbox takes 2 values: size, age"),
        "{err}"
    );
    let err = set(&c, json!({"key": "nope.nothing", "value": 1}))
        .await
        .unwrap_err();
    assert!(err.contains("not a limit of the registry"), "{err}");
    let err = set(&c, json!({"key": "chats.sleepAfterMinutes"}))
        .await
        .unwrap_err();
    assert!(err.contains("one of value, values or choice"), "{err}");

    // A new hub has them all.
    stop(c, &root).await;
    let c = HubClient::connect(window::proven(opts(&root)))
        .await
        .unwrap();
    assert_eq!(
        row(&c, "chats.sleepAfterMinutes").await["parts"][0]["value"],
        30
    );
    let outbox = row(&c, "phone.outbox").await;
    assert_eq!(
        (&outbox["parts"][0]["value"], &outbox["parts"][1]["value"]),
        (&json!(1024), &json!(14))
    );
    assert_eq!(row(&c, "crash.send").await["parts"][0]["value"], 2);
    assert_eq!(
        row(&c, "accounts.quotaWarn").await["list"]["value"],
        json!([70, 90])
    );

    // Reset: the default, kept too.
    let back = c
        .call_raw("limits.reset", json!({"key": "chats.sleepAfterMinutes"}))
        .await
        .unwrap()["limit"]
        .clone();
    assert_eq!(
        (&back["set"], &back["parts"][0]["value"]),
        (&json!(false), &json!(15))
    );
    stop(c, &root).await;
    let c = HubClient::connect(window::proven(opts(&root)))
        .await
        .unwrap();
    assert_eq!(row(&c, "chats.sleepAfterMinutes").await["set"], false);

    // Not the proven window: the CLI, and a ui with no window key. A neutral row and a tighter
    // value apply at once; a looser one of a K or G row is refused, and the value stays.
    for role in [faustian_proto::Role::Cli, faustian_proto::Role::Ui] {
        let mut o = opts(&root);
        o.link.role = role;
        let other = HubClient::connect(o).await.unwrap();
        set(
            &other,
            json!({"key": "chats.sleepAfterMinutes", "value": 20}),
        )
        .await
        .unwrap();
        // "Agents may start agents": ask → no is tighter.
        let no = set(&other, json!({"key": "agents.nestedStart", "choice": "no"}))
            .await
            .unwrap();
        assert_eq!(no["parts"][0]["value"], 1, "{role:?}");
        let line = c
            .call_raw("limits.history", json!({"key": "agents.nestedStart"}))
            .await
            .unwrap()["changes"]
            .as_array()
            .and_then(|l| l.last())
            .map(|l| l["id"].clone())
            .expect("its line");
        let refused = |r: Result<Value, faustian_link::LinkError>| match r {
            Err(faustian_link::LinkError::Hub {
                code: Some(code),
                detail: Some(d),
                ..
            }) => (code, d["code"].clone(), d["args"]["op"].clone()),
            other => panic!("{role:?}: not refused: {other:?}"),
        };
        let looser = [
            (
                "limits.set",
                json!({"key": "agents.nestedStart", "choice": "ask"}),
            ),
            ("limits.reset", json!({"key": "agents.nestedStart"})),
            ("limits.undo", json!({"id": line})),
            (
                "limits.set",
                json!({"key": "cli.unattendedAutoApprove", "choice": "on"}),
            ),
        ];
        for (op, args) in looser {
            assert_eq!(
                refused(other.call_raw(op, args.clone()).await),
                (
                    faustian_proto::ErrorCode::Refused,
                    json!("proven_window_only"),
                    json!(op)
                ),
                "{role:?} {args}"
            );
        }
        assert_eq!(row(&c, "agents.nestedStart").await["parts"][0]["value"], 1);
        assert_eq!(
            row(&c, "cli.unattendedAutoApprove").await["parts"][0]["value"],
            0
        );
        other.close().await;
        // The proven window loosens it.
        c.call_raw("limits.reset", json!({"key": "agents.nestedStart"}))
            .await
            .unwrap();
    }
    let on = set(
        &c,
        json!({"key": "cli.unattendedAutoApprove", "choice": "on"}),
    )
    .await
    .unwrap();
    assert_eq!(on["parts"][0]["value"], 1);
    let _ = c.call_raw("hub.stop", json!({})).await;
}

#[test]
fn an_agent_cannot_set_or_reset_a_limit() {
    for name in ["limits.set", "limits.reset"] {
        let op = faustian_proto::op(name).unwrap();
        assert!(!op.agents, "{name}");
        assert!(faustiand::mcp::agent_refusal(op).is_some(), "{name}");
    }
}
