//! The probe shows a window, so off a GitHub-hosted runner it must refuse before it opens one.

use std::process::Command;
use std::time::{Duration, Instant};

fn probe() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fa-type-probe"));
    c.args(["--out", "/dev/null"]);
    c
}

#[test]
fn off_a_runner_the_probe_refuses_before_any_window() {
    let started = Instant::now();
    // The CI job running this test is itself on a runner: its variables are taken away here.
    let out = probe()
        .env_remove("GITHUB_ACTIONS")
        .env_remove("RUNNER_ENVIRONMENT")
        .output()
        .expect("run fa-type-probe");
    assert_eq!(out.status.code(), Some(s4_type_probe::REFUSED), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("runs only on a GitHub-hosted runner"), "{err}");
    // It stops at its first step: no app, no window, nothing to wait for.
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_self_hosted_runner_is_refused_too() {
    let out = probe()
        .env("GITHUB_ACTIONS", "true")
        .env("RUNNER_ENVIRONMENT", "self-hosted")
        .output()
        .expect("run fa-type-probe");
    assert_eq!(out.status.code(), Some(s4_type_probe::REFUSED), "{out:?}");
}
