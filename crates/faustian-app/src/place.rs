//! Where the window was when it closed (`<root>/app/window.json`): its size and position in
//! screen points, and whether it filled the screen, so that it opens there again. A kept place
//! is used only if it is a usable size and its top lies on a display (a display unplugged since
//! leaves the window off screen otherwise).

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

/// The kept place, if there is a readable one that [`Place::fits`] `displays`.
pub fn load(root: &Path, displays: &[Display]) -> Option<Place> {
    let place: Place = serde_json::from_slice(&std::fs::read(path(root)).ok()?).ok()?;
    place.fits(displays).then_some(place)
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
        std::fs::write(path(dir.path()), b"{").unwrap();
        assert_eq!(load(dir.path(), &[SCREEN]), None, "unreadable");
    }
}
