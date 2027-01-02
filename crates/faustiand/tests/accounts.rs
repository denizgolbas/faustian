//! `accounts.list` for the new agent dialog: each account's plan (from its sign-in), how many of
//! its chats are at work, and the model and effort choices a new agent of it can start on, from
//! the settings its agents offered last (kept when they end; another account's when it has none);
//! and the name, colour and group Faustian 2's card of it gives it, and `accounts.update` changes.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fm")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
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

/// Reads the chat's meta until `want` holds for it; that meta.
async fn meta_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if want(&p["meta"]) {
                return p["meta"].clone();
            }
        }
    })
    .await
    .expect("in time")
}

async fn account(c: &HubClient, id: &str) -> Value {
    let r = c.call_raw("accounts.list", json!({})).await.unwrap();
    r["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id)
        .unwrap_or_else(|| panic!("account {id} in {r}"))
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_says_its_plan_its_agents_at_work_and_what_a_new_one_can_run_on() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("with-effort");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "slow"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    meta_until(&c, &chat, |m| m["state"] == "running").await;

    let a = account(&c, "claude").await;
    assert_eq!(a["running"], 1, "its chat is in a turn");
    assert_eq!(
        a["models"],
        json!([{"value": "default", "name": "Default (recommended)"},
            {"value": "opus", "name": "Opus"}, {"value": "haiku", "name": "Haiku"}])
    );
    assert_eq!(a["model"], "default");
    assert_eq!(
        a["levels"],
        json!([{"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"},
            {"value": "high", "name": "High"}])
    );
    assert_eq!(a["level"], "medium");
    assert!(a.get("plan").is_none(), "no plan said");

    // The plan its sign-in names.
    std::fs::write(
        root.path().join("accounts/claude/.claude.json"),
        r#"{"oauthAccount": {"accountUuid": "0", "planDisplayName": "Claude Max"}}"#,
    )
    .unwrap();
    assert_eq!(account(&c, "claude").await["plan"], "Claude Max");

    // Stopped, then closed: none at work, the choices kept.
    c.call_raw("chat.stop", json!({"chat": chat}))
        .await
        .unwrap();
    meta_until(&c, &chat, |m| m["state"] == "idle").await;
    assert_eq!(account(&c, "claude").await["running"], 0);
    c.call_raw("chat.close", json!({"chat": chat}))
        .await
        .unwrap();
    let a = account(&c, "claude").await;
    assert_eq!(a["running"], 0);
    assert_eq!(
        a["models"].as_array().unwrap().len(),
        3,
        "kept after the agent ended"
    );
    assert_eq!(a["level"], "medium");

    // An account with no chat yet offers another account's choices.
    std::fs::create_dir_all(root.path().join("accounts/work")).unwrap();
    let w = account(&c, "work").await;
    assert_eq!(w["running"], 0);
    assert_eq!(w["models"], a["models"]);
    assert_eq!(w["levels"], a["levels"]);
    stop(c, &root).await;
}

#[tokio::test]
async fn an_account_whose_last_turn_hit_its_limit_says_so_until_a_turn_ends_well() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(root.path().join("accounts/other")).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hit-limit"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    let meta = meta_until(&c, &chat, |m| m["outcome"] == "limit").await;
    let a = account(&c, "claude").await;
    assert_eq!(a["limit"], true);
    assert_eq!(
        a["resetsAt"], meta["resetsAt"],
        "when the agent said it opens"
    );
    assert!(a["resetsAt"].as_i64().unwrap() > 0);
    let o = account(&c, "other").await;
    assert!(
        o.get("limit").is_none(),
        "another account is not at its limit"
    );

    // A later turn of the account that ends well: no longer at its limit.
    c.call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    meta_until(&c, &chat, |m| m["outcome"] == "done").await;
    let a = account(&c, "claude").await;
    assert!(a.get("limit").is_none(), "{a}");
    assert!(a.get("resetsAt").is_none(), "{a}");

    // A limit that has already opened again (the agent said a time now past) is none.
    c.call_raw("chat.send", json!({"chat": chat, "text": "quota-error"}))
        .await
        .unwrap();
    meta_until(&c, &chat, |m| m["outcome"] == "limit").await;
    assert!(account(&c, "claude").await.get("limit").is_none());
    stop(c, &root).await;
}

