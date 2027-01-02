//! faustiand (srgfc4, Ü0 scope): the hub process.
//!
//! - [`daemon`]: the life cycle (faustian-hub-life: lock, `hub.json`, cookie, address), the wire
//!   (faustian-hub-wire's listener and server) and the stop rules.
//! - [`hub`]: the ops and the agent sessions; [`chats`]: transcripts, deltas, subscribers.
//! - The agent processes are faustian-agent's (ACP over the agent's stdio).
//! - [`events`]: hub-wide events (`events.subscribe`: the live chat list).
//! - [`handover`]: a chat handed over closes once the new one is at work.
//! - [`limit`]: a turn stopped by the account's usage limit, and when it opens again.
//! - [`options`]: a chat's settings (model, mode) as the agent offers them; automatic modes.
//! - [`places`]: the folders the new agent dialog offers, with their branches.
//! - [`projects`]: work-item projects, read from the files v2 keeps (dvvkc0).
//! - [`tools`]: a tool call as a chat item, merged from the agent's updates.
//! - [`store`]: chats on disk under the data root, so they outlive the hub.
//! - [`ask`]: `faustiand ask`, a command-line client (start the hub if needed, send, print).
//! - [`team`]: "Ekip", the team socket a team chat's agent reaches the hub through; [`mcp`]:
//!   `faustiand mcp`, the MCP server that agent runs.
//! - [`term`]: the terminals (`term.*`): PTYs in the hub, watched by the app.

/// `eprintln!`, but a closed stderr (the terminal or the process that started the hub gone)
/// takes nothing and stops nothing, where `eprintln!` would panic.
#[macro_export]
macro_rules! errln {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr().lock(), $($t)*);
    }};
}

pub mod accounts;
pub mod agent_folder;
pub mod ask;
pub mod attach;
pub mod chats;
pub mod compaction;
pub mod daemon;
pub mod docker;
pub mod events;
pub mod handover;
pub mod hub;
pub mod limit;
pub mod limits;
pub mod mcp;
pub mod mcp_signin;
pub mod options;
pub mod places;
mod private_file;
pub mod projects;
pub mod reach;
pub mod reach_file;
pub mod search;
#[cfg(windows)]
pub mod session_end;
pub mod signins;
pub mod sleep;
pub mod store;
pub mod subagents;
pub mod team;
pub mod term;
pub mod tools;
pub mod tree;
pub mod usage;
pub mod worktree;
