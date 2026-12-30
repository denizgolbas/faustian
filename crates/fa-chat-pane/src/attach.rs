//! Files the page hands over for the next message (pasted or dropped: a web page cannot know
//! their path): bridge v1's `attach.begin {name, mime, size}` (a token back), `attach.chunk
//! {token, seq, data}` (base64, in order) and `attach.end {token}`; `chat.send {attachments:
//! [token…]}` then takes them to the hub as faustiand's `{name, mimeType, data}` (#449, #470).
//! Kept in memory until they are sent; nothing is written to the disk here (the hub keeps the
//! bytes).
//!
//! Any type: the hub takes PNG, JPEG, GIF and WebP as images and any other as a file, each up to
//! its own most, which it says when it refuses one (`attachment_too_large {max}`); a type it
//! does not read as a media type it refuses too. One with no type goes as
//! `application/octet-stream`. Here: at most [`MAX_KEPT`] at a time (the hub's own most for one
//! message) and at most [`MAX_TOTAL`] bytes in all (one hub call is one frame of at most 16 MiB
//! of JSON, the base64 in it).
//!
//! A file picked with the page's "+" (`attach.pick`, the host's file picker) is kept by its full
//! path ([`Attachments::add_paths`]): ready at once, the page told with `attach.added`, and sent
//! as faustiand's `{path}`; the hub reads it then, so its bytes are not counted here. The hub
//! gives the agent such a file as a link, an image too, so the page is given no image type.
//!
//! An image taken off the page (its ✕) is dropped at once when the page says so (`attach.cancel`,
//! [`Attachments::cancel`]); one whole but not named when a message goes is dropped then
//! ([`Attachments::drop_ended`]), for a page that does not.

use s1_bridge::envelope::{Envelope, ErrorCode};
use serde_json::{Value, json};

/// faustiand's most for one message (`attachment_too_many`), and so the most kept here.
pub const MAX_KEPT: usize = 10;

/// The most bytes kept at a time: their base64 (a third more) and the rest of the call stay
/// under the hub's 16 MiB frame.
pub const MAX_TOTAL: u64 = 11 * 1024 * 1024;

/// Why a file was not taken: the code the page reads in the reply's message (faustiand's
/// names for the same).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// More than [`MAX_TOTAL`] bytes on its own.
    TooLarge,
    TooMany,
    /// More than [`MAX_TOTAL`] bytes in all.
    TooMuch,
    /// A token not given, or an image already ended.
    Unknown,
    /// Empty, out of order, not base64, or more or less than it said.
    BadData,
    /// A file given by its path that has nothing in it.
    Empty,
    /// A folder given by its path (its files are not taken one by one).
    Folder,
    /// A path with nothing there (or that cannot be read).
    Missing,
}

impl Refused {
    pub fn code(self) -> &'static str {
        match self {
            Refused::TooLarge => "attachment_too_large",
            Refused::TooMany => "attachment_too_many",
            Refused::TooMuch => "attachment_total_too_large",
            Refused::Unknown => "attachment_unknown",
            Refused::BadData => "attachment_bad_data",
            Refused::Empty => "attachment_empty",
            Refused::Folder => "attachment_folder",
            Refused::Missing => "attachment_missing",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Image {
    token: String,
    name: String,
    mime: String,
    size: u64,
    /// The base64 text so far; every chunk but the last is a whole number of 3-byte groups, so
    /// the pieces join into one.
    data: String,
    /// Bytes so far.
    got: u64,
    next_seq: u64,
    ended: bool,
    /// Kept by its full path (picked), not by its bytes.
    path: Option<String>,
}

/// What is at a path the host was given: a file's size, or why it is not taken.
pub type Found = Result<u64, Refused>;

/// What is at `path` (its metadata read; the file is not opened): a file's size, a folder, or
/// nothing that can be read.
pub fn found(path: &str) -> Found {
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => Err(Refused::Folder),
        Ok(m) => Ok(m.len()),
        Err(_) => Err(Refused::Missing),
    }
}

/// The images being handed over and those ready for the next message.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Attachments {
    images: Vec<Image>,
    next: u32,
}