/// Faustian 2's account cards (`accounts.json` in the data root, as v2 writes it): an account's
/// row says its card's name, colour, group and default model; its card's `directory` is not
/// followed; a folder with no card is as it was. Another tool's card with a folder is that tool's
/// account: its sign-in is seen by its sign-in file's being there (never opened), or not at all
/// where the folder cannot say (OpenCode, DeepSeek), and its sign-in command is its tool's own.
/// Antigravity's card, one sign-in for the computer, is a row with no folder; another tool's
/// card with no folder (a default one, in the tool's own home) is left out, and an unknown tool's
/// folder is Claude Code's. Signing one in with no program of its tool says which tool is
/// missing; a chat does not start with another tool's account.
#[tokio::test]
async fn v2s_account_cards_name_and_colour_the_accounts() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    for id in [
        "claude-work",
        "claude-plain",
        "codex-work",
        "gemini-home",
        "grok-x",
        "opencode-free",
        "deepseek-api",
        "cursor-what",
    ] {
        std::fs::create_dir_all(root.path().join("accounts").join(id)).unwrap();
    }
    // Codex's sign-in file is there; what it holds is nothing a sign-in would hold.
    std::fs::write(root.path().join("accounts/codex-work/auth.json"), "").unwrap();
    std::fs::create_dir_all(root.path().join("accounts/opencode-free/opencode")).unwrap();
    std::fs::write(
        root.path()
            .join("accounts/opencode-free/opencode/auth.json"),
        "",
    )
    .unwrap();
    std::fs::write(
        root.path().join("accounts.json"),
        serde_json::to_vec_pretty(&json!([
            {"id": "claude-work", "tool": "claude", "label": "Work",
                "directory": "~/.faustian/accounts/claude-work", "isDefault": false,
                "color": "#c96442", "group": "Client A", "defaultModel": "opus"},
            {"id": "codex-default", "tool": "codex", "label": "Codex",
                "directory": "~/.codex", "isDefault": true},
            {"id": "codex-work", "tool": "codex", "label": "Codex İş", "color": "#7f8cf5"},
            {"id": "gemini-home", "tool": "gemini", "label": "Gemini"},
            {"id": "grok-x", "tool": "grok", "label": "Grok"},
            {"id": "opencode-free", "tool": "opencode", "label": "OpenCode"},
            {"id": "deepseek-api", "tool": "deepseek", "label": "DeepSeek"},
            {"id": "antigravity-default", "tool": "antigravity", "label": "Antigravity",
                "isDefault": true},
            {"id": "cursor-what", "tool": "cursor", "label": "Not a tool of ours"},
        ]))
        .unwrap(),
    )
    .unwrap();
    // No program of any tool: nothing real is found or run.
    let programs = dir.path().join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let with = |role: faustian_proto::Role| {
        let mut o = opts(&root);
        o.link.role = role;
        if let Some(p) = o.starter.program.take() {
            o.starter.program = Some(p.env("FAUSTIAN_TEST_PROGRAM_DIRS", &programs));
        }
        o
    };
    let mut first = with(faustian_proto::Role::Cli);
    let key = window::key_for(&mut first);
    let c = HubClient::connect(first).await.unwrap();
    let w = account(&c, "claude-work").await;
    assert_eq!(
        (&w["label"], &w["color"], &w["group"], &w["defaultModel"]),
        (
            &json!("Work"),
            &json!("#c96442"),
            &json!("Client A"),
            &json!("opus")
        )
    );
    assert!(w.get("directory").is_none(), "its folder is the root's");
    let p = account(&c, "claude-plain").await;
    assert_eq!(p["label"], "claude-plain", "no card: its folder's name");
    assert!(p.get("color").is_none() && p.get("group").is_none());
    let codex = account(&c, "codex-work").await;
    assert_eq!(
        (
            &codex["tool"],
            &codex["toolName"],
            &codex["label"],
            &codex["color"]
        ),
        (
            &json!("codex"),
            &json!("Codex"),
            &json!("Codex İş"),
            &json!("#7f8cf5")
        )
    );
    assert_eq!(codex["signedIn"], true, "its sign-in file is there");
    assert!(codex.get("signIn").is_none(), "{codex}");
    let gemini = account(&c, "gemini-home").await;
    assert_eq!(
        (&gemini["tool"], &gemini["signedIn"]),
        (&json!("gemini"), &json!(false))
    );
    let how = gemini["signIn"]["command"].as_str().unwrap_or_default();
    assert!(
        how.contains("GEMINI_CLI_HOME") && how.ends_with("gemini"),
        "{how}"
    );
    assert!(how.contains("gemini-home"), "its own folder: {how}");
    assert!(
        gemini["signIn"].get("then").is_none(),
        "Claude Code's /login alone"
    );
    let grok = account(&c, "grok-x").await;
    assert!(
        grok["signIn"]["command"]
            .as_str()
            .unwrap_or_default()
            .ends_with("grok login")
    );
    for (id, run) in [
        ("opencode-free", "opencode auth login"),
        ("deepseek-api", "opencode auth login --provider deepseek"),
    ] {
        let a = account(&c, id).await;
        assert!(a.get("signedIn").is_none(), "its folder does not say: {a}");
        let how = a["signIn"]["command"].as_str().unwrap_or_default();
        assert!(how.contains("XDG_DATA_HOME") && how.ends_with(run), "{how}");
    }
    let agy = account(&c, "antigravity-default").await;
    assert_eq!(
        (&agy["tool"], &agy["label"], &agy["signIn"]),
        (
            &json!("antigravity"),
            &json!("Antigravity"),
            &json!({"command": "agy acp --login"})
        )
    );
    assert!(
        agy.get("signedIn").is_none(),
        "the keyring is not read: {agy}"
    );
    let cursor = account(&c, "cursor-what").await;
    assert_eq!(
        (&cursor["tool"], &cursor["label"]),
        (&json!("claude"), &json!("cursor-what")),
        "a tool Faustian does not know: its folder is Claude Code's, as before"
    );
    let r = c.call_raw("accounts.list", json!({})).await.unwrap();
    let ids: Vec<&str> = r["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a["id"].as_str())
        .collect();
    assert!(
        !ids.contains(&"codex-default"),
        "the Codex card has no folder: {r}"
    );
    assert_eq!(ids.len(), 9, "{r}");
    let app = HubClient::connect(window::window(with(faustian_proto::Role::Ui), &key))
        .await
        .unwrap();
    // Its sign-in is its tool's, whose program is not here: the notice names the tool.
    match app
        .call_raw(
            "accounts.signIn",
            json!({"id": "codex-work", "cols": 80, "rows": 24}),
        )
        .await
    {
        Err(faustian_link::LinkError::Hub {
            detail: Some(d), ..
        }) => assert_eq!(
            (&d["code"], &d["args"]),
            (
                &json!("sign_in_no_program"),
                &json!({"tool": "codex", "name": "Codex", "program": "codex"})
            ),
            "{d:?}"
        ),
        other => panic!("refused, not {other:?}"),
    }
    // Nor does a chat start with it, though a .claude.json were there.
    std::fs::write(
        root.path().join("accounts/codex-work/.claude.json"),
        r#"{"oauthAccount": {}}"#,
    )
    .unwrap();
    let e = c
        .call_raw(
            "agent.start",
            json!({"account": "codex-work", "folder": dir.path().to_string_lossy()}),
        )
        .await
        .expect_err("not Claude Code's");
    assert!(e.to_string().contains("only Claude Code runs chats"), "{e}");
    app.close().await;
    stop(c, &root).await;
}

