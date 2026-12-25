//! The island manager: which island is live, warm or frozen (plan/03-ui-stack-deep.md §4.8).
//!
//! ```text
//!            show                     hidden                     hidden > 120 s, more than 2
//!  (none) ─────────► LIVE ──────────────────────► WARM ───────── warm, or over budget ──► FROZEN
//!                     ▲  shown, full speed        hidden, kept;                           no web view;
//!                     │                           WebView2 memory level Low               the pane shows the
//!                     └─────────── show (instant) ┘                                       snapshot; show re-creates
//! ```
//!
//! Rules, in the order [`IslandManager`] applies them after every event:
//!
//! 1. **Live cap** (`ui.liveIslands`): at most that many chat islands are live. Shown chat
//!    islands beyond it are frozen while shown, the least recently shown first, and their pane
//!    shows the snapshot with a "paused to save memory" note. The focused island is never one
//!    of them. Shell and viewer islands do not count against the cap (one shell per window;
//!    viewers have their own cap, plan/03 §4.1).
//! 2. **OS memory pressure**: one island per memory sample is frozen while the pressure lasts:
//!    warm ones first, then shown ones, the least recently shown first, never the focused one.
//!    The shown ones come back when the pressure ends.
//! 3. **Hidden → warm.** A live island that is hidden becomes warm at once: the page is told
//!    (`sys.visibility {warm}`), the web view is hidden, and on WebView2 its memory level goes
//!    to Low. S3 measured that this gives back as much physical memory as destroying it and
//!    comes back in ~30 ms (`spikes/psd1cs/RAPOR.md` §5, §6).
//! 4. **Warm cap**: at most 2 warm islands; the one hidden longest is frozen first.
//! 5. **Warm timeout**: warm for 120 s → frozen.
//! 6. **Budget** (`ui.islandMemoryBudget`): when the engine's measured memory, plus an
//!    estimate for each island about to be created, is over the budget, the warm island
//!    hidden longest is frozen, one per memory sample (the next sample shows what that gave
//!    back). Shown islands are never frozen for the budget. When no warm island is left and
//!    the budget still does not hold, [`Status::over_budget`] says so: the shown live islands
//!    alone are over it. S3: on WebView2 five shown chat islands are already ~390 MB; on
//!    WebKitGTK with one shared web process destroying a web view gives nothing back.
//!
//! **Freezing** waits for the page: `sys.visibility {freezing}` goes first and the web view
//! is destroyed when the host says the page saved ([`IslandManager::saved`], on its
//! `sys.stateSave`) or after [`FREEZE_GRACE`], so a half-typed message is not lost. Shown again
//! before that, the same web view comes back instead of a new one.
//!
//! **Use** is being shown or taking focus: the live cap and pressure keep the islands used
//! most recently, so a paused chat that was clicked stays live after focus moves on.
//!
//! The manager is pure: events and the time in, [`Cmd`]s out ([`IslandManager::take_cmds`]).
//! A host runs the commands through [`crate::sched`], which spreads them over frames.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use serde::Serialize;

use crate::limits::{FREEZE_GRACE, Limits, WARM_FOR, WARM_MAX};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct IslandId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Chat,
    Shell,
    Viewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Live,
    Warm,
    Frozen,
}

/// `sys.visibility {state}` (schema/island-bridge.json).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Live,
    Warm,
    Freezing,
}

impl Visibility {
    pub fn word(self) -> &'static str {
        match self {
            Visibility::Live => "live",
            Visibility::Warm => "warm",
            Visibility::Freezing => "freezing",
        }
    }
}

/// What the host must do. Run in order; [`crate::sched`] decides how many per frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Cmd {
    /// Create the web view in its pane, shown. Its `sys.init` says `visibility: live`.
    Create(IslandId),
    SetVisible(IslandId, bool),
    /// WebView2's `MemoryUsageTargetLevel` (Low while warm); nothing on other engines.
    SetMemoryLow(IslandId, bool),
    /// Post `sys.visibility`.
    Visibility(IslandId, Visibility),
    /// Refresh the pane's snapshot (the freeze cache, 8vqsp0) before the web view goes.
    Snapshot(IslandId),
    Destroy(IslandId),
    /// Draw the cached snapshot in the pane; `paused`: with the "paused to save memory" note.
    ShowSnapshot(IslandId, bool),
    HideSnapshot(IslandId),
}

impl Cmd {
    pub fn id(&self) -> IslandId {
        match *self {
            Cmd::Create(id)
            | Cmd::SetVisible(id, _)
            | Cmd::SetMemoryLow(id, _)
            | Cmd::Visibility(id, _)
            | Cmd::Snapshot(id)
            | Cmd::Destroy(id)
            | Cmd::ShowSnapshot(id, _)
            | Cmd::HideSnapshot(id) => id,
        }
    }
}

