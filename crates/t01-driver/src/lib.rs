//! T-0.1 spike (yf99c9): the test driver of plan/10-testing.md §2.4 ("way A").
//!
//! An app built with the cargo feature `automation` and started with `--automation <addr>`
//! connects to a test runner and answers JSON calls: `query`, `click`, `type`, `key`,
//! `wait_for`, `tree`, `events`, `quit`, and `island.query` / `island.click` / `island.type` /
//! `island.wait_for` / `island.eval` for the web island. Nothing comes to the front and no real
//! mouse or keyboard is used: native input enters through GPUI's `Window::dispatch_event`, island
//! calls go over bridge v0 (s1-bridge) to a test script only automation builds inject.
//!
//! - [`proto`]: the wire format (one JSON object per line) and the calls;
//! - [`core`]: the app-side state: the element registry of the last frame, the app's event log,
//!   the waits (woken by frames and events, never by a timer), the island calls in flight;
//! - [`page`]: the demo island's files and the injected `driver.js`;
//! - [`conn`] (feature `automation`): the app's connection to the runner;
//! - [`client`], [`scenario`] (feature `runner`): the runner and the spike's scenario;
//! - [`mutate`]: deliberate faults for the self-test (feature `test-hooks`).
//!
//! The GUI (GPUI window, native top bar, the island per OS) is in the `faustian-t01` binary.

#[cfg(feature = "runner")]
pub mod client;
#[cfg(feature = "automation")]
pub mod conn;
pub mod core;
pub mod mutate;
pub mod page;
pub mod proto;
#[cfg(feature = "runner")]
pub mod scenario;
