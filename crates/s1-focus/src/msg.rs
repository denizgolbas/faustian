//! The focus and key bodies of plan/03-ui-stack-deep.md §4.4.
//!
//! | t | dir | body |
//! |---|---|---|
//! | `focus.enter` | host → page | [`Enter`]: sent after the web view got the keyboard |
//! | `focus.leave` | page → host | [`Leave`]: Tab past the last element, Shift+Tab before the first, Esc nobody used |
//! | `focus.changed` | page → host | [`Changed`] |
//! | `key.chord` | page → host | [`KeyChord`]: only chords in the reserved list, never during composition |
//! | `key.reserved` | host → page | [`Reserved`]: when the key table changes |
//!
//! Bodies accept unknown fields, as the `sys` bodies do.

use serde::{Deserialize, Serialize};

pub const ENTER: &str = "focus.enter";
pub const LEAVE: &str = "focus.leave";
pub const CHANGED: &str = "focus.changed";
pub const CHORD: &str = "key.chord";
pub const RESERVED: &str = "key.reserved";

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

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enter {
    pub entry: Entry,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Next,
    Prev,
    Escape,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leave {
    pub dir: Dir,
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

#[cfg(test)]
mod tests {
    use super::*;
    use s1_bridge::envelope::valid_type;
    use serde_json::json;

    #[test]
    fn bodies_take_the_plan_field_names() {
        for t in [ENTER, LEAVE, CHANGED, CHORD, RESERVED] {
            assert!(valid_type(t), "{t}");
        }
        assert_eq!(
            serde_json::to_value(Enter {
                entry: Entry::Restore
            })
            .unwrap(),
            json!({"entry": "restore"})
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
