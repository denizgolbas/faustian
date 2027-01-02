//! Valid values of each type (schema/tests/samples.json) read into the generated Rust types and
//! written back give the same JSON, and pass the validator: the types and the checks agree.

use faustian_proto::generated::ops::*;
use faustian_proto::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

fn samples() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schema/tests/samples.json"
    ))
    .expect("samples.json");
    serde_json::from_str(&text).expect("JSON")
}

/// Numbers compared as JSON readers see them: 1 and 1.0 are the same number.
fn numbers(v: &Value) -> Value {
    match v {
        Value::Number(n) => serde_json::json!(n.as_f64()),
        Value::Array(a) => Value::Array(a.iter().map(numbers).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), numbers(x))).collect()),
        _ => v.clone(),
    }
}

fn same<T: DeserializeOwned + Serialize>(v: &Value, what: &str) {
    let typed: T = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{what}: {e}\n{v}"));
    let back = serde_json::to_value(&typed).expect("serialise");
    assert_eq!(numbers(&back), numbers(v), "{what}");
}

#[test]
fn samples_round_trip_through_the_types() {
    let s = samples();
    let t = &s["types"];
    for v in t["Msg"].as_array().unwrap() {
        same::<Msg>(v, "Msg");
        assert_eq!(validate("Msg", Some(v)), "");
    }
    for v in t["Item"].as_array().unwrap() {
        same::<Item>(v, "Item");
        assert_eq!(validate("Item", Some(v)), "");
    }
    for v in t["ChatPage"].as_array().unwrap() {
        same::<ChatPage>(v, "ChatPage");
    }
    for v in t["ChatDelta"].as_array().unwrap() {
        same::<ChatDelta>(v, "ChatDelta");
    }
    // An adapter's notice: its words as they came, for the window to say.
    let notice = serde_json::json!({"kind": "notice", "id": "i3", "code": "agent_notice",
        "args": {"severity": "warning", "title": "Model fallback", "description": "Sonnet answers."},
        "text": "Model fallback: Sonnet answers."});
    same::<Item>(&notice, "an adapter's notice");
    assert_eq!(validate("Item", Some(&notice)), "");
    // A tool says when it ended, a subagent's too: with its time, how long it took.
    let tool = serde_json::json!({"kind": "tool", "id": "i1", "time": 1767225600000u64,
        "toolId": "t1", "status": "completed", "endedAt": 1767225600300u64,
        "toolKind": "read", "title": "Read a.rs"});
    same::<Item>(&tool, "a tool that ended");
    assert_eq!(validate("Item", Some(&tool)), "");
    let Item::Tool(t) = serde_json::from_value(tool).unwrap() else {
        panic!("a tool item");
    };
    assert_eq!(t.ended_at, Some(1767225600300));
    let sub = serde_json::json!({"kind": "subagent", "id": "i2", "subId": "s1",
        "tools": [{"id": "n1", "time": 1, "toolId": "t2", "status": "failed", "endedAt": 2}]});
    same::<Item>(&sub, "a subagent's tool that ended");
    assert_eq!(validate("Item", Some(&sub)), "");
    let d = &s["data"];
    same::<HubStatusData>(&d["hub.status"], "hub.status");
    same::<ChatsListData>(&d["chats.list"], "chats.list");
    same::<ChatSendData>(&d["chat.send"], "chat.send");
    same::<ChatSubscribeData>(&d["chat.subscribe"], "chat.subscribe");
    same::<ChatPageData>(&d["chat.page"], "chat.page");
    same::<ChatBodyData>(&d["chat.body"], "chat.body");
    // chat.read's nextBefore is null at the start: read as absent, so it is not written back.
    let read: ChatReadData = serde_json::from_value(d["chat.read"].clone()).expect("chat.read");
    assert_eq!(read.next_before, None);
}

