//! The CPU time of the thread that handles the pages' messages, for the watchdog's
//! [`fa_islands::watchdog::Watchdog::end_cpu`]: a call that was mostly off the CPU was stopped
//! by the machine, not busy with island work.
//!
//! Windows counts a thread's CPU time in cycles (`QueryThreadCycleTime`), not in seconds; the
//! time it counts in seconds (`GetThreadTimes`) moves in clock ticks of about 15.6 ms, too
//! coarse for a 16 ms limit. So the clock is set once at the start: the thread spins for a
//! few milliseconds and the cycles it counted are set against the wall-clock time. A spin the
//! machine interrupted counts fewer cycles, so the fastest of a few spins is taken.

use std::time::Duration;

/// Turns a thread's cycle count into time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThreadClock {
    cycles_per_sec: f64,
}

impl ThreadClock {
    /// The clock from spins: (cycles the thread counted, wall-clock time of the spin). The
    /// fastest spin counts; none, or none that counted, gives no clock.
    pub fn from_spins(spins: &[(u64, Duration)]) -> Option<Self> {
        let best = spins
            .iter()
            .filter(|(cycles, wall)| *cycles > 0 && !wall.is_zero())
            .map(|(cycles, wall)| *cycles as f64 / wall.as_secs_f64())
            .fold(0.0, f64::max);
        (best > 0.0).then_some(Self {
            cycles_per_sec: best,
        })
    }

    /// The time `cycles` of the thread's take.
    pub fn time(&self, cycles: u64) -> Duration {
        Duration::from_secs_f64(cycles as f64 / self.cycles_per_sec)
    }
}

#[cfg(windows)]
mod win {
    use std::time::{Duration, Instant};

    use windows_sys::Win32::System::{
        Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime,
    };

    use super::ThreadClock;

    /// The cycles the calling thread has run, or `None` if Windows does not say.
    pub fn cycles() -> Option<u64> {
        let mut cycles = 0u64;
        // SAFETY: the pseudo handle of the calling thread, and a u64 to write to.
        let ok = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) };
        (ok != 0).then_some(cycles)
    }

    impl ThreadClock {
        /// Sets the clock on the calling thread: three spins of 5 ms.
        pub fn calibrate() -> Option<Self> {
            let mut spins = Vec::new();
            for _ in 0..3 {
                let (from, began) = (cycles()?, Instant::now());
                while began.elapsed() < Duration::from_millis(5) {
                    std::hint::spin_loop();
                }
                spins.push((cycles()?.saturating_sub(from), began.elapsed()));
            }
            Self::from_spins(&spins)
        }

        /// The calling thread's CPU time so far.
        pub fn now(&self) -> Option<Duration> {
            cycles().map(|c| self.time(c))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fastest spin sets the clock: one the machine stopped half the time counted half
    /// the cycles. Spins that counted nothing give no clock.
    #[test]
    fn the_fastest_spin_sets_the_clock() {
        let ms = Duration::from_millis;
        let clock = ThreadClock::from_spins(&[
            (15_000_000, ms(5)),
            (30_000_000, ms(10)),
            (15_000_000, ms(10)),
        ])
        .unwrap();
        // 3 GHz: 21 million cycles are 7 ms.
        assert_eq!(clock.time(21_000_000), ms(7));
        assert_eq!(ThreadClock::from_spins(&[]), None);
        assert_eq!(
            ThreadClock::from_spins(&[(0, ms(5)), (9, Duration::ZERO)]),
            None
        );
    }
}
