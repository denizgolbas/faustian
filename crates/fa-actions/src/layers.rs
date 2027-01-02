//! Reading the key map's layers (see `keymap`'s notes).
//!
//! - The Faustian layer is `s1-focus/keys/klavye.json`'s form: each binding has `mac` and
//!   `other` chords in our spelling.
//! - The base and the user layers are VS Code's `keybindings.json` form: a list of
//!   `{ "key", "command", "when"?, "args"? }`, with `//` and `/* */` comments and trailing
//!   commas allowed, as VS Code allows them. A command is ours if the registry has it, or a VS
//!   Code command the translation map names; `"-command"` removes.

use crate::keymap::{Binding, Keymap, Layer, Os, chord_canonical, keys_from_vscode};
use crate::when::When;
use serde_json::{Value, json};

/// Why a binding of a VS Code-form file was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The command is neither ours nor in the translation map.
    Unmapped,
    /// A chord of its key cannot be named (numpad, `oem_*`, media keys, …).
    Key,
    /// Its `when` uses what the kept grammar does not have (`=~`, `<`, …).
    When(String),
    /// Its arguments do not fit the action's schema.
    Args(String),
    /// The entry is not `{key, command, …}`.
    Malformed(String),
    /// A user's binding with a `when`: the app sets no context keys yet, so it would never
    /// run. One reason for the app's report and `faustian ui keymap check` (00fyzh).
    NoContext,
}

impl Why {
    pub fn reason(&self) -> String {
        match self {
            Why::Unmapped => "unmapped".into(),
            Why::Key => "key".into(),
            Why::When(e) => format!("when: {e}"),
            Why::Args(e) => format!("args: {e}"),
            Why::Malformed(e) => format!("malformed: {e}"),
            Why::NoContext => "when: the app has no context keys yet".into(),
        }
    }
}

/// One entry of a VS Code-form file that was not taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Dropped {
    pub key: String,
    pub command: String,
    pub why: Why,
}

/// What one entry of a VS Code-form file does to the map.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Add(Binding),
    /// `"-command"`: the action, and the keys if the entry names any.
    Remove {
        action: String,
        keys: Option<Vec<String>>,
    },
}

/// A VS Code command → our action, with fixed arguments if the command needs them: the
/// `vscode-map.toml` file (plan/03 §3.5).
///
/// The file is the part of TOML it needs, read by hand (no TOML crate): `#` comments and one
/// `"vscode.command" = "our.action"` per line; a value may carry the action's arguments as
/// JSON after a space, in a literal string: `"…openEditorAtIndex2" = 'agent.goto {"index": 2}'`.
#[derive(Clone, Debug, Default)]
pub struct Translation(Vec<(String, String, Option<Value>)>);

fn toml_string(text: &str) -> Option<(&str, &str)> {
    let quote = text.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let body = &text[1..];
    let end = body.find(quote)?;
    let inner = &body[..end];
    // A basic string with an escape would need TOML's escapes; the map never needs one.
    (quote == '\'' || !inner.contains('\\')).then_some((inner, &body[end + 1..]))
}

