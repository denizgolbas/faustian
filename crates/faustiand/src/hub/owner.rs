//! Owner cards (98k3ly, plan/19-pencere-kaniti-tr.md §3 "Sahip kartı"): what only the owner
//! allows, asked for from somewhere other than the window that started the hub.
//!
//! - **Who asks:** the user's terminal (a `cli` connection on the hub's socket whose process is the
//!   user's, `agents.treeCheck` on: [`crate::tree::Rules::User`]) and an MCP client outside
//!   Faustian that holds the op's grant (`mcpServers`). The proven window does it at once and
//!   opens no card. An agent's process, or one whose process is not known, opens none either: the
//!   gate refuses it first (`agent_tree`, `origin_unknown`, [`crate::tree::gate`]), so an agent
//!   cannot flood the owner with cards to get one allowed. Any other connection (a window that did
//!   not start the hub, the CLI with the check off) is refused `proven_window_only`.
//! - **What it says:** who asked (`by: {kind: terminal}`, or `{kind: client, name}`), the op and
//!   what it would do (`what`: keys, names and a target with what looks like a key hidden; never
//!   a value, [`crate::mcp::servers::shown`]). It goes to the proven window only (`owner.card`,
//!   [`crate::events`]); `owner.cards` lists the open ones.
//! - **How it ends:** only the proven window answers it (`owner.answer`, the gate of every `ui`
//!   op). Allowed, the op is done as asked, checked again then, and the asker gets its answer;
//!   rejected, it is refused `owner_card_rejected`. An allow in the card's first [`ARM`] is
//!   refused `owner_card_not_armed` and the card stays open: a click meant for something else
//!   does not allow it (`owner.card` says `armed` once it may). Unanswered in
//!   [`super::team_ops::ask::ask_seconds`] (2 minutes) it is `owner_card_expired`; with no proven
//!   window open it is not opened (`owner_card_no_window`), and one open when the window goes
//!   ends so too. Its asker gone (the terminal's connection closed), it ends `gone`.
//! - **One at a time:** an asker (the user's terminal, or one MCP client) has one card open at
//!   most; another call is refused `owner_card_pending` until it ends.
//!
//! The ops behind a card are [`CARD_OPS`]; plan/19 §3c (a limit loosened from the terminal) and
//! z0a793 (an item's decision from the CLI) are to use the same card.

use super::team_ops::Answer;
use super::{Hub, mcp_key_arg, mcp_own_key_arg, mcp_unchanged, mcp_unfit, refused, servers_home};
use crate::chats::Notice;
use crate::mcp::clients::Clients;
use crate::mcp::servers;
use faustian_hub_wire::{Conn, HubError};
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;

/// The ops an owner card asks for: the MCP servers' changes (98k3ly), and the outside MCP
/// clients' (g19yb1, plan/19 §3c: their `list` only reads and is open to the user's terminal
/// with no card).
pub(crate) const CARD_OPS: [&str; 8] = [
    "mcpServers.add",
    "mcpServers.edit",
    "mcpServers.set",
    "mcpServers.remove",
    "chat.mcpSet",
    "mcpClients.add",
    "mcpClients.update",
    "mcpClients.remove",
];

/// Whether `op` is asked for on an owner card when the proven window does not call it.
pub(crate) fn card_op(op: &str) -> bool {
    CARD_OPS.contains(&op)
}

/// How long after it opens a card may be allowed.
pub const ARM: Duration = Duration::from_secs(1);

/// How a card ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Allowed,
    Rejected,
    Expired,
    /// Its asker went.
    Gone,
    /// The proven window went.
    NoWindow,
}

impl End {
    fn state(self) -> &'static str {
        match self {
            End::Allowed => "allowed",
            End::Rejected => "rejected",
            End::Expired => "expired",
            End::Gone | End::NoWindow => "gone",
        }
    }
}

struct Card {
    id: String,
    /// `terminal`, or `client:<id>`: one open card each.
    asker: String,
    op: String,
    by: Value,
    what: Value,
    opened_ms: u64,
    expires_ms: u64,
    armed: bool,
    tx: oneshot::Sender<End>,
}

impl Card {
    fn row(&self) -> Value {
        json!({"card": self.id, "op": self.op, "by": self.by, "what": self.what,
            "armed": self.armed, "openedMs": self.opened_ms, "expiresMs": self.expires_ms})
    }
}

