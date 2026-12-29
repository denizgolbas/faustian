//! Scrubbing: runs before a report is written to disk (plan §3.10, "Privacy and consent").
//!
//! - the home folder becomes `~`, and a user name in a path becomes `<user>`;
//! - token shapes (`sk-…`, `ghp_…`, JWTs, long base64) and e-mail addresses become `<redacted>`;
//! - values the app names as secret (the login name, the signed-in accounts) become `<redacted>`;
//! - a URL loses its query.
//!
//! In a minidump the same things are overwritten in place, as UTF-8 and as UTF-16LE.
//!
//! This is the spike's version of the rule; the redaction test with real chat text is REL-1.9.

#[derive(Debug, Clone, Default)]
pub struct Scrubber {
    /// Home folder spellings to remove, longest first.
    homes: Vec<String>,
    /// The home folder's own name (the user name), if it is long enough to search for alone.
    name: Option<String>,
    /// Exact values to remove: the login name, account names. Longest first.
    secrets: Vec<String>,
    /// `Scrubber::none()`: leave everything as it is.
    off: bool,
}

/// A user name shorter than this is not searched for on its own: it would hit unrelated bytes.
const MIN_NAME_LEN: usize = 4;

const USER_ROOTS: [&str; 6] = [
    "/Users/",
    "/home/",
    "\\Users\\",
    "\\\\Users\\\\",
    "/users/",
    "\\users\\",
];

impl Scrubber {
    pub fn new(home: Option<&str>) -> Self {
        let mut homes = Vec::new();
        let mut name = None;
        if let Some(h) = home.map(|h| h.trim_end_matches(['/', '\\'])).filter(|h| h.len() > 1) {
            homes.push(h.to_string());
            name = h
                .rsplit(['/', '\\'])
                .next()
                .filter(|n| n.chars().count() >= MIN_NAME_LEN)
                .map(str::to_owned);
            // The same path as it appears inside JSON (escaped backslashes) and with `/`.
            for alt in [h.replace('\\', "\\\\"), h.replace('\\', "/")] {
                if !homes.contains(&alt) {
                    homes.push(alt);
                }
            }
        }
        homes.sort_by_key(|h| std::cmp::Reverse(h.len()));
        Self {
            homes,
            name,
            ..Self::default()
        }
    }

    /// The home folder from `HOME` (`USERPROFILE` on Windows) and the login name from `USER`
    /// (`USERNAME`), which need not be the home folder's name.
    pub fn from_env() -> Self {
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
        let mut s = Self::new(home.as_deref());
        if let Ok(user) = std::env::var("USER").or_else(|_| std::env::var("USERNAME")) {
            s = s.with_secret(&user);
        }
        s
    }

    /// Also remove this exact value (an account name, a login name). Values shorter than
    /// `MIN_NAME_LEN` are skipped: in binary data they would hit unrelated bytes.
    pub fn with_secret(mut self, value: &str) -> Self {
        let v = value.trim();
        if v.chars().count() >= MIN_NAME_LEN && self.name.as_deref() != Some(v) && !self.secrets.iter().any(|s| s == v)
        {
            self.secrets.push(v.to_string());
            self.secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        }
        self
    }

    /// A scrubber that keeps everything. Only for a checker's red run, which must show that the
    /// check sees what scrubbing removes; an app never builds this.
    pub fn none() -> Self {
        Self {
            off: true,
            ..Self::default()
        }
    }

    /// Scrub text (a whole serialized report).
    pub fn text(&self, input: &str) -> String {
        if self.off {
            return input.to_string();
        }
        let mut s = input.to_string();
        for h in &self.homes {
            s = s.replace(h.as_str(), "~");
        }
        for v in &self.secrets {
            s = s.replace(v.as_str(), "<redacted>");
        }
        s = scrub_user_dirs(&s);
        scrub_words(&s)
    }

