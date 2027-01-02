//! The actions. The first set is plan/03 §3.4's table, the ids `s1-focus/keys/klavye.json` adds
//! for design/KLAVYE.md's rows (`chat.new`, `chat.search`, `agent.give`, `page.goto`,
//! `notifications.toggle`) and the Edit menu's. A new action is a row here, a title in fa-ui's
//! text table and a line in `tests/golden/actions.json`.

use crate::{ActionMeta, Category as C, Confirm, Surfaces as S};
use fa_ui::i18n::Key as K;

const ALL: S = S::ALL;
/// The palette and the key map: an action that means nothing outside the window's own focus.
const KP: S = S::KEYMAP.or(S::PALETTE);
/// The palette, the key map and the islands.
const KPI: S = KP.or(S::ISLAND);

/// `palette.open {prefix?}`: `>` actions, `@` agents and chats, `#` files, `!` jobs.
const PALETTE_ARGS: &str = r##"{
  "type": "object",
  "properties": { "prefix": { "type": "string", "enum": [">", "@", "#", "!"] } },
  "additionalProperties": false
}"##;
/// `agent.new {task?, count?}`: the task the new agent starts with, and how many to start.
const AGENT_NEW_ARGS: &str = r#"{
  "type": "object",
  "properties": {
    "task": { "type": "string", "minLength": 1 },
    "count": { "type": "integer", "minimum": 1, "maximum": 20 }
  },
  "additionalProperties": false
}"#;
/// `agent.goto {index}`: the chat's place in the list as drawn, from 1.
const GOTO_ARGS: &str = r#"{
  "type": "object",
  "properties": { "index": { "type": "integer", "minimum": 1, "maximum": 9 } },
  "required": ["index"],
  "additionalProperties": false
}"#;
/// `page.goto {page}`: design/KLAVYE.md's seven pages, ⌃⌘1…⌃⌘7.
const PAGE_ARGS: &str = r#"{
  "type": "object",
  "properties": {
    "page": {
      "type": "string",
      "enum": ["pano", "ajanlar", "kod", "inceleme", "projeler", "isler", "onizleme"]
    }
  },
  "required": ["page"],
  "additionalProperties": false
}"#;
/// `layout.set {mode}`.
const LAYOUT_ARGS: &str = r#"{
  "type": "object",
  "properties": { "mode": { "type": "string", "enum": ["grid", "stack", "focus"] } },
  "required": ["mode"],
  "additionalProperties": false
}"#;
/// `pane.move {dir}`.
const MOVE_ARGS: &str = r#"{
  "type": "object",
  "properties": { "dir": { "type": "string", "enum": ["left", "right", "up", "down"] } },
  "required": ["dir"],
  "additionalProperties": false
}"#;
/// `theme.set {name}`: a theme of fa-ui's theme runtime.
const THEME_ARGS: &str = r#"{
  "type": "object",
  "properties": { "name": { "type": "string", "minLength": 1 } },
  "required": ["name"],
  "additionalProperties": false
}"#;

/// Single-letter card keys: only while a card or a list has focus, never in a text field
/// (design/KLAVYE.md, "Tek harfli tuşlar").
const CARD: Option<&str> = Some("cardFocus && !textInputFocus");

const fn a(
    id: &'static str,
    title: K,
    category: C,
    args: Option<&'static str>,
    surfaces: S,
) -> ActionMeta {
    ActionMeta {
        id,
        title,
        category,
        args,
        when: None,
        surfaces,
        confirm: Confirm::None,
    }
}

const fn card(id: &'static str, title: K) -> ActionMeta {
    ActionMeta {
        when: CARD,
        ..a(id, title, C::Pending, None, S::KEYMAP)
    }
}

