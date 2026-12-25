//! Design tokens for the native UI, generated from `design/tokens/tokens.json` (the single source
//! also feeding `design/tokens.css` for the web islands).
//!
//! `generated.rs` is written by `node design/tools/tokens.mjs`; CI (`design.yml`) fails when it
//! is out of date. Nothing here depends on GPUI: the future UI crate (`fa-ui`, plan/03) depends on
//! this one and turns [`Rgba`] into GPUI colors in its own theme layer.
//!
//! Five themes are carried: `dark`, `light`, `dark-warm` (dark variant B) and the two high
//! contrast themes `dark-hc` and `light-hc` (v57vpn). The owner chose the neutral dark surface at
//! gate D-G (item yz9pm4); warm dark stays in the set.

#[rustfmt::skip]
mod generated;

pub use generated::*;

/// WCAG 2.x relative luminance of an opaque color.
pub fn relative_luminance(c: Rgba) -> f64 {
    fn lin(v: u8) -> f64 {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// Source-over blend of `fg` (with its own alpha) on an opaque `bg`.
pub fn over(fg: Rgba, bg: Rgba) -> Rgba {
    let a = f64::from(fg.a) / 255.0;
    let mix = |f: u8, b: u8| (f64::from(f) * a + f64::from(b) * (1.0 - a)).round() as u8;
    Rgba::new(mix(fg.r, bg.r), mix(fg.g, bg.g), mix(fg.b, bg.b), 0xff)
}

/// WCAG contrast ratio between two opaque colors.
pub fn contrast(a: Rgba, b: Rgba) -> f64 {
    let (x, y) = (relative_luminance(a), relative_luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASES: [fn(&Palette) -> Rgba; 6] = [
        |p| p.bg_0,
        |p| p.bg_1,
        |p| p.bg_2,
        |p| p.bg_3,
        |p| p.bg_4,
        |p| p.bg_sel,
    ];

    #[test]
    fn body_text_keeps_aa_on_every_surface_in_every_theme() {
        for id in ThemeId::ALL {
            let p = id.palette();
            for base in BASES {
                for (name, fg) in [("tx_1", p.tx_1), ("tx_2", p.tx_2), ("tx_3", p.tx_3)] {
                    let r = contrast(fg, base(p));
                    assert!(r >= 4.5, "{} {name} on a surface: {r:.2}", id.name());
                }
            }
        }
    }

    #[test]
    fn high_contrast_themes_reach_seven_to_one_for_body_text() {
        for id in [ThemeId::DarkHc, ThemeId::LightHc] {
            let p = id.palette();
            for base in BASES {
                for (name, fg) in [("tx_1", p.tx_1), ("tx_2", p.tx_2), ("tx_3", p.tx_3)] {
                    let r = contrast(fg, base(p));
                    assert!(r >= 7.0, "{} {name} on a surface: {r:.2}", id.name());
                }
            }
        }
    }

    #[test]
    fn focus_ring_keeps_three_to_one_on_every_surface() {
        for id in ThemeId::ALL {
            let p = id.palette();
            for base in BASES {
                let r = contrast(p.focus, base(p));
                assert!(r >= 3.0, "{} focus: {r:.2}", id.name());
            }
        }
    }

    #[test]
    fn dark_warm_only_overrides_surfaces_lines_and_text() {
        let (d, w) = (&DARK, &DARK_WARM);
        assert_eq!(d.ember, w.ember);
        assert_eq!(d.err, w.err);
        assert_eq!(d.focus, w.focus);
        assert_ne!(d.bg_1, w.bg_1);
    }

    #[test]
    fn tint_on_soft_is_blended_not_replaced() {
        let p = &DARK;
        let blended = over(p.err_soft, p.bg_2);
        assert_ne!(blended, p.bg_2);
        assert_eq!(blended.a, 0xff);
    }

    #[test]
    fn every_theme_is_listed_and_named() {
        let names: Vec<_> = ThemeId::ALL.iter().map(|t| t.name()).collect();
        assert_eq!(names, ["dark", "light", "dark-warm", "dark-hc", "light-hc"]);
    }

    #[test]
    fn density_compact_is_smaller_and_keeps_the_rest() {
        const { assert!(density::COMPACT.control < density::COMFORTABLE.control) };
        const { assert!(size::HIT_MIN == 24.0) };
    }

    #[test]
    fn component_table_is_unique_and_covers_the_six_states() {
        assert_eq!(
            STATES,
            [
                "default", "hover", "pressed", "focused", "disabled", "error"
            ]
        );
        let mut ids: Vec<_> = COMPONENTS.iter().map(|c| c.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), COMPONENTS.len());
        assert!(COMPONENTS.iter().any(|c| c.interactive));
    }
}
