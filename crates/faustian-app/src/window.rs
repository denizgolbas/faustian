//! The Faustian window: the native top bar and, under it, the shell island (v2's shell, its
//! agents area: the chat list and the new agent dialog; `fa_shell_live::run` on the hub thread
//! drives its `fa_shell_pane::ShellPane`) with the chat island laid over the agents area's
//! middle column (v2's chat page; `fa_chat_live::run` drives its `fa_chat_pane::ChatPane`). The
//! window only carries out what the panes cannot: islands, their places, the top bar.
//! A timer takes what the islands and the hub thread said (AppKit and the hub deliver between
//! frames).

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use fa_chat_live::PageIn;
use fa_island_proto::IslandBridge;
use fa_islands::limits::FREEZE_GRACE;
use fa_shell_live::{ShellIn, ToWindow};
use fa_shell_pane::{App as PaneApp, Slot, Start};
use faustian_app::hub::{self, FromHub, HubThread, ToHub};
use faustian_app::panes;
use faustian_app::place;
use faustian_app::seen::Seen;
use faustian_app::{Args, TOP_BAR_HEIGHT, chat, event_line, lang, shell, term};
use faustian_hub_client::Account;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    Styled, Window, div, prelude::FluentBuilder as _, px, rgb,
};
use s1_bridge::{envelope::Envelope, origin::Platform, session::Inbound};
use serde_json::json;
use tokio::sync::mpsc as tmpsc;

use crate::drive;
use fa_island_host::{FileDrops, Inbox, Incoming, Island, Spec};

mod focus_glue;
pub(crate) mod icons;
pub(crate) mod menus;
mod sleep;

/// The top bar's colours, the design's title bar (`design/ui.css` `.titlebar`, `.crumb`,
/// `.btn`): `--bg-0` with a `--line-1` under it, the crumb `--tx-2` and `--tx-3`, a button
/// `--bg-3` with a `--line-2` edge.
fn tok(c: faustian_tokens::Rgba) -> gpui::Rgba {
    gpui::rgba(c.to_rgba_u32())
}
const T: &faustian_tokens::Palette = &faustian_tokens::DARK;
/// The window's ground, behind the top bar and the islands: the design's `--bg-0` (its
/// `body`, its title bar and rail).
fn window_bg() -> gpui::Rgba {
    tok(T.bg_0)
}
/// An island's ground until its page draws, and around it: the design's `--bg-1`, a page's
/// own ground.
fn island_bg() -> gpui::Rgba {
    tok(T.bg_1)
}
/// A line that says something failed, under the top bar: the design's `.tag.err`, `--err` on
/// `--err-soft` (over the window's ground, so that the line is opaque).
fn failure_bg() -> gpui::Rgba {
    tok(faustian_tokens::over(T.err_soft, T.bg_0))
}
fn failure_text() -> gpui::Rgba {
    tok(T.err)
}
/// On macOS the top bar is the title bar ([`crate::mac`] hides the system's): the window's
/// buttons sit at its left, in this much room.
const TRAFFIC_LIGHTS: f32 = 78.0;
/// The window's tick while it is active, or something is under way ([`AppWindow::ticks_often`]),
/// or for [`LINGER`] after something came ([`faustian_app::wake`]).
const TICK: Duration = Duration::from_millis(16);
/// The tick otherwise on macOS ([`tick_wait`]; the window in the background or hidden, nothing
/// under way): what comes for the window wakes it at once, so this only paces what nothing
/// tells it of (the host's page restarts, a moved window's place).
const IDLE_TICK: Duration = Duration::from_secs(1);
/// How long the tick stays at [`TICK`] after a wake: an answer is often followed by more.
const LINGER: Duration = Duration::from_millis(500);

/// Whether what comes wakes the tick ([`faustian_app::wake`]): on macOS only. On Windows and
/// Linux the tick is a plain [`TICK`], as before wakes came: there the pages were seen not to
/// keep up with a woken tick (Windows' drive tests timed out on page answers with wakes, and
/// passed without them).
const WAKES: bool = cfg!(target_os = "macos");

/// The tick's wait now: [`TICK`] while the window ticks often or for [`LINGER`] after a wake,
/// else [`IDLE_TICK`], on macOS. On Windows and Linux it stays at [`TICK`] ([`WAKES`]).
fn tick_wait(often: bool, lingering: bool) -> Duration {
    if often || lingering || !cfg!(target_os = "macos") {
        TICK
    } else {
        IDLE_TICK
    }
}
/// The colour of the focus ring on a native stop.
const FOCUS_RING: u32 = 0xffd60a;

/// An island and the bridge session of its page.
struct Page {
    /// `shell` or `chat`, as the events name it.
    kind: &'static str,
    island: Island,
    inbox: Inbox,
    bridge: IslandBridge,
    ready: bool,
    /// Files dropped on the island, which the host took (macOS and Linux; on Windows the page
    /// reads a drop itself): the window hands their paths to the island's pane.
    drops: FileDrops,
    /// How often the host loaded the page again, as last said (`island_restarted`).
    restarts: u32,
    /// The host gave the page up and the window has seen it.
    gave_up: bool,
    /// The window made this island in place of one the host had given up
    /// ([`AppWindow::remake_page`]): if it is given up too, the window says so.
    remade: bool,
}

/// What the close question's two ways of leaving do, under its line.
fn leave_more() -> &'static str {
    lang::say(
        "Arka planda bitsin: pencere kapanır, ajanlar işlerini bitirince her şey kendiliğinden kapanır. Durdur ve çık: işler yarıda kalır, hemen kapanır.",
        "Let them finish: the window closes, and everything ends by itself once the agents are done. Stop and quit: their work stops and everything ends now.",
    )
}

/// A button of the close question as a screen reader is told of it: its name, then what it is.
fn leave_button(answer: Leave) -> String {
    said_button(answer.label())
}

/// A button as a screen reader is told of it: its name, then what it is.
fn said_button(label: &str) -> String {
    format!("{label}, {}", lang::say("düğme", "button"))
}

/// A band under the top bar as the close question's (the design's banner: `--bg-2` with a
/// `--line-2` under it): its line, what that means under it, then the buttons the caller adds.
/// The words give way (they wrap), not the buttons: in a narrow window they stay in it.
fn band(line: gpui::Div, more: &'static str) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_4()
        .px_4()
        .py_3()
        .bg(tok(T.bg_2))
        .border_b_1()
        .border_color(tok(T.line_2))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(line.text_sm().font_weight(FontWeight::SEMIBOLD))
                .child(div().text_xs().text_color(tok(T.tx_2)).child(more)),
        )
}

/// A band's button: the main one in `--ember` (`--ember-on` text), the others `--bg-4`.
fn band_button(b: gpui::Div, bg: gpui::Rgba, text: gpui::Rgba, first: bool) -> gpui::Div {
    b.flex_none()
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(bg)
        .focus(|style| style.border_color(rgb(FOCUS_RING)))
        .bg(bg)
        .text_color(text)
        .text_sm()
        .when(first, |b| b.font_weight(FontWeight::SEMIBOLD))
        .cursor_pointer()
}

/// What the window says under the top bar of a page the host gave up (`shell` or `chat`).
fn page_failure_text(kind: &str) -> &'static str {
    if kind == "shell" {
        lang::say(
            "Faustian'ın sayfası açılamadı: bir kez yeniden denendi, yine başlamadı.",
            "Faustian's page did not open: it was tried once more and still did not start.",
        )
    } else {
        lang::say(
            "Sohbetin sayfası açılamadı: bir kez yeniden denendi, yine başlamadı.",
            "The chat's page did not open: it was tried once more and still did not start.",
        )
    }
}

/// TEST ONLY: `FAUSTIAN_TEST_SHELL_READY_MS=<ms>` holds the shell page's `ready` until that long
/// after a chat's page was first ready, as a loaded machine's shell page paints late (Linux CI,
/// 6zvy9c: its first paint took 13 s, its `ready` came long after the chat's page was ready, or
/// not before the test gave up): the shell pane gives the page no state before it.
#[cfg(feature = "automation")]
fn shell_ready_late_for_test(
    chat_ready_at: Option<Instant>,
    said: &mut Vec<Inbound>,
    held: &mut Vec<Inbound>,
) {
    let Some(ms) = std::env::var("FAUSTIAN_TEST_SHELL_READY_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    else {
        return;
    };
    if chat_ready_at.is_none_or(|at| at.elapsed() < Duration::from_millis(ms)) {
        let (ready, rest): (Vec<_>, Vec<_>) = std::mem::take(said)
            .into_iter()
            .partition(|i| matches!(i, Inbound::Ready(_)));
        held.extend(ready);
        *said = rest;
    } else if !held.is_empty() {
        let mut now = std::mem::take(held);
        now.append(said);
        *said = now;
    }
}

/// TEST ONLY: `FAUSTIAN_TEST_ISLAND_NEVER=shell|chat` makes the first two islands of that
/// kind ones whose page never starts: the one the window opens and the one it makes in its
/// place when the host gave that up, so the window says the page did not open; the next one,
/// the user's "Yeniden dene", starts as any other. `shell:once|chat:once` is the first island
/// alone: the one the window makes in its place starts. macOS and Windows: the host watches
/// there (on Windows the island's build holds its island thread, as a WebView2 controller that
/// never comes does).
#[cfg(all(feature = "automation", any(target_os = "macos", windows)))]
fn never_start_for_test(kind: &str) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static MADE: AtomicU32 = AtomicU32::new(0);
    let Ok(never) = std::env::var("FAUSTIAN_TEST_ISLAND_NEVER") else {
        return;
    };
    let (of, islands) = match never.split_once(':') {
        Some((of, "once")) => (of, 1),
        _ => (never.as_str(), 2),
    };
    if of == kind && MADE.fetch_add(1, Ordering::Relaxed) < islands {
        #[cfg(target_os = "macos")]
        fa_island_host::mac::never_start_for_test();
        #[cfg(windows)]
        fa_island_host::win::stall_for_test();
    }
}

/// How much larger than their CSS the pages are drawn (the text size: `ui.fontSize` over
/// 13), as bits of an `f64`: 1.0 until it is set. App-wide, as the limit is.
static ZOOM: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0x3FF0_0000_0000_0000);

/// The pages' zoom now ([`AppWindow::set_zoom`]).
pub(crate) fn zoom() -> f64 {
    f64::from_bits(ZOOM.load(std::sync::atomic::Ordering::Relaxed))
}

/// `r`, in a page's CSS px, in the window's logical px ([`AppWindow::slot`]).
fn zoomed(r: Slot) -> Slot {
    let z = zoom();
    Slot {
        x: r.x * z,
        y: r.y * z,
        w: r.w * z,
        h: r.h * z,
    }
}

impl Page {
    fn open(
        kind: &'static str,
        spec: Spec,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> anyhow::Result<Page> {
        let inbox: Inbox = Rc::default();
        let drops = FileDrops::default();
        #[cfg(all(feature = "automation", any(target_os = "macos", windows)))]
        never_start_for_test(kind);
        let island = Island::create(spec.with_file_drops(&drops), inbox.clone(), window, cx)?;
        island.view.set_background(island_bg(), cx);
        // Each island is drawn at the pages' zoom from its start (the web view's own zoom: the
        // page lays out in a viewport that much smaller, its vh and vw too).
        let z = zoom();
        if z != 1.0 {
            island.set_zoom(z);
        }
        let bridge = IslandBridge::new(kind, Platform::current(), drive::active())
            .ok_or_else(|| anyhow::anyhow!("the schema has no island kind {kind}"))?;
        Ok(Page {
            kind,
            island,
            inbox,
            bridge,
            ready: false,
            drops,
            restarts: 0,
            gave_up: false,
            remade: false,
        })
    }

    /// What the host did with the page since the last tick: each time it loaded the page
    /// again (its web content process had ended) is reported (`island_restarted`); true once,
    /// when it gave up a page that did not start: the window makes the island anew, or says so.
    fn watch(&mut self, started: Instant) -> bool {
        let n = self.island.restarts();
        if n != self.restarts {
            self.restarts = n;
            report(
                "island_restarted",
                json!({"ms": ms(started), "island": self.kind, "n": n}),
            );
        }
        if self.gave_up || !self.island.gave_up() {
            return false;
        }
        self.gave_up = true;
        true
    }

    /// The paths of the files dropped on the island since the last tick, one drop at a time.
    fn dropped(&self) -> Vec<Vec<String>> {
        self.drops
            .take()
            .into_iter()
            .map(|d| d.paths.iter().map(|p| p.display().to_string()).collect())
            .collect()
    }

    /// What the page said since the last tick, through its bridge (replies are posted here).
    fn take(&mut self) -> Vec<Inbound> {
        let incoming = std::mem::take(&mut *self.inbox.borrow_mut());
        let mut out = Vec::new();
        for item in incoming {
            match item {
                Incoming::Message { at, from, raw } => {
                    let got = self.bridge.receive(&from, &raw, at);
                    if let Some(reply) = &got.reply {
                        self.island.post(&reply.to_page_script());
                    }
                    if matches!(got.inbound, Inbound::Ready(_)) {
                        self.ready = true;
                    }
                    out.push(got.inbound);
                }
                Incoming::NavigationDenied(url) => report("navigation_denied", json!({"url": url})),
                Incoming::NewWindowDenied(url) => report("new_window_denied", json!({"url": url})),
            }
        }
        out
    }
}

/// The chat island and the channels to its pane on the hub thread.
struct ChatIsland {
    /// None while the island is frozen (its web view gone, the pane still following the chat).
    page: Option<Page>,
    /// What the page saved when it was frozen (`sys.stateSave`: its draft), for the next
    /// page's `sys.init.state`. While it freezes, what it saved last before (it saves its draft
    /// as it changes): kept when it does not answer within [`FREEZE_GRACE`].
    saved: Option<serde_json::Value>,
    /// `sys.visibility {freezing}` went out then; the web view goes once the page saved or
    /// [`FREEZE_GRACE`] passed.
    freezing: Option<Instant>,
    /// On its way to sleep since then (its picture asked; [`sleep`]); none while live.
    asleep_at: Option<Instant>,
    chat: String,
    /// What the island said, to the pane (closing it ends the pane).
    to_pane: tmpsc::UnboundedSender<PageIn>,
    /// The pane's envelopes, to post to the island.
    posts: tmpsc::UnboundedReceiver<Envelope>,
    /// What the page was sent.
    seen: Seen,
}

/// What a pane beside the shown chat holds: a chat now; a terminal later (fpbz85's, in an
/// island too).
enum Pane {
    Chat(ChatIsland),
}

impl Pane {
    /// The chat it holds.
    fn chat(&self) -> Option<&ChatIsland> {
        match self {
            Pane::Chat(c) => Some(c),
        }
    }

