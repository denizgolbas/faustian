//! The oracle set and its invariance check.
//!
//! `testing/oracle/manifest.json` names the v2 commit the oracle is pinned to and every v2 file
//! the oracle depends on, with the SHA-256 of its text: the black-box hub tests (found by
//! `oracle discover`, not by hand), the helpers they load (`fakes.js`, the runner, the stub
//! agent…) and the golden files. A run first checks the v2 checkout against it. Any changed,
//! missing or quarantined file makes the oracle red: v2's tests are the specification, so they
//! are never edited or skipped to make a hub pass.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    /// Format version of this file.
    pub oracle: u32,
    /// The v2 commit (repo denizgolbas/faustian, branch main) the hashes were taken from.
    pub v2_commit: String,
    /// How the hub set was found (the discovery command and its date).
    pub discovered_by: String,
    /// Paths relative to v2's `extension/` folder.
    pub files: Vec<Entry>,
    /// Files taken out of the oracle on purpose. Must stay empty: any entry turns the oracle red.
    #[serde(default)]
    pub quarantine: Vec<Quarantined>,
    /// Further suites registered with the oracle (headless E2E, the parity CLI column…).
    #[serde(default)]
    pub registered: Vec<Registered>,
    /// Hub tests that cannot be equivalent against one hub, and why (link-hub against v3's hub,
    /// which serves no v2 windows). Such a file is run as any other but never counts green for
    /// that hub: its note says why. Only `rust` may be named (the Node SEA is v2's own hub).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_equivalent: Vec<NotEquivalent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NotEquivalent {
    pub path: String,
    pub hub: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub path: String,
    /// `hub`: a black-box test the oracle runs; `helper`: loaded by them; `golden`: data both
    /// implementations are checked against.
    pub role: Role,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Hub,
    Helper,
    Golden,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Quarantined {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Registered {
    pub id: String,
    pub what: String,
    /// The work item that builds its runner.
    pub item: String,
    /// `runs` once its runner exists and writes results; `registered` before that.
    pub state: String,
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())? + "\n";
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn hub_tests(&self) -> impl Iterator<Item = &str> {
        self.files
            .iter()
            .filter(|e| e.role == Role::Hub)
            .map(|e| e.path.as_str())
    }
}

/// SHA-256 of a text file with CRLF read as LF, so a Windows checkout with autocrlf hashes the
/// same as the commit.
pub fn hash_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(hash_text(&bytes))
}

pub fn hash_text(bytes: &[u8]) -> String {
    let mut lf = Vec::with_capacity(bytes.len());
    for (i, &b) in bytes.iter().enumerate() {
        if !(b == b'\r' && bytes.get(i + 1) == Some(&b'\n')) {
            lf.push(b);
        }
    }
    Sha256::digest(&lf)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One reason the oracle is red before any test has run.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Problem {
    pub path: String,
    pub problem: String,
}

/// Checks a v2 `extension/` folder against the manifest, and the manifest against the set pinned
/// in the oracle (crate::pinned). Empty means unchanged.
pub fn verify(manifest: &Manifest, ext: &Path) -> Vec<Problem> {
    let mut out = against_pinned(manifest, crate::pinned::FILES, crate::pinned::HUB_TESTS);
    out.extend(verify_files(manifest, ext));
    out
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::Hub => "hub",
        Role::Helper => "helper",
        Role::Golden => "golden",
    }
}

/// The manifest must list exactly the pinned (role, path) pairs, with `hub_tests` hub tests.
pub fn against_pinned(
    manifest: &Manifest,
    pinned: &[(&str, &str)],
    hub_tests: usize,
) -> Vec<Problem> {
    let mut out = Vec::new();
    let listed: Vec<(&str, &str)> = manifest
        .files
        .iter()
        .map(|e| (role_name(e.role), e.path.as_str()))
        .collect();
    for (role, path) in pinned {
        if !listed.contains(&(role, path)) {
            out.push(Problem {
                path: path.to_string(),
                problem: format!("pinned {role} file missing from the manifest"),
            });
        }
    }
    for (role, path) in &listed {
        if !pinned.contains(&(role, path)) {
            out.push(Problem {
                path: path.to_string(),
                problem: format!("{role} file in the manifest but not in the pinned set (crates/faustian-oracle/src/pinned.rs)"),
            });
        }
    }
    let hubs = manifest.hub_tests().count();
    if hubs != hub_tests {
        out.push(Problem {
            path: "-".into(),
            problem: format!("the manifest lists {hubs} hub tests, the pinned set {hub_tests}"),
        });
    }
    out
}

