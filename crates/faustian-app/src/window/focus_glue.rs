//! The window's side of the focus handover (h5mf9j): GPUI focus handles for the top bar's
//! stops, the key handler, and carrying out what `faustian_app::focus` decides for the top
//! bar and the two islands (the shell page and the chat over its middle column). A child module
//! of `window`, so the window's own code only calls in at a few places:
//! - `render`: the root tracks focus and hears keys; the title is a focusable stop;
//! - `tick`: an island's `focus.*` and `key.*` messages come here instead of going to the
//!   pane, a page that got ready is given the reserved chords, and [`AppWindow::focus_tick`]
//!   does the rest;
//! - a new island's view is told which keys are the app's ([`reserve`]).
//!
//! On macOS GPUI ties first responder to its own focus: focusing the island view's handle
//! gives the web view the keyboard, focusing a stop takes it back. Reserved chords are bound
//! to one action passed to `NativeView::reserve_action`, so GPUI takes them before the web
//! view and the page cannot keep them (measured in UI-S1.7, spikes/h5mf9j/RAPOR.md).
//!
//! On Linux and Windows the island is a child window (`fa-island-host`) with neither: there
//! the page's `focus.js` alone sends reserved chords back as `key.chord`, and GPUI's focus
//! has to be taken off a stop by hand when an island gets the keyboard, by the handover
//! (`focus_view`) or by a click in the island (`Effect::BlurNative`; said as a `focus_host`
//! event): left on the stop, the next tick reads it as a click on that stop and hands the
//! keyboard back. It goes to the window's root, not nowhere: with no focus GPUI dispatches a
//! key to its own root view alone, outside the window's key context and key handler, so a
//! key GPUI did get then did nothing (the menu's Ctrl+N and Ctrl+\, ⌥⇧→).
//!
//! On Windows the OS focus follows too (`AppWindow::os_focus`): the island's web view gets it
//! (`Island::focus`, WebView2's `MoveFocus`) when its page gets the keyboard, and a stop of the
//! top bar takes it back (`Island::unfocus`, from the window's own thread), each said as an
//! `os_focus` event. Only while the window is the active one: moving it into a child of a
//! window that is not makes that window the active one, and a hidden test window then came to
//! the front and went back, its pages blurred and the accounts read again (UI-S1.7, round 2).
//! Meanwhile it is owed, and moved when the window becomes active. On Linux the page is only
//! told where; the host has no such calls.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use fa_chat_live::PageIn;
use faustian_app::focus::{self, AppAction, Focus};
use faustian_app::hints::{self, Change, Hints};
use faustian_app::{keys, lang, term};
use gpui::{App, Context, FocusHandle, KeyBinding, KeyDownEvent, Keystroke, Window, actions};
use s1_bridge::{envelope::Envelope, origin::Platform};
use s1_focus::{
    chord::Chord,
    handover::{ANY_KEY, Effect, Owner},
    keymap::KeyTable,
};
use serde_json::{Value, json};

use super::{AppWindow, Island, Pane, report};

actions!(
    faustian_focus,
    [
        /// A chord the key table reserves. Every reserved chord is bound to this one action;
        /// the window's key handler reads the keystroke itself.
        ReservedChord
    ]
);

/// Makes the key table's reserved chords the app's own in this island's view.
#[cfg(target_os = "macos")]
pub(super) fn reserve(island: &Island) {
    island.view.reserve_action::<ReservedChord>();
}

/// A child window's island has no such call: its page's `focus.js` sends them back.
#[cfg(not(target_os = "macos"))]
pub(super) fn reserve(_: &Island) {}

/// Gives the island's web view the keyboard (macOS: its first responder through GPUI).
#[cfg(target_os = "macos")]
fn focus_view(island: &Island, _root: &FocusHandle, window: &mut Window, cx: &mut App) {
    use gpui::Focusable as _;
    let handle = island.view.focus_handle(cx);
    window.focus(&handle, cx);
}

/// A child window's island: GPUI's focus leaves the stop it was on for the window's root, as
/// it leaves it on macOS when the island's view takes it. Left on the stop, the next tick took
/// it for a click on that stop and handed the keyboard straight back (seen on Linux: `focus`
/// chat, then the account button again). On Windows the web view also gets the OS focus, while
/// the window is the active one (`AppWindow::os_focus`); Linux: the page is told where (see the
/// module comment).
#[cfg(not(target_os = "macos"))]
fn focus_view(_: &Island, root: &FocusHandle, window: &mut Window, cx: &mut App) {
    window.focus(root, cx);
}