/// The open cards, and the proven window's connection while it is there.
#[derive(Default)]
pub(super) struct Cards {
    next: u64,
    open: Vec<Card>,
    window: Option<u64>,
}

/// A card's refusal, in the hub's language ([`super::LANG_ENV`]).
fn notice(code: &'static str, args: Value) -> Notice {
    let tr = super::turkish(std::env::var(super::LANG_ENV).ok().as_deref());
    let text = match (code, tr) {
        ("owner_card_no_window", true) => {
            "Bunu sahibin onaylaması gerekir, ama hub'ı başlatan Faustian penceresi açık değil. \
             Pencereyi açıp yeniden deneyin."
        }
        ("owner_card_no_window", false) => {
            "This needs the owner's approval, but the Faustian window that started the hub is not \
             open. Open it and try again."
        }
        ("owner_card_pending", true) => {
            "Sahibin onayını bekleyen bir isteğin var; o bitince yeniden deneyin."
        }
        ("owner_card_pending", false) => {
            "A request of yours is waiting for the owner's approval; try again once it is over."
        }
        ("owner_card_rejected", true) => "Sahip bunu Faustian penceresinde reddetti.",
        ("owner_card_rejected", false) => "The owner rejected this in the Faustian window.",
        ("owner_card_expired", true) => "Sahip 2 dakika içinde onaylamadı; yapılmadı.",
        ("owner_card_expired", false) => {
            "The owner did not approve it within 2 minutes; nothing was done."
        }
        ("owner_card_not_armed", true) => {
            "Kart az önce açıldı; onaylamak için bir saniye bekleyin."
        }
        ("owner_card_not_armed", false) => {
            "The card has only just opened; wait a second to approve it."
        }
        (_, true) => "Bu kart artık açık değil.",
        (_, false) => "This card is no longer open.",
    };
    Notice::new(code, args, text)
}

fn refusal(code: &'static str, args: Value) -> HubError {
    refused(ErrorCode::Refused, notice(code, args))
}

impl Hub {
    /// A connection opened: the proven window's is where cards go.
    pub(super) fn owner_opened(&self, conn: &Conn) {
        if conn.role() == faustian_proto::Role::Ui && conn.proven_ui() {
            self.owner.lock().unwrap().window = Some(conn.id());
        }
    }

    /// A connection ended: the proven window's ends every card (`owner_card_no_window`).
    pub(super) fn owner_closed(&self, conn: &Conn) {
        let ended: Vec<Card> = {
            let mut cards = self.owner.lock().unwrap();
            if cards.window != Some(conn.id()) {
                return;
            }
            cards.window = None;
            std::mem::take(&mut cards.open)
        };
        for card in ended {
            self.card_ended(card, End::NoWindow);
        }
    }

    /// Opens a card for `asker`: its id, and what tells how it ends.
    fn owner_open(
        &self,
        asker: &str,
        by: Value,
        op: &str,
        what: Value,
    ) -> Result<(String, oneshot::Receiver<End>), HubError> {
        let (tx, rx) = oneshot::channel();
        let row = {
            let mut cards = self.owner.lock().unwrap();
            if cards.window.is_none() {
                return Err(refusal("owner_card_no_window", json!({"op": op})));
            }
            if cards.open.iter().any(|c| c.asker == asker) {
                return Err(refusal("owner_card_pending", json!({"op": op})));
            }
            cards.next += 1;
            let opened_ms = crate::mcp::clients::now_ms();
            let card = Card {
                id: format!("o{}-{}", self.epoch, cards.next),
                asker: asker.to_string(),
                op: op.to_string(),
                by,
                what,
                opened_ms,
                expires_ms: opened_ms + super::team_ops::ask::ask_seconds() * 1000,
                armed: false,
                tx,
            };
            let row = card.row();
            cards.open.push(card);
            row
        };
        let id = row["card"].as_str().unwrap_or("").to_string();
        (self.say)(
            "owner.card",
            json!({"card": id, "op": op, "asker": asker, "state": "open"}),
        );
        self.card_event(row, "open");
        let (me, card) = (self.me.clone(), id.clone());
        let opened = tokio::time::Instant::now();
        let ends = opened + Duration::from_secs(super::team_ops::ask::ask_seconds());
        tokio::spawn(async move {
            tokio::time::sleep_until(opened + ARM).await;
            let Some(hub) = me.upgrade() else { return };
            let row = {
                let mut cards = hub.owner.lock().unwrap();
                let Some(c) = cards.open.iter_mut().find(|c| c.id == card) else {
                    return;
                };
                c.armed = true;
                c.row()
            };
            hub.card_event(row, "armed");
            drop(hub);
            tokio::time::sleep_until(ends).await;
            if let Some(hub) = me.upgrade() {
                hub.owner_end(&card, End::Expired);
            }
        });
        Ok((id, rx))
    }

