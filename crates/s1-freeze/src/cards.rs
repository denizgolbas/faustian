//! Popup cards: at most `ui.popupCards` on screen, the rest wait in "Bekleyenler" (the
//! pending queue), oldest first. The cap is read from the limit registry every time it
//! matters, so a change applies at once, without a restart (plan/18 §1).

use std::collections::VecDeque;

use crate::{
    fault::{self, Fault},
    limits::{Registry, UI_POPUP_CARDS},
};

#[derive(Debug, Clone, Default)]
pub struct PopupCards<T> {
    shown: Vec<T>,
    waiting: VecDeque<T>,
}

impl<T> PopupCards<T> {
    pub fn new() -> Self {
        Self {
            shown: Vec::new(),
            waiting: VecDeque::new(),
        }
    }

    /// The cap the registry gives now.
    pub fn cap(limits: &Registry) -> usize {
        if fault::active(Fault::IgnoreLimit) {
            return 24;
        }
        let def = Registry::def(UI_POPUP_CARDS).map_or(24, |d| d.default);
        limits.get(UI_POPUP_CARDS).unwrap_or(def).max(0) as usize
    }

    /// A new card: on screen if there is room, otherwise at the back of the queue.
    pub fn push(&mut self, card: T, limits: &Registry) {
        self.waiting.push_back(card);
        self.reflow(limits);
    }

    /// Closes the card at `index` on screen; the oldest waiting card takes its place.
    pub fn dismiss(&mut self, index: usize, limits: &Registry) -> Option<T> {
        let card = (index < self.shown.len()).then(|| self.shown.remove(index));
        self.reflow(limits);
        card
    }

    /// Applies the current cap: extra cards go back to the front of the queue (newest last
    /// on screen leaves first), free room takes the oldest waiting cards.
    pub fn reflow(&mut self, limits: &Registry) {
        let cap = Self::cap(limits);
        while self.shown.len() > cap {
            let card = self.shown.pop().expect("len > cap >= 0");
            self.waiting.push_front(card);
        }
        while self.shown.len() < cap {
            match self.waiting.pop_front() {
                Some(card) => self.shown.push(card),
                None => break,
            }
        }
    }

    pub fn shown(&self) -> &[T] {
        &self.shown
    }

    pub fn waiting(&self) -> impl Iterator<Item = &T> {
        self.waiting.iter()
    }

    pub fn waiting_len(&self) -> usize {
        self.waiting.len()
    }
}

/// The scripted card check the app runs on every OS (and the unit test below): 30 cards with
/// the default limit, the limit lowered to 4 and raised to 100 at run time, and 3 refused.
/// Returns (name, pass, detail) rows.
pub fn scripted_check() -> Vec<(String, bool, String)> {
    let mut out = Vec::new();
    let mut limits = Registry::new();
    let mut cards = PopupCards::new();
    for n in 0..30 {
        cards.push(n, &limits);
    }
    let (shown, waiting) = (cards.shown().len(), cards.waiting_len());
    out.push((
        "cards: default limit 24 from the registry".to_string(),
        shown == 24 && waiting == 6 && cards.shown()[0] == 0,
        format!("shown {shown}, waiting {waiting}"),
    ));
    let lowered = limits.set(UI_POPUP_CARDS, 4, "freeze test").is_ok();
    cards.reflow(&limits);
    let (shown, waiting) = (cards.shown().len(), cards.waiting_len());
    let order: Vec<i32> = cards.shown().to_vec();
    out.push((
        "cards: limit lowered to 4 applies without restart".to_string(),
        lowered && shown == 4 && waiting == 26 && order == [0, 1, 2, 3],
        format!("shown {order:?}, waiting {waiting}"),
    ));
    let refused = limits.set(UI_POPUP_CARDS, 3, "freeze test");
    out.push((
        "cards: 3 is refused with the range named".to_string(),
        matches!(&refused, Err(e) if e.to_string().contains("4–100"))
            && limits.get(UI_POPUP_CARDS) == Some(4),
        format!("{refused:?}"),
    ));
    let raised = limits.set(UI_POPUP_CARDS, 100, "freeze test").is_ok();
    cards.reflow(&limits);
    let dismissed = cards.dismiss(0, &limits);
    let (shown, waiting) = (cards.shown().len(), cards.waiting_len());
    out.push((
        "cards: limit raised to 100 shows every card".to_string(),
        raised && dismissed == Some(0) && shown == 29 && waiting == 0,
        format!("shown {shown}, waiting {waiting}"),
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_check_passes() {
        for (name, pass, detail) in scripted_check() {
            assert!(pass, "{name}: {detail}");
        }
    }

    #[test]
    fn cap_follows_the_registry_value() {
        let mut limits = Registry::new();
        assert_eq!(PopupCards::<u8>::cap(&limits), 24);
        limits.set(UI_POPUP_CARDS, 7, "t").unwrap();
        assert_eq!(PopupCards::<u8>::cap(&limits), 7);
    }

    #[test]
    fn dismiss_pulls_the_oldest_waiting_card() {
        let mut limits = Registry::new();
        limits.set(UI_POPUP_CARDS, 4, "t").unwrap();
        let mut cards = PopupCards::new();
        for n in 0..6 {
            cards.push(n, &limits);
        }
        assert_eq!(cards.shown(), &[0, 1, 2, 3]);
        assert_eq!(cards.dismiss(1, &limits), Some(1));
        assert_eq!(cards.shown(), &[0, 2, 3, 4]);
        assert_eq!(cards.waiting().copied().collect::<Vec<_>>(), vec![5]);
        assert_eq!(cards.dismiss(9, &limits), None);
    }
}
