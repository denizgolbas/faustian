//! The focus test: one script, run by every host with `--focus-test` against the page in
//! `assets/focus-test`.
//!
//! The window the hosts build has three native stops and the island, in this Tab order:
//!
//! ```text
//!  region "bar":  n1, n2      region "pane": the island (Bir, Alan, İki)      region "foot": n3
//! ```
//!
//! The test is the only thing that presses keys. Each step asks the host for one real key
//! press ([`Drive::Key`]; XTEST on Linux, `SendInput` on Windows, a synthesized `NSEvent` on
//! macOS) and then waits until what the host observed is exactly what the step wants:
//! - who has the keyboard: the native stop GPUI has focused, or the island's focused element
//!   as the page reports it in `focus.changed`. The page must also say whether it has the
//!   keyboard (`has`), except where that cannot be observed: WebKit on macOS reports focus
//!   only in the key window, and the hidden test window is never key (`page_has` in the
//!   report says whether `has` was checked);
//! - where the key landed: the keys the native content got, and the keys that reached the
//!   page's own handler (`probe.key`), both as complete lists;
//! - the actions that ran, each with its source (a native key, or `key.chord` from the page);
//! - what the handover refused.
//!
//! "Exactly" matters: a step passes only if nothing else happened for [`SETTLE`] after its
//! wants were met, so a key that lands on both sides or an action that runs twice fails it.
//!
//! The expectations that depend on the key table are computed from the table the host was
//! started with (`--keys klavye`, `--keys plan03` or a file), so the same script checks any.
//!
//! The report always lists every check; a step that was never reached fails.

use std::time::{Duration, Instant};

use s1_bridge::{envelope::Envelope, origin::Platform};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    handover::{Counts, REGION_NEXT, REGION_PREV, Region, Ring, Source, Stop},
    keymap::KeyTable,
    msg::{self, Changed},
};

pub const START_TIMEOUT: Duration = Duration::from_secs(40);
pub const STEP_TIMEOUT: Duration = Duration::from_millis(3000);
/// How long a step's wants must keep holding, with nothing else happening.
pub const SETTLE: Duration = Duration::from_millis(200);
/// After this many failed steps in a row the rest are not run.
pub const GIVE_UP_AFTER: usize = 3;

/// The island's three elements, as the page labels them.
pub const FIRST: &str = "Bir";
pub const FIELD: &str = "Alan";
pub const LAST: &str = "İki";

/// The test window's one island, as the handover names it.
pub const ISLAND: &str = "island";

/// The ring every host builds for the test.
pub fn ring() -> Ring {
    let native = |name: &str| Stop::Native(name.into());
    Ring::new(
        vec![
            Region {
                name: "bar".into(),
                stops: vec![native("n1"), native("n2")],
            },
            Region {
                name: "pane".into(),
                stops: vec![Stop::island(ISLAND)],
            },
            Region {
                name: "foot".into(),
                stops: vec![native("n3")],
            },
        ],
        "n2",
    )
    .expect("the test ring is valid")
}

/// ⌘ on macOS, Ctrl elsewhere.
pub fn modifier(platform: Platform) -> &'static str {
    match platform {
        Platform::Mac => "cmd",
        Platform::Win | Platform::Linux => "ctrl",
    }
}

/// A chord neither built-in table binds: the test's "never reserved" chord.
pub fn unbound_chord(platform: Platform) -> String {
    format!("{}-b", modifier(platform))
}

/// What the host observed.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// The page sent `sys.ready`.
    PageReady,
    /// The host's window can take keys (it is the foreground window, has X focus, …).
    Keyboard { ok: bool, detail: String },
    /// An allowed non-`sys` message from the page.
    Page(Envelope),
    /// The native stop GPUI has focused now; `None` when it is none of them.
    NativeFocus(Option<String>),
    /// A key the native content got.
    NativeKey(String),
    /// An action of the key table ran.
    Ran { action: String, source: Source },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    /// An empty part of the island.
    Island,
    /// An empty part of the native top bar.
    NativeBar,
    /// The first native stop, n1.
    NativeStop,
}

/// What the test asks the host to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Drive {
    /// Press and release this chord as real input.
    Key(String),
    /// Put the pointer there, without a click.
    Pointer(Over),
    /// Click there with the left button.
    Click(Over),
    /// Post this envelope to the page.
    Post(Envelope),
}

