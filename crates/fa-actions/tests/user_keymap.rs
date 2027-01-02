//! The user's keymap.json (00fyzh, UI-1.11): a file imported from VS Code works, `-command`
//! removes, and `check_user` is what `faustian ui keymap check` prints.

use fa_actions::keymap::{Layer, Os};
use fa_actions::layers::{self, FAUSTIAN_KEYS, Why};
use fa_actions::when::Context;
use serde_json::json;

/// A user's VS Code keybindings.json as VS Code writes it: comments, a trailing comma, VS Code
/// command ids, one of ours with arguments, a removal, a `when`, and two entries we cannot take.
const IMPORTED: &str = r#"// Place your key bindings in this file to override the defaults
[
    {
        "key": "cmd+k cmd+s",
        "command": "workbench.action.splitEditor"
    },
    {
        "key": "ctrl+alt+n",
        "command": "agent.new",
        "args": { "count": 2 }
    },
    /* the panel key goes */
    {
        "key": "cmd+j",
        "command": "-workbench.action.togglePanel"
    },
    {
        "key": "cmd+k cmd+t",
        "command": "workbench.action.selectTheme"
    },
    {
        "key": "f7",
        "command": "workbench.action.quickOpen",
        "when": "resourceFilename =~ /test/"
    },
    {
        "key": "cmd+k cmd+o",
        "command": "workbench.action.files.openFolder",
        "when": "!inQuickOpen",
    },
]
"#;

fn press(map: &fa_actions::keymap::Keymap, keys: &[&str], cx: &Context) -> Option<String> {
    let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
    map.resolve(&keys, cx).run.map(|(a, _)| a)
}

#[test]
fn an_imported_vscode_file_works() {
    let (map, coverage) = layers::defaults(FAUSTIAN_KEYS, Some(IMPORTED), Os::Mac).unwrap();
    let cx = Context::new();
    // A VS Code command, on a chord of its own: ⌘K opens the palette and waits, ⌘S splits.
    assert_eq!(
        press(&map, &["cmd-k"], &cx).as_deref(),
        Some("palette.open")
    );
    assert_eq!(
        press(&map, &["cmd-k", "cmd-s"], &cx).as_deref(),
        Some("pane.split")
    );
    // One of ours, with arguments that fit its schema.
    let run = map.resolve(&["ctrl-alt-n".to_string()], &cx).run.unwrap();
    assert_eq!(run, ("agent.new".to_string(), Some(json!({"count": 2}))));
    // A user's binding with a `when` is not taken: the app sets no context keys yet, so it
    // would never run. VS Code's own ⌘K ⌘O (open folder) is what the chord does.
    assert!(
        !map.bindings()
            .iter()
            .any(|b| b.layer == Layer::User && b.when.is_some())
    );
    // The removal took VS Code's ⌘J (the panel) away; the Faustian layer's ⌘J, a new chat, runs.
    assert!(
        !map.bindings()
            .iter()
            .any(|b| b.layer == Layer::Base && b.keys == ["cmd-j"])
    );
    assert_eq!(press(&map, &["cmd-j"], &cx).as_deref(), Some("chat.new"));
    // What could not be taken is reported with its reason, nothing else is lost.
    let why: Vec<(&str, &Why)> = coverage
        .dropped
        .iter()
        .map(|d| (d.command.as_str(), &d.why))
        .collect();
    assert_eq!(why.len(), 3, "{why:?}");
    assert_eq!(why[0], ("workbench.action.selectTheme", &Why::Unmapped));
    // A `when` outside the kept grammar says so; one inside it, that the app has no keys yet.
    assert!(matches!(
        why[1],
        ("workbench.action.quickOpen", Why::When(_))
    ));
    assert_eq!(
        why[2],
        ("workbench.action.files.openFolder", &Why::NoContext)
    );
    assert_eq!(
        Why::NoContext.reason(),
        "when: the app has no context keys yet"
    );
}

#[test]
fn the_shipped_maps_are_clean() {
    for os in [Os::Mac, Os::Win, Os::Linux] {
        let c = layers::check_user(None, os).unwrap();
        assert!(c.clean(), "{os:?}: {:?}", c.conflicts.duplicates);
        assert_eq!(c.taken, 0);
        assert!(c.bindings > 40, "{os:?}: {}", c.bindings);
        // VS Code's ⌘J / Ctrl+J (the panel) gives way to the Faustian layer's new chat
        // (design/KLAVYE.md, "VS Code tabanıyla çakışmalar"): shadowed, reported, not refused.
        let j = if os == Os::Mac { "cmd-j" } else { "ctrl-j" };
        assert!(
            c.conflicts
                .shadowed_in(Layer::Base)
                .any(|s| s.keys == [j] && s.winner.action == "chat.new"),
            "{os:?}"
        );
    }
}

#[test]
fn check_reports_the_users_file() {
    let c = layers::check_user(Some(IMPORTED), Os::Mac).unwrap();
    assert!(c.invalid.is_none());
    assert_eq!(c.taken, 3);
    assert_eq!(c.dropped.len(), 3);
    assert!(!c.clean(), "two entries were not taken");

    // Two entries of the user's on the same key and `when`, doing different things: the first
    // never runs.
    let dup = r#"[
        {"key": "ctrl+alt+p", "command": "pane.split"},
        {"key": "ctrl+alt+p", "command": "pane.close"}
    ]"#;
    let c = layers::check_user(Some(dup), Os::Win).unwrap();
    assert!(c.dropped.is_empty());
    assert_eq!(c.conflicts.duplicates.len(), 1);
    let d = &c.conflicts.duplicates[0];
    assert_eq!(
        (d.loser.action.as_str(), d.winner.action.as_str()),
        ("pane.split", "pane.close")
    );
    assert_eq!(d.loser.layer, Layer::User);
    assert!(!c.clean());

    // A clean file.
    let ok = r#"[{"key": "ctrl+alt+p", "command": "pane.split"}]"#;
    assert!(layers::check_user(Some(ok), Os::Linux).unwrap().clean());
}

#[test]
fn a_file_that_does_not_read_keeps_the_defaults_and_says_where() {
    // The line and column are the file's, comments and all.
    let bad =
        "// mine\n[\n  /* one\n     two */ {\"key\": \"f7\" \"command\": \"pane.split\"}\n]\n";
    let c = layers::check_user(Some(bad), Os::Mac).unwrap();
    let inv = c.invalid.as_ref().expect("invalid");
    assert_eq!((inv.line, inv.column), (4, 26), "{}", inv.message);
    // The message does not say the place twice; the notice is one sentence in each language.
    assert_eq!(inv.message, "expected `,` or `}`");
    assert_eq!(
        inv.notice(fa_actions::Locale::En),
        "keymap.json does not read (line 4, column 26): expected `,` or `}`. The default keys stay."
    );
    assert!(
        inv.notice(fa_actions::Locale::Tr)
            .starts_with("keymap.json okunamadı (satır 4, sütun 26)")
    );
    assert!(!c.clean());
    assert_eq!(c.taken, 0);
    assert!(c.conflicts.duplicates.is_empty(), "the defaults' report");
    let c = layers::check_user(Some("{\"key\": \"f7\"}"), Os::Mac).unwrap();
    assert!(c.invalid.is_some(), "an object, not a list");
}
