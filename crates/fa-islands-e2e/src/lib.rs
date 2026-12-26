//! The island manager (`fa-islands`) on real web views: the `chats-5` scene of plan/09 with
//! v2's chat pages (S3's packaging and fake hub), the live cap and the memory budget read from
//! the limit registry and lowered while it runs, and the UI-thread watchdog (UI-1.14, UI-1.31,
//! item 3d71k6).
//!
//! The manager decides; this harness carries its commands out through the frame scheduler and
//! then checks what the *host* has, not what the manager says it has ([`truth`]): how many
//! chat web views exist and are shown, how many exist hidden, what the engine's processes use
//! against the registry's budget, whether every shown pane shows its page or its snapshot.
//! Deliberate faults ([`fault`], cargo feature `test-hooks`) show that each check can fail.
//!
//! - `host_linux`: WebKitGTK on its own GTK thread; creating a web view does not wait for it
//!   (S3's host waited on the UI thread until the view existed).
//! - `host_win`: WebView2 through the app's own island host (`fa-island-host`), which makes
//!   the web views on a thread of its own; the watchdog counts a creation for as long as it
//!   lasts, and the pages' messages as they are handled on the UI thread.
//! - `mail`: the pages' messages, answered within each frame's budget.
//! - `cpu`: the UI thread's CPU time on Windows, so the watchdog can tell a message handler the
//!   machine stopped from one that worked.
//! - `app`: the GPUI window, the scene and the report.

pub mod args;
pub mod cpu;
pub mod fault;
pub mod mail;
pub mod truth;

#[cfg(target_os = "linux")]
pub mod host_linux;
#[cfg(windows)]
pub mod host_win;

#[cfg(any(target_os = "linux", windows))]
pub mod app;