    /// Ends card `id` as `end`, when it is still open: its asker hears, the window too.
    fn owner_end(&self, id: &str, end: End) -> bool {
        let card = {
            let mut cards = self.owner.lock().unwrap();
            let Some(i) = cards.open.iter().position(|c| c.id == id) else {
                return false;
            };
            cards.open.remove(i)
        };
        self.card_ended(card, end);
        true
    }

    fn card_ended(&self, card: Card, end: End) {
        let row = card.row();
        (self.say)(
            "owner.card",
            json!({"card": card.id, "op": card.op, "asker": card.asker, "state": end.state()}),
        );
        let _ = card.tx.send(end);
        self.card_event(row, end.state());
    }

    fn card_event(&self, mut row: Value, state: &str) {
        row["state"] = json!(state);
        row.as_object_mut().map(|o| o.remove("armed"));
        if let Value::Object(data) = row {
            self.events.lock().unwrap().owner_card(data);
        }
    }

    /// `owner.cards`: the open cards (the proven window's; the caller's gate).
    pub(super) fn owner_cards(&self) -> Value {
        let cards: Vec<Value> = self
            .owner
            .lock()
            .unwrap()
            .open
            .iter()
            .map(Card::row)
            .collect();
        json!({"cards": cards})
    }

    /// `owner.answer {card, allow}` (the proven window's; the caller's gate).
    pub(super) fn owner_answer(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let id = args.get("card").and_then(Value::as_str).unwrap_or("");
        let allow = args
            .get("allow")
            .and_then(Value::as_bool)
            .ok_or_else(|| super::bad("owner.answer needs allow (true or false)"))?;
        {
            let cards = self.owner.lock().unwrap();
            let Some(card) = cards.open.iter().find(|c| c.id == id) else {
                return Err(refusal("owner_card_gone", json!({"card": id})));
            };
            if allow && !card.armed {
                return Err(refusal("owner_card_not_armed", json!({"card": id})));
            }
        }
        let end = if allow { End::Allowed } else { End::Rejected };
        if !self.owner_end(id, end) {
            return Err(refusal("owner_card_gone", json!({"card": id})));
        }
        Ok(json!({"card": id, "allowed": allow}))
    }

