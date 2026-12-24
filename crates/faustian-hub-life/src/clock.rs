//! Time, injected. The life cycle reads two clocks:
//! - monotonic time ([`Instant`]) for the idle timer, so a wall-clock jump never ends the hub early
//!   (plan/05 §8: timers that matter use monotonic time);
//! - wall-clock milliseconds for `hub.json.started` and the crash journal, which must survive a
//!   restart.
//!
//! Tests use [`FakeClock`]: time moves only when the test calls [`FakeClock::advance`].

use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub trait Clock: Send + Sync {
    /// Monotonic time.
    fn now(&self) -> Instant;
    /// Wall-clock time in milliseconds since the Unix epoch.
    fn wall_ms(&self) -> u64;
}

/// The real clocks.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn wall_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// A clock that only moves when told to. Both readings move together.
#[derive(Debug)]
pub struct FakeClock {
    base: Instant,
    wall_base_ms: u64,
    offset: Mutex<Duration>,
}

impl FakeClock {
    /// Starts at `wall_ms` on the wall clock. The monotonic base is an arbitrary `Instant`; only
    /// differences between readings matter.
    pub fn new(wall_ms: u64) -> Self {
        Self {
            base: Instant::now(),
            wall_base_ms: wall_ms,
            offset: Mutex::new(Duration::ZERO),
        }
    }

    pub fn advance(&self, by: Duration) {
        *self.offset.lock().unwrap_or_else(|e| e.into_inner()) += by;
    }

    /// Time since the clock was made.
    pub fn elapsed(&self) -> Duration {
        *self.offset.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.base + self.elapsed()
    }

    fn wall_ms(&self) -> u64 {
        self.wall_base_ms + self.elapsed().as_millis() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_clock_moves_only_when_told() {
        let c = FakeClock::new(1_000);
        let t0 = c.now();
        assert_eq!(c.now(), t0);
        assert_eq!(c.wall_ms(), 1_000);
        c.advance(Duration::from_millis(1_500));
        assert_eq!(c.now() - t0, Duration::from_millis(1_500));
        assert_eq!(c.wall_ms(), 2_500);
    }
}
