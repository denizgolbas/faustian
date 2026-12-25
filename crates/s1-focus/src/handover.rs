//! Who has the keyboard, and where it goes next (plan/03-ui-stack-deep.md §4.6).
//!
//! The window is a ring of stops in Tab order, grouped into regions for F6. A stop is a native
//! element or the island. [`Handover`] is the host's side of the rule and has no GUI in it: a
//! host feeds it the keys its native content got, the island's `focus.*` and `key.*` messages
//! and the native focus changes a click made, and carries out the [`Effect`]s it returns.
//!
//! ```text
//!  native ── Tab ──► island (focus.enter {first}) ── Tab past the last ── focus.leave {next} ──► native
//!  native ◄── focus.leave {prev} ── Shift+Tab before the first ── island ◄── Shift+Tab (focus.enter {last}) ── native
//!  island ── Esc nobody used ── focus.leave {escape} ──► the island's head stop
//!  F6 / Shift+F6: next / previous region, to the stop that region had last (focus.enter {restore})
//! ```
//!
//! While the island has the keyboard, a reserved chord reaches the app in one of two ways.
//! Where the host sees no key at all (Linux, Windows as built here), the page sends it back as
//! `key.chord`. Where the host is offered keys before the web view (macOS: GPUI's
//! `NativeView::reserve_action`), the host takes it there and the page never sees it; that is
//! [`Source::Hook`]. A page can only ask: `focus.leave` and `key.chord` count only while the
//! island owns the keyboard, and `key.chord` only for a chord the key table reserves.

use s1_bridge::{envelope::Envelope, origin::Platform};
use serde::Serialize;
use serde_json::Value;

use crate::{
    chord::Chord,
    keymap::{Binding, KeyTable},
    msg::{self, Changed, Dir, Entry, KeyChord, Leave},
    mutate::{self, Mutation},
};

pub const REGION_NEXT: &str = "region.next";
pub const REGION_PREV: &str = "region.prev";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    Native(String),
    Island,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub name: String,
    pub stops: Vec<Stop>,
}

/// The window's stops in Tab order, by region, and the native stop Esc returns to from the
/// island (plan §4.6: "back to the pane head").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ring {
    regions: Vec<Region>,
    head: String,
    /// (region, stop) in Tab order.
    order: Vec<(usize, Stop)>,
}

impl Ring {
    /// One island, at least one native stop, no empty region, no name twice, and `head` one
    /// of the native stops.
    pub fn new(regions: Vec<Region>, head: &str) -> Result<Self, String> {
        let order: Vec<(usize, Stop)> = regions
            .iter()
            .enumerate()
            .flat_map(|(i, r)| r.stops.iter().cloned().map(move |s| (i, s)))
            .collect();
        if regions.iter().any(|r| r.stops.is_empty()) {
            return Err("a region has no stop".into());
        }
        if order.iter().filter(|(_, s)| *s == Stop::Island).count() != 1 {
            return Err("the ring needs exactly one island".into());
        }
        let natives: Vec<&str> = order
            .iter()
            .filter_map(|(_, s)| match s {
                Stop::Native(name) => Some(name.as_str()),
                Stop::Island => None,
            })
            .collect();
        if natives.is_empty() {
            return Err("the ring needs a native stop".into());
        }
        if (1..natives.len()).any(|i| natives[..i].contains(&natives[i])) {
            return Err("a native stop is named twice".into());
        }
        if !natives.contains(&head) {
            return Err(format!("the head stop {head:?} is not a native stop"));
        }
        Ok(Self {
            regions,
            head: head.into(),
            order,
        })
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// The native stops in Tab order.
    pub fn natives(&self) -> impl Iterator<Item = &str> {
        self.order.iter().filter_map(|(_, s)| match s {
            Stop::Native(name) => Some(name.as_str()),
            Stop::Island => None,
        })
    }

    fn position(&self, stop: &Stop) -> Option<usize> {
        self.order.iter().position(|(_, s)| s == stop)
    }
}

/// Which side has the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    Native(String),
    Island,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The key reached the native content.
    Native,
    /// The page sent it back as `key.chord`.
    Island,
    /// The island had the keyboard and the host took the key before the web view saw it.
    Hook,
}