/// Why an island changed state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Shown,
    Hidden,
    LiveCap,
    Pressure,
    WarmCap,
    WarmTimeout,
    Budget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Transition {
    pub id: IslandId,
    pub from: Option<State>,
    pub to: State,
    pub why: Why,
}

#[derive(Debug, Clone)]
struct Island {
    kind: Kind,
    state: State,
    visible: bool,
    /// When it was last shown or focused (the live cap and pressure keep the most recently
    /// used).
    shown_at: Instant,
    hidden_at: Option<Instant>,
    /// Frozen while shown; the pane shows the snapshot with the "paused" note.
    paused: bool,
    /// The last memory measured for this island alone, if the engine allows that.
    kb: Option<u64>,
    /// Frozen, told `sys.visibility {freezing}`, and its web view not destroyed yet: since then.
    freezing: Option<Instant>,
}

/// Why the budget does not hold although the manager did what it may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OverBudget {
    pub engine_kb: u64,
    pub budget_kb: u64,
    /// Shown live islands: the manager does not freeze these for the budget.
    pub shown_live: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    pub live: usize,
    pub live_chats: usize,
    pub warm: usize,
    pub frozen: usize,
    /// Frozen while shown (live cap or pressure).
    pub paused: usize,
    pub live_cap: usize,
    pub budget_kb: u64,
    pub engine_kb: Option<u64>,
    pub over_budget: Option<OverBudget>,
}

pub struct IslandManager {
    islands: BTreeMap<IslandId, Island>,
    focus: Option<IslandId>,
    limits: Limits,
    pressure: bool,
    /// Shown islands frozen by the pressure; they stay so until it ends.
    pressed: std::collections::BTreeSet<IslandId>,
    /// The last measurement of all the engine's processes, and its number.
    engine_kb: Option<u64>,
    samples: u64,
    /// A budget freeze waits for a sample newer than this.
    froze_at_sample: Option<u64>,
    /// Memory assumed for an island not yet measured.
    estimate_kb: u64,
    over: Option<OverBudget>,
    cmds: Vec<Cmd>,
    log: Vec<Transition>,
    /// The time of the event being settled.
    now: Option<Instant>,
}

