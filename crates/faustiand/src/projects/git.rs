//! The git an item's start needs, as v2 does it (`extension/workitems/git.js`): the item's own
//! worktree at `<folder>/.faustian/worktrees/<id>` on its branch `faustian/<title>-<id>`, made
//! from a base branch when the branch is new, reused when it is there. v2 and v3 keep the same
//! worktree for an item, so either can go on with it. Git runs without the repository's hooks
//! ([`crate::worktree`]'s), never asks for a password, and speaks English.

use super::plain;
use std::path::{Path, PathBuf};
use std::process::Output;
use unicode_normalization::UnicodeNormalization as _;

fn run(cwd: &Path, args: &[&str]) -> std::io::Result<Output> {
    crate::worktree::git()
        .current_dir(cwd)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .output()
}

/// Git's answer, or why not (its last line of error).
fn ok(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let out = run(cwd, args).map_err(|e| format!("git {}: {e}", args[0]))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let said = if err.trim().is_empty() {
            String::from_utf8_lossy(&out.stdout).into_owned()
        } else {
            err.into_owned()
        };
        let last = said.trim().lines().last().unwrap_or("").to_string();
        return Err(format!("git {}: {last}", args[0]));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Whether `cwd` is in a git work tree.
pub fn is_repo(cwd: &Path) -> bool {
    run(cwd, &["rev-parse", "--is-inside-work-tree"])
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "true")
}

/// The branch checked out in `cwd` (none when HEAD is detached).
pub fn current_branch(cwd: &Path) -> String {
    run(cwd, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Whether `reference` names a commit in `cwd`'s repository.
pub fn ref_exists(cwd: &Path, reference: &str) -> bool {
    run(
        cwd,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{reference}^{{commit}}"),
        ],
    )
    .is_ok_and(|o| o.status.success())
}

/// "login-page" from "Login Page!": ASCII, Turkish letters folded, at most 30 characters.
pub fn slug(title: &str) -> String {
    let folded: String = title
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            c => c,
        })
        .collect::<String>()
        .nfkd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect();
    let mut out = String::new();
    for c in folded.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    let cut: String = trimmed.chars().take(30).collect();
    let cut = cut.trim_end_matches('-');
    if cut.is_empty() {
        "item".into()
    } else {
        cut.into()
    }
}

/// The branch an item gets: `faustian/<slug of its title>-<id>`.
pub fn branch_name(title: &str, id: &str) -> String {
    format!("faustian/{}-{id}", slug(title))
}

/// The item's worktree, made or found, and what was made for it ([`undo`] takes it away).
#[derive(Debug, PartialEq)]
pub struct Worktree {
    pub worktree: PathBuf,
    pub branch: String,
    /// The branch was there already (it is not made again).
    pub again: bool,
    /// `git worktree add` ran now.
    added: bool,
    /// The folders made for it (`.faustian`, `.faustian/worktrees`), and its `.gitignore`.
    folders: Vec<PathBuf>,
    ignore: Option<PathBuf>,
}

/// The item's worktree at `<home>/.faustian/worktrees/<id>` on `branch`, made from `base` when
/// the branch is new; one that is there (or the branch) is reused. `.faustian/worktrees` is kept
/// out of git, and it is not made through a link.
pub fn ensure_worktree(
    home: &Path,
    id: &str,
    branch: &str,
    base: &str,
) -> Result<Worktree, String> {
    let faustian = home.join(".faustian");
    let root = faustian.join("worktrees");
    for d in [&faustian, &root] {
        if std::fs::symlink_metadata(d).is_ok_and(|m| !m.is_dir()) {
            return Err(format!("{} is not a folder (a link?)", d.display()));
        }
    }
    let folders: Vec<PathBuf> = [&faustian, &root]
        .into_iter()
        .filter(|d| std::fs::symlink_metadata(d).is_err())
        .cloned()
        .collect();
    let mut made = Worktree {
        worktree: root.join(id),
        branch: branch.to_string(),
        again: true,
        added: false,
        folders,
        ignore: None,
    };
    let result = (|| {
        std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
        if !plain::is_dir(&root) {
            return Err(format!("{} is not a folder (a link?)", root.display()));
        }
        let ignore = root.join(".gitignore");
        if std::fs::symlink_metadata(&ignore).is_err() {
            std::fs::write(&ignore, "*\n").map_err(|e| format!("{}: {e}", ignore.display()))?;
            made.ignore = Some(ignore);
        }
        let list = ok(home, &["worktree", "list", "--porcelain"])?;
        // Git lists real paths, and the folder may be reached through a link (/var is
        // /private/var).
        let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let mine = real(&made.worktree);
        let there = list.split("\n\n").find_map(|block| {
            let path = block.lines().find_map(|l| l.strip_prefix("worktree "))?;
            (real(Path::new(path)) == mine).then(|| {
                block
                    .lines()
                    .find_map(|l| l.strip_prefix("branch refs/heads/"))
                    .unwrap_or("")
                    .to_string()
            })
        });
        if let Some(b) = &there
            && made.worktree.exists()
        {
            if !b.is_empty() {
                made.branch = b.clone();
            }
            return Ok(());
        }
        if there.is_some() {
            let _ = run(home, &["worktree", "prune"]);
        }
        let path = made.worktree.to_string_lossy().into_owned();
        if ref_exists(home, &format!("refs/heads/{branch}")) {
            ok(home, &["worktree", "add", &path, branch])?;
        } else {
            if !ref_exists(home, base) {
                return Err(format!("the base branch {base} does not exist"));
            }
            ok(home, &["worktree", "add", "-b", branch, &path, base])?;
            made.again = false;
        }
        made.added = true;
        Ok(())
    })();
    match result {
        Ok(()) => Ok(made),
        Err(e) => {
            undo(home, &made);
            Err(e)
        }
    }
}

