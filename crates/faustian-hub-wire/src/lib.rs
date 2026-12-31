//! faustiand's wire layer and observation (HUB-13, HUB-39; item zzweap).
//!
//! - [`listen`]: the listener at `faustian_link::discover`'s address (Unix socket 0600; Windows
//!   pipe with an owner-only DACL, first instance only, so a squatted name fails the start).
//! - [`reader`]: cursor readers. [`reader::ConnReader`] tells NDJSON from framed by the first
//!   bytes and holds at most 64 KiB before the handshake; [`reader::LineReader`] reads agent
//!   stdout lines of any size in O(n) and skips one over its limit.
//! - [`encode`]: a message as pieces; results over 256 KiB go as `chunk`s (protocol 4).
//! - [`lanes`]: the outbound queue: four priority lanes, the per-client byte cap, `TOO_SLOW`.
//! - [`server`]: one connection end to end (handshake, cookie, `bye`s, writer task) behind a
//!   [`server::Handler`] for the ops.
//! - [`metrics`]: the data of `hub.metrics`.
//! - [`doctor`]: `hub doctor`: stale lock, wrong schema hash, missing sidecar, a v2 hub running.
//!
//! Built on `faustian-proto` (codecs, types), `faustian-link` (address rule, cookie, client) and
//! `faustian-hub-life` (root, lock, `hub.json`); none of their rules is copied here.

pub mod doctor;
pub mod encode;
pub mod lanes;
pub mod listen;
pub mod metrics;
pub mod reader;
pub mod server;
pub mod verify;

pub use encode::{Encoder, Rejoin};
pub use lanes::{Lane, Outbox};
pub use listen::Listener;
pub use reader::{ConnReader, Incoming, LineReader, ReadEnd};
pub use server::{Conn, Handler, HubError, NoOps, Note, Origin, SendError, ServeOpts, Server};
