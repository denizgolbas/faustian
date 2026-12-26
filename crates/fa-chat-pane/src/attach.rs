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
}

impl Refused {
    pub fn code(self) -> &'static str {
        match self {
            Refused::TooLarge => "attachment_too_large",
            Refused::TooMany => "attachment_too_many",
            Refused::TooMuch => "attachment_total_too_large",
            Refused::Unknown => "attachment_unknown",
            Refused::BadData => "attachment_bad_data",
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
        if self.images.iter().map(|i| i.size).sum::<u64>() + size > MAX_TOTAL {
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
        });
        Ok(token)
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

    /// The ended images `tokens` name, as faustiand's `attachments` (`{name, mimeType, data}`),
    /// still kept (for a call that may fail and be asked again); a token not known or not ended
    /// is left out.
    pub fn get(&self, tokens: &[&str]) -> Vec<Value> {
        tokens
            .iter()
            .enumerate()
            .filter(|(n, t)| !tokens[..*n].contains(t))
            .filter_map(|(_, t)| self.images.iter().find(|i| i.token == *t && i.ended))
            .map(|img| json!({ "name": img.name, "mimeType": img.mime, "data": img.data }))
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
}
