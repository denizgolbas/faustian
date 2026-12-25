//! S1.4 spike: host a WebKitGTK "island" as an X11 child window of a GPUI window, on an X11
//! session and on a Wayland session through XWayland (plan/03-ui-stack-deep.md §5.4).
//!
//! The parts that need no display (which backend to start on, where the island goes, the
//! arguments, the page's files) are plain functions here so they are tested on every OS.
//! The host itself ([`host`]) is Linux-only.

pub mod args;
pub mod backend;
pub mod geometry;
pub mod page;

#[cfg(target_os = "linux")]
pub mod host;

/// Title of the spike's window; `ci/matrix.sh` finds the window by it.
pub const WINDOW_TITLE: &str = "Faustian ada denemesi";

/// Height of the native top bar, in logical pixels. The island starts right below it.
pub const TOP_BAR_HEIGHT: f32 = 40.0;
