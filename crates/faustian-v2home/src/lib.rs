//! The inventory of a Faustian 2 home (`migrate/v2-files.toml`) and a generator that builds a
//! "v2-shaped home" from `migrate/v2-fixtures/` (MIG-0.1).
//!
//! - [`Inventory`] reads the TOML: one [`Row`] per table row of plan/08-platforms-release-deep.md
//!   §2.3-2.5, plus the rows the guard release and v3 add.
//! - [`generate`] copies the fixture tree into a directory, then applies what a git checkout cannot
//!   hold (links, modes, the repository's `.git`), and returns every path it created.
//! - [`Inventory::row_for`] / [`Inventory::orphans`] say which row a created file belongs to; a file
//!   with no row is an orphan, and the crate's test fails on one.

use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub mod glob;
pub mod plan;

/// What a path pattern is relative to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// `~/.faustian`
    Data,
    /// The user's home.
    Home,
    /// The root of a git repository.
    Repo,
    /// The editor's user-data folder "Faustian".
    Vscode,
}

/// The editor's user-data folder, by operating system, relative to the home.
pub const VSCODE_DIRS: [&str; 3] = [
    "Library/Application Support/Faustian",
    ".config/Faustian",
    "AppData/Roaming/Faustian",
];

/// One row of `v2-files.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub id: String,
    pub section: String,
    pub plan_line: Option<u32>,
    pub plan_cell: Option<String>,
    pub paths: Vec<String>,
    #[serde(default, rename = "except")]
    pub except: Vec<String>,
    pub format: String,
    pub strict: bool,
    pub sidecar: Option<String>,
    pub writers: Vec<String>,
    pub preview: String,
    pub p4: String,
    pub keys: Option<Vec<String>>,
    pub no_fixture: Option<String>,
    pub note: Option<String>,
}

/// The files the generator adds beside the fixture tree: links and modes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixtures {
    /// Files that are not Faustian's (a repository to hold the in-repo files).
    pub scaffold: Vec<String>,
    #[serde(default)]
    pub symlink: Vec<Link>,
    #[serde(default)]
    pub mode: Vec<Mode>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub path: String,
    pub target: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    pub path: String,
    pub mode: u32,
}

/// Every row of the inventory.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    pub file: Vec<Row>,
}

/// The values the TOML may use, checked by [`Inventory::problems`].
pub const FORMATS: &[&str] = &[
    "binary",
    "dir",
    "ini",
    "json",
    "json-array",
    "jsonc",
    "jsonl",
    "keychain",
    "marker",
    "md-frontmatter",
    "os",
    "phone",
    "plist",
    "registry",
    "secret",
    "setting",
    "socket",
    "sqlite",
    "sqlite-key",
    "symlink",
    "temp",
    "text",
    "vscode-runtime",
    "xml",
    "zip",
];
pub const PREVIEW_ACTIONS: &[&str] = &[
    "convert",
    "copy",
    "drop",
    "generate",
    "merge",
    "move",
    "new",
    "none",
    "read",
    "read-once",
    "rebuild",
    "reference",
    "skip",
    "undecided",
];
pub const P4_ACTIONS: &[&str] = &[
    "adopt",
    "convert",
    "create",
    "drop",
    "keychain",
    "new",
    "none",
    "read",
    "rebuild",
    "reference",
    "rewrite",
    "rotate",
    "take-over",
    "undecided",
];
/// Sections of the plan whose table rows must each have a row here.
pub const PLAN_SECTIONS: &[&str] = &["2.3", "2.4", "2.5"];

impl Inventory {
    pub fn parse(text: &str) -> Result<Inventory, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn read(root: &Path) -> Result<Inventory, String> {
        let file = root.join("migrate/v2-files.toml");
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        Inventory::parse(&text)
    }