/// The files themselves against the manifest's hashes, and the quarantine.
pub fn verify_files(manifest: &Manifest, ext: &Path) -> Vec<Problem> {
    let mut out = Vec::new();
    for q in &manifest.quarantine {
        out.push(Problem {
            path: q.path.clone(),
            problem: format!(
                "quarantined ({}); the oracle allows no quarantine",
                q.reason
            ),
        });
    }
    for n in &manifest.not_equivalent {
        let problem = if n.hub != "rust" {
            Some(format!(
                "not equivalent for hub {:?}: only the rust hub may be named",
                n.hub
            ))
        } else if !manifest.hub_tests().any(|t| t == n.path) {
            Some("not equivalent, but not a hub test of the manifest".into())
        } else if n.why.trim().is_empty() {
            Some("not equivalent without a reason".into())
        } else {
            None
        };
        if let Some(problem) = problem {
            out.push(Problem {
                path: n.path.clone(),
                problem,
            });
        }
    }
    if manifest.hub_tests().count() == 0 {
        out.push(Problem {
            path: "-".into(),
            problem: "the manifest lists no hub tests".into(),
        });
    }
    for e in &manifest.files {
        let p: PathBuf = ext.join(&e.path);
        match hash_file(&p) {
            Err(_) => out.push(Problem {
                path: e.path.clone(),
                problem: "missing".into(),
            }),
            Ok(h) if h != e.sha256 => out.push(Problem {
                path: e.path.clone(),
                problem: format!("changed (sha256 {h}, manifest {})", e.sha256),
            }),
            Ok(_) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, Manifest) {
        let dir = std::env::temp_dir().join(format!(
            "oracle-manifest-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("test")).unwrap();
        std::fs::write(dir.join("test/a.test.js"), "check('a', true);\n").unwrap();
        std::fs::write(dir.join("test/fakes.js"), "module.exports = {};\r\n").unwrap();
        let files = vec![
            Entry {
                path: "test/a.test.js".into(),
                role: Role::Hub,
                sha256: hash_text(b"check('a', true);\n"),
            },
            Entry {
                path: "test/fakes.js".into(),
                role: Role::Helper,
                sha256: hash_text(b"module.exports = {};\n"),
            },
        ];
        let m = Manifest {
            oracle: 1,
            v2_commit: "abc".into(),
            discovered_by: "test".into(),
            files,
            quarantine: vec![],
            registered: vec![],
            not_equivalent: vec![],
        };
        (dir, m)
    }

    #[test]
    fn unchanged_set_is_clean_and_crlf_hashes_as_lf() {
        let (dir, m) = fixture();
        assert_eq!(verify_files(&m, &dir), vec![]);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn an_edited_test_is_red() {
        let (dir, m) = fixture();
        std::fs::write(dir.join("test/a.test.js"), "check('a', 1 || true);\n").unwrap();
        let p = verify_files(&m, &dir);
        assert_eq!(p.len(), 1);
        assert!(p[0].problem.starts_with("changed"), "{p:?}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_deleted_test_or_helper_is_red() {
        let (dir, m) = fixture();
        std::fs::remove_file(dir.join("test/fakes.js")).unwrap();
        assert_eq!(verify_files(&m, &dir)[0].problem, "missing");
        std::fs::remove_dir_all(dir).ok();
    }

    /// A not-equivalent entry must name a hub test of the manifest, the rust hub and a reason.
    #[test]
    fn a_not_equivalent_entry_names_a_hub_test_the_rust_hub_and_why() {
        let (dir, mut m) = fixture();
        let ok = NotEquivalent {
            path: "test/a.test.js".into(),
            hub: "rust".into(),
            why: "v2's window protocol".into(),
        };
        m.not_equivalent.push(ok.clone());
        assert!(verify_files(&m, &dir).is_empty());
        for (bad, says) in [
            (
                NotEquivalent {
                    hub: "node".into(),
                    ..ok.clone()
                },
                "only the rust hub",
            ),
            (
                NotEquivalent {
                    path: "test/fakes.js".into(),
                    ..ok.clone()
                },
                "not a hub test",
            ),
            (
                NotEquivalent {
                    why: " ".into(),
                    ..ok.clone()
                },
                "without a reason",
            ),
        ] {
            let mut m = m.clone();
            m.not_equivalent = vec![bad];
            let p = verify_files(&m, &dir);
            assert_eq!(p.len(), 1, "{p:?}");
            assert!(p[0].problem.contains(says), "{p:?}");
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn any_quarantine_is_red() {
        let (dir, mut m) = fixture();
        m.quarantine.push(Quarantined {
            path: "test/a.test.js".into(),
            reason: "flaky".into(),
        });
        let p = verify_files(&m, &dir);
        assert_eq!(p.len(), 1);
        assert!(p[0].problem.contains("no quarantine"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_manifest_missing_or_adding_an_entry_is_red_against_the_pinned_set() {
        let (dir, m) = fixture();
        let pinned = [("hub", "test/a.test.js"), ("helper", "test/fakes.js")];
        assert!(against_pinned(&m, &pinned, 1).is_empty());
        let mut fewer = m.clone();
        fewer.files.retain(|e| e.path != "test/fakes.js");
        let p = against_pinned(&fewer, &pinned, 1);
        assert!(
            p.iter()
                .any(|x| x.problem.contains("missing from the manifest")),
            "{p:?}"
        );
        let mut no_hub = m.clone();
        no_hub.files.retain(|e| e.role != Role::Hub);
        assert!(against_pinned(&no_hub, &pinned, 1).len() >= 2);
        let mut more = m.clone();
        more.files.push(Entry {
            path: "test/b.test.js".into(),
            role: Role::Hub,
            sha256: "0".repeat(64),
        });
        assert!(!against_pinned(&more, &pinned, 1).is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_committed_manifest_matches_the_pinned_set() {
        let m = Manifest::load(&crate::repo_root().join("testing/oracle/manifest.json")).unwrap();
        assert_eq!(
            against_pinned(&m, crate::pinned::FILES, crate::pinned::HUB_TESTS),
            vec![]
        );
        assert_eq!(m.v2_commit, crate::pinned::V2_COMMIT);
    }

    #[test]
    fn dropping_hub_tests_from_the_manifest_is_red() {
        let (dir, mut m) = fixture();
        m.files.retain(|e| e.role != Role::Hub);
        assert!(!verify_files(&m, &dir).is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