impl IslandManager {
    /// `estimate_kb`: what one more island is assumed to cost before it is measured (S3: ~60 MB
    /// on WebView2, ~20 MB on WebKitGTK with a shared process, ~28 MB on WKWebView per plan/03).
    pub fn new(limits: Limits, estimate_kb: u64) -> Self {
        Self {
            islands: BTreeMap::new(),
            focus: None,
            limits,
            pressure: false,
            pressed: Default::default(),
            engine_kb: None,
            samples: 0,
            froze_at_sample: None,
            estimate_kb,
            over: None,
            cmds: Vec::new(),
            log: Vec::new(),
            now: None,
        }
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// A new pane's island. Shown: it is created live (if the caps allow). Hidden: it waits,
    /// frozen, with no web view, until shown.
    pub fn open(&mut self, id: IslandId, kind: Kind, visible: bool, now: Instant) {
        assert!(
            !self.islands.contains_key(&id),
            "island {id:?} opened twice"
        );
        self.islands.insert(
            id,
            Island {
                kind,
                state: State::Frozen,
                visible,
                shown_at: now,
                hidden_at: (!visible).then_some(now),
                paused: false,
                kb: None,
                freezing: None,
            },
        );
        self.log.push(Transition {
            id,
            from: None,
            to: State::Frozen,
            why: if visible { Why::Shown } else { Why::Hidden },
        });
        if visible {
            self.cmds.push(Cmd::ShowSnapshot(id, false));
        }
        self.settle(now);
    }

    pub fn show(&mut self, id: IslandId, now: Instant) {
        if let Some(i) = self.islands.get_mut(&id)
            && !i.visible
        {
            i.visible = true;
            i.shown_at = now;
            i.hidden_at = None;
            if i.state == State::Frozen {
                self.cmds.push(Cmd::ShowSnapshot(id, false));
            }
        }
        self.settle(now);
    }

    pub fn hide(&mut self, id: IslandId, now: Instant) {
        if let Some(i) = self.islands.get_mut(&id)
            && i.visible
        {
            i.visible = false;
            i.hidden_at = Some(now);
            i.paused = false;
            if i.state == State::Frozen {
                self.cmds.push(Cmd::HideSnapshot(id));
            }
        }
        if self.focus == Some(id) {
            self.focus = None;
        }
        self.settle(now);
    }

    /// The island that holds keyboard focus (never frozen), or none. Focus is use: the island
    /// counts as the most recently used from now on.
    pub fn focus(&mut self, id: Option<IslandId>, now: Instant) {
        self.focus = id.filter(|id| self.islands.get(id).is_some_and(|i| i.visible));
        if let Some(i) = self.focus.and_then(|id| self.islands.get_mut(&id)) {
            i.shown_at = now;
        }
        self.settle(now);
    }

    /// The page of a freezing island saved what must survive (its `sys.stateSave` came): its
    /// web view can go now.
    pub fn saved(&mut self, id: IslandId, now: Instant) {
        if let Some(i) = self.islands.get_mut(&id)
            && i.freezing.take().is_some()
        {
            self.cmds.push(Cmd::Destroy(id));
        }
        self.settle(now);
    }

    pub fn close(&mut self, id: IslandId, now: Instant) {
        if let Some(i) = self.islands.remove(&id) {
            if i.state != State::Frozen || i.freezing.is_some() {
                self.cmds.push(Cmd::Destroy(id));
            } else if i.visible {
                self.cmds.push(Cmd::HideSnapshot(id));
            }
        }
        if self.focus == Some(id) {
            self.focus = None;
        }
        self.settle(now);
    }

    /// New limits from the registry; applied at once (plan/18: no restart).
    pub fn set_limits(&mut self, limits: Limits, now: Instant) {
        self.limits = limits;
        self.settle(now);
    }

    /// OS memory pressure on or off (macOS dispatch source, Windows memory resource
    /// notification, Linux PSI).
    pub fn pressure(&mut self, on: bool, now: Instant) {
        self.pressure = on;
        self.settle(now);
    }

    /// A measurement of all the engine's processes (every 10 s on the background executor,
    /// plan/03 §4.8), and of single islands where the engine attributes a process to one.
    pub fn memory(&mut self, engine_kb: u64, per_island: &[(IslandId, u64)], now: Instant) {
        self.engine_kb = Some(engine_kb);
        self.samples += 1;
        for (id, kb) in per_island {
            if let Some(i) = self.islands.get_mut(id) {
                i.kb = Some(*kb);
            }
        }
        self.settle(now);
    }

    /// Time passes (warm timeout).
    pub fn tick(&mut self, now: Instant) {
        self.settle(now);
    }

    pub fn take_cmds(&mut self) -> Vec<Cmd> {
        std::mem::take(&mut self.cmds)
    }

    /// Every state change so far.
    pub fn transitions(&self) -> &[Transition] {
        &self.log
    }

    pub fn state(&self, id: IslandId) -> Option<State> {
        self.islands.get(&id).map(|i| i.state)
    }

    pub fn ids(&self) -> impl Iterator<Item = IslandId> + '_ {
        self.islands.keys().copied()
    }

    pub fn status(&self) -> Status {
        let count = |f: &dyn Fn(&Island) -> bool| self.islands.values().filter(|i| f(i)).count();
        Status {
            live: count(&|i| i.state == State::Live),
            live_chats: count(&|i| i.state == State::Live && i.kind == Kind::Chat),
            warm: count(&|i| i.state == State::Warm),
            frozen: count(&|i| i.state == State::Frozen),
            paused: count(&|i| i.paused),
            live_cap: self.limits.live,
            budget_kb: self.limits.budget_kb,
            engine_kb: self.engine_kb,
            over_budget: self.over,
        }
    }

    /// The rules the manager promises, checked: the E2E harness and the tests call it after
    /// every step. A budget freeze waiting for its memory sample is not a breach.
    pub fn check(&self) -> Result<(), String> {
        let s = self.status();
        let mut bad = Vec::new();
        if s.live_chats > s.live_cap {
            bad.push(format!(
                "{} live chat islands, cap {}",
                s.live_chats, s.live_cap
            ));
        }
        if s.warm > WARM_MAX {
            bad.push(format!("{} warm islands, at most {WARM_MAX}", s.warm));
        }
        for (id, i) in &self.islands {
            match i.state {
                State::Live if !i.visible => bad.push(format!("{id:?} live but hidden")),
                State::Warm if i.visible => bad.push(format!("{id:?} warm but shown")),
                State::Frozen if self.focus == Some(*id) => {
                    bad.push(format!("{id:?} frozen but focused"))
                }
                _ => {}
            }
        }
        if let Some(kb) = self.engine_kb
            && kb > s.budget_kb
            && !self.waiting_for_sample()
        {
            if s.warm > 0 {
                bad.push(format!(
                    "over budget ({} > {} MB) with {} warm island(s) left",
                    kb / 1024,
                    s.budget_kb / 1024,
                    s.warm
                ));
            }
            if s.over_budget.is_none() {
                bad.push("over budget and not reported".into());
            }
        }
        if bad.is_empty() {
            Ok(())
        } else {
            Err(bad.join("; "))
        }
    }

