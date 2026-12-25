//! faustiand's life cycle (HUB-12, plan/05-agents-terminal-hub-deep.md §2.2, §2.3).
//!
//! - [`paths`]: the files under the data root `R` (`run/faustiand.lock`, `run/hub.json`,
//!   `remote/hub.log`).
//! - [`lock`]: the single-instance lock. Whoever holds `faustiand.lock` is the hub; the OS
//!   releases it on any death (`flock` on Unix, `LockFileEx` on Windows, via `std::fs::File`).
//! - [`hub_json`]: `run/hub.json`, written by temp file + rename.
//! - [`start`]: the start sequence (lock → crash journal → `hub.json` starting → stale socket →
//!   ready) and the clean stop.
//! - [`idle`]: the idle policy table, as a pure tracker driven by a [`clock::Clock`].
//! - [`log`]: `remote/hub.log` with rotation at 10 MB × 3.
//! - [`status`]: what `faustian hub status --json` prints, read from the files without
//!   connecting and without touching the lock.
//!
//! Nothing here speaks the wire protocol. The protocol number comes from `faustian-proto`; where
//! the hub listens (socket or pipe name) comes from `faustian_link::discover`, the rule's only
//! owner (plan/13, "Windows boru adının özeti").

pub mod clock;
pub mod hub_json;
pub mod idle;
pub mod liveness;
pub mod lock;
pub mod log;
pub mod paths;
pub mod start;
pub mod status;

pub use clock::{Clock, FakeClock, SystemClock};
pub use hub_json::{HubJson, HubState};
pub use idle::{Hold, Holds, IdlePolicy, IdleTracker, Verdict};
pub use lock::{HubLock, LockAttempt};
pub use log::RotatingLog;
pub use paths::Root;
pub use start::{Begin, Hub, HubInfo, StartOpts};
pub use status::HubStatus;
