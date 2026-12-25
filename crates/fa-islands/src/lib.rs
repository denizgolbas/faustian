//! UI-1.14 and UI-1.31 (3d71k6): the island manager and the island work rules of the UI thread.
//!
//! Every chat pane is its own web view, an island (plan/03-ui-stack-deep.md §4.8). Islands cost
//! memory, and S3 (psd1cs, `spikes/psd1cs/RAPOR.md` §5) measured how much: on WebView2 each chat
//! island is its own renderer process, 56–66 MB with a 300-item chat, and `chats-5` (five awake
//! chats) took 386–397 MB of islands against the 195 MB budget. This crate decides which island
//! is live, warm or frozen so the caps and the budget hold where they can, and says so where
//! they cannot:
//!
//! - [`limits`]: `ui.liveIslands` and `ui.islandMemoryBudget`, read from the limit registry
//!   (plan/18) through [`limits::LimitSource`], with the registry's range rule (no silent clip);
//! - [`manager`]: [`IslandManager`], the state machine. Pure: it takes events and the time and
//!   returns host commands, so every rule is a unit test;
//! - [`sched`]: the per-frame budget for island work (at most one web view creation per frame,
//!   the rest of the frame's island work bounded; plan/03 §2);
//! - [`watchdog`]: the debug UI-thread watchdog that times every island call per frame
//!   (UI-1.31: no frame over 16 ms from island work).
//!
//! The hosts (WebView2, WebKitGTK, WKWebView) are not here; the E2E harness
//! (`crates/fa-islands-e2e`) drives real ones with this crate.

pub mod limits;
pub mod manager;
pub mod sched;
pub mod watchdog;

pub use limits::{LimitError, LimitSource, Limits};
pub use manager::{Cmd, IslandId, IslandManager, Kind, State, Status, Visibility, Why};
