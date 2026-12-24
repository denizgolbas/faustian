//! The launch guard of `oracle discover` (testing/oracle/discover-exclude.json): v2 test files
//! that touch an app-launching path are never run by discovery. It is not verified that they start
//! the real app, nor fully verified that they don't. A scratch HOME does not stop a launch (macOS
//! `open` ignores HOME); it protects data only. For `oracle run` the guard is the launch stub. Discovery refuses to start
//! unless that list is loaded, every entry has a reason and names a file in the v2 tree.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct Excluded {
    /// Read from the file: does it start v2's hub (so it belongs in the oracle set)?
    pub hub: bool,
    pub why: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExcludeList {
    pub excluded: BTreeMap<String, Excluded>,
}

pub fn load(path: &Path) -> Result<ExcludeList, String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "refusing to discover: no launch guard at {}: {e}",
            path.display()
        )
    })?;
    serde_json::from_str(&text)
        .map_err(|e| format!("refusing to discover: {}: {e}", path.display()))
}

/// The files discovery may run (`test/x.test.js` paths), or why it refuses.
pub fn plan(all: &[String], list: &ExcludeList) -> Result<Vec<String>, String> {
    if list.excluded.is_empty() {
        return Err("refusing to discover: the launch guard list is empty".into());
    }
    let names: Vec<&str> = all.iter().map(|f| f.trim_start_matches("test/")).collect();
    for (f, e) in &list.excluded {
        if e.why.trim().len() < 10 {
            return Err(format!(
                "refusing to discover: {f} has no reason in the launch guard"
            ));
        }
        if !names.contains(&f.as_str()) {
            return Err(format!(
                "refusing to discover: {f} is in the launch guard but not in the v2 tree (stale entry)"
            ));
        }
    }
    let run: Vec<String> = all
        .iter()
        .filter(|f| !list.excluded.contains_key(f.trim_start_matches("test/")))
        .cloned()
        .collect();
    if run
        .iter()
        .any(|f| list.excluded.contains_key(f.trim_start_matches("test/")))
    {
        return Err("refusing to discover: an excluded file is in the run list".into());
    }
    Ok(run)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(entries: &[(&str, bool, &str)]) -> ExcludeList {
        ExcludeList {
            excluded: entries
                .iter()
                .map(|(f, hub, why)| {
                    (
                        f.to_string(),
                        Excluded {
                            hub: *hub,
                            why: why.to_string(),
                        },
                    )
                })
                .collect(),
        }
    }

    fn all() -> Vec<String> {
        [
            "test/a.test.js",
            "test/cli.test.js",
            "test/mac-update.test.js",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    #[test]
    fn listed_files_are_never_in_the_run_list() {
        let l = list(&[
            ("cli.test.js", true, "asks for --launch: starts Faustian"),
            (
                "mac-update.test.js",
                false,
                "runs the update script, reopens the app",
            ),
        ]);
        assert_eq!(
            plan(&all(), &l).unwrap(),
            vec!["test/a.test.js".to_string()]
        );
    }

    #[test]
    fn no_guard_no_reason_or_a_stale_entry_refuses() {
        assert!(plan(&all(), &list(&[])).is_err());
        assert!(plan(&all(), &list(&[("cli.test.js", true, "x")])).is_err());
        assert!(
            plan(
                &all(),
                &list(&[("gone.test.js", false, "a reason long enough")])
            )
            .is_err()
        );
    }

    #[test]
    fn the_committed_guard_names_the_three_files() {
        let l = load(&crate::repo_root().join("testing/oracle/discover-exclude.json")).unwrap();
        for f in ["cli.test.js", "device-shims.test.js", "mac-update.test.js"] {
            assert!(l.excluded.contains_key(f), "{f}");
        }
    }
}
