use fa_chat_pane::{
    Call, ChatPane, HubIn, Out,
    drafts::Drafts,
    model::{Applied, ChatModel, placeholder},
    page::{COMPAT_JS, PANE_CSS, Urls, chat_html},
    replay::{PLAYED, Replay},
};
use fa_island_proto::check_host;
use s1_bridge::envelope::Envelope;
use serde_json::{Value, json};

const CHAT: &str = "w1:c1";

fn page_of(n: u64, items: Vec<Value>, next_before: Option<u64>) -> Value {
    let mut p = json!({ "chat": CHAT, "epoch": 3, "seq": 0, "total": n, "first": 0, "items": items, "meta": { "state": "idle" } });
    if let Some(b) = next_before {
        p["nextBefore"] = b.into();
    }
    p
}

fn item(n: u64, kind: &str, text: &str) -> Value {
    json!({ "id": format!("id-{n}"), "n": n, "rev": 0, "kind": kind, "text": text })
}

fn delta(ops: Value) -> Value {
    json!({ "chat": CHAT, "epoch": 3, "total": 2, "ops": ops })
}

#[test]
/// A wrong offset used to resubscribe; it now fetches the one item again. A `reset` still
/// resubscribes.
fn text_deltas_append_and_a_wrong_offset_resubscribes() {
    let mut m = ChatModel::from_page(&page_of(
        2,
        vec![item(0, "user", "hi"), item(1, "agent", "Hé")],
        None,
    ))
    .unwrap();
    // "Hé" is two UTF-16 units.
    let ok = m.apply(&delta(
        json!([{ "op": "text", "n": 1, "field": "text", "at": 2, "add": "llo 👋" }]),
    ));
    assert_eq!(
        ok,
        Applied::Changed {
            ids: vec!["id-1".into()],
            refetch: vec![]
        }
    );
    assert_eq!(m.by_id("id-1").unwrap()["text"], "Héllo 👋");
    let late = m.apply(&delta(
        json!([{ "op": "text", "n": 1, "field": "text", "at": 3, "add": "x" }]),
    ));
    assert_eq!(
        late,
        Applied::Changed {
            ids: vec![],
            refetch: vec![1]
        }
    );
    assert_eq!(m.by_id("id-1").unwrap()["text"], "Héllo 👋", "unchanged");
    let reset = m.apply(&delta(json!([{ "op": "reset", "reason": "gone" }])));
    assert_eq!(reset, Applied::Resubscribe("gone".into()));
}

#[test]
fn an_older_revision_is_ignored_and_another_epoch_resubscribes() {
    let mut newer = item(1, "agent", "new");
    newer["rev"] = 5.into();
    let mut m =
        ChatModel::from_page(&page_of(2, vec![item(0, "user", "hi"), newer], None)).unwrap();
    let old = item(1, "agent", "old");
    assert_eq!(
        m.apply(&delta(json!([{ "op": "upsert", "item": old }]))),
        Applied::Changed {
            ids: vec![],
            refetch: vec![]
        }
    );
    assert_eq!(m.by_id("id-1").unwrap()["text"], "new");
    let mut other = delta(json!([]));
    other["epoch"] = 4.into();
    assert!(matches!(m.apply(&other), Applied::Resubscribe(_)));
    assert!(matches!(
        m.apply(&delta(json!([{ "op": "reset", "reason": "x" }]))),
        Applied::Resubscribe(_)
    ));
}

#[test]
fn order_has_placeholders_for_items_above_while_there_are_any() {
    let m = ChatModel::from_page(&page_of(
        5,
        vec![item(3, "user", "a"), item(4, "agent", "b")],
        Some(3),
    ))
    .unwrap();
    assert_eq!(
        m.order(),
        vec![
            placeholder(0),
            placeholder(1),
            placeholder(2),
            "id-3".into(),
            "id-4".into()
        ]
    );
    assert_eq!(m.above(), 3);
    let start = ChatModel::from_page(&page_of(
        5,
        vec![item(3, "user", "a"), item(4, "agent", "b")],
        None,
    ))
    .unwrap();
    assert_eq!(start.order(), vec!["id-3".to_string(), "id-4".into()]);
}

fn posts(out: &[Out]) -> Vec<&Envelope> {
    out.iter()
        .filter_map(|o| match o {
            Out::Page(e) => {
                assert!(check_host(e).is_ok(), "{} {:?}", e.t, check_host(e));
                Some(e)
            }
            Out::Hub(_) => None,
        })
        .collect()
}

fn calls(out: &[Out]) -> Vec<&Call> {
    out.iter()
        .filter_map(|o| match o {
            Out::Hub(c) => Some(c),
            Out::Page(_) => None,
        })
        .collect()
}

#[test]
fn the_page_gets_the_whole_chat_once_both_the_page_and_the_chat_are_ready() {
    let mut pane = ChatPane::new(CHAT);
    let out = pane.start();
    assert_eq!(calls(&out)[0].op, "chat.subscribe");
    assert_eq!(calls(&out)[0].args["chat"], CHAT);
    assert!(pane.on_page_ready().is_empty(), "no chat yet");
    let out = pane.on_hub(HubIn::Page(page_of(1, vec![item(0, "user", "hi")], None)));
    let sent = posts(&out);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].t, "chat.update");
    let b = sent[0].b.as_ref().unwrap();
    assert_eq!(b["full"], true);
    assert_eq!(b["order"], json!(["id-0"]));
    // A reloaded page says sys.ready again and gets it all again.
    assert_eq!(posts(&pane.on_page_ready()).len(), 1);
}

#[test]
fn the_page_is_told_chat_draft_max_when_it_opens_and_when_a_refusal_names_another() {
    let mut pane = ChatPane::new(CHAT);
    let start = pane.start();
    let read = calls(&start)
        .into_iter()
        .find(|c| c.op == "limits.list")
        .expect("limits.list");
    assert_eq!(read.args, json!({ "key": "chat.draftMax" }));
    let row = |most: u64| {
        json!({ "limits": [{ "key": "chat.draftMax", "class": "neutral", "set": false,
            "parts": [{ "unit": "characters", "default": 100_000, "min": 10_000,
                "max": 1_000_000, "value": most }] }] })
    };
    // Read before the page is there: it is told once it is ready, and a page made again is
    // told again.
    assert!(pane.on_hub(HubIn::Limits(row(100_000))).is_empty());
    let limits_in = |out: &[Out]| -> Vec<Value> {
        posts(out)
            .into_iter()
            .filter(|e| e.t == "chat.limits")
            .map(|e| e.b.clone().unwrap())
            .collect()
    };
    assert_eq!(
        limits_in(&pane.on_page_ready()),
        vec![json!({ "draftMax": 100_000 })]
    );
    assert_eq!(
        limits_in(&pane.on_page_ready()),
        vec![json!({ "draftMax": 100_000 })]
    );
    // The same again tells nothing; a row with no value (none set, no default) neither.
    assert!(pane.on_hub(HubIn::Limits(row(100_000))).is_empty());
    let mut none = row(1);
    none["limits"][0]["parts"][0]
        .as_object_mut()
        .unwrap()
        .remove("value");
    assert!(pane.on_hub(HubIn::Limits(none)).is_empty());
    // A message refused as longer than another most (set since): the page says that one from
    // now on, before the text comes back.
    let send = Envelope::event(
        "chat.send",
        Some(json!({ "text": "x".repeat(10_001), "attachments": [], "mode": "queue" })),
    );
    let tag = calls(&pane.on_page(&send))[0].tag;
    let back = pane.on_hub(HubIn::Refused {
        op: "chat.send".into(),
        tag,
        msg: "too long".into(),
        detail: json!({"code": "message_too_long",
            "args": {"length": 10_001, "max": 10_000, "setting": "chat.draftMax"}}),
    });
    let said: Vec<&str> = posts(&back).iter().map(|e| e.t.as_str()).collect();
    assert_eq!(said, ["chat.limits", "chat.draft"]);
    assert_eq!(limits_in(&back), vec![json!({ "draftMax": 10_000 })]);
}

#[test]
fn a_long_chat_goes_in_chunks_and_the_full_one_comes_last() {
    let items: Vec<Value> = (0..600).map(|n| item(n, "user", "x")).collect();
    let mut pane = ChatPane::new(CHAT);
    pane.on_page_ready();
    let out = pane.on_hub(HubIn::Page(page_of(600, items, None)));
    let sent = posts(&out);
    let fulls: Vec<bool> = sent
        .iter()
        .map(|e| e.b.as_ref().unwrap()["full"] == true)
        .collect();
    assert_eq!(fulls, vec![false, false, true]);
    let carried: usize = sent
        .iter()
        .map(|e| e.b.as_ref().unwrap()["items"].as_array().unwrap().len())
        .sum();
    assert_eq!(carried, 600);
}

#[test]
fn what_the_page_sends_becomes_hub_calls() {
    let mut pane = ChatPane::new(CHAT);
    let send = Envelope::event(
        "chat.send",
        Some(json!({ "text": "hello", "attachments": [], "mode": "queue" })),
    );
    let out = pane.on_page(&send);
    assert_eq!(
        calls(&out),
        vec![&Call {
            op: "chat.send",
            args: json!({ "chat": CHAT, "text": "hello", "queue": true }),
            tag: Some(1)
        }]
    );
    // Refused by the hub (longer than chat.draftMax): the text back in the box, whole, and the
    // words naming the limit.
    let back = pane.on_hub(HubIn::Refused {
        op: "chat.send".into(),
        tag: Some(1),
        msg: "The message has 6 characters; it may have at most 5 (setting: chat.draftMax).".into(),
        detail: json!({"code": "message_too_long",
            "args": {"length": 6, "max": 5, "setting": "chat.draftMax"}}),
    });
    match &back[..] {
        [Out::Page(env)] => {
            assert_eq!(env.t, "chat.draft");
            let b = env.b.as_ref().unwrap();
            assert_eq!((&b["text"], &b["prepend"]), (&json!("hello"), &json!(true)));
            assert!(
                b["note"].as_str().unwrap_or("").contains("chat.draftMax"),
                "{b}"
            );
        }
        _ => panic!("{back:?}"),
    }
    // The page's own message (v2's send) joins a running turn the agent can take it into.
    let steer = Envelope::event(
        "chat.send",
        Some(json!({ "text": "also", "attachments": [], "mode": "steer" })),
    );
    assert_eq!(
        calls(&pane.on_page(&steer))[0].args,
        json!({ "chat": CHAT, "text": "also", "queue": false })
    );
    let blank = Envelope::event(
        "chat.send",
        Some(json!({ "text": "  ", "attachments": [], "mode": "queue" })),
    );
    assert!(pane.on_page(&blank).is_empty());
    let out = pane.on_page(&Envelope::event("chat.cancel", Some(json!({}))));
    assert_eq!(calls(&out)[0].op, "chat.stop");
    // The composer's ↻: the hub picks the agent's command.
    let out = pane.on_page(&Envelope::event("chat.mcpRefresh", Some(json!({}))));
    assert_eq!(
        calls(&out),
        vec![&Call {
            op: "chat.mcpRefresh",
            args: json!({ "chat": CHAT }),
            tag: None
        }]
    );
}

/// The page's chat.draft is kept on disk, and the next pane of the chat (the app started
/// again) gives it to its page once it is ready; a sent message, or an emptied box, is no
/// longer kept. Without drafts nothing is kept or given.
#[test]
fn the_draft_the_page_sends_is_kept_and_given_to_the_next_page() {
    let root = tempfile::tempdir().unwrap();
    let drafts = || Some(Drafts::under(root.path()));
    let draft = |text: &str| Envelope::event("chat.draft", Some(json!({ "text": text })));
    let given = |out: &[Out]| -> Vec<Value> {
        posts(out)
            .into_iter()
            .filter(|e| e.t == "chat.draft")
            .map(|e| e.b.clone().unwrap())
            .collect()
    };
    let mut pane = ChatPane::new(CHAT).keeping_drafts(drafts());
    assert!(pane.on_page(&draft("yarım\nkalan")).is_empty());
    let mut next = ChatPane::new(CHAT).keeping_drafts(drafts());
    assert_eq!(
        given(&next.on_page_ready()),
        [json!({ "text": "yarım\nkalan" })]
    );
    // Another chat has none.
    let mut other = ChatPane::new("w1:c2").keeping_drafts(drafts());
    assert!(given(&other.on_page_ready()).is_empty());

    // Sent: gone, even if the page never says the box is empty.
    let send = Envelope::event(
        "chat.send",
        Some(json!({ "text": "yarım\nkalan", "attachments": [], "mode": "queue" })),
    );
    pane.on_page(&send);
    let mut next = ChatPane::new(CHAT).keeping_drafts(drafts());
    assert!(given(&next.on_page_ready()).is_empty());

    // Emptied: gone too.
    pane.on_page(&draft("again"));
    pane.on_page(&draft(""));
    let mut next = ChatPane::new(CHAT).keeping_drafts(drafts());
    assert!(given(&next.on_page_ready()).is_empty());

    // Without drafts: nothing kept.
    let mut bare = ChatPane::new(CHAT);
    bare.on_page(&draft("kept nowhere"));
    let mut next = ChatPane::new(CHAT).keeping_drafts(drafts());
    assert!(given(&next.on_page_ready()).is_empty());
}

