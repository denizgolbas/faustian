//! A message's attachments (`chat.send` and `agent.start`'s `attachments`): files by their path,
//! and pasted ones by their bytes (`{name?, mimeType?, data}`, as a page that knows no path
//! gives them). As v2's `saveDropped`: what comes from outside the chat's folder is copied into
//! it, under `<folder>/.faustian/attachments/` (a folder that ignores itself in git: its own
//! `.gitignore` says `*`; the project's `.gitignore` is not touched), so the agent reads it in its
//! own folder: pasted bytes, and a file given by its path that is not in the folder (its content,
//! never a link to it; nothing else beside it is read). A file already in the folder is not
//! copied. Each copy has a safe name ([`safe_name`]: no folder in it, no `..`, no invisible or
//! control character), a number added when the name is taken, and only the user may read it;
//! none is executable.
//!
//! Pasted bytes of a type the agents take as an image (PNG, JPEG, GIF, WebP) are an image; any
//! other, and a file by its path, a file. Each may be at most the limit registry's
//! `chat.dropMax` ([`crate::limits::DROP_MAX`], 50 MB as v2's `MAX_DROP`). The message's user
//! item says each attachment (`attachments: [{kind, name, path, rel?, kept?, mimeType?,
//! size?}]`: `rel` its path from the chat's folder, `kept` when the hub made the copy) and is
//! saved with the chat. To the agent they go as ACP content blocks beside the text: a file as a
//! `resource_link` named by its path from the folder, an image as an `image` block with its
//! file's `uri` (as a `resource_link` to it when the agent takes no images, or when it is more
//! than [`MAX_IMAGE`], the most the model takes).
//!
//! One call is one frame of the hub's wire, at most 16 MiB of JSON with the base64 in it: a
//! page keeps a message's pasted bytes under about 11 MiB in all, or the call never comes.
//!
//! Refused, before anything is kept, with a code and args (as the folder refusals): too many
//! (`attachment_too_many {max}`), a file not there or not a full path (`attachment_missing
//! {path}`), a `mimeType` that is no media type (`attachment_bad_type {name, mimeType}`), not
//! base64 (`attachment_bad_data {name}`), too large (`attachment_too_large {name, size, max,
//! setting}`: `setting` the limit's key); one that could not be kept is `attachment_save_failed
//! {name, error}` (a `.faustian` or `attachments` there that is a link or no folder, too).
//!
//! What the hub copied goes with the chat that named it (`chat.forget`, [`left_over`]) unless
//! another chat still names it (a chat handed over says it in its transcript): only the files it
//! says it copied, only in that chat's own attachments folder, never through a link. Another file
//! there, and a file given by its path, are the user's own: never touched. (A chat of an older
//! hub kept its pasted bytes under the data root, `<root>/attachments/`: those go with it too.)

use crate::chats::Notice;
use base64::Engine as _;
use serde_json::{Value, json};
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The most an image may be to go as an image block (its bytes): 5 MiB, as the model takes; a
/// bigger one goes as a link to its file.
pub const MAX_IMAGE: u64 = 5 * 1024 * 1024;
/// The most attachments a message may have.
pub const MAX_COUNT: usize = 10;
/// Where in a chat's folder the hub keeps what it copies.
pub const KEPT: [&str; 2] = [".faustian", "attachments"];
/// The image types the agents take.
const IMAGE_TYPES: [(&str, &str); 4] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
];
/// v2's `DROP_EXT`: the ending of something pasted with no name of its own (a screenshot is only
/// `image/png`).
const DROP_EXT: [(&str, &str); 8] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/heic", "heic"),
    ("image/tiff", "tiff"),
    ("application/pdf", "pdf"),
    ("text/plain", "txt"),
];

/// Whether the refusal `code` is the hub's failing (not the caller's asking wrong).
pub fn failed(code: &str) -> bool {
    code == "attachment_save_failed"
}

/// A message's attachments checked, nothing kept yet ([`check`]); [`Asked::keep`] keeps them
/// once the chat's folder is known.
#[derive(Default)]
pub struct Asked(Vec<Checked>);

/// The attachments asked for (`list`, an array; none when absent), each at most `max` bytes:
/// checked, nothing written. Refused as the module says.
pub fn check(list: Option<&Value>, max: u64) -> Result<Asked, Notice> {
    let Some(list) = list.and_then(Value::as_array) else {
        return Ok(Asked::default());
    };
    if list.len() > MAX_COUNT {
        return Err(Notice::new(
            "attachment_too_many",
            json!({"max": MAX_COUNT}),
            format!("A message may have at most {MAX_COUNT} attachments."),
        ));
    }
    list.iter()
        .map(|a| check_one(a, max))
        .collect::<Result<_, _>>()
        .map(Asked)
}

