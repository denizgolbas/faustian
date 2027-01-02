//! Keyboard focus between the native top bar, the shell page and the chat island (h5mf9j;
//! plan/03 §4.6).
//!
//! The rule itself is `s1_focus::handover::Handover`, as measured in the UI-S1.7 spike; this
//! module gives it the app's ring and key table and names the app's stops. It has no GUI in
//! it: the window (`src/window.rs`) feeds it keys, the island's `focus.*` and `key.*`
//! messages and clicks, and carries out the effects it returns.
//!
//! The ring, in Tab order (F6 and Shift+F6 walk its regions):
//!
//! | region | stops |
//! |---|---|
//! | `bar` | the top bar: the title, then one per "start a chat with this account" button |
//! | `list` | the shell page's chat list (its part `inbox`) |
//! | `chat` | the chat column: the shell page's chat header (its part `head`), then the chat island; F6 enters it in the chat, whose composer takes focus |
//! | `side` | the shell page's context panel (its part `ctx`) |
//!
//! The shell page is one web view and up to three stops: it tells which of its parts have
//! something to focus now (`focus.changed {parts}`), and only those are in the ring. Before
//! it drew anything it is one stop, region `pane`. The chat island is a stop while a chat is
//! shown. Escape stays each page's own key (v2's shell closes its menus and panels with it,
//! the chat stops a running agent), so it never leaves an island.
//!
//! In the list, Up and Down move between the rows and Enter opens a row's chat; that part is
//! the page's (`assets/shell/focus-start.js`).
//!
//! The key table is data (`s1_focus::keymap`): the window's is made from the layers of
//! plan/03 §3.5 (`crate::keys`: VS Code's base, `klavye`, the user's keymap.json); `klavye`
//! alone (plan/13, D-G) is what [`Focus::new`] takes.

use s1_bridge::{envelope::Envelope, origin::Platform};
use s1_focus::{
    chord::Chord,
    handover::{Effect, Handover, Owner, Region, Ring, Stop},
    keymap::{DEFAULT, KeyTable},
    msg::{self, Entry},
};
use serde_json::{Value, json};

/// The page side of the handover (`s1-focus`'s `focus.js`, unchanged): an island page that
/// takes part in the window's Tab order serves it as a file and loads it after `/bridge.js`.
pub const PAGE_JS: &[u8] = s1_focus::assets::FOCUS_JS;

/// The script that starts [`PAGE_JS`] in a page, to serve as a file after it (the island CSP
/// allows no inline script). `composer` is the selector of the element `focus.enter
/// {composer}` goes to, if the page has one. `escape_leaves` false is for a page that uses
/// Escape itself (the chat stops a running agent with it): Escape then never leaves the
/// island. The reserved chords come afterwards, with `key.reserved`.
pub fn start_js(composer: Option<&str>, escape_leaves: bool) -> String {
    let mark = match composer {
        Some(selector) => format!(
            "  const composer = document.querySelector({});\n  if (composer) composer.setAttribute(\"data-composer\", \"\");\n",
            json!(selector).to_string().replace('<', "\\u003c")
        ),
        None => String::new(),
    };
    format!(
        "\"use strict\";\n(() => {{\n{mark}  window.faustianFocus.start({{ reserved: [] }}, {{ escape: {escape_leaves} }});\n}})();\n"
    )
}

/// The shell page's start script, served as a file after [`PAGE_JS`]: it starts the handover
/// with the page's parts ([`SHELL_PARTS`]) and makes the chat list one Tab stop with arrow
/// keys.
///
/// The page's screen reader script (`assets/shell/a11y.js`: names, roles, what is said) is
/// part of the same file, so the page loads one script for both; before them both, the one that
/// puts v2's Turkish words in English on an English page (`assets/shell/words.js`), so that
/// they read the English.
pub const SHELL_START_JS: &[u8] = concat!(
    include_str!("../assets/shell/words.js"),
    include_str!("../assets/shell/focus-start.js"),
    include_str!("../assets/shell/a11y.js")
)
.as_bytes();

/// Undo and redo on Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y in a page's text boxes
/// (`assets/edit-keys.js`), for WebKitGTK, which binds none (v00xf5): in both pages' start
/// scripts on Linux, nothing elsewhere (macOS's and Windows' engines bind the keys themselves).
pub const EDIT_KEYS_JS: &str = if cfg!(target_os = "linux") {
    include_str!("../assets/edit-keys.js")
} else {
    ""
};

/// [`SHELL_START_JS`] as the shell page gets it: the page's language first (`<html lang>`,
/// from [`crate::lang::shell`]), which every script of the app on that page reads its words
/// by; [`EDIT_KEYS_JS`] last.
pub fn shell_start_js() -> String {
    let rest = std::str::from_utf8(SHELL_START_JS).expect("the scripts are UTF-8");
    let rest = rest.strip_prefix("\"use strict\";").unwrap_or(rest);
    format!(
        "\"use strict\";\ndocument.documentElement.lang = {};{rest}{EDIT_KEYS_JS}",
        json!(crate::lang::shell())
    )
}

/// The chat page's start script, served as a file after [`PAGE_JS`]: [`start_js`] with the
/// composer (Escape stays the chat's key: it stops a running agent), then the page's screen
/// reader script (`assets/chat/a11y.js`), then [`EDIT_KEYS_JS`].
pub fn chat_start_js() -> String {
    format!(
        "{}{}{EDIT_KEYS_JS}",
        start_js(Some("#input"), false),
        include_str!("../assets/chat/a11y.js")
    )
}

/// The islands, as the handover names them.
pub const SHELL: &str = "shell";
pub const CHAT: &str = "chat";
/// The terminal drawer's island (fpbz85).
pub const TERM: &str = "term";

/// A pane beside the shown chat while the window is split (⌘\\): its island is
/// `pane:<chat>`, its own region of the ring, so that F6 and ⇧F6 go to each pane in the
/// layout's order (design/KLAVYE.md "Bölgeler ve F6 sırası"). Given the keyboard, its page
/// takes it and the shell page shows that chat, as a click in it does: it is the shown
/// chat ([`CHAT`]) then.
pub const PANE: &str = "pane:";

/// The island of the pane of `chat` beside the shown one.
pub fn pane_island(chat: &str) -> String {
    format!("{PANE}{chat}")
}

/// The chat of a pane's island ([`pane_island`]).
pub fn island_pane(island: &str) -> Option<&str> {
    island.strip_prefix(PANE)
}

/// A pane of the split window, in the layout's order: the shown chat's ([`CHAT`], with the
/// shell page's head part before it), or one beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneStop {
    Shown(String),
    Beside(String),
}

/// The key table's Windows/Linux chords that are the program's while the terminal has the
/// keyboard: a shell or a program in it reads them (Ctrl+I is Tab, Ctrl+J a new line, Ctrl+W
/// deletes a word, Ctrl+L clears, Ctrl+\ quits the program, …). There the app's actions are
/// on the same chords with Shift ([`term_chord`]); on macOS ⌘ is the app's and ⌃ the
/// program's, so nothing moves. design/KLAVYE.md, "Terminal odaktayken".
pub const TERM_KEYS: [&str; 8] = [
    "ctrl-i", "ctrl-j", "ctrl-k", "ctrl-l", "ctrl-n", "ctrl-q", "ctrl-w", "ctrl-\\",
];

/// The window's key context ([`window_context`]): always `Faustian`, with `Term` while the
/// terminal reads the keys ([`Focus::in_term`]). GPUI enables no binding that names a context
/// on an empty context stack, so the window always has one.
pub fn window_context(in_term: bool) -> &'static str {
    if in_term { "Faustian Term" } else { "Faustian" }
}

/// The context a menu item's chord is bound in: on Windows/Linux one of [`TERM_KEYS`] only
/// while the terminal does not read the keys (`!Term`), so that GPUI's key map does not run the
/// menu's action for a key that is the program's; any other chord always.
pub fn menu_context(chord: &str, platform: Platform) -> Option<&'static str> {
    (platform != Platform::Mac && TERM_KEYS.contains(&chord)).then_some("!Term")
}

/// How a chord pressed in the terminal on Windows/Linux reads as the key table's: one of
/// [`TERM_KEYS`] with Shift is that key's action (Ctrl+Shift+N a new agent, not a new
/// window); one of them without Shift is the program's, not the app's (`None`). Any other
/// chord is itself.
pub fn term_chord(chord: &str) -> Option<String> {
    if TERM_KEYS.contains(&chord) {
        return None;
    }
    match chord.strip_prefix("ctrl-shift-") {
        Some(key) if TERM_KEYS.contains(&format!("ctrl-{key}").as_str()) => {
            Some(format!("ctrl-{key}"))
        }
        _ => Some(chord.to_string()),
    }
}