/// Runs the pane against the replay until nothing is due; returns what was posted.
fn run(
    pane: &mut ChatPane,
    replay: &mut Replay,
    mut out: Vec<Out>,
    now: &mut u64,
) -> Vec<Envelope> {
    let mut posted = Vec::new();
    loop {
        while let Some(o) = out.pop() {
            match o {
                Out::Page(e) => {
                    assert!(check_host(&e).is_ok(), "{} {:?}", e.t, check_host(&e));
                    posted.push(e);
                }
                Out::Hub(c) => {
                    for h in replay.call(&c, *now) {
                        out.extend(pane.on_hub(h));
                    }
                }
            }
        }
        let Some(at) = replay.next_due() else { break };
        *now = at;
        for h in replay.poll(at) {
            out.extend(pane.on_hub(h));
        }
    }
    posted
}

#[test]
fn the_replay_plays_its_session_and_streams_an_answer_to_a_send() {
    let mut pane = ChatPane::new(CHAT);
    let mut replay = Replay::new(CHAT);
    let mut now = 1_000_000;
    let start = pane.start();
    let mut ready = pane.on_page_ready();
    ready.extend(start);
    let posted = run(&mut pane, &mut replay, ready, &mut now);
    let m = pane.model().unwrap();
    let held = m.len();
    assert!(held > PLAYED, "the session loaded");
    assert!(posted.iter().any(|e| e.b.as_ref().unwrap()["full"] == true));
    assert_eq!(m.meta["state"], "idle");

    let send = Envelope::event(
        "chat.send",
        Some(json!({ "text": "Hi there", "attachments": [], "mode": "queue" })),
    );
    let out = pane.on_page(&send);
    let posted = run(&mut pane, &mut replay, out, &mut now);
    let m = pane.model().unwrap();
    assert_eq!(m.len(), held + 2);
    let last: Vec<&Value> = m.items().collect();
    assert_eq!(last[held]["text"], "Hi there");
    let answer = last[held + 1]["text"].as_str().unwrap();
    assert!(answer.contains("8 characters"), "{answer}");
    // It came in pieces: many partial updates, each with the answer as it stood.
    let pieces = posted
        .iter()
        .filter(|e| {
            e.b.as_ref().unwrap()["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent")
        })
        .count();
    assert!(pieces > 5, "{pieces}");
    assert_eq!(m.meta["state"], "idle");
}

#[test]
fn stop_cuts_the_answer_where_it_stood_and_the_pane_keeps_in_step() {
    let mut pane = ChatPane::new(CHAT);
    let mut replay = Replay::new(CHAT);
    let mut now = 5_000;
    let mut first = pane.start();
    first.extend(pane.on_page_ready());
    run(&mut pane, &mut replay, first, &mut now);
    let held = pane.model().unwrap().len();
    let send = Envelope::event(
        "chat.send",
        Some(json!({ "text": "Go", "attachments": [], "mode": "queue" })),
    );
    for o in pane.on_page(&send) {
        if let Out::Hub(c) = o {
            replay.call(&c, now);
        }
    }
    // Let a few pieces through, then stop.
    let mut seen = 0;
    while seen < 4 {
        let at = replay.next_due().unwrap();
        now = at;
        for h in replay.poll(at) {
            if matches!(h, HubIn::Delta(_)) {
                seen += 1;
            }
            pane.on_hub(h);
        }
    }
    let stop = pane.on_page(&Envelope::event("chat.cancel", Some(json!({}))));
    run(&mut pane, &mut replay, stop, &mut now);
    // Then the replay's state and the pane's agree: a subscribe now gives what the pane holds.
    let m = pane.model().unwrap();
    let again = replay.call(
        &Call {
            op: "chat.subscribe",
            args: json!({ "chat": CHAT, "tail": 200 }),
            tag: None,
        },
        now,
    );
    let HubIn::Page(page) = &again[0] else {
        panic!("a page")
    };
    let fresh = ChatModel::from_page(page).unwrap();
    assert_eq!(fresh.len(), m.len());
    assert!(m.len() > held);
    for (a, b) in fresh.items().zip(m.items()) {
        assert_eq!(a["text"], b["text"]);
    }
    assert_eq!(m.meta["state"], "idle");
}

#[test]
fn scrolling_up_fetches_earlier_items_through_chat_page() {
    let mut pane = ChatPane::new(CHAT);
    let mut replay = Replay::new(CHAT);
    let mut now = 0;
    // A short tail, so there is something above.
    replay.call(
        &Call {
            op: "chat.subscribe",
            args: json!({ "chat": CHAT }),
            tag: None,
        },
        now,
    );
    let HubIn::Page(page) = replay
        .call(
            &Call {
                op: "chat.subscribe",
                args: json!({ "chat": CHAT, "tail": 10 }),
                tag: None,
            },
            now,
        )
        .remove(0)
    else {
        panic!("a page")
    };
    pane.on_page_ready();
    let first = pane.on_hub(HubIn::Page(page));
    let posted = run(&mut pane, &mut replay, first, &mut now);
    assert!(posted.iter().any(|e| e.b.as_ref().unwrap()["full"] == true));
    // The order as the page last got it (the played items came after the full update).
    let order: Vec<Value> = pane
        .model()
        .unwrap()
        .order()
        .into_iter()
        .map(Value::from)
        .collect();
    let low = order
        .iter()
        .position(|id| !id.as_str().unwrap().starts_with("n:"))
        .unwrap();
    assert!(low > 0, "placeholders above");
    let ask = Envelope::request(
        "chat.fetchEarlier",
        7,
        Some(json!({ "before": order[low], "count": 5 })),
    );
    let out = pane.on_page(&ask);
    assert_eq!(calls(&out)[0].op, "chat.page");
    let posted = run(&mut pane, &mut replay, out, &mut now);
    let reply = posted.iter().find(|e| e.re == Some(7)).unwrap();
    assert_eq!(reply.ok, Some(true));
    assert_eq!(
        reply.b.as_ref().unwrap()["items"].as_array().unwrap().len(),
        5
    );
    let update = posted.iter().find(|e| e.t == "chat.update").unwrap();
    let new_order = update.b.as_ref().unwrap()["order"].as_array().unwrap();
    assert_eq!(
        new_order.len(),
        order.len(),
        "placeholders became ids, nothing moved"
    );
    assert!(!new_order[low - 1].as_str().unwrap().starts_with("n:"));
}

#[test]
fn the_page_loads_the_bridge_then_the_shim_then_v2() {
    let html = chat_html(&Urls {
        v2: "/v2/",
        compat: "/chat/compat.js",
        boot: &["/chat/boot.js"],
        css: &["/chat/theme.css"],
        pane_css: "/chat/pane.css",
    });
    let at = |s: &str| html.find(s).unwrap_or_else(|| panic!("{s} missing"));
    assert!(
        at("/v2/chat.css") < at("/chat/pane.css"),
        "the pane's rules over v2's"
    );
    assert!(at("/bridge.js") < at("/chat/compat.js"));
    assert!(at("/chat/compat.js") < at("/chat/boot.js"));
    assert!(at("/chat/boot.js") < at("/v2/chat.js"));
    assert!(at("/chat/theme.css") < at("/v2/chat.css"));
    assert!(!html.contains("<script>"), "no inline script");
    assert!(html.contains("id=\"input\"") && html.contains("id=\"log\""));
    for t in [
        "sys.visibility",
        "sys.stateSave",
        "init.state",
        "chat.send",
        "chat.cancel",
        "chat.fetchEarlier",
        "chat.update",
        "acquireVsCodeApi",
        // Ready without a frame: hidden at hello, or hidden before the frame came.
        "visibilitychange",
        // What the page's CSP stops is said to the host (the window's `page_log`).
        "securitypolicyviolation",
        "\"sys.log\"",
        // v2's style attributes set again through the CSSOM (the island CSP has no
        // 'unsafe-inline'; fa-chat-scene checks the colour in WebKitGTK).
        "MutationObserver",
        "style.cssText",
        // …and taken out of the layout and put back once (macOS 15's WebKit keeps an element's
        // old style though its own style changed: a running subagent's mark stayed orange).
        "drawAgain(again)",
        // A message typed past chat.draftMax (the host's chat.limits) is said beside the box
        // while it is, and taken back at the limit.
        "chat.limits",
        "sayLength()",
        "over(\"\")",
        // The agent's name and mark, from the chat's header (one page for every chat).
        "--agent-name",
        "--agent-av",
        "nickname",
        "logoSvg",
        // A failed chat's reason (its last notice) marked, drawn as an error by chat-pane.css,
        // and drawn again once (macOS 15's WebKit keeps a marked notice's old style).
        "fa-failed",
        "restyle(n)",
        // The work mode only with a mode offered or the auto approval on; turning that on asks
        // first, in a dialog of the shim's.
        "fa-no-mode",
        "fa-confirm",
        "confirmed: \"yes\"",
    ] {
        assert!(COMPAT_JS.contains(t), "{t}");
    }
}

#[test]
fn an_item_out_of_step_is_fetched_again_around_its_n() {
    let mut pane = ChatPane::new(CHAT);
    let mut replay = Replay::new(CHAT);
    let mut now = 0;
    let mut first = pane.start();
    first.extend(pane.on_page_ready());
    run(&mut pane, &mut replay, first, &mut now);
    let m = pane.model().unwrap();
    let (n, want) = m
        .items()
        .find(|i| i["kind"] == "agent")
        .map(|i| (i["n"].as_u64().unwrap(), i["text"].clone()))
        .unwrap();
    let epoch = m.epoch;
    // A piece of text the pane cannot place (as after a lost delta): it asks for the item, once.
    let bad = json!({ "chat": CHAT, "epoch": epoch, "ops": [{ "op": "text", "n": n, "field": "text", "at": 1, "add": "?" }] });
    let out = pane.on_hub(HubIn::Delta(bad.clone()));
    let asked = calls(&out);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].op, "chat.page");
    assert_eq!(asked[0].args["around"], n);
    assert!(
        calls(&pane.on_hub(HubIn::Delta(bad))).is_empty(),
        "already asked"
    );
    let posted = run(&mut pane, &mut replay, out, &mut now);
    let update = posted.iter().find(|e| e.t == "chat.update").unwrap();
    let items = update.b.as_ref().unwrap()["items"].as_array().unwrap();
    assert!(items.iter().any(|i| i["n"] == n && i["text"] == want));
    assert_eq!(pane.model().unwrap().epoch, epoch, "no new subscription");
}

#[test]
fn a_permission_decision_becomes_permission_answer() {
    let mut pane = ChatPane::new(CHAT);
    let decide = Envelope::event(
        "chat.decide",
        Some(json!({ "item": "perm-1", "option": "allow_once" })),
    );
    assert_eq!(
        calls(&pane.on_page(&decide)),
        vec![&Call {
            op: "permission.answer",
            args: json!({ "chat": CHAT, "item": "perm-1", "option": "allow_once" }),
            tag: None
        }]
    );
}