    /// Its page, while it has one (a frozen chat has none).
    fn page(&self) -> Option<&Page> {
        match self {
            Pane::Chat(c) => c.page.as_ref(),
        }
    }
}

/// The terminal drawer (⌃`, `drawer.toggle`; fpbz85): its island, drawn under the island area
/// while it is open, and the channels to its pane on the hub thread ([`term::run`]). Closed, it
/// is not drawn but stays: the terminal goes on in the hub, and the next ⌃` shows it as it is.
struct TermIsland {
    page: Page,
    open: bool,
    /// It shows two terminals side by side (the pane's last `term.layout`): ⌥⌘→ / ⌥⌘← go
    /// between them while it has the keyboard.
    split: bool,
    /// Maximised (⇧Esc, `term.max`): the drawer fills the island area, the pages above it are
    /// not drawn. Only while it is open and has the keyboard; pressed again, its height again.
    max: bool,
    /// What the island said, to the pane (closing it ends the pane).
    to_pane: tmpsc::UnboundedSender<term::PageIn>,
    /// The pane's envelopes, to post to the island.
    posts: tmpsc::UnboundedReceiver<Envelope>,
}

/// What tells a page it was resized ([`AppWindow::nudge_islands`]): the event its engine would
/// give it.
const RESIZED_JS: &str = "dispatchEvent(new Event('resize'))";

/// The terminal drawer's height (logical px; the design's drawer under the editor).
const DRAWER_H: f32 = 280.0;

/// Split, between the panes and the island area's right edge (the shell page's own margin).
const PANE_EDGE: f64 = 10.0;

/// Files by their path, each looked at ([`fa_chat_pane::attach::found`]).
fn found_files(paths: Vec<String>) -> Vec<(String, fa_chat_pane::attach::Found)> {
    paths
        .into_iter()
        .map(|p| {
            let found = fa_chat_pane::attach::found(&p);
            (p, found)
        })
        .collect()
}

impl ChatIsland {
    /// A freezing page that saved (or ran out of [`FREEZE_GRACE`]): its web view goes, what it
    /// saved is kept, the pane is told the page is gone. One that did not answer in time (a
    /// busy machine) keeps what it saved last before, which is its draft as it was typed.
    fn freeze_step(&mut self, started: Instant) {
        let (Some(at), Some(page)) = (self.freezing, &self.page) else {
            return;
        };
        let fresh = page.bridge.state().cloned();
        if fresh.is_none() && at.elapsed() < FREEZE_GRACE {
            return;
        }
        let answered = fresh.is_some();
        let saved = fresh.or_else(|| self.saved.take());
        report(
            "chat_frozen",
            json!({"ms": ms(started), "chat": self.chat, "saved": saved.is_some(),
                "answered": answered, "wait_ms": at.elapsed().as_millis() as u64}),
        );
        self.saved = saved;
        self.page = None;
        self.freezing = None;
        let _ = self.to_pane.send(PageIn::Gone);
    }
}

impl Drop for ChatIsland {
    /// The island goes (another chat shown in its place, by a click or by ⌘1…⌘9; its pane
    /// closed): what its page saved last goes to the pane, which keeps it on disk for the
    /// chat's next page. The page sends its box there 1 s after the last key, or when the box
    /// loses focus; a key the window takes leaves the focus where it was, and the web view went
    /// before that second. It saves the box at once as it changes (`sys.stateSave`), so that
    /// copy is the box as it was. An empty one is not sent: the page sends an emptied box at
    /// once itself, and saves none for one too long to keep there, which only the disk has.
    fn drop(&mut self) {
        let state = self
            .page
            .as_ref()
            .and_then(|p| p.bridge.state())
            .or(self.saved.as_ref());
        if let Some(text) = state
            .and_then(|s| s["draft"].as_str())
            .filter(|t| !t.is_empty())
        {
            let _ = self.to_pane.send(PageIn::App(Envelope::event(
                "chat.draft",
                Some(json!({ "text": text })),
            )));
        }
    }
}

pub struct AppWindow {
    started: Instant,
    smoke: bool,
    shell: Option<Page>,
    chat: Option<ChatIsland>,
    status: String,
    /// The shown chat's project and branch, as the hub thread read them when it was shown
    /// ([`ToHub::Shown`]): the top bar's crumb ([`faustian_app::crumb`]).
    shown: Option<faustian_app::crumb::Shown>,
    hub: HubThread,
    hub_state: Option<FromHub>,
    /// What the shell page was last told of the hub ([`hub::hub_status`]): the rail draws it.
    hub_said: Option<serde_json::Value>,
    accounts: Vec<Account>,
    /// `--smoke-chat` / `--smoke-reopen`: the text to send, whether it was, and the page's drawn
    /// text as last read.
    smoke_chat: Option<SmokeChat>,
    /// [`AppWindow::closing`] ran.
    closed: bool,
    /// Where the window is (as of the last tick), kept when it closes or the app quits; none for
    /// a hidden window (a smoke run's place is no one's) unless the test driver runs it.
    place: Option<place::Place>,
    keeps_place: bool,
    /// Keyboard focus between the top bar and the island (`focus_glue`).
    focus_state: focus_glue::FocusState,
    /// `--smoke-shell`.
    smoke_shell: Option<SmokeShell>,
    /// To the shell pane (`ToHub::Shell`): the shell island's messages, the app's asks.
    to_shell: tmpsc::UnboundedSender<ShellIn>,
    /// From the shell pane: what to post to the shell island, what only the window can do.
    from_shell: tmpsc::UnboundedReceiver<ToWindow>,
    /// Where the shell page has room for the chat (its agents area's middle column), as it last
    /// said, in its CSS px: `None` before it said anything (the chat then takes the whole
    /// island area), `Some(None)` when no chat goes there now. Read through
    /// [`AppWindow::slot`], in the window's px.
    slot: Option<Option<Slot>>,
    /// The panes beside the shown chat when the window is split (⌘\, `pane.split`), in their
    /// order after it: each its own island and pane ([`AppWindow::places`]). The shown chat
    /// and these are at most `ui.maxPanes` ([`AppWindow::split`]); more only when the limit
    /// was lowered after they opened, or the panes kept from the last run are more.
    beside: Vec<Pane>,
    /// How the panes are laid out (⌥⌘1 / ⌥⌘2 / ⌥⌘3, `layout.set`).
    layout: panes::Layout,
    /// The panes' chats in the order they are laid out, left to right and top to bottom: the
    /// shown one (focused) anywhere among them. Showing another pane's chat moves the focus,
    /// not the panes ([`AppWindow::pane_chats`]).
    order: Vec<String>,
    /// The chat shown before the one shown now: the one ⌘\ puts beside it.
    before: Option<String>,
    /// Which panes are live and which asleep (`ui.liveIslands`, [`sleep`]).
    sleep: sleep::Sleep,
    /// The chats in panes as the shell pane was last told (`ShellIn::Panes`), the shown one,
    /// and the layout ([`AppWindow::tell_panes`]).
    panes_told: (Vec<String>, Option<String>, panes::Layout),
    /// The panes (in the layout's order), their layout and the focused one as last kept on disk
    /// ([`AppWindow::keep_panes`]).
    kept_told: (Vec<String>, panes::Layout, Option<String>),
    /// Where the shell page laid the panes out (`PaneApp::Slots`), in their order, in its CSS
    /// px: none for one it does not show (the stack's strips, focus's others); none until it
    /// said, or with one chat. Read through [`AppWindow::slots`], in the window's px.
    slots: Option<Vec<Option<Slot>>>,
    /// The island area's width as last drawn (logical px): split, the panes reach its right
    /// edge ([`AppWindow::halves`]).
    area_w: Option<f64>,
    /// Where the islands were last drawn (the window's size, the chat's slot, the panes'), and
    /// whether they moved since the last tick ([`AppWindow::nudge_islands`]).
    drawn_at: String,
    moved: bool,
    /// The file picker last opened was for the shell's new agent dialog ("+ Dosya ya da görsel
    /// ekle"), not the chat page's "+": what it gives goes there ([`AppWindow::files_picked`]).
    pick_for_shell: bool,
    /// The file picker last opened was for this chat beside the shown one.
    pick_for: Option<String>,
    /// The island whose page the host gave up twice, as the window opened it and as the
    /// window made it anew (`shell` or `chat`): the window says so under the top bar, with
    /// "Yeniden dene" ([`AppWindow::retry_page`]).
    page_failed: Option<&'static str>,
    /// How often the window made an island anew because the host had given its page up
    /// ([`AppWindow::remake_page`]): the shell's, a chat's.
    remade: [u32; 2],
    /// The close question, while it is asked ([`faustian_app::leave`]).
    leaving: Option<Leaving>,
    /// The question's buttons, in order: "Arka planda bitsin", "Durdur ve çık", "Vazgeç".
    leave_stops: [gpui::FocusHandle; 3],
    /// A close asked from a menu or a chord (it has no `Context`): carried out with the next tick.
    close_wanted: bool,
    /// ⌘\ pressed (or its menu item): the split, with the next tick ([`AppWindow::split`]).
    split_wanted: bool,
    /// TEST ONLY: the shell page's `ready`, held until [`shell_ready_late_for_test`] lets it
    /// through, and when a chat's page was first ready.
    #[cfg(feature = "automation")]
    held_ready: Vec<Inbound>,
    #[cfg(feature = "automation")]
    chat_ready_at: Option<Instant>,
    /// The terminal drawer, once it was first opened.
    term: Option<TermIsland>,
    /// ⌃` pressed (or its menu item, or the drawer's close button): the drawer opens or
    /// closes with the next tick ([`AppWindow::toggle_drawer`]).
    drawer_wanted: bool,
    /// "Durdur ve çık" was picked: the close stops the hub now ([`ToHub::CloseStopping`]).
    stop_all: bool,
    /// "Ajanları durdurup hub'ı yeniden başlat" was pressed: its question, while it is asked
    /// ([`AppWindow::ask_restart`]).
    restart_asked: Option<RestartAsk>,
    /// The question's buttons, in order: "Durdur ve yeniden başlat", "Vazgeç".
    restart_stops: [gpui::FocusHandle; 2],
    /// The hub was asked to stop for a restart ([`ToHub::Restart`]) and is not back yet.
    restarting: bool,
    /// Dialling again for the proven window's place (ehv13x, [`FromHub::Rejoining`]) until
    /// [`FromHub::Back`]: the band does not say this window did not start the hub meanwhile.
    rejoining: bool,
}

/// The restart question ([`AppWindow::ask_restart`]): how many agents work, and whether its
/// default button was given the keyboard yet.
struct RestartAsk {
    working: usize,
    focused: bool,
}

/// The restart question's answers, in the order of its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Restart {
    /// "Durdur ve yeniden başlat": the hub stops with its agents and starts again.
    Stop,
    /// "Vazgeç": nothing happens.
    Cancel,
}

impl Restart {
    const ALL: [Restart; 2] = [Restart::Stop, Restart::Cancel];

    fn name(self) -> &'static str {
        match self {
            Restart::Stop => "stop",
            Restart::Cancel => "cancel",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Restart::Stop => lang::say("Durdur ve yeniden başlat", "Stop and restart"),
            Restart::Cancel => lang::say("Vazgeç", "Cancel"),
        }
    }
}

/// What the window says under the top bar while the hub does not take it as its proven window
/// (plan/19-pencere-kaniti-tr.md §2c): its line, and what that means under it.
fn unproven_line() -> &'static str {
    lang::say(
        "Hub'ı bu pencere başlatmadı.",
        "This window did not start the hub.",
    )
}

fn unproven_more() -> &'static str {
    lang::say(
        "Onay kartlarını, limitleri ve ayarları yalnız hub'ı başlatan pencere değiştirebilir. Hub'ı bu pencereden yeniden başlatmak çalışan ajanları durdurur.",
        "Only the window that started the hub may answer approval cards and change limits and settings. Starting the hub again from this window stops the agents at work.",
    )
}

/// The band's button, and the top bar's stop for it ([`faustian_app::focus::RESTART`]).
fn restart_button() -> &'static str {
    lang::say(
        "Ajanları durdurup hub'ı yeniden başlat",
        "Stop the agents and restart the hub",
    )
}

/// What the restart question says under its line (how many agents work).
fn restart_more() -> &'static str {
    lang::say(
        "Hub yeniden başlarken hepsi durur, yarım kalan işleri bitmez. Yeni hub bu pencereyi tanır.",
        "They all stop as the hub starts again; work under way is left unfinished. The new hub takes this window as its own.",
    )
}

/// What the band says while the hub stops and starts again.
fn restarting_line() -> &'static str {
    lang::say("Hub yeniden başlatılıyor…", "Starting the hub again…")
}

/// The close question ([`AppWindow::ask_before_leaving`]): how many agents work, and whether its
/// default button was given the keyboard yet.
struct Leaving {
    working: usize,
    focused: bool,
}

/// The close question's answers, in the order of its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leave {
    /// "Arka planda bitsin": the window goes; the hub lets the turns finish, then ends.
    Finish,
    /// "Durdur ve çık": the turns stop and the hub ends now.
    Stop,
    /// "Vazgeç": nothing happens.
    Cancel,
}

impl Leave {
    const ALL: [Leave; 3] = [Leave::Finish, Leave::Stop, Leave::Cancel];

    fn name(self) -> &'static str {
        match self {
            Leave::Finish => "finish",
            Leave::Stop => "stop",
            Leave::Cancel => "cancel",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Leave::Finish => lang::say("Arka planda bitsin", "Let them finish"),
            Leave::Stop => lang::say("Durdur ve çık", "Stop and quit"),
            Leave::Cancel => lang::say("Vazgeç", "Cancel"),
        }
    }
}

/// The system's file picker (several files), for [`AppWindow::files_picked`]; none under the
/// test driver, whose `files.pick` gives the paths instead.
fn open_file_picker(cx: &mut Context<AppWindow>) {
    if drive::active() {
        return;
    }
    let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: true,
        directories: false,
        multiple: true,
        prompt: Some(lang::say("Ekle", "Attach").into()),
    });
    cx.spawn(async move |this, cx| {
        let paths = match paths.await {
            Ok(Ok(Some(paths))) => paths,
            _ => Vec::new(),
        };
        let paths = paths.iter().map(|p| p.display().to_string()).collect();
        let _ = this.update(cx, |w, _| w.files_picked(paths));
    })
    .detach();
}

struct SmokeChat {
    /// What to send; none for `--smoke-reopen` (the reopened chat's answer is already there)
    /// and `--smoke-shell` (the dialog's task is the first message).
    text: Option<String>,
    /// What is reported when the answer is drawn.
    event: &'static str,
    /// Sent (or, reopening, the page had the chat).
    sent: bool,
    drawn: Arc<Mutex<Option<String>>>,
    ticks: u32,
    /// A permission card's "allow once" was pressed.
    allowed: Arc<AtomicBool>,
}

/// `--smoke-shell`: the task, and how far the dialog got (set from the pages' answers).
struct SmokeShell {
    task: String,
    pressed: Arc<AtomicBool>,
    dialog: bool,
    started: Arc<AtomicBool>,
    listed: Arc<AtomicBool>,
    ticks: u32,
}

/// Presses the agents area's "+ Yeni ajan" as a click would.
const NEW_AGENT_JS: &str = "(() => { const b = [...document.querySelectorAll('#root button')]\
     .find((x) => x.textContent.includes('Yeni ajan')); if (!b) return 'none'; b.click(); \
     return 'clicked'; })()";

/// Writes `task` in the new agent dialog and presses "Başlat", as a person would.
fn start_js(task: &str) -> String {
    format!(
        "(() => {{ const ta = document.querySelector('textarea.txt'); const go = \
         [...document.querySelectorAll('button')].find((x) => x.textContent.trim().startsWith('Başlat')); \
         if (!ta || !go || go.disabled) return 'none'; ta.value = {}; \
         ta.dispatchEvent(new Event('input', {{ bubbles: true }})); go.click(); return 'started'; }})()",
        serde_json::to_string(task).expect("a string")
    )
}

/// The name on the shell list's row of the chat shown (`--smoke-shell`); empty when none.
const LISTED_JS: &str = "(() => { const n = document.querySelector('#root .ajan .list .it.on .nm'); \
     return n ? n.textContent : ''; })()";

/// Presses the first open permission card's "allow once" button (`--smoke-chat`).
const ALLOW_JS: &str = "(() => { const b = document.querySelector('button[data-act=\"decide\"].pri'); \
     if (!b) return 'none'; b.click(); return 'clicked'; })()";

/// How long the closing window waits for the hub thread's [`FromHub::Closed`].
const CLOSE_WAIT: Duration = Duration::from_secs(3);

fn report(event: &str, fields: serde_json::Value) {
    drive::emit(event, &fields);
    faustian_app::outln!("{}", event_line(event, fields));
}

/// The shell page as the window hands it to the island host.
fn shell_spec() -> Spec {
    Spec::new(
        shell::start(Platform::current()),
        |url| shell::serve(url, Platform::current()),
        |url| shell::allow(url, Platform::current()),
    )
}

/// A chat's page as the window hands it to the island host.
fn chat_spec() -> Spec {
    Spec::new(
        chat::start(Platform::current()),
        |url| chat::serve(url, Platform::current()),
        |url| chat::allow(url, Platform::current()),
    )
}

/// A web link a page asked to open (`link.open`: a chat's link menu, or the terminal drawer's
/// for a link in a program's output; the user picked "Tarayıcıda aç" there): the default
/// browser opens it (http and https only, `link_to_open`); under the test driver it is only
/// reported, with the page it came from.
/// A page's `sys.log` at "warn" or "error" (its compat script says so what the page's CSP
/// stopped) is written as `page_log`: the island, its chat, the words and what came with them.
/// "info" and "debug" are the page's own.
fn page_log(island: &str, chat: Option<&str>, env: &Envelope) {
    let b = env.b.clone().unwrap_or_default();
    if !matches!(b["level"].as_str(), Some("warn" | "error")) {
        return;
    }
    report(
        "page_log",
        json!({"island": island, "chat": chat, "level": b["level"], "msg": b["msg"],
            "data": b["data"]}),
    );
}

fn open_link(env: &Envelope, from: &str, cx: &mut gpui::App) {
    match fa_chat_pane::pane::link_to_open(env) {
        Some(url) => {
            let opened = !drive::active();
            if opened {
                cx.open_url(&url);
            }
            report(
                "open_link",
                json!({"url": url, "opened": opened, "from": from}),
            );
        }
        None => report("open_link_refused", json!({"from": from})),
    }
}

/// The terminal drawer's page as the window hands it to the island host: under its own CSP,
/// which lets xterm.js draw with inline styles ([`term::CSP`]).
fn term_spec() -> Spec {
    Spec {
        csp: term::CSP,
        ..Spec::new(
            term::start(Platform::current()),
            |url| term::serve(url, Platform::current()),
            |url| term::allow(url, Platform::current()),
        )
    }
}

