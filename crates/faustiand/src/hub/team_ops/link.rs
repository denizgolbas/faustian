//! CLI-1.13: a connection to the hub's own socket whose hello carries a token
//! (`FAUSTIAN_TOKEN`) is the outside MCP client of that token, and nothing more. The token only
//! narrows: such a connection reaches what that client's `faustian mcp` reaches, the team ops
//! under its grants ([`Hub::client_call`]), and `whoami`; every other op is refused, whatever
//! role its hello claims (a `ui` one too) and whatever cookie it answered. A token that is no
//! client's (unknown, removed, or a chat's) is refused at every call, as v2's hub does, and the
//! connection stays open until the client closes it: it never falls back to the rights of a
//! connection with no token, and nothing is done on it. (Closing it at hello raced the client's
//! first call: a client that wrote that call after the hub let the socket go got a reset and
//! never read why.) A client the user removes is cut at once. The token is never in the log, an
//! answer or an error.

use super::{Answer, Caller, Hub, ask};
use crate::chats::Notice;
use crate::mcp::OUTSIDE_NOT_CONNECTED;
use faustian_hub_wire::{Conn, HubError};
use faustian_proto::{Call, ErrorCode};
use serde_json::{Map, json};
use std::sync::Arc;

impl Hub {
    /// A connection with `token` was let in: an outside client's is counted as that client
    /// online while it is open, and cut once the user removes the client. Any other token is
    /// said in the log and left open; each of its calls is refused ([`Hub::client_link_call`]).
    pub(in crate::hub) fn client_link_opened(self: &Arc<Self>, conn: &Conn, token: &str) {
        let Some(Caller::Client(c)) = self.who(token) else {
            (self.say)(
                "refused",
                json!({"why": "unknown token", "client": conn.label()}),
            );
            return;
        };
        // Counted now, before its first call is read: a list asked for after that call shows it.
        let online = self.clients.joined(&c.id);
        let (me, conn, token) = (self.clone(), conn.clone(), token.to_string());
        let mut removals = self.clients.removals();
        tokio::spawn(async move {
            let _online = online;
            loop {
                tokio::select! {
                    () = conn.ended() => return,
                    changed = removals.changed() => {
                        if changed.is_err() {
                            return;
                        }
                        if !me.clients.knows(&token) {
                            conn.close(ErrorCode::NotConnected, OUTSIDE_NOT_CONNECTED);
                            return;
                        }
                    }
                }
            }
        });
    }

    /// A call on a connection with `token`: as that outside client (checked again at every
    /// call), answered now or once it is there. A token that is no client's gets NOT_CONNECTED
    /// for this call, before its op is looked at, and the connection stays open.
    pub(in crate::hub) fn client_link_call(self: &Arc<Self>, conn: &Conn, call: Call, token: &str) {
        let Some(Caller::Client(c)) = self.who(token) else {
            return conn.reply(
                call.id,
                Err(HubError::new(
                    ErrorCode::NotConnected,
                    OUTSIDE_NOT_CONNECTED,
                )),
            );
        };
        let op = call.op.as_str();
        if op == "whoami" {
            let name = format!("{} (MCP)", c.name);
            let r = json!({"role": "client", "client": conn.label(), "name": name,
                "grants": c.grants});
            return conn.reply(call.id, Ok(r));
        }
        // Only the user's ([`crate::mcp::user_only`]), in v2's words.
        if let Some((code, why)) = crate::mcp::user_only(op) {
            return conn.reply(
                call.id,
                Err(refused(&Notice::new(code, json!({"op": op}), why))),
            );
        }
        if !op.starts_with("team.") {
            let why = format!(
                "not allowed: {op} is not open to an outside client (FAUSTIAN_TOKEN); it calls \
                 the team ops its grants allow"
            );
            return conn.reply(call.id, Err(HubError::new(ErrorCode::Refused, why)));
        }
        let args = call.args.unwrap_or_default();
        let called = self.client_call(&c, op, &args);
        self.poke();
        match called {
            Ok(Answer::Now(v)) => conn.reply(call.id, Ok(v)),
            Err(n) => conn.reply(call.id, Err(refused(&n))),
            later => {
                let (conn, id) = (conn.clone(), call.id);
                tokio::spawn(async move {
                    // A wait ends with the connection: nothing waits for that answer then.
                    tokio::select! {
                        r = ask::settle(later) => conn.reply(id, r.map_err(|n| refused(&n))),
                        () = conn.ended() => {}
                    }
                });
            }
        }
    }
}

/// A team refusal as the hub's error: its words, and its code and arguments as the detail.
fn refused(n: &Notice) -> HubError {
    let mut detail = Map::new();
    detail.insert("code".into(), json!(n.code));
    detail.insert("args".into(), n.args.clone());
    let mut e = HubError::new(ErrorCode::Refused, n.text.clone());
    e.detail = Some(detail);
    e
}
