//! When an agent cannot start, the chat fails at once with a notice that says why and what to
//! do, and its next message tries again: what the computer lacks, one step at a time in the
//! order it is done and each with its own command alone (the `claude` command, Node.js, the
//! adapter), an account not signed in (`accounts.list` says so; the sign-in command is named),
//! no adapter installed (the install command), an agent that exits
//! at start (its error, and how to reinstall), one that does not answer (a time limit), and one
//! that exits in a turn (the next message starts it anew, with its session). A folder the agent
//! cannot work in (not there, a file, not readable, not a full path) is refused at once, saying
//! why, and nothing is made. A chat whose agent failed to start says not_started (and why),
//! not interrupted: no turn was cut short.
//!
//! The real `~/.faustian` is never reached: HOME is an empty scratch folder, the adapters folder
//! a scratch one, and `FAUSTIAN_TEST_PROGRAM_DIRS` stands for the whole program search where
//! the real agent's path is taken (what is installed there is files never run as programs,
//! but for a `node` that only exits).

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fs")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, program: HubProgram) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(program);
    o
}

/// Waits until the chat has failed with `n` notices; its notices.
async fn failed_with(c: &HubClient, chat: &str, n: usize) -> Vec<String> {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            let notices: Vec<String> = page["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|i| i["kind"] == "notice")
                .map(|i| i["text"].as_str().unwrap_or("").to_string())
                .collect();
            if page["meta"]["state"] == "failed" && notices.len() >= n {
                return notices;
            }
        }
    })
    .await
    .expect("the chat fails in time")
}

async fn ends(pid: u32) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the process ends within 10 s");
}

async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    ends(pid).await;
}

/// The chat's outcome and notStarted in the list, the same in its page's meta.
async fn outcome(c: &HubClient, chat: &str) -> (Value, Value) {
    let rows = c.call_raw("chats.list", json!({})).await.unwrap();
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == chat)
        .cloned()
        .expect("the chat's row");
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let got = (
        row["outcome"].clone(),
        row.get("notStarted").cloned().unwrap_or(Value::Null),
    );
    assert_eq!(
        (
            page["meta"]["outcome"].clone(),
            page["meta"]
                .get("notStarted")
                .cloned()
                .unwrap_or(Value::Null)
        ),
        got,
        "the meta says what the list says"
    );
    got
}

/// A file the program search takes for `name` (`.exe` on Windows); a script that only exits.
fn program(bin: &Path, name: &str) -> std::path::PathBuf {
    let p = bin.join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    });
    std::fs::create_dir_all(bin).unwrap();
    std::fs::write(&p, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    p
}

/// The stand-in agent as the program `name` in `bin`: what the real path starts (`node` with
/// the adapter's entry) is then the stand-in, which answers as Claude's adapter does.
fn stand_in(bin: &Path, name: &str) -> std::path::PathBuf {
    let p = bin.join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    });
    std::fs::create_dir_all(bin).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_faustian-acp-stub"), &p).unwrap();
    p
}

/// The adapter's entry point in `adapters`, as npm puts it, of the version tried.
fn adapter(adapters: &Path) -> std::path::PathBuf {
    let entry = faustian_agent::adapter_entry(adapters);
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(&entry, "").unwrap();
    std::fs::write(
        entry
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("package.json"),
        json!({"version": faustian_agent::ADAPTER_VERSION}).to_string(),
    )
    .unwrap();
    entry
}

/// The chat's notices once it has failed with `n` of them.
async fn failed_notices(c: &HubClient, chat: &str, n: usize) -> Vec<Value> {
    failed_with(c, chat, n).await;
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice")
        .cloned()
        .collect()
}