/// "Giriş yap" of each tool's account (`accounts.signIn`): the tool's own documented sign-in
/// command, in a terminal of the hub, with its variable set to the account's own folder (none
/// for Antigravity, one sign-in for the computer: its command alone); once the tool's sign-in
/// file is there (looked for, never opened), `accounts.changed` says it is signed in, and where
/// the folder cannot say (OpenCode, DeepSeek) nothing is said. With its program missing, the
/// notice names the tool, and the one whose program it runs on (DeepSeek on OpenCode's). Each program is the sign-in stand-in in a temporary folder, which
/// fails on a folder outside the test's root; no variable names a real home's folder of a tool.
#[tokio::test]
async fn each_agents_sign_in_runs_its_own_command_in_its_own_folder() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let programs = dir.path().join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let stub = |name: &str| {
        let file = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        };
        std::fs::copy(
            env!("CARGO_BIN_EXE_faustian-signin-stub"),
            programs.join(file),
        )
        .unwrap();
    };
    for name in ["codex", "gemini", "grok"] {
        stub(name);
    }
    // The stand-in fails on a folder outside the test's root, and writes nothing there.
    let outside = tempfile::tempdir().unwrap();
    let codex = programs.join(if cfg!(windows) { "codex.exe" } else { "codex" });
    let run = std::process::Command::new(&codex)
        .env("CODEX_HOME", outside.path())
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(3), "{run:?}");
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    let accounts = [
        ("codex-work", "codex", &["login", "--device-auth"][..]),
        ("gemini-home", "gemini", &[][..]),
        ("grok-x", "grok", &["login"][..]),
        ("opencode-free", "opencode", &["auth", "login"][..]),
        (
            "deepseek-api",
            "deepseek",
            &["auth", "login", "--provider", "deepseek"][..],
        ),
    ];
    let mut cards: Vec<Value> = accounts
        .iter()
        .map(|(id, tool, _)| {
            std::fs::create_dir_all(root.path().join("accounts").join(id)).unwrap();
            json!({"id": id, "tool": tool, "label": id})
        })
        .collect();
    cards.push(json!({"id": "antigravity-default", "tool": "antigravity",
        "label": "Antigravity", "isDefault": true}));
    std::fs::write(
        root.path().join("accounts.json"),
        serde_json::to_vec_pretty(&cards).unwrap(),
    )
    .unwrap();
    let mut o = opts(&root);
    if let Some(p) = o.starter.program.take() {
        o.starter.program = Some(p.env("FAUSTIAN_TEST_PROGRAM_DIRS", &programs));
    }
    let c = HubClient::connect(window::proven(o)).await.unwrap();
    let (_, mut events) = c
        .subscribe(faustian_link::Subscription::events(serde_json::Map::new()))
        .await
        .unwrap();
    let size = |id: &str| json!({"id": id, "cols": 80, "rows": 24});
    // What a stand-in saw, once it has written it.
    let seen = |at: std::path::PathBuf| async move {
        let mut check = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                check.tick().await;
                if let Ok(t) = std::fs::read_to_string(&at)
                    && t.contains("\nvar: ")
                {
                    return t;
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{} in time", at.display()))
    };
    // A tool's own folder in the home: no sign-in is pointed at one.
    let real: Vec<std::path::PathBuf> =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(std::path::PathBuf::from)
            .into_iter()
            .flat_map(|h| {
                [
                    ".claude",
                    ".codex",
                    ".gemini",
                    ".grok",
                    ".local/share",
                    ".local/share/opencode",
                ]
                .map(|d| h.join(d))
            })
            .collect();
    // DeepSeek runs on OpenCode's program: with none, the notice names OpenCode too.
    match c.call_raw("accounts.signIn", size("deepseek-api")).await {
        Err(faustian_link::LinkError::Hub {
            detail: Some(d), ..
        }) => assert_eq!(
            (&d["code"], &d["args"]),
            (
                &json!("sign_in_no_program"),
                &json!({"tool": "deepseek", "name": "DeepSeek", "program": "opencode",
                        "via": "OpenCode"})
            ),
            "{d:?}"
        ),
        other => panic!("refused, not {other:?}"),
    }
    stub("opencode");
    for (id, tool, args) in accounts {
        let r = c.call_raw("accounts.signIn", size(id)).await.unwrap();
        assert!(r["term"].is_string(), "{id}: its terminal: {r}");
        assert!(
            r.get("then").is_none(),
            "{id}: Claude Code's /login alone: {r}"
        );
        let folder = root.path().join("accounts").join(id);
        let said = seen(folder.join("stub-seen.txt")).await;
        let (got, var) = said.split_once("\nvar: ").unwrap();
        let got: Vec<&str> = got.lines().skip(1).collect();
        assert_eq!(got, args, "{id}: its tool's own sign-in");
        let var = std::path::PathBuf::from(var.trim_end());
        assert_eq!(var, folder, "{id}: its own folder");
        assert!(
            !real.contains(&var),
            "{id}: a real home's folder: {}",
            var.display()
        );
        let row = account(&c, id).await;
        assert_eq!(row["tool"], tool, "{row}");
    }
    // Signed in as its tool's file says: Codex, Gemini, Grok; OpenCode and DeepSeek cannot say.
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let faustian_link::StreamItem::Event(ev) =
                events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
            {
                let rows = ev.data["accounts"].as_array().unwrap();
                let yes = |id: &str| rows.iter().any(|a| a["id"] == id && a["signedIn"] == true);
                if yes("codex-work") && yes("gemini-home") && yes("grok-x") {
                    return;
                }
            }
        }
    })
    .await
    .expect("accounts.changed with the three signed in, in time");
    for id in ["opencode-free", "deepseek-api"] {
        let row = account(&c, id).await;
        assert!(row.get("signedIn").is_none(), "{row}");
    }
    // No Antigravity: the notice names it; with it, its command alone, in no folder.
    match c
        .call_raw("accounts.signIn", size("antigravity-default"))
        .await
    {
        Err(faustian_link::LinkError::Hub {
            detail: Some(d), ..
        }) => assert_eq!(
            (&d["code"], &d["args"]["name"]),
            (&json!("sign_in_no_program"), &json!("Antigravity")),
            "{d:?}"
        ),
        other => panic!("refused, not {other:?}"),
    }
    stub("agy");
    c.call_raw("accounts.signIn", size("antigravity-default"))
        .await
        .unwrap();
    let said = seen(dir.path().join("stub-seen.txt")).await;
    assert_eq!(said, "args:\nacp\n--login\nvar: \n", "{said}");
    assert!(
        !root.path().join("accounts/antigravity-default").exists(),
        "no folder"
    );
    // The terminals end with the hub (their programs wait for their input).
    stop(c, &root).await;
}

