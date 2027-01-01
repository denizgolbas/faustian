//! What GPUI itself draws of the window (vzc23z, UI-1.28): the top bar, the bands under it and
//! a pane asleep, from a plain model ([`Skeleton`]) and the window's hooks ([`Hooks`]), so a
//! test builds every view of it without a hub, an island or a display. The rail, the panes'
//! heads, the pending list and the drawer's tabs are the shell's and the terminal's pages
//! (their own accessibility trees, `tests/a11y.rs`); the islands are native views beside these.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Div, ElementId, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, RenderImage, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled, Window,
    accesskit::{Action, Live, Role},
    div,
    prelude::FluentBuilder as _,
    px, rgb,
};

use crate::{TOP_BAR_HEIGHT, crumb, lang};

/// The top bar's colours, the design's title bar (`design/ui.css` `.titlebar`, `.crumb`,
/// `.btn`): `--bg-0` with a `--line-1` under it, the crumb `--tx-2` and `--tx-3`, a button
/// `--bg-3` with a `--line-2` edge.
pub fn tok(c: faustian_tokens::Rgba) -> gpui::Rgba {
    gpui::rgba(c.to_rgba_u32())
}
pub const T: &faustian_tokens::Palette = &faustian_tokens::DARK;
/// An island's ground until its page draws, and around it: the design's `--bg-1`, a page's
/// own ground.
pub fn island_bg() -> gpui::Rgba {
    tok(T.bg_1)
}
/// A line that says something failed, under the top bar: the design's `.tag.err`, `--err` on
/// `--err-soft` (over the window's ground, so that the line is opaque).
pub fn failure_bg() -> gpui::Rgba {
    tok(faustian_tokens::over(T.err_soft, T.bg_0))
}
pub fn failure_text() -> gpui::Rgba {
    tok(T.err)
}
/// The colour of the focus ring on a native stop.
pub const FOCUS_RING: u32 = 0xffd60a;
/// On macOS the top bar is the title bar (the app hides the system's): the window's buttons
/// sit at its left, in this much room.
pub const TRAFFIC_LIGHTS: f32 = 78.0;
/// The gear's picture (the window's asset source has it).
pub const GEAR: &str = "icons/gear.svg";

/// What a pane asleep says over its picture (Turkish, English). Not the word of an agent's
/// state: the shell page says "Uyuyor" of an agent whose process is not running, which is
/// another thing (a pane is paused whatever its agent does).
pub const ASLEEP: (&str, &str) = (
    "duraklatıldı · bellek için · tıkla, açılsın",
    "paused · to save memory · click to open",
);

/// What the window's top bar and bands show now.
pub struct Skeleton {
    /// The shown chat's project, else none ("Faustian").
    pub project: Option<String>,
    pub branch: Option<String>,
    /// The hub's state in words; empty: nothing said.
    pub status: String,
    /// The keyboard moved focus: the stops draw their ring.
    pub keyed: bool,
    /// The bands under the top bar, top to bottom.
    pub bands: Vec<Band>,
    /// The window's own words in Turkish, else English ([`lang::turkish`]).
    pub turkish: bool,
}

impl Skeleton {
    /// The top bar's first stop says this: the project, else the app's name.
    pub fn title(&self) -> &str {
        self.project.as_deref().unwrap_or("Faustian")
    }
}

/// A band under the top bar.
pub struct Band {
    pub kind: BandKind,
    pub line: String,
    /// What the line means, under it (none on the failure lines).
    pub more: Option<&'static str>,
    pub buttons: Vec<BandButton>,
    /// Something else already says the line as it appears (the shell page's alert region, or
    /// `mac::announce`): see [`live`].
    pub told: bool,
}

/// Which band it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    /// The hub could not be reached.
    HubFailure,
    /// The host gave a page up.
    PageFailure,
    /// The close question.
    Leave,
    /// The restart question.
    RestartAsked,
    /// The hub stops and starts again.
    Restarting,
    /// The hub does not take this window as its proven one.
    Unproven,
}