async fn start(c: &HubClient, folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let r = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy()}),
        )
        .await
        .unwrap();
    r["chat"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_sign_in_then_no_adapter_each_says_what_to_do_and_the_next_message_tries_again() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    // No stand-in agent: the real path. What it runs on is installed, so the sign-in is what
    // is missing; the adapter goes after. (`node` is the stand-in, as the adapter it runs
    // answers: a folder Claude Code was run with but not signed in is refused.)
    let bin = dir.path().join("bin");
    let adapters = dir.path().join("adapters");
    stand_in(&bin, "node");
    program(&bin, "claude");
    let entry = adapter(&adapters);
    let program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env("FAUSTIAN_ACP_ADAPTERS", &adapters)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty);
    let c = HubClient::connect(opts(&root, program)).await.unwrap();
    // A new root: the default account, not signed in, saying how to sign in; its folder made.
    let accounts = c.call_raw("accounts.list", json!({})).await.unwrap();
    let rows = accounts["accounts"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{accounts}");
    assert_eq!(
        (&rows[0]["id"], &rows[0]["signedIn"]),
        (&json!("claude"), &json!(false))
    );
    let command = rows[0]["signIn"]["command"].as_str().unwrap();
    assert!(command.contains("CLAUDE_CONFIG_DIR"), "{command}");
    // A fresh folder: Claude Code opens on its sign-in by itself, nothing to type in it.
    assert!(rows[0]["signIn"].get("then").is_none(), "{}", rows[0]);
    assert!(root.path().join("accounts/claude").is_dir());

    let chat = start(&c, &dir.path().join("work")).await;
    let notices = failed_with(&c, &chat, 1).await;
    let n = &notices[0];
    assert!(n.contains("is not signed in"), "{n}");
    assert!(
        n.contains("CLAUDE_CONFIG_DIR") && !n.contains("/login"),
        "{n}"
    );
    // The command last but for "Then send…", after spaces: no period is copied with it. On
    // Windows "(PowerShell)" says where to paste it, after spaces too, so it is not copied.
    let shell = if cfg!(windows) { "   (PowerShell)" } else { "" };
    assert!(
        n.ends_with(&format!("{command}{shell}   Then send your message again.")),
        "{n}"
    );
    // Its code and args, for the window to say it in the user's language.
    let page = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    let item = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["kind"] == "notice")
        .cloned()
        .unwrap();
    assert_eq!(item["code"], "sign_in_needed");
    assert_eq!(item["args"]["account"], "claude");
    assert_eq!(item["args"]["then"], "", "{item}");
    // No turn ran, so none was cut short: not started, saying why.
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("not_started"), json!("sign_in_needed"))
    );
    assert!(
        item["args"]["command"]
            .as_str()
            .unwrap()
            .contains("CLAUDE_CONFIG_DIR"),
        "{item}"
    );
    let accounts = c.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(
        (
            &accounts["accounts"][0]["id"],
            &accounts["accounts"][0]["signedIn"]
        ),
        (&json!("claude"), &json!(false))
    );
    // How to sign in, to copy: the command alone, then what to type.
    let sign_in = &accounts["accounts"][0]["signIn"];
    let command = sign_in["command"].as_str().expect("signIn.command");
    assert!(
        command.contains("CLAUDE_CONFIG_DIR") && command.ends_with("claude"),
        "{command}"
    );
    assert!(n.contains(command), "the notice says the same command: {n}");

    // Claude Code has been run with the folder (signed out since): `/login` is typed in it.
    std::fs::write(
        root.path().join("accounts/claude/.claude.json"),
        r#"{"hasCompletedOnboarding": true}"#,
    )
    .unwrap();
    // The adapter's "not signed in" comes after its refusal (as the hub may see the two): the
    // refusal alone holds the next start back.
    std::fs::write(root.path().join("accounts/claude/stub-auth-late"), "").unwrap();
    let accounts = c.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(
        accounts["accounts"][0]["signIn"]["then"], "/login",
        "{accounts}"
    );
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    // The folder cannot say whether it is signed in (an API key leaves nothing there): the
    // agent is asked, and refuses, in its own words.
    let n = &failed_notices(&c, &chat, 2).await[1];
    assert_eq!(n["code"], "sign_in_needed", "{n}");
    assert_eq!(n["args"]["then"], "/login", "{n}");
    assert!(
        n["args"]["error"]
            .as_str()
            .unwrap()
            .ends_with("Authentication required"),
        "{n}"
    );
    // The message sent waits (it reached no agent), and goes once signed in.
    assert_eq!(n["args"]["queued"], true, "{n}");
    let text = n["text"].as_str().unwrap();
    assert!(
        text.contains("then type /login")
            && text.ends_with("Your message waits and goes by itself once that is done."),
        "{n}"
    );
    // Its word holds the next start back before it is tried: the same notice, said in place.
    c.call_raw("chat.send", json!({"chat": chat, "text": "and again"}))
        .await
        .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let p = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if p["meta"]["queued"] == json!(["again", "and again"])
                && p["meta"]["state"] == "failed"
                && p["items"].as_array().unwrap().last().unwrap()["args"]
                    .get("error")
                    .is_none()
            {
                return p;
            }
        }
    })
    .await
    .expect("held back in time");
    let ns: Vec<&Value> = p["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "notice")
        .collect();
    assert_eq!(ns.len(), 2, "{ns:?}");
    assert_eq!(ns[1]["code"], "sign_in_needed", "{ns:?}");

    // Signed in (what /login writes, as far as faustiand reads it), the adapter gone meanwhile:
    // accounts.list says so, and the next message tries again; now the adapter is missing, and
    // the notice says how to install it.
    std::fs::remove_file(&entry).unwrap();
    std::fs::write(
        root.path()
            .join("accounts")
            .join("claude")
            .join(".claude.json"),
        r#"{"oauthAccount": {"accountUuid": "test"}}"#,
    )
    .unwrap();
    let accounts = c.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(accounts["accounts"][0]["signedIn"], true);
    assert!(accounts["accounts"][0].get("signIn").is_none());
    let sent = c
        .call_raw("chat.send", json!({"chat": chat, "text": "hello"}))
        .await
        .unwrap();
    assert_eq!(sent["status"], "sent", "a failed chat takes a message");
    let notices = failed_with(&c, &chat, 3).await;
    let n = &notices[2];
    assert!(n.contains("adapter is not installed"), "{n}");
    assert!(n.contains("npm install --prefix"), "{n}");
    assert!(
        n.ends_with("Your message waits and goes by itself once that is done."),
        "the messages sent wait: {n}"
    );
    let (said, why) = outcome(&c, &chat).await;
    assert_eq!(said, "not_started");
    assert_eq!(why, "setup_needed", "the reason is the latest start's");
    stop(c, &root).await;
}