impl AppWindow {
    pub fn new(args: &Args, started: Instant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shell = match Page::open(shell::KIND, shell_spec(), window, cx) {
            Ok(p) => {
                report("island_created", json!({"ms": ms(started)}));
                focus_glue::reserve(&p.island);
                Some(p)
            }
            Err(e) => {
                report("error", json!({"stage": "island", "msg": e.to_string()}));
                None
            }
        };
        // Quitting without closing the window first (⌘Q, the Dock's "Çık"): the same as the close
        // button, its place kept and the hub told (it stops now if idle, not after its idle
        // time); `closing` runs once whichever comes first.
        cx.on_app_quit(|this, _| {
            this.closing();
            async {}
        })
        .detach();
        // The close button: the hub stops now if it is idle (no agent at work, no other client).
        let this = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            this.update(cx, |this, cx| this.close_button(cx))
                .unwrap_or(true)
        });
        // Back in the window (after signing in in a terminal, say): the accounts are read again.
        cx.observe_window_activation(window, |this, window, cx| {
            faustian_app::wake::wake();
            if window.is_window_active() {
                this.activated();
                #[cfg(not(target_os = "macos"))]
                this.os_focus_owed(window);
            } else {
                // The keyboard went to another window: no key will come up here.
                this.focus_state.hints_end();
                this.hints_apply(cx);
            }
        })
        .detach();
        // The pages' messages and drops wake the tick (the hub thread and the panes do it
        // themselves, the driver too).
        if WAKES {
            fa_island_host::on_report(faustian_app::wake::wake);
        }
        cx.spawn_in(window, async move |this, cx| {
            // At TICK at first, while the window ticks often, and for LINGER after each wake.
            let (mut often, mut linger) = (true, Instant::now() + LINGER);
            loop {
                let wait = tick_wait(often, Instant::now() < linger);
                if WAKES {
                    tokio::select! {
                        biased;
                        _ = faustian_app::wake::woken() => linger = Instant::now() + LINGER,
                        _ = cx.background_executor().timer(wait) => {}
                    }
                } else {
                    cx.background_executor().timer(wait).await;
                }
                let Ok(window_often) = this.update_in(cx, |this, window, cx| {
                    this.tick(window, cx);
                    this.ticks_often(window)
                }) else {
                    break;
                };
                // The driver's tick runs either way; a call that waits keeps the tick often.
                often = drive::tick(&this, cx) || window_often;
            }
        })
        .detach();
        // The shell page's pane, on the hub thread from the start (it waits for the page).
        let hub = hub::spawn(hub::opts());
        // The Dock's "Çık" asks the hub too (macOS: `mac::leave`).
        faustian_app::leave::set_asker(hub.asker());
        let (to_shell, input) = tmpsc::unbounded_channel();
        let (out, from_shell) = tmpsc::unbounded_channel();
        hub.ask(ToHub::Shell {
            folder: app_folder().display().to_string(),
            input,
            out,
        });
        Self {
            started,
            smoke: args.smoke,
            // What the top bar says: only what went wrong or is under way, not
            // the window's state ("yükleniyor", "hazır", "sohbet" said nothing to a user).
            status: if shell.is_some() {
                ""
            } else {
                lang::say("sayfa açılamadı", "the page could not be opened")
            }
            .into(),
            shown: None,
            shell,
            chat: None,
            hub,
            hub_state: None,
            hub_said: None,
            accounts: Vec::new(),
            closed: false,
            place: None,
            keeps_place: !args.hidden || drive::active(),
            to_shell,
            from_shell,
            slot: None,
            beside: Vec::new(),
            layout: panes::Layout::Grid,
            order: Vec::new(),
            before: None,
            sleep: sleep::Sleep::new(),
            panes_told: (Vec::new(), None, panes::Layout::Grid),
            kept_told: (Vec::new(), panes::Layout::Grid, None),
            slots: None,
            area_w: None,
            drawn_at: String::new(),
            moved: false,
            pick_for_shell: false,
            pick_for: None,
            page_failed: None,
            remade: [0; 2],
            leaving: None,
            leave_stops: [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()],
            close_wanted: false,
            split_wanted: false,
            #[cfg(feature = "automation")]
            held_ready: Vec::new(),
            #[cfg(feature = "automation")]
            chat_ready_at: None,
            term: None,
            drawer_wanted: false,
            stop_all: false,
            restart_asked: None,
            restart_stops: [cx.focus_handle(), cx.focus_handle()],
            restarting: false,
            rejoining: false,
            focus_state: focus_glue::FocusState::new(cx),
            smoke_shell: args.smoke_shell.clone().map(|task| SmokeShell {
                task,
                pressed: Arc::default(),
                dialog: false,
                started: Arc::default(),
                listed: Arc::default(),
                ticks: 0,
            }),
            smoke_chat: (args.smoke_chat.is_some()
                || args.smoke_reopen
                || args.smoke_shell.is_some())
            .then(|| SmokeChat {
                text: args.smoke_chat.clone(),
                event: if args.smoke_chat.is_some() {
                    "chat_drawn"
                } else if args.smoke_reopen {
                    "chat_reopened"
                } else {
                    "shell_chat_drawn"
                },
                sent: false,
                drawn: Arc::default(),
                ticks: 0,
                allowed: Arc::default(),
            }),
        }
    }

    /// Whether the window ticks at [`TICK`] now: it is active (a click or a key may move the
    /// focus, which [`Self::focus_tick`] reads), or something it steps by time is under way (a
    /// page not ready yet, the close question, a freezing chat, a smoke run). Else it waits for
    /// a wake, or [`tick_wait`]'s idle tick.
    fn ticks_often(&self, window: &Window) -> bool {
        let chat = self.chat.as_ref();
        window.is_window_active()
            || self.shell.as_ref().is_some_and(|p| !p.ready)
            || chat
                .is_some_and(|c| c.freezing.is_some() || c.page.as_ref().is_some_and(|p| !p.ready))
            || self.term.as_ref().is_some_and(|t| !t.page.ready)
            || self.leaving.is_some()
            || self.restart_asked.is_some()
            || self.close_wanted
            || self.smoke
            || self.smoke_chat.is_some()
            || self.smoke_shell.is_some()
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.keeps_place {
            self.place = Some(place_of(window));
        }
        self.nudge_islands();
        while let Some(msg) = self.hub.try_recv() {
            self.on_hub(msg, window, cx);
            // After each: a drop and the return in one tick are both told.
            self.say_hub_state();
        }
        self.watch_pages(window, cx);
        self.keys_tick(cx);
        // The split window's panes, as F6 goes to them.
        let panes = self.pane_stops();
        self.focus_state.set_panes(panes);
        self.hints_apply(cx);
        self.leave_tick(window, cx);
        self.restart_tick(window, cx);
        if std::mem::take(&mut self.split_wanted) {
            self.split(window, cx);
        }
        if std::mem::take(&mut self.drawer_wanted) {
            self.toggle_drawer(window, cx);
        }
        #[allow(unused_mut)]
        let mut said = self.shell.as_mut().map(Page::take).unwrap_or_default();
        #[cfg(feature = "automation")]
        shell_ready_late_for_test(self.chat_ready_at, &mut said, &mut self.held_ready);
        for inbound in said {
            match inbound {
                Inbound::Ready(r) => {
                    report(
                        "ready",
                        json!({"ms": ms(self.started), "painted_ms": r.painted_ms}),
                    );
                    self.status.clear();
                    let _ = self.to_shell.send(ShellIn::Ready);
                    cx.notify();
                    // The shell page learns the app's chords; it takes no focus by itself.
                    let reserved = self.focus_state.page_ready(false);
                    if let Some(shell) = &self.shell {
                        shell.island.post(&reserved.to_page_script());
                    }
                    // keymap.json did not read when the window opened.
                    self.say_keys_notice(None);
                    // A new page knows nothing of the hub yet.
                    self.hub_said = None;
                    self.say_hub_state();
                    self.smoke_done(cx);
                }
                // The driver's `island.wait_for` answers from either page.
                Inbound::App(env) if drive::on_page(&env) => {}
                Inbound::App(env) if env.t == "sys.log" => page_log("shell", None, &env),
                Inbound::App(env) if self.focus_state.on_page(faustian_app::focus::SHELL, &env) => {
                }
                Inbound::App(env) => {
                    let _ = self.to_shell.send(ShellIn::App(env));
                }
                Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                _ => {}
            }
        }
        // Files dropped on the shell page: the new agent dialog's, if it is open (the pane
        // keeps nothing otherwise), wherever on the page they fell.
        let dropped = self.shell.as_ref().map(Page::dropped).unwrap_or_default();
        for paths in dropped {
            report(
                "files_dropped",
                json!({"island": "shell", "count": paths.len()}),
            );
            self.files_given("shell", paths);
        }
        while let Ok(to) = self.from_shell.try_recv() {
            match to {
                ToWindow::Post(env) => {
                    if let Some(page) = &self.shell {
                        page.island.post(&env.to_page_script());
                    }
                }
                ToWindow::App(a) => self.on_shell_pane(a, window, cx),
            }
        }
        self.chat_step(None, cx);
        for at in 0..self.beside.len() {
            self.chat_step(Some(at), cx);
        }
        self.sleep_step(window, cx);
        self.tell_panes();
        self.keep_panes();
        self.term_step(cx);
        self.smoke_shell_tick();
        // While the close question or the restart question is asked, its buttons have the
        // keyboard.
        if self.leaving.is_none() && self.restart_asked.is_none() {
            self.focus_tick(window, cx);
        }
        self.smoke_chat_tick(window);
    }

    /// One tick of a chat island (the shown one, or the one `at` beside it): files dropped
    /// on its page, what its page said, what its pane posts, its freeze.
    fn chat_step(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let side = at.is_some();
        let taken = match at {
            Some(i) if i < self.beside.len() => {
                let Pane::Chat(c) = self.beside.remove(i);
                Some(c)
            }
            Some(_) => None,
            None => self.chat.take(),
        };
        let Some(mut c) = taken else {
            return;
        };
        // Files dropped on the chat page, in its composer or anywhere else on it: the next
        // message's, by their path.
        let to = if side { "side" } else { "chat" };
        let dropped = c.page.as_ref().map(Page::dropped).unwrap_or_default();
        for paths in dropped {
            report("files_dropped", json!({"island": to, "count": paths.len()}));
            Self::files_given_to(&c, paths);
        }
        let inbound = c.page.as_mut().map(Page::take).unwrap_or_default();
        for inbound in inbound {
            match inbound {
                Inbound::Ready(_) => {
                    report(
                        "chat_ready",
                        json!({"ms": ms(self.started), "chat": c.chat, "side": side}),
                    );
                    #[cfg(feature = "automation")]
                    self.chat_ready_at.get_or_insert_with(Instant::now);
                    let _ = c.to_pane.send(PageIn::Ready);
                    // The app's chords, and the keyboard: a chat opens with its composer
                    // focused. The chat beside it gets the chords only: the keyboard stays
                    // where it was.
                    let reserved = self.focus_state.page_ready(!side);
                    if let Some(page) = &c.page {
                        page.island.post(&reserved.to_page_script());
                    }
                }
                Inbound::App(env) if drive::on_page(&env) => {}
                Inbound::App(env) if env.t == "sys.log" => page_log("chat", Some(&c.chat), &env),
                Inbound::App(env) if env.t == "link.open" => open_link(&env, "chat", cx),
                // The page's "+": the system's file picker (several files); what it gives
                // goes to the pane by path ([`Self::files_picked`]). Under the test driver
                // no panel opens: the driver's `files.pick` gives the paths instead.
                Inbound::App(env) if env.t == "attach.pick" => {
                    report("pick_files", json!({"ms": ms(self.started), "for": "chat"}));
                    self.pick_for_shell = false;
                    self.pick_for = side.then(|| c.chat.clone());
                    open_file_picker(cx);
                }
                // A paste that gave the page no file (Linux: WebKitGTK gives the page no
                // picture): the host reads the clipboard's picture, after the user's paste key
                // in this island only, and the pane keeps it for the next message and answers
                // the page. The bytes go to the pane only: no file, no log. On macOS and
                // Windows the page asks for none, and one asked is refused at once.
                Inbound::App(env) if env.t == "clip.readFiles" && env.is_request() => {
                    report("clip_read", json!({"for": to}));
                    if let Some(page) = &c.page {
                        let to_pane = c.to_pane.clone();
                        page.island.pasted_image(move |got| {
                            let _ = to_pane.send(PageIn::Pasted(env, got));
                        });
                    }
                }
                // `focus.*` and `key.*` are the window's, not the pane's. Of the chat
                // beside the shown one only its chords count (the handover knows one chat
                // island).
                // Its page took the keyboard (a click in it): the keyboard's pane is it now.
                Inbound::App(env) if side && env.t == s1_focus::msg::CHANGED => {
                    if env.b.as_ref().is_some_and(|b| b["has"] == true) {
                        report(
                            "pane_focus",
                            json!({"ms": ms(self.started), "chat": c.chat}),
                        );
                        let _ = self.to_shell.send(ShellIn::Show(c.chat.clone()));
                    }
                }
                Inbound::App(env)
                    if side
                        && (env.t.starts_with("focus.") || env.t.starts_with("key."))
                        && env.t != s1_focus::msg::CHORD => {}
                Inbound::App(env) if self.focus_state.on_page(faustian_app::focus::CHAT, &env) => {}
                Inbound::App(env) => {
                    let _ = c.to_pane.send(PageIn::App(env));
                }
                Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                _ => {}
            }
        }
        while let Ok(env) = c.posts.try_recv() {
            // Handed to another account (the user's pick on the page): the new chat is
            // shown; a refused one is said in the status line. Not the page's.
            if env.t == fa_chat_pane::pane::HANDED_OVER {
                let b = env.b.unwrap_or_default();
                match b["chat"].as_str() {
                    Some(chat) => {
                        report("chat_handed_over", json!({"chat": chat, "from": b["from"]}));
                        let _ = self.to_shell.send(ShellIn::Show(chat.to_string()));
                    }
                    None => {
                        let why = b["error"].as_str().unwrap_or("").to_string();
                        report("chat_handover_failed", json!({"why": why}));
                        self.status =
                            format!("{}: {why}", lang::say("devredilemedi", "not handed over"));
                    }
                }
                continue;
            }
            // An MCP sign-in card's page (its "Giriş yap"), in the default browser. Said by its
            // host only: the address carries the sign-in's one-time values.
            if env.t == fa_chat_pane::pane::OPEN_SIGN_IN {
                match fa_chat_pane::pane::sign_in_to_open(&env) {
                    Some((url, host)) => {
                        let opened = !drive::active();
                        if opened {
                            cx.open_url(&url);
                        }
                        report("sign_in_opened", json!({"host": host, "opened": opened}));
                    }
                    None => report("open_link_refused", json!({"from": "signin"})),
                }
                continue;
            }
            // A chat the page asked to see (a handed-over chat's "Sohbeti aç"): shown, opened
            // again first when it is closed.
            if env.t == fa_chat_pane::pane::OPEN_CHAT {
                if let Some(chat) = env.b.as_ref().and_then(|b| b["chat"].as_str()) {
                    report("chat_open_asked", json!({"chat": chat}));
                    let _ = self.to_shell.send(ShellIn::Resume(chat.to_string()));
                }
                continue;
            }
            c.seen.on_post(&env);
            if let Some(page) = &c.page {
                page.island.post(&env.to_page_script());
            }
        }
        c.freeze_step(self.started);
        // Once the page has the chat: the smoke's message, as the page's composer sends it.
        if let Some(sc) = self.smoke_chat.as_mut().filter(|_| !side)
            && !sc.sent
            && c.seen.full > 0
        {
            sc.sent = true;
            if let Some(text) = &sc.text {
                let send = Envelope::event("chat.send", Some(json!({ "text": text })));
                let _ = c.to_pane.send(PageIn::App(send));
            }
        }
        // Back in its place, unless another took it meanwhile.
        match at {
            Some(i)
                if !self
                    .beside
                    .iter()
                    .any(|p| p.chat().is_some_and(|b| b.chat == c.chat)) =>
            {
                let i = i.min(self.beside.len());
                self.beside.insert(i, Pane::Chat(c));
            }
            None if self.chat.is_none() => self.chat = Some(c),
            _ => {}
        }
    }

    /// ⌃` (`drawer.toggle`, carried out with the tick after it): the terminal drawer opens,
    /// its terminal with the keyboard, or closes, the keyboard back where it was. The first
    /// time its island is made and its pane started; after that it only shows or hides.
    fn toggle_drawer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = !self.term.as_ref().is_some_and(|t| t.open);
        if open && self.term.is_none() {
            match Page::open(term::KIND, term_spec(), window, cx) {
                Ok(page) => {
                    focus_glue::reserve(&page.island);
                    let (to_pane, page_rx) = tmpsc::unbounded_channel();
                    let (post, posts) = tmpsc::unbounded_channel();
                    self.hub.ask(ToHub::Term {
                        folder: app_folder().display().to_string(),
                        page: page_rx,
                        post,
                    });
                    self.term = Some(TermIsland {
                        page,
                        open: false,
                        split: false,
                        max: false,
                        to_pane,
                        posts,
                    });
                }
                Err(e) => {
                    report(
                        "error",
                        json!({"stage": "island", "island": term::KIND, "msg": e.to_string()}),
                    );
                    self.status =
                        lang::say("terminal açılamadı", "the terminal did not open").into();
                    cx.notify();
                    return;
                }
            }
        }
        if let Some(t) = self.term.as_mut() {
            t.open = open;
        }
        report("drawer", json!({"ms": ms(self.started), "open": open}));
        self.focus_state.set_term(open);
        cx.notify();
    }

    /// The drawer maximised or at its height again (`term.max`, ⇧Esc): the pages above it are
    /// drawn again or not, its page hears of it (`term.sized`, for its button), and every page
    /// is told it was resized, so the terminal fits its columns and rows to its new size.
    fn drawer_max(&mut self, max: bool, cx: &mut Context<Self>) {
        let Some(t) = self.term.as_mut() else {
            return;
        };
        if t.max == max {
            return;
        }
        t.max = max;
        t.page
            .island
            .post(&Envelope::event("term.sized", Some(json!({ "max": max }))).to_page_script());
        report("drawer_max", json!({"ms": ms(self.started), "max": max}));
        if max {
            self.focus_state.focus_term();
        }
        self.moved = true;
        cx.notify();
    }

    /// One tick of the terminal drawer: what its page said, what its pane posts. A page the
    /// host gave up closes the drawer, said in the status line; the next ⌃` makes it anew.
    fn term_step(&mut self, cx: &mut Context<Self>) {
        // Maximised, while the keyboard is elsewhere (a page key, F6, the drawer closed): at its
        // height again, so that what has the keyboard is drawn.
        if self.term.as_ref().is_some_and(|t| t.max) && !self.focus_state.holds_term() {
            self.drawer_max(false, cx);
        }
        let Some(t) = self.term.as_mut() else {
            return;
        };
        if t.page.watch(self.started) {
            report(
                "island_gave_up",
                json!({"ms": ms(self.started), "island": term::KIND}),
            );
            let open = t.open;
            self.term = None;
            if open {
                self.focus_state.set_term(false);
            }
            self.status = lang::say("terminal açılamadı", "the terminal did not open").into();
            cx.notify();
            return;
        }
        let mut max = None;
        // Files dropped on the drawer: their paths typed into the shown terminal, quoted.
        for paths in t.page.dropped() {
            report(
                "files_dropped",
                json!({"island": term::KIND, "count": paths.len()}),
            );
            let _ = t.to_pane.send(term::PageIn::Dropped(paths));
        }
        for inbound in t.page.take() {
            match inbound {
                Inbound::Ready(_) => {
                    report("term_ready", json!({"ms": ms(self.started)}));
                    let _ = t.to_pane.send(term::PageIn::Ready);
                    let reserved = self.focus_state.term_ready();
                    t.page.island.post(&reserved.to_page_script());
                    let sized = Envelope::event("term.sized", Some(json!({ "max": t.max })));
                    t.page.island.post(&sized.to_page_script());
                    // Opened with ⌃`: the keyboard is the terminal's once its page can take it.
                    if t.open {
                        self.focus_state.focus_term();
                    }
                }
                Inbound::App(env) if drive::on_page(&env) => {}
                // "Tarayıcıda aç" in a link's menu, over the terminal.
                Inbound::App(env) if env.t == "link.open" => open_link(&env, term::KIND, cx),
                // ⇧Esc or the Maximise/Restore button.
                Inbound::App(env) if env.t == "term.max" => max = Some(!t.max),
                // The drawer's close button.
                Inbound::App(env) if env.t == "ui.action" => {
                    let id = env.b.as_ref().and_then(|b| b["id"].as_str());
                    if id == Some("drawer.toggle") {
                        self.drawer_wanted = true;
                    }
                }
                Inbound::App(env) if self.focus_state.on_page(faustian_app::focus::TERM, &env) => {}
                Inbound::App(env) => {
                    let _ = t.to_pane.send(term::PageIn::App(env));
                }
                Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                _ => {}
            }
        }
        let mut to_chat = Vec::new();
        while let Ok(env) = t.posts.try_recv() {
            // "Hatayı ajana ver": lines for the chat in front's message box, not the drawer's.
            if env.t == term::TO_CHAT {
                to_chat.push(env);
                continue;
            }
            if env.t == "term.layout" {
                t.split = env
                    .b
                    .as_ref()
                    .and_then(|b| b["terms"].as_array())
                    .is_some_and(|l| l.len() > 1);
            }
            t.page.island.post(&env.to_page_script());
        }
        for env in to_chat {
            // The chat's page adds it to its message box; nothing is sent by itself.
            match self
                .chat
                .as_ref()
                .and_then(|c| c.page.as_ref().map(|p| (c, p)))
            {
                Some((c, page)) => {
                    report(
                        "term_to_chat",
                        json!({"ms": ms(self.started), "chat": c.chat}),
                    );
                    page.island.post(&env.to_page_script());
                }
                None => {
                    let said = lang::say("Önde açık bir sohbet yok", "No chat is open in front");
                    report(
                        "term_to_chat",
                        json!({"ms": ms(self.started), "chat": null, "said": said}),
                    );
                    self.status = said.into();
                    cx.notify();
                }
            }
        }
        if let Some(max) = max {
            self.drawer_max(max, cx);
        }
    }

    /// `--smoke-shell`: every quarter second, the next step a person would take in the shell:
    /// press "+ Yeni ajan", then write the task and start, then look for the chat in the list.
    fn smoke_shell_tick(&mut self) {
        let Some(sh) = self.smoke_shell.as_mut() else {
            return;
        };
        let Some(page) = self.shell.as_ref().filter(|p| p.ready) else {
            return;
        };
        if !matches!(self.hub_state, Some(FromHub::Ready { .. })) {
            return;
        }
        sh.ticks += 1;
        if !sh.ticks.is_multiple_of(15) {
            return;
        }
        let started = self.started;
        if !sh.pressed.load(Ordering::Relaxed) {
            let pressed = sh.pressed.clone();
            page.island.read(NEW_AGENT_JS, move |v| {
                if v.contains("clicked") && !pressed.swap(true, Ordering::Relaxed) {
                    report("new_agent_pressed", json!({"ms": ms(started)}));
                }
            });
        } else if sh.dialog && !sh.started.load(Ordering::Relaxed) {
            let done = sh.started.clone();
            page.island.read(&start_js(&sh.task), move |v| {
                if v.contains("started") && !done.swap(true, Ordering::Relaxed) {
                    report("dialog_started", json!({"ms": ms(started)}));
                }
            });
        } else if self.chat.is_some() && !sh.listed.load(Ordering::Relaxed) {
            // The shown chat's row, marked as the one shown, with its name.
            let listed = sh.listed.clone();
            page.island.read(LISTED_JS, move |v| {
                let name = serde_json::from_str::<String>(&v).unwrap_or_default();
                if !name.is_empty() && !listed.swap(true, Ordering::Relaxed) {
                    report("shell_listed", json!({"ms": ms(started), "name": name}));
                }
            });
        }
    }

    /// `--smoke-chat`: every quarter second, read the chat page's text; done when the agent's
    /// whole answer (as the page was sent it, its turn over) is on the page.
    fn smoke_chat_tick(&mut self, window: &mut Window) {
        let (Some(sc), Some(c)) = (self.smoke_chat.as_mut(), self.chat.as_ref()) else {
            return;
        };
        if !sc.sent {
            return;
        }
        // The shell's run is done only once the chat is in its list too.
        let listed = self
            .smoke_shell
            .as_ref()
            .is_none_or(|sh| sh.listed.load(Ordering::Relaxed));
        sc.ticks += 1;
        // A reopened chat's turn is over (or goes on; its last answer is what was drawn).
        let idle = c.seen.state == "idle" || sc.event == "chat_reopened";
        let answer = c.seen.answer().filter(|_| idle).map(str::to_string);
        let drawn = sc.drawn.lock().unwrap().clone();
        if let (Some(answer), Some(drawn)) = (&answer, &drawn)
            && drawn.contains(answer.as_str())
            && listed
        {
            report(sc.event, json!({"ms": ms(self.started), "answer": answer}));
            self.close(window);
            return;
        }
        // A frozen chat has no page to read.
        if let (true, Some(page)) = (sc.ticks.is_multiple_of(15), &c.page) {
            // A permission card on the page: press its "allow once" button the way a click
            // would (the page's own handler sends `chat.decide`).
            if c.seen.permission_open() && !sc.allowed.load(Ordering::Relaxed) {
                let (started, allowed) = (self.started, sc.allowed.clone());
                page.island.read(ALLOW_JS, move |v| {
                    if v.contains("clicked") && !allowed.swap(true, Ordering::Relaxed) {
                        report("permission_allowed", json!({"ms": ms(started)}));
                    }
                });
            }
            let slot = sc.drawn.clone();
            page.island
                .read("document.getElementById('log').innerText", move |v| {
                    *slot.lock().unwrap() = serde_json::from_str::<String>(&v).ok();
                });
        }
    }

    fn on_hub(&mut self, msg: FromHub, window: &mut Window, cx: &mut Context<Self>) {
        match msg {
            FromHub::Ready {
                accounts,
                proven_ui,
            } => {
                let ids: Vec<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
                report(
                    "hub_ready",
                    json!({"ms": ms(self.started), "accounts": ids, "provenUi": proven_ui}),
                );
                self.accounts = accounts.clone();
                if self.smoke_chat.as_ref().is_some_and(|sc| sc.text.is_some()) {
                    let id = accounts
                        .first()
                        .map_or_else(|| "claude".to_string(), |a| a.id.clone());
                    self.start_chat(id, cx);
                } else if self.chat.is_none() && !self.smoke && self.smoke_shell.is_none() {
                    // The chat open when the app last ran, if the hub still has it.
                    self.hub.ask(ToHub::Reopen);
                }
                self.hub_state = Some(FromHub::Ready {
                    accounts,
                    proven_ui,
                });
                self.smoke_done(cx);
            }
            // The hub died or stopped under a running app: the rail says so until the link is
            // back (it starts a hub that crashed); nothing is closed meanwhile.
            FromHub::Lost { why } => {
                let state = FromHub::Lost { why: why.clone() };
                let says = hub::lost_note(Some(&state));
                self.hub_state = Some(state);
                report(
                    "hub_lost",
                    json!({"ms": ms(self.started), "why": why, "says": says}),
                );
            }
            // Dialling again for the proven window's place (ehv13x): neither "did not start the
            // hub" nor lost until it is back; the drawer is opening meanwhile.
            FromHub::Rejoining => {
                self.rejoining = true;
                report("hub_rejoining", json!({"ms": ms(self.started)}));
                if let Some(t) = &self.term {
                    let _ = t.to_pane.send(term::PageIn::Rejoining);
                }
            }
            // Back: ready again with the accounts as they are now. The panes' streams come
            // back by themselves (`hub::watch`), so the open chat and the list are not reopened.
            // Whether the hub takes it as its proven window is asked again: a hub it started
            // again ("Ajanları durdurup hub'ı yeniden başlat") does.
            FromHub::Back {
                accounts,
                proven_ui,
            } => {
                let ids: Vec<String> = accounts.iter().map(|a| a.id.clone()).collect();
                self.accounts = accounts.clone();
                self.hub_state = Some(FromHub::Ready {
                    accounts,
                    proven_ui,
                });
                self.restarting = false;
                if std::mem::take(&mut self.rejoining)
                    && let Some(t) = &self.term
                {
                    let _ = t.to_pane.send(term::PageIn::Back);
                }
                report(
                    "hub_back",
                    json!({"ms": ms(self.started), "accounts": ids, "provenUi": proven_ui}),
                );
            }
            // `hub.stop` answered: the hub is going; it is back with `Back`. Not answered: the
            // band offers the restart again.
            FromHub::Restarting(answer) => {
                if answer.is_none() {
                    self.restarting = false;
                }
                report(
                    "hub_restarting",
                    json!({"ms": ms(self.started), "answer": answer}),
                );
            }
            // Signed in or out in a terminal: the top bar's buttons are the accounts now, and
            // the shell pane reads them again (the list, and the new agent dialog if it is open:
            // its "Giriş yap" becomes "Başlat"), with no need to come back to the window.
            FromHub::Accounts { accounts } => {
                let ids: Vec<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
                let signed: Vec<&str> = accounts
                    .iter()
                    .filter(|a| a.raw["signedIn"] == true)
                    .map(|a| a.id.as_str())
                    .collect();
                report(
                    "accounts_changed",
                    json!({"ms": ms(self.started), "accounts": ids, "signedIn": signed}),
                );
                self.accounts = accounts.clone();
                if let Some(FromHub::Ready {
                    accounts: shown, ..
                }) = self.hub_state.as_mut()
                {
                    *shown = accounts;
                }
                let _ = self.to_shell.send(ShellIn::Accounts);
                cx.notify();
            }
            FromHub::Failed { word, why } => {
                report("hub_failed", json!({"word": word, "why": why}));
                self.hub_state = Some(FromHub::Failed { word, why });
                self.smoke_done(cx);
            }
            // The last chat, found again ([`ToHub::Reopen`]): the pane shows it.
            // The last chat, reopened at start: shown as a started one.
            FromHub::Chat { chat } => {
                report("chat_started", json!({"chat": chat}));
                let _ = self.to_shell.send(ShellIn::Show(chat));
            }
            // Only `ToHub::StartChat` says it, which the window leaves to the pane.
            FromHub::StartFailed { why } => {
                self.status = format!(
                    "{}: {why}",
                    lang::say("sohbet başlamadı", "the chat did not start")
                )
            }
            // The panes as they were when the app last ran: the first shown (the shell page
            // shows it too), each other in a pane beside it in order, in their layout. Not when
            // a chat was shown meanwhile.
            FromHub::Panes {
                chats,
                layout,
                focused,
            } => {
                report(
                    "panes_reopened",
                    json!({"ms": ms(self.started), "panes": chats, "layout": layout.as_str(),
                        "focused": focused}),
                );
                let first = focused
                    .filter(|f| chats.contains(f))
                    .or_else(|| chats.first().cloned());
                if let Some(first) = first.filter(|_| self.chat.is_none()) {
                    // Shown as a started one, as the last chat is ([`FromHub::Chat`]).
                    report("chat_started", json!({"chat": first}));
                    self.layout = layout;
                    self.order.clone_from(&chats);
                    let _ = self.to_shell.send(ShellIn::Show(first.clone()));
                    self.open_chat(&first, window, cx);
                    for chat in chats.iter().filter(|c| **c != first) {
                        if let Some(c) = self.chat_island(chat, window, cx) {
                            self.beside.push(Pane::Chat(c));
                        }
                    }
                    // More kept than `ui.maxPanes` now: all of them, as a stack.
                    if self.layout == panes::Layout::Grid && self.over_limit() {
                        self.set_layout(panes::Layout::Grid);
                    }
                }
            }
            // Why no panes came back, before the last chat or nothing_to_reopen.
            FromHub::NoPanes { why } => {
                report(
                    "panes_not_reopened",
                    json!({"ms": ms(self.started), "why": why}),
                );
            }
            FromHub::Kept { chats, layout } => {
                report(
                    "panes_kept",
                    json!({"ms": ms(self.started), "panes": chats, "layout": layout.as_str()}),
                );
            }
            // Said every time (a test waits for it), and the smoke run that waits for a
            // reopened chat ends with it.
            FromHub::NothingToReopen => {
                report("nothing_to_reopen", json!({"ms": ms(self.started)}));
                if self
                    .smoke_chat
                    .as_ref()
                    .is_some_and(|sc| sc.event == "chat_reopened")
                {
                    self.close(window);
                }
            }
            FromHub::Closed(_) => {}
            // Only for the chat shown now (another may have been shown since it was asked).
            FromHub::Shown { chat, shown } => {
                if self.chat.as_ref().is_some_and(|c| c.chat == chat) {
                    self.shown = shown;
                }
            }
        }
        cx.notify();
    }

    /// The island the driver and the keyboard work in: the chat's once one is open, else the
    /// shell's.
    pub(crate) fn island(&self) -> Option<&Island> {
        match (&self.chat, &self.shell) {
            // A frozen chat shows nothing (no web view) until it is thawed.
            (Some(c), _) => c.page.as_ref().map(|p| &p.island),
            (None, Some(page)) => Some(&page.island),
            (None, None) => None,
        }
    }

    /// After the islands were drawn at a new size or place (the frame before this tick): each
    /// page is told it was resized. A page in a window that is not on screen (hidden, or
    /// covered) has its new size, but gets its `resize` event only with its next rendering
    /// update, and such a page gets none until something else comes to it: the shell page said
    /// no new place for the chat after a resize, and the chat stayed where it was, until the
    /// next driver call or hub message reached the page (seen for as long as 20 s).
    fn nudge_islands(&mut self) {
        if !std::mem::take(&mut self.moved) {
            return;
        }
        let pages = self
            .shell
            .iter()
            .chain(self.chat.as_ref().and_then(|c| c.page.as_ref()))
            .chain(self.beside.iter().filter_map(Pane::page))
            .chain(self.term.as_ref().filter(|t| t.open).map(|t| &t.page));
        for page in pages {
            page.island.post(RESIZED_JS);
        }
    }

    /// The shell page's place for the chat (the `slot` field) in the window's logical px: the
    /// page's CSS px times the pages' zoom. The one place the page's px become the window's;
    /// every place drawn comes from here or [`Self::slots`].
    fn slot(&self) -> Option<Option<Slot>> {
        self.slot.map(|s| s.map(zoomed))
    }

    /// The shell page's places for the panes, in the window's logical px ([`Self::slot`]).
    fn slots(&self) -> Option<Vec<Option<Slot>>> {
        let all = self.slots.as_ref()?;
        Some(all.iter().map(|s| s.map(zoomed)).collect())
    }

    /// The pages drawn `zoom` times their CSS size (the text size, `ui.fontSize` over 13):
    /// every island of the window now, each one made after this from its start, and the
    /// shell's places for the chats scaled with them ([`Self::slot`]).
    pub(crate) fn set_zoom(&mut self, zoom: f64, cx: &mut Context<Self>) {
        ZOOM.store(zoom.to_bits(), std::sync::atomic::Ordering::Relaxed);
        let pages = self
            .shell
            .iter()
            .chain(self.chat.as_ref().and_then(|c| c.page.as_ref()))
            .chain(self.beside.iter().filter_map(Pane::page))
            .chain(self.term.as_ref().map(|t| &t.page));
        for page in pages {
            page.island.set_zoom(zoom);
        }
        cx.notify();
    }

    /// Where the chat island is drawn in the island area: `None` when no chat is drawn,
    /// `Some(None)` over the whole area (before the shell said where), else the shell's slot
    /// (logical px: x, y, w, h).
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn chat_place(&self) -> Option<Option<[f64; 4]>> {
        self.chat.as_ref()?;
        Some(match self.slot() {
            None => None,
            Some(None) => return None,
            Some(Some(r)) => Some(
                self.places()
                    .and_then(|p| p.first().copied().flatten())
                    .unwrap_or([r.x, r.y, r.w, r.h]),
            ),
        })
    }

    /// Where the pane `at` beside the shown chat is drawn (logical px: x, y, w, h): `None`
    /// when it is not ([`Self::places`]).
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn side_place(&self, at: usize) -> Option<[f64; 4]> {
        self.places()?.get(at + 1).copied().flatten()
    }

    /// Where each pane is drawn while the window is split: the shown chat's first, then each
    /// beside it, `None` for one not drawn (the stack's and focus's others). They go where the
    /// shell page laid them out, each under its head (`layout`'s `slots`); until it said where
    /// for these panes, they take the slot and what is right of it, up to [`PANE_EDGE`] from
    /// the island area's edge ([`panes::places`]). None with one pane, or with no room for
    /// them; a pane asleep keeps its place.
    fn places(&self) -> Option<Vec<Option<[f64; 4]>>> {
        let r = self.slot().flatten()?;
        // A pane asleep has no page but keeps its place (its picture is drawn there).
        self.chat.as_ref()?;
        if self.beside.is_empty() {
            return None;
        }
        let n = self.beside.len() + 1;
        // Each pane's place in the layout's order ([`Self::pane_chats`]), then picked out for
        // the shown chat and each beside it.
        let laid: Vec<Option<[f64; 4]>> = match self.slots().filter(|s| s.len() == n) {
            Some(slots) => slots
                .iter()
                .map(|s| s.map(|r| [r.x, r.y, r.w, r.h]))
                .collect(),
            None => match self.layout {
                // Stack and focus: the shown one where the page shows one chat.
                panes::Layout::Stack | panes::Layout::Focus => {
                    let mut one = vec![None; n];
                    one[0] = Some([r.x, r.y, r.w, r.h]);
                    return Some(one);
                }
                panes::Layout::Grid => {
                    let right = self
                        .area_w
                        .map_or(r.x + r.w, |w| (w - PANE_EDGE).max(r.x + r.w));
                    panes::places(self.layout, [r.x, r.y, right - r.x, r.h], n)?
                }
            },
        };
        let order = self.pane_chats();
        let place = |chat: &str| {
            let at = order.iter().position(|c| c == chat)?;
            laid.get(at).copied().flatten()
        };
        Some(
            self.chat
                .iter()
                .chain(self.beside.iter().filter_map(Pane::chat))
                .map(|c| place(&c.chat))
                .collect(),
        )
    }

    /// With the window split, the keyboard to the next pane in the layout's order (⌥⌘→) or the
    /// one before (⌥⌘←, `back`), round from the last to the first: the shell page shows its
    /// chat ([`ShellIn::Show`], its row the list's). The panes stay where they are; the focus
    /// (the orange edge, the keyboard) moves.
    pub(crate) fn focus_pane(&mut self, back: bool) {
        let order = self.pane_chats();
        let Some(at) = self
            .chat
            .as_ref()
            .and_then(|c| order.iter().position(|o| *o == c.chat))
        else {
            return;
        };
        if order.len() < 2 {
            return;
        }
        let to = match back {
            false => (at + 1) % order.len(),
            true => (at + order.len() - 1) % order.len(),
        };
        let chat = order[to].clone();
        report("pane_focus", json!({"ms": ms(self.started), "chat": chat}));
        let _ = self.to_shell.send(ShellIn::Show(chat));
    }

    /// A chat with the defaults on `account` (the smoke run's): the pane starts an agent in
    /// the app's folder.
    fn start_chat(&mut self, account: String, cx: &mut Context<Self>) {
        self.ask_start_chat(account);
        cx.notify();
    }

    /// The driver's `chat.start`: a new chat with the defaults on `account`, else on the first
    /// account (`claude` before the hub listed any); the account it starts on.
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn drive_start_chat(&mut self, account: Option<String>) -> String {
        let account = account
            .or_else(|| self.accounts.first().map(|a| a.id.clone()))
            .unwrap_or_else(|| "claude".into());
        self.ask_start_chat(account.clone());
        account
    }

    /// [`Self::start_chat`] without drawing the window again (a key's action: the next tick
    /// draws it).
    pub(crate) fn ask_start_chat(&mut self, account: String) {
        self.status = if lang::turkish() {
            format!("{account} ile sohbet başlıyor")
        } else {
            format!("starting a chat with {account}")
        };
        let _ = self.to_shell.send(ShellIn::Start(Start {
            account,
            folder: None,
            prompt: None,
            nickname: None,
        }));
    }

    /// What the shell pane asks of the window.
    fn on_shell_pane(&mut self, a: PaneApp, window: &mut Window, cx: &mut Context<Self>) {
        match a {
            // Over the middle column: a new island when another chat was shown (closing the
            // old one's channels ends its pane); split, it takes the shown one's pane. A chat
            // in another pane, shown: it is focused where it is (the orange edge, the
            // keyboard); no pane moves, no island is made.
            PaneApp::Show(chat) => {
                let at = self
                    .beside
                    .iter()
                    .position(|p| p.chat().is_some_and(|c| c.chat == chat));
                let swap = at.and_then(|i| Some((i, self.chat.take()?)));
                if let Some((i, shown)) = swap {
                    self.before = Some(shown.chat.clone());
                    let Pane::Chat(new) = self.beside.remove(i);
                    self.beside.insert(i, Pane::Chat(shown));
                    self.chat = Some(new);
                    self.shown = None;
                    self.hub.ask(ToHub::Shown(chat.clone()));
                    // The chat island the handover knows is this one now: the keyboard goes to
                    // it, where it was in it last (its composer, the first time).
                    self.focus_state.page_changed();
                    self.focus_state.focus_chat();
                    report(
                        "chat_side",
                        json!({"ms": ms(self.started), "chat": self.before, "swapped": true,
                            "panes": self.pane_chats(), "focused": chat}),
                    );
                } else if self.chat.as_ref().is_none_or(|c| c.chat != chat) {
                    if let Some(old) = self.chat.take() {
                        // Its pane is the new one's.
                        if let Some(o) = self.order.iter_mut().find(|o| **o == old.chat) {
                            o.clone_from(&chat);
                        }
                        self.before = Some(old.chat.clone());
                    }
                    self.open_chat(&chat, window, cx);
                }
            }
            // A file row of the right panel: the shown chat shows the card of its last change, and
            // takes the keyboard (h5mf9j's `focus_chat`, applied at the end of this tick, before
            // the pane's answer can reach the page: the card's own focus comes after it).
            PaneApp::Reveal { chat, item } => {
                if let Some(c) = self.chat.as_ref().filter(|c| c.chat == chat) {
                    let _ = c.to_pane.send(PageIn::Reveal(item.clone()));
                    self.focus_state.focus_chat();
                    report("chat_reveal", json!({"chat": chat, "item": item}));
                }
            }
            // "MCP sunucuları"'s "Klasörde göster": the settings file, selected in the computer's
            // file manager; its content is not opened. Not while a driver runs the window (no
            // Finder window comes up in a test), as a link is not opened then.
            PaneApp::ShowInFolder(file) => {
                let path = match file.strip_prefix("~/").or_else(|| file.strip_prefix("~\\")) {
                    Some(rest) => std::env::home_dir().map(|h| h.join(rest)),
                    None => Some(std::path::PathBuf::from(&file)),
                };
                let opened = !drive::active() && path.is_some();
                if let Some(p) = path.filter(|_| opened) {
                    cx.reveal_path(&p);
                }
                report("show_in_folder", json!({"file": file, "opened": opened}));
            }
            // Said when the chat gets a place or loses it (not the first "none yet").
            PaneApp::Slot(slot) => {
                let at = slot.map(|r| json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h}));
                report("chat_slot", json!({"ms": ms(self.started), "slot": at}));
                self.slot = Some(slot);
            }
            // Where the page laid the chats in panes out (none: one again); the window has two.
            PaneApp::Slots(all) => {
                let at = all.as_ref().map(|s| {
                    s.iter()
                        .map(|r| r.map(|r| json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h})))
                        .collect::<Vec<_>>()
                });
                report("chat_slots", json!({"ms": ms(self.started), "slots": at}));
                self.slots = all;
                cx.notify();
            }
            // "Yazı boyutu" as the hub keeps it: every page drawn at it over 13 (the registry's
            // default), the chats' places with them.
            PaneApp::FontSize(px) => {
                let to = px as f64 / 13.0;
                if (to - zoom()).abs() > f64::EPSILON {
                    self.set_zoom(to, cx);
                }
                report(
                    "font_size",
                    json!({"ms": ms(self.started), "px": px, "zoom": to}),
                );
            }
            // The layout bar's "Izgara", "Yığın" or "Odak": as ⌥⌘1, ⌥⌘2, ⌥⌘3; its "Böl": as ⌘\.
            PaneApp::Layout(layout) => {
                self.set_layout(panes::Layout::parse(layout.name()).unwrap_or_default());
                cx.notify();
            }
            PaneApp::Split => {
                self.split_wanted = true;
                cx.notify();
            }
            // v2's command bar (the page's ⌘K, ⌘⇧P, F1, the top bar's button): the key table's
            // `palette.open`, as the chord gives it, so the page and the key take one way. The
            // palette itself is gymy0f's; until then that is the `action` line only.
            PaneApp::Palette(prefix) => {
                let args = prefix.map(|p| json!({"prefix": p}));
                self.focus_action_from("palette.open", args.as_ref(), "shell", window);
                cx.notify();
            }
            // A pane's head: "Yan sohbeti kapat" / "Bölmeyi kapat" (that one goes), "Odakta aç",
            // a click in it.
            PaneApp::Pane { op, chat } => {
                let shown = self.chat.as_ref().is_some_and(|c| c.chat == chat);
                match op {
                    // The shown one's: its pane goes, the next one is shown (as ⌘W).
                    fa_shell_pane::PaneOp::Close if shown => {
                        self.close_pane();
                        cx.notify();
                        return;
                    }
                    fa_shell_pane::PaneOp::Close => {
                        self.beside
                            .retain(|p| p.chat().is_none_or(|c| c.chat != chat));
                    }
                    // "Odakta aç": that one alone (focus); in focus already, the grid again.
                    fa_shell_pane::PaneOp::Expand => {
                        let back = shown && self.layout == panes::Layout::Focus;
                        if !shown {
                            let _ = self.to_shell.send(ShellIn::Show(chat.clone()));
                        }
                        self.set_layout(if back {
                            panes::Layout::Grid
                        } else {
                            panes::Layout::Focus
                        });
                        cx.notify();
                        return;
                    }
                    // A click in a pane's head or a stack's strip not shown: that one is shown
                    // where it is and takes the keyboard; the panes stay.
                    fa_shell_pane::PaneOp::Focus => {
                        if !shown {
                            report("pane_focus", json!({"ms": ms(self.started), "chat": chat}));
                            let _ = self.to_shell.send(ShellIn::Show(chat));
                        }
                        cx.notify();
                        return;
                    }
                }
                report(
                    "chat_side",
                    json!({"ms": ms(self.started), "chat": null, "panes": self.pane_chats()}),
                );
                cx.notify();
            }
            PaneApp::Dialog => {
                report("new_agent_dialog", json!({"ms": ms(self.started)}));
                if let Some(sh) = self.smoke_shell.as_mut() {
                    sh.dialog = true;
                }
            }
            PaneApp::Started { chat, start } => {
                report(
                    "chat_started",
                    json!({"chat": chat, "folder": start.folder}),
                );
                self.status.clear();
                self.hub.ask(ToHub::KeepLast(faustian_app::last::Last {
                    chat,
                    account: start.account,
                    folder: start
                        .folder
                        .unwrap_or_else(|| app_folder().display().to_string()),
                }));
            }
            PaneApp::StartFailed(why) => {
                report("chat_start_failed", json!({"why": why}));
                self.status = format!(
                    "{}: {why}",
                    lang::say("sohbet başlamadı", "the chat did not start")
                );
            }
            // The shown chat was closed or deleted: its island goes.
            PaneApp::Hide(chat) => {
                if self.chat.as_ref().is_some_and(|c| c.chat == chat) {
                    self.chat = None;
                    self.shown = None;
                    report("chat_hidden", json!({"ms": ms(self.started), "chat": chat}));
                }
                // Beside it, or the one ⌘\ would put there: gone with it.
                let was = self.beside.len();
                self.beside
                    .retain(|p| p.chat().is_none_or(|c| c.chat != chat));
                if self.beside.len() != was {
                    report(
                        "chat_side",
                        json!({"ms": ms(self.started), "chat": null, "panes": self.pane_chats()}),
                    );
                }
                if self.before.as_deref() == Some(chat.as_str()) {
                    self.before = None;
                }
            }
            // A call on a chat was answered. The shell page says a refusal, read out: a rename's
            // in its rename box (which waits for the answer either way), any other in an alert
            // line. Neither goes to the top bar's status line, nor shows the op's name.
            PaneApp::Called {
                method,
                chat,
                error,
            } => {
                report(
                    "chat_call",
                    json!({"method": method, "chat": chat, "error": error}),
                );
                let answer = if method == "chat.rename" {
                    Some(shell::rename_answer(&chat, error.as_deref()))
                } else {
                    error
                        .as_deref()
                        .map(|why| shell::call_refused(method, &chat, why))
                };
                if let (Some(answer), Some(shell)) = (answer, &self.shell) {
                    shell.island.post(&answer.to_page_script());
                }
            }
            // "Giriş yap": the pane shows the hub's sign-in command in the dialog, on a line to
            // copy; and the drawer opens on the terminal the hub opens for the sign-in
            // (`accounts.signIn`, through `term::run`). The keyboard goes there.
            PaneApp::SignIn(account) => {
                report(
                    "sign_in",
                    json!({"ms": ms(self.started), "account": account}),
                );
                if !self.term.as_ref().is_some_and(|t| t.open) {
                    self.toggle_drawer(window, cx);
                } else if self.term.as_ref().is_some_and(|t| t.page.ready) {
                    self.focus_state.focus_term();
                }
                if let Some(t) = &self.term {
                    let _ = t.to_pane.send(term::PageIn::SignIn(account));
                }
            }
            // "Klasör seç…" (or ⌘O in the dialog): the system's folder picker; what it gives goes
            // to the pane ([`Self::folder_picked`]). Under the test driver no panel opens: the
            // driver's `folder.pick` gives the folder instead.
            // The new agent dialog's "+ Dosya ya da görsel ekle": the system's file picker, as
            // for the chat page's "+"; what it gives goes to the shell pane.
            PaneApp::PickFiles => {
                report(
                    "pick_files",
                    json!({"ms": ms(self.started), "for": "shell"}),
                );
                self.pick_for_shell = true;
                open_file_picker(cx);
            }
            PaneApp::PickFolder => {
                report("pick_folder", json!({"ms": ms(self.started)}));
                if !drive::active() {
                    let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
                        files: false,
                        directories: true,
                        multiple: false,
                        prompt: Some(lang::say("Seç", "Choose").into()),
                    });
                    cx.spawn(async move |this, cx| {
                        let path = match paths.await {
                            Ok(Ok(Some(paths))) => paths.into_iter().next(),
                            _ => None,
                        };
                        let _ = this.update(cx, |w, _| {
                            w.folder_picked(path.map(|p| p.display().to_string()))
                        });
                    })
                    .detach();
                }
            }
        }
        cx.notify();
    }

    /// The window became the active one (the driver's `window.activated` under test, where the
    /// window is never activated): the shell pane reads the accounts again, so a sign-in made
    /// meanwhile shows (the first screen, the new agent dialog).
    pub(crate) fn activated(&mut self) {
        report("accounts_read", json!({"ms": ms(self.started)}));
        let _ = self.to_shell.send(ShellIn::Accounts);
    }

    /// The folder picked for a new agent (none when the picker was closed): the pane lists it
    /// in the dialog and picks it, so `agent.start` gets it as the chat's folder.
    pub(crate) fn folder_picked(&mut self, path: Option<String>) {
        report("folder_picked", json!({"path": path}));
        let _ = self.to_shell.send(ShellIn::Folder(path));
    }

    /// The paths picked with the chat page's "+", or the new agent dialog's (none when the
    /// picker was closed: the page is told nothing): that pane keeps each file there by its path
    /// for the next message (the dialog's: its first) and tells the page; a folder, or a path
    /// with nothing there, is refused.
    pub(crate) fn files_picked(&mut self, paths: Vec<String>) {
        let to = match (self.pick_for_shell, &self.pick_for) {
            (true, _) => "shell",
            (false, Some(_)) => "side",
            (false, None) => "chat",
        };
        report("files_picked", json!({"count": paths.len()}));
        if !paths.is_empty() {
            self.files_given(to, paths);
        }
    }

    /// Files picked or dropped for the shell page's new agent dialog (`to` "shell"), the
    /// chat page (`to` "chat") or the chat page beside it (`to` "side"), by their path: each
    /// is looked at here ([`fa_chat_pane::attach::found`]: a folder, or nothing there, is
    /// refused) and that pane keeps them and tells its page (`attach.added`).
    fn files_given(&mut self, to: &str, paths: Vec<String>) {
        match to {
            "shell" => {
                let _ = self.to_shell.send(ShellIn::Files(found_files(paths)));
            }
            // The pane beside that opened the picker (the first one beside, for the driver).
            "side" => {
                let pick = self.pick_for.clone();
                let c = self
                    .beside
                    .iter()
                    .filter_map(Pane::chat)
                    .find(|c| pick.as_ref().is_none_or(|k| *k == c.chat));
                if let Some(c) = c {
                    Self::files_given_to(c, paths);
                }
            }
            _ => {
                if let Some(c) = &self.chat {
                    Self::files_given_to(c, paths);
                }
            }
        }
    }

    /// [`Self::files_given`] for this chat island's pane.
    fn files_given_to(c: &ChatIsland, paths: Vec<String>) {
        let _ = c.to_pane.send(PageIn::Picked(found_files(paths)));
    }

    /// A chat island's page, bound to `chat_key`, its `sys.init.state` `saved`.
    fn chat_page(
        chat_key: &str,
        saved: Option<serde_json::Value>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> Option<Page> {
        match Page::open(chat::KIND, chat_spec(), window, cx) {
            Ok(mut page) => {
                page.bridge.set_bind(Some(chat_key), None);
                page.bridge.set_state(saved);
                // The app's chords are the app's in this web view too.
                focus_glue::reserve(&page.island);
                Some(page)
            }
            Err(e) => {
                report(
                    "error",
                    json!({"stage": "chat island", "msg": e.to_string()}),
                );
                None
            }
        }
    }

    /// A chat island for `chat_key`: its page, and its pane on the hub thread.
    fn chat_island(
        &mut self,
        chat_key: &str,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> Option<ChatIsland> {
        let page = Self::chat_page(chat_key, None, window, cx)?;
        let (to_pane, page_rx) = tmpsc::unbounded_channel();
        let (post, posts) = tmpsc::unbounded_channel();
        self.hub.ask(ToHub::Live {
            chat: chat_key.to_string(),
            page: page_rx,
            post,
        });
        Some(ChatIsland {
            page: Some(page),
            saved: None,
            freezing: None,
            asleep_at: None,
            chat: chat_key.to_string(),
            to_pane,
            posts,
            seen: Seen::default(),
        })
    }

    /// The panes' chats in the order they are laid out ([`AppWindow::order`]): those still in
    /// it in its order, then any new one (a split's) after them.
    fn pane_chats(&self) -> Vec<String> {
        let open: Vec<String> = self
            .chat
            .iter()
            .chain(self.beside.iter().filter_map(Pane::chat))
            .map(|c| c.chat.clone())
            .collect();
        let mut out: Vec<String> = self
            .order
            .iter()
            .filter(|o| open.contains(o))
            .cloned()
            .collect();
        for c in open {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    /// The shell pane hears which chats are side by side when that changed (a split, a swap,
    /// one gone), so its page lays them out under their heads; with one again, its places go.
    /// It lays out two in a grid (h5mf9j's page); more, or another layout, it is not told of
    /// yet: it shows the shown chat alone and the window lays the panes out ([`Self::places`]).
    fn tell_panes(&mut self) {
        self.order = self.pane_chats();
        let mut chats = self.order.clone();
        if chats.len() < 2 {
            chats.clear();
        }
        let now = (
            chats,
            self.chat.as_ref().map(|c| c.chat.clone()),
            self.layout,
        );
        if now == self.panes_told {
            return;
        }
        if now.0.is_empty() {
            self.slots = None;
        }
        self.panes_told = now.clone();
        let _ = self.to_shell.send(ShellIn::Panes {
            chats: now.0,
            focused: now.1,
            layout: fa_shell_pane::Layout::of(now.2.as_str()).unwrap_or_default(),
        });
    }

    /// The panes and their layout are kept when they changed ([`ToHub::KeepPanes`]), so that
    /// the next start lays them out again ([`FromHub::Panes`]). Not while no chat is shown: the
    /// window closing, or the app starting before the kept ones came back.
    fn keep_panes(&mut self) {
        let focused = self.chat.as_ref().map(|c| c.chat.clone());
        let now = (self.pane_chats(), self.layout, focused);
        if now.0.is_empty() || now == self.kept_told {
            return;
        }
        self.kept_told = now.clone();
        self.hub.ask(ToHub::KeepPanes {
            chats: now.0,
            layout: now.1,
            focused: now.2,
        });
    }

    /// ⌘\ (`pane.split`, carried out with the tick after it): the chat shown before the one
    /// shown now gets a pane of its own after the others. Nothing without a chat shown, or
    /// with no other chat shown before, or with that one in a pane already (said in the status
    /// line); with `ui.maxPanes` already, the layout is the stack instead (design/'s rule: the
    /// seventh pane makes it a stack, the seventh with the limit's default).
    fn split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.pane_chats();
        let other = self
            .before
            .clone()
            .filter(|b| self.chat.is_some() && !shown.contains(b));
        match other {
            Some(_) if shown.len() >= self.sleep.max_panes() => {
                self.layout = panes::Layout::Stack;
                report(
                    "chat_side",
                    json!({"ms": ms(self.started), "chat": null, "why": "limit",
                        "layout": self.layout.as_str(), "panes": shown}),
                );
            }
            Some(chat) => {
                if let Some(c) = self.chat_island(&chat, window, cx) {
                    self.beside.push(Pane::Chat(c));
                    report(
                        "chat_side",
                        json!({"ms": ms(self.started), "chat": chat, "panes": self.pane_chats()}),
                    );
                }
            }
            None => {
                report(
                    "chat_side",
                    json!({"ms": ms(self.started), "chat": null, "why": "nothing"}),
                );
                self.status = lang::say(
                    "yanına açılacak başka sohbet yok",
                    "no other chat to open beside it",
                )
                .into();
            }
        }
        cx.notify();
    }

    /// ⌘W (`pane.close`) while the window is split: the shown chat's pane goes; the next one is
    /// shown (the shell page shows it too). True when it went; with one pane the window closes
    /// instead.
    pub(crate) fn close_pane(&mut self) -> bool {
        if self.beside.is_empty() {
            return false;
        }
        // The pane after it in the layout's order (before it, for the last) is focused.
        let order = self.pane_chats();
        let shown = self.chat.as_ref().map(|c| c.chat.as_str());
        let at = order.iter().position(|o| Some(o.as_str()) == shown);
        let to = at.and_then(|i| {
            order
                .get(i + 1)
                .or(i.checked_sub(1).and_then(|j| order.get(j)))
        });
        let i = to
            .and_then(|t| {
                self.beside
                    .iter()
                    .position(|p| p.chat().is_some_and(|c| c.chat == *t))
            })
            .unwrap_or(0);
        let Pane::Chat(next) = self.beside.remove(i);
        let gone = self.chat.replace(next).map(|c| c.chat.clone());
        let next = self.chat.as_ref().map(|c| c.chat.clone());
        self.before = gone.clone();
        self.shown = None;
        if let Some(next) = &next {
            self.hub.ask(ToHub::Shown(next.clone()));
            let _ = self.to_shell.send(ShellIn::Show(next.clone()));
        }
        self.focus_state.page_changed();
        self.focus_state.focus_chat();
        report(
            "chat_side",
            json!({"ms": ms(self.started), "chat": null, "closed": gone, "panes": self.pane_chats()}),
        );
        true
    }

    /// ⌥⌘1 / ⌥⌘2 / ⌥⌘3 (`layout.set {mode}`): the panes laid out as a grid, a stack or one in
    /// focus. With more panes than `ui.maxPanes` (the limit lowered since they opened), the
    /// grid is the stack: none of them closes, and only the shown one is drawn whole.
    pub(crate) fn set_layout(&mut self, layout: panes::Layout) {
        let limit = layout == panes::Layout::Grid && self.over_limit();
        self.layout = if limit { panes::Layout::Stack } else { layout };
        report(
            "pane_layout",
            json!({"ms": ms(self.started), "layout": self.layout.as_str(),
                "panes": self.pane_chats(), "why": limit.then_some("limit")}),
        );
    }

    /// More panes open than `ui.maxPanes` now.
    pub(super) fn over_limit(&self) -> bool {
        self.pane_chats().len() > self.sleep.max_panes()
    }

    fn open_chat(&mut self, chat_key: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The top bar's crumb: the hub thread reads the chat's project and branch.
        self.shown = None;
        self.hub.ask(ToHub::Shown(chat_key.to_string()));
        if let Some(island) = self.chat_island(chat_key, window, cx) {
            self.chat = Some(island);
            self.status.clear();
            // The island shows another page: what the old one said about focus is gone.
            self.focus_state.page_changed();
        }
    }

    /// Freezes the chat island (the test driver's `chat.freeze`; Ü0 has no other trigger): the
    /// page is told it freezes and saves its draft, then its web view goes ([`ChatIsland::
    /// freeze_step`]); the pane keeps following the chat. False when there is no live chat page.
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn freeze_chat(&mut self) -> bool {
        let Some(c) = self.chat.as_mut() else {
            return false;
        };
        let Some(page) = c.page.as_mut().filter(|_| c.freezing.is_none()) else {
            return false;
        };
        // The state the page saves now, not one from before; that one kept in case it does not
        // answer in time.
        c.saved = page.bridge.state().cloned();
        page.bridge.set_state(None);
        let env = Envelope::event("sys.visibility", Some(json!({ "state": "freezing" })));
        page.island.post(&env.to_page_script());
        c.freezing = Some(Instant::now());
        report("chat_freezing", json!({"ms": ms(self.started)}));
        true
    }

    /// Makes a frozen chat island again (the driver's `chat.thaw`): a new page, bound to the
    /// same chat and given what the old one saved; its `sys.ready` gets the whole chat from the
    /// same pane. False when the chat is not frozen.
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn thaw_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(c) = self.chat.as_mut().filter(|c| c.page.is_none()) else {
            return false;
        };
        let Some(page) = Self::chat_page(&c.chat, c.saved.take(), window, cx) else {
            return false;
        };
        c.page = Some(page);
        // A new page in the island: it gets the keyboard again when it is ready.
        self.focus_state.page_changed();
        report("chat_thawed", json!({"ms": ms(self.started)}));
        cx.notify();
        true
    }

    /// A page the host gave up (it never asked for its first file). The first time the window
    /// makes that island anew by itself ([`AppWindow::remake_page`]): a new web view started
    /// every time one had stayed silent, and loading the page again never helped. When the
    /// new one is given up too, the window says so ([`AppWindow::page_failed`]) instead of an
    /// empty pane under "yükleniyor".
    fn watch_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let started = self.started;
        let shell = self.shell.as_mut().is_some_and(|p| p.watch(started));
        let chat = self
            .chat
            .as_mut()
            .and_then(|c| c.page.as_mut())
            .is_some_and(|p| p.watch(started));
        let mut failed = None;
        for (n, kind) in [(0, shell::KIND), (1, chat::KIND)] {
            if ![shell, chat][n] || self.remake_page(n, kind, window, cx) {
                continue;
            }
            report(
                "island_gave_up",
                json!({"ms": ms(started), "island": kind, "remade": self.remade[n]}),
            );
            // The shell's failure is the bigger one (the whole window is its page).
            failed = failed.or(Some(kind));
        }
        let Some(failed) = failed else {
            return;
        };
        // The shell's failure stays said.
        if self.page_failed != Some("shell") {
            self.page_failed = Some(failed);
        }
        self.status = lang::say("sayfa açılamadı", "the page did not open").into();
        self.say_page_failure();
        cx.notify();
    }

    /// The island of `kind` whose page the host gave up is made anew, once: false when it is
    /// itself one the window made anew (or it could not be made), and the user is told. A page
    /// left behind with its island thread ([`Island::left_behind`]) is made anew whatever it
    /// was, without using up that once.
    fn remake_page(
        &mut self,
        n: usize,
        kind: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A page given up only because its island thread was left for another page (Windows):
        // not its own failure, so its one try is not used up by it.
        let Some((remade, left_behind)) = self
            .page_of(kind)
            .map(|p| (p.remade, p.island.left_behind()))
        else {
            return false;
        };
        if remade && !left_behind {
            return false;
        }
        self.open_again(kind, window, cx);
        let Some(p) = self.page_of(kind) else {
            return false;
        };
        p.remade = remade || !left_behind;
        self.remade[n] += 1;
        report(
            "island_remade",
            json!({"ms": ms(self.started), "island": kind, "n": self.remade[n]}),
        );
        true
    }

    /// The page of `kind` (`shell` or `chat`), if there is one now.
    fn page_of(&mut self, kind: &str) -> Option<&mut Page> {
        match kind {
            shell::KIND => self.shell.as_mut(),
            _ => self.chat.as_mut().and_then(|c| c.page.as_mut()),
        }
    }

    /// Tells the shell page where the hub is ([`hub::hub_status_msg`]) once it is ready, and
    /// again each time that changes: the rail draws it.
    fn say_hub_state(&mut self) {
        let status = hub::hub_status(self.hub_state.as_ref());
        if self.hub_said.as_ref() == Some(&status) {
            return;
        }
        let Some(shell) = self.shell.as_ref().filter(|p| p.ready) else {
            return;
        };
        shell
            .island
            .post(&hub::hub_status_msg(&status).to_page_script());
        report(
            "hub_status_said",
            json!({"ms": ms(self.started), "status": status}),
        );
        self.hub_said = Some(status);
    }

    /// keymap.json does not read: the line under the top bar says where, and the shell page's
    /// alert region reads it out. It reads again: the line said before (`before`) goes.
    fn say_keys_notice(&mut self, before: Option<&str>) {
        match self.focus_state.keys_notice().map(str::to_string) {
            Some(text) => {
                if let Some(shell) = self.shell.as_ref().filter(|p| p.ready) {
                    let alert = faustian_app::focus::alert_msg(&text);
                    shell.island.post(&alert.to_page_script());
                }
                self.status = text;
            }
            None => {
                if before.is_some_and(|b| self.status == b) {
                    self.status.clear();
                }
            }
        }
    }

    /// The line under the top bar, said to a screen reader as it appears: the window's own
    /// elements are in no accessibility tree. The shell page says it in its alert region when
    /// it is there (a chat's page did not open); with no shell page, macOS is asked to announce
    /// it (`mac::announce`), and on Linux and Windows nothing says it yet.
    fn say_page_failure(&self) {
        let Some(kind) = self.page_failed else {
            return;
        };
        let text = page_failure_text(kind);
        let by = match self.shell.as_ref().filter(|p| p.ready && kind != "shell") {
            Some(shell) => {
                let alert = faustian_app::focus::alert_msg(text);
                shell.island.post(&alert.to_page_script());
                "page"
            }
            #[cfg(target_os = "macos")]
            None if crate::mac::announce::say(text) => "system",
            None => "nothing",
        };
        report("announced", json!({"text": text, "by": by}));
    }

    /// "Yeniden dene" under a page the host gave up: that island is made again (a new web
    /// view, the same page; the chat's bound to the same chat). Its pane waits for the new
    /// page's `sys.ready` as it waited for the old one's.
    fn retry_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.page_failed.take() else {
            return;
        };
        report(
            "island_retried",
            json!({"ms": ms(self.started), "island": kind}),
        );
        self.status.clear();
        self.open_again(kind, window, cx);
    }

    /// A new island in place of the one of `kind` (`shell` or `chat`): a new web view, the
    /// same page; the chat's bound to the same chat, with what the old page saved (its draft).
    fn open_again(&mut self, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if kind == shell::KIND {
            self.shell = None;
            match Page::open(shell::KIND, shell_spec(), window, cx) {
                Ok(p) => {
                    focus_glue::reserve(&p.island);
                    self.shell = Some(p);
                }
                Err(e) => {
                    report("error", json!({"stage": "island", "msg": e.to_string()}));
                    self.status =
                        lang::say("sayfa açılamadı", "the page could not be opened").into();
                }
            }
        } else if let Some(c) = self.chat.as_mut() {
            // What the old page saved last (its draft, saved as it changes) goes to the new
            // one, as a thawed page gets it: the draft the page sends the pane a second after
            // the last key may never come (the old page and what it sends go now).
            let saved = c
                .page
                .take()
                .and_then(|p| p.bridge.state().cloned())
                .or_else(|| c.saved.take());
            c.page = Self::chat_page(&c.chat, saved, window, cx);
            self.focus_state.page_changed();
        }
        cx.notify();
    }

    /// Asks the close question when an agent is at work (the hub says how many, within
    /// [`faustian_app::leave::ASK_WAIT`]); true while it is asked, so the close waits for its
    /// answer. False: close now (nothing at work, no answer, or the quit was allowed).
    fn ask_before_leaving(&mut self, cx: &mut Context<Self>) -> bool {
        use faustian_app::leave;
        if self.leaving.is_some() {
            return true;
        }
        if self.closed || leave::quit_allowed() {
            return false;
        }
        let working = self.hub.asker().working(leave::ASK_WAIT);
        if leave::on_quit(false, false, working) == leave::Quit::Now {
            return false;
        }
        let working = working.unwrap_or(0);
        report(
            "leave_asked",
            json!({"ms": ms(self.started), "working": working}),
        );
        self.leaving = Some(Leaving {
            working,
            focused: false,
        });
        cx.notify();
        true
    }

    /// The window's close button: true closes it (the hub is told), false keeps it while the
    /// close question is asked.
    pub(crate) fn close_button(&mut self, cx: &mut Context<Self>) -> bool {
        if self.ask_before_leaving(cx) {
            return false;
        }
        self.closing();
        true
    }

    /// A close from a menu, a chord (⌘W, ⌘Q) or the Dock's "Çık" held back for it: the window
    /// closes, after the question when an agent is at work.
    pub(crate) fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ask_before_leaving(cx) {
            self.close(window);
        }
    }

    /// Each tick: a close wanted from a menu or a chord, a quit the Dock asked for (macOS), and
    /// the question's keyboard.
    fn leave_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.close_wanted) || faustian_app::leave::take_quit_asked() {
            self.request_close(window, cx);
        }
        if let Some(l) = self.leaving.as_mut()
            && !std::mem::replace(&mut l.focused, true)
        {
            let working = l.working;
            window.focus(&self.leave_stops[0], cx);
            // The question is the window's own, in no accessibility tree: it is said as it
            // opens, with the button that has the keyboard.
            let line = faustian_app::leave::working_line(working, lang::turkish());
            let asked = format!("{line} {} {}", leave_more(), leave_button(Leave::ALL[0]));
            self.say_line("leave", &asked);
        }
    }

    /// The close question's answer.
    fn leave(&mut self, answer: Leave, window: &mut Window, cx: &mut Context<Self>) {
        if self.leaving.take().is_none() {
            return;
        }
        report(
            "leave_chosen",
            json!({"ms": ms(self.started), "choice": answer.name()}),
        );
        match answer {
            Leave::Finish => self.close(window),
            Leave::Stop => {
                self.stop_all = true;
                self.close(window);
            }
            // Back as it was; the keyboard goes back to the window's ring, to the stop or
            // the page that had it before the question.
            Leave::Cancel => {
                window.focus(&self.focus_state.root, cx);
                self.focus_state.focus_again();
                cx.notify();
            }
        }
    }

    /// The close question's keys: Enter and Space press the button that has the keyboard
    /// ("Arka planda bitsin" at first), Escape is "Vazgeç", Tab and Shift+Tab go round them.
    fn leave_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self
            .leave_stops
            .iter()
            .position(|h| h.is_focused(window))
            .unwrap_or(0);
        let ks = &event.keystroke;
        match ks.key.as_str() {
            "enter" | "space" => self.leave(Leave::ALL[at], window, cx),
            "escape" => self.leave(Leave::Cancel, window, cx),
            "tab" => {
                let next = if ks.modifiers.shift { at + 2 } else { at + 1 } % 3;
                window.focus(&self.leave_stops[next % 3], cx);
                self.say_line("leave", &leave_button(Leave::ALL[next % 3]));
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Whether the hub does not take this window as its proven one (plan/19-pencere-kaniti-tr.md
    /// §2c): it did not start the hub, so the owner's work is not open to it. The window says
    /// so under the top bar, with "Ajanları durdurup hub'ı yeniden başlat".
    pub(crate) fn unproven(&self) -> bool {
        !self.restarting
            && !self.rejoining
            && matches!(
                self.hub_state,
                Some(FromHub::Ready {
                    proven_ui: false,
                    ..
                })
            )
    }

    /// "Ajanları durdurup hub'ı yeniden başlat" (its button, or Enter on its stop): asks first,
    /// saying how many agents work (the hub says, within [`faustian_app::leave::ASK_WAIT`]; 0
    /// when it does not).
    pub(crate) fn ask_restart(&mut self, cx: &mut Context<Self>) {
        if !self.unproven() || self.restart_asked.is_some() || self.closed {
            return;
        }
        let working = self
            .hub
            .asker()
            .working(faustian_app::leave::ASK_WAIT)
            .unwrap_or(0);
        report(
            "restart_asked",
            json!({"ms": ms(self.started), "working": working}),
        );
        self.restart_asked = Some(RestartAsk {
            working,
            focused: false,
        });
        cx.notify();
    }

    /// Each tick: the restart question's keyboard as it opens, said with its line.
    fn restart_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(r) = self.restart_asked.as_mut()
            && !std::mem::replace(&mut r.focused, true)
        {
            let working = r.working;
            window.focus(&self.restart_stops[0], cx);
            let line = faustian_app::leave::working_line(working, lang::turkish());
            let asked = format!(
                "{line} {} {}",
                restart_more(),
                said_button(Restart::ALL[0].label())
            );
            self.say_line("restart", &asked);
        }
    }

    /// The restart question's answer: "Durdur ve yeniden başlat" stops the hub
    /// ([`ToHub::Restart`]), and only that; "Vazgeç" leaves everything as it was.
    fn restart(&mut self, answer: Restart, window: &mut Window, cx: &mut Context<Self>) {
        if self.restart_asked.take().is_none() {
            return;
        }
        report(
            "restart_chosen",
            json!({"ms": ms(self.started), "choice": answer.name()}),
        );
        if answer == Restart::Stop {
            self.restarting = true;
            self.hub.ask(ToHub::Restart);
        }
        window.focus(&self.focus_state.root, cx);
        self.focus_state.focus_again();
        cx.notify();
    }

    /// The restart question's keys: Enter and Space press the button that has the keyboard
    /// ("Durdur ve yeniden başlat" at first), Escape is "Vazgeç", Tab and Shift+Tab go round.
    fn restart_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self
            .restart_stops
            .iter()
            .position(|h| h.is_focused(window))
            .unwrap_or(0);
        match event.keystroke.key.as_str() {
            "enter" | "space" => self.restart(Restart::ALL[at], window, cx),
            "escape" => self.restart(Restart::Cancel, window, cx),
            "tab" => {
                let next = (at + 1) % 2;
                window.focus(&self.restart_stops[next], cx);
                self.say_line("restart", &said_button(Restart::ALL[next].label()));
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The window is closing: asks the hub to stop if idle and closes the connection, waiting
    /// a little for it (the process ends right after the window).
    fn closing(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        // The window goes: a quit after it asks nothing (macOS: the last window closed).
        faustian_app::leave::allow_quit();
        self.leaving = None;
        self.keep_place();
        self.hub.ask(if self.stop_all {
            ToHub::CloseStopping
        } else {
            ToHub::Close
        });
        let until = Instant::now() + CLOSE_WAIT;
        // What the hub said to stopping (it stays up with an agent at work or another client),
        // on the closed line.
        let mut stop = None;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match self.hub.recv_timeout(left) {
                Some(FromHub::Closed(said)) => {
                    stop = said;
                    break;
                }
                None => break,
                Some(_) => {}
            }
        }
        report("closed", json!({"ms": ms(self.started), "hubStop": stop}));
    }

    /// Keeps where the window is, so that it opens there next time.
    fn keep_place(&self) {
        let (Some(p), Some(root)) = (self.place, data_root()) else {
            return;
        };
        match place::save(&root, &p) {
            Ok(()) => report(
                "place_kept",
                json!({"x": p.x, "y": p.y, "w": p.w, "h": p.h, "maximized": p.maximized}),
            ),
            Err(e) => report("error", json!({"stage": "place", "msg": e.to_string()})),
        }
    }

    /// Closes the window as its close button would (a smoke run that is done, the driver's
    /// `close`).
    pub(crate) fn close(&mut self, window: &mut Window) {
        self.closing();
        window.remove_window();
    }

    /// `--smoke`: done when the shell is ready and the hub answered; exit 1 without a hub.
    fn smoke_done(&self, cx: &mut Context<Self>) {
        if !self.smoke || !self.shell.as_ref().is_some_and(|p| p.ready) {
            return;
        }
        match &self.hub_state {
            Some(FromHub::Ready { .. }) => {
                faustian_app::leave::allow_quit();
                cx.quit()
            }
            // GPUI's quit would end the process with 0.
            Some(FromHub::Failed { .. }) => std::process::exit(1),
            _ => {}
        }
    }
}

/// Where a new chat's agent works when no folder is picked: the home folder
/// ([`faustian_app::chat_folder`]), not the folder the app was started in.
fn app_folder() -> std::path::PathBuf {
    faustian_app::chat_folder(faustian_link::discover::home_from_env())
}

/// The data root, as the hub thread has it (`FAUSTIAN_HOME`, else the home folder's).
fn data_root() -> Option<std::path::PathBuf> {
    faustian_hub_life::Root::from_env().map(|r| r.path().to_path_buf())
}

/// Where the window opens: where it was when it last closed, if that still fits a display
/// ([`faustian_app::place`]); else 1280 × 800 in the middle of the screen (v2's pages keep
/// their third column, the history's card or a chat's panel, beside the others from 1120 px;
/// below that the panel is a row of its own under the chat). Either is
/// [fitted](place::Place::fit) to the visible part of its display, title bar included: on a
/// small screen the window opens smaller rather than past its edge.
pub fn opening_bounds(cx: &gpui::App) -> gpui::WindowBounds {
    let rect = |b: gpui::Bounds<gpui::Pixels>| -> place::Display {
        (
            f32::from(b.origin.x),
            f32::from(b.origin.y),
            f32::from(b.size.width),
            f32::from(b.size.height),
        )
    };
    // The system can fail to list its displays (macOS's display list comes back empty while
    // the displays change, a display being plugged in): the primary one is still known, and a
    // kept place is checked against it rather than taken wherever it is.
    let displays = place::known(
        cx.displays().iter().map(|d| rect(d.bounds())).collect(),
        cx.primary_display().map(|d| rect(d.bounds())),
    );
    let areas: Vec<place::Display> = cx
        .displays()
        .iter()
        .map(|d| rect(d.visible_bounds()))
        .collect();
    let primary = cx.primary_display().map(|d| rect(d.visible_bounds()));
    let p = match data_root().and_then(|root| place::load(&root, &displays)) {
        Some(p) => match p.area(&areas).or(primary) {
            Some(area) => p.fit(area),
            None => p,
        },
        None => match primary {
            Some(area) => place::Place::first(area),
            None => place::Place {
                x: 0.0,
                y: 0.0,
                w: place::FIRST_W,
                h: place::FIRST_H,
                maximized: false,
            },
        },
    };
    let bounds = gpui::Bounds::new(gpui::point(px(p.x), px(p.y)), gpui::size(px(p.w), px(p.h)));
    if p.maximized {
        gpui::WindowBounds::Maximized(bounds)
    } else {
        gpui::WindowBounds::Windowed(bounds)
    }
}

/// The visible part of the display the window is on (the primary one if it is on none): what
/// its place is [fitted](place::Place::fit) to when it opens. The test driver's `window.place`
/// gives it as `screen` (only it asks: a build without the driver has no use for it).
#[cfg(feature = "automation")]
pub(crate) fn screen_of(window: &Window, cx: &gpui::App) -> Option<place::Display> {
    let b = window
        .display(cx)
        .or_else(|| cx.primary_display())?
        .visible_bounds();
    Some((
        f32::from(b.origin.x),
        f32::from(b.origin.y),
        f32::from(b.size.width),
        f32::from(b.size.height),
    ))
}

/// The window's place now, to keep (and the test driver's `window.place`).
///
/// The size is the content's, as a window is opened with: GPUI reads the window's size with
/// its title bar (macOS's 32 points), which kept as is would grow the window by that each run.
pub(crate) fn place_of(window: &Window) -> place::Place {
    let bounds = window.window_bounds();
    let b = bounds.get_bounds();
    let (frame, content) = (window.bounds().size, window.viewport_size());
    let bar_w = f32::from(frame.width) - f32::from(content.width);
    let bar_h = f32::from(frame.height) - f32::from(content.height);
    place::Place {
        x: f32::from(b.origin.x),
        y: f32::from(b.origin.y),
        w: f32::from(b.size.width) - bar_w.max(0.0),
        h: f32::from(b.size.height) - bar_h.max(0.0),
        maximized: !matches!(bounds, gpui::WindowBounds::Windowed(_)),
    }
}

pub fn ms(since: Instant) -> f64 {
    (since.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}

impl Render for AppWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.area_w = Some(f64::from(window.viewport_size().width));
        let drawn_at = format!(
            "{:?}",
            (
                window.viewport_size(),
                self.slot,
                &self.slots,
                zoom(),
                self.beside.len(),
                self.layout,
                self.term.as_ref().map(|t| t.open)
            )
        );
        if drawn_at != self.drawn_at {
            self.drawn_at = drawn_at;
            self.moved = true;
        }
        let title = self.focus_state.handle(faustian_app::focus::TITLE, cx);
        let gear = self.focus_state.handle(faustian_app::focus::GEAR, cx);
        // Hint mode: the gear's key over it (the top bar's only stop with one).
        let gear_hint = self
            .focus_state
            .hints_on()
            .then(|| self.focus_state.hint_label("settings.open"))
            .flatten();
        // The ring on a stop of the top bar once the keyboard moved focus, not before (the
        // window starts on the title) and not after a click.
        let keyed = self.focus_state.keyed;
        let ring = move |own: gpui::Rgba| if keyed { rgb(FOCUS_RING) } else { own };
        let title_text = self
            .shown
            .as_ref()
            .map_or_else(|| "Faustian".to_string(), |s| s.project.clone());
        let mark = self.shown.as_ref().map(|s| {
            // The design's `.mark`: 18 px, its letter in `--bg-0` on the project's colour.
            div()
                .size(px(18.0))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .bg(tok(faustian_app::crumb::color(&s.project)))
                .text_color(tok(T.bg_0))
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .child(faustian_app::crumb::mark(&s.project))
        });
        let branch = self.shown.as_ref().and_then(|s| s.branch.clone());
        // The hub could not be reached: what happened, what to do, and the detail (with the
        // hub log's last lines), under the top bar.
        let failure = match &self.hub_state {
            Some(FromHub::Failed { why, .. }) => Some(
                drive::tag(div(), "app.label.hub-failure".into(), why)
                    .px_3()
                    .py_2()
                    .text_xs()
                    .bg(failure_bg())
                    .text_color(failure_text())
                    .child(why.clone()),
            ),
            _ => None,
        };
        // A page the host gave up: what happened, and "Yeniden dene", under the top bar.
        // "Yeniden dene" is a stop of the keyboard's ring (`focus::RETRY`): Enter or Space
        // on it tries again (`focus_glue`'s key handler).
        let retry = self.focus_state.handle(faustian_app::focus::RETRY, cx);
        let page_failure = self.page_failed.map(|kind| {
            let why = page_failure_text(kind);
            let again = lang::say("Yeniden dene", "Try again");
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .text_xs()
                .bg(failure_bg())
                .text_color(failure_text())
                .child(drive::tag(div(), "app.label.page-failure".into(), why).child(why))
                .child(
                    drive::tag(div(), "app.button.page-retry".into(), again)
                        .track_focus(&retry)
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .border_1()
                        .border_color(tok(T.line_2))
                        .focus(move |style| style.border_color(ring(tok(T.line_2))))
                        .bg(tok(T.bg_3))
                        .text_color(tok(T.tx_1))
                        .cursor_pointer()
                        .child(again)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| this.retry_page(window, cx)),
                        ),
                )
        });
        // The close question, a band under the top bar: the pages stay in sight under it (a
        // native view would cover anything drawn over them). What works, what the two ways
        // of leaving do, and the three answers, "Arka planda bitsin" first, in v2's colours.
        let question = self.leaving.as_ref().map(|l| {
            let line = faustian_app::leave::working_line(l.working, lang::turkish());
            // The design's banner ([`band`]); the first answer the main button.
            let buttons: Vec<_> = Leave::ALL
                .iter()
                .zip(self.leave_stops.iter())
                .map(|(&answer, stop)| {
                    let label = answer.label();
                    let first = answer == Leave::Finish;
                    let (bg, text) = if first {
                        (tok(T.ember), tok(T.ember_on))
                    } else {
                        (tok(T.bg_4), tok(T.tx_1))
                    };
                    band_button(
                        drive::tag(div(), format!("app.button.leave-{}", answer.name()), label)
                            .track_focus(stop),
                        bg,
                        text,
                        first,
                    )
                    .child(label)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| this.leave(answer, window, cx)),
                    )
                })
                .collect();
            band(
                drive::tag(div(), "app.label.leave".into(), &line).child(line.clone()),
                leave_more(),
            )
            .on_key_down(cx.listener(Self::leave_key))
            .child(div().flex().flex_none().gap_2().children(buttons))
        });
        // The hub does not take this window as its proven one (plan/19-pencere-kaniti-tr.md
        // §2c): a band under the top bar says so, with "Ajanları durdurup hub'ı yeniden
        // başlat" (a stop of the keyboard's ring, `focus::RESTART`). Pressed, the band asks
        // first, saying how many agents work: "Durdur ve yeniden başlat" or "Vazgeç". While
        // the hub stops and starts again, it says so.
        let restart_stop = self.focus_state.handle(faustian_app::focus::RESTART, cx);
        let unproven = if let Some(r) = self.restart_asked.as_ref() {
            let line = faustian_app::leave::working_line(r.working, lang::turkish());
            let buttons: Vec<_> = Restart::ALL
                .iter()
                .zip(self.restart_stops.iter())
                .map(|(&answer, stop)| {
                    let label = answer.label();
                    let first = answer == Restart::Stop;
                    let (bg, text) = if first {
                        (tok(T.ember), tok(T.ember_on))
                    } else {
                        (tok(T.bg_4), tok(T.tx_1))
                    };
                    band_button(
                        drive::tag(
                            div(),
                            format!("app.button.restart-{}", answer.name()),
                            label,
                        )
                        .track_focus(stop),
                        bg,
                        text,
                        first,
                    )
                    .child(label)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| this.restart(answer, window, cx)),
                    )
                })
                .collect();
            Some(
                band(
                    drive::tag(div(), "app.label.restart".into(), &line).child(line.clone()),
                    restart_more(),
                )
                .on_key_down(cx.listener(Self::restart_key))
                .child(div().flex().flex_none().gap_2().children(buttons)),
            )
        } else if self.restarting {
            let line = restarting_line();
            Some(band(
                drive::tag(div(), "app.label.unproven".into(), line).child(line),
                unproven_more(),
            ))
        } else if self.unproven() {
            let line = unproven_line();
            let label = restart_button();
            Some(
                band(
                    drive::tag(div(), "app.label.unproven".into(), line).child(line),
                    unproven_more(),
                )
                .child(
                    band_button(
                        drive::tag(div(), "app.button.unproven-restart".into(), label)
                            .track_focus(&restart_stop),
                        tok(T.bg_4),
                        tok(T.tx_1),
                        false,
                    )
                    .child(label)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.ask_restart(cx)),
                    ),
                ),
            )
        } else {
            None
        };
        let shell_view = self.shell.as_ref().map(|p| p.island.view.clone());
        // The chat over the shell's middle column; over the whole area until the shell said
        // where; not shown while the shell has no room for it (the new agent dialog is open).
        // A frozen chat has no page, so nothing is drawn for it.
        // Split (⌘\): each pane where [`Self::places`] says, in the layout's order; one not
        // drawn has no element (its island hides).
        let places = self.places();
        let at = |r: [f64; 4], view| {
            div()
                .absolute()
                .left(px(r[0] as f32))
                .top(px(r[1] as f32))
                .w(px(r[2] as f32))
                .h(px(r[3] as f32))
                .child(view)
        };
        // A pane asleep: its last picture where it was, "duraklatıldı" over it; a click shows it
        // (it wakes as the shown one).
        let asleep = |r: [f64; 4], c: &ChatIsland, cx: &mut Context<Self>| {
            let chat = c.chat.clone();
            div()
                .absolute()
                .left(px(r[0] as f32))
                .top(px(r[1] as f32))
                .w(px(r[2] as f32))
                .h(px(r[3] as f32))
                .overflow_hidden()
                .bg(island_bg())
                .children(self.sleep.picture(&c.chat).map(|p| {
                    use gpui::StyledImage as _;
                    gpui::img(p).size_full().object_fit(gpui::ObjectFit::Fill)
                }))
                .child(
                    div()
                        .absolute()
                        .top(px(12.0))
                        .left(px(12.0))
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(tok(T.bg_3))
                        .text_xs()
                        .text_color(tok(T.tx_2))
                        .child(lang::say(sleep::LABEL.0, sleep::LABEL.1)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |w, _, _, cx| {
                        report("pane_wake_click", json!({"chat": chat}));
                        let _ = w.to_shell.send(ShellIn::Show(chat.clone()));
                        cx.notify();
                    }),
                )
        };
        let chat_view = self.chat.as_ref().and_then(|c| {
            let Some(page) = c.page.as_ref() else {
                let r = places.as_ref()?.first().copied().flatten()?;
                return Some(asleep(r, c, cx));
            };
            let view = page.island.view.clone();
            match self.slot() {
                None => Some(div().absolute().size_full().child(view)),
                Some(Some(r)) => match &places {
                    Some(p) => p.first().copied().flatten().map(|r| at(r, view)),
                    None => Some(at([r.x, r.y, r.w, r.h], view)),
                },
                Some(None) => None,
            }
        });
        let side_views: Vec<_> = places
            .iter()
            .flat_map(|p| p.iter().skip(1))
            .zip(&self.beside)
            .filter_map(|(r, pane)| {
                let r = (*r)?;
                match pane.page() {
                    Some(page) => Some(at(r, page.island.view.clone())),
                    None => Some(asleep(r, pane.chat()?, cx)),
                }
            })
            .collect();
        // The terminal drawer, under the island area, while it is open; maximised, in its place.
        let maxed = self.term.as_ref().is_some_and(|t| t.open && t.max);
        let drawer = self.term.as_ref().filter(|t| t.open).map(|t| {
            let d = div();
            let d = if maxed {
                d.flex_1()
            } else {
                d.h(px(DRAWER_H)).flex_none()
            };
            d.relative().bg(island_bg()).child(
                div()
                    .absolute()
                    .size_full()
                    .child(t.page.island.view.clone()),
            )
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(window_bg())
            .text_color(tok(T.tx_1))
            .track_focus(&self.focus_state.root)
            // Windows/Linux, the terminal reading the keys: the menu's Ctrl+N/W/Q/\ are not
            // bound here (`focus::menu_context`), so they reach `focus_key` as the program's.
            .key_context(faustian_app::focus::window_context(
                self.focus_state.in_term(),
            ))
            .on_key_down(cx.listener(Self::focus_key))
            .on_modifiers_changed(cx.listener(|this, e: &gpui::ModifiersChangedEvent, _, cx| {
                this.focus_state.modifiers(&e.modifiers);
                this.hints_apply(cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.focus_state.keyed = false),
            )
            // A click (⌘-click too) or a scroll ends hint mode, as a key does; in a page
            // focus.js says so (`key.mod`).
            .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.focus_state.hints_end();
                this.hints_apply(cx);
            }))
            .on_scroll(cx.listener(|this, _, _, cx| {
                this.focus_state.hints_end();
                this.hints_apply(cx);
            }))
            .child(
                div()
                    .h(px(TOP_BAR_HEIGHT))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(if cfg!(target_os = "macos") {
                        TRAFFIC_LIGHTS
                    } else {
                        12.0
                    }))
                    .pr_3()
                    .bg(tok(T.bg_0))
                    .border_b_1()
                    .border_color(tok(T.line_1))
                    // macOS: the top bar is the title bar, so it moves the window, and a double
                    // click does what the system's setting says (zoom or minimize).
                    .on_mouse_down(MouseButton::Left, |e, window, _| {
                        if cfg!(target_os = "macos") {
                            if e.click_count >= 2 {
                                window.titlebar_double_click();
                            } else {
                                window.start_window_move();
                            }
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .text_sm()
                            .child(
                                // The top bar's first stop: Tab and F6 land here from the
                                // island when no button is drawn. The shown chat's project
                                // with its mark (the design's `.proj`; no menu yet, so no
                                // chevron), else the app's name.
                                drive::tag(div(), "app.label.title".into(), &title_text)
                                    .track_focus(&title)
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_1()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(tok(T.bg_0))
                                    .focus(move |style| style.border_color(ring(tok(T.bg_0))))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(tok(T.tx_1))
                                    .children(mark)
                                    .child(title_text.clone()),
                            )
                            .children(branch.map(|b| {
                                // The design's `.crumb`: the branch, `--tx-2` medium.
                                drive::tag(div(), "app.label.branch".into(), &b)
                                    .text_xs()
                                    .text_color(tok(T.tx_2))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(b.clone())
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap_3()
                            .text_xs()
                            .text_color(tok(T.tx_3))
                            .children(
                                (!self.status.is_empty()).then(|| {
                                    div().text_color(tok(T.tx_2)).child(self.status.clone())
                                }),
                            )
                            .child(gear_button(&gear, ring, gear_hint, cx)),
                    ),
            )
            .children(failure)
            .children(page_failure)
            .children(question)
            .children(unproven)
            // Under a maximised drawer the pages are not drawn (their islands hide), and keep
            // their places for when it is at its height again.
            .children((!maxed).then(|| {
                div()
                    .flex_1()
                    .relative()
                    .bg(island_bg())
                    .children(shell_view)
                    .children(chat_view)
                    .children(side_views)
            }))
            .children(drawer)
            .children(drive::frame_end())
    }
}

/// The top bar's gear at its right end (the design's `ib('gear', 'Ayarlar', {kbd: '⌘,'})`,
/// `.ibtn`: 28 px, `--tx-2`, `--bg-3` under the pointer): the settings page, as ⌘, and
/// Faustian > "Ayarlar…". A stop of the keyboard's ring (`focus::GEAR`): Enter or Space on it
/// opens the page too (`focus_glue`'s key handler). Its press is its own, so it does not move
/// the window as the rest of the bar does.
fn gear_button(
    gear: &gpui::FocusHandle,
    ring: impl Fn(gpui::Rgba) -> gpui::Rgba + 'static,
    hint: Option<String>,
    cx: &mut Context<AppWindow>,
) -> impl IntoElement {
    let name = lang::say("Ayarlar", "Settings");
    drive::tag(div(), "app.button.settings".into(), name)
        .track_focus(gear)
        .relative()
        .children(hint.map(hint_badge))
        .size(px(28.0))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(faustian_tokens::radius::SM))
        .border_1()
        .border_color(tok(T.bg_0))
        .focus(move |style| style.border_color(ring(tok(T.bg_0))))
        .text_color(tok(T.tx_2))
        .hover(|style| style.bg(tok(T.bg_3)).text_color(tok(T.tx_1)))
        .cursor_pointer()
        .child(
            gpui::svg()
                .path(icons::GEAR)
                .size(px(16.0))
                .text_color(tok(T.tx_2)),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.open_settings(window, cx);
            }),
        )
}

