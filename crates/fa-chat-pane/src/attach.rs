//! Images the page hands over for the next message: bridge v1's `attach.begin {name, mime,
//! size}` (a token back), `attach.chunk {token, seq, data}` (base64, in order) and `attach.end
//! {token}`; `chat.send {attachments: [token…]}` then takes them to the hub as faustiand's
//! `{name, mimeType, data}` (#449). Kept in memory until they are sent; nothing is written to the
//! disk here (the hub keeps an image's bytes).
//!
//! Only what the hub takes as an image: PNG, JPEG, GIF or WebP, at most [`MAX_IMAGE`] bytes, at
//! most [`MAX_KEPT`] at a time (the hub's own most for one message). A web page cannot know a
//! dropped file's path, and the hub takes other files only by their path, so they are not taken.

use s1_bridge::envelope::{Envelope, ErrorCode};
use serde_json::{Value, json};

/// The image types faustiand takes (`attachment_bad_type` for the others).
pub const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// faustiand's most for an image (`attachment_too_large`): 5 MiB.
pub const MAX_IMAGE: u64 = 5 * 1024 * 1024;

/// faustiand's most for one message (`attachment_too_many`), and so the most kept here.
pub const MAX_KEPT: usize = 10;

/// Why an image was not taken: the code the page reads in the reply's message (faustiand's
/// names for the same).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    BadType,
    TooLarge,
    TooMany,
    /// A token not given, or an image already ended.
    Unknown,
    /// Out of order, not base64, or more or less than it said.
    BadData,
}

impl Refused {
    pub fn code(self) -> &'static str {
        match self {
            Refused::BadType => "attachment_bad_type",
            Refused::TooLarge => "attachment_too_large",
            Refused::TooMany => "attachment_too_many",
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
    /// `attach.begin`: a token for an image of `mime` and `size` bytes.
    pub fn begin(&mut self, name: &str, mime: &str, size: u64) -> Result<String, Refused> {
        if !IMAGE_TYPES.contains(&mime) {
            return Err(Refused::BadType);
        }
        if size == 0 || size > MAX_IMAGE {
            return Err(Refused::TooLarge);
        }
        if self.images.len() >= MAX_KEPT {
            return Err(Refused::TooMany);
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
}
