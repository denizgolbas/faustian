//! The probe window: a list, a button, a text field and a small editor, each with a role, a
//! name and a stable `test_id` (exposed as the AccessKit author id: UIA `AutomationId`, macOS
//! `AXIdentifier`, AT-SPI `AccessibleId`), so OS-side scripts find them without guessing.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AccessibleAction, App, Context, FocusHandle, Focusable, KeyBinding, KeyDownEvent, SharedString,
    Window, accesskit, actions, div, prelude::*, px, rgb,
};

use crate::text::TextModel;

actions!(s2_a11y, [FocusNext, FocusPrev]);

/// Stable ids. The OS probes (`ci/probe-*.{ps1,py}`) and the tests look these up.
pub mod ids {
    pub const LIST: &str = "agent-list";
    pub const ITEM_PREFIX: &str = "agent-";
    pub const FIELD: &str = "message";
    pub const SEND: &str = "send";
    pub const STATUS: &str = "status";
    pub const EDITOR: &str = "editor";
    pub const CARET: &str = "caret";
    pub const HEADING: &str = "heading";
}

/// One deliberate defect, switched on at run time (`S2_A11Y_BREAK=<name>`), so CI can show
/// that each OS probe goes red when the tree is wrong (a probe that cannot fail proves nothing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Break {
    /// The list has no name.
    ListLabel,
    /// The list is a plain group.
    ListAsGroup,
    /// The list items have no names.
    ItemNames,
    /// The list items are plain groups.
    ItemsAsGroup,
    /// The button has no role (so no node at all).
    ButtonRole,
    /// The button claims to be a password field.
    ButtonPassword,
    /// The status text is given as a label instead of the value.
    StatusAsLabel,
    /// The editor has no name.
    EditorLabel,
    /// The caret is not written to the text nodes.
    CaretNode,
    /// The heading has no name.
    HeadingLabel,
}

impl Break {
    pub const ALL: [(&'static str, Break); 10] = [
        ("list-label", Break::ListLabel),
        ("list-as-group", Break::ListAsGroup),
        ("item-names", Break::ItemNames),
        ("items-as-group", Break::ItemsAsGroup),
        ("button-role", Break::ButtonRole),
        ("button-password", Break::ButtonPassword),
        ("status-as-label", Break::StatusAsLabel),
        ("editor-label", Break::EditorLabel),
        ("caret-node", Break::CaretNode),
        ("heading-label", Break::HeadingLabel),
    ];

    pub fn parse(name: &str) -> Option<Break> {
        Self::ALL.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
    }
}

pub const WINDOW_TITLE: &str = "Faustian S2 erişilebilirlik";
pub const HEADING_NAME: &str = "Ekran okuyucu denemesi";
pub const AGENTS: [&str; 3] = ["Test onarımı", "Belge yazımı", "Kod incelemesi"];
pub const FIELD_NAME: &str = "Mesaj";
pub const SEND_NAME: &str = "Gönder";
pub const EDITOR_NAME: &str = "Editör: main.rs";
pub const EDITOR_TEXT: &str =
    "fn main() {\n    let ad = \"Faustian\";\n    println!(\"merhaba {ad}\");\n}";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrev, None),
    ]);
}

/// The node ids of a text element's runs, recorded while its synthetic children are built,
/// so a later SetTextSelection request can be mapped back to a line and column.
type RunIds = Rc<RefCell<Vec<accesskit::NodeId>>>;

/// The caret as last written to a text node, read back from the node itself (for tests).
pub type WrittenSelection = Rc<RefCell<Option<accesskit::TextSelection>>>;

pub struct ProbeView {
    focus: FocusHandle,
    pub field_focus: FocusHandle,
    pub editor_focus: FocusHandle,
    pub item_focus: [FocusHandle; 3],
    pub selected: usize,
    pub field: TextModel,
    pub editor: TextModel,
    pub sent: Vec<String>,
    field_runs: RunIds,
    editor_runs: RunIds,
    pub field_selection: WrittenSelection,
    pub editor_selection: WrittenSelection,
    pub brk: Option<Break>,
}