impl Translation {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut out: Vec<(String, String, Option<Value>)> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = || format!("vscode-map.toml:{}", n + 1);
            let (key, rest) = toml_string(line).ok_or_else(|| format!("{}: a quoted key", at()))?;
            let rest = rest
                .trim_start()
                .strip_prefix('=')
                .ok_or_else(|| format!("{}: `=` after the key", at()))?
                .trim_start();
            let (value, tail) =
                toml_string(rest).ok_or_else(|| format!("{}: a quoted value", at()))?;
            let tail = tail.trim();
            if !(tail.is_empty() || tail.starts_with('#')) {
                return Err(format!("{}: text after the value", at()));
            }
            let (action, args) = match value.split_once(' ') {
                Some((a, json)) => {
                    let v: Value = serde_json::from_str(json)
                        .map_err(|e| format!("{}: the arguments: {e}", at()))?;
                    (a, Some(v))
                }
                None => (value, None),
            };
            if out.iter().any(|(k, _, _)| k == key) {
                return Err(format!("{}: {key} is in the map twice", at()));
            }
            crate::check(action, args.as_ref(), crate::Surfaces::KEYMAP)
                .map_err(|e| format!("{}: {key} → {action}: {e:?}", at()))?;
            out.push((key.to_string(), action.to_string(), args));
        }
        Ok(Self(out))
    }

    /// Our action and arguments for a VS Code command, if the map has it.
    pub fn get(&self, command: &str) -> Option<(String, Option<Value>)> {
        self.0
            .iter()
            .find(|(k, _, _)| k == command)
            .map(|(_, a, args)| (a.clone(), args.clone()))
    }

    /// The VS Code commands the map has, in its order.
    pub fn commands(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(k, _, _)| k.as_str())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// VS Code's JSON with comments as plain JSON: comments outside strings and a comma right
/// before `]` or `}` become spaces (a comment's line breaks stay), so a parse error's line and
/// column are the file's.
pub fn strip_jsonc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut in_str = false;
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match (c, chars.get(i + 1)) {
            ('"', _) => {
                in_str = true;
                out.push(c);
                i += 1;
            }
            ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    out.push(' ');
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                let end = (i + 2..chars.len().saturating_sub(1))
                    .find(|&k| chars[k] == '*' && chars[k + 1] == '/')
                    .map_or(chars.len(), |k| k + 2);
                for &k in &chars[i..end] {
                    out.push(if k == '\n' { '\n' } else { ' ' });
                }
                i = end;
            }
            (',', _) => {
                let rest = chars[i + 1..].iter().find(|c| !c.is_whitespace());
                out.push(if matches!(rest, Some(']') | Some('}')) {
                    ' '
                } else {
                    c
                });
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The entries of a VS Code-form file for `layer`, and the ones dropped.
pub fn vscode_layer(
    text: &str,
    translation: &Translation,
    layer: Layer,
) -> Result<(Vec<Entry>, Vec<Dropped>), String> {
    let v: Value = serde_json::from_str(&strip_jsonc(text)).map_err(|e| e.to_string())?;
    let list = v.as_array().ok_or("a keybindings file is a list")?;
    let mut entries = Vec::new();
    let mut dropped = Vec::new();
    for e in list {
        let key = e["key"].as_str().unwrap_or_default().to_string();
        let Some(command) = e["command"].as_str().map(str::to_string) else {
            dropped.push(Dropped {
                key,
                command: String::new(),
                why: Why::Malformed("no command".into()),
            });
            continue;
        };
        let mut drop = |why| {
            dropped.push(Dropped {
                key: key.clone(),
                command: command.clone(),
                why,
            })
        };
        let (removal, name) = match command.strip_prefix('-') {
            Some(n) => (true, n),
            None => (false, command.as_str()),
        };
        let Some((action, fixed)) = translate(name, translation) else {
            drop(Why::Unmapped);
            continue;
        };
        let keys = if key.trim().is_empty() {
            None
        } else {
            match keys_from_vscode(&key) {
                Some(k) => Some(k),
                None => {
                    drop(Why::Key);
                    continue;
                }
            }
        };
        if removal {
            entries.push(Entry::Remove { action, keys });
            continue;
        }
        let Some(keys) = keys else {
            drop(Why::Malformed("no key".into()));
            continue;
        };
        let when_text = e["when"].as_str().map(str::to_string);
        let when = match when_text.as_deref().map(When::parse).transpose() {
            Ok(w) => w,
            Err(err) => {
                drop(Why::When(err));
                continue;
            }
        };
        if when.is_some() && layer == Layer::User {
            drop(Why::NoContext);
            continue;
        }
        let args = e.get("args").cloned().or(fixed);
        if let Err(err) = crate::check(&action, args.as_ref(), crate::Surfaces::KEYMAP) {
            drop(Why::Args(format!("{err:?}")));
            continue;
        }
        entries.push(Entry::Add(Binding {
            keys,
            action,
            args,
            when,
            when_text,
            layer,
        }));
    }
    Ok((entries, dropped))
}

/// Ours if the registry has it, else the translation map's.
fn translate(command: &str, translation: &Translation) -> Option<(String, Option<Value>)> {
    if crate::find(command).is_some() {
        return Some((command.to_string(), None));
    }
    translation.get(command)
}

/// The Faustian layer from a key table in `klavye.json`'s form, for `os`.
pub fn faustian_layer(text: &str, os: Os) -> Result<Vec<Binding>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let list = v["bindings"]
        .as_array()
        .ok_or("a key table has `bindings`")?;
    let side = if os == Os::Mac { "mac" } else { "other" };
    let mut out = Vec::new();
    for b in list {
        let action = b["action"].as_str().ok_or("a binding without `action`")?;
        let args = b.get("args").cloned();
        crate::check(action, args.as_ref(), crate::Surfaces::KEYMAP)
            .map_err(|e| format!("{action}: {e:?}"))?;
        for chord in b[side].as_array().into_iter().flatten() {
            let text = chord.as_str().unwrap_or_default();
            let c = chord_canonical(text).ok_or_else(|| format!("{action}: chord {text:?}"))?;
            out.push(Binding {
                keys: vec![c],
                action: action.to_string(),
                args: args.clone(),
                when: None,
                when_text: None,
                layer: Layer::Faustian,
            });
        }
    }
    Ok(out)
}

