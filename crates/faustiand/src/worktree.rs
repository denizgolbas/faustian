//! A new git worktree for a chat (`agent.start` with `worktree: true`, the new agent dialog's
//! "Çalışma yeri: Yeni worktree"): the hub picks its place and its names. It is made under the
//! hub's data root (`<root>/worktrees/<repo>-<n>`), on a new branch `faustian/<repo>-<n>` from
//! the repository's HEAD; the user's repository gets nothing but what git keeps for any
//! worktree (the branch, and its entry under `.git/worktrees`). Its hooks do not run.

use crate::chats::Notice;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A worktree made for a chat: the folder its agent works in (the same place in the tree as the
/// folder asked for), and its branch.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub folder: PathBuf,
    pub branch: String,
}

/// The hooks folder git is pointed at: none, so the repository's hooks do not run.
const NO_HOOKS: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

fn git() -> Command {
    let mut c = Command::new(faustian_agent::which("git").unwrap_or_else(|| "git".into()));
    c.arg("-c").arg(format!("core.hooksPath={NO_HOOKS}"));
    c
}

/// A name part git and every file system take: letters, digits, `.`, `_` and `-`.
fn name_part(s: &str) -> String {
    let n: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let n = n.trim_matches(|c| c == '.' || c == '-').to_string();
    if n.is_empty() { "repo".into() } else { n }
}

/// A new worktree of the repository `folder` is in, for chat number `n`, under `root`. Refused
/// with a notice (code and args, as `check_folder`'s): not in a git repository
/// (`worktree_no_repo {folder}`), or git missing or failing (`worktree_failed {folder, error}`).
pub fn make(folder: &Path, root: &Path, n: u64) -> Result<Made, Notice> {
    let shown = folder.display().to_string();
    let failed = |error: String| {
        Notice::new(
            "worktree_failed",
            json!({"folder": shown, "error": error}),
            format!("A new worktree of \"{shown}\" could not be made: {error}"),
        )
    };
    let out = git()
        .arg("-C")
        .arg(folder)
        .args(["rev-parse", "--show-toplevel", "--show-prefix"])
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => failed("git was not found".into()),
            _ => failed(e.to_string()),
        })?;
    if !out.status.success() {
        return Err(Notice::new(
            "worktree_no_repo",
            json!({"folder": shown}),
            format!(
                "The folder \"{shown}\" is not in a git repository, so no worktree can be made of it. Pick the main folder, or a folder in a repository."
            ),
        ));
    }
    let said = String::from_utf8_lossy(&out.stdout);
    let mut lines = said.lines();
    let top = PathBuf::from(lines.next().unwrap_or_default());
    let prefix = lines
        .next()
        .unwrap_or_default()
        .trim_end_matches('/')
        .to_string();
    let repo = name_part(&top.file_name().unwrap_or_default().to_string_lossy());
    let under = root.join("worktrees");
    std::fs::create_dir_all(&under).map_err(|e| failed(e.to_string()))?;
    let (place, branch) = (1..)
        .map(|i| {
            let name = match i {
                1 => format!("{repo}-{n}"),
                _ => format!("{repo}-{n}-{i}"),
            };
            (under.join(&name), format!("faustian/{name}"))
        })
        .find(|(place, branch)| !place.exists() && !branch_exists(&top, branch))
        .expect("a free name");
    let out = git()
        .arg("-C")
        .arg(&top)
        .args(["worktree", "add", "-b", &branch])
        .arg(&place)
        .arg("HEAD")
        .output()
        .map_err(|e| failed(e.to_string()))?;
    if !out.status.success() {
        let error = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(failed(if error.is_empty() {
            format!("git worktree add ended with {}", out.status)
        } else {
            error
        }));
    }
    let inner = place.join(&prefix);
    Ok(Made {
        folder: if !prefix.is_empty() && inner.is_dir() {
            inner
        } else {
            place
        },
        branch,
    })
}

fn branch_exists(top: &Path, branch: &str) -> bool {
    git()
        .arg("-C")
        .arg(top)
        .args(["show-ref", "--verify", "--quiet"])
        .arg(format!("refs/heads/{branch}"))
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_part_keeps_what_git_and_file_systems_take() {
        assert_eq!(name_part("my app"), "my-app");
        assert_eq!(name_part("faustian-v3"), "faustian-v3");
        assert_eq!(name_part(".hidden"), "hidden");
        assert_eq!(name_part("ğ"), "repo");
    }
}
