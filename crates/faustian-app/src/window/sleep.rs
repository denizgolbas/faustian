//! Panes asleep (9k7wqw): with more panes open than `ui.liveIslands`, the island manager
//! (`fa_islands`, plan/03 §4.8 rule 1) keeps the ones used most recently live and freezes the
//! others. A pane that goes to sleep is pictured first (`Island::snapshot`), then its page is
//! told it freezes and saves its draft (`sys.visibility {freezing}`), then its web view goes
//! ([`ChatIsland::freeze_step`]); its place shows the picture with [`LABEL`] until it is used
//! again. The shown chat has the keyboard and is never frozen: ⌥⌘→, a click on the sleeping
//! pane or its row in the list shows it, and it wakes with what it saved.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use fa_islands::{
    IslandId, IslandManager, Kind, State,
    limits::{self, Limits, MemLimits, Platform},
};
use gpui::{Context, Window};
use serde_json::json;

/// What a pane asleep says over its picture (Turkish, English). Not the word of an agent's
/// state: the shell page says "Uyuyor" of an agent whose process is not running, which is
/// another thing (a pane is paused whatever its agent does).
pub(super) const LABEL: (&str, &str) = (
    "duraklatıldı · bellek için · tıkla, açılsın",
    "paused · to save memory · click to open",
);

use super::{AppWindow, ChatIsland, ms, report};

/// A pane's picture is waited for this long before its page freezes without one.
const PICTURE_WAIT: Duration = Duration::from_millis(1000);

/// What one MB of island is assumed to cost before it is measured (plan/03: ~28 MB on
/// WKWebView; Uşak 95 measured ~56 MB per chat page on macOS).
const ESTIMATE_KB: u64 = 56 * 1024;

/// The panes' islands as the island manager sees them, and the pictures of those asleep.
pub(super) struct Sleep {
    manager: IslandManager,
    limits: MemLimits,
    ids: HashMap<String, IslandId>,
    next: u32,
    /// Each pane's last picture, by its chat; taken on the way to sleep.
    pictures: Arc<Mutex<HashMap<String, Arc<gpui::RenderImage>>>>,
    /// How many panes were asleep and pictured when last drawn: a change draws again.
    drawn: (usize, usize),
}

impl Sleep {
    pub(super) fn new() -> Self {
        let limits = MemLimits::default();
        let read = Limits::read(&limits, Platform::current()).expect("the defaults are in range");
        Self {
            manager: IslandManager::new(read, ESTIMATE_KB),
            limits,
            ids: HashMap::new(),
            next: 0,
            pictures: Arc::default(),
            drawn: (0, 0),
        }
    }

    /// The picture of a pane asleep, if it has one.
    pub(super) fn picture(&self, chat: &str) -> Option<Arc<gpui::RenderImage>> {
        self.pictures.lock().ok()?.get(chat).cloned()
    }

    /// `ui.liveIslands` now (the registry's value, or its default).
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(super) fn live(&self) -> usize {
        self.manager.limits().live
    }

    /// `ui.maxPanes` now (the registry's value, or its default): the most panes the window
    /// holds ([`AppWindow::over_limit`]).
    pub(super) fn max_panes(&self) -> usize {
        limits::max_panes(&self.limits).unwrap_or(limits::MAX_PANES.default as usize)
    }

    /// A new value for one of the island limits (`ui.liveIslands`, `ui.islandMemoryBudget`) or
    /// for `ui.maxPanes`: refused out of range, with the range (plan/18 §1: never clipped);
    /// applied at once.
    pub(super) fn set(&mut self, key: &str, value: i64) -> Result<(), String> {
        let mut next = self.limits.clone();
        next.set(key, value).map_err(|e| e.to_string())?;
        let read = Limits::read(&next, Platform::current()).map_err(|e| e.to_string())?;
        self.limits = next;
        self.manager.set_limits(read, Instant::now());
        Ok(())
    }
}

