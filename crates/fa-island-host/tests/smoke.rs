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