pub static ACTIONS: &[ActionMeta] = &[
    a(
        "palette.open",
        K::ActPaletteOpen,
        C::App,
        Some(PALETTE_ARGS),
        ALL,
    ),
    a(
        "agent.new",
        K::ActAgentNew,
        C::Agent,
        Some(AGENT_NEW_ARGS),
        ALL,
    ),
    ActionMeta {
        confirm: Confirm::NeverFromMcp,
        ..a("agent.stop", K::ActAgentStop, C::Agent, None, ALL)
    },
    a(
        "agent.goto",
        K::ActAgentGoto,
        C::Agent,
        Some(GOTO_ARGS),
        ALL,
    ),
    a("agent.give", K::ActAgentGive, C::Agent, None, KPI),
    a("chat.new", K::ActChatNew, C::Chat, None, ALL),
    a("chat.search", K::ActChatSearch, C::Chat, None, KPI),
    a(
        "chat.focusComposer",
        K::ActChatFocusComposer,
        C::Chat,
        None,
        KPI,
    ),
    a("pending.open", K::ActPendingOpen, C::Pending, None, ALL),
    a("page.goto", K::ActPageGoto, C::View, Some(PAGE_ARGS), ALL),
    a("area.agents", K::ActAreaAgents, C::View, None, ALL),
    a(
        "layout.set",
        K::ActLayoutSet,
        C::Layout,
        Some(LAYOUT_ARGS),
        ALL,
    ),
    a(
        "pane.toggleFocusMode",
        K::ActPaneToggleFocusMode,
        C::Pane,
        None,
        ALL,
    ),
    a("pane.split", K::ActPaneSplit, C::Pane, None, ALL),
    a("pane.close", K::ActPaneClose, C::Pane, None, ALL),
    a("pane.move", K::ActPaneMove, C::Pane, Some(MOVE_ARGS), ALL),
    a("pane.focusNext", K::ActPaneFocusNext, C::Pane, None, ALL),
    a("pane.focusPrev", K::ActPaneFocusPrev, C::Pane, None, ALL),
    a("region.next", K::ActRegionNext, C::Pane, None, KP),
    a("region.prev", K::ActRegionPrev, C::Pane, None, KP),
    a("review.open", K::ActReviewOpen, C::View, None, ALL),
    ActionMeta {
        when: Some("editorTextFocus"),
        ..a(
            "editor.sendSelectionToAgent",
            K::ActEditorSendSelection,
            C::Editor,
            None,
            KP,
        )
    },
    a("drawer.toggle", K::ActDrawerToggle, C::View, None, ALL),
    a("file.quickOpen", K::ActFileQuickOpen, C::Editor, None, KP),
    a("preview.open", K::ActPreviewOpen, C::View, None, ALL),
    a("settings.open", K::ActSettingsOpen, C::App, None, ALL),
    a("window.new", K::ActWindowNew, C::App, None, ALL),
    a("project.open", K::ActProjectOpen, C::App, None, ALL),
    a(
        "notifications.toggle",
        K::ActNotificationsToggle,
        C::View,
        None,
        ALL,
    ),
    // Routed to whatever has the keyboard (plan/03 §4.6): only a key or the Edit menu asks.
    a("edit.copy", K::ActEditCopy, C::Edit, None, S::KEYMAP),
    a("edit.cut", K::ActEditCut, C::Edit, None, S::KEYMAP),
    a("edit.paste", K::ActEditPaste, C::Edit, None, S::KEYMAP),
    a(
        "edit.selectAll",
        K::ActEditSelectAll,
        C::Edit,
        None,
        S::KEYMAP,
    ),
    a("edit.undo", K::ActEditUndo, C::Edit, None, S::KEYMAP),
    a("edit.redo", K::ActEditRedo, C::Edit, None, S::KEYMAP),
    // Holding ⌘ (Ctrl) for 400 ms.
    a("hints.show", K::ActHintsShow, C::View, None, S::KEYMAP),
    card("pending.allowOnce", K::ActPendingAllowOnce),
    card("pending.allowAlways", K::ActPendingAllowAlways),
    card("pending.reject", K::ActPendingReject),
    card("pending.next", K::ActPendingNext),
    card("pending.prev", K::ActPendingPrev),
    card("pending.ask", K::ActPendingAsk),
    a(
        "theme.set",
        K::ActThemeSet,
        C::View,
        Some(THEME_ARGS),
        S::PALETTE.or(S::CLI),
    ),
    a("app.quit", K::ActAppQuit, C::App, None, KP),
];
