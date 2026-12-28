//! Where the window was when it closed (`<root>/app/window.json`): its size and position in
//! screen points, and whether it filled the screen, so that it opens there again. A kept place
//! is used only if it is a usable size and its top lies on a display (a display unplugged since
//! leaves the window off screen otherwise). The window opens wholly on the display's visible
//! part, its title bar too ([`Place::fit`]): a place kept on a larger screen, or the first
//! run's 1280 × 800 on a small one, is moved and shrunk to it.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The smallest window kept: v2's pages need about this much to draw their columns at all.
pub const MIN_W: f32 = 640.0;
pub const MIN_H: f32 = 400.0;
/// How much of the window's top (its title and top bar) must lie on a display to be reached.
const REACH_W: f32 = 100.0;
const REACH_H: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// It filled the screen (zoomed, or full screen): it opens so again, `x`… being where it
    /// goes back to.
    #[serde(default)]
    pub maximized: bool,
}

/// The first run's size.
pub const FIRST_W: f32 = 1280.0;
pub const FIRST_H: f32 = 800.0;

/// The title bar the system draws above a window's content, which a place does not count
/// (macOS's; elsewhere a place is the whole window).
pub const BAR_H: f32 = if cfg!(target_os = "macos") { 32.0 } else { 0.0 };

/// A display's bounds in screen points: x, y, width, height.
pub type Display = (f32, f32, f32, f32);

/// Where the place is kept under the data root.
pub fn path(root: &Path) -> PathBuf {
    root.join("app").join("window.json")
}

