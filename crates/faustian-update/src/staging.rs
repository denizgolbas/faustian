//! Writing into a staging tree without leaving it (wbs1te review, PR #122, finding 1).
//!
//! The spike's delta apply checked only the text of each path. A manifest with a symlink
//! `a -> /somewhere` followed by a file `a/x` would then write outside the tree. Here:
//!
//! - every relative path is checked as text (no `..`, `.`, empty parts, absolute paths, `\`,
//!   `:` or NUL);
//! - **every existing component on the way is checked with `symlink_metadata`**: a link
//!   anywhere on the path, the leaf included, refuses the write. On Unix a link is a symlink; on
//!   Windows it is any reparse point (`FILE_ATTRIBUTE_REPARSE_POINT`: symlinks, junctions,
//!   mount points and every other reparse tag), so a junction is refused like a symlink;
//! - missing folders are made one by one with `create_dir` (which never follows a link);
//! - files are created with `create_new` (and `O_NOFOLLOW` on Unix), so a link planted at the
//!   leaf after the check makes the open fail instead of being followed;
//! - a symlink entry may only point inside the tree, whatever other links exist or come later:
//!   its target is relative, its `..` parts all come first and climb no higher than the root,
//!   and no `..` follows a name (`x/l1/..` is refused: if `x/l1` is itself a link, `..` would
//!   be taken from wherever it points). The link's own folders are real folders (checked as
//!   above), so the leading `..` parts stay inside, and every name after them is either a real
//!   entry or a link made under the same rule: by induction the target resolves inside the
//!   tree. After the link is made, a target that exists is also resolved
//!   (`fs::canonicalize`) and must lie under the resolved root, or the link is removed and
//!   refused. Payload symlinks are made on macOS and Linux only; on Windows they are refused.
//!
//! The delta applier (REL-1.8, item eeysgx) must write every entry through [`SafeTree`].

use std::fs::{self, File, OpenOptions};
use std::path::{Component, Path, PathBuf};

use crate::UpdateError;

fn unsafe_path(m: String) -> UpdateError {
    UpdateError::UnsafePath(m)
}

/// An entry [`SafeTree`] never goes through: a symlink, or on Windows any reparse point.
fn is_link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        m.file_type().is_symlink() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        m.file_type().is_symlink()
    }
}

/// Check a relative path's text and split it into its parts.
pub fn check_rel(rel: &str) -> Result<Vec<&str>, UpdateError> {
    if rel.is_empty() || rel.contains(['\\', ':', '\0']) || rel.starts_with('/') {
        return Err(unsafe_path(format!("{rel:?}: not a plain relative path")));
    }
    let parts: Vec<&str> = rel.split('/').collect();
    for p in &parts {
        if p.is_empty() || *p == "." || *p == ".." {
            return Err(unsafe_path(format!("{rel:?}: empty, '.' or '..' part")));
        }
    }
    Ok(parts)
}

/// A file name for a download (no folders, no dots-only names).
pub fn check_name(name: &str) -> Result<(), UpdateError> {
    match check_rel(name)?.as_slice() {
        [_] => Ok(()),
        _ => Err(unsafe_path(format!(
            "{name:?}: a file name may not hold '/'"
        ))),
    }
}

/// A staging tree rooted at a folder that already exists and is not itself a symlink.
#[derive(Debug, Clone)]
pub struct SafeTree {
    root: PathBuf,
}

impl SafeTree {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, UpdateError> {
        let root = root.into();
        let m = fs::symlink_metadata(&root)?;
        if !m.is_dir() || is_link(&m) {
            return Err(unsafe_path(format!(
                "{}: staging root must be a real folder",
                root.display()
            )));
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Walk to the parent of `rel`, making missing folders, refusing any symlink on the way.
    fn parent_of(&self, rel: &str) -> Result<(PathBuf, PathBuf), UpdateError> {
        let parts = check_rel(rel)?;
        let mut cur = self.root.clone();
        for p in &parts[..parts.len() - 1] {
            cur.push(p);
            match fs::symlink_metadata(&cur) {
                Ok(m) if is_link(&m) => {
                    return Err(unsafe_path(format!("{rel:?}: {p:?} is a link")));
                }
                Ok(m) if m.is_dir() => {}
                Ok(_) => return Err(unsafe_path(format!("{rel:?}: {p:?} is not a folder"))),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => fs::create_dir(&cur)?,
                Err(e) => return Err(e.into()),
            }
        }
        let leaf = cur.join(parts[parts.len() - 1]);
        Ok((cur, leaf))
    }

    /// Create a new file at `rel`. Fails if anything (a file, a folder, a symlink) is there.
    pub fn create_file(&self, rel: &str) -> Result<File, UpdateError> {
        let (_, leaf) = self.parent_of(rel)?;
        if fs::symlink_metadata(&leaf).is_ok() {
            return Err(unsafe_path(format!("{rel:?}: already exists")));
        }
        let mut o = OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.custom_flags(libc::O_NOFOLLOW);
        }
        Ok(o.open(&leaf)?)
    }