/// [`check`], then [`Asked::keep`] in `folder`.
pub fn take(folder: &Path, list: Option<&Value>, max: u64) -> Result<Vec<Value>, Notice> {
    check(list, max)?.keep(folder)
}

impl Asked {
    /// The attachments as the user item says them, what comes from outside `folder` copied into
    /// it. One that cannot be kept: refused, and what was kept for the message goes.
    pub fn keep(self, folder: &Path) -> Result<Vec<Value>, Notice> {
        self.keep_noting(folder).map(|(items, _)| items)
    }

    /// [`Asked::keep`], and what the chat is told beside the message: a HEIC picture that went as
    /// it came (`attachment_not_converted`, [`heic`]).
    pub fn keep_noting(self, folder: &Path) -> Result<(Vec<Value>, Vec<Notice>), Notice> {
        let mut out: Vec<Value> = Vec::new();
        let mut notes = Vec::new();
        let undo = |out: &[Value]| drop_kept(folder, out);
        for c in self.0 {
            let kept = match c {
                Checked::Folder { path, name } => Ok(
                    json!({"kind": "file", "name": name, "path": path.to_string_lossy()}),
                ),
                Checked::File { path, name } => match within(folder, &path) {
                    Some(rel) => Ok(json!({"kind": "file", "name": name,
                        "path": path.to_string_lossy(), "rel": rel})),
                    None if heic::file_is(&path) => {
                        heic::copied(folder, &name, &path, &mut notes).map_err(|e| (name, e))
                    }
                    None => copy_in(folder, &name, "", &path)
                        .map(|(at, rel, size)| {
                            json!({"kind": "file", "name": name,
                                "path": at.to_string_lossy(), "rel": rel, "kept": true, "size": size})
                        })
                        .map_err(|e| (name, e)),
                },
                Checked::Pasted { name, bytes, .. } if heic::is(&bytes) => {
                    heic::pasted(folder, &name, &bytes, &mut notes).map_err(|e| (name, e))
                }
                Checked::Pasted {
                    name,
                    kind,
                    mime,
                    bytes,
                } => write_in(folder, &name, &mime, &bytes)
                    .map(|(at, rel)| {
                        json!({"kind": kind, "name": name, "mimeType": mime,
                            "path": at.to_string_lossy(), "rel": rel, "kept": true,
                            "size": bytes.len()})
                    })
                    .map_err(|e| (name, e)),
            };
            match kept {
                Ok(item) => out.push(item),
                Err((name, e)) => {
                    undo(&out);
                    return Err(save_failed(&name, &e));
                }
            }
        }
        Ok((out, notes))
    }
}

/// A HEIC (HEIF) picture: macOS keeps HDR screenshots so, even named `.jpg`, and the agents
/// cannot read one. As v2's `saveDropped`, one the hub copies (pasted bytes, a file from outside
/// the chat's folder) is turned into a real JPEG on macOS with its own `/usr/bin/sips` (no library
/// is added); the copy is `<name>.jpg`, pasted bytes then an image (`image/jpeg`), a file a file
/// whose type is `image/jpeg`. Where it cannot be (Windows and Linux have no such tool; `sips`
/// failing, or taking over [`heic::TIME`]) it is kept as it came, named `.heic` (a `.jpg` name
/// would say JPEG), as a file, and the chat is told so in words (`attachment_not_converted {name,
/// reason: no_converter|failed, error}`, `error` empty for no_converter); the message goes all
/// the same. A HEIC file already in the folder is not copied, so not turned either.
pub mod heic {
    use super::{Notice, Path, Value, copy_in, json, new_file, write_in};
    use std::io::Read as _;

    /// The most `sips` may take, as v2 gave it.
    pub const TIME: std::time::Duration = std::time::Duration::from_secs(30);

    /// v2's `isHeic`: an ISO media file whose brand is an image one, whatever it is called.
    pub fn is(bytes: &[u8]) -> bool {
        const BRANDS: [&[u8; 4]; 9] = [
            b"heic", b"heix", b"hevc", b"heim", b"heis", b"hevm", b"hevs", b"mif1", b"msf1",
        ];
        bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && BRANDS.iter().any(|b| &bytes[8..12] == *b)
    }

    /// Whether the file at `path` is a HEIC picture (by its first bytes).
    pub fn file_is(path: &Path) -> bool {
        let mut head = [0u8; 12];
        std::fs::File::open(path)
            .and_then(|mut f| f.read_exact(&mut head))
            .is_ok_and(|()| is(&head))
    }