/// A computer with nothing installed and an account not signed in hears of one step at a time,
/// in the order it is done, each notice with that step's command alone: the `claude` command
/// (the sign-in runs it), Node.js, the adapter, then the sign-in. Signed in, the `claude`
/// command is no longer needed (the adapter has its own copy): the start goes on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bare_computer_hears_of_claude_then_node_then_the_adapter_then_the_sign_in() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    let bin = dir.path().join("bin");
    let adapters = dir.path().join("adapters");
    for d in [&empty, &bin, &adapters] {
        std::fs::create_dir_all(d).unwrap();
    }
    let program_env = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", "")
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env("FAUSTIAN_ACP_ADAPTERS", &adapters)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty);
    let c = HubClient::connect(opts(&root, program_env)).await.unwrap();
    // The marks of each step's command: a notice has its own and none of the others'.
    let claude = "https://claude.ai/install.";
    let npm = "npm install --prefix";
    let sign_in = "CLAUDE_CONFIG_DIR";
    let only = |n: &Value, mine: &str| {
        let text = n["text"].as_str().unwrap();
        for other in [claude, npm, sign_in, "brew install", "winget install"] {
            assert_eq!(text.contains(other), other == mine, "{other}: {n}");
        }
        // A message waits (sent after the first notice): it goes by itself once done.
        let tail = if n["args"]["queued"] == true {
            "Your message waits and goes by itself once that is done."
        } else {
            "Then send your message again."
        };
        assert!(text.ends_with(tail), "{n}");
        // A command to copy is followed by spaces, not by a period that would be copied too.
        let command = n["args"]["command"].as_str().unwrap();
        if !command.is_empty() {
            assert!(text.contains(&format!("{command}   ")), "{n}");
            assert!(!text.contains(&format!("{command}.")), "{n}");
        }
    };

    let chat = start(&c, &dir.path().join("work")).await;
    let n = &failed_notices(&c, &chat, 1).await[0];
    assert_eq!(
        (&n["code"], &n["args"]["what"]),
        (&json!("setup_needed"), &json!("claude")),
        "{n}"
    );
    assert!(
        n["args"]["command"].as_str().unwrap().contains(claude),
        "{n}"
    );
    only(n, claude);
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("not_started"), json!("setup_needed"))
    );

    program(&bin, "claude");
    c.call_raw("chat.send", json!({"chat": chat, "text": "one"}))
        .await
        .unwrap();
    let n = &failed_notices(&c, &chat, 2).await[1];
    assert_eq!(
        (&n["code"], &n["args"]["what"]),
        (&json!("setup_needed"), &json!("node")),
        "{n}"
    );
    assert_eq!(n["args"]["url"], "https://nodejs.org", "{n}");
    let node = if cfg!(target_os = "macos") {
        "brew install"
    } else if cfg!(windows) {
        "winget install"
    } else {
        "https://nodejs.org"
    };
    assert!(n["text"].as_str().unwrap().contains(node), "{n}");
    only(n, node);
    // Not found: it says where it was looked for, the version managers' folders too.
    let looked = n["args"]["looked"].as_str().unwrap();
    assert!(
        looked.starts_with("PATH, ") && looked.contains("nvm"),
        "{n}"
    );
    assert!(
        n["text"]
            .as_str()
            .unwrap()
            .contains(&format!("Looked in: {looked}.")),
        "{n}"
    );

    program(&bin, "node");
    c.call_raw("chat.send", json!({"chat": chat, "text": "two"}))
        .await
        .unwrap();
    let n = &failed_notices(&c, &chat, 3).await[2];
    assert_eq!(
        (&n["code"], &n["args"]["what"]),
        (&json!("setup_needed"), &json!("adapter")),
        "{n}"
    );
    assert!(
        n["args"]["command"].as_str().unwrap().starts_with(npm),
        "{n}"
    );
    assert_eq!(n["args"]["looked"], "", "not a program on PATH: {n}");
    only(n, npm);

    adapter(&adapters);
    c.call_raw("chat.send", json!({"chat": chat, "text": "three"}))
        .await
        .unwrap();
    let n = &failed_notices(&c, &chat, 4).await[3];
    assert_eq!(n["code"], "sign_in_needed", "{n}");
    only(n, sign_in);

    // Signed in, `claude` gone: no step is missing, so the start goes on, by itself on the
    // sign-in (to the `node` here, which only exits: the agent did not start).
    std::fs::remove_file(program(&bin, "claude")).unwrap();
    let account = root.path().join("accounts").join("claude");
    std::fs::write(
        account.join(".claude.json"),
        r#"{"oauthAccount": {"accountUuid": "test"}}"#,
    )
    .unwrap();
    let n = &failed_notices(&c, &chat, 5).await[4];
    assert!(
        n["code"] != "setup_needed" && n["code"] != "sign_in_needed",
        "{n}"
    );
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_that_exits_or_hangs_at_start_or_in_a_turn_says_what_to_do() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let program = || {
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
            .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty)
    };
    // The start's time limit as it is: an agent that exits at start is not taken for one that
    // does not answer on a busy machine. A hub of its own with a short one for that below.
    let c = HubClient::connect(opts(&root, program())).await.unwrap();

    // Exits at start (a broken install): its error, and how to reinstall.
    let chat = start(&c, &dir.path().join("exit-at-start")).await;
    let n = &failed_with(&c, &chat, 1).await[0];
    assert!(
        n.contains("did not start") && n.contains("Cannot find module"),
        "{n}"
    );
    assert!(
        n.contains("reinstall") && n.contains("npm install --prefix"),
        "{n}"
    );
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("not_started"), json!("agent_did_not_start"))
    );
    // The reinstall command is followed by spaces, not by a period copied with it.
    let install = failed_notices(&c, &chat, 1).await[0]["args"]["install"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        n.ends_with(&format!("{install}   Then send your message again.")),
        "{n}"
    );
    // What kind of failure, for a short sentence, beside the raw error.
    let n = &failed_notices(&c, &chat, 1).await[0];
    assert_eq!(
        (&n["args"]["kind"], &n["args"]["code"]),
        (&json!("exited"), &json!(1)),
        "{n}"
    );
    assert!(
        n["args"]["error"]
            .as_str()
            .unwrap()
            .contains("Cannot find module"),
        "{n}"
    );

    // Never answers: the time limit fails the chat (and ends the process), not a wait for ever.
    let short_root = Root::from_flag(dir.path().join("s"));
    let short = HubClient::connect(opts(
        &short_root,
        program().env("FAUSTIAN_AGENT_START_MS", "1000"),
    ))
    .await
    .unwrap();
    let hang = dir.path().join("no-answer");
    let chat = start(&short, &hang).await;
    let n = &failed_with(&short, &chat, 1).await[0];
    assert!(n.contains("did not answer within 1 s"), "{n}");
    let pid: u32 = std::fs::read_to_string(hang.join("stub.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    ends(pid).await;
    stop(short, &short_root).await;

    // Exits in a turn: the notice says to send again, and that starts it anew with its session.
    let work = dir.path().join("work");
    let chat = start(&c, &work).await;
    c.call_raw("chat.send", json!({"chat": chat, "text": "exit now"}))
        .await
        .unwrap();
    let n = &failed_with(&c, &chat, 1).await[0];
    assert!(n.contains("exited (code 3)"), "{n}");
    assert!(n.contains("Send your message again"), "{n}");
    assert_eq!(
        outcome(&c, &chat).await,
        (json!("interrupted"), Value::Null),
        "a turn the agent died in was cut short"
    );
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let page: Value = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let page = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            let answered = page["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent" && i["text"] == "echo: again");
            if answered && page["meta"]["state"] == "idle" {
                return page;
            }
        }
    })
    .await
    .expect("answered in time");
    assert_eq!(page["meta"]["state"], "idle");
    assert_eq!(outcome(&c, &chat).await, (json!("done"), Value::Null));
    assert_eq!(
        std::fs::read_to_string(work.join("loaded")).unwrap(),
        "stub-1",
        "the new agent took up the session"
    );
    stop(c, &root).await;
}

