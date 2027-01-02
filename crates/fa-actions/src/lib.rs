//! The one action registry (plan/03 §3.4, UI-1.9).
//!
//! Every user-visible operation is an action, whatever starts it: a key, the palette, a button,
//! an island, the CLI or MCP. This crate is the list of them, with what each of those needs to
//! know: the title in Turkish and English, where it may be started from ([`Surfaces`]), the
//! JSON Schema of its arguments, the `when` expression that makes it available (VS Code's
//! syntax; the key map evaluates it) and whether it must be confirmed.
//!
//! The chords are not here: they are the key map's (`s1-focus/keys/`, later the keymap engine).
//! [`dump`] is what `faustian ui actions` prints; `tests/golden/actions.json` holds it, and
//! `cargo run -p fa-actions --example dump` writes it again after a deliberate change.

pub mod conflicts;
pub mod keymap;
pub mod layers;
mod schema;
mod table;
pub mod when;

use fa_ui::i18n::Key;
pub use fa_ui::i18n::Locale;
use serde_json::{Value, json};

pub use schema::{check_schema, validate};
pub use table::ACTIONS;

/// Where an action may be started from. A set: `Surfaces::ALL` is every one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Surfaces(u8);

impl Surfaces {
    /// The command palette lists it.
    pub const PALETTE: Surfaces = Surfaces(1);
    /// A chord may be bound to it (the shipped maps and the user's `keymap.json`).
    pub const KEYMAP: Surfaces = Surfaces(1 << 1);
    /// A web island may ask for it (`action.run` over the bridge).
    pub const ISLAND: Surfaces = Surfaces(1 << 2);
    /// `faustian ui run` may start it.
    pub const CLI: Surfaces = Surfaces(1 << 3);
    /// An agent may start it through MCP.
    pub const MCP: Surfaces = Surfaces(1 << 4);
    pub const NONE: Surfaces = Surfaces(0);
    pub const ALL: Surfaces = Surfaces(0b1_1111);

    /// Each surface on its own, with the name the dump gives it.
    pub const EACH: [(Surfaces, &'static str); 5] = [
        (Surfaces::PALETTE, "palette"),
        (Surfaces::KEYMAP, "keymap"),
        (Surfaces::ISLAND, "island"),
        (Surfaces::CLI, "cli"),
        (Surfaces::MCP, "mcp"),
    ];

    pub const fn or(self, other: Surfaces) -> Surfaces {
        Surfaces(self.0 | other.0)
    }

    /// Every surface of `other` is in this set.
    pub const fn contains(self, other: Surfaces) -> bool {
        self.0 & other.0 == other.0
    }

    /// The names of the surfaces in the set, in [`Surfaces::EACH`]'s order.
    pub fn names(self) -> Vec<&'static str> {
        Self::EACH
            .iter()
            .filter(|(s, _)| self.contains(*s))
            .map(|(_, n)| *n)
            .collect()
    }
}

/// The palette's groups and the dump's sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    App,
    Agent,
    Chat,
    Pane,
    Layout,
    View,
    Pending,
    Editor,
    Edit,
}

impl Category {
    pub const fn name(self) -> &'static str {
        match self {
            Category::App => "app",
            Category::Agent => "agent",
            Category::Chat => "chat",
            Category::Pane => "pane",
            Category::Layout => "layout",
            Category::View => "view",
            Category::Pending => "pending",
            Category::Editor => "editor",
            Category::Edit => "edit",
        }
    }
}

/// Whether the action is confirmed before it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Confirm {
    /// It runs at once.
    None,
    /// It changes or deletes something that cannot be taken back: the user is asked first,
    /// and a CLI or MCP caller must say it is sure.
    Ask,
    /// It runs at once from every surface but MCP, which is refused: an agent does not stop
    /// an agent (plan/03 §3.4, `agent.stop`).
    NeverFromMcp,
}

impl Confirm {
    pub const fn name(self) -> &'static str {
        match self {
            Confirm::None => "none",
            Confirm::Ask => "ask",
            Confirm::NeverFromMcp => "neverFromMcp",
        }
    }
}

/// One action of the registry.
#[derive(Debug)]
pub struct ActionMeta {
    /// `area.verb`: a lowercase area, a dot and a lowerCamel name (`pane.toggleFocusMode`).
    pub id: &'static str,
    /// Its title in the text tables (TR and EN, fa-ui's `i18n`).
    pub title: Key,
    pub category: Category,
    /// The JSON Schema (draft 2020-12) of its arguments; `None`: it takes none.
    pub args: Option<&'static str>,
    /// The key map's `when` expression (VS Code's syntax); `None`: always.
    pub when: Option<&'static str>,
    pub surfaces: Surfaces,
    pub confirm: Confirm,
}

impl ActionMeta {
    /// The title in a locale (the pseudo-language is derived from the English one).
    pub fn title(&self, locale: Locale) -> String {
        fa_ui::i18n::text(self.title, locale)
    }

    /// The argument schema, parsed.
    pub fn args_schema(&self) -> Option<Value> {
        self.args
            .map(|s| serde_json::from_str(s).expect("a built-in schema parses (tests/registry.rs)"))
    }
}

/// Why an action was not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionError {
    /// No action has this id.
    Unknown,
    /// The arguments do not fit its schema: what is wrong.
    BadArgs(String),
    /// Its `when` does not hold where it was asked.
    NotAvailable,
    /// It may not be started from that surface.
    Denied,
    /// It ran and failed.
    Failed(String),
}

/// The action with this id.
pub fn find(id: &str) -> Option<&'static ActionMeta> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// The actions that may be started from every surface in `filter`, in the table's order.
pub fn list(filter: Surfaces) -> impl Iterator<Item = &'static ActionMeta> {
    ACTIONS.iter().filter(move |a| a.surfaces.contains(filter))
}

/// What a caller on surface `from` may run: the action, if it exists, `from` is one of its
/// surfaces and `args` fit its schema. No arguments is the same as `{}`. An action without a
/// schema takes only that.
pub fn check(
    id: &str,
    args: Option<&Value>,
    from: Surfaces,
) -> Result<&'static ActionMeta, ActionError> {
    let meta = find(id).ok_or(ActionError::Unknown)?;
    if !meta.surfaces.contains(from)
        || (from.contains(Surfaces::MCP) && meta.confirm == Confirm::NeverFromMcp)
    {
        return Err(ActionError::Denied);
    }
    let empty = json!({});
    let args = args.unwrap_or(&empty);
    match meta.args_schema() {
        Some(schema) => validate(&schema, args).map_err(ActionError::BadArgs)?,
        None if args == &empty => {}
        None => return Err(ActionError::BadArgs("takes no arguments".into())),
    }
    Ok(meta)
}

/// The whole registry as `faustian ui actions --json` prints it, sorted by id.
pub fn dump() -> Value {
    let mut all: Vec<&ActionMeta> = ACTIONS.iter().collect();
    all.sort_by_key(|a| a.id);
    let actions: Vec<Value> = all
        .into_iter()
        .map(|a| {
            json!({
                "id": a.id,
                "title": { "tr": a.title(Locale::Tr), "en": a.title(Locale::En) },
                "category": a.category.name(),
                "surfaces": a.surfaces.names(),
                "args": a.args_schema(),
                "when": a.when,
                "confirm": a.confirm.name(),
            })
        })
        .collect();
    json!({ "version": 1, "actions": actions })
}
