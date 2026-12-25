//! The theme as a GPUI global. A change is one assignment and one `refresh_windows`, so every
//! window draws the new palette in its next frame.

use faustian_tokens::{Palette, ThemeId};
use gpui::{App, Global, Window, WindowAppearance};

use crate::theme::{SystemAppearance, ThemeChoice, ThemeState};

pub struct Theme(ThemeState);

impl Global for Theme {}

/// Maps GPUI's appearance (light/dark; vibrant variants count as their base).
pub fn system_of(appearance: WindowAppearance, high_contrast: bool) -> SystemAppearance {
    let dark = matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    SystemAppearance {
        dark,
        high_contrast,
    }
}

/// Installs the theme global, following the system until the user chooses otherwise.
pub fn init(cx: &mut App) {
    let sys = system_of(cx.window_appearance(), false);
    cx.set_global(Theme(ThemeState::new(ThemeChoice::System, sys)));
}

pub fn current(cx: &App) -> ThemeId {
    cx.global::<Theme>().0.current()
}

pub fn palette(cx: &App) -> &'static Palette {
    cx.global::<Theme>().0.palette()
}

pub fn state(cx: &App) -> ThemeState {
    cx.global::<Theme>().0
}

fn redraw_if(changed: Option<ThemeId>, cx: &mut App) -> Option<ThemeId> {
    if changed.is_some() {
        cx.refresh_windows();
    }
    changed
}

/// The user's choice. Returns the new theme when it changed (one redraw), `None` otherwise.
pub fn set_choice(choice: ThemeChoice, cx: &mut App) -> Option<ThemeId> {
    let changed = cx.global_mut::<Theme>().0.set_choice(choice);
    redraw_if(changed, cx)
}

/// What the system reports (call from the appearance observer, or with the platform's
/// high-contrast flag).
pub fn set_system(system: SystemAppearance, cx: &mut App) -> Option<ThemeId> {
    let changed = cx.global_mut::<Theme>().0.set_system(system);
    redraw_if(changed, cx)
}

/// Follows light/dark changes of the system for this window. The high-contrast flag is kept as
/// last set through [`set_system`]; GPUI 0.3.0 does not report it.
pub fn follow_system(window: &mut Window) -> gpui::Subscription {
    window.observe_window_appearance(|window, cx| {
        let hc = state(cx).system().high_contrast;
        set_system(system_of(window.appearance(), hc), cx);
    })
}