    /// Overwrite the home path inside binary data (a minidump), as UTF-8 and as UTF-16LE, with a
    /// same-length filler so that no offset in the file moves. Returns how many were replaced.
    ///
    /// Stack memory also holds **fragments** of the path: a buffer that once held it and was
    /// partly reused (seen on Linux: `…06/home-name/bin/app`). The whole path does not match
    /// those, so the home folder's own name is overwritten wherever it still appears.
    ///
    /// Then the exact secrets, and every run of word characters that has the shape of a token or
    /// an e-mail address (`is_token`, `is_email`).
    pub fn binary(&self, data: &mut [u8]) -> usize {
        if self.off {
            return 0;
        }
        let mut count = 0;
        for h in &self.homes {
            let utf8 = h.as_bytes().to_vec();
            let utf16: Vec<u8> = h.encode_utf16().flat_map(u16::to_le_bytes).collect();
            count += overwrite(data, &utf8, 1, 1);
            count += overwrite(data, &utf16, 2, 1);
        }
        if let Some(n) = &self.name {
            let utf16: Vec<u8> = n.encode_utf16().flat_map(u16::to_le_bytes).collect();
            count += overwrite(data, n.as_bytes(), 1, 0);
            count += overwrite(data, &utf16, 2, 0);
        }
        for v in &self.secrets {
            let utf16: Vec<u8> = v.encode_utf16().flat_map(u16::to_le_bytes).collect();
            count += overwrite(data, v.as_bytes(), 1, 0);
            count += overwrite(data, &utf16, 2, 0);
        }
        count + overwrite_shapes(data, 1) + overwrite_shapes(data, 2)
    }
}

/// Overwrite with `x` every run of word characters (ASCII, `unit` bytes each, UTF-16LE when 2)
/// that looks like a token or an e-mail address. Returns how many runs were overwritten.
fn overwrite_shapes(data: &mut [u8], unit: usize) -> usize {
    let char_at = |data: &[u8], i: usize| -> Option<char> {
        let c = *data.get(i)? as char;
        let rest_zero = (1..unit).all(|k| data.get(i + k) == Some(&0));
        (rest_zero && (is_word_char(c) || c == '@')).then_some(c)
    };
    let mut count = 0;
    let mut i = 0;
    while i < data.len() {
        let Some(first) = char_at(data, i) else {
            i += 1;
            continue;
        };
        let mut word = String::from(first);
        let mut end = i + unit;
        while let Some(c) = char_at(data, end) {
            word.push(c);
            end += unit;
        }
        if word.len() >= 6 && (is_token(&word) || is_email(&word)) {
            for k in (i..end).step_by(unit) {
                data[k] = b'x';
            }
            count += 1;
        }
        i = end;
    }
    count
}

