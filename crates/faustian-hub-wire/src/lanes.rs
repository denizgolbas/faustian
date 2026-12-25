//! A connection's outbound queue (plan/05-deep §3.8.1 rules 1 and 3): four priority lanes, a byte
//! cap per client, and the 30 s grace before a client over its cap is closed with `bye TOO_SLOW`.
//!
//! Sans-IO: the writer task asks [`Outbox::pop`] for the next piece and passes `now` in, so the
//! cap rules are tested with made-up instants (no sleeps, no real clock).
//!
//! A *piece* is one whole frame or NDJSON line, already encoded ([`crate::encode`]). A message over
//! the chunk size is several pieces (its chunks), queued together in one lane; the writer serves
//! lanes in order **between** pieces, so a control message waits for at most the one piece being
//! written, never for the rest of a large body.
//!
//! **The cap.** `queued + in_flight` (bytes not yet handed to the OS) is compared with the cap:
//! - over the cap: allowed for the grace (30 s), then [`Outbox::check`] says `TOO_SLOW`;
//! - over the hard limit (twice the cap): refused at once, the push says `TOO_SLOW` and the
//!   outbox closes. So the queue never holds more than the hard limit (rule 1: no unbounded
//!   queue), however fast the hub produces.

use faustian_proto::{ErrorCode, Event, Msg, Role};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The writer serves the lanes in this order (plan/05-deep §3.8.1 rule 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lane {
    /// `result` of small calls, `ask`, `askDone`, `bye`, ping and pong.
    Control = 0,
    /// Chat deltas, `chat.list`, `term.output`: every event not named elsewhere.
    Chat = 1,
    /// Bodies and pages: results over [`SMALL_RESULT`] bytes, and their chunks.
    Bodies = 2,
    /// Files, uploads, device frames: binary frames unless the sender says otherwise.
    Bulk = 3,
}

pub const LANES: [Lane; 4] = [Lane::Control, Lane::Chat, Lane::Bodies, Lane::Bulk];

impl Lane {
    pub fn as_str(self) -> &'static str {
        match self {
            Lane::Control => "control",
            Lane::Chat => "chat",
            Lane::Bodies => "bodies",
            Lane::Bulk => "bulk",
        }
    }
}

/// A result up to this many bytes on the wire goes in the control lane ("result for small
/// calls"); a larger one is a body. The protocol's own line between inline and binary bodies
/// (`x-wire` binAbove, 64 KiB).
pub const SMALL_RESULT: usize = faustian_proto::wire::BIN_ABOVE;

/// Events that are control (plan/05-deep §3.8.1: a permission card never waits behind a body).
pub const CONTROL_EVENTS: &[&str] = &["ask", "askDone"];

/// The lane a message goes in when its sender does not say.
pub fn classify(msg: &Msg, encoded_len: usize) -> Lane {
    match msg {
        Msg::Result(_) if encoded_len <= SMALL_RESULT => Lane::Control,
        Msg::Result(_) | Msg::Chunk(_) => Lane::Bodies,
        Msg::Event(Event { event, .. }) if CONTROL_EVENTS.contains(&event.as_str()) => {
            Lane::Control
        }
        Msg::Event(_) => Lane::Chat,
        // hello, welcome, auth, cancel, ack, bye (and Unknown, which is never encoded).
        _ => Lane::Control,
    }
}

/// The grace a client may stay over its cap before `bye TOO_SLOW` (plan/05-deep §3.8.1 rule 1).
pub const GRACE: Duration = Duration::from_secs(30);

const MIB: usize = 1024 * 1024;

/// The outbound byte cap of a local client by role (plan/05-deep §3.8.1 rule 1: `ui` 32 MB, `cli`
/// 8 MB, `mcp` 4 MB). A v2 Link client says `client` and is the CLI's kind; a runner is a CLI on
/// another computer's behalf. Phones (4 MB) and peers (8 MB) come over WebSocket, not here.
pub fn cap_for(role: Role) -> usize {
    match role {
        Role::Ui => 32 * MIB,
        Role::Mcp => 4 * MIB,
        Role::Cli | Role::Client | Role::Runner => 8 * MIB,
        // Refused at the handshake; the smallest cap if one ever got this far.
        Role::Window | Role::Unknown => 4 * MIB,
    }
}

