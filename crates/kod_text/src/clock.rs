//! Operation ids, the Lamport clock that hands them out, and `Version`.

/// Which process made an operation. Replica 0 is "this process" in the single-writer app.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default)]
pub struct ReplicaId(pub u16);

/// The id of one operation: a Lamport timestamp plus the replica that made it.
///
/// Ids are unique and totally ordered (`lamport` first, then `replica`). An operation always gets
/// a `lamport` greater than every operation its replica had seen, so "happened before" implies
/// "smaller id".
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct OpId {
    /// The Lamport timestamp.
    pub lamport: u32,
    /// The replica that made the operation.
    pub replica: ReplicaId,
}

impl OpId {
    /// The insertion that holds a buffer's base text. It is the same on every replica, so anchors
    /// into the base text mean the same thing wherever the same history is replayed.
    pub const BASE: OpId = OpId {
        lamport: 1,
        replica: ReplicaId(0),
    };

    /// Reserved for [`crate::Anchor::MIN`]; never given to an operation.
    pub(crate) const MIN: OpId = OpId {
        lamport: 0,
        replica: ReplicaId(0),
    };

    /// Reserved for [`crate::Anchor::MAX`]; never given to an operation.
    pub(crate) const MAX: OpId = OpId {
        lamport: u32::MAX,
        replica: ReplicaId(u16::MAX),
    };
}

/// A Lamport clock: `tick` for each local operation, `observe` for each operation seen from
/// elsewhere.
#[derive(Clone, Debug)]
pub struct LamportClock {
    replica: ReplicaId,
    /// The largest timestamp used or observed so far.
    value: u32,
}

impl LamportClock {
    /// A clock for `replica` that has seen nothing yet.
    pub fn new(replica: ReplicaId) -> Self {
        LamportClock { replica, value: 0 }
    }

    /// The replica this clock hands out ids for.
    pub fn replica(&self) -> ReplicaId {
        self.replica
    }

    /// The largest timestamp used or observed so far.
    pub fn now(&self) -> u32 {
        self.value
    }

    /// The id for the next local operation; `None` when the 32-bit timestamp space is used up
    /// (about 4 billion operations). The last timestamp is never given out: it belongs to
    /// [`OpId::MAX`].
    pub fn tick(&mut self) -> Option<OpId> {
        let id = self.peek()?;
        self.value = id.lamport;
        Some(id)
    }

    /// The id [`LamportClock::tick`] would give, without taking it. An operation that may still
    /// be refused takes its id with [`LamportClock::observe`] once it is sure.
    pub(crate) fn peek(&self) -> Option<OpId> {
        if self.value >= u32::MAX - 1 {
            return None;
        }
        Some(OpId {
            lamport: self.value + 1,
            replica: self.replica,
        })
    }

    /// Records an operation made elsewhere, so the next local id is greater than it.
    pub fn observe(&mut self, id: OpId) {
        self.value = self.value.max(id.lamport);
    }
}

/// Which operations a buffer state contains.
///
/// The spike's history is one line (single writer, or a replica replaying that writer's log in
/// order), so a state is named by the last operation applied. plan/04-editor-core-deep.md §2.2
/// keeps the type opaque so it can grow an undo generation (ED-S4-05) or become a vector clock.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Version(pub(crate) OpId);

impl Version {
    /// Whether the state named by this version contains operation `id`.
    pub fn observed(&self, id: OpId) -> bool {
        id.lamport <= self.0.lamport
    }

    /// The last operation applied.
    pub fn last_op(&self) -> OpId {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_is_strictly_increasing_and_tagged() {
        let mut clock = LamportClock::new(ReplicaId(3));
        let a = clock.tick().unwrap();
        let b = clock.tick().unwrap();
        assert!(a < b);
        assert_eq!(a.replica, ReplicaId(3));
        assert_eq!(b.lamport, a.lamport + 1);
    }

    #[test]
    fn observe_pushes_the_next_tick_past_what_was_seen() {
        let mut clock = LamportClock::new(ReplicaId(1));
        clock.tick().unwrap();
        clock.observe(OpId {
            lamport: 40,
            replica: ReplicaId(0),
        });
        // Observing an older id never moves the clock back.
        clock.observe(OpId {
            lamport: 7,
            replica: ReplicaId(2),
        });
        assert_eq!(clock.tick().unwrap().lamport, 41);
    }

    #[test]
    fn a_used_up_clock_gives_no_id() {
        let mut clock = LamportClock::new(ReplicaId(0));
        clock.observe(OpId {
            lamport: u32::MAX - 2,
            replica: ReplicaId(0),
        });
        assert_eq!(clock.tick().map(|id| id.lamport), Some(u32::MAX - 1));
        assert_eq!(clock.tick(), None);
        assert_eq!(clock.now(), u32::MAX - 1);
    }

    #[test]
    fn ids_order_by_lamport_then_replica() {
        let id = |lamport, replica| OpId {
            lamport,
            replica: ReplicaId(replica),
        };
        assert!(id(2, 9) < id(3, 0));
        assert!(id(3, 0) < id(3, 1));
        assert!(OpId::MIN < OpId::BASE && OpId::BASE < OpId::MAX);
    }
}
