//! The key map's conflict check (plan/03 §3.5, UI-1.11): what `faustian keymap check --json`
//! prints, and what CI runs on the shipped maps.
//!
//! - **Duplicate:** two bindings of one layer on the same keys with the same `when` but a
//!   different action or arguments. The later one wins; the earlier never runs.
//! - **Shadowed:** a binding of a lower layer on keys a higher layer binds with no `when`, or
//!   with the same `when`. It never runs. This is how the Faustian keys take VS Code's ⌘J or
//!   ⌘N (design/KLAVYE.md, "VS Code tabanıyla çakışmalar"), so the report lists it, it does
//!   not refuse it.

use crate::keymap::{Binding, Keymap, Layer};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub keys: Vec<String>,
    /// The binding that never runs.
    pub loser: Binding,
    /// The one that runs instead.
    pub winner: Binding,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub duplicates: Vec<Conflict>,
    pub shadowed: Vec<Conflict>,
}

fn same_when(a: &Binding, b: &Binding) -> bool {
    a.when_text.as_deref().map(str::trim) == b.when_text.as_deref().map(str::trim)
}

fn same_effect(a: &Binding, b: &Binding) -> bool {
    a.action == b.action && a.args == b.args
}

/// Every duplicate and shadowed binding of `map`, in the map's order of the loser.
pub fn check(map: &Keymap) -> Report {
    let all = map.bindings();
    let mut report = Report::default();
    for (i, b) in all.iter().enumerate() {
        // The last later binding on the same keys that always beats this one.
        let beaten = all[i + 1..].iter().rev().find(|w| {
            w.keys == b.keys && (same_when(w, b) || (w.layer > b.layer && w.when.is_none()))
        });
        let Some(w) = beaten else { continue };
        if same_effect(w, b) {
            continue;
        }
        let c = Conflict {
            keys: b.keys.clone(),
            loser: b.clone(),
            winner: w.clone(),
        };
        if w.layer == b.layer {
            report.duplicates.push(c);
        } else {
            report.shadowed.push(c);
        }
    }
    report
}

fn binding_json(b: &Binding) -> Value {
    json!({
        "action": b.action,
        "args": b.args,
        "when": b.when_text,
        "layer": b.layer.name(),
    })
}

impl Report {
    /// The report as JSON. `clean` is false while a layer has duplicates in itself; shadowing
    /// across layers is how the layers are meant to work and does not make it false.
    pub fn to_json(&self) -> Value {
        let list = |v: &[Conflict]| -> Vec<Value> {
            v.iter()
                .map(|c| {
                    json!({
                        "keys": c.keys.join(" "),
                        "loser": binding_json(&c.loser),
                        "winner": binding_json(&c.winner),
                    })
                })
                .collect()
        };
        json!({
            "clean": self.duplicates.is_empty(),
            "duplicates": list(&self.duplicates),
            "shadowed": list(&self.shadowed),
        })
    }

    /// The shadowed bindings of one layer.
    pub fn shadowed_in(&self, layer: Layer) -> impl Iterator<Item = &Conflict> {
        self.shadowed.iter().filter(move |c| c.loser.layer == layer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::keys_from_vscode;
    use crate::when::When;

    fn bind(keys: &str, action: &str, when: Option<&str>, layer: Layer) -> Binding {
        Binding {
            keys: keys_from_vscode(keys).unwrap(),
            action: action.into(),
            args: None,
            when: when.map(|w| When::parse(w).unwrap()),
            when_text: when.map(str::to_string),
            layer,
        }
    }

    #[test]
    fn duplicates_and_shadowed() {
        let mut m = Keymap::new();
        m.push(bind("cmd+j", "workbench.togglePanel", None, Layer::Base));
        m.push(bind(
            "cmd+l",
            "editor.selectLine",
            Some("editorTextFocus"),
            Layer::Base,
        ));
        m.push(bind("cmd+j", "chat.new", None, Layer::Faustian));
        // Same keys, a narrower when: not shadowed, the base one still runs outside it.
        m.push(bind(
            "cmd+l",
            "agent.give",
            Some("terminalFocus"),
            Layer::Faustian,
        ));
        m.push(bind("cmd+e", "file.quickOpen", None, Layer::User));
        m.push(bind("cmd+e", "review.open", None, Layer::User));
        // The same binding twice is no conflict.
        m.push(bind("cmd+i", "pending.open", None, Layer::User));
        m.push(bind("cmd+i", "pending.open", None, Layer::User));
        let r = check(&m);
        assert_eq!(r.shadowed.len(), 1);
        assert_eq!(r.shadowed[0].loser.action, "workbench.togglePanel");
        assert_eq!(r.shadowed[0].winner.action, "chat.new");
        assert_eq!(r.duplicates.len(), 1);
        assert_eq!(r.duplicates[0].loser.action, "file.quickOpen");
        assert_eq!(r.duplicates[0].winner.action, "review.open");
        let j = r.to_json();
        assert_eq!(j["clean"], false);
        assert_eq!(j["duplicates"][0]["keys"], "cmd-e");
        assert_eq!(j["shadowed"][0]["loser"]["layer"], "base");
        assert_eq!(r.shadowed_in(Layer::Base).count(), 1);
    }

    #[test]
    fn a_clean_map_is_ok() {
        let mut m = Keymap::new();
        m.push(bind("cmd+k", "palette.open", None, Layer::Faustian));
        m.push(bind("cmd+k cmd+s", "keymap.open", None, Layer::Base));
        let j = check(&m).to_json();
        assert_eq!(j["clean"], true);
        assert_eq!(j["duplicates"].as_array().unwrap().len(), 0);
        assert_eq!(j["shadowed"].as_array().unwrap().len(), 0);
    }
}
