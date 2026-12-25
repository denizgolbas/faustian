//! The idle policy (plan/05 §2.3, replaces v2's `IDLE_EXIT`).
//!
//! The hub stays up while any [`Hold`] holds. When none does, it exits after `hub.idleMinutes`
//! (default 10) of uninterrupted idleness. Sleeping chats do not keep it up: their state is on
//! disk and they come back on the next start.
//!
//! The tracker is pure: the hub tells it what holds and what time it is, and it answers with a
//! [`Verdict`] that says whether to exit and when to look again. No timers live here, so tests
//! drive it with a [`crate::FakeClock`] and never sleep.
//!
//! Two holds are additions to the plan's table, from races the nbhdjh spike found by reading
//! (RAPOR §5.2): a connection whose `hello` has not been read yet, and a call still being served.
//! Without them the hub could exit under a client that just connected.

use std::time::{Duration, Instant};

pub const DEFAULT_IDLE: Duration = Duration::from_secs(10 * 60);
/// A job due within this horizon keeps the hub up.
pub const JOB_HORIZON: Duration = Duration::from_secs(10 * 60);

/// One row of the policy table: a reason to stay up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hold {
    /// A UI client (the app) is joined.
    UiClient,
    /// A client connected but its `hello` is not read yet (addition, see the module docs).
    PendingConnection,
    /// A call from any client is being served (addition).
    CallInFlight,
    /// A chat is awake: its agent process runs.
    AwakeChat,
    /// A chat has a turn running.
    Turn,
    /// A chat has a queued message.
    QueuedMessage,
    /// A job is running.
    RunningJob,
    /// A job is due within [`JOB_HORIZON`].
    JobDueSoon,
    /// Phone access is on.
    PhoneAccess,
    /// Peers (other computers) are accepted.
    PeersAccepted,
    /// A terminal exists.
    Terminal,
}

impl Hold {
    /// Every row, in the plan's order.
    pub const ALL: [Hold; 11] = [
        Hold::UiClient,
        Hold::PendingConnection,
        Hold::CallInFlight,
        Hold::AwakeChat,
        Hold::Turn,
        Hold::QueuedMessage,
        Hold::RunningJob,
        Hold::JobDueSoon,
        Hold::PhoneAccess,
        Hold::PeersAccepted,
        Hold::Terminal,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Hold::UiClient => "uiClient",
            Hold::PendingConnection => "pendingConnection",
            Hold::CallInFlight => "callInFlight",
            Hold::AwakeChat => "awakeChat",
            Hold::Turn => "turn",
            Hold::QueuedMessage => "queuedMessage",
            Hold::RunningJob => "runningJob",
            Hold::JobDueSoon => "jobDueSoon",
            Hold::PhoneAccess => "phoneAccess",
            Hold::PeersAccepted => "peersAccepted",
            Hold::Terminal => "terminal",
        }
    }
}

/// What the hub knows right now. Counts, so the hub can keep them as plain counters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Holds {
    pub ui_clients: u32,
    pub pending_connections: u32,
    pub calls_in_flight: u32,
    pub awake_chats: u32,
    pub turns: u32,
    pub queued_messages: u32,
    pub running_jobs: u32,
    /// Time from now until the next scheduled job, if any.
    pub next_job_due: Option<Duration>,
    pub phone_access: bool,
    pub peers_accepted: bool,
    pub terminals: u32,
    /// Chats that sleep. Never a hold; here so callers can pass the whole picture.
    pub sleeping_chats: u32,
}

impl Holds {
    /// The holds that apply now.
    pub fn active(&self, job_horizon: Duration) -> Vec<Hold> {
        let mut v = Vec::new();
        let mut add = |on: bool, h: Hold| {
            if on {
                v.push(h);
            }
        };
        add(self.ui_clients > 0, Hold::UiClient);
        add(self.pending_connections > 0, Hold::PendingConnection);
        add(self.calls_in_flight > 0, Hold::CallInFlight);
        add(self.awake_chats > 0, Hold::AwakeChat);
        add(self.turns > 0, Hold::Turn);
        add(self.queued_messages > 0, Hold::QueuedMessage);
        add(self.running_jobs > 0, Hold::RunningJob);
        add(
            self.next_job_due.is_some_and(|d| d <= job_horizon),
            Hold::JobDueSoon,
        );
        add(self.phone_access, Hold::PhoneAccess);
        add(self.peers_accepted, Hold::PeersAccepted);
        add(self.terminals > 0, Hold::Terminal);
        v
    }