#[test]
fn unknown_tags_and_fields_are_read_not_refused() {
    let m: Msg = serde_json::from_str(r#"{"t":"teleport","x":1}"#).unwrap();
    assert_eq!(m, Msg::Unknown);
    let i: Item = serde_json::from_str(r#"{"kind":"hologram","id":"x"}"#).unwrap();
    assert_eq!(i, Item::Unknown);
    let c: Msg =
        serde_json::from_str(r#"{"t":"bye","code":"SOMETHING_NEW","later":true}"#).unwrap();
    assert!(matches!(
        c,
        Msg::Bye(Bye {
            code: ErrorCode::Unknown,
            ..
        })
    ));
    // An event keeps its own fields beside event, sub and seq.
    let e: Msg = serde_json::from_str(
        r#"{"t":"event","event":"chat.delta","sub":"s","seq":3,"chat":"w:c","ops":[]}"#,
    )
    .unwrap();
    let Msg::Event(e) = e else { panic!("event") };
    assert_eq!(e.data.get("chat"), Some(&Value::String("w:c".into())));
}

#[test]
fn the_exit_table_is_plan_11s() {
    assert_eq!(ErrorCode::BadArgs.exit(), 2);
    assert_eq!(ErrorCode::NotFound.word(Some("chat")), "no-chat");
    assert_eq!(ErrorCode::NotFound.exit(), 4);
    assert_eq!(ErrorCode::Limit.exit(), 12);
    assert_eq!(ErrorCode::Auth.exit(), 13);
    assert_eq!(ErrorCode::Timeout.exit(), 124);
    assert_eq!(ErrorCode::NoWindow.word(None), "no-window");
    for (code, _, exit) in generated::exit::ERROR_CODES {
        let c: ErrorCode = serde_json::from_value(Value::String(code.to_string())).unwrap();
        assert_eq!(c.exit(), *exit, "{code}");
        assert_eq!(c.as_str(), *code);
    }
}

/// gsf3xb: v2's ops v3 left out (schema/tools/ops-parity.test.js V3_DROPS) are not in the
/// table, and their neighbours that stay are: `review.submit` (a reviewer's `ITEM:` lines) and
/// the jobs ops waiting for ffpya0.
#[test]
fn the_ops_v3_dropped_are_not_in_the_table() {
    for gone in ["item.claim", "item.attach"] {
        assert!(op(gone).is_none(), "{gone} is in the table");
    }
    for kept in ["review.submit", "jobs.get", "runs.wait", "item.setStatus"] {
        assert!(op(kept).is_some(), "{kept} left the table");
    }
}

#[test]
fn the_op_table_is_complete() {
    assert!(OPS.len() >= 128, "{}", OPS.len());
    let read = op("chat.read").unwrap();
    assert_eq!(
        (read.grant, read.tool, read.routable),
        ("read", Some("read_chat"), true)
    );
    assert_eq!(read.cli, Cli::Path(&["show"]));
    let answer = op("permission.answer").unwrap();
    assert!(!answer.agents);
    assert!(op("chat.subscribe").unwrap().has_data);
    assert_eq!(SCHEMA_HASH.len(), 64);
    // Every op has a cli block (ops_coverage).
    assert!(OPS.iter().all(|o| !matches!(o.cli, Cli::None(""))));
    // An account's rate limit says each window its agents said, for both bars.
    let accounts = op("accounts.list").unwrap();
    assert!(
        accounts
            .description
            .contains("windows: each window by its type"),
        "{}",
        accounts.description
    );
    // A new chat's default name is in the hub's language (FAUSTIAN_LANG).
    let nickname = op("agent.start")
        .unwrap()
        .args
        .iter()
        .find(|a| a.name == "nickname")
        .unwrap();
    assert!(
        nickname.description.contains("Sohbet N"),
        "{}",
        nickname.description
    );
    // Only the user answers an item's question (no tool of an agent's does), and never with an
    // empty answer (dvvkc0).
    let item_answer = op("item.answer").unwrap();
    assert!(item_answer.tool.is_none());
    assert!(
        item_answer
            .description
            .contains("an empty answer is refused: the question stays open"),
        "{}",
        item_answer.description
    );
    // A plan's discard deletes only drafts: the user's item under one moves up (dvvkc0, v3's).
    let plan_discard = op("plan.discard").unwrap();
    assert!(
        plan_discard
            .description
            .contains("An item under a draft that is not a draft moves up first"),
        "{}",
        plan_discard.description
    );
    // An item starts on its own settings, each refused when it is not right (dvvkc0, v3's).
    let item_start = op("item.start").unwrap();
    assert!(
        item_start
            .description
            .contains("the item's own front matter writes (each that is not right refused"),
        "{}",
        item_start.description
    );
    // The app sets an item's own agent settings; an agent has no tool for it (dvvkc0).
    let item_set = op("item.set").unwrap();
    assert!(item_set.tool.is_none() && !item_set.agents);
    assert!(
        item_set
            .description
            .contains("one that is not right is refused, naming it"),
        "{}",
        item_set.description
    );
    // A reviewer starts on the item's own reviewModel and reviewAccount: the account may be left
    // out for the item's own (dvvkc0).
    let review_start = op("review.start").unwrap();
    assert!(
        review_start
            .description
            .contains("the item's own reviewModel and reviewAccount"),
        "{}",
        review_start.description
    );
    assert!(
        item_set
            .description
            .contains("the reviewModel and reviewAccount review.start starts its reviewer on"),
        "{}",
        item_set.description
    );
    // Only the app commits a project's files, the user's other changes left as they were
    // (dvvkc0).
    let commit = op("project.commit").unwrap();
    assert!(commit.tool.is_none());
    assert!(
        commit
            .description
            .contains("The user's other changes stay as they were")
            && commit.description.contains("proven_window_only"),
        "{}",
        commit.description
    );
    // The settings that widen what agents may do are the proven window's (plan/19 §3, 3c), and so
    // are an item's decisions (vcr45a): each says who is refused, and with what.
    for name in [
        "item.accept",
        "item.reopen",
        "item.drop",
        "item.setStatus",
        "project.commit",
        "reach.set",
        "reach.unlink",
        "accounts.signIn",
        "mcpClients.list",
        "mcpClients.add",
        "mcpClients.update",
        "mcpClients.remove",
        "limits.set",
    ] {
        let o = op(name).unwrap();
        assert!(
            o.description.contains("proven_window_only")
                && o.description.contains("the window that started the hub"),
            "{name}: {}",
            o.description
        );
    }
    // The outside MCP clients are the user's terminal's too (plan/19 §3c, g19yb1): listed with
    // no card, nothing of a token in it; changed on an owner card, an agent refused.
    let list = op("mcpClients.list").unwrap().description;
    assert!(
        list.contains("the user's terminal") && list.contains("nor anything made of the token"),
        "{list}"
    );
    for name in ["mcpClients.add", "mcpClients.update", "mcpClients.remove"] {
        let d = op(name).unwrap().description;
        assert!(
            d.contains("the user's terminal asks the owner on an owner card")
                && d.contains("agent_tree"),
            "{name}: {d}"
        );
    }
    // Every op granted `ui` alone is the proven window's too (plan/19 §3; 3d: the terminals and
    // the editor's claims among them), and says so; crates/faustiand/tests/proven_window.rs
    // calls each.
    for o in faustian_proto::OPS.iter().filter(|o| o.grant == "ui") {
        assert!(
            o.description.contains("proven_window_only")
                && o.description.contains("the window that started the hub"),
            "{}: {}",
            o.name,
            o.description
        );
    }
    // Only the app takes a project off the list, its files kept (dvvkc0).
    let forget = op("project.forget").unwrap();
    assert!(forget.tool.is_none() && !forget.agents);
    assert!(
        forget.description.contains("no file is deleted")
            && forget.description.contains("project_forget_ui_only"),
        "{}",
        forget.description
    );
    // An agent makes and changes work items with its own tools (dvvkc0).
    for (name, tool) in [
        ("items.create", "create_items"),
        ("items.update", "update_items"),
    ] {
        let row = op(name).unwrap();
        assert_eq!(
            (row.tool, row.grant, row.agents),
            (Some(tool), "items", true)
        );
    }
}

#[test]
fn hub_metrics_is_a_local_read_op_with_typed_data() {
    let m = op("hub.metrics").unwrap();
    assert_eq!((m.grant, m.since, m.routable), ("read", "v3", false));
    assert!(m.has_data);
    let sample = serde_json::json!({
        "v": 1,
        "clients": [{
            "id": "c3", "role": "cli", "name": "faustian-cli", "protocol": 4,
            "framing": "framed", "connectedMs": 1200, "queueBytes": 1048576,
            "inFlightBytes": 262144,
            "lanes": {"control": 0, "chat": 0, "bodies": 786432, "bulk": 0},
            "capBytes": 8388608, "hardLimitBytes": 16777216, "peakQueueBytes": 1048576,
            "bytesIn": 210, "msgsIn": 3, "droppedIn": 0, "bytesOut": 5242880,
            "piecesOut": 21, "msgsOut": 4, "chunkedOut": 1
        }],
        "totals": {"clients": 1, "queueBytes": 1048576},
        "closed": [{"id": "c2", "role": "cli", "name": "x", "code": "TOO_SLOW", "connectedMs": 31000}]
    });
    same::<HubMetricsData>(&sample, "hub.metrics");
}

/// `hub.status` (rfmv8x): v2's `windows` (each the app's connection, v3's proven one marked),
/// `headless` for a hub with no screen, and `phone` as v3's hub says it: null, no phone access
/// yet. The same answer read into the type; a word for `headless` is refused.
#[test]
fn hub_status_says_v2s_windows_headless_and_a_null_phone() {
    let sample = serde_json::json!({
        "protocol": PROTOCOL, "headless": false, "version": "3.0.0", "pid": 42, "state": "ready",
        "windows": [
            {"id": "c1", "label": "faustian-app", "chats": 2, "proven": true},
            {"id": "c4", "label": "second-window", "chats": 0, "proven": false}
        ]
    });
    same::<HubStatusData>(&sample, "hub.status");
    let data: HubStatusData = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(data.headless, Some(false));
    assert_eq!(data.windows.as_ref().map(Vec::len), Some(2));
    assert_eq!(check_data("hub.status", Some(&sample)), "");
    let mut v3 = sample.clone();
    v3["phone"] = Value::Null;
    v3["headless"] = serde_json::json!(true);
    v3["windows"] = serde_json::json!([]);
    assert_eq!(check_data("hub.status", Some(&v3)), "", "{v3}");
    let read: HubStatusData = serde_json::from_value(v3).unwrap();
    assert_eq!((read.phone, read.headless), (None, Some(true)));
    let mut odd = sample;
    odd["headless"] = serde_json::json!("yes");
    assert_ne!(check_data("hub.status", Some(&odd)), "");
}

/// `limits.list` (0zx3k0): a read op of the app, the CLI, and agents and outside clients
/// through MCP `get_limits`; a row of one part, one of two named
/// parts, a choice, a list, and one with no limit (no default, no value) read into the type and
/// pass the check; an unknown field in a part is refused.
#[test]
fn limits_list_says_each_limit_with_its_parts() {
    let m = op("limits.list").unwrap();
    assert_eq!((m.grant, m.since, m.agents), ("read", "v3", true));
    assert_eq!(m.tool, Some("get_limits"));
    let sample = serde_json::json!({"limits": [
        {"key": "agents.autoRelay", "class": "protective", "set": false,
            "parts": [{"unit": "messages", "default": 8, "min": 1, "max": 50, "value": 8}]},
        {"key": "phone.outbox", "class": "neutral", "set": false, "parts": [
            {"name": "size", "unit": "KB", "default": 512, "min": 64, "max": 16384, "value": 512},
            {"name": "age", "unit": "days", "default": 7, "min": 1, "max": 30, "value": 7}]},
        {"key": "crash.send", "class": "security", "set": true, "parts": [{"unit": "choice",
            "default": 0, "min": 0, "max": 2, "choices": ["ask", "always", "never"], "value": 2}]},
        {"key": "accounts.quotaWarn", "class": "protective", "set": false,
            "parts": [{"unit": "percent", "min": 50, "max": 99}],
            "list": {"most": 4, "default": [80, 95], "value": [80, 95]}},
        {"key": "accounts.parallelPerAccount", "class": "protective", "set": false,
            "parts": [{"unit": "agents", "min": 1, "max": 32}]}
    ]});
    same::<LimitsListData>(&sample, "limits.list");
    assert_eq!(check_data("limits.list", Some(&sample)), "");
    let mut odd = sample.clone();
    odd["limits"][0]["parts"][0]["extra"] = serde_json::json!(1);
    assert_ne!(check_data("limits.list", Some(&odd)), "");
    assert_eq!(
        check_args(
            "limits.list",
            Some(&serde_json::json!({"key": "ui.fontSize"}))
        ),
        ""
    );
}

/// `limits.set` and `limits.reset` (0zx3k0): the app's and the CLI's (`control`), not agents';
/// a key with one of a value, values or a choice word; the answer is the row, as `limits.list`
/// gives it. An agent's change is `limits.agentSet` (MCP `set_limit`), with the same arguments
/// and answer.
#[test]
fn limits_set_and_reset_take_a_key_and_give_its_row() {
    for name in ["limits.set", "limits.reset"] {
        let m = op(name).unwrap();
        assert_eq!(
            (m.grant, m.since, m.agents),
            ("control", "v3", false),
            "{name}"
        );
        assert_eq!(m.tool, None, "{name}");
    }
    let m = op("limits.agentSet").unwrap();
    assert_eq!(
        (m.grant, m.since, m.agents, m.agent_grant, m.tool),
        ("control", "v3", true, Some("message"), Some("set_limit"))
    );
    assert_eq!(
        m.args.iter().map(|a| a.name).collect::<Vec<_>>(),
        op("limits.set")
            .unwrap()
            .args
            .iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
    );
    let ok = |args: serde_json::Value| {
        let set = check_args("limits.set", Some(&args));
        assert_eq!(
            check_args("limits.agentSet", Some(&args)),
            set.replace("limits.set", "limits.agentSet"),
            "{args}"
        );
        set
    };
    assert_eq!(
        ok(serde_json::json!({"key": "ui.fontSize", "value": 14})),
        ""
    );
    assert_eq!(
        ok(serde_json::json!({"key": "phone.outbox", "values": [1024, 14]})),
        ""
    );
    assert_eq!(
        ok(serde_json::json!({"key": "crash.send", "choice": "never"})),
        ""
    );
    assert_ne!(ok(serde_json::json!({"value": 14})), "", "a key");
    assert_ne!(
        ok(serde_json::json!({"key": "ui.fontSize", "value": "big"})),
        ""
    );
    assert_ne!(
        check_args(
            "limits.reset",
            Some(&serde_json::json!({"key": "x", "value": 1}))
        ),
        ""
    );
    let row = serde_json::json!({"limit": {"key": "ui.fontSize", "class": "neutral",
        "set": true, "parts": [{"unit": "px", "default": 13, "min": 9, "max": 32, "value": 14}]}});
    same::<LimitsSetData>(&row, "limits.set");
    same::<LimitsResetData>(&row, "limits.reset");
    same::<LimitsAgentSetData>(&row, "limits.agentSet");
    assert_eq!(check_data("limits.set", Some(&row)), "");
    assert_eq!(check_data("limits.agentSet", Some(&row)), "");
}

#[test]
fn limits_history_says_each_change_and_undo_takes_its_id() {
    let m = op("limits.history").unwrap();
    assert_eq!((m.grant, m.since, m.agents), ("read", "v3", false));
    let m = op("limits.undo").unwrap();
    assert_eq!((m.grant, m.since, m.agents), ("control", "v3", false));
    let lines = serde_json::json!({"changes": [
        {"id": 1, "at": 1_800_000_000_000_u64, "key": "phone.outbox", "who": "owner",
            "from": "cli", "approval": "owner", "old": [], "new": [1024, 14]},
        {"id": 2, "at": 1_800_000_000_100_u64, "key": "phone.outbox", "who": "owner",
            "from": "ui", "approval": "owner", "old": [1024, 14], "new": [], "undoes": 1},
        {"id": 3, "at": 1_800_000_000_200_u64, "key": "crash.send", "who": "agent",
            "from": "mcp", "approval": "card", "old": [], "new": [1]}]});
    same::<LimitsHistoryData>(&lines, "limits.history");
    assert_eq!(check_data("limits.history", Some(&lines)), "");
    let mut other = lines.clone();
    other["changes"][0]["from"] = serde_json::json!("/a/folder");
    assert_ne!(
        check_data("limits.history", Some(&other)),
        "",
        "a fixed word"
    );
    assert_eq!(
        check_args("limits.undo", Some(&serde_json::json!({"id": 1}))),
        ""
    );
    assert_ne!(check_args("limits.undo", Some(&serde_json::json!({}))), "");
}

/// `project.snapshot` (dvvkc0): what v2's own projects service sends its windows reads into the
/// type and passes the check (the answer kept in faustiand's golden file, made by v2), a
/// snapshot after writes with the seq that counts them; and the event that says when to read it
/// again, `projects.changed`: ids only.
#[test]
fn project_snapshot_is_v2s_window_snapshot_typed_and_checked() {
    let m = op("project.snapshot").unwrap();
    assert_eq!((m.grant, m.since), ("read", "v3"));
    assert!(m.has_data);
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../faustiand/tests/fixtures/projects/v2-golden.json"
    ))
    .expect("v2-golden.json");
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let snap = cases
        .iter()
        .find(|c| c["op"] == "project.snapshot")
        .expect("a snapshot case")["data"]
        .clone();
    assert_eq!(check_data("project.snapshot", Some(&snap)), "");
    let typed: ProjectSnapshotData = serde_json::from_value(snap.clone()).unwrap();
    assert_eq!(typed.items.len(), snap["items"].as_array().unwrap().len());
    let unreadable = typed.items.iter().find(|i| i.error.is_some()).unwrap();
    // v3 adds where and why it is unreadable; a code this build does not know is still read.
    let mut said = snap.clone();
    let at = said["items"]
        .as_array()
        .unwrap()
        .iter()
        .position(|i| i.get("error").is_some())
        .unwrap();
    said["items"][at]["path"] = serde_json::json!("items/bad001.md");
    said["items"][at]["line"] = serde_json::json!(5);
    said["items"][at]["code"] = serde_json::json!("unknown_status");
    said["items"][at]["args"] = serde_json::json!({"status": "later"});
    assert_eq!(check_data("project.snapshot", Some(&said)), "");
    said["items"][at]["code"] = serde_json::json!("a_newer_reason");
    assert_eq!(
        check_data("project.snapshot", Some(&said)),
        "",
        "an open code"
    );
    said["items"][at]["line"] = serde_json::json!(0);
    assert_ne!(
        check_data("project.snapshot", Some(&said)),
        "",
        "lines start at 1"
    );
    assert!(
        unreadable.status.is_none(),
        "an unreadable item has only its id, error and file"
    );
    let mut bad = snap.clone();
    bad["items"][0]["progress"]["done"] = serde_json::json!("two");
    assert_ne!(
        check_data("project.snapshot", Some(&bad)),
        "",
        "done is a count"
    );
    assert_ne!(
        check_args("project.snapshot", Some(&serde_json::json!({"item": "x"}))),
        "",
        "a whole project, not an item"
    );
    assert_eq!(
        check_args(
            "project.snapshot",
            Some(&serde_json::json!({"project": "fixt01", "folders": ["/w/app"]}))
        ),
        "",
        "the folders to look in, as project.list's"
    );
    // A snapshot after writes counts them (v2's own answer on the tree, after seven writes).
    let tree = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../faustiand/tests/fixtures/projects/tree/v2-golden.json"
    ))
    .expect("tree/v2-golden.json");
    let tree: Vec<Value> = serde_json::from_str(&tree).unwrap();
    let last = tree
        .iter()
        .rfind(|c| c["op"] == "project.snapshot")
        .expect("the tree's last snapshot")["data"]
        .clone();
    assert_eq!(check_data("project.snapshot", Some(&last)), "");
    let typed: ProjectSnapshotData = serde_json::from_value(last).unwrap();
    assert_eq!(typed.seq, 8, "seven writes after the first read");
    let changed = serde_json::json!({"project": "fixt01", "items": ["a1b2c3", "d4e5f6"]});
    same::<faustian_proto::generated::types::ProjectsChanged>(&changed, "projects.changed");
    let all = serde_json::json!({"project": "fixt01", "items": []});
    same::<faustian_proto::generated::types::ProjectsChanged>(&all, "projects.changed, read all");
    assert!(
        faustian_proto::generated::types::EVENTS.contains(&("projects.changed", "ProjectsChanged"))
    );
    assert!(
        op("events.subscribe")
            .unwrap()
            .description
            .contains("projects.changed")
    );
    // An agent made a project: the app hears of it (v2's projectByAgent), its maker named.
    let created = serde_json::json!({"project": "fixt01", "title": "Shop",
        "folder": "/w/shop", "personal": false, "by": {"chat": "hub:1", "nickname": "Chat 1"}});
    same::<faustian_proto::generated::types::ProjectsCreated>(&created, "projects.created");
    assert!(
        faustian_proto::generated::types::EVENTS.contains(&("projects.created", "ProjectsCreated"))
    );
    assert!(
        op("events.subscribe")
            .unwrap()
            .description
            .contains("projects.created")
    );
    // A project deleted (v2's remove): the app's alone, its id and folder back.
    let m = op("project.delete").unwrap();
    assert_eq!((m.grant, m.since, m.agents), ("projects", "v3", false));
    let gone = serde_json::json!({"id": "fixt01", "folder": "/w/shop"});
    same::<faustian_proto::generated::ops::ProjectDeleteData>(&gone, "project.delete");
    assert_eq!(check_data("project.delete", Some(&gone)), "");
    assert_ne!(
        check_args("project.delete", Some(&serde_json::json!({}))),
        "",
        "project.delete needs project"
    );
}

/// The status ops and `item.start` (dvvkc0) take v3's `expectRev`: the revision the caller
/// read, a count. `item.start`, `item.continue` and the ops that make, change and delete items
/// take `folders` too, as the app gives `project.snapshot`.
#[test]
fn the_status_ops_take_the_revision_the_caller_read() {
    for op_name in [
        "item.setStatus",
        "item.accept",
        "item.reopen",
        "item.drop",
        "item.start",
    ] {
        let args =
            serde_json::json!({"item": "a1b2c3", "status": "done", "comment": "c", "expectRev": 4});
        let mut args = args.as_object().unwrap().clone();
        if op_name != "item.setStatus" {
            args.remove("status");
        }
        if op_name == "item.start" {
            args.remove("comment");
            args.insert("account".into(), serde_json::json!("claude"));
            args.insert("folder".into(), serde_json::json!("main"));
            args.insert("folders".into(), serde_json::json!(["/repo"]));
        }
        assert_eq!(
            check_args(op_name, Some(&Value::Object(args.clone()))),
            "",
            "{op_name}"
        );
        args.insert("expectRev".into(), serde_json::json!(-1));
        assert_ne!(
            check_args(op_name, Some(&Value::Object(args))),
            "",
            "{op_name}: a revision is not negative"
        );
    }
    assert_eq!(
        check_args(
            "item.continue",
            Some(&serde_json::json!({"item": "a1b2c3", "folders": ["/repo"]}))
        ),
        "",
        "item.continue"
    );
    assert_eq!(
        check_args(
            "item.edit",
            Some(
                &serde_json::json!({"item": "a1b2c3", "title": "T", "expectRev": 2, "folders": ["/repo"]})
            )
        ),
        "",
        "item.edit"
    );
    for (op_name, args) in [
        (
            "items.create",
            serde_json::json!({"items": [{"title": "T"}], "draft": true, "folders": ["/repo"]}),
        ),
        (
            "item.delete",
            serde_json::json!({"item": "a1b2c3", "withChildren": true, "folders": ["/repo"]}),
        ),
        (
            "item.move",
            serde_json::json!({"item": "a1b2c3", "parent": "g0al00", "after": "d4e5f6", "folders": ["/repo"]}),
        ),
        (
            "items.update",
            serde_json::json!({"items": [{"item": "a1b2c3", "title": "T"}], "folders": ["/repo"]}),
        ),
    ] {
        assert_eq!(check_args(op_name, Some(&args)), "", "{op_name}");
    }
}

