//! Hub-wide events (`events.subscribe {kinds?, since?}`, plan/11 §7.3): `chat.list {list}` when
//! the chat list changes (the hub looks every 150 ms), so a client needs no polling; `chat.gone
//! {chat}` when a chat is deleted (`chat.forget`), before the list without it; `accounts.changed
//! {accounts}` when an account is signed in or out ([`crate::signins`]), added or removed, or
//! when its agents say something new of its rate limit (at most once each 2 s) and once a reset
//! it said has passed (its row `allowed` again); `projects.changed
//! {project, items}` when a project's files changed ([`crate::projects::watch`]): its id and the
//! ids of its items that changed, none when its own file did (read it all), never what is in them;
//! `reach.changed {reach, always}` when the user's reach setting or its always pairs change;
//! `term.list {terms}` when the hub's terminals change ([`crate::term`]), to the proven window
//! only, as the `term.*` ops are (plan/19 §3, 3d); `projects.created {project, title,
//! folder, personal, by}` when an agent made a project (`create_project`), to the app's own
//! connections only too, so it tells the user (none when the user made it, as in v2); `ui.free
//! {}` the moment the proven window's place is free again (its connection stopped reading,
//! ehv13x), to windows (`ui`) only: one let in unproven while it was taken may come again, once
//! ([`faustian_hub_wire::Handler::seat_freed`]). Hearing it seats no one: the window that comes
//! next is seated by its proof or the verifier, as any is.
//!
//! The answer is `{sub, seq, list}`: the list now and the last seq. Seqs start at the hub's epoch
//! (ms), so a `since` from an earlier hub is older than any seq here. With a `since` whose
//! events are all kept (the last [`RING`]), those events follow the answer; else the answer says
//! `reset: true` and its list is the starting point.

use faustian_hub_wire::{Conn, Lane};
use faustian_proto::{Event, Msg, Role};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;

/// Events kept for a reconnect to replay.
pub const RING: usize = 1000;

struct Sub {
    conn: Conn,
    id: String,
    /// Only these events (all when `None`).
    kinds: Option<Vec<String>>,
}

/// Whether a subscriber with `kinds` gets `event`.
fn wants(kinds: Option<&[String]>, event: &str) -> bool {
    kinds.is_none_or(|k| k.iter().any(|x| x == event))
}

/// Whether a connection of `role` (`proven`: the proven window, plan/19 §3) gets `event`: the
/// terminals' and the owner cards' (`owner.card`, 98k3ly) only the proven window, as the `term.*` ops are only its (an agent subscribing to
/// every event learns of no terminal, nor does a `ui` without the window's key, 3d);
/// `projects.created`, the notice that tells the user (v2's `projectByAgent`), a window only.
fn may_see(role: Role, proven: bool, event: &str) -> bool {
    if event.starts_with("term.") || event.starts_with("owner.") {
        return role == Role::Ui && proven;
    }
    if event == "ui.free" {
        return role == Role::Ui;
    }
    event != "projects.created" || role == Role::Ui
}

impl Sub {
    fn send(&self, seq: u64, event: &str, data: &Map<String, Value>) {
        if !wants(self.kinds.as_deref(), event)
            || !may_see(self.conn.role(), self.conn.proven_ui(), event)
        {
            return;
        }
        let msg = Msg::Event(Event {
            event: event.into(),
            sub: Some(self.id.clone()),
            seq: Some(seq),
            data: data.clone(),
        });
        let _ = self.conn.send_in(Lane::Chat, &msg);
    }
}

pub struct Events {
    /// The last seq given.
    seq: u64,
    /// The oldest `since` the ring can go on from.
    floor: u64,
    ring: VecDeque<(u64, &'static str, Map<String, Value>)>,
    subs: Vec<Sub>,
    /// The list last sent.
    list: Option<Vec<Value>>,
}

impl Events {
    pub fn new(epoch: u64) -> Self {
        Events {
            seq: epoch,
            floor: epoch,
            ring: VecDeque::new(),
            subs: Vec::new(),
            list: None,
        }
    }