/// "Hesap ekle" (`accounts.add`): a Claude account of its own, its card written as v2 writes one
/// beside the others, its folder made; the answer and `accounts.changed` give its row, which says
/// how to sign in. The same name again is refused, and so is writing over a file that is not a
/// list of cards.
#[tokio::test]
async fn an_account_is_added_with_its_card_and_says_how_to_sign_in() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path()).unwrap();
    let codex = json!({"id": "codex-default", "tool": "codex", "label": "Codex",
        "directory": "~/.codex", "isDefault": true});
    std::fs::write(
        root.path().join("accounts.json"),
        serde_json::to_vec(&json!([codex])).unwrap(),
    )
    .unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    let (_, mut events) = c
        .subscribe(faustian_link::Subscription::events(serde_json::Map::new()))
        .await
        .unwrap();
    let r = c
        .call_raw("accounts.add", json!({"label": " İş Hesabı "}))
        .await
        .unwrap();
    let a = &r["account"];
    assert_eq!(
        (&a["id"], &a["label"], &a["signedIn"], &a["color"]),
        (
            &json!("claude-is-hesabi"),
            &json!("İş Hesabı"),
            &json!(false),
            &json!("#d97757")
        ),
        "{r}"
    );
    // Part by part, as the hub joins it: the card holds the system's separators (`\` on Windows).
    let folder = root.path().join("accounts").join("claude-is-hesabi");
    assert!(
        a["signIn"]["command"]
            .as_str()
            .is_some_and(|c| c.contains("claude-is-hesabi")),
        "{a}"
    );
    assert!(folder.is_dir());
    let cards: Value =
        serde_json::from_slice(&std::fs::read(root.path().join("accounts.json")).unwrap()).unwrap();
    assert_eq!(cards[0], codex, "the other card as it was");
    assert_eq!(cards[1]["directory"], json!(folder.to_string_lossy()));

    // accounts.changed says it, by its name.
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let faustian_link::StreamItem::Event(ev) =
                events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
                && ev.data["accounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["id"] == "claude-is-hesabi" && a["label"] == "İş Hesabı")
            {
                return;
            }
        }
    })
    .await
    .expect("accounts.changed with it in time");
    assert_eq!(account(&c, "claude-is-hesabi").await["label"], "İş Hesabı");

    let refusal = |args: Value| {
        let c = &c;
        async move {
            match c.call_raw("accounts.add", args).await {
                Err(faustian_link::LinkError::Hub {
                    code: Some(code),
                    detail,
                    ..
                }) => (code, detail.map(Value::Object)),
                other => panic!("refused, not {other:?}"),
            }
        }
    };
    use faustian_proto::ErrorCode::{BadArgs, Conflict, Refused};
    assert_eq!(
        refusal(json!({"label": "iş hesabı"})).await,
        (
            Conflict,
            Some(json!({"code": "account_exists", "args": {"id": "claude-is-hesabi"}}))
        )
    );
    assert_eq!(refusal(json!({"label": "  "})).await.0, BadArgs);
    std::fs::write(root.path().join("accounts.json"), "{not a list").unwrap();
    assert_eq!(
        refusal(json!({"label": "Other"})).await,
        (
            Refused,
            Some(json!({"code": "accounts_file_unreadable", "args": {"file": "accounts.json"}}))
        )
    );
    assert_eq!(
        std::fs::read_to_string(root.path().join("accounts.json")).unwrap(),
        "{not a list",
        "not written over"
    );
    stop(c, &root).await;
}