#[test]
fn usage_history_is_typed_and_checked() {
    let h = op("usage.history").unwrap();
    assert!(h.has_data);
    let sample = serde_json::json!({
        "span": 1,
        "days": [{"day": "2026-12-26",
            "accounts": [{"account": "claude", "cost": 0.5, "tokens": 240, "turns": 3}]}],
        "accounts": [{"id": "claude", "name": "claude", "tool": "claude"}],
        "total": {"cost": 0.5, "tokens": 240, "turns": 3, "chats": 1}
    });
    same::<faustian_proto::generated::ops::UsageHistoryData>(&sample, "usage.history");
    assert_eq!(check_data("usage.history", Some(&sample)), "");
    let no_total = serde_json::json!({"span": 1, "days": [], "accounts": []});
    assert_ne!(check_data("usage.history", Some(&no_total)), "");
}

#[test]
fn events_subscribe_chat_rename_and_forget_are_typed_and_checked() {
    let sub = op("events.subscribe").unwrap();
    assert_eq!((sub.grant, sub.since), ("read", "v3"));
    assert!(sub.has_data);
    let answer = serde_json::json!({
        "sub": "s1", "seq": 1700000000001u64, "reset": true,
        "list": [{"key": "hub:1", "nickname": "Notes", "state": "idle", "sleeping": true}]
    });
    same::<EventsSubscribeData>(&answer, "events.subscribe");
    assert_eq!(check_data("events.subscribe", Some(&answer)), "");
    let args = serde_json::json!({"kinds": ["chat.list"], "since": 3});
    same::<EventsSubscribeArgs>(&args, "events.subscribe args");
    assert_eq!(check_args("events.subscribe", Some(&args)), "");
    assert_ne!(
        check_args("events.subscribe", Some(&serde_json::json!({"since": "3"}))),
        "",
        "since is a number"
    );
    // An account signed in or out: its rows as accounts.list gives them.
    let changed = serde_json::json!({"accounts": [{"id": "claude", "label": "claude",
        "signedIn": true}]});
    same::<faustian_proto::generated::types::AccountsChanged>(&changed, "accounts.changed");
    assert!(sub.description.contains("accounts.changed"));

    let rename = op("chat.rename").unwrap();
    assert_eq!(
        (rename.grant, rename.since, rename.agents),
        ("control", "v3", false)
    );
    let args = serde_json::json!({"chat": "hub:1", "nickname": "Notes"});
    same::<ChatRenameArgs>(&args, "chat.rename args");
    assert_eq!(check_args("chat.rename", Some(&args)), "");
    assert_ne!(
        check_args("chat.rename", Some(&serde_json::json!({"chat": "hub:1"}))),
        "",
        "the nickname is required"
    );
    same::<ChatRenameData>(&args, "chat.rename");
    let forget = op("chat.forget").unwrap();
    assert_eq!((forget.grant, forget.agents), ("control", false));
    let args = serde_json::json!({"chat": "hub:2"});
    same::<ChatForgetArgs>(&args, "chat.forget args");
    same::<ChatForgetData>(&args, "chat.forget");
    assert_eq!(check_data("chat.forget", Some(&args)), "");

    // Closing to the history, the history, and opening again.
    let close = serde_json::json!({"chat": "hub:1", "stop": true});
    same::<ChatCloseArgs>(&close, "chat.close args");
    assert_eq!(check_args("chat.close", Some(&close)), "");
    let closed = serde_json::json!({"chat": "hub:1", "closed": true});
    same::<ChatCloseData>(&closed, "chat.close");
    assert_eq!(check_data("chat.close", Some(&closed)), "");
    let history = op("chats.history").unwrap();
    assert_eq!((history.grant, history.agents), ("read", true));
    assert_eq!(
        check_args("chats.history", Some(&serde_json::json!({"limit": 5}))),
        ""
    );
    assert_ne!(
        check_args("chats.history", Some(&serde_json::json!({"limit": 0}))),
        ""
    );
    let rows = serde_json::json!([{"key": "hub:1", "nickname": "Notes", "state": "idle", "sleeping": true}]);
    assert_eq!(check_data("chats.history", Some(&rows)), "");
    // An idle chat asleep (chats.sleepAfterMinutes) is a row as any other: its key, state, sleeping.
    let asleep: ChatSummary = serde_json::from_value(rows[0].clone()).unwrap();
    assert_eq!(
        (asleep.state.as_str(), asleep.sleeping),
        ("idle", Some(true))
    );
    // What puts it to sleep is said where the row is described: both limits of the rule.
    let chats: serde_json::Value =
        serde_json::from_str(include_str!("../../../schema/hub/ops/chats.json")).unwrap();
    let why = chats["$defs"]["ChatSummary"]["properties"]["sleeping"]["description"]
        .as_str()
        .unwrap();
    assert!(
        why.contains("chats.sleepAfterMinutes") && why.contains("chats.sleepCpuLimit"),
        "{why}"
    );
    // A chat stopped by the usage limit says when it opens again.
    let row = serde_json::json!({"key": "hub:1", "nickname": "Notes", "state": "idle",
        "outcome": "limit", "resetsAt": 1767225600000u64, "subagents": 2,
        "first": "Plan the move:\nthen ship it"});
    same::<ChatSummary>(&row, "a limit row");
    // A row says its project (a repository's name and folder) and the branch it works on.
    let project = serde_json::json!({"key": "hub:2", "nickname": "Fix", "state": "idle",
        "folder": "/w/app-2/src", "project": "app", "projectPath": "/code/app",
        "branch": "faustian/app-2"});
    same::<ChatSummary>(&project, "a row with its project");
    // The title its agent gave it, beside its name, in its row and its meta.
    let titled = serde_json::json!({"key": "hub:3", "nickname": "Sohbet 3", "state": "idle",
        "agentTitle": "Fix the login page"});
    same::<ChatSummary>(&titled, "a row with its agent's title");
    let typed: ChatSummary = serde_json::from_value(titled).unwrap();
    assert_eq!(typed.agent_title.as_deref(), Some("Fix the login page"));
    same::<ChatMeta>(
        &serde_json::json!({"nickname": "Sohbet 3", "state": "idle", "agentTitle": "Fix it"}),
        "a meta with its agent's title",
    );
    // The model that answered, with the context it used.
    let used = serde_json::json!({"nickname": "Sohbet 3", "state": "idle",
        "usage": {"used": 52000, "size": 200000, "model": "claude-opus-5-5"}});
    same::<ChatMeta>(&used, "a meta with the model that answered");
    let typed: ChatMeta = serde_json::from_value(used).unwrap();
    assert_eq!(
        typed.usage.and_then(|u| u.model).as_deref(),
        Some("claude-opus-5-5")
    );
    // How full its context is, in its row too (nxo1ms, the app's "Bağlam N%"): the bar's whole
    // percent; none in a row whose agent said no usage; never below 0.
    let full =
        serde_json::json!({"key": "hub:3", "nickname": "Sohbet 3", "state": "idle", "ctx": 26});
    same::<ChatSummary>(&full, "a row with how full its context is");
    let typed: ChatSummary = serde_json::from_value(full.clone()).unwrap();
    assert_eq!(typed.ctx, Some(26));
    assert_eq!(
        check_data("chats.list", Some(&serde_json::json!([full]))),
        ""
    );
    let none: ChatSummary = serde_json::from_value(rows[0].clone()).unwrap();
    assert_eq!(none.ctx, None);
    let below =
        serde_json::json!([{"key": "hub:3", "nickname": "Sohbet 3", "state": "idle", "ctx": -1}]);
    assert_ne!(
        check_data("chats.list", Some(&below)),
        "",
        "a ctx below 0 is no row"
    );
    let typed: ChatSummary = serde_json::from_value(project).unwrap();
    assert_eq!(
        (typed.project_path.as_deref(), typed.branch.as_deref()),
        (Some("/code/app"), Some("faustian/app-2"))
    );
    // A chat whose agent did not start says why, not that a turn was cut short.
    let never = serde_json::json!({"key": "hub:3", "nickname": "New", "state": "failed",
        "outcome": "not_started", "notStarted": "sign_in_needed"});
    same::<ChatSummary>(&never, "a row that did not start");
    let meta = serde_json::json!({"nickname": "New", "state": "failed",
        "outcome": "not_started", "notStarted": "sign_in_needed"});
    same::<ChatMeta>(&meta, "a meta that did not start");
    // A chat whose agent died after its turn had finished is an error, as v2's (not "interrupted"),
    // and where the row and the meta are described, error is one of the outcomes.
    let died = serde_json::json!({"key": "hub:3", "nickname": "Notes", "state": "failed",
        "outcome": "error"});
    same::<ChatSummary>(&died, "a row whose agent died after its turn");
    same::<ChatMeta>(
        &serde_json::json!({"nickname": "Notes", "state": "failed", "outcome": "error"}),
        "a meta whose agent died after its turn",
    );
    let items: serde_json::Value =
        serde_json::from_str(include_str!("../../../schema/chat-items.json")).unwrap();
    for (what, outcome, names) in [
        (
            "ChatSummary",
            &chats["$defs"]["ChatSummary"]["properties"]["outcome"],
            "error (its agent exited after its last turn had finished",
        ),
        (
            "ChatMeta",
            &items["$defs"]["ChatMeta"]["properties"]["outcome"],
            "interrupted, error, limit",
        ),
    ] {
        let said = outcome["description"].as_str().unwrap_or_default();
        assert!(said.contains(names), "{what} outcome: {said}");
    }
    // A chat that slept, its agent starting again for its next message, says it wakes.
    let waking = serde_json::json!({"nickname": "Notes", "state": "starting", "waking": true});
    same::<ChatMeta>(&waking, "a meta that wakes");
    let typed: ChatMeta = serde_json::from_value(waking).unwrap();
    assert_eq!(typed.waking, Some(true));
    // A chat started with the team on says so, in its row and its meta.
    let team =
        serde_json::json!({"key": "hub:4", "nickname": "Helper", "state": "idle", "team": true});
    same::<ChatSummary>(&team, "a team row");
    // Whom its agent may write to: nicknames, and whether the user is asked first; nothing more.
    let peers = serde_json::json!({"key": "hub:4", "nickname": "Helper", "state": "idle",
        "peers": [{"nick": "Uşak 2", "ask": false}, {"nick": "Uzak", "ask": true}]});
    same::<ChatSummary>(&peers, "a row with its peers");
    let typed: ChatSummary = serde_json::from_value(peers).unwrap();
    assert_eq!(typed.peers.map(|p| p.len()), Some(2));
    assert_ne!(
        check_data(
            "chats.list",
            Some(
                &serde_json::json!([{"key": "hub:4", "nickname": "Helper", "state": "idle",
                "peers": [{"nick": "Uşak 2", "ask": false, "folder": "/x"}]}])
            )
        ),
        "",
        "a peer says nothing but its nickname and ask"
    );
    same::<ChatMeta>(
        &serde_json::json!({"nickname": "Helper", "state": "idle", "team": true}),
        "a team meta",
    );
    // A chat another team chat's agent started says which, and whether that one is closed.
    let by = serde_json::json!({"key": "hub:5", "nickname": "Chat 5", "state": "idle",
        "team": true, "startedBy": {"chat": "hub:4", "name": "Helper", "closed": true}});
    same::<ChatSummary>(&by, "a row started by an agent");
    same::<ChatMeta>(
        &serde_json::json!({"nickname": "Chat 5", "state": "idle", "team": true,
            "startedBy": {"chat": "hub:4", "name": "Helper"}}),
        "a meta started by an agent",
    );
    // One an MCP client outside Faustian started has its name and no chat (CLI-1.13).
    same::<ChatSummary>(
        &serde_json::json!({"key": "hub:6", "nickname": "Chat 6", "state": "idle",
            "startedBy": {"name": "Desk (MCP)"}}),
        "a row started by an outside client",
    );
    assert_ne!(
        check_data(
            "chats.list",
            Some(
                &serde_json::json!([{"key": "hub:6", "nickname": "Chat 6", "state": "idle",
                "startedBy": {"chat": "hub:4"}}])
            )
        ),
        "",
        "a startedBy names who started it"
    );
    // The user turns a chat's team on or off, and stops a team.
    assert_eq!(
        check_args(
            "chat.team",
            Some(&serde_json::json!({"chat": "hub:5", "on": false}))
        ),
        ""
    );
    assert_ne!(
        check_args("chat.team", Some(&serde_json::json!({"chat": "hub:5"}))),
        "",
        "on is needed"
    );
    assert_eq!(
        check_args("team.stop", Some(&serde_json::json!({"chat": "hub:4"}))),
        ""
    );
    assert_eq!(
        check_data(
            "team.stop",
            Some(&serde_json::json!({"chat": "hub:4", "stopped": ["hub:4", "hub:5"]}))
        ),
        ""
    );
    // chats.search: the chats whose name or messages hold a text, with a quote of where.
    let found = serde_json::json!([
        {"chat": {"key": "hub:3", "nickname": "Login", "state": "idle"}, "closed": false,
            "match": {"where": "name", "snippet": "Fix the login page"}},
        {"chat": {"key": "hub:1", "nickname": "Chat 1", "state": "idle"}, "closed": true,
            "match": {"where": "agent", "item": "i-4", "snippet": "…so the login page now"}}
    ]);
    same::<Vec<SearchRow>>(&found, "chats.search");
    assert_eq!(check_data("chats.search", Some(&found)), "");
    assert_eq!(
        check_args(
            "chats.search",
            Some(&serde_json::json!({"text": "login", "limit": 5}))
        ),
        ""
    );
    assert_ne!(
        check_args("chats.search", Some(&serde_json::json!({}))),
        "",
        "text is needed"
    );
    assert_ne!(
        check_data(
            "chats.search",
            Some(
                &serde_json::json!([{"chat": {"key": "hub:1"}, "closed": false,
                "match": {"where": "tool", "snippet": "x"}}])
            )
        ),
        "",
        "only a name or a user's or agent's message"
    );
    // Its waiting messages say how many attachments each has.
    same::<ChatMeta>(
        &serde_json::json!({"nickname": "Helper", "state": "running",
            "queued": ["plain", "with"], "queuedAttachments": [0, 2],
            "queuedSteerable": [true, false],
            "queuedFrom": [{}, {"chat": "hub:2", "name": "Chat 2"}]}),
        "a meta whose waiting message has attachments",
    );
    // A chat waiting on a permission question says which, with enough to answer it from the
    // row: when it was asked, what it would do and its options.
    let asking = serde_json::json!({"key": "hub:2", "nickname": "Docs", "state": "permission",
        "waitingPermission": true, "permission": {"title": "Run ls", "item": "i-7",
            "askedAt": 1_700_000_000_000_u64, "detail": "ls -la", "toolKind": "execute",
            "options": [{"id": "y", "name": "Allow", "kind": "allow_once"}]}});
    same::<ChatSummary>(&asking, "a row that asks");
    // A card of the hub's own says its code and args too.
    let mut card = asking.clone();
    card["permission"]["code"] = serde_json::json!("more_items");
    card["permission"]["args"] =
        serde_json::json!({"what": "chat", "count": 200, "most": 200, "fromName": "Docs"});
    same::<ChatSummary>(&card, "a hub card's row");
    assert_eq!(
        check_data("chats.list", Some(&serde_json::json!([card]))),
        ""
    );
    assert_eq!(
        check_data("chats.list", Some(&serde_json::json!([asking]))),
        ""
    );
    let mut bad = asking.clone();
    bad["permission"]["options"] = serde_json::json!([{"id": "y"}]);
    assert_ne!(
        check_data("chats.list", Some(&serde_json::json!([bad]))),
        "",
        "an option says its name and kind"
    );
    let mut bad = row.clone();
    bad["subagents"] = serde_json::json!(-1);
    assert_ne!(
        check_data("chats.list", Some(&serde_json::json!([bad]))),
        "",
        "a count of subagents is not below 0"
    );
    assert_eq!(
        check_data("chats.list", Some(&serde_json::json!([row]))),
        ""
    );
    let bad = serde_json::json!([{"key": "hub:1", "nickname": "Notes", "state": "idle", "resetsAt": "7pm"}]);
    assert_ne!(
        check_data("chats.list", Some(&bad)),
        "",
        "resetsAt is a time in ms"
    );
    let resumed = serde_json::json!({"chat": "hub:1", "state": "idle", "sleeping": true});
    same::<ChatResumeData>(&resumed, "chat.resume");
    let flag = serde_json::json!({"chat": "hub:1", "flag": "important", "on": true});
    same::<ChatFlagData>(&flag, "chat.flag");
    // v2's set_chat_flag: an agent's tool, with the message grant.
    let row = op("chat.flag").unwrap();
    assert_eq!(
        (row.tool, row.grant, row.agents),
        (Some("set_chat_flag"), "message", true)
    );
    assert_eq!(check_args("chat.flag", Some(&flag)), "");
    // The user's reach setting: the app's only, never an agent's tool.
    let row = op("reach.set").unwrap();
    assert_eq!((row.tool, row.grant, row.agents), (None, "ui", false));
    let setting = serde_json::json!({"reach": "linked"});
    assert_eq!(check_args("reach.set", Some(&setting)), "");
    // Whether agents may start agents, alone or with it.
    for args in [
        serde_json::json!({"mayStart": false}),
        serde_json::json!({"reach": "ask", "mayStart": true}),
    ] {
        assert_eq!(check_args("reach.set", Some(&args)), "", "{args}");
    }
    assert_ne!(
        check_args("reach.set", Some(&serde_json::json!({"mayStart": "no"}))),
        "",
        "true or false"
    );
    // Whether agents may make work-item projects, alone: true or false.
    assert_eq!(
        check_args(
            "reach.set",
            Some(&serde_json::json!({"mayCreateProjects": true}))
        ),
        ""
    );
    assert_ne!(
        check_args(
            "reach.set",
            Some(&serde_json::json!({"mayCreateProjects": "yes"}))
        ),
        "",
        "true or false"
    );
    // With the pairs the user let reach each other for good, whether agents may start agents,
    // and whether they may make projects.
    let saved = serde_json::json!({"reach": "linked", "always": [["hub:1", "hub:3"]],
        "mayStart": true, "mayCreateProjects": false});
    // reach.get names the pairs' chats, a closed one too.
    let mut seen = saved.clone();
    seen["chats"] = serde_json::json!([{"chat": "hub:1", "nickname": "Chat 1", "closed": false},
        {"chat": "hub:3", "nickname": "Docs", "closed": true}]);
    assert_eq!(check_data("reach.get", Some(&seen)), "");
    assert_ne!(check_data("reach.get", Some(&saved)), "", "chats is said");
    let mut no_create = seen.clone();
    no_create
        .as_object_mut()
        .unwrap()
        .remove("mayCreateProjects");
    assert_ne!(
        check_data("reach.get", Some(&no_create)),
        "",
        "mayCreateProjects is said"
    );
    let mut unsaid = seen.clone();
    unsaid.as_object_mut().unwrap().remove("mayStart");
    assert_ne!(
        check_data("reach.get", Some(&unsaid)),
        "",
        "mayStart is said"
    );
    assert_ne!(
        check_data("reach.get", Some(&setting)),
        "",
        "always is said"
    );
    // Taking a pair away is the app's only too; reach.changed says what reach.get gives.
    let row = op("reach.unlink").unwrap();
    assert_eq!((row.tool, row.grant, row.agents), (None, "ui", false));
    let unlink = serde_json::json!({"chats": ["hub:3", "hub:1"]});
    assert_eq!(check_args("reach.unlink", Some(&unlink)), "");
    assert_eq!(check_data("reach.unlink", Some(&saved)), "");
    assert_ne!(
        check_args("reach.unlink", Some(&serde_json::json!({"chats": "hub:1"}))),
        "",
        "a list of keys"
    );
    same::<faustian_proto::generated::types::ReachChanged>(&saved, "reach.changed");
    assert_ne!(
        check_args(
            "reach.set",
            Some(&serde_json::json!({"reach": "everything"}))
        ),
        ""
    );
    assert_ne!(
        check_args(
            "chat.flag",
            Some(&serde_json::json!({"chat": "hub:1", "flag": "pinned", "on": true}))
        ),
        "",
        "starred or important only"
    );
    assert_eq!(check_data("chat.resume", Some(&resumed)), "");
    // A failed chat started again.
    let restarted = serde_json::json!({"chat": "hub:1", "state": "starting"});
    same::<faustian_proto::generated::ops::ChatRestartData>(&restarted, "chat.restart");
    assert_eq!(check_data("chat.restart", Some(&restarted)), "");
    assert_ne!(
        check_args("chat.restart", Some(&serde_json::json!({}))),
        "",
        "chat.restart needs chat"
    );
    // The composer's ↻: the agent's command, sent or waiting for the running turn.
    let refreshed = serde_json::json!({"chat": "hub:1", "status": "sent", "queued": true,
        "text": "/mcp reconnect all"});
    same::<faustian_proto::generated::ops::ChatMcpRefreshData>(&refreshed, "chat.mcpRefresh");
    assert_eq!(check_data("chat.mcpRefresh", Some(&refreshed)), "");
    assert_eq!(
        check_args(
            "chat.mcpRefresh",
            Some(&serde_json::json!({"chat": "hub:1"}))
        ),
        ""
    );
    assert_ne!(
        check_args(
            "chat.mcpRefresh",
            Some(&serde_json::json!({"chat": "hub:1", "text": "/mcp"}))
        ),
        "",
        "the hub picks the command"
    );
    // An MCP sign-in card answered: Giriş yap gives the page's address, Geç none; a card whose
    // page is gone is expired. The page sends the card and the choice only.
    for done in [
        serde_json::json!({"chat": "hub:1", "state": "waiting", "url": "https://a.example/authorize?state=s"}),
        serde_json::json!({"chat": "hub:1", "state": "skipped"}),
        serde_json::json!({"chat": "hub:1", "state": "expired"}),
    ] {
        same::<faustian_proto::generated::ops::ChatSigninData>(&done, "chat.signin");
        assert_eq!(check_data("chat.signin", Some(&done)), "", "{done}");
    }
    assert_ne!(
        check_data(
            "chat.signin",
            Some(&serde_json::json!({"chat": "hub:1", "state": "done"}))
        ),
        "",
        "an answer waits, skips or finds the page gone"
    );
    assert_eq!(
        check_args(
            "chat.signin",
            Some(&serde_json::json!({"chat": "hub:1", "item": "c1", "accept": true}))
        ),
        ""
    );
    for wrong in [
        serde_json::json!({"chat": "hub:1", "item": "c1"}),
        serde_json::json!({"chat": "hub:1", "item": "c1", "accept": true, "url": "https://x"}),
    ] {
        assert_ne!(check_args("chat.signin", Some(&wrong)), "", "{wrong}");
    }
    // A waiting message taken back.
    let unqueued = serde_json::json!({"chat": "hub:1", "text": "second", "queued": ["third"]});
    same::<faustian_proto::generated::ops::ChatUnqueueData>(&unqueued, "chat.unqueue");
    assert_eq!(check_data("chat.unqueue", Some(&unqueued)), "");
    assert_ne!(
        check_data(
            "chat.unqueue",
            Some(&serde_json::json!({"chat": "hub:1", "queued": ["third"]}))
        ),
        "",
        "the text taken back comes with it"
    );
    assert_eq!(
        check_args(
            "chat.unqueue",
            Some(&serde_json::json!({"chat": "hub:1", "index": 0, "text": "second"}))
        ),
        ""
    );
    assert_ne!(
        check_args(
            "chat.unqueue",
            Some(&serde_json::json!({"chat": "hub:1", "index": -1}))
        ),
        "",
        "a place is not below 0"
    );
    // The new agent dialog's folders: a repository with its branch, a plain folder without.
    let places = serde_json::json!({"places": [
        {"path": "/w/app", "name": "app", "shown": "~/app", "branch": "main", "agents": 1,
            "lastUsed": 1767225600000u64},
        {"path": "/w/notes", "name": "notes", "shown": "~/notes", "agents": 0, "lastUsed": 0}
    ], "worktrees": [
        // A worktree the hub made, its chat gone, keeping a commit only its branch has.
        {"folder": "/h/worktrees/app-3", "branch": "faustian/app-3", "repo": "/w/app",
            "chats": 0, "uncommitted": false, "unmerged": 1}
    ]});
    same::<faustian_proto::generated::ops::PlacesListData>(&places, "places.list");
    assert_eq!(check_data("places.list", Some(&places)), "");
    let mut bad = places.clone();
    bad["worktrees"][0]["uncommitted"] = serde_json::json!("yes");
    assert_ne!(
        check_data("places.list", Some(&bad)),
        "",
        "uncommitted is true or false"
    );
    assert_ne!(
        check_args("places.list", Some(&serde_json::json!({"limit": 0}))),
        "",
        "at least one"
    );
    // A notice of the hub's: a code and its args beside the English text.
    let notice: faustian_proto::generated::types::NoticeItem = serde_json::from_value(
        serde_json::json!({"kind": "notice", "id": "i-1", "text": "the turn failed: boom",
            "code": "turn_failed", "args": {"error": "boom"}}),
    )
    .unwrap();
    assert_eq!(notice.code.as_deref(), Some("turn_failed"));
    assert_eq!(notice.args.unwrap()["error"], "boom");
    // A turn stopped at the usage limit: its own code, its time as a number beside the agent's
    // words.
    let limit: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-2",
            "text": "The account's usage limit is reached.", "code": "usage_limit",
            "args": {"error": "rate limit", "resetsAt": null}}))
        .unwrap();
    assert_eq!(limit.code.as_deref(), Some("usage_limit"));
    assert!(limit.args.unwrap()["resetsAt"].is_null());
    // A quota warning: its account's id and card name, and whether it is at the last share.
    let quota: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-q",
            "text": "The \"Work\" account, near the limit: 96% of the 5-hour limit is used.",
            "code": "quota_warn", "args": {"account": "claude", "label": "Work", "at": 95,
            "last": true, "name": "win5h", "percent": 96, "resetsAt": null}}))
        .unwrap();
    let args = quota.args.unwrap();
    assert_eq!(
        (&args["label"], &args["last"]),
        (&serde_json::json!("Work"), &serde_json::json!(true))
    );
    // An agent's limit change: the key, its class, the values in their units, how approved.
    let changed: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-l",
            "text": "This chat's agent changed ui.fontSize from 13 px to 15 px: a neutral limit, changed at once.",
            "code": "limit_set_by_agent", "args": {"key": "ui.fontSize", "class": "neutral",
            "old": "13 px", "new": "15 px", "oldParts": [{"n": 13, "unit": "px"}],
            "newParts": [{"n": 15, "unit": "px"}], "approval": "none"}}))
        .unwrap();
    let args = changed.args.unwrap();
    assert_eq!(
        (
            changed.code.as_deref(),
            &args["approval"],
            &args["newParts"][0]["n"],
            &args["newParts"][0]["unit"]
        ),
        (
            Some("limit_set_by_agent"),
            &serde_json::json!("none"),
            &serde_json::json!(15),
            &serde_json::json!("px")
        )
    );
    // An agent's change refused at once, a row only the user loosens: the line says why.
    let refused: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-r",
            "text": "This chat's agent wanted to change git.pushNeedsApproval from on to off: refused.",
            "code": "limit_refused_for_agent", "args": {"key": "git.pushNeedsApproval",
            "class": "security", "old": "on", "wanted": "off", "oldParts": [{"unit": "on"}],
            "wantedParts": [{"unit": "off"}], "reason": "agent_cannot_loosen"}}))
        .unwrap();
    assert_eq!(
        refused.args.unwrap()["reason"],
        serde_json::json!("agent_cannot_loosen")
    );
    // A turn out of balance: the agent's words, the message again and the free model it lists.
    let balance: faustian_proto::generated::types::BalanceItem =
        serde_json::from_value(serde_json::json!({"kind": "balance", "id": "i-b",
            "state": "ask", "reason": "402 Insufficient Balance", "retry": "go on",
            "free": {"id": "model", "value": "zen-free", "name": "Zen (free)"}}))
        .unwrap();
    assert_eq!(
        balance.state,
        Some(faustian_proto::generated::types::BalanceItemState::Ask)
    );
    assert_eq!(balance.free.map(|f| f.value), Some("zen-free".into()));
    // What the computer lacks for the agent, one step at a time: its command, or none.
    let lacks: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-3",
            "text": "Node.js (`node`) was not found.", "code": "setup_needed",
            "args": {"what": "node", "command": "", "url": "https://nodejs.org",
                "looked": "PATH, ~/.nvm/versions/node/<version>/bin"}}))
        .unwrap();
    assert_eq!(lacks.code.as_deref(), Some("setup_needed"));
    // accounts.list's row of it says where the program was looked for, too.
    same::<faustian_proto::generated::types::SetupNeed>(
        &serde_json::json!({"what": "node", "url": "https://nodejs.org",
            "looked": "PATH, ~/.nvm/versions/node/<version>/bin"}),
        "a setup row that says where node was looked for",
    );
    // The installed adapter is another version: its own code, null when it does not say.
    let version: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-5",
            "text": "The adapter does not say its version.", "code": "adapter_version",
            "args": {"found": null, "tried": "0.116.0", "install": "npm install x"}}))
        .unwrap();
    assert_eq!(version.code.as_deref(), Some("adapter_version"));
    assert!(version.args.unwrap()["found"].is_null());
    // The adapter is v2's install, read only: its folder and the command for v3's own.
    let v2: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-5b",
            "text": "using v2's adapter install at /h/.faustian/adapters (read only); install one for v3 with: npm install x",
            "code": "adapter_from_v2",
            "args": {"path": "/h/.faustian/adapters", "command": "npm install x"}}))
        .unwrap();
    assert_eq!(v2.code.as_deref(), Some("adapter_from_v2"));
    assert_eq!(v2.args.unwrap()["command"], "npm install x");
    // The chat could not be written to its file: said once, resolved once it is written again.
    let unsaved: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-5c",
            "text": "This chat could not be saved (Permission denied (os error 13)).",
            "code": "not_saved", "args": {"error": "Permission denied (os error 13)"},
            "resolved": true}))
        .unwrap();
    assert_eq!(unsaved.code.as_deref(), Some("not_saved"));
    assert_eq!(unsaved.resolved, Some(true));
    // A stop its agent did not answer in time: the hub gave the turn up; no args.
    let forced: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-5e",
            "text": "The agent did not answer the stop; the chat is free again.",
            "code": "stop_forced", "args": {}}))
        .unwrap();
    assert_eq!(forced.code.as_deref(), Some("stop_forced"));
    assert!(forced.args.is_some_and(|a| a.is_empty()));
    // An agent of the team stopped the chat's turn: who.
    let stopped: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-5d",
            "text": "Chat 3 stopped this turn: an agent of the team.",
            "code": "stopped_by", "args": {"name": "Chat 3", "chat": "hub:3"}}))
        .unwrap();
    assert_eq!(stopped.code.as_deref(), Some("stopped_by"));
    assert_eq!(stopped.args.unwrap()["name"], "Chat 3");
    // An item's agent ended its reply with an `ITEM:` line not read, or refused, its reviewer
    // gave findings and a verdict, or its planner a block of items: v2's words.
    for (code, args, text) in [
        (
            "item_line_not_read",
            serde_json::json!({"problem": "not understood: ITEM: nonsense"}),
            "Work item: not read: not understood: ITEM: nonsense",
        ),
        (
            "item_line_refused",
            serde_json::json!({"error": "not allowed: an agent may not set status done here"}),
            "Work item: not allowed: an agent may not set status done here",
        ),
        // A reviewer's findings and verdict, sent together: v2's words for what came of them.
        (
            "item_review_applied",
            serde_json::json!({"status": "reopened"}),
            "Review applied: Reopened.",
        ),
        (
            "item_review_recommended",
            serde_json::json!({"verdict": "accept"}),
            "Review recorded; the verdict \"accept\" is a recommendation for the user.",
        ),
        (
            "item_findings_logged",
            serde_json::json!({"count": 2}),
            "2 findings recorded.",
        ),
        (
            "item_drafts_made",
            serde_json::json!({"count": 3}),
            "3 draft items were added to the project. Accept the plan in the Projects view.",
        ),
    ] {
        let said: faustian_proto::generated::types::NoticeItem =
            serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-5f",
                "text": text, "code": code, "args": args}))
            .unwrap();
        assert_eq!(said.code.as_deref(), Some(code));
        assert_eq!(serde_json::Value::Object(said.args.unwrap()), args);
    }
    // The hub's card asking whether an agent may reach the chat: a permission question with a
    // code and its words' values.
    let card: faustian_proto::generated::types::PermissionItem =
        serde_json::from_value(serde_json::json!({"kind": "permission", "id": "i-6",
            "title": "Chat 1 wants to read this chat's messages.", "code": "reach_ask",
            "args": {"from": "hub:1", "fromName": "Chat 1", "op": "read"},
            "options": [{"id": "allow_hour", "kind": "allow_once"},
                {"id": "allow_always", "kind": "allow_always"}, {"id": "reject", "kind": "reject_once"}],
            "state": "expired", "decision": "reject_once", "decidedBy": "timeout"}))
        .unwrap();
    assert_eq!(card.code.as_deref(), Some("reach_ask"));
    assert_eq!(card.args.unwrap()["op"], "read");
    // A turn failed because the account's sign-in ended: how to sign in again.
    let again: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-4",
            "text": "The account \"claude\" is no longer signed in to Claude Code.",
            "code": "sign_in_again", "args": {"account": "claude",
                "command": "CLAUDE_CONFIG_DIR='/r/accounts/claude' claude",
                "error": "Authentication required"}}))
        .unwrap();
    assert_eq!(again.code.as_deref(), Some("sign_in_again"));
    // A fresh account folder: nothing to type once Claude Code opens (`then` empty).
    let fresh: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-6",
            "text": "The account \"work\" is not signed in to Claude Code yet.",
            "code": "sign_in_needed", "args": {"account": "work",
                "command": "CLAUDE_CONFIG_DIR='/r/accounts/work' claude", "then": ""}}))
        .unwrap();
    assert_eq!(fresh.args.unwrap()["then"], "");
    // The agent was asked (the folder could not say) and refused, in its own words.
    let refused: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-6b",
            "text": "The account \"work\" is not signed in to Claude Code (the agent said: x).",
            "code": "sign_in_needed", "args": {"account": "work",
                "command": "CLAUDE_CONFIG_DIR='/r/accounts/work' claude", "then": "/login",
                "error": "Authentication required"}}))
        .unwrap();
    assert_eq!(refused.args.unwrap()["error"], "Authentication required");
    // The chat's message waits, and goes by itself once the step is done.
    let waits: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-7",
            "text": "Claude Code's ACP adapter is not installed.", "code": "setup_needed",
            "args": {"what": "adapter", "command": "npm install x", "url": "", "looked": "",
                "queued": true}}))
        .unwrap();
    assert_eq!(waits.args.unwrap()["queued"], true);
    // A step's notice whose step is done since: the window may fold it away.
    let done: faustian_proto::generated::types::NoticeItem =
        serde_json::from_value(serde_json::json!({"kind": "notice", "id": "i-8",
            "text": "Claude Code is not installed.", "code": "setup_needed",
            "args": {"what": "claude", "command": "npm install y", "url": "", "looked": "",
                "queued": true}, "resolved": true}))
        .unwrap();
    assert_eq!(done.resolved, Some(true));
    assert_eq!(waits.resolved, None);
    assert_eq!(lacks.args.unwrap()["what"], "node");
    let lacking = serde_json::json!({"key": "hub:6", "nickname": "New", "state": "failed",
        "outcome": "not_started", "notStarted": "setup_needed"});
    same::<ChatSummary>(&lacking, "a row that lacks what its agent runs on");
    // A chat handed over to another account, and the two links in the chats' metas.
    let handed = serde_json::json!({"chat": "hub:2", "nickname": "Chat 2", "state": "starting",
        "from": "hub:1"});
    same::<faustian_proto::generated::ops::ChatHandoverData>(&handed, "chat.handover");
    assert_eq!(check_data("chat.handover", Some(&handed)), "");
    assert_ne!(
        check_args("chat.handover", Some(&serde_json::json!({"chat": "hub:1"}))),
        "",
        "chat.handover needs account"
    );
    assert_eq!(
        check_args(
            "chat.handover",
            Some(&serde_json::json!({"chat": "hub:1", "account": "b", "nickname": "Docs 2"}))
        ),
        "",
        "the new chat's nickname"
    );
    let meta: faustian_proto::generated::types::ChatMeta =
        serde_json::from_value(serde_json::json!({
            "handedFrom": {"chat": "hub:1", "name": "Chat 1", "title": "Fix it", "account": "a"},
            "handedTo": {"chat": "hub:3", "name": "Chat 3", "account": "b"}
        }))
        .unwrap();
    assert_eq!(meta.handed_from.unwrap().title, "Fix it");
    assert_eq!(meta.handed_to.unwrap().chat, "hub:3");
    // A waiting message sent into the running turn.
    let steered = serde_json::json!({"chat": "hub:1", "outcome": "injected", "queued": []});
    same::<faustian_proto::generated::ops::ChatSteerData>(&steered, "chat.steer");
    assert_eq!(check_data("chat.steer", Some(&steered)), "");
    // A held message sent at once, no turn running.
    let sent = serde_json::json!({"chat": "hub:1", "outcome": "sent", "queued": []});
    same::<faustian_proto::generated::ops::ChatSteerData>(&sent, "chat.steer sent");
    assert_eq!(check_data("chat.steer", Some(&sent)), "");
    assert_ne!(
        check_data(
            "chat.steer",
            Some(&serde_json::json!({"chat": "hub:1", "outcome": "lost", "queued": []}))
        ),
        "",
        "injected or queued only"
    );
    assert_eq!(
        check_args(
            "chat.steer",
            Some(&serde_json::json!({"chat": "hub:1", "index": 0}))
        ),
        ""
    );
    assert_eq!(
        check_args(
            "agent.start",
            Some(&serde_json::json!({"account": "claude", "folder": "/w", "nickname": "Docs"}))
        ),
        "",
        "agent.start takes a nickname"
    );
    let in_worktree = serde_json::json!({"account": "claude", "folder": "/w", "worktree": true});
    same::<AgentStartArgs>(&in_worktree, "agent.start in a new worktree");
    assert_eq!(check_args("agent.start", Some(&in_worktree)), "");
    assert_ne!(
        check_args(
            "agent.start",
            Some(&serde_json::json!({"account": "claude", "folder": "/w", "worktree": "yes"}))
        ),
        "",
        "worktree is true or false"
    );
    let with_team = serde_json::json!({"account": "claude", "folder": "/w", "team": true});
    same::<AgentStartArgs>(&with_team, "agent.start with the team on");
    assert_eq!(check_args("agent.start", Some(&with_team)), "");
    assert_ne!(
        check_args(
            "agent.start",
            Some(&serde_json::json!({"account": "claude", "folder": "/w", "team": "on"}))
        ),
        "",
        "team is true or false"
    );
    // No model or effort asked: none is sent, so the hub starts on the account card's
    // defaultModel and defaultEffort.
    let bare: AgentStartArgs =
        serde_json::from_value(serde_json::json!({"account": "claude", "folder": "/w"})).unwrap();
    let sent = serde_json::to_value(&bare).unwrap();
    assert!(
        sent.get("model").is_none() && sent.get("effort").is_none(),
        "{sent}"
    );

    // A chat's meta: what waits, and how full the agent's context is.
    let meta = serde_json::json!({"nickname": "Notes", "state": "running",
        "queued": ["second", "third"], "usage": {"used": 52000, "size": 200000},
        "outcome": "limit", "resetsAt": 1767225600000u64,
        "commands": [{"name": "review", "description": "Review the changes"}], "canSteer": true,
        "held": 1});
    same::<ChatMeta>(&meta, "a chat's meta");
    let page = serde_json::json!({"chat": "hub:1", "epoch": 1, "seq": 2, "total": 0, "first": 0,
        "items": [], "meta": meta});
    assert_eq!(check_data("chat.page", Some(&page)), "");
    let mut bad = page.clone();
    bad["meta"]["usage"] = serde_json::json!({"used": 5});
    assert_ne!(
        check_data("chat.page", Some(&bad)),
        "",
        "usage has used and size"
    );
    let mut bad = page.clone();
    bad["meta"]["commands"] = serde_json::json!([{"name": "review"}]);
    assert_ne!(
        check_data("chat.page", Some(&bad)),
        "",
        "a command has a description"
    );
    let mut bad = page.clone();
    bad["meta"]["held"] = serde_json::json!(-1);
    assert_ne!(
        check_data("chat.page", Some(&bad)),
        "",
        "held is not below 0"
    );
    let mut bad = page.clone();
    bad["meta"]["canSteer"] = serde_json::json!("yes");
    assert_ne!(
        check_data("chat.page", Some(&bad)),
        "",
        "canSteer is true or false"
    );

    // agent.start's refusal of a folder says its code and args for the user's language.
    let start = op("agent.start").unwrap();
    for code in [
        "folder_none",
        "folder_not_full_path",
        "folder_missing",
        "folder_unreachable",
        "folder_is_file",
        "folder_unreadable",
        "account_missing",
        "account_invalid",
        "account_folder_failed",
        "nickname_too_long",
        "nickname_taken",
        "worktree_no_repo",
        "worktree_failed",
        "account_parallel_full",
    ] {
        assert!(start.description.contains(code), "{code}");
    }
    assert!(
        op("chat.rename")
            .unwrap()
            .description
            .contains("nickname_taken")
    );

    // A message's attachments: a file by its path, a pasted image; the user item says them.
    let send = serde_json::json!({"chat": "hub:1", "text": "look", "attachments": [
        {"path": "/w/a.txt"}, {"name": "shot.png", "mimeType": "image/png", "data": "iVBORw=="}]});
    same::<ChatSendArgs>(&send, "chat.send with attachments");
    assert_eq!(check_args("chat.send", Some(&send)), "");
    // Pasted bytes of any type (a page knows no path), its type and name may be left out.
    let pasted = serde_json::json!({"chat": "hub:1", "text": "read", "attachments": [
        {"name": "plan.pdf", "mimeType": "application/pdf", "data": "JVBERg=="}, {"data": "AA=="}]});
    same::<ChatSendArgs>(&pasted, "chat.send with pasted files");
    assert_eq!(check_args("chat.send", Some(&pasted)), "");
    assert!(
        op("chat.send")
            .unwrap()
            .args
            .iter()
            .any(|a| a.name == "attachments"
                && a.description
                    .contains("Each may be at most the limit chat.dropMax (50 MB)")),
        "the limit of a pasted file is said"
    );
    // Sent without queue, a message joins a running turn the agent can take it into; queue says
    // so in v2's words (schema/tools/ops-parity.test.js holds them to v2's).
    let joins = serde_json::json!({"chat": "hub:1", "text": "also this", "queue": false});
    same::<ChatSendArgs>(&joins, "chat.send that joins the turn");
    assert!(
        op("chat.send")
            .unwrap()
            .args
            .iter()
            .any(|a| a.name == "queue"
                && a.description == "Wait for the running turn to end instead of joining it."),
        "queue in v2's words"
    );
    let eleven: Vec<serde_json::Value> = (0..11)
        .map(|_| serde_json::json!({"path": "/w/a.txt"}))
        .collect();
    assert_ne!(
        check_args(
            "chat.send",
            Some(&serde_json::json!({"chat": "hub:1", "text": "x", "attachments": eleven}))
        ),
        "",
        "at most 10"
    );
    assert_ne!(
        check_args(
            "chat.send",
            Some(&serde_json::json!({"chat": "hub:1", "text": "x", "attachments": [{"url": "x"}]}))
        ),
        "",
        "a path or an image, nothing else"
    );
    // A file in the chat's folder says its path from it; a copy the hub made in the folder's
    // .faustian/attachments says so (kept); an older hub's copy under its data root says neither.
    let user = serde_json::json!({"kind": "user", "id": "i-3", "text": "look", "attachments": [
        {"kind": "file", "name": "a.txt", "path": "/w/a.txt", "rel": "a.txt"},
        {"kind": "file", "name": "plan.pdf", "path": "/w/.faustian/attachments/plan.pdf",
            "rel": ".faustian/attachments/plan.pdf", "kept": true,
            "mimeType": "application/pdf", "size": 5},
        {"kind": "image", "name": "shot.png", "path": "/h/attachments/1-0-shot.png",
            "mimeType": "image/png", "size": 8}]});
    let typed: faustian_proto::generated::types::UserItem =
        serde_json::from_value(user.clone()).expect("a user item with attachments");
    assert_eq!(
        serde_json::to_value(&typed).unwrap()["attachments"],
        user["attachments"],
        "its attachments as they came"
    );
    // Another team chat's message says whose it is.
    let from_agent = serde_json::json!({"kind": "user", "id": "i-4", "text": "ping",
        "label": "Chat 1", "from": "hub:1"});
    let typed: faustian_proto::generated::types::UserItem =
        serde_json::from_value(from_agent.clone()).expect("a user item from another agent");
    let back = serde_json::to_value(&typed).unwrap();
    assert_eq!(
        (&back["label"], &back["from"]),
        (&from_agent["label"], &from_agent["from"])
    );
    for code in [
        "attachment_too_many",
        "attachment_missing",
        "attachment_bad_type",
        "attachment_bad_data",
        "attachment_too_large",
        "attachment_save_failed",
    ] {
        assert!(
            op("chat.send").unwrap().description.contains(code),
            "{code}"
        );
    }
    // A HEIC picture the hub copies: a JPEG on macOS, else kept as it came with a notice.
    for name in ["chat.send", "agent.start"] {
        let attachments = op(name)
            .unwrap()
            .args
            .iter()
            .find(|a| a.name == "attachments")
            .unwrap();
        assert!(
            attachments.description.contains("HEIC")
                && attachments.description.contains("attachment_not_converted"),
            "{name}"
        );
        // The user's message no longer than chat.draftMax, refused in words naming it.
        let d = &op(name).unwrap().description;
        assert!(
            d.contains("chat.draftMax") && d.contains("message_too_long"),
            "{name}"
        );
    }

    // A handover with a summary; a way it does not know is refused.
    let summary = serde_json::json!({"chat": "hub:1", "account": "other", "way": "summary"});
    same::<ChatHandoverArgs>(&summary, "chat.handover with a summary");
    assert_eq!(check_args("chat.handover", Some(&summary)), "");
    assert_ne!(
        check_args(
            "chat.handover",
            Some(&serde_json::json!({"chat": "hub:1", "account": "other", "way": "both"}))
        ),
        "",
        "way is transcript or summary"
    );
    let handover = op("chat.handover").unwrap();
    assert!(handover.description.contains("handover_way"));
    assert!(handover.description.contains("handover_busy"));

    // A chat's settings: set one, and the settings as they are now.
    let option = op("chat.option").unwrap();
    assert!(option.has_data);
    let set = serde_json::json!({"chat": "hub:1", "option": "mode", "value": "bypassPermissions", "confirmed": "yes"});
    same::<ChatOptionArgs>(&set, "chat.option args");
    assert_eq!(check_args("chat.option", Some(&set)), "");
    let now = serde_json::json!({"chat": "hub:1", "options": [{"id": "mode", "name": "Mode", "category": "mode",
        "current": "plan", "currentName": "Plan Mode", "choices": [{"value": "plan", "name": "Plan Mode"},
        {"value": "bypassPermissions", "name": "Bypass Permissions", "automatic": true}]}]});
    same::<ChatOptionData>(&now, "chat.option");
    assert_eq!(check_data("chat.option", Some(&now)), "");
    assert_ne!(
        check_data("chat.option", Some(&serde_json::json!({"chat": "hub:1"}))),
        "",
        "the options are in the answer"
    );
}