/// A chat whose agent did not start keeps its first message waiting, and the notice says to send
/// it again: sent again, it goes to the agent once, not twice. Another message goes after it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_first_message_sent_again_after_a_failed_start_goes_once() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty);
    let c = HubClient::connect(opts(&root, program)).await.unwrap();
    let answers = |page: &Value| -> Vec<String> {
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "agent")
            .map(|i| i["text"].as_str().unwrap_or("").to_string())
            .collect()
    };
    let idle_with = |chat: String, want: usize| {
        let c = c.clone();
        async move {
            let mut check = tokio::time::interval(Duration::from_millis(50));
            tokio::time::timeout(Duration::from_secs(20), async {
                loop {
                    check.tick().await;
                    let page = c
                        .call_raw("chat.page", json!({"chat": chat}))
                        .await
                        .unwrap();
                    if page["meta"]["state"] == "idle"
                        && page["meta"]["queued"]
                            .as_array()
                            .is_none_or(|q| q.is_empty())
                        && answers(&page).len() >= want
                    {
                        return page;
                    }
                }
            })
            .await
            .expect("answered in time")
        }
    };

    for (again, want) in [
        ("first", vec!["echo: first"]),
        ("second", vec!["echo: first", "echo: second"]),
    ] {
        let work = dir.path().join(format!("work-{again}"));
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("exit-at-start"), "").unwrap();
        let r = c
            .call_raw(
                "agent.start",
                json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": "first"}),
            )
            .await
            .unwrap();
        let chat = r["chat"].as_str().unwrap().to_string();
        let n = &failed_with(&c, &chat, 1).await[0];
        assert!(n.contains("Your message waits"), "{n}");
        let page = c
            .call_raw("chat.page", json!({"chat": chat}))
            .await
            .unwrap();
        assert_eq!(page["meta"]["queued"], json!(["first"]), "it waits");

        // Mended; the user sends as the notice says.
        std::fs::remove_file(work.join("exit-at-start")).unwrap();
        c.call_raw("chat.send", json!({"chat": chat, "text": again}))
            .await
            .unwrap();
        let page = idle_with(chat.clone(), want.len()).await;
        assert_eq!(answers(&page), want, "{again}");
        let users: Vec<&Value> = page["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "user")
            .map(|i| &i["text"])
            .collect();
        let shown: Vec<Value> = want.iter().map(|w| json!(&w[6..])).collect();
        assert_eq!(users, shown.iter().collect::<Vec<_>>(), "{again}");
    }
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_the_agent_cannot_work_in_is_refused_saying_why() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty);
    let c = HubClient::connect(opts(&root, program)).await.unwrap();
    let refused = |folder: String| {
        let c = &c;
        async move {
            match c
                .call_raw(
                    "agent.start",
                    json!({"account": "claude", "folder": folder}),
                )
                .await
            {
                Err(faustian_link::LinkError::Hub {
                    code: Some(faustian_proto::ErrorCode::BadArgs),
                    message,
                    detail,
                    ..
                }) => (message, Value::Object(detail.expect("a detail"))),
                other => panic!("refused as BAD_ARGS, not {other:?}"),
            }
        }
    };
    // The words, and beside them a code and args the window can say in the user's language.
    let gone = dir.path().join("gone");
    let (m, d) = refused(gone.to_string_lossy().into_owned()).await;
    assert!(m.contains("does not exist") && m.contains("gone"), "{m}");
    assert_eq!(
        d,
        json!({"code": "folder_missing", "args": {"folder": gone.to_string_lossy()}})
    );
    let file = dir.path().join("notes.md");
    std::fs::write(&file, "x").unwrap();
    let (m, d) = refused(file.to_string_lossy().into_owned()).await;
    assert!(m.contains("is a file, not a folder"), "{m}");
    assert_eq!(d["code"], "folder_is_file");
    let (m, d) = refused("work".into()).await;
    assert!(m.contains("is not a full path"), "{m}");
    assert_eq!(
        d,
        json!({"code": "folder_not_full_path", "args": {"folder": "work"}})
    );
    let (m, d) = refused(String::new()).await;
    assert!(m.contains("No folder was given"), "{m}");
    assert_eq!(d, json!({"code": "folder_none", "args": {}}));

    // A folder this user may not read (where permissions say so: not on Windows, not as root).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = dir.path().join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read_dir(&locked).is_err() {
            let (m, d) = refused(locked.to_string_lossy().into_owned()).await;
            assert!(
                m.contains("cannot be read") && m.contains("permission denied"),
                "{m}"
            );
            assert_eq!(
                d,
                json!({"code": "folder_unreadable",
                    "args": {"folder": locked.to_string_lossy(), "error": "permission denied"}})
            );
        }
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    // Nothing was made: no chat, and not even the account's folder.
    assert_eq!(
        c.call_raw("chats.list", json!({})).await.unwrap(),
        json!([])
    );
    assert!(!root.path().join("accounts").join("claude").exists());
    stop(c, &root).await;
}

