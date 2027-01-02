//! A host and a page with no window, to run the focus test's script against the real
//! handover: `Sim` does what a host does with the test's drives and the handover's effects,
//! and `Page` is a model of `assets/focus.js` on the test page (three elements, sentinels,
//! reserved chords, `focus.changed`). The real `focus.js` is tested in `js/focus.test.mjs`
//! and, with real engines, by the hosts.
// Shared by two test binaries; neither uses all of it.
#![allow(dead_code)]

use std::time::{Duration, Instant};

use s1_bridge::{envelope::Envelope, origin::Platform};
use s1_focus::{
    handover::{Effect, Handover},
    keymap::KeyTable,
    msg::{self, Entry},
    mutate::{self, Mutation},
    test_run::{self, Caps, Drive, FocusTest, Input, Over, Report},
};
use serde_json::{Value, json};

const LABELS: [&str; 3] = ["Bir", "Alan", "İki"];
const FIELD: usize = 1;

/// What `focus.js` and `page.js` do, for a page with a button, a text field and a button.
pub struct Page {
    reserved: Vec<String>,
    /// The focused element; `None` is the body.
    active: Option<usize>,
    last: Option<usize>,
    /// The web view has the keyboard.
    keyboard: bool,
    leaving: bool,
    /// The page's window is never key (the hidden macOS window): `has` is never true.
    pub never_has: bool,
    value: String,
    reported: Value,
}

impl Page {
    fn new(reserved: Vec<String>) -> Self {
        Self {
            never_has: false,
            reserved,
            active: None,
            last: None,
            keyboard: false,
            leaving: false,
            value: String::new(),
            reported: Value::Null,
        }
    }

    fn state(&self) -> Value {
        let has = self.keyboard && !self.leaving && !self.never_has;
        let mut state = json!({ "has": has, "editable": self.active == Some(FIELD) });
        if let Some(i) = self.active {
            state["role"] = if i == FIELD { "textbox" } else { "button" }.into();
            state["label"] = LABELS[i].into();
        }
        state
    }

    fn report(&mut self, out: &mut Vec<Envelope>) {
        let state = self.state();
        if state != self.reported {
            self.reported = state.clone();
            out.push(Envelope::event(msg::CHANGED, Some(state)));
        }
    }

    fn focus(&mut self, i: usize) {
        self.active = Some(i);
        self.last = Some(i);
        self.leaving = false;
    }

    fn set_keyboard(&mut self, on: bool) -> Vec<Envelope> {
        let mut out = Vec::new();
        self.keyboard = on;
        self.report(&mut out);
        out
    }

    fn enter(&mut self, entry: Entry) -> Vec<Envelope> {
        let mut out = Vec::new();
        self.leaving = false;
        self.focus(match (entry, self.last) {
            (Entry::Restore, Some(last)) => last,
            (Entry::Last, _) => LABELS.len() - 1,
            _ => 0,
        });
        self.report(&mut out);
        out
    }

    fn leave(&mut self, dir: &str, out: &mut Vec<Envelope>) {
        self.leaving = true;
        self.active = None;
        out.push(Envelope::event(msg::LEAVE, Some(json!({ "dir": dir }))));
    }

    /// A key press that reached the web view.
    fn key(&mut self, chord: &str) -> Vec<Envelope> {
        let mut out = Vec::new();
        if self.reserved.iter().any(|c| c == chord) {
            out.push(Envelope::event(
                msg::CHORD,
                Some(json!({ "chord": chord, "repeat": false })),
            ));
            return out;
        }
        out.push(Envelope::event(
            "probe.key",
            Some(json!({ "chord": chord })),
        ));
        match (chord, self.active) {
            ("tab", Some(i)) if i + 1 < LABELS.len() => self.focus(i + 1),
            ("tab", Some(_)) => self.leave("next", &mut out),
            ("tab", None) => self.focus(0),
            ("shift-tab", Some(0)) => self.leave("prev", &mut out),
            ("shift-tab", Some(i)) => self.focus(i - 1),
            ("shift-tab", None) => self.focus(LABELS.len() - 1),
            ("escape", _) => {
                // Nothing on the page uses Escape. The focused element keeps focus.
                self.leaving = true;
                out.push(Envelope::event(
                    msg::LEAVE,
                    Some(json!({ "dir": "escape" })),
                ));
            }
            (c, Some(FIELD)) if c.chars().count() == 1 => {
                self.value.push_str(c);
                out.push(Envelope::event(
                    "probe.input",
                    Some(json!({ "value": self.value })),
                ));
            }
            _ => {}
        }
        self.report(&mut out);
        out
    }