/// Keeps `place` (a temporary file, then a rename: a crash leaves the old one or the new one).
pub fn save(root: &Path, place: &Place) -> std::io::Result<()> {
    let file = path(root);
    let dir = file.parent().expect("the file has a folder");
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("window.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(place).expect("plain numbers"))?;
    std::fs::rename(&tmp, &file)
}

/// The kept place, if there is a readable one that [`Place::fits`] `displays`. One that cannot
/// be read is moved aside to `window.json.bak` ([`crate::kept::read`]): the window opens at the
/// first run's place. One that does not fit stays (its display may come back).
pub fn load(root: &Path, displays: &[Display]) -> Option<Place> {
    let place: Place = crate::kept::read(&path(root))?;
    place.fits(displays).then_some(place)
}

/// The displays a kept place is checked against: those the system lists, or the primary one
/// alone when it lists none but knows that one.
pub fn known(displays: Vec<Display>, primary: Option<Display>) -> Vec<Display> {
    if displays.is_empty() {
        primary.into_iter().collect()
    } else {
        displays
    }
}

impl Place {
    /// A usable size, and enough of its top on one of `displays` to be grabbed (any place when
    /// no display is known, as for a hidden window).
    pub fn fits(&self, displays: &[Display]) -> bool {
        let numbers = [self.x, self.y, self.w, self.h];
        if numbers.iter().any(|n| !n.is_finite()) || self.w < MIN_W || self.h < MIN_H {
            return false;
        }
        displays.is_empty()
            || displays.iter().any(|&(dx, dy, dw, dh)| {
                let across = (self.x + self.w).min(dx + dw) - self.x.max(dx);
                let down = (self.y + REACH_H).min(dy + dh) - self.y.max(dy);
                across >= REACH_W && down >= REACH_H
            })
    }

    /// The first run's place: 1280 × 800, centred on `area` (a display's visible part), and
    /// [fitted](Self::fit) to it.
    pub fn first(area: Display) -> Place {
        let (ax, ay, aw, ah) = area;
        let w = FIRST_W.min(aw);
        let h = FIRST_H.min(ah - BAR_H).max(0.0);
        Place {
            x: ax + (aw - w) / 2.0,
            y: ay + (ah - BAR_H - h) / 2.0,
            w,
            h,
            maximized: false,
        }
        .fit(area)
    }

    /// The place moved, and shrunk if it is larger, so that the whole window, its title bar
    /// ([`BAR_H`]) above `y` included, lies on `area`: a display's visible part (without the
    /// menu bar, the Dock or the taskbar). A place already on it stays as it is.
    pub fn fit(self, area: Display) -> Place {
        let (ax, ay, aw, ah) = area;
        let w = self.w.min(aw).max(0.0);
        let h = self.h.min(ah - BAR_H).max(0.0);
        Place {
            x: self.x.min(ax + aw - w).max(ax),
            y: self.y.min(ay + ah - BAR_H - h).max(ay),
            w,
            h,
            ..self
        }
    }

    /// Which of `areas` the place is on: the one holding most of its top, if any does.
    pub fn area(&self, areas: &[Display]) -> Option<Display> {
        let top = |&(dx, dy, dw, dh): &Display| {
            let across = (self.x + self.w).min(dx + dw) - self.x.max(dx);
            let down = (self.y + REACH_H).min(dy + dh) - self.y.max(dy);
            across.max(0.0) * down.max(0.0)
        };
        areas
            .iter()
            .copied()
            .filter(|a| top(a) > 0.0)
            .max_by(|a, b| top(a).total_cmp(&top(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Display = (0.0, 0.0, 1440.0, 900.0);
    const RIGHT: Display = (1440.0, 0.0, 1920.0, 1080.0);

    fn at(x: f32, y: f32, w: f32, h: f32) -> Place {
        Place {
            x,
            y,
            w,
            h,
            maximized: false,
        }
    }

    #[test]
    fn a_place_on_a_display_and_of_a_usable_size_fits() {
        assert!(at(100.0, 80.0, 1280.0, 800.0).fits(&[SCREEN]));
        // Partly off the right edge, its top still reachable.
        assert!(at(1300.0, 80.0, 1280.0, 800.0).fits(&[SCREEN]));
        // On the second display.
        assert!(at(1600.0, 100.0, 1280.0, 800.0).fits(&[SCREEN, RIGHT]));
        // No display known (a hidden window): only the size counts.
        assert!(at(-5000.0, -5000.0, 1280.0, 800.0).fits(&[]));
    }

    #[test]
    fn a_place_off_every_display_too_small_or_not_a_number_does_not_fit() {
        // On a display that is gone.
        assert!(!at(1600.0, 100.0, 1280.0, 800.0).fits(&[SCREEN]));
        // Its top above the screen: the title cannot be grabbed.
        assert!(!at(100.0, -700.0, 1280.0, 800.0).fits(&[SCREEN]));
        assert!(!at(100.0, 80.0, MIN_W - 1.0, 800.0).fits(&[SCREEN]));
        assert!(!at(100.0, 80.0, 1280.0, MIN_H - 1.0).fits(&[SCREEN]));
        assert!(!at(f32::NAN, 80.0, 1280.0, 800.0).fits(&[SCREEN]));
    }

    #[test]
    fn with_no_display_listed_a_place_is_checked_against_the_primary_one() {
        let gone = at(-90000.0, -90000.0, 1000.0, 700.0);
        assert!(!gone.fits(&known(vec![], Some(SCREEN))));
        assert!(at(100.0, 80.0, 1000.0, 700.0).fits(&known(vec![], Some(SCREEN))));
        // Listed displays are used as they are; with none known at all, only the size counts.
        assert_eq!(known(vec![RIGHT], Some(SCREEN)), vec![RIGHT]);
        assert!(gone.fits(&known(vec![], None)));
    }

    #[test]
    fn a_place_on_the_visible_area_stays_as_it_is() {
        let p = at(100.0, 80.0, 1100.0, 700.0);
        assert_eq!(p.fit(SCREEN), p);
        let maximized = Place {
            maximized: true,
            ..p
        };
        assert_eq!(maximized.fit(SCREEN), maximized);
    }

    #[test]
    fn a_place_larger_than_the_visible_area_or_over_its_edge_is_shrunk_and_moved_onto_it() {
        // A 1024 x 768 screen with a 25 pt menu bar and the Dock below: 1024 x 718 to use.
        let small: Display = (0.0, 25.0, 1024.0, 718.0);
        let fitted = at(90.0, 110.0, 1280.0, 800.0).fit(small);
        assert_eq!((fitted.w, fitted.h), (1024.0, 718.0 - BAR_H));
        assert_eq!((fitted.x, fitted.y), (0.0, 25.0));
        // Its width fits, its right edge and bottom do not: it moves left and up.
        let moved = at(90.0, 110.0, 1000.0, 700.0).fit(small);
        assert_eq!((moved.w, moved.h), (1000.0, 700.0f32.min(718.0 - BAR_H)));
        assert_eq!(moved.x, 1024.0 - 1000.0);
        assert_eq!(moved.y + BAR_H + moved.h, 25.0 + 718.0);
        // Partly off the right or the top edge: moved back.
        let right = at(1300.0, 80.0, 1280.0, 800.0).fit(SCREEN);
        assert_eq!((right.x, right.w), (1440.0 - 1280.0, 1280.0));
        let above = at(100.0, -50.0, 800.0, 600.0).fit(SCREEN);
        assert_eq!(above.y, 0.0);
        // On a second display: kept on it.
        let other = at(1600.0, 100.0, 1280.0, 800.0).fit(RIGHT);
        assert_eq!(other, at(1600.0, 100.0, 1280.0, 800.0));
    }

    #[test]
    fn the_first_place_is_centred_and_fitted() {
        let big = Place::first(SCREEN);
        assert_eq!((big.w, big.h), (FIRST_W, FIRST_H));
        assert_eq!(big.x, (1440.0 - FIRST_W) / 2.0);
        assert_eq!(big.fit(SCREEN), big);
        let small: Display = (0.0, 25.0, 1024.0, 718.0);
        let first = Place::first(small);
        assert_eq!((first.x, first.y, first.w), (0.0, 25.0, 1024.0));
        assert_eq!(first.h, FIRST_H.min(718.0 - BAR_H));
    }

    #[test]
    fn a_place_is_on_the_area_holding_most_of_its_top() {
        assert_eq!(
            at(100.0, 80.0, 1280.0, 800.0).area(&[SCREEN, RIGHT]),
            Some(SCREEN)
        );
        assert_eq!(
            at(1400.0, 80.0, 1280.0, 800.0).area(&[SCREEN, RIGHT]),
            Some(RIGHT)
        );
        assert_eq!(
            at(-9000.0, 80.0, 1280.0, 800.0).area(&[SCREEN, RIGHT]),
            None
        );
    }

    #[test]
    fn a_kept_place_is_read_back_and_one_that_does_not_fit_is_not() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path(), &[SCREEN]), None, "none kept yet");
        let place = Place {
            maximized: true,
            ..at(120.0, 60.0, 1100.0, 700.0)
        };
        save(dir.path(), &place).unwrap();
        assert_eq!(load(dir.path(), &[SCREEN]), Some(place));
        assert_eq!(load(dir.path(), &[RIGHT]), None, "its display is gone");
        assert!(path(dir.path()).exists(), "kept for when it comes back");
        // Unreadable: none, and its bytes moved aside to window.json.bak.
        std::fs::write(path(dir.path()), b"{").unwrap();
        assert_eq!(load(dir.path(), &[SCREEN]), None, "unreadable");
        assert!(!path(dir.path()).exists());
        let bak = dir.path().join("app").join("window.json.bak");
        assert_eq!(std::fs::read(&bak).unwrap(), b"{");
        save(dir.path(), &place).unwrap();
        assert_eq!(load(dir.path(), &[SCREEN]), Some(place));
    }
}
