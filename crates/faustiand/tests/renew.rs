//! An unused Claude account's sign-in key is renewed in the background (v2's `wakeClaude`):
//! when the app looks at the accounts, each signed-in account none of whose chats was used for
//! hours gets a session of its agent opened, with no message, and ended; no chat is left, and
//! it is tried at most once in half an hour. A renewal its agent refuses as signed out marks
//! the account as needing its sign-in; one that does not open in time leaves it as it was. Only
//! the stand-in agent: no real `claude`, no key read.

mod guard;
mod window;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_proto::Role;
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fr")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// `start_ms`: how long an agent's start may take (a renewal that does not open, here); the
/// hub's own limit without it, so a renewal that opens does so on a busy machine too.
fn opts(root: &Root, client: &str, role: Option<Role>, start_ms: Option<&str>) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), client).may_start(true);
    if let Some(r) = role {
        o.link.role = r;
    }
    let mut program = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_OPS", "1")
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"));
    if let Some(ms) = start_ms {
        program = program.env("FAUSTIAN_AGENT_START_MS", ms);
    }
    o.starter.program = Some(program);
    o
}

/// Each account's renewals once none runs.
async fn renewals_done(c: &HubClient) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(100));
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            check.tick().await;
            let r = renewals(c).await;
            if r.as_object().unwrap().values().all(|a| a["busy"] == false) {
                return r;
            }
        }
    })
    .await
    .expect("the tries end")
}

/// An account folder whose `.claude.json` is `claude` (none: an empty folder).
fn account(root: &Path, id: &str, claude: Option<Value>) {
    let dir = root.join("accounts").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(c) = claude {
        std::fs::write(dir.join(".claude.json"), c.to_string()).unwrap();
    }
}

async fn renewals(c: &HubClient) -> Value {
    c.call_raw("test.renewals", json!({})).await.unwrap()["accounts"].clone()
}

