//! What the pages said, answered on the UI thread a frame's share at a time
//! ([`fa_islands::sched::Spread`]): how long each answer took is measured here, and the
//! answers that do not fit the frame's budget wait for the next frame, in the order they came.

use std::time::{Duration, Instant};

use fa_islands::sched::Spread;

/// One frame's share: `answer` handles one item. Returns how many were answered and the time
/// they took.
pub fn frame<T>(waiting: &mut Spread<T>, answer: impl FnMut(T)) -> (usize, Duration) {
    frame_by(waiting, Instant::now, answer)
}

/// [`frame`] with the clock given, so a test can make an answer take a set time.
pub fn frame_by<T>(
    waiting: &mut Spread<T>,
    mut now: impl FnMut() -> Instant,
    mut answer: impl FnMut(T),
) -> (usize, Duration) {
    waiting.frame(|item| {
        let began = now();
        answer(item);
        now().saturating_duration_since(began)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answers that each take longer than the budget go one per frame, in order: the time is
    /// the one measured around each answer.
    #[test]
    fn answers_longer_than_the_budget_go_one_per_frame_in_order() {
        use std::cell::Cell;
        // A fake clock: each answer moves it on by 9 ms, more than the 8 ms budget.
        let clock = Cell::new(Instant::now());
        let mut waiting = Spread::default();
        waiting.push(["a", "b", "c"]);
        let mut answered = Vec::new();
        for _ in 0..3 {
            let (n, used) = frame_by(
                &mut waiting,
                || clock.get(),
                |m| {
                    answered.push(m);
                    clock.set(clock.get() + Duration::from_millis(9));
                },
            );
            assert_eq!(n, 1);
            assert_eq!(used, Duration::from_millis(9));
        }
        assert_eq!(answered, ["a", "b", "c"]);
        assert_eq!(waiting.pending(), 0);
        // Quick answers all go in one frame.
        waiting.push(["d", "e", "f"]);
        assert_eq!(frame_by(&mut waiting, || clock.get(), |_| {}).0, 3);
        // The real clock: quick answers too.
        waiting.push(["g", "h"]);
        assert_eq!(frame(&mut waiting, |_| {}).0, 2);
    }
}