/// What a built map kept and dropped from its VS Code-form layers: the coverage report.
#[derive(Clone, Debug, Default)]
pub struct Coverage {
    pub kept: usize,
    pub dropped: Vec<Dropped>,
}

impl Coverage {
    /// The report as JSON: how many entries were kept, how many dropped for each reason, and
    /// the dropped commands, each once, sorted.
    pub fn to_json(&self) -> Value {
        let mut reasons: std::collections::BTreeMap<String, usize> = Default::default();
        let mut unmapped: Vec<&str> = Vec::new();
        for d in &self.dropped {
            let r = match &d.why {
                Why::When(_) => "when".to_string(),
                Why::Args(_) => "args".to_string(),
                Why::Malformed(_) => "malformed".to_string(),
                other => other.reason(),
            };
            *reasons.entry(r).or_default() += 1;
            if d.why == Why::Unmapped {
                unmapped.push(d.command.trim_start_matches('-'));
            }
        }
        unmapped.sort_unstable();
        unmapped.dedup();
        json!({
            "kept": self.kept,
            "dropped": self.dropped.len(),
            "byReason": reasons,
            "unmappedCommands": unmapped,
        })
    }
}

/// `keys/vscode-map.toml`: VS Code command → our action.
pub const VSCODE_MAP: &str = include_str!("../keys/vscode-map.toml");

/// VS Code's default key bindings for the mapped commands on `os`, generated from the
/// MIT-licensed microsoft/vscode sources by `cargo xtask keymap` (see the file's header).
pub fn vscode_base(os: Os) -> &'static str {
    match os {
        Os::Mac => include_str!("../keys/vscode-base-mac.json"),
        Os::Win => include_str!("../keys/vscode-base-win.json"),
        Os::Linux => include_str!("../keys/vscode-base-linux.json"),
    }
}

/// The three layers on `os`: the generated VS Code base, Faustian's own key table
/// (`faustian`, in s1-focus's `keys/*.json` form) and the user's keymap.json, if any.
pub fn defaults(faustian: &str, user: Option<&str>, os: Os) -> Result<(Keymap, Coverage), String> {
    let t = Translation::parse(VSCODE_MAP)?;
    build(vscode_base(os), &t, faustian, user, os)
}