    /// What `op` would do, as a card says it (never a key's value); its arguments checked as the
    /// op checks them, so the owner is not asked about what would be refused anyway.
    fn card_what(&self, op: &str, args: &Map<String, Value>) -> Result<Value, HubError> {
        let home = servers_home(crate::places::home().as_deref(), &self.root);
        match op {
            "mcpServers.add" => {
                let server = servers::added(args).map_err(mcp_unfit)?;
                Ok(servers::shown(&server, home.as_deref()))
            }
            "mcpServers.edit" => {
                let key = mcp_own_key_arg(args)?;
                let data = self.mcp_servers_file()?;
                let server = servers::edited(&data, &key, args).map_err(mcp_unchanged)?;
                let mut what = servers::shown(&server, home.as_deref());
                what["key"] = json!(key);
                for unset in ["unsetEnv", "unsetHeaders"] {
                    if let Some(names) = args.get(unset) {
                        what[unset] = names.clone();
                    }
                }
                Ok(what)
            }
            "mcpServers.remove" => Ok(json!({"key": mcp_own_key_arg(args)?})),
            "mcpServers.set" => {
                let mut what = json!({"key": mcp_key_arg(args)?});
                let mut any = false;
                for f in ["enabled", "accounts", "sourceAccounts", "onlyChats"] {
                    if let Some(v) = args.get(f) {
                        what[f] = v.clone();
                        any = true;
                    }
                }
                if !any {
                    return Err(super::mcp_nothing_set());
                }
                Ok(what)
            }
            "chat.mcpSet" => {
                let key = mcp_key_arg(args)?;
                let on = args
                    .get("on")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| super::bad("chat.mcpSet needs on (true or false)"))?;
                let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
                let mut chats = self.chats.lock().unwrap();
                let e = Self::chat_of(&mut chats, name)?;
                Ok(json!({"chat": e.chat.key, "nickname": e.chat.nickname, "key": key, "on": on}))
            }
            // An outside client's name and grants; never a token (`add` makes it only once
            // allowed, and gives it to the asker alone).
            "mcpClients.add" => {
                let name = args.get("name").and_then(Value::as_str).unwrap_or("");
                Clients::to_add(name, args.get("grants").and_then(Value::as_object))
                    .map_err(super::bad)
            }
            "mcpClients.update" => {
                let empty = Map::new();
                let grants = args
                    .get("grants")
                    .and_then(Value::as_object)
                    .unwrap_or(&empty);
                self.clients
                    .to_update(client_arg(args), grants)
                    .map_err(super::bad)
            }
            "mcpClients.remove" => self.clients.to_remove(client_arg(args)).map_err(super::bad),
            other => Err(HubError::new(
                ErrorCode::UnknownOp,
                format!("unknown operation: {other}"),
            )),
        }
    }

    /// Does `op` as asked: the proven window's call, or one the owner allowed.
    pub(super) fn card_do(
        self: &Arc<Self>,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        if op == "chat.mcpSet" {
            self.chat_mcp_set(args)
        } else if op.starts_with("mcpClients.") {
            self.mcp_clients_now(op, args)
        } else {
            self.mcp_servers_now(op, args)
        }
    }

    /// The user's terminal asked for `op`: a card, and the answer once the owner allowed it.
    pub(super) fn terminal_asks(
        self: &Arc<Self>,
        conn: &Conn,
        id: u64,
        op: &str,
        args: Map<String, Value>,
    ) {
        let opened = self
            .card_what(op, &args)
            .and_then(|what| self.owner_open("terminal", json!({"kind": "terminal"}), op, what));
        let (card, rx) = match opened {
            Ok(o) => o,
            Err(e) => return conn.reply(id, Err(e)),
        };
        let (me, conn, op) = (self.clone(), conn.clone(), op.to_string());
        tokio::spawn(async move {
            tokio::select! {
                end = rx => {
                    let answer = match end {
                        Ok(End::Allowed) => me.card_do(&op, &args),
                        Ok(end) => Err(ended(end, &card)),
                        Err(_) => Err(ended(End::Gone, &card)),
                    };
                    conn.reply(id, answer);
                }
                // Its asker went: the card goes too.
                () = conn.ended() => { me.owner_end(&card, End::Gone); }
            }
        });
    }

    /// MCP client `c` asked for `op` (its grant checked): a card, and the answer once the owner
    /// allowed it. A card the client no longer waits for stays until it ends.
    pub(super) fn client_asks(
        self: &Arc<Self>,
        c: &crate::mcp::clients::Client,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let what = self.card_what(op, args).map_err(as_notice)?;
        let by = json!({"kind": "client", "name": c.name});
        let (card, rx) = self
            .owner_open(&format!("client:{}", c.id), by, op, what)
            .map_err(as_notice)?;
        let (me, op, args) = (self.clone(), op.to_string(), args.clone());
        Ok(Answer::Later(Box::pin(async move {
            match rx.await {
                Ok(End::Allowed) => me.card_do(&op, &args).map_err(as_notice),
                Ok(end) => Err(as_notice(ended(end, &card))),
                Err(_) => Err(as_notice(ended(End::Gone, &card))),
            }
        })))
    }
}

/// An `mcpClients` op's `client` argument (its id).
fn client_arg(args: &Map<String, Value>) -> &str {
    args.get("client").and_then(Value::as_str).unwrap_or("")
}

/// The asker's refusal for a card that ended `end`.
fn ended(end: End, card: &str) -> HubError {
    let code = match end {
        End::Rejected => "owner_card_rejected",
        End::Expired => "owner_card_expired",
        End::NoWindow => "owner_card_no_window",
        End::Allowed | End::Gone => "owner_card_gone",
    };
    refusal(code, json!({"card": card}))
}

