//! The window opens and the shell island's page reaches `sys.ready` over bridge v1, hidden
//! (`--smoke`: never shown or focused, quits when ready). macOS only until the Linux and
//! Windows hosts are in.

#[cfg(target_os = "macos")]
#[test]
fn the_window_opens_and_the_shell_is_ready() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_faustian-app"))
        .args(["--smoke", "--exit-after-ms", "30000"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "exit {:?}; stdout {stdout}; stderr {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    let events: Vec<String> = stdout
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| v["event"].as_str().map(str::to_string))
        .collect();
    assert_eq!(
        events,
        ["window_open", "island_created", "ready"],
        "{stdout}"
    );
}

/// A smoke run that is not ready before its timer fails (exit 1), so the check above can fail.
#[cfg(target_os = "macos")]
#[test]
fn a_smoke_run_that_is_not_ready_in_time_fails() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_faustian-app"))
        .args(["--smoke", "--exit-after-ms", "1"])
        .output()
        .unwrap();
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
