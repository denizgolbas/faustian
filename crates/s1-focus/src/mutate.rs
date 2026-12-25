//! Deliberate faults, to show that the focus test goes red when the handover is broken.
//!
//! Only the cargo feature `test-hooks` can turn one on ([`set`]); without it [`on`] is a
//! constant `false` and no build can reach a fault. CI builds the Linux binary with the
//! feature and runs the focus test once per fault (`ci/mutations.sh`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Mutation {
    /// The host ignores `focus.leave`: Tab past the island's last element goes nowhere.
    NoLeave = 1,
    /// The host posts `focus.enter` but never gives the web view the keyboard.
    NoKeyboardIn = 2,
    /// On leaving the island the host focuses the native element but leaves the keyboard
    /// with the web view.
    NoKeyboardOut = 3,
    /// `sys.init.reserved` is empty: the page forwards no chord.
    EmptyReserved = 4,
    /// The page is told a chord is reserved that the key table does not reserve.
    ReserveExtra = 5,
    /// The host runs a `key.chord` from a page that does not have the keyboard.
    TrustUnfocused = 6,
    /// F6 moves to the next stop instead of the next region.
    RegionIsStop = 7,
    /// Linux host only: the island's X windows go on asking for key events while the native
    /// content has the keyboard, so with the pointer over the island the X server sends the
    /// native content's keys to the island.
    IslandKeepsKeys = 8,
}

impl Mutation {
    pub const ALL: [Mutation; 8] = [
        Mutation::NoLeave,
        Mutation::NoKeyboardIn,
        Mutation::NoKeyboardOut,
        Mutation::EmptyReserved,
        Mutation::ReserveExtra,
        Mutation::TrustUnfocused,
        Mutation::RegionIsStop,
        Mutation::IslandKeepsKeys,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mutation::NoLeave => "no-leave",
            Mutation::NoKeyboardIn => "no-keyboard-in",
            Mutation::NoKeyboardOut => "no-keyboard-out",
            Mutation::EmptyReserved => "empty-reserved",
            Mutation::ReserveExtra => "reserve-extra",
            Mutation::TrustUnfocused => "trust-unfocused",
            Mutation::RegionIsStop => "region-is-stop",
            Mutation::IslandKeepsKeys => "island-keeps-keys",
        }
    }

    /// The check of the focus test (`test_run`) that must go red under this fault. Other
    /// checks may go red with it; this one must.
    pub fn caught_by(self) -> &'static str {
        match self {
            Mutation::NoLeave => "Tab past the island's last element: focus.leave next → native n3",
            Mutation::NoKeyboardIn => "Tab: native n2 → island, first element (focus.enter first)",
            Mutation::NoKeyboardOut => "a key reaches the native stop n3",
            Mutation::EmptyReserved => "the palette chord in the island runs palette.open once",
            Mutation::ReserveExtra => "an unbound chord stays in the page",
            Mutation::TrustUnfocused => {
                "a page without the keyboard cannot move focus or run a chord"
            }
            Mutation::RegionIsStop => {
                "F6 at n3 wraps to the first region, to the stop it had last (n2)"
            }
            Mutation::IslandKeepsKeys => {
                "keys stay with the native stop while the pointer is over the island"
            }
        }
    }

    /// True for a fault in one host's own code (X11 here): the windowless simulation has
    /// nothing to break for it, only the real host does.
    pub fn host_only(self) -> bool {
        self == Mutation::IslandKeepsKeys
    }

    pub fn parse(name: &str) -> Option<Mutation> {
        Mutation::ALL.into_iter().find(|m| m.name() == name)
    }
}

#[cfg(feature = "test-hooks")]
static ACTIVE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Turns one fault on for the rest of the process.
#[cfg(feature = "test-hooks")]
pub fn set(m: Mutation) {
    ACTIVE.store(m as u8, std::sync::atomic::Ordering::SeqCst);
}

/// Turns every fault off again (tests that go through several in one process).
#[cfg(feature = "test-hooks")]
pub fn clear() {
    ACTIVE.store(0, std::sync::atomic::Ordering::SeqCst);
}

/// True if `m` was turned on. Always false without the `test-hooks` feature.
#[inline]
pub fn on(m: Mutation) -> bool {
    #[cfg(feature = "test-hooks")]
    {
        ACTIVE.load(std::sync::atomic::Ordering::SeqCst) == m as u8
    }
    #[cfg(not(feature = "test-hooks"))]
    {
        let _ = m;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for m in Mutation::ALL {
            assert_eq!(Mutation::parse(m.name()), Some(m));
        }
        assert_eq!(Mutation::parse("nope"), None);
    }

    #[cfg(not(feature = "test-hooks"))]
    #[test]
    fn no_fault_without_the_feature() {
        assert!(Mutation::ALL.into_iter().all(|m| !on(m)));
    }
}