/// The codes a card's op may refuse with, as an MCP client's team refusal carries them.
const CODES: [&str; 15] = [
    "owner_card_no_window",
    "owner_card_pending",
    "owner_card_rejected",
    "owner_card_expired",
    "owner_card_not_armed",
    "owner_card_gone",
    "mcp_unknown_key",
    "mcp_not_own",
    "mcp_nothing_set",
    "mcp_bad_name",
    "mcp_no_command",
    "mcp_bad_url",
    "mcp_bad_scope",
    "mcp_file_unreadable",
    "mcp_file_unwritable",
];

/// The hub's refusal `e` as an MCP client's team refusal: its code and arguments as they were.
fn as_notice(e: HubError) -> Notice {
    let detail = e.detail.unwrap_or_default();
    let said = detail.get("code").and_then(Value::as_str).unwrap_or("");
    let code = CODES
        .into_iter()
        .chain(["mcp_no_reload"])
        .find(|c| *c == said)
        .unwrap_or(match e.code {
            ErrorCode::NotFound => "team_unknown_chat",
            ErrorCode::BadArgs => "team_bad_args",
            _ => "team_failed",
        });
    Notice::new(
        code,
        detail.get("args").cloned().unwrap_or(json!({})),
        e.message,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::watch;

    fn hub(dir: &std::path::Path) -> Arc<Hub> {
        let (stop, _) = watch::channel(false);
        Hub::new(
            dir,
            1,
            stop,
            false,
            Arc::new(|_: &str, _: Value| {}),
            crate::tree::Tree::new(),
        )
    }

    fn code(e: HubError) -> String {
        e.detail.unwrap_or_default()["code"]
            .as_str()
            .unwrap_or("")
            .to_string()
    }

    fn states(hub: &Hub) -> Vec<String> {
        hub.events
            .lock()
            .unwrap()
            .kept()
            .into_iter()
            .filter(|(e, _)| *e == "owner.card")
            .map(|(_, d)| d["state"].as_str().unwrap_or("").to_string())
            .collect()
    }

    /// Lets the cards' own tasks run, then `d` pass, then run them up to now.
    async fn after(d: Duration) {
        settle().await;
        tokio::time::advance(d).await;
        settle().await;
    }

    async fn settle() {
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
    }

    fn allow(card: &str, allow: bool) -> Map<String, Value> {
        json!({"card": card, "allow": allow})
            .as_object()
            .unwrap()
            .clone()
    }

    #[tokio::test(start_paused = true)]
    async fn a_card_is_allowed_only_once_armed() {
        let dir = tempfile::tempdir().unwrap();
        let hub = hub(dir.path());
        let ask = || {
            hub.owner_open(
                "terminal",
                json!({"kind": "terminal"}),
                "mcpServers.remove",
                json!({}),
            )
        };
        // No proven window: no card.
        assert_eq!(code(ask().unwrap_err()), "owner_card_no_window");
        hub.owner.lock().unwrap().window = Some(7);
        let (card, mut rx) = ask().unwrap();
        // A click as it opens does not allow it; the card stays.
        assert_eq!(
            code(hub.owner_answer(&allow(&card, true)).unwrap_err()),
            "owner_card_not_armed"
        );
        assert!(rx.try_recv().is_err(), "nothing decided yet");
        after(ARM).await;
        assert_eq!(hub.owner_cards()["cards"][0]["armed"], true);
        assert_eq!(
            hub.owner_answer(&allow(&card, true)).unwrap(),
            json!({"card": card, "allowed": true})
        );
        assert_eq!(rx.await.unwrap(), End::Allowed);
        assert_eq!(
            code(hub.owner_answer(&allow(&card, true)).unwrap_err()),
            "owner_card_gone"
        );
        // A rejection needs no wait.
        let (again, rx) = ask().unwrap();
        hub.owner_answer(&allow(&again, false)).unwrap();
        assert_eq!(rx.await.unwrap(), End::Rejected);
        assert_eq!(
            states(&hub),
            ["open", "armed", "allowed", "open", "rejected"]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn one_asker_has_one_card_open_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let hub = hub(dir.path());
        hub.owner.lock().unwrap().window = Some(7);
        let ask = |asker: &str| {
            hub.owner_open(
                asker,
                json!({"kind": "terminal"}),
                "mcpServers.remove",
                json!({}),
            )
        };
        let (card, _rx) = ask("terminal").unwrap();
        assert_eq!(code(ask("terminal").unwrap_err()), "owner_card_pending");
        // Another asker has its own.
        let (other, _other_rx) = ask("client:c1").unwrap();
        hub.owner_answer(&allow(&card, false)).unwrap();
        // Its card ended: the terminal may ask again.
        let (_, _again) = ask("terminal").unwrap();
        let open: Vec<Value> = hub.owner_cards()["cards"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["card"].clone())
            .collect();
        assert_eq!(open.len(), 2);
        assert!(open.contains(&json!(other)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_card_not_answered_in_two_minutes_or_left_by_the_window_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let hub = hub(dir.path());
        hub.owner.lock().unwrap().window = Some(7);
        let ask = || {
            hub.owner_open(
                "terminal",
                json!({"kind": "terminal"}),
                "mcpServers.remove",
                json!({}),
            )
        };
        let (_, mut rx) = ask().unwrap();
        after(Duration::from_secs(119)).await;
        assert!(
            rx.try_recv().is_err(),
            "open until its two minutes are over"
        );
        after(Duration::from_secs(1)).await;
        assert_eq!(rx.try_recv(), Ok(End::Expired));
        assert_eq!(code(ended(End::Expired, "x")), "owner_card_expired");
        // The window goes: its open cards end, and none opens until another proven one comes.
        let (_, rx) = ask().unwrap();
        let ended_cards: Vec<Card> = {
            let mut cards = hub.owner.lock().unwrap();
            cards.window = None;
            std::mem::take(&mut cards.open)
        };
        for c in ended_cards {
            hub.card_ended(c, End::NoWindow);
        }
        assert_eq!(rx.await.unwrap(), End::NoWindow);
        assert_eq!(code(ended(End::NoWindow, "x")), "owner_card_no_window");
        assert_eq!(code(ask().unwrap_err()), "owner_card_no_window");
        assert_eq!(states(&hub).last().map(String::as_str), Some("gone"));
    }

    #[test]
    fn the_cards_ops_are_the_mcp_servers_changes_and_none_is_the_proven_windows_alone() {
        for op in CARD_OPS
            .iter()
            .filter(|op| op.starts_with("mcpServers.") || **op == "chat.mcpSet")
        {
            let row = faustian_proto::OPS.iter().find(|o| o.name == *op).unwrap();
            assert_eq!(row.grant, "mcpServers", "{op}");
            assert!(!row.agents, "{op}");
            assert!(!crate::tree::window_op(op, &Map::new()), "{op}");
        }
        assert!(card_op("chat.mcpSet"));
        assert!(!card_op("mcpServers.list"));
    }

    /// The outside MCP clients' changes are cards too (g19yb1, plan/19 §3c): the app's grant
    /// (`ui`: an outside client never asks for them), never an agent's, not the proven window's
    /// alone; their list is no card.
    #[test]
    fn the_clients_changes_are_cards_and_their_list_is_not() {
        let clients: Vec<&str> = CARD_OPS
            .into_iter()
            .filter(|op| op.starts_with("mcpClients."))
            .collect();
        assert_eq!(
            clients,
            ["mcpClients.add", "mcpClients.update", "mcpClients.remove"]
        );
        for op in clients {
            let row = faustian_proto::OPS.iter().find(|o| o.name == op).unwrap();
            assert_eq!(row.grant, "ui", "{op}");
            assert!(!row.agents, "{op}");
            assert!(!crate::tree::window_op(op, &Map::new()), "{op}");
        }
        assert!(!card_op("mcpClients.list"));
        assert!(crate::tree::window_op("mcpClients.list", &Map::new()));
    }

    #[test]
    fn a_client_card_says_a_name_and_grants_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let hub = hub(dir.path());
        let args = |v: Value| v.as_object().unwrap().clone();
        let what = hub
            .card_what(
                "mcpClients.add",
                &args(json!({"name": " Desk ", "grants": {"jobs": true}})),
            )
            .unwrap();
        assert_eq!(what["name"], "Desk");
        assert_eq!(what["grants"]["jobs"], true);
        assert_eq!(what["grants"]["read"], true);
        assert_eq!(what.as_object().unwrap().len(), 2, "{what}");
        assert!(
            hub.card_what("mcpClients.add", &args(json!({"name": " "})))
                .is_err()
        );
        for op in ["mcpClients.update", "mcpClients.remove"] {
            assert!(
                hub.card_what(op, &args(json!({"client": "x"}))).is_err(),
                "{op}"
            );
        }
        assert!(!dir.path().join("remote").join("clients.json").exists());
    }
}