/// The shell page's parts in Tab order, with the region each is in. The names are the ones
/// `assets/shell/focus-start.js` gives `focus.js`. The chat island comes right after `head`.
pub const SHELL_PARTS: [(&str, &str); 3] = [("inbox", "list"), ("head", "chat"), ("ctx", "side")];

/// What the app does today for an action of the key table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppAction {
    /// Stop the open chat's running turn.
    StopTurn,
    /// Close the window; the app ends with its last window.
    CloseWindow,
    /// Close the shown chat's pane while the window is split; else close the window.
    ClosePane,
    /// Put focus in the chat's composer.
    FocusComposer,
    /// Show the n-th chat of the shell's list, counted from 1 as the list is drawn.
    GotoChat(u64),
    /// Open the shell's new agent dialog.
    NewAgent,
    /// Start a chat with the defaults, as the top bar's account button does (v2's ⌘J; the
    /// dialog when there is no account to start it on).
    NewChat,
    /// Put focus in the shell's search box (the list's, or the history's while it is open).
    Search,
    /// The chat shown before in a pane of its own beside the others.
    Split,
    /// The terminal drawer open, its terminal with the keyboard; again, closed.
    ToggleDrawer,
    /// The keyboard to the next pane, or the one before (`back`).
    OtherPane { back: bool },
    /// The panes laid out as a grid, a stack or one in focus.
    Layout(crate::panes::Layout),
    /// The settings page (⌘,, Faustian > "Ayarlar…"), in the shell page.
    Settings,
    /// Give something to an agent (⌘L; Ctrl+L, Ctrl+Shift+L in the terminal on Windows/Linux):
    /// today the terminal drawer's error, while the terminal has the keyboard.
    GiveToAgent,
    /// Bekleyenler (⌘I, `pending.open`): the decisions the agents wait on, in the shell page.
    Pending,
}

/// The app's answer to an action id of the key table; `None` for the actions it has nothing
/// for yet (they are still reported as an `action` event line). The chords come from the
/// table (`s1-focus/keys/`), not from here: in `klavye` these are ⌘. (`agent.stop`), ⌘W
/// (`pane.close`), ⌘Q (`app.quit`), ⌘1…⌘9 (`agent.goto {index}`), ⌘N (`agent.new`), ⌘J
/// or ⌘⇧J (`chat.new`), ⌘\ (`pane.split`), ⌥⌘→ / ⌥⌘← (`pane.focusNext` /
/// `pane.focusPrev`), ⌘, (`settings.open`); `chat.focusComposer` has no chord there (F6 into a chat lands in its
/// composer instead), `plan03` binds it to ⌘J.
///
/// With one window and one pane, closing the pane and quitting are both "close the window".
/// A new agent opens the new agent dialog (its button names ⌘N); a new chat starts one with
/// the defaults, as design/KLAVYE.md and v2 have it.
pub fn app_action(id: &str, args: Option<&Value>) -> Option<AppAction> {
    // Only an action of the registry (fa-actions, UI-1.9), with arguments its schema takes.
    // Whatever asked for it (a key, the menu, the shell page) was checked where it came in;
    // `Surfaces::NONE` checks no surface here.
    fa_actions::check(id, args, fa_actions::Surfaces::NONE).ok()?;
    match id {
        "agent.stop" => Some(AppAction::StopTurn),
        "pane.close" => Some(AppAction::ClosePane),
        "app.quit" => Some(AppAction::CloseWindow),
        "chat.focusComposer" => Some(AppAction::FocusComposer),
        "agent.new" => Some(AppAction::NewAgent),
        "chat.new" => Some(AppAction::NewChat),
        "chat.search" => Some(AppAction::Search),
        "pane.split" => Some(AppAction::Split),
        "drawer.toggle" => Some(AppAction::ToggleDrawer),
        "settings.open" => Some(AppAction::Settings),
        "agent.give" => Some(AppAction::GiveToAgent),
        "pending.open" => Some(AppAction::Pending),
        "pane.focusNext" => Some(AppAction::OtherPane { back: false }),
        "pane.focusPrev" => Some(AppAction::OtherPane { back: true }),
        "layout.set" => args
            .and_then(|a| a["mode"].as_str())
            .and_then(crate::panes::Layout::parse)
            .map(AppAction::Layout),
        "agent.goto" => args
            .and_then(|a| a["index"].as_u64())
            .filter(|n| *n >= 1)
            .map(AppAction::GotoChat),
        _ => None,
    }
}

/// What tells the shell page to show the n-th chat of its list ([`AppAction::GotoChat`]): the
/// drawn order is the page's (v2's `chat-order.js`), so the page picks the row.
/// `assets/shell/compat.js` passes a `shell.pageMsg` that is not v2's on as a DOM event and
/// the start script listens for `page: "focus"`.
pub fn goto_msg(n: u64) -> Envelope {
    Envelope::event(
        "shell.pageMsg",
        Some(json!({"page": "focus", "msg": {"goto": n}})),
    )
}

/// What tells the shell page to put focus in its search box ([`AppAction::Search`]), the way
/// [`goto_msg`] goes.
pub fn search_msg() -> Envelope {
    Envelope::event(
        "shell.pageMsg",
        Some(json!({"page": "focus", "msg": {"search": true}})),
    )
}

/// What asks the shell pane for the settings page ([`AppAction::Settings`]): the message its
/// page sends for a place of the rail (`areaMsg {area: "ajanlar", msg: {op: "route", route:
/// "settings"}}`), so the window and a click there do the same. A pane with no such place yet
/// reads nothing from it.
pub fn settings_msg() -> Envelope {
    route_msg("settings")
}

/// What asks the shell pane for Bekleyenler ([`AppAction::Pending`]): the page's message for
/// that place of the rail, as [`settings_msg`] is for the settings.
pub fn pending_msg() -> Envelope {
    route_msg("pending")
}

/// The shell page's message for a place of the rail (`route`).
fn route_msg(route: &str) -> Envelope {
    Envelope::event(
        "shell.pageMsg",
        Some(
            json!({"page": "v2", "msg": {"type": "areaMsg", "area": "ajanlar",
            "msg": {"op": "route", "route": route}}}),
        ),
    )
}

/// A line for the shell page to say to a screen reader at once (its alert region,
/// `assets/shell/a11y.js`): something the window says outside the pages.
pub fn alert_msg(text: &str) -> Envelope {
    Envelope::event(
        "shell.pageMsg",
        Some(json!({"page": "a11y", "msg": {"alert": text}})),
    )
}

/// The top bar's first stop, always there: the window's title.
pub const TITLE: &str = "title";

/// The stop of the button that starts a chat with `account`.
pub fn account_stop(account: &str) -> String {
    format!("account:{account}")
}

/// The account a stop's button starts a chat with, if it is such a stop.
pub fn stop_account(stop: &str) -> Option<&str> {
    stop.strip_prefix("account:")
}

/// The top bar's settings button, the design's gear at its right end (`settings.open`, as ⌘,
/// and Faustian > "Ayarlar…"): after the title and the account buttons.
pub const GEAR: &str = "settings";

/// The stop of "Yeniden dene", under the top bar while the window says that a page did not
/// open: the bar's last stop.
pub const RETRY: &str = "page-retry";

/// The stop of "Ajanları durdurup hub'ı yeniden başlat", under the top bar while the window
/// says that the hub does not take it as its proven window: after the gear.
pub const RESTART: &str = "hub-restart";

/// The top bar's stops that come and go: "Ajanları durdurup hub'ı yeniden başlat"
/// ([`RESTART`]) and "Yeniden dene" ([`RETRY`]).
#[derive(Clone, Copy, Default)]
struct Bands {
    restart: bool,
    retry: bool,
}

