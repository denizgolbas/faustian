//! The oracle workflow fires where it lives. A schedule only runs for workflow files on the
//! default branch (main); oracle.yml is on v3 only, so a "nightly" Rust lane never ran. On v3
//! v3-heavy starts it (`workflow_dispatch` on v3, at most hourly, .github/v3-heavy.yml); a pull
//! request that touches its paths starts it too. The Rust lane is skipped (not green) without a hub.

fn workflow() -> String {
    lf(
        &std::fs::read_to_string(faustian_oracle::repo_root().join(".github/workflows/oracle.yml"))
            .unwrap(),
    )
}

/// A Windows checkout (core.autocrlf) has CRLF; the checks below read LF.
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

#[test]
fn a_crlf_checkout_reads_the_same() {
    let w = workflow();
    let crlf = w.replace('\n', "\r\n");
    assert_eq!(triggers(&lf(&crlf)), triggers(&w));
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
    assert!(t.contains("pull_request"), "{t}");
}

#[test]
fn v3_heavy_starts_it_on_v3() {
    let t = triggers(&workflow());
    assert!(t.contains("workflow_dispatch"), "{t}");
    let heavy = lf(&std::fs::read_to_string(
        faustian_oracle::repo_root().join(".github/v3-heavy.yml"),
    )
    .unwrap());
    assert!(
        heavy.lines().any(|l| l == "oracle:"),
        "oracle is not in .github/v3-heavy.yml"
    );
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

#[test]
fn the_rust_hub_is_found_by_cargo_metadata_not_by_text() {
    let w = workflow();
    let job = &w[w.find("\n  rust-hub:\n").expect("a rust-hub job")..];
    let job = &job[..job.find("\n  rust:\n").unwrap_or(job.len())];
    assert!(job.contains("oracle rust-hub"), "{job}");
    assert!(!job.contains("grep"), "{job}");
    // The report says "skipped" only when the rust-hub job did.
    assert!(w.contains("--rust-skipped"));
}

#[test]
fn every_action_is_pinned_to_a_commit() {
    for line in workflow().lines().filter(|l| l.contains("uses: ")) {
        let r = line.split("uses: ").nth(1).unwrap().trim();
        let at = r.split('@').nth(1).unwrap_or("");
        assert!(
            at.len() >= 40 && at[..40].chars().all(|c| c.is_ascii_hexdigit()),
            "not pinned to a SHA: {line}"
        );
    }
}