/// Every refusal of `agent.start` (and of a nickname in `chat.rename`) says, beside its English
/// message, a code and args in its detail, so the window can say it in the user's language.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_start_says_a_code_for_the_users_language() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"));
    let c = HubClient::connect(opts(&root, program)).await.unwrap();
    let f = folder.to_string_lossy().into_owned();
    let refusal = |op: &'static str, args: Value| {
        let c = &c;
        async move {
            match c.call_raw(op, args).await {
                Err(faustian_link::LinkError::Hub {
                    code: Some(code),
                    detail,
                    ..
                }) => (code, Value::Object(detail.expect("a detail"))),
                other => panic!("refused, not {other:?}"),
            }
        }
    };
    use faustian_proto::ErrorCode::{BadArgs, Conflict};
    assert_eq!(
        refusal("agent.start", json!({"folder": f})).await,
        (BadArgs, json!({"code": "account_missing", "args": {}}))
    );
    assert_eq!(
        refusal("agent.start", json!({"account": "no way!", "folder": f})).await,
        (
            BadArgs,
            json!({"code": "account_invalid", "args": {"account": "no way!"}})
        )
    );
    let long = "n".repeat(201);
    assert_eq!(
        refusal(
            "agent.start",
            json!({"account": "claude", "folder": f, "nickname": long})
        )
        .await,
        (
            BadArgs,
            json!({"code": "nickname_too_long", "args": {"max": 200}})
        )
    );
    let first = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": f, "nickname": "Docs"}),
        )
        .await
        .unwrap();
    let taken = (
        Conflict,
        json!({"code": "nickname_taken", "args": {"nickname": "Docs"}}),
    );
    assert_eq!(
        refusal(
            "agent.start",
            json!({"account": "claude", "folder": f, "nickname": "Docs"})
        )
        .await,
        taken
    );
    let second = c
        .call_raw("agent.start", json!({"account": "claude", "folder": f}))
        .await
        .unwrap();
    assert_ne!(first["chat"], second["chat"]);
    assert_eq!(
        refusal(
            "chat.rename",
            json!({"chat": second["chat"], "nickname": "Docs"})
        )
        .await,
        taken
    );
    stop(c, &root).await;
}

