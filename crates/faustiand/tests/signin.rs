//! A chat with an account that was never signed in to Claude Code fails at once with a notice
//! that gives the command to sign in, before any agent is started, and nothing but that step's
//! command. Run without the stand-in agent, with an empty home and what an agent runs on
//! installed in scratch folders as files: even if the check were missing, nothing real could
//! start (the `node` found is a script that only exits).

mod guard;

use faustian_hub_client::{HubClient, HubOpts};
use faustian_hub_life::Root;
use serde_json::json;
use std::process::Command;

#[test]
fn an_account_that_is_not_signed_in_says_how_to_sign_in() {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    let dir = tempfile::Builder::new()
        .prefix("fn")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    let dir = tempfile::tempdir().unwrap();
    let dir = guard::Scratch::new(dir);
    let home = dir.path().join("h");
    let folder = dir.path().join("work");
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    let bin = dir.path().join("bin");
    let adapters = dir.path().join("adapters");
    for name in ["node", "claude"] {
        let p = bin.join(if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        });
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let entry = faustian_agent::adapter_entry(&adapters);
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(&entry, "").unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_faustiand"))
        .args(["ask", "--timeout-s", "60", "--folder"])
        .arg(&folder)
        .arg("hello")
        .env("FAUSTIAN_HOME", &home)
        .env_remove("FAUSTIAN_TEST_ACP")
        .env("FAUSTIAN_ACP_ADAPTERS", &adapters)
        .env("FAUSTIAN_TEST_PROGRAM_DIRS", &bin)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "the chat failed: {err}");
    assert!(err.contains("is not signed in"), "{err}");
    assert!(err.contains("CLAUDE_CONFIG_DIR"), "{err}");
    // A fresh folder: Claude Code opens on its sign-in by itself, nothing to type in it.
    assert!(!err.contains("/login"), "{err}");
    assert!(
        !err.contains("npm install") && !err.contains("claude.ai/install"),
        "the sign-in's command alone: {err}"
    );

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let client = HubClient::connect(HubOpts::new(Root::from_flag(&home), "test"))
            .await
            .expect("the hub is still running");
        client.call_raw("hub.stop", json!({})).await.unwrap();
    });
}