/// `accounts.list` says what this computer still lacks to run an agent (`setup`), each with how
/// to install it; a hub before it says nothing of it.
#[test]
fn accounts_list_says_what_is_missing_to_run_an_agent() {
    let list = op("accounts.list").unwrap();
    assert!(list.has_data);
    let answer = serde_json::json!({
        "accounts": [{"id": "claude", "label": "claude", "signedIn": false}],
        "setup": [
            {"what": "node", "command": "brew install node", "url": "https://nodejs.org"},
            {"what": "adapter", "command": "npm install --prefix '/r/adapters' x@1"},
            {"what": "claude", "command": "curl -fsSL https://claude.ai/install.sh | bash"}
        ]
    });
    same::<AccountsListData>(&answer, "accounts.list");
    assert_eq!(check_data("accounts.list", Some(&answer)), "");
    // What its agents last said of its rate limit rides in the row.
    let said = serde_json::json!({"accounts": [{"id": "claude", "label": "claude",
        "limit": true, "resetsAt": 1830297600000i64,
        "rateLimit": {"status": "rejected", "type": "seven_day", "resetsAt": 1830297600000i64,
            "seenAt": 1800000000000i64}}]});
    same::<AccountsListData>(&said, "accounts.list with a rate limit");
    assert_eq!(check_data("accounts.list", Some(&said)), "");
    assert!(list.description.contains("rateLimit"));
    // Another tool's account: its own sign-in command, and no signedIn where its folder cannot
    // say; its sign-in file is never opened.
    let codex = serde_json::json!({"accounts": [
        {"id": "codex-work", "label": "Codex", "tool": "codex", "toolName": "Codex",
            "signedIn": true},
        {"id": "opencode-free", "label": "OpenCode", "tool": "opencode", "toolName": "OpenCode",
            "signIn": {"command": "XDG_DATA_HOME='/r/accounts/opencode-free' opencode auth login"}}]});
    same::<AccountsListData>(&codex, "accounts.list of other tools");
    assert_eq!(check_data("accounts.list", Some(&codex)), "");
    assert!(
        list.description.contains("never opened")
            && list.description.contains("absent where that cannot say"),
        "{}",
        list.description
    );
    assert!(
        list.description
            .contains("allowed again without utilization once its resetsAt has passed"),
        "a rate limit whose reset has passed is not left rejected"
    );
    // The same as v2's usage bars list it, once a use was said.
    let usage = serde_json::json!({"accounts": [{"id": "claude", "label": "claude",
        "usage": [{"name": "win5h", "percent": 30.0, "resetsAt": 1830297600000i64},
            {"name": "winWeek", "group": "Opus", "percent": 90.0, "resetsAt": null}]}]});
    same::<AccountsListData>(&usage, "accounts.list with usage windows");
    assert_eq!(check_data("accounts.list", Some(&usage)), "");
    assert!(
        list.description.contains("usage [{name: win5h")
            && list.description.contains("no use is guessed"),
        "{}",
        list.description
    );
    assert!(
        list.description
            .contains("has its sign-in renewed in the background")
            && list.description.contains("Faustian never reads the key"),
        "an unused account's key: {}",
        list.description
    );
    assert!(
        list.description
            .contains("quotaWarn {at, name, group?, percent (a whole percent")
            && list.description.contains("80 and 95 by default")
            && list.description.contains("each open chat of the account"),
        "a quota warning: {}",
        list.description
    );
    // Who its agents said it is signed in as rides in the row too.
    let auth = serde_json::json!({"accounts": [{"id": "claude", "label": "claude",
        "signedIn": true, "auth": {"kind": "api_key", "label": "Anthropic API key"}}]});
    same::<AccountsListData>(&auth, "accounts.list with what its agents said");
    assert_eq!(check_data("accounts.list", Some(&auth)), "");
    assert!(list.description.contains("_auth/status_update"));
    // Its Faustian 2 card names it.
    let card = serde_json::json!({"accounts": [{"id": "claude-work", "label": "Work",
        "color": "#c96442", "group": "Client A", "defaultModel": "opus"}]});
    same::<AccountsListData>(&card, "accounts.list with v2's card");
    assert_eq!(check_data("accounts.list", Some(&card)), "");
    // After v2's own words, which v3 only goes on from (ops-parity's V3_ADDS).
    assert!(
        list.description
            .contains("Faustian 2 card's (accounts.json")
            && list
                .description
                .starts_with("The agent accounts set up in Faustian")
            && list
                .description
                .ends_with("are its card's, when it says them."),
        "{}",
        list.description
    );
    // Kaldır: only a plain id; the refusals say why.
    let remove = op("accounts.remove").unwrap();
    assert!(remove.description.contains("account_busy {id, chats}"));
    assert!(
        remove
            .description
            .contains("the link itself moves and what it names is left")
    );
    assert!(remove.description.contains("Nothing empties the trash"));
    assert_eq!(
        check_args(
            "accounts.remove",
            Some(&serde_json::json!({"id": "claude-work"}))
        ),
        ""
    );
    assert_ne!(
        check_args("accounts.remove", Some(&serde_json::json!({}))),
        ""
    );
    assert_eq!(
        check_data(
            "accounts.remove",
            Some(&serde_json::json!({"id": "claude-work", "removed": true}))
        ),
        ""
    );
    assert_eq!(
        check_data(
            "accounts.remove",
            Some(&serde_json::json!({"id": "claude-work", "removed": true,
                "trash": "trash/accounts/claude-work-20261227T200000Z"}))
        ),
        ""
    );
    // accounts.changed also says a rate limit as its agents say it, not at the next list.
    let events = op("events.subscribe").unwrap();
    assert!(
        events
            .description
            .contains("when its agents say something new of its rate limit"),
        "{}",
        events.description
    );
    assert!(
        events
            .description
            .contains("once a reset it said has passed (its row allowed again"),
        "{}",
        events.description
    );
    // The card's name, colour, group and default model: at least the id, a colour as #rrggbb.
    let update = op("accounts.update").unwrap();
    assert!(
        update
            .description
            .contains("is that group, as Faustian 2 has it")
    );
    assert_eq!(
        check_args(
            "accounts.update",
            Some(&serde_json::json!({"id": "claude-work", "label": "Day job",
                "color": "#abcdef", "group": "", "defaultModel": "opus"}))
        ),
        ""
    );
    assert_ne!(
        check_args("accounts.update", Some(&serde_json::json!({"label": "x"}))),
        ""
    );
    assert_ne!(
        check_args(
            "accounts.update",
            Some(&serde_json::json!({"id": "claude-work", "defaultEffort": "high"}))
        ),
        ""
    );
    assert_eq!(
        check_data(
            "accounts.update",
            Some(&serde_json::json!({"account": {"id": "claude-work", "label": "Day job"}}))
        ),
        ""
    );
    // "Giriş yap": a terminal of the hub, given with its size; only the app's.
    let sign_in = op("accounts.signIn").unwrap();
    assert!(sign_in.description.contains("sign_in_no_claude {command}"));
    // Another tool's account: its own sign-in, and a notice naming the tool when it is missing.
    assert!(
        sign_in
            .description
            .contains("sign_in_no_program {tool, name, program, via?}")
    );
    assert!(
        sign_in.description.contains("as DeepSeek on OpenCode's"),
        "the tool whose program another runs on"
    );
    assert!(sign_in.description.contains("agy acp --login alone"));
    assert_eq!(
        check_args(
            "accounts.signIn",
            Some(&serde_json::json!({"id": "claude-work", "cols": 80, "rows": 24}))
        ),
        ""
    );
    assert_ne!(
        check_args(
            "accounts.signIn",
            Some(&serde_json::json!({"id": "claude-work"}))
        ),
        ""
    );
    assert_eq!(
        check_data(
            "accounts.signIn",
            Some(&serde_json::json!({"term": "t1", "pid": 7, "again": true, "then": "/login"}))
        ),
        ""
    );
    assert_eq!(
        check_data(
            "term.list",
            Some(
                &serde_json::json!({"terms": [{"term": "t1", "title": "Work",
                "purpose": "signin", "account": "claude-work", "cols": 80, "rows": 24,
                "offset": 0}]})
            )
        ),
        ""
    );
    // "Hesap ekle": a Claude account of its own; its row back.
    let add = op("accounts.add").unwrap();
    assert!(add.description.contains("account_exists {id}"));
    assert_eq!(
        check_args("accounts.add", Some(&serde_json::json!({"label": "Work"}))),
        ""
    );
    assert_ne!(
        check_args(
            "accounts.add",
            Some(&serde_json::json!({"label": "Work", "tool": "codex"}))
        ),
        ""
    );
    assert_ne!(check_args("accounts.add", Some(&serde_json::json!({}))), "");
    assert_eq!(
        check_data(
            "accounts.add",
            Some(&serde_json::json!({"account": {"id": "claude-work", "label": "Work"}}))
        ),
        ""
    );
    let older = serde_json::json!({"accounts": []});
    same::<AccountsListData>(&older, "accounts.list without setup");
    assert_eq!(check_data("accounts.list", Some(&older)), "");
    let odd = serde_json::json!({"accounts": [], "setup": [{"what": "python"}]});
    assert_ne!(
        check_data("accounts.list", Some(&odd)),
        "",
        "only what the hub knows"
    );
    let bare = serde_json::json!({"accounts": [], "setup": [{"command": "x"}]});
    assert_ne!(
        check_data("accounts.list", Some(&bare)),
        "",
        "a need says what"
    );
}

