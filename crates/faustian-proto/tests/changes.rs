//! ED-M1-39: the editor and review rows of plan/04-deep §4.4 are in the op table the CLI and
//! `faustian-mcp` are built from, under the names plan/12 §6 settled (`changes.*`), with the
//! grants `edit`, `changes` and `changesDecide`; agents lack `changesDecide` by default.
//! Also ED-M1-29: the ledger record types read and write the samples the validators accept.
//! (The same checks on the generated JavaScript and TypeScript: schema/tools/changes-ops.test.mjs.)

use faustian_proto::generated::ops::*;
use faustian_proto::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// (op, grant, open to agents, MCP tool, CLI words).
type Row = (
    &'static str,
    &'static str,
    bool,
    Option<&'static str>,
    Option<&'static [&'static str]>,
);
const ROWS: &[Row] = &[
    (
        "changes.list",
        "changes",
        true,
        Some("changes_list"),
        Some(&["changes", "list"]),
    ),
    (
        "changes.get",
        "changes",
        true,
        Some("changes_get"),
        Some(&["changes", "show"]),
    ),
    (
        "changes.diff",
        "changes",
        true,
        Some("changes_diff"),
        Some(&["changes", "diff"]),
    ),
    (
        "changes.watch",
        "changes",
        true,
        None,
        Some(&["changes", "watch"]),
    ),
    (
        "changes.decide",
        "changesDecide",
        true,
        Some("changes_decide"),
        None,
    ),
    ("changes.lease", "changesDecide", true, None, None),
    ("changes.release", "changesDecide", true, None, None),
    ("changes.observe", "changesDecide", false, None, None),
    ("changes.record.begin", "changesDecide", true, None, None),
    ("changes.record.end", "changesDecide", true, None, None),
    ("editor.apply", "edit", true, Some("editor_apply"), None),
    ("editor.claim", "ui", false, None, None),
    ("editor.release", "ui", false, None, None),
];

fn row(name: &str) -> &'static OpInfo {
    op(name).unwrap_or_else(|| panic!("{name} is in the op table"))
}

/// The MCP tools an agent that holds `grants` is offered.
fn tools(grants: &[&str]) -> Vec<&'static str> {
    OPS.iter()
        .filter(|o| refusal(o, grants, true).is_none())
        .filter_map(|o| o.tool)
        .collect()
}

#[test]
fn agents_lack_changes_decide_by_default() {
    assert_eq!(grant("changesDecide").unwrap().agents, AgentsHold::ByUser);
    assert!(!AGENT_GRANTS.contains(&"changesDecide"));
    let defaults: Vec<&str> = GRANTS
        .iter()
        .filter(|g| g.agents == AgentsHold::Default)
        .map(|g| g.name)
        .collect();
    assert_eq!(AGENT_GRANTS, defaults.as_slice());

    let deciding: Vec<&OpInfo> = OPS.iter().filter(|o| o.grant == "changesDecide").collect();
    assert_eq!(deciding.len(), 6);
    for op in &deciding {
        let no = refusal(op, AGENT_GRANTS, true)
            .unwrap_or_else(|| panic!("{} must be refused to a default agent", op.name));
        if op.name == "changes.observe" {
            assert!(
                no.starts_with("changes.observe: agents cannot do this"),
                "{no}"
            );
        } else {
            assert_eq!(
                no,
                format!("not allowed: {} needs the changesDecide grant", op.name)
            );
        }
        // No other grant an agent holds opens it.
        assert_eq!(op.agent_grant, None, "{}", op.name);
        assert_eq!(op.agents_if, None, "{}", op.name);
    }
    assert!(!tools(AGENT_GRANTS).contains(&"changes_decide"));

    // Reading change sets and writing through the editor are an agent's by default.
    for g in ["changes", "edit"] {
        assert!(AGENT_GRANTS.contains(&g), "{g}");
    }
    for name in [
        "changes.list",
        "changes.get",
        "changes.diff",
        "changes.watch",
        "editor.apply",
    ] {
        assert_eq!(refusal(row(name), AGENT_GRANTS, true), None, "{name}");
    }
    for tool in [
        "changes_list",
        "changes_get",
        "changes_diff",
        "editor_apply",
    ] {
        assert!(tools(AGENT_GRANTS).contains(&tool), "{tool}");
    }
}