impl BandKind {
    /// Its line's `test_id`.
    pub fn line_id(self) -> &'static str {
        match self {
            BandKind::HubFailure => "app.label.hub-failure",
            BandKind::PageFailure => "app.label.page-failure",
            BandKind::Leave => "app.label.leave",
            BandKind::RestartAsked => "app.label.restart",
            BandKind::Restarting | BandKind::Unproven => "app.label.unproven",
        }
    }

    /// Drawn as the design's banner ([`band`]), else as a failure line.
    fn banner(self) -> bool {
        !matches!(self, BandKind::HubFailure | BandKind::PageFailure)
    }
}

/// macOS: the window's own lines and stops are said by `mac::announce` (an announcement
/// AppKit is asked for), as before their AccessKit nodes were there. Nobody has heard yet
/// whether VoiceOver speaks an AccessKit live region of GPUI's, so on macOS those lines get no
/// live region and the announcement stays: nothing said before goes silent, and nothing is
/// said twice. Turned off (and `mac::announce` taken out) in a PR of its own, once a person
/// heard each line said once (spikes/vzc23z/SAHIP-OTURUMU.md).
pub const MAC_ANNOUNCES: bool = true;

/// Whether a band's line is said as it appears by something other than its own node:
/// `mac::announce` ([`MAC_ANNOUNCES`]: the page failure, the close and restart questions) or,
/// for a chat's page that did not open, the shell page's alert region (`shell_alert`: the
/// shell page is there and ready).
pub fn told(kind: BandKind, shell_alert: bool) -> bool {
    let mac = MAC_ANNOUNCES && cfg!(target_os = "macos");
    match kind {
        BandKind::PageFailure => mac || shell_alert,
        BandKind::Leave | BandKind::RestartAsked => mac,
        BandKind::HubFailure | BandKind::Restarting | BandKind::Unproven => false,
    }
}

/// How a band's line is said as it appears (plan/03-ui-stack-deep.md §6): what went wrong and
/// a question to answer at once, assertively; the rest politely; not at all when something
/// else says it ([`told`]).
pub fn live(kind: BandKind, told: bool) -> Option<gpui::accesskit::Live> {
    use gpui::accesskit::Live;
    if told {
        return None;
    }
    Some(match kind {
        BandKind::HubFailure | BandKind::PageFailure | BandKind::Leave | BandKind::RestartAsked => {
            Live::Assertive
        }
        BandKind::Restarting | BandKind::Unproven => Live::Polite,
    })
}

/// The top bar's status line is said politely as it changes.
pub const STATUS_LIVE: gpui::accesskit::Live = gpui::accesskit::Live::Polite;

/// A band's button.
pub struct BandButton {
    pub test_id: String,
    pub label: &'static str,
    /// The band's main button (`--ember`).
    pub main: bool,
    pub focus: FocusHandle,
    pub press: Press,
}

/// What a press on the skeleton asks the window for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    Settings,
    /// "Yeniden dene" under a page the host gave up.
    Retry,
    /// The close question's answer, by its place.
    Leave(usize),
    /// The restart question's answer, by its place.
    Restart(usize),
    /// "Ajanları durdurup hub'ı yeniden başlat": the question.
    AskRestart,
    /// A pane asleep: show its chat.
    Wake(String),
}

pub type PressFn = Rc<dyn Fn(Press, &mut Window, &mut App)>;
pub type KeyFn = Rc<dyn Fn(BandKind, &KeyDownEvent, &mut Window, &mut App)>;
/// The test driver's tag (the app's `drive::tag`): the element, its `test_id`, its text.
pub type TagFn = fn(Div, String, &str) -> Div;

/// What the window gives the skeleton to draw it: its focus handles and where presses go.
pub struct Hooks {
    pub title: FocusHandle,
    pub gear: FocusHandle,
    pub press: PressFn,
    pub key: KeyFn,
    pub tag: TagFn,
}

/// No tag (a test, or the driver off).
pub fn untagged(el: Div, _: String, _: &str) -> Div {
    el
}

/// A band under the top bar as the close question's (the design's banner: `--bg-2` with a
/// `--line-2` under it): its line, what that means under it, then the buttons the caller adds.
/// The words give way (they wrap), not the buttons: in a narrow window they stay in it.
fn band(line: Stateful<Div>, more: Stateful<Div>) -> Div {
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
                .child(more.text_xs().text_color(tok(T.tx_2))),
        )
}