pub(super) struct FocusState {
    focus: Focus,
    /// The window's root: keys of every stop bubble to its handler.
    pub(super) root: FocusHandle,
    handles: HashMap<String, FocusHandle>,
    /// The stop GPUI had focused when last looked at.
    native: Option<String>,
    /// What the handover decided and the window has not carried out yet.
    pending: Vec<Effect>,
    started: bool,
    /// A stop of the top bar took the keyboard before: the next one is said (`say_stop`).
    entered: bool,
    reported: Option<Owner>,
    /// The keyboard moved focus since the last click: only then is the focus ring drawn on a
    /// stop of the top bar (as a page's `:focus-visible`). The window starts on the title, and
    /// a ring there before any key was pressed is only noise.
    pub(super) keyed: bool,
    /// Windows and Linux: where the OS focus is and what move is owed
    /// (`fa_island_host::os_focus`).
    #[cfg(not(target_os = "macos"))]
    os: fa_island_host::os_focus::OsFocus,
    /// The user's keymap.json, watched.
    keys: KeyFile,
    /// Hint mode: the command key held alone; the app holds the time (`faustian_app::hints`).
    hints: Hints,
    /// What hint mode did since it was last carried out.
    hint_change: Option<Change>,
    /// The one timer of the hold being timed ([`hints::HOLD`]); dropped (cancelled) when the
    /// hold ends first.
    hint_timer: Option<gpui::Task<()>>,
}

/// How often the tick looks whether keymap.json changed.
const KEYS_EVERY: Duration = Duration::from_millis(500);

/// The user's keymap.json in the data root (00fyzh): read when the window opens, and again
/// whenever it changes, which the window's tick looks for every [`KEYS_EVERY`] (the app
/// holds the timer: a page's sleeps in a hidden window).
struct KeyFile {
    path: Option<PathBuf>,
    /// Its modification time and length when last read; `None`: there was none.
    seen: Option<(SystemTime, u64)>,
    looked: Instant,
    /// What the window says while the file does not read (`Invalid::notice`).
    notice: Option<String>,
}

impl KeyFile {
    fn stamp(path: Option<&Path>) -> Option<(SystemTime, u64)> {
        let meta = std::fs::metadata(path?).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// Reads the file: the table in force with it, and a `keymap` event line.
    fn read(&mut self, reload: bool) -> KeyTable {
        self.seen = Self::stamp(self.path.as_deref());
        let loaded = keys::load_file(self.path.as_deref(), Platform::current());
        let mut line = loaded.report(self.path.as_deref());
        line["reload"] = json!(reload);
        let locale = if lang::turkish() {
            fa_actions::Locale::Tr
        } else {
            fa_actions::Locale::En
        };
        self.notice = loaded.check.invalid.as_ref().map(|i| i.notice(locale));
        line["notice"] = json!(self.notice);
        report("keymap", line);
        loaded.table
    }

    /// Whether the file changed since it was read (looked at every [`KEYS_EVERY`]).
    fn changed(&mut self) -> bool {
        if self.looked.elapsed() < KEYS_EVERY {
            return false;
        }
        self.looked = Instant::now();
        Self::stamp(self.path.as_deref()) != self.seen
    }
}

/// Binds the chords of `focus`'s table: the menu items' and the reserved ones (each to
/// [`ReservedChord`]), all others gone. Again whenever the table changes.
fn bind_table(focus: &Focus, cx: &mut App) {
    // The app binds no keys but these and the menu's: clearing them loses nothing else.
    cx.clear_key_bindings();
    super::menus::bind(cx, &focus.shortcuts());
    // `KeyBinding::new` wants a 'static str: a few bytes kept per chord, each time the user's
    // keymap.json changes.
    let bindings: Vec<KeyBinding> = focus
        .reserved()
        .into_iter()
        .filter(|chord| chord != ANY_KEY)
        .map(|chord| {
            let keystroke: &'static str = Box::leak(chord.into_boxed_str());
            KeyBinding::new(keystroke, ReservedChord, None)
        })
        .collect();
    cx.bind_keys(bindings);
}

impl FocusState {
    pub(super) fn new(cx: &mut Context<AppWindow>) -> Self {
        let mut keys = KeyFile {
            path: super::data_root().map(|root| keys::path(&root)),
            seen: None,
            looked: Instant::now(),
            notice: None,
        };
        let focus = Focus::with_table(Platform::current(), keys.read(false));
        bind_table(&focus, cx);
        // Only a change is an event line; where the window starts (the title) is not.
        let reported = Some(focus.owner().clone());
        Self {
            keys,
            hints: Hints::default(),
            hint_change: None,
            hint_timer: None,
            focus,
            root: cx.focus_handle(),
            handles: HashMap::new(),
            native: None,
            pending: Vec::new(),
            started: false,
            entered: false,
            reported,
            keyed: false,
            #[cfg(not(target_os = "macos"))]
            os: Default::default(),
        }
    }

    /// Hint mode changed: carried out with the next tick ([`AppWindow::hints_tick`]). A show
    /// and a hide before it cancel each other.
    fn hint(&mut self, change: Option<Change>) {
        if let Some(change) = change {
            self.hint_change = match (self.hint_change, change) {
                (Some(Change::Show), Change::Hide) => None,
                _ => Some(change),
            };
        }
    }

    /// The command key's state as GPUI has it (a top-bar stop has the keyboard).
    pub(super) fn modifiers(&mut self, m: &gpui::Modifiers) {
        let alone =
            hints::command_alone(Platform::current(), m.control, m.alt, m.shift, m.platform);
        let change = self.hints.modifiers(alone);
        self.hint(change);
    }