/// Hesap ekle for each of v2's seven tools, none of their programs needed: its card and folder as
/// v2 writes them, its `accounts.list` row of its tool, in its colour, with its tool's own
/// sign-in; then changed and removed as a Claude account is. Antigravity's one card has no folder
/// and points at its folder in the home, which is not made. A tool Faustian does not know is
/// refused. Listing the accounts writes nothing: v2's file, with a card that has no colour, stays
/// byte for byte as it was.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_of_each_tool_is_added_listed_changed_and_removed() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("accounts/claude-old")).unwrap();
    let file = root.path().join("accounts.json");
    let v2 = "[\n  {\n    \"id\": \"claude-old\",\n    \"tool\": \"claude\",\n    \"label\": \"Old\",\n    \"isDefault\": false\n  }\n]";
    std::fs::write(&file, v2).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    for _ in 0..2 {
        let r = c.call_raw("accounts.list", json!({})).await.unwrap();
        assert!(
            r["accounts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["id"] == "claude-old")
        );
    }
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        v2,
        "listing writes nothing"
    );

    let home = root.path().join("home");
    let want = [
        (
            "codex",
            "Work",
            "codex-work",
            "#10a37f",
            "codex login --device-auth",
        ),
        ("gemini", "Work", "gemini-work", "#4f8cfa", "gemini"),
        ("grok", "Work", "grok-work", "#c2c8d0", "grok login"),
        (
            "opencode",
            "Work",
            "opencode-work",
            "#fab283",
            "opencode auth login",
        ),
        (
            "deepseek",
            "Work",
            "deepseek-work",
            "#4d6bfe",
            "opencode auth login --provider deepseek",
        ),
        (
            "antigravity",
            "Varsayılan",
            "antigravity-default",
            "#9a7bf7",
            "agy acp --login",
        ),
    ];
    for (tool, label, id, colour, sign_in) in want {
        let r = c
            .call_raw("accounts.add", json!({"tool": tool, "label": label}))
            .await
            .unwrap_or_else(|e| panic!("{tool}: {e:?}"));
        let a = &r["account"];
        assert_eq!(
            (&a["id"], &a["tool"], &a["label"], &a["color"]),
            (&json!(id), &json!(tool), &json!(label), &json!(colour)),
            "{tool}: {r}"
        );
        let command = a["signIn"]["command"].as_str().unwrap_or_default();
        assert!(command.ends_with(sign_in), "{tool}: {command}");
        let folder = root.path().join("accounts").join(id);
        if tool == "antigravity" {
            assert!(!folder.exists(), "no folder of its own");
        } else {
            assert!(folder.is_dir() && command.contains(id), "{tool}: {command}");
        }
        assert_eq!(account(&c, id).await["tool"], tool);
    }
    let cards: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let agy = cards
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "antigravity-default")
        .unwrap();
    assert_eq!(
        (&agy["isDefault"], &agy["directory"]),
        (&json!(true), &json!(home.join(".gemini").to_string_lossy()))
    );
    assert!(!home.join(".gemini").exists(), "the home's folder not made");

    let r = c
        .call_raw(
            "accounts.update",
            json!({"id": "codex-work", "group": "İş"}),
        )
        .await
        .unwrap();
    assert_eq!(
        (&r["account"]["tool"], &r["account"]["group"]),
        (&json!("codex"), &json!("İş"))
    );
    for id in ["codex-work", "antigravity-default"] {
        let r = c
            .call_raw("accounts.remove", json!({"id": id}))
            .await
            .unwrap();
        assert_eq!(r["removed"], true, "{r}");
        let list = c.call_raw("accounts.list", json!({})).await.unwrap();
        assert!(
            !list["accounts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["id"] == id),
            "{id} gone: {list}"
        );
    }
    assert!(
        !root.path().join("accounts/codex-work").exists(),
        "moved to the trash"
    );

    let unknown = c
        .call_raw("accounts.add", json!({"tool": "cursor", "label": "X"}))
        .await;
    assert!(
        matches!(
            unknown,
            Err(faustian_link::LinkError::Hub {
                code: Some(faustian_proto::ErrorCode::BadArgs),
                ..
            })
        ),
        "{unknown:?}"
    );
    assert!(!root.path().join("accounts/cursor-x").exists());
    stop(c, &root).await;
}