    /// `name` with the extension `ext`, in place of its own.
    pub fn renamed(name: &str, ext: &str) -> String {
        let stem = match super::extension(name) {
            Some(e) => &name[..name.len() - e.len() - 1],
            None => name,
        };
        format!("{stem}.{ext}")
    }

    /// Pasted HEIC bytes: kept as they came (`.heic`), then turned into a JPEG beside it, which
    /// takes the place of what came. The user item's attachment.
    pub(super) fn pasted(
        folder: &Path,
        name: &str,
        bytes: &[u8],
        notes: &mut Vec<Notice>,
    ) -> std::io::Result<Value> {
        let (raw, raw_rel) = write_in(folder, &renamed(name, "heic"), "image/heic", bytes)?;
        let as_came = |raw: &Path| {
            json!({"kind": "file", "name": name, "mimeType": "image/heic",
                "path": raw.to_string_lossy(), "rel": raw_rel, "kept": true, "size": bytes.len()})
        };
        match converted(folder, name, &raw) {
            Ok(Some((at, rel, size))) => {
                let _ = std::fs::remove_file(&raw);
                Ok(
                    json!({"kind": "image", "name": name, "mimeType": "image/jpeg",
                    "path": at.to_string_lossy(), "rel": rel, "kept": true, "size": size}),
                )
            }
            Ok(None) => {
                notes.push(not_converted(name, None));
                Ok(as_came(&raw))
            }
            Err(e) => {
                notes.push(not_converted(name, Some(e)));
                Ok(as_came(&raw))
            }
        }
    }

    /// A HEIC file from outside the folder: a JPEG of it in the folder, else a copy (`.heic`).
    pub(super) fn copied(
        folder: &Path,
        name: &str,
        from: &Path,
        notes: &mut Vec<Notice>,
    ) -> std::io::Result<Value> {
        let why = match converted(folder, name, from) {
            Ok(Some((at, rel, size))) => {
                return Ok(
                    json!({"kind": "file", "name": name, "mimeType": "image/jpeg",
                    "path": at.to_string_lossy(), "rel": rel, "kept": true, "size": size}),
                );
            }
            Ok(None) => None,
            Err(e) => Some(e),
        };
        let (at, rel, size) = copy_in(folder, &renamed(name, "heic"), "", from)?;
        notes.push(not_converted(name, why));
        Ok(
            json!({"kind": "file", "name": name, "path": at.to_string_lossy(), "rel": rel,
            "kept": true, "size": size}),
        )
    }

    /// The JPEG of the HEIC picture at `from`, a new file in the chat's attachments folder named
    /// for `name`: its path, `rel` and size. `Ok(None)`: no converter here; `Err`: it failed (its
    /// half-made file gone), in the system's words.
    #[allow(clippy::type_complexity)]
    fn converted(
        folder: &Path,
        name: &str,
        from: &Path,
    ) -> Result<Option<(std::path::PathBuf, String, u64)>, String> {
        if !cfg!(target_os = "macos") {
            return Ok(None);
        }
        let (f, at, rel) =
            new_file(folder, &renamed(name, "jpg"), "image/jpeg").map_err(|e| e.to_string())?;
        drop(f);
        match to_jpeg(from, &at) {
            Ok(size) => Ok(Some((at, rel, size))),
            Err(e) => {
                let _ = std::fs::remove_file(&at);
                Err(e)
            }
        }
    }

    /// `sips` writes the JPEG of `from` over `to` (a private file made for it), at most [`TIME`];
    /// what it wrote must start as a JPEG does. Its size.
    fn to_jpeg(from: &Path, to: &Path) -> Result<u64, String> {
        let mut child = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "jpeg"])
            .arg(from)
            .arg("--out")
            .arg(to)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("sips did not start: {e}"))?;
        let until = std::time::Instant::now() + TIME;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if std::time::Instant::now() < until => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("sips took over {} s", TIME.as_secs()));
                }
                Err(e) => return Err(e.to_string()),
            }
        };
        if !status.success() {
            return Err(format!("sips could not read it ({status})"));
        }
        // sips writes a new file in its place: private again.
        #[cfg(unix)]
        std::fs::set_permissions(to, std::os::unix::fs::PermissionsExt::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        let mut head = [0u8; 3];
        std::fs::File::open(to)
            .and_then(|mut f| f.read_exact(&mut head))
            .map_err(|_| "sips wrote no picture".to_string())?;
        if head != [0xFF, 0xD8, 0xFF] {
            return Err("sips wrote no JPEG".into());
        }
        std::fs::metadata(to)
            .map(|m| m.len())
            .map_err(|e| e.to_string())
    }

    /// The chat's note that `name` went as it came: `why` the failure, `None` for no converter.
    fn not_converted(name: &str, why: Option<String>) -> Notice {
        match why {
            None => Notice::new(
                "attachment_not_converted",
                json!({"name": name, "reason": "no_converter", "error": ""}),
                format!(
                    "\"{name}\" is a HEIC picture, which the agents cannot read. Faustian turns one \
                     into a JPEG on macOS only, so it goes as a file."
                ),
            ),
            Some(error) => Notice::new(
                "attachment_not_converted",
                json!({"name": name, "reason": "failed", "error": error}),
                format!(
                    "\"{name}\" is a HEIC picture, which the agents cannot read, and it could not \
                     be turned into a JPEG, so it goes as a file."
                ),
            ),
        }
    }
}

