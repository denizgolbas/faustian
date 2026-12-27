//! The folders the new agent dialog offers (`places.list`, v2's `places`): the folders chats
//! worked in, the most recently used first, then git repositories found one or two levels under
//! the usual code folders of the user's home. Each says its git branch and how many open chats
//! work in it.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The code folders under the home looked through for repositories (as v2).
const ROOTS: [&str; 9] = [
    "Projects",
    "projects",
    "Code",
    "code",
    "src",
    "dev",
    "Developer",
    "workspace",
    "repos",
];

/// A folder as `places.list` gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub path: String,
    /// When a chat last worked in it (ms since the epoch); 0 for a found repository.
    pub last_used: u64,
}

/// The branch checked out in `dir`'s git repository (a worktree's too): "" when it is detached,
/// `None` when `dir` is not a repository's top folder.
pub fn branch_of(dir: &Path) -> Option<String> {
    head_branch(&git_dir(dir)?)
}

/// The git folder of the repository whose top folder is `dir`: its `.git` folder, or the one its
/// `.git` file names (a worktree's, a submodule's).
fn git_dir(dir: &Path) -> Option<PathBuf> {
    let git = dir.join(".git");
    if git.is_file() {
        let text = std::fs::read_to_string(&git).ok()?;
        let to = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
        return Some(tidy(&dir.join(to)));
    }
    git.is_dir().then_some(git)
}

/// The branch `git`'s HEAD names: "" when it is detached.
fn head_branch(git: &Path) -> Option<String> {
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    Some(
        head.lines()
            .find_map(|l| l.strip_prefix("ref: refs/heads/"))
            .map(|b| cut(b.trim(), 80))
            .unwrap_or_default(),
    )
}

/// `p` with its `.` and `..` parts taken away, as written (no link followed).
fn tidy(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `p` as the same folder is said whichever way it was reached: its real path (git writes a
/// worktree's link to its repository so: `/private/tmp` for `/tmp` on a Mac, the long name for
/// a short 8.3 one on Windows), on Windows without the `\\?\` it is read with; tidied when it
/// cannot be read.
pub fn real(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).map_or_else(|_| tidy(p), plain)
}

/// A path as read on Windows (`\\?\C:\…`, `\\?\UNC\host\…`) as it is said elsewhere
/// (`C:\…`, `\\host\…`), as git and other programs take it; elsewhere as it is.
pub fn plain(p: PathBuf) -> PathBuf {
    if cfg!(windows)
        && let Some(s) = unverbatim(&p.to_string_lossy())
    {
        return PathBuf::from(s);
    }
    p
}

/// A Windows path written with the `\\?\` it is read with, without it (`\\?\C:\a` is
/// `C:\a`, `\\?\UNC\host\x` is `\\host\x`); none when it has none.
fn unverbatim(s: &str) -> Option<String> {
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return Some(format!(r"\\{rest}"));
    }
    s.strip_prefix(r"\\?\").map(String::from)
}

/// The project a chat's folder is in, as `chats.list` says it (`project`): the git repository
/// it is in, the main one for a worktree (so a chat in a worktree the hub made is with the
/// others of its repository), else the folder itself; `branch`: the one checked out where the
/// chat works (none when detached or not in a repository). Read from files, no git run.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub path: String,
    pub name: String,
    pub branch: Option<String>,
    /// It is the user's home folder (v2 named no project then).
    pub home: bool,
}

impl Project {
    pub fn of(folder: &str) -> Option<Project> {
        Project::of_with(folder, home().as_deref())
    }

    /// [`Project::of`] with `home` as the user's home folder.
    pub fn of_with(folder: &str, home: Option<&Path>) -> Option<Project> {
        if folder.is_empty() {
            return None;
        }
        let folder = Path::new(folder);
        let named = |path: &Path, branch: Option<String>| {
            let path = real(path);
            let at_home = home.is_some_and(|h| real(h) == path);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned());
            Project {
                path: path.to_string_lossy().into_owned(),
                name: cut(&name, 40),
                branch: branch.filter(|b| !b.is_empty()),
                home: at_home,
            }
        };
        // Its repository's top folder: the nearest folder up with a `.git` (at most 40 up).
        let Some((top, git)) = folder
            .ancestors()
            .take(40)
            .find_map(|d| Some((d, git_dir(d)?)))
        else {
            return Some(named(folder, None));
        };
        let branch = head_branch(&git);
        // A worktree's git folder names the repository's own (`commondir`): the project is the
        // folder that holds that one.
        let main = std::fs::read_to_string(git.join("commondir"))
            .ok()
            .map(|c| tidy(&git.join(c.trim())))
            .filter(|common| common.file_name().is_some_and(|n| n == ".git"))
            .and_then(|common| common.parent().map(Path::to_path_buf));
        Some(named(main.as_deref().unwrap_or(top), branch))
    }

    /// Its fields in a `chats.list` row: `project` (its name, as v2 said it: "" for the home
    /// folder), `projectPath`, and `branch` when there is one.
    pub fn fields(&self, row: &mut Value) {
        row["project"] = json!(if self.home { "" } else { self.name.as_str() });
        row["projectPath"] = json!(self.path);
        if let Some(b) = &self.branch {
            row["branch"] = json!(b);
        }
    }
}