/// What the host can do and observe; it changes what the script expects, and the report
/// repeats it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Caps {
    /// The host can move the pointer and click without a person (an X server of its own).
    /// Adds the two pointer checks and the four click checks.
    pub pointer: bool,
    /// The page's `focus.changed.has` can be observed. False only for the hidden macOS
    /// window: WebKit reports focus only in the key window, and that window is never key.
    pub page_has: bool,
    /// The host takes reserved chords before the web view (macOS, GPUI's
    /// `NativeView::reserve_action`), so the page never sees them and sends no `key.chord`.
    pub hook: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    Native(&'static str),
    /// The island, with the focused element's label.
    Island(&'static str),
    /// The island, with no element focused (a click on an empty part of the page).
    IslandBody,
}

/// What must hold when a step ends. Lists are complete: nothing more may have happened.
#[derive(Debug, Clone, Default)]
struct Want {
    place: Option<Place>,
    native_keys: Vec<String>,
    page_keys: Vec<String>,
    ran: Vec<(String, Source)>,
    value: Option<&'static str>,
    stale_leaves: u32,
    chords_unfocused: u32,
    chords_unreserved: u32,
}

#[derive(Debug, Clone)]
struct Step {
    name: String,
    drive: Drive,
    want: Want,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub pass: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// From the key press to the moment the step's wants were met.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub pass: bool,
    pub platform: &'static str,
    /// The key table the host ran with.
    pub keys: String,
    pub caps: Caps,
    /// How a reserved chord pressed in the island reached the app.
    pub reserved_path: &'static str,
    pub checks: Vec<Check>,
    pub start_ms: Option<f64>,
    pub keyboard: String,
    pub handover: Counts,
}

#[derive(Debug, Default)]
struct Seen {
    native_keys: Vec<String>,
    page_keys: Vec<String>,
    ran: Vec<(String, Source)>,
}

#[derive(Debug)]
enum Phase {
    Start,
    Step {
        i: usize,
        driven: Option<Instant>,
        met: Option<Instant>,
        deadline: Instant,
    },
    Done,
}

pub struct FocusTest {
    platform: Platform,
    keys: String,
    caps: Caps,
    steps: Vec<Step>,
    phase: Phase,
    started: Instant,
    start_deadline: Instant,
    start_ms: Option<f64>,
    ready: bool,
    keyboard: Option<(bool, String)>,
    native_focus: Option<String>,
    page: Changed,
    value: String,
    seen: Seen,
    counts: Counts,
    counts_at_step: Counts,
    checks: Vec<Check>,
    failed_in_a_row: usize,
    report: Option<Report>,
}

impl FocusTest {
    pub fn new(platform: Platform, table: &KeyTable, caps: Caps, now: Instant) -> Self {
        Self {
            platform,
            keys: table.name.clone(),
            caps,
            steps: script(platform, table, caps),
            phase: Phase::Start,
            started: now,
            start_deadline: now + START_TIMEOUT,
            start_ms: None,
            ready: false,
            keyboard: None,
            native_focus: None,
            page: Changed::default(),
            value: String::new(),
            seen: Seen::default(),
            counts: Counts::default(),
            counts_at_step: Counts::default(),
            checks: Vec::new(),
            failed_in_a_row: 0,
            report: None,
        }
    }

    pub fn finished(&self) -> Option<&Report> {
        self.report.as_ref()
    }

    /// The names of all checks, in order: the start check, then one per step.
    pub fn check_names(&self) -> Vec<String> {
        std::iter::once(START_CHECK.to_string())
            .chain(self.steps.iter().map(|s| s.name.clone()))
            .collect()
    }

    pub fn input(&mut self, input: Input) {
        match input {
            Input::PageReady => self.ready = true,
            Input::Keyboard { ok, detail } => self.keyboard = Some((ok, detail)),
            Input::NativeFocus(stop) => self.native_focus = stop,
            Input::NativeKey(chord) => self.seen.native_keys.push(chord),
            Input::Ran { action, source } => self.seen.ran.push((action, source)),
            Input::Page(env) => {
                let b = env.b.unwrap_or(Value::Null);
                match env.t.as_str() {
                    msg::CHANGED => {
                        if let Ok(changed) = serde_json::from_value(b) {
                            self.page = changed;
                        }
                    }
                    "probe.key" => {
                        if let Some(chord) = b["chord"].as_str() {
                            self.seen.page_keys.push(chord.into());
                        }
                    }
                    "probe.input" => {
                        if let Some(value) = b["value"].as_str() {
                            self.value = value.into();
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Call every few milliseconds with the handover's counters; do what comes back.
    pub fn tick(&mut self, now: Instant, counts: &Counts) -> Vec<Drive> {
        self.counts = counts.clone();
        let mut out = Vec::new();
        match self.phase {
            Phase::Done => {}
            Phase::Start => {
                let keyboard_ok = self.keyboard.as_ref().is_some_and(|(ok, _)| *ok);
                let at_first = self.native_focus.as_deref() == Some("n1");
                if self.ready && keyboard_ok && at_first {
                    self.start_ms = Some(ms(now.saturating_duration_since(self.started)));
                    self.check(START_CHECK, true, String::new(), self.start_ms);
                    self.begin(0, now);
                } else if now >= self.start_deadline {
                    let detail = format!(
                        "page ready: {}, keyboard: {:?}, native focus: {:?}",
                        self.ready, self.keyboard, self.native_focus
                    );
                    self.check(START_CHECK, false, detail, None);
                    self.finish("the test never started");
                }
            }
            Phase::Step {
                i,
                driven,
                met,
                deadline,
            } => {
                let Some(driven_at) = driven else {
                    out.push(self.steps[i].drive.clone());
                    self.phase = Phase::Step {
                        i,
                        driven: Some(now),
                        met,
                        deadline,
                    };
                    return out;
                };
                let holds = self.holds(&self.steps[i].want);
                let met = match (holds, met) {
                    (true, None) => Some(now),
                    (true, at) => at,
                    (false, _) => None,
                };
                if let Some(at) = met
                    && now.saturating_duration_since(at) >= SETTLE
                {
                    let took = ms(at.saturating_duration_since(driven_at));
                    let name = self.steps[i].name.clone();
                    self.check(&name, true, String::new(), Some(took));
                    self.failed_in_a_row = 0;
                    self.begin(i + 1, now);
                } else if now >= deadline {
                    let name = self.steps[i].name.clone();
                    let detail = self.mismatch(&self.steps[i].want);
                    self.check(&name, false, detail, None);
                    self.failed_in_a_row += 1;
                    if self.failed_in_a_row >= GIVE_UP_AFTER {
                        self.finish(&format!("not run: {GIVE_UP_AFTER} steps failed in a row"));
                    } else {
                        self.begin(i + 1, now);
                    }
                } else {
                    self.phase = Phase::Step {
                        i,
                        driven,
                        met,
                        deadline,
                    };
                }
            }
        }
        out
    }

    fn begin(&mut self, i: usize, now: Instant) {
        if i >= self.steps.len() {
            self.finish("");
            return;
        }
        self.seen = Seen::default();
        self.counts_at_step = self.counts.clone();
        self.phase = Phase::Step {
            i,
            driven: None,
            met: None,
            deadline: now + STEP_TIMEOUT,
        };
    }

    fn place(&self) -> Option<Place> {
        // The two sides must agree: a native stop is focused and the page says it does not
        // have the keyboard, or no native stop is focused and the page says it has it.
        let has = |want: bool| !self.caps.page_has || self.page.has == want;
        match &self.native_focus {
            Some(stop) if has(false) => ["n1", "n2", "n3"]
                .into_iter()
                .find(|n| n == stop)
                .map(Place::Native),
            None if has(true) => match self.page.label.as_deref() {
                None => Some(Place::IslandBody),
                Some(label) => [FIRST, FIELD, LAST]
                    .into_iter()
                    .find(|l| *l == label)
                    .map(Place::Island),
            },
            _ => None,
        }
    }

    fn holds(&self, want: &Want) -> bool {
        let c = &self.counts;
        let c0 = &self.counts_at_step;
        want.place
            .as_ref()
            .is_none_or(|p| self.place().as_ref() == Some(p))
            && self.seen.native_keys == want.native_keys
            && self.seen.page_keys == want.page_keys
            && self.seen.ran == want.ran
            && want.value.is_none_or(|v| self.value == v)
            && c.stale_leaves - c0.stale_leaves == want.stale_leaves
            && c.chords_unfocused - c0.chords_unfocused == want.chords_unfocused
            && c.chords_unreserved - c0.chords_unreserved == want.chords_unreserved
    }

    fn mismatch(&self, want: &Want) -> String {
        let c = &self.counts;
        let c0 = &self.counts_at_step;
        format!(
            "wanted place {:?}, native keys {:?}, page keys {:?}, ran {:?}, value {:?}, refused (stale leave, unfocused chord, unreserved chord) {:?}; \
             got native focus {:?}, page {{has: {}, label: {:?}, editable: {}}}, native keys {:?}, page keys {:?}, ran {:?}, value {:?}, refused {:?}",
            want.place,
            want.native_keys,
            want.page_keys,
            want.ran,
            want.value,
            (
                want.stale_leaves,
                want.chords_unfocused,
                want.chords_unreserved
            ),
            self.native_focus,
            self.page.has,
            self.page.label,
            self.page.editable,
            self.seen.native_keys,
            self.seen.page_keys,
            self.seen.ran,
            self.value,
            (
                c.stale_leaves - c0.stale_leaves,
                c.chords_unfocused - c0.chords_unfocused,
                c.chords_unreserved - c0.chords_unreserved
            ),
        )
    }

    fn check(&mut self, name: &str, pass: bool, detail: String, ms: Option<f64>) {
        self.checks.push(Check {
            name: name.into(),
            pass,
            detail,
            ms,
        });
    }

    /// Ends the test. Every step without a check yet fails with `why`.
    fn finish(&mut self, why: &str) {
        for step in self.steps.iter().skip(self.checks.len().saturating_sub(1)) {
            self.checks.push(Check {
                name: step.name.clone(),
                pass: false,
                detail: why.into(),
                ms: None,
            });
        }
        self.phase = Phase::Done;
        self.report = Some(Report {
            pass: self.checks.iter().all(|c| c.pass),
            platform: self.platform.as_str(),
            keys: self.keys.clone(),
            caps: self.caps,
            reserved_path: if self.caps.hook {
                "the host's hook before the web view (the page never sees the chord)"
            } else {
                "key.chord from the page"
            },
            checks: self.checks.clone(),
            start_ms: self.start_ms,
            keyboard: self
                .keyboard
                .as_ref()
                .map_or("never reported".into(), |(_, detail)| detail.clone()),
            handover: self.counts.clone(),
        });
    }
}

pub const START_CHECK: &str =
    "the page is ready, the window has the keyboard, native n1 is focused";

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

/// The steps for this platform and key table.
fn script(platform: Platform, table: &KeyTable, caps: Caps) -> Vec<Step> {
    use Place::{Island, Native};
    let pointer = caps.pointer;
    // Where a reserved chord pressed in the island comes from.
    let from_island = if caps.hook {
        Source::Hook
    } else {
        Source::Island
    };
    let m = modifier(platform);
    let palette = table
        .chord_for(platform, "palette.open")
        .expect("every key table binds palette.open")
        .to_string();
    let mut steps: Vec<Step> = Vec::new();
    let mut key = |name: &str, chord: &str, want: Want| {
        steps.push(Step {
            name: name.into(),
            drive: Drive::Key(chord.into()),
            want,
        })
    };
    let native_key = |chord: &str, place: Place| Want {
        place: Some(place),
        native_keys: vec![chord.into()],
        ..Want::default()
    };
    let page_key = |chord: &str, place: Place| Want {
        place: Some(place),
        page_keys: vec![chord.into()],
        ..Want::default()
    };
    let ran = |action: &str, source| vec![(action.to_string(), source)];

    key(
        "a key reaches the native stop n1",
        "x",
        native_key("x", Native("n1")),
    );
    key(
        "Tab: native n1 → native n2",
        "tab",
        native_key("tab", Native("n2")),
    );
    if pointer {
        key(
            "keys stay with the native stop while the pointer is over the island",
            "x",
            native_key("x", Native("n2")),
        );
    }
    key(
        "Tab: native n2 → island, first element (focus.enter first)",
        "tab",
        native_key("tab", Island(FIRST)),
    );
    key(
        "a key reaches the island",
        "x",
        page_key("x", Island(FIRST)),
    );
    key(
        "Tab inside the island: Bir → Alan",
        "tab",
        page_key("tab", Island(FIELD)),
    );
    key(
        "typing reaches the island's field",
        "a",
        Want {
            value: Some("a"),
            ..page_key("a", Island(FIELD))
        },
    );
    key(
        "the palette chord in the island runs palette.open once",
        &palette,
        Want {
            place: Some(Island(FIELD)),
            ran: ran("palette.open", from_island),
            value: Some("a"),
            ..Want::default()
        },
    );
    // Two chords the built-in tables disagree on, then one neither binds.
    for (name, chord) in [
        (
            "mod+J in the island follows the key table",
            format!("{m}-j"),
        ),
        (
            "mod+0 in the island follows the key table",
            format!("{m}-0"),
        ),
        (
            "an unbound chord stays in the page",
            unbound_chord(platform),
        ),
    ] {
        let want = match table.binding(platform, &chord) {
            Some(binding) if binding.island => Want {
                place: Some(Island(FIELD)),
                ran: ran(&binding.action, from_island),
                ..Want::default()
            },
            _ => page_key(&chord, Island(FIELD)),
        };
        key(name, &chord, want);
    }
    key(
        "Tab inside the island: Alan → İki",
        "tab",
        page_key("tab", Island(LAST)),
    );
    if pointer {
        key(
            "keys stay with the island while the pointer is over the native bar",
            "x",
            page_key("x", Island(LAST)),
        );
    }
    key(
        "Tab past the island's last element: focus.leave next → native n3",
        "tab",
        page_key("tab", Native("n3")),
    );
    key(
        "a key reaches the native stop n3",
        "x",
        native_key("x", Native("n3")),
    );
    key(
        "the palette chord at a native stop runs palette.open once",
        &palette,
        Want {
            ran: ran("palette.open", Source::Native),
            ..native_key(&palette, Native("n3"))
        },
    );
    key(
        "Shift+Tab: native n3 → island, last element (focus.enter last)",
        "shift-tab",
        native_key("shift-tab", Island(LAST)),
    );
    key(
        "Shift+Tab inside the island: İki → Alan",
        "shift-tab",
        page_key("shift-tab", Island(FIELD)),
    );
    key(
        "Shift+Tab inside the island: Alan → Bir",
        "shift-tab",
        page_key("shift-tab", Island(FIRST)),
    );
    key(
        "Shift+Tab before the island's first element: focus.leave prev → native n2",
        "shift-tab",
        page_key("shift-tab", Native("n2")),
    );
    key(
        "Tab: native n2 → island again",
        "tab",
        native_key("tab", Island(FIRST)),
    );
    key(
        "Tab inside the island: Bir → Alan again",
        "tab",
        page_key("tab", Island(FIELD)),
    );
    key(
        "F6 in the island: next region, native n3",
        "f6",
        Want {
            place: Some(Native("n3")),
            ran: ran(REGION_NEXT, from_island),
            ..Want::default()
        },
    );
    key(
        "F6 at n3 wraps to the first region, to the stop it had last (n2)",
        "f6",
        Want {
            ran: ran(REGION_NEXT, Source::Native),
            ..native_key("f6", Native("n2"))
        },
    );
    key(
        "F6 at n2: into the island, focus restored on Alan (focus.enter restore)",
        "f6",
        Want {
            ran: ran(REGION_NEXT, Source::Native),
            ..native_key("f6", Island(FIELD))
        },
    );
    // Shift+F6 is reserved in one built-in table and not in the other.
    let shift_f6_reserved = table.is_reserved(platform, "shift-f6");
    if shift_f6_reserved {
        key(
            "Shift+F6 in the island follows the key table",
            "shift-f6",
            Want {
                place: Some(Native("n2")),
                ran: ran(REGION_PREV, from_island),
                ..Want::default()
            },
        );
        key(
            "Tab: native n2 → island before Escape",
            "tab",
            native_key("tab", Island(FIRST)),
        );
    } else {
        key(
            "Shift+F6 in the island follows the key table",
            "shift-f6",
            page_key("shift-f6", Island(FIELD)),
        );
    }
    let in_island = if shift_f6_reserved { FIRST } else { FIELD };
    key(
        "Escape nobody used: focus.leave escape → the island's head, native n2",
        "escape",
        page_key("escape", Native("n2")),
    );
    key(
        "Shift+F6 at n2: previous region wraps to native n3",
        "shift-f6",
        Want {
            ran: ran(REGION_PREV, Source::Native),
            ..native_key("shift-f6", Native("n3"))
        },
    );
    key(
        "Shift+F6 at n3: into the island, focus restored",
        "shift-f6",
        Want {
            ran: ran(REGION_PREV, Source::Native),
            ..native_key("shift-f6", Island(in_island))
        },
    );
    let forge = |send: Value| {
        Drive::Post(Envelope::event(
            "probe.forge",
            Some(json!({ "send": send })),
        ))
    };
    steps.push(Step {
        name: "a key.chord for a chord the table does not reserve is refused".into(),
        drive: forge(
            json!([{"t": msg::CHORD, "b": {"chord": unbound_chord(platform), "repeat": false}}]),
        ),
        want: Want {
            place: Some(Island(in_island)),
            chords_unreserved: 1,
            ..Want::default()
        },
    });
    steps.push(Step {
        name: "F6 in the island: out to native n3 again".into(),
        drive: Drive::Key("f6".into()),
        want: Want {
            place: Some(Native("n3")),
            ran: ran(REGION_NEXT, from_island),
            ..Want::default()
        },
    });
    steps.push(Step {
        name: "a page without the keyboard cannot move focus or run a chord".into(),
        drive: forge(json!([
            {"t": msg::LEAVE, "b": {"dir": "next"}},
            {"t": msg::CHORD, "b": {"chord": palette, "repeat": false}},
        ])),
        want: Want {
            place: Some(Native("n3")),
            stale_leaves: 1,
            chords_unfocused: 1,
            ..Want::default()
        },
    });
    // Clicks: only where the host can click without a person.
    if pointer {
        let mut click = |name: &str, over: Over, place: Place| {
            steps.push(Step {
                name: name.into(),
                drive: Drive::Click(over),
                want: Want {
                    place: Some(place),
                    ..Want::default()
                },
            })
        };
        click(
            "a click in the island gives it the keyboard",
            Over::Island,
            Place::IslandBody,
        );
        click(
            "a click on a native stop takes the keyboard back",
            Over::NativeStop,
            Native("n1"),
        );
        let i = steps.len() - 1;
        steps.insert(
            i,
            Step {
                name: "a key reaches the island after the click".into(),
                drive: Drive::Key("x".into()),
                want: page_key("x", Place::IslandBody),
            },
        );
        steps.push(Step {
            name: "a key reaches the native stop after the click".into(),
            drive: Drive::Key("x".into()),
            want: native_key("x", Native("n1")),
        });
    }
    // The pointer moves go right before the two checks that need them.
    if pointer {
        let at = |steps: &[Step], name: &str| {
            steps
                .iter()
                .position(|s| s.name.starts_with(name))
                .expect("the pointer check is in the script")
        };
        for (before, over, name) in [
            (
                "keys stay with the native stop",
                Over::Island,
                "pointer moved over the island",
            ),
            (
                "keys stay with the island",
                Over::NativeBar,
                "pointer moved over the native bar",
            ),
        ] {
            let i = at(&steps, before);
            steps.insert(
                i,
                Step {
                    name: name.into(),
                    drive: Drive::Pointer(over),
                    want: Want::default(),
                },
            );
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(platform: Platform, table: &str, pointer: bool) -> Vec<String> {
        let table = KeyTable::builtin(table).unwrap();
        let caps = Caps {
            pointer,
            page_has: true,
            hook: platform == Platform::Mac,
        };
        FocusTest::new(platform, &table, caps, Instant::now()).check_names()
    }

    #[test]
    fn check_names_are_unique_and_the_same_for_every_os() {
        for table in ["plan03", "klavye"] {
            let linux = names(Platform::Linux, table, false);
            assert_eq!(linux, names(Platform::Mac, table, false));
            assert_eq!(linux, names(Platform::Win, table, false));
            let with_pointer = names(Platform::Linux, table, true);
            assert_eq!(with_pointer.len(), linux.len() + 8);
            for list in [&linux, &with_pointer] {
                let mut sorted = list.clone();
                sorted.sort();
                sorted.dedup();
                assert_eq!(sorted.len(), list.len(), "a check name is used twice");
            }
            let i = with_pointer
                .iter()
                .position(|n| n == "pointer moved over the island")
                .unwrap();
            assert!(with_pointer[i + 1].starts_with("keys stay with the native stop"));
        }
        // klavye reserves Shift+F6, so it needs one more Tab to be in the island for Escape.
        assert_eq!(
            names(Platform::Linux, "klavye", false).len(),
            names(Platform::Linux, "plan03", false).len() + 1
        );
    }

    #[test]
    fn a_test_that_never_starts_fails_every_check() {
        let table = KeyTable::builtin("plan03").unwrap();
        let t0 = Instant::now();
        let caps = Caps {
            pointer: false,
            page_has: true,
            hook: false,
        };
        let mut test = FocusTest::new(Platform::Linux, &table, caps, t0);
        assert!(
            test.tick(t0 + Duration::from_secs(1), &Counts::default())
                .is_empty()
        );
        assert!(test.finished().is_none());
        test.tick(t0 + START_TIMEOUT, &Counts::default());
        let report = test.finished().unwrap();
        assert!(!report.pass);
        assert_eq!(report.checks.len(), test.check_names().len());
        assert!(report.checks.iter().all(|c| !c.pass));
        assert_eq!(report.keyboard, "never reported");
    }
}
