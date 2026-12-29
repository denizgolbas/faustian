//! The limits this spike reads, from faustiand's limit registry (plan/18-limitler-tr.md).
//!
//! The row (`ui.popupCards`: default, safe range, unit, class) is the registry's own
//! ([`registry::row_of`]) and the values are kept in its [`MemLimits`], so plan/18 §1's rules
//! are the hub's: a value outside the range is refused with the range named, never clamped; a
//! change applies without a restart and is a line of the registry's history. The popup layer
//! only ever reads `ui.popupCards` through [`Registry::get`].
//!
//! A test checks the row against plan/18's table row, so the two cannot drift apart.

use faustiand::limits::{LimitSource, MemLimits, history, registry};

pub use faustiand::limits::LimitError;
pub use faustiand::limits::registry::Class;

/// Most popup cards on screen at once; the rest queue in "Bekleyenler" (plan/18, design
/// `ayarlar.js`: "Ekranda en çok açılır kart").
pub const UI_POPUP_CARDS: &str = "ui.popupCards";

/// A registry row of one bounded number, as this spike reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitDef {
    pub name: &'static str,
    pub default: i64,
    pub min: i64,
    pub max: i64,
    pub unit: &'static str,
    pub class: Class,
}

/// The registry's values with a change counter.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    limits: MemLimits,
    /// Bumped on every change, so readers can tell a change happened without a restart.
    version: u64,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// The values the hub kept (its data root's `limits.json`, [`faustiand::limits::load`]).
    pub fn from_kept(limits: MemLimits) -> Self {
        Self { limits, version: 0 }
    }

    /// The registry's row `name`, if it is one bounded number with a default.
    pub fn def(name: &str) -> Option<LimitDef> {
        let r = registry::row_of(name)?;
        let [p] = r.parts else { return None };
        if r.list_most > 0 || !p.choices.is_empty() {
            return None;
        }
        Some(LimitDef {
            name: r.key,
            default: p.default?,
            min: p.min,
            max: p.max?,
            unit: p.unit,
            class: r.class,
        })
    }

    /// The value in force: the one set, or the row's default.
    pub fn get(&self, name: &str) -> Option<i64> {
        let def = Self::def(name)?;
        Some(self.limits.get(name).unwrap_or(def.default))
    }

    /// Sets `name` as the owner does in Ayarlar; refused out of its range, the value kept.
    pub fn set(&mut self, name: &str, value: i64) -> Result<(), LimitError> {
        let mut next = self.limits.clone();
        next.set(name, value)?;
        self.apply(name, next);
        Ok(())
    }

    /// Back to the row's default.
    pub fn reset(&mut self, name: &str) -> Result<(), LimitError> {
        let mut next = self.limits.clone();
        next.reset(name)?;
        self.apply(name, next);
        Ok(())
    }

    /// Keeps `next`, with a history line when `name`'s value changed (as the hub does).
    fn apply(&mut self, name: &str, mut next: MemLimits) {
        let changed = Self::def(name).is_some_and(|d| {
            self.limits.get(name).unwrap_or(d.default) != next.get(name).unwrap_or(d.default)
        });
        let (old, new) = (self.limits.kept(name), next.kept(name));
        if old != new
            && let Some(row) = registry::row_of(name)
        {
            next.record(history::Change {
                id: 0,
                at_ms: faustiand::chats::now_ms(),
                key: row.key,
                who: "owner",
                from: "ui",
                approval: "owner",
                old,
                new,
                undoes: None,
            });
        }
        self.limits = next;
        if changed {
            self.version += 1;
        }
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// The registry's history, oldest first.
    pub fn history(&self) -> Vec<&history::Change> {
        self.limits.history(None).collect()
    }

    /// The registry's values, as the hub keeps them.
    pub fn kept(&self) -> &MemLimits {
        &self.limits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// plan/18's table, as committed. The registry's row must match its row.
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
        let def = Registry::def(UI_POPUP_CARDS).expect("the registry has the row");
        // The row is faustiand's own, not a copy.
        let real = registry::row_of(UI_POPUP_CARDS).unwrap();
        assert!(std::ptr::eq(def.name, real.key), "the registry's key");
        assert_eq!(row[1], def.default.to_string(), "default");
        assert_eq!(row[2], format!("{}–{}", def.min, def.max), "range");
        // plan/18 is in Turkish, the registry's units in English.
        assert_eq!((row[3].as_str(), def.unit), ("kart", "cards"), "unit");
        assert_eq!(row[5], def.class.letter().to_string(), "class");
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
        r.set(UI_POPUP_CARDS, 6).unwrap();
        assert_eq!(r.get(UI_POPUP_CARDS), Some(6));
        assert!(r.version() > v);
        let lines = r.history();
        assert_eq!(lines.len(), 1, "{lines:?}");
        let c = lines[0];
        assert_eq!(
            (c.id, c.key, c.who, c.from, c.approval),
            (1, UI_POPUP_CARDS, "owner", "ui", "owner")
        );
        assert_eq!((c.old.as_slice(), c.new.as_slice()), (&[][..], &[6][..]));
        // The hub reads the same value from what is kept.
        assert_eq!(r.kept().get(UI_POPUP_CARDS), Some(6));
        r.reset(UI_POPUP_CARDS).unwrap();
        assert_eq!(r.get(UI_POPUP_CARDS), Some(24));
        assert_eq!(r.history().len(), 2);
        // A value the hub kept is the value in force.
        let mut kept = MemLimits::default();
        kept.set(UI_POPUP_CARDS, 9).unwrap();
        assert_eq!(Registry::from_kept(kept).get(UI_POPUP_CARDS), Some(9));
    }

    #[test]
    fn out_of_range_is_refused_not_clamped() {
        let mut r = Registry::new();
        for bad in [3, 0, -1, 101, 1000] {
            let err = r.set(UI_POPUP_CARDS, bad).unwrap_err();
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
            assert!(err.to_string().contains("4–100 cards"), "{err}");
            assert_eq!(r.get(UI_POPUP_CARDS), Some(24), "value kept after {bad}");
        }
        assert!(r.history().is_empty(), "a refused value is no history line");
        r.set(UI_POPUP_CARDS, 4).unwrap();
        r.set(UI_POPUP_CARDS, 100).unwrap();
        assert!(matches!(
            r.set("ui.nope", 5),
            Err(LimitError::UnknownKey(_))
        ));
    }
}
