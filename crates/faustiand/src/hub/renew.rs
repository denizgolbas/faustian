//! Renewing an unused Claude account's sign-in key in the background (j7br22; v2's
//! `wakeClaude`). Claude Code's key runs out after a few hours without use; Claude Code renews
//! it itself whenever it starts a session. So the hub only has it start one: it opens a session
//! of the account's agent, sends no message, lets it run a moment, and ends it. The session is
//! not saved (`persistSession: false`) and no chat is made, so no empty chat is left anywhere.
//!
//! The hub never reads, writes or carries the key: whether it was renewed is what the agent
//! says. A session that opens is a renewal. One refused as not signed in (ACP `authRequired`,
//! or the agent saying it is signed out) marks the account as needing its sign-in ("Giriş
//! yap": `signedIn` false, with `signIn`). One that could not start or open in time says
//! nothing of the sign-in (an offline computer, say): it is only logged and tried again after
//! [`RETRY`].
//!
//! Which accounts ([`due`]): signed in as far as the hub knows ([`Hub::may_start_as`]), none of
//! its chats at work, and none used for [`IDLE`] (nor renewed in that time). Each account is
//! tried at most once every [`RETRY`] (half an hour), one try at a time. It is looked at when
//! the app asks for the accounts (`accounts.list`), as v2 looked when it read the use: an idle
//! hub is not woken for it. Nothing is tried while this computer lacks what an agent needs
//! (Node.js, the adapter): `setup` already says so.

use super::{Hub, first_need};
use faustian_agent::{self as agent, Agent, AgentEvent, ClaudeOpts, PermissionPolicy, SessionOpts};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::Instant;

/// How long an account goes unused before its key is renewed (Claude Code's key lasts a few
/// hours; a key that has not run out is not harmed by a session).
pub(super) const IDLE: Duration = Duration::from_secs(4 * 3600);
/// At most one try per account in this time.
pub(super) const RETRY: Duration = Duration::from_secs(30 * 60);
/// How long the session may take to start and open (v2's 45 s).
const LIMIT: Duration = Duration::from_secs(45);
/// How long the opened session runs before it ends: the renewal is written while it starts its
/// connections (v2 waits as long).
const SETTLE: Duration = Duration::from_secs(4);

/// An account's renewals since the hub started.
#[derive(Debug, Default, Clone)]
pub(super) struct Renewal {
    /// When it was last tried.
    tried: Option<Instant>,
    /// When it was last renewed (ms since 1970).
    renewed: Option<u64>,
    /// A try runs now.
    busy: bool,
    /// Tries so far.
    tries: u64,
}

impl Renewal {
    /// As the tests' `test.renewals` gives it: `{tries, busy, renewed}`.
    pub(super) fn seen(&self) -> serde_json::Value {
        json!({"tries": self.tries, "busy": self.busy, "renewed": self.renewed.is_some()})
    }
}

/// Whether an account is to be renewed now (`now`, `used`: when one of its chats was last
/// active, ms; 0 when never): unused for [`IDLE`] since it was used or renewed, and not tried
/// in the last [`RETRY`], nor being tried.
pub(super) fn due(now: u64, used: u64, r: &Renewal, at: Instant) -> bool {
    let last = used.max(r.renewed.unwrap_or(0));
    !r.busy
        && now.saturating_sub(last) >= IDLE.as_millis() as u64
        && r.tried.is_none_or(|t| at.duration_since(t) >= RETRY)
}

impl Hub {
    /// Starts a renewal for each account [`due`] now (`accounts.list` from the app).
    pub(super) fn renew_unused(self: &Arc<Self>) {
        if first_need(&agent::setup(&self.root), true).is_some() {
            return;
        }
        let now = crate::chats::now_ms();
        let at = Instant::now();
        let mut used: HashMap<String, (u64, bool)> = HashMap::new();
        {
            let chats = self.chats.lock().unwrap();
            for e in chats.values() {
                let u = used.entry(e.chat.account.clone()).or_default();
                u.0 = u.0.max(e.chat.last_activity);
                u.1 |= !e.chat.closed && super::at_work_state(e);
            }
        }
        let ids: Vec<String> = agent::list_accounts(&self.root)
            .iter()
            .filter_map(|r| r["id"].as_str().map(str::to_string))
            .filter(|id| self.may_start_as(id))
            .collect();
        for id in ids {
            let (last, working) = used.get(&id).copied().unwrap_or_default();
            if working {
                continue;
            }
            {
                let mut all = self.renewals.lock().unwrap();
                let r = all.entry(id.clone()).or_default();
                if !due(now, last, r, at) {
                    continue;
                }
                r.busy = true;
                r.tried = Some(at);
                r.tries += 1;
            }
            let me = Arc::clone(self);
            tokio::spawn(async move { me.renew(id).await });
        }
    }

    /// A sign-in in a terminal of the hub ended well by itself (`accounts.signIn`, code 0;
    /// xxn13c): the account is read again at once (`accounts.changed`), and a Claude account's
    /// agent is asked who it is signed in as now: its session is opened as a renewal's, though
    /// the account was tried in the last [`RETRY`] (the sign-in is new), and what the agent says
    /// is its word. Its folder may not show the sign-in (an API key, a key the system keeps);
    /// the agent does. Not while a try of it runs, nor while this computer lacks what an agent
    /// needs.
    pub(super) async fn signed_in_in_terminal(self: Arc<Self>, account: String) {
        self.accounts_looked(true);
        let tool = crate::accounts::tool_of(&crate::accounts::entries(&self.root), &account);
        if tool.id != agent::CLAUDE.id || first_need(&agent::setup(&self.root), true).is_some() {
            return;
        }
        {
            let mut all = self.renewals.lock().unwrap();
            let r = all.entry(account.clone()).or_default();
            if r.busy {
                return;
            }
            r.busy = true;
            r.tried = Some(Instant::now());
            r.tries += 1;
        }
        self.renew(account).await;
    }

