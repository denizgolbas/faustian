//! `chats.search {text, limit?}`: the chats, open and closed, whose name or messages hold a
//! text (letters' case aside), each with where it matched and a short quote around it.
//!
//! A chat matches by its name (its nickname or title) first, else by its newest user or agent
//! message holding the text. The quote is at most [`BEFORE`] characters before the match and
//! [`AFTER`] after it, on one line, with `…` where it was cut.

use crate::chats::Chat;
use serde_json::{Value, json};

/// Characters a quote keeps before the match.
pub const BEFORE: usize = 40;
/// Characters a quote keeps after the match's start.
pub const AFTER: usize = 80;
/// The longest text searched for (characters).
pub const TEXT_MAX: usize = 200;

/// A character as searched: in lower case, Turkish dotted and dotless i both as `i` (so
/// "izin" finds "İzin" and "ışık" finds "IŞIK").
fn fold(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase()
        .filter(|l| *l != '\u{307}')
        .map(|l| if l == 'ı' { 'i' } else { l })
}

/// `text` as [`find`] looks for it.
pub fn folded(text: &str) -> String {
    text.chars().flat_map(fold).collect()
}

/// Where `needle` (already [`folded`]) is in `hay`, letters' case aside: its first and
/// past-the-last character, counted in `hay`'s characters.
pub fn find(hay: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    // `hay` folded, and for each of its bytes the character of `hay` it came from (a letter's
    // lower case may be more than one character).
    let mut low = String::with_capacity(hay.len());
    let mut from = Vec::with_capacity(hay.len());
    for (n, c) in hay.chars().enumerate() {
        for l in fold(c) {
            let before = low.len();
            low.push(l);
            from.extend(std::iter::repeat_n(n, low.len() - before));
        }
    }
    let at = low.find(needle)?;
    Some((from[at], from[at + needle.len() - 1] + 1))
}

/// The quote of `hay` around its characters `start..end`, on one line.
pub fn quote(hay: &str, (start, end): (usize, usize)) -> String {
    let chars: Vec<char> = hay.chars().collect();
    let from = start.saturating_sub(BEFORE);
    let to = (start + AFTER).max(end).min(chars.len());
    let mut s = String::new();
    if from > 0 {
        s.push('…');
    }
    let body: String = chars[from..to].iter().collect();
    s.push_str(&body.split_whitespace().collect::<Vec<_>>().join(" "));
    if to < chars.len() {
        s.push('…');
    }
    s
}

/// Where `chat` holds `needle` ([`folded`]): `{where: name|user|agent, item?, snippet}`.
pub fn matched(chat: &Chat, needle: &str) -> Option<Value> {
    let names = [Some(chat.nickname.clone()), chat.title()];
    for name in names.into_iter().flatten() {
        if let Some(at) = find(&name, needle) {
            return Some(json!({"where": "name", "snippet": quote(&name, at)}));
        }
    }
    chat.items.iter().rev().find_map(|i| {
        let kind = i["kind"]
            .as_str()
            .filter(|k| matches!(*k, "user" | "agent"))?;
        let text = i["text"].as_str()?;
        let at = find(text, needle)?;
        let mut m = json!({"where": kind, "snippet": quote(text, at)});
        if let Some(id) = i["id"].as_str() {
            m["item"] = json!(id);
        }
        Some(m)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_found_whatever_its_case_and_quoted_around_where_it_is() {
        assert_eq!(find("Fix the LOGIN page", "login"), Some((8, 13)));
        assert_eq!(
            find("Çalışma İzni", &folded("izni")),
            Some((8, 12)),
            "not ASCII"
        );
        assert_eq!(find("bir IŞIK", &folded("ışık")), Some((4, 8)), "Turkish i");
        assert_eq!(find("nothing here", "login"), None);
        assert_eq!(find("anything", ""), None);
        let long = format!("{}needle{}", "a ".repeat(40), "b ".repeat(60));
        let at = find(&long, "needle").unwrap();
        let q = quote(&long, at);
        assert!(q.starts_with('…') && q.ends_with('…'), "{q}");
        assert!(q.contains("needle"), "{q}");
        assert!(q.chars().count() <= BEFORE + AFTER + 2, "{q}");
        assert_eq!(quote("one\n\ntwo  three", (0, 3)), "one two three");
    }
}