/// A band's button: the main one in `--ember` (`--ember-on` text), the others `--bg-4`.
fn band_button(b: Stateful<Div>, bg: gpui::Rgba, text: gpui::Rgba, first: bool) -> Stateful<Div> {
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

/// The top bar and the bands under it, top to bottom.
pub fn top(s: &Skeleton, h: &Hooks) -> Vec<AnyElement> {
    let mut out = vec![top_bar(s, h).into_any_element()];
    out.extend(s.bands.iter().map(|b| band_of(b, s.keyed, h)));
    out
}

fn ring(keyed: bool) -> impl Fn(gpui::Rgba) -> gpui::Rgba + Copy + 'static {
    move |own| if keyed { rgb(FOCUS_RING) } else { own }
}

/// An element as a node of the window's accessibility tree: its `test_id` as its element id
/// and as the id the systems show (AXIdentifier, UIA AutomationId, AT-SPI's id), and its role.
fn node(el: Div, test_id: impl Into<SharedString>, role: Role) -> Stateful<Div> {
    let id: SharedString = test_id.into();
    el.id(ElementId::Name(id.clone()))
        .accessibility_id(id)
        .role(role)
}

/// A line of text a reader reads as it is (a label with its text as its value), said as it
/// appears when `live` says so.
fn text_node(
    el: Div,
    test_id: impl Into<SharedString>,
    text: &str,
    live: Option<Live>,
) -> Stateful<Div> {
    let el = node(el, test_id, Role::Label).aria_value(text.to_string());
    match live {
        // GPUI has no builder for it: the node's own AccessKit node is reached through its
        // synthetic children's builder.
        Some(live) => el.a11y_synthetic_children(move |b| b.parent_node().set_live(live)),
        None => el,
    }
}

/// A button as a reader is told of it: its name, and a press a reader can ask for.
fn button_node(
    el: Div,
    test_id: impl Into<SharedString>,
    name: &str,
    press: &PressFn,
    what: Press,
) -> Stateful<Div> {
    let press = press.clone();
    node(el, test_id, Role::Button)
        .aria_label(name.to_string())
        .on_a11y_action(Action::Click, move |_, window, cx| {
            press(what.clone(), window, cx)
        })
}

fn top_bar(s: &Skeleton, h: &Hooks) -> Stateful<Div> {
    let ring = ring(s.keyed);
    let title_text = s.title().to_string();
    let mark = s.project.as_ref().map(|p| {
        // The design's `.mark`: 18 px, its letter in `--bg-0` on the project's colour.
        div()
            .size(px(18.0))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(5.0))
            .bg(tok(crumb::color(p)))
            .text_color(tok(T.bg_0))
            .text_size(px(10.0))
            .font_weight(FontWeight::BOLD)
            .child(crumb::mark(p))
    });
    let tag = h.tag;
    node(div(), "app.toolbar.top", Role::Toolbar)
        .aria_label(lang::pick(s.turkish, "Üst çubuk", "Top bar"))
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
        // macOS: the top bar is the title bar, so it moves the window, and a double click
        // does what the system's setting says (zoom or minimize).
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
                    // The top bar's first stop: Tab and F6 land here from the island when no
                    // button is drawn. The shown chat's project with its mark (the design's
                    // `.proj`; no menu yet, so no chevron), else the app's name.
                    node(
                        tag(div(), "app.label.title".into(), &title_text),
                        "app.label.title",
                        Role::Heading,
                    )
                    .aria_label(title_text.clone())
                    .aria_level(1)
                    .track_focus(&h.title)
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
                .children(s.branch.as_ref().map(|b| {
                    // The design's `.crumb`: the branch, `--tx-2` medium.
                    text_node(
                        tag(div(), "app.label.branch".into(), b),
                        "app.label.branch",
                        b,
                        None,
                    )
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
                .children((!s.status.is_empty()).then(|| {
                    text_node(div(), "app.label.status", &s.status, Some(STATUS_LIVE))
                        .text_color(tok(T.tx_2))
                        .child(s.status.clone())
                }))
                .child(gear_button(s.keyed, s.turkish, h)),
        )
}

/// The top bar's gear at its right end (the design's `ib('gear', 'Ayarlar', {kbd: '⌘,'})`,
/// `.ibtn`: 28 px, `--tx-2`, `--bg-3` under the pointer): the settings page, as ⌘, and
/// Faustian > "Ayarlar…". A stop of the keyboard's ring (`focus::GEAR`): Enter or Space on it
/// opens the page too (the window's key handler). Its press is its own, so it does not move
/// the window as the rest of the bar does.
fn gear_button(keyed: bool, turkish: bool, h: &Hooks) -> impl IntoElement {
    let ring = ring(keyed);
    let name = lang::pick(turkish, "Ayarlar", "Settings");
    let press = h.press.clone();
    button_node(
        (h.tag)(div(), "app.button.settings".into(), name),
        "app.button.settings",
        name,
        &h.press,
        Press::Settings,
    )
    .track_focus(&h.gear)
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
            .path(GEAR)
            .size(px(16.0))
            .text_color(tok(T.tx_2)),
    )
    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
        cx.stop_propagation();
        press(Press::Settings, window, cx);
    })
}

