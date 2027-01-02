//! The focus and key bodies of plan/03-ui-stack-deep.md §4.4.
//!
//! | t | dir | body |
//! |---|---|---|
//! | `focus.enter` | host → page | [`Enter`]: sent after the web view got the keyboard |
//! |   |   | A page may be several stops of the window's ring (its parts: a list, a header, …); `part` names one in all three `focus.*` bodies |
//! | `focus.leave` | page → host | [`Leave`]: Tab past the last element, Shift+Tab before the first, Esc nobody used |
//! | `focus.changed` | page → host | [`Changed`] |
//! | `key.chord` | page → host | [`KeyChord`]: only chords in the reserved list, never during composition |
//! | `key.reserved` | host → page | [`Reserved`]: when the key table changes |
//! | `key.mod` | page → host | [`KeyMod`]: ⌘ or Ctrl went down alone, or it went up (or another key came): the host times the hold for hint mode |
//! | `key.hints` | host → page | [`KeyHints`]: hint mode on or off; on, the page draws each target's key over it |
//!
//! Bodies accept unknown fields, as the `sys` bodies do.

use serde::{Deserialize, Serialize};

pub const ENTER: &str = "focus.enter";
pub const LEAVE: &str = "focus.leave";
pub const CHANGED: &str = "focus.changed";
pub const CHORD: &str = "key.chord";
pub const RESERVED: &str = "key.reserved";
pub const MOD: &str = "key.mod";
pub const HINTS: &str = "key.hints";

/// The bridge areas an island needs for the handover, for `Policy::new`.
pub const AREAS: [&str; 2] = ["focus", "key"];

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Entry {
    First,
    Last,
    Restore,
    Composer,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Enter {
    pub entry: Entry,
    /// The part of the page to enter, for a page that told `focus.js` its parts; the whole
    /// page otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Next,
    Prev,
    Escape,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Leave {
    pub dir: Dir,
    /// The part Tab left, when the page has parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct Changed {
    /// The page has the keyboard (`document.hasFocus()`).
    pub has: bool,
    /// The focused element takes text, so single-letter keys are not safe.
    pub editable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The part the focused element is in, when the page has parts and it is in one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// The page's parts that have something to focus now, when it has parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
    pub chord: String,
    #[serde(default)]
    pub repeat: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Reserved {
    pub chords: Vec<String>,
}

/// `key.mod`: the Meta key (`meta`) or the Control key (`ctrl`) went down with no other
/// modifier; both false when it went up, or another key was pressed while it was down. Which
/// of the two is the command key is the host's to say (⌘ on macOS, Ctrl on the others).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct KeyMod {
    pub meta: bool,
    pub ctrl: bool,
}

/// `key.hints`: hint mode on or off. On, the page draws over each element it shows that has
/// `aria-keyshortcuts` the first key named there, as its system writes it (⌥⌘J, or
/// Ctrl+Alt+J).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct KeyHints {
    pub on: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use s1_bridge::envelope::valid_type;
    use serde_json::json;

    #[test]
    fn bodies_take_the_plan_field_names() {
        for t in [ENTER, LEAVE, CHANGED, CHORD, RESERVED, MOD, HINTS] {
            assert!(valid_type(t), "{t}");
        }
        assert_eq!(
            serde_json::to_value(Enter {
                entry: Entry::Restore,
                part: None,
            })
            .unwrap(),
            json!({"entry": "restore"})
        );
        assert_eq!(
            serde_json::to_value(Enter {
                entry: Entry::First,
                part: Some("list".into()),
            })
            .unwrap(),
            json!({"entry": "first", "part": "list"})
        );
        for (text, dir) in [
            ("next", Dir::Next),
            ("prev", Dir::Prev),
            ("escape", Dir::Escape),
        ] {
            let leave: Leave = serde_json::from_value(json!({"dir": text, "later": 1})).unwrap();
            assert_eq!(leave.dir, dir);
        }
        assert!(serde_json::from_value::<Leave>(json!({"dir": "up"})).is_err());
        let leave: Leave = serde_json::from_value(json!({"dir": "next", "part": "list"})).unwrap();
        assert_eq!(leave.part.as_deref(), Some("list"));
        let changed: Changed = serde_json::from_value(
            json!({"has": true, "editable": false, "part": "list", "parts": ["list", "head"]}),
        )
        .unwrap();
        assert_eq!(changed.part.as_deref(), Some("list"));
        assert_eq!(changed.parts.map(|p| p.len()), Some(2));
        let changed: Changed = serde_json::from_value(
            json!({"has": true, "editable": false, "role": "button", "label": "Bir"}),
        )
        .unwrap();
        assert_eq!(
            (changed.role.as_deref(), changed.label.as_deref()),
            (Some("button"), Some("Bir"))
        );
        assert!(serde_json::from_value::<Changed>(json!({"has": true})).is_err());
        let chord: KeyChord = serde_json::from_value(json!({"chord": "cmd-k"})).unwrap();
        assert!(!chord.repeat);
        assert_eq!(
            serde_json::to_value(Reserved {
                chords: vec!["f6".into()]
            })
            .unwrap(),
            json!({"chords": ["f6"]})
        );
    }
}
