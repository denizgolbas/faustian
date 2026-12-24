//! `generate` builds a fixture home, so it must never write into a real one: it refuses a target that
//! is, is inside, or contains the home's `.faustian`, `.faustian-preview` or `Library/LaunchAgents`
//! (links resolved first), and a target that is not an empty folder or not there. There is no flag
//! around it. Every test works in temporary folders with a stand-in home and never calls `generate`
//! on the real one; the last test only asks `check_target` (which reads, never writes) about the real
//! home's folders.

use faustian_v2home::{check_target, generate_checked, protected_dirs, real_home};
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A stand-in home with something in each protected folder.
struct Fake {
    _tmp: tempfile::TempDir,
    home: PathBuf,
}

fn fake() -> Fake {
    let tmp = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    for d in [".faustian", ".faustian-preview", "Library/LaunchAgents"] {
        fs::create_dir_all(home.join(d)).unwrap();
        fs::write(home.join(d).join("keep.txt"), "real data").unwrap();
    }
    Fake { _tmp: tmp, home }
}

/// Every path under `dir` with its size, to see that nothing was added, removed or changed.
fn listing(dir: &Path) -> Vec<(String, u64)> {
    fn walk(base: &Path, at: &Path, out: &mut Vec<(String, u64)>) {
        let mut names: Vec<_> = fs::read_dir(at)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        names.sort();
        for p in names {
            let m = fs::symlink_metadata(&p).unwrap();
            out.push((p.strip_prefix(base).unwrap().display().to_string(), m.len()));
            if m.is_dir() {
                walk(base, &p, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

fn refused(f: &Fake, dest: &Path) -> String {
    let before = listing(f.home.parent().unwrap());
    let err = generate_checked(&root(), dest, &f.home)
        .expect_err(&format!("{} must be refused", dest.display()));
    assert!(err.contains("refusing"), "{err}");
    assert_eq!(
        listing(f.home.parent().unwrap()),
        before,
        "a refused target must change nothing"
    );
    err
}

#[test]
fn refuses_each_protected_folder_itself() {
    let f = fake();
    for d in [".faustian", ".faustian-preview", "Library/LaunchAgents"] {
        refused(&f, &f.home.join(d));
    }
}

#[test]
fn refuses_inside_a_protected_folder_even_if_the_target_is_new() {
    let f = fake();
    for d in [".faustian", ".faustian-preview", "Library/LaunchAgents"] {
        refused(&f, &f.home.join(d).join("new-folder"));
        refused(&f, &f.home.join(d).join("a/b/c"));
    }
}

#[test]
fn refuses_a_target_that_contains_a_protected_folder() {
    let f = fake();
    refused(&f, &f.home); // generate ~
    refused(&f, f.home.parent().unwrap()); // its parent
    refused(&f, &f.home.join("Library")); // contains LaunchAgents
    // Everything: only asked through check_target, which never writes.
    assert!(check_target(Path::new("/"), &protected_dirs(&f.home)).is_err());
}

#[test]
fn refuses_a_folder_named_like_a_protected_one_that_is_not_there_yet() {
    let tmp = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(tmp.path()).unwrap().join("home");
    let err = generate_checked(&root(), &home.join(".faustian"), &home).unwrap_err();
    assert!(err.contains("refusing"), "{err}");
    assert!(!home.exists(), "nothing may be created");
}

#[cfg(unix)]
#[test]
fn refuses_a_link_that_leads_into_a_protected_folder() {
    use std::os::unix::fs::symlink;
    let f = fake();
    let links = tempfile::tempdir().unwrap();
    let to_data = links.path().join("to-data");
    symlink(f.home.join(".faustian"), &to_data).unwrap();
    refused(&f, &to_data);
    refused(&f, &to_data.join("new")); // a new folder behind the link
    let to_home = links.path().join("to-home");
    symlink(&f.home, &to_home).unwrap();
    refused(&f, &to_home); // a link to something that contains them
    let to_agents = links.path().join("to-agents");
    symlink(f.home.join("Library/LaunchAgents"), &to_agents).unwrap();
    refused(&f, &to_agents);
    // A link in the middle of the path, and a link whose target is gone.
    let via = links.path().join("via");
    symlink(f.home.join(".faustian-preview"), &via).unwrap();
    refused(&f, &via.join("deep/er"));
    let dangling = links.path().join("dangling");
    symlink(links.path().join("nowhere"), &dangling).unwrap();
    let err = generate_checked(&root(), &dangling, &f.home).unwrap_err();
    assert!(err.contains("does not resolve"), "{err}");
}

#[cfg(unix)]
#[test]
fn a_home_reached_through_a_link_is_still_the_home() {
    use std::os::unix::fs::symlink;
    let f = fake();
    let links = tempfile::tempdir().unwrap();
    let alias = links.path().join("alias");
    symlink(&f.home, &alias).unwrap();
    // The home given as the alias and the target as the real path, and the other way round.
    let err = generate_checked(&root(), &f.home.join(".faustian"), &alias).unwrap_err();
    assert!(err.contains("refusing"), "{err}");
    let err = generate_checked(&root(), &alias.join(".faustian"), &f.home).unwrap_err();
    assert!(err.contains("refusing"), "{err}");
}

#[test]
fn refuses_a_folder_that_is_not_empty_and_changes_nothing() {
    let f = fake();
    let dest = f.home.parent().unwrap().join("other");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("mine.txt"), "mine").unwrap();
    let err = refused(&f, &dest);
    assert!(err.contains("not empty"), "{err}");
    assert_eq!(fs::read_to_string(dest.join("mine.txt")).unwrap(), "mine");
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 1);
}

#[test]
fn refuses_a_target_that_is_a_file() {
    let f = fake();
    let file = f.home.parent().unwrap().join("a-file");
    fs::write(&file, "x").unwrap();
    let err = refused(&f, &file);
    assert!(err.contains("not a folder"), "{err}");
}

#[test]
fn builds_into_an_empty_or_new_folder() {
    let f = fake();
    let parent = f.home.parent().unwrap();
    let empty = parent.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let made = generate_checked(&root(), &empty, &f.home).unwrap();
    assert!(!made.is_empty() && empty.join(".faustian/accounts.json").exists());
    let fresh = parent.join("new/deeper");
    let made = generate_checked(&root(), &fresh, &f.home).unwrap();
    assert!(!made.is_empty() && fresh.join(".faustian/accounts.json").exists());
    // The protected folders were not touched by either.
    for d in [".faustian", ".faustian-preview", "Library/LaunchAgents"] {
        assert_eq!(fs::read_dir(f.home.join(d)).unwrap().count(), 1);
        assert_eq!(
            fs::read_to_string(f.home.join(d).join("keep.txt")).unwrap(),
            "real data"
        );
    }
    // A second run into the folder that is now full is refused: there is no overwrite.
    assert!(
        generate_checked(&root(), &fresh, &f.home)
            .unwrap_err()
            .contains("not empty")
    );
}

#[test]
fn the_real_homes_folders_are_refused_by_the_check_without_writing_anything() {
    // check_target only reads: it is asked about the real home's folders and must say no to each.
    let Some(home) = real_home() else {
        return;
    };
    let protected = protected_dirs(&home);
    for target in [
        home.clone(),
        home.join(".faustian"),
        home.join(".faustian-preview"),
        home.join("Library/LaunchAgents"),
        home.join(".faustian/inside"),
    ] {
        let err = check_target(&target, &protected).unwrap_err();
        assert!(err.contains("refusing"), "{}: {err}", target.display());
    }
}
