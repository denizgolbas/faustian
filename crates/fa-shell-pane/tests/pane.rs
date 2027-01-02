use fa_island_proto::check_host;
use fa_shell_pane::{
    App, Call, HubIn, Layout, Out, PaneOp, ShellPane, Slot, Start,
    state::{
        AREA, Account, Ask, Flag, Route, Shell, area_msg, ask, chat_row, history_row, new_done,
    },
};
use s1_bridge::envelope::Envelope;
use serde_json::{Value, json};

fn summary() -> Value {
    json!({"key": "hub:3", "window": "hub", "nickname": "Chat 3", "tool": "claude",
        "toolName": "Claude Code", "account": "work", "folder": "/w", "state": "running",
        "waitingPermission": false, "sleeping": false, "outcome": "working",
        "lastActivity": 1_700_000_000_000u64})
}

fn account(id: &str, signed_in: Option<bool>) -> Account {
    Account {
        id: id.into(),
        label: None,
        signed_in,
        tool: None,
        sign_in: None,
        ..Account::default()
    }
}

fn posts(out: &[Out]) -> Vec<&Envelope> {
    out.iter()
        .filter_map(|o| match o {
            Out::Page(e) => {
                assert!(check_host(e).is_ok(), "{} {:?}", e.t, check_host(e));
                Some(e)
            }
            _ => None,
        })
        .collect()
}

fn calls(out: &[Out]) -> Vec<&Call> {
    out.iter()
        .filter_map(|o| match o {
            Out::Hub(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// A chat call done, as the window is told.
fn done(method: &'static str, chat: &str) -> App {
    App::Called {
        method,
        chat: chat.into(),
        error: None,
    }
}

fn apps(out: &[Out]) -> Vec<&App> {
    out.iter()
        .filter_map(|o| match o {
            Out::App(a) => Some(a),
            _ => None,
        })
        .collect()
}

/// The `data` of the one `shell.state` posted.
fn state_of(out: &[Out]) -> Value {
    let p = posts(out);
    let s: Vec<_> = p.iter().filter(|e| e.t == "shell.state").collect();
    assert_eq!(s.len(), 1, "{p:?}");
    let b = s[0].b.clone().unwrap();
    assert_eq!(b["page"], "v2");
    b["data"].clone()
}

/// The `msg` of the one `shell.pageMsg` posted.
fn page_msg(out: &[Out]) -> Value {
    let p = posts(out);
    let m: Vec<_> = p.iter().filter(|e| e.t == "shell.pageMsg").collect();
    assert_eq!(m.len(), 1, "{p:?}");
    m[0].b.clone().unwrap()["msg"].clone()
}

fn area(m: Value) -> Envelope {
    Envelope::event(
        "shell.pageMsg",
        Some(json!({"page": "v2", "msg": {"type": "areaMsg", "area": AREA, "msg": m}})),
    )
}

// ---- the state and the asks (moved from faustian-app's shell_state) ----

#[test]
fn a_chat_row_has_what_v2s_list_reads() {
    let r = chat_row(&summary());
    assert_eq!(r["id"], "hub:3");
    assert_eq!(r["name"], "Chat 3");
    assert_eq!(r["state"], "running");
    assert_eq!(r["outcome"], "working");
    assert_eq!(r["last"], 1_700_000_000_000u64);
    assert_eq!(r["account"], "work");
    // Read without a check by v2 (Pano reads trail.length, the list the kids' counts).
    assert!(r["trail"].as_array().unwrap().is_empty());
    assert_eq!(
        (r["title"].as_str(), r["project"].as_str()),
        (Some(""), Some(""))
    );
    assert!(r["ask"].is_null() && r["live"].is_null());
    assert_eq!(r["resumable"], false);
    assert_eq!(r["subagents"], 0, "a count, falsy when there are none");
    // The rail's group: the hub's project path, else the chat's folder.
    assert_eq!(r["projectPath"], "/w");
    let mut c = summary();
    c["projectPath"] = json!("/repo");
    c["project"] = json!("repo");
    let r = chat_row(&c);
    assert_eq!(
        (&r["projectPath"], &r["project"]),
        (&json!("/repo"), &json!("repo"))
    );
    // Whom its agent may write to (the header's "Konuşabilir"): none with none, and of the
    // hub's only the nickname and whether the user is asked first.
    assert_eq!(chat_row(&summary())["peers"], json!([]));
    c["peers"] = json!([{"nick": "Uşak 2", "ask": true, "key": "hub:2", "folder": "/x"},
        {"nick": "Uşak 4", "ask": false}, {"nick": ""}, {"ask": true}]);
    assert_eq!(
        chat_row(&c)["peers"],
        json!([{"nick": "Uşak 2", "ask": true}, {"nick": "Uşak 4", "ask": false}])
    );
}

/// How full the chat's context is (the hub's `ctx`), for v2's "Bağlam N%" chip in its header
/// (`ajanlar.js` draws it for a row whose `ctx` is not null).
#[test]
fn a_chat_row_says_how_full_its_context_is_as_the_hub_says_it() {
    assert_eq!(
        chat_row(&summary())["ctx"],
        Value::Null,
        "none before its agent says it"
    );
    let mut c = summary();
    c["ctx"] = json!(26);
    assert_eq!(chat_row(&c)["ctx"], 26);
    c["ctx"] = json!(0);
    assert_eq!(
        chat_row(&c)["ctx"],
        0,
        "an empty context is said, not hidden"
    );
}

#[test]
fn a_rows_second_line_is_the_title_its_agent_gave_once_it_gave_one() {
    let mut c = summary();
    c["title"] = json!("fix the login page please, it 500s");
    assert_eq!(chat_row(&c)["title"], "fix the login page please, it 500s");
    c["agentTitle"] = json!("  Fix the login page ");
    let r = chat_row(&c);
    assert_eq!(
        (&r["title"], &r["name"]),
        (&json!("Fix the login page"), &json!("Chat 3"))
    );
    assert_eq!(history_row(&c)["title"], "Fix the login page");
    c["agentTitle"] = json!(" ");
    assert_eq!(chat_row(&c)["title"], "fix the login page please, it 500s");
}

/// Each account's tool as the hub names it (`tool`, `toolName`): the accounts view's card says
/// it; one whose folder does not say its sign-in (no `signedIn`, as OpenCode's) is not read,
/// with the hub's command to sign it in; one with no tool is Claude Code's, with no name given.
#[test]
fn the_pages_accounts_carry_their_tools_name() {
    let answer = json!({"accounts": [
        {"id": "claude", "tool": "claude", "toolName": "Claude Code", "signedIn": true},
        {"id": "oc", "tool": "opencode", "toolName": "OpenCode",
            "signIn": {"command": "opencode auth login"}},
        {"id": "old"},
    ]});
    let shell = Shell {
        accounts: Account::list(&answer),
        ..Shell::default()
    };
    let st = shell.state();
    let got: Vec<_> = st["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            json!([
                a["id"],
                a["tool"],
                a["toolName"],
                a["read"],
                a["signIn"]["command"]
            ])
        })
        .collect();
    assert_eq!(
        got,
        vec![
            json!(["claude", "claude", "Claude Code", true, null]),
            json!(["oc", "opencode", "OpenCode", false, "opencode auth login"]),
            json!(["old", "claude", null, false, null]),
        ]
    );
}

/// An account past a share of its limit (srgfc4's `quotaWarn`): the accounts view's line
/// under its bars, in the user's language, "near" for the higher share; none without one (a
/// use not said is no warning).
#[test]
fn the_pages_accounts_say_a_use_past_a_share_of_the_limit() {
    let answer = json!({"accounts": [
        {"id": "own", "signedIn": true, "usage": [{"name": "win5h", "percent": 82}],
            "quotaWarn": {"at": 80, "name": "win5h", "percent": 82.4, "resetsAt": null}},
        {"id": "near", "signedIn": true,
            "quotaWarn": {"at": 95, "name": "winWeek", "group": "Opus", "percent": 96}},
        {"id": "quiet", "signedIn": true},
        {"id": "odd", "signedIn": true, "quotaWarn": {"at": 80, "name": "win5h"}},
    ]});
    let shell = Shell {
        accounts: Account::list(&answer),
        ..Shell::default()
    };
    let st = shell.state();
    let got: Vec<_> = st["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["quotaWarn"].clone(), a["quotaNear"].clone()))
        .collect();
    let tr = fa_shell_pane::state::language() == fa_shell_pane::state::Lang::Tr;
    let (high, near) = if tr {
        (
            "Kullanım yüksek: 5 saatlik sınırın %82 kadarı kullanıldı.",
            "Sınır dolmak üzere: haftalık (Opus) sınırın %96 kadarı kullanıldı.",
        )
    } else {
        (
            "Usage is high: 82% of the 5-hour limit is used.",
            "Near the limit: 96% of the weekly (Opus) limit is used.",
        )
    };
    assert_eq!(
        got,
        vec![
            (json!(high), json!(false)),
            (json!(near), json!(true)),
            (Value::Null, json!(false)),
            (Value::Null, json!(false)),
        ]
    );
}

#[test]
fn the_pages_accounts_carry_the_use_their_agents_said_for_the_rail() {
    let answer = json!({"accounts": [
        {"id": "own", "signedIn": true, "usage": [
            {"name": "win5h", "percent": 30, "resetsAt": null},
            {"name": "winWeek", "percent": 55.4, "resetsAt": null}]},
        {"id": "quiet", "signedIn": true},
    ]});
    let shell = Shell {
        accounts: Account::list(&answer),
        ..Shell::default()
    };
    let st = shell.state();
    let got: Vec<_> = st["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["id"].clone(),
                a["h5"].clone(),
                a["week"].clone(),
                a["read"].clone(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (json!("own"), json!(30), json!(55), json!(true)),
            (json!("quiet"), Value::Null, Value::Null, json!(true)),
        ]
    );
}

#[test]
fn a_week_said_alone_is_the_rails_use() {
    // What Claude Code 2 says with no 5-hour window: the week alone.
    let answer = json!({"accounts": [{"id": "own", "signedIn": true, "usage": [
        {"name": "winWeek", "percent": 42, "resetsAt": 1798000000000_i64}]}]});
    let shell = Shell {
        accounts: Account::list(&answer),
        ..Shell::default()
    };
    let a = &shell.state()["accounts"][0];
    assert_eq!((&a["h5"], &a["week"]), (&Value::Null, &json!(42)), "{a}");
}

#[test]
fn the_accounts_are_read_again_when_a_turn_ends_for_the_use_its_agent_said() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    let tag = calls(&pane.start())[1].tag.unwrap();
    pane.on_page_ready();
    let mut row = summary();
    row["state"] = json!("running");
    let reads = |out: &[Out]| {
        calls(out)
            .iter()
            .filter(|c| c.op == "accounts.list")
            .count()
    };
    // The first read is still waited for: not asked twice at a time, but once it is answered
    // (it went before the turn's use was said).
    pane.on_hub(HubIn::List(vec![row.clone()]));
    row["state"] = json!("idle");
    assert_eq!(reads(&pane.on_hub(HubIn::List(vec![row.clone()]))), 0);
    let out = pane.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"accounts": []})),
    });
    assert_eq!(reads(&out), 1, "read again once answered");
    let again = calls(&out)
        .iter()
        .find(|c| c.op == "accounts.list")
        .unwrap()
        .tag
        .unwrap();
    let out = pane.on_hub(HubIn::Reply {
        tag: again,
        result: Ok(json!({"accounts": []})),
    });
    assert_eq!(reads(&out), 0, "and no more");
    // A turn at work, then another list while it works: nothing read.
    row["state"] = json!("running");
    assert_eq!(reads(&pane.on_hub(HubIn::List(vec![row.clone()]))), 0);
    assert_eq!(reads(&pane.on_hub(HubIn::List(vec![row.clone()]))), 0);
    // It ended: the accounts are read again, and the use they say is drawn.
    row["state"] = json!("idle");
    let out = pane.on_hub(HubIn::List(vec![row.clone()]));
    let c = calls(&out);
    let read = c
        .iter()
        .find(|c| c.op == "accounts.list")
        .expect("read again");
    let s = state_of(&pane.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(
            json!({"accounts": [{"id": "own", "signedIn": true, "usage": [
            {"name": "winWeek", "percent": 10, "resetsAt": null}]}]}),
        ),
    }));
    assert_eq!(s["accounts"][0]["week"], 10, "{s}");
    // An idle list again: nothing more.
    assert_eq!(reads(&pane.on_hub(HubIn::List(vec![row]))), 0);
}

#[test]
fn a_chat_a_limit_stopped_says_when_it_opens_in_v2s_words() {
    use jiff::{
        Timestamp,
        tz::{Offset, TimeZone},
    };
    let tz = TimeZone::fixed(Offset::constant(3));
    // 2026-12-25 15:00 at +03.
    let now: Timestamp = "2026-12-25T12:00:00Z".parse().unwrap();
    let ms = |s: &str| s.parse::<Timestamp>().unwrap().as_millisecond();
    let say = |o: &str, at: Option<i64>| fa_shell_pane::state::outcome_text(o, at, now, &tz);
    assert_eq!(
        say("limit", Some(ms("2026-12-25T16:00:00Z"))),
        "Limit doldu · 19:00'de açılır"
    );
    assert_eq!(
        say("limit", Some(ms("2026-12-26T04:05:00Z"))),
        "Limit doldu · yarın 07:05'de açılır"
    );
    assert_eq!(
        say("limit", Some(ms("2027-01-02T07:00:00Z"))),
        "Limit doldu · 2 Oca 10:00'de açılır"
    );
    // The day is the local one: 22:30Z on the 25th is the 26th at +03.
    assert_eq!(
        say("limit", Some(ms("2026-12-25T22:30:00Z"))),
        "Limit doldu · yarın 01:30'de açılır"
    );
    // No time from the agent: the words alone, nothing made up.
    assert_eq!(say("limit", None), "Limit doldu");
    assert_eq!(say("interrupted", None), "Yarım kaldı");
    // The list's line and the chat page's last line are the same words.
    let at = Some(ms("2026-12-25T16:00:00Z"));
    assert_eq!(
        say("limit", at),
        fa_chat_pane::outcome::words("limit", at, now, &tz)
    );
    for o in ["working", "waiting", "done", "ready", ""] {
        assert_eq!(say(o, None), "", "{o}: v2 draws its line from the state");
    }

    let mut c = summary();
    c["outcome"] = json!("limit");
    assert_eq!(chat_row(&c)["outcomeText"], "Limit doldu");
    c["resetsAt"] = json!(Timestamp::now().as_millisecond() + 3_600_000);
    let line = chat_row(&c)["outcomeText"].as_str().unwrap().to_string();
    assert!(
        line.starts_with("Limit doldu · ") && line.ends_with("'de açılır"),
        "{line}"
    );
}

/// A chat whose agent never started (faustiand's outcome `not_started`) is listed as such, with
/// the code of the notice that says why in a few words; not "Yarım kaldı" with "Devam et", which
/// had no turn to go on with.
#[test]
fn a_chat_whose_agent_never_started_is_listed_as_not_started_and_why() {
    let mut c = summary();
    c["state"] = json!("failed");
    c["outcome"] = json!("not_started");
    c["notStarted"] = json!("sign_in_needed");
    let row = chat_row(&c);
    assert_eq!(row["outcome"], "not_started");
    assert_eq!(row["outcomeText"], "Başlamadı · giriş gerekli");
    for (code, why) in [
        ("agent_did_not_start", "ajan açılmadı"),
        ("agent_too_slow", "ajan geç kaldı"),
        ("start_failed", "başlatma hatası"),
        ("session_failed", "oturum başlatılamadı"),
        ("auto_mode_stuck", "otomatik kipten çıkılamadı"),
    ] {
        c["notStarted"] = json!(code);
        assert_eq!(chat_row(&c)["outcomeText"], format!("Başlamadı · {why}"));
    }
    // A code the shell does not know yet, or none: the words alone, nothing made up.
    c["notStarted"] = json!("something_new");
    assert_eq!(chat_row(&c)["outcomeText"], "Başlamadı");
    c.as_object_mut().unwrap().remove("notStarted");
    assert_eq!(chat_row(&c)["outcomeText"], "Başlamadı");
}

#[test]
fn a_chat_kept_from_an_earlier_run_is_listed_as_sleeping() {
    let mut c = summary();
    c["state"] = json!("idle");
    c["sleeping"] = json!(true);
    let r = chat_row(&c);
    assert_eq!(r["state"], "sleeping");
    assert_eq!(r["resumable"], true);
}

#[test]
fn the_state_draws_the_agents_area_with_the_chat_shown() {
    let shell = Shell {
        chats: vec![summary()],
        accounts: vec![account("work", Some(false))],
        shown: Some("hub:3".into()),
        logo_base: "/v2/tools/".into(),
        ..Shell::default()
    };
    let s = shell.state();
    assert_eq!(s["areaData"]["route"], "chat");
    assert!(s["areaData"]["history"].is_null());
    assert_eq!(s["area"], AREA);
    assert!(s["drawn"].as_array().unwrap().contains(&json!(AREA)));
    assert_eq!(s["logoBase"], "/v2/tools/");
    assert_eq!(s["areaData"]["chat"], "hub:3");
    assert_eq!(s["areaData"]["route"], "chat");
    assert_eq!(s["chats"][0]["id"], "hub:3");
    assert_eq!(s["accounts"][0]["signedIn"], false);
    for key in [
        "panel",
        "page",
        "badges",
        "questions",
        "stats",
        "machines",
        "later",
        "memory",
        "jobs",
    ] {
        assert!(s.get(key).is_some(), "no {key}");
    }
    // A new root: no account yet, `claude` offered.
    let empty = Shell::default().state();
    assert_eq!(empty["accounts"][0]["id"], "claude");
    assert!(empty["areaData"]["chat"].is_null());
}

#[test]
fn the_new_agent_dialog_offers_the_accounts_and_the_apps_folder() {
    let shell = Shell {
        accounts: vec![account("work", None), account("home", Some(true))],
        ..Shell::default()
    };
    let d = shell.new_agent("/w/proj");
    assert_eq!(d["accounts"][0]["id"], "work");
    // Not reported: not read, so the dialog does not ask for a sign-in.
    assert_eq!(d["accounts"][0]["read"], false);
    assert_eq!(d["accounts"][1]["read"], true);
    assert_eq!(d["places"][0]["path"], "/w/proj");
    assert_eq!(d["places"][0]["name"], "proj");
    assert_eq!(
        shell.new_agent("C:\\w\\proj\\")["places"][0]["name"],
        "proj"
    );
    assert_eq!(shell.new_agent("/")["places"][0]["name"], "/");
}

#[test]
fn the_pages_asks_are_read() {
    let area = |m: Value| json!({"type": "areaMsg", "area": AREA, "msg": m});
    assert_eq!(
        ask(&area(json!({"op": "show", "chat": "hub:2"}))),
        Ask::Show("hub:2".into())
    );
    assert_eq!(ask(&area(json!({"op": "newAgent"}))), Ask::NewAgent);
    assert_eq!(
        ask(&area(
            json!({"op": "newStart", "account": "work", "cwd": "/w",
            "task": " do it ", "nickname": "", "files": []})
        )),
        Ask::Start(Start {
            account: "work".into(),
            folder: Some("/w".into()),
            prompt: Some("do it".into()),
            nickname: None,
        })
    );
    assert_eq!(ask(&area(json!({"op": "newStart"}))), Ask::Nothing);
    assert_eq!(
        ask(&area(json!({"op": "frame", "chat": "hub:2"}))),
        Ask::Nothing
    );
    assert_eq!(
        ask(&json!({"type": "areaMsg", "area": "isler", "msg": {"op": "show"}})),
        Ask::Nothing
    );
    assert_eq!(ask(&json!({"type": "timing", "painted": 3})), Ask::Nothing);
    assert_eq!(new_done(None)["msg"]["ok"], true);
    assert_eq!(new_done(Some("no"))["msg"]["error"], "no");
    assert_eq!(area_msg(json!({}))["area"], AREA);
}

#[test]
fn accounts_list_rows_are_read() {
    let v = json!({"accounts": [{"id": "work", "label": "İş", "signedIn": true},
        {"label": "only-label"}, {"plan": "x"}]});
    let a = Account::list(&v);
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].label.as_deref(), Some("İş"));
    assert_eq!(a[0].signed_in, Some(true));
    assert_eq!(a[1].id, "only-label");
    assert_eq!(Account::list(&json!([{"id": "a"}]))[0].id, "a");
}

// ---- the pane ----

#[test]
fn it_follows_the_chat_list_and_the_accounts_and_draws_a_ready_page() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    let first = pane.start();
    let c = calls(&first);
    assert_eq!(c[0].op, "events.subscribe");
    assert_eq!(
        c[0].args["kinds"],
        json!([
            "chat.list",
            "chat.gone",
            "projects.changed",
            "reach.changed",
            "projects.created",
            "mcpServers.changed",
            "chat.mcpChanged",
            "owner.card"
        ])
    );
    assert_eq!(c[0].tag, None, "a stream, not a reply");
    assert_eq!(c[1].op, "accounts.list");
    let accounts_tag = c[1].tag.expect("answered by tag");
    // No page yet: nothing posted.
    assert!(pane.on_hub(HubIn::List(vec![summary()])).is_empty());
    let s = state_of(&pane.on_page_ready());
    assert_eq!(s["chats"][0]["id"], "hub:3");
    assert_eq!(s["accounts"][0]["id"], "claude", "none listed yet");
    let s = state_of(&pane.on_hub(HubIn::Reply {
        tag: accounts_tag,
        result: Ok(json!({"accounts": [{"id": "work", "signedIn": false}]})),
    }));
    assert_eq!(s["accounts"][0]["id"], "work");
    assert_eq!(s["accounts"][0]["signedIn"], false);
    let mut asleep = summary();
    asleep["state"] = json!("idle");
    asleep["sleeping"] = json!(true);
    let s = state_of(&pane.on_hub(HubIn::List(vec![asleep])));
    assert_eq!(s["chats"][0]["state"], "sleeping");
    // A gone page gets nothing until it is ready again.
    pane.on_page_gone();
    assert!(pane.on_hub(HubIn::List(vec![summary()])).is_empty());
    assert_eq!(
        state_of(&pane.on_page_ready())["chats"][0]["state"],
        "running"
    );
}

#[test]
fn the_accounts_view_adds_an_account_by_its_name_and_says_why_not() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    // The view opens: the accounts are read again; nothing said of an add yet.
    let out = pane.on_page(&area(json!({"op": "route", "route": "accounts"})));
    let s = state_of(&out);
    assert_eq!(s["areaData"]["route"], "accounts");
    assert_eq!(
        s["areaData"]["accountsView"],
        json!({"adding": false, "added": null, "error": null,
            "removing": null, "removed": null, "trash": null, "removeError": null})
    );
    let read = calls(&out)
        .iter()
        .find(|c| c.op == "accounts.list")
        .and_then(|c| c.tag)
        .expect("the accounts read again");
    pane.on_hub(HubIn::Reply {
        tag: read,
        result: Ok(json!({"accounts": [{"id": "claude", "signedIn": true}]})),
    });
    // "Hesap ekle" with a name: one `accounts.add` at a time.
    assert!(
        pane.on_page(&area(json!({"op": "accountAdd", "label": "  "})))
            .is_empty()
    );
    let out = pane.on_page(&area(json!({"op": "accountAdd", "label": " İş "})));
    assert_eq!(state_of(&out)["areaData"]["accountsView"]["adding"], true);
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "accounts.add"), "{out:?}");
    assert_eq!(c[0].args, json!({"label": "İş"}));
    let add = c[0].tag.unwrap();
    assert!(
        pane.on_page(&area(json!({"op": "accountAdd", "label": "Ev"})))
            .is_empty()
    );
    // Added: which one, and the accounts read again for its card.
    let out = pane.on_hub(HubIn::Reply {
        tag: add,
        result: Ok(
            json!({"account": {"id": "claude-is", "label": "İş", "signedIn": false,
            "signIn": {"command": "claude"}}}),
        ),
    });
    assert_eq!(
        state_of(&out)["areaData"]["accountsView"],
        json!({"adding": false, "added": "claude-is", "error": null,
            "removing": null, "removed": null, "trash": null, "removeError": null})
    );
    let read = calls(&out)
        .iter()
        .find(|c| c.op == "accounts.list")
        .and_then(|c| c.tag)
        .expect("the accounts read again");
    pane.on_hub(HubIn::Reply {
        tag: read,
        result: Ok(json!({"accounts": [{"id": "claude"}, {"id": "claude-is"}]})),
    });
    // The same name again: the hub's refusal in the page's words.
    let out = pane.on_page(&area(json!({"op": "accountAdd", "label": "İş"})));
    let tag = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Refused {
        tag,
        text: "an account claude-is is there".into(),
        detail: json!({"code": "account_exists", "args": {"id": "claude-is"}}),
    });
    let view = &state_of(&out)["areaData"]["accountsView"];
    assert_eq!(view["adding"], false);
    let said = view["error"].as_str().unwrap_or_default();
    assert!(
        said == "Bu adla bir hesap zaten var. Başka bir ad seç."
            || said == "an account claude-is is there",
        "{view}"
    );
    // "Kaldır", once the page asked: one `accounts.remove` at a time, and no add meanwhile.
    assert!(
        pane.on_page(&area(json!({"op": "accountRemove", "id": ""})))
            .is_empty()
    );
    let out = pane.on_page(&area(json!({"op": "accountRemove", "id": "claude-is"})));
    let view = &state_of(&out)["areaData"]["accountsView"];
    assert_eq!(
        (&view["removing"], &view["error"]),
        (&json!("claude-is"), &Value::Null)
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "accounts.remove"), "{out:?}");
    assert_eq!(c[0].args, json!({"id": "claude-is"}));
    let remove = c[0].tag.unwrap();
    for busy in [
        json!({"op": "accountRemove", "id": "claude"}),
        json!({"op": "accountAdd", "label": "Ev"}),
    ] {
        assert!(pane.on_page(&area(busy)).is_empty());
    }
    // Removed: which one and where its folder went; the accounts read again.
    let out = pane.on_hub(HubIn::Reply {
        tag: remove,
        result: Ok(json!({"id": "claude-is", "removed": true,
            "trash": "trash/accounts/claude-is-20261227T100000Z"})),
    });
    let view = &state_of(&out)["areaData"]["accountsView"];
    assert_eq!(
        (&view["removing"], &view["removed"], &view["trash"]),
        (
            &Value::Null,
            &json!("claude-is"),
            &json!("trash/accounts/claude-is-20261227T100000Z")
        ),
        "{view}"
    );
    assert!(calls(&out).iter().any(|c| c.op == "accounts.list"));
    // One with chats not closed: the hub's refusal in the page's words.
    let out = pane.on_page(&area(json!({"op": "accountRemove", "id": "claude"})));
    let tag = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Refused {
        tag,
        text: "account \"claude\" has 1 chat(s) not closed; close them first".into(),
        detail: json!({"code": "account_busy", "args": {"id": "claude", "chats": 1}}),
    });
    let view = &state_of(&out)["areaData"]["accountsView"];
    assert_eq!(
        (&view["removing"], &view["removed"]),
        (&Value::Null, &Value::Null)
    );
    let said = view["removeError"].as_str().unwrap_or_default();
    assert!(
        said == "Bu hesabın kapanmamış bir sohbeti var. Önce onu kapat, sonra kaldır."
            || said.starts_with("account \"claude\" has 1 chat(s)"),
        "{view}"
    );
    // Another view: the accounts view's own data goes.
    let s = state_of(&pane.on_page(&area(json!({"op": "route", "route": "chat"}))));
    assert_eq!(s["areaData"]["accountsView"], Value::Null);
}

/// The settings' "Hesap başına varsayılan model": each Claude account with its default model and
/// the models its agents offered (the accounts read again when the settings open: the models
/// may have come since); a pick goes to `accounts.update {id, defaultModel}` ("" takes it away),
/// one at a time, then the accounts are read again; a refusal says why.
#[test]
fn the_settings_set_the_model_an_accounts_new_chats_start_on() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    let first = pane.start();
    let accounts = calls(&first)[1].tag.unwrap();
    pane.on_page_ready();
    // The settings open while the first read is out: it went before any agent said its
    // models, so the accounts are read again once it is answered (not twice at a time).
    let out = pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    assert!(
        !calls(&out).iter().any(|c| c.op == "accounts.list"),
        "one read at a time"
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: accounts,
        result: Ok(json!({"accounts": [{"id": "work", "label": "İş", "tool": "claude"}]})),
    });
    let again = calls(&out)
        .into_iter()
        .find(|c| c.op == "accounts.list")
        .expect("the accounts read again");
    let out = pane.on_hub(HubIn::Reply {
        tag: again.tag.unwrap(),
        result: Ok(json!({"accounts": [
            {"id": "work", "label": "İş", "tool": "claude", "defaultModel": "opus",
                "models": [{"value": "default", "name": "Default (recommended)"},
                    {"value": "opus", "name": "Opus"}], "model": "default"},
            {"id": "home", "tool": "claude"},
            {"id": "other", "tool": "codex"}]})),
    });
    let v = state_of(&out)["areaData"]["settings"]["accounts"].clone();
    assert_eq!(
        v.as_array().map_or(0, Vec::len),
        2,
        "another tool's is not offered: {v}"
    );
    assert_eq!(
        (
            &v[0]["id"],
            &v[0]["label"],
            &v[0]["defaultModel"],
            &v[0]["model"]
        ),
        (
            &json!("work"),
            &json!("İş"),
            &json!("opus"),
            &json!("default")
        )
    );
    assert_eq!(
        v[1],
        json!({"id": "home", "label": "home", "defaultModel": null, "model": "", "models": []})
    );
    assert_eq!(v[0]["models"][1], json!({"value": "opus", "name": "Opus"}));

    // A pick: accounts.update, the page waits; none other meanwhile.
    let out = pane.on_page(&area(
        json!({"op": "accountModel", "id": "home", "model": "haiku"}),
    ));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["busy"],
        json!({"model": "home", "to": "haiku"})
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "accounts.update"));
    assert_eq!(c[0].args, json!({"id": "home", "defaultModel": "haiku"}));
    assert!(
        pane.on_page(&area(
            json!({"op": "accountModel", "id": "work", "model": ""})
        ))
        .is_empty()
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"id": "home", "tool": "claude", "defaultModel": "haiku"})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(
        (&v["busy"], &v["note"]),
        (&Value::Null, &json!({"model": "home"}))
    );
    assert_eq!(v["accounts"][1]["defaultModel"], "haiku");
    assert_eq!(calls(&out)[0].op, "accounts.list", "read again");

    // Taken away ("": the tool's own); refused: why, and for which.
    for bad in [
        json!({"op": "accountModel", "id": "work"}),
        json!({"op": "accountModel", "id": "", "model": "x"}),
        json!({"op": "accountModel", "id": "work", "model": "m".repeat(101)}),
    ] {
        assert!(pane.on_page(&area(bad)).is_empty());
    }
    let out = pane.on_page(&area(
        json!({"op": "accountModel", "id": "work", "model": ""}),
    ));
    let c = calls(&out);
    assert_eq!(c[0].args, json!({"id": "work", "defaultModel": ""}));
    let out = pane.on_hub(HubIn::Refused {
        tag: c[0].tag.unwrap(),
        text: "accounts.json cannot be read".into(),
        detail: json!({"code": "nope", "args": {}}),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(
        v["note"],
        json!({"error": "accounts.json cannot be read", "model": "work"})
    );
    assert_eq!(v["busy"], Value::Null);
    assert_eq!(v["accounts"][0]["defaultModel"], "opus", "as it was");
}

/// The settings' "Ajanlar ajan başlatabilsin": `reachMayStart {on}` goes to `reach.set
/// {mayStart}`, one change at a time, and the answer is what the page shows; a save that failed
/// says why with one period.
#[test]
fn the_settings_turn_agents_starting_agents_off_and_on() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let out = pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    let read = calls(&out)[0].tag.unwrap();
    pane.on_hub(HubIn::Reply {
        tag: read,
        result: Ok(json!({"reach": "ask", "always": [], "chats": [], "mayStart": true})),
    });
    for bad in [
        json!({"op": "reachMayStart"}),
        json!({"op": "reachMayStart", "on": "no"}),
    ] {
        assert!(pane.on_page(&area(bad)).is_empty());
    }
    let out = pane.on_page(&area(json!({"op": "reachMayStart", "on": false})));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["busy"],
        json!({"mayStart": false})
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "reach.set"));
    assert_eq!(c[0].args, json!({"mayStart": false}));
    assert!(
        pane.on_page(&area(json!({"op": "reachMayStart", "on": true})))
            .is_empty(),
        "one at a time"
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"reach": "ask", "always": [], "mayStart": false})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(
        (&v["busy"], &v["reach"]["mayStart"]),
        (&Value::Null, &json!(false))
    );

    // A save that failed: why, the system's words and one period.
    let out = pane.on_page(&area(json!({"op": "reachMayStart", "on": true})));
    let out = pane.on_hub(HubIn::Refused {
        tag: calls(&out)[0].tag.unwrap(),
        text: "The setting could not be saved: disk full.".into(),
        detail: json!({"code": "reach_save_failed", "args": {"error": "disk full."}}),
    });
    let said = state_of(&out)["areaData"]["settings"]["note"]["error"].clone();
    assert!(
        said == "Ayar kaydedilemedi: disk full."
            || said == "The setting could not be saved: disk full.",
        "{said}"
    );
}

/// The settings' "Ajanlar proje açabilsin" (v2's `faustian.projects.agentsMayCreate`):
/// `reachMayCreate {on}` goes to `reach.set {mayCreateProjects}` and nothing else of the
/// setting, one change at a time; the answer is what the page shows, the other switch kept.
#[test]
fn the_settings_let_agents_create_projects_or_not() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let out = pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    let read = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Reply {
        tag: read,
        result: Ok(
            json!({"reach": "ask", "always": [], "chats": [], "mayStart": true,
            "mayCreateProjects": false}),
        ),
    });
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["reach"]["mayCreateProjects"],
        false
    );
    for bad in [
        json!({"op": "reachMayCreate"}),
        json!({"op": "reachMayCreate", "on": 1}),
    ] {
        assert!(pane.on_page(&area(bad)).is_empty());
    }
    let out = pane.on_page(&area(json!({"op": "reachMayCreate", "on": true})));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["busy"],
        json!({"mayCreateProjects": true})
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "reach.set"));
    assert_eq!(c[0].args, json!({"mayCreateProjects": true}));
    for other in [
        json!({"op": "reachMayCreate", "on": false}),
        json!({"op": "reachMayStart", "on": false}),
    ] {
        assert!(pane.on_page(&area(other)).is_empty(), "one at a time");
    }
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"reach": "ask", "always": [], "mayStart": true,
            "mayCreateProjects": true})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(
        (
            &v["busy"],
            &v["reach"]["mayCreateProjects"],
            &v["reach"]["mayStart"]
        ),
        (&Value::Null, &json!(true), &json!(true))
    );

    // Off again; a refusal says why and the setting stays as the hub had it.
    let out = pane.on_page(&area(json!({"op": "reachMayCreate", "on": false})));
    let c = calls(&out);
    assert_eq!(c[0].args, json!({"mayCreateProjects": false}));
    let out = pane.on_hub(HubIn::Refused {
        tag: c[0].tag.unwrap(),
        text: "The setting could not be saved: disk full.".into(),
        detail: json!({"code": "reach_save_failed", "args": {"error": "disk full."}}),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["busy"], Value::Null);
    assert_eq!(v["reach"]["mayCreateProjects"], true);
    assert!(v["note"]["error"].is_string(), "{v}");
}

/// The settings' "Biten maddenin sohbeti kapansın" (v2's `faustian.projects.closeFinishedChats`):
/// read with `limits.list` when they open, the row's one choice part (1 on, 0 off);
/// `closeFinishedSet {on}` goes to `limits.set {key, choice}`, one change at a time with the
/// other switches; the answer's row is what the page shows; a refusal says why (`note`) and the
/// switch stays as the hub had it; one that could not be read says why (`closeError`).
#[test]
fn the_settings_turn_closing_a_finished_items_chat_off_and_on() {
    let row = |v: i64| {
        json!({"key": "projects.closeFinishedChats", "class": "N", "set": v == 0,
            "parts": [{"unit": "choice", "min": 0, "default": 1, "max": 1,
                "choices": ["off", "on"], "value": v}]})
    };
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let out = pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    let c = calls(&out);
    let read = c.iter().find(|c| c.op == "limits.list").unwrap();
    assert_eq!(read.args, json!({"key": "projects.closeFinishedChats"}));
    let out = pane.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(json!({"limits": [row(1)]})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["closeFinished"],
        true
    );
    for bad in [
        json!({"op": "closeFinishedSet"}),
        json!({"op": "closeFinishedSet", "on": "off"}),
    ] {
        assert!(pane.on_page(&area(bad)).is_empty());
    }

    // Off: limits.set, the page waits; none other meanwhile.
    let out = pane.on_page(&area(json!({"op": "closeFinishedSet", "on": false})));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["busy"],
        json!({"closeFinishedChats": false})
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "limits.set"));
    assert_eq!(
        c[0].args,
        json!({"key": "projects.closeFinishedChats", "choice": "off"})
    );
    for other in [
        json!({"op": "closeFinishedSet", "on": true}),
        json!({"op": "reachMayCreate", "on": true}),
    ] {
        assert!(pane.on_page(&area(other)).is_empty(), "one at a time");
    }
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"limit": row(0)})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(
        (&v["busy"], &v["closeFinished"], &v["note"]),
        (&Value::Null, &json!(false), &Value::Null)
    );

    // On again, refused: why, and the switch as the hub had it.
    let out = pane.on_page(&area(json!({"op": "closeFinishedSet", "on": true})));
    let c = calls(&out);
    assert_eq!(c[0].args["choice"], "on");
    let out = pane.on_hub(HubIn::Refused {
        tag: c[0].tag.unwrap(),
        text: "not kept: disk full".into(),
        detail: json!({}),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(
        (&v["busy"], &v["closeFinished"], &v["note"]["closeFinished"]),
        (&Value::Null, &json!(false), &json!(true))
    );
    assert!(v["note"]["error"].is_string(), "{v}");

    // Opened again: read again; not read, why.
    pane.on_page(&area(json!({"op": "route", "route": "chat"})));
    let out = pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    let read = calls(&out)
        .into_iter()
        .find(|c| c.op == "limits.list")
        .unwrap();
    let out = pane.on_hub(HubIn::Refused {
        tag: read.tag.unwrap(),
        text: "no limit".into(),
        detail: json!({}),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert!(v["closeError"].is_string(), "{v}");
}

/// The settings (the rail's gear, ⌘,): they read the reach setting when they open and again
/// on `reach.changed` while they show; a choice goes to `reach.set` and a pair's "Kaldır" to
/// `reach.unlink`, one at a time, the page waiting (`busy`); what the last one said stays
/// (`note`) until another goes or the settings open again.
/// A chat waiting on a permission question asked at `at` (ms), as the hub's row has it.
fn asking(key: &str, item: &str, at: u64) -> Value {
    let mut c = summary();
    c["key"] = json!(key);
    c["nickname"] = json!(format!("Chat {key}"));
    c["state"] = json!("permission");
    c["waitingPermission"] = json!(true);
    c["outcome"] = json!("waiting");
    c["permission"] = json!({"title": "touch a file", "item": item, "askedAt": at,
        "detail": "/tmp/f", "toolKind": "edit", "options": [
            {"id": "allow", "name": "Allow", "kind": "allow_once"},
            {"id": "reject", "name": "Reject", "kind": "reject_once"}]});
    c
}

/// A card of the hub's own (`reach_ask`, `more_items`) is listed in the user's words, as the
/// chat's card says it: its question for the hub's English title and its answers' names
/// ("İzin Ver", "1 saat izin ver"); one whose args are not known keeps the hub's.
#[test]
fn bekleyenler_says_a_hub_cards_question_in_the_users_words() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let mut more = asking("hub:4", "q-more", 1_000);
    more["permission"] = json!({"title": "Uşak 1 wants to change 60 work items in one go. Allow?",
        "item": "q-more", "askedAt": 1_000, "detail": "", "code": "more_items",
        "args": {"what": "call", "count": 60, "most": 50, "fromName": "Uşak 1"},
        "options": [{"id": "allow", "name": "Allow", "kind": "allow_once"},
            {"id": "reject", "name": "Deny", "kind": "reject_once"}]});
    let mut reach = asking("hub:5", "q-reach", 2_000);
    reach["permission"] = json!({"title": "Chat 1 wants to read this chat's messages",
        "item": "q-reach", "askedAt": 2_000, "detail": "", "code": "reach_ask",
        "args": {"from": "w:c9", "fromName": "Sohbet 1", "op": "read"},
        "options": [{"id": "allow_hour", "name": "Allow for an hour", "kind": "allow_once"},
            {"id": "reject", "name": "Deny", "kind": "reject_once"}]});
    let mut odd = asking("hub:6", "q-odd", 3_000);
    odd["permission"]["code"] = json!("more_items");
    odd["permission"]["args"] = json!({"what": "else"});
    pane.on_hub(HubIn::List(vec![more, reach, odd]));
    let s = state_of(&pane.on_page(&area(json!({"op": "route", "route": "pending"}))));
    let list = s["areaData"]["pending"].as_array().unwrap().clone();
    let said = |q: &Value| {
        let names: Vec<String> = q["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["name"].as_str().unwrap().to_string())
            .collect();
        (
            q["title"].as_str().unwrap().to_string(),
            names,
            q["code"].clone(),
        )
    };
    assert_eq!(
        said(&list[0]),
        (
            "Uşak 1, tek seferde 60 iş kalemini değiştirmek istiyor. İzin verilsin mi?".into(),
            vec!["İzin Ver".to_string(), "Reddet".into()],
            json!("more_items")
        )
    );
    assert_eq!(
        said(&list[1]),
        (
            "Sohbet 1 bu sohbetin mesajlarını okumak istiyor.".into(),
            vec!["1 saat izin ver".to_string(), "Reddet".into()],
            json!("reach_ask")
        )
    );
    // Not known: the hub's title; its answers are still the card's.
    assert_eq!(said(&list[2]).0, "touch a file");
    // The ids answered with are the hub's.
    assert_eq!(list[1]["options"][0]["id"], "allow_hour");
}

#[test]
fn bekleyenler_lists_the_open_questions_oldest_first_and_answers_one_there() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let rows = vec![
        summary(),
        asking("hub:5", "q-new", 2_000),
        asking("hub:4", "q-old", 1_000),
    ];
    // Its count beside it in the rail, on every page; the list only while it is shown.
    let s = state_of(&pane.on_hub(HubIn::List(rows.clone())));
    assert_eq!(
        (&s["areaData"]["pendingCount"], &s["areaData"]["pending"]),
        (&json!(2), &Value::Null)
    );
    let out = pane.on_page(&area(json!({"op": "route", "route": "pending"})));
    assert_eq!(
        calls(&out).iter().map(|c| c.op).collect::<Vec<_>>(),
        ["project.list"],
        "the rows have the permissions; only the work items' questions are read"
    );
    let s = state_of(&out);
    assert_eq!(s["areaData"]["route"], "pending");
    let list = s["areaData"]["pending"].as_array().unwrap().clone();
    assert_eq!(
        list.iter()
            .map(|q| q["item"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["q-old", "q-new"],
        "oldest first"
    );
    assert_eq!(
        list[0],
        json!({"chat": "hub:4", "name": "Chat hub:4", "project": null, "item": "q-old",
            "title": "touch a file", "detail": "/tmp/f", "toolKind": "edit", "askedAt": 1_000,
            "options": [{"id": "allow", "name": "Allow", "kind": "allow_once"},
                {"id": "reject", "name": "Reject", "kind": "reject_once"}],
            "writing": false, "error": null})
    );

    // "Bir kez izin ver": permission.answer; the row waits, saying so; pressed again, nothing.
    let decide =
        json!({"op": "pendingDecide", "chat": "hub:4", "item": "q-old", "option": "allow"});
    let out = pane.on_page(&area(decide.clone()));
    assert_eq!(state_of(&out)["areaData"]["pending"][0]["writing"], true);
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "permission.answer"));
    assert_eq!(
        c[0].args,
        json!({"chat": "hub:4", "item": "q-old", "option": "allow"})
    );
    let answer = c[0].tag.unwrap();
    assert!(pane.on_page(&area(decide)).is_empty(), "not sent twice");
    let out = pane.on_hub(HubIn::Reply {
        tag: answer,
        result: Ok(json!({"chat": "hub:4", "decision": "allow_once", "decidedBy": "you"})),
    });
    assert_eq!(apps(&out), [&done("permission.answer", "hub:4")]);
    // The row goes with the hub's list, where the question is no longer open.
    let mut answered = rows[2].clone();
    answered["state"] = json!("running");
    answered.as_object_mut().unwrap().remove("permission");
    let s = state_of(&pane.on_hub(HubIn::List(vec![
        rows[0].clone(),
        rows[1].clone(),
        answered,
    ])));
    let list = s["areaData"]["pending"].as_array().unwrap().clone();
    assert_eq!((list.len(), &list[0]["item"]), (1, &json!("q-new")));
    assert_eq!(s["areaData"]["pendingCount"], 1);

    // Refused: the row can be answered again, with why under it; not said when opened again.
    let out = pane.on_page(&area(
        json!({"op": "pendingDecide", "chat": "hub:5", "item": "q-new", "option": "reject"}),
    ));
    let tag = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Reply {
        tag,
        result: Err("no open permission question".into()),
    });
    let q = state_of(&out)["areaData"]["pending"][0].clone();
    assert_eq!(
        (&q["writing"], &q["error"]),
        (&json!(false), &json!("no open permission question"))
    );
    pane.on_page(&area(json!({"op": "route", "route": "chat"})));
    let s = state_of(&pane.on_page(&area(json!({"op": "route", "route": "pending"}))));
    assert_eq!(s["areaData"]["pending"][0]["error"], Value::Null);

    // An answer without its chat, item or option is not one.
    for bad in [
        json!({"chat": "hub:5", "item": "q-new"}),
        json!({"item": "q-new", "option": "allow"}),
        json!({"chat": "hub:5", "option": "allow"}),
    ] {
        let mut m = bad.clone();
        m["op"] = json!("pendingDecide");
        assert!(pane.on_page(&area(m)).is_empty(), "{bad}");
    }
}

/// A question a work item's agent asked (`ITEM: ask`, its `runtime.question`) is in Bekleyenler
/// with the permissions, oldest first, read from the item's project as it opens; its answer
/// (`pendingAnswer`, trimmed; none when empty or over 4000) is the hub's `item.answer`, once,
/// and the row goes with its answer. Refused, the row says why and can be answered again.
#[test]
fn bekleyenler_lists_a_work_items_question_and_answers_it_with_item_answer() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let mut worker = summary();
    worker["key"] = json!("hub:4");
    worker["nickname"] = json!("Uşak 4");
    worker["state"] = json!("idle");
    pane.on_hub(HubIn::List(vec![
        summary(),
        worker,
        asking("hub:5", "perm-1", 2_000),
    ]));
    let snapshot = |question: Value| {
        json!({"id": "p1", "title": "Uygulama", "folder": "/w", "items": [
            {"id": "ab12cd", "title": "Topla", "status": "running",
                "runtime": {"question": question, "chats": [
                    {"chat": "hub:9", "nickname": "Eski", "role": "worker", "started": 1},
                    {"chat": "hub:2", "nickname": "Planlayan", "role": "planner", "started": 3},
                    {"chat": "hub:4", "nickname": "Uşak 4", "role": "worker", "started": 2}]}},
            {"id": "ef34gh", "title": "Çarp", "status": "running", "runtime": {"question":
                {"text": "Hangisi?", "by": "x", "at": 3_000}, "chats": [
                    {"chat": "hub:8", "nickname": "Kapalı sohbet", "role": "worker", "started": 1}]}},
            {"id": "tt", "title": "Tarihli", "runtime": {"question":
                {"text": "Ne zaman?", "at": "2026-12-25T09:00:00Z"}, "chats": []}},
            {"id": "zz", "title": "Bozuk", "error": "no front matter",
                "runtime": {"question": {"text": "Görünmez", "by": "x", "at": 1}, "chats": []}},
        ]})
    };
    let asked = json!({"text": "Hangi dosyayı\nokusun?", "by": "hub:4", "at": 1_000});
    let out = pane.on_page(&area(json!({"op": "route", "route": "pending"})));
    let list = calls(&out)[0].clone();
    assert_eq!(
        (list.op, &list.args),
        ("project.list", &json!({"folders": ["/w"]}))
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: list.tag.unwrap(),
        result: Ok(json!([{"id": "p1", "folder": "/w"}])),
    });
    let snap = calls(&out)[0].clone();
    assert_eq!(snap.op, "project.snapshot");
    let out = pane.on_hub(HubIn::Reply {
        tag: snap.tag.unwrap(),
        result: Ok(snapshot(asked.clone())),
    });
    let s = state_of(&out);
    let list = s["areaData"]["pending"].as_array().unwrap().clone();
    assert_eq!(
        list.iter()
            .map(|q| q["item"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["ab12cd", "perm-1", "ef34gh", "tt"],
        "oldest first, both kinds (a time that is no number last); an item not read is not \
         listed"
    );
    assert_eq!(list[3]["askedAt"], Value::Null, "v2: Number(q.at) || null");
    assert_eq!(
        list[0],
        json!({"kind": "question", "chat": "hub:4", "name": "Uşak 4", "project": "p1",
            "projectTitle": "Uygulama", "item": "ab12cd", "title": "Topla",
            "text": "Hangi dosyayı\nokusun?", "askedAt": 1_000, "writing": false, "error": null})
    );
    assert!(list[1].get("kind").is_none(), "a permission has no kind");
    // Its last worker's chat is not open: none, with the name the item has for it.
    assert_eq!(
        (&list[2]["chat"], &list[2]["name"]),
        (&Value::Null, &json!("Kapalı sohbet"))
    );
    assert_eq!(s["areaData"]["pendingCount"], 4);

    // Not an answer: empty, spaces, over 4000 (UTF-16, as v2's page counts), no item.
    for bad in [
        json!({"project": "p1", "item": "ab12cd", "text": ""}),
        json!({"project": "p1", "item": "ab12cd", "text": "  \n "}),
        json!({"project": "p1", "item": "ab12cd", "text": "x".repeat(4001)}),
        json!({"project": "p1", "item": "ab12cd", "text": "😀".repeat(2001)}),
        json!({"project": "p1", "text": "Evet"}),
        json!({"item": "ab12cd", "text": "Evet"}),
        json!({"project": "p1", "item": "ab12cd"}),
    ] {
        let mut m = bad.clone();
        m["op"] = json!("pendingAnswer");
        assert!(pane.on_page(&area(m)).is_empty(), "{bad}");
    }

    // Answered: item.answer, trimmed; the row waits, saying so; pressed again, nothing.
    let answer = |text: &str| {
        area(json!({"op": "pendingAnswer", "project": "p1", "item": "ab12cd", "text": text}))
    };
    // Up to 4000 as it is sent: the white space around it is not counted.
    let out = pane.on_page(&answer(&format!("  {}  \n", "x".repeat(4000))));
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "item.answer"));
    assert_eq!(c[0].args["answer"], "x".repeat(4000));
    assert_eq!(state_of(&out)["areaData"]["pending"][0]["writing"], true);
    assert!(pane.on_page(&answer("Evet")).is_empty(), "not sent twice");
    // Refused: why, under the row; it can be answered again.
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Err("no such item".into()),
    });
    let q = state_of(&out)["areaData"]["pending"][0].clone();
    assert_eq!(
        (&q["item"], &q["writing"], &q["error"]),
        (&json!("ab12cd"), &json!(false), &json!("no such item"))
    );
    // The project is read again either way.
    let c = calls(&out);
    assert_eq!(c[0].op, "project.snapshot");
    pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(snapshot(asked.clone())),
    });
    let out = pane.on_page(&answer(" Evet "));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "item.answer",
            &json!({"project": "p1", "item": "ab12cd", "answer": "Evet", "folders": ["/w"]})
        )
    );
    assert_eq!(
        state_of(&out)["areaData"]["pending"][0]["error"],
        Value::Null
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"sent": {"chat": "hub:4", "resumed": "open"}})),
    });
    // The row goes at once; the project is read again.
    assert_eq!(apps(&out), [&done("item.answer", "hub:4")]);
    let s = state_of(&out);
    let left: Vec<&str> = s["areaData"]["pending"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["item"].as_str().unwrap())
        .collect();
    assert_eq!(left, ["perm-1", "ef34gh", "tt"]);
    let again = calls(&out);
    assert_eq!(
        (again[0].op, &again[0].args),
        (
            "project.snapshot",
            &json!({"project": "p1", "folders": ["/w"]})
        )
    );
    pane.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(snapshot(Value::Null)),
    });
    // The project changed, Bekleyenler shown: read again, a new question listed.
    let out = pane.on_hub(HubIn::ProjectChanged("p1".into()));
    let c = calls(&out);
    assert_eq!(c[0].op, "project.snapshot");
    let s = state_of(&pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(snapshot(
            json!({"text": "Bir daha?", "by": "hub:4", "at": 5_000}),
        )),
    }));
    let list = s["areaData"]["pending"].as_array().unwrap();
    assert_eq!((list.len(), &list[2]["text"]), (4, &json!("Bir daha?")));
}

#[test]
fn the_settings_read_the_reach_setting_and_change_it_one_step_at_a_time() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    // Not shown: a change elsewhere reads nothing.
    assert!(pane.on_hub(HubIn::ReachChanged).is_empty());
    let out = pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    let s = state_of(&out);
    assert_eq!(s["areaData"]["route"], "settings");
    assert_eq!(
        s["areaData"]["settings"],
        json!({"reach": null, "error": null, "busy": null, "note": null, "accounts": [],
            "clients": null, "clientsError": null, "clientsBusy": null, "clientsNote": null,
            "connected": null, "closeFinished": null, "closeError": null, "fontSize": null,
            "servers": null, "serversError": null, "serversBusy": null, "serversNote": null,
            "serverFolders": [], "serverAccounts": []})
    );
    let c = calls(&out);
    assert_eq!(
        c.iter().map(|c| c.op).collect::<Vec<_>>(),
        [
            "reach.get",
            "limits.list",
            "limits.list",
            "accounts.list",
            "mcpClients.list",
            "mcpServers.list"
        ],
        "the setting, closing a finished item's chat, the text size, the accounts for their \
         models, the MCP clients and the MCP servers: {out:?}"
    );
    let read = c[0].tag.unwrap();
    // One read at a time: a change meanwhile waits for its answer.
    assert!(pane.on_hub(HubIn::ReachChanged).is_empty());
    let seen = json!({"reach": "ask", "always": [["hub:1", "hub:2"]],
        "chats": [{"chat": "hub:1", "nickname": "Chat 1", "closed": false},
            {"chat": "hub:2", "nickname": "Docs", "closed": true}]});
    let out = pane.on_hub(HubIn::Reply {
        tag: read,
        result: Ok(seen.clone()),
    });
    assert_eq!(state_of(&out)["areaData"]["settings"]["reach"], seen);

    // A choice: reach.set, the page waits; none other meanwhile.
    assert!(
        pane.on_page(&area(json!({"op": "reachSet", "reach": "everything"})))
            .is_empty()
    );
    let out = pane.on_page(&area(json!({"op": "reachSet", "reach": "linked"})));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["busy"],
        json!({"reach": "linked"})
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "reach.set"));
    assert_eq!(c[0].args, json!({"reach": "linked"}));
    let set = c[0].tag.unwrap();
    assert!(
        pane.on_page(&area(
            json!({"op": "reachUnlink", "chats": ["hub:1", "hub:2"]})
        ))
        .is_empty()
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: set,
        result: Ok(json!({"reach": "linked", "always": [["hub:1", "hub:2"]]})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!((&v["busy"], &v["note"]), (&Value::Null, &Value::Null));
    assert_eq!(v["reach"]["reach"], "linked");
    assert_eq!(v["reach"]["chats"], seen["chats"], "the names stay");

    // "Kaldır": reach.unlink of the pair; then which pair went.
    for bad in [json!(["hub:1"]), json!(["hub:1", "hub:1"]), json!("hub:1")] {
        assert!(
            pane.on_page(&area(json!({"op": "reachUnlink", "chats": bad})))
                .is_empty()
        );
    }
    let out = pane.on_page(&area(
        json!({"op": "reachUnlink", "chats": ["hub:2", "hub:1"]}),
    ));
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "reach.unlink"));
    assert_eq!(c[0].args, json!({"chats": ["hub:2", "hub:1"]}));
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"reach": "linked", "always": []})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["note"], json!({"removed": ["hub:2", "hub:1"]}));
    assert_eq!(v["reach"]["always"], json!([]));
    // The hub's reach.changed reads it again, for the names.
    let out = pane.on_hub(HubIn::ReachChanged);
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "reach.get"));
    pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"reach": "linked", "always": [], "chats": []})),
    });

    // Refused: why, in the page's words when the pane knows the code.
    let out = pane.on_page(&area(json!({"op": "reachSet", "reach": "all"})));
    let tag = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Refused {
        tag,
        text: "The setting's file (reach.json) cannot be read".into(),
        detail: json!({"code": "reach_file_unreadable", "args": {"error": "bad json"}}),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    let said = v["note"]["error"].as_str().unwrap_or_default();
    assert!(
        said == "Erişim ayarı dosyası okunamıyor (bad json); üstüne yazılmadı. Dosyayı düzelt ya da sil."
            || said == "The setting's file (reach.json) cannot be read",
        "{v}"
    );
    assert_eq!(v["busy"], Value::Null);
    // Opened again: without what the last one said; read again.
    pane.on_page(&area(json!({"op": "route", "route": "chat"})));
    let out = pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    assert_eq!(state_of(&out)["areaData"]["settings"]["note"], Value::Null);
    assert_eq!(calls(&out)[0].op, "reach.get");
    // Not shown: a hub that could not read it says why when it shows.
    let out = pane.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Err("no hub".into()),
    });
    assert_eq!(state_of(&out)["areaData"]["settings"]["error"], "no hub");
}

#[test]
fn a_chat_asked_for_is_shown_and_the_slot_is_said_when_it_changes() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let open = Envelope::event("shell.openChat", Some(json!({"chat": "hub:3"})));
    let out = pane.on_page(&open);
    assert_eq!(state_of(&out)["areaData"]["chat"], "hub:3");
    assert_eq!(apps(&out), vec![&App::Show("hub:3".into())]);
    let out = pane.on_page(&area(json!({"op": "show", "chat": "hub:4"})));
    assert_eq!(apps(&out), vec![&App::Show("hub:4".into())]);
    assert!(
        pane.on_page(&Envelope::event(
            "shell.openChat",
            Some(json!({"chat": ""}))
        ))
        .is_empty()
    );

    let layout = |slot: Value| {
        Envelope::event(
            "shell.pageMsg",
            Some(json!({"page": "layout", "msg": {"slot": slot}})),
        )
    };
    // The first "none yet" is not said; a place is, once; losing it is.
    assert!(pane.on_page(&layout(Value::Null)).is_empty());
    let r = json!({"x": 240.0, "y": 0.0, "w": 600.5, "h": 700.0});
    let out = pane.on_page(&layout(r.clone()));
    assert_eq!(
        apps(&out),
        vec![&App::Slot(Some(Slot {
            x: 240.0,
            y: 0.0,
            w: 600.5,
            h: 700.0
        }))]
    );
    assert!(pane.on_page(&layout(r)).is_empty(), "the same place again");
    let tiny = json!({"x": 1.0, "y": 1.0, "w": 0.5, "h": 9.0});
    assert_eq!(apps(&pane.on_page(&layout(tiny))), vec![&App::Slot(None)]);
}

#[test]
fn two_chats_side_by_side_are_laid_out_by_the_page_under_their_heads() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    pane.on_page(&Envelope::event(
        "shell.openChat",
        Some(json!({"chat": "hub:3"})),
    ));
    // The window says the two (in their order), the one at work and the layout: the page has
    // them.
    let s = state_of(&pane.panes(vec!["hub:3".into(), "hub:4".into()], None, Layout::Grid));
    assert_eq!(
        s["areaData"]["panes"],
        json!({"chats": ["hub:3", "hub:4"], "focused": "hub:3", "layout": "grid"})
    );
    assert!(
        pane.panes(
            vec!["hub:3".into(), "hub:4".into()],
            Some("hub:9".into()),
            Layout::Grid
        )
        .is_empty(),
        "the same two again; one not of them is not at work"
    );
    // Where the page laid them: said once, then none when it says one place again.
    let layout = |slots: Value| {
        Envelope::event(
            "shell.pageMsg",
            Some(
                json!({"page": "layout", "msg": {"slot": {"x": 280, "y": 50, "w": 400, "h": 600},
                "slots": slots}}),
            ),
        )
    };
    let two =
        json!([{"x": 280, "y": 50, "w": 400, "h": 600}, {"x": 690, "y": 50, "w": 400, "h": 600}]);
    let out = pane.on_page(&layout(two.clone()));
    let at = |x: f64| Slot {
        x,
        y: 50.0,
        w: 400.0,
        h: 600.0,
    };
    assert!(
        apps(&out).contains(&&App::Slots(Some(vec![Some(at(280.0)), Some(at(690.0))]))),
        "{out:?}"
    );
    assert!(pane.on_page(&layout(two)).is_empty(), "the same again");
    assert_eq!(
        apps(&pane.on_page(&layout(Value::Null))),
        vec![&App::Slots(None)]
    );
    // A head's buttons: for one of the two only. "Odakta aç" shows it first.
    fn pane_ask(pane: &mut ShellPane, op: &str, chat: &str) -> Vec<App> {
        pane.on_page(&area(json!({"op": op, "chat": chat})))
            .iter()
            .filter_map(|o| match o {
                Out::App(a) => Some(a.clone()),
                _ => None,
            })
            .collect()
    }
    assert_eq!(
        pane_ask(&mut pane, "paneClose", "hub:4"),
        vec![App::Pane {
            op: PaneOp::Close,
            chat: "hub:4".into()
        }]
    );
    assert_eq!(pane_ask(&mut pane, "paneClose", "hub:5"), vec![]);
    assert_eq!(
        pane_ask(&mut pane, "paneExpand", "hub:4"),
        vec![
            App::Show("hub:4".into()),
            App::Pane {
                op: PaneOp::Expand,
                chat: "hub:4".into()
            }
        ]
    );
    // Closing the shown one: the window's (its pane goes, the next one is shown, as ⌘W).
    assert_eq!(
        pane_ask(&mut pane, "paneClose", "hub:4"),
        vec![App::Pane {
            op: PaneOp::Close,
            chat: "hub:4".into()
        }]
    );
    // A click in a pane, and the layout bar: for the window.
    assert_eq!(
        pane_ask(&mut pane, "paneFocus", "hub:3"),
        vec![App::Pane {
            op: PaneOp::Focus,
            chat: "hub:3".into()
        }]
    );
    assert_eq!(
        pane_ask(&mut pane, "paneLayout", ""),
        vec![],
        "no mode, nothing"
    );
    let bar = |pane: &mut ShellPane, msg: Value| -> Vec<App> {
        apps(&pane.on_page(&area(msg)))
            .into_iter()
            .cloned()
            .collect()
    };
    assert_eq!(
        bar(&mut pane, json!({"op": "paneLayout", "mode": "stack"})),
        vec![App::Layout(Layout::Stack)]
    );
    assert_eq!(
        bar(&mut pane, json!({"op": "paneLayout", "mode": "grid"})),
        vec![],
        "the layout it has"
    );
    assert_eq!(
        bar(&mut pane, json!({"op": "paneLayout", "mode": "tabs"})),
        vec![]
    );
    assert_eq!(bar(&mut pane, json!({"op": "paneSplit"})), vec![App::Split]);
    // v2's command bar (the page's ⌘⇧P/F1 "commands", its ⌘K): the key table's
    // `palette.open`, for the window to run as the chord does.
    let v2 = |pane: &mut ShellPane, msg: Value| -> Vec<App> {
        let env = Envelope::event("shell.pageMsg", Some(json!({"page": "v2", "msg": msg})));
        apps(&pane.on_page(&env)).into_iter().cloned().collect()
    };
    assert_eq!(
        v2(&mut pane, json!({"type": "commandBar", "mode": "commands"})),
        vec![App::Palette(Some(">".into()))]
    );
    assert_eq!(
        v2(&mut pane, json!({"type": "commandBar"})),
        vec![App::Palette(None)]
    );
    // Three in a stack: the page has them; the one it does not show has no place.
    let s = state_of(&pane.panes(
        vec!["hub:3".into(), "hub:4".into(), "hub:5".into()],
        Some("hub:4".into()),
        Layout::Stack,
    ));
    assert_eq!(
        s["areaData"]["panes"],
        json!({"chats": ["hub:3", "hub:4", "hub:5"], "focused": "hub:4", "layout": "stack"})
    );
    let out = pane.on_page(&layout(
        json!([null, {"x": 280, "y": 50, "w": 400, "h": 600}, null]),
    ));
    assert!(
        apps(&out).contains(&&App::Slots(Some(vec![None, Some(at(280.0)), None]))),
        "{out:?}"
    );
    assert_eq!(
        pane_ask(&mut pane, "paneClose", "hub:5"),
        vec![App::Pane {
            op: PaneOp::Close,
            chat: "hub:5".into()
        }]
    );
    // Seven and more as the window has them (its `ui.maxPanes` raised); more than the limit's
    // highest value, 64: the first 64.
    let seven: Vec<String> = (1..=7).map(|i| format!("hub:{i}")).collect();
    let s = state_of(&pane.panes(seven, None, Layout::Grid));
    assert_eq!(
        s["areaData"]["panes"]["chats"].as_array().map(Vec::len),
        Some(7)
    );
    let many: Vec<String> = (1..=70).map(|i| format!("hub:{i}")).collect();
    let s = state_of(&pane.panes(many, None, Layout::Grid));
    assert_eq!(
        s["areaData"]["panes"]["chats"].as_array().map(Vec::len),
        Some(64)
    );
    // One again: the page has none, and a head's button does nothing.
    let s = state_of(&pane.panes(vec![], None, Layout::Grid));
    assert_eq!(s["areaData"]["panes"], Value::Null);
    assert_eq!(pane_ask(&mut pane, "paneClose", "hub:4"), vec![]);
    assert_eq!(
        bar(&mut pane, json!({"op": "paneLayout", "mode": "stack"})),
        vec![]
    );
}

#[test]
fn the_new_agent_dialog_starts_an_agent_and_shows_its_chat() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    pane.on_page_ready();
    let out = pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let m = page_msg(&out);
    assert_eq!(m["type"], "areaMsg");
    assert_eq!(m["msg"]["op"], "newAgent");
    assert_eq!(m["msg"]["data"]["places"][0]["path"], "/w/app");
    assert_eq!(apps(&out), vec![&App::Dialog]);

    let start =
        area(json!({"op": "newStart", "account": "work", "task": "do it", "nickname": "Ada"}));
    let out = pane.on_page(&start);
    let c = calls(&out);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].op, "agent.start");
    assert_eq!(
        c[0].args,
        json!({"account": "work", "folder": "/w/app", "prompt": "do it", "nickname": "Ada"})
    );
    let tag = c[0].tag.unwrap();
    // A second start while one is out: the dialog is told to wait.
    let busy = page_msg(&pane.on_page(&start));
    assert_eq!(
        (&busy["msg"]["op"], &busy["msg"]["ok"]),
        (&json!("newDone"), &json!(false))
    );
    assert!(
        pane.start_agent(Start {
            account: "work".into(),
            folder: None,
            prompt: None,
            nickname: None,
        })
        .is_empty()
    );

    let out = pane.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:7", "nickname": "Ada", "state": "starting"})),
    });
    let done: Vec<_> = posts(&out)
        .into_iter()
        .filter(|e| e.t == "shell.pageMsg")
        .collect();
    assert_eq!(done[0].b.as_ref().unwrap()["msg"]["msg"]["ok"], true);
    assert_eq!(state_of(&out)["areaData"]["chat"], "hub:7");
    let a = apps(&out);
    assert!(
        matches!(a[0], App::Started { chat, start } if chat == "hub:7" && start.nickname.as_deref() == Some("Ada"))
    );
    assert_eq!(a[1], &App::Show("hub:7".into()));

    // A failed start: the dialog says why; the next start may go.
    let out = pane.on_page(&start);
    let tag = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Reply {
        tag,
        result: Err("no such account".into()),
    });
    assert_eq!(page_msg(&out)["msg"]["error"], "no such account");
    assert_eq!(
        apps(&out),
        vec![&App::StartFailed("no such account".into())]
    );
    // A start the hub refused by name (a folder that is gone): the dialog says it in the
    // page's language; a name the pane does not know keeps the hub's words.
    let out = pane.on_page(&start);
    let tag = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Refused {
        tag,
        text: "bad arguments: The folder \"/w/gone\" does not exist.".into(),
        detail: json!({"code": "folder_missing", "args": {"folder": "/w/gone"}}),
    });
    let why = "\"/w/gone\" klasörü yok. Başka bir klasör seç ya da önce onu oluştur.";
    assert_eq!(page_msg(&out)["msg"]["error"], why);
    assert_eq!(apps(&out), vec![&App::StartFailed(why.into())]);
    let out = pane.on_page(&start);
    let tag = calls(&out)[0].tag.unwrap();
    let out = pane.on_hub(HubIn::Refused {
        tag,
        text: "the hub's words".into(),
        detail: json!({"code": "a_new_code", "args": {}}),
    });
    assert_eq!(page_msg(&out)["msg"]["error"], "the hub's words");
    // An answer for no call is dropped.
    assert!(
        pane.on_hub(HubIn::Reply {
            tag: 999,
            result: Ok(json!({}))
        })
        .is_empty()
    );
}

#[test]
fn the_apps_own_start_uses_its_folder_and_shows_the_chat_without_a_dialog() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    let out = pane.start_agent(Start {
        account: "claude".into(),
        folder: None,
        prompt: None,
        nickname: None,
    });
    let c = calls(&out)[0].clone();
    assert_eq!(c.args, json!({"account": "claude", "folder": "/w/app"}));
    let out = pane.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"key": "hub:1"})),
    });
    // No page: nothing posted, the window still shows the chat.
    assert!(posts(&out).is_empty());
    assert_eq!(apps(&out)[1], &App::Show("hub:1".into()));
}

// ---- the list's calls: close, delete, rename, the history, open again ----

/// A pane with a ready page, the list holding `summary()` and that chat shown.
fn showing() -> ShellPane {
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.start();
    p.on_page_ready();
    p.on_hub(HubIn::List(vec![summary()]));
    p.show("hub:3");
    p
}

fn closed() -> Value {
    let mut c = summary();
    c["state"] = json!("idle");
    c["sleeping"] = json!(true);
    c["outcome"] = json!("done");
    c
}

#[test]
fn the_list_and_history_asks_are_read() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "close", "chat": "hub:3"})),
        Ask::Close {
            chat: "hub:3".into(),
            stop: false
        }
    );
    assert_eq!(
        a(json!({"op": "close", "chat": "hub:3", "stop": true})),
        Ask::Close {
            chat: "hub:3".into(),
            stop: true
        }
    );
    assert_eq!(a(json!({"op": "close"})), Ask::Nothing);
    assert_eq!(
        a(json!({"op": "forget", "chat": "hub:3"})),
        Ask::Forget("hub:3".into())
    );
    assert_eq!(
        a(json!({"op": "rename", "chat": "hub:3", "nickname": " Bea "})),
        Ask::Rename {
            chat: "hub:3".into(),
            nickname: "Bea".into()
        }
    );
    assert_eq!(
        a(json!({"op": "rename", "chat": "hub:3", "nickname": " "})),
        Ask::Nothing
    );
    assert_eq!(
        a(json!({"op": "route", "route": "history"})),
        Ask::Route(Route::History)
    );
    assert_eq!(
        a(json!({"op": "route", "route": "chat"})),
        Ask::Route(Route::Chat)
    );
    assert_eq!(
        a(json!({"op": "route", "route": "review"})),
        Ask::ReviewPick(None)
    );
    assert_eq!(
        a(json!({"op": "route", "route": "review", "chat": "hub:3"})),
        Ask::ReviewPick(Some("hub:3".into()))
    );
    assert_eq!(
        a(json!({"op": "reviewSend", "chat": "hub:3", "text": "a.rs:2 — x"})),
        Ask::ReviewSend {
            chat: "hub:3".into(),
            text: "a.rs:2 — x".into()
        }
    );
    assert_eq!(
        a(json!({"op": "reviewSend", "chat": "hub:3", "text": " "})),
        Ask::Nothing
    );
    assert_eq!(
        a(json!({"op": "reviewDecide", "chat": "hub:3", "decision": "accept"})),
        Ask::ReviewDecide {
            chat: "hub:3".into(),
            accept: true,
            text: String::new()
        }
    );
    assert_eq!(
        a(
            json!({"op": "reviewDecide", "chat": "hub:3", "decision": "reopen",
            "text": " a.rs:2 — x "})
        ),
        Ask::ReviewDecide {
            chat: "hub:3".into(),
            accept: false,
            text: "a.rs:2 — x".into()
        }
    );
    // A reopening says what must change.
    for no in [
        json!({"op": "reviewDecide", "chat": "hub:3", "decision": "reopen", "text": " "}),
        json!({"op": "reviewDecide", "chat": "hub:3", "decision": "reopen"}),
        json!({"op": "reviewDecide", "chat": "hub:3", "decision": "drop"}),
        json!({"op": "reviewDecide", "decision": "accept"}),
    ] {
        assert_eq!(a(no.clone()), Ask::Nothing, "{no}");
    }
    assert_eq!(a(json!({"op": "route", "route": "nowhere"})), Ask::Nothing);
    assert_eq!(
        a(json!({"op": "historyPick", "id": "hub:3"})),
        Ask::HistoryPick("hub:3".into())
    );
    assert_eq!(
        a(json!({"op": "historyDays", "days": 30})),
        Ask::HistoryDays(30)
    );
    assert_eq!(a(json!({"op": "historyDays", "days": 5})), Ask::Nothing);
    assert_eq!(
        a(json!({"op": "resume", "id": "hub:3"})),
        Ask::Resume("hub:3".into())
    );
}

#[test]
fn a_closed_row_has_what_v2s_history_reads() {
    let r = history_row(&closed());
    for k in [
        "id",
        "title",
        "name",
        "account",
        "accountName",
        "project",
        "color",
        "at",
        "ms",
        "open",
    ] {
        assert!(r.get(k).is_some(), "{k} missing: {r}");
    }
    assert_eq!(r["id"], "hub:3");
    // No message yet: v2's empty-chat words; then the hub's title.
    assert_eq!(r["title"], "Henüz mesaj yok");
    assert_eq!(r["name"], "Chat 3");
    let mut c = closed();
    c["title"] = json!("Fix the login page");
    assert_eq!(history_row(&c)["title"], "Fix the login page");
    assert_eq!(r["at"], 1_700_000_000_000u64);
    assert_eq!(r["open"], false);
}

#[test]
fn closing_the_shown_chat_calls_the_hub_and_hides_its_island() {
    let mut p = showing();
    let out = p.on_page(&area(json!({"op": "close", "chat": "hub:3", "stop": true})));
    let c = calls(&out);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].op, "chat.close");
    assert_eq!(c[0].args, json!({"chat": "hub:3", "stop": true}));
    let tag = c[0].tag.expect("tagged");

    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:3", "closed": true})),
    });
    assert_eq!(
        apps(&out),
        vec![&done("chat.close", "hub:3"), &App::Hide("hub:3".into())]
    );
    assert!(state_of(&out)["areaData"]["chat"].is_null());
    // Its chat.gone after the answer: nothing more.
    assert!(p.on_hub(HubIn::Gone("hub:3".into())).is_empty());

    // Without stop, at work: the hub refuses, the window is told.
    let mut p = showing();
    let out = p.close("hub:3", false);
    assert_eq!(calls(&out)[0].args, json!({"chat": "hub:3"}));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("NEEDS_CONFIRM: at work".into()),
    });
    assert_eq!(
        apps(&out),
        vec![&App::Called {
            method: "chat.close",
            chat: "hub:3".into(),
            error: Some("NEEDS_CONFIRM: at work".into())
        }]
    );
    assert_eq!(p.shell().shown.as_deref(), Some("hub:3"));

    // The hub wants it confirmed (its NEEDS_CONFIRM: at work though the row did not look so):
    // the page asks as v2 does ("Durdur ve kapat"), the window is told no failure.
    let out = p.close("hub:3", false);
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::NeedsConfirm {
        tag,
        text: "the chat is at work".into(),
    });
    assert!(apps(&out).is_empty(), "{out:?}");
    assert_eq!(
        posts(&out)[0].b.clone().unwrap()["page"],
        "close",
        "{out:?}"
    );
    assert_eq!(
        page_msg(&out),
        json!({"op": "confirm", "chat": "hub:3", "name": "Chat 3"})
    );
    // Another call the hub wants confirmed: a failure, as before.
    let out = p.on_page(&area(json!({"op": "forget", "chat": "hub:3"})));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::NeedsConfirm {
        tag,
        text: "sure?".into(),
    });
    assert_eq!(
        apps(&out),
        vec![&App::Called {
            method: "chat.forget",
            chat: "hub:3".into(),
            error: Some("sure?".into())
        }]
    );
}

#[test]
fn a_shown_chat_gone_elsewhere_is_hidden_and_another_ones_is_not() {
    let mut p = showing();
    assert!(p.on_hub(HubIn::Gone("hub:9".into())).is_empty());
    let out = p.on_hub(HubIn::Gone("hub:3".into()));
    assert_eq!(apps(&out), vec![&App::Hide("hub:3".into())]);
    assert_eq!(p.shell().shown, None);
}

/// Three open chats, `hub:3` shown: `hub:4` did something last, `hub:5` before it.
fn showing_of_three() -> ShellPane {
    let row = |key: &str, last: u64| {
        let mut c = summary();
        c["key"] = json!(key);
        c["nickname"] = json!(format!("Chat {}", &key[4..]));
        c["lastActivity"] = json!(last);
        c
    };
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.start();
    p.on_page_ready();
    p.on_hub(HubIn::List(vec![
        summary(),
        row("hub:4", 1_700_000_000_500),
        row("hub:5", 1_700_000_000_100),
    ]));
    p.show("hub:3");
    p
}

/// As v2's shell: when the shown chat closes, is deleted or leaves elsewhere, the open chat
/// that did something last (the list's first) is shown, not an empty middle column; with none
/// left, nothing is (`App::Hide`, as above).
#[test]
fn the_open_chat_that_did_something_last_takes_the_place_of_one_that_left() {
    // Closed with its row's button.
    let mut p = showing_of_three();
    let tag = calls(&p.close("hub:3", true))[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:3", "closed": true})),
    });
    assert_eq!(
        apps(&out),
        vec![&done("chat.close", "hub:3"), &App::Show("hub:4".into())]
    );
    assert_eq!(state_of(&out)["areaData"]["chat"], "hub:4");
    assert_eq!(p.shell().shown.as_deref(), Some("hub:4"));
    // Its chat.gone after the answer: nothing more.
    assert!(p.on_hub(HubIn::Gone("hub:3".into())).is_empty());

    // Deleted.
    let mut p = showing_of_three();
    let tag = calls(&p.forget("hub:3"))[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:3"})),
    });
    assert_eq!(
        apps(&out),
        vec![&done("chat.forget", "hub:3"), &App::Show("hub:4".into())]
    );

    // Gone elsewhere (another client closed it), after the new list came.
    let mut p = showing_of_three();
    let rest: Vec<Value> = p.shell().chats[1..].to_vec();
    p.on_hub(HubIn::List(rest));
    let out = p.on_hub(HubIn::Gone("hub:3".into()));
    assert_eq!(apps(&out), vec![&App::Show("hub:4".into())]);

    // The last one left goes too: nothing is shown.
    let out = p.on_hub(HubIn::Gone("hub:4".into()));
    assert_eq!(apps(&out), vec![&App::Show("hub:5".into())]);
    p.on_hub(HubIn::List(vec![]));
    let out = p.on_hub(HubIn::Gone("hub:5".into()));
    assert_eq!(apps(&out), vec![&App::Hide("hub:5".into())]);
    assert_eq!(p.shell().shown, None);
}

#[test]
fn a_new_nickname_is_drawn_from_the_hubs_answer() {
    let mut p = showing();
    let out = p.rename("hub:3", "Bea");
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.rename", &json!({"chat": "hub:3", "nickname": "Bea"}))
    );
    let tag = c[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:3", "nickname": "Bea"})),
    });
    assert_eq!(state_of(&out)["chats"][0]["name"], "Bea");

    let out = p.rename("hub:3", "Taken");
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("CONFLICT".into()),
    });
    assert!(matches!(
        apps(&out)[..],
        [App::Called {
            method: "chat.rename",
            error: Some(_),
            ..
        }]
    ));
    assert_eq!(p.shell().chats[0]["nickname"], "Bea");
}

#[test]
fn the_history_is_fetched_when_opened_and_a_closed_chat_is_picked_and_opened_again() {
    let mut p = showing();
    p.on_hub(HubIn::List(vec![]));
    p.on_hub(HubIn::Gone("hub:3".into()));

    let out = p.on_page(&area(json!({"op": "route", "route": "history"})));
    let s = state_of(&out);
    assert_eq!(s["areaData"]["route"], "history");
    assert_eq!(s["areaData"]["history"]["chats"], json!([]));
    let c = calls(&out);
    assert_eq!((c[0].op, &c[0].args), ("chats.history", &json!({})));
    // Its figures from the hub's token log, for its period.
    assert_eq!(
        (c[1].op, &c[1].args),
        ("usage.history", &json!({"days": 7}))
    );
    let usage_tag = c[1].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!([closed()])),
    });
    let h = state_of(&out)["areaData"]["history"].clone();
    // Every key v2's history page reads before its figures is there, so it draws.
    for k in [
        "chats",
        "accounts",
        "legend",
        "pick",
        "days",
        "here",
        "chatsInPeriod",
    ] {
        assert!(h.get(k).is_some(), "{k} missing: {h}");
    }
    assert_eq!(h["chats"][0]["id"], "hub:3");
    assert_eq!(
        h["accounts"],
        json!([{"id": "work", "name": "work", "color": "#d97757", "n": 1}])
    );
    assert!(h["pick"].is_null());
    assert_eq!(h["days"], 7);
    // No figures yet (the log has not answered): the page is told so, and draws no zeros.
    assert_eq!(h["figures"], false);
    // A period with no turn logged: still none.
    let none = json!({"span": 7, "days": [], "accounts": [],
        "total": {"cost": 0.0, "tokens": 0, "turns": 0, "chats": 0}});
    let out = p.on_hub(HubIn::Reply {
        tag: usage_tag,
        result: Ok(none),
    });
    assert_eq!(state_of(&out)["areaData"]["history"]["figures"], false);
    // Turns logged with no cost: their tokens, by day and account; what the log does not keep
    // is null (the page leaves it out).
    let out = p.on_page(&area(json!({"op": "historyDays", "days": 30})));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("usage.history", &json!({"days": 30}))
    );
    let logged = json!({"span": 30,
        "days": [{"day": "2026-12-25", "accounts": [{"account": "work", "cost": 0.0, "tokens": 1200, "turns": 2}]},
                 {"day": "2026-12-26", "accounts": [{"account": "work", "cost": 0.0, "tokens": 300, "turns": 1},
                                                    {"account": "home", "cost": 0.0, "tokens": 500, "turns": 1}]}],
        "accounts": [{"id": "work", "name": "Work", "tool": "claude"}, {"id": "home", "name": "", "tool": "claude"}],
        "total": {"cost": 0.0, "tokens": 2000, "turns": 4, "chats": 2}});
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(logged),
    });
    let f = state_of(&out)["areaData"]["history"].clone();
    assert_eq!(
        (&f["figures"], &f["money"], &f["total"]),
        (&json!(true), &json!(false), &json!(2000.0))
    );
    assert_eq!(
        (&f["turns"], &f["chatsInPeriod"], &f["days"]),
        (&json!(4), &json!(2), &json!(30))
    );
    assert_eq!(f["legend"][0]["name"], "Work");
    assert_eq!(f["legend"][1]["name"], "home");
    assert_ne!(f["legend"][0]["color"], f["legend"][1]["color"]);
    assert_eq!(
        f["bars"][1]["byAccount"],
        json!({"work": 300.0, "home": 500.0})
    );
    assert!(f["bars"][0]["at"].as_i64() < f["bars"][1]["at"].as_i64());
    for k in ["ms", "before", "projects", "topChats", "accepted"] {
        assert!(f[k].is_null(), "{k}: {f}");
    }
    // Another period: the figures go at once, and a late answer for the one before is dropped.
    let out = p.on_page(&area(json!({"op": "historyDays", "days": 7})));
    assert_eq!(state_of(&out)["areaData"]["history"]["figures"], false);
    let week = calls(&out)[0].tag.unwrap();
    p.on_page(&area(json!({"op": "historyDays", "days": 30})));
    p.on_page(&area(json!({"op": "historyDays", "days": 7})));
    let late = json!({"span": 30, "days": [], "accounts": [],
        "total": {"cost": 0.0, "tokens": 9, "turns": 1, "chats": 1}});
    assert!(
        p.on_hub(HubIn::Reply {
            tag: week + 1,
            result: Ok(late)
        })
        .is_empty(),
        "the 30 days' answer drawn for the week"
    );

    let h = state_of(&p.on_page(&area(json!({"op": "historyPick", "id": "hub:3"}))))["areaData"]["history"].clone();
    assert_eq!(h["pick"]["id"], "hub:3");
    assert_eq!(h["pick"]["cwd"], "/w");
    assert_eq!(h["pick"]["stop"], "end_turn");
    assert_eq!(h["pick"]["models"], json!([]));
    // No message yet: its card says so (not v2's "İlk mesaj okunamadı").
    assert_eq!(h["pick"]["first"], "Henüz mesaj yok.");
    let h =
        state_of(&p.on_page(&area(json!({"op": "historyDays", "days": 1}))))["areaData"]["history"]
            .clone();
    assert_eq!(h["days"], 1);

    // "Kaldığı yerden devam et": chat.resume, then the chat shown, the view back on the chats.
    let out = p.on_page(&area(json!({"op": "resume", "id": "hub:3"})));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.resume", &json!({"chat": "hub:3"}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:3", "state": "idle", "sleeping": true})),
    });
    assert_eq!(
        apps(&out),
        vec![&done("chat.resume", "hub:3"), &App::Show("hub:3".into())]
    );
    let s = state_of(&out);
    assert_eq!(s["areaData"]["route"], "chat");
    assert_eq!(s["areaData"]["chat"], "hub:3");
    assert!(p.shell().history.is_empty());
    assert_eq!(p.shell().pick, None);
    // One the hub no longer has (deleted meanwhile, its NOT_FOUND by code): said so, not shown.
    let out = p.on_page(&area(json!({"op": "resume", "id": "hub:4"})));
    let c = calls(&out);
    let out = p.on_hub(HubIn::Refused {
        tag: c[0].tag.unwrap(),
        text: "no chat \"hub:4\"".into(),
        detail: json!({"code": "not_found"}),
    });
    assert_eq!(
        apps(&out),
        vec![&App::Called {
            method: "chat.resume",
            chat: "hub:4".into(),
            error: Some("o sohbet silinmiş.".into()),
        }]
    );
}

#[test]
fn the_historys_search_box_asks_the_hub_and_keeps_the_answer_for_what_it_holds() {
    let mut p = showing();
    let out = p.on_page(&area(json!({"op": "route", "route": "history"})));
    let c = calls(&out);
    p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!([closed()])),
    });
    // Each text the box holds asks chats.search (trimmed); only the answer for the last counts.
    let search = |p: &mut ShellPane, text: &str| {
        p.on_page(&area(json!({"op": "historySearch", "text": text})))
    };
    let out = search(&mut p, " merhaba ");
    let first = calls(&out);
    assert_eq!(
        (first[0].op, &first[0].args),
        ("chats.search", &json!({"text": "merhaba", "limit": 200}))
    );
    let out = search(&mut p, "merhabalar");
    let second = calls(&out);
    assert_eq!(second[0].args["text"], "merhabalar");
    let row = |key: &str, closed: bool, at: Value| json!({"chat": {"key": key}, "closed": closed, "match": at});
    let older = p.on_hub(HubIn::Reply {
        tag: first[0].tag.unwrap(),
        result: Ok(json!([row(
            "hub:3",
            true,
            json!({"where": "name", "snippet": "merhaba"})
        )])),
    });
    assert!(
        older.is_empty(),
        "an older text's answer is dropped: {older:?}"
    );
    let out = p.on_hub(HubIn::Reply {
        tag: second[0].tag.unwrap(),
        result: Ok(json!([
            row(
                "hub:3",
                true,
                json!({"where": "user", "item": "i1", "snippet": "…dedi merhabalar…"})
            ),
            // An open chat is not in the history.
            row(
                "hub:9",
                false,
                json!({"where": "agent", "snippet": "merhabalar"})
            ),
        ])),
    });
    assert_eq!(
        state_of(&out)["areaData"]["history"]["found"],
        json!({"text": "merhabalar", "rows": [{"id": "hub:3", "where": "user", "snippet": "…dedi merhabalar…"}]})
    );
    // The same text again asks nothing; the box cleared asks nothing and finds nothing.
    assert!(calls(&search(&mut p, "merhabalar ")).is_empty());
    let out = search(&mut p, "  ");
    assert!(calls(&out).is_empty());
    assert_eq!(state_of(&out)["areaData"]["history"]["found"], Value::Null);
}

#[test]
fn handing_a_chat_over_shows_it_and_asks_for_its_account_menu() {
    let answer = json!({"accounts": [
        {"id": "work", "signedIn": true},
        {"id": "home", "label": "Ev", "signedIn": true},
        {"id": "full", "signedIn": true, "limit": true, "resetsAt": 1_767_225_600_000i64},
        {"id": "out", "signedIn": false},
    ]});
    // "Devret" (or "Başka hesapla" on its row): the accounts are read again, then the page's
    // menu offers every account but the chat's own; one signed out or at its limit says why
    // and cannot be picked. The hub is asked for nothing else yet.
    let mut p = showing();
    let out = p.on_page(&area(
        json!({"op": "act", "act": "handover", "chat": "hub:3"}),
    ));
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "accounts.list"), "{out:?}");
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(answer.clone()),
    });
    assert!(calls(&out).is_empty() && apps(&out).is_empty(), "{out:?}");
    let menus: Vec<_> = posts(&out)
        .into_iter()
        .filter(|e| e.t == "shell.pageMsg")
        .collect();
    assert_eq!(menus.len(), 1, "{out:?}");
    let b = menus[0].b.clone().unwrap();
    assert_eq!(b["page"], "handover");
    assert_eq!(b["msg"]["chat"], "hub:3");
    let offered: Vec<(&str, &str, &Value, &Value)> = b["msg"]["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["id"].as_str().unwrap(),
                a["name"].as_str().unwrap(),
                &a["off"],
                &a["opens"],
            )
        })
        .collect();
    assert_eq!(
        offered,
        vec![
            ("home", "Ev", &Value::Null, &Value::Null),
            (
                "full",
                "full",
                &json!("limit"),
                &json!(1_767_225_600_000i64)
            ),
            ("out", "out", &json!("signedOut"), &Value::Null),
        ]
    );

    // Only an account the menu lets be picked is handed the chat.
    for not in ["work", "full", "out", "nobody"] {
        let out = p.on_page(&area(
            json!({"op": "handoverTo", "chat": "hub:3", "account": not}),
        ));
        assert!(out.is_empty(), "{not}: {out:?}");
    }
    // A chat the pane does not know (not listed, not in the history) is handed nowhere, and
    // no menu is made for it.
    let out = p.on_page(&area(
        json!({"op": "handoverTo", "chat": "hub:9", "account": "home"}),
    ));
    assert!(out.is_empty(), "{out:?}");
    let out = p.on_page(&area(
        json!({"op": "act", "act": "handover", "chat": "hub:9"}),
    ));
    assert!(out.is_empty(), "{out:?}");
    let out = p.on_page(&area(
        json!({"op": "handoverTo", "chat": "hub:3", "account": "home"}),
    ));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "chat.handover",
            &json!({"chat": "hub:3", "account": "home"})
        )
    );
    // Handed over: the new chat is shown.
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(
            json!({"chat": "hub:4", "nickname": "Chat 4", "state": "starting", "from": "hub:3"}),
        ),
    });
    assert_eq!(
        apps(&out),
        vec![&done("chat.handover", "hub:3"), &App::Show("hub:4".into())]
    );
    assert_eq!(state_of(&out)["areaData"]["route"], "chat");
    // A refusal is said; nothing else is shown.
    let out = p.on_page(&area(
        json!({"op": "handoverTo", "chat": "hub:3", "account": "home"}),
    ));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("BAD_ARGS".into()),
    });
    assert_eq!(
        apps(&out),
        vec![&App::Called {
            method: "chat.handover",
            chat: "hub:3".into(),
            error: Some("BAD_ARGS".into())
        }]
    );

    // A closed one (the history's "Başka hesapla devam et"): its own account is left out too,
    // and it is opened again before it is handed over.
    p.on_hub(HubIn::List(vec![]));
    let mut old = closed();
    old["key"] = json!("hub:9");
    old["account"] = json!("home");
    let tag = p
        .on_page(&area(json!({"op": "route", "route": "history"})))
        .iter()
        .find_map(|o| match o {
            Out::Hub(c) if c.op == "chats.history" => c.tag,
            _ => None,
        })
        .unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!([old])),
    });
    let out = p.on_page(&area(json!({"op": "resumeOther", "id": "hub:9"})));
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(answer),
    });
    let menu = page_msg(&out);
    let ids: Vec<&str> = menu["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["work", "full", "out"]);
    let out = p.on_page(&area(
        json!({"op": "handoverTo", "chat": "hub:9", "account": "work"}),
    ));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.resume", &json!({"chat": "hub:9"}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:9", "state": "idle"})),
    });
    assert_eq!(apps(&out), vec![&done("chat.resume", "hub:9")]);
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "chat.handover",
            &json!({"chat": "hub:9", "account": "work"})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:10", "from": "hub:9"})),
    });
    assert_eq!(
        apps(&out),
        vec![&done("chat.handover", "hub:9"), &App::Show("hub:10".into())]
    );
}

/// The hand-over menu asks how (v2's "Özetle" / "Dökümle"): it is told the chat's name (its
/// agent writes the summary) and whether it is at work (a summary is not written then); the way
/// picked goes to `chat.handover`, also for a closed chat opened again first.
#[test]
fn the_way_picked_in_the_handover_menu_goes_to_chat_handover() {
    let answer = json!({"accounts": [
        {"id": "work", "signedIn": true},
        {"id": "home", "signedIn": true},
    ]});
    let menu_of = |p: &mut ShellPane| {
        let out = p.on_page(&area(
            json!({"op": "act", "act": "handover", "chat": "hub:3"}),
        ));
        let out = p.on_hub(HubIn::Reply {
            tag: calls(&out)[0].tag.unwrap(),
            result: Ok(answer.clone()),
        });
        page_msg(&out)
    };
    // Running: at work.
    let mut p = showing();
    let menu = menu_of(&mut p);
    assert_eq!(
        (&menu["name"], &menu["busy"]),
        (&json!("Chat 3"), &json!(true))
    );
    // Idle with a message waiting: still at work.
    let mut c = summary();
    c["state"] = json!("idle");
    c["queued"] = json!(1);
    p.on_hub(HubIn::List(vec![c.clone()]));
    assert_eq!(menu_of(&mut p)["busy"], true);
    c["queued"] = json!(0);
    p.on_hub(HubIn::List(vec![c]));
    assert_eq!(menu_of(&mut p)["busy"], false);

    let out = p.on_page(&area(
        json!({"op": "handoverTo", "chat": "hub:3", "account": "home", "way": "summary"}),
    ));
    assert_eq!(
        (calls(&out)[0].op, &calls(&out)[0].args),
        (
            "chat.handover",
            &json!({"chat": "hub:3", "account": "home", "way": "summary"})
        )
    );
    let out = p.on_page(&area(
        json!({"op": "handoverTo", "chat": "hub:3", "account": "home", "way": "transcript"}),
    ));
    assert_eq!(
        calls(&out)[0].args,
        json!({"chat": "hub:3", "account": "home", "way": "transcript"})
    );

    // A closed chat: opened again, then handed over the way picked.
    p.on_hub(HubIn::List(vec![]));
    let tag = p
        .on_page(&area(json!({"op": "route", "route": "history"})))
        .iter()
        .find_map(|o| match o {
            Out::Hub(c) if c.op == "chats.history" => c.tag,
            _ => None,
        })
        .unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!([closed()])),
    });
    let out = p.on_page(&area(
        json!({"op": "handoverTo", "chat": "hub:3", "account": "home", "way": "summary"}),
    ));
    assert_eq!(calls(&out)[0].op, "chat.resume");
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:3", "state": "idle"})),
    });
    assert_eq!(
        (calls(&out)[0].op, &calls(&out)[0].args),
        (
            "chat.handover",
            &json!({"chat": "hub:3", "account": "home", "way": "summary"})
        )
    );
}

#[test]
fn resuming_an_open_chat_shows_it_without_the_hub() {
    let mut p = showing();
    p.route(Route::History);
    let out = p.resume("hub:3");
    assert!(calls(&out).is_empty());
    assert_eq!(apps(&out), vec![&App::Show("hub:3".into())]);
    assert_eq!(state_of(&out)["areaData"]["route"], "chat");
}

/// Two chats that leave one after the other, the hub's new list not yet come: the second's
/// place goes to one still open, never to the first (deleted or closed a moment before: its
/// island would be made again). With none left, nothing is shown.
#[test]
fn a_chat_that_left_before_the_new_list_does_not_take_the_place_of_another() {
    let answer = |p: &mut ShellPane, out: Vec<Out>, result: Value| {
        let tag = calls(&out)[0].tag.unwrap();
        p.on_hub(HubIn::Reply {
            tag,
            result: Ok(result),
        })
    };
    // Deleted: hub:4 (not shown, the newest), then hub:3 (shown).
    let mut p = showing_of_three();
    let out = p.forget("hub:4");
    let out = answer(&mut p, out, json!({"chat": "hub:4"}));
    assert_eq!(apps(&out), vec![&done("chat.forget", "hub:4")]);
    let rows = state_of(&out)["chats"].clone();
    assert!(rows.to_string().contains("hub:5"), "{rows}");
    assert!(
        !rows.to_string().contains("hub:4"),
        "the deleted row is gone at once: {rows}"
    );
    let out = p.forget("hub:3");
    let out = answer(&mut p, out, json!({"chat": "hub:3"}));
    assert_eq!(
        apps(&out),
        vec![&done("chat.forget", "hub:3"), &App::Show("hub:5".into())]
    );

    // Closed, the same.
    let mut p = showing_of_three();
    let out = p.close("hub:4", true);
    let out = answer(&mut p, out, json!({"chat": "hub:4", "closed": true}));
    assert_eq!(apps(&out), vec![&done("chat.close", "hub:4")]);
    let out = p.close("hub:3", true);
    let out = answer(&mut p, out, json!({"chat": "hub:3", "closed": true}));
    assert_eq!(
        apps(&out),
        vec![&done("chat.close", "hub:3"), &App::Show("hub:5".into())]
    );

    // All of them: the last one's island goes, none comes back.
    let mut p = showing_of_three();
    for chat in ["hub:4", "hub:5"] {
        let out = p.forget(chat);
        answer(&mut p, out, json!({ "chat": chat }));
    }
    let out = p.forget("hub:3");
    let out = answer(&mut p, out, json!({"chat": "hub:3"}));
    assert_eq!(
        apps(&out),
        vec![&done("chat.forget", "hub:3"), &App::Hide("hub:3".into())]
    );
}

#[test]
fn a_deleted_chat_leaves_the_history_and_its_island() {
    let mut p = showing();
    p.route(Route::History);
    // accounts.list is 1, limits.list ("Yazı boyutu") 2, chats.history 3, usage.history 4.
    let tag = 5;
    p.on_hub(HubIn::Reply {
        tag: 3,
        result: Ok(json!([closed()])),
    });
    p.on_page(&area(json!({"op": "historyPick", "id": "hub:3"})));

    let out = p.forget("hub:3");
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args, c[0].tag),
        ("chat.forget", &json!({"chat": "hub:3"}), Some(tag))
    );
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:3"})),
    });
    assert_eq!(
        apps(&out),
        vec![&done("chat.forget", "hub:3"), &App::Hide("hub:3".into())]
    );
    let h = state_of(&out)["areaData"]["history"].clone();
    assert_eq!(h["chats"], json!([]));
    assert!(h["pick"].is_null());

    // One not shown: the page is redrawn all the same.
    let mut p = showing();
    p.show("hub:9");
    let out = p.forget("hub:3");
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:3"})),
    });
    assert_eq!(apps(&out), vec![&done("chat.forget", "hub:3")]);
    state_of(&out);
}

#[test]
fn a_mark_on_a_row_goes_to_the_hub_and_is_drawn() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "flag", "chat": "hub:3", "flag": "starred", "on": true})),
        Ask::Flag {
            chat: "hub:3".into(),
            flag: Flag::Starred,
            on: true
        }
    );
    assert_eq!(
        a(json!({"op": "flag", "chat": "hub:3", "flag": "pinned", "on": true})),
        Ask::Nothing
    );
    assert_eq!(
        a(json!({"op": "flag", "chat": "hub:3", "flag": "important"})),
        Ask::Nothing
    );

    let mut p = showing();
    let out = p.on_page(&area(
        json!({"op": "flag", "chat": "hub:3", "flag": "important", "on": true}),
    ));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "chat.flag",
            &json!({"chat": "hub:3", "flag": "important", "on": true})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:3", "flag": "important", "on": true})),
    });
    let row = state_of(&out)["chats"][0].clone();
    assert_eq!(
        (row["important"].clone(), row["starred"].clone()),
        (json!(true), json!(false))
    );

    let out = p.flag("hub:3", Flag::Starred, true);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Err("NOT_FOUND".into()),
    });
    assert!(matches!(
        apps(&out)[..],
        [App::Called {
            method: "chat.flag",
            error: Some(_),
            ..
        }]
    ));
}

#[test]
fn the_host_row_menus_names_and_a_rows_continue_are_carried_out() {
    let a = |m: Value| ask(&area_msg(m));
    // assets/shell/rowmenu.js names the chat (the hub keeps nicknames unique).
    assert_eq!(
        a(json!({"op": "rename", "name": "Chat 3", "nickname": "Bea"})),
        Ask::Rename {
            chat: "Chat 3".into(),
            nickname: "Bea".into()
        }
    );
    assert_eq!(
        a(json!({"op": "forget", "name": "Chat 3"})),
        Ask::Forget("Chat 3".into())
    );
    assert_eq!(
        a(json!({"op": "act", "act": "continue", "chat": "hub:3"})),
        Ask::Continue("hub:3".into())
    );
    assert_eq!(
        a(json!({"op": "act", "act": "stop", "chat": "hub:3"})),
        Ask::Stop("hub:3".into())
    );
    assert_eq!(
        a(json!({"op": "act", "act": "handover", "chat": "hub:3"})),
        Ask::Handover("hub:3".into())
    );
    assert_eq!(
        a(json!({"op": "resumeOther", "id": "hub:3"})),
        Ask::Handover("hub:3".into())
    );
    assert_eq!(a(json!({"op": "act", "act": "handover"})), Ask::Nothing);
    assert_eq!(
        a(json!({"op": "handoverTo", "chat": "hub:3", "account": "home"})),
        Ask::HandoverTo {
            chat: "hub:3".into(),
            account: "home".into(),
            way: None,
        }
    );
    for (way, read) in [
        ("summary", Some("summary")),
        ("transcript", Some("transcript")),
        ("other", None),
    ] {
        assert_eq!(
            a(json!({"op": "handoverTo", "chat": "hub:3", "account": "home", "way": way})),
            Ask::HandoverTo {
                chat: "hub:3".into(),
                account: "home".into(),
                way: read.map(String::from),
            },
            "{way}"
        );
    }
    assert_eq!(
        a(json!({"op": "handoverTo", "chat": "hub:3"})),
        Ask::Nothing
    );

    // A name is sent as its key; one not known as it is (the hub takes nicknames too).
    let mut p = showing();
    let out = p.on_page(&area(
        json!({"op": "rename", "name": "Chat 3", "nickname": "Bea"}),
    ));
    assert_eq!(
        calls(&out)[0].args,
        json!({"chat": "hub:3", "nickname": "Bea"})
    );
    let out = p.on_page(&area(json!({"op": "forget", "name": "Old one"})));
    assert_eq!(calls(&out)[0].args, json!({"chat": "Old one"}));
    let tag = calls(&out)[0].tag.unwrap();
    // Answered with its key: the window is told that one.
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"chat": "hub:7"})),
    });
    assert_eq!(apps(&out), vec![&done("chat.forget", "hub:7")]);

    // "Devam et": the message v2's host sent, answered.
    let out = p.on_page(&area(
        json!({"op": "act", "act": "continue", "chat": "hub:3"}),
    ));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.send", &json!({"chat": "hub:3", "text": "Devam et"}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:3", "status": "queued"})),
    });
    assert_eq!(apps(&out), vec![&done("chat.send", "hub:3")]);
    let out = p.go_on("hub:3");
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Err("FAILED: has failed".into()),
    });
    assert!(matches!(
        apps(&out)[..],
        [App::Called {
            method: "chat.send",
            error: Some(_),
            ..
        }]
    ));

    // The head's "Durdur": the chat's turn stopped.
    let out = p.on_page(&area(json!({"op": "act", "act": "stop", "chat": "hub:3"})));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.stop", &json!({"chat": "hub:3"}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:3"})),
    });
    assert_eq!(apps(&out), vec![&done("chat.stop", "hub:3")]);
}

#[test]
fn a_signed_out_account_is_offered_its_sign_in_and_read_again_after_it() {
    // faustiand's accounts.list (#264): `signedIn: false` when the account's folder has none.
    let list = json!({"accounts": [
        {"id": "claude", "label": "claude", "tool": "claude", "toolName": "Claude Code", "signedIn": false,
         "signIn": {"command": "CLAUDE_CONFIG_DIR='/r/accounts/claude' claude", "then": "/login"}}
    ]});
    let a = Account::list(&list);
    assert_eq!(
        (a[0].tool.as_deref(), a[0].signed_in),
        (Some("claude"), Some(false))
    );

    let mut p = ShellPane::new("/w", "/v2/tools/");
    let tag = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    let s = state_of(&p.on_hub(HubIn::Reply {
        tag,
        result: Ok(list.clone()),
    }));
    assert_eq!(s["accounts"][0]["signedIn"], false);
    assert_eq!(s["accounts"][0]["tool"], "claude");

    // The dialog: read as signed out (v2 offers "Giriş yap"), and the accounts asked again.
    let out = p.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let acc = &page_msg(&out)["msg"]["data"]["accounts"][0];
    assert_eq!(
        (acc["signedIn"].clone(), acc["read"].clone()),
        (json!(false), json!(true))
    );
    let c = calls(&out);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].op, "accounts.list");

    // "Giriş yap": the dialog is told how (the hub's command, to copy); the window is told.
    let out = p.on_page(&area(json!({"op": "newSignIn", "account": "claude"})));
    assert_eq!(apps(&out), vec![&App::SignIn("claude".into())]);

    assert!(calls(&out).is_empty());
    let m = page_msg(&out)["msg"].clone();
    assert_eq!(
        (m["op"].clone(), m["ok"].clone()),
        (json!("newDone"), json!(false))
    );
    let said = m["error"].as_str().unwrap_or("");
    assert!(
        said.contains("CLAUDE_CONFIG_DIR='/r/accounts/claude' claude"),
        "{said}"
    );
    assert!(said.contains("/login"), "{said}");

    // A container's shell (xssa3k): the window is told, as the user when given; no container,
    // nothing. The hub checks the names.
    let docker = p.on_page(&area(
        json!({"op": "dockerShell", "container": "shop-db-1"}),
    ));
    assert_eq!(
        apps(&docker),
        vec![&App::DockerShell {
            container: "shop-db-1".into(),
            user: None
        }]
    );
    assert!(calls(&docker).is_empty());
    let docker = p.on_page(&area(
        json!({"op": "dockerShell", "container": "shop-db-1", "user": "node:node"}),
    ));
    assert_eq!(
        apps(&docker),
        vec![&App::DockerShell {
            container: "shop-db-1".into(),
            user: Some("node:node".into())
        }]
    );
    for bare in [
        json!({"op": "dockerShell"}),
        json!({"op": "dockerShell", "container": " "}),
    ] {
        assert!(p.on_page(&area(bare)).is_empty());
    }

    // Signed in meanwhile: the window says so, the dialog gets the accounts again.
    let out = p.read_accounts();
    let tag = calls(&out)[0].tag.unwrap();
    let mut now = list.clone();
    now["accounts"][0]["signedIn"] = json!(true);
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(now),
    });
    assert_eq!(state_of(&out)["accounts"][0]["signedIn"], true);
    let m = page_msg(&out)["msg"].clone();
    assert_eq!(m["op"], "newAccounts");
    assert_eq!(m["accounts"][0]["signedIn"], true);
    assert!(m["best"].is_null());

    // The dialog closed: the accounts read again go to the page's state only, not to a
    // dialog no longer there (v2: nothing is sent once it closed).
    assert!(p.on_page(&area(json!({"op": "newClosed"}))).is_empty());
    for out in [
        p.read_accounts(),
        p.on_page(&area(json!({"op": "newSetupCheck"}))),
    ] {
        let tag = calls(&out)[0].tag.unwrap();
        let out = p.on_hub(HubIn::Reply {
            tag,
            result: Ok(list.clone()),
        });
        assert_eq!(state_of(&out)["accounts"][0]["signedIn"], false);
        let said = serde_json::to_string(&posts(&out)).unwrap();
        assert!(!said.contains("newAccounts"), "{said}");
    }
}

/// No e-mail goes to the page (v2's rule): not a row's own field, nor a sign-in the agent says
/// by its address; a sign-in said by a plan's name still is.
#[test]
fn no_e_mail_goes_to_the_page() {
    let list = json!({"accounts": [
        {"id": "mail", "signedIn": true, "email": "someone@example.com",
            "auth": {"kind": "account", "label": "someone@example.com", "email": "someone@example.com"}},
        {"id": "plan", "signedIn": true, "auth": {"kind": "account", "label": "Claude Max"}},
    ]});
    let mut p = ShellPane::new("/w", "/v2/tools/");
    let tag = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(list.clone()),
    });
    let mut said = serde_json::to_string(&state_of(&out)).unwrap();
    // The dialog's cards and the accounts view's too.
    let out = p.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    said += &serde_json::to_string(&posts(&out)).unwrap();
    let out = p.on_page(&area(json!({"op": "route", "route": "accounts"})));
    said += &serde_json::to_string(&posts(&out)).unwrap();
    assert!(
        said.contains("Claude Max"),
        "the dialog's card says the plan"
    );
    assert!(!said.contains('@'), "{said}");
}

/// The history says its spending as money when a turn said a cost (v2's `money`), each day's
/// bar by account in it; with no cost, in tokens.
#[test]
fn the_history_says_its_spending_as_money_when_a_turn_said_its_cost() {
    use fa_shell_pane::state::usage_figures;
    let log = |cost: f64| {
        json!({"total": {"turns": 2, "cost": cost, "tokens": 1500, "chats": 1},
            "accounts": [{"id": "work", "name": "İş"}],
            "days": [{"day": "2026-01-02", "accounts": [{"account": "work", "cost": cost, "tokens": 1500}]}]})
    };
    let f = usage_figures(&log(0.75)).unwrap();
    assert_eq!(
        (&f["money"], &f["total"], &f["tokens"]),
        (&json!(true), &json!(0.75), &json!(1500))
    );
    assert_eq!(f["bars"][0]["byAccount"]["work"], 0.75);
    assert_eq!(f["legend"][0]["name"], "İş");
    let f = usage_figures(&log(0.0)).unwrap();
    assert_eq!((&f["money"], &f["total"]), (&json!(false), &json!(1500.0)));
    assert_eq!(f["bars"][0]["byAccount"]["work"], 1500.0);
    // No turn in the period: no figures.
    assert!(usage_figures(&json!({"total": {"turns": 0}})).is_none());
}

#[test]
fn the_sign_in_command_says_the_home_folder_as_home_and_still_runs() {
    use fa_shell_pane::state::from_home;
    // A made-up home: no real path in the test.
    let home = "/home/u";
    assert_eq!(
        from_home(
            "CLAUDE_CONFIG_DIR='/home/u/.faustian-preview/accounts/claude' claude",
            home
        ),
        r#"CLAUDE_CONFIG_DIR="$HOME/.faustian-preview/accounts/claude" claude"#
    );
    assert_eq!(
        from_home("CLAUDE_CONFIG_DIR='/home/u/' claude", "/home/u/"),
        r#"CLAUDE_CONFIG_DIR="$HOME/" claude"#
    );
    // The hub's quoted quote, and what double quotes would expand, escaped.
    assert_eq!(
        from_home(
            r"CLAUDE_CONFIG_DIR='/home/u/it'\''s $x `y` \z' claude",
            home
        ),
        r#"CLAUDE_CONFIG_DIR="$HOME/it's \$x \`y\` \\z" claude"#
    );
    // PowerShell: $HOME is its own too; the folder's case does not count there.
    assert_eq!(
        from_home(
            r"$env:CLAUDE_CONFIG_DIR='C:\Users\U\.f\accounts\it''s $a'; claude",
            r"c:\users\u"
        ),
        r#"$env:CLAUDE_CONFIG_DIR="$HOME\.f\accounts\it's `$a"; claude"#
    );
    // Every tool's: its own variable and its sign-in, with its words.
    assert_eq!(
        from_home(
            "CODEX_HOME='/home/u/.faustian/accounts/codex-work' codex login --device-auth",
            home
        ),
        r#"CODEX_HOME="$HOME/.faustian/accounts/codex-work" codex login --device-auth"#
    );
    assert_eq!(
        from_home(
            r"$env:XDG_DATA_HOME='C:\Users\U\.f\accounts\ds'; opencode auth login --provider deepseek",
            r"C:\Users\U"
        ),
        r#"$env:XDG_DATA_HOME="$HOME\.f\accounts\ds"; opencode auth login --provider deepseek"#
    );
    // Outside the home, a look-alike folder, another shape, no home: left as it is.
    for c in [
        "CLAUDE_CONFIG_DIR='/srv/accounts/claude' claude",
        "CLAUDE_CONFIG_DIR='/home/user2/accounts/claude' claude",
        "CLAUDE_CONFIG_DIR='/Home/U/accounts/claude' claude",
        "claude --config /home/u/x",
        "agy acp --login",
        "lower_case='/home/u/x' codex login",
        "CODEX_HOME='/home/u/x' codex 'login'",
        "CODEX_HOME='/home/u/x'",
    ] {
        assert_eq!(from_home(c, home), c);
    }
    assert_eq!(
        from_home("CLAUDE_CONFIG_DIR='/home/u/x' claude", ""),
        "CLAUDE_CONFIG_DIR='/home/u/x' claude"
    );

    // The dialog's line says $HOME, never the folder itself.
    let list = json!({"accounts": [{"id": "claude", "label": "claude", "tool": "claude",
        "signedIn": false, "signIn": {"command": "CLAUDE_CONFIG_DIR='/home/u/.fp/accounts/claude' claude", "then": "/login"}}]});
    let mut p = ShellPane::new("/w", "/v2/tools/").with_home(Some(home.into()));
    let tag = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(list),
    });
    let out = p.on_page(&area(json!({"op": "newSignIn", "account": "claude"})));
    let said = page_msg(&out)["msg"]["error"]
        .as_str()
        .unwrap_or("")
        .to_string();
    assert!(
        said.ends_with("\nCLAUDE_CONFIG_DIR=\"$HOME/.fp/accounts/claude\" claude"),
        "{said}"
    );
    assert!(!said.contains("/home/u"), "{said}");
}

#[test]
fn a_picked_closed_chat_shows_its_first_message_and_its_model() {
    let mut c = summary();
    c["state"] = json!("idle");
    c["outcome"] = json!("done");
    c["title"] = json!("Fix the login page");
    c["options"] = json!([
        {"id": "mode", "category": "mode", "current": "default", "currentName": "Default"},
        {"id": "model", "category": "model", "current": "opus", "currentName": "Opus 4.5"}
    ]);
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.start();
    p.on_page_ready();
    let out = p.on_page(&area(json!({"op": "route", "route": "history"})));
    let tag = calls(&out)[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!([c.clone()])),
    });
    let pick = |p: &mut ShellPane| {
        state_of(&p.on_page(&area(json!({"op": "historyPick", "id": "hub:3"}))))["areaData"]
            ["history"]["pick"]
            .clone()
    };
    let h = pick(&mut p);
    assert_eq!(h["title"], "Fix the login page");
    assert_eq!(
        h["first"], "Fix the login page",
        "the title, its first line"
    );
    assert_eq!(h["models"], json!(["Opus 4.5"]));

    // The hub's whole first message when it gives one; "Default (recommended)" names no model.
    c["first"] = json!("Fix the login page\nIt fails on Safari.");
    c["options"][1]["currentName"] = json!("Default (recommended)");
    let out = p.on_page(&area(json!({"op": "route", "route": "history"})));
    let tag = calls(&out)[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!([c])),
    });
    let h = pick(&mut p);
    assert_eq!(h["first"], "Fix the login page\nIt fails on Safari.");
    assert_eq!(h["models"], json!([]));
}

#[test]
fn a_folder_picked_in_the_dialog_is_listed_first_and_the_agent_starts_there() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    pane.on_page_ready();
    pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    // "Klasör seç…" (or ⌘O): the window's picker, nothing else.
    let out = pane.on_page(&area(json!({"op": "newFolder"})));
    assert_eq!(apps(&out), vec![&App::PickFolder]);
    assert!(calls(&out).is_empty() && posts(&out).is_empty());
    // Given up: nothing changes.
    assert!(pane.folder_picked(None).is_empty());
    assert!(pane.folder_picked(Some("  ".into())).is_empty());

    // Picked: the open dialog gets it as v2's `newPlace` (it lists it first and picks it).
    // Whether it is a git folder is not known: no branch, so no new worktree offered.
    let out = pane.folder_picked(Some("/w/other".into()));
    let m = page_msg(&out);
    assert_eq!(m["msg"]["op"], "newPlace");
    assert_eq!(
        m["msg"]["place"],
        json!({"path": "/w/other", "name": "other", "shown": "/w/other", "branch": null, "agents": 0})
    );
    // The page then starts with it as `cwd`: the agent works there.
    let out = pane.on_page(&area(
        json!({"op": "newStart", "account": "work", "task": "do it", "cwd": "/w/other"}),
    ));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, c[0].args["folder"].clone()),
        ("agent.start", json!("/w/other"))
    );

    // The next dialog lists the picked folders, newest first, before the app's.
    pane.folder_picked(Some("/w/third".into()));
    pane.folder_picked(Some("/w/other".into()));
    let out = pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let places: Vec<String> = page_msg(&out)["msg"]["data"]["places"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["path"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(places, ["/w/other", "/w/third", "/w/app"]);
    // The app's own folder picked again is not listed twice.
    pane.folder_picked(Some("/w/app".into()));
    let out = pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let n = page_msg(&out)["msg"]["data"]["places"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(n, 3);
}

/// An image pasted or dropped in the new agent dialog (attach.begin, attach.chunk, attach.end)
/// becomes one of v2's dialog files (`newFiles`, its path the token), and the token in
/// `newStart {files}` takes the image to the hub with `agent.start`. A start that fails keeps the
/// image for "Başlat" again; one that starts takes it; a dialog opened anew has none.
#[test]
fn an_image_put_in_the_new_agent_dialog_goes_with_the_first_message() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    pane.on_page_ready();
    pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let ask = |id: u32, t: &str, b: Value| Envelope::request(t, id, Some(b));
    let hand_over = |pane: &mut ShellPane, name: &str| {
        let out = pane.on_page(&ask(
            1,
            "attach.begin",
            json!({"name": name, "mime": "image/png", "size": 4}),
        ));
        let r = posts(&out)[0].clone();
        assert_eq!((r.re, r.ok), (Some(1), Some(true)), "{r:?}");
        let token = r.b.unwrap()["token"].as_str().unwrap().to_string();
        let out = pane.on_page(&ask(
            2,
            "attach.chunk",
            json!({"token": token, "seq": 0, "data": "AQIDBA=="}),
        ));
        assert_eq!(posts(&out)[0].ok, Some(true));
        let out = pane.on_page(&ask(3, "attach.end", json!({"token": token})));
        let p = posts(&out);
        assert_eq!(
            (p.len(), p[0].re, p[0].ok),
            (2, Some(3), Some(true)),
            "{p:?}"
        );
        // v2 is given it as a file of the dialog.
        assert_eq!(
            p[1].b.as_ref().unwrap()["msg"],
            json!({"type": "areaMsg", "area": AREA,
                   "msg": {"op": "newFiles", "files": [{"name": name, "path": token}]}})
        );
        token
    };
    let token = hand_over(&mut pane, "shot.png");
    let image = json!([{"name": "shot.png", "mimeType": "image/png", "data": "AQIDBA=="}]);

    let start =
        area(json!({"op": "newStart", "account": "work", "task": "look", "files": [token]}));
    let c = pane.on_page(&start);
    let c = calls(&c);
    assert_eq!(c[0].op, "agent.start");
    assert_eq!(c[0].args["attachments"], image);
    // Refused: the image is still there for the next "Başlat".
    pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Err("no".into()),
    });
    let c = pane.on_page(&start);
    let c = calls(&c);
    assert_eq!(c[0].args["attachments"], image);
    // Started: it went.
    pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:7", "state": "starting"})),
    });
    let c = pane.on_page(&start);
    let c = calls(&c);
    assert!(c[0].args.get("attachments").is_none());
    pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:8", "state": "starting"})),
    });

    // A dialog opened anew starts with no images.
    let token = hand_over(&mut pane, "two.png");
    pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let start = area(json!({"op": "newStart", "account": "work", "files": [token]}));
    let c = pane.on_page(&start);
    let c = calls(&c);
    assert!(c[0].args.get("attachments").is_none(), "{:?}", c[0].args);
}

/// An image in the new agent dialog taken off before it went (`attach.cancel`) does not go.
#[test]
fn an_image_cancelled_in_the_new_agent_dialog_does_not_go() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    pane.on_page_ready();
    pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let ask = |id: u32, t: &str, b: Value| Envelope::request(t, id, Some(b));
    let out = pane.on_page(&ask(
        1,
        "attach.begin",
        json!({"name": "a.png", "mime": "image/png", "size": 3}),
    ));
    let token = posts(&out)[0].b.clone().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();
    pane.on_page(&ask(
        2,
        "attach.chunk",
        json!({"token": token, "seq": 0, "data": "AQID"}),
    ));
    pane.on_page(&ask(3, "attach.end", json!({"token": token})));
    let cancel = Envelope::event("attach.cancel", Some(json!({"token": token})));
    // The shell page may send it (its kind's areas have "attach").
    assert!(fa_island_proto::check_page("shell", false, &cancel).is_ok());
    assert!(pane.on_page(&cancel).is_empty());
    let start = area(json!({"op": "newStart", "account": "work", "task": "t", "files": [token]}));
    let out = pane.on_page(&start);
    let c = calls(&out);
    assert!(c[0].args.get("attachments").is_none(), "{:?}", c[0].args);
}

#[test]
fn the_sign_in_text_has_the_hubs_command_on_its_own_and_makes_none_up() {
    use fa_shell_pane::state::sign_in_text;
    let t = sign_in_text(Some(
        &json!({"command": "CLAUDE_CONFIG_DIR='/r/a' claude", "then": "/login"}),
    ));
    assert!(
        t.ends_with("\nCLAUDE_CONFIG_DIR='/r/a' claude"),
        "the command last, on its own line: {t}"
    );
    assert!(t.contains("/login yaz"), "{t}");
    // No `then` (Claude opens its sign-in by itself): nothing said to type.
    let t = sign_in_text(Some(&json!({"command": "CLAUDE_CONFIG_DIR='/r/a' claude"})));
    assert!(
        t.ends_with("\nCLAUDE_CONFIG_DIR='/r/a' claude") && !t.contains("/login"),
        "{t}"
    );
    assert!(
        t.contains("Claude giriş ekranını açar. Girişi tamamlayınca kutuyu yeniden aç:"),
        "{t}"
    );
    for none in [None, Some(json!({})), Some(json!({"command": " "}))] {
        let t = sign_in_text(none.as_ref());
        assert!(
            !t.contains("CLAUDE_CONFIG_DIR") && t.contains("oturumu kapalı"),
            "{t}"
        );
    }
}

#[test]
fn the_dialogs_earlier_chats_are_this_accounts_in_this_folder_and_one_picked_is_opened_again() {
    let mut p = ShellPane::new("/w/app", "/v2/tools/");
    p.on_page_ready();
    let ask_earlier = area(json!({"op": "newEarlier", "account": "work", "cwd": "/w"}));
    assert_eq!(
        ask(
            &json!({"type": "areaMsg", "area": AREA, "msg": {"op": "newEarlier", "account": "work"}})
        ),
        Ask::Earlier {
            account: "work".into(),
            cwd: String::new()
        }
    );
    let out = p.on_page(&ask_earlier);
    let c = calls(&out);
    assert_eq!((c[0].op, &c[0].args), ("chats.history", &json!({})));
    let row = |key: &str, account: &str, folder: &str, title: &str| {
        let mut c = closed();
        c["key"] = json!(key);
        c["account"] = json!(account);
        c["folder"] = json!(folder);
        c["title"] = json!(title);
        c
    };
    let history = json!([
        row("hub:1", "work", "/w", "Fix the build"),
        row("hub:2", "home", "/w", "Another account"),
        row("hub:4", "work", "/elsewhere", "Another folder"),
        row("hub:5", "work", "/w", ""),
    ]);
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(history.clone()),
    });
    let m = page_msg(&out);
    assert_eq!(m["type"], "areaMsg");
    assert_eq!(
        m["msg"],
        json!({"op": "newEarlier", "account": "work", "cwd": "/w", "list": [
            {"id": "hub:1", "title": "Fix the build", "at": 1_700_000_000_000u64},
            {"id": "hub:5", "title": "Henüz mesaj yok", "at": 1_700_000_000_000u64}]})
    );
    // No folder: the dialog's own (the app's folder); a failed history: an empty menu.
    let out = p.on_page(&area(json!({"op": "newEarlier", "account": "work"})));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!([row("hub:6", "work", "/w/app", "Here")])),
    });
    assert_eq!(page_msg(&out)["msg"]["list"][0]["id"], "hub:6");
    let out = p.on_page(&ask_earlier);
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("down".into()),
    });
    assert_eq!(page_msg(&out)["msg"]["list"], json!([]));

    // Started with "hub:1" picked: it opens again (no new agent), the dialog closes, it is
    // shown and the task goes to it.
    let out = p.on_page(&area(
        json!({"op": "newStart", "account": "work", "cwd": "/w",
        "task": "go on with it", "resume": "hub:1"}),
    ));
    let c = calls(&out);
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.resume", &json!({"chat": "hub:1"}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:1"})),
    });
    let closed_msg: Vec<_> = posts(&out)
        .into_iter()
        .filter(|e| e.t == "shell.pageMsg")
        .collect();
    assert_eq!(
        closed_msg[0].b.as_ref().unwrap()["msg"]["msg"]["op"],
        "newDone"
    );
    assert_eq!(closed_msg[0].b.as_ref().unwrap()["msg"]["msg"]["ok"], true);
    assert_eq!(state_of(&out)["areaData"]["chat"], "hub:1");
    let a = apps(&out);
    assert_eq!(a[0], &done("chat.resume", "hub:1"));
    assert_eq!(a[1], &App::Show("hub:1".into()));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "chat.send",
            &json!({"chat": "hub:1", "text": "go on with it"})
        )
    );

    // One that cannot be opened again: the dialog says why and stays.
    let out = p.on_page(&area(
        json!({"op": "newStart", "account": "work", "resume": "hub:9"}),
    ));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("no such chat".into()),
    });
    let m = page_msg(&out);
    assert_eq!(
        (&m["msg"]["ok"], &m["msg"]["error"]),
        (&json!(false), &json!("no such chat"))
    );
    assert!(!apps(&out).iter().any(|a| matches!(a, App::Show(_))));

    // An open chat picked: shown at once, no hub call but the task.
    p.on_hub(HubIn::List(vec![summary()]));
    let out = p.on_page(&area(
        json!({"op": "newStart", "account": "work", "resume": "hub:3"}),
    ));
    assert!(calls(&out).is_empty());
    assert!(apps(&out).contains(&&App::Show("hub:3".into())));
}

#[test]
fn a_chat_waiting_on_a_permission_says_so_and_its_running_subagents_are_counted() {
    use fa_shell_pane::state::PERMISSION_WAITS;
    let mut c = summary();
    assert_eq!(chat_row(&c)["ask"], Value::Null);
    assert_eq!(chat_row(&c)["subagents"], 0);
    c["subagents"] = json!(2);
    assert_eq!(chat_row(&c)["subagents"], 2);
    // Waiting on a question: v2's row draws "İzin: …" with the waiting mark.
    c["state"] = json!("permission");
    c["waitingPermission"] = json!(true);
    c["outcome"] = json!("waiting");
    let ask = &chat_row(&c)["ask"];
    assert_eq!(ask["title"], PERMISSION_WAITS);
    assert_eq!(ask["detail"], "");
    // Any one of the hub's three ways of saying it is enough.
    for (k, v) in [
        ("waitingPermission", json!(true)),
        ("state", json!("permission")),
        ("outcome", json!("waiting")),
    ] {
        let mut one = summary();
        one[k] = v;
        assert!(chat_row(&one)["ask"].is_object(), "{k}");
    }
    // The question's title, once the hub gives it.
    c["permission"] = json!({"title": "touch a file", "item": "i7"});
    let ask = &chat_row(&c)["ask"];
    assert_eq!(
        (&ask["title"], &ask["item"]),
        (&json!("touch a file"), &json!("i7"))
    );
}

#[test]
fn the_states_account_rows_say_how_to_sign_in_with_home_as_home() {
    // The app's own first screen (no chat, no account signed in) shows the command; it reads it
    // from the state's account rows.
    let list = json!({"accounts": [
        {"id": "claude", "label": "claude", "tool": "claude", "signedIn": false,
         "signIn": {"command": "CLAUDE_CONFIG_DIR='/home/u/.fp/accounts/claude' claude", "then": "/login"}},
        {"id": "work", "label": "work", "tool": "claude", "signedIn": true}]});
    let mut p = ShellPane::new("/w", "/v2/tools/").with_home(Some("/home/u".into()));
    let tag = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(list.clone()),
    });
    let accounts = state_of(&out)["accounts"].clone();
    assert_eq!(
        accounts[0]["signIn"],
        json!({"command": "CLAUDE_CONFIG_DIR=\"$HOME/.fp/accounts/claude\" claude", "then": "/login"})
    );
    assert_eq!(accounts[0]["signedIn"], false);
    assert_eq!(accounts[1]["signIn"], Value::Null);
    assert!(!accounts.to_string().contains("/home/u"), "{accounts}");

    // No home known: the hub's command as it is; no accounts at all: `claude`, with none.
    let mut p = ShellPane::new("/w", "/v2/tools/");
    let tag = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(list),
    });
    assert_eq!(
        state_of(&out)["accounts"][0]["signIn"]["command"],
        "CLAUDE_CONFIG_DIR='/home/u/.fp/accounts/claude' claude"
    );
    let s = Shell::default().state();
    assert_eq!(s["accounts"][0]["id"], "claude");
    assert_eq!(s["accounts"][0]["signIn"], Value::Null);
}

#[test]
fn the_dialog_card_says_how_its_agents_last_said_the_account_is_signed_in() {
    // `auth {kind, label}` (faustiand #587) where the hub has no `plan`: the sign-in's own
    // words, "API anahtarı" for a key, nothing while it is not signed in (the card says that).
    let list = json!({"accounts": [
        {"id": "max", "signedIn": true, "auth": {"kind": "account", "label": "Claude Max"}},
        {"id": "key", "signedIn": true, "auth": {"kind": "api_key", "label": "Anthropic API key"}},
        {"id": "gw", "signedIn": true, "auth": {"kind": "gateway", "label": "Bedrock"}},
        {"id": "out", "signedIn": false, "auth": {"kind": "none", "label": "Not logged in"}},
        {"id": "plan", "signedIn": true, "plan": "Claude Pro",
            "auth": {"kind": "account", "label": "Claude Max"}},
        {"id": "unsaid", "signedIn": true},
    ]});
    let shell = Shell {
        accounts: Account::list(&list),
        ..Shell::default()
    };
    let plans: Vec<_> = shell
        .dialog_accounts()
        .iter()
        .map(|a| (a["id"].as_str().unwrap().to_string(), a["plan"].clone()))
        .collect();
    let want = |id: &str, plan: &str| (id.to_string(), json!(plan));
    assert_eq!(
        plans,
        vec![
            want("max", "Claude Max"),
            want("key", "API anahtarı"),
            want("gw", "Bedrock"),
            want("out", ""),
            // The hub's own plan comes first.
            want("plan", "Claude Pro"),
            want("unsaid", ""),
        ]
    );
}

#[test]
fn the_dialog_offers_the_models_and_levels_its_agents_had_and_starts_on_the_picked_ones() {
    let list = json!({"accounts": [{"id": "work", "label": "Work", "tool": "claude",
        "signedIn": true, "plan": "Claude Max", "running": 2,
        "models": [{"value": "default", "name": "Default (recommended)"},
                   {"value": "opus", "name": "Opus"}, {"value": 7}],
        "model": "default",
        "levels": [{"value": "low", "name": "Low"}, {"value": "high"}],
        "level": "low"}]});
    let a = &Account::list(&list)[0];
    assert_eq!(a.plan.as_deref(), Some("Claude Max"));
    assert_eq!(
        (a.running, a.model.as_str(), a.level.as_str()),
        (2, "default", "low")
    );
    // A choice without a string value is left out; one without a name is named by its value,
    // a level in the user's language (Turkish in the tests).
    assert_eq!(a.models.len(), 2);
    assert_eq!(a.levels[1], json!({"value": "high", "name": "yüksek"}));

    let shell = Shell {
        accounts: Account::list(&list),
        ..Shell::default()
    };
    let d = &shell.dialog_accounts()[0];
    assert_eq!(d["plan"], "Claude Max");
    assert_eq!(d["running"], 2);
    // The chip and the card say the current model's name; the level is its value.
    assert_eq!(d["model"], "Varsayılan model");
    assert_eq!(d["level"], "low");
    assert_eq!(d["models"][1], json!({"value": "opus", "name": "Opus"}));
    // Signed out: a folder Claude Code has run with (its sign-in is `/login`) may hold a key
    // in the keychain, so the dialog may try to start it; a fresh one (no `then`) may not.
    let out = |then: &str| {
        let list = json!([{"id": "work", "signedIn": false,
            "signIn": {"command": "claude", "then": then}}]);
        Shell {
            accounts: Account::list(&list),
            ..Shell::default()
        }
        .dialog_accounts()[0]["tryStart"]
            .clone()
    };
    assert_eq!((out("/login"), out("")), (json!(true), json!(false)));
    assert_eq!(
        d["tryStart"], false,
        "a signed-in account has nothing to try"
    );
    // None known yet: no menu, v2's "Varsayılan model".
    let bare = Shell {
        accounts: vec![account("home", Some(true))],
        ..Shell::default()
    };
    let d = &bare.dialog_accounts()[0];
    assert_eq!(
        (&d["models"], &d["model"], &d["plan"]),
        (&json!([]), &Value::Null, &json!(""))
    );

    // Started on what was picked: agent.start's model and effort.
    let pick = |m: Value| ask(&json!({"type": "areaMsg", "area": AREA, "msg": m}));
    assert_eq!(
        pick(json!({"op": "newStart", "account": "work", "model": "opus", "level": "high"})),
        Ask::StartWith {
            start: Start {
                account: "work".into(),
                folder: None,
                prompt: None,
                nickname: None
            },
            model: Some("opus".into()),
            level: Some("high".into()),
            mode: None,
            worktree: false
        }
    );
    assert!(matches!(
        pick(json!({"op": "newStart", "account": "work", "model": null, "level": null})),
        Ask::Start(_)
    ));
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.on_page_ready();
    let out = p.on_page(&area(
        json!({"op": "newStart", "account": "work", "task": "go",
        "model": "opus", "level": "high"}),
    ));
    assert_eq!(
        calls(&out)[0].args,
        json!({"account": "work", "folder": "/w", "prompt": "go", "model": "opus", "effort": "high"})
    );
}

/// The dialog's work mode ("Çalışma şekli") goes to `agent.start`'s `mode`, as Claude Code
/// names it, so the first turn already runs in it; "Her şeyi sor" is the default and sends
/// none. "Otomatik" asks for the mode that acts without asking: the hub starts in the default
/// and says why in the chat.
#[test]
fn the_dialogs_work_mode_goes_to_agent_start() {
    use fa_shell_pane::state::start_mode;
    assert_eq!(start_mode("ask"), None);
    assert_eq!(start_mode("edits"), Some("acceptEdits"));
    assert_eq!(start_mode("plan"), Some("plan"));
    assert_eq!(start_mode("auto"), Some("bypassPermissions"));
    assert_eq!(start_mode("other"), None);
    let started = |mode: Value| {
        let mut p = ShellPane::new("/w", "/v2/tools/");
        p.on_page_ready();
        let out = p.on_page(&area(
            json!({"op": "newStart", "account": "work", "task": "go", "mode": mode}),
        ));
        calls(&out)[0].args.clone()
    };
    assert_eq!(
        started(json!("plan")),
        json!({"account": "work", "folder": "/w", "prompt": "go", "mode": "plan"})
    );
    assert_eq!(started(json!("edits"))["mode"], "acceptEdits");
    assert_eq!(started(json!("auto"))["mode"], "bypassPermissions");
    for none in [json!("ask"), Value::Null] {
        assert!(started(none.clone()).get("mode").is_none(), "{none}");
    }
}

/// The dialog's "Çalışma yeri: Yeni worktree" (v2 sends the branch it would name) asks
/// `agent.start` for a new worktree; the hub makes it and names its branch, so v2's name is not
/// sent. The chat then works in the hub's folder, which the start reports.
#[test]
fn the_dialogs_new_worktree_goes_to_agent_start() {
    let started = |branch: Value| {
        let mut p = ShellPane::new("/w", "/v2/tools/");
        p.on_page_ready();
        let out = p.on_page(&area(
            json!({"op": "newStart", "account": "work", "cwd": "/w/repo", "branch": branch}),
        ));
        calls(&out)[0].args.clone()
    };
    assert_eq!(
        started(json!("feat/is")),
        json!({"account": "work", "folder": "/w/repo", "worktree": true})
    );
    for none in [json!(""), Value::Null] {
        assert!(started(none.clone()).get("worktree").is_none(), "{none}");
    }
    // The folder the hub answers is the started chat's.
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.on_page_ready();
    let out = p.on_page(&area(
        json!({"op": "newStart", "account": "work", "cwd": "/w/repo", "branch": "x"}),
    ));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(
            json!({"chat": "hub:1", "nickname": "Chat 1", "state": "starting",
            "folder": "/root/worktrees/repo-1", "branch": "faustian/repo-1"}),
        ),
    });
    let folder = out.iter().find_map(|o| match o {
        Out::App(App::Started { start, .. }) => Some(start.folder.clone()),
        _ => None,
    });
    assert_eq!(
        folder,
        Some(Some("/root/worktrees/repo-1".into())),
        "{out:?}"
    );
}

/// "Çalışma yeri" is for a git folder only: a picked folder the host found in a repository
/// is offered a new worktree (its branch "", v2's "git"), another one not (null, "git yok"); one
/// the hub lists is as the hub knows it.
#[test]
fn a_picked_folder_is_offered_a_new_worktree_only_in_a_repository() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    pane.on_page_ready();
    let branch = |out: &[Out]| page_msg(out)["msg"]["place"]["branch"].clone();
    assert_eq!(
        branch(&pane.folder_picked_in(Some("/w/repo".into()), true)),
        json!("")
    );
    assert_eq!(
        branch(&pane.folder_picked_in(Some("/w/plain".into()), false)),
        Value::Null
    );
    // The next dialog lists them so too.
    let out = pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let places = page_msg(&out)["msg"]["data"]["places"].clone();
    let of = |path: &str| {
        places
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["path"] == path)
            .map(|p| p["branch"].clone())
    };
    assert_eq!(of("/w/repo"), Some(json!("")));
    assert_eq!(of("/w/plain"), Some(Value::Null));
    assert_eq!(
        of("/w/app"),
        Some(Value::Null),
        "the app's folder, not known either"
    );
}

/// A chat working in a worktree the hub made (`places.list`'s `worktrees`): its card's chip
/// names the repository, and the shown one's branch is beside it (v2's `project`, the panel's
/// `branch`).
#[test]
fn a_chat_in_a_worktree_shows_its_repository_and_branch() {
    let s = Shell {
        chats: vec![
            json!({"key": "hub:1", "nickname": "Chat 1", "state": "idle", "account": "work",
                "folder": "/root/worktrees/app-1/src"}),
            json!({"key": "hub:2", "nickname": "Chat 2", "state": "idle", "account": "work",
                "folder": "/w/app"}),
        ],
        shown: Some("hub:1".into()),
        detail: json!({"id": "hub:1", "changes": [], "subagents": []}),
        worktrees: vec![
            json!({"folder": "/root/worktrees/app-1", "branch": "faustian/app-1",
            "repo": "/w/app", "chats": 1}),
        ],
        ..Shell::default()
    };
    let st = s.state();
    assert_eq!(st["chats"][0]["project"], "app");
    assert_eq!(st["chats"][1]["project"], "", "not in a worktree");
    // Its row says the branch, for the list; a chat in no worktree has none.
    assert_eq!(st["chats"][0]["branch"], "faustian/app-1");
    assert!(st["chats"][1].get("branch").is_none());
    assert_eq!(st["areaData"]["detail"]["branch"], "faustian/app-1");
    // Another chat shown: no branch from the first's worktree.
    let other = Shell {
        shown: Some("hub:2".into()),
        detail: json!({"id": "hub:2", "changes": [], "subagents": []}),
        ..s
    };
    assert!(other.state()["areaData"]["detail"].get("branch").is_none());
}

/// The dialog's folder of a repository the hub made worktrees of lists them (the app's
/// `worktree.js` shows them under "Çalışma yeri"): name, branch, work not committed, commits only
/// on its branch, open chats in it. A folder of another repository, or of none, has no list.
#[test]
fn a_repositorys_folder_lists_the_worktrees_still_standing() {
    let s = Shell {
        places: vec![
            json!({"path": "/w/app", "name": "app", "shown": "~/w/app", "branch": "main", "agents": 0}),
            json!({"path": "/w/app/src", "name": "src", "shown": "~/w/app/src", "branch": "main", "agents": 0}),
            json!({"path": "/w/apps", "name": "apps", "shown": "~/w/apps", "branch": "", "agents": 0}),
        ],
        worktrees: vec![
            json!({"folder": "/root/worktrees/app-1", "branch": "faustian/app-1", "repo": "/w/app",
                "chats": 1, "uncommitted": true, "unmerged": 2}),
            json!({"folder": "/root/worktrees/app-2/", "branch": "faustian/app-2", "repo": "/w/app/",
                "chats": 0, "uncommitted": false, "unmerged": 0}),
            json!({"folder": "/root/worktrees/notes-1", "branch": "faustian/notes-1",
                "repo": "/w/notes", "chats": 0, "uncommitted": false, "unmerged": 0}),
        ],
        ..Shell::default()
    };
    let app = json!([
        {"name": "app-1", "folder": "/root/worktrees/app-1", "branch": "faustian/app-1",
            "uncommitted": true, "unmerged": 2, "chats": 1},
        {"name": "app-2", "folder": "/root/worktrees/app-2/", "branch": "faustian/app-2",
            "uncommitted": false, "unmerged": 0, "chats": 0},
    ]);
    assert_eq!(s.place_card("/w/app")["worktrees"], app);
    // A folder in the repository: the same.
    assert_eq!(s.place_card("/w/app/src")["worktrees"], app);
    // Not the repository's: a name that only begins like it, or a folder picked elsewhere.
    assert!(s.place_card("/w/apps").get("worktrees").is_none());
    assert!(s.place_card("/elsewhere").get("worktrees").is_none());
    // A folder picked through a link: found by the real path the host read (git names the
    // repository so).
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.start();
    p.on_page_ready();
    let out = p.background();
    assert_eq!(calls(&out)[0].op, "places.list");
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"places": [], "worktrees": s.worktrees.clone()})),
    });
    let out = p.folder_picked_real(Some("/link/app".into()), true, Some("/w/app".into()));
    assert_eq!(page_msg(&out)["msg"]["place"]["worktrees"], app);
    let out = p.folder_picked_in(Some("/link/other".into()), true);
    assert!(page_msg(&out)["msg"]["place"].get("worktrees").is_none());
    // The dialog's data carries them.
    let data = s.new_agent("/w/app");
    let card = data["places"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["path"] == "/w/app")
        .unwrap()
        .clone();
    assert_eq!(card["worktrees"], app);
}

#[test]
fn the_shown_chats_changed_files_are_read_from_its_edits_and_again_after_a_turn() {
    use fa_shell_pane::state::{changes, diff_lines};
    // Only what differs once the lines both start and end with are set aside.
    assert_eq!(diff_lines("old", "new"), (1, 1));
    assert_eq!(diff_lines("", "a\nb"), (2, 0));
    assert_eq!(diff_lines("a\nb\nc\nd", "a\nB\nx\nd"), (2, 2));
    assert_eq!(diff_lines("a\nb", "a\nb\nc"), (1, 0));
    let edit = |n: u64, path: &str, old: &str, new: &str| json!({"kind": "tool", "n": n, "id": format!("i{n}"), "diffs": [{"path": path, "oldText": old, "newText": new}]});
    // File by file, the one changed last first; its folder within the chat's; the item that
    // changed it last.
    assert_eq!(
        json!(changes(
            &[
                edit(1, "/w/src/a.rs", "x", "y\nz"),
                edit(4, "/w/b.md", "", "hi"),
                edit(7, "/w/src/a.rs", "", "q"),
                edit(9, "/etc/c", "1", "2"),
            ],
            &["/w/"]
        )),
        json!([
            {"path": "/etc/c", "dir": "/etc/", "name": "c", "add": 1, "del": 1, "item": "i9"},
            {"path": "/w/src/a.rs", "dir": "src/", "name": "a.rs", "add": 3, "del": 1, "item": "i7"},
            {"path": "/w/b.md", "dir": "", "name": "b.md", "add": 1, "del": 0, "item": "i4"},
        ])
    );
    // A folder given as `/tmp/w` that its agent says by its real path, `/private/tmp/w`: still
    // within it.
    assert_eq!(
        json!(changes(
            &[edit(2, "/private/tmp/w/src/topla.py", "", "x")],
            &["/tmp/w", "/private/tmp/w"]
        ))[0]["dir"],
        "src/"
    );

    // Shown: the chat's pages are read in the background, newest first, to its start.
    let mut p = showing();
    let out = p.background();
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.page", &json!({"chat": "hub:3", "limit": 200}))
    );
    assert!(p.background().is_empty(), "one reading at a time");
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"items": [edit(5, "/w/b.md", "", "hi"),
            {"kind": "agent", "n": 6, "text": "done"}], "nextBefore": 5})),
    });
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "chat.page",
            &json!({"chat": "hub:3", "limit": 200, "before": 5})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"items": [edit(2, "/w/a.rs", "a", "b")]})),
    });
    let detail = &state_of(&out)["areaData"]["detail"];
    assert_eq!(detail["id"], "hub:3");
    let names: Vec<&str> = detail["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["b.md", "a.rs"]);

    // Read again once a turn is over and the chat changed; not while it works, nor unchanged.
    let mut row = summary();
    row["lastActivity"] = json!(1_700_000_001_000u64);
    p.on_hub(HubIn::List(vec![row.clone()]));
    assert!(p.background().is_empty(), "at work");
    row["state"] = json!("idle");
    p.on_hub(HubIn::List(vec![row.clone()]));
    let out = p.background();
    let tag = calls(&out)[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"items": []})),
    });
    p.on_hub(HubIn::List(vec![row]));
    assert!(p.background().is_empty(), "nothing changed since");

    // Another chat shown: the first one's panel goes until the new one is read.
    let mut other = summary();
    other["key"] = json!("hub:4");
    p.on_hub(HubIn::List(vec![summary(), other]));
    let out = p.show("hub:4");
    assert_eq!(state_of(&out)["areaData"]["detail"], Value::Null);
}

#[test]
fn the_shown_chats_subagents_are_listed_and_read_again_when_one_starts_or_ends() {
    use fa_shell_pane::state::subagents;
    let sub = |n: u64, title: &str, state: &str, tools: usize| {
        json!({"kind": "subagent", "n": n, "id": format!("s{n}"), "title": title, "agentType": "Explore",
            "state": state, "tools": vec![json!({}); tools]})
    };
    // The newest first, with its tool calls as steps (all of them when the item is light); its
    // agent's type when the title is another.
    let mut light = sub(9, "", "running", 3);
    light["toolsTotal"] = json!(12);
    assert_eq!(
        json!(subagents(&[
            sub(2, "Find the start", "completed", 1),
            json!({"kind": "agent", "n": 3}),
            light,
            sub(5, "Fix it", "failed", 0),
        ])),
        json!([
            {"title": "Explore", "type": null, "steps": 12, "state": "running", "id": "s9"},
            {"title": "Fix it", "type": "Explore", "steps": 0, "state": "failed", "id": "s5"},
            {"title": "Find the start", "type": "Explore", "steps": 1, "state": "completed", "id": "s2"},
        ])
    );

    let mut p = showing();
    let out = p.background();
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"items": [sub(4, "Look around", "running", 1)]})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["detail"]["subagents"],
        json!([{"title": "Look around", "type": "Explore", "steps": 1, "state": "running", "id": "s4"}])
    );
    // Its row clicked (`openSub`): the chat shows its box; one not listed, or of another chat, not.
    let open = |chat: &str, item: &str| area(json!({"op": "openSub", "chat": chat, "item": item}));
    assert_eq!(
        apps(&p.on_page(&open("hub:3", "s4"))),
        vec![&App::Reveal {
            chat: "hub:3".into(),
            item: "s4".into()
        }]
    );
    assert!(p.on_page(&open("hub:3", "s9")).is_empty());
    assert!(p.on_page(&open("hub:4", "s4")).is_empty());
    assert_eq!(
        ask(&area_msg(json!({"op": "openSub", "chat": "hub:3"}))),
        Ask::Nothing
    );
    // While the chat works, a subagent ending (the row's running count) has it read again.
    let mut row = summary();
    row["subagents"] = json!(1);
    p.on_hub(HubIn::List(vec![row.clone()]));
    let out = p.background();
    let tag = calls(&out)[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"items": [sub(4, "Look around", "running", 1)]})),
    });
    p.on_hub(HubIn::List(vec![row.clone()]));
    assert!(p.background().is_empty(), "the same count");
    row["subagents"] = json!(0);
    p.on_hub(HubIn::List(vec![row]));
    let out = p.background();
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"items": [sub(4, "Look around", "completed", 2)]})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["detail"]["subagents"][0]["state"],
        "completed"
    );
}

#[test]
fn the_page_says_this_computers_name() {
    use fa_shell_pane::state::machine_name;
    assert_eq!(machine_name("studio.local"), "studio");
    assert_eq!(machine_name(" box \n"), "box");
    assert_eq!(machine_name(&"x".repeat(60)).chars().count(), 40);
    assert_eq!(machine_name(""), "");
    let mut p = ShellPane::new("/w/app", "/v2/tools/").with_host("studio.local");
    p.start();
    let out = p.on_page_ready();
    assert_eq!(state_of(&out)["machines"]["here"], "studio");
    // The new agent dialog's "Bilgisayar": "Bu studio".
    let out = p.on_page(&Envelope::event("shell.newChat", None));
    assert_eq!(page_msg(&out)["msg"]["data"]["here"], "studio");
    // Unknown: v2's "Bu bilgisayar".
    let mut p = ShellPane::new("/w/app", "/v2/tools/");
    p.start();
    assert_eq!(state_of(&p.on_page_ready())["machines"]["here"], "");
}

#[test]
fn the_dialog_says_an_account_at_its_limit_is_full_and_when_it_opens() {
    let answer = json!({"accounts": [
        {"id": "work", "signedIn": true, "limit": true, "resetsAt": 1_767_225_600_000i64},
        {"id": "home", "signedIn": true},
        {"id": "old", "signedIn": true, "limit": false, "resetsAt": 5},
    ]});
    let shell = Shell {
        accounts: Account::list(&answer),
        ..Shell::default()
    };
    let d = shell.dialog_accounts();
    // v2's card: "Limit doldu" and when it opens; the dialog picks another account first.
    assert_eq!(
        (&d[0]["full"], &d[0]["opens"]),
        (&json!(true), &json!(1_767_225_600_000i64))
    );
    assert_eq!(
        (&d[1]["full"], &d[1]["opens"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(
        (&d[2]["full"], &d[2]["opens"]),
        (&json!(false), &Value::Null),
        "a time without the limit says nothing"
    );
}

#[test]
fn the_dialog_says_what_this_computer_lacks_first_in_the_hubs_order() {
    // The hub's `setup` (in the order to install them: Node.js, the adapter, `claude`); the
    // dialog says the first step as the hub does: `claude` while the account is not signed in
    // (signing in runs it), then Node.js, then the adapter.
    let list = json!({"accounts": [
        {"id": "out", "signedIn": false},
        {"id": "in", "signedIn": true},
    ], "setup": [
        {"what": "node", "url": "https://nodejs.org"},
        {"what": "adapter", "command": "npm install x"},
        {"what": "claude", "command": "curl -fsSL https://claude.ai/install.sh | bash"},
    ]});
    let mut p = ShellPane::new("/w", "/v2/tools/");
    let tag = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(list.clone()),
    });
    let out = p.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let accounts = page_msg(&out)["msg"]["data"]["accounts"].clone();
    let step = |i: usize| {
        (
            accounts[i]["setup"]["what"].clone(),
            accounts[i]["setup"]["text"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            accounts[i]["setup"]["command"].clone(),
        )
    };
    // The step, and its command apart (drawn on its own, to copy as it is).
    let (what, text, command) = step(0);
    assert_eq!(what, "claude");
    assert_eq!(
        text,
        "Önce Claude Code kurulmalı: bu bilgisayarda `claude` komutu yok; giriş için gerekli. \
         Bir terminalde şunu çalıştır, sonra buraya dön:"
    );
    assert_eq!(command, "curl -fsSL https://claude.ai/install.sh | bash");
    // Signed in: the adapter has its own `claude`; Node.js is first, said by its page here.
    let (what, text, command) = step(1);
    assert_eq!(what, "node");
    assert!(text.starts_with("Önce Node.js kurulmalı"), "{text}");
    assert!(text.ends_with("Nasıl kurulacağı şurada:"), "{text}");
    assert_eq!(command, "https://nodejs.org");

    // "Yeniden denetle": the hub is asked again; with Node.js there, the adapter is next.
    let out = p.on_page(&area(json!({"op": "newSetupCheck"})));
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "accounts.list"), "{out:?}");
    let mut list = list;
    list["setup"].as_array_mut().unwrap().remove(0);
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(list.clone()),
    });
    let again: Vec<_> = posts(&out)
        .into_iter()
        .filter_map(|e| e.b.clone())
        .filter(|b| b["msg"]["msg"]["op"] == "newAccounts")
        .collect();
    assert_eq!(again.len(), 1, "{out:?}");
    let accounts = &again[0]["msg"]["msg"]["accounts"];
    assert_eq!(accounts[0]["setup"]["what"], "claude");
    assert_eq!(accounts[1]["setup"]["what"], "adapter");
    assert_eq!(
        accounts[1]["setup"]["command"], "npm install x",
        "{accounts}"
    );

    // Nothing lacking: no step, the dialog's own "Giriş yap" or "Başlat".
    list["setup"] = json!([]);
    let shell = Shell {
        accounts: Account::list(&list),
        ..Shell::default()
    };
    assert!(shell.dialog_accounts().iter().all(|a| a["setup"].is_null()));
    assert_eq!(shell.setup_step(false), None);
}

#[test]
fn the_dialog_offers_the_hubs_folders_with_their_branches_and_agents() {
    use fa_shell_pane::state::hub_places;
    let answer = json!({"places": [
        {"path": "/w/web", "name": "web", "shown": "~/w/web", "branch": "main", "agents": 2, "lastUsed": 5},
        {"path": "/w/notes", "name": "notes", "shown": "~/w/notes", "agents": 0, "lastUsed": 3},
        {"path": "/w/app", "name": "app", "shown": "~/w/app", "branch": "", "agents": 1, "lastUsed": 1},
        {"path": "", "name": "?", "shown": "", "agents": 0, "lastUsed": 0},
    ]});
    // Not a repository's top: no branch (v2's "git yok"); a detached one's is empty.
    assert_eq!(
        json!(hub_places(&answer)),
        json!([
            {"path": "/w/web", "name": "web", "shown": "~/w/web", "branch": "main", "agents": 2},
            {"path": "/w/notes", "name": "notes", "shown": "~/w/notes", "branch": null, "agents": 0},
            {"path": "/w/app", "name": "app", "shown": "~/w/app", "branch": "", "agents": 1},
        ])
    );

    // Read in the background at the start; the dialog lists the folders picked in it first,
    // then the hub's (the most recently used first), then the app's (the one it starts in when
    // nothing was picked or used), each once and as the hub knows it.
    let mut p = ShellPane::new("/w/app", "/v2/tools/");
    p.start();
    p.on_page_ready();
    let out = p.background();
    let c = calls(&out);
    assert_eq!((c[0].op, &c[0].args), ("places.list", &json!({})));
    p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(answer),
    });
    assert!(p.background().is_empty(), "read once");
    p.folder_picked(Some("/w/notes".into()));
    p.folder_picked(Some("/w/picked".into()));
    let out = p.on_page(&Envelope::event("shell.newChat", None));
    let places = &page_msg(&out)["msg"]["data"]["places"];
    let paths: Vec<&str> = places
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["/w/picked", "/w/notes", "/w/web", "/w/app"]);
    assert_eq!(places[1]["shown"], "~/w/notes");
    assert_eq!(places[3]["agents"], 1);
    // Read again for the next dialog.
    let out = p.background();
    assert_eq!(calls(&out)[0].op, "places.list");
    // What it says while the dialog is still open goes to it too (the worktrees it lists, a
    // file written in one just before it opened): its cards again, v2's dialog left alone.
    let wt = json!({"repo": "/w/web", "folder": "/root/worktrees/web-1", "branch": "faustian/web-1",
        "uncommitted": true, "unmerged": 0, "chats": 1});
    let fresh = json!({"places": [
        {"path": "/w/web", "name": "web", "shown": "~/w/web", "branch": "main", "agents": 2, "lastUsed": 5},
    ], "worktrees": [wt]});
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(fresh.clone()),
    });
    let msg = page_msg(&out);
    assert_eq!(msg["msg"]["op"], "newPlaces", "{msg}");
    let cards = msg["msg"]["places"].as_array().unwrap();
    let web = cards.iter().find(|c| c["path"] == "/w/web").unwrap();
    assert_eq!(web["worktrees"][0]["uncommitted"], true, "{web}");
    // Opened again and closed before the answer: nothing goes to it.
    p.on_page(&Envelope::event("shell.newChat", None));
    p.on_page(&area(json!({"op": "newClosed"})));
    let out = p.background();
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(fresh),
    });
    assert!(
        posts(&out).iter().all(|e| e.t != "shell.pageMsg"),
        "{:?}",
        posts(&out)
    );
}

#[test]
fn a_changed_files_row_shows_the_card_of_its_last_change_in_the_chat() {
    let edit = |n: u64, path: &str| json!({"kind": "tool", "n": n, "id": format!("i{n}"), "diffs": [{"path": path, "oldText": "a", "newText": "b"}]});
    let open = |chat: &str, path: &str| area(json!({"op": "openFile", "chat": chat, "path": path}));
    assert_eq!(
        ask(&area_msg(
            json!({"op": "openFile", "chat": "hub:3", "path": "/w/a"})
        )),
        Ask::OpenFile {
            chat: "hub:3".into(),
            path: "/w/a".into()
        }
    );
    assert_eq!(
        ask(&area_msg(json!({"op": "openFile", "chat": "hub:3"}))),
        Ask::Nothing
    );
    let mut p = showing();
    // Not read yet: nothing to show.
    assert!(p.on_page(&open("hub:3", "/w/a.rs")).is_empty());
    let tag = calls(&p.background())[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"items": [edit(2, "/w/a.rs"), edit(5, "/w/b.md"), edit(8, "/w/a.rs")]})),
    });
    // The item that changed it last; the hub is asked nothing.
    let out = p.on_page(&open("hub:3", "/w/a.rs"));
    assert!(calls(&out).is_empty());
    assert_eq!(
        apps(&out),
        vec![&App::Reveal {
            chat: "hub:3".into(),
            item: "i8".into()
        }]
    );
    let out = p.on_page(&open("hub:3", "/w/b.md"));
    assert_eq!(
        apps(&out),
        vec![&App::Reveal {
            chat: "hub:3".into(),
            item: "i5".into()
        }]
    );
    // A file the panel does not list, or another chat than the one shown: nothing.
    assert!(p.on_page(&open("hub:3", "/w/none")).is_empty());
    assert!(p.on_page(&open("hub:4", "/w/a.rs")).is_empty());
}

/// On Windows git names a repository `C:/…`, the picker gives `C:\…` and the host's real path
/// `\\?\C:\…`: the dialog's folder lists the repository's standing worktrees whichever way it
/// came, and a chat's folder finds its worktree so too. Only compared that way: what is shown
/// and sent stays as it came.
#[test]
fn a_repositorys_worktrees_are_found_whichever_way_its_path_is_written() {
    use fa_shell_pane::state::path_key;
    assert_eq!(
        path_key(r"\\?\C:\Users\u\repo\"),
        path_key("C:/Users/u/repo")
    );
    assert_eq!(
        path_key(r"\\?\UNC\server\share\repo"),
        path_key("//server/share/repo")
    );
    assert_eq!(path_key("/w/app/"), "/w/app");
    let s = Shell {
        worktrees: vec![
            json!({"folder": "C:/Users/u/worktrees/repo-1", "branch": "faustian/repo-1",
            "repo": "C:/Users/u/repo", "chats": 1, "uncommitted": true, "unmerged": 0}),
        ],
        real_paths: vec![(r"D:\link\repo".into(), r"\\?\C:\Users\u\repo".into())],
        ..Shell::default()
    };
    for picked in [r"C:\Users\u\repo", r"C:\Users\u\repo\src", r"D:\link\repo"] {
        let card = s.place_card(picked);
        assert_eq!(
            card["worktrees"][0]["branch"], "faustian/repo-1",
            "{picked}"
        );
        assert_eq!(card["path"], picked, "shown as it came");
        assert_eq!(
            card["worktrees"][0]["folder"],
            "C:/Users/u/worktrees/repo-1"
        );
    }
    assert!(s.place_card(r"C:\Users\u\repos").get("worktrees").is_none());
    assert!(s.worktree_of(r"C:\Users\u\worktrees\repo-1\src").is_some());
    assert!(s.worktree_of(r"C:\Users\u\worktrees\repo-10").is_none());
}

/// The new agent dialog's "+ Dosya ya da görsel ekle" (v2's `newAttach`) asks the window for its
/// file picker; the files picked are kept by their path, v2 is given them as the dialog's files
/// (`newFiles`, each path the file's token), and the first message takes them to the hub as
/// `{path}`. One not taken (a folder) is said to the shell page (`attach.added`'s `refused`).
#[test]
fn files_picked_in_the_new_agent_dialog_go_with_the_first_message_by_their_path() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    pane.on_page_ready();
    pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let out = pane.on_page(&area(json!({"op": "newAttach"})));
    assert!(out.contains(&Out::App(App::PickFiles)), "{out:?}");
    use fa_chat_pane::attach::Refused;
    let out = pane.files_picked(&[
        ("/w/big.pdf".into(), Ok(30 * 1024 * 1024)),
        ("/w/docs".into(), Err(Refused::Folder)),
    ]);
    let p = posts(&out);
    assert_eq!(p[0].t, "attach.added");
    let b = p[0].b.clone().unwrap();
    assert_eq!(b["refused"], "attachment_folder");
    let token = b["files"][0]["token"].as_str().unwrap().to_string();
    assert_eq!(
        p[1].b.as_ref().unwrap()["msg"],
        json!({"type": "areaMsg", "area": AREA,
               "msg": {"op": "newFiles", "files": [{"name": "big.pdf", "path": token}]}})
    );
    let start =
        area(json!({"op": "newStart", "account": "work", "task": "look", "files": [token]}));
    let c = pane.on_page(&start);
    let c = calls(&c);
    assert_eq!(c[0].op, "agent.start");
    assert_eq!(c[0].args["attachments"], json!([{"path": "/w/big.pdf"}]));
    // A picker closed with nothing picked says nothing.
    assert!(pane.files_picked(&[]).is_empty());
}

#[test]
fn files_dropped_on_the_shell_page_go_to_the_new_agent_dialog_only_while_it_is_open() {
    let mut pane = ShellPane::new("/w/app", "/v2/tools/");
    pane.on_page_ready();
    let dropped = || vec![("/w/notes.txt".to_string(), Ok(12))];
    // No dialog yet: nothing is kept and the page is told nothing.
    assert!(pane.files_picked(&dropped()).is_empty());
    pane.on_page(&Envelope::event("shell.newChat", Some(json!({}))));
    let out = pane.files_picked(&dropped());
    let p = posts(&out);
    assert_eq!(p[0].t, "attach.added", "{out:?}");
    assert_eq!(p[0].b.as_ref().unwrap()["files"][0]["name"], "notes.txt");
    // v2 closed the dialog (given up, or started): a drop is kept nowhere again.
    assert_eq!(
        ask(&json!({"type": "areaMsg", "area": AREA, "msg": {"op": "newClosed"}})),
        Ask::DialogClosed
    );
    assert!(pane.on_page(&area(json!({"op": "newClosed"}))).is_empty());
    assert!(pane.files_picked(&dropped()).is_empty());
    // Opened again, it takes them again.
    pane.on_page(&area(json!({"op": "newAgent"})));
    assert!(!pane.files_picked(&dropped()).is_empty());
}

#[test]
fn the_dialogs_team_switch_on_starts_the_agent_with_its_team() {
    let start = |team: Option<bool>| {
        let mut p = ShellPane::new("/w", "/v2/tools/");
        p.on_page_ready();
        let mut m = json!({"op": "newStart", "account": "work", "task": "go", "mode": "ask"});
        if let Some(on) = team {
            m["team"] = json!(on);
        }
        let out = p.on_page(&area(m));
        calls(&out)[0].args.clone()
    };
    assert_eq!(
        start(Some(true)),
        json!({"account": "work", "folder": "/w", "prompt": "go", "team": true})
    );
    // Off, or not said: the hub's default, no team.
    assert_eq!(start(Some(false))["team"], Value::Null);
    assert_eq!(start(None)["team"], Value::Null);
    // With a model picked too.
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.on_page_ready();
    let out = p.on_page(&area(
        json!({"op": "newStart", "account": "work", "model": "opus", "team": true}),
    ));
    assert_eq!(calls(&out)[0].args["team"], true);
}

#[test]
fn the_home_folder_is_not_listed_again_beside_v2s_ev_klasoru() {
    // A chat with no folder works in the home (the app's folder now); the hub knows the home
    // as a place once a chat worked there.
    let answer = json!({"places": [
        {"path": "/home/u/", "name": "u", "shown": "~", "agents": 1, "lastUsed": 9},
        {"path": "/w/web", "name": "web", "shown": "~/w/web", "branch": "main", "agents": 0, "lastUsed": 5},
    ]});
    let mut p = ShellPane::new("/home/u", "/v2/tools/").with_home(Some("/home/u".into()));
    p.start();
    p.on_page_ready();
    let out = p.background();
    let tag = calls(&out)[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag,
        result: Ok(answer),
    });
    // The cards' folders, and whether the dialog opens on "Ev klasörü".
    let dialog = |p: &mut ShellPane| -> (Vec<String>, Value) {
        let out = p.on_page(&Envelope::event("shell.newChat", None));
        let data = &page_msg(&out)["msg"]["data"];
        let paths = data["places"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["path"].as_str().unwrap().to_string())
            .collect();
        (paths, data["home"].clone())
    };
    // Neither the app's folder nor the hub's home card; the home comes first.
    assert_eq!(dialog(&mut p), (vec!["/w/web".to_string()], json!(true)));
    // Another folder picked comes first, and is the one the dialog opens on.
    let out = p.folder_picked(Some("/w/x".into()));
    assert_eq!(page_msg(&out)["msg"]["place"]["path"], "/w/x");
    assert_eq!(
        dialog(&mut p),
        (vec!["/w/x".to_string(), "/w/web".to_string()], json!(false))
    );
    // The home picked with "Klasör seç…" is "Ev klasörü" picked: no card of its own.
    let out = p.folder_picked(Some("/home/u/".into()));
    assert_eq!(
        page_msg(&out)["msg"],
        json!({"op": "newPlace", "home": true})
    );
    assert_eq!(
        dialog(&mut p),
        (vec!["/w/x".to_string(), "/w/web".to_string()], json!(true))
    );
    // The app started elsewhere: its card is listed, and the dialog opens on it.
    let mut q = ShellPane::new("/w/app", "/v2/tools/").with_home(Some("/home/u".into()));
    q.on_page_ready();
    assert_eq!(dialog(&mut q), (vec!["/w/app".to_string()], json!(false)));
    // An agent worked in another folder last: the dialog opens on it, not on the app's folder
    // (the home, or another), which comes after it.
    let with_places = |app: &str, places: Value| {
        let mut p = ShellPane::new(app, "/v2/tools/").with_home(Some("/home/u".into()));
        p.start();
        p.on_page_ready();
        let out = p.background();
        let tag = calls(&out)[0].tag.unwrap();
        p.on_hub(HubIn::Reply {
            tag,
            result: Ok(json!({ "places": places })),
        });
        p
    };
    let used = json!([
        {"path": "/w/work", "name": "work", "shown": "~/w/work", "agents": 1, "lastUsed": 9},
        {"path": "/home/u", "name": "u", "shown": "~", "agents": 0, "lastUsed": 5},
    ]);
    assert_eq!(
        dialog(&mut with_places("/home/u", used.clone())),
        (vec!["/w/work".to_string()], json!(false))
    );
    assert_eq!(
        dialog(&mut with_places("/w/app", used)),
        (
            vec!["/w/work".to_string(), "/w/app".to_string()],
            json!(false)
        )
    );
}

#[test]
fn the_chat_headers_team_menu_turns_the_team_off_or_stops_it() {
    let team_row = |key: &str| {
        let mut c = summary();
        c["key"] = json!(key);
        c["nickname"] = json!(format!("Chat {}", &key[4..]));
        c["team"] = json!(true);
        c
    };
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.start();
    p.on_page_ready();
    p.on_hub(HubIn::List(vec![
        team_row("hub:3"),
        team_row("hub:4"),
        summary_of("hub:5"),
    ]));
    let out = p.show("hub:3");
    let rows = state_of(&out)["chats"].clone();
    let team = |rows: &Value, key: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == key)
            .unwrap()["team"]
            .clone()
    };
    assert_eq!(
        (team(&rows, "hub:3"), team(&rows, "hub:5")),
        (json!(true), json!(false))
    );
    assert_eq!(
        ask(&area_msg(json!({"op": "teamOff", "chat": "hub:3"}))),
        Ask::TeamOff("hub:3".into())
    );
    assert_eq!(
        ask(&area_msg(json!({"op": "teamStop", "chat": "hub:3"}))),
        Ask::TeamStop("hub:3".into())
    );
    assert_eq!(ask(&area_msg(json!({"op": "teamStop"}))), Ask::Nothing);

    // "Ekibi kapat": chat.team off; the row says so, and the page what came of it.
    let out = p.on_page(&area(json!({"op": "teamOff", "chat": "hub:3"})));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("chat.team", &json!({"chat": "hub:3", "on": false}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:3", "team": false})),
    });
    assert!(apps(&out).contains(&&done("chat.team", "hub:3")), "{out:?}");
    let page = posts(&out)
        .into_iter()
        .find(|e| e.t == "shell.pageMsg")
        .and_then(|e| e.b.clone());
    assert_eq!(page.unwrap()["page"], "team");
    assert_eq!(
        page_msg(&out),
        json!({"op": "off", "team": false, "note": null, "chat": "hub:3"})
    );
    assert_eq!(team(&state_of(&out)["chats"], "hub:3"), json!(false));

    // "Ekibi durdur": team.stop; how many chats it stopped, and their team off.
    let out = p.on_page(&area(json!({"op": "teamStop", "chat": "hub:4"})));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("team.stop", &json!({"chat": "hub:4"}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:4", "stopped": ["hub:4", "hub:9", "hub:10"]})),
    });
    assert_eq!(
        page_msg(&out),
        json!({"op": "stop", "stopped": 3, "chat": "hub:4"})
    );
    assert_eq!(team(&state_of(&out)["chats"], "hub:4"), json!(false));

    // Refused: why, beside the chip; the row stays as it was.
    p.on_hub(HubIn::List(vec![team_row("hub:3")]));
    let out = p.on_page(&area(json!({"op": "teamStop", "chat": "hub:3"})));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("unknown_chat: no such chat".into()),
    });
    assert_eq!(
        page_msg(&out),
        json!({"op": "stop", "error": "unknown_chat: no such chat", "chat": "hub:3"})
    );
    assert!(posts(&out).iter().all(|e| e.t != "shell.state"), "{out:?}");
}

fn summary_of(key: &str) -> Value {
    let mut c = summary();
    c["key"] = json!(key);
    c["nickname"] = json!(format!("Chat {}", &key[4..]));
    c
}

#[test]
fn a_chat_an_agent_started_folds_under_its_starter_or_says_its_starter_is_closed() {
    let started = |key: &str, by: Value| {
        let mut c = summary_of(key);
        c["startedBy"] = by;
        c
    };
    let mut waiting = started("hub:6", json!({"chat": "hub:3", "name": "Chat 3"}));
    waiting["state"] = json!("permission");
    let mut working = started("hub:5", json!({"chat": "hub:3", "name": "Chat 3"}));
    working["state"] = json!("running");
    let mut idle = started("hub:7", json!({"chat": "hub:3", "name": "Chat 3"}));
    idle["state"] = json!("idle");
    let rows_of = |list: Vec<Value>| {
        let mut p = ShellPane::new("/w", "/v2/tools/");
        p.start();
        p.on_page_ready();
        p.on_hub(HubIn::List(list));
        let out = p.show("hub:3");
        state_of(&out)["chats"].as_array().unwrap().clone()
    };
    let rows = rows_of(vec![
        summary_of("hub:3"),
        working.clone(),
        waiting,
        idle,
        started(
            "hub:8",
            json!({"chat": "hub:2", "name": "Chat 2", "closed": true}),
        ),
        started("hub:9", json!({"chat": "hub:1", "name": "Chat 1"})),
    ]);
    let row = |key: &str| rows.iter().find(|r| r["id"] == key).unwrap().clone();
    let place = |key: &str| {
        let r = row(key);
        (
            r["under"].clone(),
            r["orphan"].clone(),
            r["starter"].clone(),
        )
    };
    // Under its starter, open.
    assert_eq!(
        place("hub:5"),
        (json!("hub:3"), json!(false), json!("Chat 3"))
    );
    // Its starter closed, or not open here: the agents' own group.
    assert_eq!(place("hub:8"), (json!(""), json!(true), json!("Chat 2")));
    assert_eq!(place("hub:9"), (json!(""), json!(true), json!("Chat 1")));
    // Started by no agent.
    assert_eq!(place("hub:3").0, json!(""));
    assert_eq!(place("hub:3").1, json!(false));
    // The starter counts its chats: one waits for the user, one works.
    let s = row("hub:3");
    assert_eq!(
        (&s["kids"], &s["kidsWaiting"], &s["kidsRunning"]),
        (&json!(3), &json!(1), &json!(1))
    );
    assert_eq!(row("hub:5")["kids"], 0);
}

#[test]
fn the_dialog_and_the_handover_menu_show_the_use_an_accounts_agents_last_said() {
    // `usage`: the account's limits as its agents last said them, as the hub lists them for
    // Faustian 2's bars (#822): the 5-hour window (`win5h`), the week (`winWeek`), a model's
    // week (`group`). A window not listed is not known: its bar is null, none guessed from
    // another. `rateLimit` says only whether it is refused (`rejected`, open at `resetsAt`) and
    // when it was said (`seenAt`).
    let five = |p: f64| json!({"name": "win5h", "percent": p, "resetsAt": null});
    let week = |p: f64| json!({"name": "winWeek", "percent": p, "resetsAt": null});
    let answer = json!({"accounts": [
        {"id": "own", "signedIn": true},
        {"id": "five", "signedIn": true, "usage": [five(80.0)], "rateLimit": {
            "status": "allowed_warning", "seenAt": 1_800_000_000_000i64}},
        // A model's week alone: its own bar, not the week's.
        {"id": "week", "signedIn": true, "rateLimit": {"status": "allowed", "seenAt": 7},
            "usage": [{"name": "winWeek", "group": "Opus", "percent": 42.6, "resetsAt": null}]},
        // Extra use past the plan: no window of v2's, the hub lists none.
        {"id": "other", "signedIn": true, "usage": [], "rateLimit": {"status": "allowed",
            "type": "overage", "utilization": 0.1, "seenAt": 7}},
        {"id": "said", "signedIn": true, "usage": [week(100.0)], "rateLimit": {
            "status": "rejected", "resetsAt": 1_830_297_600_000i64, "seenAt": 7}},
        // Its reset passed: the hub lists nothing of the use it measured.
        {"id": "passed", "signedIn": true, "rateLimit": {"status": "allowed", "seenAt": 7}},
        // A use the rate limit says but `usage` does not: not read from there.
        {"id": "bare", "signedIn": true, "rateLimit": {"status": "allowed", "utilization": 0.5,
            "windows": {"five_hour": {"utilization": 0.5}}}},
        {"id": "both", "signedIn": true, "rateLimit": {"status": "allowed", "seenAt": 9},
            "usage": [{"name": "win5h", "percent": 30, "resetsAt": 5}, week(55.0),
                {"name": "winWeek", "group": "Opus", "percent": 90, "resetsAt": 6}]},
        {"id": "weekonly", "signedIn": true, "usage": [week(20.0)],
            "rateLimit": {"status": "allowed", "seenAt": 9}},
        // A window of a name it does not know, and one without a percent: nothing.
        {"id": "odd", "signedIn": true, "usage": [{"name": "winMonth", "percent": 5},
            {"name": "win5h", "percent": null}], "rateLimit": {"status": "allowed", "seenAt": 9}},
    ]});
    let shell = Shell {
        accounts: Account::list(&answer),
        ..Shell::default()
    };
    let d = shell.dialog_accounts();
    let bars: Vec<_> = d
        .iter()
        .map(|a| {
            (
                a["id"].as_str().unwrap(),
                a["h5"].clone(),
                a["week"].clone(),
                a["windows"].clone(),
                a["usageSeen"].clone(),
            )
        })
        .collect();
    let none = || (Value::Null, Value::Null, json!([]), Value::Null);
    let row =
        |id, (h5, week, windows, seen): (Value, Value, Value, Value)| (id, h5, week, windows, seen);
    let opus = |p: u64, at: Value| json!([{"name": "winWeek", "group": "Opus", "percent": p, "resetsAt": at}]);
    assert_eq!(
        bars,
        vec![
            row("own", none()),
            row(
                "five",
                (
                    json!(80),
                    Value::Null,
                    json!([]),
                    json!(1_800_000_000_000i64)
                )
            ),
            row(
                "week",
                (Value::Null, Value::Null, opus(43, Value::Null), json!(7))
            ),
            row("other", none()),
            row("said", (Value::Null, json!(100), json!([]), json!(7))),
            row("passed", none()),
            row("bare", none()),
            row("both", (json!(30), json!(55), opus(90, json!(6)), json!(9))),
            row("weekonly", (Value::Null, json!(20), json!([]), json!(9))),
            row("odd", none()),
        ]
    );
    // v2's card says "Limit doldu" and when it opens for the one its agents said is refused.
    let full: Vec<_> = d.iter().map(|a| (&a["full"], &a["opens"])).collect();
    assert_eq!(full[4], (&json!(true), &json!(1_830_297_600_000i64)));
    for (i, f) in full.iter().enumerate().filter(|(i, _)| *i != 4) {
        assert_eq!(*f, (&json!(false), &Value::Null), "{i}");
    }

    // The hand-over menu: the same use under each name; the refused one cannot be picked.
    let menu = shell.handover_accounts("own");
    let offered: Vec<_> = menu
        .iter()
        .map(|a| (a["id"].as_str().unwrap(), &a["off"], &a["h5"], &a["week"]))
        .collect();
    assert_eq!(
        offered,
        vec![
            ("five", &Value::Null, &json!(80), &Value::Null),
            ("week", &Value::Null, &Value::Null, &Value::Null),
            ("other", &Value::Null, &Value::Null, &Value::Null),
            ("said", &json!("limit"), &Value::Null, &json!(100)),
            ("passed", &Value::Null, &Value::Null, &Value::Null),
            ("bare", &Value::Null, &Value::Null, &Value::Null),
            ("both", &Value::Null, &json!(30), &json!(55)),
            ("weekonly", &Value::Null, &Value::Null, &json!(20)),
            ("odd", &Value::Null, &Value::Null, &Value::Null),
        ]
    );
    assert_eq!(menu[3]["opens"], 1_830_297_600_000i64);
    assert!(!shell.can_hand_to("own", "said") && shell.can_hand_to("own", "five"));
}

/// The projects view reads the hub's projects each time it opens, shows the app folder's one
/// (else the first) with its work items, and another one when it is picked. A hub without the
/// projects service says why, and the page has that.
#[test]
fn the_projects_view_reads_the_projects_and_the_shown_ones_items() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "route", "route": "projects"})),
        Ask::Route(Route::Projects)
    );
    assert_eq!(
        a(json!({"op": "projectPick", "project": "p2"})),
        Ask::ProjectPick("p2".into())
    );

    let mut p = showing();
    let out = p.route(Route::Projects);
    assert_eq!(state_of(&out)["areaData"]["route"], "projects");
    assert!(state_of(&out)["areaData"]["projects"]["list"].is_null());
    let list = calls(&out)[0];
    // The hub looks in the app's folder and the open chats' as well.
    assert_eq!(
        (list.op, &list.args),
        ("project.list", &json!({"folders": ["/w"]}))
    );
    let projects = json!([
        {"id": "p1", "title": "other", "folder": "/elsewhere", "items": 3, "progress": "1/3"},
        {"id": "p2", "title": "w", "folder": "/w", "items": 9, "progress": "2/5"},
    ]);
    let out = p.on_hub(HubIn::Reply {
        tag: list.tag.unwrap(),
        result: Ok(projects.clone()),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!((&pj["list"], &pj["pick"]), (&projects, &json!("p2")));
    assert!(pj["snap"].is_null());
    let snap = calls(&out)[0];
    assert_eq!(
        (snap.op, &snap.args),
        (
            "project.snapshot",
            &json!({"project": "p2", "folders": ["/w"]})
        )
    );
    let items = json!({"id": "p2", "title": "w", "folder": "/w", "rootId": "r",
        "items": [{"id": "r", "parent": null, "title": "goal", "status": "running"}]});
    let out = p.on_hub(HubIn::Reply {
        tag: snap.tag.unwrap(),
        result: Ok(items.clone()),
    });
    assert_eq!(state_of(&out)["areaData"]["projects"]["snap"], items);

    // Another one picked: its items are read; an old answer for the first is not drawn.
    let out = p.on_page(&area(json!({"op": "projectPick", "project": "p1"})));
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!((&pj["pick"], &pj["snap"]), (&json!("p1"), &Value::Null));
    let again = calls(&out)[0];
    assert_eq!(again.args["project"], "p1");
    assert!(
        p.on_hub(HubIn::Reply {
            tag: snap.tag.unwrap(),
            result: Ok(items),
        })
        .is_empty()
    );
    // One the hub did not list is not asked for.
    assert!(
        p.on_page(&area(json!({"op": "projectPick", "project": "nope"})))
            .is_empty()
    );
    // The view opened again keeps the one picked.
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(projects),
    });
    assert_eq!(calls(&out)[0].args["project"], "p1");

    // A hub without the service: its words, no list.
    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Err("unknown op project.list".into()),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!(pj["error"], "unknown op project.list");
    assert!(pj["list"].is_null() && calls(&out).is_empty());
}

/// The projects view's detail writes the picked item's status: "İncelemeye gönder" is
/// `item.setStatus {status: toReview}`, "Kabul et" `item.accept`, "Yeniden aç" `item.reopen`
/// with what must change (never without), "Bırak" `item.drop`, each with the revision the page
/// showed (`expectRev`) and the project's folders. One at a time; the project is read again after
/// each, written or not. One the hub refused because the item changed meanwhile (a CONFLICT) is
/// said so, by the item; any other refusal in the hub's words.
#[test]
fn the_projects_view_writes_an_items_status_with_the_revision_it_showed() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "itemStatus", "item": "k1", "to": "accepted", "rev": 4})),
        Ask::ItemStatus {
            item: "k1".into(),
            to: "accepted".into(),
            comment: String::new(),
            rev: Some(4)
        }
    );
    for bad in [
        json!({"op": "itemStatus", "item": "k1", "to": "reopened", "comment": "  "}),
        json!({"op": "itemStatus", "item": "k1", "to": "running"}),
        json!({"op": "itemStatus", "to": "accepted"}),
    ] {
        assert_eq!(a(bad.clone()), Ask::Nothing, "{bad}");
    }

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let snap = calls(&out)[0].tag.unwrap();
    // Before its items came: nothing is written.
    assert!(
        p.on_page(&area(
            json!({"op": "itemStatus", "item": "k1", "to": "toReview"})
        ))
        .is_empty()
    );
    let items = json!({"id": "p2", "rootId": "r", "items": [
        {"id": "r", "status": "running", "rev": 1},
        {"id": "k1", "parent": "r", "status": "running", "rev": 4},
        {"id": "bad", "error": "x"}]});
    p.on_hub(HubIn::Reply {
        tag: snap,
        result: Ok(items.clone()),
    });
    // Not one of its items, or one that could not be read: nothing.
    for item in ["nope", "bad"] {
        assert!(
            p.on_page(&area(
                json!({"op": "itemStatus", "item": item, "to": "toReview"})
            ))
            .is_empty()
        );
    }

    let out = p.on_page(&area(
        json!({"op": "itemStatus", "item": "k1", "to": "toReview", "rev": 4}),
    ));
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let set = calls(&out)[0];
    assert_eq!(
        (set.op, &set.args),
        (
            "item.setStatus",
            &json!({"project": "p2", "item": "k1", "status": "toReview", "expectRev": 4,
                "folders": ["/w"]})
        )
    );
    // While it is written, another waits.
    assert!(
        p.on_page(&area(
            json!({"op": "itemStatus", "item": "k1", "to": "accepted"})
        ))
        .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: set.tag.unwrap(),
        result: Ok(json!({"id": "k1", "status": "toReview", "rev": 5})),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!((&pj["writing"], &pj["note"]), (&Value::Null, &Value::Null));
    let again = calls(&out)[0];
    assert_eq!(
        (again.op, &again.args["project"]),
        ("project.snapshot", &json!("p2"))
    );
    p.on_hub(HubIn::Reply {
        tag: again.tag.unwrap(),
        result: Ok(items),
    });

    // Each op, with what was said.
    for (to, comment, op) in [
        ("accepted", "", "item.accept"),
        ("reopened", "testler eksik", "item.reopen"),
        ("dropped", "", "item.drop"),
        ("todo", "", "item.setStatus"),
    ] {
        let out = p.on_page(&area(
            json!({"op": "itemStatus", "item": "k1", "to": to, "comment": comment, "rev": 5}),
        ));
        let c = calls(&out)[0];
        assert_eq!(c.op, op, "{to}");
        assert_eq!(c.args["expectRev"], 5, "{to}");
        assert_eq!(
            c.args.get("comment").and_then(Value::as_str),
            (!comment.is_empty()).then_some(comment),
            "{to}"
        );
        let out = p.on_hub(HubIn::Reply {
            tag: c.tag.unwrap(),
            result: Ok(json!({})),
        });
        assert_eq!(calls(&out)[0].op, "project.snapshot");
    }

    // The item changed meanwhile: said so, by the item, and read again.
    let out = p.on_page(&area(
        json!({"op": "itemStatus", "item": "k1", "to": "accepted", "rev": 5}),
    ));
    let c = calls(&out)[0];
    let out = p.on_hub(HubIn::Refused {
        tag: c.tag.unwrap(),
        text: "changed meanwhile (revision 6, not 5)".into(),
        detail: json!({"code": "conflict", "current": {"id": "k1", "rev": 6, "log": []}}),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!(
        (&pj["writing"], &pj["note"]["item"]),
        (&Value::Null, &json!("k1"))
    );
    let said = pj["note"]["text"].as_str().unwrap_or_default();
    assert!(
        said.starts_with("Madde bu arada değişti") || said.starts_with("The item changed"),
        "{pj}"
    );
    // With the words, the item as it is now (the refusal's `current`; not `item.get`'s own
    // fields): the next try, before the project is read again, goes at its new revision.
    let k1 = |pj: &Value| {
        pj["snap"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["id"] == "k1")
            .unwrap()
            .clone()
    };
    assert_eq!(k1(&pj)["rev"], 6);
    assert!(k1(&pj).get("log").is_none(), "{}", k1(&pj));
    assert_eq!(calls(&out)[0].op, "project.snapshot");
    // Another refusal: the hub's words; the next one written clears it.
    let out = p.on_page(&area(
        json!({"op": "itemStatus", "item": "k1", "to": "dropped"}),
    ));
    let c = calls(&out)[0];
    assert!(c.args.get("expectRev").is_none());
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Err("the project's goal cannot be dropped".into()),
    });
    assert_eq!(
        state_of(&out)["areaData"]["projects"]["note"]["text"],
        "the project's goal cannot be dropped"
    );
    let out = p.on_page(&area(
        json!({"op": "itemStatus", "item": "k1", "to": "toReview"}),
    ));
    assert!(state_of(&out)["areaData"]["projects"]["note"].is_null());
}

/// A reopened item's comment goes to its agent's chat by the hub (#853), not by the pane: the
/// projects view's "Yeniden aç" says nothing when it went, and says so when it reached no agent
/// (no chat worked on the item; or it could not be sent, why in the page's words). The item's
/// status is written either way, and the project read again.
#[test]
fn a_reopened_items_comment_that_reached_no_agent_is_said_by_the_item() {
    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"id": "p2", "rootId": "r", "items": [
            {"id": "r", "status": "running", "rev": 1},
            {"id": "k1", "parent": "r", "status": "toReview", "rev": 4}]})),
    });
    let reopened = |p: &mut ShellPane, answer: Value| -> Value {
        let out = p.on_page(&area(
            json!({"op": "itemStatus", "item": "k1", "to": "reopened",
            "comment": "testleri ekle"}),
        ));
        let c = calls(&out)[0];
        assert_eq!(
            (c.op, &c.args["comment"]),
            ("item.reopen", &json!("testleri ekle"))
        );
        let out = p.on_hub(HubIn::Reply {
            tag: c.tag.unwrap(),
            result: Ok(answer),
        });
        let ops: Vec<&str> = calls(&out).iter().map(|c| c.op).collect();
        assert_eq!(ops, ["project.snapshot"], "nothing sent by the pane");
        state_of(&out)["areaData"]["projects"]["note"].clone()
    };
    let brief = |extra: Value| {
        let mut b = json!({"project": "p2", "id": "k1", "status": "reopened", "rev": 5});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        b
    };
    assert_eq!(
        reopened(
            &mut p,
            brief(json!({"sent": {"chat": "w:c9", "resumed": "open"}}))
        ),
        Value::Null
    );
    assert_eq!(
        reopened(&mut p, brief(json!({"sent": null}))),
        json!({"item": "k1", "text": "Madde yeniden açıldı; üzerinde çalışmış bir sohbet olmadığı \
            için yorum hiçbir ajana gitmedi."})
    );
    assert_eq!(
        reopened(
            &mut p,
            brief(
                json!({"sent": null, "notSent": {"message": "which account? give account",
                "detail": {"code": "account_missing", "args": {}}}})
            )
        ),
        json!({"item": "k1", "text": "Madde yeniden açıldı ama yorum ajanına gidemedi: Maddenin \
            hangi hesapla çalıştığı bilinmiyor; sohbeti sürdürülemez. Ajanı yeniden başlat."})
    );
    // No code: the hub's words.
    assert_eq!(
        reopened(
            &mut p,
            brief(json!({"sent": null, "notSent": {"message": "disk full", "detail": null}}))
        )["text"],
        "Madde yeniden açıldı ama yorum ajanına gidemedi: disk full"
    );
}

/// The projects view's "Ajan başlat" (`itemStart`): `item.start` with the project's folders,
/// the revision the page showed and the account picked (none: the one the item used last). One
/// at a time, with the item's buttons waiting. Started: its chat is shown in the chats' view, and
/// the project is read again. Refused: why, by the item, in Turkish where the pane has words for
/// it (the item changed meanwhile, the account's sign-in, what this computer lacks, the
/// worktree git could not make), else the hub's.
#[test]
fn the_projects_view_starts_an_items_agent_and_shows_its_chat() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "itemStart", "item": "k1", "account": "is", "rev": 4})),
        Ask::ItemStart {
            item: "k1".into(),
            account: Some("is".into()),
            rev: Some(4)
        }
    );
    assert_eq!(
        a(json!({"op": "itemStart", "item": "k1", "account": " "})),
        Ask::ItemStart {
            item: "k1".into(),
            account: None,
            rev: None
        }
    );
    assert_eq!(a(json!({"op": "itemStart"})), Ask::Nothing);

    let mut p = ShellPane::new("/w", "/v2/tools/");
    let read = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    p.on_hub(HubIn::List(vec![summary()]));
    p.on_hub(HubIn::Reply {
        tag: read,
        result: Ok(json!({"accounts": [
            {"id": "is", "label": "İş", "signedIn": true},
            {"id": "ev", "signedIn": false}]})),
    });
    p.show("hub:3");
    let out = p.route(Route::Projects);
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!(
        pj["accounts"],
        json!([{"id": "is", "label": "İş", "signedIn": true},
            {"id": "ev", "label": null, "signedIn": false}]),
        "the accounts it may start with: {pj}"
    );
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let snap = calls(&out)[0].tag.unwrap();
    // Before its items came: nothing starts.
    assert!(
        p.on_page(&area(json!({"op": "itemStart", "item": "k1"})))
            .is_empty()
    );
    let items = json!({"id": "p2", "rootId": "r", "items": [
        {"id": "r", "status": "running", "rev": 1},
        {"id": "k1", "parent": "r", "status": "todo", "rev": 4}]});
    p.on_hub(HubIn::Reply {
        tag: snap,
        result: Ok(items.clone()),
    });
    assert!(
        p.on_page(&area(json!({"op": "itemStart", "item": "nope"})))
            .is_empty()
    );

    let out = p.on_page(&area(
        json!({"op": "itemStart", "item": "k1", "account": "is", "rev": 4}),
    ));
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let start = calls(&out)[0];
    assert_eq!(
        (start.op, &start.args),
        (
            "item.start",
            &json!({"project": "p2", "item": "k1", "account": "is", "expectRev": 4,
                "folders": ["/w"]})
        )
    );
    // While it starts, neither another start nor a status.
    assert!(
        p.on_page(&area(json!({"op": "itemStart", "item": "k1"})))
            .is_empty()
    );
    assert!(
        p.on_page(&area(
            json!({"op": "itemStatus", "item": "k1", "to": "dropped"})
        ))
        .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: start.tag.unwrap(),
        result: Ok(
            json!({"project": "p2", "item": "k1", "chat": "w:c9", "nickname": "İş 1",
            "role": "worker", "again": false}),
        ),
    });
    assert!(
        apps(&out).contains(&&App::Show("w:c9".into())),
        "its chat is shown: {out:?}"
    );
    let st = state_of(&out);
    assert_eq!(st["areaData"]["route"], "chat", "{st}");
    assert!(st["areaData"]["projects"].is_null());
    let read = calls(&out)[0];
    assert_eq!(
        (read.op, &read.args["project"]),
        ("project.snapshot", &json!("p2"))
    );
    p.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(items.clone()),
    });

    // Back in the projects view, refused: why, by the item, and read again.
    let out = p.route(Route::Projects);
    for c in calls(&out) {
        let result = match c.op {
            "project.list" => json!([{"id": "p2", "title": "w", "folder": "/w"}]),
            _ => items.clone(),
        };
        let out = p.on_hub(HubIn::Reply {
            tag: c.tag.unwrap(),
            result: Ok(result),
        });
        for c in calls(&out) {
            p.on_hub(HubIn::Reply {
                tag: c.tag.unwrap(),
                result: Ok(items.clone()),
            });
        }
    }
    let refused = |p: &mut ShellPane, text: &str, detail: Value| -> Value {
        let out = p.on_page(&area(json!({"op": "itemStart", "item": "k1", "rev": 4})));
        let c = calls(&out)[0];
        assert!(c.args.get("account").is_none(), "{:?}", c.args);
        let out = p.on_hub(HubIn::Refused {
            tag: c.tag.unwrap(),
            text: text.into(),
            detail,
        });
        assert!(calls(&out).iter().any(|c| c.op == "project.snapshot"));
        let pj = state_of(&out)["areaData"]["projects"].clone();
        assert_eq!(
            (&pj["writing"], &pj["note"]["item"]),
            (&Value::Null, &json!("k1")),
            "{pj}"
        );
        pj["note"]["text"].clone()
    };
    assert_eq!(
        refused(
            &mut p,
            "changed meanwhile (revision 5, not 4)",
            json!({"code": "conflict", "current": {"id": "k1", "rev": 5}})
        ),
        "Madde bu arada değişti; son hâli okundu. Ona bakıp yeniden dene."
    );
    assert_eq!(
        refused(
            &mut p,
            "not signed in",
            json!({"code": "sign_in_needed", "args": {"account": "is", "command": "c", "then": "/login"}})
        ),
        "\"is\" hesabı Claude Code'a giriş yapmamış. Hesaplar'da \"Giriş yap\"a bas; giriş bitince \
         ajanı yeniden başlat."
    );
    assert_eq!(
        refused(
            &mut p,
            "no claude",
            json!({"code": "setup_needed", "args": {"what": "claude", "command": "npm i -g x"}})
        ),
        "Claude Code (`claude` komutu) bu bilgisayarda kurulu değil. Bir terminalde şunu \
         çalıştır, sonra ajanı yeniden başlat: npm i -g x"
    );
    assert_eq!(
        refused(
            &mut p,
            "fatal: a branch named 'faustian/x' already exists",
            json!({"code": "item_worktree_failed"})
        ),
        "Maddenin worktree'si ve dalı açılamadı; hiçbir şey değişmedi. Git: fatal: a branch \
         named 'faustian/x' already exists"
    );
    assert_eq!(
        refused(
            &mut p,
            "which account? give account",
            json!({"code": "account_missing"})
        ),
        "Hangi hesapla çalışacağı verilmedi. Bir hesap seç."
    );
    // No code: the hub's words.
    assert_eq!(
        refused(
            &mut p,
            "a draft cannot be started; accept the plan first",
            json!({})
        ),
        "a draft cannot be started; accept the plan first"
    );
}

/// The projects view's detail writes an item's title, description or criteria (`itemEdit`):
/// only those fields, as the hub keeps them (the title trimmed and not empty, the empty criteria
/// left out), go to `item.edit` with the project's folders and the revision shown; one at a
/// time, with the item's buttons waiting; then the project is read again. Refused: why, by the
/// item, in Turkish where the pane has words for it; changed meanwhile, the item as it is now.
#[test]
fn the_projects_view_writes_an_items_title_description_and_criteria() {
    let a = |m: Value| ask(&area_msg(m));
    let mut fields = serde_json::Map::new();
    fields.insert("title".into(), json!("Yeni ad"));
    fields.insert(
        "criteria".into(),
        json!([{"text": "bir", "done": true}, {"text": "iki", "done": false}]),
    );
    assert_eq!(
        a(json!({"op": "itemEdit", "item": "k1", "rev": 4, "fields": {
            "title": "  Yeni ad ", "criteria": [{"text": " bir ", "done": true}, {"text": "  "},
                {"text": "iki"}], "status": "accepted"}})),
        Ask::ItemEdit {
            item: "k1".into(),
            fields,
            rev: Some(4)
        }
    );
    // No title, nothing the page may write, no item: nothing.
    assert_eq!(
        a(json!({"op": "itemEdit", "item": "k1", "fields": {"title": "  "}})),
        Ask::Nothing
    );
    assert_eq!(
        a(json!({"op": "itemEdit", "item": "k1", "fields": {"status": "done"}})),
        Ask::Nothing
    );
    assert_eq!(
        a(json!({"op": "itemEdit", "fields": {"description": "x"}})),
        Ask::Nothing
    );

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let snap = calls(&out)[0].tag.unwrap();
    // Before its items came: nothing is written.
    assert!(
        p.on_page(&area(json!({"op": "itemEdit", "item": "k1",
            "fields": {"title": "b"}})))
            .is_empty()
    );
    p.on_hub(HubIn::Reply {
        tag: snap,
        result: Ok(json!({"id": "p2", "rootId": "r", "items": [
            {"id": "r", "status": "running", "rev": 1},
            {"id": "k1", "parent": "r", "status": "todo", "title": "w", "rev": 4},
            {"id": "bad", "error": "x"}]})),
    });
    // Not one of its items, or one that could not be read: nothing.
    for item in ["nope", "bad"] {
        assert!(
            p.on_page(&area(json!({"op": "itemEdit", "item": item,
                "fields": {"title": "b"}})))
                .is_empty()
        );
    }
    let out = p.on_page(&area(json!({"op": "itemEdit", "item": "k1", "rev": 4,
        "fields": {"description": "Ne yapar"}})));
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "item.edit",
            &json!({"project": "p2", "item": "k1", "description": "Ne yapar", "expectRev": 4,
                "folders": ["/w"]})
        )
    );
    // While it is written, neither another nor a status.
    assert!(
        p.on_page(&area(json!({"op": "itemEdit", "item": "k1",
            "fields": {"title": "b"}})))
            .is_empty()
    );
    assert!(
        p.on_page(&area(
            json!({"op": "itemStatus", "item": "k1", "to": "dropped"})
        ))
        .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"project": "p2", "id": "k1", "title": "w", "rev": 5})),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!((&pj["writing"], &pj["note"]), (&Value::Null, &Value::Null));
    assert_eq!(calls(&out)[0].op, "project.snapshot");

    // Refused: the hub's code in the page's words; else the hub's own.
    let refused = |p: &mut ShellPane, detail: Value, text: &str| -> Value {
        let out = p.on_page(&area(json!({"op": "itemEdit", "item": "k1",
            "fields": {"title": "b"}})));
        let c = calls(&out)[0];
        let out = p.on_hub(HubIn::Refused {
            tag: c.tag.unwrap(),
            text: text.into(),
            detail,
        });
        let pj = state_of(&out)["areaData"]["projects"].clone();
        assert_eq!(
            (&pj["writing"], &pj["note"]["item"]),
            (&Value::Null, &json!("k1")),
            "{pj}"
        );
        pj["note"]["text"].clone()
    };
    for (code, words) in [
        ("item_title_needed", "Bir başlık gerekli."),
        ("item_waits_for_itself", "Bir iş kendini bekleyemez."),
        (
            "item_dependency_cycle",
            "Bu bekleyişler bir döngü oluşturur: işlerden biri kendini beklemiş olur.",
        ),
    ] {
        assert_eq!(
            refused(&mut p, json!({"code": code, "args": {}}), "x"),
            words,
            "{code}"
        );
    }
    assert_eq!(refused(&mut p, json!({}), "disk full"), "disk full");
    // Changed meanwhile: said so, and the item as it is now is the next try's revision.
    let said = refused(
        &mut p,
        json!({"code": "conflict", "current": {"id": "k1", "rev": 9}}),
        "changed meanwhile",
    );
    assert!(
        said.as_str()
            .is_some_and(|s| s.starts_with("Madde bu arada değişti")),
        "{said}"
    );
    let out = p.on_page(&area(
        json!({"op": "itemStatus", "item": "k1", "to": "dropped"}),
    ));
    let rev = state_of(&out)["areaData"]["projects"]["snap"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == "k1")
        .unwrap()["rev"]
        .clone();
    assert_eq!(rev, 9);
}

/// The projects view's detail writes an item's agent settings ("Ajan ayarları", `itemSet`):
/// only the seven (`tool`, `model`, `effort`, `mode`, `account`, `reviewModel`,
/// `reviewAccount`), each text trimmed and cut where the hub cuts it, an empty one kept (it
/// takes the setting out), go to `item.set` with the project's folders and the revision shown;
/// then the project is read again. Refused for a setting that is not right: why in Turkish, and
/// each one by its field (`note.fields`), the page says it next to the field; nothing to set:
/// said so; the next answer says no field.
#[test]
fn the_projects_view_sets_an_items_agent_settings() {
    let a = |m: Value| ask(&area_msg(m));
    let long = "c".repeat(250);
    match a(json!({"op": "itemSet", "item": "k1", "rev": 4, "fields": {
        "model": " opus ", "effort": "", "account": long, "title": "x", "mode": 3,
        "reviewModel": " haiku ", "reviewAccount": ""}}))
    {
        Ask::ItemSet { item, fields, rev } => {
            assert_eq!((item.as_str(), rev), ("k1", Some(4)));
            assert_eq!(
                Value::Object(fields),
                json!({"model": "opus", "effort": "", "account": "c".repeat(200),
                    "reviewModel": "haiku", "reviewAccount": ""})
            );
        }
        other => panic!("{other:?}"),
    }
    // Nothing it may set, no item: nothing.
    assert_eq!(
        a(json!({"op": "itemSet", "item": "k1", "fields": {"title": "x"}})),
        Ask::Nothing
    );
    assert_eq!(
        a(json!({"op": "itemSet", "fields": {"model": "opus"}})),
        Ask::Nothing
    );

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let snap = calls(&out)[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag: snap,
        result: Ok(json!({"id": "p2", "rootId": "r", "items": [
            {"id": "r", "status": "running", "rev": 1},
            {"id": "k1", "parent": "r", "status": "todo", "title": "w", "rev": 4,
                "settings": {"model": "sonnet"}}]})),
    });
    let out = p.on_page(&area(json!({"op": "itemSet", "item": "k1", "rev": 4,
        "fields": {"model": "opus", "effort": ""}})));
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "item.set",
            &json!({"project": "p2", "item": "k1", "model": "opus", "effort": "",
                "expectRev": 4, "folders": ["/w"]})
        )
    );
    // While it is written, not another.
    assert!(
        p.on_page(&area(json!({"op": "itemSet", "item": "k1",
            "fields": {"model": "haiku"}})))
            .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"item": "k1", "rev": 5, "settings": {"model": "opus"}})),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!((&pj["writing"], &pj["note"]), (&Value::Null, &Value::Null));
    assert_eq!(calls(&out)[0].op, "project.snapshot");

    let refused = |p: &mut ShellPane, detail: Value, text: &str| -> Value {
        let out = p.on_page(&area(json!({"op": "itemSet", "item": "k1",
            "fields": {"model": "gpt-9"}})));
        let c = calls(&out)[0];
        let out = p.on_hub(HubIn::Refused {
            tag: c.tag.unwrap(),
            text: text.into(),
            detail,
        });
        let pj = state_of(&out)["areaData"]["projects"].clone();
        assert_eq!(
            (&pj["writing"], &pj["note"]["item"]),
            (&Value::Null, &json!("k1")),
            "{pj}"
        );
        pj["note"].clone()
    };
    let note = refused(
        &mut p,
        json!({"code": "item_run_invalid", "args": {"errors": [
            {"field": "model", "value": "gpt-9", "allowed": ["fable", "opus"],
                "message": "model \"gpt-9\" is not one of claude's"},
            {"field": "account", "value": "nobody", "allowed": ["claude"],
                "message": "no account \"nobody\""}]}}),
        "model \"gpt-9\" is not one of claude's",
    );
    let model = "model \"gpt-9\" bu araçta yok; olabilecekler: fable, opus, ya da tam bir model \
                 adı (claude-opus-5-5 gibi)";
    let account = "hesap \"nobody\" kullanılamaz; olabilecekler: claude";
    assert_eq!(
        note,
        json!({"item": "k1", "text": format!("Ayarlar kaydedilmedi: {model}; {account}."),
            "fields": {"model": model, "account": account}})
    );
    // Nothing to set: said so, with no field named; the hub's own words for the rest.
    let note = refused(
        &mut p,
        json!({"code": "item_set_nothing", "args": {}}),
        "nothing to set",
    );
    assert_eq!(note, json!({"item": "k1", "text": "Değişen bir ayar yok."}));
    assert_eq!(
        refused(&mut p, json!({}), "disk full"),
        json!({"item": "k1", "text": "disk full"})
    );
}

/// The bar's "Değişiklikleri işle" commits the project shown (`project.commit`, its folders
/// given as every projects call gives them), one at a time; what it came to is said for that
/// project in v2's words ("İşlendi: …", "İşlenecek proje değişikliği yok."), and why not by its
/// code, a hook's own line after the pane's words; the hub's words for one with no code.
#[test]
fn the_projects_view_commits_a_projects_own_files() {
    assert_eq!(
        ask(&area_msg(json!({"op": "projectCommit"}))),
        Ask::ProjectCommit
    );
    let mut p = showing();
    // No project shown: nothing.
    assert!(p.on_page(&area(json!({"op": "projectCommit"}))).is_empty());
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"id": "p2", "rootId": "r", "items": [
            {"id": "r", "status": "running", "rev": 1}]})),
    });
    let commit = |p: &mut ShellPane| {
        let out = p.on_page(&area(json!({"op": "projectCommit"})));
        let pj = state_of(&out)["areaData"]["projects"].clone();
        assert_eq!(
            (&pj["committing"], &pj["commitNote"]),
            (&json!(true), &Value::Null)
        );
        let c = calls(&out)[0];
        assert_eq!(
            (c.op, &c.args),
            (
                "project.commit",
                &json!({"project": "p2", "folders": ["/w"]})
            )
        );
        // While it commits, not again.
        assert!(p.on_page(&area(json!({"op": "projectCommit"}))).is_empty());
        c.tag.unwrap()
    };
    let note = |out: &[Out]| {
        let pj = state_of(out)["areaData"]["projects"].clone();
        assert_eq!(pj["committing"], false, "{pj}");
        pj["commitNote"].clone()
    };
    let tag = commit(&mut p);
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"committed": true,
            "message": "Login: accepted; 1 item added\n\nWork items of \"w\", committed from Faustian."})),
    });
    assert_eq!(
        note(&out),
        json!({"project": "p2", "ok": true, "text": "İşlendi: Login: accepted; 1 item added"})
    );
    let tag = commit(&mut p);
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"committed": false, "message": ""})),
    });
    assert_eq!(
        note(&out),
        json!({"project": "p2", "ok": true, "text": "İşlenecek proje değişikliği yok."})
    );
    let refused = |p: &mut ShellPane, detail: Value, text: &str| {
        let tag = commit(p);
        let out = p.on_hub(HubIn::Refused {
            tag,
            text: text.into(),
            detail,
        });
        let n = note(&out);
        assert_eq!(
            (&n["project"], &n["ok"]),
            (&json!("p2"), &json!(false)),
            "{n}"
        );
        n["text"].as_str().unwrap().to_string()
    };
    assert_eq!(
        refused(
            &mut p,
            json!({"code": "project_commit_refused",
                "args": {"project": "p2", "said": "no commits on Fridays"}}),
            "git did not commit the project's files",
        ),
        "Git proje dosyalarını işlemedi: deponun bir kancası (hook) ya da git kendisi \
         durdurdu. Hiçbir şey işlenmedi. Git: no commits on Fridays"
    );
    assert_eq!(
        refused(
            &mut p,
            json!({"code": "project_commit_identity", "args": {"project": "p2"}}),
            "git does not know who commits here",
        ),
        "Git kimin işlediğini bilmiyor: adını ve e-postanı ayarla (git config user.name ve \
         user.email), sonra yeniden dene. Hiçbir şey işlenmedi."
    );
    assert_eq!(
        refused(
            &mut p,
            json!({"code": "project_commit_no_repo", "args": {"project": "p2"}}),
            "not in a git repository",
        ),
        "Bu projenin klasörü bir git deposunda değil; işlenecek bir şey yok."
    );
    // A window that did not start the hub (plan/19 §3).
    assert_eq!(
        refused(
            &mut p,
            json!({"code": "proven_window_only", "args": {"op": "project.commit"}}),
            "Only the Faustian window that started the hub may do this.",
        ),
        "Bunu yalnız hub'ı başlatan Faustian penceresi yapabilir. Faustian penceresinden \
         onaylayın."
    );
    assert_eq!(refused(&mut p, json!({}), "disk full"), "disk full");
}

/// The detail writes an item's flags and what it waits for too (v2's "Etiketler" and "Neyi
/// Bekliyor…"): the flags with a letter or a digit, at most as many as the hub keeps (it writes
/// them its way); the ids it waits for trimmed, each once; none of them: both emptied.
#[test]
fn the_projects_view_writes_an_items_flags_and_what_it_waits_for() {
    let a = |m: Value| ask(&area_msg(m));
    let edit = |fields: Value| match a(json!({"op": "itemEdit", "item": "k1", "rev": 2,
        "fields": fields}))
    {
        Ask::ItemEdit { item, fields, rev } => {
            assert_eq!((item.as_str(), rev), ("k1", Some(2)));
            Value::Object(fields)
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(
        edit(
            json!({"flags": [" risky ", "", "--", 3, "Needs Design", "ön-yüz"],
            "blockedBy": [" a1 ", "b2", "a1", "", 7]})
        ),
        json!({"flags": ["risky", "Needs Design", "ön-yüz"], "blockedBy": ["a1", "b2"]})
    );
    assert_eq!(
        edit(json!({"flags": [], "blockedBy": []})),
        json!({"flags": [], "blockedBy": []})
    );
    let many: Vec<String> = (0..30).map(|i| format!("f{i}")).collect();
    assert_eq!(
        edit(json!({"flags": many}))["flags"]
            .as_array()
            .map(Vec::len),
        Some(fa_shell_pane::state::ITEM_FLAGS_MAX)
    );
    // Not lists: nothing the page may write.
    assert_eq!(
        a(json!({"op": "itemEdit", "item": "k1", "fields": {"flags": "risky", "blockedBy": "a1"}})),
        Ask::Nothing
    );

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"id": "p2", "rootId": "r", "items": [
            {"id": "r", "status": "running", "rev": 1},
            {"id": "a1", "parent": "r", "status": "todo", "title": "a", "rev": 1},
            {"id": "k1", "parent": "r", "status": "todo", "title": "w", "rev": 2}]})),
    });
    let out = p.on_page(&area(json!({"op": "itemEdit", "item": "k1", "rev": 2,
        "fields": {"flags": ["risky"], "blockedBy": ["a1"]}})));
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "item.edit",
            &json!({"project": "p2", "item": "k1", "flags": ["risky"], "blockedBy": ["a1"],
                "expectRev": 2, "folders": ["/w"]})
        )
    );
}

/// The projects view's "Sürdür" and "Sohbete git" (`itemContinue`): `item.continue` with the
/// project's folders, one at a time with the item's buttons waiting. The chat in the answer is
/// shown (open, opened again or new); the project is read again only for a new one (its row
/// names it; no file of the item changed, so no `projects.changed` comes). Refused: why, by the item,
/// in Turkish where the pane has words for it (no chat yet, its chat gone, no account known,
/// the account's sign-in), else the hub's.
#[test]
fn the_projects_view_continues_an_items_chat_and_shows_it() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "itemContinue", "item": "k1"})),
        Ask::ItemContinue { item: "k1".into() }
    );
    assert_eq!(a(json!({"op": "itemContinue", "item": " "})), Ask::Nothing);

    let mut p = ShellPane::new("/w", "/v2/tools/");
    let read = calls(&p.start())[1].tag.unwrap();
    p.on_page_ready();
    p.on_hub(HubIn::List(vec![summary()]));
    p.on_hub(HubIn::Reply {
        tag: read,
        result: Ok(json!({"accounts": [{"id": "is", "signedIn": true}]})),
    });
    p.show("hub:3");
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let snap = calls(&out)[0].tag.unwrap();
    // Before its items came: nothing is asked.
    assert!(
        p.on_page(&area(json!({"op": "itemContinue", "item": "k1"})))
            .is_empty()
    );
    let items = json!({"id": "p2", "rootId": "r", "items": [
        {"id": "r", "status": "running", "rev": 1},
        {"id": "k1", "parent": "r", "status": "toReview", "rev": 4,
            "runtime": {"chats": [{"role": "worker", "chat": "w:c9", "started": 1}]}}]});
    p.on_hub(HubIn::Reply {
        tag: snap,
        result: Ok(items.clone()),
    });
    assert!(
        p.on_page(&area(json!({"op": "itemContinue", "item": "nope"})))
            .is_empty()
    );

    let out = p.on_page(&area(json!({"op": "itemContinue", "item": "k1"})));
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let go = calls(&out)[0];
    assert_eq!(
        (go.op, &go.args),
        (
            "item.continue",
            &json!({"project": "p2", "item": "k1", "folders": ["/w"]})
        )
    );
    // While it is asked, neither another nor a status.
    assert!(
        p.on_page(&area(json!({"op": "itemContinue", "item": "k1"})))
            .is_empty()
    );
    assert!(
        p.on_page(&area(
            json!({"op": "itemStatus", "item": "k1", "to": "accepted"})
        ))
        .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: go.tag.unwrap(),
        result: Ok(
            json!({"project": "p2", "item": "k1", "account": "is", "sessionId": "s",
            "nickname": "İş 1", "cwd": "/w/x", "chat": "w:c9", "resumed": "reopened"}),
        ),
    });
    assert!(
        apps(&out).contains(&&App::Show("w:c9".into())),
        "its chat is shown: {out:?}"
    );
    let st = state_of(&out);
    assert_eq!(st["areaData"]["route"], "chat", "{st}");
    // Opened again: no file changed, nothing to read.
    assert!(
        calls(&out).iter().all(|c| c.op != "project.snapshot"),
        "{out:?}"
    );

    // Back in the projects view, a new chat takes the item's session up: its row names it, and
    // no `projects.changed` comes for that; the project is read again.
    let out = p.route(Route::Projects);
    for c in calls(&out) {
        let result = match c.op {
            "project.list" => json!([{"id": "p2", "title": "w", "folder": "/w"}]),
            _ => items.clone(),
        };
        let out = p.on_hub(HubIn::Reply {
            tag: c.tag.unwrap(),
            result: Ok(result),
        });
        for c in calls(&out) {
            p.on_hub(HubIn::Reply {
                tag: c.tag.unwrap(),
                result: Ok(items.clone()),
            });
        }
    }
    let out = p.on_page(&area(json!({"op": "itemContinue", "item": "k1"})));
    let go = calls(&out)[0];
    let out = p.on_hub(HubIn::Reply {
        tag: go.tag.unwrap(),
        result: Ok(json!({"project": "p2", "item": "k1", "account": "is",
            "sessionId": "s", "nickname": "İş 1", "cwd": "/w/x", "chat": "w:c10",
            "resumed": "new"})),
    });
    assert!(apps(&out).contains(&&App::Show("w:c10".into())), "{out:?}");
    let read = calls(&out)[0];
    assert_eq!(
        (read.op, &read.args["project"]),
        ("project.snapshot", &json!("p2"))
    );
    p.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(items.clone()),
    });

    // Back in the projects view, refused: why, by the item, and read again.
    let out = p.route(Route::Projects);
    for c in calls(&out) {
        let result = match c.op {
            "project.list" => json!([{"id": "p2", "title": "w", "folder": "/w"}]),
            _ => items.clone(),
        };
        let out = p.on_hub(HubIn::Reply {
            tag: c.tag.unwrap(),
            result: Ok(result),
        });
        for c in calls(&out) {
            p.on_hub(HubIn::Reply {
                tag: c.tag.unwrap(),
                result: Ok(items.clone()),
            });
        }
    }
    let refused = |p: &mut ShellPane, text: &str, detail: Value| -> Value {
        let out = p.on_page(&area(json!({"op": "itemContinue", "item": "k1"})));
        let c = calls(&out)[0];
        let out = p.on_hub(HubIn::Refused {
            tag: c.tag.unwrap(),
            text: text.into(),
            detail,
        });
        assert!(calls(&out).iter().any(|c| c.op == "project.snapshot"));
        let pj = state_of(&out)["areaData"]["projects"].clone();
        assert_eq!(
            (&pj["writing"], &pj["note"]["item"]),
            (&Value::Null, &json!("k1")),
            "{pj}"
        );
        pj["note"]["text"].clone()
    };
    assert_eq!(
        refused(
            &mut p,
            "this item has no chat yet; start it",
            json!({"code": "item_no_chat", "args": {}})
        ),
        "Bu maddede henüz hiçbir ajan çalışmadı; sürdürülecek sohbet yok. Ajanı başlat."
    );
    assert_eq!(
        refused(
            &mut p,
            "the item's chat is gone and has no session to take up; start it again",
            json!({"code": "item_chat_gone", "args": {}})
        ),
        "Maddenin sohbeti silinmiş ve sürdürülecek oturumu yok. Ajanı yeniden başlat."
    );
    assert_eq!(
        refused(
            &mut p,
            "which account? give account",
            json!({"code": "account_missing", "args": {}})
        ),
        "Maddenin hangi hesapla çalıştığı bilinmiyor; sohbeti sürdürülemez. Ajanı yeniden \
         başlat."
    );
    assert_eq!(
        refused(
            &mut p,
            "not signed in",
            json!({"code": "sign_in_needed", "args": {"account": "is"}})
        ),
        "\"is\" hesabı Claude Code'a giriş yapmamış. Hesaplar'da \"Giriş yap\"a bas; giriş bitince \
         ajanı yeniden başlat."
    );
    // No code: the hub's words.
    assert_eq!(
        refused(&mut p, "something else", json!({})),
        "something else"
    );
}

/// A project's files changed (`projects.changed`): the one shown in the projects view is read
/// again, once; not while a read of it or a status written to it waits, not another project, not
/// in another view.
#[test]
fn the_project_shown_is_read_again_when_its_files_change() {
    let mut p = showing();
    // Not in the projects view: nothing.
    assert!(p.on_hub(HubIn::ProjectChanged("p2".into())).is_empty());
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"},
            {"id": "p1", "title": "o", "folder": "/o"}])),
    });
    let snap = calls(&out)[0].tag.unwrap();
    // Its first read still waits: no second one.
    assert!(p.on_hub(HubIn::ProjectChanged("p2".into())).is_empty());
    let items =
        json!({"id": "p2", "rootId": "r", "items": [{"id": "k1", "status": "todo", "rev": 1}]});
    p.on_hub(HubIn::Reply {
        tag: snap,
        result: Ok(items.clone()),
    });
    // Another project: nothing.
    assert!(p.on_hub(HubIn::ProjectChanged("p1".into())).is_empty());
    // The one shown: read again, with the folders the view gives.
    let out = p.on_hub(HubIn::ProjectChanged("p2".into()));
    let again = calls(&out);
    assert_eq!(again.len(), 1);
    assert_eq!(
        (again[0].op, &again[0].args),
        (
            "project.snapshot",
            &json!({"project": "p2", "folders": ["/w"]})
        )
    );
    // Twice before the answer: once.
    assert!(p.on_hub(HubIn::ProjectChanged("p2".into())).is_empty());
    let out = p.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(
            json!({"id": "p2", "rootId": "r", "items": [{"id": "k1", "status": "done", "rev": 2}]}),
        ),
    });
    assert_eq!(
        state_of(&out)["areaData"]["projects"]["snap"]["items"][0]["status"],
        "done"
    );
    // A status being written: its answer reads it; the event does not.
    p.on_page(&area(
        json!({"op": "itemStatus", "item": "k1", "to": "accepted", "rev": 2}),
    ));
    assert!(p.on_hub(HubIn::ProjectChanged("p2".into())).is_empty());
    // Another view: nothing.
    p.route(Route::Chat);
    assert!(p.on_hub(HubIn::ProjectChanged("p2".into())).is_empty());
}

/// The review (v2's `route: "review"`, the rail's "İnceleme"): each open chat's pages are read
/// for what its agent changed and ran, once until it does something again; the queue is the
/// chats that changed files, the one that did something last first, and the review is the one
/// picked (else the queue's first) with its files line by line and its test commands. The notes
/// go to its agent as one message; "Sohbete dön" shows it in the chats' view.
#[test]
fn the_review_reads_the_open_chats_changes_and_sends_the_notes_to_their_agent() {
    use fa_shell_pane::state::{edit_lines, test_command};
    // An edit's lines: kept, gone, new, numbered from the line the agent said it is at.
    assert_eq!(
        edit_lines("a\nb\nc", "a\nB\nc", Some(10))["lines"],
        json!([{"m": "", "n": 10, "t": "a"}, {"m": "-", "n": 11, "t": "b"},
            {"m": "+", "n": 11, "t": "B"}, {"m": "", "n": 12, "t": "c"}])
    );
    // A new file's from 1; an edit whose line is not known, none.
    assert_eq!(
        edit_lines("", "x\ny", None)["lines"],
        json!([{"m": "+", "n": 1, "t": "x"}, {"m": "+", "n": 2, "t": "y"}])
    );
    assert!(edit_lines("old", "new", None)["lines"][0]["n"].is_null());
    let long = "l\n".repeat(401);
    let e = edit_lines("", &long, None);
    assert_eq!(
        (e["long"].clone(), e["lines"].clone()),
        (json!(true), json!([]))
    );
    for (cmd, is) in [
        ("cargo test -p x", true),
        ("npm run test:unit", true),
        ("node --test a.js", true),
        ("/usr/local/bin/pytest -q", true),
        ("cd app && npx vitest run", true),
        ("cargo build", false),
        ("cd tests && ls", false),
        ("echo latest", false),
    ] {
        assert_eq!(test_command(cmd), is, "{cmd}");
    }

    let edit = |n: u64, path: &str, old: &str, new: &str, line: u64| {
        json!({"kind": "tool", "n": n, "id": format!("i{n}"), "toolKind": "edit",
            "diffs": [{"path": path, "oldText": old, "newText": new}],
            "locations": [{"path": path, "line": line}]})
    };
    let run = |n: u64, cmd: &str, status: &str| {
        json!({"kind": "tool", "n": n, "id": format!("i{n}"), "toolKind": "execute",
            "status": status, "input": {"command": cmd}, "title": format!("`{cmd}`")})
    };
    // Chat 3 shown (it did something last), Chat 4, Chat 5: the review reads all three.
    let mut p = showing_of_three();
    let out = p.on_page(&area(json!({"op": "route", "route": "review"})));
    assert_eq!(state_of(&out)["areaData"]["route"], "review");
    assert_eq!(state_of(&out)["areaData"]["queue"], json!([]));
    let reads: Vec<(String, u32)> = calls(&out)
        .iter()
        .filter(|c| c.op != "project.list")
        .map(|c| {
            assert_eq!(c.op, "chat.page");
            assert_eq!(c.args["limit"], 200);
            (c.args["chat"].as_str().unwrap().to_string(), c.tag.unwrap())
        })
        .collect();
    let mut chats: Vec<&str> = reads.iter().map(|(c, _)| c.as_str()).collect();
    chats.sort_unstable();
    assert_eq!(chats, ["hub:3", "hub:4", "hub:5"]);
    let tag = |chat: &str| reads.iter().find(|(c, _)| c == chat).unwrap().1;
    assert!(
        calls(&p.on_page(&area(json!({"op": "route", "route": "review"})))).is_empty(),
        "none read twice at once"
    );

    // Chat 3 changed nothing: not in the queue.
    p.on_hub(HubIn::Reply {
        tag: tag("hub:3"),
        result: Ok(json!({"items": [{"kind": "agent", "n": 1, "text": "hi"}]})),
    });
    // Chat 4 edited a file and ran its tests (and listed files: not a test).
    let out = p.on_hub(HubIn::Reply {
        tag: tag("hub:4"),
        result: Ok(json!({"items": [
            run(9, "cargo test", "completed"),
            run(8, "ls -la", "completed"),
            edit(7, "/w/src/a.rs", "let x = 1;", "let x = 2;", 3),
        ]})),
    });
    let data = state_of(&out)["areaData"].clone();
    let queue = data["queue"].as_array().unwrap();
    assert_eq!(queue.len(), 1);
    assert_eq!(
        (queue[0]["id"].clone(), queue[0]["files"].clone()),
        (json!("hub:4"), json!(1))
    );
    let r = &data["review"];
    assert_eq!(r["id"], "hub:4");
    assert_eq!(r["name"], "Chat 4");
    assert_eq!(
        (r["add"].clone(), r["del"].clone(), r["count"].clone()),
        (json!(1), json!(1), json!(1))
    );
    assert!(r["item"].is_null(), "no work item yet: no accept or reopen");
    assert_eq!(r["files"][0]["dir"], "src/");
    assert_eq!(r["files"][0]["name"], "a.rs");
    assert_eq!(
        r["files"][0]["edits"],
        json!([{"item": "i7", "index": 0, "long": false, "more": false, "lines": [
            {"m": "-", "n": 3, "t": "let x = 1;"}, {"m": "+", "n": 3, "t": "let x = 2;"}]}])
    );
    assert_eq!(
        r["tests"],
        json!([{"cmd": "cargo test", "status": "completed"}])
    );

    // Chat 5's pages: newest first, to its start; then it is in the queue after Chat 4 (which
    // did something since).
    let out = p.on_hub(HubIn::Reply {
        tag: tag("hub:5"),
        result: Ok(json!({"items": [edit(20, "/w/b.md", "", "yeni", 1)], "nextBefore": 20})),
    });
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "chat.page",
            &json!({"chat": "hub:5", "limit": 200, "before": 20})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"items": [edit(2, "/w/b.md", "eski", "", 1)]})),
    });
    let data = state_of(&out)["areaData"].clone();
    let ids: Vec<&str> = data["queue"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["hub:4", "hub:5"]);
    assert_eq!(
        data["review"]["id"], "hub:4",
        "the queue's first, none picked"
    );

    // Chat 5 picked: no read again (nothing new).
    let out = p.on_page(&area(
        json!({"op": "route", "route": "review", "chat": "hub:5"}),
    ));
    assert!(calls(&out).is_empty());
    let r = state_of(&out)["areaData"]["review"].clone();
    assert_eq!(r["id"], "hub:5");
    // Its two edits of b.md, in order.
    let edits = r["files"][0]["edits"].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert_eq!(edits[0]["item"], "i2");
    assert_eq!(edits[1]["item"], "i20");
    // A chat not open is not reviewed: the pick stays chat 5.
    let out = p.on_page(&area(
        json!({"op": "route", "route": "review", "chat": "hub:9"}),
    ));
    assert_eq!(state_of(&out)["areaData"]["review"]["id"], "hub:5");
    assert_eq!(p.shell().review.pick.as_deref(), Some("hub:5"));

    // Chat 4 did something: only it is read again, once its turn ended (at work, each part of
    // its answer makes its lastActivity new).
    let mut list = p.shell().chats.clone();
    for c in &mut list {
        if c["key"] == "hub:4" {
            c["lastActivity"] = json!(1_700_000_009_000u64);
        }
    }
    assert_eq!(
        list.iter().find(|c| c["key"] == "hub:4").unwrap()["state"],
        "running"
    );
    assert!(
        calls(&p.on_hub(HubIn::List(list.clone()))).is_empty(),
        "not with each part of an answer"
    );
    for c in &mut list {
        if c["key"] == "hub:4" {
            c["state"] = json!("idle");
            c["lastActivity"] = json!(1_700_000_009_500u64);
        }
    }
    let out = p.on_hub(HubIn::List(list.clone()));
    let c = calls(&out);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].args["chat"], "hub:4");

    // The notes go to Chat 5's agent as one message.
    let out = p.on_page(&area(json!({"op": "reviewSend", "chat": "hub:5",
        "text": "İnceleme notlarım:\nb.md:1 — boş kalmasın"})));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "chat.send",
            &json!({"chat": "hub:5", "text": "İnceleme notlarım:\nb.md:1 — boş kalmasın"})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:5"})),
    });
    assert_eq!(apps(&out), vec![&done("chat.send", "hub:5")]);

    // "Sohbete dön": the chats' view, Chat 5 shown; the review reads nothing there.
    let out = p.on_page(&area(json!({"op": "show", "chat": "hub:5"})));
    assert_eq!(state_of(&out)["areaData"]["route"], "chat");
    assert!(apps(&out).contains(&&App::Show("hub:5".into())));
    for c in &mut list {
        if c["key"] == "hub:5" {
            c["lastActivity"] = json!(1_700_000_010_000u64);
        }
    }
    assert!(
        calls(&p.on_hub(HubIn::List(list)))
            .iter()
            .all(|c| c.op != "chat.page"),
        "no review reads outside it"
    );
}

/// A chat a work item's agent works in (its project's `runtime.chats[].chat`) is reviewed as
/// that item: its criteria in the queue, its number, title and status above its changes, and
/// "Kabul et" / "Yeniden aç" while it waits for review, written at the revision read. A
/// reopened item's notes go to its chat; a decision not written says why and reads the item
/// again. The rail counts the queue's files on every page.
#[test]
fn the_review_accepts_or_reopens_the_item_a_chats_agent_works_on() {
    let edit = |n: u64, path: &str| {
        json!({"kind": "tool", "n": n, "id": format!("i{n}"), "toolKind": "edit",
            "diffs": [{"path": path, "oldText": "a", "newText": "b"}],
            "locations": [{"path": path, "line": 3}]})
    };
    let snapshot = |status: &str, rev: u64| {
        json!({"id": "p1", "title": "Uygulama", "folder": "/w", "items": [
            {"id": "ab12cd", "number": "1.2", "title": "Topla", "status": status, "rev": rev,
                "criteria": [{"text": "Toplar", "done": true}, {"text": "Test", "done": false}],
                "runtime": {"chats": [
                    {"chat": "hub:9", "started": 1}, {"chat": "hub:4", "started": 2}]}},
            {"id": "ef34gh", "number": "1.3", "title": "Çarp", "status": "running", "rev": 1,
                "criteria": [], "runtime": {"chats": [{"chat": "hub:5", "started": 3}]}},
            {"id": "broken", "error": "no front matter"},
        ]})
    };
    let mut p = showing_of_three();
    let out = p.on_page(&area(json!({"op": "route", "route": "review"})));
    let list = calls(&out)
        .into_iter()
        .find(|c| c.op == "project.list")
        .expect("the projects the chats work in are read");
    assert_eq!(list.args, json!({"folders": ["/w"]}));
    let pages: Vec<(String, u32)> = calls(&out)
        .iter()
        .filter(|c| c.op == "chat.page")
        .map(|c| (c.args["chat"].as_str().unwrap().to_string(), c.tag.unwrap()))
        .collect();
    // The project a chat works in first, then the others (an item may work elsewhere).
    let out = p.on_hub(HubIn::Reply {
        tag: list.tag.unwrap(),
        result: Ok(json!([{"id": "p2", "folder": "/other"}, {"id": "p1", "folder": "/w"}])),
    });
    let snap = calls(&out);
    let read: Vec<(&str, &Value)> = snap.iter().map(|c| (c.op, &c.args)).collect();
    assert_eq!(
        read,
        [
            (
                "project.snapshot",
                &json!({"project": "p1", "folders": ["/w"]})
            ),
            (
                "project.snapshot",
                &json!({"project": "p2", "folders": ["/w"]})
            )
        ]
    );
    p.on_hub(HubIn::Reply {
        tag: snap[0].tag.unwrap(),
        result: Ok(snapshot("toReview", 4)),
    });
    p.on_hub(HubIn::Reply {
        tag: snap[1].tag.unwrap(),
        result: Ok(json!({"id": "p2", "title": "Öteki", "items": []})),
    });
    let mut out = vec![];
    for (chat, tag) in pages {
        let items = match chat.as_str() {
            "hub:4" => json!([edit(2, "/w/a.rs"), edit(1, "/w/b.rs")]),
            "hub:5" => json!([edit(1, "/w/c.rs")]),
            _ => json!([]),
        };
        out = p.on_hub(HubIn::Reply {
            tag,
            result: Ok(json!({ "items": items })),
        });
    }
    let data = state_of(&out)["areaData"].clone();
    assert_eq!(data["reviewFiles"], 3, "the queue's files");
    let queue = data["queue"].as_array().unwrap();
    assert_eq!(queue[0]["id"], "hub:4");
    assert_eq!(queue[0]["criteria"], json!({"done": 1, "total": 2}));
    assert!(queue[1]["criteria"].is_null(), "an item with none");
    let r = &data["review"];
    assert_eq!(
        r["item"],
        json!({"project": "Uygulama", "id": "ab12cd", "number": "1.2", "title": "Topla",
            "status": "toReview", "rev": 4, "canDecide": true,
            "criteria": [{"text": "Toplar", "done": true}, {"text": "Test", "done": false}]})
    );
    assert_eq!(
        (r["deciding"].clone(), r["note"].clone()),
        (json!(false), Value::Null)
    );

    // Chat 5's item is at work: not decided on.
    let out = p.on_page(&area(
        json!({"op": "route", "route": "review", "chat": "hub:5"}),
    ));
    assert_eq!(
        state_of(&out)["areaData"]["review"]["item"]["canDecide"],
        false
    );
    assert!(
        calls(&p.on_page(&area(
            json!({"op": "reviewDecide", "chat": "hub:5", "decision": "accept"})
        )))
        .is_empty()
    );

    // Accepted at the revision read; once at a time.
    let out = p.on_page(&area(
        json!({"op": "reviewDecide", "chat": "hub:4", "decision": "accept"}),
    ));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "item.accept",
            &json!({"project": "p1", "item": "ab12cd", "folders": ["/w"], "expectRev": 4})
        )
    );
    let accept = c[0].tag.unwrap();
    p.on_page(&area(
        json!({"op": "route", "route": "review", "chat": "hub:4"}),
    ));
    let r = p.shell().review_data();
    assert_eq!(
        (r["deciding"].clone(), r["item"]["canDecide"].clone()),
        (json!(true), json!(false))
    );
    assert!(
        calls(&p.on_page(&area(
            json!({"op": "reviewDecide", "chat": "hub:4", "decision": "accept"})
        )))
        .is_empty()
    );
    // Changed meanwhile (the hub's CONFLICT, its code put beside it): why, in the page's
    // words, and the item read again (not while that read is out).
    let out = p.on_hub(HubIn::Refused {
        tag: accept,
        text: "changed meanwhile (revision 5, not 4)".into(),
        detail: json!({"code": "conflict", "current": {"id": "ab12cd", "rev": 5}}),
    });
    let r = &state_of(&out)["areaData"]["review"];
    assert_eq!(
        r["note"],
        "Madde bu arada değişti; son hâli okundu. Ona bakıp yeniden dene."
    );
    assert_eq!(r["item"]["canDecide"], true);
    // The item as it is now came with it: tried again before the project is read again, it
    // goes at the new revision.
    assert_eq!(r["item"]["rev"], 5);
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "project.snapshot"));
    assert!(p.on_hub(HubIn::ProjectChanged("p1".into())).is_empty());
    let out = p.on_page(&area(
        json!({"op": "reviewDecide", "chat": "hub:4", "decision": "accept"}),
    ));
    let again = calls(&out);
    assert_eq!(
        (again[0].op, &again[0].args["expectRev"]),
        ("item.accept", &json!(5))
    );
    p.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Err("the hub is gone".into()),
    });
    p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(snapshot("toReview", 5)),
    });

    // Reopened with the notes: they go to its chat as well (the hub only logs them).
    let out = p.on_page(&area(json!({"op": "reviewDecide", "chat": "hub:4",
        "decision": "reopen", "text": "a.rs:3 — boş kalmasın"})));
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        (
            "item.reopen",
            &json!({"project": "p1", "item": "ab12cd", "folders": ["/w"], "expectRev": 5,
                "comment": "a.rs:3 — boş kalmasın"})
        )
    );
    // The hub sent the comment to the item's chat (#853): the pane sends nothing, says nothing.
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(
            json!({"project": "p1", "id": "ab12cd", "status": "reopened", "rev": 6,
            "sent": {"chat": "hub:4", "resumed": "open"}}),
        ),
    });
    assert!(state_of(&out)["areaData"]["review"]["note"].is_null());
    let c = calls(&out);
    assert_eq!(
        c.iter().map(|c| c.op).collect::<Vec<_>>(),
        ["project.snapshot"]
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(snapshot("reopened", 6)),
    });
    let item = &state_of(&out)["areaData"]["review"]["item"];
    assert_eq!(
        (item["status"].clone(), item["canDecide"].clone()),
        (json!("reopened"), json!(false))
    );

    // The project changed elsewhere: read again; one the review does not read, not.
    assert_eq!(
        calls(&p.on_hub(HubIn::ProjectChanged("p1".into())))[0].op,
        "project.snapshot"
    );
    assert!(p.on_hub(HubIn::ProjectChanged("p3".into())).is_empty());

    // A chat in a folder not asked about: its projects are read again.
    let mut list = p.shell().chats.clone();
    let mut other = summary_of("hub:6");
    other["folder"] = json!("/other");
    list.push(other);
    let out = p.on_hub(HubIn::List(list.clone()));
    assert!(calls(&out).iter().any(|c| c.op == "project.list"));
    assert!(
        calls(&p.on_hub(HubIn::List(list.clone())))
            .iter()
            .all(|c| c.op != "project.list"),
        "not again while out"
    );

    // The rail's count stays on the other pages.
    let out = p.on_page(&area(json!({"op": "route", "route": "projects"})));
    assert_eq!(state_of(&out)["areaData"]["reviewFiles"], 3);
}

/// A project an agent made (`projects.created`, to the app only): the page is told
/// (`made`: v2's notice), the same project once, the newest few, an event without the project
/// or its folder not; where its files are is read (`project.snapshot`'s `dir`, for its "Sil").
/// "Aç" (`madeOpen`) shows the projects view on it, read from the hub, and the notice goes;
/// "Kapat" (`madeClose`) only takes it away. The projects view shown reads its list again when
/// one is made.
#[test]
fn a_project_an_agent_made_is_told_until_opened_or_closed() {
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.on_page_ready();
    let made = |n: u32| {
        json!({"project": format!("p{n}"), "title": format!("İş {n}"), "folder": format!("/w/f{n}"),
            "personal": false, "by": {"chat": format!("hub:{n}"), "nickname": format!("Ajan {n}")}})
    };
    let out = p.on_hub(HubIn::ProjectCreated(made(1)));
    assert_eq!(
        state_of(&out)["made"],
        json!([{"project": "p1", "title": "İş 1", "folder": "/w/f1", "by": "Ajan 1"}])
    );
    // Where its files are: read, kept with it; a project unread keeps none.
    let c = calls(&out);
    assert_eq!(c.len(), 1, "only its files' place read on the chats' view");
    assert_eq!(
        (c[0].op, &c[0].args["project"]),
        ("project.snapshot", &json!("p1"))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"id": "p1", "dir": "/w/f1/.faustian/project", "items": []})),
    });
    assert_eq!(state_of(&out)["made"][0]["dir"], "/w/f1/.faustian/project");
    // No nickname: the chat's key; no title: the id. Without the project or the folder: none.
    let mut bare = made(2);
    bare["by"] = json!({"chat": "hub:2"});
    bare["title"] = json!("  ");
    let out = p.on_hub(HubIn::ProjectCreated(bare));
    assert_eq!(
        state_of(&out)["made"][1],
        json!({"project": "p2", "title": "p2", "folder": "/w/f2", "by": "hub:2"})
    );
    // Its place not read (the hub refused): none, nothing else.
    let tag = calls(&out)[0].tag.unwrap();
    assert!(
        p.on_hub(HubIn::Reply {
            tag,
            result: Err("no such project".into())
        })
        .is_empty()
    );
    for bad in [
        json!({"folder": "/x"}),
        json!({"project": "p9"}),
        json!(null),
    ] {
        assert!(p.on_hub(HubIn::ProjectCreated(bad)).is_empty());
    }
    // The same project again: once, the newest; more than five: the newest five.
    let out = p.on_hub(HubIn::ProjectCreated(made(1)));
    let ids = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|m| m["project"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(ids(&state_of(&out)["made"]), ["p2", "p1"]);
    let mut out = vec![];
    for n in 3..=7 {
        out = p.on_hub(HubIn::ProjectCreated(made(n)));
    }
    assert_eq!(ids(&state_of(&out)["made"]), ["p3", "p4", "p5", "p6", "p7"]);

    // "Kapat": that one goes, nothing read; a project not told of: nothing.
    let out = p.on_page(&area(json!({"op": "madeClose", "project": "p3"})));
    assert!(calls(&out).is_empty());
    assert_eq!(ids(&state_of(&out)["made"]), ["p4", "p5", "p6", "p7"]);
    assert!(
        p.on_page(&area(json!({"op": "madeClose", "project": "p3"})))
            .is_empty()
    );
    assert!(
        p.on_page(&area(json!({"op": "madeOpen", "project": "p1"})))
            .is_empty()
    );

    // "Aç": the projects view, its list read, that project picked once it is in it.
    let out = p.on_page(&area(json!({"op": "madeOpen", "project": "p5"})));
    let st = state_of(&out);
    assert_eq!(st["areaData"]["route"], "projects");
    assert_eq!(ids(&st["made"]), ["p4", "p6", "p7"]);
    let c = calls(&out);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].op, "project.list");
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!([{"id": "p0", "title": "Burada", "folder": "/w"},
            {"id": "p5", "title": "İş 5", "folder": "/w/f5"}])),
    });
    assert_eq!(state_of(&out)["areaData"]["projects"]["pick"], "p5");
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args["project"]),
        ("project.snapshot", &json!("p5"))
    );

    // Made while the projects view shows: its list read again.
    let out = p.on_hub(HubIn::ProjectCreated(made(8)));
    let ops: Vec<_> = calls(&out).iter().map(|c| c.op).collect();
    assert_eq!(ops, ["project.snapshot", "project.list"]);
}

/// A made project's "Sil", once the user said yes in the page (`madeDelete`): the hub's
/// `project.delete`, one at a time; deleted, its notice goes and the projects view shows it no
/// more (its pick too); refused, why in its notice, in the user's language, and "Sil" again.
#[test]
fn a_made_projects_delete_goes_to_the_hub_and_says_a_refusal() {
    assert_eq!(
        ask(&area_msg(json!({"op": "madeDelete", "project": "p1"}))),
        Ask::MadeDelete("p1".into())
    );
    assert_eq!(ask(&area_msg(json!({"op": "madeDelete"}))), Ask::Nothing);
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.on_page_ready();
    for n in 1..=2 {
        p.on_hub(HubIn::ProjectCreated(json!({"project": format!("p{n}"),
            "title": format!("İş {n}"), "folder": format!("/w/f{n}"),
            "by": {"chat": "hub:1", "nickname": "Ajan"}})));
    }
    assert!(
        p.on_page(&area(json!({"op": "madeDelete", "project": "p9"})))
            .is_empty()
    );
    let out = p.on_page(&area(json!({"op": "madeDelete", "project": "p1"})));
    assert_eq!(state_of(&out)["made"][0]["deleting"], true);
    let c = calls(&out);
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].op, &c[0].args["project"]),
        ("project.delete", &json!("p1"))
    );
    // Once: pressed again while it waits, nothing.
    assert!(
        p.on_page(&area(json!({"op": "madeDelete", "project": "p1"})))
            .is_empty()
    );
    // Refused: why, in its notice; it waits no more.
    let out = p.on_hub(HubIn::Refused {
        tag: c[0].tag.unwrap(),
        text: "project p1: its files are not where Faustian keeps a project's".into(),
        detail: json!({"code": "project_delete_outside", "args": {"project": "p1"}}),
    });
    let m = &state_of(&out)["made"][0];
    let tr = fa_shell_pane::state::language() == fa_shell_pane::state::Lang::Tr;
    let why = if tr {
        "Projenin dosyaları Faustian'ın bir projeyi tuttuğu yerde değil; hiçbir şey silinmedi."
    } else {
        "project p1: its files are not where Faustian keeps a project's"
    };
    assert_eq!((&m["deleting"], &m["error"]), (&Value::Null, &json!(why)));
    for (code, words) in [
        (
            "project_delete_ui_only",
            "İzin yok: projeleri yalnız kullanıcı siler.",
        ),
        ("project_missing", "Bu proje artık yok."),
    ] {
        let detail = json!({"code": code, "args": {"project": "p1"}});
        assert_eq!(
            fa_shell_pane::state::project_delete_refusal_in(
                fa_shell_pane::state::Lang::Tr,
                &detail
            )
            .as_deref(),
            Some(words)
        );
        assert_eq!(
            fa_shell_pane::state::project_delete_refusal_in(
                fa_shell_pane::state::Lang::En,
                &detail
            ),
            None
        );
    }

    // Again, on the projects view with it picked: deleted, the notice goes, the pick too, the
    // list read again.
    let out = p.on_page(&area(json!({"op": "madeOpen", "project": "p2"})));
    let list = calls(&out)[0].tag.unwrap();
    p.on_hub(HubIn::Reply {
        tag: list,
        result: Ok(json!([{"id": "p2", "title": "İş 2", "folder": "/w/f2"},
            {"id": "p1", "title": "İş 1", "folder": "/w/f1"}])),
    });
    p.on_hub(HubIn::ProjectCreated(
        json!({"project": "p2", "title": "İş 2",
        "folder": "/w/f2", "by": {"nickname": "Ajan"}}),
    ));
    let out = p.on_page(&area(json!({"op": "madeDelete", "project": "p2"})));
    let c = calls(&out);
    assert_eq!(c[0].op, "project.delete");
    assert!(
        state_of(&out)["made"][0]["error"].is_string(),
        "p1's why stays"
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"id": "p2", "folder": "/w/f2"})),
    });
    let st = state_of(&out);
    assert_eq!(
        st["made"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["project"].clone())
            .collect::<Vec<_>>(),
        [json!("p1")]
    );
    assert_eq!(st["areaData"]["projects"]["pick"], Value::Null);
    assert_eq!(calls(&out)[0].op, "project.list");
    // Its `projects.changed` after: nothing read for a project not shown.
    assert!(p.on_hub(HubIn::ProjectChanged("p2".into())).is_empty());
}

/// The projects view adds an item ("Yeni madde", "Alt iş ekle": `itemAdd`) under one of the
/// project's items, the title trimmed, with the hub's `items.create`; made, `made` names it for
/// the page to pick, and the project is read again. "Sil" (`itemDelete`) deletes one, one that
/// could not be read too, never the goal, the items under it when asked. Refused: why, by the
/// item asked about, in Turkish where the pane has words for it.
#[test]
fn the_projects_view_adds_and_deletes_items() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "itemAdd", "parent": "r", "title": "  Yeni iş  "})),
        Ask::ItemAdd {
            parent: "r".into(),
            title: "Yeni iş".into()
        }
    );
    let long = "x".repeat(300);
    assert_eq!(
        a(json!({"op": "itemAdd", "parent": "r", "title": long})),
        Ask::ItemAdd {
            parent: "r".into(),
            title: "x".repeat(fa_shell_pane::state::ITEM_TITLE_MAX)
        }
    );
    for m in [
        json!({"op": "itemAdd", "parent": "r", "title": "  "}),
        json!({"op": "itemAdd", "title": "a"}),
        json!({"op": "itemDelete"}),
    ] {
        assert_eq!(a(m), Ask::Nothing);
    }
    assert_eq!(
        a(json!({"op": "itemDelete", "item": "k1", "withChildren": true})),
        Ask::ItemDelete {
            item: "k1".into(),
            with_children: true
        }
    );
    assert_eq!(
        a(json!({"op": "itemDelete", "item": "k1", "withChildren": "yes"})),
        Ask::ItemDelete {
            item: "k1".into(),
            with_children: false
        }
    );

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let snap = json!({"id": "p2", "rootId": "r", "items": [
        {"id": "r", "status": "running", "rev": 1},
        {"id": "k1", "parent": "r", "status": "todo", "title": "w", "rev": 4},
        {"id": "bad", "error": "x"}]});
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(snap.clone()),
    });
    // Under an item it has not, or one that could not be read: nothing. The goal is not deleted.
    for m in [
        json!({"op": "itemAdd", "parent": "nope", "title": "a"}),
        json!({"op": "itemAdd", "parent": "bad", "title": "a"}),
        json!({"op": "itemDelete", "item": "r"}),
        json!({"op": "itemDelete", "item": "nope"}),
    ] {
        assert!(p.on_page(&area(m)).is_empty());
    }
    let out = p.on_page(&area(
        json!({"op": "itemAdd", "parent": "k1", "title": "Alt"}),
    ));
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "items.create",
            &json!({"project": "p2", "parent": "k1", "items": [{"title": "Alt"}],
                "folders": ["/w"]})
        )
    );
    // One at a time.
    assert!(
        p.on_page(&area(json!({"op": "itemDelete", "item": "k1"})))
            .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"items": [{"id": "n3w000", "title": "Alt", "number": "1.1"}]})),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!(
        (&pj["writing"], &pj["made"], &pj["note"]),
        (&Value::Null, &json!("n3w000"), &Value::Null)
    );
    let again = calls(&out)[0];
    assert_eq!(again.op, "project.snapshot");
    p.on_hub(HubIn::Reply {
        tag: again.tag.unwrap(),
        result: Ok(snap),
    });

    // One that could not be read is deleted too; the items under one when asked.
    let out = p.on_page(&area(json!({"op": "itemDelete", "item": "bad"})));
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "item.delete",
            &json!({"project": "p2", "item": "bad", "withChildren": false, "folders": ["/w"]})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"deleted": ["bad"]})),
    });
    assert_eq!(calls(&out)[0].op, "project.snapshot");

    // Refused: the hub's code in the page's words, by the item.
    let out = p.on_page(&area(json!({"op": "itemDelete", "item": "k1"})));
    let c = calls(&out)[0];
    let out = p.on_hub(HubIn::Refused {
        tag: c.tag.unwrap(),
        text: "it has 2 items under it; give withChildren to delete them too".into(),
        detail: json!({"code": "item_has_children", "args": {"count": 2}}),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    let text = if fa_shell_pane::state::language() == fa_shell_pane::state::Lang::En {
        "it has 2 items under it; give withChildren to delete them too"
    } else {
        "Altında 2 madde var; onlarla birlikte silinmeli."
    };
    assert_eq!(pj["note"], json!({"item": "k1", "text": text}));
    // Gone since the page read the project: the hub's `item_unknown {ref}`, and read again.
    let out = p.on_page(&area(json!({"op": "itemDelete", "item": "k1"})));
    let c = calls(&out)[0];
    let out = p.on_hub(HubIn::Refused {
        tag: c.tag.unwrap(),
        text: "no item k1".into(),
        detail: json!({"code": "item_unknown", "args": {"ref": "k1"}}),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    let text = if fa_shell_pane::state::language() == fa_shell_pane::state::Lang::En {
        "no item k1"
    } else {
        "\"k1\" diye bir madde bu projede yok; bu arada silinmiş olabilir."
    };
    assert_eq!(pj["note"], json!({"item": "k1", "text": text}));
    assert_eq!(calls(&out)[0].op, "project.snapshot");
    assert_eq!(
        fa_shell_pane::state::item_add_refusal_in(
            fa_shell_pane::state::Lang::Tr,
            &json!({"code": "item_goal_kept", "args": {}})
        )
        .as_deref(),
        Some("Projenin hedefi silinemez.")
    );
}

/// "Yeni proje" (v2's questions): "Klasör seç…" (`projectFolder`) opens the window's picker,
/// whose folder is the new project's (not a new agent's); "Oluştur" (`projectCreate`) is the
/// hub's `project.create`, one at a time. Made: shown, said once, the list read again. Not
/// made: why, in Turkish where the pane has words for it (v2's English words, or their codes).
#[test]
fn the_projects_view_makes_a_project() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(a(json!({"op": "projectFolder"})), Ask::ProjectFolder);
    assert_eq!(
        a(
            json!({"op": "projectCreate", "folder": " /w/new ", "title": "  Yeni  ",
            "goal": "  Bir hedef ", "baseBranch": " dev ", "personal": true})
        ),
        Ask::ProjectCreate {
            folder: "/w/new".into(),
            title: "Yeni".into(),
            goal: "Bir hedef".into(),
            base_branch: Some("dev".into()),
            personal: true
        }
    );
    assert_eq!(
        a(
            json!({"op": "projectCreate", "folder": "/w/new", "title": "x".repeat(300),
            "baseBranch": " ", "personal": "yes"})
        ),
        Ask::ProjectCreate {
            folder: "/w/new".into(),
            title: "x".repeat(fa_shell_pane::state::PROJECT_TITLE_MAX),
            goal: String::new(),
            base_branch: None,
            personal: false
        }
    );
    for m in [
        json!({"op": "projectCreate", "folder": "/w/new", "title": " "}),
        json!({"op": "projectCreate", "title": "Yeni"}),
    ] {
        assert_eq!(a(m), Ask::Nothing);
    }

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let again = calls(&out)[0];
    assert_eq!(again.op, "project.snapshot");
    p.on_hub(HubIn::Reply {
        tag: again.tag.unwrap(),
        result: Ok(json!({"id": "p2", "rootId": "r", "items": []})),
    });

    // "Klasör seç…": the picker; given up, nothing; picked, the new project's folder only.
    let out = p.on_page(&area(json!({"op": "projectFolder"})));
    assert_eq!(apps(&out), vec![&App::PickFolder]);
    assert!(p.folder_picked(None).is_empty());
    let out = p.on_page(&area(json!({"op": "projectFolder"})));
    assert_eq!(apps(&out), vec![&App::PickFolder]);
    let out = p.folder_picked(Some("/w/new".into()));
    assert_eq!(
        state_of(&out)["areaData"]["projects"]["newFolder"],
        "/w/new"
    );
    assert!(
        posts(&out).iter().all(|e| e.t != "shell.pageMsg"),
        "no new agent's place"
    );
    // The next pick is a new agent's again.
    let out = p.folder_picked(Some("/w/other".into()));
    assert_eq!(page_msg(&out)["msg"]["op"], "newPlace");

    // Refused: why, in Turkish where the pane has words for it.
    let made = |p: &mut ShellPane| {
        let out = p.on_page(&area(json!({"op": "projectCreate", "folder": "/w/new",
            "title": "Yeni", "goal": "Hedef", "personal": false})));
        let c = calls(&out)[0];
        assert_eq!(
            (c.op, &c.args),
            (
                "project.create",
                &json!({"folder": "/w/new", "title": "Yeni", "goal": "Hedef", "personal": false})
            )
        );
        assert_eq!(state_of(&out)["areaData"]["projects"]["creating"], true);
        // One at a time.
        assert!(
            p.on_page(&area(json!({"op": "projectCreate", "folder": "/w/new",
            "title": "Yeni"})))
                .is_empty()
        );
        c.tag.unwrap()
    };
    // As the hub refuses it (dvvkc0's code, with the project already there).
    let tag = made(&mut p);
    let out = p.on_hub(HubIn::Refused {
        tag,
        text: "this folder already has a project".into(),
        detail: json!({"code": "project_exists", "args": {"folder": "/w/new", "id": "p2"}}),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    let text = if fa_shell_pane::state::language() == fa_shell_pane::state::Lang::En {
        "this folder already has a project"
    } else {
        "Bu klasörde zaten bir proje var. Listeden seç ya da başka bir klasör seç."
    };
    assert_eq!(pj["createNote"], text);
    assert_eq!(pj["creating"], false);
    assert_eq!(pj["newFolder"], "/w/new", "the questions stay as they were");
    assert_eq!(pj["pick"], "p2");
    assert_eq!(pj["createExists"], "p2", "the page may offer to open it");
    // The hub's error with no code (its English words): said the same.
    let tag = made(&mut p);
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("the folder does not exist".into()),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    let text = if fa_shell_pane::state::language() == fa_shell_pane::state::Lang::En {
        "the folder does not exist"
    } else {
        "Bu klasör yok. Başka bir klasör seç."
    };
    assert_eq!(pj["createNote"], text);
    assert_eq!(pj["createAnswers"], 2);
    assert_eq!(
        pj["createExists"],
        Value::Null,
        "only for the answer that named one"
    );

    // Made: picked and shown (its snapshot is the answer), said once; the list read again.
    let tag = made(&mut p);
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(
            json!({"id": "p9", "title": "Yeni", "folder": "/w/new", "rootId": "g",
            "items": [{"id": "g", "title": "Yeni", "parent": null}]}),
        ),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!(pj["pick"], "p9");
    assert_eq!(pj["snap"]["rootId"], "g");
    assert_eq!(
        pj["created"],
        json!({"id": "p9", "title": "Yeni", "restored": false})
    );
    assert_eq!(pj["createNote"], Value::Null);
    assert_eq!(pj["newFolder"], Value::Null);
    let list = calls(&out)[0];
    assert_eq!(list.op, "project.list");
    let out = p.on_hub(HubIn::Reply {
        tag: list.tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"},
            {"id": "p9", "title": "Yeni", "folder": "/w/new"}])),
    });
    assert_eq!(state_of(&out)["areaData"]["projects"]["pick"], "p9");

    // The words by their codes, and v2's English the hub gives.
    let tr = |detail: Value, text: &str| {
        fa_shell_pane::state::project_create_refusal_in(
            fa_shell_pane::state::Lang::Tr,
            &detail,
            text,
        )
    };
    assert_eq!(
        tr(json!({}), "the folder does not exist").as_deref(),
        Some("Bu klasör yok. Başka bir klasör seç.")
    );
    assert_eq!(
        tr(json!({}), "a project needs a title").as_deref(),
        Some("Bir başlık gerekli.")
    );
    assert_eq!(
        tr(json!({"code": "project_exists"}), "").as_deref(),
        Some("Bu klasörde zaten bir proje var. Listeden seç ya da başka bir klasör seç.")
    );
    assert_eq!(
        tr(json!({"code": "project_create_ui_only"}), "").as_deref(),
        Some("Proje yalnız Faustian uygulamasından açılabilir.")
    );
    // The code first: the words follow it, whatever the text.
    assert_eq!(
        tr(
            json!({"code": "project_folder_missing", "args": {"folder": "/x"}}),
            ""
        )
        .as_deref(),
        Some("Bu klasör yok. Başka bir klasör seç.")
    );
    assert_eq!(
        tr(
            json!({"code": "project_title_needed", "args": {}}),
            "the disk is full"
        )
        .as_deref(),
        Some("Bir başlık gerekli.")
    );
    assert_eq!(tr(json!({}), "the disk is full"), None);

    // An agent's (the user's "Yeni proje" never gets them): by their codes too.
    assert_eq!(
        tr(
            json!({"code": "project_create_off", "args": {}}),
            "agents may not"
        )
        .as_deref(),
        Some("Ajanların proje açması kapalı; Ayarlar'dan açılabilir.")
    );
    assert_eq!(
        tr(
            json!({"code": "project_create_outside", "args": {"folder": "/x", "cwd": "/w"}}),
            "an agent creates a project only in its own folder"
        )
        .as_deref(),
        Some(
            "Bu klasör ajanın klasörünün dışında. Ajan yalnız kendi klasöründe, onun içindeki bir klasörde ya da ulaşabildiği bir sohbetin klasöründe proje açabilir."
        )
    );
    assert_eq!(
        tr(json!({"code": "project_create_home"}), "").as_deref(),
        Some("Ev klasörünün kendisi proje yapılamaz.")
    );
    assert_eq!(
        tr(json!({"code": "project_create_data"}), "").as_deref(),
        Some("Bu klasör Faustian'ın kendi verisi; proje yapılamaz.")
    );
    // English: the hub's own words.
    assert_eq!(
        fa_shell_pane::state::project_create_refusal_in(
            fa_shell_pane::state::Lang::En,
            &json!({"code": "project_create_outside"}),
            "x",
        ),
        None
    );
}

/// A planner's drafts (v2's "Planı kabul et", "Taslakları sil": `planAccept`, `planDiscard`)
/// are the hub's `plan.accept` and `plan.discard` of the item they are under (the goal too),
/// one write at a time; then the project is read again. Refused: why, by the item.
#[test]
fn the_projects_view_accepts_or_discards_a_plans_drafts() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "planAccept", "item": " r "})),
        Ask::Plan {
            item: "r".into(),
            accept: true
        }
    );
    assert_eq!(
        a(json!({"op": "planDiscard", "item": "k1"})),
        Ask::Plan {
            item: "k1".into(),
            accept: false
        }
    );
    assert_eq!(a(json!({"op": "planAccept", "item": " "})), Ask::Nothing);

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let snap = json!({"id": "p2", "rootId": "r", "items": [
        {"id": "r", "title": "Goal"},
        {"id": "k1", "title": "Phase", "parent": "r"},
        {"id": "d1", "title": "Draft", "parent": "k1", "draft": true},
        {"id": "bad", "error": "no front matter"}]});
    let again = calls(&out)[0];
    p.on_hub(HubIn::Reply {
        tag: again.tag.unwrap(),
        result: Ok(snap.clone()),
    });
    // Not an item it has, nor one that could not be read.
    for item in ["nope", "bad"] {
        assert!(
            p.on_page(&area(json!({"op": "planAccept", "item": item})))
                .is_empty()
        );
    }
    let out = p.on_page(&area(json!({"op": "planAccept", "item": "k1"})));
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "plan.accept",
            &json!({"project": "p2", "item": "k1", "folders": ["/w"]})
        )
    );
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    // One write at a time.
    assert!(
        p.on_page(&area(json!({"op": "planDiscard", "item": "r"})))
            .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"items": 1})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["projects"]["writing"],
        Value::Null
    );
    assert_eq!(calls(&out)[0].op, "project.snapshot");

    // The goal's: every draft of the project, deleted; refused, why by it.
    let out = p.on_page(&area(json!({"op": "planDiscard", "item": "r"})));
    let c = calls(&out)[0];
    assert_eq!(c.op, "plan.discard");
    assert_eq!(c.args["item"], "r");
    let out = p.on_hub(HubIn::Refused {
        tag: c.tag.unwrap(),
        text: "no item r".into(),
        detail: json!({"code": "item_unknown", "args": {"ref": "r"}}),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    let text = if fa_shell_pane::state::language() == fa_shell_pane::state::Lang::En {
        "no item r"
    } else {
        "\"r\" diye bir madde bu projede yok; bu arada silinmiş olabilir."
    };
    assert_eq!(pj["note"], json!({"item": "r", "text": text}));
    assert_eq!(calls(&out)[0].op, "project.snapshot");
}

/// The detail's "Bir ajanla planla" / "Parçala" (`planStart`) and "Bir ajana incelet"
/// (`reviewStart`) with the account picked: the hub's `plan.start` or `review.start` (a
/// reviewer's `mayAccept` said either way); a planner never with no account, a reviewer with
/// none for the item's own `reviewAccount` (the hub's); never for an item the project has not,
/// nor while another write is under way. Started: its chat is shown and the project read
/// again; refused: why, by the item. Each answer is counted (`startAnswers`).
#[test]
fn the_projects_view_starts_an_items_planner_or_reviewer() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "planStart", "item": " r ", "account": "w"})),
        Ask::HelperStart {
            item: "r".into(),
            review: false,
            account: "w".into(),
            may_accept: false
        }
    );
    assert_eq!(
        a(json!({"op": "reviewStart", "item": "k1", "account": "o", "mayAccept": true})),
        Ask::HelperStart {
            item: "k1".into(),
            review: true,
            account: "o".into(),
            may_accept: true
        }
    );
    // A planner never decides; with no account, nothing; a reviewer, the item's own.
    assert_eq!(
        a(json!({"op": "planStart", "item": "r", "account": "w", "mayAccept": true})),
        Ask::HelperStart {
            item: "r".into(),
            review: false,
            account: "w".into(),
            may_accept: false
        }
    );
    assert_eq!(a(json!({"op": "planStart", "item": "r"})), Ask::Nothing);
    assert_eq!(
        a(json!({"op": "reviewStart", "item": "r", "account": " "})),
        Ask::HelperStart {
            item: "r".into(),
            review: true,
            account: String::new(),
            may_accept: false
        }
    );

    let mut p = showing();
    let list = json!([{"id": "p2", "title": "w", "folder": "/w"}]);
    let snap = json!({"id": "p2", "rootId": "r", "items": [
        {"id": "r", "title": "Goal"},
        {"id": "k1", "title": "Done", "parent": "r", "status": "done"},
        {"id": "bad", "error": "no front matter"}]});
    let open = |p: &mut ShellPane| -> Value {
        let out = p.route(Route::Projects);
        let mut last = Value::Null;
        for c in calls(&out) {
            let result = if c.op == "project.list" {
                list.clone()
            } else {
                snap.clone()
            };
            let out = p.on_hub(HubIn::Reply {
                tag: c.tag.unwrap(),
                result: Ok(result),
            });
            for c in calls(&out) {
                let out = p.on_hub(HubIn::Reply {
                    tag: c.tag.unwrap(),
                    result: Ok(snap.clone()),
                });
                last = state_of(&out)["areaData"]["projects"].clone();
            }
        }
        last
    };
    assert_eq!(open(&mut p)["startAnswers"], 0);
    for item in ["nope", "bad"] {
        assert!(
            p.on_page(&area(
                json!({"op": "planStart", "item": item, "account": "w"})
            ))
            .is_empty()
        );
    }
    let out = p.on_page(&area(
        json!({"op": "planStart", "item": "r", "account": "w"}),
    ));
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "plan.start",
            &json!({"project": "p2", "item": "r", "account": "w", "folders": ["/w"]})
        )
    );
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "r");
    // One at a time.
    assert!(
        p.on_page(&area(
            json!({"op": "reviewStart", "item": "k1", "account": "o"})
        ))
        .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(
            json!({"project": "p2", "item": "r", "chat": "w:c7", "nickname": "Planlayıcı",
            "role": "planner"}),
        ),
    });
    assert!(
        apps(&out).contains(&&App::Show("w:c7".into())),
        "its chat is shown: {out:?}"
    );
    assert_eq!(state_of(&out)["areaData"]["route"], "chat");
    assert_eq!(calls(&out)[0].op, "project.snapshot");
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(snap.clone()),
    });

    // The reviewer's, refused: why, by the item; counted all the same.
    assert_eq!(open(&mut p)["startAnswers"], 1);
    let out = p.on_page(&area(
        json!({"op": "reviewStart", "item": "k1", "account": "o", "mayAccept": false}),
    ));
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "review.start",
            &json!({"project": "p2", "item": "k1", "account": "o", "mayAccept": false,
                "folders": ["/w"]})
        )
    );
    let out = p.on_hub(HubIn::Refused {
        tag: c.tag.unwrap(),
        text: "no item k1".into(),
        detail: json!({"code": "item_unknown", "args": {"ref": "k1"}}),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    let text = if fa_shell_pane::state::language() == fa_shell_pane::state::Lang::En {
        "no item k1"
    } else {
        "\"k1\" diye bir madde bu projede yok; bu arada silinmiş olabilir."
    };
    assert_eq!(pj["note"], json!({"item": "k1", "text": text}));
    assert_eq!(pj["startAnswers"], 2);
    assert_eq!(pj["writing"], Value::Null);
    // A reviewer on the item's own reviewAccount: no account goes.
    let out = p.on_page(&area(json!({"op": "reviewStart", "item": "k1"})));
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "review.start",
            &json!({"project": "p2", "item": "k1", "mayAccept": false, "folders": ["/w"]})
        )
    );
}

/// A planner's draft versions on the projects view (v2's Planla): an item's versions read once
/// (`planVersions`), its drafts kept as a version when they are a new one and its planner is not
/// in a turn, what the page shows of them, and "Geri al" (`planUndo`): the drafts deleted, the
/// version before made again as drafts, the last version forgotten, the project read again.
#[test]
fn the_projects_view_keeps_a_plans_versions_and_goes_back_one() {
    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    let draft = |id: &str, title: &str, order: &str| {
        json!({"id": id, "title": title, "parent": "k1", "order": order, "draft": true,
            "criteria": [{"text": "works", "done": false}], "blockedBy": []})
    };
    let snap = |drafts: Vec<Value>, planner: &str| {
        let mut items = vec![
            json!({"id": "r", "title": "Goal"}),
            json!({"id": "k1", "title": "Phase", "parent": "r",
                "runtime": {"chats": [{"role": "planner", "chat": planner}]}}),
        ];
        items.extend(drafts);
        json!({"id": "p2", "rootId": "r", "items": items})
    };
    let one = snap(vec![draft("d1", "One", "a")], "w:p");
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(one.clone()),
    });
    let out = p.on_page(&area(json!({"op": "planVersions", "item": "k1"})));
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "plan.versions",
            &json!({"project": "p2", "item": "k1", "folders": ["/w"]})
        )
    );
    // Once.
    assert!(
        p.on_page(&area(json!({"op": "planVersions", "item": "k1"})))
            .is_empty()
    );
    // None kept yet: the drafts are kept as the first.
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"versions": []})),
    });
    let save = calls(&out)[0];
    assert_eq!(save.op, "plan.saveVersion");
    let first = json!([{"key": "d1", "title": "One", "description": "", "size": "",
        "criteria": ["works"], "after": [], "children": []}]);
    assert_eq!(save.args["items"], first);
    assert_eq!(
        state_of(&out)["areaData"]["projects"]["plans"]["k1"]["version"],
        1
    );
    let out = p.on_hub(HubIn::Reply {
        tag: save.tag.unwrap(),
        result: Ok(json!({"versions": [{"at": "t1", "items": first}]})),
    });
    let plan = state_of(&out)["areaData"]["projects"]["plans"]["k1"].clone();
    assert_eq!(
        (plan["version"].clone(), plan["canUndo"].clone()),
        (json!(1), json!(false))
    );

    // The planner wrote another draft while in its turn: kept once the turn is over.
    p.on_hub(HubIn::List(vec![json!({"key": "w:p", "state": "running"})]));
    let two = snap(
        vec![draft("d1", "One", "a"), draft("d2", "Two", "b")],
        "w:p",
    );
    let out = p.on_hub(HubIn::ProjectChanged("p2".into()));
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(two.clone()),
    });
    assert!(
        calls(&out).iter().all(|c| c.op != "plan.saveVersion"),
        "not while its planner is in a turn"
    );
    let plan = state_of(&out)["areaData"]["projects"]["plans"]["k1"].clone();
    assert_eq!(plan["version"], 2);
    assert_eq!(plan["marks"], json!({"two": "new"}));
    let out = p.on_hub(HubIn::List(vec![json!({"key": "w:p", "state": "idle"})]));
    let save = *calls(&out)
        .iter()
        .find(|c| c.op == "plan.saveVersion")
        .expect("kept once the turn is over");
    let second = save.args["items"].clone();
    p.on_hub(HubIn::Reply {
        tag: save.tag.unwrap(),
        result: Ok(
            json!({"versions": [{"at": "t1", "items": first}, {"at": "t2", "items": second}]}),
        ),
    });

    // "Geri al": deleted, the first made again as drafts, the second forgotten, read again.
    let out = p.on_page(&area(json!({"op": "planUndo", "item": "k1"})));
    let c = calls(&out)[0];
    assert_eq!(c.op, "plan.discard");
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"items": 2})),
    });
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "items.create",
            &json!({"project": "p2", "parent": "k1", "draft": true,
                "items": [{"title": "One", "criteria": ["works"]}], "folders": ["/w"]})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"items": []})),
    });
    let c = calls(&out)[0];
    assert_eq!(c.op, "plan.dropVersion");
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"versions": [{"at": "t1", "items": first}]})),
    });
    assert_eq!(calls(&out)[0].op, "project.snapshot");
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!(pj["writing"], Value::Null);
    // Made again with new ids: the first version, nothing kept again.
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(snap(vec![draft("n1", "One", "a")], "w:p")),
    });
    assert!(calls(&out).iter().all(|c| c.op != "plan.saveVersion"));
    let plan = state_of(&out)["areaData"]["projects"]["plans"]["k1"].clone();
    assert_eq!(
        (plan["version"].clone(), plan["canUndo"].clone()),
        (json!(1), json!(false))
    );
    // Nothing before it: no "Geri al".
    assert!(
        p.on_page(&area(json!({"op": "planUndo", "item": "k1"})))
            .is_empty()
    );
    // An item that is no draft under a draft: unasked all the same, as v2's (`plan.discard`
    // moves it up, v3's, not v2's).
    let out = p.on_hub(HubIn::ProjectChanged("p2".into()));
    let mut kept = snap(
        vec![draft("n1", "One", "a"), draft("n2", "Two", "b")],
        "w:p",
    );
    kept["items"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "k9", "title": "Kept", "parent": "n1"}));
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(kept),
    });
    let save = *calls(&out)
        .iter()
        .find(|c| c.op == "plan.saveVersion")
        .expect("the two drafts kept");
    let two = save.args["items"].clone();
    p.on_hub(HubIn::Reply {
        tag: save.tag.unwrap(),
        result: Ok(json!({"versions": [{"at": "t1", "items": first}, {"at": "t3", "items": two}]})),
    });
    let out = p.on_page(&area(json!({"op": "planUndo", "item": "k1"})));
    assert_eq!(calls(&out)[0].op, "plan.discard");
}

/// The detail moves an item ("Şunun altına taşı…", "Yukarı", "Aşağı": `itemMove`) with the
/// hub's `item.move`: under another item, before or after one beside it; never the goal, nor
/// to an item the project has not. Then the project is read again. Refused: why, by the item,
/// in Turkish where the pane has words for it.
#[test]
fn the_projects_view_moves_an_item() {
    let a = |m: Value| ask(&area_msg(m));
    assert_eq!(
        a(json!({"op": "itemMove", "item": "k1", "parent": " r "})),
        Ask::ItemMove {
            item: "k1".into(),
            parent: Some("r".into()),
            before: None,
            after: None
        }
    );
    // Before wins over after, as the hub reads them.
    assert_eq!(
        a(json!({"op": "itemMove", "item": "k1", "before": "k2", "after": "k3"})),
        Ask::ItemMove {
            item: "k1".into(),
            parent: None,
            before: Some("k2".into()),
            after: None
        }
    );
    assert_eq!(a(json!({"op": "itemMove", "parent": "r"})), Ask::Nothing);

    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([{"id": "p2", "title": "w", "folder": "/w"}])),
    });
    p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"id": "p2", "rootId": "r", "items": [
            {"id": "r", "status": "running", "rev": 1},
            {"id": "k1", "parent": "r", "status": "todo", "title": "w", "rev": 4},
            {"id": "k2", "parent": "r", "status": "todo", "title": "v", "rev": 1},
            {"id": "bad", "error": "x"}]})),
    });
    for m in [
        json!({"op": "itemMove", "item": "r", "parent": "k1"}),
        json!({"op": "itemMove", "item": "k1", "parent": "nope"}),
        json!({"op": "itemMove", "item": "k1", "parent": "bad"}),
        json!({"op": "itemMove", "item": "k1", "after": "nope"}),
        json!({"op": "itemMove", "item": "bad", "parent": "r"}),
    ] {
        assert!(p.on_page(&area(m.clone())).is_empty(), "{m}");
    }
    let out = p.on_page(&area(
        json!({"op": "itemMove", "item": "k1", "after": "k2"}),
    ));
    assert_eq!(state_of(&out)["areaData"]["projects"]["writing"], "k1");
    let c = calls(&out)[0];
    assert_eq!(
        (c.op, &c.args),
        (
            "item.move",
            &json!({"project": "p2", "item": "k1", "after": "k2", "folders": ["/w"]})
        )
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"project": "p2", "id": "k1", "rev": 5})),
    });
    let pj = state_of(&out)["areaData"]["projects"].clone();
    assert_eq!((&pj["writing"], &pj["note"]), (&Value::Null, &Value::Null));
    assert_eq!(calls(&out)[0].op, "project.snapshot");

    let out = p.on_page(&area(
        json!({"op": "itemMove", "item": "k1", "parent": "k2"}),
    ));
    let c = calls(&out)[0];
    assert_eq!(c.args["parent"], "k2");
    let out = p.on_hub(HubIn::Refused {
        tag: c.tag.unwrap(),
        text: "an item cannot move under itself".into(),
        detail: json!({"code": "item_under_itself", "args": {}}),
    });
    let text = if fa_shell_pane::state::language() == fa_shell_pane::state::Lang::En {
        "an item cannot move under itself"
    } else {
        "Bir iş kendi altına ya da altındakilerden birinin altına taşınamaz."
    };
    assert_eq!(
        state_of(&out)["areaData"]["projects"]["note"],
        json!({"item": "k1", "text": text})
    );
    let tr = |detail: Value| {
        fa_shell_pane::state::item_move_refusal_in(fa_shell_pane::state::Lang::Tr, &detail)
    };
    assert_eq!(
        tr(json!({"code": "item_not_sibling", "args": {"side": "after"}})).as_deref(),
        Some("Ardına konacağı iş, taşındığı yerde değil.")
    );
    assert_eq!(
        tr(json!({"code": "item_goal_kept", "args": {}})).as_deref(),
        Some("Projenin hedefi taşınamaz.")
    );
    assert_eq!(tr(json!({"code": "item_not_sibling", "args": {}})), None);
}

/// The settings' "MCP istemcileri" (HUB-31; v2's "Faustian: Connect An MCP Client" and "MCP
/// Clients"): the list is read when the settings open; "İstemci bağla" (`clientAdd {name,
/// grants}`) goes to `mcpClients.add`, v2's grants alone, one change at a time; its token is
/// shown once (`connected`), until "Tamam" or the settings are left, and the list read again
/// has the client (never a token). A client's grants (`mcpClients.update`) and its "Kaldır"
/// (`mcpClients.remove`) say what they did, or why not.
#[test]
fn the_settings_connect_change_and_remove_an_mcp_client() {
    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let open =
        |pane: &mut ShellPane| pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    let out = open(&mut pane);
    let list = calls(&out)
        .into_iter()
        .find(|c| c.op == "mcpClients.list")
        .expect("the clients are read")
        .tag
        .unwrap();
    let desk = json!({"id": "c1", "name": "Desk", "grants": {"read": true, "message": true,
        "autoChats": false, "start": false, "permissions": false, "jobs": false,
        "jobsAdmin": false}, "created": 1, "lastSeen": 0, "online": 0});
    let out = pane.on_hub(HubIn::Reply {
        tag: list,
        result: Ok(json!({"clients": [desk]})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["clients"]["clients"][0]["name"], "Desk", "{v}");
    assert_eq!(v["connected"], Value::Null);

    for bad in [
        json!({"op": "clientAdd", "name": " ", "grants": {}}),
        json!({"op": "clientAdd", "name": "x".repeat(61), "grants": {}}),
        json!({"op": "clientAdd", "name": "Cursor", "grants": {"admin": true}}),
        json!({"op": "clientAdd", "name": "Cursor", "grants": {"read": "yes"}}),
        json!({"op": "clientAdd", "name": "Cursor"}),
        json!({"op": "clientGrants", "client": "c1", "grants": {"browser": true}}),
        json!({"op": "clientRemove", "client": " "}),
    ] {
        assert!(pane.on_page(&area(bad.clone())).is_empty(), "{bad}");
    }

    // Connected: the name trimmed, the grants as ticked; one at a time.
    let out = pane.on_page(&area(
        json!({"op": "clientAdd", "name": "  Cursor ", "grants": {"read": true, "start": true}}),
    ));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["clientsBusy"],
        json!({"add": "Cursor"})
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "mcpClients.add"));
    assert_eq!(
        c[0].args,
        json!({"name": "Cursor", "grants": {"read": true, "start": true}})
    );
    assert!(
        pane.on_page(&area(json!({"op": "clientRemove", "client": "c1"})))
            .is_empty(),
        "one at a time"
    );
    let made = json!({"id": "c2", "name": "Cursor", "token": "fmcp_made_up_for_this_test",
        "command": "/r/bin/faustian-mcp", "args": []});
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(made.clone()),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!((&v["clientsBusy"], &v["connected"]), (&Value::Null, &made));
    let again = calls(&out);
    assert_eq!(
        again.iter().map(|c| c.op).collect::<Vec<_>>(),
        ["mcpClients.list"],
        "the list read again has it"
    );
    pane.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(json!({"clients": [desk, {"id": "c2", "name": "Cursor"}]})),
    });
    // "Tamam": not shown again.
    let out = pane.on_page(&area(json!({"op": "clientShown"})));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["connected"],
        Value::Null
    );

    // Shown until the settings are left: back there, it is gone.
    let out = pane.on_page(&area(
        json!({"op": "clientAdd", "name": "Codex", "grants": {}}),
    ));
    let out = pane.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(
            json!({"id": "c3", "name": "Codex", "token": "fmcp_other_made_up",
            "command": "/r/bin/faustian-mcp", "args": []}),
        ),
    });
    pane.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!({"clients": [desk]})),
    });
    pane.on_page(&area(json!({"op": "route", "route": "chat"})));
    let out = open(&mut pane);
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["connected"], Value::Null);
    assert!(!v.to_string().contains("fmcp_"), "no token after: {v}");
    let list = calls(&out)
        .into_iter()
        .find(|c| c.op == "mcpClients.list")
        .expect("read again as they open")
        .tag
        .unwrap();
    pane.on_hub(HubIn::Reply {
        tag: list,
        result: Ok(json!({"clients": [desk]})),
    });

    // Its grants: what the hub kept; its "Kaldır": said by its name; a refusal: why.
    let out = pane.on_page(&area(
        json!({"op": "clientGrants", "client": "c1", "grants": {"start": true}}),
    ));
    let c = calls(&out);
    let c = c.iter().find(|c| c.op == "mcpClients.update").unwrap();
    assert_eq!(c.args, json!({"client": "c1", "grants": {"start": true}}));
    let out = pane.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({"id": "c1", "grants": {"read": true, "start": true}})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["clientsNote"], json!({"saved": "c1"}));
    let out = pane.on_page(&area(json!({"op": "clientRemove", "client": "c1"})));
    let c = calls(&out);
    let c = c.iter().find(|c| c.op == "mcpClients.remove").unwrap();
    assert_eq!(c.args, json!({"client": "c1"}));
    let out = pane.on_hub(HubIn::Reply {
        tag: c.tag.unwrap(),
        result: Ok(json!({})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["clientsNote"],
        json!({"removed": "Desk"})
    );
    assert!(calls(&out).iter().any(|c| c.op == "mcpClients.list"));
    let out = pane.on_page(&area(json!({"op": "clientRemove", "client": "c9"})));
    let out = pane.on_hub(HubIn::Refused {
        tag: calls(&out)
            .iter()
            .find(|c| c.op == "mcpClients.remove")
            .unwrap()
            .tag
            .unwrap(),
        text: "no such client".into(),
        detail: json!({}),
    });
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["clientsNote"]["error"],
        "no such client"
    );
}

/// The settings' "MCP sunucuları" (98k3ly): the servers are read when the settings open, with
/// the projects' folders, and again on `mcpServers.changed`; a server turned on or off, its
/// accounts chosen (all of them: back to its source's), one added (`mcpServers.add`, what it was
/// typed with going to the hub alone: never into the view nor a debug print) and one removed,
/// one change at a time, each saying what it did or why not, in the page's language.
/// "Klasörde göster" asks the window for a listed server's file only.
#[test]
fn the_settings_turn_add_and_remove_mcp_servers_and_no_value_is_kept() {
    use fa_shell_pane::state::{Lang, Typed, servers_refusal_in};
    for (m, want) in [
        (
            json!({"op": "serversSet", "key": "faustian::a", "enabled": false}),
            Ask::ServersSet(json!({"key": "faustian::a", "enabled": false})),
        ),
        // "Tüm sohbetler" or "Yalnız izin verdiklerim": on, and whether only the chats it is
        // given to get it.
        (
            json!({"op": "serversSet", "key": "faustian::a", "enabled": true, "onlyChats": true}),
            Ask::ServersSet(json!({"key": "faustian::a", "enabled": true, "onlyChats": true})),
        ),
        (
            json!({"op": "serversSet", "key": "faustian::a", "sourceAccounts": true}),
            Ask::ServersSet(json!({"key": "faustian::a", "sourceAccounts": true})),
        ),
        (
            json!({"op": "serversSet", "key": "faustian::a", "accounts": ["c1"]}),
            Ask::ServersSet(json!({"key": "faustian::a", "accounts": ["c1"]})),
        ),
        (
            json!({"op": "serversSet", "key": "faustian::a"}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversSet", "key": " ", "enabled": true}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversSet", "key": "faustian::a", "accounts": [1]}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversSet", "key": "faustian::a", "sourceAccounts": false}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversAdd", "server": {"name": " ", "type": "stdio", "command": "x"}}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversAdd", "server": {"name": "a", "type": "ws", "url": "x"}}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversAdd", "server": {"name": "a", "env": {"K": "v"}}}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversAdd", "server": {"name": "a", "env": [{"name": "K"}]}}),
            Ask::Nothing,
        ),
        (
            json!({"op": "serversAdd", "server": {"name": " notlar ", "type": "stdio", "command": "run",
            "args": ["-v"], "env": [{"name": " K ", "value": "v1"}, {"name": "", "value": "dropped"}],
            "url": "ignored", "scope": "/p"}}),
            Ask::ServersAdd(Typed(
                json!({"name": "notlar", "type": "stdio", "command": "run",
                "args": ["-v"], "env": [{"name": "K", "value": "v1"}], "scope": "/p"}),
            )),
        ),
        (
            json!({"op": "serversAdd", "server": {"name": "web", "type": "http", "url": "https://x",
            "headers": [{"name": "H", "value": "v2"}]}}),
            Ask::ServersAdd(Typed(
                json!({"name": "web", "type": "http", "url": "https://x",
                "headers": [{"name": "H", "value": "v2"}]}),
            )),
        ),
        (
            json!({"op": "serversRemove", "key": "faustian::a"}),
            Ask::ServersRemove("faustian::a".into()),
        ),
        (json!({"op": "serversRemove", "key": ""}), Ask::Nothing),
        (
            json!({"op": "serversShow", "key": "claude::b"}),
            Ask::ServersShow("claude::b".into()),
        ),
    ] {
        assert_eq!(ask(&area_msg(m.clone())), want, "{m}");
    }
    let typed = ask(&area_msg(
        json!({"op": "serversAdd", "server": {"name": "n", "command": "c",
        "env": [{"name": "K", "value": "value-in-a-debug-print"}]}}),
    ));
    assert!(
        !format!("{typed:?}").contains("value-in-a-debug-print"),
        "{typed:?}"
    );

    let mut pane = ShellPane::new("/w", "/v2/tools/");
    pane.on_page_ready();
    let open =
        |pane: &mut ShellPane| pane.on_page(&area(json!({"op": "route", "route": "settings"})));
    let out = open(&mut pane);
    let list = calls(&out)
        .into_iter()
        .find(|c| c.op == "mcpServers.list")
        .expect("the servers are read");
    assert!(list.args["folders"].is_array(), "{}", list.args);
    let rows = json!({"servers": [
        {"key": "faustian::takvim", "name": "takvim", "source": "faustian", "scope": null,
         "type": "http", "target": "https://takvim.example/mcp?key=••••", "envKeys": [],
         "headerKeys": ["Authorization"], "enabled": true, "accounts": null, "allowed": [],
         "native": [], "missing": false, "file": "~/.faustian/mcp.json"},
        {"key": "builtin::faustian", "name": "faustian", "source": "builtin", "scope": null,
         "type": "stdio", "target": "", "envKeys": [], "headerKeys": [], "enabled": true,
         "accounts": null, "allowed": [], "native": [], "missing": false, "file": ""}]});
    let out = pane.on_hub(HubIn::Reply {
        tag: list.tag.unwrap(),
        result: Ok(rows.clone()),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["servers"], rows);
    assert!(
        v["serverAccounts"].is_array() && v["serverFolders"].is_array(),
        "{v}"
    );

    // On, off: one change at a time, read again after.
    let out = pane.on_page(&area(
        json!({"op": "serversSet", "key": "faustian::takvim", "enabled": false}),
    ));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["serversBusy"],
        json!({"key": "faustian::takvim"})
    );
    let c = calls(&out);
    assert_eq!((c.len(), c[0].op), (1, "mcpServers.set"));
    assert_eq!(
        c[0].args,
        json!({"key": "faustian::takvim", "enabled": false})
    );
    assert!(
        pane.on_page(&area(
            json!({"op": "serversRemove", "key": "faustian::takvim"})
        ))
        .is_empty(),
        "one at a time"
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"key": "faustian::takvim"})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["serversBusy"],
        Value::Null
    );
    let again = calls(&out);
    assert_eq!(
        again.iter().map(|c| c.op).collect::<Vec<_>>(),
        ["mcpServers.list"]
    );
    pane.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(rows.clone()),
    });

    // Added: what it was typed with goes to the hub, and nowhere else.
    let secret = "a-value-typed-in-the-settings";
    let out = pane.on_page(&area(json!({"op": "serversAdd", "server": {"name": "notlar",
        "type": "stdio", "command": "notlar-mcp", "args": [], "env": [{"name": "NOTLAR_KEY", "value": secret}]}})));
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["serversBusy"], json!({"add": "notlar"}));
    assert!(!v.to_string().contains(secret), "{v}");
    let c = calls(&out);
    assert_eq!(c[0].op, "mcpServers.add");
    assert_eq!(
        c[0].args["env"],
        json!([{"name": "NOTLAR_KEY", "value": secret}])
    );
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"key": "faustian::notlar"})),
    });
    let v = state_of(&out)["areaData"]["settings"].clone();
    assert_eq!(v["serversNote"], json!({"added": "notlar"}));
    assert!(!v.to_string().contains(secret), "{v}");
    let again = calls(&out);
    pane.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(rows.clone()),
    });

    // Refused: why, in the page's words (an English page has the hub's).
    let out = pane.on_page(&area(json!({"op": "serversAdd", "server": {"name": "a b",
        "command": "x"}})));
    let out = pane.on_hub(HubIn::Refused {
        tag: calls(&out)[0].tag.unwrap(),
        text: "A server's name is letters, digits, _, . and - only.".into(),
        detail: json!({"code": "mcp_bad_name", "args": {}}),
    });
    let note = state_of(&out)["areaData"]["settings"]["serversNote"].clone();
    assert_eq!(note["add"], true, "{note}");
    let tr = fa_shell_pane::state::language() == Lang::Tr;
    assert_eq!(
        note["error"],
        if tr {
            "Sunucunun adında yalnız harf, rakam, _, . ve - olabilir."
        } else {
            "A server's name is letters, digits, _, . and - only."
        }
    );
    assert_eq!(
        servers_refusal_in(Lang::Tr, &json!({"code": "mcp_not_own"})).as_deref(),
        Some(
            "Burada yalnız Faustian'da eklenen sunucu kaldırılır; bunu kapat ya da kendi dosyasından çıkar."
        )
    );
    assert_eq!(
        servers_refusal_in(Lang::En, &json!({"code": "mcp_not_own"})),
        None
    );
    assert_eq!(
        servers_refusal_in(Lang::Tr, &json!({"code": "other"})),
        None
    );

    // Removed: said by its name.
    let out = pane.on_page(&area(
        json!({"op": "serversRemove", "key": "faustian::takvim"}),
    ));
    let c = calls(&out);
    assert_eq!(c[0].args, json!({"key": "faustian::takvim"}));
    let out = pane.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"key": "faustian::takvim"})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["serversNote"],
        json!({"removed": "takvim"})
    );
    let again = calls(&out);
    pane.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(rows.clone()),
    });

    // "Klasörde göster": a listed server's file only.
    let shown = |pane: &mut ShellPane, key: &str| {
        let out = pane.on_page(&area(json!({"op": "serversShow", "key": key})));
        apps(&out)
            .into_iter()
            .filter_map(|a| match a {
                App::ShowInFolder(f) => Some(f.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shown(&mut pane, "faustian::takvim"),
        ["~/.faustian/mcp.json"]
    );
    assert!(shown(&mut pane, "builtin::faustian").is_empty(), "no file");
    assert!(shown(&mut pane, "claude::unknown").is_empty(), "not listed");

    // Another window's change: read again while the settings show them, not elsewhere.
    let out = pane.on_hub(HubIn::ServersChanged);
    let again = calls(&out);
    assert_eq!(
        again.iter().map(|c| c.op).collect::<Vec<_>>(),
        ["mcpServers.list"]
    );
    pane.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(rows),
    });
    pane.on_page(&area(json!({"op": "route", "route": "chat"})));
    assert!(calls(&pane.on_hub(HubIn::ServersChanged)).is_empty());
}

/// Görünüm's "Yazı boyutu": the limit registry's `ui.fontSize`, read at the start (the window
/// is told, `App::FontSize`, and draws every page at it; nothing until the hub said it) and
/// again when the settings open (the CLI or another window may have set it); set from the
/// settings' slider (`fontSizeSet {px}`, 12 to 18), one change at a time; a refusal said under
/// it, the size kept.
#[test]
fn the_text_size_is_read_at_the_start_and_set_from_the_settings() {
    for (px, ok) in [
        (json!(12), true),
        (json!(18), true),
        (json!(11), false),
        (json!(19), false),
        (json!("14"), false),
        (json!(14.5), false),
        (Value::Null, false),
    ] {
        let got = ask(&area_msg(json!({"op": "fontSizeSet", "px": px})));
        match ok {
            true => assert_eq!(got, Ask::FontSize(px.as_i64().unwrap())),
            false => assert_eq!(got, Ask::Nothing, "{px}"),
        }
    }
    let row = |px: i64| json!({"key": "ui.fontSize", "class": "neutral", "parts": [{"value": px}]});
    let mut p = ShellPane::new("/w", "/v2/tools/");
    let first = p.start();
    let read = calls(&first)
        .into_iter()
        .find(|c| c.op == "limits.list")
        .expect("read at the start");
    assert_eq!(read.args, json!({"key": "ui.fontSize"}));
    let told = |out: &[Out]| {
        apps(out)
            .into_iter()
            .filter_map(|a| match a {
                App::FontSize(px) => Some(*px),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let out = p.on_page_ready();
    assert_eq!(told(&out), Vec::<i64>::new(), "the default until it came");
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["fontSize"],
        Value::Null
    );
    let out = p.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(json!({"limits": [row(15)]})),
    });
    assert_eq!(told(&out), [15]);

    // The settings opened: read again; set elsewhere meanwhile (the CLI, another window), the
    // pages follow; the same size, no state.
    let reread = |p: &mut ShellPane, px: i64| {
        let out = p.on_page(&area(json!({"op": "route", "route": "settings"})));
        let again = calls(&out)
            .into_iter()
            .find(|c| c.op == "limits.list" && c.args == json!({"key": "ui.fontSize"}))
            .expect("read again")
            .tag
            .unwrap();
        p.on_hub(HubIn::Reply {
            tag: again,
            result: Ok(json!({"limits": [row(px)]})),
        })
    };
    assert!(reread(&mut p, 15).is_empty());
    p.on_page(&area(json!({"op": "route", "route": "chat"})));
    let out = reread(&mut p, 14);
    assert_eq!(told(&out), [14]);
    assert_eq!(state_of(&out)["areaData"]["settings"]["fontSize"], 14);

    // Set: one change at a time; the same size, nothing.
    assert!(
        p.on_page(&area(json!({"op": "fontSizeSet", "px": 14})))
            .is_empty()
    );
    let out = p.on_page(&area(json!({"op": "fontSizeSet", "px": 16})));
    assert_eq!(
        state_of(&out)["areaData"]["settings"]["busy"],
        json!({"fontSize": 16})
    );
    let c = calls(&out);
    assert_eq!(
        (c[0].op, &c[0].args),
        ("limits.set", &json!({"key": "ui.fontSize", "value": 16}))
    );
    assert!(
        p.on_page(&area(json!({"op": "fontSizeSet", "px": 17})))
            .is_empty()
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"limit": row(16)})),
    });
    assert_eq!(told(&out), [16]);
    let st = state_of(&out);
    assert_eq!(st["areaData"]["settings"]["fontSize"], 16);
    assert_eq!(st["areaData"]["settings"]["busy"], Value::Null);

    // Refused: why, under it; the size stays.
    let out = p.on_page(&area(json!({"op": "fontSizeSet", "px": 12})));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Err("ui.fontSize: no".into()),
    });
    assert_eq!(told(&out), Vec::<i64>::new(), "the pages stay at 16");
    let st = state_of(&out);
    assert_eq!(st["areaData"]["settings"]["fontSize"], 16);
    assert_eq!(
        st["areaData"]["settings"]["note"],
        json!({"error": "ui.fontSize: no", "fontSize": true})
    );
}

/// The bar's "Projeyi kaldır", once asked: off the list only (`project.forget`), or its items
/// and records deleted too (`project.delete`, "Dosyaları da sil" ticked: `files` exactly true),
/// its folders given as every projects call gives them; one at a time, of a project on the
/// list. Done: said in v2's words, the project shown no more and the list read again. Refused:
/// why, in the user's language, the project kept.
#[test]
fn the_projects_view_takes_a_project_off_the_list_or_deletes_its_files() {
    for (files, want) in [
        (json!(true), true),
        (json!(false), false),
        (json!("true"), false),
        (Value::Null, false),
    ] {
        assert_eq!(
            ask(&area_msg(
                json!({"op": "projectRemove", "project": "p2", "files": files})
            )),
            Ask::ProjectRemove {
                project: "p2".into(),
                files: want
            }
        );
    }
    assert_eq!(ask(&area_msg(json!({"op": "projectRemove"}))), Ask::Nothing);
    let mut p = showing();
    let out = p.route(Route::Projects);
    let out = p.on_hub(HubIn::Reply {
        tag: calls(&out)[0].tag.unwrap(),
        result: Ok(json!([
            {"id": "p2", "title": "Ödeme", "folder": "/w"},
            {"id": "p3", "title": "Kargo", "folder": "/k"}])),
    });
    let read = calls(&out)[0];
    assert_eq!(read.op, "project.snapshot");
    let shown = read.args["project"].as_str().unwrap().to_string();
    let other = if shown == "p2" { "p3" } else { "p2" };
    p.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(json!({"id": shown, "rootId": "r", "items": [
            {"id": "r", "status": "running", "rev": 1}]})),
    });
    // Not on the list: nothing.
    assert!(
        p.on_page(&area(
            json!({"op": "projectRemove", "project": "p9", "files": false})
        ))
        .is_empty()
    );
    let remove = |p: &mut ShellPane, project: &str, files: bool| {
        let out = p.on_page(&area(
            json!({"op": "projectRemove", "project": project, "files": files}),
        ));
        let pj = state_of(&out)["areaData"]["projects"].clone();
        assert_eq!(
            (&pj["removing"], &pj["removeNote"]),
            (&json!(project), &Value::Null)
        );
        let c = calls(&out)[0];
        let op = if files {
            "project.delete"
        } else {
            "project.forget"
        };
        assert_eq!((c.op, &c.args["project"]), (op, &json!(project)));
        assert!(c.args["folders"].is_array(), "{}", c.args);
        // While one is out, not another.
        assert!(
            p.on_page(&area(
                json!({"op": "projectRemove", "project": project, "files": files})
            ))
            .is_empty()
        );
        c.tag.unwrap()
    };
    let projects = |out: &[Out]| state_of(out)["areaData"]["projects"].clone();
    let ids = |pj: &Value| {
        pj["list"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };

    // Off the list, refused: why; it stays.
    let tag = remove(&mut p, other, false);
    let out = p.on_hub(HubIn::Refused {
        tag,
        text: "only the app may take a project off the list".into(),
        detail: json!({"code": "project_forget_ui_only", "args": {}}),
    });
    let pj = projects(&out);
    assert_eq!(pj["removing"], Value::Null);
    assert_eq!(
        pj["removeNote"],
        json!({"project": other, "ok": false,
            "text": "İzin yok: projeleri listeden yalnız kullanıcı kaldırır."})
    );
    assert_eq!(ids(&pj), ["p2", "p3"]);

    // Off the list: said; gone from it, the one shown still shown; the list read again.
    let tag = remove(&mut p, other, false);
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"id": other, "folder": "/x", "kept": true})),
    });
    let pj = projects(&out);
    let title = if other == "p2" { "Ödeme" } else { "Kargo" };
    assert_eq!(
        pj["removeNote"],
        json!({"project": other, "ok": true, "text": format!(
            "{title} listeden kaldırıldı. Dosyaları yerinde; aynı klasörde yeni proje açarsan geri gelir.")})
    );
    assert_eq!(ids(&pj), std::slice::from_ref(&shown));
    assert_eq!(pj["pick"], json!(shown));
    assert!(calls(&out).iter().any(|c| c.op == "project.list"));

    // Deleted with its files, refused: the delete's words.
    let tag = remove(&mut p, &shown, true);
    let out = p.on_hub(HubIn::Refused {
        tag,
        text: "no project".into(),
        detail: json!({"code": "project_missing", "args": {"project": shown}}),
    });
    assert_eq!(projects(&out)["removeNote"]["text"], "Bu proje artık yok.");

    // Deleted: said; the one shown is shown no more.
    let tag = remove(&mut p, &shown, true);
    let out = p.on_hub(HubIn::Reply {
        tag,
        result: Ok(json!({"id": shown, "deleted": true})),
    });
    let pj = projects(&out);
    let title = if shown == "p2" { "Ödeme" } else { "Kargo" };
    assert_eq!(
        pj["removeNote"]["text"],
        format!("{title} kaldırıldı ve iş dosyaları silindi. Klasördeki kod yerinde.")
    );
    assert_eq!((&pj["pick"], &pj["snap"]), (&Value::Null, &Value::Null));
    assert!(ids(&pj).is_empty());
    assert!(calls(&out).iter().any(|c| c.op == "project.list"));
}

/// The chat head's MCP panel (98k3ly, `assets/shell/mcp.js`): the shown chat's servers are read
/// (`chat.mcp`) once it is shown, again when its state changes or the hub says they changed
/// (`chat.mcpChanged`, `mcpServers.changed`), not otherwise; another chat's answer is dropped.
/// A switch sends `chat.mcpSet` (one at a time) and the panel says what came of it: when it
/// applies, or why the hub refused it, `mcp_no_reload` in the user's words. "Araçları yenile"
/// sends `chat.mcpRefresh`.
#[test]
fn the_chats_mcp_panel_reads_its_servers_and_sends_a_choice() {
    use fa_shell_pane::state::{Lang, chat_mcp_refusal_in};
    let of = |out: &[Out], op: &str| -> Vec<Call> {
        calls(out)
            .into_iter()
            .filter(|c| c.op == op)
            .cloned()
            .collect()
    };
    let answer = |pending: bool| {
        json!({"chat": "hub:3", "agent": true, "reloads": true, "pending": pending,
            "servers": [{"key": "builtin::faustian", "name": "faustian", "source": "builtin",
                "type": "stdio", "target": "faustian mcp", "onlyChats": false, "on": true,
                "status": "given", "running": true, "failed": false}]})
    };
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.start();
    p.on_page_ready();
    p.on_hub(HubIn::List(vec![summary(), summary_of("hub:4")]));
    assert_eq!(state_of(&p.show("hub:3"))["areaData"]["mcp"], Value::Null);
    let read = of(&p.background(), "chat.mcp");
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].args, json!({"chat": "hub:3"}));
    // One reading at a time.
    assert!(of(&p.background(), "chat.mcp").is_empty());
    let out = p.on_hub(HubIn::Reply {
        tag: read[0].tag.unwrap(),
        result: Ok(answer(false)),
    });
    let mcp = state_of(&out)["areaData"]["mcp"].clone();
    assert_eq!(
        (
            &mcp["chat"],
            &mcp["servers"][0]["key"],
            &mcp["pending"],
            &mcp["busy"]
        ),
        (
            &json!("hub:3"),
            &json!("builtin::faustian"),
            &json!(false),
            &Value::Null
        )
    );
    // Its state the same: not read again; another state, or the hub's word, reads it again.
    assert!(of(&p.background(), "chat.mcp").is_empty());
    let mut idle = summary();
    idle["state"] = json!("idle");
    p.on_hub(HubIn::List(vec![idle.clone(), summary_of("hub:4")]));
    let read = of(&p.background(), "chat.mcp");
    assert_eq!(read.len(), 1, "its state changed");
    p.on_hub(HubIn::Reply {
        tag: read[0].tag.unwrap(),
        result: Ok(answer(false)),
    });
    assert!(of(&p.background(), "chat.mcp").is_empty());
    assert!(p.on_hub(HubIn::McpChanged("hub:4".into())).is_empty());
    assert!(of(&p.background(), "chat.mcp").is_empty(), "another chat's");
    p.on_hub(HubIn::McpChanged("hub:3".into()));
    let read = of(&p.background(), "chat.mcp");
    assert_eq!(read.len(), 1, "the hub said it changed");
    // Another chat shown meanwhile: the answer is dropped, that one is read.
    p.show("hub:4");
    let out = p.on_hub(HubIn::Reply {
        tag: read[0].tag.unwrap(),
        result: Ok(answer(true)),
    });
    assert!(posts(&out).is_empty(), "{out:?}");
    let read = of(&p.background(), "chat.mcp");
    assert_eq!(read[0].args, json!({"chat": "hub:4"}));
    p.show("hub:3");
    p.on_hub(HubIn::Reply {
        tag: read[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:4", "servers": []})),
    });
    let read = of(&p.background(), "chat.mcp");
    p.on_hub(HubIn::Reply {
        tag: read[0].tag.unwrap(),
        result: Ok(answer(false)),
    });

    // A switch: chat.mcpSet; the panel waits for it, a second one is not sent meanwhile.
    for (m, want) in [
        (
            json!({"op": "mcpSet", "chat": "hub:3", "key": "builtin::faustian", "on": false}),
            Ask::McpSet {
                chat: "hub:3".into(),
                key: "builtin::faustian".into(),
                on: false,
            },
        ),
        (
            json!({"op": "mcpSet", "chat": "hub:3", "key": "builtin::faustian"}),
            Ask::Nothing,
        ),
        (
            json!({"op": "mcpRefresh", "chat": "hub:3"}),
            Ask::McpRefresh("hub:3".into()),
        ),
    ] {
        assert_eq!(ask(&area_msg(m)), want);
    }
    let out = p.on_page(&area(
        json!({"op": "mcpSet", "chat": "hub:3", "key": "builtin::faustian", "on": false}),
    ));
    assert_eq!(
        state_of(&out)["areaData"]["mcp"]["busy"],
        json!({"key": "builtin::faustian", "on": false})
    );
    let set = of(&out, "chat.mcpSet");
    assert_eq!(
        set[0].args,
        json!({"chat": "hub:3", "key": "builtin::faustian", "on": false})
    );
    assert!(
        of(
            &p.on_page(&area(json!({"op": "mcpRefresh", "chat": "hub:3"}))),
            "chat.mcpRefresh"
        )
        .is_empty(),
        "one at a time"
    );
    let out = p.on_hub(HubIn::Reply {
        tag: set[0].tag.unwrap(),
        result: Ok(
            json!({"chat": "hub:3", "key": "builtin::faustian", "on": false,
            "applies": "waits"}),
        ),
    });
    let mcp = state_of(&out)["areaData"]["mcp"].clone();
    assert_eq!(
        (&mcp["busy"], &mcp["note"]),
        (
            &Value::Null,
            &json!({"key": "builtin::faustian", "on": false, "applies": "waits"})
        )
    );
    let read = of(&p.background(), "chat.mcp");
    assert_eq!(read.len(), 1, "read again: it waits now");
    p.on_hub(HubIn::Reply {
        tag: read[0].tag.unwrap(),
        result: Ok(answer(true)),
    });

    // Refused: an agent that cannot take up its session again, in the user's words.
    let out = p.on_page(&area(
        json!({"op": "mcpSet", "chat": "hub:3", "key": "builtin::faustian", "on": true}),
    ));
    let set = of(&out, "chat.mcpSet");
    let detail = json!({"code": "mcp_no_reload", "args": {"chat": "hub:3"}});
    let out = p.on_hub(HubIn::Refused {
        tag: set[0].tag.unwrap(),
        text: "refused".into(),
        detail: detail.clone(),
    });
    let words = chat_mcp_refusal_in(Lang::Tr, &detail).unwrap();
    assert!(words.starts_with("Bu sohbette değiştirilemez"), "{words}");
    assert_eq!(chat_mcp_refusal_in(Lang::En, &detail), None);
    let tr = fa_shell_pane::state::language() == Lang::Tr;
    assert_eq!(
        state_of(&out)["areaData"]["mcp"]["note"],
        json!({"key": "builtin::faustian", "error": if tr { words } else { "refused".to_string() }})
    );

    // "Araçları yenile": chat.mcpRefresh; queued behind the turn.
    let out = p.on_page(&area(json!({"op": "mcpRefresh", "chat": "hub:3"})));
    let again = of(&out, "chat.mcpRefresh");
    assert_eq!(again[0].args, json!({"chat": "hub:3"}));
    let out = p.on_hub(HubIn::Reply {
        tag: again[0].tag.unwrap(),
        result: Ok(json!({"chat": "hub:3", "status": "sent", "queued": true, "text": "/mcp"})),
    });
    assert_eq!(
        state_of(&out)["areaData"]["mcp"]["note"],
        json!({"refresh": true, "queued": true})
    );
}

/// The owner's cards (98k3ly): once the event stream is open (anew or after a reset) the open
/// ones are read (`owner.cards`, an armed one drawn as such) and given to the page's owner
/// layer; each `owner.card` event goes to it too, and the open ones are kept for a page made
/// again (an ended one is not). "Onayla" and "Reddet" send `owner.answer`; the hub's answer goes
/// back to the card, a refusal in the user's words. Not the proven window (`owner.cards`
/// refused): no cards, nothing posted. An `owner.cards` answer that comes after a card it lists
/// ended does not open that card again.
#[test]
fn the_owners_cards_reach_the_pages_layer_and_its_answer_reaches_the_hub() {
    use fa_shell_pane::state::{Lang, owner_refusal_in};
    let owner = |out: &[Out]| -> Vec<Value> {
        posts(out)
            .into_iter()
            .filter(|e| e.t == "shell.pageMsg")
            .map(|e| e.b.clone().unwrap())
            .filter(|b| b["page"] == "owner")
            .map(|b| b["msg"].clone())
            .collect()
    };
    let card = |id: &str, state: &str| {
        json!({"card": id, "state": state, "op": "mcpServers.add", "by": {"kind": "terminal"},
            "what": {"name": "notlar", "type": "stdio", "target": "notlar-mcp --key ••••",
                "envKeys": ["NOTLAR_ANAHTARI"], "headerKeys": []},
            "openedMs": 1000, "expiresMs": 121_000})
    };
    let mut p = ShellPane::new("/w", "/v2/tools/");
    p.start();
    p.on_page_ready();
    // Not the proven window: the hub refuses; nothing for the layer.
    let read = calls(&p.on_hub(HubIn::Subscribed))
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!((read.len(), read[0].op), (1, "owner.cards"));
    let out = p.on_hub(HubIn::Reply {
        tag: read[0].tag.unwrap(),
        result: Err("proven_window_only".into()),
    });
    assert!(owner(&out).is_empty(), "{out:?}");
    // The proven window: its open cards, as the events say them.
    let read = calls(&p.on_hub(HubIn::Subscribed))[0].clone();
    let mut row = card("k1", "open");
    row.as_object_mut().unwrap().remove("state");
    row["armed"] = json!(true);
    let out = p.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(json!({"cards": [row]})),
    });
    assert_eq!(
        owner(&out),
        [json!({"op": "cards", "cards": [card("k1", "armed")]})]
    );
    // A second asker's card: to the layer, kept; a page made again has both.
    let out = p.on_hub(HubIn::OwnerCard(card("k2", "open")));
    assert_eq!(
        owner(&out),
        [json!({"op": "card", "card": card("k2", "open")})]
    );
    p.on_hub(HubIn::OwnerCard(card("k2", "armed")));
    p.on_page_gone();
    assert!(
        p.on_hub(HubIn::OwnerCard(card("k3", "open"))).is_empty(),
        "no page"
    );
    p.on_hub(HubIn::OwnerCard(card("k3", "expired")));
    let out = p.on_page_ready();
    assert_eq!(
        owner(&out),
        [json!({"op": "cards", "cards": [card("k1", "armed"), card("k2", "armed")]})]
    );
    // An answer: owner.answer; the hub's word goes back to the card.
    for (m, want) in [
        (
            json!({"op": "ownerAnswer", "card": "k1", "allow": true}),
            Ask::OwnerAnswer {
                card: "k1".into(),
                allow: true,
            },
        ),
        (json!({"op": "ownerAnswer", "card": "k1"}), Ask::Nothing),
        (json!({"op": "ownerAnswer", "allow": false}), Ask::Nothing),
    ] {
        assert_eq!(ask(&area_msg(m)), want);
    }
    let out = p.on_page(&area(
        json!({"op": "ownerAnswer", "card": "k1", "allow": true}),
    ));
    let c = calls(&out);
    assert_eq!(
        (c.len(), c[0].op, &c[0].args),
        (1, "owner.answer", &json!({"card": "k1", "allow": true}))
    );
    let out = p.on_hub(HubIn::Reply {
        tag: c[0].tag.unwrap(),
        result: Ok(json!({"card": "k1", "allowed": true})),
    });
    assert_eq!(
        owner(&out),
        [json!({"op": "answered", "card": "k1", "allowed": true})]
    );
    // Ended: not kept.
    p.on_hub(HubIn::OwnerCard(card("k1", "allowed")));
    let out = p.on_page(&area(
        json!({"op": "ownerAnswer", "card": "k2", "allow": true}),
    ));
    let tag = calls(&out)[0].tag.unwrap();
    let out = p.on_hub(HubIn::Refused {
        tag,
        text: "refused: owner_card_not_armed".into(),
        detail: json!({"code": "owner_card_not_armed", "args": {"card": "k2"}}),
    });
    let why = owner_refusal_in(
        fa_shell_pane::state::language(),
        &json!({"code": "owner_card_not_armed"}),
    )
    .unwrap();
    assert_eq!(
        owner(&out),
        [json!({"op": "answered", "card": "k2", "error": why})]
    );
    assert_eq!(
        owner_refusal_in(Lang::Tr, &json!({"code": "owner_card_gone"})).as_deref(),
        Some("Bu kart artık açık değil.")
    );
    assert_eq!(
        owner_refusal_in(Lang::En, &json!({"code": "owner_card_gone"})).as_deref(),
        Some("This card is no longer open.")
    );
    assert_eq!(owner_refusal_in(Lang::Tr, &json!({"code": "other"})), None);
    p.on_page_gone();
    let out = p.on_page_ready();
    assert_eq!(
        owner(&out),
        [json!({"op": "cards", "cards": [card("k2", "armed")]})]
    );
    // Subscribed again (the hub's stream came back): `owner.cards` read while k2 was open,
    // answered after its `expired` event. The late answer does not open it again.
    let read = calls(&p.on_hub(HubIn::Subscribed))[0].clone();
    let out = p.on_hub(HubIn::OwnerCard(card("k2", "expired")));
    assert_eq!(
        owner(&out),
        [json!({"op": "card", "card": card("k2", "expired")})]
    );
    let mut row = card("k2", "open");
    row.as_object_mut().unwrap().remove("state");
    row["armed"] = json!(true);
    let out = p.on_hub(HubIn::Reply {
        tag: read.tag.unwrap(),
        result: Ok(json!({"cards": [row]})),
    });
    assert!(owner(&out).is_empty(), "{out:?}");
    assert!(owner(&p.on_page_ready()).is_empty(), "no card is open");
}