/// Faustian's "İzinleri otomatik onayla" (the work mode menu): off goes as it is; on goes with
/// `confirmed: "yes"` only as the page confirmed it with the user (the hub refuses it without).
/// A question the hub answered by itself is drawn decided "Otomatik onaylandı" (v2's
/// `autoApproved`), not as the user's choice.
#[test]
fn the_auto_approval_goes_to_the_hub_as_confirmed_and_its_answers_say_so() {
    use fa_chat_pane::pane::page_item;
    let mut pane = ChatPane::new(CHAT);
    let set = |pane: &mut ChatPane, b: Value| {
        let out = pane.on_page(&Envelope::event("chat.autoApprove", Some(b)));
        calls(&out).into_iter().cloned().collect::<Vec<_>>()
    };
    let call = |args: Value| Call {
        op: "chat.autoApprove",
        args,
        tag: None,
    };
    assert_eq!(
        set(&mut pane, json!({ "on": true, "confirmed": "yes" })),
        vec![call(
            json!({ "chat": CHAT, "on": true, "confirmed": "yes" })
        )]
    );
    // Not confirmed: sent so, and the hub asks for it.
    assert_eq!(
        set(&mut pane, json!({ "on": true, "confirmed": "sure" })),
        vec![call(json!({ "chat": CHAT, "on": true }))]
    );
    assert_eq!(
        set(&mut pane, json!({ "on": false, "confirmed": "yes" })),
        vec![call(json!({ "chat": CHAT, "on": false }))]
    );
    assert!(set(&mut pane, json!({ "on": "yes" })).is_empty());

    let options = json!([
        { "id": "allow", "name": "Allow", "kind": "allow_once" },
        { "id": "reject", "name": "Reject", "kind": "reject_once" }
    ]);
    let mut auto = json!({ "id": "p1", "n": 1, "rev": 1, "kind": "permission", "title": "Run ls",
        "options": options, "state": "decided", "chosenId": "allow", "decision": "allow_once",
        "decidedBy": "auto" });
    let card = page_item(&auto);
    assert_eq!(
        (&card["decision"], &card["decisionKey"]),
        (&json!("Otomatik onaylandı"), &json!("autoApproved"))
    );
    auto["decidedBy"] = json!("you");
    assert_eq!(page_item(&auto)["decisionKey"], "allowOnce");
    // Each change is a line in the chat, in v2's words.
    use fa_chat_pane::{notice::words_in, outcome::Lang};
    assert_eq!(
        words_in(Lang::Tr, "auto_approve_on", &json!({})).as_deref(),
        Some("Bu sohbette izin istekleri artık otomatik onaylanıyor (bir kez izin ver).")
    );
    assert_eq!(
        words_in(Lang::Tr, "auto_approve_off", &json!({})).as_deref(),
        Some("Bu sohbette izin istekleri yeniden soruluyor.")
    );
}

/// faustiand's permission question (#210) drawn as v2's card: options with v2's labels and
/// keys, buttons while it is open, "Decision: <the chosen label>" once decided, "Stopped." once
/// cancelled; a v2 card (the replay's) keeps its own fields.
#[test]
fn faustiands_permission_question_becomes_v2s_card() {
    use fa_chat_pane::pane::page_item;
    let options = json!([
        { "id": "allow", "name": "Allow", "kind": "allow_once" },
        { "id": "reject", "name": "Reject", "kind": "reject_once" },
        { "id": "a2", "name": "Yes, and don't ask again", "kind": "allow_always" },
        { "id": "a3", "name": "Yes, in this folder", "kind": "allow_always" }
    ]);
    let open = json!({ "id": "p1", "n": 1, "rev": 0, "kind": "permission", "title": "Run ls", "options": options, "state": "open" });
    let mut pane = ChatPane::new(CHAT);
    pane.on_page_ready();
    let mut page = page_of(2, vec![item(0, "user", "hi"), open.clone()], None);
    page["meta"]["state"] = "permission".into();
    let out = pane.on_hub(HubIn::Page(page));
    let b = posts(&out)[0].b.clone().unwrap();
    assert_eq!(b["meta"]["state"], "permission");
    let card = &b["items"][1];
    assert!(card["decision"].is_null(), "open: the buttons");
    let o = &card["options"];
    assert_eq!(
        (&o[0]["label"], &o[0]["key"]),
        (&json!("Allow"), &json!("allowOnce"))
    );
    assert_eq!(
        (&o[1]["label"], &o[1]["key"]),
        (&json!("Reject"), &json!("rejectOnce"))
    );
    // Two of one kind: the agent's own words, no v2 string.
    assert_eq!(o[2]["label"], "Yes, and don't ask again");
    assert!(o[2].get("key").is_none() && o[3].get("key").is_none());
    assert_eq!(o[0]["id"], "allow", "the id the click answers with");

    // Answered: the delta's upsert becomes the decision.
    let mut decided = open.clone();
    decided["rev"] = 1.into();
    decided["state"] = "decided".into();
    decided["chosenId"] = "allow".into();
    decided["decision"] = "allow_once".into();
    decided["decidedBy"] = "you".into();
    let out = pane.on_hub(HubIn::Delta(delta(
        json!([{ "op": "upsert", "item": decided }]),
    )));
    let card = posts(&out)[0].b.clone().unwrap()["items"][0].clone();
    assert_eq!(
        (&card["decision"], &card["decisionKey"]),
        (&json!("Allow"), &json!("allowOnce"))
    );

    let mut cancelled = open.clone();
    cancelled["state"] = "cancelled".into();
    let card = page_item(&cancelled);
    assert_eq!(
        (&card["decision"], &card["decisionKey"]),
        (&json!("Stopped."), &json!("stopCancelled"))
    );

    // A v2 card keeps its decision and labels.
    let v2 = json!({ "id": "p2", "kind": "permission", "title": "t", "decision": "Erlauben", "options": [{ "id": "x", "label": "Erlauben", "kind": "allow_once" }] });
    let card = page_item(&v2);
    assert_eq!(card["decision"], "Erlauben");
    assert_eq!(card["options"][0]["label"], "Erlauben");
    // Other items pass as they are.
    assert_eq!(page_item(&item(0, "agent", "x")), item(0, "agent", "x"));
}

