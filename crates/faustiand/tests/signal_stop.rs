//! A hub ends on one SIGTERM, while its agents are at work too (5bzzdj): as the Mac shuts down,
//! the user logs out or an update replaces the hub. The hub ends its agents and goes within a
//! few seconds; no second signal is needed.
//! Not on Windows: the hub runs there without a console, so no signal reaches it; the end of the
//! user's session does, through its hidden window (session_end.rs, yhlmru).
#![cfg(unix)]

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

mod guard;
mod kept;

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    tempfile::Builder::new()
        .prefix("fs")
        .tempdir_in("/tmp")
        .unwrap()
}

/// Ends the hub and its agents should the test fail with them running.
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

async fn lines_said(c: &HubClient, chat: &str) -> usize {
    let page: Value = c
        .call_raw("chat.page", json!({"chat": chat, "tail": 5}))
        .await
        .unwrap();
    page.to_string().matches("line ").count()
}

/// Five times: a hub whose three agents stream an answer (a line each 50 ms, so the hub is busy
/// with what they say all the while) gets one SIGTERM, and is gone within 5 s, its agents with
/// it. Its chats are kept whole, with what the agents had said ([`kept::kept`]).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_sigterm_ends_a_hub_whose_agents_are_at_work() {
    for round in 0..5 {
        let dir = scratch();
        let root = Root::from_flag(dir.path().join("h"));
        let opts = || {
            let mut o = HubOpts::new(root.clone(), "faustian-cli").may_start(true);
            o.starter.program = Some(
                HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
                    .own_home()
                    .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub"))
                    .env("FAUSTIAN_SAVE_TICK_MS", kept::SAVE_TICK_MS),
            );
            o
        };
        let c = HubClient::connect(opts()).await.unwrap();
        let hub = faustian_hub_life::hub_json::read(&root.hub_json())
            .unwrap()
            .expect("hub.json")
            .pid;
        let mut chats = Vec::new();
        let mut agents = Vec::new();
        for n in 0..3 {
            let work = dir.path().join(format!("w{n}"));
            std::fs::create_dir_all(&work).unwrap();
            let chat = c
                .call_raw(
                    "agent.start",
                    json!({"account": "claude", "folder": work.to_string_lossy(), "prompt": "slow 30s"}),
                )
                .await
                .unwrap()["chat"]
                .as_str()
                .unwrap()
                .to_string();
            chats.push(chat);
            agents.push(work.join("stub.pid"));
        }
        // Each agent is streaming.
        let mut check = tokio::time::interval(Duration::from_millis(50));
        tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                let mut all = true;
                for chat in &chats {
                    all &= lines_said(&c, chat).await > 0;
                }
                if all {
                    break;
                }
                check.tick().await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("round {round}: the agents stream"));
        let agents: Vec<u32> = agents
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap().trim().parse().unwrap())
            .collect();

        // Past the first line, which is written as the answer begins: the rest only the stop
        // writes.
        let seen = kept::said_lines(&c, &chats).await;

        let sent = Instant::now();
        // SAFETY: a signal to the hub this test started.
        unsafe { libc::kill(hub as libc::pid_t, libc::SIGTERM) };
        while pid_alive(hub) && sent.elapsed() < Duration::from_secs(5) {
            check.tick().await;
        }
        assert!(
            !pid_alive(hub),
            "round {round}: the hub still runs 5 s after one SIGTERM"
        );
        let gone = Instant::now() + Duration::from_secs(3);
        while agents.iter().any(|a| pid_alive(*a)) && Instant::now() < gone {
            check.tick().await;
        }
        for a in &agents {
            assert!(!pid_alive(*a), "round {round}: agent {a} outlived its hub");
        }
        drop(c);
        kept::kept(&root, opts(), &chats, &seen, &format!("round {round}")).await;
    }
}