impl Attachments {
    /// `attach.begin`: a token for a file of `mime` (none: `application/octet-stream`) and
    /// `size` bytes.
    pub fn begin(&mut self, name: &str, mime: &str, size: u64) -> Result<String, Refused> {
        if size == 0 {
            return Err(Refused::BadData);
        }
        if size > MAX_TOTAL {
            return Err(Refused::TooLarge);
        }
        let mime = match mime.trim() {
            "" => "application/octet-stream",
            m => m,
        };
        if self.images.len() >= MAX_KEPT {
            return Err(Refused::TooMany);
        }
        if self.bytes() + size > MAX_TOTAL {
            return Err(Refused::TooMuch);
        }
        self.next += 1;
        let token = format!("a{}", self.next);
        self.images.push(Image {
            token: token.clone(),
            name: name.chars().take(255).collect(),
            mime: mime.into(),
            size,
            data: String::new(),
            got: 0,
            next_seq: 0,
            ended: false,
            path: None,
        });
        Ok(token)
    }

    /// A file the host read itself (the clipboard's picture after the page's `clip.readFiles`,
    /// on Linux): kept whole and ready at once, within the limits of one handed over
    /// ([`Self::begin`], refused with the same codes). Its `{name, mime, size, token}`, as
    /// `attach.added` gives a file.
    pub fn add_bytes(&mut self, name: &str, mime: &str, bytes: &[u8]) -> Result<Value, Refused> {
        let size = bytes.len() as u64;
        let token = self.begin(name, mime, size)?;
        let img = self
            .images
            .last_mut()
            .expect("begin keeps the image it gives a token for");
        img.data = base64(bytes);
        img.got = size;
        img.ended = true;
        Ok(json!({ "name": img.name, "mime": img.mime, "size": size, "token": token }))
    }

    /// The bytes kept (handed over, not picked by their path).
    fn bytes(&self) -> u64 {
        self.images
            .iter()
            .filter(|i| i.path.is_none())
            .map(|i| i.size)
            .sum()
    }

    /// Files the host was given by their full path (the system's picker after the page's
    /// `attach.pick`), each with what [`found`] found there: a file is ready at once, sent as
    /// `{path}`; a folder, nothing, or an empty file is not taken, nor those past [`MAX_KEPT`].
    /// The page's `attach.added` (`{files: [{name, mime, size, token}], refused?}`, the code of
    /// why one was not taken), none when nothing was given.
    pub fn add_paths(&mut self, files: &[(String, Found)]) -> Option<Envelope> {
        let mut added = Vec::new();
        let mut refused = None;
        for (path, found) in files {
            let size = match *found {
                Ok(0) => Err(Refused::Empty),
                other => other,
            };
            let size = match size {
                Ok(size) => size,
                Err(why) => {
                    refused = Some(why.code());
                    continue;
                }
            };
            if self.images.len() >= MAX_KEPT {
                refused = Some(Refused::TooMany.code());
                break;
            }
            let name: String = path
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(path)
                .chars()
                .take(255)
                .collect();
            self.next += 1;
            let token = format!("a{}", self.next);
            added.push(json!({ "name": name, "mime": "", "size": size, "token": token }));
            self.images.push(Image {
                token,
                name,
                mime: String::new(),
                size,
                data: String::new(),
                got: size,
                next_seq: 0,
                ended: true,
                path: Some(path.clone()),
            });
        }
        if files.is_empty() {
            return None;
        }
        let mut b = json!({ "files": added });
        if let Some(code) = refused {
            b["refused"] = json!(code);
        }
        Some(Envelope::event("attach.added", Some(b)))
    }