/// Hint mode's badge over a top-bar stop (design/app/screens/ajanlar.js, state "ipucu": a
/// `.kbd` in `--focus` with `--bg-0` text, 20 px high, 11 px type), as the pages draw theirs.
fn hint_badge(text: String) -> impl IntoElement {
    drive::tag(div(), "app.label.hint".into(), &text)
        .absolute()
        .top(px(-4.0))
        .right(px(-4.0))
        .h(px(20.0))
        .px(px(6.0))
        .flex()
        .items_center()
        .rounded(px(5.0))
        .bg(rgb(FOCUS_RING))
        .text_color(tok(T.bg_0))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

#[cfg(test)]
mod tests {
    use s1_bridge::origin;

    use super::*;

    /// Split, the slot holds two panes side by side with a gap between them, each at least
    /// 360 px wide; a slot narrower than that holds the shown chat alone.
    #[test]
    fn two_chats_share_the_slot_side_by_side() {
        let split = |r| panes::grid(r, 2).map(|g| (g[0], g[1]));
        let (l, r) = split([281.0, 56.0, 1000.0, 693.0]).unwrap();
        assert_eq!(l, [281.0, 56.0, 496.0, 693.0]);
        assert_eq!(r, [785.0, 56.0, 496.0, 693.0]);
        assert_eq!(
            r[0] + r[2],
            281.0 + 1000.0,
            "the right one ends where the slot does"
        );
        let (l, r) = split([0.0, 0.0, 729.0, 10.0]).unwrap();
        assert_eq!((l[2], r[2]), (360.0, 361.0));
        assert_eq!(split([0.0, 0.0, 727.0, 10.0]), None);
    }

    /// The tick is at TICK while the window ticks often or lingers after a wake; idle, it slows
    /// to IDLE_TICK on macOS only, and stays at TICK on Windows and Linux, where nothing wakes
    /// it either.
    /// The window's own words are readable on the grounds the design gives them: the failure
    /// lines' `--err` on `--err-soft`, the close question's on `--bg-2`, its main answer's
    /// `--ember-on` on `--ember` (WCAG AA, 4.5:1).
    #[test]
    fn the_windows_words_are_readable_on_their_grounds() {
        use faustian_tokens::{contrast, over};
        let failure = over(T.err_soft, T.bg_0);
        for (what, fg, bg) in [
            ("a failure line", T.err, failure),
            ("the close question", T.tx_1, T.bg_2),
            ("the close question's detail", T.tx_2, T.bg_2),
            ("its main answer", T.ember_on, T.ember),
            ("its other answers", T.tx_1, T.bg_4),
            ("the crumb's branch", T.tx_2, T.bg_0),
        ] {
            let ratio = contrast(fg, bg);
            assert!(ratio >= 4.5, "{what}: {ratio:.2}:1");
        }
        assert_eq!(failure_bg(), tok(failure));
    }

    #[test]
    fn an_idle_tick_slows_on_macos_only() {
        assert_eq!(WAKES, cfg!(target_os = "macos"));
        assert_eq!(tick_wait(true, false), TICK);
        assert_eq!(tick_wait(false, true), TICK);
        let idle = if cfg!(target_os = "macos") {
            IDLE_TICK
        } else {
            TICK
        };
        assert_eq!(tick_wait(false, false), idle);
    }

    /// Both pages as the window hands them to the island host (the same one on every OS):
    /// each serves its own start page and not the other island's, under a CSP that lets
    /// the page connect nowhere, and navigates only inside its own origin.
    #[test]
    fn each_island_serves_its_own_page_under_a_csp_that_does_not_connect() {
        // The terminal's CSP is the island CSP with inline styles (xterm.js); the others' is
        // the island CSP as it is.
        for (kind, spec, other, own) in [
            (shell::KIND, shell_spec(), chat::KIND, origin::CSP),
            (chat::KIND, chat_spec(), shell::KIND, origin::CSP),
            (term::KIND, term_spec(), chat::KIND, term::CSP),
        ] {
            let page = fa_island_host::respond(&spec, &spec.start);
            assert_eq!(page.status().as_u16(), 200, "{}", spec.start);
            let csp = page.headers()["content-security-policy"].to_str().unwrap();
            assert!(csp.contains("connect-src 'none'"), "{kind}: {csp}");
            assert!(csp.contains("script-src 'self';"), "{kind}: {csp}");
            assert_eq!(csp, own, "{kind}");
            assert_eq!(fa_island_host::csp_of(&spec), own, "{kind}");
            let theirs = origin::start_url(other, "/index.html");
            assert_eq!(
                fa_island_host::respond(&spec, &theirs).status().as_u16(),
                404,
                "{kind} serves {theirs}"
            );
            assert!((spec.allow)(&origin::url(
                kind,
                "/index.html",
                Platform::current()
            )));
            assert!(!(spec.allow)("https://example.com/"), "{kind}");
        }
    }
}
