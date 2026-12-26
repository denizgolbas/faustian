//! A message's attachments (`chat.send` and `agent.start`'s `attachments`): files by their path,
//! and pasted ones by their bytes (`{name?, mimeType?, data}`, as a page that knows no path
//! gives them). Pasted bytes are kept under the hub's data root (`<root>/attachments/`): an
//! image of a type the agents take as an image (PNG, JPEG, GIF, WebP; at most [`MAX_IMAGE`]),
//! anything else as a file (at most [`MAX_FILE`]; a bigger one goes only by its path), kept
//! private and never executable. The message's user item says each
//! attachment (`attachments: [{kind, name, path, mimeType?, size?}]`) and is saved with the
//! chat. To the agent they go as ACP content blocks beside the text: a file as a
//! `resource_link`, an image as an `image` block (as a `resource_link` to its kept file when
//! the agent takes no images).
//!
//! One call is one frame of the hub's wire, at most 16 MiB of JSON with the base64 in it: a
//! page keeps a message's pasted bytes under about 11 MiB in all, or the call never comes.
//!
//! Refused, before anything is kept, with a code and args (as the folder refusals): too many
//! (`attachment_too_many {max}`), a file not there or not a full path (`attachment_missing
//! {path}`), a `mimeType` that is no media type (`attachment_bad_type {name, mimeType}`), not
//! base64 (`attachment_bad_data {name}`), too large (`attachment_too_large {name, size,
//! max}`); one that could not be kept is `attachment_save_failed {name, error}`.
//!
//! What was kept goes with the chat that named it (`chat.forget`, [`left_over`]) unless another
//! chat still names it (a chat handed over says it in its transcript). A file given by its path
//! is the user's own: never touched.

use crate::chats::Notice;
use base64::Engine as _;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The most a pasted image may be (its bytes): 5 MiB, as the model takes.
pub const MAX_IMAGE: usize = 5 * 1024 * 1024;
/// The most a pasted file that is no image may be (its bytes): 5 MiB, as an image; a bigger
/// one goes only by its path.
pub const MAX_FILE: usize = 5 * 1024 * 1024;
/// The most attachments a message may have.
pub const MAX_COUNT: usize = 10;
/// The image types the agents take.
const IMAGE_TYPES: [(&str, &str); 4] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
];

/// Whether the refusal `code` is the hub's failing (not the caller's asking wrong).
pub fn failed(code: &str) -> bool {
    code == "attachment_save_failed"
}

/// The attachments asked for (`list`, an array; none when absent), as the user item says them:
/// files checked, pasted ones checked and kept under `root`. Refused as the module says.
pub fn take(root: &Path, list: Option<&Value>) -> Result<Vec<Value>, Notice> {
    let Some(list) = list.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    if list.len() > MAX_COUNT {
        return Err(Notice::new(
            "attachment_too_many",
            json!({"max": MAX_COUNT}),
            format!("A message may have at most {MAX_COUNT} attachments."),
        ));
    }
    // All checked before any is kept: a refused message keeps nothing.
    let mut checked = Vec::new();
    for a in list {
        checked.push(check(a)?);
    }
    let mut kept: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for c in checked {
        match c {
            Checked::File { path, name } => out.push(json!({
                "kind": "file",
                "name": name,
                "path": path.to_string_lossy(),
            })),
            Checked::Pasted {
                name,
                kind,
                mime,
                ext,
                bytes,
            } => match keep(root, &name, &ext, &bytes) {
                Ok(path) => {
                    out.push(json!({
                        "kind": kind,
                        "name": name,
                        "mimeType": mime,
                        "path": path.to_string_lossy(),
                        "size": bytes.len(),
                    }));
                    kept.push(path);
                }
                Err(e) => {
                    for p in kept {
                        let _ = std::fs::remove_file(p);
                    }
                    return Err(Notice::new(
                        "attachment_save_failed",
                        json!({"name": name, "error": e.to_string()}),
                        format!("\"{name}\" could not be kept: {e}"),
                    ));
                }
            },
        }
    }
    Ok(out)
}