#[test]
fn docker_shell_is_the_apps_alone_and_the_containers_are_typed() {
    let o = op("docker.shell").expect("docker.shell in the table");
    assert_eq!((o.area, o.grant, o.since), ("docker", "ui", "v3"));
    assert!(!o.agents && o.tool.is_none(), "no agent, no MCP tool");
    let open =
        serde_json::json!({"container": "shop-db-1", "user": "node:node", "cols": 80, "rows": 24});
    same::<DockerShellArgs>(&open, "docker.shell args");
    assert_eq!(check_args("docker.shell", Some(&open)), "");
    assert_ne!(
        check_args(
            "docker.shell",
            Some(&serde_json::json!({"cols": 80, "rows": 24}))
        ),
        "",
        "a container is named"
    );
    assert_ne!(
        check_args(
            "docker.shell",
            Some(&serde_json::json!({"container": "c".repeat(129), "cols": 80, "rows": 24}))
        ),
        "",
        "a name is at most 128"
    );
    let shell = serde_json::json!({"term": "t1", "pid": 42});
    same::<DockerShellData>(&shell, "docker.shell data");
    assert_eq!(check_data("docker.shell", Some(&shell)), "");

    let list = serde_json::json!({"containers": [
        {"id": "0123456789ab", "name": "shop-db-1", "image": "postgres:16", "state": "running",
         "status": "Up 2 hours (healthy)", "health": "healthy", "ports": ["5432→5432/tcp"],
         "project": "shop", "service": "db"},
        {"id": "ba9876543210", "name": "old-job", "image": "busybox", "state": "exited",
         "status": "Exited (137) 3 hours ago", "exitCode": 137, "ports": []}
    ]});
    same::<DockerContainersData>(&list, "docker.containers data");
    assert_eq!(check_data("docker.containers", Some(&list)), "");
    assert_ne!(
        check_data(
            "docker.containers",
            Some(&serde_json::json!({"containers": [{"id": "x", "name": "y"}]}))
        ),
        "",
        "a row says its image, state, status and ports"
    );
}

