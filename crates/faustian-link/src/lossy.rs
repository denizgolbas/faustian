//! Reading what Node writes but `serde_json` refuses (review note 2 of PR #152).
//!
//! `JSON.stringify` writes a lone UTF-16 surrogate as an escape: `"ok 😀".slice(0, 4)` becomes
//! `"ok \ud83d"`. v2 cuts long texts with `slice` (`link/transcript.js` `compact`, `maxChars`), so a
//! chat item cut in the middle of an emoji reaches the client like that, and `serde_json` refuses
//! the whole line. A Node hub can also pass raw invalid UTF-8 through. Rather than lose the whole
//! result or event, the client reads such a line once more after [`repair`], which replaces each
//! lone surrogate escape and each invalid byte sequence by U+FFFD, as Node's own decoders do.

use std::borrow::Cow;

/// The line with lone surrogate escapes and invalid UTF-8 replaced by U+FFFD; `None` when there is
/// nothing to replace (the line is refused for another reason).
pub fn repair(line: &[u8]) -> Option<Vec<u8>> {
    let text: Cow<'_, str> = String::from_utf8_lossy(line);
    let mut changed = matches!(text, Cow::Owned(_));
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' {
            out.push(b[i]);
            i += 1;
            continue;
        }
        // An escape: `\u` plus 4 hex digits, or a backslash and one character.
        match unit_at(b, i) {
            Some(u) if (0xD800..0xDC00).contains(&u) => {
                if matches!(unit_at(b, i + 6), Some(lo) if (0xDC00..0xE000).contains(&lo)) {
                    out.extend_from_slice(&b[i..i + 12]);
                    i += 12;
                } else {
                    out.extend_from_slice(b"\\ufffd");
                    changed = true;
                    i += 6;
                }
            }
            Some(u) if (0xDC00..0xE000).contains(&u) => {
                out.extend_from_slice(b"\\ufffd");
                changed = true;
                i += 6;
            }
            Some(_) => {
                out.extend_from_slice(&b[i..i + 6]);
                i += 6;
            }
            None => {
                let end = (i + 2).min(b.len());
                out.extend_from_slice(&b[i..end]);
                i = end;
            }
        }
    }
    changed.then_some(out)
}

/// The UTF-16 unit of a `\uXXXX` escape starting at `at`.
fn unit_at(b: &[u8], at: usize) -> Option<u16> {
    let esc = b.get(at..at + 6)?;
    if esc[0] != b'\\' || esc[1] != b'u' {
        return None;
    }
    let hex = std::str::from_utf8(&esc[2..]).ok()?;
    u16::from_str_radix(hex, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn read(line: &[u8]) -> Value {
        serde_json::from_slice(line)
            .or_else(|_| serde_json::from_slice(&repair(line).expect("repairable")))
            .unwrap()
    }

    #[test]
    fn a_lone_high_surrogate_as_node_writes_it() {
        // node -e 'console.log(JSON.stringify({text: "ok 😀".slice(0, 4)}))'
        let line = br#"{"text":"ok \ud83d"}"#;
        assert!(
            serde_json::from_slice::<Value>(line).is_err(),
            "serde_json refuses it"
        );
        assert_eq!(read(line)["text"], "ok \u{fffd}");
    }

    #[test]
    fn a_lone_low_surrogate_and_one_at_the_end() {
        assert_eq!(
            read(br#"{"a":"\ude00x","b":"y\ud83d"}"#),
            serde_json::json!({"a": "\u{fffd}x", "b": "y\u{fffd}"})
        );
    }

    #[test]
    fn pairs_and_other_escapes_are_kept() {
        // An escaped pair, an escaped backslash before `ud83d` (not an escape), a quote, a newline,
        // an escaped c-cedilla, and a lone high surrogate at the end.
        let line = b"{\"a\":\"\\ud83d\\ude00 \\\\ud83d \\\" \\n \\u00e7 \\ud83d\"}";
        let v = read(line);
        assert_eq!(v["a"], "\u{1F600} \\ud83d \" \n \u{e7} \u{fffd}");
    }

    #[test]
    fn invalid_utf8_becomes_replacement_characters() {
        let line = b"{\"a\":\"x\xff\xfey\"}";
        assert!(serde_json::from_slice::<Value>(line).is_err());
        assert_eq!(read(line)["a"], "x\u{fffd}\u{fffd}y");
    }

    #[test]
    fn nothing_to_repair_is_none() {
        assert_eq!(repair(br#"{"a":1"#), None, "not a surrogate problem");
        assert_eq!(repair(b"{\"a\":\"\\u00e7\"}"), None);
    }
}