/// A card changed (`accounts.update`): its name, colour, group and default model as v2's accounts
/// page changes them, the answer and `accounts.changed` with its new row; an account with a
/// folder and no card gets one; a bad change is refused and writes nothing.
#[tokio::test]
async fn an_accounts_card_is_changed_as_v2_changes_it() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    std::fs::create_dir_all(root.path().join("accounts/claude-plain")).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    c.call_raw("accounts.add", json!({"label": "Work"}))
        .await
        .unwrap();
    let (_, mut events) = c
        .subscribe(faustian_link::Subscription::events(serde_json::Map::new()))
        .await
        .unwrap();
    let r = c
        .call_raw(
            "accounts.update",
            json!({"id": "claude-work", "label": " Day job ", "color": "#ABCDEF",
                "group": "Client A", "defaultModel": "opus"}),
        )
        .await
        .unwrap();
    let a = &r["account"];
    assert_eq!(
        (&a["label"], &a["color"], &a["group"], &a["defaultModel"]),
        (
            &json!("Day job"),
            &json!("#abcdef"),
            &json!("Client A"),
            &json!("opus")
        ),
        "{r}"
    );
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let faustian_link::StreamItem::Event(ev) =
                events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
                && ev.data["accounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["id"] == "claude-work" && a["label"] == "Day job")
            {
                return;
            }
        }
    })
    .await
    .expect("accounts.changed with its new name in time");

    // The folder with no card: its card is written, in the group in use as it is written.
    let r = c
        .call_raw(
            "accounts.update",
            json!({"id": "claude-plain", "group": "client a"}),
        )
        .await
        .unwrap();
    assert_eq!(
        (&r["account"]["label"], &r["account"]["group"]),
        (&json!("claude-plain"), &json!("Client A")),
        "{r}"
    );
    let r = c
        .call_raw(
            "accounts.update",
            json!({"id": "claude-work", "group": "", "defaultModel": ""}),
        )
        .await
        .unwrap();
    assert!(
        r["account"].get("group").is_none() && r["account"].get("defaultModel").is_none(),
        "{r}"
    );

    let before = std::fs::read(root.path().join("accounts.json")).unwrap();
    let refused = |args: Value| {
        let c = &c;
        async move {
            match c.call_raw("accounts.update", args).await {
                Err(faustian_link::LinkError::Hub {
                    code: Some(code), ..
                }) => code,
                other => panic!("refused, not {other:?}"),
            }
        }
    };
    use faustian_proto::ErrorCode::{BadArgs, NotFound};
    assert_eq!(
        refused(json!({"id": "claude-work", "label": " ", "group": "x"})).await,
        BadArgs
    );
    assert_eq!(
        refused(json!({"id": "claude-work", "color": "red"})).await,
        BadArgs
    );
    assert_eq!(refused(json!({"id": "claude-work"})).await, BadArgs);
    assert_eq!(refused(json!({"id": "..", "label": "x"})).await, BadArgs);
    assert_eq!(
        refused(json!({"id": "claude-none", "label": "x"})).await,
        NotFound
    );
    assert_eq!(
        std::fs::read(root.path().join("accounts.json")).unwrap(),
        before,
        "nothing written"
    );
    stop(c, &root).await;
}