#[test]
fn term_ops_are_the_apps_alone_and_typed() {
    for name in [
        "term.open",
        "term.list",
        "term.subscribe",
        "term.unsubscribe",
        "term.input",
        "term.resize",
        "term.close",
        "term.rerun",
        "term.rename",
    ] {
        let o = op(name).unwrap_or_else(|| panic!("{name} in the table"));
        assert_eq!((o.area, o.grant, o.since), ("term", "ui", "v3"), "{name}");
        assert!(
            !o.agents && o.tool.is_none(),
            "{name}: no agent, no MCP tool"
        );
    }
    let open = serde_json::json!({"cmd": "/bin/zsh", "args": ["-l"], "cols": 80, "rows": 24,
        "env": {"A": "1"}, "purpose": "signin"});
    same::<faustian_proto::generated::ops::TermOpenArgs>(&open, "term.open args");
    assert_eq!(check_args("term.open", Some(&open)), "");
    // Beside another terminal, in its tab (the drawer's split): its id, as long as an id.
    let beside = serde_json::json!({"cols": 40, "rows": 24, "beside": "t1"});
    same::<faustian_proto::generated::ops::TermOpenArgs>(&beside, "term.open beside");
    assert_eq!(check_args("term.open", Some(&beside)), "");
    assert_ne!(
        check_args(
            "term.open",
            Some(&serde_json::json!({"cols": 40, "rows": 24, "beside": "t".repeat(65)}))
        ),
        "",
        "an id is at most 64"
    );
    assert_ne!(
        check_args(
            "term.open",
            Some(&serde_json::json!({"cols": 0, "rows": 24}))
        ),
        "",
        "a size is at least 1"
    );
    let snapshot = serde_json::json!({"at": 12, "cols": 80, "rows": 2, "lines": ["$ ls", ""],
        "cursor": [0, 4], "alt": false, "ansi": "JCBscw=="});
    let answer = serde_json::json!({"sub": "ts1", "seq": 12, "term": "t1", "snapshot": snapshot});
    same::<faustian_proto::generated::ops::TermSubscribeData>(&answer, "term.subscribe");
    assert_eq!(check_data("term.subscribe", Some(&answer)), "");
    let gap = serde_json::json!({"term": "t1", "from": 3, "snapshot": snapshot});
    same::<faustian_proto::generated::types::TermGap>(&gap, "term.gap");
    let exit = serde_json::json!({"term": "t1", "code": 1, "signal": "Hangup", "closed": true});
    same::<faustian_proto::generated::types::TermExit>(&exit, "term.exit");
    // The window's key a verified app is given (event ui.key): 64 hex characters at most.
    let given = serde_json::json!({"key": "ab".repeat(32)});
    same::<faustian_proto::generated::types::UiKey>(&given, "ui.key");
    assert_eq!(validate("UiKey", Some(&given)), "");
    assert_ne!(
        validate("UiKey", Some(&serde_json::json!({"key": "ab".repeat(33)}))),
        ""
    );
    assert_ne!(validate("UiKey", Some(&serde_json::json!({}))), "");
    // ehv13x: the proven window's place is free (event ui.free): no data, and none allowed.
    let free = serde_json::json!({});
    same::<faustian_proto::generated::types::UiFree>(&free, "ui.free");
    assert_eq!(validate("UiFree", Some(&free)), "");
    assert_ne!(
        validate("UiFree", Some(&serde_json::json!({"key": "ab"}))),
        ""
    );
    assert!(faustian_proto::generated::types::EVENTS.contains(&("ui.free", "UiFree")));
    let output = serde_json::json!({"term": "t1", "at": 0, "data": "aGk="});
    same::<faustian_proto::generated::types::TermOutput>(&output, "term.output");
    // Started again: the terminal, at a size or its last; the sign-in that runs is given again.
    let rerun = serde_json::json!({"term": "t1", "cols": 100, "rows": 30});
    same::<faustian_proto::generated::ops::TermRerunArgs>(&rerun, "term.rerun args");
    assert_eq!(check_args("term.rerun", Some(&rerun)), "");
    assert_ne!(
        check_args(
            "term.rerun",
            Some(&serde_json::json!({"term": "t1", "cmd": "/bin/sh"}))
        ),
        "",
        "it starts what the terminal was opened with, nothing else"
    );
    let again = serde_json::json!({"term": "t2", "pid": 7, "again": true});
    same::<faustian_proto::generated::ops::TermRerunData>(&again, "term.rerun data");
    assert_eq!(check_data("term.rerun", Some(&again)), "");
    // Renamed: a name of at most 200 characters, empty for its first one; the name it has now.
    let rename = serde_json::json!({"term": "t1", "title": "derleme"});
    same::<faustian_proto::generated::ops::TermRenameArgs>(&rename, "term.rename args");
    assert_eq!(check_args("term.rename", Some(&rename)), "");
    assert_eq!(
        check_args(
            "term.rename",
            Some(&serde_json::json!({"term": "t1", "title": ""}))
        ),
        ""
    );
    assert_ne!(
        check_args(
            "term.rename",
            Some(&serde_json::json!({"term": "t1", "title": "x".repeat(201)}))
        ),
        "",
        "at most 200 characters"
    );
    assert_ne!(
        check_args("term.rename", Some(&serde_json::json!({"term": "t1"}))),
        "",
        "the name is said"
    );
    let named = serde_json::json!({"term": "t1", "title": "zsh"});
    same::<faustian_proto::generated::ops::TermRenameData>(&named, "term.rename data");
    assert_eq!(check_data("term.rename", Some(&named)), "");
    // The app's windows hear of each change of the list (term.list on events.subscribe), and a
    // rename tells them only when the name changes, as the op says.
    let said = op("term.rename").unwrap().description;
    assert!(
        said.contains("when the name changes, not for the same name again"),
        "{said}"
    );
    let changed = serde_json::json!({"terms": [{"term": "t1", "title": "derleme",
        "purpose": "user", "cols": 80, "rows": 24, "offset": 0}]});
    same::<faustian_proto::generated::types::TermList>(&changed, "term.list event");
    // A row says whether another program is in its foreground, and its name; what the
    // terminal runs, by its file name (a renamed tab's too); and its group, the same for two
    // side by side in one tab.
    let list = serde_json::json!({"terms": [
        {"term": "t1", "title": "derleme", "command": "zsh", "purpose": "user", "pid": 7,
            "group": "t1", "cols": 80, "rows": 24, "offset": 9, "busy": true, "program": "vim"},
        {"term": "t2", "title": "zsh", "purpose": "user", "group": "t1", "cols": 80, "rows": 24,
            "offset": 0, "busy": false}]});
    same::<faustian_proto::generated::ops::TermListData>(&list, "term.list");
    assert_eq!(check_data("term.list", Some(&list)), "");
    // Windows has no foreground: there busy says whether a process the terminal started still
    // runs, so it is given there too (only an ended program has none).
    let term: serde_json::Value =
        serde_json::from_str(include_str!("../../../schema/hub/ops/term.json")).unwrap();
    let busy = term["$defs"]["TermInfo"]["properties"]["busy"]["description"]
        .as_str()
        .unwrap();
    assert!(
        busy.contains(
            "on Windows, which has no foreground: whether a process it started still runs"
        ) && busy.contains("Not given once the program has ended."),
        "{busy}"
    );
    // m8yolw: a chat's agent terminal, its chat named, no pid (the agent runs its commands);
    // read-only, which term.input and term.rerun say with their refusal.
    let agent = serde_json::json!({"terms": [{"term": "t3", "title": "Ödeme · pnpm test",
        "command": "pnpm", "purpose": "agent", "chat": "hub:4", "group": "t3", "cols": 120,
        "rows": 30, "offset": 41, "busy": true, "program": "pnpm"}]});
    same::<faustian_proto::generated::ops::TermListData>(&agent, "term.list, an agent's");
    assert_eq!(check_data("term.list", Some(&agent)), "");
    for name in ["term.input", "term.rerun"] {
        let said = op(name).unwrap().description;
        assert!(said.contains("agent_term_read_only"), "{name}: {said}");
    }
    let long = serde_json::json!({"terms": [{"term": "t1", "title": "", "purpose": "user",
        "cols": 1, "rows": 1, "offset": 0, "busy": true, "program": "x".repeat(65)}]});
    assert_ne!(
        check_data("term.list", Some(&long)),
        "",
        "a name of at most 64"
    );
}

