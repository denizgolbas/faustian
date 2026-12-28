//! The half-typed message of each chat, kept on disk (`<root>/app/drafts/<chat>.txt`), so
//! that a crash, a kill or a quit loses no typing. The page sends what is in its box
//! (`chat.draft {text}`, 1 s after the last change, and at once when the box empties or loses
//! focus); the pane keeps it here, forgets it when the message is sent, and gives it back to
//! the next page of the chat ([`crate::ChatPane::on_page_ready`]).
//!
//! Each write is atomic: a temporary file, then a rename, so a crash leaves the old draft or
//! the new one. A draft is the user's own words: its file is readable by the user alone (0600,
//! its folder 0700, on Unix), and its text goes into no log. A root that cannot be written to
//! is no error to the user: the draft then lives only as long as the page.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// At most this many characters are kept and given back: `chat.draftMax`'s most (plan/18), as
/// the bridge's `chat.draft` carries them, so no draft a message may be is cut short.
pub const MAX_CHARS: usize = 1_000_000;

/// The drafts folder under a data root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drafts {
    dir: PathBuf,
}

impl Drafts {
    /// The drafts under `root` (the app's data root): `<root>/app/drafts`.
    pub fn under(root: &Path) -> Self {
        Self {
            dir: root.join("app").join("drafts"),
        }
    }

    /// The file of `chat`. A chat key (`hub:N`) may hold characters a file name may not, so it
    /// is written as hex.
    fn file(&self, chat: &str) -> PathBuf {
        let name: String = chat.bytes().map(|b| format!("{b:02x}")).collect();
        self.dir.join(format!("{name}.txt"))
    }

    /// The kept draft of `chat`, if there is a readable, non-empty one.
    pub fn load(&self, chat: &str) -> Option<String> {
        let text = std::fs::read_to_string(self.file(chat)).ok()?;
        let text: String = text.chars().take(MAX_CHARS).collect();
        (!text.is_empty()).then_some(text)
    }

    /// Keeps `text` as `chat`'s draft; an empty one removes it.
    pub fn keep(&self, chat: &str, text: &str) -> io::Result<()> {
        let file = self.file(chat);
        if text.is_empty() {
            return match std::fs::remove_file(&file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let text: String = text.chars().take(MAX_CHARS).collect();
        own_dir(&self.dir)?;
        let tmp = file.with_extension("txt.tmp");
        // A temporary file left by a crash may have other rights: made anew.
        let _ = std::fs::remove_file(&tmp);
        own_file(&tmp)?.write_all(text.as_bytes())?;
        std::fs::rename(&tmp, &file)
    }
}

/// `dir` and the folders above it, made as needed; `dir` itself readable by the user alone.
fn own_dir(dir: &Path) -> io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
}

/// A new file at `path`, readable and writable by the user alone.
fn own_file(path: &Path) -> io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_is_kept_read_back_replaced_and_removed_when_empty() {
        let root = tempfile::tempdir().unwrap();
        let d = Drafts::under(root.path());
        assert_eq!(d.load("hub:1"), None);
        d.keep("hub:1", "yarım kalan\nmesaj").unwrap();
        d.keep("hub:2", "another").unwrap();
        assert_eq!(d.load("hub:1").as_deref(), Some("yarım kalan\nmesaj"));
        d.keep("hub:1", "replaced").unwrap();
        assert_eq!(d.load("hub:1").as_deref(), Some("replaced"));
        d.keep("hub:1", "").unwrap();
        assert_eq!(d.load("hub:1"), None);
        // Removing one that is not there is no error.
        d.keep("hub:1", "").unwrap();
        assert_eq!(d.load("hub:2").as_deref(), Some("another"));
        let left: Vec<_> = std::fs::read_dir(root.path().join("app/drafts"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(left, ["6875623a32.txt"], "no temporary file is left");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: PathBuf| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            let dir = root.path().join("app/drafts");
            assert_eq!(mode(dir.join("6875623a32.txt")), 0o600, "the user's alone");
            assert_eq!(mode(dir), 0o700);
        }
    }

    #[test]
    fn a_long_draft_is_cut_and_an_unwritable_root_is_an_error_not_a_panic() {
        let root = tempfile::tempdir().unwrap();
        let d = Drafts::under(root.path());
        d.keep("hub:1", &"ş".repeat(MAX_CHARS + 10)).unwrap();
        assert_eq!(d.load("hub:1").unwrap().chars().count(), MAX_CHARS);
        // A file where the folder would be.
        let file = root.path().join("file");
        std::fs::write(&file, "x").unwrap();
        let d = Drafts::under(&file);
        assert!(d.keep("hub:1", "text").is_err());
        assert_eq!(d.load("hub:1"), None);
    }
}
