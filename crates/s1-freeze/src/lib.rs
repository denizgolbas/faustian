//! UI-S1.9 spike (8vqsp0): freeze. A native popup drawn above a web island, using a cached
//! snapshot of the island (plan/03-ui-stack-deep.md §4.7), on bridge v0 (s1-bridge).
//!
//! The parts here need no display and are tested on every OS:
//! - [`limits`]: `ui.popupCards` from faustiand's limit registry (plan/18);
//! - [`cards`]: popup cards capped by that limit, the rest queued;
//! - [`freeze`]: the freeze service as a state machine (hide, focus, nesting, snapshot refresh);
//! - [`frames`]: reading a screen capture of the window (live, frozen, covered, hole);
//! - [`page`]: the island page; [`report`]: the verdict; [`fault`]: faults for the self-check.
//!
//! The hosts (Linux WebKitGTK, Windows WebView2, macOS WKWebView) are in the binary.

pub mod args;
pub mod cards;
pub mod fault;
pub mod frames;
pub mod freeze;
pub mod limits;
pub mod page;
pub mod report;

/// Height of the native top bar, logical px.
pub const TOP_BAR_HEIGHT: f32 = 40.0;
/// Window content size, logical px.
pub const WINDOW_W: f32 = 900.0;
pub const WINDOW_H: f32 = 600.0;
/// The popup, logical px, centred over the island.
pub const POPUP_W: f32 = 320.0;
pub const POPUP_H: f32 = 160.0;
/// The marker square in the top bar, logical px from the window's top-right corner.
pub const MARKER_SIZE: f32 = 24.0;
pub const MARKER_RIGHT: f32 = 16.0;
/// The native strip under the island that carries the second marker, logical px.
pub const BOTTOM_BAR_HEIGHT: f32 = 12.0;

/// A rectangle in device pixels, relative to the window's client area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Logical to device pixels: edges rounded, size at least 1×1 (as s1-island-linux does).
pub fn to_physical(x: f32, y: f32, w: f32, h: f32, scale: f32) -> PhysRect {
    let left = (x * scale).round() as i32;
    let top = (y * scale).round() as i32;
    let right = ((x + w) * scale).round() as i32;
    let bottom = ((y + h) * scale).round() as i32;
    PhysRect {
        x: left,
        y: top,
        w: (right - left).max(1) as u32,
        h: (bottom - top).max(1) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_rect() {
        assert_eq!(
            to_physical(0., 40., 900., 560., 1.0),
            PhysRect {
                x: 0,
                y: 40,
                w: 900,
                h: 560
            }
        );
        assert_eq!(
            to_physical(0., 40., 900., 560., 1.5),
            PhysRect {
                x: 0,
                y: 60,
                w: 1350,
                h: 840
            }
        );
        assert_eq!(to_physical(1., 1., 0., 0., 1.0).w, 1);
    }
}
