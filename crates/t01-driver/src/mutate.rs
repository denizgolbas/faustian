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
    /// While a wait is open, a 5 ms timer redraws the window (review B2: a frame poller).
    RedrawPoll = 5,
    /// The page's `drv.wait` checks on a 40 ms `setInterval` instead of DOM changes (review B2).
    IslandPoll = 6,
    /// `island.query` rects are not shifted into window coordinates.
    NoShift = 7,
    /// `island.type` sets the value without `input`/`change` events.
    TypeNoEvents = 8,
    /// The app answers `quit`, closes the connection and keeps running.
    QuitStays = 9,
    /// The host takes any `drv.evalResult` for the open eval, nonce or not (a forgeable eval).
    EvalAny = 10,
    /// The app does not check the runner's token.
    AuthOff = 11,
    /// The app does not refuse the real `~/.faustian`.
    RealHomeOff = 12,
    /// `--automation` takes any address, not only loopback.
    LoopbackOff = 13,
    /// The old behaviour behind review B1: GPUI's frame pacing stays on under the driver and
    /// deadline timers are never cancelled (a stale one may rescue a lost frame, late).
    Paced = 14,
    /// While a wait is open, a 5 ms timer emits `tick` app events (a poller through events).
    TickPoll = 15,
    /// The page's `drv.wait` polls every 40 ms and counts each poll as a DOM change.
    IslandPollCounted = 16,
    /// Island calls get no deadline in the app.
    NoIslandDeadline = 17,
}

pub const ALL: [Mutation; 17] = [
    Mutation::PollWait,
    Mutation::NoWake,
    Mutation::ClickOff,
    Mutation::IslandMute,
    Mutation::RedrawPoll,
    Mutation::IslandPoll,
    Mutation::NoShift,
    Mutation::TypeNoEvents,
    Mutation::QuitStays,
    Mutation::EvalAny,
    Mutation::AuthOff,
    Mutation::RealHomeOff,
    Mutation::LoopbackOff,
    Mutation::Paced,
    Mutation::TickPoll,
    Mutation::IslandPollCounted,
    Mutation::NoIslandDeadline,
];

impl Mutation {
    pub fn name(self) -> &'static str {
        match self {
            Self::PollWait => "poll-wait",
            Self::NoWake => "no-wake",
            Self::ClickOff => "click-off",
            Self::IslandMute => "island-mute",
            Self::RedrawPoll => "redraw-poll",
            Self::IslandPoll => "island-poll",
            Self::NoShift => "no-shift",
            Self::TypeNoEvents => "type-no-events",
            Self::QuitStays => "quit-stays",
            Self::EvalAny => "eval-any",
            Self::AuthOff => "auth-off",
            Self::RealHomeOff => "real-home-off",
            Self::LoopbackOff => "loopback-off",
            Self::Paced => "paced",
            Self::TickPoll => "tick-poll",
            Self::IslandPollCounted => "island-poll-counted",
            Self::NoIslandDeadline => "no-island-deadline",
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
