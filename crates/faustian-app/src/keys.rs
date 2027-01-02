//! The key table in force: the layers of plan/03 §3.5 (fa-actions: VS Code's base, Faustian's
//! `klavye`, the user's `keymap.json` in the data root) made into the table the handover
//! reads (`s1_focus::keymap::KeyTable`) for this platform (00fyzh, UI-1.11).
//!
//! The app has no context keys yet, so a binding with a `when` is not put in force (the
//! user's are reported as dropped, with the same reason `faustian ui keymap check` gives).
//! Of VS Code's base only the bindings of actions the app does something for are kept, and
//! ⌘⇧P (`palette.open`): the others would take the key from the menu or the input and do
//! nothing. What the island keeps (reserved): `klavye`'s reserved chords and every chord of
//! the user's, who asked for it by name.

use std::path::{Path, PathBuf};

use fa_actions::{
    keymap::{Layer, Os},
    layers::{Check, load_user},
};
use s1_bridge::origin::Platform;
use s1_focus::keymap::{Binding, DEFAULT, KeyTable};
use serde_json::{Value, json};

use crate::focus::app_action;

/// The user's key file in the data root.
pub const FILE: &str = "keymap.json";

/// The user's key file of the data root `root`.
pub fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}

/// The table in force and what became of the user's file.
pub struct Loaded {
    pub table: KeyTable,
    pub check: Check,
}

impl Loaded {
    /// The `keymap` event line: the file, whether it read, how many of its entries were
    /// taken and which were not, with why.
    pub fn report(&self, file: Option<&Path>) -> Value {
        json!({
            "file": file.map(|p| p.display().to_string()),
            "invalid": self.check.invalid.as_ref().map(|i| json!({
                "line": i.line, "column": i.column, "message": i.message,
            })),
            "taken": self.check.taken,
            "dropped": self.check.dropped.iter().map(|d| json!({
                "key": d.key, "command": d.command, "reason": d.why.reason(),
            })).collect::<Vec<_>>(),
            "bindings": self.table.bindings(Platform::Mac).count()
                + self.table.bindings(Platform::Linux).count(),
        })
    }
}

fn os(platform: Platform) -> Os {
    match platform {
        Platform::Mac => Os::Mac,
        Platform::Win => Os::Win,
        Platform::Linux => Os::Linux,
    }
}

/// The table for `platform` with the user's file (`None`: there is none). A file that does
/// not read leaves the defaults; `Loaded::check` says where it did not.
pub fn load(user: Option<&str>, platform: Platform) -> Loaded {
    let builtin = KeyTable::builtin(DEFAULT).expect("the default key table is built in");
    // The shipped files are read by fa-actions' own tests; they always read.
    let (map, check) = load_user(user, os(platform)).expect("the shipped key files read");
    let mut table = KeyTable::empty("layers", FILE);
    // In order: a later binding of the same keys wins, as in the map.
    for b in map.bindings() {
        if b.when.is_some() {
            continue;
        }
        if b.layer == Layer::Base
            && b.action != "palette.open"
            && app_action(&b.action, b.args.as_ref()).is_none()
        {
            continue;
        }
        let keys = b.keys.join(" ");
        let island = b.keys.len() == 1
            && match b.layer {
                Layer::User => true,
                Layer::Faustian => builtin.is_reserved(platform, &keys),
                Layer::Base => false,
            };
        let binding = Binding {
            action: b.action.clone(),
            args: b.args.clone(),
            island,
        };
        // fa-actions spells chords as s1-focus does; a key it cannot take is left out.
        let _ = table.set(platform, &keys, binding);
    }
    Loaded { table, check }
}