    /// Everything wrong with the inventory itself (not with a home): empty when it is sound.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut ids = BTreeSet::new();
        for r in &self.file {
            if !ids.insert(r.id.as_str()) {
                out.push(format!("{}: the id is used twice", r.id));
            }
            if !FORMATS.contains(&r.format.as_str()) {
                out.push(format!("{}: unknown format {:?}", r.id, r.format));
            }
            if !PREVIEW_ACTIONS.contains(&r.preview.as_str()) {
                out.push(format!("{}: unknown preview action {:?}", r.id, r.preview));
            }
            if !P4_ACTIONS.contains(&r.p4.as_str()) {
                out.push(format!("{}: unknown p4 action {:?}", r.id, r.p4));
            }
            if r.writers.is_empty() {
                out.push(format!("{}: no writer", r.id));
            }
            if r.strict
                && r.sidecar.is_none()
                && !r.note.as_deref().is_some_and(|n| n.contains("frozen"))
            {
                out.push(format!("{}: a strict row names its sidecar, or says in its note that the format is frozen", r.id));
            }
            if r.sidecar.is_some() && !r.strict {
                out.push(format!(
                    "{}: a sidecar only makes sense for a strict row",
                    r.id
                ));
            }
            if r.paths.is_empty() && r.no_fixture.is_none() {
                out.push(format!("{}: no paths and no no_fixture reason", r.id));
            }
            if r.format == "setting" && r.keys.as_ref().is_none_or(|k| k.is_empty()) {
                out.push(format!("{}: a setting row lists its keys", r.id));
            }
            if r.format != "setting" && r.keys.is_some() {
                out.push(format!("{}: only setting rows have keys", r.id));
            }
            for p in r.paths.iter().chain(&r.except) {
                if parse_pattern(p).is_none() {
                    out.push(format!(
                        "{}: pattern {p:?} has no base (data: home: repo: vscode:)",
                        r.id
                    ));
                }
            }
            if PLAN_SECTIONS.contains(&r.section.as_str()) != r.plan_cell.is_some() {
                out.push(format!("{}: plan_cell/plan_line belong to the rows of the plan's tables (sections 2.3-2.5) and only to them", r.id));
            }
            if (r.plan_cell.is_some()) != r.plan_line.is_some() {
                out.push(format!("{}: plan_line and plan_cell go together", r.id));
            }
        }
        out
    }

    /// The rows a file belongs to: its path relative to the home, with `/` separators. Rows that
    /// describe keys inside a container file (settings, SQLite keys, secrets) are not file rows.
    pub fn rows_for<'a>(&'a self, rel: &str, repos: &[String]) -> Vec<&'a Row> {
        self.file
            .iter()
            .filter(|r| !is_key_row(r))
            .filter(|r| {
                r.paths.iter().any(|p| matches_pattern(p, rel, repos))
                    && !r.except.iter().any(|p| matches_pattern(p, rel, repos))
            })
            .collect()
    }

    /// The files of `created` (relative paths) that belong to no row and are not scaffold.
    pub fn orphans(&self, created: &[String], scaffold: &[String]) -> Vec<String> {
        let repos = repo_roots(created);
        created
            .iter()
            .filter(|rel| {
                self.rows_for(rel, &repos).is_empty()
                    && !scaffold.iter().any(|p| glob::matches(p, rel))
            })
            .cloned()
            .collect()
    }

    /// The rows with paths that no created file matches, and no reason given.
    pub fn unproven(&self, created: &[String]) -> Vec<String> {
        let repos = repo_roots(created);
        self.file
            .iter()
            .filter(|r| !is_key_row(r) && r.no_fixture.is_none())
            .filter(|r| {
                !created.iter().any(|f| {
                    r.paths.iter().any(|p| matches_pattern(p, f, &repos))
                        && !r.except.iter().any(|p| matches_pattern(p, f, &repos))
                })
            })
            .map(|r| r.id.clone())
            .collect()
    }
}

/// Settings, SQLite keys and secrets describe a key inside a file, not a file.
pub fn is_key_row(r: &Row) -> bool {
    matches!(r.format.as_str(), "setting" | "sqlite-key" | "secret")
}

/// `data:accounts.json` → (Base::Data, "accounts.json").
pub fn parse_pattern(p: &str) -> Option<(Base, &str)> {
    let (b, rest) = p.split_once(':')?;
    let base = match b {
        "data" => Base::Data,
        "home" => Base::Home,
        "repo" => Base::Repo,
        "vscode" => Base::Vscode,
        _ => return None,
    };
    Some((base, rest))
}

/// The roots (relative to the home) of the git repositories among the created paths: the folders
/// that hold a `.git`.
pub fn repo_roots(created: &[String]) -> Vec<String> {
    let mut roots: Vec<String> = created
        .iter()
        .filter_map(|p| {
            p.strip_suffix("/.git")
                .map(str::to_string)
                .or_else(|| p.find("/.git/").map(|i| p[..i].to_string()))
        })
        .collect();
    roots.sort();
    roots.dedup();
    roots
}