impl Focusable for ProbeView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ProbeView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            field_focus: cx.focus_handle().tab_stop(true),
            editor_focus: cx.focus_handle().tab_stop(true),
            item_focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            selected: 0,
            field: TextModel::new(""),
            editor: TextModel::new(EDITOR_TEXT),
            sent: Vec::new(),
            field_runs: RunIds::default(),
            editor_runs: RunIds::default(),
            field_selection: WrittenSelection::default(),
            editor_selection: WrittenSelection::default(),
            brk: None,
        }
    }

    pub fn status(&self) -> String {
        match self.sent.last() {
            Some(m) => format!("Gönderildi: {m}"),
            None => "Durum: hazır".to_string(),
        }
    }

    /// What the caret label says: 1-based line and column, and the line itself.
    pub fn caret_label(&self) -> String {
        let (line, col) = self.editor.caret();
        format!(
            "Satır {}, sütun {}: {}",
            line + 1,
            col + 1,
            self.editor.current_line().trim()
        )
    }

    /// The editor caret as written to the AccessKit node in the last frame, mapped back to
    /// `(line, column)`; `None` if no caret was written.
    pub fn editor_caret_on_node(&self) -> Option<(usize, usize)> {
        let sel = (*self.editor_selection.borrow())?;
        self.editor
            .caret_for(&self.editor_runs.borrow(), &sel.focus)
    }

    pub fn send(&mut self, cx: &mut Context<Self>) {
        let text = self.field.text();
        if !text.is_empty() {
            self.sent.push(text);
            self.field = TextModel::new("");
        }
        cx.notify();
    }

    fn field_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        match k.key.as_str() {
            "left" => self.field.move_left(),
            "right" => self.field.move_right(),
            "home" => self.field.home(),
            "end" => self.field.end(),
            "backspace" => self.field.backspace(),
            "enter" => return self.send(cx),
            _ => {
                if !type_char(&mut self.field, ev) {
                    return;
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn editor_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        match ev.keystroke.key.as_str() {
            "left" => self.editor.move_left(),
            "right" => self.editor.move_right(),
            "up" => self.editor.move_up(),
            "down" => self.editor.move_down(),
            "home" => self.editor.home(),
            "end" => self.editor.end(),
            "backspace" => self.editor.backspace(),
            "enter" => self.editor.newline(),
            _ => {
                if !type_char(&mut self.editor, ev) {
                    return;
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn list_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let next = match ev.keystroke.key.as_str() {
            "up" => self.selected.saturating_sub(1),
            "down" => (self.selected + 1).min(AGENTS.len() - 1),
            _ => return,
        };
        self.selected = next;
        window.focus(&self.item_focus[next], cx);
        cx.stop_propagation();
        cx.notify();
    }
}

/// Plain typed characters (no command modifiers). Tab is left to the key bindings.
fn type_char(model: &mut TextModel, ev: &KeyDownEvent) -> bool {
    let k = &ev.keystroke;
    if k.modifiers.control || k.modifiers.platform || k.modifiers.function {
        return false;
    }
    match &k.key_char {
        Some(c) if !c.is_empty() && !c.contains(['\t', '\n', '\r']) => {
            model.insert(c);
            true
        }
        _ => false,
    }
}

/// Push `model`'s runs as synthetic children and put its caret on the parent node.
fn text_children(
    model: TextModel,
    runs: RunIds,
    written: WrittenSelection,
    write_caret: bool,
) -> impl FnOnce(&mut gpui::A11ySubtreeBuilder) {
    move |b| {
        let ids: Vec<_> = model
            .run_keys()
            .iter()
            .map(|k| b.synthetic_node_id((k.line, k.chunk)))
            .collect();
        for (id, node) in model.run_nodes(&ids) {
            b.push_child(id, node);
        }
        if write_caret {
            b.parent_node().set_text_selection(model.selection(&ids));
        }
        *written.borrow_mut() = b.parent_node().text_selection().copied();
        *runs.borrow_mut() = ids;
    }
}

/// Handles AccessKit SetTextSelection on a text element: moves the caret where the reader asked.
fn on_set_selection(
    this: gpui::WeakEntity<ProbeView>,
    runs: RunIds,
    pick: fn(&mut ProbeView) -> &mut TextModel,
) -> impl FnMut(Option<&accesskit::ActionData>, &mut Window, &mut App) + 'static {
    move |data, _, cx| {
        let Some(accesskit::ActionData::SetTextSelection(sel)) = data else {
            return;
        };
        let ids = runs.borrow().clone();
        this.update(cx, |this, cx| {
            let model = pick(this);
            if let Some((line, col)) = model.caret_for(&ids, &sel.focus) {
                model.set_caret(line, col);
                cx.notify();
            }
        })
        .ok();
    }
}

impl Render for ProbeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let field_focused = self.field_focus.is_focused(window);
        let editor_focused = self.editor_focus.is_focused(window);
        let field_text = self.field.text();
        let brk = self.brk;
        let is = |b: Break| brk == Some(b);
        let write_caret = !is(Break::CaretNode);

        let list = div()
            .id(ids::LIST)
            .role(if is(Break::ListAsGroup) {
                accesskit::Role::Group
            } else {
                accesskit::Role::List
            })
            .when(!is(Break::ListLabel), |d| d.aria_label("Ajanlar"))
            .accessibility_id(ids::LIST)
            .flex()
            .flex_col()
            .gap_1()
            .on_key_down(cx.listener(|this, ev, window, cx| this.list_key(ev, window, cx)))
            .children(AGENTS.iter().enumerate().map(|(i, name)| {
                let selected = i == self.selected;
                div()
                    .id(("agent", i))
                    .track_focus(&self.item_focus[i])
                    .role(if is(Break::ItemsAsGroup) {
                        accesskit::Role::Group
                    } else {
                        accesskit::Role::ListItem
                    })
                    .when(!is(Break::ItemNames), |d| d.aria_label(*name))
                    .accessibility_id(format!("{}{i}", ids::ITEM_PREFIX))
                    .aria_selected(selected)
                    .aria_position_in_set(i + 1)
                    .aria_size_of_set(AGENTS.len())
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .when(selected, |d| d.bg(rgb(0x2f3440)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selected = i;
                        window.focus(&this.item_focus[i], cx);
                        cx.notify();
                    }))
                    .child(SharedString::from(*name))
            }));

        let field = div()
            .id(ids::FIELD)
            .track_focus(&self.field_focus)
            .role(accesskit::Role::TextInput)
            .aria_label(FIELD_NAME)
            .aria_placeholder("Mesaj yazın")
            .accessibility_id(ids::FIELD)
            .on_key_down(cx.listener(|this, ev, _, cx| this.field_key(ev, cx)))
            .on_a11y_action(AccessibleAction::SetValue, {
                let this = this.clone();
                move |data, _, cx| {
                    let Some(accesskit::ActionData::Value(v)) = data else {
                        return;
                    };
                    let v = v.to_string();
                    this.update(cx, |this, cx| {
                        this.field.set_text(&v);
                        cx.notify();
                    })
                    .ok();
                }
            })
            .on_a11y_action(
                AccessibleAction::SetTextSelection,
                on_set_selection(this.clone(), self.field_runs.clone(), |v| &mut v.field),
            )
            .a11y_synthetic_children(text_children(
                self.field.clone(),
                self.field_runs.clone(),
                self.field_selection.clone(),
                write_caret,
            ))
            .w(px(320.))
            .h(px(28.))
            .px_2()
            .border_1()
            .border_color(if field_focused {
                rgb(0x3e63dd)
            } else {
                rgb(0x585b70)
            })
            .rounded_md()
            .child(if field_text.is_empty() {
                SharedString::from("Mesaj yazın")
            } else {
                SharedString::from(field_text)
            });

        let send = div()
            .id(ids::SEND)
            .focusable()
            .tab_stop(true)
            .when(!is(Break::ButtonRole), |d| {
                d.role(if is(Break::ButtonPassword) {
                    accesskit::Role::PasswordInput
                } else {
                    accesskit::Role::Button
                })
            })
            .aria_label(SEND_NAME)
            .accessibility_id(ids::SEND)
            .px_3()
            .py_1()
            .rounded_md()
            .bg(rgb(0x3e63dd))
            .on_click(cx.listener(|this, _, _, cx| this.send(cx)))
            .child(SEND_NAME);

        let status = self.status();
        let status = div()
            .id(ids::STATUS)
            .role(accesskit::Role::Label)
            .map(|d| {
                if is(Break::StatusAsLabel) {
                    d.aria_label(status.clone())
                } else {
                    d.aria_value(status.clone())
                }
            })
            .accessibility_id(ids::STATUS)
            .a11y_synthetic_children(|b| b.parent_node().set_live(accesskit::Live::Polite))
            .text_sm()
            .child(status);

        let editor = div()
            .id(ids::EDITOR)
            .track_focus(&self.editor_focus)
            .role(accesskit::Role::MultilineTextInput)
            .when(!is(Break::EditorLabel), |d| d.aria_label(EDITOR_NAME))
            .accessibility_id(ids::EDITOR)
            .on_key_down(cx.listener(|this, ev, _, cx| this.editor_key(ev, cx)))
            .on_a11y_action(
                AccessibleAction::SetTextSelection,
                on_set_selection(this, self.editor_runs.clone(), |v| &mut v.editor),
            )
            .a11y_synthetic_children(text_children(
                self.editor.clone(),
                self.editor_runs.clone(),
                self.editor_selection.clone(),
                write_caret,
            ))
            .w(px(420.))
            .p_2()
            .border_1()
            .border_color(if editor_focused {
                rgb(0x3e63dd)
            } else {
                rgb(0x585b70)
            })
            .rounded_md()
            .font_family("monospace")
            .flex()
            .flex_col()
            .children(
                self.editor
                    .lines()
                    .iter()
                    .map(|l| div().h(px(18.)).child(SharedString::from(l.clone()))),
            );

        let caret = self.caret_label();
        let caret = div()
            .id(ids::CARET)
            .role(accesskit::Role::Label)
            .aria_value(caret.clone())
            .accessibility_id(ids::CARET)
            .text_sm()
            .child(caret);

        div()
            .id("root")
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrev, window, cx| window.focus_prev(cx)))
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(
                div()
                    .id(ids::HEADING)
                    .role(accesskit::Role::Heading)
                    .aria_level(1)
                    .when(!is(Break::HeadingLabel), |d| d.aria_label(HEADING_NAME))
                    .accessibility_id(ids::HEADING)
                    .text_xl()
                    .child(HEADING_NAME),
            )
            .child(list)
            .child(div().flex().gap_2().items_center().child(field).child(send))
            .child(status)
            .child(editor)
            .child(caret)
    }
}