fn band_of(b: &Band, keyed: bool, h: &Hooks) -> AnyElement {
    let tag = h.tag;
    let id = b.kind.line_id();
    let line = text_node(
        tag(div(), id.into(), &b.line),
        id,
        &b.line,
        live(b.kind, b.told),
    )
    .child(b.line.clone());
    if !b.kind.banner() {
        // A failure line: what happened, and its button ("Yeniden dene") beside it.
        let ring = ring(keyed);
        return div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .text_xs()
            .bg(failure_bg())
            .text_color(failure_text())
            .child(line)
            .children(b.buttons.iter().map(|k| {
                let press = h.press.clone();
                let what = k.press.clone();
                button_node(
                    tag(div(), k.test_id.clone(), k.label),
                    k.test_id.clone(),
                    k.label,
                    &h.press,
                    k.press.clone(),
                )
                .track_focus(&k.focus)
                .px_2()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(tok(T.line_2))
                .focus(move |style| style.border_color(ring(tok(T.line_2))))
                .bg(tok(T.bg_3))
                .text_color(tok(T.tx_1))
                .cursor_pointer()
                .child(k.label)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    press(what.clone(), window, cx)
                })
            }))
            .into_any_element();
    }
    let buttons: Vec<_> = b
        .buttons
        .iter()
        .map(|k| {
            let (bg, text) = if k.main {
                (tok(T.ember), tok(T.ember_on))
            } else {
                (tok(T.bg_4), tok(T.tx_1))
            };
            let press = h.press.clone();
            let what = k.press.clone();
            band_button(
                button_node(
                    tag(div(), k.test_id.clone(), k.label),
                    k.test_id.clone(),
                    k.label,
                    &h.press,
                    k.press.clone(),
                )
                .track_focus(&k.focus),
                bg,
                text,
                k.main,
            )
            .child(k.label)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                press(what.clone(), window, cx)
            })
        })
        .collect();
    let key = h.key.clone();
    let kind = b.kind;
    let more = b.more.unwrap_or_default();
    band(
        line,
        text_node(div(), format!("{id}-more"), more, None).child(more),
    )
    .when(
        matches!(kind, BandKind::Leave | BandKind::RestartAsked),
        |d| d.on_key_down(move |e, window, cx| key(kind, e, window, cx)),
    )
    .when(!buttons.is_empty(), |d| {
        d.child(div().flex().flex_none().gap_2().children(buttons))
    })
    .into_any_element()
}

/// A pane asleep: its last picture where it was (`r`: left, top, width, height), "duraklatıldı"
/// over it; a press shows it (it wakes as the shown one). `n`: its place among the panes.
pub fn asleep(
    r: [f64; 4],
    n: usize,
    chat: &str,
    picture: Option<Arc<RenderImage>>,
    turkish: bool,
    press: &PressFn,
) -> Stateful<Div> {
    let pill = lang::pick(turkish, ASLEEP.0, ASLEEP.1);
    let name = format!("{} {pill}", lang::pick(turkish, "Sohbet", "Chat"));
    let chat = chat.to_string();
    let wake = Press::Wake(chat.clone());
    let press_ = press.clone();
    button_node(div(), format!("app.button.wake-{n}"), &name, press, wake)
        .absolute()
        .left(px(r[0] as f32))
        .top(px(r[1] as f32))
        .w(px(r[2] as f32))
        .h(px(r[3] as f32))
        .overflow_hidden()
        .bg(island_bg())
        .children(picture.map(|p| {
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
                .child(pill),
        )
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            press_(Press::Wake(chat.clone()), window, cx)
        })
}
