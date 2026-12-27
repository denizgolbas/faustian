use std::time::{Duration, Instant};

use super::*;
use crate::limits::{FREEZE_GRACE, LimitSource, Limits, MemLimits, Platform, WARM_FOR};

const MB: u64 = 1024;

fn limits(live: usize, budget_mb: u64) -> Limits {
    Limits {
        live,
        budget_kb: budget_mb * MB,
    }
}

fn id(n: u32) -> IslandId {
    IslandId(n)
}

fn states(m: &IslandManager) -> Vec<(u32, State)> {
    m.ids().map(|i| (i.0, m.state(i).unwrap())).collect()
}

fn count(cmds: &[Cmd], f: impl Fn(&Cmd) -> bool) -> usize {
    cmds.iter().filter(|c| f(c)).count()
}

/// The chats-5 scene: five chats shown, a sixth chat and the shell hidden.
fn chats5(t0: Instant, l: Limits) -> IslandManager {
    let mut m = IslandManager::new(l, 60 * MB);
    for n in 0..5 {
        m.open(id(n), Kind::Chat, true, t0);
    }
    m.open(id(5), Kind::Chat, false, t0);
    m.open(id(6), Kind::Shell, false, t0);
    m
}

#[test]
fn chats5_shown_islands_are_live_and_hidden_ones_wait() {
    let t0 = Instant::now();
    let mut m = chats5(t0, limits(6, 400));
    let cmds = m.take_cmds();
    assert_eq!(count(&cmds, |c| matches!(c, Cmd::Create(_))), 5);
    let s = m.status();
    assert_eq!((s.live, s.warm, s.frozen, s.paused), (5, 0, 2, 0));
    m.check().unwrap();
}

#[test]
fn hidden_goes_warm_and_comes_back_in_place() {
    let t0 = Instant::now();
    let mut m = chats5(t0, limits(6, 400));
    m.take_cmds();
    m.hide(id(1), t0);
    assert_eq!(m.state(id(1)), Some(State::Warm));
    assert_eq!(
        m.take_cmds(),
        vec![
            Cmd::Visibility(id(1), Visibility::Warm),
            Cmd::SetVisible(id(1), false),
            Cmd::SetMemoryLow(id(1), true)
        ]
    );
    m.show(id(1), t0 + Duration::from_secs(1));
    assert_eq!(m.state(id(1)), Some(State::Live));
    assert_eq!(
        m.take_cmds(),
        vec![
            Cmd::SetMemoryLow(id(1), false),
            Cmd::SetVisible(id(1), true),
            Cmd::Visibility(id(1), Visibility::Live)
        ]
    );
}

#[test]
fn at_most_two_warm_the_oldest_freezes_and_warm_times_out() {
    let t0 = Instant::now();
    let mut m = chats5(t0, limits(6, 4096));
    for (n, s) in [(0, 0), (1, 1), (2, 2)] {
        m.hide(id(n), t0 + Duration::from_secs(s));
    }
    assert_eq!(m.state(id(0)), Some(State::Frozen));
    assert_eq!(
        (m.state(id(1)), m.state(id(2))),
        (Some(State::Warm), Some(State::Warm))
    );
    assert!(
        m.transitions()
            .iter()
            .any(|t| t.id == id(0) && t.why == Why::WarmCap)
    );
    m.tick(t0 + Duration::from_secs(1) + WARM_FOR);
    assert_eq!(m.state(id(1)), Some(State::Frozen));
    assert_eq!(m.state(id(2)), Some(State::Warm));
    m.check().unwrap();
}

