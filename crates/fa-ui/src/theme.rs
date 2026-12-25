//! Theme runtime, the part that does not depend on GPUI: which of the token themes is in
//! effect for a user choice and what the system says (light/dark, high contrast).
//!
//! Switching is one assignment plus one redraw: [`ThemeState::set_choice`] and
//! [`ThemeState::set_system`] return the new theme only when it really changed, and the GPUI
//! binding (`crate::gpui_ui::theme`) stores the state in a global and refreshes the windows once.

use faustian_tokens::{Palette, ThemeId};

/// What the system reports. GPUI 0.3.0 reports light/dark only (`WindowAppearance`); the
/// high-contrast flag has to come from a platform adapter (Windows `SPI_GETHIGHCONTRAST`,
/// macOS "increase contrast", GNOME `high-contrast`), which is not wired yet (see the item log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemAppearance {
    pub dark: bool,
    pub high_contrast: bool,
}

impl Default for SystemAppearance {
    fn default() -> Self {
        Self {
            dark: true,
            high_contrast: false,
        }
    }
}

/// The user's choice in settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Follow the system (light, dark, high contrast).
    System,
    /// A fixed theme (`dark` is the default surface, `dark-warm` stays selectable).
    Fixed(ThemeId),
}

/// The theme in effect for a choice and a system state.
pub fn resolve(choice: ThemeChoice, system: SystemAppearance) -> ThemeId {
    match choice {
        ThemeChoice::Fixed(id) => id,
        ThemeChoice::System => match (system.dark, system.high_contrast) {
            (true, false) => ThemeId::Dark,
            (false, false) => ThemeId::Light,
            (true, true) => ThemeId::DarkHc,
            (false, true) => ThemeId::LightHc,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeState {
    choice: ThemeChoice,
    system: SystemAppearance,
    current: ThemeId,
}

impl Default for ThemeState {
    /// Follows the system; until the system is known the neutral dark surface (gate D-G).
    fn default() -> Self {
        Self::new(ThemeChoice::System, SystemAppearance::default())
    }
}

impl ThemeState {
    pub fn new(choice: ThemeChoice, system: SystemAppearance) -> Self {
        Self {
            choice,
            system,
            current: resolve(choice, system),
        }
    }

    pub fn current(&self) -> ThemeId {
        self.current
    }

    pub fn palette(&self) -> &'static Palette {
        self.current.palette()
    }

    pub fn choice(&self) -> ThemeChoice {
        self.choice
    }

    pub fn system(&self) -> SystemAppearance {
        self.system
    }

    fn update(&mut self) -> Option<ThemeId> {
        let next = resolve(self.choice, self.system);
        (next != std::mem::replace(&mut self.current, next)).then_some(next)
    }

    /// `Some(new theme)` when the effective theme changed, `None` when nothing needs redrawing.
    pub fn set_choice(&mut self, choice: ThemeChoice) -> Option<ThemeId> {
        self.choice = choice;
        self.update()
    }

    pub fn set_system(&mut self, system: SystemAppearance) -> Option<ThemeId> {
        self.system = system;
        self.update()
    }
}

/// The one message an island needs to follow the native theme: the theme name for
/// `data-theme` (tokens.css has a block per theme) and the CSS `color-scheme`.
/// The bridge message that carries it waits for item 3d71k6 (island manager).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IslandTheme {
    pub data_theme: &'static str,
    pub color_scheme: &'static str,
}

impl IslandTheme {
    pub fn of(id: ThemeId) -> Self {
        let light = matches!(id, ThemeId::Light | ThemeId::LightHc);
        Self {
            data_theme: id.name(),
            color_scheme: if light { "light" } else { "dark" },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: SystemAppearance = SystemAppearance {
        dark: true,
        high_contrast: false,
    };
    const LIGHT: SystemAppearance = SystemAppearance {
        dark: false,
        high_contrast: false,
    };

    #[test]
    fn following_the_system_covers_all_four_states() {
        let sys = |dark, high_contrast| SystemAppearance {
            dark,
            high_contrast,
        };
        assert_eq!(
            resolve(ThemeChoice::System, sys(true, false)),
            ThemeId::Dark
        );
        assert_eq!(
            resolve(ThemeChoice::System, sys(false, false)),
            ThemeId::Light
        );
        assert_eq!(
            resolve(ThemeChoice::System, sys(true, true)),
            ThemeId::DarkHc
        );
        assert_eq!(
            resolve(ThemeChoice::System, sys(false, true)),
            ThemeId::LightHc
        );
    }

    #[test]
    fn a_fixed_theme_ignores_the_system() {
        let mut s = ThemeState::new(ThemeChoice::Fixed(ThemeId::DarkWarm), DARK);
        assert_eq!(s.set_system(LIGHT), None);
        assert_eq!(s.current(), ThemeId::DarkWarm);
    }

    #[test]
    fn only_a_real_change_asks_for_a_redraw() {
        let mut s = ThemeState::new(ThemeChoice::System, DARK);
        assert_eq!(s.set_system(DARK), None);
        assert_eq!(s.set_system(LIGHT), Some(ThemeId::Light));
        assert_eq!(s.set_choice(ThemeChoice::Fixed(ThemeId::Light)), None);
        assert_eq!(s.set_choice(ThemeChoice::System), None);
        assert_eq!(
            s.set_choice(ThemeChoice::Fixed(ThemeId::DarkHc)),
            Some(ThemeId::DarkHc)
        );
    }

    #[test]
    fn the_default_surface_is_the_neutral_dark_one() {
        assert_eq!(ThemeState::default().current(), ThemeId::Dark);
    }

    #[test]
    fn island_theme_names_match_tokens_css_blocks() {
        let css = include_str!("../../../design/tokens.css");
        for id in ThemeId::ALL {
            let t = IslandTheme::of(id);
            assert!(
                css.contains(&format!("[data-theme=\"{}\"]", t.data_theme)),
                "{}",
                t.data_theme
            );
            assert!(css.contains(&format!("color-scheme: {};", t.color_scheme)));
        }
        assert_eq!(IslandTheme::of(ThemeId::LightHc).color_scheme, "light");
        assert_eq!(IslandTheme::of(ThemeId::DarkHc).color_scheme, "dark");
    }
}
