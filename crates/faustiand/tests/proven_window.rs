//! Every op the hub's op table gives to the app alone (`grant: "ui"`, `faustian_proto::OPS`) goes
//! through the hub's proven-window gate (plan/19-pencere-kaniti-tr.md §3): the CLI, an outside
//! client and a `ui` connection that did not start the hub are refused `proven_window_only`
//! naming the op, whatever the op, and the proven window, making the same call, is not. An op added to the table with that grant and
//! no gate fails here by name. The outside MCP clients' ops (`mcpClients.*`) are the user's
//! terminal's too (plan/19 §3c: listed with no card, changed on an owner card); the CLI is not
//! asked for them here. An item's decisions (vcr45a) are the owner's too, but their grant
//! is `projects`/`items`, so the scan does not find them: they are counted here one by one.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::LinkError;
use faustian_proto::{ErrorCode, OPS, Role};
use serde_json::{Value, json};
use std::time::Duration;

fn scratch() -> guard::Scratch {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    let dir = tempfile::Builder::new()
        .prefix("fw")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    let dir = tempfile::tempdir().unwrap();
    guard::Scratch::new(dir)
}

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

/// The ops the table gives to the app alone.
fn ui_ops() -> Vec<&'static str> {
    OPS.iter()
        .filter(|o| o.grant == "ui")
        .map(|o| o.name)
        .collect()
}

/// Whether the call was refused by the gate: `proven_window_only`, naming `op`.
fn gated(r: &Result<Value, LinkError>, op: &str) -> bool {
    matches!(
        r,
        Err(LinkError::Hub { code: Some(ErrorCode::Refused), detail: Some(d), .. })
            if d.get("code") == Some(&json!("proven_window_only"))
                && d.get("args").and_then(|a| a.get("op")) == Some(&json!(op))
    )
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

#[tokio::test(flavor = "multi_thread")]
async fn every_op_of_the_app_alone_is_the_proven_windows_only() {
    let ops = ui_ops();
    // The table read right: the terminals, the outside clients and the editor's claims are the
    // app's alone.
    for op in [
        "term.open",
        "term.input",
        "mcpClients.add",
        "reach.set",
        "editor.claim",
        "editor.release",
    ] {
        assert!(ops.contains(&op), "{op} in {ops:?}");
    }

    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut first = opts(&root, Role::Cli);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let client = HubClient::connect(opts(&root, Role::Client)).await.unwrap();
    let app = HubClient::connect(window::window(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    // A window with no key: it read the cookie, it did not start the hub.
    let other = HubClient::connect(opts(&root, Role::Ui)).await.unwrap();

    // The same call from each: the gate refuses the CLI and the unproven window, and lets the
    // proven one through (to the op's own answer, or its own refusal of empty arguments), so a
    // gate that refused everyone would fail here too.
    for op in &ops {
        for (who, c) in [
            ("cli", &cli),
            ("outside client", &client),
            ("unproven ui", &other),
        ] {
            // The outside MCP clients are the user's terminal's too (plan/19 §3c): listed with no
            // card, changed on an owner card (`tests/mcp_clients.rs`).
            if who == "cli" && op.starts_with("mcpClients.") {
                continue;
            }
            let r = c.call_raw(op, json!({})).await;
            assert!(gated(&r, op), "{op} from the {who}: {r:?}");
        }
        let r = app.call_raw(op, json!({})).await;
        assert!(!gated(&r, op), "{op} from the proven window: {r:?}");
    }
    // The editor's claims are not answered yet; the gate is there before them, and the proven
    // window passes it.
    for op in ["editor.claim", "editor.release"] {
        let r = app.call_raw(op, json!({})).await;
        assert!(
            matches!(
                &r,
                Err(LinkError::Hub {
                    code: Some(ErrorCode::UnknownOp),
                    ..
                })
            ),
            "{op} from the proven window: {r:?}"
        );
    }
    // What it may read it gets.
    for op in ["term.list", "mcpClients.list"] {
        let r = app.call_raw(op, json!({})).await;
        assert!(r.is_ok(), "{op} from the proven window: {r:?}");
    }

    // An item's decisions (vcr45a), one by one: the grant is not `ui`, the gate is the same.
    let item = |extra: Value| {
        let mut a = json!({"project": "p", "item": "x"});
        a.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        a
    };
    let decisions = [
        ("item.accept", item(json!({}))),
        ("item.reopen", item(json!({"comment": "again"}))),
        ("item.drop", item(json!({}))),
        ("item.setStatus", item(json!({"status": "accepted"}))),
        ("item.setStatus", item(json!({"status": "reopened"}))),
        ("item.setStatus", item(json!({"status": "dropped"}))),
    ];
    for (op, args) in &decisions {
        assert!(!ops.contains(op), "{op} is in the scan now: count it there");
        for (who, c) in [
            ("cli", &cli),
            ("outside client", &client),
            ("unproven ui", &other),
        ] {
            let r = c.call_raw(op, args.clone()).await;
            assert!(gated(&r, op), "{op} {args} from the {who}: {r:?}");
        }
        let r = app.call_raw(op, args.clone()).await;
        assert!(!gated(&r, op), "{op} {args} from the proven window: {r:?}");
    }
    // A status that is not a decision stays open to the terminal.
    let r = cli
        .call_raw("item.setStatus", item(json!({"status": "done"})))
        .await;
    assert!(
        !gated(&r, "item.setStatus"),
        "item.setStatus done from the cli: {r:?}"
    );

    other.close().await;
    client.close().await;
    app.close().await;
    stop(cli, &root).await;
}
