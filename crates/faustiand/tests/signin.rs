//! A chat with an account that was never signed in to Claude Code fails at once with a notice
//! that gives the command to sign in, before any agent is started. Run without the stand-in
//! agent, with an empty home and adapter folder: even if the check were missing, nothing real
//! could start (the adapter would not be found).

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
    let home = dir.path().join("h");
    let folder = dir.path().join("work");
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&empty).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_faustiand"))
        .args(["ask", "--timeout-s", "60", "--folder"])
        .arg(&folder)
        .arg("hello")
        .env("FAUSTIAN_HOME", &home)
        .env_remove("FAUSTIAN_TEST_ACP")
        .env("FAUSTIAN_ACP_ADAPTERS", &empty)
        .env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }, &empty)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "the chat failed: {err}");
    assert!(err.contains("is not signed in"), "{err}");
    assert!(err.contains("CLAUDE_CONFIG_DIR"), "{err}");
    assert!(err.contains("/login"), "{err}");
    assert!(
        !err.contains("adapter is not installed"),
        "the sign-in is checked before the adapter is looked for: {err}"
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
