//! v2's unit tests of hub modules, as data (`testing/oracle/units.json`): for each case of a
//! golden file in `testing/oracle/golden/units/`, the hub's function gives what v2's own gave
//! (its `v2` column, filled by `testing/oracle/units-golden.js`, which runs v2's functions;
//! this test never runs v2), but for the cases listed as diverging, which give theirs (`hub`)
//! and differ from v2's, and the ones that wait for a hub module (`waits`), which are only
//! counted.

use faustiand::{chats::Chat, limit, options, projects, sleep, tools};
use serde_json::{Value, json};

/// Each case of `unit`'s golden file whose function is one of `fns` (the others are another
/// crate's), through `hub`; how many wait.
fn against_v2(unit: &str, fns: &[&str], hub: impl Fn(&str, &[Value]) -> Value) -> usize {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/oracle");
    let read = |p: &str| -> Value {
        serde_json::from_slice(&std::fs::read(root.join(p)).unwrap()).unwrap()
    };
    let golden = read(&format!("golden/units/{unit}.json"));
    let pinned = read("units.json")["v2_commit"].clone();
    assert_eq!(golden["v2_commit"], pinned, "{unit}: v2 at another commit");
    assert!(
        golden["v2_files"]
            .as_object()
            .is_some_and(|f| !f.is_empty()),
        "{unit}: no v2 file pinned"
    );
    let cases = golden["cases"].as_array().unwrap();
    let mut waiting = 0;
    let mine: Vec<&Value> = cases
        .iter()
        .filter(|c| fns.contains(&c["fn"].as_str().unwrap()))
        .collect();
    assert!(mine.len() >= 5, "{unit}: {} cases of {fns:?}", mine.len());
    for c in mine {
        let name = c["name"].as_str().unwrap();
        let v2 = c.get("v2").unwrap_or_else(|| {
            panic!("{unit}: {name}: no v2 column; run testing/oracle/units-golden.js")
        });
        if c.get("waits").is_some() {
            assert!(c.get("diverges").is_none(), "{unit}: {name}");
            waiting += 1;
            continue;
        }
        let got = hub(c["fn"].as_str().unwrap(), c["in"].as_array().unwrap());
        if let Some(why) = c.get("diverges") {
            assert!(
                why.as_str().is_some_and(|w| !w.is_empty()),
                "{unit}: {name}"
            );
            assert_eq!(got, c["hub"], "{unit}: {name}: the hub's, listed");
            assert_ne!(&got, v2, "{unit}: {name}: listed as diverging, but v2's");
        } else {
            assert!(c.get("hub").is_none(), "{unit}: {name}");
            assert_eq!(&got, v2, "{unit}: {name}: the hub's, v2's");
        }
    }
    waiting
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[test]
fn a_steps_output_loses_its_fence_as_in_v2() {
    let waiting = against_v2("tool-output", &["output"], |f, args| {
        assert_eq!(f, "output");
        // As an agent's update arrives: each content block is a text.
        let content: Vec<Value> = args[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| json!({"type": "content", "content": {"type": "text", "text": t}}))
            .collect();
        let mut item = tools::fresh("t1");
        tools::merge(
            &mut item,
            &json!({"toolCallId": "t1", "status": "completed", "content": content}),
        );
        item["output"].clone()
    });
    assert_eq!(waiting, 0);
}

#[test]
fn money_errors_and_free_models_are_v2s() {
    let waiting = against_v2(
        "zero-balance",
        &["isBalanceError", "freeModel"],
        |f, args| match f {
            "isBalanceError" => json!(limit::is_balance_error(text(&args[0]))),
            "freeModel" => options::free_model(args[0].as_array().unwrap()).unwrap_or(Value::Null),
            _ => panic!("{f}"),
        },
    );
    assert_eq!(waiting, 1);
}

/// How the hub counts a turn's end: an ACP stop of end_turn or refusal is done (`hub.rs`, at
/// `StopReason::EndTurn | StopReason::Refusal`); a turn that ended on an error, or its agent's
/// last words, is the limit when they say it, else cut off (`stopped_by`).
fn stop_kind(reason: &str, why: &str) -> &'static str {
    match reason {
        "end_turn" | "refusal" => "done",
        "limit" => "limit",
        _ if limit::is_limit_error(why) => "limit",
        _ => "interrupted",
    }
}

