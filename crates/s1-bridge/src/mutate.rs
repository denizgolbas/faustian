//! Deliberate faults, to show that the bridge test goes red when a host guarantee is broken.
//!
//! Only the cargo feature `test-hooks` can turn one on ([`set`]); without it [`on`] is a
//! constant `false` and no build can reach a fault. CI builds the Linux host with the feature
//! and runs the bridge test once per fault (`crates/s1-island-linux/ci/mutations.sh`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Mutation {
    /// The navigation rule lets the island go to `test_run::OUTSIDE`.
    AllowOutside = 1,
    /// The session takes messages from any origin.
    NoOriginCheck = 2,
    /// Responses go out without the CSP header.
    NoCspHeader = 3,
    /// `sys.init` answers the wrong request id, so the page's hello never resolves.
    WrongInit = 4,
}

impl Mutation {
    pub const ALL: [Mutation; 4] = [
        Mutation::AllowOutside,
        Mutation::NoOriginCheck,
        Mutation::NoCspHeader,
        Mutation::WrongInit,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mutation::AllowOutside => "allow-outside",
            Mutation::NoOriginCheck => "no-origin-check",
            Mutation::NoCspHeader => "no-csp-header",
            Mutation::WrongInit => "wrong-init",
        }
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