/// Takes away what [`ensure_worktree`] made: the worktree it added, the branch it made, the
/// `.gitignore` and the folders it made (when empty). What was there before stays.
pub fn undo(home: &Path, w: &Worktree) {
    if w.added {
        let path = w.worktree.to_string_lossy().into_owned();
        let _ = ok(home, &["worktree", "remove", "--force", &path]);
        let _ = run(home, &["worktree", "prune"]);
    }
    if !w.again {
        let _ = ok(home, &["branch", "-D", &w.branch]);
    }
    if let Some(f) = &w.ignore {
        let _ = std::fs::remove_file(f);
    }
    for d in w.folders.iter().rev() {
        let _ = std::fs::remove_dir(d);
    }
}

/// One file a branch changed (`git diff --name-status`): its status letter, its path, and the
/// path it came from when it was renamed or copied.
#[derive(Debug, PartialEq)]
pub struct Change {
    pub status: String,
    pub path: String,
    pub from: Option<String>,
}

/// The files `branch` changed since it left `base` (v2's `changedFiles`); `None` when git cannot
/// say (no repository, no such branch).
pub fn changed_files(home: &Path, base: &str, branch: &str) -> Option<Vec<Change>> {
    let out = ok(
        home,
        &["diff", "--name-status", "-M", &format!("{base}...{branch}")],
    )
    .ok()?;
    Some(
        out.split('\n')
            .filter(|l| !l.is_empty())
            .map(|line| {
                let parts: Vec<&str> = line.split('\t').collect();
                let status: String = parts[0].chars().take(1).collect();
                let at = |i: usize| parts.get(i).copied().unwrap_or_default().to_string();
                if status == "R" || status == "C" {
                    Change {
                        status,
                        path: at(2),
                        from: Some(at(1)),
                    }
                } else {
                    Change {
                        status,
                        path: at(1),
                        from: None,
                    }
                }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.faustian/worktrees` that is a link is not followed: no worktree is made, and
    /// nothing is written where it points.
    #[cfg(unix)]
    #[test]
    fn a_worktrees_folder_that_is_a_link_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (home, out) = (dir.path().join("repo"), dir.path().join("outside"));
        std::fs::create_dir_all(home.join(".faustian")).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        assert!(run(&home, &["init", "-q"]).unwrap().status.success());
        std::os::unix::fs::symlink(&out, home.join(".faustian/worktrees")).unwrap();
        let e = ensure_worktree(&home, "a1b2c3", "faustian/x-a1b2c3", "main").unwrap_err();
        assert!(e.contains("not a folder"), "{e}");
        assert_eq!(
            std::fs::read_dir(&out).unwrap().count(),
            0,
            "nothing elsewhere"
        );
    }

    /// A branch's changes as v2 reads them: the status letter, a rename's new path and its old;
    /// no answer where git has none.
    #[test]
    fn a_branchs_changes_are_read_as_v2_reads_them() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("repo");
        std::fs::create_dir_all(&home).unwrap();
        let git = |args: &[&str]| {
            let o = run(&home, args).unwrap();
            assert!(o.status.success(), "{args:?}: {o:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "user.email", "test@example.invalid"]);
        git(&["config", "user.name", "Test"]);
        std::fs::write(
            home.join("old.txt"),
            "a long enough line to be found renamed\n",
        )
        .unwrap();
        std::fs::write(home.join("keep.txt"), "one\n").unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "first"]);
        git(&["switch", "-q", "-c", "work"]);
        git(&["mv", "old.txt", "new.txt"]);
        std::fs::write(home.join("keep.txt"), "two\n").unwrap();
        std::fs::write(home.join("ğ.txt"), "new\n").unwrap();
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "second"]);
        let got = changed_files(&home, "main", "work").unwrap();
        let said: Vec<(String, String, Option<String>)> = got
            .into_iter()
            .map(|c| (c.status, c.path, c.from))
            .collect();
        let row = |s: &str, p: &str, f: Option<&str>| (s.into(), p.into(), f.map(String::from));
        assert!(said.contains(&row("M", "keep.txt", None)), "{said:?}");
        assert!(
            said.contains(&row("R", "new.txt", Some("old.txt"))),
            "{said:?}"
        );
        assert_eq!(said.len(), 3, "{said:?}");
        assert_eq!(changed_files(&home, "main", "nothing"), None);
    }

    /// v2's `slug` gives these (its own tests' cases and Turkish titles).
    #[test]
    fn a_branch_is_named_as_v2_names_it() {
        for (title, want) in [
            ("Login Page!", "login-page"),
            ("Çalışma alanı: İğne", "calisma-alani-igne"),
            ("Café crème", "cafe-creme"),
            ("  --  ", "item"),
            ("", "item"),
            (
                "A very long title that goes on and on beyond thirty",
                "a-very-long-title-that-goes-on",
            ),
            ("Hub: projects service", "hub-projects-service"),
        ] {
            assert_eq!(slug(title), want, "{title:?}");
        }
        assert_eq!(
            branch_name("Write the status", "m0n1p2"),
            "faustian/write-the-status-m0n1p2"
        );
    }
}
