//! The macOS host on a real WKWebView, hidden: the page loads from the scheme handler and the
//! bridge handshake goes both ways (`cargo test -p fa-island-host --features smoke`). The
//! window is never shown or focused and the process quits by itself.

#![cfg(all(target_os = "macos", feature = "smoke"))]

#[test]
fn a_hidden_island_loads_and_shakes_hands() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{said}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], "pump: true", "{said}");
    assert_eq!(lines[1], "island created", "{said}");
    assert_eq!(
        lines[2], "hello from faustian-island://probe/index.html",
        "{said}"
    );
    assert_eq!(lines[3], "ready", "{said}");
    assert!(!said.contains("refused"), "{said}");
}

/// An app quits with its islands still alive: the window is destroyed first, the web view
/// with it, and that must not turn the exit code into a failure (on Linux GDK ends the
/// process on the X error a vanished child window causes; the host traps those).
#[test]
fn quitting_with_a_live_island_ends_cleanly() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--quit")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{said}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("ready") && said.contains("done in"), "{said}");
}

/// The engine's picture of a hidden island (`Island::snapshot`): a PNG at least as wide as
/// the island's slot.
#[test]
fn a_hidden_islands_picture_is_a_png_of_its_slot() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--picture")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{said}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let picture = said
        .lines()
        .find_map(|l| l.strip_prefix("picture "))
        .unwrap_or_else(|| panic!("no picture line: {said}"));
    let width: u32 = picture
        .split(' ')
        .next()
        .and_then(|w| w.parse().ok())
        .unwrap_or(0);
    assert!(width >= 480, "{said}");
}

/// A file dropped on an island that takes file drops, without a mouse: the host takes the
/// drop and queues it with its path and place; a drop without files is left to the page.
#[test]
fn a_file_dropped_on_an_island_reaches_the_window_with_its_path() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--drop")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{said}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains("dropped 1 file at 12,34; a drop without files is the page's"),
        "{said}"
    );
}

/// A web view that never asks for its start page: the host loads the page itself after a
/// while, the page becomes ready as ever, and the island says it was loaded again once.
#[test]
fn a_page_that_does_not_start_is_loaded_by_the_host() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--late-start")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{said}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains("ready") && said.contains("loaded again 1"),
        "{said}"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("the page did not start; loading it again (1)"),
        "the host says so on stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A page that never starts, whatever the host does: the host loads it again three times,
/// saying so each time, then says it gave the page up, and the island says the same.
#[test]
fn a_page_that_never_starts_is_given_up_after_three_loads() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--never-start")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}\n{err}");
    assert!(said.contains("gave up after 3 loads"), "{said}");
    assert!(!said.contains("ready"), "the page never started: {said}");
    for n in 1..=3 {
        let line = format!("the page did not start; loading it again ({n})");
        assert!(err.contains(&line), "{err}");
    }
    assert!(
        err.contains("the page still did not start; it is left empty"),
        "{err}"
    );
}
