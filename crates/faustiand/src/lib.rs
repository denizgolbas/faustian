//! faustiand (srgfc4, Ü0 scope): the hub process.
//!
//! - [`daemon`]: the life cycle (faustian-hub-life: lock, `hub.json`, cookie, address), the wire
//!   (faustian-hub-wire's listener and server) and the stop rules.
//! - [`hub`]: the ops and the agent sessions; [`chats`]: transcripts, deltas, subscribers.
//! - [`acp`]: the ACP connection to an agent process; [`agent`]: how that process is started.
//! - [`ask`]: `faustiand ask`, a command-line client (start the hub if needed, send, print).

pub mod acp;
pub mod agent;
pub mod ask;
pub mod chats;
pub mod daemon;
pub mod hub;
