//! The golden cases (`schema/tests/golden.json`, `schema/tests/samples.json`), as part of
//! `cargo xtask schema [--check]`: `node schema/tools/golden.js [--check] <v2 extension>`.
//!
//! golden.js asks v2's own `check()`, so it needs v2's `extension/` at the commit the schema was
//! exported from (`V2_COMMIT` in `.github/workflows/schema.yml`, the one place it is written):
//! - `FAUSTIAN_V2=<v2 extension dir>` when set (CI checks v2 out itself);
//! - else a temporary worktree of that commit from this clone, removed when done. It only reads
//!   the commit already here (v2 is this repository's `main`): no fetch, no network, and `main` is
//!   not touched. A clone without it gets an error saying how to get it.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs golden.js; `Err` says why it could not run or what is out of date.
pub fn run(root: &Path, check: bool) -> Result<(), String> {
    if Command::new("node").arg("--version").output().is_err() {
        return Err(
            "golden: node is not installed (golden.js asks v2's check() in Node.js)".into(),
        );
    }
    if let Some(dir) = std::env::var_os("FAUSTIAN_V2").filter(|d| !d.is_empty()) {
        return golden_js(root, Path::new(&dir), check);
    }
    let commit = v2_commit(root)?;
    let have = Command::new("git")
        .current_dir(root)
        .args(["cat-file", "-e", &format!("{commit}^{{commit}}")])
        .status()
        .map_err(|e| format!("golden: git: {e}"))?;
    if !have.success() {
        return Err(format!(
            "golden: v2's commit {commit} (V2_COMMIT in .github/workflows/schema.yml) is not in this \
             clone, and this command does not fetch. Run `git fetch origin main` once, or set \
             FAUSTIAN_V2 to a v2 extension/ folder at that commit."
        ));
    }
    let tree = Worktree::add(root, &commit)?;
    golden_js(root, &tree.path.join("extension"), check)
}

fn golden_js(root: &Path, v2: &Path, check: bool) -> Result<(), String> {
    let mut cmd = Command::new("node");
    cmd.current_dir(root).arg("schema/tools/golden.js");
    if check {
        cmd.arg("--check");
    }
    let status = cmd
        .arg(v2)
        .status()
        .map_err(|e| format!("golden: node: {e}"))?;
    if status.success() {
        Ok(())
    } else if check {
        Err(
            "golden: schema/tests/golden.json or samples.json is out of date, or the generated \
             checker disagrees with v2 (run `cargo xtask schema`)"
                .into(),
        )
    } else {
        Err("golden: schema/tools/golden.js failed".into())
    }
}

/// `V2_COMMIT: <sha>` from the schema workflow.
fn v2_commit(root: &Path) -> Result<String, String> {
    let file = root.join(".github/workflows/schema.yml");
    let text =
        std::fs::read_to_string(&file).map_err(|e| format!("golden: {}: {e}", file.display()))?;
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("V2_COMMIT:"))
        .map(|v| v.trim().trim_matches('"').to_string())
        .find(|v| v.len() == 40 && v.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| format!("golden: no V2_COMMIT: <40 hex> in {}", file.display()))
}

/// A detached worktree of one commit in a temporary folder, removed when dropped.
struct Worktree {
    root: PathBuf,
    path: PathBuf,
}

impl Worktree {
    fn add(root: &Path, commit: &str) -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!(
            "faustian-v2-{}-{}",
            &commit[..12],
            std::process::id()
        ));
        let out = Command::new("git")
            .current_dir(root)
            .args(["worktree", "add", "--quiet", "--detach"])
            .arg(&path)
            .arg(commit)
            .output()
            .map_err(|e| format!("golden: git worktree add: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "golden: git worktree add {commit}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(Self {
            root: root.to_path_buf(),
            path,
        })
    }
}

impl Drop for Worktree {
    fn drop(&mut self) {
        let _ = Command::new("git")
            .current_dir(&self.root)
            .args(["worktree", "remove", "--force"])
            .arg(&self.path)
            .output();
    }
}