/// What the host must do. In order.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Take the keyboard back from the web view (if it has it) and focus this native stop.
    FocusNative { stop: String },
    /// Clear the native focus, give the web view the keyboard, then post `focus.enter`.
    FocusIsland { entry: Entry },
    /// The island took the keyboard on its own (a click in it): clear the native focus.
    BlurNative,
    /// Run an action of the key table.
    Run {
        action: String,
        args: Option<Value>,
        chord: String,
        source: Source,
    },
}

/// What the handover refused or ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// `focus.leave` taken.
    pub leaves: u32,
    /// `focus.leave` from an island that did not own the keyboard.
    pub stale_leaves: u32,
    /// `key.chord` run.
    pub chords: u32,
    /// `key.chord` from an island that did not own the keyboard.
    pub chords_unfocused: u32,
    /// `key.chord` for a chord the key table does not reserve.
    pub chords_unreserved: u32,
    /// A `focus.*` or `key.*` body that did not parse.
    pub bad_bodies: u32,
    /// Reserved chords the host took before the web view while the island owned the keyboard.
    pub chords_hooked: u32,
    /// Other keys that reached the native content while the island owned the keyboard: on
    /// macOS the ones the web view left; anywhere else a key that went to the wrong side.
    pub native_keys_while_island: u32,
}

pub struct Handover {
    ring: Ring,
    table: KeyTable,
    platform: Platform,
    owner: Owner,
    /// The page's last `focus.changed`.
    page: Changed,
    /// Per region, the position (in Tab order) it had last.
    last_in_region: Vec<Option<usize>>,
    pub counts: Counts,
}

impl Handover {
    /// Starts with the first native stop as owner; [`Handover::start`] says so to the host.
    pub fn new(ring: Ring, table: KeyTable, platform: Platform) -> Self {
        let first = ring
            .natives()
            .next()
            .expect("a ring has a native stop")
            .to_string();
        let mut this = Self {
            last_in_region: vec![None; ring.regions.len()],
            ring,
            table,
            platform,
            owner: Owner::Native(first.clone()),
            page: Changed::default(),
            counts: Counts::default(),
        };
        this.remember(&Stop::Native(first));
        this
    }

    /// The effect that puts the keyboard where the handover starts.
    pub fn start(&self) -> Vec<Effect> {
        match &self.owner {
            Owner::Native(stop) => vec![Effect::FocusNative { stop: stop.clone() }],
            Owner::Island => vec![],
        }
    }

    pub fn owner(&self) -> &Owner {
        &self.owner
    }

    pub fn table(&self) -> &KeyTable {
        &self.table
    }

    pub fn ring(&self) -> &Ring {
        &self.ring
    }

    /// The page's last `focus.changed` (plan: "whether single-letter keys are safe").
    pub fn page_focus(&self) -> &Changed {
        &self.page
    }

    /// The reserved chords for `sys.init.reserved` and `key.reserved`.
    pub fn reserved(&self) -> Vec<String> {
        if mutate::on(Mutation::EmptyReserved) {
            return vec![];
        }
        let mut chords = self.table.reserved(self.platform);
        if mutate::on(Mutation::ReserveExtra) {
            chords.push(crate::test_run::unbound_chord(self.platform));
        }
        chords
    }

    /// A key the host got. With a native stop as owner, Tab and Shift+Tab move along the
    /// ring and a chord of the key table runs its action. With the island as owner, only a
    /// reserved chord is acted on (the host was offered it before the web view); any other key
    /// is one the web view left, and stays unused. Returns nothing for a key that is not the
    /// handover's.
    pub fn native_key(&mut self, chord: &Chord) -> Vec<Effect> {
        let text = chord.to_string();
        if self.owner == Owner::Island {
            return match self.table.binding(self.platform, &text).cloned() {
                Some(binding) if binding.island => {
                    self.counts.chords_hooked += 1;
                    self.run(&binding, text, Source::Hook)
                }
                _ => {
                    self.counts.native_keys_while_island += 1;
                    vec![]
                }
            };
        }
        match text.as_str() {
            "tab" => self.step(1),
            "shift-tab" => self.step(-1),
            _ => match self.table.binding(self.platform, &text).cloned() {
                Some(binding) => self.run(&binding, text, Source::Native),
                None => vec![],
            },
        }
    }

