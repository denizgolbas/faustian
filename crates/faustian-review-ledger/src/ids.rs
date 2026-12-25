//! The ids and references a ledger record carries as strings, as types.
//!
//! Each `FromStr` here is the Rust side of one of the schema's `x-formats`
//! (`schema/review-ledger.json`); `crate::format::fits` is built on them, and the golden cases in
//! `schema/tests/review-ledger/formats.json` hold them to what the JavaScript patterns accept.

use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

/// What a string failed to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotA(pub &'static str);

impl fmt::Display for NotA {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a valid {}", self.0)
    }
}

impl std::error::Error for NotA {}

fn lower_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A change set's id: a ULID in lower case. Ids sort by the time they were made.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChangeSetId([u8; 26]);

impl ChangeSetId {
    pub fn as_str(&self) -> &str {
        // Only ASCII is ever stored.
        std::str::from_utf8(&self.0).unwrap_or("")
    }
}

impl FromStr for ChangeSetId {
    type Err = NotA;

    fn from_str(text: &str) -> Result<Self, NotA> {
        let bytes: [u8; 26] = text.as_bytes().try_into().map_err(|_| NotA("ulid"))?;
        // Crockford base 32, lower case: no i, l, o, u.
        let ok = bytes.iter().all(|b| {
            matches!(b, b'0'..=b'9' | b'a'..=b'h' | b'j' | b'k' | b'm' | b'n' | b'p'..=b't' | b'v'..=b'z')
        });
        if ok {
            Ok(ChangeSetId(bytes))
        } else {
            Err(NotA("ulid"))
        }
    }
}

impl fmt::Display for ChangeSetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for ChangeSetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ChangeSetId({})", self.as_str())
    }
}

/// One hunk: change set, file index inside it, hunk index inside the file's diff.
/// Written `<change set>:<file>:<index>`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct HunkId {
    pub change_set: ChangeSetId,
    pub file: u16,
    pub index: u16,
}

/// 0 to 65535 with no sign, no leading zero and no space.
fn index(text: &str) -> Option<u16> {
    let plain = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    if plain { text.parse().ok() } else { None }
}

impl FromStr for HunkId {
    type Err = NotA;

    fn from_str(text: &str) -> Result<Self, NotA> {
        let mut parts = text.split(':');
        let (Some(cs), Some(file), Some(hunk), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(NotA("hunk"));
        };
        Ok(HunkId {
            change_set: cs.parse().map_err(|_| NotA("hunk"))?,
            file: index(file).ok_or(NotA("hunk"))?,
            index: index(hunk).ok_or(NotA("hunk"))?,
        })
    }
}

impl fmt::Display for HunkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.change_set, self.file, self.index)
    }
}

/// A sha256 as the ledger writes it: 64 hex digits, lower case.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sha256(pub [u8; 32]);

impl FromStr for Sha256 {
    type Err = NotA;

    fn from_str(text: &str) -> Result<Self, NotA> {
        if !lower_hex(text, 64) {
            return Err(NotA("sha256"));
        }
        let mut out = [0u8; 32];
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).map_err(|_| NotA("sha256"))?;
        }
        Ok(Sha256(out))
    }
}

impl fmt::Display for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sha256({self})")
    }
}

/// `file.observed`'s `before` and `after`: a stored text, no file, or (before only) not known.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BlobRef {
    /// The blob `blobs/ab/cdef…` named by the sha256 of its bytes.
    Stored(Sha256),
    /// The file did not exist (before) or was deleted (after).
    Absent,
    /// The text before is not known, so the change cannot be rejected. Never an `after`.
    Unknown,
}

impl FromStr for BlobRef {
    type Err = NotA;

    fn from_str(text: &str) -> Result<Self, NotA> {
        match text {
            "absent" => Ok(BlobRef::Absent),
            "unknown" => Ok(BlobRef::Unknown),
            hash => hash
                .parse()
                .map(BlobRef::Stored)
                .map_err(|_| NotA("sha256-absent-unknown")),
        }
    }
}

impl fmt::Display for BlobRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlobRef::Stored(hash) => write!(f, "{hash}"),
            BlobRef::Absent => f.write_str("absent"),
            BlobRef::Unknown => f.write_str("unknown"),
        }
    }
}

/// A hunk's content hash: 16 hex digits, lower case.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ContentHash(pub u64);

impl FromStr for ContentHash {
    type Err = NotA;

