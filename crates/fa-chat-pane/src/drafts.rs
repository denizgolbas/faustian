//! The half-typed message of each chat, kept on disk (`<root>/app/drafts/<chat>.txt`), so
//! that a crash, a kill or a quit loses no typing. The page sends what is in its box
//! (`chat.draft {text}`, 1 s after the last change, and at once when the box empties or loses
//! focus); the pane keeps it here, forgets it when the message is sent, and gives it back to
//! the next page of the chat ([`crate::ChatPane::on_page_ready`]).
//!
//! Each write is atomic: a temporary file, then a rename, so a crash leaves the old draft or
//! the new one. A root that cannot be written to is no error to the user: the draft then
//! lives only as long as the page.

use std::io;
use std::path::{Path, PathBuf};

/// At most this many characters are kept and given back (the page's own `DRAFT_MAX`).
pub const MAX_CHARS: usize = 15_000;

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
        std::fs::create_dir_all(&self.dir)?;
        let tmp = file.with_extension("txt.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &file)
    }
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
