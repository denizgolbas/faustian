//! Linux and Windows: the island host (`host`) for the shared window (`crate::window`).
//!
//! On these two the web view is a child window of the GPUI window (WebKitGTK on X11,
//! WebView2), from the shared `fa-island-host` crate; `host` gives it the interface the
//! window already uses on macOS (`crate::mac::host`).

pub mod host;
