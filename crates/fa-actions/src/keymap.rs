//! The key map (plan/03 §3.5, UI-1.10): three layers, the later winning.
//!
//! 1. **Base:** VS Code's default key bindings for the OS, in VS Code's own `keybindings.json`
//!    form, with each VS Code command translated to one of ours by a map file. A binding whose
//!    command has no translation, or whose key or `when` this crate cannot read, is dropped
//!    and counted in [`Coverage`].
//! 2. **Faustian:** the design's keys (design/KLAVYE.md; `s1-focus/keys/klavye.json` today).
//! 3. **User:** `keymap.json` in the data root, VS Code's syntax too. `"-command"` removes the
//!    bindings of that command from the layers below (only on that key if it names one).
//!
//! A binding is a sequence of chords in `s1-focus`'s spelling (`cmd-k`, `ctrl-shift-p`, `f6`).
//! [`Keymap::resolve`] takes what was pressed so far and the [`Context`] it was pressed in.
//!
//! **⌘K.** The design's palette is on ⌘K, which is also the start of VS Code's ⌘K chords. A
//! sequence that is at once a whole binding and the start of longer ones runs at once *and*
//! stays pending ([`Resolution::run`] and [`Resolution::pending`] both set): the palette opens
//! without waiting, and the window sends the next key while the palette's field is empty; if
//! that completes a chord, the palette closes and the chord runs. No timeout, no lag.

use crate::when::{Context, When};
use serde_json::Value;

/// The OS a key map is for: VS Code's `mac`, `win` and `linux` key names differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Os {
    Mac,
    Win,
    Linux,
}

/// Which layer a binding came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    Base,
    Faustian,
    User,
}

impl Layer {
    pub const fn name(self) -> &'static str {
        match self {
            Layer::Base => "base",
            Layer::Faustian => "faustian",
            Layer::User => "user",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    /// The chords in order, in `s1-focus`'s spelling.
    pub keys: Vec<String>,
    pub action: String,
    pub args: Option<Value>,
    pub when: Option<When>,
    /// The `when` as written, for reports.
    pub when_text: Option<String>,
    pub layer: Layer,
}

/// What a sequence of chords does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolution {
    /// The binding in force for exactly this sequence, if any: its action and arguments.
    pub run: Option<(String, Option<Value>)>,
    /// Some binding in force starts with this sequence and is longer: wait for the next chord.
    pub pending: bool,
}

/// A chord in VS Code's spelling (`cmd+shift+p`, `ctrl+k`, `shift+alt+down`) in ours
/// (`shift-cmd-p` ordered as ctrl, alt, shift, cmd: `ctrl-alt-shift-cmd-x`). `meta` is ⌘ on
/// macOS and `win` the Windows/Super key, both `cmd` here. `None` for a key this map cannot
/// name (numpad keys, `oem_*`, media keys, …).
pub fn chord_from_vscode(text: &str) -> Option<String> {
    let lower = text.trim().to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('+').collect();
    // `cmd++` or `ctrl+=`: a trailing empty part means the key was `+` itself.
    let key = if lower.ends_with("++") {
        parts.truncate(parts.len() - 2);
        "+".to_string()
    } else {
        parts.pop()?.to_string()
    };
    let (mut ctrl, mut alt, mut shift, mut cmd) = (false, false, false, false);
    for m in parts {
        match m {
            "ctrl" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "cmd" | "meta" | "win" | "super" => cmd = true,
            _ => return None,
        }
    }
    let key = vscode_key(&key)?;
    let mut out = String::new();
    for (on, name) in [(ctrl, "ctrl"), (alt, "alt"), (shift, "shift"), (cmd, "cmd")] {
        if on {
            out.push_str(name);
            out.push('-');
        }
    }
    out.push_str(&key);
    Some(out)
}

/// A chord in our spelling with its modifiers in any order (`cmd-shift-p`, as the key tables
/// write them) in the one order (`shift-cmd-p`), as `s1_focus::chord::Chord` prints it.
pub fn chord_canonical(text: &str) -> Option<String> {
    let (mods, key) = if text == "-" {
        ("", "-")
    } else if let Some(mods) = text.strip_suffix("--") {
        (mods, "-")
    } else {
        match text.rsplit_once('-') {
            Some(("", _)) => return None,
            Some((mods, key)) => (mods, key),
            None => ("", text),
        }
    };
    let vscode: Vec<&str> = mods.split('-').filter(|m| !m.is_empty()).collect();
    if vscode.len() != mods.split('-').filter(|_| !mods.is_empty()).count() {
        return None;
    }
    let mut seen = std::collections::BTreeSet::new();
    if !vscode.iter().all(|m| seen.insert(*m)) || vscode.contains(&"meta") {
        return None;
    }
    let mut joined = vscode.join("+");
    if !joined.is_empty() {
        joined.push('+');
    }
    joined.push_str(key);
    chord_from_vscode(&joined)
}

