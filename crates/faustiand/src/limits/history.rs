//! The limit history (plan/18 §1 "Kayıt"): every change of a limit, with who made it, from
//! where, its old and new value and how it was approved. It is kept with the values in the
//! registry's file ([`super::save`]), so a change and its line are written at once.
//!
//! What a line holds is numbers and fixed words only: the key is a registry row's, the values
//! are a row's whole numbers, and who, from where and the approval are words of [`WHO`],
//! [`FROM`] and [`APPROVAL`]. So no line can hold the content of a path, an account or a token
//! (the registry has no row of one: `registry`'s `no_row_holds_a_path_an_account_or_a_token`).

use super::registry;
use serde_json::{Value, json};

/// Who changed a limit: the owner, or an agent (MCP `set_limit`).
pub const WHO: &[&str] = &["owner", "agent"];

/// From where: the connection's role as the wire says it (the app's window, the CLI, a client;
/// `mcp` for an agent's MCP tool).
pub const FROM: &[&str] = &["ui", "window", "cli", "client", "mcp", "runner"];

/// How it was approved: `owner`, the owner changed it themselves; `card`, the owner allowed an
/// agent's change on its card; `none`, an agent's change of a neutral limit (plan/18 §2: it
/// applies at once).
pub const APPROVAL: &[&str] = &["owner", "card", "none"];

/// One line of the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// 1, 2, …: a line's number, never used again.
    pub id: u64,
    /// When, in milliseconds since 1970.
    pub at_ms: u64,
    pub key: &'static str,
    pub who: &'static str,
    pub from: &'static str,
    pub approval: &'static str,
    /// The value before and after, as the row keeps it ([`super::MemLimits::kept`]): one value,
    /// the parts or the list in order; empty, the default.
    pub old: Vec<i64>,
    pub new: Vec<i64>,
    /// The line this one undid (`limits.undo`).
    pub undoes: Option<u64>,
}

/// `word` as one of `words` (the history's words are fixed; another is not read).
pub fn word_of(words: &[&'static str], word: &str) -> Option<&'static str> {
    words.iter().copied().find(|w| *w == word)
}

impl Change {
    /// The line as `limits.history` says it and the file keeps it.
    pub fn json(&self) -> Value {
        let mut v = json!({
            "id": self.id,
            "at": self.at_ms,
            "key": self.key,
            "who": self.who,
            "from": self.from,
            "approval": self.approval,
            "old": self.old,
            "new": self.new,
        });
        if let Some(u) = self.undoes {
            v["undoes"] = json!(u);
        }
        v
    }

    /// A line of the file; why not, without its content.
    pub fn read(v: &Value) -> Result<Change, String> {
        let n = |f: &str| {
            v[f].as_u64()
                .ok_or_else(|| format!("history: {f} is not a number"))
        };
        let w = |f: &str, words: &[&'static str]| {
            v[f].as_str()
                .and_then(|s| word_of(words, s))
                .ok_or_else(|| format!("history: {f} is not one of its words"))
        };
        let values = |f: &str| {
            v[f].as_array()
                .and_then(|a| a.iter().map(Value::as_i64).collect::<Option<Vec<_>>>())
                .ok_or_else(|| format!("history: {f} is not a list of whole numbers"))
        };
        let key = v["key"]
            .as_str()
            .and_then(registry::row_of)
            .map(|r| r.key)
            .ok_or_else(|| "history: key is not a limit of the registry".to_string())?;
        Ok(Change {
            id: n("id")?,
            at_ms: n("at")?,
            key,
            who: w("who", WHO)?,
            from: w("from", FROM)?,
            approval: w("approval", APPROVAL)?,
            old: values("old")?,
            new: values("new")?,
            undoes: match &v["undoes"] {
                Value::Null => None,
                u => Some(
                    u.as_u64()
                        .ok_or_else(|| "history: undoes is not a number".to_string())?,
                ),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_only_numbers_a_registry_key_and_its_fixed_words() {
        let c = Change {
            id: 3,
            at_ms: 1_800_000_000_000,
            key: "phone.outbox",
            who: "owner",
            from: "cli",
            approval: "owner",
            old: vec![],
            new: vec![1024, 14],
            undoes: Some(2),
        };
        let v = c.json();
        assert_eq!(Change::read(&v), Ok(c));
        // Every string of a line is the key or one of the fixed words.
        let words: Vec<&str> = [WHO, FROM, APPROVAL].concat();
        for (f, s) in v.as_object().unwrap() {
            if let Some(s) = s.as_str() {
                assert!(f == "key" || words.contains(&s), "{f}: {s}");
            }
        }
        // Another word, a key not in the registry, a value not a number: not read.
        for (f, bad) in [
            ("from", json!("/somewhere/else")),
            ("who", json!("someone")),
            ("key", json!("accounts.token")),
            ("new", json!(["a-token"])),
        ] {
            let mut b = v.clone();
            b[f] = bad;
            let why = Change::read(&b).unwrap_err();
            assert!(why.contains(f) && !why.contains("token"), "{why}");
        }
    }
}