/// The table with the user's file at `file`, if there is one.
pub fn load_file(file: Option<&Path>, platform: Platform) -> Loaded {
    let text = file.and_then(|f| std::fs::read_to_string(f).ok());
    load(text.as_deref(), platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With no file: `klavye` as it is, and of VS Code's base only ⌘K ⌘← / ⌘K ⌘→, F1 (the
    /// palette with ">") and, on Windows, Ctrl+F4.
    #[test]
    fn the_defaults_are_klavye_and_a_little_of_vscode() {
        let builtin = KeyTable::builtin(DEFAULT).unwrap();
        for p in [Platform::Mac, Platform::Win, Platform::Linux] {
            let loaded = load(None, p);
            assert!(loaded.check.clean(), "{p:?}");
            let t = loaded.table;
            for (chord, b) in builtin.bindings(p) {
                assert_eq!(t.binding(p, chord), Some(b), "{p:?} {chord}");
            }
            let k = if p == Platform::Mac { "cmd" } else { "ctrl" };
            let mut added: Vec<String> = t
                .bindings(p)
                .filter(|(chord, _)| builtin.binding(p, chord).is_none())
                .map(|(chord, b)| format!("{chord} {}", b.action))
                .collect();
            added.sort();
            let mut want = vec![
                "f1 palette.open".to_string(),
                format!("{k}-k {k}-left pane.focusPrev"),
                format!("{k}-k {k}-right pane.focusNext"),
            ];
            if p == Platform::Win {
                want.push("ctrl-f4 pane.close".into());
            }
            want.sort();
            assert_eq!(added, want, "{p:?}");
            assert_eq!(t.reserved(p), builtin.reserved(p), "{p:?}");
        }
    }

    /// A menu item names the design's chord, not VS Code's beside it, and never a sequence:
    /// the reserved chords come first in a shortcut, sequences last.
    #[test]
    fn a_shortcut_names_the_designs_chord_first() {
        let chords = |p: Platform, action: &str| {
            crate::focus::Focus::with_table(p, load(None, p).table)
                .shortcuts()
                .into_iter()
                .find(|s| s.action == action && s.args.is_none())
                .unwrap()
                .chords
        };
        assert_eq!(chords(Platform::Win, "pane.close"), ["ctrl-w", "ctrl-f4"]);
        assert_eq!(
            chords(Platform::Mac, "pane.focusPrev"),
            ["alt-cmd-left", "cmd-k cmd-left"]
        );
    }

    /// The user's bindings and removals go over the defaults; theirs are reserved; one with a
    /// `when` is dropped, with the reason the check gives.
    #[test]
    fn the_users_file_goes_over_the_defaults() {
        let user = r#"[
            // comments are fine
            { "key": "cmd+e", "command": "chat.new" },
            { "key": "cmd+j", "command": "-chat.new" },
            { "key": "cmd+k cmd+n", "command": "agent.new" },
            { "key": "cmd+u", "command": "agent.new", "when": "editorTextFocus" },
        ]"#;
        let loaded = load(Some(user), Platform::Mac);
        let t = &loaded.table;
        let b = t.binding(Platform::Mac, "cmd-e").unwrap();
        assert_eq!((b.action.as_str(), b.island), ("chat.new", true));
        // With `klavye`'s ⌘J gone, VS Code's shows: the panel (the drawer here), not reserved.
        let j = t.binding(Platform::Mac, "cmd-j").unwrap();
        assert_eq!((j.action.as_str(), j.island), ("drawer.toggle", false));
        assert_eq!(
            t.binding(Platform::Mac, "cmd-k cmd-n").unwrap().action,
            "agent.new"
        );
        assert!(t.binding(Platform::Mac, "cmd-u").is_none());
        let reserved = t.reserved(Platform::Mac);
        assert!(reserved.contains(&"cmd-e".to_string()));
        assert!(!reserved.contains(&"cmd-j".to_string()));
        assert_eq!(loaded.check.taken, 3);
        let report = loaded.report(Some(Path::new("/r/keymap.json")));
        assert_eq!(report["file"], "/r/keymap.json");
        assert_eq!(report["invalid"], Value::Null);
        assert_eq!(
            report["dropped"],
            json!([{"key": "cmd+u", "command": "agent.new",
                "reason": "when: the app has no context keys yet"}])
        );
    }

    /// An imported VS Code keybindings.json works in the app's table (UI-1.11): VS Code's
    /// command ids become our actions, with their arguments; its comments, trailing comma and
    /// `-command` removal are read; a command we have nothing for is dropped and said.
    #[test]
    fn an_imported_vscode_file_works_in_the_apps_table() {
        let user = r#"// Place your key bindings in this file to override the defaults
[
    { "key": "ctrl+alt+s", "command": "workbench.action.splitEditor" },
    { "key": "ctrl+alt+p", "command": "workbench.action.showCommands" },
    { "key": "ctrl+alt+d", "command": "workbench.action.togglePanel" },
    { "key": "ctrl+w", "command": "-workbench.action.closeActiveEditor" },
    { "key": "ctrl+alt+t", "command": "workbench.action.selectTheme" },
]"#;
        for p in [Platform::Win, Platform::Linux] {
            let loaded = load(Some(user), p);
            let t = &loaded.table;
            let b = |chord: &str| {
                t.binding(p, chord)
                    .map(|b| (b.action.clone(), b.args.clone()))
            };
            assert_eq!(b("ctrl-alt-s"), Some(("pane.split".into(), None)), "{p:?}");
            assert_eq!(
                b("ctrl-alt-p"),
                Some(("palette.open".into(), Some(json!({"prefix": ">"})))),
                "{p:?}"
            );
            assert_eq!(
                b("ctrl-alt-d"),
                Some(("drawer.toggle".into(), None)),
                "{p:?}"
            );
            // The user's chords are the app's in a page too.
            assert!(t.is_reserved(p, "ctrl-alt-s"), "{p:?}");
            // The removal names VS Code's command, whose action is klavye's on Ctrl+W: it is
            // taken, and Ctrl+W closes nothing any more.
            assert_eq!(b("ctrl-w"), None, "{p:?}");
            assert_eq!(loaded.check.taken, 4, "{p:?}");
            let report = loaded.report(None);
            assert_eq!(
                report["dropped"],
                json!([{"key": "ctrl+alt+t", "command": "workbench.action.selectTheme",
                    "reason": "unmapped"}]),
                "{p:?}"
            );
        }
    }

    /// A file that does not read leaves the defaults, and says where.
    #[test]
    fn a_file_that_does_not_read_leaves_the_defaults() {
        let loaded = load(
            Some("[\n  { \"key\": \"cmd+e\" \"command\": \"chat.new\" }\n]"),
            Platform::Mac,
        );
        assert_eq!(loaded.table, load(None, Platform::Mac).table);
        let report = loaded.report(None);
        assert_eq!(
            report["invalid"],
            json!({"line": 2, "column": 20, "message": "expected `,` or `}`"})
        );
    }
}
