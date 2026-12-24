//! The oracle cannot be fooled about which hub answered. A fake v2 tree (its own tiny runner,
//! a fake `remote/hub.js`) and a fake hub binary drive the real `oracle run`:
//! - a test whose hub is the redirected one and says `node-sea` in hub.json: green;
//! - the same with a hub that says another build: red;
//! - a test that also starts v2's hub through `exec` (a command line the oracle cannot rewrite):
//!   red, even though its checks pass and its other start was redirected.
//!
//! The exit code is not asserted: the fake manifest never matches the pinned set, so every run
//! here exits 3 (invariance). The per-file status is what these tests check.
//!
//! Unix only (the fake hub is a `#!/usr/bin/env node` script); skipped when `node` is missing.

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!(
        "skipped on Windows: cannot_be_fooled (the fake hub is a #!/usr/bin/env node script)"
    );
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::Status;

    #[test]
    fn the_redirected_hub_naming_the_right_build_is_green() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (_, r) = run("good", "good.test.js", None);
        let f = &r.files[0];
        assert_eq!(f.status, Status::Green, "{f:?}");
        assert_eq!(f.hub_spawns, 1);
        assert!(
            f.evidence.builds().iter().all(|b| *b == "node-sea"),
            "{f:?}"
        );
        assert!(f.evidence.unredirected.is_empty());
    }

    #[test]
    fn a_hub_naming_another_build_is_red() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (_, r) = run("wrong", "good.test.js", Some("v2"));
        let f = &r.files[0];
        assert_eq!(f.status, Status::Red, "{f:?}");
        assert!(f.note.as_deref().unwrap_or("").contains("build"), "{f:?}");
        assert_eq!(
            f.passed, 1,
            "its own checks passed; the oracle still says red"
        );
    }

    #[test]
    fn a_start_that_goes_around_the_redirect_is_red() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let (_, r) = run("bypass", "bypass.test.js", None);
        let f = &r.files[0];
        assert_eq!(f.status, Status::Red, "{f:?}");
        assert!(
            f.evidence
                .unredirected
                .iter()
                .any(|u| u.starts_with("exec")),
            "{f:?}"
        );
        assert_eq!(f.passed, 1);
    }
}
