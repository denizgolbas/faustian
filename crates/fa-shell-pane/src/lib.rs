//! The shell pane (g3y7t7, after faustian-app's `shell_state`): what v2's shell page draws,
//! built from the hub's chat list and accounts, and what it asks for, carried out. Pure, as
//! `fa-chat-pane` is: no async, no GPUI, no web view. The host feeds it the page's envelopes
//! (bridge v1, shell kind) and the hub's answers, and does what comes out:
//!
//! - [`Out::Page`]: post it to the shell island;
//! - [`Out::Hub`]: call the hub (`fa-shell-live` does: `events.subscribe` as a stream, the rest
//!   with `call_raw`, answered as [`HubIn::Reply`] by tag);
//! - [`Out::App`]: what only the window can do (show a chat over the page's slot, …); every
//!   answered call on a chat comes as [`App::Called`], done or with its error.
//! - The page's `attach.begin`, `attach.chunk`, `attach.end` (an image pasted or dropped in the
//!   new agent dialog, `assets/shell/attach.js`) are answered here
//!   ([`fa_chat_pane::attach::Attachments`]); a whole one is given to v2 as one of the dialog's
//!   files (`newFiles {files: [{name, path}]}`, its path the image's token).
//!
//! | hub op | when | comes back as |
//! |---|---|---|
//! | `events.subscribe {kinds: ["chat.list", "chat.gone", "projects.changed", "reach.changed", …, "owner.card"]}` | [`ShellPane::start`] | [`HubIn::List`] each time the list changes (its answer's list first; a reset's list); [`HubIn::Gone`]: a shown chat that left gives way to the open chat that did something last ([`App::Show`]), or [`App::Hide`] when none is left; [`HubIn::ProjectChanged`]: the project shown in the projects view is read again, and on the review one of the projects it reads; [`HubIn::ReachChanged`]: the settings, when shown, read `reach.get` again |
//! | `accounts.list` | [`ShellPane::start`] | [`HubIn::Reply`] |
//! | `agent.start {account, folder, prompt?, nickname?, attachments?, team?}` | the new agent dialog (`attachments`: the images pasted or dropped there, `newStart {files}`; `team`: its "Ekip" on, `newStart {team}`), [`ShellPane::start_agent`] | [`HubIn::Reply`]: [`App::Started`] and the chat shown |
//! | `chat.close {chat, stop?}` | a row's `close`, [`ShellPane::close`] | when it was shown, the open chat that did something last is shown ([`App::Show`]), or [`App::Hide`] when none is left; [`App::Called`] with its error (`NEEDS_CONFIRM` for one at work without `stop`) |
//! | `chat.forget {chat}` | `forget`, [`ShellPane::forget`] | it leaves the history; when it was shown, as for `chat.close` |
//! | `chat.rename {chat, nickname}` | `rename`, [`ShellPane::rename`] | its rows redrawn with the nickname (the hub sends no list for it) |
//! | `chat.flag {chat, flag, on}` | a row's star or menu (`flag`), [`ShellPane::flag`] | the row redrawn with the mark |
//! | `chat.team {chat, on: false}` | the chat header's "Ekip açık" menu, "Ekibi kapat" (`teamOff {chat}`, `assets/shell/team.js`) | the row's `team` off; `shell.pageMsg {page: "team", msg: {chat, op: "off", team, note?}}` (or `error`) |
//! | `team.stop {chat}` | the same menu's "Ekibi durdur" (`teamStop {chat}`) | the rows of the chats stopped, their team off; `shell.pageMsg {page: "team", msg: {chat, op: "stop", stopped}}` (how many; or `error`) |
//! | `chat.send {chat, text: "Devam et"}` | a row's `act: "continue"`, [`ShellPane::go_on`] | [`App::Called`] |
//! | `chats.history` | `route: "history"`, [`ShellPane::route`] | the history view's data (`areaData.history`) |
//! | `usage.history {days}` | `route: "history"` and `historyDays` | the history's figures for its period (`figures`, the tiles and the chart; [`state::usage_figures`]); an answer for another period is dropped |
//! | `chat.resume {chat}` | `resume` (history's "Kaldığı yerden devam et"), [`ShellPane::resume`] | the chat shown, the view back on the chats; an open chat is shown without the call |
//! | `places.list` | the new agent dialog opened (`newAgent`), for the next one | the folders the hub knows and its worktrees; to a dialog still open, `newPlaces {places}`: its folders as read now |
//! | `chats.history` | the new agent dialog's `newEarlier {account, cwd}` ("Şuradan devam") | `newEarlier {account, cwd, list}` to the dialog: that account's closed chats in that folder ([`state::earlier`]) |
//! | `accounts.list` | `act: "handover"` ("Devret", "Başka hesapla" on a limit), `resumeOther` (history's "Başka hesapla devam et") | `shell.pageMsg {page: "handover"}`: the page's account menu (`assets/shell/handover.js`), every other account, one signed out or at its limit not to be picked |
//! | `chat.handover {chat, account, way?}` (a closed chat `chat.resume`d first) | `handoverTo {chat, account, way?}` (the account picked in that menu, then "summary" or "transcript") | [`App::Called`], then the new chat shown |
//! | `chat.resume {chat}`, then `chat.send {chat, text, attachments?}` | `newStart {resume, task?, files?}` (an earlier chat picked in the dialog) | the dialog closes (`newDone`), the chat shown, its task sent; or the dialog says why |
//! | `reach.get` | `route: "settings"` (the rail's gear, ⌘,), [`HubIn::ReachChanged`] while they show | the settings' data (`areaData.settings.reach`: `{reach, always, chats}`), or `error` |
//! | `reach.set {reach}`, `{mayStart}`, `{mayCreateProjects}` | the settings' choice (`reachSet {reach}`), its switches (`reachMayStart {on}`, `reachMayCreate {on}`) | `areaData.settings`: the setting now, or `note.error`; `busy` while it is out |
//! | `limits.list {key: "projects.closeFinishedChats"}` | `route: "settings"` | "Biten maddenin sohbeti kapansın" (`areaData.settings.closeFinished`: on or off), or `closeError` |
//! | `limits.set {key: "projects.closeFinishedChats", choice: "on" \| "off"}` | its switch (`closeFinishedSet {on}`) | `areaData.settings.closeFinished` now, or `note {error, closeFinished}`; `busy` while it is out |
//! | `limits.list {key: "ui.fontSize"}` | the start, `route: "settings"` | "Yazı boyutu" (`areaData.settings.fontSize`, px), and the window told when it changed (`App::FontSize`: every page drawn at it over 13) |
//! | `limits.set {key: "ui.fontSize", value}` | Görünüm's slider let go (`fontSizeSet {px}`, 12 to 18) | `areaData.settings.fontSize` now and `App::FontSize`, or `note {error, fontSize}`; `busy` while it is out |
//! | `reach.unlink {chats: [a, b]}` | a pair's "Kaldır" (`reachUnlink {chats}`) | `areaData.settings`: `note.removed` (the pair), or `note.error`; `busy` while it is out |
//! | `chat.page {chat, limit: 200, before?}`, page by page to the chat's start | [`ShellPane::background`], which the host calls after each step: a chat just shown, and again once its turn is over and it changed | the right panel's changed files (`areaData.detail.changes`, [`state::changes`]) |
//! | `chat.mcp {chat}` | [`ShellPane::background`]: the shown chat, again when its state changes, on `chat.mcpChanged {chat}` ([`HubIn::McpChanged`]) and `mcpServers.changed` | the head's "MCP N" chip and its panel (98k3ly, `assets/shell/mcp.js`): `areaData.mcp` (`{chat, servers, agent, reloads, pending, waitsFor, busy, note, error}`) |
//! | `chat.mcpSet {chat, key, on}` | the panel's switch (`mcpSet {chat, key, on}`) | `areaData.mcp.note`: `{key, on, applies}`, or `{key, error}` (`mcp_no_reload` in the user's words, [`state::chat_mcp_refusal`]); `busy` while it is out; read again |
//! | `chat.mcpRefresh {chat}` | the panel's "Araçları yenile" (`mcpRefresh {chat}`) | `areaData.mcp.note`: `{refresh, queued}` or `{refresh, error}` |
//! | `owner.cards` | the event stream open, anew or after a reset ([`HubIn::Subscribed`]) | the owner's open cards (98k3ly), to the page's owner layer: `shell.pageMsg {page: "owner", msg: {op: "cards", cards}}` (`assets/shell/owner.js`); none when this is not the proven window |
//! | (`owner.card` events) | each card opened, armed or ended ([`HubIn::OwnerCard`]) | `shell.pageMsg {page: "owner", msg: {op: "card", card}}`; the open ones kept for a page made again |
//! | `owner.answer {card, allow}` | the layer's "Onayla" or "Reddet" (`ownerAnswer {card, allow}`) | `{op: "answered", card, allowed}`, or `{op: "answered", card, error}` in the user's words ([`state::owner_refusal`]); the card's own event closes it |

pub mod pane;
pub mod plans;
pub mod state;

pub use pane::{App, Call, HubIn, Out, ShellPane, Slot};
pub use state::{Ask, Flag, Layout, MAX_PANES, PaneOp, Panes, Route, Start};
