//! One agent process and the ACP (Agent Client Protocol) conversation with it.
//!
//! The agent runs as a child process and speaks JSON-RPC 2.0, one message per line, on its stdin
//! and stdout (v2's `extension/acp.js`). Claude Code speaks ACP through its adapter,
//! `@agentclientprotocol/claude-agent-acp`, which runs on Node and drives the installed `claude`
//! (v2's `extension/core/agents.js`); [`claude_spec`] builds that command.
//!
//! ```text
//! let (agent, mut events) = Agent::start(spec, PermissionPolicy::Reject).await?;   // spawn + initialize
//! let session = agent.new_session(&cwd, &SessionOpts::default()).await?;          // session/new
//! let stop = agent.prompt(&session, "hello").await?;                              // session/prompt
//! //   … meanwhile `events` yields Text chunks, then TurnEnded, in the agent's order …
//! let exit = agent.shutdown().await;                                              // stdin closed, then killed
//! ```
//!
//! The hub (srgfc4) turns these events into `chat.*` events; nothing here knows the hub. This
//! replaces `faustiand`'s own `acp.rs` and `agent.rs` (#185), with the changes agreed with their
//! author: the turn's end is an event in the same ordered stream, the environment is an
//! allow-list, `Agent` is shared by reference, and a refused permission is still reported.
//! Not in this first version: the client's file system and terminal capabilities (the agent
//! uses its own tools), session load/resume, modes and models.

mod agent;
mod spec;
mod tools;
#[cfg(windows)]
mod win;

pub use agent::{
    Agent, AgentError, AgentEvent, ElicitationId, ExitInfo, PROTOCOL_VERSION, PermAnswer,
    PermOption, PermissionId, PermissionPolicy, SHUTDOWN_GRACE, SessionId, SessionOpts, StopReason,
};
pub use spec::{
    ADAPTER_PACKAGE, ADAPTER_VERSION, ADAPTERS_ENV, AdapterFallback, AgentSpec, ClaudeOpts,
    KEEP_ENV, LOOKED_IN, Need, TEST_ACP_ENV, TEST_PROGRAM_DIRS_ENV, VersionNote, account_dir,
    adapter_entry, check_account, claude_install_command, claude_spec, claude_spec_in,
    install_hint, list_accounts, list_accounts_of, program_path, setup, setup_in, sign_in_command,
    sign_in_hint, sign_in_then, signed_in, used, version_note, which,
};
pub use tools::{CLAUDE, Seen, TOOLS, Tool, tool};
#[cfg(windows)]
pub use win::{Job, open_process};