/// Kaldır (`accounts.remove`): refused while a chat of the account is not closed, then its
/// folder goes to the data root's trash (the answer says where) and its card goes, and
/// `accounts.changed` says so; a link where the folder is moves as the link alone; `..` and an
/// account none has are refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_account_is_removed_once_its_chats_are_closed() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let c = HubClient::connect(opts(&root)).await.unwrap();
    c.call_raw("accounts.add", json!({"label": "Work"}))
        .await
        .unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude-work", "folder": folder.to_string_lossy(), "prompt": "hi"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();

    let refusal = |op: &'static str, args: Value| {
        let c = &c;
        async move {
            match c.call_raw(op, args).await {
                Err(faustian_link::LinkError::Hub {
                    code: Some(code),
                    detail,
                    ..
                }) => (code, detail.map(Value::Object)),
                other => panic!("refused, not {other:?}"),
            }
        }
    };
    use faustian_proto::ErrorCode::{BadArgs, Conflict, NotFound};
    assert_eq!(
        refusal("accounts.remove", json!({"id": "claude-work"})).await,
        (
            Conflict,
            Some(json!({"code": "account_busy", "args": {"id": "claude-work", "chats": 1}}))
        )
    );
    let work = root.path().join("accounts/claude-work");
    assert!(work.is_dir(), "nothing removed while it is busy");

    c.call_raw("chat.close", json!({"chat": chat, "stop": true}))
        .await
        .unwrap();
    let (_, mut events) = c
        .subscribe(faustian_link::Subscription::events(serde_json::Map::new()))
        .await
        .unwrap();
    std::fs::write(work.join(".claude.json"), "{}").unwrap();
    let r = c
        .call_raw("accounts.remove", json!({"id": "claude-work"}))
        .await
        .unwrap();
    assert_eq!(
        (&r["id"], &r["removed"]),
        (&json!("claude-work"), &json!(true))
    );
    let trash = r["trash"].as_str().expect("where it went");
    assert!(trash.starts_with("trash/accounts/claude-work-"), "{r}");
    assert!(!work.exists());
    assert!(
        root.path().join(trash).join(".claude.json").exists(),
        "in the trash with all in it"
    );
    let cards: Value =
        serde_json::from_slice(&std::fs::read(root.path().join("accounts.json")).unwrap()).unwrap();
    assert_eq!(cards, json!([]), "its card gone");
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let faustian_link::StreamItem::Event(ev) =
                events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
                && !ev.data["accounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["id"] == "claude-work")
            {
                return;
            }
        }
    })
    .await
    .expect("accounts.changed without it in time");

    // A link where the folder is (Faustian 2's folder of the account, say): the link alone.
    #[cfg(unix)]
    {
        let v2 = dir.path().join("v2-account");
        std::fs::create_dir_all(&v2).unwrap();
        std::fs::write(v2.join(".claude.json"), "{}").unwrap();
        let linked = root.path().join("accounts/claude-v2");
        std::os::unix::fs::symlink(&v2, &linked).unwrap();
        let r = c
            .call_raw("accounts.remove", json!({"id": "claude-v2"}))
            .await
            .unwrap();
        assert!(linked.symlink_metadata().is_err(), "the link is gone");
        let m = root
            .path()
            .join(r["trash"].as_str().unwrap())
            .symlink_metadata()
            .unwrap();
        assert!(m.file_type().is_symlink(), "the link itself in the trash");
        assert!(v2.join(".claude.json").exists(), "what it names is left");
    }

    assert_eq!(
        refusal("accounts.remove", json!({"id": ".."})).await.0,
        BadArgs
    );
    assert_eq!(
        refusal("accounts.remove", json!({"id": "/tmp"})).await.0,
        BadArgs
    );
    assert_eq!(
        refusal("accounts.remove", json!({"id": "claude-none"}))
            .await
            .0,
        NotFound
    );
    assert!(
        root.path().join("accounts").is_dir(),
        "the accounts folder stays"
    );
    stop(c, &root).await;
}

