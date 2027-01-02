//! The generated VS Code base (00fyzh, UI-1.10): it matches vscode-map.toml, every entry in it
//! reads, and every `cmd+k *` chord in the key map fires.

use std::collections::BTreeSet;

use fa_actions::keymap::{Binding, Layer, Os};
use fa_actions::layers::{self, Translation, VSCODE_MAP};
use fa_actions::when::Context;
use serde_json::Value;

const KLAVYE: &str = include_str!("../../s1-focus/keys/klavye.json");
const COVERAGE: &str = include_str!("../keys/vscode-coverage.json");
const OSES: [(&str, Os); 3] = [("mac", Os::Mac), ("win", Os::Win), ("linux", Os::Linux)];

#[test]
fn the_base_files_carry_their_source_and_licence() {
    for (name, os) in OSES {
        let text = layers::vscode_base(os);
        for needle in [
            "microsoft/vscode",
            "version 1.151.1",
            "commit 5333c1dd678257d8b3d71cbd683e0923ad2d3d0d",
            "// MIT License",
            "Copyright (c) 2015 - present Microsoft Corporation",
            "THE SOFTWARE IS PROVIDED \"AS IS\"",
        ] {
            assert!(
                text.contains(needle),
                "vscode-base-{name}.json lacks {needle:?}"
            );
        }
    }
}

#[test]
fn the_base_holds_only_mapped_commands_and_all_of_them_read() {
    let t = Translation::parse(VSCODE_MAP).unwrap();
    let mapped: BTreeSet<&str> = t.commands().collect();
    let coverage: Value = serde_json::from_str(COVERAGE).unwrap();
    for (name, os) in OSES {
        let text = layers::vscode_base(os);
        let list: Value = serde_json::from_str(&layers::strip_jsonc(text)).unwrap();
        let mut bound = BTreeSet::new();
        for e in list.as_array().unwrap() {
            let c = e["command"].as_str().unwrap();
            assert!(mapped.contains(c), "{name}: {c} is not in vscode-map.toml");
            bound.insert(c);
        }
        let (entries, dropped) = layers::vscode_layer(text, &t, Layer::Base).unwrap();
        assert!(dropped.is_empty(), "{name}: dropped {dropped:?}");
        assert_eq!(entries.len(), list.as_array().unwrap().len());
        // A map edit needs `cargo xtask keymap` again: each mapped command is either bound or
        // listed as having no default key on this OS.
        let without: BTreeSet<&str> = coverage[name]["mappedWithoutKey"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let both: BTreeSet<&str> = bound.union(&without).copied().collect();
        assert_eq!(
            both, mapped,
            "{name}: run `cargo xtask keymap --vscode <checkout>`"
        );
        assert_eq!(coverage[name]["kept"], list.as_array().unwrap().len());
        assert_eq!(coverage[name]["dropped"], Value::Array(vec![]), "{name}");
    }
}

/// A context in which `b`'s `when` holds: the first assignment of its keys that does.
fn context_for(b: &Binding) -> Context {
    let Some(w) = &b.when else {
        return Context::new();
    };
    let keys = w.keys();
    assert!(keys.len() <= 8, "{:?}", b.when_text);
    for mask in 0u32..(1 << keys.len()) {
        let mut cx = Context::new();
        for (i, k) in keys.iter().enumerate() {
            cx = cx.set(k, mask & (1 << i) != 0);
        }
        if w.eval(&cx) {
            return cx;
        }
    }
    panic!("no context satisfies {:?}", b.when_text);
}

#[test]
fn every_cmd_k_chord_fires() {
    for (name, os) in OSES {
        let (map, _) = layers::defaults(KLAVYE, None, os).unwrap();
        let lead = if os == Os::Mac { "cmd-k" } else { "ctrl-k" };
        let chords: Vec<&Binding> = map
            .bindings()
            .iter()
            .filter(|b| b.keys.len() == 2 && b.keys[0] == lead)
            .collect();
        assert!(chords.len() >= 7, "{name}: {} cmd+k chords", chords.len());
        for b in chords {
            let cx = context_for(b);
            // The ⌘K rule (plan/03 §3.5): the palette opens at once and the chord stays open.
            let first = map.resolve(&b.keys[..1], &cx);
            assert_eq!(
                first.run.as_ref().map(|r| r.0.as_str()),
                Some("palette.open"),
                "{name}: {lead}"
            );
            assert!(
                first.pending,
                "{name}: {lead} does not wait for {:?}",
                b.keys
            );
            // The second key runs the binding in force for the chord: this one, unless a
            // later layer binds the same keys.
            let run = map.resolve(&b.keys, &cx).run;
            let in_force = map.binding_for(&b.keys, &cx).expect("a binding holds");
            assert_eq!(
                run,
                Some((in_force.action.clone(), in_force.args.clone())),
                "{name}: {:?}",
                b.keys
            );
            if in_force.layer == b.layer {
                assert_eq!(in_force.action, b.action, "{name}: {:?}", b.keys);
            }
            assert!(
                fa_actions::check(
                    &in_force.action,
                    in_force.args.as_ref(),
                    fa_actions::Surfaces::KEYMAP
                )
                .is_ok(),
                "{name}: {:?}",
                b.keys
            );
        }
    }
}

#[test]
fn the_vscode_keys_reach_our_actions() {
    let cases = [
        (Os::Mac, "shift-cmd-p", "palette.open"),
        (Os::Win, "ctrl-shift-p", "palette.open"),
        (Os::Linux, "ctrl-p", "file.quickOpen"),
        (Os::Mac, "cmd-\\", "pane.split"),
        (Os::Win, "ctrl-`", "drawer.toggle"),
        (Os::Mac, "cmd-,", "settings.open"),
        (Os::Win, "ctrl-f4", "pane.close"),
    ];
    for (os, chord, action) in cases {
        let (map, _) = layers::defaults(KLAVYE, None, os).unwrap();
        let run = map.resolve(&[chord.to_string()], &Context::new()).run;
        assert_eq!(run.map(|r| r.0), Some(action.to_string()), "{os:?} {chord}");
    }
}