/// b3's reach question (`code: "reach_ask"`, fa_chat_pane::reach) as the card draws it: what the
/// other agent wants as its head, a message's words under it, its answers in the user's words
/// (an allowed reach lasts an hour), the chosen one once answered, and why it closed when no
/// one answered, the hub started again or a chat of the two was closed, with no buttons.
#[test]
fn a_reach_question_is_said_in_the_users_words() {
    use fa_chat_pane::pane::page_item;
    let ask = json!({ "id": "r1", "n": 1, "rev": 0, "kind": "permission", "code": "reach_ask",
        "title": "Chat 1 wants to send this chat a message",
        "args": { "from": "w:c9", "fromName": "Sohbet 1", "op": "message", "text": "Testleri koştur…" },
        "options": [
            { "id": "allow_hour", "name": "Allow for an hour", "kind": "allow_once" },
            { "id": "allow_always", "name": "Always allow", "kind": "allow_always" },
            { "id": "reject", "name": "Deny", "kind": "reject_once" }
        ],
        "state": "open" });
    let card = page_item(&ask);
    assert_eq!(card["ask"], "Sohbet 1 bu sohbete mesaj göndermek istiyor.");
    assert_eq!(card["title"], "", "the hub's English title is not said");
    assert_eq!(card["detail"], "Testleri koştur…");
    assert!(card["decision"].is_null(), "open: the buttons");
    let answers: Vec<(&Value, Option<&Value>)> = card["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (&o["label"], o.get("key")))
        .collect();
    assert_eq!(
        answers,
        [
            (&json!("1 saat izin ver"), None),
            (&json!("Her zaman izin ver"), None),
            (&json!("Reddet"), None)
        ],
        "not v2's \"Bir kez izin ver\""
    );
    assert_eq!(
        card["options"][0]["id"], "allow_hour",
        "the id the click answers with"
    );

    let mut answered = ask.clone();
    answered["state"] = "decided".into();
    answered["chosenId"] = "allow_hour".into();
    answered["decidedBy"] = "you".into();
    assert_eq!(page_item(&answered)["decision"], "1 saat izin ver");

    let mut late = ask.clone();
    late["state"] = "expired".into();
    late["decision"] = "reject_once".into();
    late["decidedBy"] = "timeout".into();
    assert_eq!(page_item(&late)["decision"], "Reddedildi (cevap gelmedi)");
    late["decidedBy"] = "restart".into();
    assert_eq!(
        page_item(&late)["decision"],
        "Kapandı (Faustian yeniden başladı)"
    );
    // A chat of the two closed (g19yb1's `cancelled`): not the tool cards' "Stopped.".
    let mut gone = ask.clone();
    gone["state"] = "cancelled".into();
    let card = page_item(&gone);
    assert_eq!(card["decision"], "İptal (sohbet kapatıldı)");
    assert!(card.get("decisionKey").is_none(), "{card}");

    // The settings asked for are said in the head (crate::notice's words), none under it.
    let mut option = ask.clone();
    option["args"] = json!({ "from": "w:c9", "fromName": "Sohbet 1", "op": "option",
        "settings": { "model": "opus", "mode": "plan" }, "names": { "model": "Opus", "mode": "Plan" } });
    let card = page_item(&option);
    assert_eq!(
        card["ask"],
        "Sohbet 1 bu sohbetin ayarlarını değiştirmek istiyor: model Opus, kip Önce plan."
    );
    assert!(card.get("detail").is_none(), "{card}");

    // An op not known here: the hub's title stays.
    let mut other = ask.clone();
    other["args"]["op"] = "rename".into();
    let card = page_item(&other);
    assert!(card.get("ask").is_none());
    assert_eq!(card["title"], "Chat 1 wants to send this chat a message");
}

/// dvvkc0's more-items question (`code: "more_items"`, fa_chat_pane::more) as the card draws it:
/// what the agent wants as its head in v2's words, its answers ("İzin Ver", "Reddet"), the
/// chosen one once answered, and why it closed when no one answered ("Reddedildi" when the hub
/// started again too: the agent was refused).
#[test]
fn a_more_items_question_is_said_in_the_users_words() {
    use fa_chat_pane::pane::page_item;
    let ask = json!({ "id": "m1", "n": 1, "rev": 0, "kind": "permission", "code": "more_items",
        "title": "Uşak 1 wants to change 60 work items in one go. Allow?",
        "args": { "what": "call", "count": 60, "most": 50, "fromName": "Uşak 1" },
        "options": [
            { "id": "allow", "name": "Allow", "kind": "allow_once" },
            { "id": "reject", "name": "Deny", "kind": "reject_once" }
        ],
        "state": "open" });
    let card = page_item(&ask);
    assert_eq!(
        card["ask"],
        "Uşak 1, tek seferde 60 iş kalemini değiştirmek istiyor. İzin verilsin mi?"
    );
    assert_eq!(card["title"], "", "the hub's English title is not said");
    assert!(card["decision"].is_null(), "open: the buttons");
    let labels: Vec<&Value> = card["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| &o["label"])
        .collect();
    assert_eq!(labels, [&json!("İzin Ver"), &json!("Reddet")]);
    assert!(card.get("openFrom").is_none(), "its own chat asks");

    let mut answered = ask.clone();
    answered["state"] = "decided".into();
    answered["chosenId"] = "reject".into();
    assert_eq!(page_item(&answered)["decision"], "Reddet");
    let mut late = ask.clone();
    late["state"] = "expired".into();
    late["decidedBy"] = "timeout".into();
    assert_eq!(page_item(&late)["decision"], "Reddedildi (cevap gelmedi)");
    // The hub started again: the agent was refused, so the card says so.
    late["decidedBy"] = "restart".into();
    assert_eq!(
        page_item(&late)["decision"],
        "Reddedildi (Faustian yeniden başladı)"
    );

    // Args not known here: the hub's title stays.
    let mut other = ask.clone();
    other["args"]["what"] = "else".into();
    let card = page_item(&other);
    assert!(card.get("ask").is_none());
    assert_eq!(
        card["title"],
        "Uşak 1 wants to change 60 work items in one go. Allow?"
    );
}

/// 0zx3k0's limit question (`code: "set_limit"`, fa_chat_pane::limit) as the card draws it: what
/// the agent wants as its head in the user's words (a security limit's saying only the user
/// allows it), the more-items card's answers ("İzin Ver", "Reddet"), the chosen one once
/// answered, and why it closed when no one answered.
#[test]
fn a_limit_question_is_said_in_the_users_words() {
    use fa_chat_pane::pane::page_item;
    let ask = json!({ "id": "l1", "n": 1, "rev": 0, "kind": "permission", "code": "set_limit",
        "title": "Uşak 1 wants to change a protective limit: team.sendRate from 30 messages/h to 60 messages/h. Allow?",
        "args": { "key": "team.sendRate", "class": "protective", "old": "30 messages/h",
            "new": "60 messages/h", "fromName": "Uşak 1" },
        "options": [
            { "id": "allow", "name": "Allow", "kind": "allow_once" },
            { "id": "reject", "name": "Deny", "kind": "reject_once" }
        ],
        "state": "open" });
    let card = page_item(&ask);
    assert_eq!(
        card["ask"],
        "Uşak 1 koruyucu bir limiti değiştirmek istiyor: team.sendRate, 30 messages/h → 60 \
         messages/h. İzin verilsin mi?"
    );
    assert_eq!(card["title"], "", "the hub's English title is not said");
    assert!(card["decision"].is_null(), "open: the buttons");
    let labels: Vec<&Value> = card["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| &o["label"])
        .collect();
    assert_eq!(labels, [&json!("İzin Ver"), &json!("Reddet")]);
    assert!(card.get("openFrom").is_none(), "its own chat asks");

    let mut security = ask.clone();
    security["args"]["class"] = "security".into();
    assert_eq!(
        page_item(&security)["ask"],
        "Uşak 1 bir güvenlik limitini değiştirmek istiyor: team.sendRate, 30 messages/h → 60 \
         messages/h. Bunu yalnız sen onaylayabilirsin. İzin verilsin mi?"
    );

    let mut answered = ask.clone();
    answered["state"] = "decided".into();
    answered["chosenId"] = "allow".into();
    assert_eq!(page_item(&answered)["decision"], "İzin Ver");
    let mut late = ask.clone();
    late["state"] = "expired".into();
    late["decidedBy"] = "timeout".into();
    assert_eq!(page_item(&late)["decision"], "Reddedildi (cevap gelmedi)");
    late["decidedBy"] = "restart".into();
    assert_eq!(
        page_item(&late)["decision"],
        "Reddedildi (Faustian yeniden başladı)"
    );
    let mut closed = ask.clone();
    closed["state"] = "cancelled".into();
    assert_eq!(page_item(&closed)["decision"], "İptal (sohbet kapatıldı)");

    // A class not known here: the hub's title stays.
    let mut other = ask.clone();
    other["args"]["class"] = "else".into();
    let card = page_item(&other);
    assert!(card.get("ask").is_none());
    assert_eq!(card["title"], ask["title"]);
}

/// A frozen island: once the page is gone the pane keeps the chat (deltas into the model)
/// and posts nothing; the next page's `sys.ready` gets it all in one full update, with no new
/// subscription; an earlier page the old page asked for is dropped.
#[test]
fn a_gone_page_gets_nothing_and_the_next_one_the_whole_chat() {
    let mut pane = ChatPane::new(CHAT);
    pane.start();
    pane.on_page_ready();
    let out = pane.on_hub(HubIn::Page(page_of(
        2,
        vec![item(0, "user", "hi"), item(1, "agent", "a")],
        None,
    )));
    assert_eq!(posts(&out).len(), 1);
    // The old page scrolls up, then its island is frozen.
    let ask = Envelope::request(
        "chat.fetchEarlier",
        7,
        Some(json!({ "before": "id-1", "count": 10 })),
    );
    let tag = calls(&pane.on_page(&ask))
        .first()
        .and_then(|c| c.tag)
        .expect("a chat.page call");
    pane.on_page_gone();
    let mut grown = item(1, "agent", "a, then more");
    grown["rev"] = 1.into();
    let out = pane.on_hub(HubIn::Delta(delta(
        json!([{ "op": "upsert", "item": grown }, { "op": "upsert", "item": item(2, "user", "next") }]),
    )));
    assert!(out.is_empty(), "nothing for a gone page: {out:?}");
    let out = pane.on_hub(HubIn::Paged {
        tag,
        page: page_of(3, vec![], None),
    });
    assert!(
        out.is_empty(),
        "the old page's earlier page is dropped: {out:?}"
    );
    // The new page.
    let out = pane.on_page_ready();
    assert!(calls(&out).is_empty(), "no new subscription");
    let p = posts(&out);
    assert_eq!(p.len(), 1);
    let b = p[0].b.clone().unwrap();
    assert_eq!(b["full"], true);
    let texts: Vec<&str> = b["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["text"].as_str())
        .collect();
    assert_eq!(texts, ["hi", "a, then more", "next"]);
}

/// fa-chat-live passes these arguments to the hub as they are: the full form (v2's page cannot
/// fetch the rest of a cut text) and the tail.
#[test]
fn the_subscribe_call_asks_for_the_full_form_and_a_tail() {
    let mut pane = ChatPane::new(CHAT);
    let out = pane.start();
    let call = calls(&out)[0];
    assert_eq!(call.op, "chat.subscribe");
    assert_eq!(call.args["form"], "full");
    assert_eq!(call.args["tail"], fa_chat_pane::pane::TAIL);
    assert_eq!(call.tag, None);
}

#[test]
fn tool_plan_subagent_and_thought_items_have_every_field_v2s_page_reads() {
    use fa_chat_pane::pane::page_item;
    // A tool item with what v2 reads without a check missing or wrong: filled in, bad rows out.
    let t = page_item(
        &json!({"id": "t1", "kind": "tool", "toolKind": "edit", "status": "completed",
        "locations": [{"path": "/w/a.md", "line": 2}, {"line": 3}],
        "diffs": [{"path": "/w/a.md", "oldText": null, "newText": "new"}, {"path": "/w/b.md"}]}),
    );
    for k in ["title", "input", "note", "output"] {
        assert_eq!(t[k], "", "{k}");
    }
    assert_eq!(t["toolKind"], "edit");
    assert_eq!(t["locations"], json!([{"path": "/w/a.md", "line": 2}]));
    assert_eq!(
        t["diffs"],
        json!([{"path": "/w/a.md", "oldText": null, "newText": "new"}]),
        "a diff without its new text is left out"
    );
    let bare = page_item(&json!({"id": "t2", "kind": "tool"}));
    assert_eq!(
        (bare["locations"].clone(), bare["diffs"].clone()),
        (json!([]), json!([]))
    );
    assert_eq!(bare["status"], "");

    // A plan in ACP's shape gets v2's; one already in v2's stays.
    let p = page_item(&json!({"id": "p", "kind": "plan", "entries": [
        {"content": "Read the code", "status": "completed", "priority": "high"},
        {"content": "Fix it", "status": "in_progress"},
        {"text": "Test it", "done": false},
        {"status": "pending"}]}));
    assert_eq!(
        p["entries"],
        json!([{"text": "Read the code", "done": true}, {"text": "Fix it", "done": false},
            {"text": "Test it", "done": false}])
    );
    assert_eq!(
        page_item(&json!({"id": "p", "kind": "plan"}))["entries"],
        json!([])
    );

    // A sub-agent: its fields and its tools, each filled in as a tool.
    let s = page_item(&json!({"id": "s", "kind": "subagent", "state": "running",
        "tools": [{"id": "t", "toolKind": "read"}]}));
    assert_eq!(s["state"], "running");
    assert_eq!(
        (s["title"].as_str(), s["report"].as_str()),
        (Some(""), Some(""))
    );
    assert_eq!(s["tools"][0]["diffs"], json!([]));
    assert_eq!(
        page_item(&json!({"id": "s", "kind": "subagent"}))["tools"],
        json!([])
    );

    // A thought without text draws empty; others pass as they are.
    assert_eq!(
        page_item(&json!({"id": "h", "kind": "thought"}))["text"],
        ""
    );
    let agent = json!({"id": "a", "kind": "agent", "text": "hi", "extra": 1});
    assert_eq!(page_item(&agent), agent);
}

#[test]
fn only_web_links_are_handed_to_the_browser() {
    use fa_chat_pane::pane::{LINK_MAX, link_to_open};
    let ask = |url: Value| {
        link_to_open(&Envelope::event(
            "link.open",
            Some(json!({ "url": url, "where": "browser" })),
        ))
    };
    assert_eq!(
        ask(json!("https://example.com/a?b=1")).as_deref(),
        Some("https://example.com/a?b=1")
    );
    assert_eq!(
        ask(json!(" HTTP://example.com ")).as_deref(),
        Some("HTTP://example.com")
    );
    for bad in [
        json!("file:///etc/passwd"),
        json!("javascript:alert(1)"),
        json!("vscode://open"),
        json!("mailto:a@example.com"),
        json!("https://"),
        json!("https://exa mple.com"),
        json!("https://example.com/\nx"),
        json!(""),
        json!(3),
        json!(format!("https://example.com/{}", "a".repeat(LINK_MAX))),
    ] {
        assert_eq!(ask(bad.clone()), None, "{bad}");
    }
    // Another row, or none: nothing to open.
    assert_eq!(
        link_to_open(&Envelope::event(
            "chat.send",
            Some(json!({"url": "https://example.com"}))
        )),
        None
    );
    assert_eq!(link_to_open(&Envelope::event("link.open", None)), None);
}

#[test]
fn each_chat_has_its_own_colour_from_its_key() {
    use fa_chat_pane::pane::agent_color;
    // The hub's chats after each other differ, eight of them; then the first comes again.
    let first: Vec<&str> = (1..=8).map(|n| agent_color(&format!("hub:{n}"))).collect();
    let mut seen = first.clone();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 8, "{first:?}");
    assert_eq!(agent_color("hub:1"), "#a993ff");
    assert_eq!(agent_color("hub:9"), agent_color("hub:1"));
    // Any other key has one too, always the same.
    assert_eq!(agent_color("v2-chat"), agent_color("v2-chat"));
    assert!(agent_color("").starts_with('#'));
}

#[test]
fn faustiands_header_is_filled_in_to_what_v2s_page_reads() {
    use fa_chat_pane::pane::page_meta;
    let hub = json!({ "nickname": "Chat 1", "state": "idle", "cwd": "/w", "account": "claude-2" });
    let m = page_meta(&hub);
    for k in ["options", "peers", "queued", "commands"] {
        assert_eq!(m[k], json!([]), "{k}");
    }
    // A Claude account brings its colour and logo: the agent's avatar and the bar draw them.
    assert_eq!(
        m["account"],
        json!({ "id": "claude-2", "tool": "claude", "label": "claude-2",
            "color": "#d97757", "logoSvg": fa_chat_pane::pane::CLAUDE_SVG })
    );
    assert!(
        fa_chat_pane::pane::CLAUDE_SVG
            .trim_start()
            .starts_with("<svg")
    );
    let other = page_meta(&json!({ "account": "codex-1" }));
    assert_eq!(
        other["account"],
        json!({ "id": "codex-1", "tool": "codex", "label": "codex-1" })
    );
    assert_eq!(
        (m["nickname"].as_str(), m["state"].as_str()),
        (Some("Chat 1"), Some("idle"))
    );
    // A v2 header (the replay's) keeps what it has.
    let v2 = json!({ "account": { "id": "a", "tool": "codex", "label": "Work" }, "queued": ["x"], "options": [{ "id": "mode" }] });
    let m = page_meta(&v2);
    assert_eq!(m["account"]["label"], "Work");
    assert_eq!(m["queued"], json!(["x"]));
    assert_eq!(m["options"][0]["id"], "mode");
    assert_eq!(m["peers"], json!([]));
    // And what the page is sent carries it.
    let mut pane = ChatPane::new(CHAT);
    pane.on_page_ready();
    let mut page = page_of(1, vec![item(0, "user", "hi")], None);
    page["meta"] = hub;
    let out = pane.on_hub(HubIn::Page(page));
    let b = posts(&out)[0].b.clone().unwrap();
    assert_eq!(b["meta"]["account"]["tool"], "claude");
    assert_eq!(b["meta"]["commands"], json!([]));
}

#[test]
fn a_chat_a_limit_stopped_or_that_stopped_half_way_says_so_on_its_last_line() {
    use fa_chat_pane::pane::page_meta;
    use jiff::{
        Timestamp,
        tz::{Offset, TimeZone},
    };
    // What v2's page reads for its last line: `outcome {key, text}`.
    let m = page_meta(&json!({ "state": "idle", "outcome": "limit" }));
    assert_eq!(
        m["outcome"],
        json!({ "key": "limit", "text": "Limit doldu" })
    );
    let soon = Timestamp::now().as_millisecond() + 3_600_000;
    let m = page_meta(&json!({ "state": "idle", "outcome": "limit", "resetsAt": soon }));
    let text = m["outcome"]["text"].as_str().unwrap();
    assert!(
        text.starts_with("Limit doldu · ") && text.ends_with("'de açılır"),
        "{text}"
    );
    // "Başka hesapla" stays hidden: v2 offers it only with an account in `accounts`.
    assert_eq!(m["accounts"], json!([]));
    let m = page_meta(&json!({ "state": "failed", "outcome": "interrupted" }));
    assert_eq!(
        m["outcome"],
        json!({ "key": "interrupted", "text": "Yarım kaldı" })
    );
    // Done: no words, the page draws no last line for it.
    assert_eq!(
        page_meta(&json!({ "outcome": "done" }))["outcome"]["text"],
        ""
    );
    // No outcome from the hub: none drawn; a v2 header's stays as it is.
    assert!(page_meta(&json!({ "state": "idle" }))["outcome"].is_null());
    let v2 = json!({ "key": "limit", "text": "x" });
    assert_eq!(page_meta(&json!({ "outcome": v2.clone() }))["outcome"], v2);

    // The time is said in the local day, as v2's opensAt.
    let tz = TimeZone::fixed(Offset::constant(3));
    let now: Timestamp = "2026-12-25T12:00:00Z".parse().unwrap();
    let at = "2026-12-26T04:00:00Z"
        .parse::<Timestamp>()
        .unwrap()
        .as_millisecond();
    assert_eq!(
        fa_chat_pane::outcome::words("limit", Some(at), now, &tz),
        "Limit doldu · yarın 07:00'de açılır"
    );
}

#[test]
fn a_setting_picked_on_the_page_goes_to_the_hub_and_modes_that_act_alone_are_held_back() {
    use fa_chat_pane::pane::page_meta;
    // faustiand's rows (its `options`), as Claude's adapter gives them.
    let mode = json!({"id": "mode", "name": "Mode", "category": "mode", "current": "default",
        "currentName": "Default", "choices": [
            {"value": "default", "name": "Default"}, {"value": "acceptEdits", "name": "Accept Edits", "automatic": true},
            {"value": "plan", "name": "Plan Mode"}, {"value": "bypassPermissions", "name": "Bypass Permissions", "automatic": true},
            {"value": "dontAsk", "name": "Don't ask", "automatic": true}]});
    let mode_raw = mode.clone();
    let effort = json!({"id": "effort", "name": "Effort", "category": "thought_level",
        "current": "auto", "currentName": "Auto", "choices": [
            {"value": "low", "name": "Low"}, {"value": "high", "name": "High"},
            {"value": "auto", "name": "Auto"}]});
    let m =
        page_meta(&json!({"nickname": "Chat 1", "account": "claude", "options": [mode, effort]}));
    let values = |row: &Value| -> Vec<String> {
        row["choices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["value"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        values(&m["options"][0]),
        ["default", "plan"],
        "only the modes that ask"
    );
    // Nothing marked: every choice stays, "auto" too.
    assert_eq!(values(&m["options"][1]), ["low", "high", "auto"]);
    // The hub's mark decides, not the words: a model named "Auto" that it does not mark stays.
    let model = json!({"id": "model", "category": "model", "current": "default", "choices": [
        {"value": "default", "name": "Default"}, {"value": "auto", "name": "Auto"}]});
    let m2 = page_meta(&json!({"options": [model]}));
    assert_eq!(values(&m2["options"][0]), ["default", "auto"]);
    // One already chosen (elsewhere) stays, so the bar names it.
    let mut stuck = mode_raw;
    stuck["current"] = json!("bypassPermissions");
    let m = page_meta(&json!({"options": [stuck]}));
    assert_eq!(
        values(&m["options"][0]),
        ["default", "plan", "bypassPermissions"]
    );

    // A pick: chat.option on this chat.
    let mut pane = ChatPane::new(CHAT);
    let out = pane.on_page(&Envelope::event(
        "chat.option",
        Some(json!({"key": "mode", "value": "plan"})),
    ));
    match &out[..] {
        [Out::Hub(c)] => {
            assert_eq!(c.op, "chat.option");
            assert_eq!(
                c.args,
                json!({"chat": CHAT, "option": "mode", "value": "plan"})
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(
        pane.on_page(&Envelope::event(
            "chat.option",
            Some(json!({"key": "mode"}))
        ))
        .is_empty()
    );
}

#[test]
fn the_pane_hides_a_changes_buttons_that_nothing_answers() {
    // No editor opens a file and no hub op undoes an edit yet (the window's drive test checks
    // the drawn card).
    for rule in [
        ".diff .dh [data-act=\"diff\"]",
        ".diff .dh.skin > button.sb",
        "[data-act=\"file\"]",
    ] {
        assert!(PANE_CSS.contains(rule), "{rule}");
    }
}

#[test]
fn a_clicked_subagent_opens_in_the_chat() {
    // v2's shell showed it in a preview panel there is none of here (the window's drive test
    // checks the drawn box).
    assert!(PANE_CSS.contains("#log > .step.shown > .sub"));
}

#[test]
fn a_long_output_the_hub_cut_keeps_its_note_within_what_v2_shows() {
    use fa_chat_pane::pane::{IO_SHOWN, page_item, page_output};
    let note = "\n… (5000 more characters)";
    let cut = format!("{}{note}", "0123456789".repeat(2000));
    let page = page_output(&cut);
    assert!(page.ends_with(note), "{}", &page[page.len() - 40..]);
    assert_eq!(page.encode_utf16().count(), IO_SHOWN);
    assert!(page.starts_with("0123456789"));
    // Counted as the page counts (UTF-16): a wide character takes two.
    let wide = format!("{}{note}", "𝄞".repeat(12_000));
    let page = page_output(&wide);
    assert!(page.ends_with(note));
    assert!(page.encode_utf16().count() <= IO_SHOWN);
    // What v2 shows whole, or an output the hub did not cut, stays as it is.
    assert_eq!(page_output("short"), "short");
    let plain = "x".repeat(IO_SHOWN + 10);
    assert_eq!(page_output(&plain), plain);
    // In the item the page gets.
    let item = page_item(&json!({"id": "t", "kind": "tool", "output": cut}));
    assert!(item["output"].as_str().unwrap().ends_with(note));
    assert_eq!(
        item["output"].as_str().unwrap().encode_utf16().count(),
        IO_SHOWN
    );
}

#[test]
fn a_waiting_messages_x_takes_it_back_with_its_text() {
    let mut pane = ChatPane::new(CHAT);
    // No chat drawn yet: the index alone.
    let out = pane.on_page(&Envelope::event(
        "chat.unqueue",
        Some(json!({ "index": 0 })),
    ));
    assert!(
        matches!(
            &out[..],
            [Out::Hub(Call { op: "chat.unqueue", args, .. })] if *args == json!({"chat": CHAT, "index": 0})
        ),
        "{out:?}"
    );
    // No index: nothing.
    assert!(
        pane.on_page(&Envelope::event("chat.unqueue", Some(json!({}))))
            .is_empty()
    );
    // With the chat's meta: the message at that place goes with it, so one sent meanwhile is
    // not taken back in its stead.
    let mut page = page_of(1, vec![item(0, "user", "hi")], None);
    page["meta"]["queued"] = json!(["first", "second"]);
    pane.on_hub(HubIn::Page(page));
    let out = pane.on_page(&Envelope::event(
        "chat.unqueue",
        Some(json!({ "index": 1 })),
    ));
    assert_eq!(
        calls(&out)[0].args,
        json!({"chat": CHAT, "index": 1, "text": "second"})
    );
}

/// The hub's answer to ✕ (#390: `{chat, text, queued}`) puts the message back in the box,
/// before what is typed there, as v2 does.
#[test]
fn a_message_taken_back_goes_back_in_the_message_box() {
    let mut pane = ChatPane::new(CHAT);
    let out = pane.on_hub(HubIn::Unqueued(
        json!({"chat": CHAT, "text": "geri al", "queued": ["kalsın"]}),
    ));
    match &out[..] {
        [Out::Page(env)] => {
            assert_eq!(env.t, "chat.draft");
            assert_eq!(env.b, Some(json!({"text": "geri al", "prepend": true})));
        }
        _ => panic!("{out:?}"),
    }
    // Another chat's answer, or one with no text: nothing for this page.
    for done in [
        json!({"chat": "other", "text": "geri al", "queued": []}),
        json!({"chat": CHAT, "text": "", "queued": []}),
        json!({"chat": CHAT, "queued": []}),
    ] {
        assert!(
            pane.on_hub(HubIn::Unqueued(done.clone())).is_empty(),
            "{done}"
        );
    }
}

#[test]
fn a_failed_chat_offers_to_start_its_agent_again() {
    use fa_chat_pane::pane::page_meta;
    assert_eq!(page_meta(&json!({"state": "failed"}))["restartable"], true);
    for state in ["idle", "running", "starting", "ended"] {
        assert_eq!(
            page_meta(&json!({ "state": state }))["restartable"],
            false,
            "{state}"
        );
    }
    // A v2 header (the replay's) keeps its own.
    assert_eq!(
        page_meta(&json!({"state": "idle", "restartable": true}))["restartable"],
        true
    );
    let mut pane = ChatPane::new(CHAT);
    let out = pane.on_page(&Envelope::event("chat.restart", Some(json!({}))));
    assert_eq!(calls(&out)[0].op, "chat.restart");
    assert_eq!(calls(&out)[0].args, json!({ "chat": CHAT }));
}

/// A waiting message with attachments has no ↑ while a turn runs (the hub does not take it into
/// the turn; it goes in a turn of its own), the others keep theirs; a held one keeps its ↑.
#[test]
fn a_waiting_message_with_attachments_has_no_up_arrow_in_a_running_turn() {
    use fa_chat_pane::pane::page_meta;
    let m = |state: &str, held: u64| {
        page_meta(
            &json!({ "state": state, "canSteer": true, "queued": ["a", "b", "c"],
            "queuedAttachments": [0, 2, 0], "held": held }),
        )["steerable"]
            .clone()
    };
    assert_eq!(m("running", 0), json!([true, false, true]));
    assert_eq!(m("permission", 0), json!([true, false, true]));
    // Held (no turn running): the hub sends it at once, attachments and all.
    assert_eq!(m("idle", 2), json!([true, true, false]));
    // No counts (the hub's meta has none when nothing waiting has attachments): as before.
    let none = page_meta(&json!({ "state": "running", "canSteer": true, "queued": ["a"] }));
    assert_eq!(none["steerable"], json!([true]));
}

/// A message another agent of the team sent waits without ↑ while a turn runs (the hub's
/// `queuedSteerable` false: it goes in a turn of its own), the user's beside it keeps its own; the
/// page gets who sent it (`queuedFrom`, its name drawn on the line).
#[test]
fn a_team_agents_waiting_message_has_no_up_arrow_and_says_who_sent_it() {
    use fa_chat_pane::pane::page_meta;
    let from = json!([{}, {"chat": "hub:2", "name": "Chat 2"}]);
    let m = page_meta(
        &json!({ "state": "running", "canSteer": true, "queued": ["a", "b"],
        "queuedSteerable": [true, false], "queuedFrom": from }),
    );
    assert_eq!(m["steerable"], json!([true, false]));
    assert_eq!(m["queuedFrom"], from);
    // Held (no turn running): the hub sends it at once, whoever sent it.
    let held = page_meta(&json!({ "state": "idle", "queued": ["a", "b"], "held": 2,
        "queuedSteerable": [false, false] }));
    assert_eq!(held["steerable"], json!([true, true]));
}

#[test]
fn a_waiting_messages_up_arrow_sends_it_into_the_running_turn_when_the_agent_can() {
    use fa_chat_pane::pane::page_meta;
    // v2's page draws ↑ where `steerable` says: while a turn runs on an agent that can take one.
    let m = |state: &str, can: bool| {
        page_meta(&json!({ "state": state, "canSteer": can, "queued": ["a", "b"] }))["steerable"]
            .clone()
    };
    assert_eq!(m("running", true), json!([true, true]));
    assert_eq!(m("permission", true), json!([true, true]));
    assert_eq!(m("running", false), json!([false, false]));
    assert_eq!(m("idle", true), json!([false, false]));
    assert_eq!(
        page_meta(&json!({ "state": "running" }))["steerable"],
        json!([]),
        "nothing waits"
    );
    // A held message (it waited when the hub ended) has ↑ with no turn running too: the user
    // sends it, or takes it back. The page gets how many are held.
    let held = page_meta(&json!({ "state": "idle", "queued": ["a", "b"], "held": 1 }));
    assert_eq!(held["steerable"], json!([true, false]));
    assert_eq!(held["held"], 1);
    // A v2 header (the replay's) keeps its own.
    assert_eq!(
        page_meta(&json!({ "steerable": [true], "queued": ["a"] }))["steerable"],
        json!([true])
    );
    // The ↑: faustiand's `chat.steer`, with the message there so one sent meanwhile is not.
    let mut pane = ChatPane::new(CHAT);
    let out = pane.on_page(&Envelope::event(
        "chat.steerQueued",
        Some(json!({ "index": 0 })),
    ));
    assert!(
        matches!(
            &out[..],
            [Out::Hub(Call { op: "chat.steer", args, .. })] if *args == json!({"chat": CHAT, "index": 0})
        ),
        "{out:?}"
    );
    assert!(
        pane.on_page(&Envelope::event("chat.steerQueued", Some(json!({}))))
            .is_empty()
    );
    let mut page = page_of(1, vec![item(0, "user", "hi")], None);
    page["meta"]["queued"] = json!(["first", "second"]);
    pane.on_hub(HubIn::Page(page));
    let out = pane.on_page(&Envelope::event(
        "chat.steerQueued",
        Some(json!({ "index": 1 })),
    ));
    assert_eq!(calls(&out)[0].op, "chat.steer");
    assert_eq!(
        calls(&out)[0].args,
        json!({"chat": CHAT, "index": 1, "text": "second"})
    );
}

#[test]
fn the_chat_is_handed_only_to_another_signed_in_account_the_user_picked() {
    use fa_chat_pane::pane::{HANDED_OVER, page_accounts};
    let rows = vec![
        json!({"id": "claude", "label": "Ana", "tool": "claude", "signedIn": true}),
        json!({"id": "claude-2", "tool": "claude", "signedIn": true, "limit": true}),
        json!({"id": "claude-3", "tool": "claude", "signedIn": false}),
        json!({"id": "codex", "label": "İş", "tool": "codex"}),
    ];
    // Not the chat's own, not one signed out, not one at its usage limit (it could not go on
    // either, and v2's menu cannot show one as not to be picked).
    assert_eq!(
        page_accounts(&rows, "claude"),
        json!([
            {"id": "codex", "name": "İş", "noCredit": false},
        ])
    );
    let mut free = rows[1].clone();
    free["limit"] = json!(false);
    assert_eq!(
        page_accounts(&[free], "claude"),
        json!([{"id": "claude-2", "name": "claude-2", "noCredit": false, "color": fa_chat_pane::pane::CLAUDE_COLOR}])
    );
    let mut pane = ChatPane::new(CHAT);
    let start = pane.start();
    assert!(
        calls(&start).iter().any(|c| c.op == "accounts.list"),
        "{start:?}"
    );
    pane.on_page_ready();
    let mut page = page_of(1, vec![item(0, "user", "hi")], None);
    page["meta"]["account"] = json!("claude");
    let out = pane.on_hub(HubIn::Page(page));
    assert_eq!(
        posts(&out)[0].b.as_ref().unwrap()["meta"]["accounts"],
        json!([])
    );
    // The accounts come after the chat was drawn: its header again, with them.
    let out = pane.on_hub(HubIn::Accounts(json!({ "accounts": rows })));
    let sent = posts(&out);
    assert_eq!(sent.len(), 1, "{out:?}");
    let accounts = &sent[0].b.as_ref().unwrap()["meta"]["accounts"];
    assert_eq!(accounts.as_array().map(Vec::len), Some(1), "{accounts}");
    // Only with an account the page offers, picked there.
    assert!(
        pane.on_page(&Envelope::event("chat.handover", Some(json!({}))))
            .is_empty()
    );
    for not_offered in ["claude", "claude-2", "claude-3", "nobody"] {
        assert!(
            pane.on_page(&Envelope::event(
                "chat.handover",
                Some(json!({ "account": not_offered })),
            ))
            .is_empty(),
            "{not_offered}"
        );
    }
    let out = pane.on_page(&Envelope::event(
        "chat.handover",
        Some(json!({ "account": "codex" })),
    ));
    assert_eq!(calls(&out)[0].op, "chat.handover");
    assert_eq!(
        calls(&out)[0].args,
        json!({"chat": CHAT, "account": "codex"})
    );
    // Its answer is the window's (the new chat to show), as is a refusal.
    let out = pane.on_hub(HubIn::HandedOver(
        json!({"chat": "new", "nickname": "Chat 2", "state": "starting", "from": CHAT}),
    ));
    assert!(
        matches!(&out[..], [Out::Page(e)] if e.t == HANDED_OVER
            && e.b == Some(json!({"chat": "new", "from": CHAT}))),
        "{out:?}"
    );
    let out = pane.on_hub(HubIn::Failed {
        op: "chat.handover".into(),
        tag: None,
        msg: "BAD_ARGS".into(),
        code: Some("BAD_ARGS".into()),
    });
    assert!(
        matches!(&out[..], [Out::Page(e)] if e.t == HANDED_OVER
            && e.b == Some(json!({"from": CHAT, "error": "BAD_ARGS"}))),
        "{out:?}"
    );
}

/// An MCP sign-in card's buttons (v2's `signin`): "Giriş yap" and "Geç" are the hub's
/// `chat.signin` for the card. The address the hub answers "Giriş yap" with goes to the window
/// ([`OPEN_SIGN_IN`], never posted to the page), which opens only a web address and is told
/// its host; an answer with none (Geç, a card whose page is gone) opens nothing.
#[test]
fn a_sign_in_cards_page_goes_to_the_window_never_to_the_page() {
    use fa_chat_pane::pane::{OPEN_SIGN_IN, sign_in_to_open};
    let mut pane = ChatPane::new(CHAT);
    pane.start();
    pane.on_page_ready();
    for (accept, said) in [(true, json!(true)), (false, json!(false))] {
        let out = pane.on_page(&Envelope::event(
            "chat.signin",
            Some(json!({ "item": "card-1", "accept": said })),
        ));
        assert_eq!(calls(&out)[0].op, "chat.signin");
        assert_eq!(
            calls(&out)[0].args,
            json!({"chat": CHAT, "item": "card-1", "accept": accept})
        );
    }
    for wrong in [
        json!({"item": "card-1"}),
        json!({"accept": true}),
        json!({"item": "card-1", "accept": "1"}),
    ] {
        assert!(
            pane.on_page(&Envelope::event("chat.signin", Some(wrong.clone())))
                .is_empty(),
            "{wrong}"
        );
    }
    let url = "https://Auth.Example.org:8443/authorize?client_id=c&state=s";
    let out = pane.on_hub(HubIn::SignedIn(
        json!({"chat": CHAT, "state": "waiting", "url": url}),
    ));
    let [Out::Page(env)] = &out[..] else {
        panic!("{out:?}");
    };
    assert_eq!(
        (env.t.as_str(), &env.b),
        (OPEN_SIGN_IN, &Some(json!({"url": url})))
    );
    assert_eq!(
        sign_in_to_open(env),
        Some((url.to_string(), "auth.example.org".to_string()))
    );
    assert!(
        pane.on_hub(HubIn::SignedIn(json!({"chat": CHAT, "state": "skipped"})))
            .is_empty()
    );
    for not_web in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "https://",
        "https://a b/",
    ] {
        let env = Envelope::event(OPEN_SIGN_IN, Some(json!({ "url": not_web })));
        assert_eq!(sign_in_to_open(&env), None, "{not_web}");
    }
    let link = Envelope::event("link.open", Some(json!({ "url": url })));
    assert_eq!(
        sign_in_to_open(&link),
        None,
        "only the window's own envelope"
    );
}

/// A balance card's buttons (v2's `balanceFree`, `balanceOther`): the free model is the hub's
/// `chat.balanceFree` for the card; the account picked from "Başka hesap seç" is
/// `chat.handover`, only with one the page offers. A free model the hub did not put on is said
/// beside the message box in the page's words, by the hub's code, never its raw message.
#[test]
fn a_balance_cards_buttons_reach_the_hub_and_its_refusals_are_said_in_words() {
    let rows = vec![
        json!({"id": "claude", "tool": "claude", "signedIn": true}),
        json!({"id": "claude-2", "tool": "claude", "signedIn": true}),
    ];
    let mut pane = ChatPane::new(CHAT);
    pane.start();
    pane.on_page_ready();
    let mut page = page_of(1, vec![item(0, "user", "hi")], None);
    page["meta"]["account"] = json!("claude");
    pane.on_hub(HubIn::Page(page));
    pane.on_hub(HubIn::Accounts(json!({ "accounts": rows })));

    let out = pane.on_page(&Envelope::event(
        "chat.balanceFree",
        Some(json!({ "item": "b1" })),
    ));
    assert_eq!(calls(&out).len(), 1, "{out:?}");
    assert_eq!(
        (calls(&out)[0].op, &calls(&out)[0].args),
        ("chat.balanceFree", &json!({"chat": CHAT, "item": "b1"}))
    );
    assert!(
        pane.on_page(&Envelope::event("chat.balanceFree", Some(json!({}))))
            .is_empty()
    );
    let out = pane.on_page(&Envelope::event(
        "chat.balanceOther",
        Some(json!({ "item": "b1", "account": "claude-2" })),
    ));
    assert_eq!(calls(&out).len(), 1, "{out:?}");
    assert_eq!(
        (calls(&out)[0].op, &calls(&out)[0].args),
        (
            "chat.handover",
            &json!({"chat": CHAT, "account": "claude-2"})
        )
    );
    for not_offered in ["claude", "nobody"] {
        assert!(
            pane.on_page(&Envelope::event(
                "chat.balanceOther",
                Some(json!({ "item": "b1", "account": not_offered })),
            ))
            .is_empty(),
            "{not_offered}"
        );
    }

    for (code, said) in [
        (Some("NOT_FOUND"), "Bu bakiye kartı artık yok."),
        (Some("CONFLICT"), "Bu kart zaten cevaplandı."),
        (
            Some("REFUSED"),
            "Bu ajan ücretsiz model sunmuyor: sohbeti başka bir hesaba devredebilirsin.",
        ),
        (
            Some("FAILED"),
            "Ajan çalışmıyor, ücretsiz modele geçilemedi. Sohbet yeniden çalışınca tekrar dene.",
        ),
        (None, "Ücretsiz modele geçilemedi."),
    ] {
        let out = pane.on_hub(HubIn::Failed {
            op: "chat.balanceFree".into(),
            tag: None,
            msg: "no balance card \"b1\"".into(),
            code: code.map(str::to_string),
        });
        let sent = posts(&out);
        assert_eq!(sent.len(), 1, "{code:?}: {out:?}");
        assert_eq!(sent[0].t, "chat.draft", "{code:?}");
        assert_eq!(
            sent[0].b,
            Some(json!({"text": "", "note": said})),
            "{code:?}: nothing typed is touched"
        );
    }
}

#[test]
fn a_chat_shown_again_gets_its_page_back_where_it_was_left() {
    use fa_chat_pane::views::Views;
    let views = Views::default();
    let page = || {
        page_of(
            3,
            vec![
                item(0, "user", "a"),
                item(1, "agent", "b"),
                item(2, "user", "c"),
            ],
            None,
        )
    };
    let full = |out: &[Out]| {
        posts(out)
            .into_iter()
            .find(|e| e.t == "chat.update" && e.b.as_ref().unwrap()["full"] == true)
            .and_then(|e| e.b.clone())
            .expect("a full update")
    };
    // The first page: from the end, as ever.
    let mut first = ChatPane::new(CHAT).keeping_views(Some(views.clone()));
    first.start();
    first.on_page_ready();
    let out = first.on_hub(HubIn::Page(page()));
    assert!(full(&out).get("view").is_none());
    // Scrolled up, a thought opened: the page says so (chat-compat's chat.view).
    let view = json!({"anchor": "id-1", "offset": -8, "atBottom": false, "scrollTop": 120,
        "opened": ["id-1"]});
    assert!(
        first
            .on_page(&Envelope::event("chat.view", Some(view)))
            .is_empty()
    );
    // The chat shown again: a new page and pane, drawn from there.
    let mut again = ChatPane::new(CHAT).keeping_views(Some(views.clone()));
    again.start();
    again.on_page_ready();
    let out = again.on_hub(HubIn::Page(page()));
    assert_eq!(
        full(&out)["view"],
        json!({"anchor": "id-1", "offset": -8.0, "atBottom": false, "scrollTop": 120.0,
            "opened": ["id-1"]})
    );
    // Another chat's page starts at the end.
    let mut other = ChatPane::new("hub:other").keeping_views(Some(views));
    other.start();
    other.on_page_ready();
    let mut p = page();
    p["chat"] = json!("hub:other");
    let out = other.on_hub(HubIn::Page(p));
    assert!(full(&out).get("view").is_none());
}

#[test]
fn a_reach_cards_open_shows_the_chat_that_asks() {
    use fa_chat_pane::pane::OPEN_CHAT;
    let mut pane = ChatPane::new(CHAT);
    pane.start();
    pane.on_page_ready();
    let mut ask = json!({ "id": "r1", "n": 0, "rev": 0, "kind": "permission", "code": "reach_ask",
        "title": "Chat 1 wants to send this chat a message",
        "args": { "from": "hub:7", "fromName": "Sohbet 1", "op": "message", "text": "selam" },
        "options": [{ "id": "reject", "name": "Deny", "kind": "reject_once" }],
        "state": "open" });
    let mut other = ask.clone();
    other["id"] = json!("p2");
    other["n"] = json!(1);
    other["code"] = Value::Null;
    let out = pane.on_hub(HubIn::Page(page_of(2, vec![ask.clone(), other], None)));
    let items = &posts(&out)[0].b.as_ref().unwrap()["items"];
    // The reach card draws "Sohbeti aç"; a tool's permission question has none.
    assert_eq!(items[0]["openFrom"], json!(true), "{items}");
    assert!(items[1].get("openFrom").is_none(), "{items}");
    let open = |pane: &mut ChatPane, item: &str| {
        pane.on_page(&Envelope::event(
            "chat.openFrom",
            Some(json!({ "item": item })),
        ))
    };
    // Its click: the window shows the chat that asks, by the card's own `from`.
    let out = open(&mut pane, "r1");
    assert!(
        matches!(&out[..], [Out::Page(e)] if e.t == OPEN_CHAT
            && e.b == Some(json!({"chat": "hub:7"}))),
        "{out:?}"
    );
    // Not for another card, nor one not there.
    assert!(open(&mut pane, "p2").is_empty());
    assert!(open(&mut pane, "nope").is_empty());
    // A card with no asking chat: no button.
    ask["args"]["from"] = json!("");
    assert!(
        fa_chat_pane::pane::page_item(&ask)
            .get("openFrom")
            .is_none()
    );
}

#[test]
fn a_handed_over_chats_note_opens_the_chat_it_took_the_work_over_from() {
    use fa_chat_pane::pane::OPEN_CHAT;
    let mut pane = ChatPane::new(CHAT);
    pane.start();
    pane.on_page_ready();
    let mut note = item(0, "notice", "");
    note["code"] = json!("handed_from");
    note["args"] = json!({"name": "Sohbet 1", "account": "claude", "title": "Bir iş"});
    let mut page = page_of(2, vec![note, item(1, "user", "hi")], None);
    page["meta"]["handedFrom"] = json!({"chat": "hub:1", "name": "Sohbet 1", "title": "Bir iş"});
    let out = pane.on_hub(HubIn::Page(page));
    let items = &posts(&out)[0].b.as_ref().unwrap()["items"];
    // The note draws v2's "Sohbeti aç"; the user's message has none.
    assert_eq!(items[0]["handedFrom"], json!(true), "{items}");
    assert!(items[1].get("handedFrom").is_none(), "{items}");
    // Its click: the window shows the old chat (opened again, it is closed by then).
    let out = pane.on_page(&Envelope::event("chat.openHandedFrom", Some(json!({}))));
    assert!(
        matches!(&out[..], [Out::Page(e)] if e.t == OPEN_CHAT
            && e.b == Some(json!({"chat": "hub:1"}))),
        "{out:?}"
    );
    // A chat not handed over to: nothing.
    let mut other = ChatPane::new(CHAT);
    other.start();
    other.on_page_ready();
    other.on_hub(HubIn::Page(page_of(1, vec![item(0, "user", "hi")], None)));
    assert!(
        other
            .on_page(&Envelope::event("chat.openHandedFrom", Some(json!({}))))
            .is_empty()
    );
}

#[test]
fn the_shells_handover_opens_the_pages_account_menu_once_it_can_offer_them() {
    let pick = |out: &[Out]| -> Vec<bool> {
        posts(out)
            .iter()
            .filter(|e| e.t == "chat.update")
            .map(|e| e.b.as_ref().unwrap()["meta"]["pickAccount"] == json!(true))
            .collect()
    };
    let mut pane = ChatPane::new(CHAT);
    pane.start();
    // Asked before the page, the chat and the accounts are there: nothing to draw yet.
    assert!(pane.pick_account().is_empty());
    pane.on_page_ready();
    let mut page = page_of(1, vec![item(0, "user", "hi")], None);
    page["meta"]["account"] = json!("claude");
    // The chat is drawn, still without the accounts: the menu waits for them.
    assert_eq!(pick(&pane.on_hub(HubIn::Page(page))), vec![false]);
    let rows = json!({ "accounts": [
        {"id": "claude", "tool": "claude", "signedIn": true},
        {"id": "codex", "tool": "codex", "signedIn": true},
    ]});
    assert_eq!(
        pick(&pane.on_hub(HubIn::Accounts(rows.clone()))),
        vec![true]
    );
    // Once: the next update draws no menu.
    assert_eq!(pick(&pane.on_hub(HubIn::Accounts(rows))), vec![false]);
    // Asked again with all there: at once, and once.
    assert_eq!(pick(&pane.pick_account()), vec![true]);
    let out = pane.on_page(&Envelope::event(
        "chat.handover",
        Some(json!({ "account": "codex" })),
    ));
    assert_eq!(calls(&out)[0].op, "chat.handover");
    // Asked while the page is gone (frozen): the page made again gets it on its whole chat,
    // on the full update only.
    pane.on_page_gone();
    assert!(pane.pick_account().is_empty());
    let out = pane.on_page_ready();
    assert_eq!(pick(&out).last(), Some(&true), "{out:?}");
    assert!(!pick(&out)[..pick(&out).len() - 1].contains(&true));
}

#[test]
fn the_shells_file_row_shows_its_card_on_the_page_once() {
    let reveal = |out: &[Out]| -> Vec<Value> {
        posts(out)
            .iter()
            .filter(|e| e.t == "chat.update")
            .map(|e| e.b.as_ref().unwrap()["meta"]["revealItem"].clone())
            .collect()
    };
    let mut pane = ChatPane::new(CHAT);
    pane.start();
    // Before the page and the chat: kept for the first drawing, on its full update.
    assert!(pane.reveal("id-0").is_empty());
    pane.on_page_ready();
    let out = pane.on_hub(HubIn::Page(page_of(1, vec![item(0, "user", "hi")], None)));
    assert_eq!(reveal(&out), vec![json!("id-0")]);
    // Once: the next update says nothing of it.
    let out = pane.on_hub(HubIn::Accounts(json!({ "accounts": [] })));
    assert_eq!(reveal(&out), vec![Value::Null]);
    // With all there: at once; a later ask takes the place of one not sent yet.
    assert_eq!(reveal(&pane.reveal("id-0")), vec![json!("id-0")]);
    pane.on_page_gone();
    assert!(pane.reveal("id-1").is_empty());
    assert!(pane.reveal("id-0").is_empty());
    let out = pane.on_page_ready();
    let said = reveal(&out);
    assert_eq!(said.last(), Some(&json!("id-0")), "{out:?}");
    assert!(said[..said.len() - 1].iter().all(Value::is_null));
}

/// A chat that never started because its account is not signed in, or because the computer
/// still lacks something it needs (`setup_needed`: the `claude` command, Node.js, the adapter):
/// the page offers only its notice (the step's command, then send again), not "Yarım kaldı ·
/// Devam et" or "Yeniden başlat", which would say some work had begun.
#[test]
fn a_chat_that_waits_for_a_sign_in_offers_neither_to_go_on_nor_to_start_again() {
    let header = |items: Vec<Value>| -> Value {
        let mut pane = ChatPane::new(CHAT);
        pane.on_page_ready();
        let n = items.len() as u64;
        let mut page = page_of(n, items, None);
        page["meta"] = json!({"state": "failed", "outcome": "interrupted"});
        let out = pane.on_hub(HubIn::Page(page));
        posts(&out).last().unwrap().b.as_ref().unwrap()["meta"].clone()
    };
    let notice = |n: u64, code: &str| {
        let mut i = item(n, "notice", "why");
        i["code"] = json!(code);
        i["args"] = json!({"account": "claude", "command": "claude", "code": 1, "error": "e",
            "what": "node", "url": ""});
        i
    };
    for items in [
        vec![notice(0, "sign_in_needed")],
        vec![item(0, "user", "merhaba"), notice(1, "sign_in_needed")],
        vec![notice(0, "setup_needed")],
        vec![item(0, "user", "merhaba"), notice(1, "setup_needed")],
    ] {
        let meta = header(items);
        assert!(meta.get("outcome").is_none(), "{meta}");
        assert_eq!(meta["restartable"], false, "{meta}");
    }
    // Work that had begun, or another reason: both stay.
    for items in [
        vec![
            item(0, "user", "merhaba"),
            item(1, "agent", "yarım"),
            notice(2, "sign_in_needed"),
        ],
        vec![
            item(0, "user", "merhaba"),
            item(1, "agent", "yarım"),
            notice(2, "setup_needed"),
        ],
        vec![item(0, "user", "merhaba"), notice(1, "agent_exited")],
    ] {
        let meta = header(items);
        assert_eq!(meta["outcome"]["key"], "interrupted", "{meta}");
        assert_eq!(meta["restartable"], true, "{meta}");
    }
}

/// A message with an image the hub refuses comes back to the box with why, in the user's
/// language when the code is known (chat.draft {note}), else the hub's own words, as does a card
/// answer refused `proven_window_only`; an image taken off the page (attach.cancel) is dropped at
/// once.
#[test]
fn a_refused_message_comes_back_with_why_and_a_cancelled_image_goes() {
    let mut pane = ChatPane::new(CHAT);
    let ask = |id: u32, t: &str, b: Value| Envelope::request(t, id, Some(b));
    let token_of = |out: Vec<Out>| match out.as_slice() {
        [Out::Page(env)] => env.b.as_ref().unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string(),
        _ => panic!("{out:?}"),
    };
    let whole = |pane: &mut ChatPane| {
        let token = token_of(pane.on_page(&ask(
            1,
            "attach.begin",
            json!({"name": "a.png", "mime": "image/png", "size": 3}),
        )));
        pane.on_page(&ask(
            2,
            "attach.chunk",
            json!({"token": token, "seq": 0, "data": "AQID"}),
        ));
        pane.on_page(&ask(3, "attach.end", json!({"token": token})));
        token
    };
    let send = |pane: &mut ChatPane, token: &str| {
        let out = pane.on_page(&Envelope::event(
            "chat.send",
            Some(json!({"text": "look", "attachments": [token]})),
        ));
        match out.as_slice() {
            [Out::Hub(c)] => c.tag.unwrap(),
            _ => panic!("{out:?}"),
        }
    };
    let draft = |out: Vec<Out>| match out.as_slice() {
        [Out::Page(env)] if env.t == "chat.draft" => {
            assert!(check_host(env).is_ok(), "{:?}", check_host(env));
            env.b.clone().unwrap()
        }
        _ => panic!("{out:?}"),
    };

    let t = whole(&mut pane);
    let tag = send(&mut pane, &t);
    let back = draft(pane.on_hub(HubIn::Refused {
        op: "chat.send".into(),
        tag: Some(tag),
        msg: "hub: attachment a.png is broken".into(),
        detail: json!({"code": "attachment_bad_data", "args": {"name": "a.png"}}),
    }));
    assert_eq!(
        back,
        json!({"text": "look", "prepend": true, "note": "\"a.png\" bozuk geldi; yeniden yapıştır."})
    );
    // A code the pane does not know: the hub's words.
    let t = whole(&mut pane);
    let tag = send(&mut pane, &t);
    let back = draft(pane.on_hub(HubIn::Refused {
        op: "chat.send".into(),
        tag: Some(tag),
        msg: "hub: something new".into(),
        detail: json!({"code": "something_new", "args": {}}),
    }));
    assert_eq!(back["note"], "hub: something new");
    // Another call refused is as a failed one: nothing for the box.
    let out = pane.on_hub(HubIn::Refused {
        op: "chat.option".into(),
        tag: None,
        msg: "no".into(),
        detail: json!({"code": "x"}),
    });
    assert!(out.is_empty(), "{out:?}");
    // A card answered from a window that did not start the hub (plan/19): why, beside the box,
    // with nothing typed touched.
    let back = draft(pane.on_hub(HubIn::Refused {
        op: "permission.answer".into(),
        tag: None,
        msg: "hub: Only the Faustian window that started the hub may do this.".into(),
        detail: json!({"code": "proven_window_only", "args": {"op": "permission.answer"}}),
    }));
    assert_eq!(
        back,
        json!({"text": "", "note": "Bunu yalnız hub'ı başlatan Faustian penceresi yapabilir. \
            Faustian penceresinden onaylayın."})
    );

    // Taken off the page: gone at once, so ten more fit.
    let t = whole(&mut pane);
    assert!(
        pane.on_page(&Envelope::event("attach.cancel", Some(json!({"token": t}))))
            .is_empty()
    );
    for _ in 0..10 {
        whole(&mut pane);
    }
    let send_it = pane.on_page(&Envelope::event(
        "chat.send",
        Some(json!({"text": "x", "attachments": [t]})),
    ));
    assert!(matches!(send_it.as_slice(), [Out::Hub(c)] if c.args.get("attachments").is_none()));
}

/// An image taken off the page (its ✕) is not said to the host; once a message goes, the whole
/// ones it did not name are dropped, so they no longer count toward the most kept.
#[test]
fn images_taken_off_the_page_go_once_a_message_went() {
    let mut pane = ChatPane::new(CHAT);
    let ask = |id: u32, t: &str, b: Value| Envelope::request(t, id, Some(b));
    let ok = |out: Vec<Out>| match out.as_slice() {
        [Out::Page(env)] => env.ok == Some(true),
        _ => panic!("{out:?}"),
    };
    let whole = |pane: &mut ChatPane| {
        let r = pane.on_page(&ask(
            1,
            "attach.begin",
            json!({"name": "a.png", "mime": "image/png", "size": 3}),
        ));
        let token = match r.as_slice() {
            [Out::Page(env)] => env.b.as_ref().unwrap()["token"]
                .as_str()
                .unwrap()
                .to_string(),
            _ => panic!("{r:?}"),
        };
        let chunk = json!({"token": token, "seq": 0, "data": "AQID"});
        assert!(ok(pane.on_page(&ask(2, "attach.chunk", chunk))));
        assert!(ok(pane.on_page(&ask(
            3,
            "attach.end",
            json!({"token": token})
        ))));
    };
    for _ in 0..10 {
        whole(&mut pane);
    }
    let eleventh = json!({"name": "b.png", "mime": "image/png", "size": 3});
    assert!(!ok(pane.on_page(&ask(4, "attach.begin", eleventh.clone()))));
    // All ten taken off; a message without them goes.
    let out = pane.on_page(&Envelope::event(
        "chat.send",
        Some(json!({"text": "hi", "attachments": []})),
    ));
    assert!(matches!(out.as_slice(), [Out::Hub(c)] if c.args.get("attachments").is_none()));
    assert!(ok(pane.on_page(&ask(5, "attach.begin", eleventh))));
}

/// An image pasted or dropped on the page (attach.begin, attach.chunk in order, attach.end)
/// goes with the next message as the hub's `{name, mimeType, data}`; what the hub would not take
/// is refused at once, and a message the hub refuses comes back to the message box.
#[test]
fn an_image_handed_over_goes_with_the_next_message() {
    let mut pane = ChatPane::new(CHAT);
    let reply = |out: &[Out]| match out {
        [Out::Page(env)] => env.clone(),
        _ => panic!("{out:?}"),
    };
    let ask = |id: u32, t: &str, b: Value| Envelope::request(t, id, Some(b));
    let r = reply(&pane.on_page(&ask(
        1,
        "attach.begin",
        json!({"name": "a.png", "mime": "image/png", "size": 4}),
    )));
    assert_eq!((r.re, r.ok), (Some(1), Some(true)), "{r:?}");
    let token = r.b.unwrap()["token"].as_str().unwrap().to_string();
    // "AQID" is 3 bytes, "BA==" one more: 4 in all, in two pieces.
    for (seq, data) in [(0, "AQID"), (1, "BA==")] {
        let r = reply(&pane.on_page(&ask(
            2,
            "attach.chunk",
            json!({"token": token, "seq": seq, "data": data}),
        )));
        assert_eq!(r.ok, Some(true), "{r:?}");
    }
    let r = reply(&pane.on_page(&ask(3, "attach.end", json!({"token": token}))));
    assert_eq!(r.ok, Some(true), "{r:?}");

    let out = pane.on_page(&Envelope::event(
        "chat.send",
        Some(json!({"text": "bak", "attachments": [token, "a99"], "mode": "queue"})),
    ));
    let c = calls(&out);
    assert_eq!(
        c[0].args,
        json!({"chat": CHAT, "text": "bak", "queue": true,
            "attachments": [{"name": "a.png", "mimeType": "image/png", "data": "AQIDBA=="}]})
    );
    // Taken: the next message has none (its tag still brings it back if refused).
    let out = pane.on_page(&Envelope::event(
        "chat.send",
        Some(json!({"text": "yine", "attachments": [token], "mode": "queue"})),
    ));
    assert_eq!(
        (&calls(&out)[0].args, calls(&out)[0].tag.is_some()),
        (&json!({"chat": CHAT, "text": "yine", "queue": true}), true)
    );
    // Refused by the hub: the text back in the box, with the hub's words for why (a refusal
    // with no code to say in the user's language).
    let back = pane.on_hub(HubIn::Failed {
        op: "chat.send".into(),
        tag: c[0].tag,
        msg: "attachment_bad_data".into(),
        code: None,
    });
    match &back[..] {
        [Out::Page(env)] => {
            assert_eq!(env.t, "chat.draft");
            assert_eq!(
                env.b,
                Some(json!({"text": "bak", "prepend": true, "note": "attachment_bad_data"}))
            );
        }
        _ => panic!("{back:?}"),
    }

    // What could not go: an empty file, one larger than a hub call may carry, too many; and
    // pieces out of order, not base64, or more than it said. (A file of any type is taken: the
    // hub says what it will not keep.)
    let refused = |pane: &mut ChatPane, t: &str, b: Value| {
        let r = reply(&pane.on_page(&ask(9, t, b)));
        assert_eq!(r.ok, Some(false), "{r:?}");
    };
    refused(
        &mut pane,
        "attach.begin",
        json!({"name": "empty.txt", "mime": "text/plain", "size": 0}),
    );
    refused(
        &mut pane,
        "attach.begin",
        json!({"name": "big.bin", "mime": "", "size": 11 * 1024 * 1024 + 1}),
    );
    let begin = |pane: &mut ChatPane| {
        let r = reply(&pane.on_page(&ask(
            4,
            "attach.begin",
            json!({"name": "b.gif", "mime": "image/gif", "size": 3}),
        )));
        r.b.unwrap()["token"].as_str().unwrap().to_string()
    };
    let t = begin(&mut pane);
    refused(
        &mut pane,
        "attach.chunk",
        json!({"token": t, "seq": 1, "data": "AQID"}),
    );
    let t = begin(&mut pane);
    refused(
        &mut pane,
        "attach.chunk",
        json!({"token": t, "seq": 0, "data": "AQ*D"}),
    );
    let t = begin(&mut pane);
    refused(
        &mut pane,
        "attach.chunk",
        json!({"token": t, "seq": 0, "data": "AQIDBA=="}),
    );
    let t = begin(&mut pane);
    refused(&mut pane, "attach.end", json!({"token": t}));
    // A refused one is dropped: ten fit, then no more.
    for _ in 0..10 {
        begin(&mut pane);
    }
    refused(
        &mut pane,
        "attach.begin",
        json!({"name": "11.png", "mime": "image/png", "size": 4}),
    );
}

/// A file picked with the page's "+" (the host's picker after `attach.pick`) is kept by its
/// path: the page is told its token (`attach.added`), and the next message naming it takes it
/// to the hub as `{path}`, beside one handed over by its bytes.
#[test]
fn a_picked_file_goes_with_the_next_message_by_its_path() {
    let mut pane = ChatPane::new(CHAT);
    let out = pane.picked(&[("/w/big.zip".into(), Ok(40 * 1024 * 1024))]);
    let token = match out.as_slice() {
        [Out::Page(env)] if env.t == "attach.added" => {
            let f = &env.b.as_ref().unwrap()["files"][0];
            assert_eq!((&f["name"], &f["mime"]), (&json!("big.zip"), &json!("")));
            f["token"].as_str().unwrap().to_string()
        }
        _ => panic!("{out:?}"),
    };
    assert!(
        fa_island_proto::check_host(&match &out[0] {
            Out::Page(env) => env.clone(),
            _ => unreachable!(),
        })
        .is_ok()
    );
    let out = pane.on_page(&Envelope::event(
        "chat.send",
        Some(json!({"text": "bak", "attachments": [token]})),
    ));
    match out.as_slice() {
        [Out::Hub(c)] => {
            assert_eq!(c.args["attachments"], json!([{"path": "/w/big.zip"}]));
            assert!(c.tag.is_some(), "a refusal brings the text back");
        }
        _ => panic!("{out:?}"),
    }
    // Sent, it is no longer kept; a picker closed with nothing picked says nothing.
    let again = pane.on_page(&Envelope::event(
        "chat.send",
        Some(json!({"text": "yine", "attachments": [token]})),
    ));
    assert!(matches!(again.as_slice(), [Out::Hub(c)] if c.args.get("attachments").is_none()));
    assert!(pane.picked(&[]).is_empty());
}

/// The page's `clip.readFiles` (Linux: a paste that gave the page no picture) gets the picture
/// the host read off the clipboard, kept as pasted bytes and taken by the next message; none
/// when there was none. A read the host refused (no paste key of the user's) and one past the
/// limits are refused with their codes, for the page to say.
#[test]
fn a_picture_the_host_read_off_the_clipboard_goes_with_the_next_message() {
    let mut pane = ChatPane::new(CHAT);
    let ask = |id| Envelope::request("clip.readFiles", id, Some(json!({})));
    let req = ask(1);
    let out = pane.pasted(&req, Ok(Some(vec![0x89, b'P', b'N', b'G'])));
    let token = match posts(&out).as_slice() {
        [env] if env.re == Some(1) && env.ok == Some(true) => {
            let f = &env.b.as_ref().unwrap()["files"][0];
            assert_eq!(
                (&f["name"], &f["mime"], &f["size"]),
                (&json!("image.png"), &json!("image/png"), &json!(4))
            );
            f["token"].as_str().unwrap().to_string()
        }
        _ => panic!("{out:?}"),
    };
    let out = pane.on_page(&Envelope::event(
        "chat.send",
        Some(json!({"text": "bak", "attachments": [token]})),
    ));
    match out.as_slice() {
        [Out::Hub(c)] => assert_eq!(
            c.args["attachments"],
            json!([{"name": "image.png", "mimeType": "image/png", "data": "iVBORw=="}])
        ),
        _ => panic!("{out:?}"),
    }
    // No picture on the clipboard: no file, nothing kept.
    let out = pane.pasted(&ask(2), Ok(None));
    assert!(
        matches!(posts(&out).as_slice(), [env] if env.ok == Some(true) && env.b == Some(json!({"files": []}))),
        "{out:?}"
    );
    // Refused: the host's code, and the limits'.
    let big = vec![0u8; fa_chat_pane::attach::MAX_TOTAL as usize + 1];
    for (got, code) in [
        (Err("clip_no_paste_key"), "clip_no_paste_key"),
        (Ok(Some(big)), "attachment_too_large"),
    ] {
        let out = pane.pasted(&ask(3), got);
        match posts(&out).as_slice() {
            [env] if env.ok == Some(false) => {
                assert_eq!(
                    env.err.as_ref().unwrap().msg.as_deref(),
                    Some(code),
                    "{env:?}"
                )
            }
            _ => panic!("{out:?}"),
        }
    }
}
