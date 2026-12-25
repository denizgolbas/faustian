//! The freeze service as a state machine (plan/03-ui-stack-deep.md §4.7), without any engine.
//!
//! The host feeds it what happened (an island painted, a key went to it, a snapshot came
//! back, a popup wants a rectangle) and runs the [`Cmd`]s it returns. Kept free of GPUI and
//! web views so every rule is tested on every OS.
//!
//! Rules (plan §4.7, with what this spike changed marked):
//! 1. Each island keeps a cached snapshot, refreshed ≤ 250 ms after the page says it painted,
//!    at most 2 per second, never while the user types into it.
//! 2. **Changed in this spike:** the cached snapshot is drawn *under* the live web view all the
//!    time, not only while frozen. Hiding the web view then shows the snapshot at once, with no
//!    frame in between, so `freeze` hides first and the popup is drawn in the very next GPUI
//!    frame. The plan's order (draw the snapshot and the popup, then hide) left the web view
//!    over the popup until the hide landed; see the report.
//! 3. A frozen island gets no input. If it held focus, focus goes to the overlay and comes back
//!    on thaw.
//! 4. Freezes nest: an island under two popups thaws when the last one closes.
//! 5. A snapshot older than 2 s at freeze time is refreshed while frozen.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use serde::Serialize;

pub type IslandId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// What the host must do, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    /// Hide the web view; the snapshot under it shows. Done before the popup's frame.
    Hide(IslandId),
    Show(IslandId),
    /// Give the island keyboard focus back and tell the page to restore its own focus.
    FocusIsland(IslandId),
    /// Keyboard focus to the overlay (popup) that froze the island.
    FocusOverlay,
    /// Take a snapshot of the island into the cache.
    Snapshot(IslandId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Native,
    Island(IslandId),
    Overlay,
}

#[derive(Debug, Clone, Copy)]
pub struct Policy {
    /// Most time from a paint report to the snapshot that follows it.
    pub after_paint: Duration,
    /// Least time between two snapshots of one island (2 per second).
    pub min_interval: Duration,
    /// No snapshot until the user has stopped typing into the island this long.
    pub typing_quiet: Duration,
    /// A cache older than this at freeze time is refreshed while frozen.
    pub stale_after: Duration,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            after_paint: Duration::from_millis(250),
            min_interval: Duration::from_millis(500),
            typing_quiet: Duration::from_millis(500),
            stale_after: Duration::from_secs(2),
        }
    }
}

#[derive(Debug, Clone)]
struct Island {
    id: IslandId,
    rect: Rect,
    /// How many open guards cover it.
    frozen: u32,
    had_focus: bool,
    /// When the snapshot now in the cache was requested.
    cache_at: Option<Instant>,
    /// The page's last paint report.
    painted_at: Option<Instant>,
    last_key: Option<Instant>,
    snap_started: Option<Instant>,
    last_snap: Option<Instant>,
}

/// A freeze held open by an overlay; give it back to [`FreezeService::thaw`].
#[derive(Debug, PartialEq, Eq, Hash)]
#[must_use = "an island stays frozen until its guard is thawed"]
pub struct Guard(u64);

#[derive(Debug)]
pub struct FreezeService {
    pub policy: Policy,
    islands: Vec<Island>,
    guards: HashMap<u64, Vec<IslandId>>,
    next_guard: u64,
    focus: Focus,
}

impl Default for FreezeService {
    fn default() -> Self {
        Self::new(Policy::default())
    }
}