/// The key map for `os`: the base (VS Code's defaults, translated), the Faustian table and the
/// user's file, in that order; with the coverage of the two VS Code-form layers.
pub fn build(
    base: &str,
    translation: &Translation,
    faustian: &str,
    user: Option<&str>,
    os: Os,
) -> Result<(Keymap, Coverage), String> {
    let mut map = Keymap::new();
    let mut coverage = Coverage::default();
    let (entries, dropped) = vscode_layer(base, translation, Layer::Base)?;
    coverage.dropped.extend(dropped);
    apply(&mut map, entries, Layer::Base, &mut coverage);
    for b in faustian_layer(faustian, os)? {
        map.push(b);
    }
    if let Some(user) = user {
        let (entries, dropped) = vscode_layer(user, translation, Layer::User)?;
        coverage.dropped.extend(dropped);
        apply(&mut map, entries, Layer::User, &mut coverage);
    }
    Ok((map, coverage))
}

fn apply(map: &mut Keymap, entries: Vec<Entry>, layer: Layer, coverage: &mut Coverage) {
    for e in entries {
        coverage.kept += 1;
        match e {
            Entry::Add(b) => map.push(b),
            Entry::Remove { action, keys } => map.remove(&action, keys.as_deref(), layer),
        }
    }
}

/// Faustian's key table in force: s1-focus's `klavye` (its `DEFAULT`). s1-focus pulls GPUI, so
/// the file is read from there, not through the crate: one file, no copy.
pub const FAUSTIAN_KEYS: &str = include_str!("../../s1-focus/keys/klavye.json");