fn ring(
    accounts: &[String],
    parts: &[String],
    chat: bool,
    panes: &[PaneStop],
    term: bool,
    bands: Bands,
) -> Ring {
    let mut bar = vec![Stop::Native(TITLE.into())];
    bar.extend(accounts.iter().map(|a| Stop::Native(account_stop(a))));
    bar.push(Stop::Native(GEAR.into()));
    if bands.restart {
        bar.push(Stop::Native(RESTART.into()));
    }
    if bands.retry {
        bar.push(Stop::Native(RETRY.into()));
    }
    let mut regions = vec![Region {
        name: "bar".into(),
        stops: bar,
    }];
    if !SHELL_PARTS
        .iter()
        .any(|(p, _)| parts.iter().any(|x| x == p))
    {
        // The shell page before it drew: one stop.
        regions.push(Region {
            name: "pane".into(),
            stops: vec![Stop::island(SHELL)],
        });
    }
    for (part, region) in SHELL_PARTS {
        let mut stops = Vec::new();
        if parts.iter().any(|p| p == part) {
            stops.push(Stop::part(SHELL, part));
        }
        if chat && region == "chat" {
            stops.push(Stop::island(CHAT));
        }
        if region == "chat" && panes.iter().any(|p| matches!(p, PaneStop::Beside(_))) {
            // Split: each pane a region, left to right as the layout has them; the shown
            // chat's with the head part.
            for pane in panes {
                match pane {
                    PaneStop::Shown(_) if !stops.is_empty() => regions.push(Region {
                        name: region.into(),
                        stops: std::mem::take(&mut stops),
                    }),
                    PaneStop::Shown(_) => {}
                    PaneStop::Beside(c) => regions.push(Region {
                        name: pane_island(c),
                        stops: vec![Stop::island(&pane_island(c))],
                    }),
                }
            }
        }
        if !stops.is_empty() {
            regions.push(Region {
                name: region.into(),
                stops,
            });
        }
    }
    // The terminal drawer, under the rest of the window: the ring's last region.
    if term {
        regions.push(Region {
            name: "drawer".into(),
            stops: vec![Stop::island(TERM)],
        });
    }
    Ring::new(regions, TITLE)
        .expect("the app's ring has the title and an island")
        .with_home(&Stop::island(CHAT))
}

/// An action of the key table with the chords that run it on this OS: what a menu bar item
/// is made of. The chord text is the table's (`cmd-shift-p`), which is also GPUI's.
#[derive(Debug, Clone, PartialEq)]
pub struct Shortcut {
    pub action: String,
    pub args: Option<Value>,
    /// Every chord bound to the action with these arguments: the reserved ones first (the
    /// design's and the user's, which a menu item names), then the others (VS Code's base),
    /// then sequences; each group sorted.
    pub chords: Vec<String>,
    /// The app keeps these chords while an island has the keyboard.
    pub reserved: bool,
    /// What the app does for it today; `None`: nothing yet.
    pub app: Option<AppAction>,
}

pub struct Focus {
    platform: Platform,
    handover: Handover,
    accounts: Vec<String>,
    /// The shell page's parts that have something to focus, as it last said.
    parts: Vec<String>,
    /// A chat is shown: its island is a stop.
    chat: bool,
    /// The split window's panes in the layout's order; empty when it is not split.
    panes: Vec<PaneStop>,
    /// The terminal drawer is open: its island is a stop.
    term: bool,
    /// A chat page got ready and has not been given the keyboard yet: it was not shown then
    /// (the new agent dialog still covered its place).
    composer_wanted: bool,
    /// The island whose page did not open, while the window says so ([`SHELL`] or [`CHAT`]):
    /// "Yeniden dene" is a stop.
    failed: Option<String>,
    /// The window says that the hub does not take it as its proven window: "Ajanları durdurup
    /// hub'ı yeniden başlat" is a stop.
    unproven: bool,
}

impl Focus {
    /// Starts with the title as owner and no account button, under the built-in table.
    pub fn new(platform: Platform) -> Self {
        let table = KeyTable::builtin(DEFAULT).expect("the default key table is built in");
        Self::with_table(platform, table)
    }

    /// [`Focus::new`] under `table` (the layers with the user's keymap.json: `crate::keys`).
    pub fn with_table(platform: Platform, table: KeyTable) -> Self {
        Self {
            platform,
            handover: Handover::new(
                ring(&[], &[], false, &[], false, Bands::default()),
                table,
                platform,
            ),
            accounts: Vec::new(),
            parts: Vec::new(),
            chat: false,
            panes: Vec::new(),
            term: false,
            composer_wanted: false,
            failed: None,
            unproven: false,
        }
    }

    /// The top bar's stops in Tab order.
    pub fn stops(&self) -> Vec<String> {
        self.handover.ring().natives().map(str::to_string).collect()
    }

    pub fn owner(&self) -> &Owner {
        self.handover.owner()
    }

    /// The chords the app keeps while the island has the keyboard (the key table's).
    pub fn reserved(&self) -> Vec<String> {
        self.handover.reserved()
    }

    /// Puts another key table in force (keymap.json changed). The pages must be told the
    /// reserved chords again (`key.reserved`).
    pub fn set_table(&mut self, table: KeyTable) {
        self.handover.set_table(table);
    }

    /// The key table in force as a menu bar needs it: each action once per set of arguments,
    /// with its chords on this OS, in the order of the action ids.
    pub fn shortcuts(&self) -> Vec<Shortcut> {
        let mut all: Vec<Shortcut> = Vec::new();
        for (chord, b) in self.handover.table().bindings(self.platform) {
            match all
                .iter_mut()
                .find(|s| s.action == b.action && s.args == b.args)
            {
                Some(s) => {
                    s.chords.push(chord.to_string());
                    s.reserved |= b.island;
                }
                None => all.push(Shortcut {
                    action: b.action.clone(),
                    args: b.args.clone(),
                    chords: vec![chord.to_string()],
                    reserved: b.island,
                    app: app_action(&b.action, b.args.as_ref()),
                }),
            }
        }
        let table = self.handover.table();
        for s in &mut all {
            s.chords.sort_by_key(|c| {
                let reserved = table.is_reserved(self.platform, c);
                (c.contains(' '), !reserved, c.clone())
            });
        }
        all.sort_by(|x, y| {
            let key = |s: &Shortcut| (s.action.clone(), s.args.as_ref().map(Value::to_string));
            key(x).cmp(&key(y))
        });
        all
    }

    /// The effect that puts focus where the window starts: the title.
    pub fn start(&self) -> Vec<Effect> {
        self.handover.start()
    }

    /// The account buttons the top bar shows now. Deduplicated,
    /// in the given order.
    pub fn set_accounts(&mut self, accounts: &[String]) -> Vec<Effect> {
        let mut unique: Vec<String> = Vec::new();
        for a in accounts {
            if !unique.contains(a) {
                unique.push(a.clone());
            }
        }
        if unique == self.accounts {
            return vec![];
        }
        self.accounts = unique;
        self.rebuild()
    }

    /// Whether a chat's island is shown now (not while it is frozen or the shell has no room
    /// for it).
    pub fn set_chat(&mut self, shown: bool) -> Vec<Effect> {
        if shown == self.chat {
            return vec![];
        }
        // A chat that is hidden while it has the keyboard gets it back when it is shown again.
        if !shown && *self.handover.owner() == Stop::island(CHAT) {
            self.composer_wanted = true;
        }
        self.chat = shown;
        let mut effects = self.rebuild();
        effects.extend(self.give_composer());
        effects
    }

    /// The split window's panes in the layout's order (none when it is not split): each one
    /// beside the shown chat is a region of the ring. The keyboard given to a pane beside (F6)
    /// went to its page; once the shell page shows that chat it is the chat island's, where it
    /// already is: nothing to carry out.
    pub fn set_panes(&mut self, panes: Vec<PaneStop>) -> Vec<Effect> {
        if panes == self.panes {
            return vec![];
        }
        let shown_now = match self.handover.owner() {
            Stop::Island { island, .. } => {
                island_pane(island).is_some_and(|c| panes.contains(&PaneStop::Shown(c.to_string())))
            }
            Stop::Native(_) => false,
        };
        if shown_now {
            // The old ring has the chat island (the chat shown before): the owner is it.
            let _ = self
                .handover
                .focus_stop(&Stop::island(CHAT), Entry::Restore);
        }
        self.panes = panes;
        let effects = self.rebuild();
        if shown_now { vec![] } else { effects }
    }

    /// The terminal drawer opens or closes. Open, its terminal gets the keyboard; closed while
    /// it had it, the chat's composer does (the shell page when no chat is shown).
    pub fn set_term(&mut self, open: bool) -> Vec<Effect> {
        if open == self.term {
            return vec![];
        }
        let had = *self.handover.owner() == Stop::island(TERM);
        self.term = open;
        let mut effects = self.rebuild();
        if open {
            effects.extend(self.focus_term());
        } else if had {
            // The ring moved the keyboard to its head as the drawer's stop went; it goes on
            // to where it is given back, so only that is carried out.
            let mut back = self.focus_composer();
            if back.is_empty() {
                back = self.focus_shell();
            }
            if !back.is_empty() {
                effects = back;
            }
        }
        effects
    }

    /// The keyboard to the terminal, in xterm.js's text area; nothing while the drawer is
    /// closed.
    pub fn focus_term(&mut self) -> Vec<Effect> {
        self.handover
            .focus_stop(&Stop::island(TERM), Entry::Composer)
    }