    /// The smallest picture in which exactly this hold applies.
    pub fn only(hold: Hold) -> Self {
        let mut h = Holds::default();
        match hold {
            Hold::UiClient => h.ui_clients = 1,
            Hold::PendingConnection => h.pending_connections = 1,
            Hold::CallInFlight => h.calls_in_flight = 1,
            Hold::AwakeChat => h.awake_chats = 1,
            Hold::Turn => h.turns = 1,
            Hold::QueuedMessage => h.queued_messages = 1,
            Hold::RunningJob => h.running_jobs = 1,
            Hold::JobDueSoon => h.next_job_due = Some(Duration::ZERO),
            Hold::PhoneAccess => h.phone_access = true,
            Hold::PeersAccepted => h.peers_accepted = true,
            Hold::Terminal => h.terminals = 1,
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdlePolicy {
    /// `None`: never exit for idleness (`faustian hub start --stay`).
    pub idle_after: Option<Duration>,
    pub job_horizon: Duration,
}

impl Default for IdlePolicy {
    fn default() -> Self {
        Self {
            idle_after: Some(DEFAULT_IDLE),
            job_horizon: JOB_HORIZON,
        }
    }
}

impl IdlePolicy {
    /// `hub.idleMinutes`.
    pub fn minutes(m: u32) -> Self {
        Self {
            idle_after: Some(Duration::from_secs(u64::from(m) * 60)),
            ..Self::default()
        }
    }

    pub fn stay() -> Self {
        Self {
            idle_after: None,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Something holds the hub up. Look again on the next change, or at `recheck_at` (when a
    /// job's horizon begins).
    Busy {
        holds: Vec<Hold>,
        recheck_at: Option<Instant>,
    },
    /// Nothing holds. The hub exits at `exit_at` unless something changes first (`None` with
    /// the stay policy). Look again at [`Verdict::wake_at`].
    Idle {
        since: Instant,
        exit_at: Option<Instant>,
        recheck_at: Option<Instant>,
    },
    /// Idle for the whole period: exit now.
    Exit,
}

impl Verdict {
    /// When the hub must call [`IdleTracker::observe`] again if nothing else happens.
    pub fn wake_at(&self) -> Option<Instant> {
        match self {
            Verdict::Busy { recheck_at, .. } => *recheck_at,
            Verdict::Idle {
                exit_at,
                recheck_at,
                ..
            } => match (exit_at, recheck_at) {
                (Some(a), Some(b)) => Some((*a).min(*b)),
                (a, b) => a.or(*b),
            },
            Verdict::Exit => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct IdleTracker {
    policy: IdlePolicy,
    idle_since: Option<Instant>,
}

impl IdleTracker {
    pub fn new(policy: IdlePolicy) -> Self {
        Self {
            policy,
            idle_since: None,
        }
    }

    pub fn policy(&self) -> IdlePolicy {
        self.policy
    }

    /// Changes `hub.idleMinutes` while running. A countdown in progress keeps its start.
    pub fn set_policy(&mut self, policy: IdlePolicy) {
        self.policy = policy;
    }

    /// Call on every change of [`Holds`] and at [`Verdict::wake_at`].
    pub fn observe(&mut self, now: Instant, holds: &Holds) -> Verdict {
        let horizon = self.policy.job_horizon;
        let recheck_at = holds
            .next_job_due
            .filter(|d| *d > horizon)
            .map(|d| now + (d - horizon));
        let active = holds.active(horizon);
        if !active.is_empty() {
            self.idle_since = None;
            return Verdict::Busy {
                holds: active,
                recheck_at,
            };
        }
        let since = *self.idle_since.get_or_insert(now);
        match self.policy.idle_after {
            None => Verdict::Idle {
                since,
                exit_at: None,
                recheck_at,
            },
            Some(after) if now.saturating_duration_since(since) >= after => Verdict::Exit,
            Some(after) => Verdict::Idle {
                since,
                exit_at: Some(since + after),
                recheck_at,
            },
        }
    }
}
