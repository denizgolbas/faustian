#![cfg(feature = "net")]
//! The JSONL stream `faustian update apply --json` will print, through the small test binary
//! `faustian-update-test` (the CLI does not exist yet), against a local feed host.

mod common;

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use common::*;
use faustian_update::feed::{Channel, Target};
use faustian_update::time;
use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_faustian-update-test");

struct Host {
    srv: Arc<Server>,
    base: String,
    k: Keys,
    data: Vec<u8>,
}

async fn host(size: usize, throttle_bps: u64, version: &str) -> Host {
    let k = keys();
    let data = noise(size, 3);
    let srv = Server {
        throttle_bps,
        ..Server::default()
    };
    srv.blobs
        .lock()
        .unwrap()
        .insert("/artifact.bin".into(), data.clone());
    let (srv, base) = common::start(srv).await;
    let h = Host { srv, base, k, data };
    h.publish(version, 0);
    h
}

impl Host {
    /// Publish a feed signed `age` seconds before now (the binary uses the real clock).
    fn publish(&self, version: &str, age: i64) {
        let a = artifact(&format!("{}/artifact.bin", self.base), &self.data);
        let generated = time::format_rfc3339(time::now() - age);
        let f = feed(
            Channel::Preview,
            &generated,
            vec![release(version, &[(Target::LinuxX64, a)])],
        );
        let mut files = self.srv.files.lock().unwrap();
        files.insert("/keys.json".into(), self.k.keys_json.clone());
        files.insert("/feed/v1/preview.json".into(), signed(f, &self.k.rel));
    }

    fn cmd(&self, run: &Path, installed: &str, extra: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.args(["apply", "--base", &self.base])
            .args([
                "--root",
                &format!("{}:{}", self.k.root.id, self.k.root.public().to_b64()),
            ])
            .args(["--run", run.to_str().unwrap(), "--installed", installed])
            // (A home of the test's own: nothing of who runs it is looked at.)
            .env("HOME", run)
            .env("USERPROFILE", run)
            .args([
                "--target",
                "linux-x64",
                "--build-channel",
                "preview",
                "--kind",
                "linux-tar",
            ])
            .args([
                "--allow-loopback-http",
                "--chunk",
                "65536",
                "--tick-ms",
                "50",
            ])
            .args(extra)
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        c
    }

    fn artifact_requests(&self) -> usize {
        self.srv
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.starts_with("/artifact.bin"))
            .count()
    }
}

fn lines(out: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(out)
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap_or_else(|e| panic!("not JSON: {l:?}: {e}"))
        })
        .collect()
}

async fn output(mut c: Command) -> (i32, Vec<Value>) {
    let out = tokio::task::spawn_blocking(move || c.output().unwrap())
        .await
        .unwrap();
    (out.status.code().unwrap_or(-1), lines(&out.stdout))
}