/// An adapter of another version than the one Faustian is tried with is said once in a start,
/// with a code of its own (`adapter_version {found, tried, install}`) for the window to say it
/// in the user's language, and the start goes on: here to the `node` that only exits. One whose
/// `package.json` does not say its version is said with `found: null`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_adapter_of_another_version_is_said_with_its_own_code() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    let bin = dir.path().join("bin");
    let adapters = dir.path().join("adapters");
    std::fs::create_dir_all(&empty).unwrap();
    program(&bin, "node");
    program(&bin, "claude");
    let entry = adapter(&adapters);
    let package = entry
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("package.json");
    std::fs::write(&package, r#"{"version": "0.200.0"}"#).unwrap();
    let account = root.path().join("accounts").join("claude");
    std::fs::create_dir_all(&account).unwrap();
    std::fs::write(
        account.join(".claude.json"),
        r#"{"oauthAccount": {"accountUuid": "test"}}"#,
    )
    .unwrap();
    let program_env = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", "")
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env("FAUSTIAN_ACP_ADAPTERS", &adapters)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty);
    let c = HubClient::connect(opts(&root, program_env)).await.unwrap();
    let tried = faustian_agent::ADAPTER_VERSION;

    let chat = start(&c, &dir.path().join("work")).await;
    let notices = failed_notices(&c, &chat, 2).await;
    let codes: Vec<&Value> = notices.iter().map(|n| &n["code"]).collect();
    assert_eq!(
        codes,
        [&json!("adapter_version"), &json!("agent_did_not_start")],
        "{notices:?}"
    );
    let n = &notices[0];
    assert_eq!(n["args"]["found"], "0.200.0", "{n}");
    assert_eq!(n["args"]["tried"], tried, "{n}");
    let install = n["args"]["install"].as_str().unwrap();
    assert!(install.contains(&format!("@{tried}")), "{n}");
    let text = n["text"].as_str().unwrap();
    assert!(
        text.contains("0.200.0") && text.contains(tried) && text.ends_with(install),
        "{n}"
    );

    // Its package.json says no version: said all the same, as not known.
    std::fs::write(&package, "{}").unwrap();
    c.call_raw("chat.send", json!({"chat": chat, "text": "again"}))
        .await
        .unwrap();
    let notices = failed_notices(&c, &chat, 4).await;
    let n = &notices[2];
    assert_eq!(n["code"], "adapter_version", "{notices:?}");
    assert!(n["args"]["found"].is_null(), "{n}");
    assert_eq!(n["args"]["tried"], tried, "{n}");
    stop(c, &root).await;
}

