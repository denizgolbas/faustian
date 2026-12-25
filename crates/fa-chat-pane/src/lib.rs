//! The chat pane's adapter (g3y7t7, Ü0 in plan/13): between the hub's chat ops
//! (`chat.subscribe` → `ChatPage`, `chat.delta`, `chat.send`, `chat.stop`, `chat.page`;
//! `schema/hub/ops/chats.json`, items in `schema/chat-items.json`) and the chat island, which
//! runs v2's `chat.js` on bridge v1 (`schema/island-bridge.json`, `fa-island-proto`).
//!
//! Pure: no async runtime, no GPUI, no web view. The app feeds it what the page and the hub
//! said and carries out what comes back ([`Out`]): envelopes to post to the island, calls to
//! make on the hub (`faustian-hub-client`). Until the hub runs chats, [`replay::Replay`]
//! plays a recorded (synthetic) session and answers `chat.send` with a scripted reply.
//!
//! - [`model`]: the items the pane holds, kept in step by `chat.delta`.
//! - [`pane`]: the pane's state machine.
//! - [`page`]: the shim that lets v2's `chat.js` (written for a VS Code web view) talk bridge
//!   v1, and the page skeleton.

pub mod model;
pub mod page;
pub mod pane;
pub mod replay;

pub use pane::{Call, ChatPane, HubIn, Out};
