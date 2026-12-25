//! The probe window's accessibility tree on GPUI's headless test platform (no window, nothing
//! can take focus), plus the editor's text nodes read back with `accesskit_consumer`, the
//! library the macOS, Windows and Linux adapters use to answer screen readers.

use gpui::{
    Entity, Focusable as _, TestAppContext, VisualTestContext,
    accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate},
};
use s2_a11y::{
    text::TextModel,
    view::{AGENTS, Break, EDITOR_NAME, EDITOR_TEXT, FIELD_NAME, ProbeView, SEND_NAME, bind_keys},
};
use serde_json::Value;

fn window(cx: &mut TestAppContext) -> (Entity<ProbeView>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, cx) = cx.add_window_view(|_, cx| ProbeView::new(cx));
    cx.update(|window, cx| {
        let f = view.focus_handle(cx);
        window.focus(&f, cx);
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    (view, cx)
}

fn tree(cx: &mut VisualTestContext) -> Value {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let json = cx
        .update(|window, _| {
            assert!(
                window.is_a11y_active(),
                "activation did not reach the window"
            );
            window.debug_a11y_tree_json()
        })
        .expect("a tree was built after activation");
    serde_json::from_str(&json).unwrap()
}

fn nodes(tree: &Value) -> Vec<&Value> {
    tree["nodes"].as_object().unwrap().values().collect()
}

fn by_label<'a>(tree: &'a Value, label: &str) -> Option<&'a Value> {
    nodes(tree)
        .into_iter()
        .find(|n| n["aria"]["label"].as_str() == Some(label))
}

fn role(n: &Value) -> &str {
    n["aria"]["role"].as_str().unwrap_or("")
}

/// Static text (role Label) carries its text as the AccessKit value: that is where the Windows
/// and Linux adapters read a Label's name from (`label_comes_from_value`).
fn text_starting(tree: &Value, prefix: &str) -> String {
    nodes(tree)
        .into_iter()
        .filter(|n| role(n) == "Label")
        .filter_map(|n| n["aria"]["value"].as_str())
        .find(|l| l.starts_with(prefix))
        .unwrap_or_default()
        .to_string()
}

#[gpui::test]
fn controls_have_roles_and_names(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let t = tree(cx);
    assert_eq!(role(by_label(&t, "Ajanlar").unwrap()), "List");
    for (i, a) in AGENTS.iter().enumerate() {
        let n = by_label(&t, a).unwrap_or_else(|| panic!("list item {a}"));
        assert_eq!(role(n), "ListItem");
        assert_eq!(n["aria"]["position_in_set"], i + 1);
        assert_eq!(n["aria"]["size_of_set"], AGENTS.len());
    }
    let send = by_label(&t, SEND_NAME).unwrap();
    assert_eq!(role(send), "Button");
    assert!(
        send["aria"]["on_action"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "Click")
    );
    let field = by_label(&t, FIELD_NAME).unwrap();
    assert_eq!(role(field), "TextInput");
    let acts: Vec<_> = field["aria"]["on_action"].as_array().unwrap().to_vec();
    assert!(acts.iter().any(|a| a == "SetValue"), "{acts:?}");
    assert!(acts.iter().any(|a| a == "SetTextSelection"), "{acts:?}");
    let editor = by_label(&t, EDITOR_NAME).unwrap();
    assert_eq!(role(editor), "MultilineTextInput");
    // One TextRun child per editor line.
    let runs = editor["children"].as_array().unwrap();
    assert_eq!(runs.len(), EDITOR_TEXT.lines().count());
    let first = &t["nodes"][runs[0].as_str().unwrap()];
    assert_eq!(role(first), "TextRun");
    assert_eq!(first["aria"]["value"], "fn main() {\n");
    assert_eq!(first["synthetic"], true);
    assert_eq!(
        t["frame"]["window_title"].as_str(),
        None,
        "headless test windows have no title"
    );
}

