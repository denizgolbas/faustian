//! UI-1.9: every action has a TR/EN title, surfaces and a schema; the dump is a golden file; the
//! key tables in force name only registered actions.

use fa_actions::{ACTIONS, ActionError, Surfaces, check, check_schema, dump, find, list, validate};
use fa_ui::i18n::Locale;
use serde_json::{Value, json};

const GOLDEN: &str = include_str!("golden/actions.json");

/// The dump is the golden file. After a deliberate change:
/// `cargo run -q -p fa-actions --example dump > crates/fa-actions/tests/golden/actions.json`.
#[test]
fn the_dump_is_the_golden_file() {
    let golden: Value = serde_json::from_str(GOLDEN).expect("the golden file parses");
    let now = dump();
    if now != golden {
        let pretty = serde_json::to_string_pretty(&now).unwrap();
        panic!(
            "fa-actions' dump is not tests/golden/actions.json; if the change is meant, run \
             `cargo run -q -p fa-actions --example dump > crates/fa-actions/tests/golden/actions.json`.\n\
             The dump now:\n{pretty}"
        );
    }
    assert_eq!(golden["actions"].as_array().unwrap().len(), ACTIONS.len());
}

/// `area.verb`, as `s1_focus::keymap::valid_action` has it, and each id once.
#[test]
fn ids_are_well_formed_and_unique() {
    let mut ids: Vec<&str> = ACTIONS.iter().map(|a| a.id).collect();
    for id in &ids {
        let (area, verb) = id.split_once('.').unwrap_or_else(|| panic!("{id}: no dot"));
        assert!(
            !area.is_empty() && area.bytes().all(|c| c.is_ascii_lowercase()),
            "{id}"
        );
        assert!(
            verb.bytes().next().is_some_and(|c| c.is_ascii_lowercase())
                && verb.bytes().all(|c| c.is_ascii_alphabetic()),
            "{id}: the verb is lowerCamel"
        );
    }
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "an id is in the table twice");
}

#[test]
fn every_action_has_both_titles_surfaces_and_a_checked_schema() {
    for a in ACTIONS {
        for l in [Locale::Tr, Locale::En] {
            assert!(!a.title(l).trim().is_empty(), "{} {l:?}", a.id);
        }
        assert_ne!(a.surfaces, Surfaces::NONE, "{}: no surface", a.id);
        if let Some(schema) = a.args_schema() {
            check_schema(&schema).unwrap_or_else(|e| panic!("{}: {e}", a.id));
            assert_eq!(
                schema["type"], "object",
                "{}: arguments are an object",
                a.id
            );
            assert_eq!(
                schema["additionalProperties"], false,
                "{}: an unknown argument is refused",
                a.id
            );
        }
        if let Some(when) = a.when {
            fa_actions::when::When::parse(when).unwrap_or_else(|e| panic!("{}: {e}", a.id));
        }
    }
}

/// plan/03 §3.4's first action set, every row.
#[test]
fn plan03_first_set_is_registered() {
    for id in [
        "palette.open",
        "agent.new",
        "pending.open",
        "agent.goto",
        "area.agents",
        "layout.set",
        "pane.toggleFocusMode",
        "pane.split",
        "pane.close",
        "pane.move",
        "pane.focusNext",
        "pane.focusPrev",
        "region.next",
        "region.prev",
        "review.open",
        "editor.sendSelectionToAgent",
        "agent.stop",
        "chat.focusComposer",
        "drawer.toggle",
        "file.quickOpen",
        "preview.open",
        "settings.open",
        "window.new",
        "project.open",
        "edit.copy",
        "edit.cut",
        "edit.paste",
        "edit.selectAll",
        "edit.undo",
        "edit.redo",
        "hints.show",
        "pending.allowOnce",
        "pending.allowAlways",
        "pending.reject",
        "pending.next",
        "pending.prev",
        "pending.ask",
        "theme.set",
        "app.quit",
    ] {
        assert!(find(id).is_some(), "plan/03 §3.4 has {id}");
    }
}

/// Every binding of the key tables (`klavye`, in force, and `plan03`) names a registered
/// action that may be bound to a key, with arguments its schema takes.
#[test]
fn the_key_tables_name_registered_actions() {
    for (name, text) in [
        ("klavye", include_str!("../../s1-focus/keys/klavye.json")),
        ("plan03", include_str!("../../s1-focus/keys/plan03.json")),
    ] {
        let table: Value = serde_json::from_str(text).unwrap();
        let bindings = table["bindings"].as_array().unwrap();
        assert!(bindings.len() >= 30, "{name} lost its bindings");
        for b in bindings {
            let id = b["action"].as_str().unwrap();
            check(id, b.get("args"), Surfaces::KEYMAP)
                .unwrap_or_else(|e| panic!("{name}: {id} {:?}: {e:?}", b.get("args")));
        }
    }
}

