//! The key table: which chord runs which action on which OS, and which chords are reserved
//! (the app keeps them while a web island has focus, plan/03 §3.5 and §4.6).
//!
//! The table is data: JSON files in `keys/`, read when the app starts. Two ship in the
//! binary. `klavye` (design/KLAVYE.md) is the one in force: plan/13-sahip-kararlari.md, D-G of
//! 25 December 2026, says KLAVYE.md holds wherever it differs from plan/03 and that the table
//! stays data, so that changing a row is no code change. `plan03` (plan/03-ui-stack-deep.md)
//! is what the plan said before; it is kept because the focus test runs against both tables,
//! and two tables that disagree are what shows nothing in the code depends on either. Any
//! other table comes from a file (`--keys-file`), without a rebuild. A table is one JSON file:
//!
//! ```json
//! { "name": "…", "source": "…", "status": "…", "notes": ["…"],
//!   "bindings": [ { "action": "palette.open", "args": {…}?, "mac": ["cmd-k"],
//!                   "other": ["ctrl-k"], "island": true } ] }
//! ```
//!
//! `mac` holds the macOS chords, `other` the Windows and Linux ones; `island: true` marks the
//! binding as reserved. Chords are written as in [`crate::chord`].

use std::collections::BTreeMap;

use s1_bridge::origin::Platform;
use serde::Deserialize;
use serde_json::Value;

use crate::chord::Chord;

/// The tables compiled into the binary, by name.
pub const BUILTIN: [(&str, &str); 2] = [
    ("klavye", include_str!("../keys/klavye.json")),
    ("plan03", include_str!("../keys/plan03.json")),
];

/// The table used when none is named: the one in force (plan/13, D-G).
pub const DEFAULT: &str = "klavye";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    source: String,
    #[allow(dead_code)]
    status: String,
    #[serde(default)]
    #[allow(dead_code)]
    notes: Vec<String>,
    bindings: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    action: String,
    #[serde(default)]
    args: Option<Value>,
    mac: Vec<String>,
    other: Vec<String>,
    island: bool,
    #[serde(default)]
    #[allow(dead_code)]
    note: Option<String>,
}

/// What a chord is bound to.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub action: String,
    pub args: Option<Value>,
    /// Reserved: the app keeps this chord while an island has focus.
    pub island: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyTable {
    pub name: String,
    pub source: String,
    mac: BTreeMap<String, Binding>,
    other: BTreeMap<String, Binding>,
}

impl KeyTable {
    /// Reads a table. Every chord must parse, and no chord may be bound twice on one OS.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let file: File = serde_json::from_str(text).map_err(|e| format!("key table: {e}"))?;
        let mut table = Self {
            name: file.name,
            source: file.source,
            mac: BTreeMap::new(),
            other: BTreeMap::new(),
        };
        for row in file.bindings {
            if !valid_action(&row.action) {
                return Err(format!("key table: bad action id {:?}", row.action));
            }
            let binding = Binding {
                action: row.action,
                args: row.args,
                island: row.island,
            };
            for (chords, map, os) in [
                (&row.mac, &mut table.mac, "mac"),
                (&row.other, &mut table.other, "other"),
            ] {
                for text in chords {
                    let chord = Chord::parse(text)?.to_string();
                    if let Some(first) = map.insert(chord.clone(), binding.clone()) {
                        return Err(format!(
                            "key table: {chord} ({os}) is bound to both {} and {}",
                            first.action, binding.action
                        ));
                    }
                }
            }
        }
        Ok(table)
    }

    pub fn builtin(name: &str) -> Option<Self> {
        let (_, text) = BUILTIN.iter().find(|(n, _)| *n == name)?;
        Some(Self::from_json(text).expect("a built-in key table is valid"))
    }

    fn map(&self, platform: Platform) -> &BTreeMap<String, Binding> {
        match platform {
            Platform::Mac => &self.mac,
            Platform::Win | Platform::Linux => &self.other,
        }
    }

    /// What `chord` (in its one spelling) is bound to on `platform`.
    pub fn binding(&self, platform: Platform, chord: &str) -> Option<&Binding> {
        self.map(platform).get(chord)
    }

    pub fn is_reserved(&self, platform: Platform, chord: &str) -> bool {
        self.binding(platform, chord).is_some_and(|b| b.island)
    }

    /// The reserved chords on `platform`, sorted: the `reserved` list of `sys.init` and
    /// `key.reserved`.
    pub fn reserved(&self, platform: Platform) -> Vec<String> {
        self.map(platform)
            .iter()
            .filter(|(_, b)| b.island)
            .map(|(chord, _)| chord.clone())
            .collect()
    }

    /// Every chord bound on `platform` with what it is bound to, sorted by chord.
    pub fn bindings(&self, platform: Platform) -> impl Iterator<Item = (&str, &Binding)> {
        self.map(platform)
            .iter()
            .map(|(chord, b)| (chord.as_str(), b))
    }

    /// The first chord (in table order of spelling) bound to `action` on `platform`.
    pub fn chord_for(&self, platform: Platform, action: &str) -> Option<&str> {
        self.map(platform)
            .iter()
            .find(|(_, b)| b.action == action)
            .map(|(chord, _)| chord.as_str())
    }
}

