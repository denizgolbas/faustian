//! A failed test leaves no hub behind ([`guard::Scratch`]): a test that panics with an agent at
//! work in its hub never reaches its `stop`, and that hub would not end on its own.

mod guard;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::json;
use std::time::Duration;

fn scratch() -> guard::Scratch {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    let dir = tempfile::Builder::new()
        .prefix("fg")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    let dir = tempfile::tempdir().unwrap();
    guard::Scratch::new(dir)
}

/// A test that panics with its agent's turn running ("hang-turn": the stand-in never ends it):
/// as its scratch folder goes, its hub and the agent's process end, and nothing of either is
/// left.
#[test]
fn a_test_that_panics_with_an_agent_at_work_leaves_no_hub() {
    let (tx, rx) = std::sync::mpsc::channel::<(u32, u32)>();
    let failed = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            let dir = scratch();
            let root = Root::from_flag(dir.path().join("h"));
            let work = dir.path().join("work");
            std::fs::create_dir_all(&work).unwrap();
            let mut opts = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
            opts.starter.program = Some(
                HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
                    .own_home()
                    .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
            );
            let c = HubClient::connect(opts).await.unwrap();
            let chat = c
                .call_raw(
                    "agent.start",
                    json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": "hello"}),
                )
                .await
                .unwrap()["chat"]
                .as_str()
                .unwrap()
                .to_string();
            c.call_raw("chat.send", json!({"chat": chat, "text": "hang-turn"}))
                .await
                .unwrap();
            let hub = faustian_hub_life::hub_json::read(&root.hub_json())
                .unwrap()
                .expect("hub.json")
                .pid;
            // The stand-in writes its pid in its folder as it starts.
            let stub = work.join("stub.pid");
            let mut check = tokio::time::interval(Duration::from_millis(50));
            let agent = tokio::time::timeout(Duration::from_secs(15), async {
                loop {
                    if let Some(pid) = std::fs::read_to_string(&stub)
                        .ok()
                        .and_then(|s| s.trim().parse::<u32>().ok())
                    {
                        return pid;
                    }
                    check.tick().await;
                }
            })
            .await
            .expect("the agent started");
            tx.send((hub, agent)).unwrap();
            panic!("a test that fails with its agent at work");
        });
    })
    .join();
    assert!(failed.is_err(), "the test was to fail");
    let (hub, agent) = rx.recv().unwrap();
    assert!(!pid_alive(hub), "the failed test's hub {hub} runs on");
    // The agent ends with its hub; a moment for its parent to reap it.
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while pid_alive(agent) && std::time::Instant::now() < end {
        // sleep-ok: polling another process's end, there is no event to wait on
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!pid_alive(agent), "the failed test's agent {agent} runs on");
}
