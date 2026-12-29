//! Every op the op table gives to the app alone (`grant: "ui"` in `schema/ops.json`) goes through
//! the hub's proven-window gate (plan/19-pencere-kaniti-tr.md §3): the CLI and a `ui` connection
//! that did not start the hub are refused `proven_window_only`, whatever the op. An op added to
//! the table with that grant and no gate fails here.

mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::LinkError;
use faustian_proto::{ErrorCode, Role};
use serde_json::{Value, json};
use std::time::Duration;

/// The op table, as the hub's own `hub.ops` has it.
const OPS_JSON: &str = include_str!("../../../schema/ops.json");

fn scratch() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fw")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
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
fn ui_ops() -> Vec<String> {
    let table: Value = serde_json::from_str(OPS_JSON).expect("schema/ops.json");
    table["ops"]
        .as_array()
        .expect("ops")
        .iter()
        .filter(|o| o["grant"] == "ui")
        .map(|o| o["name"].as_str().expect("an op's name").to_owned())
        .collect()
}

/// The refusal's code and its detail's code, or `None` when the call was not refused.
fn refusal(r: &Result<Value, LinkError>) -> Option<(Option<ErrorCode>, Value)> {
    match r {
        Err(LinkError::Hub { code, detail, .. }) => Some((
            *code,
            detail
                .as_ref()
                .map_or(Value::Null, |d| d.get("code").cloned().unwrap_or_default()),
        )),
        _ => None,
    }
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
    // The table read right: the terminals and the outside clients are the app's alone.
    for op in ["term.open", "term.input", "mcpClients.add", "reach.set"] {
        assert!(ops.iter().any(|o| o == op), "{op} in {ops:?}");
    }

    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let mut first = opts(&root, Role::Cli);
    let key = window::key_for(&mut first);
    let cli = HubClient::connect(first).await.unwrap();
    let app = HubClient::connect(window::window(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    // A window with no key: it read the cookie, it did not start the hub.
    let other = HubClient::connect(opts(&root, Role::Ui)).await.unwrap();

    for op in &ops {
        for (who, c) in [("cli", &cli), ("unproven ui", &other)] {
            let r = c.call_raw(op, json!({})).await;
            assert_eq!(
                refusal(&r),
                Some((Some(ErrorCode::Refused), json!("proven_window_only"))),
                "{op} from the {who}: {r:?}"
            );
        }
    }

    // The proven window is let through: what it may read it gets.
    for op in ["term.list", "mcpClients.list"] {
        let r = app.call_raw(op, json!({})).await;
        assert!(r.is_ok(), "{op} from the proven window: {r:?}");
    }

    other.close().await;
    app.close().await;
    stop(cli, &root).await;
}