    /// `probe.forge`: send these messages as they are.
    fn forge(&self, body: &Value) -> Vec<Envelope> {
        body["send"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| Envelope::event(m["t"].as_str().unwrap(), Some(m["b"].clone())))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keyboard {
    Native,
    WebView,
}

pub struct Sim {
    handover: Handover,
    test: FocusTest,
    page: Page,
    keyboard: Keyboard,
    platform: Platform,
    caps: Caps,
}

impl Sim {
    pub fn new(platform: Platform, table: &str, caps: Caps, now: Instant) -> Self {
        let table = KeyTable::builtin(table).unwrap();
        let handover = Handover::new(test_run::ring(), table.clone(), platform);
        let page = Page::new(handover.reserved());
        Self {
            test: FocusTest::new(platform, &table, caps, now),
            handover,
            page: Page {
                never_has: !caps.page_has,
                ..page
            },
            keyboard: Keyboard::Native,
            platform,
            caps,
        }
    }

    fn page_said(&mut self, messages: Vec<Envelope>) {
        for env in messages {
            self.test.input(Input::Page(env.clone()));
            let effects = self.handover.page(test_run::ISLAND, &env);
            self.apply(effects);
        }
    }

    /// What a host does with the handover's effects.
    fn apply(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::FocusNative { stop } => {
                    if !mutate::on(Mutation::NoKeyboardOut) && self.keyboard == Keyboard::WebView {
                        self.keyboard = Keyboard::Native;
                        let said = self.page.set_keyboard(false);
                        self.page_said(said);
                    }
                    self.test.input(Input::NativeFocus(Some(stop)));
                }
                Effect::FocusIsland { entry, .. } => {
                    self.test.input(Input::NativeFocus(None));
                    if !mutate::on(Mutation::NoKeyboardIn) {
                        self.keyboard = Keyboard::WebView;
                        let said = self.page.set_keyboard(true);
                        self.page_said(said);
                    }
                    let said = self.page.enter(entry);
                    self.page_said(said);
                }
                Effect::BlurNative => self.test.input(Input::NativeFocus(None)),
                // The host posts `key.reserved`; the page's list is the handover's again.
                Effect::Sequel { .. } => self.page.reserved = self.handover.reserved(),
                Effect::Run { action, source, .. } => {
                    self.test.input(Input::Ran { action, source })
                }
            }
        }
    }

    fn drive(&mut self, drive: Drive) {
        match drive {
            Drive::Pointer(_) => {}
            // A click on an empty part of the page: the web view takes the keyboard, no
            // element has focus.
            Drive::Click(Over::Island) => {
                self.keyboard = Keyboard::WebView;
                self.page.active = None;
                let said = self.page.set_keyboard(true);
                self.page_said(said);
            }
            // A click on the first native stop: GPUI focuses it, the handover hears of it.
            Drive::Click(_) => {
                let effects = self.handover.native_focused("n1");
                self.test.input(Input::NativeFocus(Some("n1".into())));
                self.apply(effects);
            }
            Drive::Key(chord) => match self.keyboard {
                Keyboard::Native => {
                    self.test.input(Input::NativeKey(chord.clone()));
                    let chord = s1_focus::chord::Chord::parse(&chord).unwrap();
                    let effects = self.handover.native_key(&chord);
                    self.apply(effects);
                }
                // A host with a hook is offered a reserved chord before the web view.
                Keyboard::WebView
                    if self.caps.hook
                        && self.handover.table().is_reserved(self.platform, &chord) =>
                {
                    let chord = s1_focus::chord::Chord::parse(&chord).unwrap();
                    let effects = self.handover.native_key(&chord);
                    self.apply(effects);
                }
                Keyboard::WebView => {
                    let said = self.page.key(&chord);
                    self.page_said(said);
                }
            },
            Drive::Post(env) => {
                assert_eq!(env.t, "probe.forge");
                let said = self.page.forge(env.b.as_ref().unwrap());
                self.page_said(said);
            }
        }
    }

    /// Runs the whole test in simulated time.
    pub fn run(mut self, mut now: Instant) -> Report {
        self.test.input(Input::PageReady);
        self.test.input(Input::Keyboard {
            ok: true,
            detail: "simulated".into(),
        });
        let start = self.handover.start();
        self.apply(start);
        for _ in 0..200_000 {
            now += Duration::from_millis(10);
            let counts = self.handover.counts.clone();
            for drive in self.test.tick(now, &counts) {
                self.drive(drive);
            }
            if let Some(report) = self.test.finished() {
                return report.clone();
            }
        }
        panic!("the focus test never finished");
    }
}

pub fn failed(report: &Report) -> Vec<&str> {
    report
        .checks
        .iter()
        .filter(|c| !c.pass)
        .map(|c| c.name.as_str())
        .collect()
}

/// The capabilities each real host reports (`host::caps`), for the simulated runs.
pub const LINUX: Caps = Caps {
    pointer: true,
    page_has: true,
    hook: false,
};
pub const WINDOWS: Caps = Caps {
    pointer: false,
    page_has: true,
    hook: false,
};
pub const MAC_HIDDEN: Caps = Caps {
    pointer: false,
    page_has: false,
    hook: true,
};
pub const MAC_SHOWN: Caps = Caps {
    pointer: false,
    page_has: true,
    hook: true,
};