/// The user's home folder, as the hub was started with it.
pub fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// Git repositories one or two levels under `home`'s code folders, sorted. Worktrees (where
/// `.git` is a file) are left out so the list stays short, and hidden folders are not looked in.
pub fn discover(home: &Path) -> Vec<PathBuf> {
    let is_repo = |d: &Path| d.join(".git").is_dir();
    let children = |d: &Path| -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(d) else {
            return Vec::new();
        };
        rd.filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| e.path())
            .collect()
    };
    // On a case-insensitive disk "Projects" and "projects" are one folder: the real path says
    // so. The folder is kept as the home names it, so the home still starts its path.
    let mut real = BTreeSet::new();
    let roots: Vec<PathBuf> = ROOTS
        .iter()
        .map(|r| home.join(r))
        .filter(|r| std::fs::canonicalize(r).is_ok_and(|c| real.insert(c)))
        .collect();
    let mut found = BTreeSet::new();
    for root in roots {
        for dir in children(&root) {
            if is_repo(&dir) {
                found.insert(dir);
            } else {
                found.extend(children(&dir).into_iter().filter(|d| is_repo(d)));
            }
        }
    }
    found.into_iter().collect()
}

/// The places to offer, at most `limit`: `used` (folder, last used) that still exist, the most
/// recent first, then `found` ones not among them.
pub fn offer(used: &[(String, u64)], found: &[PathBuf], limit: usize) -> Vec<Place> {
    let mut used: Vec<&(String, u64)> =
        used.iter().filter(|(p, _)| Path::new(p).is_dir()).collect();
    used.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let found = found.iter().map(|p| (p.to_string_lossy().into_owned(), 0));
    for (path, last_used) in used.into_iter().cloned().chain(found) {
        if out.len() == limit {
            break;
        }
        if seen.insert(path.clone()) {
            out.push(Place { path, last_used });
        }
    }
    out
}

/// One place as a row: its path, its last name (at most 40 characters), the path shown (the home
/// said as `~`, its last 80 characters), its branch (absent: not a repository), its open chats.
pub fn row(place: &Place, home: Option<&Path>, agents: usize) -> Value {
    let path = Path::new(&place.path);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| place.path.clone());
    let shown = home
        .and_then(|h| path.strip_prefix(h).ok())
        .map(|rest| {
            if rest.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~{}{}", std::path::MAIN_SEPARATOR, rest.to_string_lossy())
            }
        })
        .unwrap_or_else(|| place.path.clone());
    let mut r = json!({
        "path": place.path,
        "name": cut(&name, 40),
        "shown": last_chars(&shown, 80),
        "agents": agents,
        "lastUsed": place.last_used,
    });
    if let Some(branch) = branch_of(path) {
        r["branch"] = json!(branch);
    }
    r
}