    /// A key, a click, a scroll, or the window no longer active: hint mode ends.
    pub(super) fn hints_end(&mut self) {
        let change = self.hints.end();
        self.hint(change);
    }

    /// The hints show: the top bar draws its stops' keys.
    pub(super) fn hints_on(&self) -> bool {
        self.hints.on()
    }

    /// The chord of `action` (no arguments) as a hint writes it, if the table binds it.
    pub(super) fn hint_label(&self, action: &str) -> Option<String> {
        let platform = Platform::current();
        self.focus
            .shortcuts()
            .into_iter()
            .find(|s| s.action == action && s.args.is_none())
            .and_then(|s| s.chords.into_iter().next())
            .map(|c| hints::label(platform, &c))
    }

    /// What the window says while keymap.json does not read.
    pub(super) fn keys_notice(&self) -> Option<&str> {
        self.keys.notice.as_deref()
    }

    /// The focus handle of a top-bar stop, made when first asked for.
    pub(super) fn handle(&mut self, stop: &str, cx: &mut App) -> FocusHandle {
        self.handles
            .entry(stop.to_string())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    /// A message of `island`'s page (`focus::SHELL` or `focus::CHAT`): `focus.*` and `key.*`
    /// are the handover's (true: taken, not for the pane).
    pub(super) fn on_page(&mut self, island: &str, env: &Envelope) -> bool {
        if !(env.t.starts_with("focus.") || env.t.starts_with("key.")) {
            return false;
        }
        // Hint mode: the page says when the command key goes down alone and up again; a
        // chord it sends is a key pressed, which ends the hold.
        // Only the page with the keyboard starts a hold (`hints::page_mod`).
        if env.t == s1_focus::msg::MOD {
            let keyboard = self.focus.owner().on_island().map(str::to_string);
            let said = hints::page_mod(
                Platform::current(),
                keyboard.as_deref(),
                island,
                env.b.as_ref(),
            );
            report("key_mod", json!({"island": island, "alone": said}));
            if let Some(alone) = said {
                let change = self.hints.modifiers(alone);
                self.hint(change);
            }
            return true;
        }
        if env.t == s1_focus::msg::CHORD {
            let change = self.hints.end();
            self.hint(change);
        }
        // A key in the page moved the keyboard (Tab or F6 out of it).
        self.keyed |= env.t.starts_with("key.");
        // Windows and Linux: what each page says of its focus, since the OS focus moves between
        // the web views (read in a failed run's events).
        #[cfg(not(target_os = "macos"))]
        if env.t == s1_focus::msg::CHANGED {
            report("page_focus", json!({"island": island, "said": env.b}));
        }
        let effects = self.focus.page(island, env);
        self.pending.extend(effects);
        true
    }

    /// Whether the terminal reads the keys (`Focus::in_term`).
    pub(super) fn in_term(&self) -> bool {
        self.focus.in_term()
    }

    /// Whether the keyboard is in the terminal's page, on any platform (a maximised drawer goes
    /// back to its height once it is not).
    pub(super) fn holds_term(&self) -> bool {
        matches!(self.focus.owner(), Owner::Island { island, .. } if island == focus::TERM)
    }

    /// An island's page is ready: the envelope to post to it (`key.reserved`). A chat page
    /// is also given the keyboard, in its composer.
    pub(super) fn page_ready(&mut self, chat: bool) -> Envelope {
        let (reserved, effects) = self.focus.page_ready(chat);
        self.pending.extend(effects);
        reserved
    }

    /// The terminal's page is ready: the envelope to post to it (`key.reserved`, the
    /// terminal's: `Focus::term_reserved`).
    pub(super) fn term_ready(&self) -> Envelope {
        self.focus.term_ready()
    }

    /// The keyboard to the chat page, where it was last (`Focus::focus_chat`): for a card the
    /// page then focuses itself (a file row of the shell's right panel). Carried out with this
    /// tick, before the page hears of the card.
    pub(super) fn focus_chat(&mut self) {
        let effects = self.focus.focus_chat();
        self.pending.extend(effects);
    }

    /// The terminal drawer opened or closed: its island is a stop of the ring while it is open,
    /// and has the keyboard as it opens (`Focus::set_term`). Carried out with this tick.
    pub(super) fn set_term(&mut self, open: bool) {
        let effects = self.focus.set_term(open);
        self.pending.extend(effects);
    }

    /// The split window's panes in the layout's order (`Focus::set_panes`): each one beside
    /// the shown chat is a region of the ring. Carried out with this tick.
    pub(super) fn set_panes(&mut self, panes: Vec<focus::PaneStop>) {
        let effects = self.focus.set_panes(panes);
        self.pending.extend(effects);
    }

    /// The keyboard to the terminal (its page got ready after the drawer opened).
    pub(super) fn focus_term(&mut self) {
        let effects = self.focus.focus_term();
        self.pending.extend(effects);
    }

    /// The keyboard to whoever has it by the handover's count, once more: for the window
    /// after something outside the ring had GPUI's focus and gave it up (the close question,
    /// left with "Vazgeç"). A stop of the top bar is focused again; a page is entered where
    /// focus was in it last. Carried out with the next tick.
    pub(super) fn focus_again(&mut self) {
        let effect = match self.focus.owner().clone() {
            Owner::Native(stop) => Effect::FocusNative { stop },
            Owner::Island { island, part } => Effect::FocusIsland {
                island,
                part,
                entry: s1_focus::msg::Entry::Restore,
            },
        };
        report("focus_again", json!({"owner": self.focus.owner_name()}));
        self.pending.push(effect);
    }

    /// The chat island shows another page now.
    pub(super) fn page_changed(&mut self) {
        let effects = self.focus.page_changed(focus::CHAT);
        self.pending.extend(effects);
    }
}

/// GPUI's keystroke as a chord; `None` for a key the chord grammar has no name for.
fn chord_of(keystroke: &Keystroke) -> Option<Chord> {
    let m = keystroke.modifiers;
    Chord::new(
        m.control,
        m.alt,
        m.shift,
        m.platform,
        &keystroke.key.to_lowercase(),
    )
}

impl AppWindow {
    /// The island the handover calls `name`: the shell's, or the chat's while it has a page
    /// (a frozen chat has none).
    fn focus_island(&self, name: &str) -> Option<&Island> {
        match name {
            focus::SHELL => self.shell.as_ref().map(|p| &p.island),
            focus::CHAT => self
                .chat
                .as_ref()
                .and_then(|c| c.page.as_ref())
                .map(|p| &p.island),
            focus::TERM => self
                .term
                .as_ref()
                .filter(|t| t.open)
                .map(|t| &t.page.island),
            // A pane beside the shown chat (F6 to it): its page.
            name => {
                let chat = focus::island_pane(name)?;
                self.beside
                    .iter()
                    .filter_map(Pane::chat)
                    .find(|c| c.chat == chat)
                    .and_then(|c| c.page.as_ref())
                    .map(|p| &p.island)
            }
        }
    }