/// Replace every `needle` by a filler of the same length: the first `keep` characters stay (so a
/// path still starts with its separator), the rest become `x`. `unit` is the bytes per character.
fn overwrite(data: &mut [u8], needle: &[u8], unit: usize, keep: usize) -> usize {
    if needle.len() < 2 * unit || data.len() < needle.len() {
        return 0;
    }
    let mut count = 0;
    let mut i = 0;
    while i + needle.len() <= data.len() {
        if data[i..i + needle.len()] == *needle {
            for k in (keep * unit..needle.len()).step_by(unit) {
                data[i + k] = b'x';
                for extra in 1..unit {
                    data[i + k + extra] = 0;
                }
            }
            count += 1;
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

/// `/Users/name/…` → `/Users/<user>/…` for homes other than the current one.
fn scrub_user_dirs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    'outer: while !rest.is_empty() {
        for root in USER_ROOTS {
            if let Some(after) = rest.strip_prefix(root) {
                let end = after.find(|c: char| matches!(c, '/' | '\\' | '"' | '\'' | ':') || c.is_whitespace());
                let name = &after[..end.unwrap_or(after.len())];
                out.push_str(root);
                if name.is_empty() || name == "<user>" || name == "Shared" {
                    out.push_str(name);
                } else {
                    out.push_str("<user>");
                }
                rest = &after[name.len()..];
                continue 'outer;
            }
        }
        let c = rest.chars().next().expect("not empty");
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+' | '.')
}

/// `local@domain.tld`: a local part, one `@`, and a domain with a dot and a letter-only end.
fn is_email(word: &str) -> bool {
    let w = word.trim_matches('.');
    let Some((local, domain)) = w.split_once('@') else {
        return false;
    };
    let tld = domain.rsplit('.').next().unwrap_or("");
    !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && tld.len() >= 2
        && tld.chars().all(|c| c.is_ascii_alphabetic())
}

fn is_token(word: &str) -> bool {
    let w = word.trim_matches('.');
    let prefixed = ["sk-", "ghp_", "gho_", "ghs_", "ghu_", "github_pat_", "xoxb-", "xoxp-"];
    if prefixed.iter().any(|p| w.starts_with(p)) && w.len() >= 16 {
        return true;
    }
    // A JWT: three base64url parts, the first starting with `eyJ`.
    if w.starts_with("eyJ") && w.split('.').count() == 3 && w.len() >= 30 {
        return true;
    }
    // Long base64: over 40 characters with digits and both letter cases, and no dots.
    w.len() > 40
        && !w.contains('.')
        && w.chars().any(|c| c.is_ascii_digit())
        && w.chars().any(|c| c.is_ascii_uppercase())
        && w.chars().any(|c| c.is_ascii_lowercase())
}

/// Drop token-shaped words, e-mail addresses and URL queries.
fn scrub_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut word = String::new();
    let mut in_url = false;
    let mut skipping_query = false;
    let flush = |word: &mut String, out: &mut String| {
        if !word.is_empty() {
            let secret = is_token(word) || is_email(word);
            out.push_str(if secret { "<redacted>" } else { word });
            word.clear();
        }
    };
    for c in s.chars() {
        let ends_url = c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ',');
        if skipping_query {
            if ends_url {
                skipping_query = false;
                in_url = false;
                out.push(c);
            }
            continue;
        }
        if is_word_char(c) || c == '@' {
            word.push(c);
            continue;
        }
        flush(&mut word, &mut out);
        if in_url && c == '?' {
            skipping_query = true;
            continue;
        }
        if ends_url {
            in_url = false;
        }
        out.push(c);
        if out.ends_with("://") {
            in_url = true;
        }
    }
    flush(&mut word, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_and_user_names_go() {
        let s = Scrubber::new(Some("/Users/testhome-zz9"));
        let out = s.text("open /Users/testhome-zz9/proj/a.rs and /Users/someoneelse/x and /home/other/y");
        assert_eq!(out, "open ~/proj/a.rs and /Users/<user>/x and /home/<user>/y");
    }

    #[test]
    fn windows_home_inside_json() {
        let s = Scrubber::new(Some("C:\\Users\\testhome-zz9"));
        let json = serde_json::to_string("at C:\\Users\\testhome-zz9\\src\\main.rs").unwrap();
        let out = s.text(&json);
        assert!(!out.contains("testhome-zz9"), "{out}");
        assert!(out.contains("~\\\\src\\\\main.rs"), "{out}");
    }

    #[test]
    fn tokens_go() {
        let s = Scrubber::new(None);
        // Made-up values in the shape of real tokens.
        let cases = [
            "sk-ant-abcdefghijklmnop0123",
            "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.c2lnbmF0dXJlLXBhcnQ",
            "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVowMTIzNDU2Nzg5YWJjZGVm",
        ];
        for c in cases {
            let out = s.text(&format!("key={c} end"));
            assert_eq!(out, "key=<redacted> end", "{c}");
        }
    }

    #[test]
    fn ordinary_text_stays() {
        let s = Scrubber::new(None);
        for keep in [
            "core::ops::function::FnOnce::call_once::h0123456789abcdef",
            "at /rustc/0123456789abcdef0123456789abcdef01234567/library/std/src/panicking.rs:697:5",
            "thread 'main' panicked at crates/crash/src/bin/crashy.rs:10:5",
            "version 3.0.0-beta.8",
        ] {
            assert_eq!(s.text(keep), keep);
        }
    }

    #[test]
    fn url_query_goes() {
        let s = Scrubber::new(None);
        assert_eq!(
            s.text("GET https://example.invalid/a/b?token=abc&x=1 failed"),
            "GET https://example.invalid/a/b failed"
        );
        assert_eq!(s.text("what? yes"), "what? yes");
    }

    #[test]
    fn binary_overwrite_keeps_length() {
        let s = Scrubber::new(Some("/Users/testhome-zz9"));
        let utf16: Vec<u8> = "/Users/testhome-zz9/bin/app"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let mut data = b"..../Users/testhome-zz9/bin/app....".to_vec();
        data.extend_from_slice(&utf16);
        let len = data.len();
        assert_eq!(s.binary(&mut data), 2);
        assert_eq!(data.len(), len);
        let text = String::from_utf8_lossy(&data).replace('\0', "");
        assert!(!text.contains("testhome"), "{text}");
        assert!(text.contains("/xxxxxxxxxxxxxxxxxx/bin/app"), "{text}");
    }

    #[test]
    fn binary_overwrite_catches_fragments() {
        // What a reused stack buffer looked like in a Linux dump: the tail of the path only.
        let s = Scrubber::new(Some("/tmp/rel06/testhome-zz9"));
        let mut data = b"on-the-stack.txt06/testhome-zz9/bin/crashy\0\0".to_vec();
        assert_eq!(s.binary(&mut data), 1);
        assert_eq!(&data[..], &b"on-the-stack.txt06/xxxxxxxxxxxx/bin/crashy\0\0"[..]);
        // A short name is left alone: it would match unrelated bytes.
        let short = Scrubber::new(Some("/home/al"));
        let mut data = b"signal handler".to_vec();
        assert_eq!(short.binary(&mut data), 0);
    }

    #[test]
    fn accounts_and_login_names_go() {
        let s = Scrubber::new(Some("/Users/testhome-zz9"))
            .with_secret("zz9usr-test")
            .with_secret("al"); // too short to search for: kept, as in binary data
        let out = s.text("user zz9usr-test signed in as zz9acct@example.invalid; al");
        assert_eq!(out, "user <redacted> signed in as <redacted>; al");
        assert_eq!(s.text("rust 1.2 at a@b and x@y.z9"), "rust 1.2 at a@b and x@y.z9");
    }

    #[test]
    fn binary_overwrite_takes_tokens_accounts_and_login_names() {
        let s = Scrubber::new(Some("/tmp/rel06/testhome-zz9")).with_secret("zz9usr-test");
        let secrets = [
            "zz9usr-test",
            "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            "zz9acct@example.invalid",
        ];
        let mut data = b"\x01\x02USER=zz9usr-test\0".to_vec();
        for v in &secrets[1..] {
            data.extend_from_slice(b"\0\xff ");
            data.extend_from_slice(v.as_bytes());
        }
        for v in secrets {
            data.extend_from_slice(b"\x07");
            data.extend(v.encode_utf16().flat_map(u16::to_le_bytes));
        }
        let len = data.len();
        assert_eq!(s.binary(&mut data), 6);
        assert_eq!(data.len(), len);
        for v in secrets {
            let utf16: Vec<u8> = v.encode_utf16().flat_map(u16::to_le_bytes).collect();
            assert!(!data.windows(v.len()).any(|w| w == v.as_bytes()), "{v} (UTF-8)");
            assert!(!data.windows(utf16.len()).any(|w| w == utf16), "{v} (UTF-16)");
        }
        assert!(data.starts_with(b"\x01\x02USER=xxxxxxxxxxx\0"));
    }

    #[test]
    fn none_keeps_everything() {
        let s = Scrubber::none();
        let text = "/Users/a/x ghp_abcdefghijklmnopqrstuvwxyz0123456789 zz9acct@example.invalid";
        assert_eq!(s.text(text), text);
        let mut data = text.as_bytes().to_vec();
        assert_eq!(s.binary(&mut data), 0);
        assert_eq!(data, text.as_bytes());
    }
}
