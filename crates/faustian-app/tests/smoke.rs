//! The window opens, the shell island's page reaches `sys.ready` over bridge v1 and the hub
//! connects, hidden (`--smoke`: never shown or focused, quits when both are there). macOS only
//! until the Linux and Windows hosts are in. Each run has its own data root.

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod common;

#[cfg(target_os = "macos")]
use common::{Scratch, events};

#[cfg(target_os = "macos")]
#[test]
fn the_window_opens_and_the_shell_is_ready() {
    let s = Scratch::new();
    let out = s.app(&["--smoke", "--exit-after-ms", "30000"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "exit {:?}; stdout {stdout}; stderr {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut names: Vec<String> = events(&out)
        .iter()
        .filter_map(|v| v["event"].as_str().map(str::to_string))
        .collect();
    // The hub and the page answer in either order.
    names[2..].sort();
    assert_eq!(
        names,
        ["window_open", "island_created", "hub_ready", "ready"],
        "{stdout}"
    );
}

/// A smoke run that is not ready before its timer fails (exit 1), so the check above can fail.
#[cfg(target_os = "macos")]
#[test]
fn a_smoke_run_that_is_not_ready_in_time_fails() {
    let s = Scratch::new();
    let out = s.app(&["--smoke", "--exit-after-ms", "1"]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn a_wrong_argument_is_refused_with_usage() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_faustian-app"))
        .arg("--nope")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("usage:"));
}