    /// The keyboard to the composer of a chat page that got ready, once the chat is shown.
    fn give_composer(&mut self) -> Vec<Effect> {
        if !(self.chat && self.composer_wanted) {
            return vec![];
        }
        self.composer_wanted = false;
        self.focus_composer()
    }

    /// The island whose page did not open and the window says so with "Yeniden dene"
    /// ([`SHELL`] or [`CHAT`]), or none. While it is said the button is the top bar's last
    /// stop ([`RETRY`]). When it is first said the keyboard goes to the button, unless it is
    /// in the other page, which works: someone writing there is not interrupted, and reaches
    /// the button with Tab or F6. When it is no longer said the stop is gone; if the keyboard
    /// was on it, the title has it until the new page takes it.
    pub fn set_failed(&mut self, island: Option<&str>) -> Vec<Effect> {
        if island == self.failed.as_deref() {
            return vec![];
        }
        self.failed = island.map(str::to_string);
        let mut effects = self.rebuild();
        if let Some(failed) = island {
            let elsewhere = self
                .handover
                .owner()
                .on_island()
                .is_some_and(|at| at != failed);
            if !elsewhere {
                effects = self
                    .handover
                    .focus_stop(&Stop::Native(RETRY.into()), Entry::First);
            }
        }
        effects
    }

    /// Whether the window says that the hub does not take it as its proven window: while it
    /// does, "Ajanları durdurup hub'ı yeniden başlat" is a stop of the top bar ([`RESTART`]),
    /// after the gear. It takes no keyboard by itself: the window works as it did, and the
    /// button is reached with Tab. When it is no longer said the stop is gone; if the keyboard
    /// was on it, the title has it.
    pub fn set_unproven(&mut self, unproven: bool) -> Vec<Effect> {
        if unproven == self.unproven {
            return vec![];
        }
        self.unproven = unproven;
        self.rebuild()
    }

    fn rebuild(&mut self) -> Vec<Effect> {
        self.handover.set_ring(ring(
            &self.accounts,
            &self.parts,
            self.chat,
            &self.panes,
            self.term,
            Bands {
                restart: self.unproven,
                retry: self.failed.is_some(),
            },
        ))
    }

    /// Whether the terminal has the keyboard (any system).
    pub fn term_owns(&self) -> bool {
        *self.handover.owner() == Stop::island(TERM)
    }

    /// Whether a key is read as in the terminal ([`term_chord`]): Windows/Linux, the
    /// terminal with the keyboard. The window's key context then has `Term` ([`window_context`]).
    pub fn in_term(&self) -> bool {
        self.platform != Platform::Mac && *self.handover.owner() == Stop::island(TERM)
    }

    /// The chords the terminal's page sends the app ([`Focus::reserved`] otherwise): on
    /// Windows/Linux not [`TERM_KEYS`], which are the program's, but those with Shift.
    pub fn term_reserved(&self) -> Vec<String> {
        let mut chords = self.handover.reserved();
        if self.platform == Platform::Mac {
            return chords;
        }
        chords.retain(|c| !TERM_KEYS.contains(&c.as_str()));
        for key in TERM_KEYS {
            let shifted = key.replacen("ctrl-", "ctrl-shift-", 1);
            if !chords.contains(&shifted) {
                chords.push(shifted);
            }
        }
        chords
    }

    /// A key GPUI dispatched in the window.
    pub fn key(&mut self, chord: &Chord) -> Vec<Effect> {
        // The key after ⌘K is the sequence's whatever it is, in the terminal too.
        if self.in_term() && self.handover.pending().is_none() {
            return match term_chord(&chord.to_string()).map(|c| Chord::parse(&c)) {
                Some(Ok(chord)) => self.handover.native_key(&chord),
                _ => vec![],
            };
        }
        self.handover.native_key(chord)
    }

    /// A message from the page of `island` ([`SHELL`] or [`CHAT`]); only `focus.*` and
    /// `key.*` are looked at.
    pub fn page(&mut self, island: &str, env: &Envelope) -> Vec<Effect> {
        let mut effects = Vec::new();
        // The shell page's live parts first: the ring must know a part before focus is in it.
        if island == SHELL
            && env.t == msg::CHANGED
            && let Some(said) = env.b.as_ref().and_then(|b| b["parts"].as_array())
        {
            let parts: Vec<String> = SHELL_PARTS
                .iter()
                .filter(|(part, _)| said.iter().any(|p| p == part))
                .map(|(part, _)| part.to_string())
                .collect();
            if parts != self.parts {
                self.parts = parts;
                effects = self.rebuild();
            }
        }
        // A chord from the terminal's page, read as in the terminal.
        if island == TERM
            && env.t == msg::CHORD
            && self.in_term()
            && self.handover.pending().is_none()
            && let Some(said) = env.b.as_ref().and_then(|b| b["chord"].as_str())
        {
            let Some(chord) = term_chord(said) else {
                return effects;
            };
            let mut b = env.b.clone().unwrap_or_default();
            b["chord"] = json!(chord);
            let env = Envelope::event(msg::CHORD, Some(b));
            effects.extend(self.handover.page(island, &env));
            return effects;
        }
        effects.extend(self.handover.page(island, env));
        effects
    }

    /// A click focused this native stop.
    pub fn native_focused(&mut self, stop: &str) -> Vec<Effect> {
        self.handover.native_focused(stop)
    }

    /// `island` shows a new page (another chat, a thawed one): what its old page said about
    /// focus is gone.
    pub fn page_changed(&mut self, island: &str) -> Vec<Effect> {
        if island == CHAT {
            self.composer_wanted = false;
        }
        self.handover.page_loaded(island)
    }

    /// An island's page is ready: what to post to it and what to do. Every page gets the
    /// reserved chords (`key.reserved`); a chat page also gets the keyboard, in its composer
    /// (when it is shown: [`Focus::set_chat`]).
    pub fn page_ready(&mut self, chat: bool) -> (Envelope, Vec<Effect>) {
        let reserved = self.page_reserved();
        let effects = if chat {
            self.composer_wanted = true;
            self.give_composer()
        } else {
            vec![]
        };
        (reserved, effects)
    }

    /// `key.reserved` for a page other than the terminal's: [`Focus::reserved`].
    pub fn page_reserved(&self) -> Envelope {
        Envelope::event(
            msg::RESERVED,
            Some(json!({ "chords": self.handover.reserved() })),
        )
    }

    /// The terminal's page is ready: what to post to it, its reserved chords
    /// ([`Focus::term_reserved`]).
    pub fn term_ready(&self) -> Envelope {
        Envelope::event(
            msg::RESERVED,
            Some(json!({ "chords": self.term_reserved() })),
        )
    }

    /// The keyboard to the chat's composer ([`AppAction::FocusComposer`]); nothing while no
    /// chat is shown.
    pub fn focus_composer(&mut self) -> Vec<Effect> {
        self.handover
            .focus_stop(&Stop::island(CHAT), Entry::Composer)
    }

    /// The keyboard to the chat's page, where it was there last (the composer when nothing
    /// was focused in it yet), for something on the page that takes focus itself right after
    /// (a card the page scrolls to): the page must get this before it is told to do that.
    /// Nothing while no chat is shown.
    pub fn focus_chat(&mut self) -> Vec<Effect> {
        self.handover
            .focus_stop(&Stop::island(CHAT), Entry::Restore)
    }

    /// The keyboard to the shell page, for a layer that opens in it ([`AppAction::NewAgent`]:
    /// the dialog takes focus itself, and keeps it). A chat that had the keyboard gets it back
    /// when it is shown again: the dialog covers its place while it is open.
    pub fn focus_shell(&mut self) -> Vec<Effect> {
        if *self.handover.owner() == Stop::island(CHAT) {
            self.composer_wanted = true;
        }
        let stop = self.handover.ring().on_island(SHELL).next().cloned();
        match stop {
            Some(stop) => self.handover.focus_stop(&stop, Entry::Restore),
            None => vec![],
        }
    }

    /// The keyboard to the shell page's list column, where it was there last ([`AppAction::
    /// Search`]: the page put focus in the column's search box just before). Nothing while the
    /// page has no such column.
    pub fn focus_list(&mut self) -> Vec<Effect> {
        self.focus_part("inbox")
    }

    /// The keyboard to Bekleyenler ([`AppAction::Pending`]): the shell page's `head` part,
    /// which is Bekleyenler's column once the page drew it (the page puts focus on its queue
    /// itself; entering the list column instead would take it back to a row there). The shell
    /// page where it has no such part.
    pub fn focus_pending(&mut self) -> Vec<Effect> {
        let effects = self.focus_part("head");
        if effects.is_empty() {
            return self.focus_shell();
        }
        effects
    }

