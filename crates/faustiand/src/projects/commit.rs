//! Committing a project's files (dvvkc0): `project.commit {project}`, as v2's `commit` does it
//! (`extension/workitems/service.js`), the user's only. Only `.faustian/project/` goes in, with
//! a message saying what changed ("Login page: accepted; 2 items added"); Faustian never commits
//! by itself and never pushes. The answer is v2's, `{committed, message}`: nothing changed is
//! `committed: false`, not an empty commit.
//!
//! The user's other changes stay as they were: staged ones stay staged, others stay unstaged,
//! as git's `commit --only -- <the project's folder>` leaves them; when git does not commit, the
//! index is put back as it was before. Git runs as the user runs it, hooks and all, and what
//! stops it is said in plain words with a code, never as git's own text alone:
//! `project_commit_personal` (a personal project is not in the repository),
//! `project_commit_no_repo` (its folder is not in a git repository), `project_commit_identity`
//! (git does not know who commits), `project_commit_refused {said}` (a hook or git itself
//! refused; `said` is git's last line, for the page to show beside its own words).

use super::model::{self, Entry};
use super::write::{self, bad_coded};
use super::{Project, Projects, folders_of};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The ops this module answers.
pub const OPS: [&str; 1] = ["project.commit"];

/// The longest first line of the message, as v2 cuts it.
const SUBJECT_MAX: usize = 72;

/// Git as the user runs it: their hooks, their config; it never asks for a password and speaks
/// English, so what it says can be told apart.
fn git(cwd: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new(faustian_agent::which("git").unwrap_or_else(|| "git".into()))
        .current_dir(cwd)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
}

fn said(out: &Output) -> String {
    let err = String::from_utf8_lossy(&out.stderr);
    let text = if err.trim().is_empty() {
        String::from_utf8_lossy(&out.stdout).into_owned()
    } else {
        err.into_owned()
    };
    text.trim()
        .lines()
        .rfind(|l| !l.trim().is_empty())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect()
}

/// What git said when it did not commit, as one of this module's refusals.
fn refusal(p: &Project, out: &Output) -> HubError {
    let all = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let who = [
        "Please tell me who you are",
        "Author identity unknown",
        "Committer identity unknown",
        "empty ident name",
        "unable to auto-detect email address",
    ];
    if who.iter().any(|w| all.contains(w)) {
        return bad_coded(
            "project_commit_identity",
            json!({"project": p.id}),
            "git does not know who commits here: set your name and e-mail (git config user.name \
             and user.email) and commit again; nothing was committed",
        );
    }
    bad_coded(
        "project_commit_refused",
        json!({"project": p.id, "said": said(out)}),
        "git did not commit the project's files: a hook of the repository or git itself \
         stopped it; nothing was committed",
    )
}

fn failed(what: &str, e: std::io::Error) -> HubError {
    write::failed(format!("git could not be run to {what}: {e}"))
}

/// One line of `git status --porcelain=v1 -z`: its two letters and its path from the
/// repository's top.
struct Change {
    code: String,
    path: String,
}

fn status(folder: &Path, rel: &str) -> Result<Vec<Change>, HubError> {
    let out = git(
        folder,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--",
            rel,
        ],
    )
    .map_err(|e| failed("read the changes", e))?;
    if !out.status.success() {
        return Err(write::failed(format!(
            "git could not read the project's changes: {}",
            said(&out)
        )));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts = text.split('\0');
    let mut changes = Vec::new();
    while let Some(entry) = parts.next() {
        if entry.len() < 4 {
            continue;
        }
        let code = entry[..2].to_string();
        // A rename or copy gives its old path next.
        if code.starts_with(['R', 'C']) {
            parts.next();
        }
        changes.push(Change {
            code,
            path: entry[3..].to_string(),
        });
    }
    Ok(changes)
}