async fn row(c: &HubClient, id: &str) -> Value {
    let list = c.call_raw("accounts.list", json!({})).await.unwrap();
    list["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no {id}: {list}"))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unused_accounts_key_is_renewed_in_the_background_once_in_half_an_hour() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let signed_in = json!({"oauthAccount": {"accountUuid": "uuid-test"}});
    // Signed in and unused; signed in once but now signed out (its agent refuses); signed in
    // and used just now; never signed in.
    account(root.path(), "claude", Some(signed_in.clone()));
    account(
        root.path(),
        "claude-out",
        Some(json!({"hasCompletedOnboarding": true})),
    );
    account(root.path(), "claude-busy", Some(signed_in));
    account(root.path(), "claude-new", None);
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();

    // Another client's look is not the app's: nothing is tried.
    let cli = HubClient::connect(opts(&root, "faustian-cli", None, None))
        .await
        .unwrap();
    cli.call_raw("accounts.list", json!({})).await.unwrap();
    let r = cli
        .call_raw(
            "agent.start",
            json!({"account": "claude-busy", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();
    assert_eq!(renewals(&cli).await, json!({}), "only the app's look");

    // The app looks: the two unused accounts signed in as far as the hub knows are tried, once.
    let app = HubClient::connect(opts(&root, "faustian-app", Some(Role::Ui), None))
        .await
        .unwrap();
    app.call_raw("accounts.list", json!({})).await.unwrap();
    let tried = renewals(&app).await;
    assert_eq!(
        (
            &tried["claude"]["tries"],
            &tried["claude-out"]["tries"],
            tried.get("claude-busy"),
            tried.get("claude-new")
        ),
        (&json!(1), &json!(1), None, None),
        "{tried}"
    );
    let done = renewals_done(&app).await;
    assert_eq!(
        (&done["claude"]["renewed"], &done["claude-out"]["renewed"]),
        (&json!(true), &json!(false)),
        "{done}"
    );

    // Renewed: still signed in. Refused: marked as needing its sign-in, not left as it was.
    let ok = row(&app, "claude").await;
    assert_eq!(ok["signedIn"], true, "{ok}");
    let out = row(&app, "claude-out").await;
    assert_eq!(out["signedIn"], false, "{out}");
    assert!(out["signIn"]["command"].is_string(), "{out}");

    // Looked at again at once: not tried again within half an hour.
    let again = renewals(&app).await;
    assert_eq!(
        (&again["claude"]["tries"], &again["claude-out"]["tries"]),
        (&json!(1), &json!(1)),
        "{again}"
    );

    // No chat is left of them: only the one the test started.
    let chats = app.call_raw("chats.list", json!({})).await.unwrap();
    let keys: Vec<&str> = chats
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["key"].as_str())
        .collect();
    assert_eq!(keys, vec![chat.as_str()], "{chats}");
    // Nor their agent: the last one's process has ended.
    #[cfg(unix)]
    {
        let pid: i32 = std::fs::read_to_string(root.path().join("renew").join("stub.pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        // SAFETY: signal 0 only checks that the process exists.
        let alive = unsafe { libc::kill(pid, 0) == 0 };
        assert!(!alive, "the renewal's agent {pid} still runs");
    }
    app.call_raw("hub.stop", json!({})).await.unwrap();
}

/// A renewal that does not open in time says nothing of the sign-in (an offline computer, say):
/// the account stays as it was, not marked signed out, and is tried again only after half an
/// hour.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_renewal_that_does_not_open_in_time_leaves_the_account_as_it_was() {
    let dir = scratch();
    // The stand-in never answers a session opened under a folder named so: the renewal's is.
    let root = Root::from_flag(dir.path().join("no-answer"));
    account(
        root.path(),
        "claude",
        Some(json!({"oauthAccount": {"accountUuid": "uuid-test"}})),
    );
    let app = HubClient::connect(opts(&root, "faustian-app", Some(Role::Ui), Some("2000")))
        .await
        .unwrap();
    app.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(renewals(&app).await["claude"]["tries"], 1);
    let done = renewals_done(&app).await;
    assert_eq!(done["claude"]["renewed"], false, "{done}");
    let row = row(&app, "claude").await;
    assert_eq!(row["signedIn"], true, "not marked signed out: {row}");
    assert!(row.get("signIn").is_none(), "{row}");
    assert_eq!(
        renewals(&app).await["claude"]["tries"],
        1,
        "not tried again within half an hour"
    );
    app.call_raw("hub.stop", json!({})).await.unwrap();
}

/// "Giriş yap" that ends well (xxn13c, HUB-34: exit 0, the account read again): a Claude account
/// its agent refused as signed out is signed in in a terminal of the hub (`accounts.signIn`) in
/// a way its folder does not show (an API key here; a key the system keeps is another). Once the
/// sign-in's program ends by itself with code 0, the hub opens its agent's session at once, though
/// it tried the account minutes ago, and the account is signed in as the agent says. The
/// sign-in's program is the sign-in stand-in as `claude`, which ends at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sign_in_that_ends_well_has_the_account_read_again_at_once() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let programs = dir.path().join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let claude = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    std::fs::copy(
        env!("CARGO_BIN_EXE_faustian-signin-stub"),
        programs.join(claude),
    )
    .unwrap();
    // Claude Code has been run with it, and it is not signed in: its agent refuses a session.
    account(
        root.path(),
        "claude",
        Some(json!({"hasCompletedOnboarding": true})),
    );
    let mut o = opts(&root, "faustian-app", Some(Role::Ui), None);
    o.starter.program = o
        .starter
        .program
        .take()
        .map(|p| p.env("FAUSTIAN_TEST_PROGRAM_DIRS", &programs));
    let app = HubClient::connect(window::proven(o)).await.unwrap();
    app.call_raw("accounts.list", json!({})).await.unwrap();
    let done = renewals_done(&app).await;
    assert_eq!(
        (&done["claude"]["tries"], &done["claude"]["renewed"]),
        (&json!(1), &json!(false)),
        "{done}"
    );
    let out = row(&app, "claude").await;
    assert_eq!(out["signedIn"], false, "{out}");

    let r = app
        .call_raw(
            "accounts.signIn",
            json!({"id": "claude", "cols": 80, "rows": 24}),
        )
        .await
        .unwrap();
    assert!(r["term"].is_string(), "{r}");
    let mut check = tokio::time::interval(Duration::from_millis(100));
    let mut last = Value::Null;
    let signed = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            check.tick().await;
            last = row(&app, "claude").await;
            if last["signedIn"] == true {
                return last.clone();
            }
        }
    })
    .await
    .unwrap_or_else(|_| {
        panic!("the account stays signed out after its sign-in ended with code 0: {last}")
    });
    assert_eq!(
        signed["auth"],
        json!({"kind": "api_key", "label": "Anthropic API key"}),
        "{signed}"
    );
    assert!(signed.get("signIn").is_none(), "{signed}");
    let done = renewals_done(&app).await;
    assert_eq!(
        (&done["claude"]["tries"], &done["claude"]["renewed"]),
        (&json!(2), &json!(true)),
        "{done}"
    );
    app.call_raw("hub.stop", json!({})).await.unwrap();
}
