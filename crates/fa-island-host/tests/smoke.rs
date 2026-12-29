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

/// Envelopes posted at once reach the page in their order, as do scripts that are no
/// envelope's among them (the host hands the two to the engine in different ways).
#[test]
fn envelopes_posted_at_once_reach_the_page_in_their_order() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--order")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{said}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("400 pings answered in their order"), "{said}");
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

/// A web view that never asks for its start page: the host gives the page up after a while
/// (it loaded the page itself until that was seen never to help; the test keeps its name),
/// and the island made anew in its place, as a window does then, becomes ready as ever.
#[test]
fn a_page_that_does_not_start_is_loaded_by_the_host() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--late-start")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}\n{err}");
    let at = |what: &str| {
        said.find(what)
            .unwrap_or_else(|| panic!("no {what:?}: {said}"))
    };
    assert!(
        at("gave up, loaded again 0 times") < at("made anew") && at("made anew") < at("ready"),
        "{said}"
    );
    assert!(
        err.contains("the page did not start; it is given up"),
        "the host says so on stderr: {err}"
    );
}

/// A page that never starts: the host says it gave the page up, and the island says the
/// same. It is not loaded again (three times until that was seen never to help; the test
/// keeps its name).
#[test]
fn a_page_that_never_starts_is_given_up_after_three_loads() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fa-island-host-smoke"))
        .arg("--never-start")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{said}\n{err}");
    assert!(said.contains("gave up, loaded again 0 times"), "{said}");
    assert!(!said.contains("ready"), "the page never started: {said}");
    assert!(
        err.contains("the page did not start; it is given up"),
        "{err}"
    );
    assert!(!err.contains("loading"), "it is not loaded again: {err}");
}
