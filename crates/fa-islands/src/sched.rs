//! Island work per frame (plan/03-ui-stack-deep.md §2, UI-1.31): "Creating a web view is
//! synchronous on the main thread. Budget: ≤ 8 ms per creation, at most one creation per frame.
//! Island work that would push a frame over 16 ms moves to the next frame."
//!
//! The manager's commands queue here in order; each frame the host calls [`Scheduler::frame`],
//! which runs commands until the frame has had one creation or its island work reached the
//! budget, and leaves the rest for the next frame. Order is kept (a command for an island never
//! overtakes an earlier one), so a creation waiting for its frame holds back what follows it.

use std::{collections::VecDeque, time::Duration};

use crate::manager::Cmd;

/// Island work allowed in one frame before the rest waits (half a 60 Hz frame: the other half
/// is GPUI's own layout and paint).
pub const FRAME_BUDGET: Duration = Duration::from_millis(8);

pub struct Scheduler {
    queue: VecDeque<Cmd>,
    pub creates_per_frame: usize,
    pub frame_budget: Duration,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self {
            queue: VecDeque::new(),
            creates_per_frame: 1,
            frame_budget: FRAME_BUDGET,
        }
    }
}

/// What one frame ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameRun {
    pub ran: Vec<Cmd>,
    pub used: Duration,
    /// Commands still waiting.
    pub left: usize,
}

impl Scheduler {
    pub fn push(&mut self, cmds: impl IntoIterator<Item = Cmd>) {
        self.queue.extend(cmds);
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    pub fn is_idle(&self) -> bool {
        self.queue.is_empty()
    }

    /// Runs this frame's share. `run` makes the host call and returns how long it took on the
    /// UI thread.
    pub fn frame(&mut self, mut run: impl FnMut(Cmd) -> Duration) -> FrameRun {
        let mut ran = Vec::new();
        let mut used = Duration::ZERO;
        let mut creates = 0;
        while let Some(&cmd) = self.queue.front() {
            if used >= self.frame_budget {
                break;
            }
            if matches!(cmd, Cmd::Create(_)) {
                if creates >= self.creates_per_frame {
                    break;
                }
                // A creation starts a frame's work or waits for the next one: it is the
                // largest single call, so it does not go on top of other work.
                if !ran.is_empty() && creates == 0 && used > Duration::ZERO {
                    break;
                }
                creates += 1;
            }
            self.queue.pop_front();
            used += run(cmd);
            ran.push(cmd);
        }
        FrameRun {
            ran,
            used,
            left: self.queue.len(),
        }
    }
}

/// What the pages said, carried out in the order it came until the frame's island work reached
/// the budget; the rest waits for the next frame. One item runs in every frame, so one longer
/// than the budget still goes (alone). A host that read five pages' messages in one frame
/// answered them all in it: each answer to a chat page that is ready is its whole chat.
pub struct Spread<T> {
    queue: VecDeque<T>,
    pub budget: Duration,
}

impl<T> Default for Spread<T> {
    fn default() -> Self {
        Self {
            queue: VecDeque::new(),
            budget: FRAME_BUDGET,
        }
    }
}

impl<T> Spread<T> {
    pub fn push(&mut self, items: impl IntoIterator<Item = T>) {
        self.queue.extend(items);
    }

    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Runs this frame's share: `run` carries one item out and returns how long it took on the
    /// UI thread. Returns how many ran and the time they took.
    pub fn frame(&mut self, mut run: impl FnMut(T) -> Duration) -> (usize, Duration) {
        let (mut ran, mut used) = (0, Duration::ZERO);
        while used < self.budget {
            let Some(item) = self.queue.pop_front() else {
                break;
            };
            used += run(item);
            ran += 1;
        }
        (ran, used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manager::{IslandId, Visibility};

    fn id(n: u32) -> IslandId {
        IslandId(n)
    }

    #[test]
    fn one_creation_per_frame_and_order_kept() {
        let mut s = Scheduler::default();
        s.push([
            Cmd::Create(id(0)),
            Cmd::Create(id(1)),
            Cmd::Visibility(id(1), Visibility::Live),
            Cmd::Create(id(2)),
        ]);
        let cheap = |_| Duration::from_micros(10);
        assert_eq!(s.frame(cheap).ran, vec![Cmd::Create(id(0))]);
        assert_eq!(
            s.frame(cheap).ran,
            vec![Cmd::Create(id(1)), Cmd::Visibility(id(1), Visibility::Live)]
        );
        let last = s.frame(cheap);
        assert_eq!((last.ran, last.left), (vec![Cmd::Create(id(2))], 0));
        assert!(s.is_idle());
    }

    #[test]
    fn work_past_the_budget_waits_for_the_next_frame() {
        let mut s = Scheduler::default();
        s.push((0..10).map(|n| Cmd::SetVisible(id(n), false)));
        let r = s.frame(|_| Duration::from_millis(3));
        assert_eq!(
            (r.ran.len(), r.used, r.left),
            (3, Duration::from_millis(9), 7)
        );
        // A creation does not go on top of a frame's other work.
        let mut s = Scheduler::default();
        s.push([Cmd::SetVisible(id(0), true), Cmd::Create(id(1))]);
        assert_eq!(s.frame(|_| Duration::from_millis(1)).ran.len(), 1);
        assert_eq!(
            s.frame(|_| Duration::from_millis(1)).ran,
            vec![Cmd::Create(id(1))]
        );
    }

    /// Five chat pages ready in one frame, each answer 7 ms (as on Windows x64): two go in it
    /// (14 ms), two in the next, the last in the third, in the order they came. One answer
    /// longer than the budget goes alone in its frame.
    #[test]
    fn what_the_pages_said_is_spread_over_frames_in_order() {
        let mut m = Spread::default();
        m.push(0..5);
        let mut done = Vec::new();
        let mut frame = |m: &mut Spread<u32>| {
            m.frame(|n| {
                done.push(n);
                Duration::from_millis(7)
            })
        };
        assert_eq!(frame(&mut m), (2, Duration::from_millis(14)));
        assert_eq!(frame(&mut m), (2, Duration::from_millis(14)));
        assert_eq!(frame(&mut m), (1, Duration::from_millis(7)));
        assert_eq!(m.pending(), 0);
        assert_eq!(done, vec![0, 1, 2, 3, 4]);
        m.push([5, 6]);
        assert_eq!(
            m.frame(|_| Duration::from_millis(30)),
            (1, Duration::from_millis(30))
        );
        assert_eq!(m.pending(), 1);
        assert_eq!(m.frame(|_| Duration::ZERO), (1, Duration::ZERO));
    }
}