    fn from_str(text: &str) -> Result<Self, NotA> {
        if !lower_hex(text, 16) {
            return Err(NotA("hash16"));
        }
        u64::from_str_radix(text, 16)
            .map(ContentHash)
            .map_err(|_| NotA("hash16"))
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// A colour as `#rrggbb`.
pub fn is_color(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

/// A project-relative path as the ledger writes it: parts joined by `/`, none of them empty, `.`
/// or `..`; no control character. A `\` is part of a name, as it is on Unix.
///
/// That shape is the same on every system. Whether a path is safe to open is not: on Windows a
/// part like `a\b`, `C:x` or `nul` means something else. So turn a path into a file name only
/// with [`RelPath::under`], which refuses what this system would not take as plain names.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct RelPath(String);

impl RelPath {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The parts, in order.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// The file under `root`, or `None` when a part is not a plain name on this system, so the
    /// result can never leave `root` or name a device. On Windows that is a part with `\` (a
    /// separator there), with `:` (a drive or a stream), a device name (`nul`, `com1.txt`) or
    /// one ending in a dot or a space.
    /// Symbolic links are not looked at: that is for whoever opens the file.
    pub fn under(&self, root: &Path) -> Option<PathBuf> {
        let mut out = root.to_path_buf();
        for part in self.parts() {
            if cfg!(windows) && !plain_on_windows(part) {
                return None;
            }
            let mut components = Path::new(part).components();
            match (components.next(), components.next()) {
                (Some(Component::Normal(name)), None) if name == part => out.push(name),
                _ => return None,
            }
        }
        Some(out)
    }
}

/// Whether Windows takes `part` as the name of an ordinary file: no `\` and no `:`, no trailing
/// dot or space (it drops them), and not a device name with or without an extension.
pub fn plain_on_windows(part: &str) -> bool {
    if part.contains(['\\', ':']) || part.ends_with('.') || part.ends_with(' ') {
        return false;
    }
    let stem = part.split('.').next().unwrap_or("").trim_end_matches(' ');
    let stem = stem.to_ascii_lowercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"))
    };
    !(matches!(
        stem.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) || numbered("com")
        || numbered("lpt"))
}

impl FromStr for RelPath {
    type Err = NotA;

    fn from_str(text: &str) -> Result<Self, NotA> {
        let plain = !text.is_empty()
            && !text.chars().any(|c| c < '\u{20}' || c == '\u{7f}')
            && text
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..");
        if plain {
            Ok(RelPath(text.to_string()))
        } else {
            Err(NotA("path"))
        }
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hunk_id_is_written_as_it_is_read() {
        let id: HunkId = "01jg7k00000000000000000001:2:65535".parse().unwrap();
        assert_eq!((id.file, id.index), (2, 65535));
        assert_eq!(id.to_string(), "01jg7k00000000000000000001:2:65535");
        assert_eq!(id.change_set.as_str(), "01jg7k00000000000000000001");
        // Change sets sort by time: a ULID's text order is its order.
        let later: ChangeSetId = "01jg7k00000000000000000002".parse().unwrap();
        assert!(id.change_set < later);
    }

    #[test]
    fn a_path_never_leaves_its_root() {
        let root = Path::new("root");
        let path: RelPath = "src/a b/c.rs".parse().unwrap();
        assert_eq!(
            path.under(root),
            Some(root.join("src").join("a b").join("c.rs"))
        );
        assert_eq!(path.parts().collect::<Vec<_>>(), ["src", "a b", "c.rs"]);
        // These fit the ledger's shape; whether they are plain names depends on the system.
        for text in [
            "C:x",
            "a/C:/b",
            "nul",
            "a/COM1.txt",
            "a./b",
            "a /b",
            "x:stream",
            "a\\b",
            "a/..\\..\\b",
            "\\",
        ] {
            let path: RelPath = text.parse().unwrap();
            let under = path.under(root);
            if cfg!(windows) {
                assert_eq!(under, None, "{text}");
            } else {
                assert!(under.is_some_and(|p| p.starts_with(root)), "{text}");
            }
        }
    }

    #[test]
    fn windows_device_names_and_streams_are_not_plain_names() {
        for part in [
            "nul",
            "NUL",
            "con",
            "prn",
            "aux",
            "com1",
            "COM9",
            "lpt1",
            "nul.txt",
            "Con.tar.gz",
            "aux .txt",
            "C:",
            "C:x",
            "a:b",
            "a.",
            "a ",
            "conin$",
            "CONOUT$",
            "a\\b",
            "\\",
            "..\\x",
        ] {
            assert!(!plain_on_windows(part), "{part}");
        }
        for part in [
            "a",
            "null",
            "con1",
            "com0",
            "com10",
            "lpt",
            "console.rs",
            "a.b",
            ".a",
            "nul_",
            "_nul",
        ] {
            assert!(plain_on_windows(part), "{part}");
        }
    }
}
