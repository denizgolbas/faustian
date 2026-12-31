//! `hub.metrics` (plan/05-deep §3.5 "Hub and life cycle"): what each client has queued, per lane,
//! against its cap, and what has gone through the wire. HUB-39's box asks for per-client queue
//! bytes; the rest is what the same counters give for free.
//!
//! ```json
//! { "v": 1,
//!   "clients": [ { "id": "c3", "role": "cli", "provenUi": false, "origin": "agent", "agentOf": "c1",
//!                  "name": "faustian-cli", "version": "…",
//!                  "protocol": 4, "framing": "framed", "connectedMs": 1200,
//!                  "queueBytes": 1048576, "inFlightBytes": 262144,
//!                  "lanes": { "control": 0, "chat": 0, "bodies": 786432, "bulk": 0 },
//!                  "capBytes": 8388608, "hardLimitBytes": 16777216, "overCapMs": null,
//!                  "peakQueueBytes": 1048576,
//!                  "bytesIn": 210, "msgsIn": 3, "droppedIn": 0,
//!                  "bytesOut": 5242880, "piecesOut": 21, "msgsOut": 4, "chunkedOut": 1 } ],
//!   "totals": { "clients": 1, "queueBytes": 1048576 },
//!   "tree": "cgroup", "treeReason": null, "treeCheck": true,
//!   "closed": [ { "id": "c2", "role": "cli", "name": "…", "code": "TOO_SLOW", "connectedMs": 31000 } ] }
//! ```
//!
//! `origin` is where the client's process is in the hub's process tree (`user`, `agent`,
//! `unknown`; null until the hub said it) and `agentOf` the chat of that agent (o29j8t). `tree`
//! is how the hub tells it, `treeReason` why not by cgroup where it could, and `treeCheck` whether
//! that decides a connection's rules (`agents.treeCheck`; the hub's own notes, `Server::note`;
//! none where it has no way).
//!
//! `queueBytes` counts queued and in-flight bytes (what the cap is compared with). Subscriptions,
//! credits and per-chat items are not here: they belong to the items that bring subscriptions
//! and sessions into the hub; they add their own keys beside these.
//!
//! The op is not in `schema/hub/ops/hub.json` yet (adding it moves `welcome.schema`); see the PR.

use crate::lanes::LANES;
use crate::server::ConnShared;
use faustian_proto::Framing;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The metrics' format version.
pub const VERSION: u32 = 1;

const CLOSED_KEPT: usize = 64;

/// A connection that ended.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosedConn {
    pub id: String,
    pub role: String,
    pub name: String,
    /// The code the hub closed it with; `None` when the client went away.
    pub code: Option<String>,
    pub connected_ms: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub peak_queue_bytes: usize,
}

#[derive(Default)]
pub(crate) struct Registry {
    conns: Mutex<BTreeMap<u64, Arc<ConnShared>>>,
    next: AtomicU64,
    closed: Mutex<VecDeque<ClosedConn>>,
}

impl Registry {
    pub(crate) fn next_id(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(crate) fn insert(&self, c: Arc<ConnShared>) {
        self.conns.lock().unwrap().insert(c.id, c);
    }

    pub(crate) fn conns(&self) -> Vec<Arc<ConnShared>> {
        self.conns.lock().unwrap().values().cloned().collect()
    }

    pub(crate) fn remove(&self, c: &ConnShared, now: Instant) {
        self.conns.lock().unwrap().remove(&c.id);
        let mut closed = self.closed.lock().unwrap();
        if closed.len() == CLOSED_KEPT {
            closed.pop_front();
        }
        closed.push_back(ClosedConn {
            id: format!("c{}", c.id),
            role: c.role.as_str().into(),
            name: c.name.clone(),
            code: c.reason.lock().unwrap().map(|r| r.as_str().to_string()),
            connected_ms: now.saturating_duration_since(c.started).as_millis() as u64,
            bytes_in: c.bytes_in.load(Ordering::Relaxed),
            bytes_out: c.bytes_out.load(Ordering::Relaxed),
            peak_queue_bytes: c.outbox.lock().unwrap().peak(),
        });
    }

    pub(crate) fn closed(&self) -> Vec<ClosedConn> {
        self.closed.lock().unwrap().iter().cloned().collect()
    }

    pub(crate) fn snapshot(&self, now: Instant) -> Value {
        let conns = self.conns();
        let mut clients = Vec::with_capacity(conns.len());
        let mut total = 0usize;
        for c in &conns {
            let o = c.outbox.lock().unwrap();
            total += o.total();
            let mut lanes = Map::new();
            for l in LANES {
                lanes.insert(l.as_str().into(), Value::from(o.lane_bytes(l)));
            }
            clients.push(json!({
                "id": format!("c{}", c.id),
                "role": c.role.as_str(),
                "provenUi": c.proven_ui.load(Ordering::Relaxed),
                "origin": c.origin.get().map(|o| o.as_str()),
                "agentOf": c.origin.get().and_then(|o| o.chat()),
                "name": c.name,
                "version": c.version,
                "protocol": c.protocol,
                "framing": match c.framing { Framing::Ndjson => "ndjson", Framing::Framed => "framed" },
                "connectedMs": now.saturating_duration_since(c.started).as_millis() as u64,
                "queueBytes": o.total(),
                "inFlightBytes": o.in_flight(),
                "lanes": lanes,
                "capBytes": o.cap(),
                "hardLimitBytes": o.hard_limit(),
                "overCapMs": o.over_for(now).map(|d| d.as_millis() as u64),
                "peakQueueBytes": o.peak(),
                "bytesIn": c.bytes_in.load(Ordering::Relaxed),
                "msgsIn": c.msgs_in.load(Ordering::Relaxed),
                "droppedIn": c.dropped_in.load(Ordering::Relaxed),
                "bytesOut": c.bytes_out.load(Ordering::Relaxed),
                "piecesOut": c.pieces_out.load(Ordering::Relaxed),
                "msgsOut": c.msgs_out.load(Ordering::Relaxed),
                "chunkedOut": c.chunked_out.load(Ordering::Relaxed),
            }));
        }
        json!({
            "v": VERSION,
            "clients": clients,
            "totals": { "clients": conns.len(), "queueBytes": total },
            "closed": self.closed(),
        })
    }
}
