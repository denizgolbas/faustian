//! Deneme S7: the agent browser over CDP, without Electron or Playwright.
//!
//! - [`cdp`]: the pipe transport (`--remote-debugging-pipe`, NUL-framed JSON, flat sessions).
//! - [`browser`]: launching a headless Chromium, one browser context per chat, the tools.
//! - [`outline`]: `read_page`'s outline from the accessibility tree, refs for `click_element`.
//!
//! Unix only for now (fd 3/4 pipes); Windows passes the pipe handles differently (see RAPOR.md).

pub mod browser;
pub mod cdp;
pub mod outline;