#[test]
fn a_chats_outcome_is_v2s() {
    let fns = ["stopKind", "limitAtEnd", "outcome"];
    let waiting = against_v2("chat-outcome", &fns, |f, args| match f {
        "stopKind" => json!(stop_kind(text(&args[0]), text(&args[1]))),
        "limitAtEnd" => json!(limit::is_limit_reply(text(&args[0]))),
        "outcome" => {
            let mut chat = Chat::new("k".into(), "n".into(), "a".into(), "/f".into(), 1);
            chat.set_state(text(&args[0]));
            if let Some(stop) = args[1].as_str() {
                let stop = match stop {
                    "done" => "done",
                    "limit" => "limit",
                    _ => "interrupted",
                };
                chat.items.push(json!({"kind": "user", "text": "hi"}));
                chat.items.push(json!({"kind": "agent", "text": "ok"}));
                chat.set_stop(stop, None);
            }
            // v2's `turnWasOpen` (args[2]): an agent that exits in an open turn has the hub set
            // the turn's stop (`stopped_by` in hub.rs, on `AgentEvent::Exited`).
            if args[2] == true {
                chat.set_stop("interrupted", None);
            }
            json!(chat.outcome())
        }
        _ => panic!("{f}"),
    });
    assert_eq!(waiting, 1);
}

/// v2's test tree (`treeOf`: `[id, parent, status, extra]`, ordered as listed) as the hub reads
/// it: each item from a file.
fn tree(spec: &Value) -> projects::model::Items {
    let mut items = projects::model::Items::new();
    for (i, row) in spec.as_array().unwrap().iter().enumerate() {
        let id = text(&row[0]);
        let mut fm = format!("---\nid: {id}\n");
        if let Some(parent) = row[1].as_str() {
            fm += &format!("parent: {parent}\n");
        }
        fm += &format!(
            "order: {}\ntitle: {id}\nstatus: {}\n",
            char::from(b'b' + i as u8),
            text(&row[2])
        );
        let extra = &row[3];
        if let Some(by) = extra["blockedBy"].as_array() {
            let by: Vec<&str> = by.iter().map(text).collect();
            fm += &format!("blockedBy: [{}]\n", by.join(", "));
        }
        if extra["draft"] == true {
            fm += "draft: true\n";
        }
        fm += "---\n";
        let entry = projects::model::read_item(&fm, id, id, id);
        assert!(entry.item().is_some(), "{fm}");
        items.insert(id.to_string(), entry);
    }
    items
}

/// A number as v2's JSON says it: a whole one without a fraction.
fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

/// An `ITEM:` line's action as v2's `itemLines` gives it.
fn action(a: &projects::lines::Action) -> Value {
    use projects::lines::Action;
    match a {
        Action::Done(t) => json!({"kind": "done", "text": t}),
        Action::Review(t) => json!({"kind": "review", "text": t}),
        Action::Ask(t) => json!({"kind": "ask", "text": t}),
        Action::Flag { add, remove } => json!({"kind": "flag", "add": add, "remove": remove}),
        Action::Finding {
            severity,
            file,
            line,
            text,
        } => json!({"kind": "finding", "severity": severity, "file": file,
            "line": line.map_or(Value::Null, number), "text": text}),
        Action::Verdict { verdict, comment } => {
            json!({"kind": "verdict", "verdict": verdict, "comment": comment})
        }
    }
}

/// A planned item as v2's `itemsBlock` gives it.
fn planned(p: &projects::lines::Planned) -> Value {
    let mut out = json!({"title": p.title, "description": p.description, "criteria": p.criteria,
        "after": p.after, "children": p.children.iter().map(planned).collect::<Vec<_>>()});
    if let Some(size) = &p.size {
        out["size"] = json!(size);
    }
    out
}

/// Who asks, from v2's caller.
fn caller(c: &Value) -> projects::model::Caller<'_> {
    match c["kind"].as_str() {
        Some("user") => projects::model::Caller::User,
        Some("agent") => projects::model::Caller::Agent {
            item: c["item"].as_str(),
            role: c["role"].as_str(),
            may_accept: c["mayAccept"] == true,
        },
        _ => projects::model::Caller::Other,
    }
}