/// Why a push was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The outbox is closed or closing, with this code.
    Closed(ErrorCode),
    /// This one message is larger than the whole cap. It is refused on its own; the outbox
    /// stays open (the caller answers `TOO_LARGE`).
    TooLarge { bytes: usize, cap: usize },
}

/// A connection's outbound queue.
#[derive(Debug)]
pub struct Outbox {
    lanes: [VecDeque<Vec<u8>>; 4],
    lane_bytes: [usize; 4],
    queued: usize,
    in_flight: usize,
    cap: usize,
    hard: usize,
    grace: Duration,
    over_since: Option<Instant>,
    peak: usize,
    closed: Option<ErrorCode>,
    /// A `bye` to write after what is queued, then the end.
    closing: bool,
}

impl Outbox {
    /// An outbox with this cap; the hard limit is twice the cap.
    pub fn new(cap: usize, grace: Duration) -> Self {
        Outbox {
            lanes: Default::default(),
            lane_bytes: [0; 4],
            queued: 0,
            in_flight: 0,
            cap,
            hard: cap.saturating_mul(2),
            grace,
            over_since: None,
            peak: 0,
            closed: None,
            closing: false,
        }
    }

    /// Queues the pieces of one message in `lane`. Refused when the outbox is closed or closing;
    /// when the message alone is larger than the cap ([`Refused::TooLarge`], the outbox stays
    /// open); and when the pieces would take it over the hard limit (it closes then,
    /// `TOO_SLOW`).
    pub fn push(&mut self, lane: Lane, pieces: Vec<Vec<u8>>, now: Instant) -> Result<(), Refused> {
        if let Some(code) = self.closed {
            return Err(Refused::Closed(code));
        }
        if self.closing {
            return Err(Refused::Closed(ErrorCode::Draining));
        }
        let add: usize = pieces.iter().map(Vec::len).sum();
        if add > self.cap {
            return Err(Refused::TooLarge {
                bytes: add,
                cap: self.cap,
            });
        }
        if self.total().saturating_add(add) > self.hard {
            self.close(ErrorCode::TooSlow);
            return Err(Refused::Closed(ErrorCode::TooSlow));
        }
        let i = lane as usize;
        self.lanes[i].extend(pieces);
        self.lane_bytes[i] += add;
        self.queued += add;
        self.peak = self.peak.max(self.total());
        self.track(now);
        Ok(())
    }

    /// Queues a last message (a `bye`): everything not yet written is dropped, the bye goes next,
    /// and [`Outbox::pop`] gives nothing after it.
    pub fn finish_with(&mut self, piece: Vec<u8>) {
        if self.closed.is_some() || self.closing {
            return;
        }
        self.clear();
        self.lane_bytes[0] = piece.len();
        self.queued = piece.len();
        self.lanes[0].push_back(piece);
        self.closing = true;
    }

    /// The next piece to write, the highest lane first. The piece counts as in flight until
    /// [`Outbox::written`].
    pub fn pop(&mut self, now: Instant) -> Option<(Lane, Vec<u8>)> {
        if self.closed.is_some() {
            return None;
        }
        for lane in LANES {
            let i = lane as usize;
            if let Some(p) = self.lanes[i].pop_front() {
                self.lane_bytes[i] -= p.len();
                self.queued -= p.len();
                self.in_flight = p.len();
                self.track(now);
                return Some((lane, p));
            }
        }
        if self.closing {
            self.closed = Some(ErrorCode::Draining);
        }
        None
    }

    /// The piece [`Outbox::pop`] gave is with the OS now.
    pub fn written(&mut self, now: Instant) {
        self.in_flight = 0;
        self.track(now);
    }

    /// `TOO_SLOW` once the client has been over its cap for the grace; the outbox closes then.
    pub fn check(&mut self, now: Instant) -> Option<ErrorCode> {
        if let Some(code) = self.closed {
            return Some(code);
        }
        let since = self.over_since?;
        if now.saturating_duration_since(since) >= self.grace {
            self.close(ErrorCode::TooSlow);
            return Some(ErrorCode::TooSlow);
        }
        None
    }

    /// When [`Outbox::check`] will say `TOO_SLOW` if nothing changes.
    pub fn deadline(&self) -> Option<Instant> {
        self.over_since.map(|t| t + self.grace)
    }

