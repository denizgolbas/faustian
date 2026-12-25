//! Deliberate faults for the freeze test's self-check (cargo feature `test-hooks` only).
//!
//! Each fault breaks one promise of the freeze; `ci/faults.sh` runs the test once per fault
//! and requires the check that guards that promise to go red. Without the feature
//! [`active`] is always false and the faults cannot be switched on.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The cached snapshot is not drawn under the island, so hiding the web view shows the
    /// empty slot (a hole) until the popup frame.
    NoUnderlay,
    /// The web view is hidden 120 ms after the popup's frame instead of before it, so the
    /// web view covers the popup meanwhile.
    LateHide,
    /// Thaw shows the web view but gives it no focus back.
    NoRefocus,
    /// Focus is not moved to the popup at freeze, so a key typed during the popup does not
    /// reach it.
    NoOverlayFocus,
    /// The popup cards ignore the limit registry and always allow 24.
    IgnoreLimit,
    /// The cache holds a wrong picture (inverted colours) instead of the page.
    WrongSnapshot,
    /// Linux only: the island's X window keeps its black background, so on thaw the X server
    /// paints it black until WebKit has drawn.
    BlackBackground,
    /// Thaw shows the web view 120 ms before the popup goes, so the web view shows over the
    /// popup meanwhile.
    EarlyShow,
}

pub const ALL: &[Fault] = &[
    Fault::NoUnderlay,
    Fault::LateHide,
    Fault::NoRefocus,
    Fault::NoOverlayFocus,
    Fault::IgnoreLimit,
    Fault::WrongSnapshot,
    Fault::BlackBackground,
    Fault::EarlyShow,
];

impl Fault {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoUnderlay => "no-underlay",
            Self::LateHide => "late-hide",
            Self::NoRefocus => "no-refocus",
            Self::NoOverlayFocus => "no-overlay-focus",
            Self::IgnoreLimit => "ignore-limit",
            Self::WrongSnapshot => "wrong-snapshot",
            Self::BlackBackground => "black-background",
            Self::EarlyShow => "early-show",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        ALL.iter().copied().find(|f| f.name() == name)
    }

    fn bit(self) -> u8 {
        1 << ALL.iter().position(|f| *f == self).unwrap_or(7)
    }
}

#[cfg(feature = "test-hooks")]
static ON: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Switches `fault` on for the rest of the process.
#[cfg(feature = "test-hooks")]
pub fn set(fault: Fault) {
    ON.fetch_or(fault.bit(), std::sync::atomic::Ordering::SeqCst);
}

#[cfg(feature = "test-hooks")]
pub fn active(fault: Fault) -> bool {
    ON.load(std::sync::atomic::Ordering::SeqCst) & fault.bit() != 0
}

#[cfg(not(feature = "test-hooks"))]
pub fn active(fault: Fault) -> bool {
    let _ = fault.bit();
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for f in ALL {
            assert_eq!(Fault::parse(f.name()), Some(*f));
        }
        assert_eq!(Fault::parse("nope"), None);
    }

    #[cfg(not(feature = "test-hooks"))]
    #[test]
    fn a_normal_build_has_no_faults() {
        assert!(ALL.iter().all(|f| !active(*f)));
    }
}
