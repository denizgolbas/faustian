//! The top bar's crumb (the design's title bar, `design/app/shell.js` `titlebar`): the shown
//! chat's project, with its mark, and its branch. The hub thread reads them when a chat is
//! shown (`ToHub::Shown`): the chat's folder from `chats.list`, its project and branch from that
//! folder's git head.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The shown chat's project and branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The repository the chat's folder is in (a worktree the hub made says its repository's
    /// name), else the folder's own name; the home folder is "Ev klasörü".
    pub project: String,
    /// The branch its folder is on; none when it is no git folder or its head is detached.
    pub branch: Option<String>,
}

/// The crumb of a chat as `chats.list` gives it (its `folder`); none without a folder.
pub fn shown(row: &Value, home: Option<&Path>) -> Option<Shown> {
    let folder = row["folder"].as_str().filter(|f| !f.is_empty())?;
    let folder = Path::new(folder);
    let git = git_of(folder);
    let project = match git.as_ref().and_then(|g| g.repo.as_deref()) {
        Some(repo) => name_of(repo, home)?,
        None => name_of(folder, home)?,
    };
    Some(Shown {
        project,
        branch: git.and_then(|g| g.branch),
    })
}

/// A folder as the crumb names it: its last part; the home folder as the new agent dialog says
/// it.
fn name_of(folder: &Path, home: Option<&Path>) -> Option<String> {
    if home.is_some_and(|h| h == folder) {
        return Some(crate::lang::say("Ev klasörü", "Home folder").to_string());
    }
    folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
}

/// What a folder's `.git` says.
struct Git {
    /// The branch its head is on.
    branch: Option<String>,
    /// For a worktree (`.git` a file pointing into `<repo>/.git/worktrees/<name>`): the
    /// repository's folder.
    repo: Option<PathBuf>,
}

/// A folder's git head: in its `.git` folder, or where its `.git` file points (a worktree);
/// none when the folder has no `.git`.
fn git_of(folder: &Path) -> Option<Git> {
    let dot = folder.join(".git");
    let (git_dir, repo) = if dot.is_dir() {
        (dot, None)
    } else {
        let text = std::fs::read_to_string(&dot).ok()?;
        let to = PathBuf::from(text.trim().strip_prefix("gitdir:")?.trim());
        let to = if to.is_absolute() {
            to
        } else {
            folder.join(to)
        };
        // `<repo>/.git/worktrees/<name>`: the repository is above `.git`.
        let repo = to
            .parent()
            .filter(|p| p.file_name().is_some_and(|n| n == "worktrees"))
            .and_then(Path::parent)
            .filter(|p| p.file_name().is_some_and(|n| n == ".git"))
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        (to, repo)
    };
    let head = std::fs::read_to_string(git_dir.join("HEAD")).ok();
    let branch = head.as_deref().and_then(|h| {
        h.trim()
            .strip_prefix("ref: refs/heads/")
            .filter(|b| !b.is_empty())
            .map(str::to_string)
    });
    Some(Git { branch, repo })
}

/// The project's mark: its first letter, upper case.
pub fn mark(project: &str) -> String {
    project
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "·".into())
}

/// The project's colour, one of the design's agent colours (`--a1` … `--a8`), the same for the
/// same name.
pub fn color(project: &str) -> faustian_tokens::Rgba {
    let p = &faustian_tokens::DARK;
    let all = [p.a1, p.a2, p.a3, p.a4, p.a5, p.a6, p.a7, p.a8];
    let sum = project
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    all[sum as usize % all.len()]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn row(folder: &Path) -> Value {
        json!({"key": "hub:1", "folder": folder.display().to_string()})
    }

    /// A chat in a git folder says the folder's name and its branch; in a worktree of a
    /// repository, the repository's name and the worktree's branch; in a folder that is no
    /// repository, its name and no branch; in the home folder, "Ev klasörü"; a detached head has
    /// no branch; a chat with no folder has no crumb.
    #[test]
    fn the_crumb_is_the_chats_project_and_branch() {
        let d = tempfile::tempdir().unwrap();
        let repo = d.path().join("kumbara");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let want = |project: &str, branch: Option<&str>| Shown {
            project: project.into(),
            branch: branch.map(str::to_string),
        };
        assert_eq!(
            shown(&row(&repo), None),
            Some(want("kumbara", Some("main")))
        );

        let wt = d.path().join("wt-x");
        let wt_git = repo.join(".git/worktrees/wt-x");
        std::fs::create_dir_all(&wt_git).unwrap();
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt_git.join("HEAD"), "ref: refs/heads/feat/x\n").unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", wt_git.display())).unwrap();
        assert_eq!(
            shown(&row(&wt), None),
            Some(want("kumbara", Some("feat/x")))
        );

        let plain = d.path().join("notlar");
        std::fs::create_dir_all(&plain).unwrap();
        assert_eq!(shown(&row(&plain), None), Some(want("notlar", None)));
        assert_eq!(
            shown(&row(&plain), Some(&plain)),
            Some(want("Ev klasörü", None))
        );

        std::fs::write(repo.join(".git/HEAD"), "0123abcd\n").unwrap();
        assert_eq!(shown(&row(&repo), None), Some(want("kumbara", None)));
        assert_eq!(shown(&json!({"key": "hub:1"}), None), None);
    }

    #[test]
    fn a_projects_mark_and_colour_are_steady() {
        assert_eq!(mark("kumbara"), "K");
        assert_eq!(mark("ılık"), "I");
        assert_eq!(color("kumbara"), color("kumbara"));
    }
}
