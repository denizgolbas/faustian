//! Deliberate faults, to show that the scenario checks can fail. Built only with the cargo
//! feature `test-hooks` (`--mutate <name>`); in a normal build [`on`] is a constant `false`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Fault {
    /// The fake hub leaves out every fifth streamed update.
    DropUpdates = 1,
    /// The chat page gets one more script, which throws.
    PageError = 2,
    /// The memory sampler reports this process only.
    BlindSampler = 3,
    /// The fake hub never answers a chat page's `ready`.
    NoFullUpdate = 4,
    /// The long chat of the scroll scenario has 150 items, not 5,000.
    ShortChat = 5,
}

impl Fault {
    pub const ALL: [Fault; 5] = [
        Fault::DropUpdates,
        Fault::PageError,
        Fault::BlindSampler,
        Fault::NoFullUpdate,
        Fault::ShortChat,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Fault::DropUpdates => "drop-updates",
            Fault::PageError => "page-error",
            Fault::BlindSampler => "blind-sampler",
            Fault::NoFullUpdate => "no-full-update",
            Fault::ShortChat => "short-chat",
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
        assert!(!on(Fault::DropUpdates));
    }
}