/// An action id is `<area>.<name>`, ASCII letters only: `palette.open`, `pane.toggleFocusMode`.
pub fn valid_action(id: &str) -> bool {
    id.split_once('.').is_some_and(|(area, name)| {
        !area.is_empty()
            && area.bytes().all(|c| c.is_ascii_lowercase())
            && !name.is_empty()
            && name.bytes().all(|c| c.is_ascii_alphabetic())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Platform; 3] = [Platform::Mac, Platform::Win, Platform::Linux];

    #[test]
    fn both_builtin_tables_load() {
        for (name, _) in BUILTIN {
            let table = KeyTable::builtin(name).unwrap();
            assert_eq!(table.name, name);
            for p in ALL {
                // What the handover itself needs is in every table.
                assert!(table.is_reserved(p, table.chord_for(p, "palette.open").unwrap()));
                assert_eq!(table.binding(p, "f6").unwrap().action, "region.next");
                assert!(table.is_reserved(p, "f6"));
                assert_eq!(table.binding(p, "shift-f6").unwrap().action, "region.prev");
                // Tab, Shift+Tab and Escape are the handover's own keys, never a binding.
                for own in ["tab", "shift-tab", "escape"] {
                    assert!(table.binding(p, own).is_none(), "{name} binds {own}");
                }
                let reserved = table.reserved(p);
                assert!(reserved.is_sorted());
                assert!(
                    reserved
                        .iter()
                        .all(|c| Chord::parse(c).unwrap().to_string() == *c)
                );
            }
        }
        assert!(KeyTable::builtin("nope").is_none());
        assert!(KeyTable::builtin(DEFAULT).is_some());
    }

    /// The two tables really disagree: each chord below is reserved in one and not in the
    /// other. That is what makes running the focus test against both a test of "the table is
    /// data".
    #[test]
    fn the_two_tables_disagree() {
        let plan = KeyTable::builtin("plan03").unwrap();
        let klavye = KeyTable::builtin("klavye").unwrap();
        for (p, modifier) in [(Platform::Mac, "cmd"), (Platform::Linux, "ctrl")] {
            let j = format!("{modifier}-j");
            let zero = format!("{modifier}-0");
            assert!(!plan.is_reserved(p, &j) && klavye.is_reserved(p, &j));
            assert!(plan.is_reserved(p, &zero) && !klavye.is_reserved(p, &zero));
            assert!(klavye.binding(p, &zero).is_none());
            assert!(!plan.is_reserved(p, "shift-f6") && klavye.is_reserved(p, "shift-f6"));
            // Neither binds this one; the focus test uses it as "never reserved".
            let b = format!("{modifier}-b");
            assert!(plan.binding(p, &b).is_none() && klavye.binding(p, &b).is_none());
        }
        // Layout templates: Ctrl+Alt in the plan, Alt+Shift in the design (AltGr on Turkish Q).
        assert_eq!(
            plan.binding(Platform::Win, "ctrl-alt-1").unwrap().action,
            "layout.set"
        );
        assert!(klavye.binding(Platform::Win, "ctrl-alt-1").is_none());
        assert_eq!(
            klavye.binding(Platform::Win, "alt-shift-1").unwrap().action,
            "layout.set"
        );
        assert_eq!(
            plan.binding(Platform::Mac, "alt-cmd-1"),
            klavye.binding(Platform::Mac, "alt-cmd-1")
        );
    }

    #[test]
    fn a_table_is_checked_when_it_is_read() {
        let table = |bindings: &str| {
            KeyTable::from_json(&format!(
                r#"{{"name":"t","source":"s","status":"x","bindings":[{bindings}]}}"#
            ))
        };
        let ok = table(r#"{"action":"a.b","args":{"n":1},"mac":["shift-cmd-k"],"other":["shift-ctrl-k"],"island":true}"#).unwrap();
        // Read in any modifier order, kept in the one spelling.
        assert_eq!(ok.reserved(Platform::Mac), ["shift-cmd-k"]);
        assert_eq!(ok.reserved(Platform::Win), ["ctrl-shift-k"]);
        assert_eq!(
            ok.binding(Platform::Linux, "ctrl-shift-k").unwrap().args,
            Some(serde_json::json!({"n": 1}))
        );
        assert_eq!(ok.chord_for(Platform::Mac, "a.b"), Some("shift-cmd-k"));
        assert!(!ok.is_reserved(Platform::Mac, "ctrl-shift-k"));
        for bad in [
            r#"{"action":"a.b","mac":["cmd-K"],"other":[],"island":true}"#,
            r#"{"action":"nodot","mac":[],"other":[],"island":true}"#,
            r#"{"action":"a.b","mac":["cmd-k"],"other":[],"island":true},{"action":"c.d","mac":["cmd-k"],"other":[],"island":false}"#,
            r#"{"action":"a.b","mac":[],"other":[],"island":true,"extra":1}"#,
            r#"{"action":"a.b","mac":[],"other":[]}"#,
        ] {
            assert!(table(bad).is_err(), "{bad}");
        }
        assert!(KeyTable::from_json("{").is_err());
    }
}
