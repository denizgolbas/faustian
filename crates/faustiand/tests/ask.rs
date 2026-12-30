//! End to end with the stand-in agent: `faustiand ask` starts the hub (faustian-hub-client's
//! `ensure_running` spawns this faustiand), opens a chat, sends, and prints the streamed answer;
//! a second `ask` reuses the running hub; `hub.stop` ends it.

mod guard;

use faustian_hub_client::{HubClient, HubOpts};
use faustian_hub_life::Root;
use serde_json::json;
use std::path::Path;
use std::process::Command;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fd")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn ask(home: &Path, folder: &Path, text: &str) -> (i32, String, String) {
    ask_with(home, folder, &[], text)
}

fn ask_with(home: &Path, folder: &Path, flags: &[&str], text: &str) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_faustiand"))
        .args(["ask", "--timeout-s", "60"])
        .args(flags)
        .arg("--folder")
        .arg(folder)
        .arg(text)
        .env("FAUSTIAN_HOME", home)
        // (A home of the test's own: nothing of who runs it is looked at.)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn ask_starts_the_hub_sends_and_prints_the_streamed_answer() {
    let dir = scratch();
    let home = dir.path().join("h");
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();

    let (code, out, err) = ask(&home, &folder, "hello there");
    assert_eq!(code, 0, "stdout {out:?} stderr {err:?}");
    assert_eq!(out.trim(), "echo: hello there", "stderr {err:?}");

    // The agent's permission question: rejected. Allowed once with --allow only by the
    // proven window (plan/19-pencere-kaniti-tr.md §3): the CLI asks, and the hub refuses it.
    let (code, out, err) = ask(&home, &folder, "please permission");
    assert_eq!(code, 0, "stderr {err:?}");
    assert_eq!(out.trim(), "echo: please permission (rejected)");
    assert!(
        err.contains("touch a file: refused"),
        "the refused permission is reported: {err:?}"
    );
    let (code, out, err) = ask_with(&home, &folder, &["--allow"], "please permission");
    assert_eq!(code, 1, "stdout {out:?} stderr {err:?}");
    assert!(!out.contains("(allowed)"), "{out:?}");
    assert!(
        err.contains("permission.answer")
            && (err.contains("Approve it in the Faustian window")
                || err.contains("Faustian penceresinden onaylayın")),
        "the refused allow is said: {err:?}"
    );

    // A turn that ends for another reason than the end of the answer says so.
    let (code, out, err) = ask(&home, &folder, "please refuse");
    assert_eq!(code, 0, "stderr {err:?}");
    assert_eq!(out.trim(), "echo: please refuse");
    assert!(err.contains("the turn ended: refusal"), "{err:?}");

    let (code, _, err) = ask(&home, &folder, "exit now");
    assert_eq!(code, 1, "an agent that exits fails the chat");
    assert!(err.contains("exited"), "{err:?}");

    // A running faustiand's hub.json names it by pid and start time (a reused pid must never
    // pass for the hub), in a state a client knows.
    let j: serde_json::Value =
        serde_json::from_slice(&std::fs::read(Root::from_flag(&home).hub_json()).unwrap()).unwrap();
    assert!(j["pidStart"].as_u64().is_some(), "{j}");
    assert_eq!(j["state"], "ready", "{j}");

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let client = HubClient::connect(HubOpts::new(Root::from_flag(&home), "test"))
            .await
            .expect("the hub is still running");
        let chats = client.call_raw("chats.list", json!({})).await.unwrap();
        assert_eq!(chats.as_array().unwrap().len(), 5, "{chats}");
        let stop = client.call_raw("hub.stop", json!({})).await.unwrap();
        assert_eq!(stop["stopping"], true);
    });
}
