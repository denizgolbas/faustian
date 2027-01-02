//! The window opens, the shell island's page reaches `sys.ready` over bridge v1 and the hub
//! connects, hidden (`--smoke`: never shown or focused, quits when both are there). macOS only
//! until the Linux and Windows hosts are in. Each run has its own data root.

mod common;

#[cfg(target_os = "macos")]
use common::{Scratch, events};

#[cfg(target_os = "macos")]
#[test]
fn the_window_opens_and_the_shell_is_ready() {
    not_on_the_desk!();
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
    // The shell page is told where the hub is once it is ready, and again when that changes
    // (`hub_status_said`: once or twice, by which answered first).
    let said = names.iter().filter(|n| *n == "hub_status_said").count();
    assert!((1..=2).contains(&said), "{stdout}");
    names.retain(|n| n != "hub_status_said");
    // The text size the hub keeps (`ui.fontSize`) is asked for by the shell's pane on its own
    // call and told when it comes back (`font_size`), at most once: a size the pane has already
    // is not told again. The run quits as soon as the page and the hub are ready, which may be
    // before that answer is back (on a loaded machine the page is ready first): then none.
    let sized = names.iter().filter(|n| *n == "font_size").count();
    assert!(sized <= 1, "font_size told {sized} times: {stdout}");
    names.retain(|n| n != "font_size");
    // The key table is made as the window opens, with the data root's keymap.json (none here):
    // told once (`keymap`), before or after the hub is.
    let keymap: Vec<_> = events(&out)
        .into_iter()
        .filter(|v| v["event"] == "keymap")
        .collect();
    assert_eq!(keymap.len(), 1, "{stdout}");
    assert_eq!(
        (
            &keymap[0]["reload"],
            &keymap[0]["taken"],
            &keymap[0]["invalid"]
        ),
        (
            &serde_json::json!(false),
            &serde_json::json!(0),
            &serde_json::Value::Null
        ),
        "{stdout}"
    );
    names.retain(|n| n != "keymap");
    // The hub and the page answer in either order; then the run quits, telling the hub as a
    // closed window does (`closed`).
    if names.len() >= 4 {
        names[2..4].sort();
    }
    assert_eq!(
        names,
        [
            "window_open",
            "island_created",
            "hub_ready",
            "ready",
            "closed"
        ],
        "{stdout}"
    );
}

/// A smoke run that is not ready before its timer fails (exit 1), so the check above can fail.
#[cfg(target_os = "macos")]
#[test]
fn a_smoke_run_that_is_not_ready_in_time_fails() {
    not_on_the_desk!();
    let s = Scratch::new();
    let out = s.app(&["--smoke", "--exit-after-ms", "1"]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// A hidden run ends on its own timer (`timeout_quit`, then `closed`: the hub is told as when the
/// window closes; exit 0), well before the backstop that ends a run whose loop never started
/// (`exit_backstop`, `timeout_exit`, exit 1).
#[cfg(target_os = "macos")]
#[test]
fn a_hidden_run_ends_on_its_timer_before_the_backstop() {
    not_on_the_desk!();
    let s = Scratch::new();
    let out = s.app(&["--hidden", "--exit-after-ms", "1500"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "exit {:?}; {stdout}",
        out.status.code()
    );
    let names: Vec<String> = events(&out)
        .iter()
        .filter_map(|v| v["event"].as_str().map(str::to_string))
        .collect();
    assert_eq!(
        names[names.len().saturating_sub(2)..],
        ["timeout_quit", "closed"],
        "{stdout}"
    );
    assert!(!names.iter().any(|n| n == "timeout_exit"), "{stdout}");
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
