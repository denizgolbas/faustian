//! The stand-in agent writes its files (`stub.pid`, `loaded`) only in a scratch folder, under the
//! system's temporary folder: started in any other folder (a user's real project, by mistake) it
//! leaves nothing there, and still answers. Its "account?" says the account folder it runs with.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::json;
use std::path::Path;
use std::time::Duration;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("fq")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

/// Whether `p` is under the system's temporary folder (or /tmp).
fn under_temp(p: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    let mut temp = vec![std::env::temp_dir()];
    if cfg!(unix) {
        temp.push("/tmp".into());
    }
    real(p).is_some_and(|p| {
        temp.iter()
            .filter_map(|t| real(t))
            .any(|t| p.starts_with(t))
    })
}

/// Starts a chat in `folder` with "hello" and waits for the agent's answer.
async fn answered(c: &HubClient, folder: &Path) {
    let chat = c
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "hello"}),
        )
        .await
        .unwrap()["chat"]
        .as_str()
        .unwrap()
        .to_string();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            let p = c
                .call_raw("chat.page", json!({"chat": chat}))
                .await
                .unwrap();
            let said = p["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["kind"] == "agent" && i["text"] == "echo: hello");
            if said && p["meta"]["state"] == "idle" {
                return;
            }
        }
    })
    .await
    .expect("the agent answers within 20 s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_stand_in_writes_only_in_a_scratch_folder() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let inside = dir.path().join("work");
    std::fs::create_dir_all(&inside).unwrap();
    // Outside the temporary folder, and nobody's real folder: the build's own scratch space.
    let outside_dir = tempfile::Builder::new()
        .prefix("stand-in")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let outside = outside_dir.path().join("work");
    std::fs::create_dir_all(&outside).unwrap();

    let mut opts = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(opts).await.unwrap();
    answered(&c, &inside).await;
    assert!(
        inside.join("stub.pid").is_file(),
        "a scratch folder: written"
    );
    answered(&c, &outside).await;
    if under_temp(&outside) {
        // The build's folder is itself under the temporary folder here: nothing to show.
        eprintln!("{} is under the temporary folder", outside.display());
    } else {
        let left: Vec<String> = std::fs::read_dir(&outside)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, Vec::<String>::new(), "another folder: nothing left");
    }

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

/// The stand-in's "account?" says the account folder it runs with (the last part of its
/// `CLAUDE_CONFIG_DIR`): the one of the account its chat was started on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_stand_in_says_the_account_folder_it_runs_with() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    for account in ["claude", "claude-2"] {
        let folder = dir.path().join("h").join("accounts").join(account);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(".claude.json"),
            r#"{"oauthAccount": {"accountUuid": "test"}}"#,
        )
        .unwrap();
    }
    let mut opts = HubOpts::new(root, "faustian-cli").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let c = HubClient::connect(opts).await.unwrap();
    for account in ["claude-2", "claude"] {
        let chat = c
            .call_raw(
                "agent.start",
                json!({"account": account, "folder": work.to_string_lossy(), "prompt": "account?"}),
            )
            .await
            .unwrap()["chat"]
            .as_str()
            .unwrap()
            .to_string();
        let mut check = tokio::time::interval(Duration::from_millis(50));
        let said = tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                check.tick().await;
                let p = c
                    .call_raw("chat.page", json!({"chat": chat}))
                    .await
                    .unwrap();
                let said = p["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|i| i["kind"] == "agent")
                    .and_then(|i| i["text"].as_str())
                    .map(str::to_string);
                if let Some(said) = said.filter(|_| p["meta"]["state"] == "idle") {
                    return said;
                }
            }
        })
        .await
        .expect("the agent answers within 20 s");
        assert!(said.ends_with(&format!("[account={account}]")), "{said}");
    }
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
}