    /// An allowed non-`sys` message from the island. Only `focus.*` and `key.*` are looked at.
    pub fn page(&mut self, env: &Envelope) -> Vec<Effect> {
        match env.t.as_str() {
            msg::LEAVE => {
                let Some(Leave { dir }) = body(env) else {
                    self.counts.bad_bodies += 1;
                    return vec![];
                };
                if self.owner != Owner::Island {
                    self.counts.stale_leaves += 1;
                    return vec![];
                }
                if mutate::on(Mutation::NoLeave) {
                    return vec![];
                }
                self.counts.leaves += 1;
                match dir {
                    Dir::Next => self.step(1),
                    Dir::Prev => self.step(-1),
                    Dir::Escape => {
                        let head = Stop::Native(self.ring.head.clone());
                        let at = self.ring.position(&head).expect("the head is in the ring");
                        self.go(at, Entry::First)
                    }
                }
            }
            msg::CHANGED => {
                let Some(changed) = body::<Changed>(env) else {
                    self.counts.bad_bodies += 1;
                    return vec![];
                };
                let took = changed.has && !self.page.has && self.owner != Owner::Island;
                self.page = changed;
                if took {
                    // A click in the island, or the engine's own focus move.
                    self.owner = Owner::Island;
                    self.remember(&Stop::Island);
                    return vec![Effect::BlurNative];
                }
                vec![]
            }
            msg::CHORD => {
                let Some(KeyChord { chord, .. }) = body(env) else {
                    self.counts.bad_bodies += 1;
                    return vec![];
                };
                if self.owner != Owner::Island && !mutate::on(Mutation::TrustUnfocused) {
                    self.counts.chords_unfocused += 1;
                    return vec![];
                }
                match self.table.binding(self.platform, &chord).cloned() {
                    Some(binding) if binding.island => {
                        self.counts.chords += 1;
                        self.run(&binding, chord, Source::Island)
                    }
                    _ => {
                        self.counts.chords_unreserved += 1;
                        vec![]
                    }
                }
            }
            _ => vec![],
        }
    }

    /// The island loaded a new document (it said `sys.hello`): what the old one reported about
    /// its focus is gone. The owner stays; if it is the island, the new page is told where to
    /// put focus once it can listen, as after a reload in a browser.
    pub fn page_loaded(&mut self) -> Vec<Effect> {
        self.page = Changed::default();
        match self.owner {
            Owner::Island => vec![Effect::FocusIsland {
                entry: Entry::Restore,
            }],
            Owner::Native(_) => vec![],
        }
    }

    /// Gives the island the keyboard without a key press: a window that opens on its chat
    /// puts focus in the composer (`Entry::Composer`).
    pub fn focus_island(&mut self, entry: Entry) -> Vec<Effect> {
        let at = self
            .ring
            .position(&Stop::Island)
            .expect("a ring has an island");
        self.go(at, entry)
    }

    /// Replaces the ring when the window's native stops changed. The owner stays where it is
    /// if that stop still exists; an owner that is gone moves to the ring's head stop.
    pub fn set_ring(&mut self, ring: Ring) -> Vec<Effect> {
        self.ring = ring;
        self.last_in_region = vec![None; self.ring.regions.len()];
        let owner = match &self.owner {
            Owner::Native(name) => Stop::Native(name.clone()),
            Owner::Island => Stop::Island,
        };
        if self.ring.position(&owner).is_some() {
            self.remember(&owner);
            return vec![];
        }
        let head = Stop::Native(self.ring.head.clone());
        let at = self.ring.position(&head).expect("the head is in the ring");
        self.go(at, Entry::First)
    }