/// An adapter taken from v2's install (`~/.faustian/adapters`, read only) is said once in a
/// start with a code of its own (`adapter_from_v2 {path, command}`), for the window to say it in
/// the user's language and put the command in a box of its own; the start goes on: here to the
/// `node` that only exits.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_adapter_from_v2s_install_is_said_with_its_own_code() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let home = dir.path().join("home");
    let bin = dir.path().join("bin");
    program(&bin, "node");
    program(&bin, "claude");
    let v2 = home.join(".faustian").join("adapters");
    adapter(&v2);
    let account = root.path().join("accounts").join("claude");
    std::fs::create_dir_all(&account).unwrap();
    std::fs::write(
        account.join(".claude.json"),
        r#"{"oauthAccount": {"accountUuid": "test"}}"#,
    )
    .unwrap();
    let program_env = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", "")
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &home);
    let c = HubClient::connect(opts(&root, program_env)).await.unwrap();

    let chat = start(&c, &dir.path().join("work")).await;
    let notices = failed_notices(&c, &chat, 2).await;
    let codes: Vec<&Value> = notices.iter().map(|n| &n["code"]).collect();
    assert_eq!(
        codes,
        [&json!("adapter_from_v2"), &json!("agent_did_not_start")],
        "{notices:?}"
    );
    let n = &notices[0];
    assert_eq!(n["args"]["path"], v2.display().to_string(), "{n}");
    let command = n["args"]["command"].as_str().unwrap();
    assert_eq!(command, faustian_agent::install_hint(root.path()), "{n}");
    // The English line says it all the same, the command last.
    let text = n["text"].as_str().unwrap();
    assert!(
        text.contains("v2's adapter install") && text.ends_with(command),
        "{n}"
    );
    stop(c, &root).await;
}

