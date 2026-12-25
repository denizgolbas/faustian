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
    let mut git = dir.join(".git");
    if git.is_file() {
        let text = std::fs::read_to_string(&git).ok()?;
        let to = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
        git = dir.join(to);
    }
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    Some(
        head.lines()
            .find_map(|l| l.strip_prefix("ref: refs/heads/"))
            .map(|b| cut(b.trim(), 80))
            .unwrap_or_default(),
    )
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