#[test]
fn the_live_cap_pauses_the_least_recently_shown_never_the_focused() {
    let t0 = Instant::now();
    let mut m = IslandManager::new(limits(6, 4096), 60 * MB);
    for n in 0..7 {
        m.open(
            id(n),
            Kind::Chat,
            true,
            t0 + Duration::from_millis(n as u64),
        );
    }
    assert_eq!(m.state(id(0)), Some(State::Frozen), "least recently shown");
    assert_eq!(m.status().paused, 1);
    // Focus the paused one: it comes back, the next least recent goes.
    m.focus(Some(id(0)), t0 + Duration::from_secs(1));
    assert_eq!(m.state(id(0)), Some(State::Live));
    assert_eq!(m.state(id(1)), Some(State::Frozen));
    // The shell does not count against the chat cap.
    m.open(id(9), Kind::Shell, true, t0 + Duration::from_secs(2));
    assert_eq!(m.state(id(9)), Some(State::Live));
    m.check().unwrap();
}

/// The fourth acceptance box: both limits come from the registry, and lowering them moves the
/// extra islands to warm/frozen at once.
#[test]
fn lowering_the_registry_limits_freezes_the_extra_islands() {
    let t0 = Instant::now();
    let mut reg = MemLimits::default();
    reg.set("ui.liveIslands", 6).unwrap();
    let l = Limits::read(&reg, Platform::Linux).unwrap();
    assert_eq!(l.live, 6);
    let mut m = IslandManager::new(l, 60 * MB);
    for n in 0..6 {
        m.open(
            id(n),
            Kind::Chat,
            true,
            t0 + Duration::from_millis(n as u64),
        );
    }
    m.open(id(6), Kind::Chat, true, t0 + Duration::from_millis(10));
    m.hide(id(6), t0 + Duration::from_millis(20));
    m.take_cmds();
    assert_eq!(m.status().live, 6);
    assert_eq!(m.state(id(6)), Some(State::Warm));

    reg.set("ui.liveIslands", 3).unwrap();
    let t1 = t0 + Duration::from_secs(1);
    m.set_limits(Limits::read(&reg, Platform::Linux).unwrap(), t1);
    let cmds = m.take_cmds();
    assert_eq!(m.status().live, 3);
    assert_eq!(m.status().paused, 3);
    for n in 0..3 {
        assert_eq!(m.state(id(n)), Some(State::Frozen), "island {n}");
        assert!(cmds.contains(&Cmd::Visibility(id(n), Visibility::Freezing)));
        assert!(cmds.contains(&Cmd::ShowSnapshot(id(n), true)));
        assert!(!cmds.contains(&Cmd::Destroy(id(n))), "the page saves first");
    }
    m.check().unwrap();
    // Their pages did not say they saved: the web views go after the grace.
    m.tick(t1 + FREEZE_GRACE);
    let cmds = m.take_cmds();
    for n in 0..3 {
        assert!(cmds.contains(&Cmd::Destroy(id(n))), "island {n}");
    }

    // The budget lowered under what is measured: the warm island goes first.
    reg.set("ui.islandMemoryBudget", 128).unwrap();
    m.set_limits(Limits::read(&reg, Platform::Linux).unwrap(), t1);
    m.memory(250 * MB, &[], t1);
    assert_eq!(m.state(id(6)), Some(State::Frozen));
    assert!(
        m.transitions()
            .iter()
            .any(|t| t.id == id(6) && t.why == Why::Budget)
    );
    m.memory(200 * MB, &[], t1);
    let s = m.status();
    assert_eq!(
        s.over_budget.map(|o| o.shown_live),
        Some(3),
        "only shown islands are left"
    );
    m.check().unwrap();

    // Raised again: the paused islands are created again.
    reg.set("ui.liveIslands", 6).unwrap();
    reg.reset("ui.islandMemoryBudget");
    m.set_limits(Limits::read(&reg, Platform::Linux).unwrap(), t1);
    let cmds = m.take_cmds();
    assert_eq!(count(&cmds, |c| matches!(c, Cmd::Create(_))), 3);
    assert_eq!(m.status().live, 6);
    // An out-of-range registry value is refused; the manager keeps what it had.
    reg.set_unchecked("ui.liveIslands", 99);
    assert!(Limits::read(&reg, Platform::Linux).is_err());
}

