//! `oracle run` on a developer's machine never runs the v2 files the rules keep to CI
//! (`cli.test.js`, `device-shims.test.js`, `mac-update.test.js`), even when one is named, and
//! however it is named: it is in transit, says why, and its test never starts. Only GitHub
//! Actions (`GITHUB_ACTIONS=true`) runs it; `CI=true` alone does not.

#[cfg(unix)]
mod common;

#[cfg(not(unix))]
#[test]
fn skipped_on_windows() {
    eprintln!("skipped on Windows: ci_only (the fake hub is a #!/usr/bin/env node script)");
}

#[cfg(unix)]
mod on_unix {
    use super::common::*;
    use faustian_oracle::run::Status;

    /// A stand-in `cli.test.js` that leaves a mark when it runs.
    fn marking(mark: &std::path::Path) -> String {
        format!(
            "require('fs').writeFileSync({:?}, 'ran'); console.log('PASS it ran'); process.exit(0);\n",
            mark.display().to_string()
        )
    }

    #[test]
    fn a_ci_only_file_is_never_run_outside_ci_even_when_named() {
        if !have_node() {
            eprintln!("skipped: no node");
            return;
        }
        let mark = std::env::temp_dir().join(format!("oracle-ci-only-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let src = marking(&mark);
        let extra = [("cli.test.js", src.as_str())];

        // `CI` alone is not CI (other tools set it on a developer's machine), and the file is
        // held by its name however it is written.
        let here = [("CI", "true"), ("GITHUB_ACTIONS", "")];
        for (n, named) in ["cli.test.js", "./test/cli.test.js", "test//cli.test.js"]
            .into_iter()
            .enumerate()
        {
            let tag = format!("cionly-here{n}");
            let (_, r, all) = run_with_output(&tag, "node", named, None, &extra, &here);
            let f = &r.files[0];
            assert_eq!(
                (f.status, f.passed, f.hub_spawns),
                (Status::Transit, 0, 0),
                "{named}: {f:?}"
            );
            assert!(
                f.note
                    .as_deref()
                    .is_some_and(|n| n.contains("not run outside CI")),
                "{named}: {f:?}"
            );
            assert!(all.contains("oracle: not run here: "), "{named}: {all}");
            assert!(!mark.exists(), "{named} was run outside CI");
        }

        let (_, r) = run_with(
            "cionly-ci",
            "node",
            "cli.test.js",
            None,
            &extra,
            &[("GITHUB_ACTIONS", "true")],
        );
        assert_eq!(r.files[0].passed, 1, "{:?}", r.files[0]);
        assert!(mark.exists(), "CI runs it");
        let _ = std::fs::remove_file(&mark);
    }
}
