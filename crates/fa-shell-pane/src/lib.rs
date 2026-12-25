//! The shell pane (g3y7t7, after faustian-app's `shell_state`): what v2's shell page draws,
//! built from the hub's chat list and accounts, and what it asks for, carried out. Pure, as
//! `fa-chat-pane` is: no async, no GPUI, no web view. The host feeds it the page's envelopes
//! (bridge v1, shell kind) and the hub's answers, and does what comes out:
//!
//! - [`Out::Page`]: post it to the shell island;
//! - [`Out::Hub`]: call the hub (`fa-shell-live` does: `events.subscribe` as a stream, the rest
//!   with `call_raw`, answered as [`HubIn::Reply`] by tag);
//! - [`Out::App`]: what only the window can do (show a chat over the page's slot, …).
//!
//! | hub op | when | comes back as |
//! |---|---|---|
//! | `events.subscribe {kinds: ["chat.list"]}` | [`ShellPane::start`] | [`HubIn::List`] each time the list changes (its answer's list first; a reset's list) |
//! | `accounts.list` | [`ShellPane::start`] | [`HubIn::Reply`] |
//! | `agent.start {account, folder, prompt?, nickname?}` | the new agent dialog, [`ShellPane::start_agent`] | [`HubIn::Reply`]: [`App::Started`] and the chat shown |

pub mod pane;
pub mod state;

pub use pane::{App, Call, HubIn, Out, ShellPane, Slot};
pub use state::{Ask, Start};
