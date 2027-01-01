//! The limit registry over the hub (plan/18, item 0zx3k0): `limits.list` says every limit with
//! its class, default, range, unit and the value that applies now, or the one named; a value
//! set shows at once. It is the app's and the CLI's: an agent reads limits with MCP
//! `get_limits` (g19yb1's), not this. Only a scratch data root.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use serde_json::{Value, json};

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_OPS", "1"),
    );
    o
}

async fn listed(c: &HubClient, args: Value) -> Vec<Value> {
    let got = c.call_raw("limits.list", args).await.unwrap();
    assert_eq!(
        faustian_proto::check_data("limits.list", Some(&got)),
        "",
        "the answer is the schema's"
    );
    got["limits"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_limit_is_listed_with_its_value_and_a_value_set_shows_at_once() {
    let dir = tempfile::Builder::new()
        .prefix("flr")
        .tempdir_in(if cfg!(unix) {
            std::path::PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        })
        .unwrap();
    let dir = guard::Scratch::new(dir);
    let root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(opts(&root)).await.unwrap();

    let all = listed(&c, json!({})).await;
    assert_eq!(all.len(), faustiand::limits::registry::ROWS.len());
    assert!(all.iter().all(|r| r["set"] == false), "nothing set yet");
    let row = |rows: &[Value], key: &str| {
        rows.iter()
            .find(|r| r["key"] == key)
            .cloned()
            .unwrap_or_else(|| panic!("no {key}"))
    };
    assert_eq!(
        row(&all, "agents.autoRelay"),
        json!({"key": "agents.autoRelay", "class": "protective", "set": false,
            "parts": [{"unit": "messages", "default": 8, "min": 1, "max": 50, "value": 8}]})
    );

    // Set (as the tests set it until the registry's own set comes): it shows at once.
    c.call_raw(
        "test.limit",
        json!({"key": "chats.sleepAfterMinutes", "value": 30}),
    )
    .await
    .unwrap();
    let one = listed(&c, json!({"key": "chats.sleepAfterMinutes"})).await;
    assert_eq!(one.len(), 1);
    assert_eq!(
        (&one[0]["set"], &one[0]["parts"][0]["value"]),
        (&json!(true), &json!(30))
    );

    // A limit there is not.
    let err = c
        .call_raw("limits.list", json!({"key": "nope.nothing"}))
        .await
        .unwrap_err();
    assert!(
        err.to_string().contains("no limit \"nope.nothing\""),
        "{err}"
    );
    let _ = c.call_raw("hub.stop", json!({})).await;
}

/// An agent reads the limits with its chat's token through MCP get_limits (plan/18), and
/// changes one only through set_limit (its own op, on the owner's card for a protective or
/// security one): no other op of the registry is a tool, nor an agent's.
#[test]
fn an_agent_cannot_list_the_limits_with_its_chats_token() {
    let op = faustian_proto::op("limits.list").unwrap();
    assert!(op.agents);
    assert_eq!(op.tool, Some("get_limits"));
    assert_eq!(faustiand::mcp::agent_refusal(op), None);
    for o in faustian_proto::OPS
        .iter()
        .filter(|o| o.name.starts_with("limits."))
    {
        match o.name {
            "limits.list" => {}
            "limits.agentSet" => {
                assert_eq!(o.tool, Some("set_limit"));
                assert_eq!(faustiand::mcp::agent_refusal(o), None);
            }
            _ => {
                assert!(o.tool.is_none(), "{} is a tool", o.name);
                assert!(faustiand::mcp::agent_refusal(o).is_some(), "{}", o.name);
            }
        }
    }
}
