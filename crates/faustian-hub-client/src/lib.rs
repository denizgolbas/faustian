//! `faustian-hub-client` (HUB-11, plan/05-agents-terminal-hub-deep.md §2.3 and §4): how the app,
//! the CLI, relays and the jobs tick reach faustiand.
//!
//! - [`ensure_running`]: connect; when nothing answers and starting is allowed, start faustiand
//!   detached and wait until it is ready ([`start`]); report a v2 hub, a hung hub and a failed
//!   start with their own errors ([`ConnectError`]).
//! - [`HubClient`]: call, subscribe, and resume after a drop with nothing lost (faustian-link's
//!   `seq` resume), starting the hub again if it died.
//! - [`AppHub`] ([`app`]): the few calls `faustian-app` makes for Ü0 (accounts, start a chat,
//!   open it, send, stop), on the preview root, never v2's `~/.faustian`.
//!
//! Built on `faustian-link` (the wire client: handshake, cookie, calls, subscriptions, reconnect,
//! per-stream caps) and `faustian-hub-life` (the data root, `hub.json`, liveness). It speaks
//! nothing on the wire that faustian-link does not.
//!
//! `faustian-hubd-stub` (in `src/bin`) stands in for faustiand in the tests until the hub's wire
//! layer exists: the real life cycle (lock, `hub.json`, address, cookie) with a few ops.

pub mod app;
pub mod client;
pub mod start;

pub use app::{Account, AppHub, OpenChat, StartedChat};
pub use client::{ConnectError, HubClient, HubOpts, ensure_running};
pub use start::{HubProgram, StartError, Starter};