    /// The native focus moved to `stop` without the handover asking (a click on it).
    pub fn native_focused(&mut self, stop: &str) -> Vec<Effect> {
        let target = Stop::Native(stop.into());
        if self.owner == Owner::Native(stop.into()) || self.ring.position(&target).is_none() {
            return vec![];
        }
        let from_island = self.owner == Owner::Island;
        self.owner = Owner::Native(stop.into());
        self.remember(&target);
        if from_island {
            vec![Effect::FocusNative { stop: stop.into() }]
        } else {
            vec![]
        }
    }

    fn run(&mut self, binding: &Binding, chord: String, source: Source) -> Vec<Effect> {
        let mut out = vec![Effect::Run {
            action: binding.action.clone(),
            args: binding.args.clone(),
            chord,
            source,
        }];
        match binding.action.as_str() {
            REGION_NEXT => out.extend(self.region_step(1)),
            REGION_PREV => out.extend(self.region_step(-1)),
            _ => {}
        }
        out
    }

    fn here(&self) -> usize {
        let stop = match &self.owner {
            Owner::Native(name) => Stop::Native(name.clone()),
            Owner::Island => Stop::Island,
        };
        self.ring.position(&stop).expect("the owner is in the ring")
    }

    /// One stop along the ring, wrapping.
    fn step(&mut self, by: isize) -> Vec<Effect> {
        let n = self.ring.order.len() as isize;
        let at = (self.here() as isize + by).rem_euclid(n) as usize;
        self.go(at, if by > 0 { Entry::First } else { Entry::Last })
    }

    /// One region along, wrapping, to the stop that region had last (its first otherwise).
    fn region_step(&mut self, by: isize) -> Vec<Effect> {
        if mutate::on(Mutation::RegionIsStop) {
            return self.step(by);
        }
        let n = self.ring.regions.len() as isize;
        let region = (self.ring.order[self.here()].0 as isize + by).rem_euclid(n) as usize;
        let first = self
            .ring
            .order
            .iter()
            .position(|(r, _)| *r == region)
            .expect("no region is empty");
        self.go(self.last_in_region[region].unwrap_or(first), Entry::Restore)
    }

    fn go(&mut self, at: usize, entry: Entry) -> Vec<Effect> {
        let stop = self.ring.order[at].1.clone();
        self.remember(&stop);
        match stop {
            Stop::Native(name) => {
                self.owner = Owner::Native(name.clone());
                vec![Effect::FocusNative { stop: name }]
            }
            Stop::Island => {
                self.owner = Owner::Island;
                vec![Effect::FocusIsland { entry }]
            }
        }
    }

    fn remember(&mut self, stop: &Stop) {
        if let Some(at) = self.ring.position(stop) {
            let region = self.ring.order[at].0;
            self.last_in_region[region] = Some(at);
        }
    }
}