#[test]
fn the_budget_freezes_warm_islands_one_per_sample_oldest_first() {
    let t0 = Instant::now();
    let mut m = chats5(t0, limits(6, 300));
    m.hide(id(3), t0);
    m.hide(id(4), t0 + Duration::from_secs(1));
    assert_eq!(m.status().warm, 2);
    m.memory(350 * MB, &[], t0);
    assert_eq!(m.state(id(3)), Some(State::Frozen));
    assert_eq!(
        m.state(id(4)),
        Some(State::Warm),
        "waits for the next sample"
    );
    m.check().unwrap();
    m.memory(320 * MB, &[], t0);
    assert_eq!(m.state(id(4)), Some(State::Frozen));
    m.memory(310 * MB, &[], t0);
    let o = m.status().over_budget.expect("reported");
    assert_eq!(
        (o.shown_live, o.engine_kb, o.budget_kb),
        (3, 310 * MB, 300 * MB)
    );
    m.check().unwrap();
    m.memory(250 * MB, &[], t0);
    assert_eq!(m.status().over_budget, None);
}

#[test]
fn showing_a_frozen_island_near_the_budget_freezes_a_warm_one_first() {
    let t0 = Instant::now();
    let mut m = chats5(t0, limits(6, 400));
    m.hide(id(0), t0);
    m.memory(380 * MB, &[], t0);
    assert_eq!(m.state(id(0)), Some(State::Warm));
    m.take_cmds();
    // Island 5 is shown: 380 + 60 > 400, so the warm island goes before it is created.
    m.show(id(5), t0 + Duration::from_secs(1));
    let cmds = m.take_cmds();
    let freezing = cmds
        .iter()
        .position(|c| *c == Cmd::Visibility(id(0), Visibility::Freezing))
        .unwrap();
    let create = cmds.iter().position(|c| *c == Cmd::Create(id(5))).unwrap();
    assert!(freezing < create, "{cmds:?}");
    assert_eq!(m.state(id(0)), Some(State::Frozen));
    // Its page saved: the web view goes at once.
    m.saved(id(0), t0 + Duration::from_secs(1));
    assert_eq!(m.take_cmds(), vec![Cmd::Destroy(id(0))]);
}

#[test]
fn pressure_freezes_warm_then_the_oldest_shown_never_the_focused() {
    let t0 = Instant::now();
    let mut m = chats5(t0, limits(6, 4096));
    m.hide(id(4), t0);
    m.focus(Some(id(0)), t0);
    m.pressure(true, t0);
    assert_eq!(m.state(id(4)), Some(State::Frozen), "warm first");
    let mut frozen = vec![];
    for _ in 0..6 {
        m.memory(100 * MB, &[], t0);
        frozen = states(&m)
            .into_iter()
            .filter(|(n, s)| *s == State::Frozen && *n < 4)
            .map(|(n, _)| n)
            .collect();
    }
    assert_eq!(
        frozen,
        vec![1, 2, 3],
        "every shown island but the focused one"
    );
    assert_eq!(m.state(id(0)), Some(State::Live));
    m.check().unwrap();
    m.pressure(false, t0);
    assert_eq!(m.status().live, 4);
}

#[test]
fn closing_destroys_and_frees_the_slot() {
    let t0 = Instant::now();
    let mut m = IslandManager::new(limits(1, 4096), 60 * MB);
    m.open(id(0), Kind::Chat, true, t0);
    m.open(id(1), Kind::Chat, true, t0 + Duration::from_millis(1));
    assert_eq!(m.state(id(0)), Some(State::Frozen));
    m.take_cmds();
    m.close(id(1), t0);
    // Island 0 was still saving: its web view comes back rather than a new one.
    assert_eq!(
        m.take_cmds(),
        vec![
            Cmd::Destroy(id(1)),
            Cmd::HideSnapshot(id(0)),
            Cmd::SetMemoryLow(id(0), false),
            Cmd::SetVisible(id(0), true),
            Cmd::Visibility(id(0), Visibility::Live),
        ]
    );
    // Once destroyed, it is created again.
    m.open(id(1), Kind::Chat, true, t0 + Duration::from_millis(2));
    m.tick(t0 + Duration::from_millis(2) + FREEZE_GRACE);
    assert!(m.take_cmds().contains(&Cmd::Destroy(id(0))));
    m.close(id(1), t0 + Duration::from_secs(1));
    assert_eq!(m.take_cmds(), vec![Cmd::Destroy(id(1)), Cmd::Create(id(0))]);
}

