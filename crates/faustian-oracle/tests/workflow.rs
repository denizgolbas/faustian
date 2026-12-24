//! The oracle workflow fires where it lives. schedule and workflow_dispatch only run for workflow
//! files on the default branch (main); oracle.yml is on v3 only, so a "nightly" Rust lane never
//! ran. The Rust lane is a job on push / pull_request to v3, skipped (not green) without a hub.

fn workflow() -> String {
    std::fs::read_to_string(faustian_oracle::repo_root().join(".github/workflows/oracle.yml"))
        .unwrap()
}

/// The top-level `on:` block.
fn triggers(w: &str) -> String {
    let start = w.find("\non:\n").expect("an on: block") + 5;
    w[start..]
        .lines()
        .take_while(|l| l.is_empty() || l.starts_with(' '))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn no_trigger_that_needs_the_default_branch() {
    let t = triggers(&workflow());
    assert!(!t.contains("schedule"), "{t}");
    assert!(!t.contains("workflow_dispatch"), "{t}");
    assert!(t.contains("branches: [v3]"), "{t}");
    assert!(t.contains("pull_request"), "{t}");
}

#[test]
fn the_rust_lane_runs_on_v3_and_is_skipped_without_a_hub() {
    let w = workflow();
    let rust = &w[w.find("\n  rust:\n").expect("a rust job")..];
    let rust = &rust[..rust.find("\n  report:").unwrap_or(rust.len())];
    assert!(rust.contains("needs: rust-hub"), "{rust}");
    assert!(
        rust.contains("if: needs.rust-hub.outputs.crate != ''"),
        "{rust}"
    );
    assert!(!rust.contains("github.event_name == 'schedule'"), "{rust}");
    assert!(w.contains("no Rust hub binary yet: skipped"));
}
