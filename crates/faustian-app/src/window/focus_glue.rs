//! The window's side of the focus handover (h5mf9j): GPUI focus handles for the top bar's
//! stops, the key handler, and carrying out what `faustian_app::focus` decides. A child module
//! of `window`, so the window's own code only calls in at a few places:
//! - `render`: the root tracks focus and hears keys; the title and the account buttons are
//!   focusable stops;
//! - `tick`: an island's `focus.*` and `key.*` messages come here instead of going to the
//!   pane, a page that got ready is given the reserved chords, and [`AppWindow::focus_tick`]
//!   does the rest;
//! - a new island's view is told which keys are the app's ([`reserve`]).
//!
//! On macOS GPUI ties first responder to its own focus: focusing the island view's handle
//! gives the web view the keyboard, focusing a stop takes it back. Reserved chords are bound
//! to one action passed to `NativeView::reserve_action`, so GPUI takes them before the web
//! view and the page cannot keep them (measured in UI-S1.7, spikes/h5mf9j/RAPOR.md).

use std::collections::HashMap;

use faustian_app::focus::{self, Focus};
use faustian_app::hub::FromHub;
use gpui::{
    App, Context, FocusHandle, Focusable as _, KeyBinding, KeyDownEvent, Keystroke, NativeView,
    Window, actions,
};
use s1_bridge::{envelope::Envelope, origin::Platform};
use s1_focus::{
    chord::Chord,
    handover::{Effect, Owner},
};
use serde_json::json;

use super::{AppWindow, report};

actions!(
    faustian_focus,
    [
        /// A chord the key table reserves. Every reserved chord is bound to this one action;
        /// the window's key handler reads the keystroke itself.
        ReservedChord
    ]
);

/// Makes the key table's reserved chords the app's own in this island view.
pub(super) fn reserve(view: &NativeView) {
    view.reserve_action::<ReservedChord>();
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
    reported: Option<Owner>,
}

impl FocusState {
    pub(super) fn new(cx: &mut Context<AppWindow>) -> Self {
        let focus = Focus::new(Platform::current());
        // `KeyBinding::new` wants a 'static str; the table is read once per process.
        let bindings: Vec<KeyBinding> = focus
            .reserved()
            .into_iter()
            .map(|chord| {
                let keystroke: &'static str = Box::leak(chord.into_boxed_str());
                KeyBinding::new(keystroke, ReservedChord, None)
            })
            .collect();
        cx.bind_keys(bindings);
        // Only a change is an event line; where the window starts (the title) is not.
        let reported = Some(focus.owner().clone());
        Self {
            focus,
            root: cx.focus_handle(),
            handles: HashMap::new(),
            native: None,
            pending: Vec::new(),
            started: false,
            reported,
        }
    }

    /// The focus handle of a top-bar stop, made when first asked for.
    pub(super) fn handle(&mut self, stop: &str, cx: &mut App) -> FocusHandle {
        self.handles
            .entry(stop.to_string())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    /// An island's message: `focus.*` and `key.*` are the handover's (true: taken, not for
    /// the pane).
    pub(super) fn on_page(&mut self, env: &Envelope) -> bool {
        if !(env.t.starts_with("focus.") || env.t.starts_with("key.")) {
            return false;
        }
        let effects = self.focus.page(env);
        self.pending.extend(effects);
        true
    }

    /// An island's page is ready: the envelope to post to it (`key.reserved`). A chat page
    /// is also given the keyboard, in its composer.
    pub(super) fn page_ready(&mut self, chat: bool) -> Envelope {
        let (reserved, effects) = self.focus.page_ready(chat);
        self.pending.extend(effects);
        reserved
    }

    /// The island shows another page now.
    pub(super) fn page_changed(&mut self) {
        let effects = self.focus.page_changed();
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

fn owner_name(owner: &Owner) -> String {
    match owner {
        Owner::Native(stop) => stop.clone(),
        Owner::Island => "island".into(),
    }
}

impl AppWindow {
    /// The account buttons the top bar draws now, as `render` decides them.
    fn focus_accounts(&self) -> Vec<String> {
        if self.chat.is_some() {
            return Vec::new();
        }
        let mut ids: Vec<String> = self.accounts.iter().map(|a| a.id.clone()).collect();
        if ids.is_empty() && matches!(self.hub_state, Some(FromHub::Ready { .. })) {
            ids.push("claude".into());
        }
        ids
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
        let accounts = self.focus_accounts();
        effects.extend(self.focus_state.focus.set_accounts(&accounts));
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

    fn focus_apply(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                Effect::FocusNative { stop } => {
                    let handle = self.focus_state.handle(&stop, cx);
                    window.focus(&handle, cx);
                    self.focus_state.native = Some(stop);
                }
                Effect::FocusIsland { entry } => {
                    if let Some(island) = self.island() {
                        // The web view becomes first responder; then the page is told where.
                        let handle = island.view.focus_handle(cx);
                        window.focus(&handle, cx);
                        island.post(&Focus::enter(entry).to_page_script());
                    }
                    self.focus_state.native = None;
                }
                // A click in the island: GPUI focused the island view's handle itself.
                Effect::BlurNative => self.focus_state.native = None,
                Effect::Run {
                    action,
                    args,
                    chord,
                    source,
                } => report(
                    "action",
                    json!({"id": action, "args": args, "chord": chord, "source": source}),
                ),
            }
        }
        let owner = self.focus_state.focus.owner().clone();
        if self.focus_state.reported.as_ref() != Some(&owner) {
            report("focus", json!({"owner": owner_name(&owner)}));
            self.focus_state.reported = Some(owner);
            cx.notify();
        }
    }

    /// A key GPUI dispatched in the window: Tab, Shift+Tab, the key table's chords, and
    /// Enter or Space on an account button.
    pub(super) fn focus_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chord) = chord_of(&event.keystroke) else {
            return;
        };
        if let Owner::Native(stop) = self.focus_state.focus.owner()
            && matches!(chord.to_string().as_str(), "enter" | "space")
            && let Some(account) = focus::stop_account(stop)
        {
            let account = account.to_string();
            cx.stop_propagation();
            return self.start_chat(account, cx);
        }
        let effects = self.focus_state.focus.key(&chord);
        if !effects.is_empty() {
            cx.stop_propagation();
        }
        self.focus_apply(effects, window, cx);
    }
}