fn body<T: serde::de::DeserializeOwned>(env: &Envelope) -> Option<T> {
    serde_json::from_value(env.b.clone().unwrap_or(Value::Null)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn native(name: &str) -> Stop {
        Stop::Native(name.into())
    }

    fn ring() -> Ring {
        Ring::new(
            vec![
                Region {
                    name: "bar".into(),
                    stops: vec![native("n1"), native("n2")],
                },
                Region {
                    name: "pane".into(),
                    stops: vec![Stop::Island],
                },
                Region {
                    name: "foot".into(),
                    stops: vec![native("n3")],
                },
            ],
            "n2",
        )
        .unwrap()
    }

    fn handover(table: &str) -> Handover {
        Handover::new(ring(), KeyTable::builtin(table).unwrap(), Platform::Linux)
    }

    fn key(h: &mut Handover, chord: &str) -> Vec<Effect> {
        h.native_key(&Chord::parse(chord).unwrap())
    }

    fn page(h: &mut Handover, t: &str, b: Value) -> Vec<Effect> {
        h.page(&Envelope::event(t, Some(b)))
    }

    fn to_native(stop: &str) -> Vec<Effect> {
        vec![Effect::FocusNative { stop: stop.into() }]
    }

    fn to_island(entry: Entry) -> Vec<Effect> {
        vec![Effect::FocusIsland { entry }]
    }

    #[test]
    fn a_ring_is_checked() {
        let one = |stops: Vec<Stop>| {
            vec![Region {
                name: "r".into(),
                stops,
            }]
        };
        assert!(Ring::new(one(vec![native("a"), Stop::Island]), "a").is_ok());
        for (regions, head) in [
            (one(vec![native("a")]), "a"),
            (one(vec![Stop::Island]), "a"),
            (one(vec![native("a"), Stop::Island, Stop::Island]), "a"),
            (one(vec![native("a"), native("a"), Stop::Island]), "a"),
            (one(vec![native("a"), Stop::Island]), "b"),
            (
                vec![
                    Region {
                        name: "r".into(),
                        stops: vec![native("a"), Stop::Island],
                    },
                    Region {
                        name: "e".into(),
                        stops: vec![],
                    },
                ],
                "a",
            ),
        ] {
            assert!(Ring::new(regions, head).is_err());
        }
        assert_eq!(ring().natives().collect::<Vec<_>>(), ["n1", "n2", "n3"]);
    }

    #[test]
    fn tab_goes_native_island_native_and_wraps() {
        let mut h = handover("plan03");
        assert_eq!(h.start(), to_native("n1"));
        assert_eq!(key(&mut h, "tab"), to_native("n2"));
        assert_eq!(key(&mut h, "tab"), to_island(Entry::First));
        assert_eq!(*h.owner(), Owner::Island);
        // The island owns the keyboard: a key that still reaches the host is not acted on,
        // unless the key table reserves it (the host's hook before the web view).
        assert_eq!(key(&mut h, "tab"), vec![]);
        assert_eq!(key(&mut h, "ctrl-j"), vec![]);
        assert_eq!(h.counts.native_keys_while_island, 2);
        assert_eq!(
            key(&mut h, "ctrl-k"),
            vec![Effect::Run {
                action: "palette.open".into(),
                args: None,
                chord: "ctrl-k".into(),
                source: Source::Hook
            }]
        );
        assert_eq!(
            (h.counts.chords_hooked, *h.owner() == Owner::Island),
            (1, true)
        );
        assert_eq!(
            page(&mut h, msg::LEAVE, json!({"dir": "next"})),
            to_native("n3")
        );
        assert_eq!(key(&mut h, "tab"), to_native("n1"));
        assert_eq!(key(&mut h, "shift-tab"), to_native("n3"));
        assert_eq!(key(&mut h, "shift-tab"), to_island(Entry::Last));
        assert_eq!(
            page(&mut h, msg::LEAVE, json!({"dir": "prev"})),
            to_native("n2")
        );
        assert_eq!(h.counts.leaves, 2);
    }

    #[test]
    fn escape_goes_to_the_islands_head() {
        let mut h = handover("klavye");
        key(&mut h, "shift-tab");
        assert_eq!(key(&mut h, "shift-tab"), to_island(Entry::Last));
        assert_eq!(
            page(&mut h, msg::LEAVE, json!({"dir": "escape"})),
            to_native("n2")
        );
        // Escape is no binding: in the native content it is not the handover's key.
        assert_eq!(key(&mut h, "escape"), vec![]);
    }

    #[test]
    fn a_page_that_does_not_own_the_keyboard_cannot_move_it() {
        let mut h = handover("klavye");
        assert_eq!(page(&mut h, msg::LEAVE, json!({"dir": "next"})), vec![]);
        assert_eq!(
            page(
                &mut h,
                msg::CHORD,
                json!({"chord": "ctrl-k", "repeat": false})
            ),
            vec![]
        );
        assert_eq!(*h.owner(), Owner::Native("n1".into()));
        assert_eq!((h.counts.stale_leaves, h.counts.chords_unfocused), (1, 1));
        assert_eq!(page(&mut h, msg::LEAVE, json!({"dir": "sideways"})), vec![]);
        assert_eq!(page(&mut h, msg::CHORD, json!({})), vec![]);
        assert_eq!(page(&mut h, msg::CHANGED, json!({"has": "yes"})), vec![]);
        assert_eq!(h.counts.bad_bodies, 3);
        assert_eq!(page(&mut h, "probe.key", json!({"chord": "x"})), vec![]);
    }

    #[test]
    fn reserved_chords_run_from_the_island_and_only_those() {
        let mut h = handover("plan03");
        key(&mut h, "tab");
        key(&mut h, "tab");
        let run = page(
            &mut h,
            msg::CHORD,
            json!({"chord": "ctrl-k", "repeat": false}),
        );
        assert_eq!(
            run,
            vec![Effect::Run {
                action: "palette.open".into(),
                args: None,
                chord: "ctrl-k".into(),
                source: Source::Island
            }]
        );
        assert_eq!(*h.owner(), Owner::Island);
        // Bound but not reserved (plan03), not bound at all, not even a chord, the macOS spelling.
        for chord in ["ctrl-j", "ctrl-b", "K", "cmd-k"] {
            assert_eq!(
                page(&mut h, msg::CHORD, json!({"chord": chord})),
                vec![],
                "{chord}"
            );
        }
        assert_eq!((h.counts.chords, h.counts.chords_unreserved), (1, 4));
        // The same chord from the native content runs with the native source.
        page(&mut h, msg::LEAVE, json!({"dir": "next"}));
        assert_eq!(
            key(&mut h, "ctrl-j"),
            vec![Effect::Run {
                action: "chat.focusComposer".into(),
                args: None,
                chord: "ctrl-j".into(),
                source: Source::Native
            }]
        );
        assert_eq!(key(&mut h, "ctrl-b"), vec![]);
        // Arguments travel with the action.
        assert!(matches!(
            &key(&mut h, "ctrl-3")[..],
            [Effect::Run { action, args: Some(args), .. }] if action == "agent.goto" && args["index"] == 3
        ));
    }

    /// The table decides, not the code: Ctrl+J and Shift+F6 from the island under each table.
    #[test]
    fn the_key_table_decides_what_is_reserved() {
        for (table, j_runs, shift_f6_runs) in [("plan03", false, false), ("klavye", true, true)] {
            let mut h = handover(table);
            key(&mut h, "tab");
            key(&mut h, "tab");
            assert_eq!(
                !page(&mut h, msg::CHORD, json!({"chord": "ctrl-j"})).is_empty(),
                j_runs,
                "{table}"
            );
            assert_eq!(
                !page(&mut h, msg::CHORD, json!({"chord": "shift-f6"})).is_empty(),
                shift_f6_runs,
                "{table}"
            );
            assert_eq!(h.reserved().contains(&"ctrl-j".to_string()), j_runs);
            assert_eq!(
                h.reserved().contains(&"shift-f6".to_string()),
                shift_f6_runs
            );
            assert!(h.reserved().contains(&"f6".to_string()));
        }
    }

    #[test]
    fn f6_cycles_the_regions_and_returns_to_each_regions_last_stop() {
        let mut h = handover("klavye");
        key(&mut h, "tab"); // n2
        let f6 = |h: &mut Handover, source| match source {
            Source::Native | Source::Hook => key(h, "f6"),
            Source::Island => page(h, msg::CHORD, json!({"chord": "f6"})),
        };
        let moved = |effects: Vec<Effect>| effects.into_iter().nth(1).unwrap();
        assert_eq!(
            moved(f6(&mut h, Source::Native)),
            Effect::FocusIsland {
                entry: Entry::Restore
            }
        );
        assert_eq!(
            moved(f6(&mut h, Source::Island)),
            Effect::FocusNative { stop: "n3".into() }
        );
        // Wraps to the first region, to the stop it had last (n2), not to its first (n1).
        assert_eq!(
            moved(f6(&mut h, Source::Native)),
            Effect::FocusNative { stop: "n2".into() }
        );
        assert_eq!(
            moved(key(&mut h, "shift-f6")),
            Effect::FocusNative { stop: "n3".into() }
        );
        assert_eq!(
            moved(key(&mut h, "shift-f6")),
            Effect::FocusIsland {
                entry: Entry::Restore
            }
        );
        let back = page(&mut h, msg::CHORD, json!({"chord": "shift-f6"}));
        assert!(
            matches!(&back[0], Effect::Run { action, source: Source::Island, .. } if action == REGION_PREV)
        );
        assert_eq!(back[1], Effect::FocusNative { stop: "n2".into() });
        // The same from a host that is offered the key before the web view.
        assert_eq!(
            moved(f6(&mut h, Source::Native)),
            Effect::FocusIsland {
                entry: Entry::Restore
            }
        );
        let out = f6(&mut h, Source::Hook);
        assert!(
            matches!(&out[0], Effect::Run { action, source: Source::Hook, .. } if action == REGION_NEXT)
        );
        assert_eq!(out[1], Effect::FocusNative { stop: "n3".into() });
    }

    #[test]
    fn a_new_document_forgets_the_old_ones_focus_report() {
        let mut h = handover("plan03");
        assert_eq!(h.page_loaded(), vec![]);
        page(
            &mut h,
            msg::CHANGED,
            json!({"has": true, "editable": true, "label": "Alan"}),
        );
        assert!(h.page_focus().has && *h.owner() == Owner::Island);
        // The island reloads while it has the keyboard: the new page is told to take focus.
        assert_eq!(h.page_loaded(), to_island(Entry::Restore));
        assert_eq!(*h.page_focus(), Changed::default());
        assert_eq!(*h.owner(), Owner::Island);
    }

    #[test]
    fn the_island_can_be_given_the_keyboard_and_the_ring_replaced() {
        let mut h = handover("klavye");
        assert_eq!(h.focus_island(Entry::Composer), to_island(Entry::Composer));
        assert_eq!(*h.owner(), Owner::Island);
        // A ring with other native stops: the island keeps the keyboard.
        let small = Ring::new(
            vec![
                Region {
                    name: "bar".into(),
                    stops: vec![native("title")],
                },
                Region {
                    name: "pane".into(),
                    stops: vec![Stop::Island],
                },
            ],
            "title",
        )
        .unwrap();
        assert_eq!(h.set_ring(small.clone()), vec![]);
        assert_eq!(
            page(&mut h, msg::LEAVE, json!({"dir": "next"})),
            to_native("title")
        );
        // The owner's stop goes away: the head takes over. A stop that stays keeps it.
        assert_eq!(h.set_ring(ring()), to_native("n2"));
        assert_eq!(h.set_ring(ring()), vec![]);
        assert_eq!(key(&mut h, "tab"), to_island(Entry::First));
        assert_eq!(h.set_ring(small), vec![]);
        assert_eq!(*h.owner(), Owner::Island);
    }

    #[test]
    fn a_click_moves_the_owner_without_a_key() {
        let mut h = handover("plan03");
        // A click in the island: the page reports it has the keyboard.
        assert_eq!(
            page(
                &mut h,
                msg::CHANGED,
                json!({"has": true, "editable": true, "role": "textbox", "label": "Alan"})
            ),
            vec![Effect::BlurNative]
        );
        assert_eq!(*h.owner(), Owner::Island);
        assert!(h.page_focus().editable);
        // Moving inside the page changes nothing for the host.
        assert_eq!(
            page(
                &mut h,
                msg::CHANGED,
                json!({"has": true, "editable": false})
            ),
            vec![]
        );
        // A click on a native stop: the keyboard must come back from the web view.
        assert_eq!(h.native_focused("n3"), to_native("n3"));
        assert_eq!(
            page(
                &mut h,
                msg::CHANGED,
                json!({"has": false, "editable": false})
            ),
            vec![]
        );
        assert_eq!(*h.owner(), Owner::Native("n3".into()));
        // Native to native, the same stop again, an unknown stop: nothing to do.
        assert_eq!(h.native_focused("n1"), vec![]);
        assert_eq!(h.native_focused("n1"), vec![]);
        assert_eq!(h.native_focused("nope"), vec![]);
        assert_eq!(*h.owner(), Owner::Native("n1".into()));
        // F6 from the first region goes to the island's region.
        assert_eq!(
            key(&mut h, "f6")[1],
            Effect::FocusIsland {
                entry: Entry::Restore
            }
        );
    }
}