    /// The split window's panes for the ring ([`focus::PaneStop`]): those drawn, in the
    /// layout's order (the shell page's, which is its reading order); a pane beside only while
    /// its page is ready to take the keyboard. None when the window is not split.
    pub(super) fn pane_stops(&self) -> Vec<focus::PaneStop> {
        let Some(places) = self.places() else {
            return vec![];
        };
        let shown = self.chat.as_ref().map(|c| c.chat.as_str());
        let drawn: Vec<&str> = self
            .chat
            .iter()
            .chain(self.beside.iter().filter_map(Pane::chat))
            .zip(places)
            .filter(|(c, place)| {
                place.is_some()
                    && (Some(c.chat.as_str()) == shown || c.page.as_ref().is_some_and(|p| p.ready))
            })
            .map(|(c, _)| c.chat.as_str())
            .collect();
        self.pane_chats()
            .into_iter()
            .filter(|c| drawn.contains(&c.as_str()))
            .map(|c| {
                if Some(c.as_str()) == shown {
                    focus::PaneStop::Shown(c)
                } else {
                    focus::PaneStop::Beside(c)
                }
            })
            .collect()
    }

    /// Hint mode carried out (from the tick, a modifier, a click or a scroll, the hold's
    /// timer): a hold that started gets its one timer, one that ended loses it; what changed
    /// goes to the top bar (drawn again) and to every page (`key.hints`), with a `hints` event
    /// line.
    pub(super) fn hints_apply(&mut self, cx: &mut Context<Self>) {
        if let Some(n) = self.focus_state.hints.take_start() {
            self.focus_state.hint_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(hints::HOLD).await;
                let _ = this.update(cx, |this, cx| {
                    let change = this.focus_state.hints.fire(n);
                    this.focus_state.hint(change);
                    this.hints_apply(cx);
                });
            }));
        } else if !self.focus_state.hints.holding() && !self.focus_state.hints.on() {
            // Ended before it fired: cancelled. (After it fired the task is over; dropping
            // it then is a no-op.)
            self.focus_state.hint_timer = None;
        }
        let Some(change) = self.focus_state.hint_change.take() else {
            return;
        };
        let on = change == Change::Show;
        report("hints", json!({ "on": on }));
        let said =
            Envelope::event(s1_focus::msg::HINTS, Some(json!({ "on": on }))).to_page_script();
        [focus::SHELL, focus::CHAT]
            .into_iter()
            .filter_map(|n| self.focus_island(n))
            .chain(
                self.beside
                    .iter()
                    .filter_map(|p| p.page().map(|p| &p.island)),
            )
            .for_each(|island| island.post(&said));
        if let Some(t) = self.term.as_ref().filter(|t| t.open) {
            t.page.island.post(&said);
        }
        cx.notify();
    }

    /// keymap.json changed since it was read: its table in force, its chords bound, the pages
    /// told the reserved ones, its notice said (or the last one taken back). From the tick.
    pub(super) fn keys_tick(&mut self, cx: &mut Context<Self>) {
        if !self.focus_state.keys.changed() {
            return;
        }
        let before = self.focus_state.keys.notice.clone();
        let table = self.focus_state.keys.read(true);
        self.focus_state.focus.set_table(table);
        bind_table(&self.focus_state.focus, cx);
        self.post_reserved();
        let now = self.focus_state.keys.notice.clone();
        if now != before {
            self.say_keys_notice(before.as_deref());
            cx.notify();
        }
    }

    /// The pages' reserved chords changed (a sequence waits for its next key, or no longer;
    /// another key table): every page is told them again, the terminal's too while closed.
    pub(super) fn post_reserved(&self) {
        let page = self.focus_state.focus.page_reserved().to_page_script();
        [focus::SHELL, focus::CHAT]
            .into_iter()
            .filter_map(|n| self.focus_island(n))
            .chain(
                self.beside
                    .iter()
                    .filter_map(|p| p.page().map(|p| &p.island)),
            )
            .for_each(|island| island.post(&page));
        if let Some(t) = &self.term {
            t.page
                .island
                .post(&self.focus_state.focus.term_ready().to_page_script());
        }
    }

    /// Every island the window has now: the shell's, the shown chat's, the terminal's and each
    /// pane's beside it.
    #[cfg(all(feature = "automation", target_os = "macos"))]
    pub(crate) fn islands_for_driver(&self) -> Vec<&Island> {
        [focus::SHELL, focus::CHAT, focus::TERM]
            .into_iter()
            .filter_map(|n| self.focus_island(n))
            .chain(
                self.beside
                    .iter()
                    .filter_map(|p| p.page().map(|p| &p.island)),
            )
            .collect()
    }

    /// The island a driver call names with `"island": "shell" | "chat" | "side" | "term"` (the chat
    /// beside the shown one); without a name the one [`AppWindow::island`] gives.
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn island_named(&self, name: Option<&str>) -> Option<&Island> {
        match name {
            // The first pane beside the shown chat; `side:N`, the N-th (from 1).
            Some("side") => self.beside.first()?.page().map(|p| &p.island),
            Some(name) if name.starts_with("side:") => {
                let n: usize = name["side:".len()..].parse().ok()?;
                self.beside
                    .get(n.checked_sub(1)?)?
                    .page()
                    .map(|p| &p.island)
            }
            Some(name) => self.focus_island(name),
            None => self.island(),
        }
    }

    /// Whether the island a driver call names is there but not drawn: the chat while the
    /// shell's page has no room for it (another place of the rail is shown), a pane beside it
    /// that the layout leaves out (the stack's and focus's others). A test's call to it is
    /// answered at once (`drive.rs`); the app's own messages to it go as they always do.
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn island_hidden(&self, name: Option<&str>) -> bool {
        let side = |n: Option<usize>| n.is_some_and(|n| self.side_place(n).is_none());
        match name {
            Some("side") => self.island_named(name).is_some() && side(Some(0)),
            Some(n) if n.starts_with("side:") => {
                self.island_named(name).is_some()
                    && side(
                        n["side:".len()..]
                            .parse::<usize>()
                            .ok()
                            .and_then(|n| n.checked_sub(1)),
                    )
            }
            Some(focus::CHAT) | None => {
                self.focus_island(focus::CHAT).is_some() && matches!(self.slot, Some(None))
            }
            _ => false,
        }
    }

    /// Once per timer tick, after the islands' messages were taken: the first focus, the top
    /// bar's stops, what the handover decided, and a click's focus change.
    pub(super) fn focus_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut effects = std::mem::take(&mut self.focus_state.pending);
        if !std::mem::replace(&mut self.focus_state.started, true) {
            let mut first = self.focus_state.focus.start();
            first.append(&mut effects);
            effects = first;
        }
        // The chat is a stop while its island is drawn: not frozen, and the shell has room.
        let chat = self.slot != Some(None) && self.focus_island(focus::CHAT).is_some();
        effects.extend(self.focus_state.focus.set_chat(chat));
        // "Yeniden dene" is a stop while the window says that a page did not open.
        effects.extend(self.focus_state.focus.set_failed(self.page_failed));
        // "Ajanları durdurup hub'ı yeniden başlat" is a stop while the window says that the hub
        // does not take it as its proven window.
        let unproven = self.unproven();
        effects.extend(self.focus_state.focus.set_unproven(unproven));
        // A click focused a stop: GPUI moved its focus, the handover hears of it here.
        let focused = self
            .focus_state
            .handles
            .iter()
            .find(|(_, handle)| handle.is_focused(window))
            .map(|(stop, _)| stop.clone());
        if focused != self.focus_state.native {
            self.focus_state.native = focused.clone();
            if let Some(stop) = focused {
                effects.extend(self.focus_state.focus.native_focused(&stop));
            }
        }
        self.focus_apply(effects, window, cx);
    }

    /// Windows and Linux: the keyboard went to `island`'s page (none: to a stop): the OS
    /// focus follows it while the window is the active one, else the move is owed
    /// (`OsFocus`). Typed keys go where the OS focus is, so a page the handover gives the
    /// keyboard must have it; a page without it also fires no focus events (its sentinels).
    #[cfg(not(target_os = "macos"))]
    fn os_focus(&mut self, island: Option<&str>, window: &Window) {
        let to = self.focus_state.os.keyboard_to(island, os_active(window));
        self.os_move(to);
    }

    /// Windows and Linux: the window became the active one; the OS focus the keyboard's owner
    /// was owed meanwhile is moved now. Only if it has the OS focus indeed ([`os_active`]):
    /// GPUI says "active" on Linux also when the X focus only follows the pointer over it.
    #[cfg(not(target_os = "macos"))]
    pub(super) fn os_focus_owed(&mut self, window: &Window) {
        if !os_active(window) {
            return;
        }
        let owner = match self.focus_state.focus.owner() {
            Owner::Island { island, .. } => Some(island.clone()),
            Owner::Native(_) => None,
        };
        let to = self.focus_state.os.activated(owner.as_deref());
        self.os_move(to);
    }

    #[cfg(not(target_os = "macos"))]
    fn os_move(&self, to: Option<fa_island_host::os_focus::Move>) {
        use fa_island_host::os_focus::Move;
        match to {
            Some(Move::Island(name)) => {
                if let Some(view) = self.focus_island(&name) {
                    view.focus();
                    report("os_focus", json!({"to": name}));
                }
            }
            // Every island's child window has the same parent: any of them gives the GPUI
            // window the keyboard back.
            Some(Move::Window) => {
                if let Some(view) = self.focus_island(focus::SHELL) {
                    let took = view.unfocus();
                    report("os_focus", json!({"to": "window", "took": took}));
                }
            }
            None => {}
        }
    }

    fn focus_apply(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<Self>) {
        let mut actions = Vec::new();
        for effect in effects {
            match effect {
                Effect::FocusNative { stop } => {
                    #[cfg(not(target_os = "macos"))]
                    self.os_focus(None, window);
                    let handle = self.focus_state.handle(&stop, cx);
                    window.focus(&handle, cx);
                    self.say_stop(&stop);
                    self.focus_state.native = Some(stop);
                }
                Effect::FocusIsland {
                    island,
                    part,
                    entry,
                } => {
                    if let Some(view) = self.focus_island(&island) {
                        // The web view becomes first responder; then the page is told where.
                        focus_view(view, &self.focus_state.root, window, cx);
                        view.post(&Focus::enter(entry, part.as_deref()).to_page_script());
                        #[cfg(not(target_os = "macos"))]
                        self.os_focus(Some(&island), window);
                    }
                    self.focus_state.native = None;
                    // A pane beside the shown chat (F6): the shell page shows its chat, the
                    // panes staying where they are (as ⌥⌘→ does); its page has the keyboard
                    // already, and is the chat island's once the chat is shown.
                    if let Some(chat) = focus::island_pane(&island) {
                        report(
                            "pane_focus",
                            json!({"ms": super::ms(self.started), "chat": chat, "by": "region"}),
                        );
                        let _ = self
                            .to_shell
                            .send(fa_shell_live::ShellIn::Show(chat.to_string()));
                    }
                }
                // A click in the island. On macOS GPUI focused the island view's handle
                // itself. A child window's island (Windows, Linux) took the keyboard without
                // GPUI knowing: its focus is taken off the stop here, to the window's root, as
                // in `focus_view`.
                Effect::BlurNative => {
                    self.focus_state.native = None;
                    #[cfg(not(target_os = "macos"))]
                    {
                        window.focus(&self.focus_state.root, cx);
                        report("focus_host", json!({"call": "root"}));
                    }
                    #[cfg(not(target_os = "macos"))]
                    self.focus_state.os.clicked_in_island();
                }
                Effect::Sequel { waiting } => {
                    report("sequel", json!({ "waiting": waiting }));
                    self.post_reserved();
                }
                Effect::Run {
                    action,
                    args,
                    chord,
                    source,
                } => {
                    report(
                        "action",
                        json!({"id": action, "args": args, "chord": chord, "source": source}),
                    );
                    actions.push((action, args));
                }
            }
        }
        for (action, args) in actions {
            self.focus_run(&action, args.as_ref(), window);
        }
        let owner = self.focus_state.focus.owner().clone();
        if self.focus_state.reported.as_ref() != Some(&owner) {
            report(
                "focus",
                json!({"owner": self.focus_state.focus.owner_name()}),
            );
            self.focus_state.reported = Some(owner);
            cx.notify();
        }
    }

    /// A stop of the top bar that took the keyboard is said to a screen reader, as a reader
    /// says a button: its name, then what it is. The window's own elements are in no
    /// accessibility tree, so nothing reads them; macOS is asked to announce the line
    /// (`mac::announce`), and on Linux and Windows nothing says it yet. Not the window's first
    /// focus, as it opens: a reader says the window's title itself then.
    fn say_stop(&mut self, stop: &str) {
        if !std::mem::replace(&mut self.focus_state.entered, true) {
            return;
        }
        let say = faustian_app::lang::say;
        let button = say("düğme", "button");
        let text = if stop == focus::TITLE {
            "Faustian".to_string()
        } else if stop == focus::RETRY {
            format!("{}, {button}", say("Yeniden dene", "Try again"))
        } else if stop == focus::RESTART {
            format!("{}, {button}", super::restart_button())
        } else {
            return;
        };
        #[cfg(target_os = "macos")]
        let by = if crate::mac::announce::say(&text) {
            "system"
        } else {
            "nothing"
        };
        #[cfg(not(target_os = "macos"))]
        let by = "nothing";
        report("stop_said", json!({"stop": stop, "text": text, "by": by}));
    }

    /// A line of the window's own said to a screen reader (see [`AppWindow::say_stop`]): the
    /// close question as it opens, and each of its buttons as it takes the keyboard. A
    /// `said` event has the line and who said it.
    pub(super) fn say_line(&self, what: &str, text: &str) {
        #[cfg(target_os = "macos")]
        let by = if crate::mac::announce::say(text) {
            "system"
        } else {
            "nothing"
        };
        #[cfg(not(target_os = "macos"))]
        let by = "nothing";
        report("said", json!({"what": what, "text": text, "by": by}));
    }

    /// Runs an action of the key table that came from a menu item, not from a key: the same
    /// `action` event line as a key's (source "menu", no chord), then what the app does for it.
    pub(crate) fn focus_menu_action(
        &mut self,
        action: &str,
        args: Option<&Value>,
        window: &mut Window,
    ) {
        self.focus_action_from(action, args, "menu", window);
    }

    /// [`Self::focus_menu_action`] for an action from elsewhere than a key: `source` says where
    /// ("menu", or "shell" for the shell page's own ask, as v2's command bar).
    pub(super) fn focus_action_from(
        &mut self,
        action: &str,
        args: Option<&Value>,
        source: &str,
        window: &mut Window,
    ) {
        report(
            "action",
            json!({"id": action, "args": args, "chord": Value::Null, "source": source}),
        );
        self.focus_run(action, args, window);
    }

    /// Runs an action of the key table, if the app has something for it today.
    pub(super) fn focus_run(&mut self, action: &str, args: Option<&Value>, _window: &mut Window) {
        match focus::app_action(action, args) {
            Some(AppAction::StopTurn) => {
                self.focus_stop_turn();
            }
            // After the close question when an agent is at work (with the next tick:
            // `AppWindow::request_close` wants the window's context).
            Some(AppAction::CloseWindow) => self.close_wanted = true,
            // Split, the shown chat's pane goes; else the window closes as ⌘Q does.
            Some(AppAction::ClosePane) => {
                if !self.close_pane() {
                    self.close_wanted = true;
                }
            }
            // The chat shown before beside the one shown now, or no longer (with the next
            // tick: opening an island wants the window's context).
            // In the terminal it splits the terminal (its page asks for the second one).
            Some(AppAction::Split) => {
                if self.focus_state.focus.term_owns()
                    && let Some(t) = &self.term
                {
                    let split = Envelope::event("term.split", Some(json!({})));
                    t.page.island.post(&split.to_page_script());
                } else {
                    self.split_wanted = true;
                }
            }
            // The terminal drawer opens or closes (with the next tick: making its island
            // wants the window's context).
            Some(AppAction::ToggleDrawer) => self.drawer_wanted = true,
            // With the window split, the next pane's (or the one before's) chat is shown where
            // it is: the keyboard and the orange edge go to it, the panes stay.
            // In a split terminal, its other side gets the keyboard instead.
            Some(AppAction::OtherPane { back }) => {
                if self.focus_state.focus.term_owns()
                    && let Some(t) = self.term.as_ref().filter(|t| t.split)
                {
                    let other = Envelope::event("term.other", Some(json!({})));
                    t.page.island.post(&other.to_page_script());
                } else {
                    self.focus_pane(back);
                }
            }
            // The panes' layout: a grid, a stack, one in focus.
            Some(AppAction::Layout(layout)) => self.set_layout(layout),
            // Carried out with the next tick, like what a page asks for.
            Some(AppAction::FocusComposer) => {
                let effects = self.focus_state.focus.focus_composer();
                self.focus_state.pending.extend(effects);
            }
            // As the shell page's "+ Yeni ajan" does; the dialog opens in that page, so the
            // keyboard goes there (carried out with the next tick, after the dialog's data).
            Some(AppAction::NewAgent) => self.focus_new_agent(),
            // A chat with the defaults on the first account; its composer gets the keyboard
            // once its page is ready. With no account yet,
            // the dialog, which says what is missing.
            Some(AppAction::NewChat) => match self.accounts.first().map(|a| a.id.clone()) {
                Some(account) => self.ask_start_chat(account),
                None => self.focus_new_agent(),
            },
            // The list's order is the page's: it picks the row, and asks for the chat as a
            // click on it would.
            Some(AppAction::GotoChat(n)) => {
                if let Some(shell) = self.shell.as_ref().filter(|p| p.ready) {
                    shell.island.post(&focus::goto_msg(n).to_page_script());
                }
            }
            // The box is in the shell page's list column: the page puts focus in it, and the
            // keyboard goes to that column, where focus was last (the box, by then).
            // The shell pane is asked for the settings page; the keyboard goes to the shell.
            Some(AppAction::Settings) => self.focus_settings(),
            // In the terminal: its error band's "Hatayı ajana ver", when it shows one.
            Some(AppAction::GiveToAgent) => {
                if self.focus_state.focus.term_owns()
                    && let Some(t) = &self.term
                {
                    t.page
                        .island
                        .post(&Envelope::event(term::GIVE, Some(json!({}))).to_page_script());
                }
            }
            // Bekleyenler: the shell pane is asked for it; the keyboard goes to the shell
            // page's column beside the list, where the page puts it on the queue.
            Some(AppAction::Pending) => {
                report("pending_asked", json!({}));
                let _ = self
                    .to_shell
                    .send(fa_shell_live::ShellIn::App(focus::pending_msg()));
                let effects = self.focus_state.focus.focus_pending();
                self.focus_state.pending.extend(effects);
            }
            Some(AppAction::Search) => {
                if let Some(shell) = self.shell.as_ref().filter(|p| p.ready) {
                    shell.island.post(&focus::search_msg().to_page_script());
                    let effects = self.focus_state.focus.focus_list();
                    self.focus_state.pending.extend(effects);
                }
            }
            None => {}
        }
    }

    /// The shell's new agent dialog, as its "+ Yeni ajan" opens it; the dialog opens in that
    /// page, so the keyboard goes there (carried out with the next tick, after its data).
    fn focus_new_agent(&mut self) {
        let ask = Envelope::event("shell.newChat", Some(json!({})));
        let _ = self.to_shell.send(fa_shell_live::ShellIn::App(ask));
        let effects = self.focus_state.focus.focus_shell();
        self.focus_state.pending.extend(effects);
    }

    /// The shell pane's settings page (⌘,, Faustian > "Ayarlar…", the top bar's gear): asked
    /// for by its route; the keyboard goes to the shell pane with the next tick.
    fn focus_settings(&mut self) {
        report("settings_asked", json!({}));
        let _ = self
            .to_shell
            .send(fa_shell_live::ShellIn::App(focus::settings_msg()));
        let effects = self.focus_state.focus.focus_shell();
        self.focus_state.pending.extend(effects);
    }

    /// The gear clicked: the settings page, carried out at once.
    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_settings();
        let effects = std::mem::take(&mut self.focus_state.pending);
        self.focus_apply(effects, window, cx);
    }

    /// Stops the open chat's turn if one is running (as v2's Escape in the composer does:
    /// `chat.cancel` to the pane, the hub's `chat.stop`). True if it asked.
    fn focus_stop_turn(&mut self) -> bool {
        let Some(c) = self
            .chat
            .as_ref()
            .filter(|c| matches!(c.seen.state.as_str(), "running" | "permission"))
        else {
            return false;
        };
        let _ = c
            .to_pane
            .send(PageIn::App(Envelope::event("chat.cancel", Some(json!({})))));
        report("turn_stop", json!({"chat": c.chat}));
        true
    }

    /// A key GPUI dispatched in the window: Tab, Shift+Tab, the key table's chords, Enter or
    /// Space on an account button, on the gear, on "Yeniden dene" or on "Ajanları durdurup hub'ı
    /// yeniden başlat", and Escape at a native stop (it stops a running turn, as
    /// it does in the chat's composer).
    pub(super) fn focus_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chord) = chord_of(&event.keystroke) else {
            return;
        };
        // A key was pressed: the command key was held for a chord, not for the hints.
        self.focus_state.hints_end();
        self.hints_apply(cx);
        self.focus_state.keyed = true;
        if matches!(self.focus_state.focus.owner(), Owner::Native(stop) if stop == focus::RETRY)
            && matches!(chord.to_string().as_str(), "enter" | "space")
        {
            cx.stop_propagation();
            return self.retry_page(window, cx);
        }
        if matches!(self.focus_state.focus.owner(), Owner::Native(stop) if stop == focus::RESTART)
            && matches!(chord.to_string().as_str(), "enter" | "space")
        {
            cx.stop_propagation();
            return self.ask_restart(cx);
        }
        if matches!(self.focus_state.focus.owner(), Owner::Native(stop) if stop == focus::GEAR)
            && matches!(chord.to_string().as_str(), "enter" | "space")
        {
            cx.stop_propagation();
            return self.open_settings(window, cx);
        }
        if matches!(self.focus_state.focus.owner(), Owner::Native(_))
            && chord.to_string() == "escape"
            && self.focus_stop_turn()
        {
            return cx.stop_propagation();
        }
        let effects = self.focus_state.focus.key(&chord);
        if !effects.is_empty() {
            cx.stop_propagation();
        }
        self.focus_apply(effects, window, cx);
    }
}

/// Whether the window is the active one, for the OS focus's moves. On Linux GPUI's own
/// "active" is not it, either way: it goes off while an island's X window has the input focus
/// (X says the focus went out of the GPUI window, into a window inside it), and on when the
/// focus only follows the pointer over the window (no window manager, as on the X server the
/// CI's window tests share: a move made then takes the focus from the others). The X input
/// focus itself is read: set on the window or on a window inside it.
#[cfg(not(target_os = "macos"))]
fn os_active(window: &Window) -> bool {
    #[cfg(target_os = "linux")]
    {
        fa_island_host::linux::focus_in(window)
    }
    #[cfg(not(target_os = "linux"))]
    {
        window.is_window_active()
    }
}