fn save_failed(name: &str, e: &std::io::Error) -> Notice {
    Notice::new(
        "attachment_save_failed",
        json!({"name": name, "error": e.to_string()}),
        format!("\"{name}\" could not be kept: {e}"),
    )
}

/// The copies a deleted chat made (`attachments`, its user items' and waiting messages', in
/// `folder`, the chat's) that no other chat names (`named`), and what an older hub kept for it
/// under `root` (`gone`: the deleted chat names it): what goes with it. Only regular files the
/// hub says it copied, in that folder's own attachments folder reached through no link.
pub fn left_over<'a>(
    root: &Path,
    folder: &Path,
    attachments: impl Iterator<Item = &'a Value>,
    gone: impl Fn(&str) -> bool,
    named: impl Fn(&str) -> bool,
) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = attachments
        .filter_map(|a| own_copy(folder, a))
        .filter(|p| !named(&p.to_string_lossy()))
        .collect();
    out.sort();
    out.dedup();
    let Ok(dir) = std::fs::read_dir(root.join("attachments")) else {
        return out;
    };
    out.extend(
        dir.flatten()
            .filter(|d| d.file_type().is_ok_and(|t| t.is_file()))
            .map(|d| d.path())
            .filter(|p| {
                let s = p.to_string_lossy();
                gone(&s) && !named(&s)
            }),
    );
    out
}

/// Removes the copies [`Asked::keep`] made in `folder` for a message that was then not taken:
/// never a file given by its path.
pub fn drop_kept(folder: &Path, attachments: &[Value]) {
    for p in attachments.iter().filter_map(|a| own_copy(folder, a)) {
        let _ = std::fs::remove_file(p);
    }
}

/// The file of attachment `a` when the hub copied it into `folder`'s attachments folder: it
/// says `kept`, it is right in that folder (by name, its `rel` the same), that folder and
/// `.faustian` are no links, and it is a regular file (not a link).
fn own_copy(folder: &Path, a: &Value) -> Option<PathBuf> {
    if a["kept"] != true {
        return None;
    }
    let path = Path::new(a["path"].as_str()?);
    let dir = kept_dir(folder);
    let file = path.file_name()?;
    if path.parent() != Some(dir.as_path())
        || a["rel"].as_str() != Some(&rel_of(file.to_string_lossy().as_ref()))
    {
        return None;
    }
    let real_dir = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    let real_file = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
    (real_dir(&folder.join(KEPT[0])) && real_dir(&dir) && real_file).then(|| path.to_path_buf())
}

/// `<folder>/.faustian/attachments`.
fn kept_dir(folder: &Path) -> PathBuf {
    folder.join(KEPT[0]).join(KEPT[1])
}

/// A kept file's path from the chat's folder (`/` between, on every system: it is shown).
fn rel_of(file: &str) -> String {
    format!("{}/{}/{file}", KEPT[0], KEPT[1])
}

