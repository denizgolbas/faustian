//! Deliberate faults, to show that the scene's checks can fail. Built only with the cargo
//! feature `test-hooks` (`--mutate <name>`); in a normal build [`on`] is a constant `false`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Fault {
    /// The host keeps the web view of a hidden island the manager froze (warm cap, warm
    /// timeout, budget): hidden web views pile up.
    NoFreeze = 1,
    /// The manager is given a live cap of 16 when the registry says less.
    CapIgnored = 2,
    /// The manager is given a budget of 4096 MB when the registry says less.
    BudgetBlind = 3,
    /// Every tenth streamed update's post takes 30 ms longer on the UI thread.
    SlowIsland = 4,
}

impl Fault {
    pub const ALL: [Fault; 4] = [
        Fault::NoFreeze,
        Fault::CapIgnored,
        Fault::BudgetBlind,
        Fault::SlowIsland,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Fault::NoFreeze => "no-freeze",
            Fault::CapIgnored => "cap-ignored",
            Fault::BudgetBlind => "budget-blind",
            Fault::SlowIsland => "slow-island",
        }
    }

    pub fn parse(name: &str) -> Option<Fault> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

#[cfg(feature = "test-hooks")]
static ACTIVE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(feature = "test-hooks")]
pub fn set(fault: Fault) {
    ACTIVE.store(fault as u8, std::sync::atomic::Ordering::SeqCst);
}

#[cfg(feature = "test-hooks")]
pub fn on(fault: Fault) -> bool {
    ACTIVE.load(std::sync::atomic::Ordering::SeqCst) == fault as u8
}

#[cfg(not(feature = "test-hooks"))]
pub fn on(_fault: Fault) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for f in Fault::ALL {
            assert_eq!(Fault::parse(f.name()), Some(f));
        }
        assert_eq!(Fault::parse("nope"), None);
        #[cfg(not(feature = "test-hooks"))]
        assert!(!on(Fault::NoFreeze));
    }
}
