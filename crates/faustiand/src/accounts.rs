//! The accounts' own words: `<root>/accounts.json`, the file Faustian 2 keeps its account cards
//! in (an array of `{id, tool, label, directory, isDefault, color, group?, defaultModel?,
//! defaultEffort?}`, `migrate/v2-files.toml` row `accounts`), read as it is. An account is still
//! a folder in `<root>/accounts` ([`faustian_agent::list_accounts`]); its entry in the file only
//! says how it is shown: its name (`label`), colour, group and the model and effort its new
//! chats start on. The file's `directory` is not followed (the folder is the one in the root),
//! and an entry with no folder is left out (a tool v3 does not run, such as Codex).
//!
//! A missing, unreadable or malformed file is no entry; one entry's bad field is left out alone.

use serde_json::Value;
use std::path::Path;

/// The file, in the data root.
pub const FILE: &str = "accounts.json";

/// The largest file read, in bytes (v2's holds a few cards; a bigger one is not its file).
const FILE_MAX: u64 = 1 << 20;

/// A name or group at most, in characters (as v2's `accountgroups.js` keeps a group).
const NAME_MAX: usize = 40;

/// A default model's or effort's id at most, in characters.
const ID_MAX: usize = 100;

/// The entries of `<root>/accounts.json`, as v2 wrote them; none when it is not there or not a
/// list.
pub fn entries(root: &Path) -> Vec<Value> {
    let path = root.join(FILE);
    let small = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= FILE_MAX);
    if !small {
        return Vec::new();
    }
    std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

/// One line, spaces made one, trimmed, at most `max` characters; none when empty.
fn clean(v: &Value, max: usize) -> Option<String> {
    let s = v.as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.chars().take(max).collect();
    (!s.is_empty()).then_some(s)
}

/// A colour as v2 writes one: `#` and six hex digits.
fn colour(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    let ok = s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| s.to_ascii_lowercase())
}

/// Puts each account's entry on its `accounts.list` row: `label` (its name, in place of its
/// folder's), `color`, `group`, `defaultModel` and `defaultEffort`, each only when the entry says
/// it well. A row with no entry is as it was.
pub fn dress(rows: &mut [Value], entries: &[Value]) {
    for row in rows {
        let Some(id) = row["id"].as_str() else {
            continue;
        };
        let Some(e) = entries.iter().find(|e| e["id"].as_str() == Some(id)) else {
            continue;
        };
        if e["tool"].as_str().is_some_and(|t| t != "claude") {
            continue;
        }
        let said = [
            ("label", clean(&e["label"], NAME_MAX)),
            ("color", colour(&e["color"])),
            ("group", clean(&e["group"], NAME_MAX)),
            ("defaultModel", clean(&e["defaultModel"], ID_MAX)),
            ("defaultEffort", clean(&e["defaultEffort"], ID_MAX)),
        ];
        for (k, v) in said {
            if let Some(v) = v {
                row[k] = Value::String(v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(id: &str) -> Value {
        json!({"id": id, "label": id, "tool": "claude", "signedIn": false})
    }

    /// v2's file as it writes it, entry by entry: what is said well is shown, the rest is not.
    #[test]
    fn v2s_cards_name_their_accounts() {
        let file = json!([
            {"id": "claude-work", "tool": "claude", "label": "  Work \n stuff ",
                "directory": "~/.faustian/accounts/claude-work", "isDefault": false,
                "color": "#C96442", "group": "Client A", "defaultModel": "opus",
                "defaultEffort": "high"},
            {"id": "claude-home", "tool": "claude", "label": "", "color": "red",
                "group": "   ", "defaultModel": 7},
            {"id": "claude-long", "label": "x".repeat(300), "group": "g".repeat(300)},
            {"id": "codex-default", "tool": "codex", "label": "Codex", "directory": "~/.codex"},
            {"id": "codex-also", "tool": "codex", "label": "Not shown"},
            "not an entry",
        ]);
        let mut rows = vec![
            row("claude-work"),
            row("claude-home"),
            row("claude-long"),
            row("codex-also"),
            row("claude-none"),
        ];
        dress(&mut rows, file.as_array().unwrap());
        assert_eq!(
            rows[0],
            json!({"id": "claude-work", "label": "Work stuff", "tool": "claude",
                "signedIn": false, "color": "#c96442", "group": "Client A",
                "defaultModel": "opus", "defaultEffort": "high"}),
            "a card's words, its directory not followed"
        );
        assert_eq!(rows[1], row("claude-home"), "nothing said well: as it was");
        assert_eq!(
            (
                rows[2]["label"].as_str().unwrap().chars().count(),
                rows[2]["group"].as_str().unwrap().chars().count()
            ),
            (NAME_MAX, NAME_MAX)
        );
        assert_eq!(rows[3], row("codex-also"), "another tool's card");
        assert_eq!(rows[4], row("claude-none"), "no card");
    }

    #[test]
    fn a_missing_or_odd_file_is_no_card() {
        let dir = tempfile::tempdir().unwrap();
        assert!(entries(dir.path()).is_empty(), "missing");
        std::fs::write(dir.path().join(FILE), "{not json").unwrap();
        assert!(entries(dir.path()).is_empty(), "malformed");
        std::fs::write(dir.path().join(FILE), r#"{"id": "claude-work"}"#).unwrap();
        assert!(entries(dir.path()).is_empty(), "not a list");
        std::fs::write(dir.path().join(FILE), r#"[{"id": "claude-work"}]"#).unwrap();
        assert_eq!(entries(dir.path()), vec![json!({"id": "claude-work"})]);
    }
}
