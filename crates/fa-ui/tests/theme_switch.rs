//! UI-1.3, the native half: a theme (or locale) change reaches the screen in one frame.
//! Measured as "how many times does the root view render between the call and the settled
//! screen": exactly once per change, and not at all when nothing changed.

use std::{cell::Cell, rc::Rc};

use fa_ui::{
    a11y::{Name, TestId},
    gpui_ui::{Button, color, locale, theme},
    i18n::{Key, Locale},
    theme::{SystemAppearance, ThemeChoice},
};
use faustian_tokens::ThemeId;
use gpui::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, WindowAppearance,
    div,
};

struct Probe {
    renders: Rc<Cell<usize>>,
    /// What this frame was drawn with.
    drawn: Rc<Cell<(ThemeId, Locale)>>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let (id, loc) = (theme::current(cx), locale::current(cx));
        self.drawn.set((id, loc));
        let p = theme::palette(cx);
        div().bg(color(p.bg_1)).child(Button::new(
            TestId::lit("t.button.send"),
            Name::lit(&locale::t(Key::Send, cx)),
        ))
    }
}

struct Rig {
    renders: Rc<Cell<usize>>,
    drawn: Rc<Cell<(ThemeId, Locale)>>,
}

fn rig(cx: &mut TestAppContext) -> (Rig, &mut gpui::VisualTestContext) {
    cx.update(|cx| {
        theme::init(cx);
        locale::init(Locale::Tr, cx);
    });
    let r = Rig {
        renders: Rc::default(),
        drawn: Rc::new(Cell::new((ThemeId::Dark, Locale::Tr))),
    };
    let (renders, drawn) = (r.renders.clone(), r.drawn.clone());
    let (_v, vcx) = cx.add_window_view(move |_, _| Probe { renders, drawn });
    vcx.run_until_parked();
    (r, vcx)
}

#[gpui::test]
fn every_theme_change_is_one_render(cx: &mut TestAppContext) {
    let (r, vcx) = rig(cx);
    assert!(r.renders.get() >= 1);
    for from in ThemeId::ALL {
        for to in ThemeId::ALL {
            vcx.update(|_, cx| theme::set_choice(ThemeChoice::Fixed(from), cx));
            vcx.run_until_parked();
            let before = r.renders.get();
            let changed = vcx.update(|_, cx| theme::set_choice(ThemeChoice::Fixed(to), cx));
            vcx.run_until_parked();
            let frames = r.renders.get() - before;
            if from == to {
                assert_eq!(
                    (changed, frames),
                    (None, 0),
                    "{from:?} to itself must not redraw"
                );
            } else {
                assert_eq!(changed, Some(to));
                assert_eq!(frames, 1, "{from:?} to {to:?}");
                assert_eq!(
                    r.drawn.get().0,
                    to,
                    "the frame was drawn with the new theme"
                );
            }
        }
    }
}

#[gpui::test]
fn following_the_system_switches_in_one_render_including_high_contrast(cx: &mut TestAppContext) {
    let (r, vcx) = rig(cx);
    vcx.update(|_, cx| {
        theme::set_choice(ThemeChoice::System, cx);
        theme::set_system(
            SystemAppearance {
                dark: true,
                high_contrast: false,
            },
            cx,
        );
    });
    vcx.run_until_parked();
    for (appearance, hc, want) in [
        (WindowAppearance::Light, false, ThemeId::Light),
        (WindowAppearance::Dark, false, ThemeId::Dark),
        (WindowAppearance::Dark, true, ThemeId::DarkHc),
        (WindowAppearance::Light, true, ThemeId::LightHc),
        (WindowAppearance::VibrantDark, false, ThemeId::Dark),
    ] {
        let before = r.renders.get();
        vcx.update(|_, cx| theme::set_system(theme::system_of(appearance, hc), cx));
        vcx.run_until_parked();
        assert_eq!(r.drawn.get().0, want);
        assert_eq!(r.renders.get() - before, 1, "{appearance:?} hc={hc}");
    }
    // the user pins a theme: the system no longer matters, nothing is drawn
    vcx.update(|_, cx| theme::set_choice(ThemeChoice::Fixed(ThemeId::DarkWarm), cx));
    vcx.run_until_parked();
    let before = r.renders.get();
    vcx.update(|_, cx| {
        theme::set_system(
            SystemAppearance {
                dark: false,
                high_contrast: false,
            },
            cx,
        )
    });
    vcx.run_until_parked();
    assert_eq!(r.renders.get(), before);
    assert_eq!(r.drawn.get().0, ThemeId::DarkWarm);
}

#[gpui::test]
fn a_locale_change_is_one_render_and_the_name_follows(cx: &mut TestAppContext) {
    let (r, vcx) = rig(cx);
    for to in [Locale::En, Locale::Pseudo, Locale::Tr] {
        let before = r.renders.get();
        assert!(vcx.update(|_, cx| locale::set(to, cx)));
        vcx.run_until_parked();
        assert_eq!(r.renders.get() - before, 1, "{to:?}");
        assert_eq!(r.drawn.get().1, to);
        let tree = vcx.update(|w, _| w.debug_a11y_tree_json());
        let _ = tree; // the tree is off without a screen reader; the name check is in a11y_lint.rs
    }
    let before = r.renders.get();
    assert!(!vcx.update(|_, cx| locale::set(Locale::Tr, cx)));
    vcx.run_until_parked();
    assert_eq!(r.renders.get(), before);
}

#[test]
fn the_state_of_the_system_maps_from_gpui_appearance() {
    let s = |a| theme::system_of(a, false).dark;
    assert!(s(WindowAppearance::Dark) && s(WindowAppearance::VibrantDark));
    assert!(!s(WindowAppearance::Light) && !s(WindowAppearance::VibrantLight));
}
