//! Who has the keyboard, and where it goes next (plan/03-ui-stack-deep.md §4.6).
//!
//! The window is a ring of stops in Tab order, grouped into regions for F6. A stop is a native
//! element, an island, or one part of an island's page (a page that told `focus.js` its parts:
//! a list, a header; the host then orders them among the other stops). [`Handover`] is the host's side of the rule and has no GUI in it: a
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

use std::collections::HashMap;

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
/// In the pages' reserved chords while a sequence waits for its next key: the page sends
/// every key (focus.js), whatever it is, so that any key ends the wait as in VS Code.
pub const ANY_KEY: &str = "*";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    Native(String),
    /// An island, or with `part` one part of its page.
    Island {
        island: String,
        part: Option<String>,
    },
}

impl Stop {
    /// A whole island.
    pub fn island(island: &str) -> Self {
        Stop::Island {
            island: island.into(),
            part: None,
        }
    }

    /// One part of an island's page.
    pub fn part(island: &str, part: &str) -> Self {
        Stop::Island {
            island: island.into(),
            part: Some(part.into()),
        }
    }

    /// The island this stop is, or is a part of.
    pub fn on_island(&self) -> Option<&str> {
        match self {
            Stop::Native(_) => None,
            Stop::Island { island, .. } => Some(island),
        }
    }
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
    /// Per region, the position F6 goes to when the region had no stop yet (its first otherwise).
    homes: Vec<Option<usize>>,
}

impl Ring {
    /// At least one island stop and one native stop, no empty region, no stop twice, and
    /// `head` one of the native stops.
    pub fn new(regions: Vec<Region>, head: &str) -> Result<Self, String> {
        let order: Vec<(usize, Stop)> = regions
            .iter()
            .enumerate()
            .flat_map(|(i, r)| r.stops.iter().cloned().map(move |s| (i, s)))
            .collect();
        if regions.iter().any(|r| r.stops.is_empty()) {
            return Err("a region has no stop".into());
        }
        if !order.iter().any(|(_, s)| s.on_island().is_some()) {
            return Err("the ring needs an island".into());
        }
        if (1..order.len()).any(|i| order[..i].iter().any(|(_, s)| *s == order[i].1)) {
            return Err("a stop is in the ring twice".into());
        }
        let natives: Vec<&str> = order
            .iter()
            .filter_map(|(_, s)| match s {
                Stop::Native(name) => Some(name.as_str()),
                Stop::Island { .. } => None,
            })
            .collect();
        if natives.is_empty() {
            return Err("the ring needs a native stop".into());
        }
        if !natives.contains(&head) {
            return Err(format!("the head stop {head:?} is not a native stop"));
        }
        Ok(Self {
            homes: vec![None; regions.len()],
            regions,
            head: head.into(),
            order,
        })
    }