#[test]
fn work_items_are_ordered_rolled_up_and_allowed_as_in_v2() {
    use projects::{lines, model};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/oracle");
    let golden: Value =
        serde_json::from_slice(&std::fs::read(root.join("golden/units/workitems.json")).unwrap())
            .unwrap();
    let trees = &golden["trees"];
    let fns = [
        "between",
        "spread",
        "numbers",
        "rollup",
        "blockers",
        "makesCycle",
        "may",
        "itemLines",
        "itemsBlock",
    ];
    let waiting = against_v2("workitems", &fns, |f, args| {
        let items = || tree(&trees[text(&args[0])]);
        match f {
            "between" => json!(model::between(text(&args[0]), text(&args[1]))),
            "spread" => json!(model::spread(args[0].as_u64().unwrap() as usize)),
            "numbers" => {
                let numbers = model::index(&items(), text(&args[1])).numbers;
                json!(
                    numbers
                        .into_iter()
                        .collect::<std::collections::BTreeMap<_, _>>()
                )
            }
            "rollup" => {
                let has = |list: &Value, id: &str| list.as_array().unwrap().iter().any(|x| x == id);
                let (own, needs) = (&args[2], &args[3]);
                let all = model::rollup(&items(), text(&args[1]), &|id| has(own, id), &|id| {
                    has(needs, id)
                });
                let mut out = serde_json::Map::new();
                for (id, p) in all
                    .into_iter()
                    .collect::<std::collections::BTreeMap<_, _>>()
                {
                    let mut v = p.to_json();
                    v["text"] = json!(p.text());
                    out.insert(id, v);
                }
                Value::Object(out)
            }
            "blockers" => {
                let items = items();
                let item = items[text(&args[1])].item().unwrap();
                json!(model::blockers(&items, item, text(&args[2])))
            }
            "makesCycle" => {
                let by: Vec<String> = args[2]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| text(x).to_string())
                    .collect();
                json!(model::makes_cycle(&items(), text(&args[1]), &by))
            }
            "may" => {
                let items = items();
                let target = args[4].as_str().and_then(|id| items[id].item());
                let settings = model::Settings {
                    agents_may_create: args[5]["agentsMayCreate"] == true,
                    agents_may_claim: args[5]["agentsMayClaim"] == true,
                };
                json!(model::may(
                    &caller(&args[2]),
                    text(&args[3]),
                    target,
                    &items,
                    text(&args[1]),
                    settings
                ))
            }
            "itemLines" => {
                let l = lines::item_lines(text(&args[0]));
                json!({"actions": l.actions.iter().map(action).collect::<Vec<_>>(),
                    "problems": l.problems})
            }
            "itemsBlock" => lines::items_block(text(&args[0])).map_or(Value::Null, |b| {
                json!({"items": b.items.iter().map(planned).collect::<Vec<_>>(),
                    "problems": b.problems})
            }),
            _ => panic!("{f}"),
        }
    });
    assert_eq!(waiting, 0);
}

/// A process as the hub lists it, from v2's (a command line alone has no program; a start time
/// in ms is the hub's in whole seconds).
fn process(p: &Value) -> sleep::Proc {
    sleep::Proc {
        pid: p["pid"].as_u64().unwrap_or(0) as u32,
        ppid: p["ppid"].as_u64().unwrap_or(0) as u32,
        comm: p["comm"].as_str().unwrap_or("").to_string(),
        command: p["command"].as_str().unwrap_or("").to_string(),
        started: p["started"].as_u64().map(|ms| ms / 1000),
        cpu_ms: None,
    }
}

#[test]
fn mcp_servers_and_processes_are_known_as_in_v2() {
    let fns = ["isServer", "shownName", "sameProcess"];
    let waiting = against_v2("sleep", &fns, |f, args| match f {
        "isServer" => {
            let s = &args[1];
            let server = sleep::Server {
                name: s["name"].as_str().unwrap_or("").to_string(),
                command: text(&s["command"]).to_string(),
                args: s["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| text(a).to_string())
                    .collect(),
            };
            json!(sleep::is_server(&process(&args[0]), &server))
        }
        "shownName" => json!(sleep::shown_name(&process(&args[0]))),
        "sameProcess" => json!(sleep::same_process(&process(&args[0]), &process(&args[1]))),
        _ => panic!("{f}"),
    });
    assert_eq!(waiting, 0);
}