/// "Giriş yap" (`accounts.signIn`): Claude Code with the account's folder in a terminal of the
/// hub, which the card shows; once it has signed in, `accounts.changed` says so. The same
/// account's terminal is given again while it runs, also to `term.rerun` of an ended one, which
/// otherwise starts it again in its place; only the proven window opens one; no Claude Code is said with
/// how to install it. Claude Code here is a script that signs in as `/login` would and
/// waits.
#[cfg(unix)]
#[tokio::test]
async fn an_account_is_signed_in_in_a_terminal_of_the_hub() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let programs = dir.path().join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let claude = programs.join("claude");
    std::fs::write(
        &claude,
        "#!/bin/sh\n\
         printf '%s' '{\"oauthAccount\": {\"planDisplayName\": \"Test Plan\"}}' \
           > \"$CLAUDE_CONFIG_DIR/.claude.json\"\n\
         echo \"signed in: $CLAUDE_CONFIG_DIR\"\n\
         exec /bin/cat\n",
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let at = |role: faustian_proto::Role| {
        let mut o = opts(&root);
        o.link.role = role;
        if let Some(p) = o.starter.program.take() {
            o.starter.program = Some(p.env("FAUSTIAN_TEST_PROGRAM_DIRS", &programs));
        }
        o
    };
    let c = HubClient::connect(window::proven(at(faustian_proto::Role::Ui)))
        .await
        .unwrap();
    c.call_raw("accounts.add", json!({"label": "Work"}))
        .await
        .unwrap();
    let (_, mut events) = c
        .subscribe(faustian_link::Subscription::events(serde_json::Map::new()))
        .await
        .unwrap();
    let size = json!({"id": "claude-work", "cols": 80, "rows": 24});
    let r = c.call_raw("accounts.signIn", size.clone()).await.unwrap();
    let term = r["term"].as_str().expect("its terminal").to_string();
    // The script writes the account's .claude.json as soon as it starts (Claude Code does too):
    // what to type is read from the folder before that, so a fresh one is said to need none.
    assert!(
        r.get("then").is_none(),
        "a fresh folder signs in by itself: {r}"
    );

    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let faustian_link::StreamItem::Event(ev) =
                events.next().await.expect("the stream goes on")
                && ev.event == "accounts.changed"
                && ev.data["accounts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|a| a["id"] == "claude-work" && a["signedIn"] == true)
            {
                return;
            }
        }
    })
    .await
    .expect("accounts.changed with it signed in, in time");
    let w = account(&c, "claude-work").await;
    assert_eq!(
        (&w["signedIn"], &w["plan"]),
        (&json!(true), &json!("Test Plan"))
    );

    let list = c.call_raw("term.list", json!({})).await.unwrap();
    let row = list["terms"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["term"] == term.as_str())
        .unwrap_or_else(|| panic!("{list}"))
        .clone();
    assert_eq!(
        (&row["purpose"], &row["account"], &row["title"]),
        (&json!("signin"), &json!("claude-work"), &json!("Work")),
        "{row}"
    );
    let again = c.call_raw("accounts.signIn", size.clone()).await.unwrap();
    assert_eq!(
        (&again["term"], &again["again"]),
        (&json!(term), &json!(true)),
        "{again}"
    );

    // Its program ends (end of input for the script's cat); "Giriş yap" again opens another.
    // Started again (term.rerun), the ended one gives that one while it runs, and once that has
    // ended too, it starts in its own place.
    let ends = |c: HubClient, t: String| async move {
        let mut args = serde_json::Map::new();
        args.insert("term".into(), json!(t));
        let (_, mut watch) = c
            .subscribe(faustian_link::Subscription {
                op: "term.subscribe".into(),
                args,
                resume: faustian_link::Resume::Seq,
            })
            .await
            .unwrap();
        c.call_raw("term.input", json!({"term": t, "data": "\u{4}"}))
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                if let faustian_link::StreamItem::Event(ev) =
                    watch.next().await.expect("the stream goes on")
                    && ev.event == "term.exit"
                {
                    return;
                }
            }
        })
        .await
        .expect("term.exit in time");
        c
    };
    let c = ends(c, term.clone()).await;
    let second = c.call_raw("accounts.signIn", size.clone()).await.unwrap();
    // The folder has been used by now: Claude Code opens without its sign-in, so /login.
    assert_eq!(second["then"], "/login", "{second}");
    let second = second["term"].as_str().expect("another").to_string();
    assert_ne!(second, term);
    let given = c
        .call_raw("term.rerun", json!({"term": term}))
        .await
        .unwrap();
    assert_eq!(
        (&given["term"], &given["again"]),
        (&json!(second), &json!(true)),
        "{given}"
    );
    let c = ends(c, second.clone()).await;
    let rerun = c
        .call_raw("term.rerun", json!({"term": term}))
        .await
        .unwrap();
    assert_eq!(rerun["term"], term.as_str(), "{rerun}");
    assert!(rerun.get("again").is_none(), "{rerun}");
    c.call_raw("term.close", json!({"term": second}))
        .await
        .unwrap();

    let refused = |c: HubClient, args: Value| async move {
        let r = match c.call_raw("accounts.signIn", args).await {
            Err(faustian_link::LinkError::Hub {
                code: Some(code),
                detail,
                ..
            }) => (code, detail.map(Value::Object)),
            other => panic!("refused, not {other:?}"),
        };
        (c, r)
    };
    use faustian_proto::ErrorCode::{BadArgs, NotFound, Refused};
    // Only the proven window (plan/19-pencere-kaniti-tr.md §3): the CLI, and a window with no
    // window key, are refused.
    for (who, role) in [
        ("the CLI", faustian_proto::Role::Cli),
        ("a ui with no window key", faustian_proto::Role::Ui),
    ] {
        let other = HubClient::connect(at(role)).await.unwrap();
        let (other, (code, detail)) = refused(other, size.clone()).await;
        assert_eq!(
            (code, &detail.expect("its notice")["code"]),
            (Refused, &json!("proven_window_only")),
            "{who}"
        );
        other.close().await;
    }
    let (c, (code, _)) = refused(c, json!({"id": "..", "cols": 80, "rows": 24})).await;
    assert_eq!(code, BadArgs);
    let (c, (code, _)) = refused(c, json!({"id": "claude-none", "cols": 80, "rows": 24})).await;
    assert_eq!(code, NotFound);

    c.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    std::fs::remove_file(&claude).unwrap();
    let (c, (code, detail)) = refused(c, size).await;
    let detail = detail.expect("its notice");
    assert_eq!(
        (code, &detail["code"]),
        (Refused, &json!("sign_in_no_claude"))
    );
    assert!(
        detail["args"]["command"]
            .as_str()
            .is_some_and(|c| c.contains("claude.ai/install")),
        "{detail}"
    );
    stop(c, &root).await;
}