    /// One try at renewing `account`'s key. Refused as signed out, it marks the account as
    /// needing its sign-in; one that could not start or open in time is only logged, and tried
    /// again after [`RETRY`] (an offline computer would otherwise show every account signed out).
    async fn renew(self: Arc<Self>, account: String) {
        let started = Instant::now();
        let outcome = self.renew_once(&account).await;
        {
            let mut all = self.renewals.lock().unwrap();
            let r = all.entry(account.clone()).or_default();
            r.busy = false;
            if outcome == Outcome::Renewed {
                r.renewed = Some(crate::chats::now_ms());
            }
        }
        (self.say)(
            "accounts.renew",
            json!({"account": account, "outcome": outcome.word(),
                "ms": started.elapsed().as_millis() as u64}),
        );
        if outcome == Outcome::SignedOut {
            self.auth_refused(&account);
        }
    }

    /// Opens a session of `account`'s agent (no message, not saved), lets it run [`SETTLE`] and
    /// ends it.
    async fn renew_once(self: &Arc<Self>, account: &str) -> Outcome {
        let dir = self.root.join("renew");
        if faustian_hub_life::paths::ensure_private_dir(&dir).is_err() {
            return Outcome::Failed;
        }
        let opts = ClaudeOpts {
            data_root: self.root.clone(),
            account_dir: Some(agent::account_dir(&self.root, account)),
            cwd: dir.clone(),
            ..ClaudeOpts::default()
        };
        let Ok(mut spec) = agent::claude_spec(&opts) else {
            return Outcome::Failed;
        };
        let limit = super::start_limit().min(LIMIT);
        // An agent for no chat: its processes are an agent's all the same (o29j8t).
        let slot = self.tree.slot(None);
        spec.cgroup = slot.procs.clone();
        #[cfg(windows)]
        {
            spec.job = slot.job.clone();
        }
        let started =
            tokio::time::timeout(limit, Agent::start(spec, PermissionPolicy::Reject)).await;
        let (agent, mut events) = match started {
            Ok(Ok(started)) => started,
            Ok(Err(e)) if e.is_auth_required() => return Outcome::SignedOut,
            _ => return Outcome::Failed,
        };
        let agent = Arc::new(agent);
        self.tree.started(slot, &agent);
        let session = SessionOpts {
            persist: false,
            ..SessionOpts::default()
        };
        let mut outcome = match tokio::time::timeout(limit, agent.new_session(&dir, &session)).await
        {
            Ok(Ok(_)) => Outcome::Renewed,
            Ok(Err(e)) if e.is_auth_required() => Outcome::SignedOut,
            _ => Outcome::Failed,
        };
        if outcome == Outcome::Renewed {
            let settle = tokio::time::sleep(SETTLE);
            tokio::pin!(settle);
            loop {
                tokio::select! {
                    () = &mut settle => break,
                    ev = events.recv() => match ev {
                        Some(AgentEvent::Auth { kind, label }) => {
                            if kind == "none" {
                                outcome = Outcome::SignedOut;
                            }
                            self.auth_said_now(account.to_string(), kind, label);
                        }
                        Some(AgentEvent::Exited { .. }) | None => {
                            outcome = Outcome::Failed;
                            break;
                        }
                        Some(_) => {}
                    },
                }
            }
        }
        agent.shutdown_with(Duration::from_secs(1)).await;
        outcome
    }
}

/// How a renewal ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Its session opened (and its agent did not say it is signed out).
    Renewed,
    /// Refused as signed out: ACP `authRequired`, or its agent said so.
    SignedOut,
    /// It could not start or open in time, or ended meanwhile: nothing is known of its sign-in.
    Failed,
}

impl Outcome {
    fn word(self) -> &'static str {
        match self {
            Outcome::Renewed => "renewed",
            Outcome::SignedOut => "signed_out",
            Outcome::Failed => "failed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn an_account_is_renewed_once_unused_for_hours_and_tried_once_in_half_an_hour() {
        let hour = 3_600_000;
        let now = 100 * hour;
        let at = Instant::now();
        let fresh = Renewal::default();
        assert!(!due(now, now - hour, &fresh, at), "used an hour ago");
        assert!(
            due(now, now - 4 * hour, &fresh, at),
            "unused for four hours"
        );
        assert!(due(now, 0, &fresh, at), "never used");
        let busy = Renewal {
            busy: true,
            ..Renewal::default()
        };
        assert!(!due(now, 0, &busy, at), "a try runs");
        let renewed = Renewal {
            renewed: Some(now - hour),
            ..Renewal::default()
        };
        assert!(!due(now, 0, &renewed, at), "renewed an hour ago");
        let tried = Renewal {
            tried: Some(at),
            ..Renewal::default()
        };
        tokio::time::advance(RETRY - Duration::from_secs(1)).await;
        assert!(
            !due(now, 0, &tried, Instant::now()),
            "tried within half an hour"
        );
        tokio::time::advance(Duration::from_secs(1)).await;
        assert!(
            due(now, 0, &tried, Instant::now()),
            "half an hour later, again"
        );
    }
}