/// Whether the home-relative path `rel` matches the pattern `p` (with its base prefix).
pub fn matches_pattern(p: &str, rel: &str, repos: &[String]) -> bool {
    let Some((base, pat)) = parse_pattern(p) else {
        return false;
    };
    match base {
        Base::Data => rel
            .strip_prefix(".faustian/")
            .is_some_and(|r| glob::matches(pat, r)),
        Base::Home => glob::matches(pat, rel),
        Base::Repo => repos.iter().any(|root| {
            rel.strip_prefix(root.as_str())
                .and_then(|r| r.strip_prefix('/'))
                .is_some_and(|r| glob::matches(pat, r))
        }),
        Base::Vscode => VSCODE_DIRS.iter().any(|d| {
            rel.strip_prefix(d)
                .and_then(|r| r.strip_prefix('/'))
                .is_some_and(|r| glob::matches(pat, r))
        }),
    }
}

/// Where the fixture tree is, under the repository root.
pub fn fixture_home(root: &Path) -> PathBuf {
    root.join("migrate/v2-fixtures/home")
}

pub fn read_fixtures(root: &Path) -> Result<Fixtures, String> {
    let file = root.join("migrate/v2-fixtures/fixtures.toml");
    let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))
}

fn copy_tree(from: &Path, to: &Path, rel: &str, out: &mut Vec<String>) -> Result<(), String> {
    let mut names: Vec<_> = fs::read_dir(from)
        .map_err(|e| format!("{}: {e}", from.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    names.sort_by_key(|e| e.file_name());
    for e in names {
        let name = e.file_name().to_string_lossy().into_owned();
        let rel = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let kind = e.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            fs::create_dir_all(to.join(&name)).map_err(|e| e.to_string())?;
            copy_tree(&e.path(), &to.join(&name), &rel, out)?;
        } else if kind.is_file() {
            fs::copy(e.path(), to.join(&name)).map_err(|e| format!("{rel}: {e}"))?;
            out.push(rel);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_link(target: &str, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, at)
}

/// Windows needs a privilege to make links: a plain file with the target's name stands in.
#[cfg(not(unix))]
fn make_link(target: &str, at: &Path) -> std::io::Result<()> {
    fs::write(at, target)
}

#[cfg(unix)]
fn set_mode(at: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(at, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_at: &Path, _mode: u32) -> std::io::Result<()> {
    Ok(())
}

/// Builds a v2-shaped home in `dest` (an empty or new folder) from the repository at `root`:
/// copies `migrate/v2-fixtures/home`, makes the links, sets the modes and the repository's `.git`.
/// Returns every file, link and `.git` entry created, as paths relative to `dest` with `/`.
pub fn generate(root: &Path, dest: &Path) -> Result<Vec<String>, String> {
    let home = real_home().ok_or("generate: cannot tell the home folder (HOME / USERPROFILE), so it cannot tell that the target is safe")?;
    generate_checked(root, dest, &home)
}

/// The real home folder, from the environment.
pub fn real_home() -> Option<PathBuf> {
    ["HOME", "USERPROFILE"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .find(|p| !p.as_os_str().is_empty())
}

/// What a generated home must never touch, under the home folder `home`: Faustian's data folders and the
/// user's LaunchAgents.
pub fn protected_dirs(home: &Path) -> Vec<PathBuf> {
    [".faustian", ".faustian-preview", "Library/LaunchAgents"]
        .iter()
        .map(|d| home.join(d))
        .collect()
}

/// A path with every symbolic link resolved, also when the end of it does not exist yet: the deepest
/// part that exists is resolved, and the rest is put back on. A link that does not resolve is an error.
fn resolve(path: &Path) -> Result<PathBuf, String> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(path)
    };
    let mut rest = Vec::new();
    let mut at = absolute.as_path();
    loop {
        match fs::symlink_metadata(at) {
            Ok(m) if m.file_type().is_symlink() => {
                let mut done = fs::canonicalize(at).map_err(|e| {
                    format!("{} is a link that does not resolve: {e}", at.display())
                })?;
                done.extend(rest.iter().rev());
                return Ok(done);
            }
            Ok(_) => {
                let mut done =
                    fs::canonicalize(at).map_err(|e| format!("{}: {e}", at.display()))?;
                done.extend(rest.iter().rev());
                return Ok(done);
            }
            Err(_) => {
                let (Some(parent), Some(name)) = (at.parent(), at.file_name()) else {
                    return Ok(absolute);
                };
                rest.push(name.to_os_string());
                at = parent;
            }
        }
    }
}

/// Whether `dest` may be built into: it refuses a target that is, is inside, or contains one of
/// `protected` (links resolved first), and a target that is not an empty folder or not there. There is
/// no way around it: a generated home is for a temporary folder.
pub fn check_target(dest: &Path, protected: &[PathBuf]) -> Result<(), String> {
    let target = resolve(dest)?;
    for p in protected {
        let guarded = resolve(p)?;
        if target.starts_with(&guarded) || guarded.starts_with(&target) {
            return Err(format!(
                "refusing {}: it is, is inside or contains {} (a real Faustian data folder or the LaunchAgents); generate builds a fixture home in a temporary folder",
                dest.display(),
                guarded.display()
            ));
        }
    }
    match fs::symlink_metadata(&target) {
        Err(_) => Ok(()),
        Ok(m) if m.is_dir() => {
            let mut entries =
                fs::read_dir(&target).map_err(|e| format!("{}: {e}", dest.display()))?;
            if entries.next().is_some() {
                Err(format!(
                    "refusing {}: the folder is not empty (generate only builds into an empty or new folder)",
                    dest.display()
                ))
            } else {
                Ok(())
            }
        }
        Ok(_) => Err(format!(
            "refusing {}: it exists and is not a folder",
            dest.display()
        )),
    }
}

/// `generate` with the home folder to protect given (tests use a stand-in home; `generate` the real one).
pub fn generate_checked(root: &Path, dest: &Path, home: &Path) -> Result<Vec<String>, String> {
    check_target(dest, &protected_dirs(home))?;
    let fixtures = read_fixtures(root)?;
    fs::create_dir_all(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let mut created = Vec::new();
    copy_tree(&fixture_home(root), dest, "", &mut created)?;
    // A git checkout cannot hold a `.git` folder: the repository's is made here.
    let repo = dest.join("work/demo-repo");
    fs::create_dir_all(repo.join(".git")).map_err(|e| e.to_string())?;
    fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").map_err(|e| e.to_string())?;
    created.push("work/demo-repo/.git/HEAD".to_string());
    for l in &fixtures.symlink {
        let at = dest.join(&l.path);
        if let Some(parent) = at.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        make_link(&l.target, &at).map_err(|e| format!("{}: {e}", l.path))?;
        created.push(l.path.clone());
    }
    for m in &fixtures.mode {
        set_mode(&dest.join(&m.path), m.mode).map_err(|e| format!("{}: {e}", m.path))?;
    }
    created.sort();
    created.dedup();
    Ok(created)
}

/// The plan's table rows against the inventory, both ways.
pub fn plan_problems(inv: &Inventory, markdown: &str) -> Vec<String> {
    let rows = plan::rows(markdown);
    let mut out = Vec::new();
    for r in &rows {
        if !inv
            .file
            .iter()
            .any(|f| f.plan_cell.as_deref() == Some(r.cell.as_str()) && f.section == r.section)
        {
            out.push(format!(
                "plan line {} (§{}): no row in v2-files.toml for {:?}",
                r.line, r.section, r.cell
            ));
        }
    }
    for f in inv.file.iter().filter(|f| f.plan_cell.is_some()) {
        if !rows
            .iter()
            .any(|r| Some(r.cell.as_str()) == f.plan_cell.as_deref() && r.section == f.section)
        {
            out.push(format!(
                "{}: its plan_cell is not a row of the plan any more",
                f.id
            ));
        }
    }
    out
}

/// Every check of the inventory: its own soundness, the plan's rows, and a freshly built home (a
/// file with no row, a row with paths and nothing created for it). Empty when all is well.
pub fn check(root: &Path) -> Result<(Inventory, Vec<String>), String> {
    let inv = Inventory::read(root)?;
    let mut problems = inv.problems();
    let md = fs::read_to_string(root.join("plan/08-platforms-release-deep.md"))
        .map_err(|e| format!("plan/08-platforms-release-deep.md: {e}"))?;
    problems.extend(plan_problems(&inv, &md));
    let tmp = std::env::temp_dir().join(format!(
        "faustian-v2home-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let created = generate(root, &tmp);
    let _ = fs::remove_dir_all(&tmp);
    let created = created?;
    let fixtures = read_fixtures(root)?;
    problems.extend(
        inv.orphans(&created, &fixtures.scaffold)
            .into_iter()
            .map(|f| format!("no row for the file {f}")),
    );
    problems.extend(inv.unproven(&created).into_iter().map(|id| {
        format!("{id}: no created file matches its paths, and it gives no no_fixture reason")
    }));
    Ok((inv, problems))
}