/// The pasted files kept under `root` that a deleted chat named (`gone`) and no other chat names
/// (`named`): what goes with it. Only the hub's own files there, never a link out of it.
pub fn left_over(
    root: &Path,
    gone: impl Fn(&str) -> bool,
    named: impl Fn(&str) -> bool,
) -> Vec<PathBuf> {
    let Ok(dir) = std::fs::read_dir(root.join("attachments")) else {
        return Vec::new();
    };
    dir.flatten()
        .filter(|d| d.file_type().is_ok_and(|t| t.is_file()))
        .map(|d| d.path())
        .filter(|p| {
            let s = p.to_string_lossy();
            gone(&s) && !named(&s)
        })
        .collect()
}

/// Removes what [`take`] kept under `root` for a message that was then not taken: never a
/// file given by its path.
pub fn drop_kept(root: &Path, attachments: &[Value]) {
    let dir = root.join("attachments");
    for a in attachments {
        if let Some(p) = a["path"].as_str().map(Path::new)
            && p.parent() == Some(dir.as_path())
        {
            let _ = std::fs::remove_file(p);
        }
    }
}

enum Checked {
    File {
        path: PathBuf,
        name: String,
    },
    Pasted {
        name: String,
        /// `image` or `file`.
        kind: &'static str,
        mime: String,
        ext: String,
        bytes: Vec<u8>,
    },
}

fn check(a: &Value) -> Result<Checked, Notice> {
    if let Some(p) = a["path"].as_str() {
        let path = PathBuf::from(p);
        if !path.is_absolute() || !path.exists() {
            return Err(Notice::new(
                "attachment_missing",
                json!({"path": p}),
                format!("The file \"{p}\" is not there (or not a full path); attach it again."),
            ));
        }
        let name = path
            .file_name()
            .map_or_else(|| p.to_string(), |n| n.to_string_lossy().into_owned());
        return Ok(Checked::File { path, name });
    }
    let name = a["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or("pasted file")
        .to_string();
    let asked = a["mimeType"].as_str().unwrap_or("").trim();
    let mime = if asked.is_empty() {
        "application/octet-stream".to_string()
    } else if media_type(asked) {
        asked.to_ascii_lowercase()
    } else {
        return Err(Notice::new(
            "attachment_bad_type",
            json!({"name": name, "mimeType": asked}),
            format!(
                "\"{name}\" says its type is {asked:?}, which is no media type (such as text/plain)."
            ),
        ));
    };
    let (kind, ext, max) = match IMAGE_TYPES.iter().find(|(m, _)| *m == mime) {
        Some((_, ext)) => ("image", ext.to_string(), MAX_IMAGE),
        None => ("file", extension(&name), MAX_FILE),
    };
    let data = a["data"].as_str().unwrap_or("");
    // A size from the text first: a too large one is refused before it is decoded.
    let about = data.len() / 4 * 3;
    if about > max + 3 {
        return Err(too_large(&name, about, max));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .ok()
        .filter(|b| !b.is_empty())
        .ok_or_else(|| {
            Notice::new(
                "attachment_bad_data",
                json!({"name": name}),
                format!("\"{name}\" came broken; paste it again."),
            )
        })?;
    if bytes.len() > max {
        return Err(too_large(&name, bytes.len(), max));
    }
    Ok(Checked::Pasted {
        name,
        kind,
        mime,
        ext,
        bytes,
    })
}

/// Whether `s` is a media type: `type/subtype`, each a token (RFC 6838's letters), no
/// parameters.
fn media_type(s: &str) -> bool {
    let token = |t: &str| {
        !t.is_empty()
            && t.len() <= 127
            && t.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&b))
    };
    s.split_once('/')
        .is_some_and(|(t, sub)| token(t) && token(sub))
}

/// A kept file's extension: its name's (letters and digits, at most 10), else `bin`.
fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| e.len() <= 10 && e.bytes().all(|b| b.is_ascii_alphanumeric()))
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| "bin".to_string())
}

fn too_large(name: &str, size: usize, max: usize) -> Notice {
    Notice::new(
        "attachment_too_large",
        json!({"name": name, "size": size, "max": max}),
        format!(
            "\"{name}\" is {:.1} MB; it may be at most {} MB.",
            size as f64 / 1_048_576.0,
            max / 1_048_576
        ),
    )
}

/// Keeps pasted bytes under `root`: `attachments/<ms>-<n>-<name>.<ext>`, private.
fn keep(root: &Path, name: &str, ext: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    static N: AtomicU64 = AtomicU64::new(0);
    let dir = root.join("attachments");
    faustian_hub_life::paths::ensure_private_dir(&dir)?;
    let stem: String = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .take(40)
        .collect();
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("{ms}-{n}-{stem}.{ext}"));
    // Only the user may read it, and nobody may run it: it is bytes a page handed over.
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    std::io::Write::write_all(&mut open.open(&path)?, bytes)?;
    Ok(path)
}