/// HUB-31: the MCP clients outside Faustian are the app's to connect, change and remove (grant
/// `ui`, no agent, no MCP tool), and a new one's token is in `mcpClients.add`'s answer alone.
#[test]
fn mcp_clients_ops_are_the_apps_alone_and_typed() {
    for name in [
        "mcpClients.list",
        "mcpClients.add",
        "mcpClients.update",
        "mcpClients.remove",
    ] {
        let o = op(name).unwrap_or_else(|| panic!("{name} in the table"));
        assert_eq!((o.area, o.grant, o.since), ("hub", "ui", "v3"), "{name}");
        assert!(
            !o.agents && o.tool.is_none(),
            "{name}: no agent, no MCP tool"
        );
    }
    // CLI-1.13: the user's terminal runs each as `faustian mcp clients …` (update: `grants`).
    for (name, word) in [
        ("mcpClients.list", "list"),
        ("mcpClients.add", "add"),
        ("mcpClients.update", "grants"),
        ("mcpClients.remove", "remove"),
    ] {
        match op(name).unwrap().cli {
            faustian_proto::Cli::Path(p) => assert_eq!(p, ["mcp", "clients", word], "{name}"),
            other => panic!("{name}: {other:?}"),
        }
    }
    let add = serde_json::json!({"name": "Desk", "grants": {"read": true, "start": false}});
    same::<McpClientsAddArgs>(&add, "mcpClients.add args");
    assert_eq!(check_args("mcpClients.add", Some(&add)), "");
    assert_ne!(
        check_args(
            "mcpClients.add",
            Some(&serde_json::json!({"name": "Desk", "grants": {"admin": true}}))
        ),
        "",
        "only v2's grants"
    );
    assert_ne!(
        check_args(
            "mcpClients.update",
            Some(&serde_json::json!({"client": "c1"}))
        ),
        "",
        "update needs grants"
    );
    let made = serde_json::json!({"id": "c1", "name": "Desk", "token": "fmcp_x",
        "command": "cmd", "args": ["/c", "R/bin/faustian-mcp.cmd"]});
    same::<McpClientsAddData>(&made, "mcpClients.add data");
    assert_eq!(check_data("mcpClients.add", Some(&made)), "");
    // What the client runs is part of the answer: the settings to paste are made of it.
    let bare = serde_json::json!({"id": "c1", "name": "Desk", "token": "fmcp_x"});
    assert_ne!(check_data("mcpClients.add", Some(&bare)), "");
    let list = serde_json::json!({"clients": [{"id": "c1", "name": "Desk",
        "grants": {"read": true}, "created": 1, "lastSeen": 2, "online": 1}]});
    same::<McpClientsListData>(&list, "mcpClients.list data");
    assert_eq!(check_data("mcpClients.list", Some(&list)), "");
    assert!(
        op("mcpClients.list")
            .unwrap()
            .description
            .contains("Never a token"),
        "the list says it gives no token"
    );
}