#[gpui::test]
fn typed_text_reaches_the_field_node(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    cx.update(|window, cx| {
        let f = view.read(cx).field_focus.clone();
        window.focus(&f, cx);
    });
    cx.simulate_input("selam ğ");
    let t = tree(cx);
    let field = by_label(&t, FIELD_NAME).unwrap();
    let run = &t["nodes"][field["children"][0].as_str().unwrap()];
    assert_eq!(run["aria"]["value"], "selam ğ");
    // GPUI reports the focused node; it is the field.
    assert_eq!(
        t["gpui_focus"],
        *t["nodes"]
            .as_object()
            .unwrap()
            .iter()
            .find(|(_, n)| n["aria"]["label"] == FIELD_NAME)
            .map(|(k, _)| k)
            .unwrap()
    );

    cx.simulate_keystrokes("enter");
    let t = tree(cx);
    assert_eq!(text_starting(&t, "Gönderildi"), "Gönderildi: selam ğ");
}

#[gpui::test]
fn caret_moves_update_the_editor(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    cx.update(|window, cx| {
        let f = view.read(cx).editor_focus.clone();
        window.focus(&f, cx);
    });
    assert!(text_starting(&tree(cx), "Satır ").starts_with("Satır 1, sütun 1: fn main()"));
    cx.simulate_keystrokes("down down right right");
    let t = tree(cx);
    assert_eq!(
        text_starting(&t, "Satır "),
        "Satır 3, sütun 3: println!(\"merhaba {ad}\");"
    );
    assert_eq!(view.read_with(cx, |v, _| v.editor.caret()), (2, 2));
    // The caret a reader sees is the one on the node, not the label.
    assert_eq!(
        view.read_with(cx, |v, _| v.editor_caret_on_node()),
        Some((2, 2))
    );
}

#[gpui::test]
fn caret_node_mutation_is_caught(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    view.update(cx, |v, cx| {
        v.brk = Some(Break::CaretNode);
        cx.notify();
    });
    tree(cx);
    assert_eq!(view.read_with(cx, |v, _| v.editor_caret_on_node()), None);
}

#[test]
fn every_break_has_a_name() {
    for (name, b) in Break::ALL {
        assert_eq!(Break::parse(name), Some(b));
    }
    assert_eq!(Break::parse("nope"), None);
}

#[gpui::test]
fn tab_order_follows_the_layout(cx: &mut TestAppContext) {
    let (view, cx) = window(cx);
    let mut order = Vec::new();
    for _ in 0..6 {
        cx.simulate_keystrokes("tab");
        let t = tree(cx);
        let focus = t["gpui_focus"].as_str().unwrap_or("").to_string();
        order.push(
            t["nodes"][&focus]["aria"]["label"]
                .as_str()
                .unwrap_or("?")
                .to_string(),
        );
    }
    assert_eq!(
        order,
        [
            AGENTS[0],
            AGENTS[1],
            AGENTS[2],
            FIELD_NAME,
            SEND_NAME,
            EDITOR_NAME
        ],
        "Tab order"
    );
    let _ = view;
}

/// The editor's runs, fed to `accesskit_consumer`: the reader-side answer to "which line is the
/// caret on and what does it say" must match the model after every move.
#[test]
fn adapters_see_the_current_line() {
    let mut model = TextModel::new(EDITOR_TEXT);
    for moves in [
        vec![],
        vec!["down"],
        vec!["down", "down", "end"],
        vec!["down"],
    ] {
        for m in moves {
            match m {
                "down" => model.move_down(),
                "end" => model.end(),
                _ => unreachable!(),
            }
        }
        let ids: Vec<NodeId> = (0..model.run_keys().len() as u64)
            .map(|i| NodeId(10 + i))
            .collect();
        let mut editor = Node::new(Role::MultilineTextInput);
        editor.set_label(EDITOR_NAME);
        editor.set_children(ids.clone());
        editor.set_text_selection(model.selection(&ids));
        let mut root = Node::new(Role::Window);
        root.set_children(vec![NodeId(1)]);
        let mut nodes = vec![(NodeId(0), root), (NodeId(1), editor)];
        nodes.extend(model.run_nodes(&ids));
        let tree = accesskit_consumer::Tree::new(
            TreeUpdate {
                nodes,
                tree: Some(Tree::new(NodeId(0))),
                tree_id: TreeId::ROOT,
                focus: NodeId(1),
            },
            true,
        );
        let state = tree.state();
        let editor = state.root().children().next().unwrap();
        assert!(editor.supports_text_ranges());
        let caret = editor.text_selection_focus().unwrap();
        let line = caret.to_line_index();
        assert_eq!(line, model.caret().0);
        let text = editor.line_range_from_index(line).unwrap().text();
        assert_eq!(text.trim_end_matches('\n'), model.current_line());
    }
}
