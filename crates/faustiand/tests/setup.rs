//! `accounts.list` says what this computer still lacks to run an agent (`setup`): Node.js, Claude
//! Code's ACP adapter and the `claude` command, in that order, each with how to install it; it
//! is asked again each time, so what was installed since drops out.
//!
//! Nothing of this machine's is looked at: HOME and the adapters folder are scratch folders, and
//! `FAUSTIAN_TEST_PROGRAM_DIRS` stands for the whole program search.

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

async fn hub(root: &Root, program: HubProgram) -> HubClient {
    let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    o.starter.program = Some(program);
    HubClient::connect(o).await.unwrap()
}

/// Stops the hub and waits until its process has ended.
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

fn what(answer: &Value) -> Vec<&str> {
    answer["setup"]
        .as_array()
        .unwrap_or_else(|| panic!("no setup: {answer}"))
        .iter()
        .map(|n| n["what"].as_str().unwrap())
        .collect()
}

/// A file the search takes for a program (never run here).
fn program(p: &Path) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bare_computer_is_told_what_to_install_and_an_installed_one_nothing() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let home = dir.path().join("home");
    let adapters = dir.path().join("adapters");
    let bin = dir.path().join("bin");
    for d in [&home, &adapters, &bin] {
        std::fs::create_dir_all(d).unwrap();
    }
    let program_env = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_ACP_ADAPTERS", &adapters)
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &home);
    let c = hub(&root, program_env).await;
    let answer = c.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(what(&answer), ["node", "adapter", "claude"], "{answer}");
    assert_eq!(
        faustian_proto::check_data("accounts.list", Some(&answer)),
        "",
        "{answer}"
    );
    let setup = &answer["setup"];
    assert_eq!(setup[0]["url"], "https://nodejs.org");
    let install = setup[1]["command"].as_str().unwrap();
    assert!(
        install.starts_with("npm install --prefix")
            && install.contains(&*root.path().join("adapters").to_string_lossy()),
        "{install}"
    );
    assert!(
        setup[2]["command"]
            .as_str()
            .unwrap()
            .contains("https://claude.ai/install."),
        "{setup}"
    );
    assert_eq!(
        answer["accounts"][0]["id"], "claude",
        "the accounts as before"
    );

    // Installed since: asked again, nothing is missing.
    let entry = faustian_agent::adapter_entry(&adapters);
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(&entry, "").unwrap();
    let ext = if cfg!(windows) { ".exe" } else { "" };
    program(&bin.join(format!("node{ext}")));
    program(&bin.join(format!("claude{ext}")));
    let answer = c.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(answer["setup"], json!([]), "{answer}");
    stop(c, &root).await;
}

/// The stand-in agent of the tests needs nothing installed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_the_stand_in_agent_nothing_is_missing() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let program_env = HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
        .own_home()
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &bin);
    let c = hub(&root, program_env).await;
    let answer = c.call_raw("accounts.list", json!({})).await.unwrap();
    assert_eq!(answer["setup"], json!([]), "{answer}");
    stop(c, &root).await;
}
