//! S3 spike (psd1cs): today's shell page and six chat pages, one web view per pane.
//!
//! Built on bridge v0 (`s1-bridge`, wqeph2): the v2 pages run unchanged as islands, each a
//! top-level document on its kind's origin, talking through the bridge envelope.
//!
//! The island origin is the bridge's (`s1_bridge::origin`): on WebView2
//! `https://faustian-island.<kind>.localhost`, the answer to this item's first question
//! (`chat`, `shell` and `web` are real top-level domains). `safe_origin` holds the tests
//! of what this crate makes of it.
//!
//! - [`pages`]: v2's `media/` files packaged as the `chat` and `shell` islands;
//! - [`synth`], [`hub`]: synthetic chats and the fake hub that streams them;
//! - [`control`]: one bridge session per island, and when things happened;
//! - [`mem`]: memory of the app and the engine's processes, and which island is in which;
//! - [`layout`], [`args`], [`stats`]: the pane grid, the command line, percentiles;
//! - [`mutate`]: deliberate faults (cargo feature `test-hooks`) the checks must catch.
//!
//! The hosts (`host_linux`, `host_win`, `host_mac`) and the scenario driver (`app`) each
//! build on their own OS only.

use std::{borrow::Cow, sync::Arc};

pub mod args;
pub mod control;
pub mod hub;
pub mod layout;
pub mod mem;
pub mod mutate;
pub mod pages;
#[cfg(test)]
mod safe_origin;
pub mod stats;
pub mod synth;

#[cfg(target_os = "linux")]
pub mod host_linux;
#[cfg(target_os = "macos")]
pub mod host_mac;
#[cfg(windows)]
pub mod host_win;

#[cfg(any(target_os = "linux", windows, target_os = "macos"))]
pub mod app;

/// A rectangle in the parent window's client area, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The scheme handler: a request URL as wry hands it over, and the response.
pub type Serve = Arc<dyn Fn(&str) -> http::Response<Cow<'static, [u8]>> + Send + Sync>;