impl AppWindow {
    /// One tick of the panes' sleep: the island manager learns the panes (the shown chat
    /// focused), then each pane is brought to the state it says. Not split, nothing
    /// sleeps.
    pub(super) fn sleep_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let chats = self.pane_chats();
        let want: &[String] = if chats.len() > 1 { &chats } else { &[] };
        let s = &mut self.sleep;
        let gone: Vec<String> = s
            .ids
            .keys()
            .filter(|k| !want.contains(k))
            .cloned()
            .collect();
        for chat in gone {
            if let Some(id) = s.ids.remove(&chat) {
                s.manager.close(id, now);
            }
            if let Ok(mut p) = s.pictures.lock() {
                p.remove(&chat);
            }
        }
        for chat in want {
            if !s.ids.contains_key(chat) {
                let id = IslandId(s.next);
                s.next += 1;
                s.ids.insert(chat.clone(), id);
                s.manager.open(id, Kind::Chat, true, now);
            }
        }
        let shown = self.chat.as_ref().map(|c| c.chat.as_str());
        let focus = shown.and_then(|c| s.ids.get(c)).copied();
        s.manager.focus(focus, now);
        s.manager.tick(now);
        // The manager's commands are for a host that makes islands on its word; this window
        // makes them itself and only follows the state it decided.
        s.manager.take_cmds();
        let states: HashMap<String, State> = s
            .ids
            .iter()
            .filter_map(|(c, id)| Some((c.clone(), s.manager.state(*id)?)))
            .collect();
        let pictures = s.pictures.clone();
        let started = self.started;
        let mut woke_shown = false;
        let panes = self.chat.iter_mut().map(|c| (true, c)).chain(
            self.beside
                .iter_mut()
                .map(|super::Pane::Chat(c)| (false, c)),
        );
        for (shown, c) in panes {
            match states.get(&c.chat) {
                Some(State::Frozen) => c.go_to_sleep(&pictures, started, now),
                Some(State::Live | State::Warm) if c.page.is_none() && c.freezing.is_none() => {
                    let Some(page) = Self::chat_page(&c.chat, c.saved.take(), window, cx) else {
                        continue;
                    };
                    c.page = Some(page);
                    c.asleep_at = None;
                    if let Ok(mut p) = pictures.lock() {
                        p.remove(&c.chat);
                    }
                    report(
                        "pane_sleep",
                        json!({"ms": ms(started), "chat": c.chat, "asleep": false}),
                    );
                    woke_shown |= shown;
                }
                _ => {}
            }
        }
        // A pane gone to sleep (its web view gone, its picture come) is drawn again.
        let asleep = self
            .chat
            .iter()
            .chain(self.beside.iter().filter_map(super::Pane::chat))
            .filter(|c| c.page.is_none())
            .count();
        let pictured = pictures.lock().map_or(0, |p| p.len());
        if std::mem::replace(&mut self.sleep.drawn, (asleep, pictured)) != (asleep, pictured) {
            cx.notify();
        }
        if woke_shown {
            // A new page in the chat island the handover knows: it gets the keyboard again
            // when it is ready.
            self.focus_state.page_changed();
        }
    }

    /// The driver's `limits.set`: an island limit or `ui.maxPanes` set as the registry would.
    /// `ui.maxPanes` lowered below the panes open: none of them closes, the grid becomes the
    /// stack ([`AppWindow::set_layout`]).
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn set_limit(&mut self, key: &str, value: i64) -> Result<(), String> {
        self.sleep.set(key, value)?;
        report(
            "limit_set",
            json!({"key": key, "value": value, "live": self.sleep.live(),
                "panes": self.sleep.max_panes()}),
        );
        if self.layout == faustian_app::panes::Layout::Grid && self.over_limit() {
            self.set_layout(faustian_app::panes::Layout::Grid);
        }
        Ok(())
    }
}

impl ChatIsland {
    /// Toward sleep: its picture first, then (once it came, or after [`PICTURE_WAIT`]) the
    /// page is told it freezes; [`Self::freeze_step`] lets its web view go.
    fn go_to_sleep(
        &mut self,
        pictures: &Arc<Mutex<HashMap<String, Arc<gpui::RenderImage>>>>,
        started: Instant,
        now: Instant,
    ) {
        let Some(page) = self.page.as_mut().filter(|_| self.freezing.is_none()) else {
            return;
        };
        let Some(asked) = self.asleep_at else {
            self.asleep_at = Some(now);
            let to = pictures.clone();
            let chat = self.chat.clone();
            page.island.snapshot(move |png| {
                // Decoded here, so the pane's first frame asleep draws it (GPUI decodes a PNG
                // it is given a frame or more later).
                let Some(picture) = png.ok().and_then(|png| decoded(&png)) else {
                    return;
                };
                if let Ok(mut p) = to.lock() {
                    p.insert(chat, Arc::new(picture));
                }
            });
            return;
        };
        let pictured = pictures.lock().is_ok_and(|p| p.contains_key(&self.chat));
        if !pictured && now.duration_since(asked) < PICTURE_WAIT {
            return;
        }
        page.bridge.set_state(None);
        let env = s1_bridge::envelope::Envelope::event(
            "sys.visibility",
            Some(json!({ "state": "freezing" })),
        );
        page.island.post(&env.to_page_script());
        self.freezing = Some(now);
        report(
            "pane_sleep",
            json!({"ms": ms(started), "chat": self.chat, "asleep": true, "pictured": pictured}),
        );
    }
}

/// A PNG as GPUI draws it: one frame, BGRA.
fn decoded(png: &[u8]) -> Option<gpui::RenderImage> {
    let mut rgba = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    Some(gpui::RenderImage::new(vec![image::Frame::new(rgba)]))
}

#[cfg(test)]
mod tests {
    use super::LABEL;

    /// The pane's label and the agent's state are told apart: the label never uses the shell
    /// page's word for a sleeping agent ("Uyuyor", ajanlar.js), in either language.
    #[test]
    fn a_paused_panes_label_is_not_the_agents_sleeping_state() {
        let page = include_str!("../../assets/v2/shell/areas/ajanlar.js");
        assert!(
            page.contains("'Uyuyor'"),
            "the page's word for a sleeping agent moved"
        );
        for label in [LABEL.0, LABEL.1] {
            let low = label.to_lowercase();
            assert!(!low.contains("uyu") && !low.contains("sleep"), "{label}");
        }
        assert!(LABEL.0.starts_with("duraklatıldı"));
    }
}