    /// The keyboard to this part of the shell page, where it was there last; nothing while the
    /// page has no such part.
    fn focus_part(&mut self, part: &str) -> Vec<Effect> {
        let stop = self
            .handover
            .ring()
            .on_island(SHELL)
            .find(|s| matches!(s, Stop::Island { part: Some(p), .. } if p == part))
            .cloned();
        match stop {
            Some(stop) => self.handover.focus_stop(&stop, Entry::Restore),
            None => vec![],
        }
    }

    /// The envelope that tells a page where to put focus, for [`Effect::FocusIsland`].
    pub fn enter(entry: Entry, part: Option<&str>) -> Envelope {
        let body = match part {
            Some(part) => json!({ "entry": entry, "part": part }),
            None => json!({ "entry": entry }),
        };
        Envelope::event(msg::ENTER, Some(body))
    }

    /// The owner as the `focus` event line names it: a native stop's name, `chat`, `shell`
    /// or `shell:<part>`.
    pub fn owner_name(&self) -> String {
        match self.handover.owner() {
            Owner::Native(stop) => stop.clone(),
            Owner::Island {
                island,
                part: Some(part),
            } => format!("{island}:{part}"),
            Owner::Island { island, part: None } => island.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(f: &mut Focus, chord: &str) -> Vec<Effect> {
        f.key(&Chord::parse(chord).unwrap())
    }

    fn native(stop: &str) -> Vec<Effect> {
        vec![Effect::FocusNative { stop: stop.into() }]
    }

    fn at(island: &str, part: Option<&str>, entry: Entry) -> Effect {
        Effect::FocusIsland {
            island: island.into(),
            part: part.map(str::to_string),
            entry,
        }
    }

    fn page(f: &mut Focus, island: &str, t: &str, b: Value) -> Vec<Effect> {
        f.page(island, &Envelope::event(t, Some(b)))
    }

    /// The shell page says which of its parts have something to focus.
    fn shell_parts(f: &mut Focus, parts: &[&str]) -> Vec<Effect> {
        let b = json!({"has": false, "editable": false, "parts": parts});
        page(f, SHELL, msg::CHANGED, b)
    }

    /// ⌘, and Faustian > "Ayarlar…" are the settings page's: what the window sends the shell
    /// pane is the page's own message for a place of the rail, with "settings" for its route
    /// (the same message with "projects" is read as the projects place).
    #[test]
    fn settings_ask_the_shell_pane_for_its_settings_place() {
        assert_eq!(app_action("settings.open", None), Some(AppAction::Settings));
        let m = settings_msg();
        assert_eq!(m.t, "shell.pageMsg");
        let b = m.b.unwrap_or_default();
        assert_eq!(
            (&b["page"], &b["msg"]["msg"]["route"]),
            (&json!("v2"), &json!("settings"))
        );
        let mut projects = b["msg"].clone();
        projects["msg"]["route"] = json!("projects");
        assert_eq!(
            fa_shell_pane::state::ask(&projects),
            fa_shell_pane::Ask::Route(fa_shell_pane::Route::Projects)
        );
        // ⌘I: Bekleyenler, the same way.
        assert_eq!(app_action("pending.open", None), Some(AppAction::Pending));
        let pending = pending_msg().b.unwrap_or_default();
        assert_eq!(
            fa_shell_pane::state::ask(&pending["msg"]),
            fa_shell_pane::Ask::Route(fa_shell_pane::Route::Pending)
        );
    }

    #[test]
    fn tab_and_f6_go_between_the_top_bar_and_the_shell_page() {
        let mut f = Focus::new(Platform::Mac);
        assert_eq!(f.start(), native(TITLE));
        assert_eq!(f.stops(), [TITLE, GEAR]);
        // The bar's gear, then the shell page: before it drew it is one stop.
        assert_eq!(key(&mut f, "tab"), native(GEAR));
        assert_eq!(key(&mut f, "tab"), [at(SHELL, None, Entry::First)]);
        assert_eq!(f.owner_name(), "shell");
        assert_eq!(
            page(&mut f, SHELL, msg::LEAVE, json!({"dir": "next"})),
            native(TITLE)
        );
        assert_eq!(key(&mut f, "shift-tab"), [at(SHELL, None, Entry::Last)]);
        assert_eq!(
            page(&mut f, SHELL, msg::LEAVE, json!({"dir": "prev"})),
            native(GEAR)
        );
        assert_eq!(key(&mut f, "shift-tab"), native(TITLE));
        // F6 from the bar: the page, focus where it was; F6 in the page (it sends the
        // reserved chord back, or GPUI takes it first): the bar again.
        assert_eq!(key(&mut f, "f6")[1], at(SHELL, None, Entry::Restore));
        assert_eq!(
            page(&mut f, SHELL, msg::CHORD, json!({"chord": "f6"}))[1],
            Effect::FocusNative { stop: TITLE.into() }
        );
        key(&mut f, "f6");
        assert_eq!(
            key(&mut f, "f6")[1],
            Effect::FocusNative { stop: TITLE.into() }
        );
    }

    /// The shell with a chat shown: F6 walks the bar, the list, the chat column and the
    /// context panel; Tab also stops at the chat's header.
    /// The split window (⌘\\): each pane beside the shown chat is a region of its own, in
    /// the layout's order; F6 there gives its page the keyboard, and once the shell page shows
    /// that chat the chat island has it, where it already is.
    #[test]
    fn f6_and_shift_f6_go_to_each_pane_left_to_right() {
        let mut f = Focus::new(Platform::Mac);
        let to = |effects: Vec<Effect>| effects.last().cloned().expect("a move");
        key(&mut f, "tab");
        key(&mut f, "tab");
        shell_parts(&mut f, &["ctx", "head", "inbox"]);
        f.set_chat(true);
        f.page_ready(true);
        f.set_term(true);
        assert_eq!(f.owner_name(), TERM);
        // Two panes: the shown chat "a", "b" right of it. Nothing moves.
        let split = vec![PaneStop::Shown("a".into()), PaneStop::Beside("b".into())];
        assert_eq!(f.set_panes(split.clone()), vec![]);
        assert_eq!(f.set_panes(split), vec![], "the same panes: no new ring");
        assert_eq!(f.owner_name(), TERM);
        // F6 from the drawer: the bar, the list, the shown chat, the pane beside it.
        assert!(matches!(to(key(&mut f, "f6")), Effect::FocusNative { .. }));
        assert_eq!(
            to(key(&mut f, "f6")),
            at(SHELL, Some("inbox"), Entry::Restore)
        );
        assert_eq!(to(key(&mut f, "f6")), at(CHAT, None, Entry::Restore));
        assert_eq!(to(key(&mut f, "f6")), at("pane:b", None, Entry::Restore));
        assert_eq!(f.owner_name(), "pane:b");
        // The shell page shows "b" (its page took the keyboard): "b" is the chat island now,
        // "a" beside it; nothing to carry out.
        let swapped = vec![PaneStop::Beside("a".into()), PaneStop::Shown("b".into())];
        assert_eq!(f.set_panes(swapped), vec![]);
        assert_eq!(f.owner_name(), CHAT);
        // On: the panel, the drawer.
        assert_eq!(
            to(key(&mut f, "f6")),
            at(SHELL, Some("ctx"), Entry::Restore)
        );
        assert_eq!(to(key(&mut f, "f6")), at(TERM, None, Entry::Restore));
        // ⇧F6 back: the panel, the shown chat "b", then "a", left of it, and the list.
        assert_eq!(
            to(key(&mut f, "shift-f6")),
            at(SHELL, Some("ctx"), Entry::Restore)
        );
        assert_eq!(to(key(&mut f, "shift-f6")), at(CHAT, None, Entry::Restore));
        assert_eq!(
            to(key(&mut f, "shift-f6")),
            at("pane:a", None, Entry::Restore)
        );
        let back = vec![PaneStop::Shown("a".into()), PaneStop::Beside("b".into())];
        assert_eq!(f.set_panes(back), vec![]);
        assert_eq!(f.owner_name(), CHAT);
        assert_eq!(
            to(key(&mut f, "shift-f6")),
            at(SHELL, Some("inbox"), Entry::Restore)
        );
        // Not split any more (the pane beside closed): the ring as before, the keyboard stays.
        assert_eq!(f.set_panes(vec![]), vec![]);
        assert_eq!(f.owner_name(), "shell:inbox");
        assert_eq!(to(key(&mut f, "f6")), at(CHAT, None, Entry::Restore));
        assert_eq!(
            to(key(&mut f, "f6")),
            at(SHELL, Some("ctx"), Entry::Restore)
        );
    }

    #[test]
    fn f6_walks_the_list_the_chat_column_and_the_panel() {
        let mut f = Focus::new(Platform::Mac);
        // The list is drawn while the keyboard is in the page: it stays there.
        key(&mut f, "tab");
        key(&mut f, "tab");
        assert_eq!(shell_parts(&mut f, &["inbox"]), vec![]);
        assert_eq!(f.owner_name(), "shell:inbox");
        assert_eq!(
            page(
                &mut f,
                SHELL,
                msg::LEAVE,
                json!({"dir": "prev", "part": "inbox"})
            ),
            native(GEAR)
        );
        // A chat opens: its header and panel are drawn, its page gets the keyboard.
        assert_eq!(
            shell_parts(&mut f, &["ctx", "head", "inbox", "else"]),
            vec![]
        );
        assert_eq!(f.set_chat(true), vec![]);
        let (_, effects) = f.page_ready(true);
        assert_eq!(effects, [at(CHAT, None, Entry::Composer)]);
        assert_eq!(f.owner_name(), "chat");
        // F6 from the chat (GPUI's hook): the panel, the bar (its stop the keyboard left it
        // from, the gear), the list, the chat again.
        assert_eq!(key(&mut f, "f6")[1], at(SHELL, Some("ctx"), Entry::Restore));
        assert_eq!(
            page(&mut f, SHELL, msg::CHORD, json!({"chord": "f6"}))[1],
            Effect::FocusNative { stop: GEAR.into() }
        );
        assert_eq!(
            key(&mut f, "f6")[1],
            at(SHELL, Some("inbox"), Entry::Restore)
        );
        assert_eq!(key(&mut f, "f6")[1], at(CHAT, None, Entry::Restore));
        // Shift+Tab from the chat: the header above it; from there the list.
        assert_eq!(
            page(&mut f, CHAT, msg::LEAVE, json!({"dir": "prev"})),
            [at(SHELL, Some("head"), Entry::Last)]
        );
        assert_eq!(
            page(
                &mut f,
                SHELL,
                msg::LEAVE,
                json!({"dir": "prev", "part": "head"})
            ),
            [at(SHELL, Some("inbox"), Entry::Last)]
        );
        // The chat goes (frozen, or the new agent dialog covers it) while the list has the
        // keyboard: nothing moves, and Tab from the list's end skips to the header.
        assert_eq!(f.set_chat(false), vec![]);
        assert_eq!(f.focus_composer(), vec![]);
        assert_eq!(f.focus_chat(), vec![]);
        assert_eq!(
            page(
                &mut f,
                SHELL,
                msg::LEAVE,
                json!({"dir": "next", "part": "inbox"})
            ),
            [at(SHELL, Some("head"), Entry::First)]
        );
        // The header goes away with the chat: the keyboard stays in the page.
        assert_eq!(shell_parts(&mut f, &["inbox"]), vec![]);
        assert_eq!(f.owner_name(), "shell:inbox");
    }

    /// The action a key ran, if any.
    fn ran(effects: Vec<Effect>) -> Option<String> {
        effects.into_iter().find_map(|e| match e {
            Effect::Run { action, .. } => Some(action),
            _ => None,
        })
    }

    /// On Windows/Linux the terminal's Ctrl keys (Ctrl+N, Ctrl+W, Ctrl+\, …) are the
    /// program's: its page does not send them, and one that comes anyway does nothing. With
    /// Shift they run the app's action; Ctrl+Shift+N is a new agent there, not a new window,
    /// and Ctrl+Shift+L gives to an agent (the error band's), while Ctrl+L clears the screen.
    /// Out of the terminal, and on macOS, nothing changes: ⌘L is "give to an agent" there too.
    /// ⌘R / Ctrl+R, the band's Run again, is no chord of the app's.
    #[test]
    fn in_the_terminal_ctrl_keys_are_the_programs_and_ctrl_shift_the_apps() {
        for platform in [Platform::Win, Platform::Linux] {
            let mut f = Focus::new(platform);
            let term = f.term_reserved();
            let all = f.reserved();
            for key in TERM_KEYS {
                assert!(all.iter().any(|c| c == key), "{key} is reserved elsewhere");
                assert!(!term.iter().any(|c| c == key), "{key} is the program's");
                let shifted = key.replacen("ctrl-", "ctrl-shift-", 1);
                assert!(term.contains(&shifted), "{shifted} is the app's");
            }
            for kept in ["ctrl-`", "f6", "ctrl-shift-p", "ctrl-1", "ctrl-."] {
                assert!(term.iter().any(|c| c == kept), "{kept} stays the app's");
            }
            assert_eq!(f.term_ready().b.unwrap()["chords"], json!(term));

            assert_eq!(f.set_term(true), [at(TERM, None, Entry::Composer)]);
            let chord = |f: &mut Focus, c: &str| page(f, TERM, msg::CHORD, json!({"chord": c}));
            assert_eq!(ran(chord(&mut f, "ctrl-n")), None);
            assert_eq!(ran(key(&mut f, "ctrl-w")), None);
            let new_agent = Some("agent.new".to_string());
            assert_eq!(ran(chord(&mut f, "ctrl-shift-n")), new_agent);
            assert_eq!(ran(key(&mut f, "ctrl-shift-n")), new_agent);
            assert_eq!(
                ran(chord(&mut f, "ctrl-shift-w")).as_deref(),
                Some("pane.close")
            );
            assert_eq!(
                ran(chord(&mut f, "ctrl-shift-\\")).as_deref(),
                Some("pane.split")
            );
            assert_eq!(
                ran(chord(&mut f, "ctrl-shift-j")).as_deref(),
                Some("chat.new")
            );
            assert_eq!(
                ran(chord(&mut f, "ctrl-shift-p")).as_deref(),
                Some("palette.open")
            );
            assert_eq!(
                ran(chord(&mut f, "ctrl-`")).as_deref(),
                Some("drawer.toggle")
            );
            assert_eq!(ran(chord(&mut f, "ctrl-l")), None, "the program's");
            assert_eq!(
                ran(chord(&mut f, "ctrl-shift-l")).as_deref(),
                Some("agent.give")
            );
            assert!(f.term_owns());
            assert_eq!(f.owner_name(), "term");

            // The drawer closed, the shell page has the keyboard: Ctrl+N is the app's new
            // agent again, and Ctrl+Shift+N not a reserved chord (a new window is the menu's).
            f.set_term(false);
            assert_eq!(f.owner_name(), "shell");
            assert_eq!(ran(key(&mut f, "ctrl-n")), new_agent);
            assert_eq!(ran(key(&mut f, "ctrl-shift-n")), None);
            let shell = page(&mut f, SHELL, msg::CHORD, json!({"chord": "ctrl-n"}));
            assert_eq!(ran(shell), new_agent);
        }
        let mut f = Focus::new(Platform::Mac);
        assert_eq!(f.term_reserved(), f.reserved());
        f.set_term(true);
        let chord = page(&mut f, TERM, msg::CHORD, json!({"chord": "cmd-n"}));
        assert_eq!(ran(chord).as_deref(), Some("agent.new"));
        let give = page(&mut f, TERM, msg::CHORD, json!({"chord": "cmd-l"}));
        assert_eq!(ran(give).as_deref(), Some("agent.give"));
        assert!(
            f.term_owns() && !f.in_term(),
            "the terminal's, its keys as anywhere"
        );
        assert_eq!(app_action("agent.give", None), Some(AppAction::GiveToAgent));
        // Run again's ⌘R (Ctrl+R) is the page's: no chord of the app's has it.
        for platform in [Platform::Mac, Platform::Win, Platform::Linux] {
            let f = Focus::new(platform);
            for c in ["cmd-r", "ctrl-r"] {
                assert!(!f.reserved().iter().any(|r| r == c), "{c} on {platform:?}");
                assert!(
                    !f.term_reserved().iter().any(|r| r == c),
                    "{c} on {platform:?}"
                );
            }
        }
    }

    /// On Windows/Linux the menu's chords that are the program's in the terminal (Ctrl+N, W,
    /// Q, \) are bound only while the terminal does not read the keys, so GPUI's key map does
    /// not run the menu's action for them there; as GPUI itself reads the context. Any other
    /// chord, and every chord on macOS, is bound always.
    #[test]
    fn the_menus_terminal_keys_are_not_bound_while_the_terminal_reads_them() {
        use gpui::{KeyBindingContextPredicate, KeyContext};
        for platform in [Platform::Win, Platform::Linux] {
            for key in TERM_KEYS {
                assert_eq!(menu_context(key, platform), Some("!Term"), "{key}");
            }
            assert_eq!(menu_context("ctrl-`", platform), None);
            assert_eq!(menu_context("ctrl-shift-n", platform), None);
        }
        assert_eq!(menu_context("cmd-n", Platform::Mac), None);
        assert_eq!(menu_context("ctrl-n", Platform::Mac), None);

        let bound = KeyBindingContextPredicate::parse("!Term").unwrap();
        let window = |in_term| KeyContext::parse(window_context(in_term)).unwrap();
        assert!(bound.eval(&[window(false)]), "bound in the window");
        assert!(
            !bound.eval(&[window(true)]),
            "not while the terminal reads the keys"
        );
        assert!(
            !bound.eval(&[]),
            "none on an empty stack: why the window always has a context"
        );

        let mut f = Focus::new(Platform::Win);
        assert!(!f.in_term());
        f.set_term(true);
        assert!(f.in_term());
        f.set_term(false);
        assert!(!f.in_term());
        let mut mac = Focus::new(Platform::Mac);
        mac.set_term(true);
        assert!(!mac.in_term(), "on macOS ⌃ is the program's anyway");
    }

    /// The terminal drawer (⌃`): open, its island is the ring's last stop and has the keyboard,
    /// and a chord from its page runs (⌃` again closes it); closed, the keyboard goes back to
    /// the chat's composer, or to the shell page when no chat is shown.
    #[test]
    fn the_open_drawer_has_the_keyboard_and_gives_it_back_when_closed() {
        assert_eq!(
            app_action("drawer.toggle", None),
            Some(AppAction::ToggleDrawer)
        );
        let mut f = Focus::new(Platform::Mac);
        assert_eq!(f.start(), native(TITLE));
        assert_eq!(shell_parts(&mut f, &["inbox", "head", "ctx"]), vec![]);
        assert_eq!(f.set_chat(true), vec![]);
        f.page_ready(true);
        assert_eq!(f.owner_name(), "chat");
        assert_eq!(f.focus_term(), vec![], "no drawer, no stop");
        assert_eq!(f.set_term(true), [at(TERM, None, Entry::Composer)]);
        assert_eq!(f.owner_name(), "term");
        // F6 from the drawer: round to the top bar (the drawer is the last region).
        let f6 = f.key(&Chord::parse("f6").unwrap());
        assert_eq!(f6.last(), native(TITLE).last(), "{f6:?}");
        assert_eq!(f.focus_term(), [at(TERM, None, Entry::Composer)]);
        let toggle = page(
            &mut f,
            TERM,
            msg::CHORD,
            json!({"chord": "ctrl-`", "code": "Backquote"}),
        );
        assert!(
            toggle
                .iter()
                .any(|e| matches!(e, Effect::Run { action, .. } if action == "drawer.toggle")),
            "{toggle:?}"
        );
        assert_eq!(f.set_term(false), [at(CHAT, None, Entry::Composer)]);
        assert_eq!(f.owner_name(), "chat");
        // With no chat shown, the shell page takes it back.
        assert_eq!(f.set_term(true), [at(TERM, None, Entry::Composer)]);
        f.set_chat(false);
        let back = f.set_term(false);
        assert!(
            matches!(back.as_slice(), [Effect::FocusIsland { island, .. }] if island == SHELL),
            "{back:?}"
        );
    }

    #[test]
    fn the_start_scripts_mark_the_composer_and_name_the_shells_parts() {
        let chat = start_js(Some("#input"), false);
        assert!(chat.starts_with("\"use strict\";"));
        assert!(chat.contains(r##"document.querySelector("#input")"##));
        assert!(chat.contains("{ escape: false }"));
        let other = start_js(None, true);
        assert!(!other.contains("querySelector"));
        assert!(other.contains("{ escape: true }"));
        // A selector cannot end the script or a string.
        let odd = start_js(Some("a[title=\"</script>\"]"), true);
        assert!(!odd.contains("</script>"));
        assert!(
            std::str::from_utf8(PAGE_JS)
                .unwrap()
                .contains("faustianFocus")
        );
        // The chat's: the composer, then the screen reader script in the same file.
        let chat = chat_start_js();
        assert!(chat.contains(r##"document.querySelector("#input")"##));
        assert!(chat.contains("fa-live") && chat.matches("\"use strict\";").count() == 1);
        // The shell's own script: Escape stays v2's, and the parts are the ring's.
        let shell = shell_start_js();
        assert!(shell.contains("fa-live") && shell.matches("\"use strict\";").count() == 1);
        // The page's language first: the app's scripts on it read their words by it.
        assert!(shell.starts_with("\"use strict\";\ndocument.documentElement.lang = \"tr\";"));
        // Ctrl+Z's undo in both pages on Linux, where WebKitGTK binds none; elsewhere the
        // engine's own.
        for page in [&shell, &chat] {
            assert_eq!(
                page.contains("queryCommandEnabled(what)"),
                cfg!(target_os = "linux")
            );
        }
        assert!(shell.contains("escape: false"));
        for (part, _) in SHELL_PARTS {
            assert!(shell.contains(&format!("{part}: \"")), "{part}");
        }
    }

    /// The app's shortcuts are the key table's: each chord below is looked up in the table in
    /// force, and the action it names is one the app answers.
    #[test]
    fn the_key_tables_chords_reach_the_apps_actions() {
        let mut f = Focus::new(Platform::Mac);
        let action = |effects: &[Effect]| match effects.first() {
            Some(Effect::Run { action, args, .. }) => app_action(action, args.as_ref()),
            _ => None,
        };
        assert_eq!(action(&key(&mut f, "cmd-.")), Some(AppAction::StopTurn));
        assert_eq!(action(&key(&mut f, "cmd-w")), Some(AppAction::ClosePane));
        assert_eq!(action(&key(&mut f, "cmd-q")), Some(AppAction::CloseWindow));
        // ⌘1…⌘9: the n-th chat of the list.
        assert_eq!(action(&key(&mut f, "cmd-1")), Some(AppAction::GotoChat(1)));
        assert_eq!(action(&key(&mut f, "cmd-9")), Some(AppAction::GotoChat(9)));
        assert_eq!(app_action("agent.goto", None), None);
        // Arguments the registry's schema refuses are nothing, as an unknown id is.
        assert_eq!(app_action("agent.goto", Some(&json!({"index": 10}))), None);
        assert_eq!(
            app_action("layout.set", Some(&json!({"mode": "tabs"}))),
            None
        );
        assert_eq!(app_action("pane.nothing", None), None);
        assert_eq!(app_action("agent.goto", Some(&json!({"index": 0}))), None);
        assert_eq!(
            goto_msg(3).to_json(),
            r#"{"v":1,"t":"shell.pageMsg","b":{"page":"focus","msg":{"goto":3}}}"#
        );
        // ⌘N and ⌘J: the new agent dialog.
        assert_eq!(action(&key(&mut f, "cmd-n")), Some(AppAction::NewAgent));
        assert_eq!(action(&key(&mut f, "cmd-j")), Some(AppAction::NewChat));
        // ⌘⌥J: the search box of the shell page.
        assert_eq!(action(&key(&mut f, "alt-cmd-j")), Some(AppAction::Search));
        assert_eq!(
            search_msg().to_json(),
            r#"{"v":1,"t":"shell.pageMsg","b":{"page":"focus","msg":{"search":true}}}"#
        );
        // ⌘\: the chat shown before beside the shown one.
        assert_eq!(action(&key(&mut f, "cmd-\\")), Some(AppAction::Split));
        // ⌥⌘→ and ⌥⌘←: the next pane, the one before.
        assert_eq!(
            action(&key(&mut f, "alt-cmd-right")),
            Some(AppAction::OtherPane { back: false })
        );
        assert_eq!(
            action(&key(&mut f, "alt-cmd-left")),
            Some(AppAction::OtherPane { back: true })
        );
        // ⌥⌘1 / ⌥⌘2 / ⌥⌘3: the panes' layout.
        assert_eq!(
            action(&key(&mut f, "alt-cmd-1")),
            Some(AppAction::Layout(crate::panes::Layout::Grid))
        );
        assert_eq!(
            action(&key(&mut f, "alt-cmd-3")),
            Some(AppAction::Layout(crate::panes::Layout::Focus))
        );
        // Bound in the table, nothing in the app yet; and not bound at all.
        assert_eq!(action(&key(&mut f, "cmd-k")), None);
        assert_eq!(key(&mut f, "cmd-b"), vec![]);
        // From an island they come as `key.chord` (or through GPUI's hook): the same actions.
        f.set_chat(true);
        f.page_ready(true);
        assert_eq!(
            action(&page(&mut f, CHAT, msg::CHORD, json!({"chord": "cmd-."}))),
            Some(AppAction::StopTurn)
        );
        assert_eq!(
            action(&page(&mut f, CHAT, msg::CHORD, json!({"chord": "cmd-2"}))),
            Some(AppAction::GotoChat(2))
        );
        assert_eq!(action(&key(&mut f, "cmd-w")), Some(AppAction::ClosePane));
        assert_eq!(
            app_action("chat.focusComposer", None),
            Some(AppAction::FocusComposer)
        );
        assert_eq!(f.native_focused(TITLE), native(TITLE));
        assert_eq!(f.focus_composer(), [at(CHAT, None, Entry::Composer)]);
        // From the top bar again, to where the page had focus last.
        assert_eq!(f.native_focused(TITLE), native(TITLE));
        assert_eq!(f.focus_chat(), [at(CHAT, None, Entry::Restore)]);
    }

    /// The table as a menu bar reads it: an action once, with all its chords and what the app
    /// does for it.
    #[test]
    fn the_key_table_is_given_as_shortcuts() {
        let all = Focus::new(Platform::Mac).shortcuts();
        let of = |action: &str| -> Vec<&Shortcut> {
            all.iter().filter(|s| s.action == action).collect()
        };
        let new_chat = of("chat.new");
        assert_eq!(new_chat.len(), 1);
        // (In the table's one spelling: ctrl, alt, shift, cmd, then the key.)
        assert_eq!(new_chat[0].chords, ["cmd-j", "shift-cmd-j"]);
        assert!(new_chat[0].reserved && new_chat[0].app == Some(AppAction::NewChat));
        assert_eq!(of("app.quit")[0].chords, ["cmd-q"]);
        // One entry per set of arguments.
        let goto = of("agent.goto");
        assert_eq!(goto.len(), 9);
        assert_eq!(goto[0].app, Some(AppAction::GotoChat(1)));
        assert_eq!(goto[0].chords, ["cmd-1"]);
        // Bound, not reserved, nothing in the app yet.
        let open = of("project.open");
        assert!(open[0].chords == ["cmd-o"] && !open[0].reserved && open[0].app.is_none());
        // The other OSes have their own chords.
        let other = Focus::new(Platform::Linux).shortcuts();
        let quit = other.iter().find(|s| s.action == "app.quit").unwrap();
        assert_eq!(quit.chords, ["ctrl-q"]);
    }

    #[test]
    fn account_buttons_are_stops_while_no_chat_is_open() {
        let mut f = Focus::new(Platform::Mac);
        let ids = [
            "claude".to_string(),
            "work".to_string(),
            "claude".to_string(),
        ];
        assert_eq!(f.set_accounts(&ids), vec![]);
        assert_eq!(f.stops(), [TITLE, "account:claude", "account:work", GEAR]);
        assert_eq!(key(&mut f, "tab"), native("account:claude"));
        assert_eq!(stop_account("account:claude"), Some("claude"));
        assert_eq!(stop_account(TITLE), None);
        assert_eq!(key(&mut f, "tab"), native("account:work"));
        assert_eq!(f.set_accounts(&ids), vec![]);
        // A chat opens: the buttons go; the stop that had focus is gone, the title takes it.
        assert_eq!(f.set_accounts(&[]), native(TITLE));
        assert_eq!(f.stops(), [TITLE, GEAR]);
    }

    #[test]
    fn try_again_is_a_stop_while_a_page_did_not_open() {
        // The shell's page did not open (the window just started: the title has the
        // keyboard): the button takes it, and is the bar's last stop.
        let mut f = Focus::new(Platform::Mac);
        f.start();
        assert_eq!(f.set_failed(Some(SHELL)), native(RETRY));
        assert_eq!(f.stops(), [TITLE, GEAR, RETRY]);
        assert_eq!(f.owner_name(), RETRY);
        assert_eq!(f.set_failed(Some(SHELL)), vec![]);
        assert_eq!(key(&mut f, "shift-tab"), native(GEAR));
        assert_eq!(key(&mut f, "tab"), native(RETRY));
        // Tried again: the stop is gone, the title has the keyboard.
        assert_eq!(f.set_failed(None), native(TITLE));
        assert_eq!(f.stops(), [TITLE, GEAR]);

        // A chat's page did not open while the keyboard is in the shell's list: it stays
        // there, and F6 walks on to the bar, where Tab reaches the button.
        let mut f = Focus::new(Platform::Mac);
        f.start();
        shell_parts(&mut f, &["inbox"]);
        f.focus_list();
        assert_eq!(f.owner_name(), "shell:inbox");
        assert_eq!(f.set_failed(Some(CHAT)), vec![]);
        assert_eq!(f.owner_name(), "shell:inbox");
        assert_eq!(f.stops(), [TITLE, GEAR, RETRY]);
        // The keyboard on the page that did not open: the button takes it.
        let mut f = Focus::new(Platform::Mac);
        f.start();
        f.set_chat(true);
        f.focus_composer();
        assert_eq!(f.owner_name(), "chat");
        assert_eq!(f.set_failed(Some(CHAT)), native(RETRY));
    }

    #[test]
    fn the_hub_restart_is_a_stop_while_the_window_is_not_proven() {
        // Said as the window opens: the title keeps the keyboard, the button is after the gear
        // (and before "Yeniden dene").
        let mut f = Focus::new(Platform::Mac);
        f.start();
        assert_eq!(f.set_unproven(true), vec![]);
        assert_eq!(f.stops(), [TITLE, GEAR, RESTART]);
        assert_eq!(f.owner_name(), TITLE);
        assert_eq!(f.set_unproven(true), vec![]);
        assert_eq!(key(&mut f, "tab"), native(GEAR));
        assert_eq!(key(&mut f, "tab"), native(RESTART));
        assert_eq!(f.set_failed(Some(SHELL)), native(RETRY));
        assert_eq!(f.stops(), [TITLE, GEAR, RESTART, RETRY]);
        assert_eq!(key(&mut f, "shift-tab"), native(RESTART));
        // Proven now (the hub started again): the stop is gone, the title has the keyboard.
        assert_eq!(f.set_unproven(false), native(TITLE));
        assert_eq!(f.stops(), [TITLE, GEAR, RETRY]);
    }

    #[test]
    fn a_chat_page_gets_the_reserved_chords_and_the_keyboard_in_its_composer() {
        let mut f = Focus::new(Platform::Mac);
        let (reserved, effects) = f.page_ready(false);
        assert_eq!(reserved.t, "key.reserved");
        let chords = reserved.b.unwrap()["chords"].clone();
        assert!(chords.as_array().unwrap().iter().any(|c| c == "cmd-k"));
        assert!(chords.as_array().unwrap().iter().any(|c| c == "f6"));
        // The shell page takes no focus on its own.
        assert_eq!(effects, vec![]);
        assert_eq!(*f.owner(), Owner::Native(TITLE.into()));
        // A chat page that is ready before it is shown (the new agent dialog still covers its
        // place) gets the keyboard when it is.
        assert_eq!(f.page_ready(true).1, vec![]);
        assert_eq!(f.set_chat(true), [at(CHAT, None, Entry::Composer)]);
        assert_eq!(f.native_focused(TITLE), native(TITLE));
        let (_, effects) = f.page_ready(true);
        assert_eq!(effects, [at(CHAT, None, Entry::Composer)]);
        assert_eq!(*f.owner(), Stop::island(CHAT));
        assert_eq!(
            Focus::enter(Entry::Composer, None).to_json(),
            r#"{"v":1,"t":"focus.enter","b":{"entry":"composer"}}"#
        );
        assert_eq!(
            Focus::enter(Entry::First, Some("inbox")).to_json(),
            r#"{"v":1,"t":"focus.enter","b":{"entry":"first","part":"inbox"}}"#
        );
        // Another chat's page while the chat has the keyboard: it is told to take focus again;
        // the shell's page is not.
        assert_eq!(f.page_changed(SHELL), vec![]);
        assert_eq!(f.page_changed(CHAT), [at(CHAT, None, Entry::Restore)]);
        // The chat is hidden while it has the keyboard (the shell has no room for it for a
        // moment): the title takes it, and the chat gets it back when it is shown again.
        assert_eq!(f.set_chat(false), native(TITLE));
        assert_eq!(f.set_chat(true), [at(CHAT, None, Entry::Composer)]);
        // The new agent dialog opens in the shell page while the chat has the keyboard: the
        // shell gets it; the dialog covers the chat, and when it is gone the chat has it again.
        assert_eq!(f.focus_shell(), [at(SHELL, None, Entry::Restore)]);
        assert_eq!(f.set_chat(false), vec![]);
        assert_eq!(f.owner_name(), "shell");
        assert_eq!(f.set_chat(true), [at(CHAT, None, Entry::Composer)]);
        // A click on the title takes the keyboard back.
        assert_eq!(f.native_focused(TITLE), native(TITLE));
    }
}
