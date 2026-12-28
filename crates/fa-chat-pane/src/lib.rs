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
//! `fa-chat-live` does all of this over `faustian_hub_client::AppHub` (an async task the app
//! spawns). What it does:
//!
//! | [`Out::Hub`] call | do | then feed back |
//! |---|---|---|
//! | `chat.subscribe` | `hub().subscribe(Subscription::chat(chat)` with `tail` and `form: full`) (raw: v2's page reads fields the typed `ChatPage` drops; full: it cannot fetch the rest of a cut text) | `page` as [`HubIn::Page`]; each `StreamItem::Event` `chat.delta` as [`HubIn::Delta`]; `Reset(data)` and `Resumed {exact: false, data}` as [`HubIn::Page`] |
//! | `chat.send` | `send(chat, text)` | nothing: the answer streams as deltas |
//! | `chat.stop` | `stop(chat)` | nothing |
//! | `chat.page` | `hub().call_raw("chat.page", args)` | [`HubIn::Paged`] with the call's `tag` |
//! | `permission.answer` | `hub().call_raw("permission.answer", args)` | nothing: the card changes by a delta |
//!
//! Any failed call: [`HubIn::Failed`]. Freezing (`fa_islands`): the page answers
//! `sys.visibility {freezing}` with `sys.stateSave {data: {draft}}`; on that `Inbound::App` call
//! `IslandManager::saved` and keep `IslandBridge::state()` for the next island's
//! `IslandBridge::set_state`, so the half-typed message comes back. Page side: hand [`ChatPane::on_page_ready`] the
//! island's `Inbound::Ready` and [`ChatPane::on_page`] its `Inbound::App` envelopes; post
//! every [`Out::Page`] envelope to the island.
//!
//! - [`attach`]: images the page hands over (`attach.begin`/`chunk`/`end`) for the next
//!   `chat.send`.
//! - [`model`]: the items the pane holds, kept in step by `chat.delta`.
//! - [`pane`]: the pane's state machine.
//! - [`page`]: the shim that lets v2's `chat.js` (written for a VS Code web view) talk bridge
//!   v1, and the page skeleton.

pub mod attach;
pub mod drafts;
pub mod limit;
pub mod model;
pub mod more;
pub mod notice;
pub mod outcome;
pub mod page;
pub mod pane;
pub mod reach;
pub mod replay;
pub mod views;

pub use pane::{Call, ChatPane, HubIn, Out};
