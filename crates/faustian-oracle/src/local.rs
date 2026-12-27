//! v2 test files `oracle run` never runs on a developer's machine, only in CI: the shared rules
//! forbid running them locally. They stay out even when they are named on the command line; each
//! is reported as in transit with why, so a local run is never green for them.

/// The files (`test/x.test.js`) and why they run only in CI.
pub const CI_ONLY: &[(&str, &str)] = &[
    (
        "test/cli.test.js",
        "it drives v2's faustian command and its app launch; the rules say CI only",
    ),
    (
        "test/device-shims.test.js",
        "it drives simulator and emulator shims; the rules say CI only",
    ),
    (
        "test/mac-update.test.js",
        "it drives the Mac app's update path; the rules say CI only",
    ),
];

/// Whether this run is in CI: `CI` or `GITHUB_ACTIONS` is `true` (GitHub Actions sets both).
pub fn in_ci(var: impl Fn(&str) -> Option<String>) -> bool {
    ["CI", "GITHUB_ACTIONS"]
        .iter()
        .any(|k| var(k).is_some_and(|v| v.eq_ignore_ascii_case("true")))
}

/// Splits the files to run: in CI all of them; elsewhere the CI-only ones are held out, each
/// with why.
pub fn split(files: Vec<String>, ci: bool) -> (Vec<String>, Vec<(String, &'static str)>) {
    if ci {
        return (files, Vec::new());
    }
    let mut run = Vec::new();
    let mut held = Vec::new();
    for f in files {
        match CI_ONLY.iter().find(|(p, _)| *p == f) {
            Some((_, why)) => held.push((f, *why)),
            None => run.push(f),
        }
    }
    (run, held)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_the_rules_keep_to_ci_are_never_run_elsewhere() {
        let names: Vec<&str> = CI_ONLY.iter().map(|(p, _)| *p).collect();
        assert_eq!(
            names,
            [
                "test/cli.test.js",
                "test/device-shims.test.js",
                "test/mac-update.test.js"
            ]
        );
        let all = |extra: &[&str]| {
            let mut v = vec!["test/link-hub.test.js".to_string()];
            v.extend(extra.iter().map(|s| s.to_string()));
            v
        };
        let (run, held) = split(all(&names), false);
        assert_eq!(run, ["test/link-hub.test.js"]);
        assert_eq!(held.len(), 3, "{held:?}");
        assert!(held.iter().all(|(_, why)| why.contains("CI only")));
        let (run, held) = split(all(&names), true);
        assert_eq!((run.len(), held.len()), (4, 0), "CI runs them all");

        let env = |pairs: &'static [(&str, &str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert!(in_ci(env(&[("CI", "true")])));
        assert!(in_ci(env(&[("GITHUB_ACTIONS", "true")])));
        assert!(!in_ci(env(&[])));
        assert!(!in_ci(env(&[("CI", ""), ("GITHUB_ACTIONS", "false")])));
    }

    /// They are the files `oracle discover` never runs either (its launch guard).
    #[test]
    fn the_ci_only_files_are_the_launch_guards() {
        let guard = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/oracle/discover-exclude.json");
        let list = crate::exclude::load(&guard).unwrap();
        let guarded: Vec<String> = list.excluded.keys().map(|f| format!("test/{f}")).collect();
        let ci_only: Vec<String> = CI_ONLY.iter().map(|(p, _)| p.to_string()).collect();
        assert_eq!(guarded, ci_only);
    }
}
