//! The scene's checks, on what the host has rather than on what the manager says.
//!
//! The manager has its own consistency check (`IslandManager::check`); a manager that is wrong
//! about the world passes it. These rules read the web views the host really holds (on Linux
//! asked from the GTK thread, on Windows the host's own map and the visibility it set), the
//! limit registry's values (not the manager's copy) and the engine's measured memory.

use std::collections::{BTreeMap, BTreeSet};

use fa_islands::limits::WARM_MAX;

/// One web view the host holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub chat: bool,
    pub visible: bool,
}

pub type Views = BTreeMap<usize, View>;

pub fn visible_chats(views: &Views) -> usize {
    views.values().filter(|v| v.chat && v.visible).count()
}

pub fn hidden(views: &Views) -> usize {
    views.values().filter(|v| !v.visible).count()
}

/// UI-1.14, the cap: shown chat web views are at most `ui.liveIslands`.
pub fn live_cap(views: &Views, registry_live: usize) -> Result<String, String> {
    let n = visible_chats(views);
    let text = format!("{n} shown chat web views, ui.liveIslands {registry_live}");
    if n <= registry_live {
        Ok(text)
    } else {
        Err(text)
    }
}

/// Plan/03 §4.8: at most two warm islands, i.e. at most two hidden web views.
pub fn warm_cap(views: &Views) -> Result<String, String> {
    let n = hidden(views);
    let text = format!("{n} hidden web views, at most {WARM_MAX}");
    if n <= WARM_MAX { Ok(text) } else { Err(text) }
}

/// UI-1.14, the budget. Called after the manager has had a memory sample for each island it
/// may freeze (it freezes one per sample). When the engine is over `ui.islandMemoryBudget`,
/// the manager must have frozen every hidden island and said that the budget does not hold.
pub fn budget(
    views: &Views,
    engine_kb: Option<u64>,
    registry_budget_kb: u64,
    reported: bool,
) -> Result<String, String> {
    let Some(kb) = engine_kb else {
        return Err("no memory sample".into());
    };
    let (mb, budget_mb) = (kb / 1024, registry_budget_kb / 1024);
    if kb <= registry_budget_kb {
        return Ok(format!("held: {mb} MB of {budget_mb} MB"));
    }
    let left = hidden(views);
    let text = format!(
        "over: {mb} MB of {budget_mb} MB; hidden web views left: {left}; breach reported: {reported}"
    );
    if left == 0 && reported {
        Ok(text)
    } else {
        Err(text)
    }
}

/// Every shown pane shows its page or its snapshot; a hidden pane shows neither.
pub fn panes(
    views: &Views,
    shown: &BTreeSet<usize>,
    snapshots: &BTreeSet<usize>,
    panes: &BTreeSet<usize>,
) -> Result<String, String> {
    let mut bad = Vec::new();
    for id in panes {
        let view = views.get(id).is_some_and(|v| v.visible);
        let snap = snapshots.contains(id);
        if shown.contains(id) && !view && !snap {
            bad.push(format!("pane {id} is shown but empty"));
        }
        if !shown.contains(id) && (view || snap) {
            bad.push(format!("pane {id} is hidden but draws"));
        }
    }
    let text = format!(
        "{} shown panes: {} with their page, {} with a snapshot",
        shown.len(),
        shown
            .iter()
            .filter(|id| views.get(id).is_some_and(|v| v.visible))
            .count(),
        shown.iter().filter(|id| snapshots.contains(id)).count()
    );
    if bad.is_empty() {
        Ok(text)
    } else {
        Err(format!("{text}; {}", bad.join("; ")))
    }
}

/// Whether a checkpoint may read the web views: the scheduler ran everything, the memory
/// samples it waits for came, and no frozen island's web view is still waiting for its page to
/// save (a freezing island holds a hidden web view for up to `FREEZE_GRACE`).
pub fn settled(sched_idle: bool, samples: u64, need: u64, freezing: usize) -> bool {
    sched_idle && samples >= need && freezing == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn views(list: &[(usize, bool, bool)]) -> Views {
        list.iter()
            .map(|&(id, chat, visible)| (id, View { chat, visible }))
            .collect()
    }

    #[test]
    fn the_live_cap_counts_shown_chats_only() {
        let v = views(&[
            (0, true, true),
            (1, true, true),
            (2, true, false),
            (6, false, true),
        ]);
        assert!(live_cap(&v, 2).is_ok());
        assert!(live_cap(&v, 1).is_err());
    }

    #[test]
    fn the_warm_cap_counts_hidden_views() {
        let mut v = views(&[(0, true, false), (1, true, false), (2, true, true)]);
        assert!(warm_cap(&v).is_ok());
        v.insert(
            3,
            View {
                chat: true,
                visible: false,
            },
        );
        assert_eq!(warm_cap(&v), Err("3 hidden web views, at most 2".into()));
    }

    #[test]
    fn over_budget_needs_no_hidden_views_and_a_report() {
        let shown = views(&[(0, true, true)]);
        let with_warm = views(&[(0, true, true), (1, true, false)]);
        let mb = |n: u64| n * 1024;
        assert!(budget(&with_warm, Some(mb(100)), mb(128), false).is_ok());
        assert!(budget(&shown, Some(mb(300)), mb(128), true).is_ok());
        assert!(budget(&shown, Some(mb(300)), mb(128), false).is_err());
        assert!(budget(&with_warm, Some(mb(300)), mb(128), true).is_err());
        assert!(budget(&shown, None, mb(128), true).is_err());
    }

    #[test]
    fn panes_are_never_blank_and_hidden_ones_draw_nothing() {
        let all: BTreeSet<usize> = [0, 1, 2].into();
        let shown: BTreeSet<usize> = [0, 1].into();
        let v = views(&[(0, true, true), (2, true, false)]);
        assert!(panes(&v, &shown, &[1].into(), &all).is_ok());
        assert!(panes(&v, &shown, &BTreeSet::new(), &all).is_err());
        assert!(panes(&v, &shown, &[1, 2].into(), &all).is_err());
        let v = views(&[(0, true, true), (2, true, true)]);
        assert!(panes(&v, &shown, &[1].into(), &all).is_err());
    }

    #[test]
    fn a_checkpoint_waits_for_freezing_web_views_to_go() {
        assert!(settled(true, 5, 5, 0));
        assert!(
            !settled(true, 5, 5, 1),
            "a page still saving holds a hidden web view"
        );
        assert!(!settled(false, 5, 5, 0));
        assert!(!settled(true, 4, 5, 0));
    }
}