#[test]
fn a_chat_given_changes_decide_may_decide_but_never_speaks_for_the_app() {
    let mut reviewer = AGENT_GRANTS.to_vec();
    reviewer.push("changesDecide");
    for name in [
        "changes.decide",
        "changes.lease",
        "changes.release",
        "changes.record.begin",
        "changes.record.end",
    ] {
        assert_eq!(refusal(row(name), &reviewer, true), None, "{name}");
    }
    assert!(tools(&reviewer).contains(&"changes_decide"));

    assert_eq!(grant("ui").unwrap().agents, AgentsHold::Never);
    let everything: Vec<&str> = GRANTS.iter().map(|g| g.name).collect();
    for name in ["editor.claim", "editor.release", "changes.observe"] {
        let no = refusal(row(name), &everything, true).expect(name);
        assert!(no.contains("agents cannot do this"), "{name}: {no}");
    }
    // Not an agent (the app, the user's terminal): the grant alone decides.
    for (name, grant, ..) in ROWS {
        assert_eq!(refusal(row(name), &everything, false), None, "{name}");
        assert_eq!(
            refusal(row(name), &["read"], false),
            Some(format!("not allowed: {name} needs the {grant} grant"))
        );
    }
}

#[test]
fn the_rows_of_plan_04_are_in_the_table_the_cli_and_mcp_are_built_from() {
    for (name, grant, agents, tool, words) in ROWS {
        let r = row(name);
        assert_eq!(
            (r.grant, r.agents, r.tool),
            (*grant, *agents, *tool),
            "{name}"
        );
        assert_eq!((r.since, r.feature), ("v3", Some("changes")), "{name}");
        assert_eq!(r.area, name.split('.').next().unwrap(), "{name}");
        match (words, r.cli) {
            (Some(words), Cli::Path(path)) => assert_eq!(*words, path, "{name}"),
            (None, Cli::None(why)) => assert!(why.len() > 10, "{name}: why it has no command"),
            (_, other) => panic!("{name}: {other:?}"),
        }
        assert!(
            self::grant(grant).is_some(),
            "{grant} is in the grants table"
        );
    }
    let mine: Vec<&str> = OPS
        .iter()
        .filter(|o| o.area == "changes" || o.area == "editor")
        .map(|o| o.name)
        .collect();
    let listed: Vec<&str> = ROWS.iter().map(|r| r.0).collect();
    assert_eq!(mine, listed, "no other row in these areas");
    // 04-deep's first names are not ops: review.* is v2's, for project items, and stays.
    for old in [
        "review.list",
        "review.decide",
        "review.lease",
        "editor.open",
    ] {
        assert!(op(old).is_none(), "{old}");
    }
    assert_eq!(row("review.start").since, "v2");
    assert_eq!(row("review.submit").since, "v2");
    // Every grant an op names is described, and none is described twice.
    for o in OPS {
        assert!(self::grant(o.grant).is_some(), "{}: {}", o.name, o.grant);
    }
    let mut names: Vec<&str> = GRANTS.iter().map(|g| g.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), GRANTS.len());
    assert!(EVENTS.contains(&("changes.updated", "ChangesUpdated")));
    assert!(row("changes.decide").destructive);
    assert!(row("changes.list").read_only && row("changes.list").has_data);
}