/// `path`'s place inside `folder` (`/` between), when it is in it (its real place: a link in
/// the folder to a file outside it is outside).
fn within(folder: &Path, path: &Path) -> Option<String> {
    let real = std::fs::canonicalize(path).ok()?;
    let base = std::fs::canonicalize(folder).ok()?;
    let rel = real.strip_prefix(&base).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

enum Checked {
    /// A folder given by its path: given as it is (nothing in it is read).
    Folder { path: PathBuf, name: String },
    /// A file given by its path.
    File { path: PathBuf, name: String },
    Pasted {
        name: String,
        /// `image` or `file`.
        kind: &'static str,
        mime: String,
        bytes: Vec<u8>,
    },
}

fn check_one(a: &Value, max: u64) -> Result<Checked, Notice> {
    if let Some(p) = a["path"].as_str() {
        let path = PathBuf::from(p);
        let missing = || {
            Notice::new(
                "attachment_missing",
                json!({"path": p}),
                format!("The file \"{p}\" is not there (or not a full path); attach it again."),
            )
        };
        if !path.is_absolute() {
            return Err(missing());
        }
        // What a link leads to: its content is what is copied.
        let meta = std::fs::metadata(&path).map_err(|_| missing())?;
        let name = path
            .file_name()
            .map_or_else(|| p.to_string(), |n| n.to_string_lossy().into_owned());
        if meta.is_dir() {
            return Ok(Checked::Folder { path, name });
        }
        if !meta.is_file() {
            return Err(missing());
        }
        if meta.len() > max {
            return Err(too_large(&name, meta.len(), max));
        }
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
    let kind = if IMAGE_TYPES.iter().any(|(m, _)| *m == mime) {
        "image"
    } else {
        "file"
    };
    let data = a["data"].as_str().unwrap_or("");
    // A size from the text first: a too large one is refused before it is decoded.
    let about = (data.len() / 4 * 3) as u64;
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
    if bytes.len() as u64 > max {
        return Err(too_large(&name, bytes.len() as u64, max));
    }
    Ok(Checked::Pasted {
        name,
        kind,
        mime,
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

/// A name's extension: letters and digits, at most 10, lower case; `None` for any other.
fn extension(name: &str) -> Option<String> {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| e.len() <= 10 && e.bytes().all(|b| b.is_ascii_alphanumeric()))
        .filter(|e| !e.is_empty())
}

fn too_large(name: &str, size: u64, max: u64) -> Notice {
    let setting = crate::limits::DROP_MAX.key;
    Notice::new(
        "attachment_too_large",
        json!({"name": name, "size": size, "max": max, "setting": setting}),
        format!(
            "\"{name}\" is {:.1} MB; it may be at most {} MB (the setting {setting}).",
            size as f64 / 1_048_576.0,
            max / 1_048_576
        ),
    )
}

/// The name a copy of `given` (a file's or a pasted one's name, of type `mime`; "" for none)
/// gets, as v2's `saveDropped` makes it: only its last part (no folder, no `..`), each run of
/// what is not a letter, a digit, `.`, `_` or `-` (a space, a control or invisible character)
/// one `-`, no `-` or `.` at its start and no `-` at its end, at most 80 characters; then its
/// extension (letters and digits; else the type's, v2's `DROP_EXT`). One left empty is
/// `pasted-<stamp>`; a name Windows keeps for a device (`con`, `nul`, `com1`…) gets a `_`
/// before it.
pub fn safe_name(given: &str, mime: &str, stamp: &str) -> String {
    let last = given.rsplit(['/', '\\']).next().unwrap_or("");
    let ext = extension(last);
    let stem = match &ext {
        Some(e) => &last[..last.len() - e.len() - 1],
        None => last,
    };
    let ext = ext.or_else(|| {
        DROP_EXT
            .iter()
            .find(|(m, _)| *m == mime)
            .map(|(_, e)| e.to_string())
    });
    let mut base = String::new();
    for c in stem.chars() {
        if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') {
            base.push(c);
        } else if !base.ends_with('-') {
            base.push('-');
        }
    }
    let base: String = base
        .trim_start_matches(['-', '.'])
        .trim_end_matches('-')
        .chars()
        .take(80)
        .collect();
    let mut base = if base.is_empty() {
        format!("pasted-{stamp}")
    } else {
        base
    };
    let device = |s: &str| {
        let s = s.to_ascii_lowercase();
        let s = s.split('.').next().unwrap_or("");
        matches!(s, "con" | "prn" | "aux" | "nul")
            || ((s.starts_with("com") || s.starts_with("lpt"))
                && s.len() == 4
                && s.as_bytes()[3].is_ascii_digit())
    };
    if device(&base) {
        base.insert(0, '_');
    }
    match ext {
        Some(e) => format!("{base}.{e}"),
        None => base,
    }
}

/// The chat's attachments folder, made when missing: `.faustian` and `attachments` each a real
/// folder (a link there, or a file, is refused: what is kept goes nowhere else), the latter
/// private, with its own `.gitignore` (`*`) unless it has one.
fn ready_dir(folder: &Path) -> std::io::Result<PathBuf> {
    let dot = folder.join(KEPT[0]);
    let dir = kept_dir(folder);
    for (d, private) in [(&dot, false), (&dir, true)] {
        match std::fs::symlink_metadata(d) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => {
                return Err(std::io::Error::other(format!(
                    "{} is not a folder",
                    d.display()
                )));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if private {
                    faustian_hub_life::paths::ensure_private_dir(d)?;
                } else {
                    std::fs::create_dir(d)?;
                }
            }
            Err(e) => return Err(e),
        }
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join(".gitignore"))
    {
        Ok(mut f) => f.write_all(b"*\n")?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    Ok(dir)
}

/// A new file in the chat's attachments folder named for `name` ([`safe_name`]; `-2`, `-3`… when
/// taken), made only here (never through a link left there), readable by the user alone and by
/// nobody runnable: the file, its full path and its `rel`.
fn new_file(
    folder: &Path,
    name: &str,
    mime: &str,
) -> std::io::Result<(std::fs::File, PathBuf, String)> {
    let dir = ready_dir(folder)?;
    let stamp = jiff::Zoned::now().strftime("%Y-%m-%d-%H-%M-%S").to_string();
    let file = safe_name(name, mime, &stamp);
    let (stem, ext) = match file.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (file.clone(), String::new()),
    };
    for n in 1..10_000 {
        let file = if n == 1 {
            file.clone()
        } else {
            format!("{stem}-{n}{ext}")
        };
        let path = dir.join(&file);
        let mut open = std::fs::OpenOptions::new();
        open.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
        match open.open(&path) {
            Ok(f) => return Ok((f, path, rel_of(&file))),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("every name is taken"))
}

/// Pasted bytes into the chat's attachments folder: its path and `rel`.
fn write_in(
    folder: &Path,
    name: &str,
    mime: &str,
    bytes: &[u8],
) -> std::io::Result<(PathBuf, String)> {
    let (mut f, path, rel) = new_file(folder, name, mime)?;
    if let Err(e) = f.write_all(bytes) {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok((path, rel))
}

/// The content of the file at `from` copied into the chat's attachments folder: its path, `rel`
/// and size.
fn copy_in(
    folder: &Path,
    name: &str,
    mime: &str,
    from: &Path,
) -> std::io::Result<(PathBuf, String, u64)> {
    let mut src = std::fs::File::open(from)?;
    let (mut f, path, rel) = new_file(folder, name, mime)?;
    match std::io::copy(&mut src, &mut f) {
        Ok(n) => Ok((path, rel, n)),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(e)
        }
    }
}

/// The message as ACP content blocks: its text, then each attachment (`images`: the agent
/// takes image blocks; an image that cannot be read, or more than [`MAX_IMAGE`], goes as a
/// link). A link is named by the file's path from the chat's folder when it has one.
pub fn blocks(text: &str, attachments: &[Value], images: bool) -> Vec<Value> {
    let mut out = vec![json!({"type": "text", "text": text})];
    for a in attachments {
        let name = a["rel"].as_str().or(a["name"].as_str()).unwrap_or("");
        let path = a["path"].as_str().unwrap_or("");
        let uri = file_uri(Path::new(path));
        let link = || {
            let mut l = json!({"type": "resource_link", "uri": uri, "name": name});
            if let Some(m) = a["mimeType"].as_str() {
                l["mimeType"] = json!(m);
            }
            l
        };
        let image = (images && a["kind"] == "image")
            .then(|| std::fs::read(path).ok())
            .flatten()
            .filter(|b| b.len() as u64 <= MAX_IMAGE);
        out.push(match image {
            Some(bytes) => json!({
                "type": "image",
                "mimeType": a["mimeType"],
                "data": base64::engine::general_purpose::STANDARD.encode(bytes),
                "uri": uri,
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
    fn a_heic_picture_is_known_by_its_bytes_and_renamed_for_what_it_is() {
        let with = |brand: &[u8; 4]| {
            let mut b = b"\0\0\0\x18ftyp".to_vec();
            b.extend_from_slice(brand);
            b.extend_from_slice(b"\0\0\0\0");
            b
        };
        for brand in [
            b"heic", b"heix", b"hevc", b"heim", b"heis", b"hevm", b"hevs", b"mif1", b"msf1",
        ] {
            assert!(heic::is(&with(brand)), "{}", String::from_utf8_lossy(brand));
        }
        // A video or a photo of another kind in the same box, a JPEG, too little.
        for other in [with(b"isom"), with(b"avif"), with(b"qt  ")] {
            assert!(!heic::is(&other));
        }
        assert!(!heic::is(b"\xFF\xD8\xFF\xE0\0\x10JFIF\0\x01\x01"));
        assert!(!heic::is(b"\0\0\0\x18ftypheic"[..11].as_ref()));
        // macOS saves an HDR screenshot as HEIC named .jpg: renamed for what it is.
        assert_eq!(
            heic::renamed("Screenshot 2026-12-28.jpg", "heic"),
            "Screenshot 2026-12-28.heic"
        );
        assert_eq!(heic::renamed("photo.HEIC", "jpg"), "photo.jpg");
        assert_eq!(heic::renamed("pasted file", "jpg"), "pasted file.jpg");
        assert_eq!(heic::renamed("a.tar.gz", "jpg"), "a.tar.jpg");
    }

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
        assert_eq!(extension("Plan.PDF").as_deref(), Some("pdf"));
        assert_eq!(extension("archive.tar.gz").as_deref(), Some("gz"));
        for none in ["notes", "a.", "x.p/f", "x.toolongextension", "evil.p df"] {
            assert_eq!(extension(none), None, "{none}");
        }
    }

    #[test]
    fn a_path_becomes_a_file_uri_with_what_a_uri_may_not_hold_escaped() {
        assert_eq!(
            file_uri(Path::new("/w/my notes/ç.txt")),
            "file:///w/my%20notes/%C3%A7.txt"
        );
        assert_eq!(file_uri(Path::new("C:\\w\\a.txt")), "file:///C:/w/a.txt");
        // A Windows temporary folder as its runner names it (an 8.3 short name): a path the
        // system opens as it is, kept so; `~` is no character a URI escapes.
        assert_eq!(
            file_uri(Path::new(
                "C:\\Users\\RUNNER~1\\AppData\\Local\\Temp\\.tmpJOugBW\\user\\.faustian\\attachments\\my-notes.txt"
            )),
            "file:///C:/Users/RUNNER~1/AppData/Local/Temp/.tmpJOugBW/user/.faustian/attachments/my-notes.txt"
        );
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
        // One the hub copied: named by its path from the folder; an image block says its file.
        let dir = tempfile::tempdir().unwrap();
        let (small, big) = (dir.path().join("s.png"), dir.path().join("b.png"));
        std::fs::write(&small, b"png").unwrap();
        std::fs::write(&big, vec![0u8; MAX_IMAGE as usize + 1]).unwrap();
        let copied = |p: &Path| {
            json!({"kind": "image", "name": "s.png", "mimeType": "image/png",
                "path": p.to_string_lossy(), "rel": ".faustian/attachments/s.png", "kept": true})
        };
        let b = blocks("look", &[copied(&small), copied(&big)], true);
        assert_eq!(
            (&b[1]["type"], &b[1]["uri"]),
            (&json!("image"), &json!(file_uri(&small)))
        );
        assert_eq!(
            (&b[2]["type"], &b[2]["name"]),
            (
                &json!("resource_link"),
                &json!(".faustian/attachments/s.png")
            ),
            "more than the model takes: a link"
        );
    }

    #[test]
    fn a_copy_is_named_safely_as_v2_names_it() {
        let n = |given: &str, mime: &str| safe_name(given, mime, "2026-12-28-10-00-00");
        assert_eq!(n("My notes (1).txt", ""), "My-notes-1.txt");
        assert_eq!(n("../../etc/passwd", ""), "passwd");
        assert_eq!(n("C:\\Users\\x\\shot.PNG", ""), "shot.png");
        assert_eq!(n("..", ""), "pasted-2026-12-28-10-00-00");
        assert_eq!(n("", "image/png"), "pasted-2026-12-28-10-00-00.png");
        assert_eq!(n(".env", ""), "env");
        assert_eq!(
            n("a\u{202e}gnp.exe", ""),
            "a-gnp.exe",
            "an invisible mark is no letter"
        );
        assert_eq!(
            n("a\u{0}b\nc\u{200b}.txt", ""),
            "a-b-c.txt",
            "nor a control character"
        );
        assert_eq!(
            n("çizim şeması.pdf", ""),
            "çizim-şeması.pdf",
            "letters of any language stay"
        );
        assert_eq!(n("notes", "text/plain"), "notes.txt");
        assert_eq!(n("data", "application/octet-stream"), "data");
        assert_eq!(n("con.txt", ""), "_con.txt");
        assert_eq!(n("COM1", ""), "_COM1");
        assert_eq!(n(&"x".repeat(100), "").chars().count(), 80);
    }

    #[test]
    fn a_copy_goes_in_the_chats_folder_which_ignores_itself_and_takes_a_free_name() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("work");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(".gitignore"), "target\n").unwrap();
        let outside = dir.path().join("out");
        std::fs::create_dir_all(&outside).unwrap();
        let notes = outside.join("my notes.txt");
        std::fs::write(&notes, "remember").unwrap();
        std::fs::write(outside.join("beside.txt"), "not read").unwrap();
        let inside = folder.join("in.txt");
        std::fs::write(&inside, "here").unwrap();
        let data = base64::engine::general_purpose::STANDARD.encode(b"png");
        let list = json!([{"path": notes.to_string_lossy()}, {"path": inside.to_string_lossy()},
            {"name": "my notes.txt", "mimeType": "text/plain", "data": data}]);
        let got = take(&folder, Some(&list), 1024).unwrap();
        let kept = folder.join(".faustian").join("attachments");
        assert_eq!(got[0]["rel"], ".faustian/attachments/my-notes.txt");
        assert_eq!(got[0]["kept"], true);
        assert_eq!(
            std::fs::read_to_string(kept.join("my-notes.txt")).unwrap(),
            "remember"
        );
        assert_eq!(
            got[1],
            json!({"kind": "file", "name": "in.txt", "path": inside.to_string_lossy(), "rel": "in.txt"}),
            "a file in the folder is not copied"
        );
        assert_eq!(
            got[2]["rel"], ".faustian/attachments/my-notes-2.txt",
            "a free name"
        );
        assert_eq!(
            std::fs::read_to_string(kept.join(".gitignore")).unwrap(),
            "*\n"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join(".gitignore")).unwrap(),
            "target\n"
        );
        let mut names: Vec<String> = std::fs::read_dir(&kept)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [".gitignore", "my-notes-2.txt", "my-notes.txt"],
            "nothing else"
        );
        // Too large for the most: refused, naming the setting.
        let big = take(&folder, Some(&list), 4).unwrap_err();
        assert_eq!(
            big.args,
            json!({"name": "my notes.txt", "size": 8, "max": 4, "setting": "chat.dropMax"})
        );
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_kept_through_a_link_and_only_the_hubs_own_copies_go() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("work");
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir_all(folder.join(".faustian")).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        let data = base64::engine::general_purpose::STANDARD.encode(b"png");
        let list = json!([{"name": "a.png", "mimeType": "image/png", "data": data}]);
        // The project's attachments folder a link out of it: refused, nothing written there.
        let kept = folder.join(".faustian").join("attachments");
        std::os::unix::fs::symlink(&elsewhere, &kept).unwrap();
        let no = take(&folder, Some(&list), 1024).unwrap_err();
        assert_eq!(no.code, "attachment_save_failed");
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
        std::fs::remove_file(&kept).unwrap();

        let got = take(&folder, Some(&list), 1024).unwrap();
        let mine = kept.join("a.png");
        std::fs::write(kept.join("users.png"), b"x").unwrap();
        let none = |_: &str| false;
        assert_eq!(
            left_over(dir.path(), &folder, got.iter(), none, none),
            vec![mine.clone()],
            "only its own copy"
        );
        // Named by another chat: it stays.
        let s = mine.to_string_lossy().into_owned();
        assert!(left_over(dir.path(), &folder, got.iter(), none, |p| p == s).is_empty());
        // A path it says it kept, outside its folder: not its.
        let mut forged = got[0].clone();
        forged["path"] = json!(elsewhere.join("a.png").to_string_lossy());
        std::fs::write(elsewhere.join("a.png"), b"x").unwrap();
        assert!(left_over(dir.path(), &folder, [&forged].into_iter(), none, none).is_empty());
        // Its copy made a link: not followed, not taken.
        std::fs::remove_file(&mine).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("a.png"), &mine).unwrap();
        assert!(left_over(dir.path(), &folder, got.iter(), none, none).is_empty());
        // Its folder made a link to one holding a file of the same name: not followed.
        std::fs::remove_file(&mine).unwrap();
        std::fs::rename(&kept, dir.path().join("moved")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &kept).unwrap();
        assert!(left_over(dir.path(), &folder, got.iter(), none, none).is_empty());
        drop_kept(&folder, &got);
        assert!(
            elsewhere.join("a.png").exists(),
            "never removed through the link"
        );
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
        let folder = dir.path().join("work");
        let no = std::iter::empty();
        assert_eq!(left_over(dir.path(), &folder, no, gone, named), vec![mine]);
        assert_eq!(
            left_over(
                &dir.path().join("none"),
                &folder,
                std::iter::empty(),
                |_| true,
                |_| false
            ),
            Vec::<PathBuf>::new(),
            "no folder: nothing"
        );
    }
}