#[test]
fn a_freezing_page_is_told_first_and_destroyed_after_it_saved() {
    let t0 = Instant::now();
    let mut m = IslandManager::new(limits(6, 4096), 60 * MB);
    m.open(id(0), Kind::Chat, true, t0);
    m.hide(id(0), t0);
    m.take_cmds();
    m.tick(t0 + WARM_FOR);
    assert_eq!(
        m.take_cmds(),
        vec![Cmd::Visibility(id(0), Visibility::Freezing)],
        "no Destroy before the page saved"
    );
    m.tick(t0 + WARM_FOR + FREEZE_GRACE / 2);
    assert!(m.take_cmds().is_empty());
    assert_eq!(m.freezing(), 1);
    m.saved(id(0), t0 + WARM_FOR + FREEZE_GRACE / 2);
    assert_eq!(m.take_cmds(), vec![Cmd::Destroy(id(0))]);
    assert_eq!(m.freezing(), 0);
    // Saying it twice destroys nothing twice.
    m.saved(id(0), t0 + WARM_FOR + FREEZE_GRACE);
    m.tick(t0 + WARM_FOR + FREEZE_GRACE * 2);
    assert!(m.take_cmds().is_empty());
}

#[test]
fn a_paused_chat_that_was_clicked_stays_live_when_focus_moves_to_native_ui() {
    // Five chats shown, three may be live: 0 and 1 are paused (shown first).
    let t0 = Instant::now();
    let mut m = IslandManager::new(limits(3, 4096), 60 * MB);
    for n in 0..5 {
        m.open(
            id(n),
            Kind::Chat,
            true,
            t0 + Duration::from_millis(n as u64),
        );
    }
    assert_eq!(m.state(id(0)), Some(State::Frozen));
    // A click on paused chat 0, then on a native element (focus leaves the islands).
    let t1 = t0 + Duration::from_secs(1);
    m.focus(Some(id(0)), t1);
    assert_eq!(m.state(id(0)), Some(State::Live));
    m.focus(None, t1 + Duration::from_millis(10));
    assert_eq!(
        m.state(id(0)),
        Some(State::Live),
        "the chat just used stays"
    );
    assert_eq!(m.status().live_chats, 3);
    m.check().unwrap();
}

/// The check can fail: planted breaches are caught.
#[test]
fn check_catches_breaches() {
    let t0 = Instant::now();
    let mut m = chats5(t0, limits(6, 300));
    m.islands.get_mut(&id(5)).unwrap().state = State::Live;
    assert!(m.check().unwrap_err().contains("live but hidden"));
    m.islands.get_mut(&id(5)).unwrap().state = State::Frozen;
    m.limits.live = 2;
    assert!(m.check().unwrap_err().contains("live chat islands, cap 2"));
    m.limits.live = 6;
    m.hide(id(0), t0);
    m.memory(500 * MB, &[], t0);
    m.froze_at_sample = None;
    m.islands.get_mut(&id(1)).unwrap().state = State::Warm;
    m.islands.get_mut(&id(1)).unwrap().visible = false;
    assert!(m.check().unwrap_err().contains("warm island(s) left"));
}

#[test]
fn source_trait_is_object_safe() {
    let reg: Box<dyn LimitSource> = Box::new(MemLimits::default());
    assert_eq!(reg.get("ui.liveIslands"), None);
}
