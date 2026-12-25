//! Deliberate faults for the driver's self-test: each one breaks one promise of the driver,
//! and the scenario must turn the check that guards it red (`ci/mutations.sh`).
//!
//! Only a build with the cargo feature `test-hooks` can switch one on (`--mutate <name>`);
//! without it [`on`] is a constant `false` and [`set`] does not exist.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Mutation {
    /// `wait_for` is also checked every 5 ms by a timer: a poller. The "no polling" checks
    /// must catch it.
    PollWait = 1,
    /// Frames and app events no longer wake the waits: `wait_for` only ends by timeout.
    NoWake = 2,
    /// `click` lands 400 px left of the element: the click checks must catch it.
    ClickOff = 3,
    /// The host drops the island's replies to driver calls: island checks must go red.
    IslandMute = 4,
}

pub const ALL: [Mutation; 4] = [
    Mutation::PollWait,
    Mutation::NoWake,
    Mutation::ClickOff,
    Mutation::IslandMute,
];

impl Mutation {
    pub fn name(self) -> &'static str {
        match self {
            Self::PollWait => "poll-wait",
            Self::NoWake => "no-wake",
            Self::ClickOff => "click-off",
            Self::IslandMute => "island-mute",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        ALL.into_iter().find(|m| m.name() == s)
    }
}

#[cfg(feature = "test-hooks")]
static ACTIVE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(feature = "test-hooks")]
pub fn set(m: Mutation) {
    ACTIVE.store(m as u8, std::sync::atomic::Ordering::SeqCst);
}

#[cfg(feature = "test-hooks")]
pub fn clear() {
    ACTIVE.store(0, std::sync::atomic::Ordering::SeqCst);
}

#[cfg(feature = "test-hooks")]
pub fn on(m: Mutation) -> bool {
    ACTIVE.load(std::sync::atomic::Ordering::SeqCst) == m as u8
}

#[cfg(not(feature = "test-hooks"))]
pub fn on(_: Mutation) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for m in ALL {
            assert_eq!(Mutation::parse(m.name()), Some(m));
        }
        assert_eq!(Mutation::parse("nope"), None);
    }
}