    /// Makes `stop` the one F6 goes to in its region while the region had no stop yet (a chat
    /// column is entered in the chat, not in the header above it).
    pub fn with_home(mut self, stop: &Stop) -> Self {
        if let Some(at) = self.position(stop) {
            self.homes[self.order[at].0] = Some(at);
        }
        self
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// The native stops in Tab order.
    pub fn natives(&self) -> impl Iterator<Item = &str> {
        self.order.iter().filter_map(|(_, s)| match s {
            Stop::Native(name) => Some(name.as_str()),
            Stop::Island { .. } => None,
        })
    }

    /// The stops that are `island` or parts of it, in Tab order.
    pub fn on_island<'a>(&'a self, island: &'a str) -> impl Iterator<Item = &'a Stop> {
        self.order
            .iter()
            .map(|(_, s)| s)
            .filter(move |s| s.on_island() == Some(island))
    }

    fn position(&self, stop: &Stop) -> Option<usize> {
        self.order.iter().position(|(_, s)| s == stop)
    }
}

/// The stop that has the keyboard.
pub type Owner = Stop;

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
    /// Clear the native focus, give this island's web view the keyboard, then post it
    /// `focus.enter` with `entry` and `part`.
    FocusIsland {
        island: String,
        part: Option<String>,
        entry: Entry,
    },
    /// The island took the keyboard on its own (a click in it): clear the native focus.
    BlurNative,
    /// Run an action of the key table.
    Run {
        action: String,
        args: Option<Value>,
        chord: String,
        source: Source,
    },
    /// A chord that starts a sequence was pressed (⌘K of ⌘K ⌘←), `waiting`, or the next key
    /// ended the wait. Either way the pages' reserved chords changed ([`Handover::reserved`]:
    /// [`ANY_KEY`] while waiting): post them `key.reserved` again.
    Sequel { waiting: bool },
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
    /// Each island page's last `focus.changed`.
    pages: HashMap<String, Changed>,
    /// What [`Handover::page_focus`] says of an island that reported nothing.
    silent: Changed,
    /// Per region, the position (in Tab order) it had last.
    last_in_region: Vec<Option<usize>>,
    /// The first chord of a sequence, while the next key decides (plan/03 §3.5's ⌘K rule: the
    /// palette opens at once, a second key that completes a chord runs it). No timeout, as in
    /// VS Code: the next key ends the wait, whatever it is.
    pending: Option<String>,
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
            pages: HashMap::new(),
            silent: Changed::default(),
            pending: None,
            counts: Counts::default(),
        };
        this.remember(&Stop::Native(first));
        this
    }

    /// The effect that puts the keyboard where the handover starts.
    pub fn start(&self) -> Vec<Effect> {
        match &self.owner {
            Owner::Native(stop) => vec![Effect::FocusNative { stop: stop.clone() }],
            Owner::Island { .. } => vec![],
        }
    }

    pub fn owner(&self) -> &Owner {
        &self.owner
    }

    pub fn table(&self) -> &KeyTable {
        &self.table
    }

    /// Puts another key table in force (the user's keymap.json changed). A sequence waiting
    /// on the old one ends. The host posts the pages the new reserved chords.
    pub fn set_table(&mut self, table: KeyTable) {
        self.table = table;
        self.pending = None;
    }

    /// The first chord of the sequence the handover waits on, if any.
    pub fn pending(&self) -> Option<&str> {
        self.pending.as_deref()
    }

    pub fn ring(&self) -> &Ring {
        &self.ring
    }

    /// The last `focus.changed` of `island`'s page (plan: "whether single-letter keys are
    /// safe").
    pub fn page_focus(&self, island: &str) -> &Changed {
        self.pages.get(island).unwrap_or(&self.silent)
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
        if self.pending.is_some() {
            chords.push(ANY_KEY.into());
        }
        chords
    }

    /// A key the host got. With a native stop as owner, Tab and Shift+Tab move along the
    /// ring and a chord of the key table runs its action. With an island as owner, only a
    /// reserved chord is acted on (the host was offered it before the web view); any other key
    /// is one the web view left, and stays unused. Returns nothing for a key that is not the
    /// handover's.
    pub fn native_key(&mut self, chord: &Chord) -> Vec<Effect> {
        let text = chord.to_string();
        if self.pending.is_some() {
            let source = if self.owner.on_island().is_some() {
                Source::Hook
            } else {
                Source::Native
            };
            return self.sequel(text, source);
        }
        if self.owner.on_island().is_some() {
            return match self.table.binding(self.platform, &text).cloned() {
                Some(binding) if binding.island => {
                    self.counts.chords_hooked += 1;
                    let mut out = self.run(&binding, text.clone(), Source::Hook);
                    out.extend(self.wait(text));
                    out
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
            _ => {
                let mut out = match self.table.binding(self.platform, &text).cloned() {
                    Some(binding) => self.run(&binding, text.clone(), Source::Native),
                    None => vec![],
                };
                out.extend(self.wait(text));
                out
            }
        }
    }

    /// An allowed non-`sys` message from `island`'s page. Only `focus.*` and `key.*` are
    /// looked at.
    pub fn page(&mut self, island: &str, env: &Envelope) -> Vec<Effect> {
        let owns = self.owner.on_island() == Some(island);
        match env.t.as_str() {
            msg::LEAVE => {
                let Some(Leave { dir, part }) = body(env) else {
                    self.counts.bad_bodies += 1;
                    return vec![];
                };
                if !owns {
                    self.counts.stale_leaves += 1;
                    return vec![];
                }
                if mutate::on(Mutation::NoLeave) {
                    return vec![];
                }
                self.counts.leaves += 1;
                // The part Tab left is where the step starts, if focus moved inside the page
                // since the host last heard.
                if let Some(part) = part {
                    let left = Stop::part(island, &part);
                    if self.ring.position(&left).is_some() {
                        self.remember(&left);
                        self.owner = left;
                    }
                }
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
                let had = self.page_focus(island).has;
                let named = changed
                    .part
                    .as_deref()
                    .map(|part| Stop::part(island, part))
                    .filter(|stop| self.ring.position(stop).is_some());
                let has = changed.has;
                self.pages.insert(island.to_string(), changed);
                if !has {
                    return vec![];
                }
                if owns {
                    // Focus moved inside the page, perhaps into another of its parts.
                    if let Some(stop) = named {
                        self.remember(&stop);
                        self.owner = stop;
                    }
                    return vec![];
                }
                let Some(stop) = named.or_else(|| self.ring.on_island(island).next().cloned())
                else {
                    return vec![];
                };
                if had {
                    return vec![];
                }
                // A click in the island, or the engine's own focus move.
                self.remember(&stop);
                self.owner = stop;
                vec![Effect::BlurNative]
            }
            msg::CHORD => {
                let Some(KeyChord { chord, .. }) = body(env) else {
                    self.counts.bad_bodies += 1;
                    return vec![];
                };
                if !owns && !mutate::on(Mutation::TrustUnfocused) {
                    self.counts.chords_unfocused += 1;
                    return vec![];
                }
                if self.pending.is_some() {
                    self.counts.chords += 1;
                    return self.sequel(chord, Source::Island);
                }
                match self.table.binding(self.platform, &chord).cloned() {
                    Some(binding) if binding.island => {
                        self.counts.chords += 1;
                        let mut out = self.run(&binding, chord.clone(), Source::Island);
                        out.extend(self.wait(chord));
                        out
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

    /// `island` loaded a new document (it said `sys.hello`): what the old one reported about
    /// its focus is gone. The owner stays; if it is this island, the new page is told where to
    /// put focus once it can listen, as after a reload in a browser.
    pub fn page_loaded(&mut self, island: &str) -> Vec<Effect> {
        self.pages.remove(island);
        match &self.owner {
            Owner::Island { island: i, part } if i == island => vec![Effect::FocusIsland {
                island: i.clone(),
                part: part.clone(),
                entry: Entry::Restore,
            }],
            _ => vec![],
        }
    }

    /// Gives an island stop the keyboard without a key press: a window that opens on its chat
    /// puts focus in the composer (`Entry::Composer`). Nothing for a stop the ring has not.
    pub fn focus_stop(&mut self, stop: &Stop, entry: Entry) -> Vec<Effect> {
        match self.ring.position(stop) {
            Some(at) => self.go(at, entry),
            None => vec![],
        }
    }

    /// Replaces the ring when the window's stops changed. The owner stays where it is if that
    /// stop still exists; an owner that is gone moves to the ring's head stop (to another stop
    /// of its island, if it was a part of a page that still has one).
    pub fn set_ring(&mut self, ring: Ring) -> Vec<Effect> {
        self.ring = ring;
        self.last_in_region = vec![None; self.ring.regions.len()];
        let owner = self.owner.clone();
        if self.ring.position(&owner).is_some() {
            self.remember(&owner);
            return vec![];
        }
        // The owner's part of a page went away but the page is still a stop: the keyboard stays
        // in that web view.
        let same_island = owner
            .on_island()
            .and_then(|island| self.ring.on_island(island).next().cloned());
        if let Some(stop) = same_island {
            self.remember(&stop);
            self.owner = stop;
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
        let from_island = self.owner.on_island().is_some();
        self.owner = Owner::Native(stop.into());
        self.remember(&target);
        if from_island {
            vec![Effect::FocusNative { stop: stop.into() }]
        } else {
            vec![]
        }
    }

    /// After `chord` ran (or not): if it starts a sequence, wait for the next key.
    fn wait(&mut self, chord: String) -> Vec<Effect> {
        if !self.table.starts_sequence(self.platform, &chord) {
            return vec![];
        }
        self.pending = Some(chord);
        vec![Effect::Sequel { waiting: true }]
    }

    /// The key after the first chord of a sequence: the sequence's binding runs if it has
    /// one. Else the wait ends and a chord bound alone does what it does then (reserved, from
    /// a page); another key (Escape, Tab, a letter) only ends the wait. VS Code drops that
    /// chord too; here a page may have given keys to its own program before it was told of
    /// the wait, so the wait may still be on when the person has gone on: ⌃` must still close
    /// the drawer.
    fn sequel(&mut self, chord: String, source: Source) -> Vec<Effect> {
        let first = self.pending.take().expect("a sequence is waiting");
        let keys = format!("{first} {chord}");
        let mut out = vec![Effect::Sequel { waiting: false }];
        if let Some(binding) = self.table.binding(self.platform, &keys).cloned() {
            out.extend(self.run(&binding, keys, source));
        } else if let Some(binding) = self.table.binding(self.platform, &chord).cloned()
            && (binding.island || source == Source::Native)
        {
            out.extend(self.run(&binding, chord.clone(), source));
            out.extend(self.wait(chord));
        }
        out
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
        self.ring
            .position(&self.owner)
            .expect("the owner is in the ring")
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
        let at = self.last_in_region[region]
            .or(self.ring.homes[region])
            .unwrap_or(first);
        self.go(at, Entry::Restore)
    }

    fn go(&mut self, at: usize, entry: Entry) -> Vec<Effect> {
        let stop = self.ring.order[at].1.clone();
        self.remember(&stop);
        match stop {
            Stop::Native(name) => {
                self.owner = Owner::Native(name.clone());
                vec![Effect::FocusNative { stop: name }]
            }
            Stop::Island { island, part } => {
                self.owner = Stop::Island {
                    island: island.clone(),
                    part: part.clone(),
                };
                vec![Effect::FocusIsland {
                    island,
                    part,
                    entry,
                }]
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

    const ISLAND: &str = "island";

    fn native(name: &str) -> Stop {
        Stop::Native(name.into())
    }

    fn island() -> Stop {
        Stop::island(ISLAND)
    }

    fn enter(entry: Entry) -> Effect {
        Effect::FocusIsland {
            island: ISLAND.into(),
            part: None,
            entry,
        }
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
                    stops: vec![island()],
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
        h.page(ISLAND, &Envelope::event(t, Some(b)))
    }

    fn to_native(stop: &str) -> Vec<Effect> {
        vec![Effect::FocusNative { stop: stop.into() }]
    }

    fn to_island(entry: Entry) -> Vec<Effect> {
        vec![enter(entry)]
    }

    #[test]
    fn a_ring_is_checked() {
        let one = |stops: Vec<Stop>| {
            vec![Region {
                name: "r".into(),
                stops,
            }]
        };
        assert!(Ring::new(one(vec![native("a"), island()]), "a").is_ok());
        for (regions, head) in [
            (one(vec![native("a")]), "a"),
            (one(vec![island()]), "a"),
            (one(vec![native("a"), island(), island()]), "a"),
            (one(vec![native("a"), native("a"), island()]), "a"),
            (one(vec![native("a"), island()]), "b"),
            (
                vec![
                    Region {
                        name: "r".into(),
                        stops: vec![native("a"), island()],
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
        assert_eq!(*h.owner(), island());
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
        assert_eq!((h.counts.chords_hooked, *h.owner() == island()), (1, true));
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
        assert_eq!(*h.owner(), island());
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

    /// ⌘K of ⌘K ⌘← runs at once (the palette opens); the next key, from the native content
    /// or the island, runs the sequence if it completes one and else only ends the wait. While
    /// it waits the pages send every key.
    #[test]
    fn a_sequence_runs_its_first_chord_and_waits_for_the_next_key() {
        let b = |action: &str, island| Binding {
            action: action.into(),
            args: None,
            island,
        };
        let mut t = KeyTable::empty("layers", "test");
        t.set(Platform::Linux, "ctrl-k", b("palette.open", true))
            .unwrap();
        t.set(Platform::Linux, "ctrl-k left", b("pane.focusPrev", false))
            .unwrap();
        t.set(Platform::Linux, "ctrl-j", b("chat.new", true))
            .unwrap();
        let mut h = Handover::new(ring(), t, Platform::Linux);
        let run = |action: &str, chord: &str, source| Effect::Run {
            action: action.into(),
            args: None,
            chord: chord.into(),
            source,
        };
        assert_eq!(h.reserved(), ["ctrl-j", "ctrl-k"]);
        // From the native content.
        assert_eq!(
            key(&mut h, "ctrl-k"),
            vec![
                run("palette.open", "ctrl-k", Source::Native),
                Effect::Sequel { waiting: true }
            ]
        );
        assert_eq!(h.pending(), Some("ctrl-k"));
        assert_eq!(h.reserved(), ["ctrl-j", "ctrl-k", ANY_KEY]);
        assert_eq!(
            key(&mut h, "left"),
            vec![
                Effect::Sequel { waiting: false },
                run("pane.focusPrev", "ctrl-k left", Source::Native)
            ]
        );
        assert_eq!((h.pending(), h.reserved().len()), (None, 2));
        // A key bound to nothing only ends the wait: Tab does not move. One bound alone runs
        // as itself; ⌘K again opens the palette again and waits again.
        let owner = h.owner().clone();
        key(&mut h, "ctrl-k");
        assert_eq!(key(&mut h, "tab"), vec![Effect::Sequel { waiting: false }]);
        assert_eq!(*h.owner(), owner);
        key(&mut h, "ctrl-k");
        assert_eq!(
            key(&mut h, "ctrl-j"),
            vec![
                Effect::Sequel { waiting: false },
                run("chat.new", "ctrl-j", Source::Native)
            ]
        );
        key(&mut h, "ctrl-k");
        assert_eq!(
            key(&mut h, "ctrl-k"),
            vec![
                Effect::Sequel { waiting: false },
                run("palette.open", "ctrl-k", Source::Native),
                Effect::Sequel { waiting: true }
            ]
        );
        key(&mut h, "escape");
        // From the island: the page sends the next key, whatever it is.
        key(&mut h, "tab");
        key(&mut h, "tab");
        assert_eq!(*h.owner(), island());
        let chord = |h: &mut Handover, chord: &str| page(h, msg::CHORD, json!({ "chord": chord }));
        assert_eq!(
            chord(&mut h, "ctrl-k"),
            vec![
                run("palette.open", "ctrl-k", Source::Island),
                Effect::Sequel { waiting: true }
            ]
        );
        assert_eq!(
            chord(&mut h, "left"),
            vec![
                Effect::Sequel { waiting: false },
                run("pane.focusPrev", "ctrl-k left", Source::Island)
            ]
        );
        assert_eq!(chord(&mut h, "left"), vec![]);
        chord(&mut h, "ctrl-k");
        assert_eq!(
            chord(&mut h, "escape"),
            vec![Effect::Sequel { waiting: false }]
        );
        // A key the island's web view left to the app (the hook) completes it too.
        chord(&mut h, "ctrl-k");
        assert_eq!(
            key(&mut h, "left"),
            vec![
                Effect::Sequel { waiting: false },
                run("pane.focusPrev", "ctrl-k left", Source::Hook)
            ]
        );
        // A new table ends the wait.
        chord(&mut h, "ctrl-k");
        h.set_table(KeyTable::empty("none", "test"));
        assert_eq!((h.pending(), h.reserved()), (None, vec![]));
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
        assert_eq!(moved(f6(&mut h, Source::Native)), enter(Entry::Restore));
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
        assert_eq!(moved(key(&mut h, "shift-f6")), enter(Entry::Restore));
        let back = page(&mut h, msg::CHORD, json!({"chord": "shift-f6"}));
        assert!(
            matches!(&back[0], Effect::Run { action, source: Source::Island, .. } if action == REGION_PREV)
        );
        assert_eq!(back[1], Effect::FocusNative { stop: "n2".into() });
        // The same from a host that is offered the key before the web view.
        assert_eq!(moved(f6(&mut h, Source::Native)), enter(Entry::Restore));
        let out = f6(&mut h, Source::Hook);
        assert!(
            matches!(&out[0], Effect::Run { action, source: Source::Hook, .. } if action == REGION_NEXT)
        );
        assert_eq!(out[1], Effect::FocusNative { stop: "n3".into() });
    }

    #[test]
    fn a_new_document_forgets_the_old_ones_focus_report() {
        let mut h = handover("plan03");
        assert_eq!(h.page_loaded(ISLAND), vec![]);
        page(
            &mut h,
            msg::CHANGED,
            json!({"has": true, "editable": true, "label": "Alan"}),
        );
        assert!(h.page_focus(ISLAND).has && *h.owner() == island());
        // The island reloads while it has the keyboard: the new page is told to take focus.
        assert_eq!(h.page_loaded(ISLAND), to_island(Entry::Restore));
        assert_eq!(*h.page_focus(ISLAND), Changed::default());
        assert_eq!(*h.owner(), island());
    }

    #[test]
    fn the_island_can_be_given_the_keyboard_and_the_ring_replaced() {
        let mut h = handover("klavye");
        assert_eq!(
            h.focus_stop(&island(), Entry::Composer),
            to_island(Entry::Composer)
        );
        assert_eq!(*h.owner(), island());
        // A ring with other native stops: the island keeps the keyboard.
        let small = Ring::new(
            vec![
                Region {
                    name: "bar".into(),
                    stops: vec![native("title")],
                },
                Region {
                    name: "pane".into(),
                    stops: vec![island()],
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
        assert_eq!(*h.owner(), island());
    }

    /// A window with two islands, one of them a page in parts: the bar, the list (a part of
    /// the shell page), then the chat column: the header (another part of that page) and the
    /// chat island.
    #[test]
    fn two_islands_and_a_page_in_parts() {
        let chat = Stop::island("chat");
        let window = Ring::new(
            vec![
                Region {
                    name: "bar".into(),
                    stops: vec![native("title")],
                },
                Region {
                    name: "list".into(),
                    stops: vec![Stop::part("shell", "list")],
                },
                Region {
                    name: "chat".into(),
                    stops: vec![Stop::part("shell", "head"), chat.clone()],
                },
            ],
            "title",
        )
        .unwrap()
        .with_home(&chat);
        let mut h = Handover::new(
            window,
            KeyTable::builtin("klavye").unwrap(),
            Platform::Linux,
        );
        let at = |island: &str, part: Option<&str>, entry| Effect::FocusIsland {
            island: island.into(),
            part: part.map(str::to_string),
            entry,
        };
        let say = |h: &mut Handover, island: &str, t: &str, b: Value| {
            h.page(island, &Envelope::event(t, Some(b)))
        };
        // Tab: the title, the list, the header (the same page again), the chat, the title.
        assert_eq!(
            key(&mut h, "tab"),
            [at("shell", Some("list"), Entry::First)]
        );
        assert_eq!(
            say(
                &mut h,
                "shell",
                msg::LEAVE,
                json!({"dir": "next", "part": "list"})
            ),
            [at("shell", Some("head"), Entry::First)]
        );
        // The other island does not own the keyboard: its leave is stale.
        assert_eq!(
            say(&mut h, "chat", msg::LEAVE, json!({"dir": "next"})),
            vec![]
        );
        assert_eq!(h.counts.stale_leaves, 1);
        assert_eq!(
            say(
                &mut h,
                "shell",
                msg::LEAVE,
                json!({"dir": "next", "part": "head"})
            ),
            [at("chat", None, Entry::First)]
        );
        assert_eq!(
            say(&mut h, "chat", msg::LEAVE, json!({"dir": "next"})),
            to_native("title")
        );
        // F6: the list; from there the chat column, entered in the chat, not in its header.
        assert_eq!(
            key(&mut h, "f6")[1],
            at("shell", Some("list"), Entry::Restore)
        );
        assert_eq!(
            say(&mut h, "shell", msg::CHORD, json!({"chord": "f6"}))[1],
            at("chat", None, Entry::Restore)
        );
        // A click in the shell's header while the chat has the keyboard.
        assert_eq!(
            say(
                &mut h,
                "shell",
                msg::CHANGED,
                json!({"has": true, "editable": false, "part": "head", "parts": ["list", "head"]})
            ),
            vec![Effect::BlurNative]
        );
        assert_eq!(*h.owner(), Stop::part("shell", "head"));
        // Focus moves inside the page to its other part: the owner follows.
        assert_eq!(
            say(
                &mut h,
                "shell",
                msg::CHANGED,
                json!({"has": true, "editable": true, "part": "list"})
            ),
            vec![]
        );
        assert_eq!(*h.owner(), Stop::part("shell", "list"));
        // Shift+Tab from the list's first element whatever the host thought: the title.
        assert_eq!(
            say(
                &mut h,
                "shell",
                msg::LEAVE,
                json!({"dir": "prev", "part": "list"})
            ),
            to_native("title")
        );
        // Shift+F6 from the bar: the chat column, where it was last (the header).
        assert_eq!(
            key(&mut h, "shift-f6")[1],
            at("shell", Some("head"), Entry::Restore)
        );
        // A page that loads again is told to take focus only if it is the owner's.
        assert_eq!(h.page_loaded("chat"), vec![]);
        assert_eq!(
            h.page_loaded("shell"),
            [at("shell", Some("head"), Entry::Restore)]
        );
        // The chat goes away: the ring without it, and a stop that is not there is not given
        // the keyboard.
        assert_eq!(h.focus_stop(&chat, Entry::Composer).len(), 1);
        assert_eq!(h.set_ring(ring()), to_native("n2"));
        assert_eq!(h.focus_stop(&chat, Entry::Composer), vec![]);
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
        assert_eq!(*h.owner(), island());
        assert!(h.page_focus(ISLAND).editable);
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
        assert_eq!(key(&mut h, "f6")[1], enter(Entry::Restore));
    }
}