#[test]
fn arguments_of_the_change_set_ops_are_checked_like_every_op() {
    let check = |op: &str, args: Value| check_args(op, Some(&args));
    assert_eq!(check("changes.list", serde_json::json!({})), "");
    assert_eq!(
        check("changes.list", serde_json::json!({"state": "open"})),
        "changes.list: state must be one of: pending, conflicted, stale, decided, all"
    );
    assert_eq!(
        check("changes.decide", serde_json::json!({})),
        "changes.decide: decision is required"
    );
    assert_eq!(
        check(
            "changes.decide",
            serde_json::json!({"decision": "reject", "mode": "keep-later", "targets": ["01jg7k:2:3"], "dryRun": true})
        ),
        ""
    );
    assert_eq!(
        check(
            "editor.apply",
            serde_json::json!({"path": "a", "baseHash": "absent", "edits": [{"range": {"start": 0}, "text": "x"}]})
        ),
        "editor.apply: edits[0].range.end is required"
    );
    let args: ChangesDecideArgs = serde_json::from_value(
        serde_json::json!({"decision": "reject", "mode": "cascade", "chat": "Recep"}),
    )
    .unwrap();
    assert_eq!(args.decision, ChangesDecideArgsDecision::Reject);
    assert_eq!(args.mode, Some(ChangesDecideArgsMode::Cascade));
    assert_eq!(args.targets, None);
}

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
fn ledger_and_change_set_samples_round_trip_through_the_types() {
    let s = samples();
    let t = &s["types"];
    let records = t["LedgerRecord"].as_array().unwrap();
    assert_eq!(records.len(), 8, "a sample of every ledger record type");
    for v in records {
        same::<LedgerRecord>(v, "LedgerRecord");
        assert_eq!(validate("LedgerRecord", Some(v)), "");
        let typed: LedgerRecord = serde_json::from_value(v.clone()).unwrap();
        assert_ne!(typed, LedgerRecord::Unknown, "{v}");
    }
    for (name, v) in [
        ("LedgerFormat", &t["LedgerFormat"][0]),
        ("LedgerProject", &t["LedgerProject"][0]),
        ("ChangeSets", &t["ChangeSets"][0]),
        ("DecisionReport", &t["DecisionReport"][0]),
        ("ChangesUpdated", &t["ChangesUpdated"][0]),
    ] {
        assert_eq!(validate(name, Some(v)), "", "{name}");
    }
    same::<LedgerFormat>(&t["LedgerFormat"][0], "LedgerFormat");
    same::<LedgerProject>(&t["LedgerProject"][0], "LedgerProject");
    same::<ChangeSets>(&t["ChangeSets"][0], "ChangeSets");
    same::<DecisionReport>(&t["DecisionReport"][0], "DecisionReport");
    same::<ChangesUpdated>(&t["ChangesUpdated"][0], "ChangesUpdated");
    let d = &s["data"];
    same::<ChangesListData>(&d["changes.list"], "changes.list");
    same::<ChangesGetData>(&d["changes.get"], "changes.get");
    same::<ChangesDiffData>(&d["changes.diff"], "changes.diff");
    same::<ChangesWatchData>(&d["changes.watch"], "changes.watch");
    same::<ChangesDecideData>(&d["changes.decide"], "changes.decide");
    same::<ChangesLeaseData>(&d["changes.lease"], "changes.lease");
    same::<ChangesObserveData>(&d["changes.observe"], "changes.observe");
    same::<ChangesRecordEndData>(&d["changes.record.end"], "changes.record.end");
    same::<EditorApplyData>(&d["editor.apply"], "editor.apply");
    for (name, v) in d.as_object().unwrap() {
        if name.starts_with("changes.") || name.starts_with("editor.") {
            assert_eq!(check_data(name, Some(v)), "", "{name}");
        }
    }
}

#[test]
fn a_ledger_record_of_a_later_type_or_with_later_fields_is_read_not_refused() {
    let later: LedgerRecord =
        serde_json::from_str(r#"{"v":1,"seq":9,"t":0,"type":"blob.collected","hash":"x"}"#)
            .unwrap();
    assert_eq!(later, LedgerRecord::Unknown);
    let closed: LedgerRecord = serde_json::from_str(
        r#"{"v":1,"seq":9,"t":0,"type":"cs.closed","cs":"01jg7k00000000000000000001","later":[1]}"#,
    )
    .unwrap();
    let LedgerRecord::CsClosed(closed) = closed else {
        panic!("cs.closed")
    };
    assert_eq!((closed.v, closed.seq, closed.t), (1, 9, 0));
    assert_eq!(closed.cs, "01jg7k00000000000000000001");
    // The types refuse what serde can see is wrong: a missing or mistyped required field.
    for bad in [
        r#"{"v":1,"seq":9,"t":0,"type":"cs.closed"}"#,
        r#"{"v":1,"t":0,"type":"cs.closed","cs":"x"}"#,
        r#"{"v":1,"seq":"9","t":0,"type":"cs.closed","cs":"x"}"#,
        r#"{"v":1,"seq":9,"t":0,"type":"file.observed","cs":"x","file":"0","path":"a","before":"absent","after":"absent","kind":"deleted","diffAlgo":"histogram-v1"}"#,
    ] {
        assert!(serde_json::from_str::<LedgerRecord>(bad).is_err(), "{bad}");
    }
}