/// v2's message: a first line of at most 72 characters naming what changed, then which
/// project's items they are, then each change when there are more than one.
fn message(p: &Project, folder: &Path, changes: &[Change]) -> String {
    let mut parts = Vec::new();
    let (mut added, mut removed) = (0, 0);
    for c in changes {
        let Some(id) = c
            .path
            .strip_suffix(".md")
            .and_then(|s| s.rsplit_once("items/"))
            .map(|(_, id)| id)
            .filter(|id| {
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
            })
        else {
            continue;
        };
        if c.code.contains('?') || c.code.contains('A') {
            added += 1;
            continue;
        }
        if c.code.contains('D') {
            removed += 1;
            continue;
        }
        let Some(now) = p.items.get(id).and_then(Entry::item) else {
            continue;
        };
        let before = git(folder, &["show", &format!("HEAD:{}", c.path)])
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                let text = String::from_utf8_lossy(&o.stdout);
                model::read_item(&text, id, "", "")
                    .item()
                    .map(|i| i.status.clone())
            })
            .filter(|s| !s.is_empty());
        parts.push(match before {
            Some(b) if b != now.status => format!("{}: {}", now.title, now.status),
            _ => format!("{}: edited", now.title),
        });
    }
    let count = |n: usize, what: &str| match n {
        1 => format!("1 item {what}"),
        n => format!("{n} items {what}"),
    };
    if added > 0 {
        parts.push(count(added, "added"));
    }
    if removed > 0 {
        parts.push(count(removed, "removed"));
    }
    let head = if parts.is_empty() {
        "Project changes".to_string()
    } else {
        parts.join("; ")
    };
    let head = if head.chars().count() > SUBJECT_MAX {
        format!(
            "{}...",
            head.chars().take(SUBJECT_MAX - 3).collect::<String>()
        )
    } else {
        head
    };
    let title = p.title();
    let mut text = format!("{head}\n\nWork items of \"{title}\", committed from Faustian.");
    if parts.len() > 1 {
        text.push_str("\n\n");
        text.push_str(
            &parts
                .iter()
                .map(|x| format!("- {x}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    text
}

/// The index file of `folder`'s repository, as git names it.
fn index_file(folder: &Path) -> Option<PathBuf> {
    let out = git(folder, &["rev-parse", "--git-path", "index"]).ok()?;
    if !out.status.success() {
        return None;
    }
    let p = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    Some(if p.is_absolute() { p } else { folder.join(p) })
}

/// The index as it was, put back when git did not commit.
struct Kept {
    file: Option<PathBuf>,
    bytes: Option<Vec<u8>>,
}

impl Kept {
    fn of(folder: &Path) -> Kept {
        let file = index_file(folder);
        let bytes = file.as_deref().and_then(|f| std::fs::read(f).ok());
        Kept { file, bytes }
    }

    fn put_back(&self) {
        let Some(file) = &self.file else { return };
        match &self.bytes {
            Some(b) => {
                let _ = std::fs::write(file, b);
            }
            None => {
                let _ = std::fs::remove_file(file);
            }
        }
    }
}

/// `project.commit`: project `project`'s files committed, the answer `{committed, message}`.
pub fn call(home: Option<&Path>, args: &Map<String, Value>) -> Result<Value, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let all = Projects::discover(home, &folders_of(args));
    let p = all.project_of(args.get("project").and_then(Value::as_str))?;
    if p.personal {
        return Err(bad_coded(
            "project_commit_personal",
            json!({"project": p.id}),
            "a personal project is kept outside the repository; there is nothing to commit",
        ));
    }
    if !super::git::is_repo(&p.folder) {
        return Err(bad_coded(
            "project_commit_no_repo",
            json!({"project": p.id}),
            format!(
                "the folder of project {} is not in a git repository; nothing was committed",
                p.id
            ),
        ));
    }
    let rel_path = p.dir.strip_prefix(&p.folder).unwrap_or(Path::new("."));
    let rel = match rel_path.to_string_lossy().replace('\\', "/") {
        r if r.is_empty() => ".".to_string(),
        r => r,
    };
    let changes = status(&p.folder, &rel)?;
    if changes.is_empty() {
        return Ok(json!({"committed": false, "message": ""}));
    }
    let text = message(p, &p.folder, &changes);
    let kept = Kept::of(&p.folder);
    let undo = |e: HubError| {
        kept.put_back();
        e
    };
    let add = git(&p.folder, &["add", "-A", "--", &rel]).map_err(|e| undo(failed("add", e)))?;
    if !add.status.success() {
        return Err(undo(refusal(p, &add)));
    }
    let staged = git(&p.folder, &["diff", "--cached", "--quiet", "--", &rel])
        .map_err(|e| undo(failed("compare", e)))?;
    if staged.status.success() {
        kept.put_back();
        return Ok(json!({"committed": false, "message": ""}));
    }
    let commit = git(
        &p.folder,
        &["commit", "-q", "-m", &text, "--only", "--", &rel],
    )
    .map_err(|e| undo(failed("commit", e)))?;
    if !commit.status.success() {
        return Err(undo(refusal(p, &commit)));
    }
    Ok(json!({"committed": true, "message": text}))
}