    /// `attach.chunk`: the next piece of base64. A wrong one drops the image.
    pub fn chunk(&mut self, token: &str, seq: u64, data: &str) -> Result<(), Refused> {
        let at = self
            .images
            .iter()
            .position(|i| i.token == token && !i.ended)
            .ok_or(Refused::Unknown)?;
        let img = &mut self.images[at];
        let whole = img.data.ends_with('=');
        let bytes = decoded_len(data);
        let fits = bytes.is_some_and(|b| img.got + b <= img.size);
        if seq != img.next_seq || whole || !fits {
            self.images.remove(at);
            return Err(Refused::BadData);
        }
        let img = &mut self.images[at];
        img.data.push_str(data);
        img.got += bytes.unwrap_or(0);
        img.next_seq += 1;
        Ok(())
    }

    /// `attach.end`: the image is whole, ready for the next message.
    pub fn end(&mut self, token: &str) -> Result<(), Refused> {
        let at = self
            .images
            .iter()
            .position(|i| i.token == token && !i.ended)
            .ok_or(Refused::Unknown)?;
        if self.images[at].got != self.images[at].size {
            self.images.remove(at);
            return Err(Refused::BadData);
        }
        self.images[at].ended = true;
        Ok(())
    }

    /// The page's `attach.begin`, `attach.chunk` or `attach.end` request answered (an image
    /// refused says why by its code, in the error's message); `None` for another envelope.
    /// `attach.end` answers no path: the hub keeps the image once its message goes.
    pub fn answer(&mut self, env: &Envelope) -> Option<Envelope> {
        if !env.is_request() {
            return None;
        }
        let b = env.b.as_ref().unwrap_or(&Value::Null);
        let token = b["token"].as_str().unwrap_or("");
        Some(match env.t.as_str() {
            "attach.begin" => match self.begin(
                b["name"].as_str().unwrap_or(""),
                b["mime"].as_str().unwrap_or(""),
                b["size"].as_u64().unwrap_or(0),
            ) {
                Ok(token) => Envelope::reply_ok(env, &env.t, Some(json!({ "token": token }))),
                Err(why) => Envelope::reply_err(env, ErrorCode::Denied, Some(why.code())),
            },
            "attach.chunk" => match self.chunk(
                token,
                b["seq"].as_u64().unwrap_or(u64::MAX),
                b["data"].as_str().unwrap_or(""),
            ) {
                Ok(()) => Envelope::reply_ok(env, &env.t, Some(json!({}))),
                Err(why) => Envelope::reply_err(env, ErrorCode::BadBody, Some(why.code())),
            },
            "attach.end" => match self.end(token) {
                Ok(()) => Envelope::reply_ok(env, &env.t, Some(json!({ "path": "" }))),
                Err(why) => Envelope::reply_err(env, ErrorCode::BadBody, Some(why.code())),
            },
            _ => return None,
        })
    }

    /// The name an image was handed over with, while it is kept.
    pub fn name(&self, token: &str) -> Option<&str> {
        self.images
            .iter()
            .find(|i| i.token == token)
            .map(|i| i.name.as_str())
    }

    /// The ended images `tokens` name, as faustiand's `attachments` (`{name, mimeType, data}`;
    /// `{path}` for one picked),
    /// still kept (for a call that may fail and be asked again); a token not known or not ended
    /// is left out.
    pub fn get(&self, tokens: &[&str]) -> Vec<Value> {
        tokens
            .iter()
            .enumerate()
            .filter(|(n, t)| !tokens[..*n].contains(t))
            .filter_map(|(_, t)| self.images.iter().find(|i| i.token == *t && i.ended))
            .map(|img| match &img.path {
                Some(path) => json!({ "path": path }),
                None => json!({ "name": img.name, "mimeType": img.mime, "data": img.data }),
            })
            .collect()
    }

    /// [`Self::get`], the images taken out.
    pub fn take(&mut self, tokens: &[&str]) -> Vec<Value> {
        let out = self.get(tokens);
        self.images
            .retain(|i| !(i.ended && tokens.contains(&i.token.as_str())));
        out
    }