    /// Make a folder at `rel` (and its parents).
    pub fn create_dir(&self, rel: &str) -> Result<(), UpdateError> {
        let (_, leaf) = self.parent_of(rel)?;
        match fs::symlink_metadata(&leaf) {
            Ok(m) if m.is_dir() && !is_link(&m) => Ok(()),
            Ok(_) => Err(unsafe_path(format!("{rel:?}: something else is there"))),
            Err(_) => Ok(fs::create_dir(&leaf)?),
        }
    }

    /// Make a symlink at `rel` pointing to `target`, which must stay inside the tree.
    pub fn create_symlink(&self, rel: &str, target: &str) -> Result<(), UpdateError> {
        check_link_target(rel, target)?;
        let (_, leaf) = self.parent_of(rel)?;
        if fs::symlink_metadata(&leaf).is_ok() {
            return Err(unsafe_path(format!("{rel:?}: already exists")));
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, &leaf)?;
            // Resolve what exists now and check containment too (belt and braces: the text
            // rule above already keeps every target inside).
            if let Ok(real) = fs::canonicalize(&leaf) {
                let root = fs::canonicalize(&self.root)?;
                if !real.starts_with(&root) {
                    fs::remove_file(&leaf)?;
                    return Err(unsafe_path(format!(
                        "{rel:?} -> {target:?}: resolves to {}, outside the tree",
                        real.display()
                    )));
                }
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            let _ = leaf;
            Err(UpdateError::Other(
                "symlinks in update payloads are for macOS and Linux only".into(),
            ))
        }
    }
}

/// A symlink at `rel` may point to `target` only if the target is relative, its `..` parts all
/// come first and do not climb above the root, and no `..` follows a name. See the module
/// comment for why that keeps every target inside the tree, whatever other links exist.
pub fn check_link_target(rel: &str, target: &str) -> Result<(), UpdateError> {
    let parts = check_rel(rel)?;
    if target.is_empty() || target.contains(['\\', ':', '\0']) {
        return Err(unsafe_path(format!("{rel:?} -> {target:?}: bad target")));
    }
    let mut depth = parts.len() as i64 - 1; // the link's folder, below the root
    let mut named = false;
    for c in Path::new(target).components() {
        match c {
            Component::Normal(_) => named = true,
            Component::CurDir => {}
            Component::ParentDir if named => {
                return Err(unsafe_path(format!(
                    "{rel:?} -> {target:?}: '..' after a name (it would climb from wherever that name points)"
                )));
            }
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return Err(unsafe_path(format!(
                        "{rel:?} -> {target:?}: leaves the tree"
                    )));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(unsafe_path(format!(
                    "{rel:?} -> {target:?}: absolute target"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fu-staging-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn path_text_is_checked() {
        for bad in [
            "", "/etc/x", "a/../b", "..", "a//b", "./a", "a\\b", "c:x", "a/\0",
        ] {
            assert!(check_rel(bad).is_err(), "{bad:?}");
        }
        assert!(check_rel("Contents/MacOS/Faustian").is_ok());
        assert!(check_name("3.0.1-darwin-arm64.zip").is_ok());
        for bad in ["a/b", "..", ".", ""] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn link_targets_stay_inside() {
        assert!(
            check_link_target("Contents/Frameworks/A.framework/A", "Versions/Current/A").is_ok()
        );
        assert!(check_link_target("a/b/link", "../c").is_ok());
        assert!(check_link_target("a/link", "../x").is_ok());
        assert!(check_link_target("link", "../x").is_err());
        assert!(check_link_target("a/link", "../../x").is_err());
        assert!(check_link_target("a/link", "/etc/passwd").is_err());
        assert!(check_link_target("a/link", "b/../../../x").is_err());
        // `..` after a name is refused even when it would stay inside as text.
        assert!(check_link_target("l2", "x/l1/..").is_err());
        assert!(check_link_target("a/b/l", "../c/../d").is_err());
        assert!(check_link_target("a/b/l", "../../c/./d").is_ok());
    }

    #[test]
    fn files_and_folders_are_made_inside() {
        let root = tmp("plain");
        let t = SafeTree::new(&root).unwrap();
        t.create_file("a/b/c.txt").unwrap().write_all(b"x").unwrap();
        t.create_dir("a/d").unwrap();
        assert_eq!(fs::read(root.join("a/b/c.txt")).unwrap(), b"x");
        // A second write to the same path is refused, never truncating what is there.
        assert!(t.create_file("a/b/c.txt").is_err());
        let _ = fs::remove_dir_all(root);
    }

    /// The review's case: a symlink entry `a -> <outside>`, then a file entry `a/x`.
    #[cfg(unix)]
    #[test]
    fn a_symlink_entry_cannot_carry_a_later_write_outside() {
        let root = tmp("attack");
        let outside = tmp("attack-outside");
        let tree = root.join("tree");
        fs::create_dir(&tree).unwrap();
        let t = SafeTree::new(&tree).unwrap();
        // The manifest's own symlink entry with an absolute target is refused...
        let abs = outside.to_string_lossy().into_owned();
        assert!(matches!(
            t.create_symlink("a", &abs),
            Err(UpdateError::UnsafePath(_))
        ));
        // ...and so is one that climbs out.
        assert!(matches!(
            t.create_symlink("a", "../../attack-outside"),
            Err(UpdateError::UnsafePath(_))
        ));
        // A link planted by someone else (or a bug) is not followed either.
        std::os::unix::fs::symlink(&outside, tree.join("a")).unwrap();
        assert!(matches!(
            t.create_file("a/x"),
            Err(UpdateError::UnsafePath(_))
        ));
        assert!(matches!(
            t.create_dir("a/y"),
            Err(UpdateError::UnsafePath(_))
        ));
        assert!(matches!(
            t.create_symlink("a/z", "q"),
            Err(UpdateError::UnsafePath(_))
        ));
        // A link at the leaf: the file is not written through it.
        std::os::unix::fs::symlink(outside.join("leaf"), tree.join("leaf")).unwrap();
        assert!(t.create_file("leaf").is_err());
        assert_eq!(
            fs::read_dir(&outside).unwrap().count(),
            0,
            "nothing was written outside"
        );
        // A link deeper in the path is caught too.
        fs::create_dir_all(tree.join("d/e")).unwrap();
        std::os::unix::fs::symlink(&outside, tree.join("d/e/f")).unwrap();
        assert!(t.create_file("d/e/f/g/h").is_err());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(outside);
    }

    #[cfg(unix)]
    #[test]
    fn inside_links_are_made_and_the_root_cannot_be_a_link() {
        let root = tmp("links");
        let t = SafeTree::new(&root).unwrap();
        t.create_dir("Versions/A").unwrap();
        t.create_symlink("Versions/Current", "A").unwrap();
        assert_eq!(
            fs::read_link(root.join("Versions/Current")).unwrap(),
            Path::new("A")
        );
        let link = std::env::temp_dir().join(format!("fu-staging-{}-rootlink", std::process::id()));
        let _ = fs::remove_file(&link);
        std::os::unix::fs::symlink(&root, &link).unwrap();
        assert!(SafeTree::new(&link).is_err());
        let _ = fs::remove_file(link);
        let _ = fs::remove_dir_all(root);
    }

    /// The review's P3 case: a chain of in-tree links that resolves outside the tree, in both
    /// orders (the outer link made before or after the one it goes through).
    #[cfg(unix)]
    #[test]
    fn a_chain_of_links_cannot_leave_the_tree() {
        let base = tmp("chain");
        let tree = base.join("tree");
        fs::create_dir(&tree).unwrap();
        fs::write(base.join("secret"), b"outside").unwrap();
        let t = SafeTree::new(&tree).unwrap();
        t.create_dir("x").unwrap();
        // x/l1 -> .. is the root itself: allowed.
        t.create_symlink("x/l1", "..").unwrap();
        assert_eq!(
            fs::canonicalize(tree.join("x/l1")).unwrap(),
            fs::canonicalize(&tree).unwrap()
        );
        // l2 -> x/l1/.. would be the parent of the root: refused.
        assert!(matches!(
            t.create_symlink("l2", "x/l1/.."),
            Err(UpdateError::UnsafePath(_))
        ));
        assert!(fs::symlink_metadata(tree.join("l2")).is_err());
        // The other order: the outer link first, while x/m1 does not exist yet.
        assert!(matches!(
            t.create_symlink("l3", "x/m1/.."),
            Err(UpdateError::UnsafePath(_))
        ));
        // Going through an in-tree link by name only stays inside.
        t.create_dir("y").unwrap();
        t.create_symlink("y/up", "..").unwrap();
        t.create_symlink("z", "y/up/y/up/x").unwrap();
        assert!(
            fs::canonicalize(tree.join("z"))
                .unwrap()
                .starts_with(fs::canonicalize(&tree).unwrap())
        );
        assert!(fs::read(tree.join("z/../secret")).is_err());
        let _ = fs::remove_dir_all(base);
    }

    /// Windows: a junction (a reparse point that needs no admin right) is refused like a
    /// symlink, on the way and at the root.
    #[cfg(windows)]
    #[test]
    fn a_junction_is_refused_like_a_symlink() {
        let base = tmp("junction");
        let tree = base.join("tree");
        let outside = base.join("outside");
        fs::create_dir(&tree).unwrap();
        fs::create_dir(&outside).unwrap();
        let st = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(tree.join("a"))
            .arg(&outside)
            .output()
            .unwrap();
        assert!(st.status.success(), "mklink /J: {st:?}");
        let t = SafeTree::new(&tree).unwrap();
        assert!(matches!(
            t.create_file("a/x"),
            Err(UpdateError::UnsafePath(_))
        ));
        assert!(matches!(
            t.create_dir("a/y"),
            Err(UpdateError::UnsafePath(_))
        ));
        assert!(matches!(t.create_dir("a"), Err(UpdateError::UnsafePath(_))));
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        assert!(SafeTree::new(tree.join("a")).is_err());
        // Symlink entries are not made on Windows at all.
        assert!(t.create_symlink("l", "b").is_err());
        let _ = fs::remove_dir(tree.join("a"));
        let _ = fs::remove_dir_all(base);
    }
}