impl FreezeService {
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            islands: Vec::new(),
            guards: HashMap::new(),
            next_guard: 1,
            focus: Focus::Native,
        }
    }

    pub fn add_island(&mut self, id: IslandId, rect: Rect) {
        self.islands.retain(|i| i.id != id);
        self.islands.push(Island {
            id,
            rect,
            frozen: 0,
            had_focus: false,
            cache_at: None,
            painted_at: None,
            last_key: None,
            snap_started: None,
            last_snap: None,
        });
    }

    pub fn set_rect(&mut self, id: IslandId, rect: Rect) {
        if let Some(i) = self.island_mut(id) {
            i.rect = rect;
        }
    }

    /// Where keyboard focus is now, as the host saw it.
    pub fn set_focus(&mut self, focus: Focus) {
        self.focus = focus;
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    pub fn is_frozen(&self, id: IslandId) -> bool {
        self.island(id).is_some_and(|i| i.frozen > 0)
    }

    /// Age of the cached snapshot, if there is one.
    pub fn cache_age(&self, id: IslandId, now: Instant) -> Option<Duration> {
        self.island(id)?
            .cache_at
            .map(|t| now.saturating_duration_since(t))
    }

    /// An overlay will be drawn over `rect`: freezes every island it touches.
    pub fn freeze(&mut self, rect: Rect, now: Instant) -> (Guard, Vec<Cmd>) {
        let mut cmds = Vec::new();
        let mut ids = Vec::new();
        let mut focus_to_overlay = false;
        let (focus, stale_after) = (self.focus, self.policy.stale_after);
        for i in self.islands.iter_mut().filter(|i| i.rect.intersects(&rect)) {
            ids.push(i.id);
            i.frozen += 1;
            if i.frozen > 1 {
                continue;
            }
            cmds.push(Cmd::Hide(i.id));
            i.had_focus = focus == Focus::Island(i.id);
            focus_to_overlay |= i.had_focus;
            let stale = i
                .cache_at
                .is_none_or(|t| now.saturating_duration_since(t) > stale_after);
            if stale && i.snap_started.is_none() {
                i.snap_started = Some(now);
                cmds.push(Cmd::Snapshot(i.id));
            }
        }
        if focus_to_overlay {
            self.focus = Focus::Overlay;
            cmds.insert(
                cmds.iter().filter(|c| matches!(c, Cmd::Hide(_))).count(),
                Cmd::FocusOverlay,
            );
        }
        let guard = self.next_guard;
        self.next_guard += 1;
        self.guards.insert(guard, ids);
        (Guard(guard), cmds)
    }

    /// The overlay closed: shows every island it alone was freezing and gives focus back.
    pub fn thaw(&mut self, guard: Guard) -> Vec<Cmd> {
        let mut cmds = Vec::new();
        let Some(ids) = self.guards.remove(&guard.0) else {
            return cmds;
        };
        for id in ids {
            let Some(i) = self.island_mut(id) else {
                continue;
            };
            i.frozen = i.frozen.saturating_sub(1);
            if i.frozen > 0 {
                continue;
            }
            cmds.push(Cmd::Show(id));
            if std::mem::take(&mut i.had_focus) {
                cmds.push(Cmd::FocusIsland(id));
                self.focus = Focus::Island(id);
            }
        }
        cmds
    }

    /// The page says it painted something new (`sys.painted`, debounced by the page).
    pub fn painted(&mut self, id: IslandId, now: Instant) {
        if let Some(i) = self.island_mut(id) {
            i.painted_at = Some(now);
        }
    }

    /// A key went to the island.
    pub fn key(&mut self, id: IslandId, now: Instant) {
        if let Some(i) = self.island_mut(id) {
            i.last_key = Some(now);
        }
    }

    /// Snapshots that are due now. Call it on a timer (every frame or every 50 ms).
    pub fn poll(&mut self, now: Instant) -> Vec<Cmd> {
        let p = self.policy;
        let mut cmds = Vec::new();
        for i in &mut self.islands {
            if i.frozen > 0 || i.snap_started.is_some() {
                continue;
            }
            let Some(painted) = i.painted_at else {
                continue;
            };
            if i.cache_at.is_some_and(|c| c >= painted) {
                continue;
            }
            let rate_ok = i.last_snap.is_none_or(|t| now >= t + p.min_interval);
            let quiet = i.last_key.is_none_or(|t| now >= t + p.typing_quiet);
            if rate_ok && quiet {
                i.snap_started = Some(now);
                i.last_snap = Some(now);
                cmds.push(Cmd::Snapshot(i.id));
            }
        }
        cmds
    }

    /// A snapshot asked for by [`Cmd::Snapshot`] came back (or failed).
    pub fn snapshot_done(&mut self, id: IslandId, ok: bool) {
        if let Some(i) = self.island_mut(id)
            && let Some(started) = i.snap_started.take()
            && ok
        {
            i.cache_at = Some(started);
        }
    }

    /// A snapshot the host took on its own (for example the first one), counted like one the
    /// service asked for.
    pub fn snapshot_taken(&mut self, id: IslandId, started: Instant) {
        if let Some(i) = self.island_mut(id) {
            i.cache_at = Some(started);
            i.last_snap = Some(started);
        }
    }

    fn island(&self, id: IslandId) -> Option<&Island> {
        self.islands.iter().find(|i| i.id == id)
    }

    fn island_mut(&mut self, id: IslandId) -> Option<&mut Island> {
        self.islands.iter_mut().find(|i| i.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: IslandId = 1;
    const B: IslandId = 2;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn two_islands() -> FreezeService {
        let mut f = FreezeService::default();
        f.add_island(A, r(0., 40., 450., 560.));
        f.add_island(B, r(450., 40., 450., 560.));
        f
    }

    #[test]
    fn freeze_hides_only_islands_under_the_popup_and_hides_before_anything_else() {
        let t = Instant::now();
        let mut f = two_islands();
        f.snapshot_taken(A, t);
        f.snapshot_taken(B, t);
        let (g, cmds) = f.freeze(r(100., 100., 200., 100.), t + ms(10));
        assert_eq!(cmds, vec![Cmd::Hide(A)]);
        assert!(f.is_frozen(A) && !f.is_frozen(B));
        assert_eq!(f.thaw(g), vec![Cmd::Show(A)]);
        assert!(!f.is_frozen(A));
    }

    #[test]
    fn focus_goes_to_the_overlay_and_comes_back() {
        let t = Instant::now();
        let mut f = two_islands();
        f.snapshot_taken(A, t);
        f.set_focus(Focus::Island(A));
        let (g, cmds) = f.freeze(r(0., 0., 900., 600.), t);
        // Both hidden first, then focus moves; B had no cache, so it gets a snapshot.
        assert_eq!(
            cmds,
            vec![
                Cmd::Hide(A),
                Cmd::Hide(B),
                Cmd::FocusOverlay,
                Cmd::Snapshot(B)
            ]
        );
        assert_eq!(f.focus(), Focus::Overlay);
        let thaw = f.thaw(g);
        assert_eq!(thaw, vec![Cmd::Show(A), Cmd::FocusIsland(A), Cmd::Show(B)]);
        assert_eq!(f.focus(), Focus::Island(A));
    }

    #[test]
    fn native_focus_stays_where_it_is() {
        let t = Instant::now();
        let mut f = two_islands();
        f.snapshot_taken(A, t);
        let (g, cmds) = f.freeze(r(0., 0., 100., 100.), t);
        assert_eq!(cmds, vec![Cmd::Hide(A)]);
        assert_eq!(f.focus(), Focus::Native);
        assert_eq!(f.thaw(g), vec![Cmd::Show(A)]);
    }

    #[test]
    fn freezes_nest() {
        let t = Instant::now();
        let mut f = two_islands();
        f.snapshot_taken(A, t);
        f.set_focus(Focus::Island(A));
        let (g1, c1) = f.freeze(r(0., 0., 100., 100.), t);
        let (g2, c2) = f.freeze(r(10., 50., 100., 100.), t);
        assert_eq!(c1, vec![Cmd::Hide(A), Cmd::FocusOverlay]);
        assert!(c2.is_empty(), "already frozen: {c2:?}");
        assert!(f.thaw(g1).is_empty(), "still under the second popup");
        assert!(f.is_frozen(A));
        assert_eq!(f.thaw(g2), vec![Cmd::Show(A), Cmd::FocusIsland(A)]);
        assert!(f.thaw(Guard(999)).is_empty());
    }

    #[test]
    fn stale_cache_is_refreshed_while_frozen() {
        let t = Instant::now();
        let mut f = two_islands();
        f.snapshot_taken(A, t);
        let (g, cmds) = f.freeze(r(0., 0., 10., 100.), t + ms(2001));
        assert_eq!(cmds, vec![Cmd::Hide(A), Cmd::Snapshot(A)]);
        f.snapshot_done(A, true);
        assert_eq!(f.cache_age(A, t + ms(2001)), Some(Duration::ZERO));
        let _ = f.thaw(g);
        let (_g, cmds) = f.freeze(r(0., 0., 10., 100.), t + ms(3000));
        assert_eq!(cmds, vec![Cmd::Hide(A)], "fresh enough now");
    }

    #[test]
    fn refresh_after_paint_at_most_twice_a_second() {
        let t = Instant::now();
        let mut f = two_islands();
        assert!(f.poll(t).is_empty(), "nothing painted yet");
        f.painted(A, t);
        assert_eq!(f.poll(t), vec![Cmd::Snapshot(A)]);
        assert!(f.poll(t + ms(1)).is_empty(), "one at a time");
        f.snapshot_done(A, true);
        assert!(
            f.poll(t + ms(2)).is_empty(),
            "cache is newer than the paint"
        );
        f.painted(A, t + ms(100));
        assert!(
            f.poll(t + ms(100)).is_empty(),
            "rate: 500 ms since the last"
        );
        assert!(f.poll(t + ms(499)).is_empty());
        assert_eq!(f.poll(t + ms(500)), vec![Cmd::Snapshot(A)]);
    }

    #[test]
    fn no_snapshot_while_typing() {
        let t = Instant::now();
        let mut f = two_islands();
        f.painted(A, t);
        f.key(A, t);
        assert!(f.poll(t + ms(100)).is_empty());
        f.key(A, t + ms(300));
        assert!(f.poll(t + ms(700)).is_empty(), "typed 400 ms ago");
        assert_eq!(f.poll(t + ms(800)), vec![Cmd::Snapshot(A)]);
    }

    #[test]
    fn a_failed_snapshot_keeps_the_old_cache_and_tries_again() {
        let t = Instant::now();
        let mut f = two_islands();
        f.snapshot_taken(A, t);
        f.painted(A, t + ms(600));
        assert_eq!(f.poll(t + ms(600)), vec![Cmd::Snapshot(A)]);
        f.snapshot_done(A, false);
        assert_eq!(f.cache_age(A, t + ms(600)), Some(ms(600)));
        assert_eq!(f.poll(t + ms(1100)), vec![Cmd::Snapshot(A)]);
    }

    #[test]
    fn no_refresh_while_frozen_except_the_stale_one() {
        let t = Instant::now();
        let mut f = two_islands();
        f.snapshot_taken(A, t);
        let (_g, _) = f.freeze(r(0., 0., 10., 100.), t + ms(10));
        f.painted(A, t + ms(20));
        assert!(f.poll(t + ms(900)).is_empty());
    }
}