    /// `attach.cancel`: the image dropped, whole or not (taken off the page).
    pub fn cancel(&mut self, token: &str) {
        self.images.retain(|i| i.token != token);
    }

    /// The whole ones dropped: once a message went with those it named, the others were taken
    /// off the page. One still being handed over stays.
    pub fn drop_ended(&mut self) {
        self.images.retain(|i| !i.ended);
    }

    /// How many are kept (being handed over or ready).
    pub fn len(&self) -> usize {
        self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }
}

/// `bytes` as base64 (the standard alphabet, padded), as a page's chunks give them.
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let n = group
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= group.len() {
                char::from(ABC[((n >> (18 - 6 * i)) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// The bytes `text` decodes to, if it is base64 (padding only at its end); `None` otherwise.
fn decoded_len(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.is_empty() || !b.len().is_multiple_of(4) {
        return None;
    }
    let pad = b.iter().rev().take_while(|&&c| c == b'=').count();
    if pad > 2 {
        return None;
    }
    let body = &b[..b.len() - pad];
    if !body
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/')
    {
        return None;
    }
    Some((b.len() / 4 * 3 - pad) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 4648's examples.
    #[test]
    fn bytes_are_written_as_base64() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xbf]), "+/+/");
    }

    /// The clipboard's picture the host read itself is ready at once and goes with the message
    /// as pasted bytes; within the same limits as one handed over, refused with the same codes.
    #[test]
    fn a_picture_the_host_read_is_ready_within_the_same_limits() {
        let mut a = Attachments::default();
        let png = [0x89, b'P', b'N', b'G'];
        let file = a.add_bytes("image.png", "image/png", &png).unwrap();
        let token = file["token"].as_str().unwrap().to_string();
        assert_eq!(
            file,
            json!({"name": "image.png", "mime": "image/png", "size": 4, "token": token})
        );
        assert_eq!(
            a.take(&[token.as_str()]),
            [json!({"name": "image.png", "mimeType": "image/png", "data": "iVBORw=="})]
        );
        assert_eq!(
            a.add_bytes("e.png", "image/png", &[]),
            Err(Refused::BadData)
        );
        let big = vec![0u8; MAX_TOTAL as usize + 1];
        assert_eq!(
            a.add_bytes("b.png", "image/png", &big)
                .map_err(Refused::code),
            Err("attachment_too_large")
        );
        let half = vec![0u8; MAX_TOTAL as usize / 2 + 1];
        a.add_bytes("h.png", "image/png", &half).unwrap();
        assert_eq!(
            a.add_bytes("h.png", "image/png", &half)
                .map_err(Refused::code),
            Err("attachment_total_too_large")
        );
        let mut a = Attachments::default();
        for _ in 0..MAX_KEPT {
            a.add_bytes("i.png", "image/png", &png).unwrap();
        }
        assert_eq!(
            a.add_bytes("i.png", "image/png", &png)
                .map_err(Refused::code),
            Err("attachment_too_many")
        );
    }

    #[test]
    fn base64_lengths_are_read() {
        assert_eq!(decoded_len("AAAA"), Some(3));
        assert_eq!(decoded_len("AAA="), Some(2));
        assert_eq!(decoded_len("AA=="), Some(1));
        assert_eq!(decoded_len("A==="), None);
        assert_eq!(decoded_len("AAA"), None);
        assert_eq!(decoded_len("AA=A"), None);
        assert_eq!(decoded_len("AA*A"), None);
        assert_eq!(decoded_len(""), None);
    }

    /// An image is read without being taken (for a call that may fail), taken once, and named
    /// once however often its token comes; only the page's requests are answered.
    #[test]
    fn an_image_is_read_kept_and_taken_once() {
        let mut a = Attachments::default();
        let ask = |t: &str, b: Value| Envelope::request(t, 1, Some(b));
        let begun = a
            .answer(&ask(
                "attach.begin",
                json!({"name": "a.png", "mime": "image/png", "size": 1}),
            ))
            .unwrap();
        let token = begun.b.unwrap()["token"].as_str().unwrap().to_string();
        assert_eq!(a.name(&token), Some("a.png"));
        let chunk = json!({"token": token, "seq": 0, "data": "AQ=="});
        assert_eq!(
            a.answer(&ask("attach.chunk", chunk)).unwrap().ok,
            Some(true)
        );
        // An event, or another request, is not this one's to answer.
        let event = Envelope::event("attach.end", Some(json!({"token": token})));
        assert!(a.answer(&event).is_none());
        assert!(a.answer(&ask("chat.send", json!({}))).is_none());
        assert_eq!(a.get(&[&token]), Vec::<Value>::new(), "not whole yet");
        let end = a
            .answer(&ask("attach.end", json!({"token": token})))
            .unwrap();
        assert_eq!(end.ok, Some(true));
        let image = json!({"name": "a.png", "mimeType": "image/png", "data": "AQ=="});
        assert_eq!(a.get(&[&token, &token]), vec![image.clone()]);
        assert_eq!(a.len(), 1, "read, still kept");
        assert_eq!(a.take(&[&token, "nope"]), vec![image]);
        assert!(a.is_empty() && a.take(&[&token]).is_empty());
        let late = a
            .answer(&ask("attach.end", json!({"token": token})))
            .unwrap();
        assert_eq!(late.ok, Some(false));
    }

    /// At most [`MAX_TOTAL`] bytes are kept; the whole ones are dropped once a message went, one
    /// still being handed over stays.
    #[test]
    fn the_bytes_kept_have_a_most_and_the_whole_ones_go_with_the_message() {
        const FIVE: u64 = 5 * 1024 * 1024;
        let mut a = Attachments::default();
        a.begin("big.png", "image/png", FIVE).unwrap();
        a.begin("big2.png", "image/png", FIVE).unwrap();
        assert_eq!(
            a.begin("big3.png", "image/png", FIVE),
            Err(Refused::TooMuch)
        );
        assert_eq!(Refused::TooMuch.code(), "attachment_total_too_large");
        a.begin("fits.png", "image/png", MAX_TOTAL - 2 * FIVE)
            .unwrap();
        assert_eq!(a.begin("one.png", "image/png", 1), Err(Refused::TooMuch));

        let mut a = Attachments::default();
        let whole = |a: &mut Attachments| {
            let t = a.begin("a.png", "image/png", 3).unwrap();
            a.chunk(&t, 0, "AQID").unwrap();
            a.end(&t).unwrap();
            t
        };
        let (t1, t2) = (whole(&mut a), whole(&mut a));
        let going = a.begin("going.png", "image/png", 3).unwrap();
        assert_eq!(a.take(&[&t1]).len(), 1);
        a.drop_ended();
        assert!(a.name(&t2).is_none(), "taken off the page, so dropped");
        assert_eq!(a.name(&going), Some("going.png"), "still being handed over");
    }

    /// Any type is taken (the hub says what it will not keep); one with no type goes as
    /// `application/octet-stream`; an empty one, or one larger than all may be, is not.
    #[test]
    fn a_file_of_any_type_is_taken() {
        let mut a = Attachments::default();
        let whole = |a: &mut Attachments, name: &str, mime: &str| {
            let t = a.begin(name, mime, 3).unwrap();
            a.chunk(&t, 0, "AQID").unwrap();
            a.end(&t).unwrap();
            t
        };
        let pdf = whole(&mut a, "notes.pdf", "application/pdf");
        let odd = whole(&mut a, "blob", " ");
        let sent = a.take(&[&pdf, &odd]);
        assert_eq!(sent[0]["mimeType"], "application/pdf");
        assert_eq!(sent[1]["mimeType"], "application/octet-stream");
        assert_eq!(a.begin("empty.txt", "text/plain", 0), Err(Refused::BadData));
        assert_eq!(
            a.begin("big.bin", "", MAX_TOTAL + 1),
            Err(Refused::TooLarge)
        );
    }

    #[test]
    fn a_picked_file_goes_by_its_path_and_its_bytes_are_not_kept() {
        let mut a = Attachments::default();
        let big = 50 * 1024 * 1024;
        let added = a
            .add_paths(&[
                ("/w/docs/notes.pdf".into(), Ok(big)),
                ("/w/Shot.PNG".into(), Ok(8)),
            ])
            .unwrap();
        assert_eq!(added.t, "attach.added");
        assert_eq!(
            added.b.unwrap(),
            json!({"files": [
                {"name": "notes.pdf", "mime": "", "size": big, "token": "a1"},
                {"name": "Shot.PNG", "mime": "", "size": 8, "token": "a2"}
            ]})
        );
        // Its bytes do not go with the call: a pasted one still fits beside it.
        let pasted = a.begin("b.txt", "text/plain", MAX_TOTAL).unwrap();
        a.chunk(&pasted, 0, "AAAA").ok();
        assert_eq!(
            a.get(&["a1", "a2"]),
            vec![
                json!({"path": "/w/docs/notes.pdf"}),
                json!({"path": "/w/Shot.PNG"})
            ]
        );
        assert_eq!(a.name("a1"), Some("notes.pdf"));
        // Taken off the page, it goes; sent, it leaves.
        a.cancel("a2");
        assert_eq!(a.take(&["a1"]), vec![json!({"path": "/w/docs/notes.pdf"})]);
        assert!(a.get(&["a1"]).is_empty());
        assert_eq!(a.add_paths(&[]), None);
    }

    #[test]
    fn no_more_files_are_picked_than_a_message_takes() {
        let mut a = Attachments::default();
        let many: Vec<(String, Found)> = (0..MAX_KEPT + 2)
            .map(|n| (format!("/w/{n}.txt"), Ok(1)))
            .collect();
        let b = a.add_paths(&many).unwrap().b.unwrap();
        assert_eq!(b["files"].as_array().unwrap().len(), MAX_KEPT);
        assert_eq!(b["refused"], "attachment_too_many");
        assert_eq!(a.len(), MAX_KEPT);
        let b = a.add_paths(&many[..1]).unwrap().b.unwrap();
        assert_eq!(b, json!({"files": [], "refused": "attachment_too_many"}));
    }

    #[test]
    fn a_folder_nothing_or_an_empty_file_is_not_taken_by_its_path() {
        let dir = std::env::temp_dir().join(format!("fa-chat-pane-found-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.txt");
        std::fs::write(&file, "abc").unwrap();
        let at = |p: &std::path::Path| p.display().to_string();
        assert_eq!(found(&at(&file)), Ok(3));
        assert_eq!(found(&at(&dir)), Err(Refused::Folder));
        assert_eq!(found(&at(&dir.join("none"))), Err(Refused::Missing));
        std::fs::remove_dir_all(&dir).unwrap();

        let mut a = Attachments::default();
        let b = a
            .add_paths(&[
                ("/w".into(), Err(Refused::Folder)),
                ("/w/a.txt".into(), Ok(3)),
            ])
            .unwrap()
            .b
            .unwrap();
        assert_eq!(b["files"][0]["name"], "a.txt");
        assert_eq!(b["refused"], "attachment_folder");
        let b = a
            .add_paths(&[("/w/e.txt".into(), Ok(0))])
            .unwrap()
            .b
            .unwrap();
        assert_eq!(b, json!({"files": [], "refused": "attachment_empty"}));
        let b = a
            .add_paths(&[("/w/gone".into(), Err(Refused::Missing))])
            .unwrap()
            .b
            .unwrap();
        assert_eq!(b["refused"], "attachment_missing");
        assert_eq!(a.len(), 1);
    }
}