    /// Closes: everything queued is dropped and later pushes are refused with `code`.
    pub fn close(&mut self, code: ErrorCode) {
        if self.closed.is_none() {
            self.closed = Some(code);
        }
        self.clear();
    }

    fn clear(&mut self) {
        for l in &mut self.lanes {
            l.clear();
        }
        self.lane_bytes = [0; 4];
        self.queued = 0;
        self.over_since = None;
    }

    fn track(&mut self, now: Instant) {
        if self.total() > self.cap {
            self.over_since.get_or_insert(now);
        } else {
            self.over_since = None;
        }
    }

    /// Queued and in-flight bytes: what the cap is compared with, and what `hub.metrics` shows as
    /// the client's queue.
    pub fn total(&self) -> usize {
        self.queued + self.in_flight
    }

    pub fn queued(&self) -> usize {
        self.queued
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    pub fn lane_bytes(&self, lane: Lane) -> usize {
        self.lane_bytes[lane as usize]
    }

    pub fn pieces(&self, lane: Lane) -> usize {
        self.lanes[lane as usize].len()
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    pub fn hard_limit(&self) -> usize {
        self.hard
    }

    /// The most bytes it ever held.
    pub fn peak(&self) -> usize {
        self.peak
    }

    /// How long it has been over its cap.
    pub fn over_for(&self, now: Instant) -> Option<Duration> {
        self.over_since.map(|t| now.saturating_duration_since(t))
    }

    pub fn closed(&self) -> Option<ErrorCode> {
        self.closed
    }

    pub fn is_closing(&self) -> bool {
        self.closing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faustian_proto::{CallResult, Event};

    fn piece(n: usize, tag: u8) -> Vec<u8> {
        vec![tag; n]
    }

    #[test]
    fn higher_lanes_go_first_and_a_lane_keeps_its_order() {
        let t = Instant::now();
        let mut o = Outbox::new(1 << 20, GRACE);
        o.push(Lane::Bodies, vec![piece(10, 1), piece(10, 2)], t)
            .unwrap();
        o.push(Lane::Bulk, vec![piece(10, 9)], t).unwrap();
        o.push(Lane::Chat, vec![piece(10, 5)], t).unwrap();
        assert_eq!(o.pop(t).unwrap().1[0], 5);
        o.written(t);
        assert_eq!(o.pop(t).unwrap().1[0], 1);
        o.written(t);
        // A control message that arrives between two chunks of a body overtakes the rest.
        o.push(Lane::Control, vec![piece(10, 0)], t).unwrap();
        assert_eq!(o.pop(t).unwrap().1[0], 0);
        o.written(t);
        assert_eq!(o.pop(t).unwrap().1[0], 2);
        o.written(t);
        assert_eq!(o.pop(t).unwrap().1[0], 9);
        o.written(t);
        assert!(o.pop(t).is_none());
        assert_eq!(o.total(), 0);
    }

    #[test]
    fn bytes_are_counted_per_lane_and_in_flight() {
        let t = Instant::now();
        let mut o = Outbox::new(1 << 20, GRACE);
        o.push(Lane::Chat, vec![piece(100, 1)], t).unwrap();
        o.push(Lane::Bulk, vec![piece(30, 1), piece(20, 1)], t)
            .unwrap();
        assert_eq!(
            (
                o.lane_bytes(Lane::Chat),
                o.lane_bytes(Lane::Bulk),
                o.total()
            ),
            (100, 50, 150)
        );
        o.pop(t).unwrap();
        assert_eq!((o.queued(), o.in_flight(), o.total()), (50, 100, 150));
        o.written(t);
        assert_eq!(o.total(), 50);
        assert_eq!(o.peak(), 150);
    }

    #[test]
    fn over_the_cap_for_the_grace_is_too_slow_and_not_a_moment_before() {
        let t0 = Instant::now();
        let mut o = Outbox::new(100, GRACE);
        o.push(Lane::Chat, vec![piece(75, 1)], t0).unwrap();
        o.push(Lane::Chat, vec![piece(75, 1)], t0).unwrap();
        assert_eq!(o.over_for(t0), Some(Duration::ZERO));
        assert_eq!(o.check(t0 + GRACE - Duration::from_millis(1)), None);
        assert_eq!(o.deadline(), Some(t0 + GRACE));
        assert_eq!(o.check(t0 + GRACE), Some(ErrorCode::TooSlow));
        assert_eq!(o.total(), 0, "the queue is dropped");
        assert_eq!(
            o.push(Lane::Control, vec![piece(1, 0)], t0 + GRACE),
            Err(Refused::Closed(ErrorCode::TooSlow))
        );
    }

    #[test]
    fn going_under_the_cap_restarts_the_grace() {
        let t0 = Instant::now();
        let mut o = Outbox::new(100, GRACE);
        o.push(Lane::Chat, vec![piece(80, 1)], t0).unwrap();
        o.push(Lane::Chat, vec![piece(80, 1)], t0).unwrap();
        let t1 = t0 + Duration::from_secs(20);
        o.pop(t1).unwrap();
        o.written(t1); // 80 left: under the cap
        assert_eq!(o.over_for(t1), None);
        let t2 = t1 + Duration::from_secs(1);
        o.push(Lane::Chat, vec![piece(80, 1)], t2).unwrap(); // 160: over again, a new grace
        assert_eq!(o.check(t2 + Duration::from_secs(29)), None);
        assert_eq!(o.check(t2 + GRACE), Some(ErrorCode::TooSlow));
    }

    #[test]
    fn the_hard_limit_is_never_passed() {
        let t = Instant::now();
        let mut o = Outbox::new(100, GRACE);
        o.push(Lane::Chat, vec![piece(100, 1)], t).unwrap();
        o.push(Lane::Chat, vec![piece(50, 1), piece(50, 1)], t)
            .unwrap(); // exactly 2x
        assert_eq!(o.total(), 200);
        assert_eq!(
            o.push(Lane::Chat, vec![piece(1, 1)], t),
            Err(Refused::Closed(ErrorCode::TooSlow))
        );
        assert_eq!(o.closed(), Some(ErrorCode::TooSlow));
        assert_eq!(o.total(), 0);
        assert_eq!(o.peak(), 200);
    }

    #[test]
    fn one_message_over_the_cap_is_refused_alone() {
        let t = Instant::now();
        let mut o = Outbox::new(100, GRACE);
        o.push(Lane::Chat, vec![piece(60, 1)], t).unwrap();
        assert_eq!(
            o.push(Lane::Bodies, vec![piece(60, 2), piece(41, 2)], t),
            Err(Refused::TooLarge {
                bytes: 101,
                cap: 100
            })
        );
        assert_eq!(o.closed(), None, "the outbox stays open");
        assert_eq!(o.total(), 60, "nothing of it was queued");
        o.push(Lane::Control, vec![piece(10, 0)], t).unwrap();
        assert_eq!(o.total(), 70);
    }

    #[test]
    fn a_last_bye_replaces_the_queue_and_ends_it() {
        let t = Instant::now();
        let mut o = Outbox::new(1000, GRACE);
        o.push(Lane::Bodies, vec![piece(500, 1)], t).unwrap();
        o.finish_with(piece(5, 7));
        assert!(o.push(Lane::Control, vec![piece(1, 0)], t).is_err());
        assert_eq!(o.pop(t).unwrap(), (Lane::Control, piece(5, 7)));
        o.written(t);
        assert!(o.pop(t).is_none());
        assert!(o.closed().is_some());
    }

    #[test]
    fn classification() {
        let small = Msg::Result(CallResult {
            id: 1,
            ok: true,
            data: None,
            error: None,
            code: None,
            retry_after_ms: None,
            detail: None,
        });
        assert_eq!(classify(&small, 100), Lane::Control);
        assert_eq!(classify(&small, SMALL_RESULT + 1), Lane::Bodies);
        let ev = |name: &str| {
            Msg::Event(Event {
                event: name.into(),
                sub: None,
                seq: None,
                data: Default::default(),
            })
        };
        assert_eq!(classify(&ev("ask"), 10), Lane::Control);
        assert_eq!(classify(&ev("askDone"), 10), Lane::Control);
        assert_eq!(classify(&ev("chat.delta"), 10), Lane::Chat);
        assert_eq!(classify(&ev("term.output"), 10), Lane::Chat);
    }

    #[test]
    fn caps_follow_the_plan() {
        assert_eq!(cap_for(Role::Ui), 32 * MIB);
        assert_eq!(cap_for(Role::Cli), 8 * MIB);
        assert_eq!(cap_for(Role::Client), 8 * MIB);
        assert_eq!(cap_for(Role::Mcp), 4 * MIB);
    }
}
