//! The limits this spike reads, in the shape of the limit registry (plan/18-limitler-tr.md).
//!
//! The real registry lives in faustiand and is item 0zx3k0 (P1, not built yet). Until then
//! this is its stand-in with the same rules (plan/18 §1): every limit has a name, a default, a
//! safe range, a unit and a class; a value outside the range is refused with the range named,
//! never clamped; a change applies without a restart and is written to the history. The popup
//! layer only ever reads `ui.popupCards` through [`Registry::get`], so swapping in the real
//! registry changes this module and nothing that uses it.
//!
//! A test checks the definition against plan/18's table row, so the two cannot drift apart.

use std::collections::BTreeMap;

use serde::Serialize;

/// Most popup cards on screen at once; the rest queue in "Bekleyenler" (plan/18, design
/// `ayarlar.js`: "Ekranda en çok açılır kart").
pub const UI_POPUP_CARDS: &str = "ui.popupCards";

/// plan/18 §2 classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Class {
    /// N: speed, looks, comfort.
    Neutral,
    /// K: spending, quotas, approval thresholds.
    Protective,
    /// G: pairing, expiry, auto-approval, file access.
    Security,
}

impl Class {
    /// The letter plan/18's table uses.
    pub fn letter(self) -> &'static str {
        match self {
            Self::Neutral => "N",
            Self::Protective => "K",
            Self::Security => "G",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LimitDef {
    pub name: &'static str,
    pub default: i64,
    pub min: i64,
    pub max: i64,
    pub unit: &'static str,
    pub class: Class,
}

/// The limits this spike uses. One row of plan/18's table.
pub const DEFS: &[LimitDef] = &[LimitDef {
    name: UI_POPUP_CARDS,
    default: 24,
    min: 4,
    max: 100,
    unit: "kart",
    class: Class::Neutral,
}];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum LimitError {
    Unknown(String),
    /// Refused, with the allowed range named (plan/18 §1: no silent clamping).
    OutOfRange {
        name: String,
        value: i64,
        min: i64,
        max: i64,
        unit: &'static str,
    },
}

impl std::fmt::Display for LimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(name) => write!(f, "no such limit: {name}"),
            Self::OutOfRange {
                name,
                value,
                min,
                max,
                unit,
            } => write!(f, "{name} = {value} refused: allowed {min}–{max} {unit}"),
        }
    }
}

/// One history line: who, from where, old and new value (plan/18 §1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub name: String,
    pub old: i64,
    pub new: i64,
    pub by: String,
}

#[derive(Debug, Clone)]
pub struct Registry {
    values: BTreeMap<&'static str, i64>,
    history: Vec<Change>,
    /// Bumped on every change, so readers can tell a change happened without a restart.
    version: u64,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        Self {
            values: DEFS.iter().map(|d| (d.name, d.default)).collect(),
            history: Vec::new(),
            version: 0,
        }
    }

    pub fn def(name: &str) -> Option<&'static LimitDef> {
        DEFS.iter().find(|d| d.name == name)
    }

    pub fn get(&self, name: &str) -> Option<i64> {
        self.values.get(name).copied()
    }

    pub fn set(&mut self, name: &str, value: i64, by: &str) -> Result<(), LimitError> {
        let def = Self::def(name).ok_or_else(|| LimitError::Unknown(name.into()))?;
        if value < def.min || value > def.max {
            return Err(LimitError::OutOfRange {
                name: name.into(),
                value,
                min: def.min,
                max: def.max,
                unit: def.unit,
            });
        }
        let old = self.values.insert(def.name, value).unwrap_or(def.default);
        if old != value {
            self.version += 1;
            self.history.push(Change {
                name: name.into(),
                old,
                new: value,
                by: by.into(),
            });
        }
        Ok(())
    }

    pub fn reset(&mut self, name: &str, by: &str) -> Result<(), LimitError> {
        let def = Self::def(name).ok_or_else(|| LimitError::Unknown(name.into()))?;
        self.set(name, def.default, by)
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn history(&self) -> &[Change] {
        &self.history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// plan/18's table, as committed. The definition above must match its row.
    const PLAN_18: &str = include_str!("../../../plan/18-limitler-tr.md");

    fn plan_row(name: &str) -> Vec<String> {
        let key = format!("| `{name}` |");
        let line = PLAN_18
            .lines()
            .find(|l| l.starts_with(&key))
            .unwrap_or_else(|| panic!("{name} is not in plan/18's table"));
        line.trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_string())
            .collect()
    }

    #[test]
    fn popup_cards_matches_plan_18() {
        let row = plan_row(UI_POPUP_CARDS);
        let def = Registry::def(UI_POPUP_CARDS).unwrap();
        assert_eq!(row[1], def.default.to_string(), "default");
        assert_eq!(row[2], format!("{}–{}", def.min, def.max), "range");
        assert_eq!(row[3], def.unit, "unit");
        assert_eq!(row[5], def.class.letter(), "class");
        assert!(
            row[6].contains("8vqsp0"),
            "plan/18 names this item: {:?}",
            row[6]
        );
    }

    #[test]
    fn default_is_24_and_changes_apply_at_once() {
        let mut r = Registry::new();
        assert_eq!(r.get(UI_POPUP_CARDS), Some(24));
        let v = r.version();
        r.set(UI_POPUP_CARDS, 6, "test").unwrap();
        assert_eq!(r.get(UI_POPUP_CARDS), Some(6));
        assert!(r.version() > v);
        assert_eq!(
            r.history(),
            &[Change {
                name: UI_POPUP_CARDS.into(),
                old: 24,
                new: 6,
                by: "test".into()
            }]
        );
        r.reset(UI_POPUP_CARDS, "test").unwrap();
        assert_eq!(r.get(UI_POPUP_CARDS), Some(24));
    }

    #[test]
    fn out_of_range_is_refused_not_clamped() {
        let mut r = Registry::new();
        for bad in [3, 0, -1, 101, 1000] {
            let err = r.set(UI_POPUP_CARDS, bad, "test").unwrap_err();
            assert!(
                matches!(
                    err,
                    LimitError::OutOfRange {
                        min: 4,
                        max: 100,
                        ..
                    }
                ),
                "{err:?}"
            );
            assert!(err.to_string().contains("4–100 kart"), "{err}");
            assert_eq!(r.get(UI_POPUP_CARDS), Some(24), "value kept after {bad}");
        }
        r.set(UI_POPUP_CARDS, 4, "test").unwrap();
        r.set(UI_POPUP_CARDS, 100, "test").unwrap();
        assert!(matches!(
            r.set("ui.nope", 5, "test"),
            Err(LimitError::Unknown(_))
        ));
    }
}
