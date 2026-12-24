//! The committed oracle set itself: at least the 29 black-box hub files the plan counts, no
//! quarantine, and the registered suites present.

use faustian_oracle::manifest::{Manifest, Role};

fn manifest() -> Manifest {
    Manifest::load(&faustian_oracle::repo_root().join("testing/oracle/manifest.json")).unwrap()
}

#[test]
fn at_least_29_hub_tests_and_no_quarantine() {
    let m = manifest();
    assert!(m.hub_tests().count() >= 29, "{}", m.hub_tests().count());
    assert!(m.quarantine.is_empty(), "the oracle allows no quarantine");
    assert_eq!(m.v2_commit.len(), 40);
    for e in &m.files {
        assert_eq!(e.sha256.len(), 64, "{}", e.path);
    }
    assert!(
        m.files
            .iter()
            .any(|e| e.role == Role::Helper && e.path == "test/fakes.js")
    );
}

#[test]
fn headless_e2e_and_parity_cli_are_registered() {
    let m = manifest();
    let ids: Vec<&str> = m.registered.iter().map(|r| r.id.as_str()).collect();
    assert!(ids.contains(&"headless-e2e"), "{ids:?}");
    assert!(ids.contains(&"parity-cli"), "{ids:?}");
    let yaml =
        std::fs::read_to_string(faustian_oracle::repo_root().join("acceptance/v2-parity.yaml"))
            .unwrap();
    let set: Vec<String> = m
        .hub_tests()
        .map(|p| p.trim_start_matches("test/").to_string())
        .collect();
    let p = faustian_oracle::parity::parse(&yaml, &set);
    assert!(p.rows.len() > 100, "{}", p.rows.len());
    assert!(p.rows.iter().any(|r| !r.oracle_tests.is_empty()));
}