/// A user keymap.json that does not read as JSON: the app ignores it and keeps the defaults
/// (plan/03 §8), and the check says where.
#[derive(Clone, Debug, PartialEq)]
pub struct Invalid {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl Invalid {
    /// The one sentence the app's notice and `faustian ui keymap check` say.
    pub fn notice(&self, locale: fa_ui::i18n::Locale) -> String {
        fa_ui::i18n::text_with(
            fa_ui::i18n::Key::KeymapInvalid,
            locale,
            &[
                ("line", &self.line),
                ("column", &self.column),
                ("message", &self.message),
            ],
        )
    }
}

/// What `faustian ui keymap check` reports (plan/03 §3.5, UI-1.11).
#[derive(Clone, Debug)]
pub struct Check {
    /// The user's file did not read; the rest is the defaults' report.
    pub invalid: Option<Invalid>,
    /// The user's entries that were taken (bindings and removals).
    pub taken: usize,
    /// The user's entries that were not, and why.
    pub dropped: Vec<Dropped>,
    /// The bindings of the map in force.
    pub bindings: usize,
    pub conflicts: crate::conflicts::Report,
}

impl Check {
    /// Nothing to fix: the file reads, every entry of it was taken, no layer has duplicates.
    /// Shadowing across layers is how the layers work and does not count.
    pub fn clean(&self) -> bool {
        self.invalid.is_none() && self.dropped.is_empty() && self.conflicts.duplicates.is_empty()
    }
}

/// Checks the user's keymap.json (`None`: there is none) over the defaults on `os`. `Err` only
/// when the shipped files do not read, which their tests rule out.
pub fn check_user(user: Option<&str>, os: Os) -> Result<Check, String> {
    load_user(user, os).map(|(_, check)| check)
}

/// The map in force with the user's keymap.json (`None`: there is none) on `os`, and its
/// check: what the app puts in force and reports. A file that does not read leaves the
/// defaults (`Check::invalid` says where).
pub fn load_user(user: Option<&str>, os: Os) -> Result<(Keymap, Check), String> {
    let invalid = user.and_then(|text| {
        let parsed: Result<Value, _> = serde_json::from_str(&strip_jsonc(text));
        match parsed {
            Err(e) => {
                // serde's text ends in " at line L column C", which the fields already hold.
                let text = e.to_string();
                let message = match text.rfind(" at line ") {
                    Some(at) => text[..at].to_string(),
                    None => text,
                };
                Some(Invalid {
                    line: e.line(),
                    column: e.column(),
                    message,
                })
            }
            Ok(v) if !v.is_array() => Some(Invalid {
                line: 1,
                column: 1,
                message: "a keymap.json is a list of bindings".into(),
            }),
            Ok(_) => None,
        }
    });
    let user = if invalid.is_some() { None } else { user };
    let t = Translation::parse(VSCODE_MAP)?;
    let (taken, dropped) = match user {
        Some(text) => {
            let (entries, dropped) = vscode_layer(text, &t, Layer::User)?;
            (entries.len(), dropped)
        }
        None => (0, Vec::new()),
    };
    let (map, _) = build(vscode_base(os), &t, FAUSTIAN_KEYS, user, os)?;
    let check = Check {
        invalid,
        taken,
        dropped,
        bindings: map.bindings().len(),
        conflicts: crate::conflicts::check(&map),
    };
    Ok((map, check))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::when::Context;

    const MAP: &str = r#"
        # VS Code → ours
        "workbench.action.splitEditor" = "pane.split"
        "workbench.action.quickOpen" = "file.quickOpen"   # ⌘P
        "workbench.action.openEditorAtIndex2" = 'agent.goto {"index": 2}'
    "#;

    #[test]
    fn the_map_file_and_its_refusals() {
        let t = Translation::parse(MAP).unwrap();
        assert_eq!(
            t.get("workbench.action.quickOpen").unwrap().0,
            "file.quickOpen"
        );
        assert_eq!(
            t.get("workbench.action.openEditorAtIndex2").unwrap().1,
            Some(json!({"index": 2}))
        );
        for (bad, why) in [
            ("a = \"pane.split\"", "a quoted key"),
            ("\"a\" \"pane.split\"", "`=` after the key"),
            ("\"a\" = pane.split", "a quoted value"),
            ("\"a\" = \"pane.split\" x", "text after the value"),
            ("\"a\" = \"pane.nothing\"", "Unknown"),
            ("\"a\" = 'agent.goto {\"index\": 0}'", "BadArgs"),
            ("\"a\" = \"pane.split\"\n\"a\" = \"pane.close\"", "twice"),
        ] {
            let e = Translation::parse(bad).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
    }

    #[test]
    fn jsonc_comments_and_trailing_commas() {
        let text = r#"// head
        [ /* a */ { "key": "cmd+k", "command": "x // not a comment", }, ]"#;
        let v: Value = serde_json::from_str(&strip_jsonc(text)).unwrap();
        assert_eq!(v[0]["command"], "x // not a comment");
        assert_eq!(v.as_array().unwrap().len(), 1);
        assert_eq!(strip_jsonc(r#"{"a": "q\"//,"}"#), r#"{"a": "q\"//,"}"#);
    }

    #[test]
    fn a_vscode_file_translates_drops_and_removes() {
        let t = Translation::parse(MAP).unwrap();
        assert_eq!(t.len(), 3);
        let file = r#"[
            { "key": "cmd+\\", "command": "workbench.action.splitEditor" },
            { "key": "cmd+2", "command": "workbench.action.openEditorAtIndex2" },
            { "key": "cmd+k cmd+s", "command": "workbench.action.openGlobalKeybindings" },
            { "key": "numpad_add", "command": "pane.split" },
            { "key": "cmd+u", "command": "pane.split", "when": "resourceFilename =~ /x/" },
            { "key": "cmd+g", "command": "agent.goto", "args": { "index": 11 } },
            { "key": "cmd+p", "command": "-workbench.action.quickOpen" },
            { "key": "cmd+y", "command": "layout.set", "args": { "mode": "grid" }, "when": "!inputFocus" },
        ]"#;
        let (entries, dropped) = vscode_layer(file, &t, Layer::User).unwrap();
        let reasons: Vec<(String, String)> = dropped
            .iter()
            .map(|d| (d.command.clone(), d.why.reason()))
            .collect();
        assert_eq!(
            reasons[0],
            (
                "workbench.action.openGlobalKeybindings".into(),
                "unmapped".into()
            )
        );
        assert_eq!(reasons[1], ("pane.split".into(), "key".into()));
        assert!(reasons[2].1.starts_with("when: "));
        assert!(reasons[3].1.starts_with("args: "));
        // The user's `when` of the kept grammar: the app has no context keys yet.
        assert_eq!(reasons[4], ("layout.set".into(), Why::NoContext.reason()));
        assert_eq!(dropped.len(), 5);
        assert_eq!(entries.len(), 3);
        // VS Code's own layer keeps its `when`s: they are the defaults' and stay.
        let (base, dropped) = vscode_layer(file, &t, Layer::Base).unwrap();
        assert_eq!((base.len(), dropped.len()), (4, 4));
        assert!(matches!(&base[3], Entry::Add(b) if b.when_text.as_deref() == Some("!inputFocus")));
        assert!(
            matches!(&entries[1], Entry::Add(b) if b.action == "agent.goto" && b.args == Some(json!({"index": 2})))
        );
        assert_eq!(
            entries[2],
            Entry::Remove {
                action: "file.quickOpen".into(),
                keys: Some(vec!["cmd-p".into()])
            }
        );
    }

    #[test]
    fn the_faustian_layer_reads_klavye() {
        let text = include_str!("../../s1-focus/keys/klavye.json");
        let mac = faustian_layer(text, Os::Mac).unwrap();
        let win = faustian_layer(text, Os::Win).unwrap();
        let find =
            |l: &[Binding], k: &str| l.iter().find(|b| b.keys == [k]).map(|b| b.action.clone());
        assert_eq!(find(&mac, "shift-cmd-p").as_deref(), Some("palette.open"));
        assert_eq!(find(&mac, "alt-cmd-j").as_deref(), Some("chat.search"));
        assert_eq!(find(&win, "ctrl-alt-j").as_deref(), Some("chat.search"));
        assert_eq!(find(&win, "ctrl-shift-p").as_deref(), Some("palette.open"));
        assert!(mac.len() >= 40);
    }

    #[test]
    fn build_puts_the_user_on_top_and_reports_coverage() {
        let t = Translation::parse(MAP).unwrap();
        let base = r#"[
            { "key": "cmd+\\", "command": "workbench.action.splitEditor" },
            { "key": "cmd+p", "command": "workbench.action.quickOpen" },
            { "key": "cmd+k cmd+s", "command": "workbench.action.openGlobalKeybindings" },
        ]"#;
        let faustian =
            r#"{"bindings": [{"action": "palette.open", "mac": ["cmd-k"], "other": ["ctrl-k"]}]}"#;
        let user = r#"[{ "key": "cmd+p", "command": "-workbench.action.quickOpen" },
                       { "key": "cmd+e", "command": "workbench.action.quickOpen" }]"#;
        let (map, cov) = build(base, &t, faustian, Some(user), Os::Mac).unwrap();
        let cx = Context::new();
        let run = |k: &[&str]| {
            let keys: Vec<String> = k.iter().map(|s| s.to_string()).collect();
            map.resolve(&keys, &cx).run.map(|r| r.0)
        };
        assert_eq!(run(&["cmd-\\"]).as_deref(), Some("pane.split"));
        assert_eq!(run(&["cmd-p"]), None);
        assert_eq!(run(&["cmd-e"]).as_deref(), Some("file.quickOpen"));
        assert_eq!(run(&["cmd-k"]).as_deref(), Some("palette.open"));
        let report = cov.to_json();
        assert_eq!(report["kept"], 4);
        assert_eq!(report["dropped"], 1);
        assert_eq!(
            report["unmappedCommands"],
            json!(["workbench.action.openGlobalKeybindings"])
        );
    }
}