#[test]
fn check_refuses_unknown_denied_and_bad_arguments() {
    assert_eq!(
        check("pane.nothing", None, Surfaces::CLI).unwrap_err(),
        ActionError::Unknown
    );
    // theme.set is the palette's and the CLI's, not a key's.
    assert_eq!(
        check(
            "theme.set",
            Some(&json!({"name": "dark"})),
            Surfaces::KEYMAP
        )
        .unwrap_err(),
        ActionError::Denied
    );
    check("theme.set", Some(&json!({"name": "dark"})), Surfaces::CLI).unwrap();
    // palette.open as the shell page's command bar asks it (#1309, `focus_action_from`): the
    // prefix ">" for "commands", none for the plain bar. An unknown prefix is refused.
    check(
        "palette.open",
        Some(&json!({"prefix": ">"})),
        Surfaces::NONE,
    )
    .unwrap();
    check("palette.open", None, Surfaces::NONE).unwrap();
    assert!(matches!(
        check(
            "palette.open",
            Some(&json!({"prefix": "?"})),
            Surfaces::NONE
        ),
        Err(ActionError::BadArgs(_))
    ));
    // An agent does not stop an agent; the CLI and a key do.
    assert_eq!(
        check("agent.stop", None, Surfaces::MCP).unwrap_err(),
        ActionError::Denied
    );
    check("agent.stop", None, Surfaces::CLI).unwrap();
    check("agent.stop", None, Surfaces::KEYMAP).unwrap();
    // Card keys are the key map's alone.
    assert_eq!(
        check("pending.reject", None, Surfaces::PALETTE).unwrap_err(),
        ActionError::Denied
    );
    assert_eq!(
        check("agent.goto", None, Surfaces::CLI).unwrap_err(),
        ActionError::BadArgs("`index`: is required".into())
    );
    assert_eq!(
        check("agent.goto", Some(&json!({"index": 12})), Surfaces::CLI).unwrap_err(),
        ActionError::BadArgs("`index`: must be at most 9".into())
    );
    assert_eq!(
        check("pane.split", Some(&json!({"x": 1})), Surfaces::CLI).unwrap_err(),
        ActionError::BadArgs("takes no arguments".into())
    );
    check("pane.split", Some(&json!({})), Surfaces::CLI).unwrap();
    check(
        "palette.open",
        Some(&json!({"prefix": ">"})),
        Surfaces::ISLAND,
    )
    .unwrap();
    assert!(matches!(
        check(
            "palette.open",
            Some(&json!({"prefix": "?"})),
            Surfaces::ISLAND
        ),
        Err(ActionError::BadArgs(_))
    ));
}

#[test]
fn list_filters_by_surface() {
    let mcp: Vec<&str> = list(Surfaces::MCP).map(|a| a.id).collect();
    assert!(mcp.contains(&"agent.new"));
    assert!(!mcp.contains(&"edit.copy"));
    assert!(!mcp.contains(&"theme.set"));
    let keymap_only: Vec<&str> = ACTIONS
        .iter()
        .filter(|a| a.surfaces == Surfaces::KEYMAP)
        .map(|a| a.id)
        .collect();
    assert!(keymap_only.contains(&"edit.paste"));
    assert!(keymap_only.contains(&"pending.allowOnce"));
    assert_eq!(list(Surfaces::NONE).count(), ACTIONS.len());
}

#[test]
fn every_schema_takes_a_valid_example() {
    let examples = [
        ("palette.open", json!({})),
        ("palette.open", json!({"prefix": "@"})),
        (
            "agent.new",
            json!({"task": "testleri çalıştır", "count": 2}),
        ),
        ("agent.goto", json!({"index": 1})),
        ("page.goto", json!({"page": "onizleme"})),
        ("layout.set", json!({"mode": "focus"})),
        ("pane.move", json!({"dir": "up"})),
        ("theme.set", json!({"name": "warm-dark"})),
    ];
    for (id, args) in examples {
        let schema = find(id).unwrap().args_schema().unwrap();
        validate(&schema, &args).unwrap_or_else(|e| panic!("{id} {args}: {e}"));
    }
}

/// The shipped translation map names only registered actions with arguments that fit.
#[test]
fn the_vscode_map_reads() {
    let t = fa_actions::layers::Translation::parse(include_str!("../keys/vscode-map.toml"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(t.len() >= 25);
    assert_eq!(
        t.get("workbench.action.showCommands"),
        Some(("palette.open".into(), Some(json!({"prefix": ">"}))))
    );
}