#[tokio::test(flavor = "multi_thread")]
async fn apply_streams_progress_then_staged() {
    let h = host(512 * 1024, 0, "3.0.0-beta.8").await;
    let run = tmp("cli-apply");
    let (code, ls) = output(h.cmd(&run, "3.0.0-beta.7", &[])).await;
    assert_eq!(code, 0, "{ls:?}");
    for l in &ls {
        assert_eq!(l["v"], 1);
        assert!(l["type"].as_str().unwrap().starts_with("update."));
        assert!(l["ok"].is_boolean());
    }
    assert_eq!(ls[0]["type"], "update.check");
    assert_eq!(ls[0]["offer"], "3.0.0-beta.8");
    let progress: Vec<&Value> = ls
        .iter()
        .filter(|l| l["type"] == "update.progress")
        .collect();
    assert!(!progress.is_empty());
    for p in &progress {
        for k in ["phase", "done", "total", "rateBps", "retries", "source"] {
            assert!(!p[k].is_null(), "{k} missing in {p}");
        }
        assert_eq!(p["total"], 512 * 1024);
    }
    let last = ls.last().unwrap();
    assert_eq!(last["type"], "update.staged");
    assert_eq!(last["sha256"], sha(&h.data));
    assert_eq!(
        std::fs::read(last["path"].as_str().unwrap()).unwrap(),
        h.data
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_at_60_percent_resumes_at_the_next_start() {
    const SIZE: usize = 2 * 1024 * 1024;
    const RATE: u64 = 256 * 1024;
    let h = host(SIZE, RATE, "3.0.0-beta.8").await;
    let run = tmp("cli-quit");
    let mut c = h.cmd(&run, "3.0.0-beta.7", &[]);
    let mut child = c.spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (first_received, at) = tokio::task::spawn_blocking(move || {
        let mut hit = None;
        for line in BufReader::new(stdout).lines() {
            let l: Value = serde_json::from_str(&line.unwrap()).unwrap();
            if l["type"] == "update.progress" {
                let received = l["received"].as_u64().unwrap();
                let done = l["done"].as_u64().unwrap();
                if done * 10 >= SIZE as u64 * 6 {
                    hit = Some((received, done));
                    break;
                }
            }
        }
        // The process ends at once, as a quit or a crash would.
        let _ = child.kill();
        let _ = child.wait();
        hit.expect("never reached 60%")
    })
    .await
    .unwrap();
    // The journal is written every second, so at most ~1 s of bytes (plus the chunks in flight)
    // is fetched again.
    let slack = RATE + 2 * 65536;
    let served_first = h.srv.served.load(Relaxed);
    assert!(served_first < SIZE as u64, "the first run did not finish");

    let (code, ls) = output(h.cmd(&run, "3.0.0-beta.7", &[])).await;
    assert_eq!(code, 0, "{ls:?}");
    let progress: Vec<&Value> = ls
        .iter()
        .filter(|l| l["type"] == "update.progress")
        .collect();
    let resumed = progress[0]["done"].as_u64().unwrap();
    assert!(resumed + slack >= at, "resumed at {resumed}, quit at {at}");
    assert!(
        resumed * 10 >= SIZE as u64 * 4,
        "resumed at {resumed} of {SIZE}"
    );
    let second = progress.last().unwrap()["received"].as_u64().unwrap();
    assert!(
        first_received + second <= SIZE as u64 + slack,
        "{first_received} + {second}"
    );
    assert_eq!(ls.last().unwrap()["type"], "update.staged");
}

#[tokio::test(flavor = "multi_thread")]
async fn managed_installs_stand_down_with_exit_5() {
    let h = host(1024, 0, "3.0.0-beta.8").await;
    for kind in ["ms-store", "snap", "apt", "homebrew", "winget"] {
        let run = tmp(&format!("cli-managed-{kind}"));
        let mut c = h.cmd(&run, "3.0.0-beta.7", &[]);
        c.args(["--kind", kind]);
        let (code, ls) = output(c).await;
        assert_eq!(code, 5, "{kind}: {ls:?}");
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0]["type"], "update.error");
        assert_eq!(ls[0]["code"], "managed");
    }
    assert!(
        h.srv.requests.lock().unwrap().is_empty(),
        "a managed install fetches nothing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bad_signature_downloads_nothing() {
    let h = host(1024, 0, "3.0.0-beta.8").await;
    {
        let mut files = h.srv.files.lock().unwrap();
        let f = files.get_mut("/feed/v1/preview.json").unwrap();
        let s = String::from_utf8(f.clone())
            .unwrap()
            .replace("3.0.0-beta.8", "3.0.0-beta.9");
        *f = s.into_bytes();
    }
    let (code, ls) = output(h.cmd(&tmp("cli-badsig"), "3.0.0-beta.7", &[])).await;
    assert_eq!(code, 1);
    assert_eq!(ls.last().unwrap()["code"], "bad-signature");
    assert_eq!(h.artifact_requests(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_feed_after_a_newer_one_is_refused() {
    let h = host(1024, 0, "3.0.0-beta.8").await;
    let run = tmp("cli-replay");
    let (code, _) = output(h.cmd(&run, "3.0.0-beta.8", &[])).await;
    assert_eq!(code, 0);
    h.publish("3.0.0-beta.8", 3600); // signed, valid, but older
    let (code, ls) = output(h.cmd(&run, "3.0.0-beta.7", &[])).await;
    assert_eq!(code, 1);
    assert_eq!(ls.last().unwrap()["code"], "stale");
    assert_eq!(h.artifact_requests(), 0);
}

/// plan/13 decision 39: a feed past its 30 days (and the day of clock skew) means no update.
#[tokio::test(flavor = "multi_thread")]
async fn an_expired_feed_means_no_update() {
    let h = host(1024, 0, "3.0.0-beta.8").await;
    h.publish("3.0.0-beta.8", 32 * 86_400);
    let (code, ls) = output(h.cmd(&tmp("cli-expired"), "3.0.0-beta.7", &[])).await;
    assert_eq!(code, 1, "{ls:?}");
    assert_eq!(ls.last().unwrap()["code"], "expired");
    assert_eq!(h.artifact_requests(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_major_needs_yes_and_allow_major() {
    let h = host(1024, 0, "3.0.0").await;
    let (code, ls) = output(h.cmd(&tmp("cli-major"), "2.9.0", &[])).await;
    assert_eq!(code, 5);
    assert_eq!(ls[0]["consent"][0], "major");
    assert_eq!(ls.last().unwrap()["code"], "needs-confirmation");
    assert_eq!(h.artifact_requests(), 0);
    let (code, ls) =
        output(h.cmd(&tmp("cli-major-yes"), "2.9.0", &["--yes", "--allow-major"])).await;
    assert_eq!(code, 0, "{ls:?}");
    assert_eq!(ls.last().unwrap()["type"], "update.staged");
}

#[tokio::test(flavor = "multi_thread")]
async fn up_to_date_and_channel_wait_say_so() {
    let h = host(1024, 0, "3.0.0-beta.8").await;
    let (code, ls) = output(h.cmd(&tmp("cli-uptodate"), "3.0.0-beta.8", &[])).await;
    assert_eq!(code, 0);
    assert_eq!((ls[0]["state"].as_str(), ls.len()), (Some("up-to-date"), 1));
    let (code, ls) = output(h.cmd(&tmp("cli-wait"), "3.1.0-beta.1", &[])).await;
    assert_eq!(code, 0);
    assert_eq!(ls[0]["state"], "waiting");
    assert_eq!(ls[0]["until"], "3.1.0-beta.1");
}