#[test]
fn mcp_servers_list_reads_only_and_says_no_key() {
    let o = op("mcpServers.list").expect("mcpServers.list in the table");
    assert_eq!((o.area, o.grant, o.since), ("hub", "read", "v3"));
    assert!(!o.agents, "no agent");
    assert_eq!(
        o.tool,
        Some("list_mcp_servers"),
        "an outside client's tool (98k3ly)"
    );
    assert!(o.read_only, "it changes nothing");
    let args = serde_json::json!({"folders": ["/w"]});
    same::<McpServersListArgs>(&args, "mcpServers.list args");
    assert_eq!(check_args("mcpServers.list", Some(&args)), "");
    assert_eq!(
        check_args("mcpServers.list", Some(&serde_json::json!({}))),
        ""
    );
    assert_ne!(
        check_args(
            "mcpServers.list",
            Some(&serde_json::json!({"folders": "/w"}))
        ),
        "",
        "folders is a list"
    );
    let row = serde_json::json!({"key": "mcpjson:/w:proj", "name": "proj", "source": "mcpjson",
        "scope": "/w", "type": "stdio", "target": "proj-mcp --token ••••", "envKeys": ["K"],
        "headerKeys": [], "enabled": true, "onlyChats": false, "accounts": ["claude-a"],
        "allowed": ["claude-a"], "native": [], "missing": true, "file": "/w/.mcp.json"});
    let list = serde_json::json!({"servers": [row]});
    same::<McpServersListData>(&list, "mcpServers.list data");
    assert_eq!(check_data("mcpServers.list", Some(&list)), "");
    // As the hub says a server for every folder and with no accounts picked.
    let builtin = serde_json::json!({"servers": [{"key": "builtin::faustian", "name": "faustian",
        "source": "builtin", "scope": null, "type": "stdio", "target": "", "envKeys": [],
        "headerKeys": [], "enabled": true, "onlyChats": false, "accounts": null, "allowed": [],
        "native": [], "missing": false, "file": ""}]});
    assert_eq!(check_data("mcpServers.list", Some(&builtin)), "");
    let mut bad = row.clone();
    bad["source"] = serde_json::json!("elsewhere");
    assert_ne!(
        check_data(
            "mcpServers.list",
            Some(&serde_json::json!({"servers": [bad]}))
        ),
        "",
        "a source is one of v2's"
    );
    assert!(
        op("mcpServers.list")
            .unwrap()
            .description
            .contains("Never a key"),
        "the list says it gives no key"
    );
}

#[test]
fn mcp_servers_set_add_remove_are_the_windows_and_answer_a_key_only() {
    for (name, tool) in [
        ("mcpServers.set", "set_mcp_server"),
        ("mcpServers.add", "add_mcp_server"),
        ("mcpServers.remove", "remove_mcp_server"),
    ] {
        let o = op(name).expect("in the table");
        // The proven window's at once; the user's terminal and an outside client with the
        // grant ask the owner on a card (98k3ly).
        assert_eq!(
            (o.area, o.grant, o.since),
            ("hub", "mcpServers", "v3"),
            "{name}"
        );
        assert!(!o.agents && o.tool == Some(tool) && !o.read_only, "{name}");
        for code in ["proven_window_only", "owner_card_rejected", "agent_tree"] {
            assert!(o.description.contains(code), "{name} says {code}");
        }
        let data = serde_json::json!({"key": "faustian::s"});
        assert_eq!(check_data(name, Some(&data)), "", "{name}");
    }
    assert!(op("mcpServers.remove").unwrap().destructive);
    let set = serde_json::json!({"key": "claude::cl", "enabled": false, "accounts": ["a"]});
    same::<McpServersSetArgs>(&set, "mcpServers.set args");
    assert_eq!(check_args("mcpServers.set", Some(&set)), "");
    let only = serde_json::json!({"key": "faustian::s", "onlyChats": true});
    same::<McpServersSetArgs>(&only, "mcpServers.set args, only the chats it is given to");
    assert_eq!(check_args("mcpServers.set", Some(&only)), "");
    let back = serde_json::json!({"key": "claude::cl", "sourceAccounts": true});
    same::<McpServersSetArgs>(&back, "mcpServers.set args, back to its source's");
    assert_ne!(
        check_args(
            "mcpServers.set",
            Some(&serde_json::json!({"enabled": true}))
        ),
        "",
        "a key is needed"
    );
    let add = serde_json::json!({"name": "s", "type": "http", "url": "https://s.example",
        "headers": [{"name": "Authorization", "value": "v"}], "scope": "/p"});
    same::<McpServersAddArgs>(&add, "mcpServers.add args");
    assert_eq!(check_args("mcpServers.add", Some(&add)), "");
    let stdio = serde_json::json!({"name": "s", "command": "run", "args": ["-v"],
        "env": [{"name": "K", "value": "v"}]});
    same::<McpServersAddArgs>(&stdio, "mcpServers.add args, a command");
    assert_ne!(
        check_args(
            "mcpServers.add",
            Some(&serde_json::json!({"name": "s", "env": {"K": "v"}}))
        ),
        "",
        "env is a list of name and value pairs"
    );
    let remove = serde_json::json!({"key": "faustian::s"});
    same::<McpServersRemoveArgs>(&remove, "mcpServers.remove args");
    let ev = serde_json::json!({"key": "faustian::s"});
    same::<faustian_proto::generated::types::McpServersChanged>(&ev, "mcpServers.changed");
}

/// 98k3ly: a server added in Faustian changed in place, and the owner cards that what the
/// user's terminal or an outside client asks for waits on.
#[test]
fn an_mcp_server_is_edited_in_place_and_the_owner_answers_its_cards_in_the_window() {
    let o = op("mcpServers.edit").expect("in the table");
    assert_eq!((o.area, o.grant, o.since), ("hub", "mcpServers", "v3"));
    assert!(!o.agents && o.tool == Some("edit_mcp_server") && !o.read_only);
    let edit = serde_json::json!({"key": "faustian::s", "env": [{"name": "K", "value": "v"}],
        "unsetEnv": ["OLD"], "unsetHeaders": ["X"]});
    same::<McpServersEditArgs>(&edit, "mcpServers.edit args");
    assert_eq!(check_args("mcpServers.edit", Some(&edit)), "");
    assert_ne!(
        check_args("mcpServers.edit", Some(&serde_json::json!({"env": []}))),
        "",
        "a key is needed"
    );
    for name in ["owner.cards", "owner.answer"] {
        let o = op(name).expect("in the table");
        assert_eq!(
            (o.area, o.grant, o.agents, o.tool),
            ("hub", "ui", false, None),
            "{name}"
        );
    }
    assert!(op("owner.cards").unwrap().read_only);
    let cards = serde_json::json!({"cards": [{"card": "o1-1", "op": "mcpServers.add",
        "by": {"kind": "client", "name": "Desk"}, "what": {"name": "s", "envKeys": ["K"]},
        "armed": false, "openedMs": 1, "expiresMs": 120001}]});
    same::<OwnerCardsData>(&cards, "owner.cards data");
    assert_eq!(check_data("owner.cards", Some(&cards)), "");
    let answer = serde_json::json!({"card": "o1-1", "allow": true});
    same::<OwnerAnswerArgs>(&answer, "owner.answer args");
    assert_eq!(check_args("owner.answer", Some(&answer)), "");
    assert_ne!(
        check_args("owner.answer", Some(&serde_json::json!({"card": "o1-1"}))),
        "",
        "allow or not is said"
    );
    let ev = serde_json::json!({"card": "o1-1", "state": "armed", "op": "chat.mcpSet",
        "by": {"kind": "terminal"}, "what": {"key": "faustian::s", "on": false},
        "openedMs": 1, "expiresMs": 120001});
    same::<faustian_proto::generated::types::OwnerCard>(&ev, "owner.card");
}

#[test]
fn a_chats_mcp_panel_reads_its_servers_and_the_window_alone_sets_them() {
    let o = op("chat.mcp").expect("in the table");
    assert_eq!((o.area, o.grant, o.since), ("chats", "read", "v3"));
    assert!(!o.agents && o.tool == Some("list_chat_mcp_servers") && o.read_only);
    assert!(o.description.contains("Never a key"));
    let args = serde_json::json!({"chat": "hub:1"});
    same::<ChatMcpArgs>(&args, "chat.mcp args");
    assert_eq!(check_args("chat.mcp", Some(&args)), "");
    let data = serde_json::json!({"chat": "hub:1", "servers": [
        {"key": "faustian::own", "name": "own", "source": "faustian", "type": "http",
         "target": "https://own.example/mcp", "onlyChats": false, "on": true,
         "status": "given", "running": true, "failed": false, "signIn": "waiting"},
        {"key": "mcpjson:/w:solo", "name": "solo", "source": "mcpjson", "scope": "/w",
         "type": "stdio", "target": "solo-mcp", "onlyChats": true, "on": false,
         "status": "chat", "running": false, "failed": false}],
        "agent": true, "reloads": true, "pending": true, "waitsFor": "running"});
    same::<ChatMcpData>(&data, "chat.mcp data");
    assert_eq!(check_data("chat.mcp", Some(&data)), "");
    let mut bad = data.clone();
    bad["servers"][0]["status"] = serde_json::json!("on");
    assert_ne!(
        check_data("chat.mcp", Some(&bad)),
        "",
        "a status is one of the rules'"
    );

    let o = op("chat.mcpSet").expect("in the table");
    assert_eq!((o.area, o.grant, o.since), ("chats", "mcpServers", "v3"));
    assert!(!o.agents && o.tool == Some("set_chat_mcp_server") && !o.read_only && !o.destructive);
    for code in [
        "proven_window_only",
        "owner_card_rejected",
        "mcp_no_reload",
        "mcp_unknown_key",
    ] {
        assert!(o.description.contains(code), "chat.mcpSet says {code}");
    }
    let set = serde_json::json!({"chat": "hub:1", "key": "faustian::own", "on": false});
    same::<ChatMcpSetArgs>(&set, "chat.mcpSet args");
    assert_eq!(check_args("chat.mcpSet", Some(&set)), "");
    assert_ne!(
        check_args(
            "chat.mcpSet",
            Some(&serde_json::json!({"chat": "hub:1", "key": "faustian::own"}))
        ),
        "",
        "on is needed"
    );
    for applies in ["now", "waits", "next", "same"] {
        let data = serde_json::json!({"chat": "hub:1", "key": "faustian::own", "on": false,
            "applies": applies});
        same::<ChatMcpSetData>(&data, "chat.mcpSet data");
        assert_eq!(check_data("chat.mcpSet", Some(&data)), "", "{applies}");
    }
    let ev = serde_json::json!({"chat": "hub:1"});
    same::<faustian_proto::generated::types::ChatMcpChanged>(&ev, "chat.mcpChanged");
}