/// A message sent while something this computer lacks is missing waits (`queued: true` in the
/// notice, which says so in place of "send your message again"), and goes by itself, once,
/// when all is there: `claude` missing, then installed, then the adapter, then the sign-in,
/// the user doing nothing in the chat. Each step's notice says what holds now; the one before
/// it is done with (`resolved`), and one said again (the first message after a start with
/// none) is said in place, not twice. A chat with no message waiting is told to send it
/// again. (The `node` here starts the stand-in agent.)
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_waiting_for_an_install_goes_by_itself_once_it_is_done() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    let bin = dir.path().join("bin");
    let adapters = dir.path().join("adapters");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    let node = bin.join("node");
    std::fs::write(
        &node,
        format!(
            "#!/bin/sh\nexec '{}' \"$@\"\n",
            env!("CARGO_BIN_EXE_faustian-acp-stub")
        ),
    )
    .unwrap();
    std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).unwrap();
    let program_env = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", "")
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env("FAUSTIAN_ACP_ADAPTERS", &adapters)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty);
    let c = HubClient::connect(opts(&root, program_env)).await.unwrap();
    let page = |chat: String| {
        let c = c.clone();
        async move {
            c.call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap()
        }
    };
    let notices = |p: &Value| -> Vec<Value> {
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "notice")
            .cloned()
            .collect()
    };
    // The chat's page once `done` holds for it.
    let until = |chat: String, done: Box<dyn Fn(&Value) -> bool + Send>| {
        let c = c.clone();
        async move {
            let mut check = tokio::time::interval(Duration::from_millis(50));
            let mut last = Value::Null;
            let got = tokio::time::timeout(Duration::from_secs(20), async {
                loop {
                    check.tick().await;
                    let p = c
                        .call_raw("chat.page", json!({"chat": chat}))
                        .await
                        .unwrap();
                    if done(&p) {
                        return p;
                    }
                    last = p;
                }
            })
            .await;
            got.unwrap_or_else(|_| panic!("not in time: {last}"))
        }
    };

    // No message: nothing waits, send it again once installed.
    let bare = start(&c, &dir.path().join("bare")).await;
    let n = &failed_notices(&c, &bare, 1).await[0];
    assert_eq!(
        (&n["code"], &n["args"]["what"], &n["args"]["queued"]),
        (&json!("setup_needed"), &json!("claude"), &json!(false)),
        "{n}"
    );
    assert!(
        n["text"]
            .as_str()
            .unwrap()
            .ends_with("Then send your message again."),
        "{n}"
    );
    // Another with no message: it stays as it is, whatever is installed.
    let idle = start(&c, &dir.path().join("idle")).await;
    failed_notices(&c, &idle, 1).await;
    // Its first message: the same step said again in place, now saying that it waits.
    c.call_raw("chat.send", json!({"chat": bare, "text": "merhaba"}))
        .await
        .unwrap();
    let p = until(
        bare.clone(),
        Box::new(|p| {
            p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["args"]["queued"] == true)
        }),
    )
    .await;
    let ns = notices(&p);
    assert_eq!(ns.len(), 1, "said once: {ns:?}");
    let text = ns[0]["text"].as_str().unwrap();
    assert!(!text.contains("send your message again"), "{text}");
    assert!(
        text.ends_with("Your message waits and goes by itself once that is done."),
        "{text}"
    );

    // Each step installed in a terminal: the next one is said by itself, the one before is
    // done with, and the message still waits.
    for (put, next) in [("claude", "adapter"), ("adapter", "sign_in_needed")] {
        if put == "claude" {
            program(&bin, "claude");
        } else {
            adapter(&adapters);
        }
        let p = until(
            bare.clone(),
            Box::new(move |p| {
                p["items"].as_array().unwrap().iter().any(|i| {
                    i["kind"] == "notice" && (i["args"]["what"] == next || i["code"] == next)
                })
            }),
        )
        .await;
        let ns = notices(&p);
        let (last, before) = ns.split_last().unwrap();
        assert!(before.iter().all(|n| n["resolved"] == true), "{ns:?}");
        assert!(last.get("resolved").is_none(), "{last}");
        assert_eq!(last["args"]["queued"], true, "{last}");
        assert_eq!(p["meta"]["queued"], json!(["merhaba"]), "it waits");
    }

    // Signed in: the message goes, once, unasked; nothing it said holds any more.
    let account = root.path().join("accounts").join("claude");
    std::fs::write(
        account.join(".claude.json"),
        r#"{"oauthAccount": {"accountUuid": "test"}}"#,
    )
    .unwrap();
    let p = until(
        bare.clone(),
        Box::new(|p| {
            p["meta"]["state"] == "idle"
                && p["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["kind"] == "agent")
        }),
    )
    .await;
    let said = |kind: &str| -> Vec<Value> {
        p["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == kind)
            .map(|i| i["text"].clone())
            .collect()
    };
    assert_eq!(said("user"), [json!("merhaba")], "{p}");
    assert_eq!(said("agent"), [json!("echo: merhaba")], "{p}");
    // The steps' notices (the fake adapter's unknown version is said as well, after them).
    let ns: Vec<Value> = notices(&p)
        .into_iter()
        .filter(|n| n["code"] != "adapter_version")
        .collect();
    assert_eq!(
        ns.iter()
            .map(|n| n["code"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["setup_needed", "setup_needed", "sign_in_needed"],
        "one notice a step: {ns:?}"
    );
    assert!(ns.iter().all(|n| n["resolved"] == true), "{ns:?}");

    // The chat with nothing waiting did not start by itself.
    let p = page(idle.clone()).await;
    assert_eq!(p["meta"]["state"], "failed", "{p}");
    stop(c, &root).await;
}

/// With the daemon's look each second off, asking for the accounts (the window's "check
/// again") is enough: a message waiting for `claude` goes on to the next step once it is put.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_waiting_for_an_install_goes_on_when_the_accounts_are_asked_for() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let empty = dir.path().join("empty");
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    let program_env = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", "")
        .env("FAUSTIAN_SETUP_TICK_MS", "0")
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env("FAUSTIAN_ACP_ADAPTERS", dir.path().join("adapters"))
        .env("HOME", &empty);
    let c = HubClient::connect(opts(&root, program_env)).await.unwrap();
    let chat = start(&c, &dir.path().join("w")).await;
    failed_notices(&c, &chat, 1).await;
    c.call_raw("chat.send", json!({"chat": chat, "text": "merhaba"}))
        .await
        .unwrap();
    // The last notice once `done` holds for it.
    let last_notice = |done: fn(&Value) -> bool| {
        let c = c.clone();
        let chat = chat.clone();
        async move {
            let mut check = tokio::time::interval(Duration::from_millis(50));
            let mut last = Value::Null;
            let got = tokio::time::timeout(Duration::from_secs(20), async {
                loop {
                    check.tick().await;
                    let p = c
                        .call_raw("chat.page", json!({"chat": chat}))
                        .await
                        .unwrap();
                    last = p["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .rev()
                        .find(|i| i["kind"] == "notice")
                        .cloned()
                        .unwrap_or_default();
                    if done(&last) {
                        return last.clone();
                    }
                }
            })
            .await;
            got.unwrap_or_else(|_| panic!("not in time: {last}"))
        }
    };
    let n = last_notice(|n| n["args"]["queued"] == true).await;
    assert_eq!(n["args"]["what"], "claude", "{n}");

    program(&bin, "claude");
    let r = c.call_raw("accounts.list", json!({})).await.unwrap();
    let lacks: Vec<&Value> = r["setup"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["what"])
        .collect();
    assert_eq!(lacks, [&json!("node"), &json!("adapter")], "{r}");
    let n = last_notice(|n| n["args"]["what"] == "node").await;
    assert_eq!(
        (&n["code"], &n["args"]["queued"], n.get("resolved")),
        (&json!("setup_needed"), &json!(true), None),
        "{n}"
    );
    let p = c
        .call_raw("chat.page", json!({"chat": chat}))
        .await
        .unwrap();
    assert_eq!(p["meta"]["queued"], json!(["merhaba"]), "{}", p["meta"]);
    stop(c, &root).await;
}