    fn push(&mut self, event: &'static str, data: Map<String, Value>) {
        self.seq += 1;
        for s in &self.subs {
            s.send(self.seq, event, &data);
        }
        self.ring.push_back((self.seq, event, data));
        if self.ring.len() > RING
            && let Some((n, ..)) = self.ring.pop_front()
        {
            self.floor = n;
        }
    }

    /// The chat list now: a `chat.list` event when it differs from the one last sent.
    pub fn list(&mut self, list: Vec<Value>) {
        if self.list.as_ref() == Some(&list) {
            return;
        }
        self.list = Some(list.clone());
        let mut data = Map::new();
        data.insert("list".into(), Value::Array(list));
        self.push("chat.list", data);
    }

    /// Whether every event after `since` is kept (and `since` is one of this hub's).
    fn can_resume(&self, since: u64) -> bool {
        (self.floor..=self.seq).contains(&since)
    }

    /// The events kept, oldest first (tests).
    #[cfg(test)]
    pub fn kept(&self) -> Vec<(&'static str, Map<String, Value>)> {
        self.ring.iter().map(|(_, e, d)| (*e, d.clone())).collect()
    }

    /// An account was signed in or out: the accounts as `accounts.list` gives them.
    pub fn accounts(&mut self, accounts: Vec<Value>) {
        let mut data = Map::new();
        data.insert("accounts".into(), Value::Array(accounts));
        self.push("accounts.changed", data);
    }

    /// The hub's terminals changed: the `term.list` rows now.
    pub fn terms(&mut self, terms: Vec<Value>) {
        let mut data = Map::new();
        data.insert("terms".into(), Value::Array(terms));
        self.push("term.list", data);
    }

    /// Files of `project` changed: its `items` (none: read it all).
    pub fn projects(&mut self, project: &str, items: Vec<String>) {
        let mut data = Map::new();
        data.insert("project".into(), json!(project));
        data.insert("items".into(), json!(items));
        self.push("projects.changed", data);
    }

    /// An agent made a project (`create_project`): `{project, title, folder, personal, by:
    /// {chat, nickname}}`, as v2's `projectByAgent` tells the window (its `dir` left out: a
    /// personal project's is in Faustian's own data).
    pub fn created(&mut self, data: Map<String, Value>) {
        self.push("projects.created", data);
    }

    /// The user's reach setting or its always pairs changed: `reach.get`'s reach and always now.
    pub fn reach(&mut self, now: Map<String, Value>) {
        self.push("reach.changed", now);
    }

    /// An MCP server's choices changed, or it was added or taken away (`mcpServers.set | add |
    /// remove`): `{key}`, never a setting of it.
    pub fn mcp_servers(&mut self, key: &str) {
        let mut data = Map::new();
        data.insert("key".into(), json!(key));
        self.push("mcpServers.changed", data);
    }

    /// An owner card opened, may be allowed now, or ended (`owner.card`, [`crate::hub`]'s
    /// owner cards): the card and its state, never a key's value. The proven window's only.
    pub fn owner_card(&mut self, data: Map<String, Value>) {
        self.push("owner.card", data);
    }

    /// Chat `key`'s own MCP choices changed (`chat.mcpSet`): `{chat}` only. What its session
    /// runs comes in its own deltas (its state, its MCP line, its sign-in cards).
    pub fn chat_mcp(&mut self, key: &str) {
        let mut data = Map::new();
        data.insert("chat".into(), json!(key));
        self.push("chat.mcpChanged", data);
    }

    /// The proven window's place is free again (ehv13x): `ui.free {}`, to windows only.
    pub fn ui_free(&mut self) {
        self.push("ui.free", Map::new());
    }

    /// Chat `key` was deleted.
    pub fn gone(&mut self, key: &str) {
        let mut data = Map::new();
        data.insert("chat".into(), json!(key));
        self.push("chat.gone", data);
    }

    /// A new subscriber: the answer (in the chat lane), then the kept events after `since`.
    pub fn subscribe(
        &mut self,
        conn: &Conn,
        call: u64,
        sub: String,
        kinds: Option<Vec<String>>,
        since: Option<u64>,
        list: Vec<Value>,
    ) {
        // A change not sent yet goes out first, so the answer's seq covers this list.
        self.list(list.clone());
        let exact = since.filter(|s| self.can_resume(*s));
        let mut answer = json!({"sub": sub, "seq": self.seq, "list": list});
        if since.is_some() && exact.is_none() {
            answer["reset"] = json!(true);
        }
        conn.reply_in(Lane::Chat, call, Ok(answer));
        let s = Sub {
            conn: conn.clone(),
            id: sub,
            kinds,
        };
        if let Some(after) = exact {
            for (n, event, data) in self.ring.iter().filter(|(n, ..)| *n > after) {
                s.send(*n, event, data);
            }
        }
        self.subs.push(s);
    }