/// The message as ACP content blocks: its text, then each attachment (`images`: the agent
/// takes image blocks; an image that cannot be read goes as a link).
pub fn blocks(text: &str, attachments: &[Value], images: bool) -> Vec<Value> {
    let mut out = vec![json!({"type": "text", "text": text})];
    for a in attachments {
        let name = a["name"].as_str().unwrap_or("");
        let path = a["path"].as_str().unwrap_or("");
        let link = || {
            let mut l =
                json!({"type": "resource_link", "uri": file_uri(Path::new(path)), "name": name});
            if let Some(m) = a["mimeType"].as_str() {
                l["mimeType"] = json!(m);
            }
            l
        };
        let image = (images && a["kind"] == "image")
            .then(|| std::fs::read(path).ok())
            .flatten();
        out.push(match image {
            Some(bytes) => json!({
                "type": "image",
                "mimeType": a["mimeType"],
                "data": base64::engine::general_purpose::STANDARD.encode(bytes),
            }),
            None => link(),
        });
    }
    out
}

/// A `file://` URI for a full path (what a URI may not hold, escaped).
pub fn file_uri(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    if !s.starts_with('/') {
        out.push('/');
    }
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasted_file_says_a_media_type_and_is_kept_with_a_plain_extension() {
        for ok in [
            "text/plain",
            "application/vnd.ms-excel",
            "image/svg+xml",
            "Text/CSV",
        ] {
            assert!(media_type(ok), "{ok}");
        }
        for bad in [
            "text",
            "/plain",
            "text/",
            "text/plain; charset=utf-8",
            "a/b/c",
            "té/x",
        ] {
            assert!(!media_type(bad), "{bad}");
        }
        assert_eq!(extension("Plan.PDF"), "pdf");
        assert_eq!(extension("archive.tar.gz"), "gz");
        for none in ["notes", "a.", "x.p/f", "x.toolongextension", "evil.p df"] {
            assert_eq!(extension(none), "bin", "{none}");
        }
    }

    #[test]
    fn a_path_becomes_a_file_uri_with_what_a_uri_may_not_hold_escaped() {
        assert_eq!(
            file_uri(Path::new("/w/my notes/ç.txt")),
            "file:///w/my%20notes/%C3%A7.txt"
        );
        assert_eq!(file_uri(Path::new("C:\\w\\a.txt")), "file:///C:/w/a.txt");
    }

    #[test]
    fn an_image_goes_as_a_link_to_an_agent_that_takes_none() {
        let a = json!({"kind": "image", "name": "p.png", "mimeType": "image/png",
            "path": "/nowhere/p.png", "size": 3});
        let b = blocks("look", std::slice::from_ref(&a), false);
        assert_eq!(b[0], json!({"type": "text", "text": "look"}));
        assert_eq!(
            b[1],
            json!({"type": "resource_link", "uri": "file:///nowhere/p.png", "name": "p.png",
                "mimeType": "image/png"})
        );
        // Taken, but its file gone: a link still.
        assert_eq!(blocks("look", &[a], true)[1]["type"], "resource_link");
    }

    #[test]
    fn what_goes_with_a_deleted_chat_is_only_the_images_it_alone_named() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("attachments");
        std::fs::create_dir_all(&kept).unwrap();
        let mine = kept.join("1-0-mine.png");
        let shared = kept.join("2-0-shared.png");
        let other = kept.join("3-0-other.png");
        for p in [&mine, &shared, &other] {
            std::fs::write(p, b"x").unwrap();
        }
        let users = dir.path().join("notes.png");
        std::fs::write(&users, b"x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&users, kept.join("4-0-link.png")).unwrap();
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let (m, sh, link) = (s(&mine), s(&shared), s(&kept.join("4-0-link.png")));
        let gone = |p: &str| p == m || p == sh || p == link;
        let named = |p: &str| p == sh;
        assert_eq!(left_over(dir.path(), gone, named), vec![mine]);
        assert_eq!(
            left_over(&dir.path().join("none"), |_| true, |_| false),
            Vec::<PathBuf>::new(),
            "no folder: nothing"
        );
    }
}
