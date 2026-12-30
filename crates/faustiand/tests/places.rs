//! `places.list`: the folders the new agent dialog offers, with their branches and open chats.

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

/// The hub with `home` as the user's home, and the folder its code folders are looked in
/// (`FAUSTIAN_PLACES_HOME`; none: not set).
fn opts_looking(root: &Root, home: &Path, look: Option<&Path>) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    let mut p = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
        .env("HOME", home)
        .env("USERPROFILE", home);
    if let Some(l) = look {
        p = p.env("FAUSTIAN_PLACES_HOME", l);
    }
    o.starter.program = Some(p);
    o
}

/// The hub with `home` as the user's home, looked in for repositories.
fn opts(root: &Root, home: &Path) -> HubOpts {
    opts_looking(root, home, Some(home))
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

/// Reads the chat's meta until `want` holds for it.
async fn meta_until(c: &HubClient, chat: &str, want: impl Fn(&Value) -> bool) {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            if want(&p["meta"]) {
                return;
            }
        }
    })
    .await
    .expect("in time")
}

fn repo(dir: &Path, branch: &str) {
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
}

#[tokio::test]
async fn the_places_are_the_folders_used_newest_first_then_the_repositories_found() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let home = dir.path().join("home");
    let (app, notes, found) = (
        home.join("app"),
        home.join("notes"),
        home.join("Projects").join("found"),
    );
    repo(&app, "feature");
    std::fs::create_dir_all(&notes).unwrap();
    repo(&found, "main");
    let c = HubClient::connect(opts(&root, &home)).await.unwrap();
    let mut chats = Vec::new();
    for folder in [&app, &notes] {
        let r = c
            .call_raw(
                "agent.start",
                json!({"account": "claude", "folder": folder.to_string_lossy()}),
            )
            .await
            .unwrap();
        let chat = r["chat"].as_str().unwrap().to_string();
        meta_until(&c, &chat, |m| m["state"] == "idle").await;
        chats.push(chat);
    }

    let r = c.call_raw("places.list", json!({})).await.unwrap();
    serde_json::from_value::<faustian_proto::generated::ops::PlacesListData>(r.clone()).unwrap();
    let rows = r["places"].as_array().unwrap();
    let paths: Vec<&str> = rows.iter().map(|p| p["path"].as_str().unwrap()).collect();
    let s = |p: &Path| p.to_string_lossy().into_owned();
    assert_eq!(paths, [s(&notes), s(&app), s(&found)], "newest first");
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(rows[0]["name"], "notes");
    assert_eq!(rows[0]["shown"], format!("~{sep}notes"));
    assert!(rows[0].get("branch").is_none(), "not a repository");
    assert_eq!(rows[0]["agents"], 1);
    assert_eq!(rows[1]["branch"], "feature");
    assert_eq!(rows[2]["branch"], "main");
    assert_eq!(rows[2]["agents"], 0);
    assert_eq!(rows[2]["lastUsed"], 0);
    assert!(rows[1]["lastUsed"].as_u64().unwrap() > 0);

    // A closed chat's folder is still offered, with no open chat in it.
    c.call_raw("chat.close", json!({"chat": chats[0]}))
        .await
        .unwrap();
    let r = c.call_raw("places.list", json!({})).await.unwrap();
    let row = r["places"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["path"] == s(&app))
        .cloned()
        .expect("the closed chat's folder");
    assert_eq!(row["agents"], 0);

    let r = c
        .call_raw("places.list", json!({"limit": 1}))
        .await
        .unwrap();
    assert_eq!(r["places"].as_array().unwrap().len(), 1);
    stop(c, &root).await;
}

/// A hub without the stand-in agent looks through the user's home only when its data root is
/// the user's own (`~/.faustian-preview`): on a scratch root (a driven app, a test) it does not,
/// so the user's real folders are never read. (All of it in a scratch folder here.)
#[tokio::test]
async fn only_a_hub_on_the_users_own_data_root_looks_through_the_home() {
    let dir = scratch();
    let home = dir.path().join("home");
    let found = home.join("Projects").join("found");
    repo(&found, "main");
    let without_stand_in = |root: &Root| {
        let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
        o.starter.program = Some(
            HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
                .own_home()
                .env("FAUSTIAN_TEST_ACP", "")
                .env("HOME", &home)
                .env("USERPROFILE", &home),
        );
        o
    };
    let places = |r: &Value| -> Vec<String> {
        r["places"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["path"].as_str().unwrap().to_string())
            .collect()
    };

    let scratch_root = Root::from_flag(dir.path().join("h"));
    let c = HubClient::connect(without_stand_in(&scratch_root))
        .await
        .unwrap();
    let r = c.call_raw("places.list", json!({})).await.unwrap();
    assert_eq!(places(&r), Vec::<String>::new(), "a scratch root: no home");
    stop(c, &scratch_root).await;

    // The root as that hub sees it (its home is `home`): the default root of its home, whose
    // Windows pipe name hashes the home. `Root::from_flag` here would read this process's own
    // home, call the root overridden and look for the hub on another pipe.
    let own_root = Root::default_in(&home);
    let c = HubClient::connect(without_stand_in(&own_root))
        .await
        .unwrap();
    let r = c.call_raw("places.list", json!({})).await.unwrap();
    assert_eq!(
        places(&r),
        [found.to_string_lossy().into_owned()],
        "the user's own root: the home's repositories, and only those"
    );
    stop(c, &own_root).await;
}

/// A test (the stand-in agent) looks through no home unless `FAUSTIAN_PLACES_HOME` names one:
/// the user's real repositories are never offered to a test, which might start an agent there.
#[tokio::test]
async fn a_test_looks_through_no_home_it_was_not_given() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let home = dir.path().join("home");
    repo(&home.join("Projects").join("found"), "main");
    let c = HubClient::connect(opts_looking(&root, &home, None))
        .await
        .unwrap();
    let r = c.call_raw("places.list", json!({})).await.unwrap();
    assert_eq!(r["places"], json!([]), "HOME alone is not looked through");
    stop(c, &root).await;

    let root = Root::from_flag(dir.path().join("h2"));
    let c = HubClient::connect(opts_looking(&root, &home, Some(Path::new(""))))
        .await
        .unwrap();
    let r = c.call_raw("places.list", json!({})).await.unwrap();
    assert_eq!(r["places"], json!([]), "empty: nowhere");
    stop(c, &root).await;
}