    /// Ends `sub` (one of `conn`'s); `false` when there is none.
    pub fn unsubscribe(&mut self, conn: &Conn, sub: &str) -> bool {
        let before = self.subs.len();
        self.subs
            .retain(|s| !(s.id == sub && s.conn.id() == conn.id()));
        self.subs.len() < before
    }

    /// `conn` closed: its subscriptions end.
    pub fn closed(&mut self, conn: &Conn) {
        self.subs.retain(|s| s.conn.id() != conn.id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_sent_when_it_changes_and_resumes_while_its_events_are_kept() {
        let mut ev = Events::new(100);
        ev.list(vec![]);
        assert_eq!(ev.seq, 101, "the first list is an event");
        ev.list(vec![]);
        assert_eq!(ev.seq, 101, "the same list again is not");
        ev.list(vec![json!({"key": "hub:1"})]);
        assert_eq!(ev.seq, 102);
        assert!(ev.can_resume(100) && ev.can_resume(102));
        assert!(!ev.can_resume(99), "a since from an earlier hub");
        assert!(!ev.can_resume(103), "a since this hub never gave");

        for n in 0..RING {
            ev.list(vec![json!({"key": "hub:1", "n": n})]);
        }
        assert_eq!(ev.ring.len(), RING);
        assert!(!ev.can_resume(101), "its events left the ring");
        assert!(ev.can_resume(102) && ev.can_resume(ev.seq));
    }

    #[test]
    fn a_subscriber_gets_only_its_kinds() {
        assert!(wants(None, "chat.list"));
        let gone = vec!["chat.gone".to_string()];
        assert!(wants(Some(&gone), "chat.gone"));
        assert!(!wants(Some(&gone), "chat.list"));
        assert!(
            !wants(Some(&[]), "chat.list"),
            "an empty list wants nothing"
        );
    }

    #[test]
    fn only_the_app_hears_that_an_agent_made_a_project() {
        for role in [Role::Ui, Role::Cli, Role::Client, Role::Mcp] {
            for proven in [false, true] {
                assert_eq!(
                    may_see(role, proven, "projects.created"),
                    role == Role::Ui,
                    "{role:?}"
                );
                assert!(may_see(role, proven, "projects.changed"), "{role:?}");
            }
        }
    }

    /// ehv13x: that the proven window's place is free, windows alone hear; proven or not (the
    /// one waiting is not), and no agent's CLI, client or MCP connection.
    #[test]
    fn only_windows_hear_that_the_proven_place_is_free() {
        for role in [Role::Ui, Role::Cli, Role::Client, Role::Mcp, Role::Runner] {
            for proven in [false, true] {
                assert_eq!(
                    may_see(role, proven, "ui.free"),
                    role == Role::Ui,
                    "{role:?} proven {proven}"
                );
            }
        }
        let mut e = Events::new(1);
        e.ui_free();
        assert_eq!(e.kept(), vec![("ui.free", Map::new())]);
    }

    #[test]
    fn only_the_proven_window_hears_of_the_terminals() {
        for role in [Role::Ui, Role::Cli, Role::Client, Role::Mcp] {
            for proven in [false, true] {
                assert_eq!(
                    may_see(role, proven, "term.list"),
                    role == Role::Ui && proven,
                    "{role:?} proven {proven}"
                );
            }
        }
    }

    #[test]
    fn only_the_proven_window_hears_of_an_owner_card() {
        for role in [Role::Ui, Role::Cli, Role::Client, Role::Mcp, Role::Runner] {
            for proven in [false, true] {
                assert_eq!(
                    may_see(role, proven, "owner.card"),
                    role == Role::Ui && proven,
                    "{role:?} proven {proven}"
                );
            }
        }
    }
}
