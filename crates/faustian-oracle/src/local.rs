//! v2 test files `oracle run` never runs on a developer's machine, only in CI: the shared rules
//! forbid running them locally. They stay out even when they are named on the command line; each
//! is reported as in transit with why, so a local run is never green for them.
//!
//! CI is told by `GITHUB_ACTIONS=true` ([`in_ci`]); that is for GitHub's runners alone. On a
//! developer's machine no agent sets `GITHUB_ACTIONS=true` or `CI=true`, in a shell, a script or
//! a test, to get past this rule.

use std::path::Path;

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

/// Whether this run is in CI: GitHub Actions sets `GITHUB_ACTIONS=true` for every step. (`CI`
/// alone is not taken: other tools set it on a developer's machine too.)
pub fn in_ci(var: impl Fn(&str) -> Option<String>) -> bool {
    var("GITHUB_ACTIONS").is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

/// Why `file` runs only in CI, judged by its name in any case (`cli.test.js`, however it is
/// written: `./test/…`, `extension/test/…`, `CLI.test.js`) and, when it is a file under `ext`,
/// by the name of the file it really is (a link under another name); none for another file.
pub fn ci_only(file: &str, ext: Option<&Path>) -> Option<&'static str> {
    let of = |name: &str| {
        CI_ONLY
            .iter()
            .find(|(p, _)| {
                p.rsplit('/')
                    .next()
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
            })
            .map(|(_, why)| *why)
    };
    let name = |p: &str| -> String {
        p.trim()
            .rsplit(['/', '\\'])
            .find(|n| !n.is_empty())
            .unwrap_or("")
            .to_string()
    };
    if let Some(why) = of(&name(file)) {
        return Some(why);
    }
    let real = ext.and_then(|e| std::fs::canonicalize(e.join(file.trim())).ok())?;
    of(&name(&real.to_string_lossy()))
}

/// Splits the files to run: in CI all of them; elsewhere the CI-only ones are held out, each
/// with why.
pub fn split(
    files: Vec<String>,
    ci: bool,
    ext: Option<&Path>,
) -> (Vec<String>, Vec<(String, &'static str)>) {
    if ci {
        return (files, Vec::new());
    }
    let mut run = Vec::new();
    let mut held = Vec::new();
    for f in files {
        match ci_only(&f, ext) {
            Some(why) => held.push((f, why)),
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
        let (run, held) = split(all(&names), false, None);
        assert_eq!(run, ["test/link-hub.test.js"]);
        assert_eq!(held.len(), 3, "{held:?}");
        assert!(held.iter().all(|(_, why)| why.contains("CI only")));
        let (run, held) = split(all(&names), true, None);
        assert_eq!((run.len(), held.len()), (4, 0), "CI runs them all");

        let env = |pairs: &'static [(&str, &str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert!(in_ci(env(&[("GITHUB_ACTIONS", "true")])));
        assert!(!in_ci(env(&[])));
        assert!(
            !in_ci(env(&[("CI", "true")])),
            "CI alone is set on machines too"
        );
        assert!(!in_ci(env(&[("CI", ""), ("GITHUB_ACTIONS", "false")])));

        // By its name, however it is written.
        for written in [
            "test/cli.test.js",
            "./test/cli.test.js",
            "test//cli.test.js",
            "extension/test/cli.test.js",
            "test/CLI.test.js",
            " test/cli.test.js ",
            "test\\Mac-Update.test.js",
        ] {
            assert!(ci_only(written, None).is_some(), "{written}");
        }
        assert!(ci_only("test/cli-audit.test.js", None).is_none());
        assert!(ci_only("test/link-hub.test.js", None).is_none());
    }

    /// A link under another name to one of them is held too: by the file it really is.
    #[cfg(unix)]
    #[test]
    fn a_link_to_a_ci_only_file_is_held_by_the_file_it_is() {
        let ext = std::env::temp_dir().join(format!("oracle-ci-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ext);
        std::fs::create_dir_all(ext.join("test")).unwrap();
        std::fs::write(ext.join("test/cli.test.js"), "").unwrap();
        std::os::unix::fs::symlink("cli.test.js", ext.join("test/other.test.js")).unwrap();
        std::fs::write(ext.join("test/plain.test.js"), "").unwrap();
        let held = ci_only("test/other.test.js", Some(&ext));
        let plain = ci_only("test/plain.test.js", Some(&ext));
        let _ = std::fs::remove_dir_all(&ext);
        assert!(held.is_some(), "a link to cli.test.js");
        assert!(plain.is_none());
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
