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
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut low = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            low.push(c.to_ascii_lowercase());
        } else {
            low.extend(fold(c));
        }
    }
    low
}

#[cfg(test)]
thread_local! {
    /// Bytes of text [`find`] has looked through on this thread (tests: how much a search reads,
    /// whatever the machine's speed).
    static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Where `needle` (already [`folded`]) is in `hay`, letters' case aside: its first and
/// past-the-last character, counted in `hay`'s characters.
pub fn find(hay: &str, needle: &str) -> Option<(usize, usize)> {
    if needle.is_empty() {
        return None;
    }
    #[cfg(test)]
    READ.with(|r| r.set(r.get() + hay.len()));
    let low = folded(hay);
    let at = low.find(needle)?;
    if hay.is_ascii() {
        return Some((at, at + needle.len()));
    }
    // Found: which of `hay`'s characters each byte of `low` came from (a letter's lower case
    // may be longer, or more than one character).
    let mut from = Vec::with_capacity(low.len());
    for (n, c) in hay.chars().enumerate() {
        let len: usize = fold(c).map(char::len_utf8).sum();
        from.extend(std::iter::repeat_n(n, len));
    }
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

    /// A search that finds nothing reads every chat's name and messages once, and nothing more:
    /// over 1 000 chats of 100 messages, about 300 characters each (some Turkish), 30 MB of
    /// text, it reads just those bytes, ten times what 100 such chats take, never a message
    /// twice. Counted in bytes, not timed: a busy machine does not change it (about 50 ms in
    /// a release build on an M-series Mac, printed for a look).
    #[test]
    fn a_search_through_many_chats_takes_a_moment() {
        let line = "Çalışma klasöründeki dosyaları okudum ve İzin isteyen adımları sıraladım; \
                    the build passes on Linux and macOS, Windows still needs its runner. ";
        let text = line.repeat(2);
        let chats = |count: usize| -> Vec<Chat> {
            (0..count)
                .map(|n| {
                    let mut c = Chat::new(
                        format!("hub:{n}"),
                        format!("Chat {n}"),
                        "claude".into(),
                        "/w".into(),
                        1,
                    );
                    c.items = (0..100)
                        .map(|i| {
                            let kind = if i % 2 == 0 { "user" } else { "agent" };
                            serde_json::json!({"id": format!("i-{i}"), "kind": kind, "text": text})
                        })
                        .collect();
                    c
                })
                .collect()
        };
        // Every name and every user or agent message, once.
        let all = |chats: &[Chat]| -> usize {
            chats
                .iter()
                .map(|c| {
                    let names = c.nickname.len() + c.title().map_or(0, |t| t.len());
                    names
                        + c.items
                            .iter()
                            .map(|i| i["text"].as_str().unwrap().len())
                            .sum::<usize>()
                })
                .sum()
        };
        let needle = folded("nowhere to be found");
        let search = |chats: &[Chat]| -> (usize, usize) {
            READ.with(|r| r.set(0));
            let found = chats
                .iter()
                .filter(|c| matched(c, &needle).is_some())
                .count();
            (found, READ.with(|r| r.get()))
        };
        let few = chats(100);
        let many = chats(1000);
        let started = std::time::Instant::now();
        let (found, read) = search(&many);
        eprintln!(
            "a search through 1 000 chats of 100 messages read {read} bytes in {:?}",
            started.elapsed()
        );
        assert_eq!(found, 0);
        assert_eq!(read, all(&many), "each name and message read once");
        assert!(read > 30_000_000, "{read}");
        let (_, read_few) = search(&few);
        assert_eq!(read_few, all(&few));
        let texts =
            |chats: &[Chat]| all(chats) - chats.iter().map(|c| c.nickname.len()).sum::<usize>();
        assert_eq!(
            texts(&many),
            10 * texts(&few),
            "ten times the chats, ten times the reading"
        );
        let needle = folded("WINDOWS STILL");
        assert!(many.iter().all(|c| matched(c, &needle).is_some()));
    }
}