/// A VS Code key name as a chord's key: the names that differ, and the ones kept as they are.
fn vscode_key(key: &str) -> Option<String> {
    let named = match key {
        "enter" | "escape" | "tab" | "space" | "backspace" | "delete" | "up" | "down" | "left"
        | "right" | "home" | "end" | "pageup" | "pagedown" | "insert" => key,
        "esc" => "escape",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_string());
    }
    if let Some(n) = key.strip_prefix('f')
        && let Ok(n) = n.parse::<u8>()
        && (1..=24).contains(&n)
        && !key[1..].starts_with('0')
    {
        return Some(key.to_string());
    }
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_graphic() => Some(c.to_ascii_lowercase().to_string()),
        _ => None,
    }
}

/// A binding's key text in VS Code's syntax (`cmd+k cmd+s`): the chords, or `None` if one of
/// them cannot be named.
pub fn keys_from_vscode(text: &str) -> Option<Vec<String>> {
    let keys: Option<Vec<String>> = text.split_whitespace().map(chord_from_vscode).collect();
    keys.filter(|k| !k.is_empty())
}

/// The key map in force: every layer's bindings, the later ones winning.
#[derive(Clone, Debug, Default)]
pub struct Keymap {
    bindings: Vec<Binding>,
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bindings(&self) -> &[Binding] {
        &self.bindings
    }

    /// Adds a binding on top of the ones before it.
    pub fn push(&mut self, b: Binding) {
        self.bindings.push(b);
    }

    /// Removes the bindings of `action` (on `keys` only, if given) from the layers below
    /// `layer`: VS Code's `"-command"`.
    pub fn remove(&mut self, action: &str, keys: Option<&[String]>, layer: Layer) {
        self.bindings.retain(|b| {
            !(b.layer < layer && b.action == action && keys.is_none_or(|k| b.keys == k))
        });
    }

    /// The binding in force for `keys` in `cx`: the last one pushed whose keys are exactly
    /// these and whose `when` holds.
    pub fn binding_for(&self, keys: &[String], cx: &Context) -> Option<&Binding> {
        self.bindings
            .iter()
            .rev()
            .find(|b| b.keys == keys && holds(b, cx))
    }

    /// What the chords pressed so far do in `cx` ([`Resolution`]; the ⌘K rule is in the
    /// module's notes).
    pub fn resolve(&self, pressed: &[String], cx: &Context) -> Resolution {
        let run = self
            .binding_for(pressed, cx)
            .map(|b| (b.action.clone(), b.args.clone()));
        let pending = self
            .bindings
            .iter()
            .any(|b| b.keys.len() > pressed.len() && b.keys.starts_with(pressed) && holds(b, cx));
        Resolution { run, pending }
    }
}

