//! A scratch data root for runs of the app: its hub (a `faustian-app --hubd` process the app
//! started) is stopped and gone when the root is dropped, so a test leaves nothing running.
//! Each test file uses part of it.
#![allow(dead_code)]

use faustian_hub_client::{HubClient, HubOpts};
use faustian_hub_life::Root;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

pub struct Scratch {
    pub dir: tempfile::TempDir,
}

impl Scratch {
    pub fn new() -> Scratch {
        // A short path: a Unix socket path has a length limit.
        #[cfg(unix)]
        let dir = tempfile::Builder::new()
            .prefix("fapp")
            .tempdir_in("/tmp")
            .unwrap();
        #[cfg(not(unix))]
        let dir = tempfile::tempdir().unwrap();
        Scratch { dir }
    }

    pub fn home(&self) -> PathBuf {
        self.dir.path().join("h")
    }

    /// Runs the app with this root (and no `FAUSTIAN_HUBD`: the app is its own hub).
    pub fn app(&self, args: &[&str]) -> Output {
        self.app_with(args, &[])
    }

    /// [`Scratch::app`] with more environment (the hub it starts inherits it).
    pub fn app_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_faustian-app"));
        c.args(args)
            .env("FAUSTIAN_HOME", self.home())
            .env_remove("FAUSTIAN_HUBD")
            .env_remove("FAUSTIAN_TEST_ACP");
        for (k, v) in env {
            c.env(k, v);
        }
        c.output().unwrap()
    }

    /// The hub process `hub.json` names, if it runs.
    pub fn hub_pid(&self) -> Option<u32> {
        faustian_hub_life::hub_json::read(&Root::new(self.home()).hub_json())
            .ok()
            .flatten()
            .filter(|j| faustian_hub_life::liveness::same_process(j.pid, j.pid_start))
            .map(|j| j.pid)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let home = self.home();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let mut tick = tokio::time::interval(Duration::from_millis(50));
            // An app that quit early may have spawned a hub that is still starting (`run/` is
            // there, `hub.json` not ready yet): wait until it is ready, so that it can be
            // stopped and is not left behind.
            let ready = || {
                faustian_hub_life::hub_json::read(&Root::new(&home).hub_json())
                    .ok()
                    .flatten()
                    .filter(|j| faustian_hub_life::liveness::same_process(j.pid, j.pid_start))
                    .filter(|j| j.state == faustian_hub_life::hub_json::HubState::Ready)
                    .map(|j| j.pid)
            };
            let wait = if home.join("run").exists() {
                Duration::from_secs(10)
            } else {
                Duration::ZERO
            };
            let pid = match tokio::time::timeout(wait, async {
                loop {
                    if let Some(pid) = ready() {
                        return pid;
                    }
                    tick.tick().await;
                }
            })
            .await
            {
                Ok(pid) => pid,
                Err(_) => match self.hub_pid() {
                    Some(pid) => pid,
                    None => return,
                },
            };
            if let Ok(c) = HubClient::connect(HubOpts::new(Root::new(&home), "test")).await {
                let _ = c.call_raw("hub.stop", serde_json::json!({})).await;
            }
            let _ = tokio::time::timeout(Duration::from_secs(10), async {
                while faustian_hub_life::liveness::pid_alive(pid) {
                    tick.tick().await;
                }
            })
            .await;
            assert!(
                !faustian_hub_life::liveness::pid_alive(pid),
                "the test's hub {pid} still runs"
            );
        });
    }
}

/// The JSON event lines of a run's stdout.
pub fn events(out: &Output) -> Vec<serde_json::Value> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}