    fn waiting_for_sample(&self) -> bool {
        self.froze_at_sample == Some(self.samples)
    }

    // ---- the rules ----

    fn settle(&mut self, now: Instant) {
        self.now = Some(now);
        // Freezing islands whose page did not say it saved in time.
        let late: Vec<IslandId> = self
            .islands
            .iter()
            .filter(|(_, i)| {
                i.freezing
                    .is_some_and(|t| now.saturating_duration_since(t) >= FREEZE_GRACE)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in late {
            self.islands.get_mut(&id).expect("known island").freezing = None;
            self.cmds.push(Cmd::Destroy(id));
        }
        if !self.pressure {
            self.pressed.clear();
        }
        self.pressed
            .retain(|id| self.islands.get(id).is_some_and(|i| i.visible));
        // 1 and 2: which shown islands are live.
        let mut shown: Vec<(IslandId, Kind, Instant)> = self
            .islands
            .iter()
            .filter(|(_, i)| i.visible)
            .map(|(id, i)| (*id, i.kind, i.shown_at))
            .collect();
        // Focused first, then the most recently shown.
        let focus = self.focus;
        shown.sort_by(|a, b| {
            (Some(b.0) == focus)
                .cmp(&(Some(a.0) == focus))
                .then(b.2.cmp(&a.2))
                .then(a.0.cmp(&b.0))
        });
        let mut chats = 0;
        let mut want_live = Vec::new();
        let mut pause = Vec::new();
        for (id, kind, _) in &shown {
            let focused = Some(*id) == focus;
            let over_cap = *kind == Kind::Chat && {
                chats += 1;
                chats > self.limits.live
            };
            if over_cap && !focused {
                pause.push((*id, Why::LiveCap));
            } else if self.pressed.contains(id) && !focused {
                pause.push((*id, Why::Pressure));
            } else {
                want_live.push(*id);
            }
        }
        for (id, why) in pause {
            self.pause(id, why);
        }
        // 6 (before creating): room for the islands about to be created.
        let creating = want_live
            .iter()
            .filter(|id| self.islands[*id].state == State::Frozen)
            .count() as u64;
        self.budget(creating * self.estimate_kb);
        for id in want_live {
            self.make_live(id);
        }
        // 3: hidden live islands become warm.
        let hidden_live: Vec<IslandId> = self
            .islands
            .iter()
            .filter(|(_, i)| !i.visible && i.state == State::Live)
            .map(|(id, _)| *id)
            .collect();
        for id in hidden_live {
            self.cmds.push(Cmd::Visibility(id, Visibility::Warm));
            self.cmds.push(Cmd::SetVisible(id, false));
            self.cmds.push(Cmd::SetMemoryLow(id, true));
            self.set(id, State::Warm, Why::Hidden);
        }
        // 5: warm too long.
        let stale: Vec<IslandId> = self
            .islands
            .iter()
            .filter(|(_, i)| {
                i.state == State::Warm
                    && i.hidden_at
                        .is_some_and(|h| now.saturating_duration_since(h) >= WARM_FOR)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            self.freeze(id, Why::WarmTimeout);
        }
        // 4: too many warm.
        while let Some(id) = self.oldest_warm()
            && self.status().warm > WARM_MAX
        {
            self.freeze(id, Why::WarmCap);
        }
        // 2: one more island for the OS pressure.
        self.pressure_step();
        // 6: the budget as measured.
        self.budget(0);
    }

    fn pressure_step(&mut self) {
        if !self.pressure || self.waiting_for_sample() {
            return;
        }
        if let Some(id) = self.oldest_warm() {
            self.freeze(id, Why::Pressure);
            self.froze_at_sample = Some(self.samples);
            return;
        }
        let oldest_shown = self
            .islands
            .iter()
            .filter(|(id, i)| i.visible && i.state == State::Live && Some(**id) != self.focus)
            .min_by_key(|(id, i)| (i.shown_at, **id))
            .map(|(id, _)| *id);
        if let Some(id) = oldest_shown {
            self.pressed.insert(id);
            self.pause(id, Why::Pressure);
            self.froze_at_sample = Some(self.samples);
        }
    }

    /// Frozen while shown: the snapshot with the "paused to save memory" note.
    fn pause(&mut self, id: IslandId, why: Why) {
        self.freeze(id, why);
        let i = self.islands.get_mut(&id).expect("known island");
        if i.state == State::Frozen && !i.paused {
            i.paused = true;
            self.cmds.push(Cmd::ShowSnapshot(id, true));
        }
    }

    /// Freezes the warm island hidden longest while the budget does not hold, one per memory
    /// sample; records the breach when nothing is left to freeze.
    fn budget(&mut self, coming_kb: u64) {
        let Some(kb) = self.engine_kb.or((coming_kb > 0).then_some(0)) else {
            self.over = None;
            return;
        };
        let need = kb.saturating_add(coming_kb);
        if need <= self.limits.budget_kb {
            self.over = None;
            return;
        }
        if self.waiting_for_sample() {
            return;
        }
        if let Some(id) = self.oldest_warm() {
            self.freeze(id, Why::Budget);
            self.froze_at_sample = Some(self.samples);
            self.over = None;
            return;
        }
        if coming_kb == 0 {
            self.over = Some(OverBudget {
                engine_kb: kb,
                budget_kb: self.limits.budget_kb,
                shown_live: self
                    .islands
                    .values()
                    .filter(|i| i.visible && i.state == State::Live)
                    .count(),
            });
        }
    }

    fn oldest_warm(&self) -> Option<IslandId> {
        self.islands
            .iter()
            .filter(|(_, i)| i.state == State::Warm)
            .min_by_key(|(id, i)| (i.hidden_at, **id))
            .map(|(id, _)| *id)
    }

    fn make_live(&mut self, id: IslandId) {
        match self.islands[&id].state {
            State::Live => {}
            State::Warm => {
                self.cmds.push(Cmd::SetMemoryLow(id, false));
                self.cmds.push(Cmd::SetVisible(id, true));
                self.cmds.push(Cmd::Visibility(id, Visibility::Live));
                self.set(id, State::Live, Why::Shown);
            }
            State::Frozen => {
                let i = self.islands.get_mut(&id).expect("known island");
                let was_paused = std::mem::replace(&mut i.paused, false);
                if i.freezing.take().is_some() {
                    // Its web view is still there: the same page comes back.
                    if was_paused {
                        self.cmds.push(Cmd::HideSnapshot(id));
                    }
                    self.cmds.push(Cmd::SetMemoryLow(id, false));
                    self.cmds.push(Cmd::SetVisible(id, true));
                    self.cmds.push(Cmd::Visibility(id, Visibility::Live));
                } else {
                    // The snapshot stays drawn until the new page's sys.ready (the host's part).
                    self.cmds.push(Cmd::Create(id));
                }
                self.set(id, State::Live, Why::Shown);
            }
        }
    }

    fn freeze(&mut self, id: IslandId, why: Why) {
        let i = &self.islands[&id];
        if i.state == State::Frozen || Some(id) == self.focus {
            return;
        }
        let visible = i.visible;
        self.cmds.push(Cmd::Visibility(id, Visibility::Freezing));
        if visible {
            self.cmds.push(Cmd::Snapshot(id));
            // The snapshot covers the pane from now on; the page saves behind it.
            self.cmds.push(Cmd::SetVisible(id, false));
        }
        // Destroy waits for the page's save (`saved`) or FREEZE_GRACE (`settle`).
        let now = self.now.expect("freeze runs inside settle");
        self.islands.get_mut(&id).expect("known island").freezing = Some(now);
        self.set(id, State::Frozen, why);
    }

    fn set(&mut self, id: IslandId, to: State, why: Why) {
        let i = self.islands.get_mut(&id).expect("known island");
        let from = i.state;
        i.state = to;
        if to == State::Frozen {
            i.kb = None;
        }
        self.log.push(Transition {
            id,
            from: Some(from),
            to,
            why,
        });
    }

    /// Islands frozen whose web view is not destroyed yet (their page is saving).
    pub fn freezing(&self) -> usize {
        self.islands
            .values()
            .filter(|i| i.freezing.is_some())
            .count()
    }

    /// Memory measured per island (where the engine attributes a process), for reports.
    pub fn island_kb(&self, id: IslandId) -> Option<u64> {
        self.islands.get(&id).and_then(|i| i.kb)
    }

    /// For the E2E harness: how long an island has been hidden.
    pub fn hidden_for(&self, id: IslandId, now: Instant) -> Option<Duration> {
        self.islands
            .get(&id)
            .and_then(|i| i.hidden_at)
            .map(|h| now.saturating_duration_since(h))
    }
}

#[cfg(test)]
mod tests;
