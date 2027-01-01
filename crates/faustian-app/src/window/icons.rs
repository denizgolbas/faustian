//! The native window's icons, GPUI's asset source: drawn with `svg().path(..)` and tinted with
//! the text colour. Each is the design's own (`design/icons.css`, from Lucide 1.96.0, ISC;
//! `assets/icons/LICENSE-lucide.txt`), built into the binary.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

/// The top bar's settings button (the design's `ic-gear`, Lucide's `settings`).
pub(crate) const GEAR: &str = faustian_app::skeleton::GEAR;

const ALL: [(&str, &[u8]); 1] = [(GEAR, include_bytes!("../../assets/icons/gear.svg"))];

/// The icons above, by path; any other path is not there.
pub(crate) struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ALL
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ALL
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gear is the design's drawing, an SVG the asset source hands out by its path.
    #[test]
    fn the_gear_is_the_designs_icon() {
        let svg = Icons.load(GEAR).unwrap().expect("the gear is there");
        let text = std::str::from_utf8(&svg).unwrap();
        assert!(text.starts_with("<svg"), "{text}");
        assert!(
            text.contains("M9.671 4.136"),
            "not the design's gear: {text}"
        );
        assert!(Icons.load("icons/none.svg").unwrap().is_none());
        assert_eq!(Icons.list("icons/").unwrap(), [SharedString::from(GEAR)]);
    }
}