fn holds(b: &Binding, cx: &Context) -> bool {
    b.when.as_ref().is_none_or(|w| w.eval(cx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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

    fn k(text: &str) -> Vec<String> {
        keys_from_vscode(text).unwrap()
    }

    #[test]
    fn vscode_chords_in_our_spelling() {
        assert_eq!(chord_from_vscode("cmd+shift+p").unwrap(), "shift-cmd-p");
        assert_eq!(
            chord_from_vscode("ctrl+shift+alt+down").unwrap(),
            "ctrl-alt-shift-down"
        );
        assert_eq!(chord_from_vscode("meta+k").unwrap(), "cmd-k");
        assert_eq!(chord_from_vscode("Ctrl+K").unwrap(), "ctrl-k");
        assert_eq!(chord_from_vscode("cmd+\\").unwrap(), "cmd-\\");
        assert_eq!(chord_from_vscode("ctrl+`").unwrap(), "ctrl-`");
        assert_eq!(chord_from_vscode("cmd++").unwrap(), "cmd-+");
        assert_eq!(chord_from_vscode("f6").unwrap(), "f6");
        assert_eq!(chord_from_vscode("shift+escape").unwrap(), "shift-escape");
        for unknown in ["numpad_add", "ctrl+oem_8", "hyper+k", "f25", "f0"] {
            assert_eq!(chord_from_vscode(unknown), None, "{unknown}");
        }
        assert_eq!(k("cmd+k cmd+s"), ["cmd-k", "cmd-s"]);
        assert_eq!(chord_canonical("cmd-shift-p").unwrap(), "shift-cmd-p");
        assert_eq!(chord_canonical("alt-cmd-j").unwrap(), "alt-cmd-j");
        assert_eq!(chord_canonical("ctrl-cmd-1").unwrap(), "ctrl-cmd-1");
        assert_eq!(chord_canonical("cmd--").unwrap(), "cmd--");
        assert_eq!(chord_canonical("f6").unwrap(), "f6");
        for bad in [
            "cmd-cmd-k",
            "-k",
            "cmd--k",
            "hyper-k",
            "meta-k",
            "cmd-numpad1",
        ] {
            assert_eq!(chord_canonical(bad), None, "{bad}");
        }
        assert_eq!(keys_from_vscode("cmd+k numpad1"), None);
        assert_eq!(keys_from_vscode("  "), None);
    }

    #[test]
    fn the_later_layer_wins_and_when_decides() {
        let mut m = Keymap::new();
        m.push(bind("cmd+j", "workbench.togglePanel", None, Layer::Base));
        m.push(bind("cmd+j", "chat.new", None, Layer::Faustian));
        m.push(bind(
            "cmd+l",
            "editor.selectLine",
            Some("editorTextFocus"),
            Layer::Base,
        ));
        let cx = Context::new();
        assert_eq!(m.resolve(&k("cmd+j"), &cx).run.unwrap().0, "chat.new");
        assert_eq!(m.resolve(&k("cmd+l"), &cx), Resolution::default());
        let ed = Context::new().set("editorTextFocus", true);
        assert_eq!(
            m.resolve(&k("cmd+l"), &ed).run.unwrap().0,
            "editor.selectLine"
        );
    }

    /// plan/03 §3.5: ⌘K opens the palette at once, and a second key that completes a VS Code
    /// ⌘K chord still runs that chord.
    #[test]
    fn cmd_k_runs_at_once_and_stays_pending() {
        let mut m = Keymap::new();
        m.push(bind("cmd+k cmd+s", "keymap.open", None, Layer::Base));
        m.push(bind("cmd+k z", "pane.toggleFocusMode", None, Layer::Base));
        m.push(bind("cmd+k", "palette.open", None, Layer::Faustian));
        let cx = Context::new();
        let first = m.resolve(&k("cmd+k"), &cx);
        assert_eq!(first.run.unwrap().0, "palette.open");
        assert!(first.pending);
        let second = m.resolve(&k("cmd+k cmd+s"), &cx);
        assert_eq!(second.run.unwrap().0, "keymap.open");
        assert!(!second.pending);
        assert_eq!(
            m.resolve(&k("cmd+k z"), &cx).run.unwrap().0,
            "pane.toggleFocusMode"
        );
        assert_eq!(m.resolve(&k("cmd+k q"), &cx), Resolution::default());
    }

    #[test]
    fn minus_command_removes_from_the_layers_below() {
        let mut m = Keymap::new();
        m.push(bind("cmd+p", "file.quickOpen", None, Layer::Base));
        m.push(bind("cmd+e", "file.quickOpen", None, Layer::Base));
        m.push(bind("cmd+b", "view.sidebar", None, Layer::Base));
        // `{"key": "cmd+p", "command": "-workbench.action.quickOpen"}` after translation.
        m.remove("file.quickOpen", Some(&k("cmd+p")), Layer::User);
        let cx = Context::new();
        assert_eq!(m.resolve(&k("cmd+p"), &cx), Resolution::default());
        assert_eq!(m.resolve(&k("cmd+e"), &cx).run.unwrap().0, "file.quickOpen");
        // No key: every binding of the command goes.
        m.remove("file.quickOpen", None, Layer::User);
        assert_eq!(m.resolve(&k("cmd+e"), &cx), Resolution::default());
        assert_eq!(m.resolve(&k("cmd+b"), &cx).run.unwrap().0, "view.sidebar");
    }

    #[test]
    fn args_travel_with_the_binding() {
        let mut m = Keymap::new();
        m.push(Binding {
            args: Some(json!({"index": 2})),
            ..bind("cmd+2", "agent.goto", None, Layer::Faustian)
        });
        assert_eq!(
            m.resolve(&k("cmd+2"), &Context::new()).run,
            Some(("agent.goto".into(), Some(json!({"index": 2}))))
        );
    }
}
