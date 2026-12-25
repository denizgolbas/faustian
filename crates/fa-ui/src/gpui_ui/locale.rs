//! The locale as a GPUI global; a change redraws every window once.

use gpui::{App, Global};

use crate::i18n::{self, Key, Locale};

pub struct CurrentLocale(Locale);

impl Global for CurrentLocale {}

pub fn init(locale: Locale, cx: &mut App) {
    cx.set_global(CurrentLocale(locale));
}

pub fn current(cx: &App) -> Locale {
    cx.global::<CurrentLocale>().0
}

/// Returns true (and redraws) when the locale changed.
pub fn set(locale: Locale, cx: &mut App) -> bool {
    let changed = cx.global::<CurrentLocale>().0 != locale;
    if changed {
        cx.set_global(CurrentLocale(locale));
        cx.refresh_windows();
    }
    changed
}

pub fn t(key: Key, cx: &App) -> String {
    i18n::text(key, current(cx))
}