fn cut(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn last_chars(s: &str, max: usize) -> String {
    let n = s.chars().count();
    s.chars().skip(n.saturating_sub(max)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(dir: &Path, branch: &str) {
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    }

    #[test]
    fn a_folder_says_its_branch_a_worktree_too() {
        let t = tempfile::tempdir().unwrap();
        let main = t.path().join("app");
        repo(&main, "main");
        assert_eq!(branch_of(&main).as_deref(), Some("main"));
        // A worktree: `.git` is a file naming its git folder.
        let wt = t.path().join("wt");
        let gitdir = main.join(".git/worktrees/wt");
        std::fs::create_dir_all(&gitdir).unwrap();
        std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/item/x\n").unwrap();
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();
        assert_eq!(branch_of(&wt).as_deref(), Some("item/x"));
        // Detached: a commit, no branch.
        std::fs::write(main.join(".git/HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(branch_of(&main).as_deref(), Some(""));
        assert_eq!(branch_of(t.path()), None, "not a repository");
    }

    #[test]
    fn a_chats_project_is_its_repository_the_main_one_for_a_worktree() {
        let t = tempfile::tempdir().unwrap();
        let base = real(t.path());
        let main = base.join("app");
        repo(&main, "main");
        std::fs::create_dir_all(main.join("src/ui")).unwrap();
        let at = |f: &Path| Project::of_with(&f.to_string_lossy(), None).unwrap();
        let p = at(&main.join("src/ui"));
        assert_eq!(
            (p.path.as_str(), p.name.as_str(), p.branch.as_deref()),
            (main.to_string_lossy().as_ref(), "app", Some("main")),
            "a folder in it"
        );
        let mut row = json!({});
        p.fields(&mut row);
        assert_eq!(
            row,
            json!({"project": "app", "projectPath": main.to_string_lossy(), "branch": "main"})
        );
        let mut row = json!({});
        Project::of_with(&main.to_string_lossy(), Some(&main))
            .unwrap()
            .fields(&mut row);
        assert_eq!(row["project"], "", "the home folder, as v2 said it");
        // A worktree elsewhere (as the hub makes them), its git folder saying the main one with
        // a relative `commondir`: the main repository, the worktree's own branch.
        let wt = base.join("root/worktrees/app-3");
        let gitdir = main.join(".git/worktrees/app-3");
        std::fs::create_dir_all(&gitdir).unwrap();
        std::fs::write(gitdir.join("HEAD"), "ref: refs/heads/faustian/app-3\n").unwrap();
        std::fs::write(gitdir.join("commondir"), "../..\n").unwrap();
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();
        let p = at(&wt);
        assert_eq!(
            (p.path.as_str(), p.name.as_str(), p.branch.as_deref()),
            (
                main.to_string_lossy().as_ref(),
                "app",
                Some("faustian/app-3")
            )
        );
        // Detached: no branch.
        std::fs::write(main.join(".git/HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(at(&main).branch, None);
        let mut row = json!({});
        at(&main).fields(&mut row);
        assert!(row.get("branch").is_none(), "{row}");
        // Not in a repository: the folder itself.
        let plain = base.join("notes");
        std::fs::create_dir_all(&plain).unwrap();
        let p = at(&plain);
        assert_eq!(
            (p.path.as_str(), p.name.as_str(), p.branch),
            (plain.to_string_lossy().as_ref(), "notes", None)
        );
        assert_eq!(Project::of_with("", None), None, "no folder");
    }

    /// The prefix comes off on every system's test run (it is taken off on Windows only).
    #[test]
    fn a_windows_path_loses_the_prefix_it_is_read_with() {
        assert_eq!(unverbatim(r"\\?\C:\a\b").as_deref(), Some(r"C:\a\b"));
        assert_eq!(
            unverbatim(r"\\?\UNC\host\share\x").as_deref(),
            Some(r"\\host\share\x")
        );
        assert_eq!(unverbatim(r"C:\a\b"), None);
        assert_eq!(unverbatim("/a/b"), None);
    }

    #[test]
    fn a_real_path_is_said_without_windows_prefix() {
        let t = tempfile::tempdir().unwrap();
        let r = real(t.path()).to_string_lossy().into_owned();
        assert!(!r.starts_with(r"\\?\"), "{r}");
        assert!(Path::new(&r).is_dir(), "{r}");
        if cfg!(windows) {
            assert_eq!(
                plain(PathBuf::from(r"\\?\C:\a\b")),
                PathBuf::from(r"C:\a\b")
            );
            assert_eq!(
                plain(PathBuf::from(r"\\?\UNC\host\share\x")),
                PathBuf::from(r"\\host\share\x")
            );
        } else {
            assert_eq!(plain(PathBuf::from("/a/b")), PathBuf::from("/a/b"));
        }
        assert_eq!(
            real(Path::new("/no/such/./x/../y")),
            tidy(Path::new("/no/such/y"))
        );
    }

    #[test]
    fn repositories_are_found_under_the_code_folders_only() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        repo(&home.join("Projects/one"), "main");
        repo(&home.join("Projects/group/two"), "dev");
        repo(&home.join("Projects/a/b/three"), "main"); // too deep
        repo(&home.join("Projects/.hidden"), "main");
        repo(&home.join("Documents/four"), "main"); // not a code folder
        std::fs::create_dir_all(home.join("Projects/wt")).unwrap();
        std::fs::write(home.join("Projects/wt/.git"), "gitdir: /x\n").unwrap();
        let found: Vec<String> = discover(home)
            .iter()
            .map(|p| {
                p.strip_prefix(home)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(found, ["Projects/group/two", "Projects/one"]);
    }

    #[test]
    fn used_folders_come_first_newest_first_then_found_ones() {
        let t = tempfile::tempdir().unwrap();
        let (a, b, c) = (t.path().join("a"), t.path().join("b"), t.path().join("c"));
        for d in [&a, &b, &c] {
            std::fs::create_dir_all(d).unwrap();
        }
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let used = [(s(&a), 10), (s(&b), 30), (s(&t.path().join("gone")), 99)];
        let found = [c.clone(), a.clone()];
        let got = offer(&used, &found, 10);
        let paths: Vec<&str> = got.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(paths, [s(&b), s(&a), s(&c)]);
        assert_eq!(got[2].last_used, 0);
        assert_eq!(offer(&used, &found, 1).len(), 1);
    }

    #[test]
    fn a_row_says_the_home_as_a_tilde_and_cuts_long_names() {
        let t = tempfile::tempdir().unwrap();
        let long = "n".repeat(60);
        let dir = t.path().join("Projects").join(&long);
        std::fs::create_dir_all(&dir).unwrap();
        let place = Place {
            path: dir.to_string_lossy().into_owned(),
            last_used: 5,
        };
        let r = row(&place, Some(t.path()), 2);
        assert_eq!(r["name"], "n".repeat(40));
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(r["shown"], format!("~{sep}Projects{sep}{long}"));
        assert!(r.get("branch").is_none(), "not a repository");
        assert_eq!(r["agents"], 2);
        assert_eq!(r["lastUsed"], 5);
        let r = row(&place, None, 0);
        assert_eq!(r["shown"].as_str().unwrap().chars().count(), 80);
    }
}
