//! HUB-15: what a v2 window answered, and where v3 has it. In v2 the hub asked the window that
//! owned a chat (`request {kind}`, answered by `remote/client.js` `answer()`, its agents' part
//! by `mcp-server/window.js` `answer()`, another computer's by `remote/machines-window.js`
//! `answer()`); a phone's `post` was one of `POSTABLE`'s message types (`remote/hub.js`). v3's
//! hub owns its chats, so no window is asked: each kind is a hub op, an MCP tool of the team
//! server, or a step inside the hub.
//!
//! The table below is the list. Its test checks it against this hub: every op it names is
//! served (not `UNKNOWN_OP`), every tool is the team server's, and what is still to come is
//! not served yet. When one of those lands, the test fails until its row moves to `Op`.
//!
//! A row still to come names its item on the board in its comment ("maddesi yok": none yet).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_link::LinkError;
use faustian_proto::ErrorCode;
use serde_json::json;
use std::collections::BTreeSet;
use std::time::Duration;

/// Where a v2 window's answer is in v3.
#[derive(Debug)]
enum Via {
    /// A hub op, served now.
    Op(&'static str),
    /// A tool of the team MCP server (`faustiand::mcp::tools`), for a chat's agent.
    Tool(&'static str),
    /// A step inside the hub: no client asks for it.
    Inside(&'static str),
    /// An op of the table (or every op with this prefix, ending in `.`) the hub does not serve
    /// yet. (A kind with no op in the table at all is no longer left: `moreItems`, the last,
    /// is the `more_items` card.)
    Later(&'static str),
}
use Via::*;

/// The kinds of `request` a v2 window answered, in the order of its three `answer()`s.
const V2_KINDS: &[&str] = &[
    // remote/client.js
    "full",
    "tail",
    "earlier",
    "post",
    "upload",
    "accounts",
    "folders",
    "previews",
    "file",
    "projects",
    "confirmDevice",
    "docker",
    "transcript",
    "itemChat",
    "itemDeliver",
    "start",
    // mcp-server/window.js (by way of remote/client.js)
    "outgoing",
    "message",
    "deliver",
    "reach",
    "stop",
    "decide",
    "startAgent",
    "setOption",
    "reveal",
    "close",
    "moreItems",
    "control",
    "browser",
    // remote/machines-window.js (client.js's default)
    "machineAccounts",
    "fileList",
    "machineMark",
];

/// Each kind and where v3 has it.
const KINDS: &[(&str, &[Via])] = &[
    // A chat's items for a phone: a page of them, then its deltas.
    ("full", &[Op("chat.page"), Op("chat.subscribe")]),
    ("tail", &[Op("chat.page")]),
    ("earlier", &[Op("chat.page")]),
    // What a phone or another computer did in a chat: its message types, in POST.
    ("post", &[Inside("one op for each of POST's message types")]),
    // A file a phone sent: an attachment of the message.
    ("upload", &[Op("chat.send")]),
    ("accounts", &[Op("accounts.list"), Tool("list_accounts")]),
    // The folders to start an agent in.
    ("folders", &[Op("places.list")]),
    // A chat's files and one of them, read only. Item: maddesi yok.
    ("previews", &[Later("file.list")]),
    ("file", &[Later("file.read")]),
    ("projects", &[Op("project.list"), Tool("list_projects")]),
    // Erasing or deleting a device, which only the user may allow. Item: va2qqd.
    (
        "confirmDevice",
        &[Later("device.erase"), Later("device.delete")],
    ),
    // The containers (xxn13c); the rest of them: items va2qqd (its services), zzkypd (more of
    // them). `docker.shell` is v3's, a terminal of the hub.
    (
        "docker",
        &[
            Op("docker.containers"),
            Later("docker.engines"),
            Later("docker.projects"),
            Later("docker.inspect"),
            Later("docker.logs"),
            Later("docker.stats"),
            Later("docker.images"),
            Later("docker.volumes"),
            Later("docker.networks"),
            Later("docker.start"),
            Later("docker.stop"),
            Later("docker.restart"),
            Later("docker.pause"),
            Later("docker.unpause"),
            Later("docker.composeUp"),
        ],
    ),
    ("transcript", &[Op("chat.read"), Tool("read_chat")]),
    // A work item's chat, opened or taken up again, and what is delivered into it.
    ("itemChat", &[Op("item.start"), Op("item.continue")]),
    (
        "itemDeliver",
        &[Inside("the projects service writes into the chat it owns")],
    ),
    ("start", &[Op("agent.start")]),
    // An agent's message: the sender's count of hops and whether it is its own work.
    (
        "outgoing",
        &[Inside("team.send counts the hops and checks the reach")],
    ),
    ("message", &[Tool("send_message"), Op("chat.send")]),
    // The reply to a message nobody waited for, as a new message in the sender's chat.
    (
        "deliver",
        &[Inside("team.wait and team.send deliver the reply")],
    ),
    // Asking the user before an agent reaches a chat it is not linked to: the reach card.
    ("reach", &[Op("reach.get"), Op("reach.set")]),
    ("stop", &[Tool("stop"), Op("chat.stop")]),
    ("decide", &[Op("permission.answer")]),
    ("startAgent", &[Tool("start_agent"), Op("agent.start")]),
    ("setOption", &[Tool("set_chat_option"), Op("chat.option")]),
    // The user's terminal brings a chat to the front. Item: maddesi yok.
    ("reveal", &[Later("chat.reveal")]),
    ("close", &[Op("chat.close")]),
    // Asking the user before an agent makes more work items than usual: the `more_items` card
    // in its chat, answered as a permission question. Item: dvvkc0.
    (
        "moreItems",
        &[
            Tool("create_items"),
            Tool("update_items"),
            Op("permission.answer"),
        ],
    ),
    // The user's terminal: automatic approval and a chat's setting.
    ("control", &[Op("chat.autoApprove"), Op("chat.option")]),
    // An agent's own web pages. Item: n7aczp.
    ("browser", &[Later("browser.")]),
    // Another computer's accounts and a chat folder's files there. Items: 2fv6gv (machine.*);
    // file.list maddesi yok.
    ("machineAccounts", &[Later("machine.")]),
    ("fileList", &[Later("file.list")]),
    // A chat started from another computer counts its turns with that computer's name: only a
    // caller from another computer marks them, and that comes with the computer links. Item:
    // 2fv6gv (machine.*).
    ("machineMark", &[Later("machine.")]),
];

/// The message types a phone could post in v2 (`POSTABLE`) and where v3 has each.
const POST: &[(&str, &[Via])] = &[
    ("send", &[Op("chat.send")]),
    ("cancel", &[Op("chat.stop")]),
    ("decide", &[Op("permission.answer")]),
    ("option", &[Op("chat.option")]),
    ("unqueue", &[Op("chat.unqueue")]),
    ("steerQueued", &[Op("chat.steer")]),
    ("autoApprove", &[Op("chat.autoApprove")]),
    ("signin", &[Op("accounts.signIn")]),
    ("link", &[Op("reach.set")]),
    ("mcpRefresh", &[Op("chat.mcpRefresh")]),
    ("restart", &[Op("chat.restart")]),
    // A balance card (a turn out of balance or credit, in the agent's own words): the free model
    // the agent lists, or another account (which answers the card).
    ("balanceFree", &[Op("chat.balanceFree")]),
    ("balanceOther", &[Op("chat.handover")]),
];

/// v2's `POSTABLE`, in its order.
const V2_POSTABLE: &[&str] = &[
    "send",
    "cancel",
    "decide",
    "option",
    "unqueue",
    "steerQueued",
    "autoApprove",
    "signin",
    "link",
    "mcpRefresh",
    "restart",
    "balanceFree",
    "balanceOther",
];

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fk")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// Whether this hub serves `op`: called with no arguments, it says anything but UNKNOWN_OP.
async fn served(c: &HubClient, op: &str) -> bool {
    let r = tokio::time::timeout(Duration::from_secs(10), c.call_raw(op, json!({})))
        .await
        .unwrap_or_else(|_| panic!("{op} answers"));
    !matches!(
        r,
        Err(LinkError::Hub {
            code: Some(ErrorCode::UnknownOp),
            ..
        })
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_kind_a_v2_window_answered_is_a_hub_op_a_tool_or_inside_the_hub() {
    let names = |rows: &[(&'static str, &[Via])]| -> Vec<&'static str> {
        rows.iter().map(|(k, _)| *k).collect()
    };
    assert_eq!(
        names(KINDS),
        V2_KINDS,
        "each of v2's kinds once, in its order"
    );
    assert_eq!(
        names(POST),
        V2_POSTABLE,
        "each of v2's POSTABLE once, in its order"
    );

    let tools: BTreeSet<String> = faustiand::mcp::tools()
        .as_array()
        .expect("a list of tools")
        .iter()
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect();
    let table: Vec<&str> = faustian_proto::OPS.iter().map(|o| o.name).collect();

    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    // The app's connection: every op a window's work needs is open to it.
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = faustian_proto::Role::Ui;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(o).await.unwrap();

    let mut wrong = Vec::new();
    for (kind, vias) in KINDS.iter().chain(POST) {
        assert!(!vias.is_empty(), "{kind}: where is it?");
        for via in *vias {
            match via {
                Op(op) => {
                    if !table.contains(op) {
                        wrong.push(format!("{kind}: {op} is no op of the table"));
                    } else if !served(&c, op).await {
                        wrong.push(format!("{kind}: {op} is not served"));
                    }
                }
                Tool(tool) => {
                    if !tools.contains(*tool) {
                        wrong.push(format!("{kind}: {tool} is no tool of the team server"));
                    }
                }
                Later(op) => {
                    let ops: Vec<&str> = match op.strip_suffix('.') {
                        Some(_) => table
                            .iter()
                            .copied()
                            .filter(|o| o.starts_with(op))
                            .collect(),
                        None => table.iter().copied().filter(|o| o == op).collect(),
                    };
                    if ops.is_empty() {
                        wrong.push(format!("{kind}: {op} is in no op of the table"));
                    }
                    for op in ops {
                        if served(&c, op).await {
                            wrong.push(format!("{kind}: {op} is served now: make it Op"));
                        }
                    }
                }
                Inside(what) => assert!(!what.is_empty(), "{kind}"),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}
