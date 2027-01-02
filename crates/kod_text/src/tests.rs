//! ED-S4-04 acceptance: after 1,000 random edits every anchor still sits next to the character it
//! was tied to.
//!
//! The oracle (`Model`) is a plain `Vec` with one entry per character ever typed, deleted ones
//! included. It shares no code with the buffer: every question is answered by one walk over the
//! `Vec`. The model *tracks* each anchor by remembering the unique id of the character the anchor
//! was tied to, so "still next to the same character" is checked literally.
//!
//! Besides anchors, each check compares the visible text, the text with tombstones, every
//! fragment's operation, author and deleter, the author spans, and the buffer's own invariants.
//! At the end the operation log is replayed into a second buffer (another replica), which must
//! come out identical and resolve the first buffer's anchors to the same offsets.

use std::collections::HashMap;
use std::ops::Range;

use proptest::prelude::*;

use kod_rope::RangeError;

use crate::{
    AgentRef, Anchor, ApplyError, Author, AuthorId, Bias, Buffer, BufferId, BufferSnapshot, ChatId,
    EditError, FullOffset, OpId, Operation, Point, PointUtf16, ReplicaId, Rope, Span,
};

/// Cases per proptest. `PROPTEST_CASES` sets the count outright (quick local runs);
/// `KOD_TEXT_CASES_X` multiplies the default (CI runs a larger count in release).
fn cases(default: u32) -> u32 {
    let env = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok());
    env("PROPTEST_CASES").unwrap_or_else(|| default * env("KOD_TEXT_CASES_X").unwrap_or(1))
}

// ---------------------------------------------------------------------------------------------
// The model
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ModelChar {
    /// Unique per character ever inserted; this is what the model's anchors remember.
    uid: u32,
    ch: char,
    /// The operation that inserted it, and the char's byte offset in that operation's text.
    op: OpId,
    offset_in_op: u32,
    author: AuthorId,
    deleted_by: Option<OpId>,
}

impl ModelChar {
    fn visible(&self) -> bool {
        self.deleted_by.is_none()
    }
}

/// What a model anchor is tied to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tie {
    Start,
    End,
    /// Right after the char with this uid.
    After(u32),
    /// Right before the char with this uid.
    Before(u32),
}

/// Every char ever inserted, in document order.
#[derive(Clone, Debug, Default)]
struct Model {
    chars: Vec<ModelChar>,
    next_uid: u32,
}

impl Model {
    fn new(base: &str, author: AuthorId) -> Self {
        let mut model = Model::default();
        let chars = model.make_chars(OpId::BASE, 0, author, base);
        model.chars = chars;
        model
    }

    fn make_chars(&mut self, op: OpId, start: u32, author: AuthorId, text: &str) -> Vec<ModelChar> {
        text.char_indices()
            .map(|(i, ch)| {
                self.next_uid += 1;
                ModelChar {
                    uid: self.next_uid,
                    ch,
                    op,
                    offset_in_op: start + i as u32,
                    author,
                    deleted_by: None,
                }
            })
            .collect()
    }

    fn text(&self) -> String {
        self.chars
            .iter()
            .filter(|c| c.visible())
            .map(|c| c.ch)
            .collect()
    }

    fn full_text(&self) -> String {
        self.chars.iter().map(|c| c.ch).collect()
    }

    /// Byte offsets of every char boundary of the visible text, from 0 to its length.
    fn boundaries(&self) -> Vec<usize> {
        let mut offsets = vec![0];
        let mut offset = 0;
        for c in self.chars.iter().filter(|c| c.visible()) {
            offset += c.ch.len_utf8();
            offsets.push(offset);
        }
        offsets
    }

    /// One operation. `edits` are sorted, disjoint byte ranges of the visible text before the
    /// operation.
    ///
    /// The rule for where new text goes: right after the last visible char that ends at or before
    /// the end of the range (at the very start if there is none).
    fn edit(&mut self, op: OpId, author: AuthorId, edits: &[(Range<usize>, String)]) {
        // The text of all ranges is one insertion; each range's text starts where the previous
        // one ended.
        let mut starts = Vec::new();
        let mut total = 0u32;
        for (_, text) in edits {
            starts.push(total);
            total += text.len() as u32;
        }
        // Last range first, so the ranges before it keep their offsets.
        for ((range, text), start) in edits.iter().zip(starts).rev() {
            let mut offset = 0;
            let mut insert_at = 0;
            for (i, c) in self.chars.iter_mut().enumerate() {
                if offset >= range.end {
                    break;
                }
                if !c.visible() {
                    continue;
                }
                insert_at = i + 1;
                if offset >= range.start {
                    c.deleted_by = Some(op);
                }
                offset += c.ch.len_utf8();
            }
            let new = self.make_chars(op, start, author, text);
            self.chars.splice(insert_at..insert_at, new);
        }
    }

    fn tie(&self, position: usize, bias: Bias) -> Tie {
        let mut offset = 0;
        for c in self.chars.iter().filter(|c| c.visible()) {
            let end = offset + c.ch.len_utf8();
            match bias {
                Bias::Left if end == position => return Tie::After(c.uid),
                Bias::Right if offset == position => return Tie::Before(c.uid),
                _ => {}
            }
            offset = end;
        }
        match bias {
            Bias::Left => {
                assert_eq!(position, 0);
                Tie::Start
            }
            Bias::Right => {
                assert_eq!(position, offset);
                Tie::End
            }
        }
    }

    /// For each char: (visible bytes before it, the char).
    fn places(&self) -> HashMap<u32, (usize, &ModelChar)> {
        let mut places = HashMap::new();
        let mut offset = 0;
        for c in &self.chars {
            places.insert(c.uid, (offset, c));
            if c.visible() {
                offset += c.ch.len_utf8();
            }
        }
        places
    }

    /// For each char: bytes before it in the text with tombstones.
    fn full_places(&self) -> HashMap<u32, usize> {
        let mut places = HashMap::new();
        let mut offset = 0;
        for c in &self.chars {
            places.insert(c.uid, offset);
            offset += c.ch.len_utf8();
        }
        places
    }

    /// Maximal runs of visible text from one operation.
    fn spans(&self) -> Vec<Span> {
        let mut spans: Vec<Span> = Vec::new();
        let mut offset = 0;
        for c in self.chars.iter().filter(|c| c.visible()) {
            let end = offset + c.ch.len_utf8();
            match spans.last_mut() {
                Some(last) if last.insertion == c.op => last.range.end = end,
                _ => spans.push(Span {
                    range: offset..end,
                    insertion: c.op,
                    author: c.author,
                }),
            }
            offset = end;
        }
        spans
    }
}

/// Joins neighbouring spans of the same operation (the buffer reports one span per fragment).
fn merged(spans: impl Iterator<Item = Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        match out.last_mut() {
            Some(last)
                if last.insertion == span.insertion && last.range.end == span.range.start =>
            {
                assert_eq!(last.author, span.author);
                last.range.end = span.range.end;
            }
            _ => out.push(span),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Comparing a buffer with the model
// ---------------------------------------------------------------------------------------------

struct Tracked {
    anchor: Anchor,
    tie: Tie,
}

fn check(buffer: &BufferSnapshot, model: &Model, anchors: &[Tracked]) {
    buffer.check_invariants();
    let text = model.text();
    assert_eq!(buffer.text(), text, "visible text");
    assert_eq!(buffer.len(), text.len());
    assert_eq!(
        buffer.full_text(),
        model.full_text(),
        "text with tombstones"
    );

    // Every fragment covers the model's chars in order, with the same operation, offsets, author
    // and deleter.
    let mut chars = model.chars.iter();
    for fragment in buffer.fragments_for_test() {
        let mut at = fragment.range.start;
        while at < fragment.range.end {
            let c = chars.next().expect("buffer has more text than the model");
            assert_eq!(
                (c.op, c.offset_in_op),
                (fragment.insertion, at),
                "char {c:?}"
            );
            assert_eq!(c.author, fragment.author, "author of {c:?}");
            assert_eq!(c.visible(), fragment.visible, "visibility of {c:?}");
            assert_eq!(
                c.deleted_by.as_slice(),
                fragment.deleted_by.as_slice(),
                "deleter of {c:?}"
            );
            at += c.ch.len_utf8() as u32;
        }
        assert_eq!(at, fragment.range.end, "fragment splits a char");
    }
    assert!(
        chars.next().is_none(),
        "model has more text than the buffer"
    );

    // Authors of the visible text.
    assert_eq!(
        merged(buffer.spans_in_range(0..buffer.len())),
        model.spans()
    );

    // Anchors: each one is where the model says its character is.
    let places = model.places();
    let full_places = model.full_places();
    let expected: Vec<usize> = anchors
        .iter()
        .map(|t| match t.tie {
            Tie::Start => 0,
            Tie::End => text.len(),
            Tie::Before(uid) => places[&uid].0,
            Tie::After(uid) => {
                let (before, c) = places[&uid];
                before + if c.visible() { c.ch.len_utf8() } else { 0 }
            }
        })
        .collect();
    for (t, &want) in anchors.iter().zip(&expected) {
        let got = buffer.resolve(&t.anchor);
        assert_eq!(got, want, "{:?} tied to {:?}", t.anchor, t.tie);
        // Said literally: while its character is visible, the anchor touches that character.
        match t.tie {
            Tie::Before(uid) if places[&uid].1.visible() => {
                assert_eq!(text[got..].chars().next(), Some(places[&uid].1.ch));
            }
            Tie::After(uid) if places[&uid].1.visible() => {
                assert_eq!(text[..got].chars().next_back(), Some(places[&uid].1.ch));
            }
            _ => {}
        }
    }
    let refs: Vec<&Anchor> = anchors.iter().map(|t| &t.anchor).collect();
    assert_eq!(buffer.resolve_many(refs.iter().copied()), expected);

    // Where each anchor is in the text with tombstones: this is what orders anchors.
    let full: Vec<FullOffset> = anchors
        .iter()
        .map(|t| match t.tie {
            Tie::Start => FullOffset(0),
            Tie::End => FullOffset(model.full_text().len()),
            Tie::Before(uid) => FullOffset(full_places[&uid]),
            Tie::After(uid) => FullOffset(full_places[&uid] + places[&uid].1.ch.len_utf8()),
        })
        .collect();
    for (anchor, want) in refs.iter().zip(&full) {
        assert_eq!(buffer.full_offset(anchor), *want, "{anchor:?}");
    }

    // The same anchors in three other orders. In true document order the one-walk path must
    // find every anchor; in any order, whatever path is taken must give the same answers.
    let order_by = |key: &dyn Fn(usize) -> (usize, usize)| {
        let mut order: Vec<usize> = (0..refs.len()).collect();
        order.sort_by_key(|&i| key(i));
        order
    };
    let rank = |bias: Bias| usize::from(bias == Bias::Right);
    let document = order_by(&|i| (full[i].0, rank(refs[i].bias())));
    let by_offset = order_by(&|i| (expected[i], 0));
    let reversed: Vec<usize> = document.iter().rev().copied().collect();
    for (name, order) in [
        ("document", &document),
        ("offset", &by_offset),
        ("reversed", &reversed),
    ] {
        let input: Vec<&Anchor> = order.iter().map(|&i| refs[i]).collect();
        let want: Vec<usize> = order.iter().map(|&i| expected[i]).collect();
        assert_eq!(
            buffer.resolve_many(input.iter().copied()),
            want,
            "{name} order"
        );
        match buffer.resolve_in_order(&input) {
            Some(got) => assert_eq!(got, want, "one walk, {name} order"),
            None => assert_ne!(name, "document", "one walk must work in document order"),
        }
        // Each path on its own: the walks find every anchor `anchor_at` made, in any order.
        assert_eq!(
            buffer.resolve_by_walks(&input),
            Some(want.clone()),
            "walks, {name} order"
        );
        assert_eq!(
            buffer.resolve_by_searches(&input),
            want,
            "searches, {name} order"
        );
    }
    for pair in document.windows(2) {
        let (a, b) = (refs[pair[0]], refs[pair[1]]);
        assert_ne!(
            buffer.cmp_anchors(a, b),
            std::cmp::Ordering::Greater,
            "{a:?} {b:?}"
        );
        assert!(
            expected[pair[0]] <= expected[pair[1]],
            "document order is offset order"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Random histories
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Action {
    /// One operation replacing up to four ranges: (position seed, chars to delete, new text).
    Edit(Vec<(u32, u8, String)>),
    /// Typing: one operation per char, the cursor moving right.
    Type(u32, String),
    /// Backspace: one operation per char, the cursor moving left.
    Backspace(u32, u8),
}

#[derive(Clone, Debug)]
struct Step {
    author: u8,
    action: Action,
    /// Anchors to make after the step: (position seed, right bias).
    anchors: Vec<(u32, bool)>,
}

fn some_text(chars: std::ops::RangeInclusive<usize>) -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            6 => prop::char::range('a', 'f'),
            1 => Just(' '),
            1 => Just('\n'),
            1 => Just('é'),
            1 => Just('€'),
            1 => Just('😀'),
        ],
        chars,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

fn step() -> impl Strategy<Value = Step> {
    let delete = prop_oneof![8 => 0u8..4, 1 => 0u8..40];
    let action = prop_oneof![
        5 => prop::collection::vec((any::<u32>(), delete, some_text(0..=5)), 1..=4)
            .prop_map(Action::Edit),
        3 => (any::<u32>(), some_text(1..=6)).prop_map(|(at, text)| Action::Type(at, text)),
        2 => (any::<u32>(), 1u8..6).prop_map(|(at, n)| Action::Backspace(at, n)),
    ];
    (
        0u8..4,
        action,
        prop::collection::vec((any::<u32>(), any::<bool>()), 0..3),
    )
        .prop_map(|(author, action, anchors)| Step {
            author,
            action,
            anchors,
        })
}

fn test_authors() -> Vec<Author> {
    let agent = |chat: &str| {
        Author::Agent(AgentRef {
            chat: ChatId(chat.into()),
            tool_call: None,
            change_set: None,
            machine: None,
        })
    };
    vec![
        Author::User,
        agent("chat-a"),
        agent("chat-b"),
        Author::Disk {
            attributed_to: None,
        },
    ]
}

struct History {
    buffer: Buffer,
    model: Model,
    authors: Vec<AuthorId>,
    anchors: Vec<Tracked>,
    /// Operations since the last full check.
    unchecked: usize,
    check_every: usize,
}

impl History {
    fn new(base: &str, check_every: usize) -> Self {
        let mut buffer = Buffer::new(BufferId(1), Rope::from_str(base), Author::Replay).unwrap();
        let authors = test_authors()
            .into_iter()
            .map(|author| buffer.intern_author(author).unwrap())
            .collect();
        let history = History {
            model: Model::new(base, AuthorId(0)),
            buffer,
            authors,
            anchors: Vec::new(),
            unchecked: 0,
            check_every,
        };
        check(&history.buffer, &history.model, &history.anchors);
        history
    }

    /// One operation on the buffer and on the model. Returns whether it changed anything.
    fn edit(&mut self, author: AuthorId, edits: Vec<(Range<usize>, String)>) -> bool {
        let before = self.buffer.version();
        let applied = self
            .buffer
            .edit(author, edits.iter().map(|(r, t)| (r.clone(), t.as_str())))
            .unwrap();
        let real: Vec<&(Range<usize>, String)> = edits
            .iter()
            .filter(|(r, t)| !r.is_empty() || !t.is_empty())
            .collect();
        let Some(applied) = applied else {
            assert!(real.is_empty());
            assert_eq!(self.buffer.version(), before);
            return false;
        };
        assert!(!before.observed(applied.id));
        assert_eq!(self.buffer.version().last_op(), applied.id);
        // The patch names the replaced ranges and where their new text now is.
        assert_eq!(applied.patch.edits().len(), real.len());
        let text = self.buffer.text();
        for (edit, (range, new)) in applied.patch.edits().iter().zip(real) {
            assert_eq!(&edit.old, range);
            assert_eq!(&text[edit.new.clone()], new);
        }
        self.model.edit(applied.id, author, &edits);
        self.unchecked += 1;
        if self.unchecked >= self.check_every {
            self.check();
        }
        true
    }

    fn check(&mut self) {
        check(&self.buffer, &self.model, &self.anchors);
        self.unchecked = 0;
    }

    fn run(&mut self, step: &Step) {
        let author = self.authors[step.author as usize % self.authors.len()];
        let bounds = self.model.boundaries();
        let at = |seed: u32| seed as usize % bounds.len();
        let mut changed = false;
        match &step.action {
            Action::Edit(ranges) => {
                // Sorted start positions; each range ends before the next one starts.
                let mut ranges: Vec<(usize, usize, &String)> = ranges
                    .iter()
                    .map(|(seed, delete, text)| (at(*seed), *delete as usize, text))
                    .collect();
                ranges.sort_by_key(|r| r.0);
                let edits = (0..ranges.len())
                    .map(|i| {
                        let (start, delete, text) = ranges[i];
                        let limit = ranges.get(i + 1).map_or(bounds.len() - 1, |next| next.0);
                        let end = (start + delete).min(limit);
                        (bounds[start]..bounds[end], text.clone())
                    })
                    .collect();
                changed = self.edit(author, edits);
            }
            Action::Type(seed, text) => {
                let mut offset = bounds[at(*seed)];
                for ch in text.chars() {
                    changed |= self.edit(author, vec![(offset..offset, ch.to_string())]);
                    offset += ch.len_utf8();
                }
            }
            Action::Backspace(seed, count) => {
                let mut index = at(*seed);
                for _ in 0..*count {
                    if index == 0 {
                        break;
                    }
                    changed |= self.edit(
                        author,
                        vec![(bounds[index - 1]..bounds[index], String::new())],
                    );
                    index -= 1;
                }
            }
        }
        if !changed {
            // Keep the promise of at least one operation per step.
            assert!(self.edit(author, vec![(0..0, "x".to_string())]));
        }

        let bounds = self.model.boundaries();
        for (seed, right) in &step.anchors {
            let position = bounds[*seed as usize % bounds.len()];
            self.add_anchor(position, if *right { Bias::Right } else { Bias::Left });
        }
    }

    /// Makes an anchor at a char boundary, in the buffer and in the model.
    fn add_anchor(&mut self, position: usize, bias: Bias) {
        let anchor = self.buffer.anchor_at(position, bias);
        assert_eq!(
            self.buffer.resolve(&anchor),
            position,
            "a new anchor is where it was made"
        );
        self.anchors.push(Tracked {
            anchor,
            tie: self.model.tie(position, bias),
        });
    }

    /// Replays the log into a second buffer on another replica and compares everything.
    fn check_replay(&self, base: &str) {
        let mut replica = Buffer::with_replica(
            BufferId(2),
            ReplicaId(7),
            Rope::from_str(base),
            Author::Replay,
        )
        .unwrap();
        for author in test_authors() {
            replica.intern_author(author).unwrap();
        }
        for operation in self.buffer.operations() {
            let applied = replica.apply(operation).expect("the log replays in order");
            assert_eq!(applied.id, operation.id());
        }
        check(&replica, &self.model, &self.anchors);
        assert_eq!(
            replica.fragments_for_test(),
            self.buffer.fragments_for_test()
        );
        assert_eq!(replica.version(), self.buffer.version());
        assert_eq!(replica.operations(), self.buffer.operations());

        if let Some(first) = self.buffer.operations().first() {
            // An operation made on another state is refused, and nothing changes.
            if self.buffer.operations().len() > 1 {
                assert!(matches!(
                    replica.apply(first),
                    Err(ApplyError::VersionMismatch { .. })
                ));
            }
            assert_eq!(replica.text(), self.buffer.text());
            // The replica's own next operation is newer than everything it replayed.
            let last = self.buffer.version().last_op();
            let own = replica.edit(AuthorId(1), [(0..0, "z")]).unwrap().unwrap();
            assert!(own.id > last);
            assert_eq!(own.id.replica, ReplicaId(7));
            assert_eq!(own.id.lamport, last.lamport + 1);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(48),
        max_shrink_iters: 2_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// ED-S4-04: 1,000 steps (each at least one operation), anchors made all along the way, a
    /// full check every 50 operations and at the end, then a replay of the log.
    #[test]
    fn anchors_follow_their_character_through_1000_edits(
        base in some_text(0..=200),
        steps in prop::collection::vec(step(), 1_000),
        snapshot_at in 0usize..1_000,
    ) {
        let mut history = History::new(&base, 50);
        let mut kept: Option<(BufferSnapshot, String, Vec<usize>)> = None;
        for (i, step) in steps.iter().enumerate() {
            history.run(step);
            if i == snapshot_at {
                let snapshot = history.buffer.snapshot();
                let offsets = snapshot.resolve_many(history.anchors.iter().map(|t| &t.anchor));
                kept = Some((snapshot, history.buffer.text(), offsets));
            }
        }
        history.check();
        prop_assert!(history.buffer.operations().len() >= 1_000);

        // A snapshot taken on the way is untouched by everything that came after it.
        let (snapshot, text, offsets) = kept.unwrap();
        snapshot.check_invariants();
        prop_assert_eq!(snapshot.text(), text);
        let anchors = history.anchors.iter().take(offsets.len()).map(|t| &t.anchor);
        prop_assert_eq!(snapshot.resolve_many(anchors), offsets);

        history.check_replay(&base);
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(1_500),
        max_shrink_iters: 20_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Short histories on short texts, checked after every single operation. Failures shrink to
    /// a few steps, and tiny texts hit the edges (empty text, start, end, all text deleted).
    #[test]
    fn short_histories_are_checked_after_every_edit(
        base in some_text(0..=12),
        steps in prop::collection::vec(step(), 1..40),
    ) {
        let mut history = History::new(&base, 1);
        for step in &steps {
            history.run(step);
            // Every boundary of the text gives an anchor that resolves back to it, on both sides.
            let snapshot = history.buffer.snapshot();
            for offset in history.model.boundaries() {
                for bias in [Bias::Left, Bias::Right] {
                    let anchor = snapshot.anchor_at(offset, bias);
                    prop_assert_eq!(snapshot.resolve(&anchor), offset);
                    prop_assert_eq!(snapshot.try_resolve(&anchor), Some(offset));
                }
            }
        }
        history.check();
        history.check_replay(&base);
    }
}

// ---------------------------------------------------------------------------------------------
// Worked examples
// ---------------------------------------------------------------------------------------------

fn buffer(text: &str) -> (Buffer, AuthorId, AuthorId) {
    let mut buffer = Buffer::new(BufferId(1), Rope::from_str(text), Author::Replay).unwrap();
    let user = buffer.intern_author(Author::User).unwrap();
    let agent = buffer.intern_author(test_authors()[1].clone()).unwrap();
    (buffer, user, agent)
}

#[test]
fn bias_decides_which_side_of_typed_text_an_anchor_ends_on() {
    let (mut buffer, user, _) = buffer("abcd");
    let left = buffer.anchor_before(2);
    let right = buffer.anchor_after(2);
    buffer.edit(user, [(2..2, "XY")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "abXYcd");
    assert_eq!(buffer.resolve(&left), 2, "Left stays with 'b'");
    assert_eq!(buffer.resolve(&right), 4, "Right stays with 'c'");
    // Edits elsewhere move both.
    buffer.edit(user, [(0..0, "__")]).unwrap().unwrap();
    assert_eq!((buffer.resolve(&left), buffer.resolve(&right)), (4, 6));
    buffer.edit(user, [(0..3, "")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "bXYcd");
    assert_eq!((buffer.resolve(&left), buffer.resolve(&right)), (1, 3));
}

#[test]
fn an_anchor_on_deleted_text_stays_where_the_text_was() {
    let (mut buffer, user, _) = buffer("one two three");
    let before_two = buffer.anchor_after(4);
    let after_two = buffer.anchor_before(7);
    let inside = buffer.anchor_after(5);
    buffer.edit(user, [(4..8, "")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "one three");
    for anchor in [&before_two, &after_two, &inside] {
        assert_eq!(buffer.resolve(anchor), 4);
    }
    // Text typed at that very spot goes before the deleted text, so those anchors follow it.
    buffer.edit(user, [(4..4, "2 ")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "one 2 three");
    assert_eq!(buffer.full_text(), "one 2 two three");
    for anchor in [&before_two, &after_two, &inside] {
        assert_eq!(buffer.resolve(anchor), 6);
    }
    assert_eq!(buffer.deleted_rope().to_string(), "two ");
}

#[test]
fn a_replacement_sits_right_after_what_it_replaced() {
    let (mut buffer, user, agent) = buffer("x foo y");
    buffer.edit(agent, [(2..5, "bar")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "x bar y");
    assert_eq!(buffer.full_text(), "x foobar y");
    // The user types on both sides of the agent's word; in the full text their text stays on
    // the outside of both the old and the new word.
    buffer
        .edit(user, [(2..2, "<"), (5..5, ">")])
        .unwrap()
        .unwrap();
    assert_eq!(buffer.text(), "x <bar> y");
    assert_eq!(buffer.full_text(), "x <foobar> y");
}

#[test]
fn min_and_max_are_the_ends_of_the_text_whatever_happens() {
    let (mut buffer, user, _) = buffer("mid");
    assert_eq!(buffer.anchor_before(0), Anchor::MIN);
    assert_eq!(buffer.anchor_after(3), Anchor::MAX);
    buffer
        .edit(user, [(0..0, "start "), (3..3, " end")])
        .unwrap()
        .unwrap();
    assert_eq!(buffer.text(), "start mid end");
    assert_eq!(buffer.resolve(&Anchor::MIN), 0);
    assert_eq!(buffer.resolve(&Anchor::MAX), 13);
    buffer.edit(user, [(0..13, "")]).unwrap().unwrap();
    assert_eq!(
        (buffer.resolve(&Anchor::MIN), buffer.resolve(&Anchor::MAX)),
        (0, 0)
    );

    let empty = Buffer::new(BufferId(9), Rope::new(), Author::User).unwrap();
    assert_eq!(empty.anchor_before(0), Anchor::MIN);
    assert_eq!(empty.anchor_after(0), Anchor::MAX);
    assert_eq!(empty.resolve_many([&Anchor::MAX, &Anchor::MIN]), vec![0, 0]);
    empty.check_invariants();
}

#[test]
fn many_ranges_are_one_operation_with_one_id() {
    let (mut buffer, user, _) = buffer("a1 b2 c3");
    let before = buffer.operations().len();
    // Three cursors type the same char.
    let applied = buffer
        .edit(user, [(1..1, "!"), (4..4, "!"), (7..7, "!")])
        .unwrap()
        .unwrap();
    assert_eq!(buffer.text(), "a!1 b!2 c!3");
    assert_eq!(buffer.operations().len(), before + 1);
    let Operation::Edit {
        id,
        ranges,
        new_text,
        author,
        ..
    } = &buffer.operations()[before]
    else {
        panic!("an edit is logged as an Edit");
    };
    assert_eq!((*id, *author), (applied.id, user));
    assert_eq!((ranges.len(), new_text.len()), (3, 3));
    // Every typed char belongs to that one operation; anchors tell them apart by offset.
    let typed: Vec<Span> = buffer
        .spans_in_range(0..buffer.len())
        .filter(|span| span.insertion == applied.id)
        .collect();
    assert_eq!(
        typed.iter().map(|s| s.range.clone()).collect::<Vec<_>>(),
        [1..2, 5..6, 9..10]
    );
    let offsets: Vec<u32> = [2, 6, 10]
        .iter()
        .map(|&p| buffer.anchor_before(p).offset())
        .collect();
    assert_eq!(offsets, [1, 2, 3]);
    // The patch lists the three edits in old and new coordinates.
    let news: Vec<_> = applied
        .patch
        .edits()
        .iter()
        .map(|e| (e.old.clone(), e.new.clone()))
        .collect();
    assert_eq!(news, [(1..1, 1..2), (4..4, 5..6), (7..7, 9..10)]);
}

#[test]
fn every_byte_knows_its_author() {
    let (mut buffer, user, agent) = buffer("fn main() {}\n");
    buffer.edit(agent, [(11..11, " run(); ")]).unwrap().unwrap();
    buffer.edit(user, [(16..16, "1")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "fn main() { run(1); }\n");
    let who: Vec<(String, AuthorId)> = buffer
        .spans_in_range(0..buffer.len())
        .map(|span| (buffer.text()[span.range].to_string(), span.author))
        .collect();
    assert_eq!(
        who,
        [
            ("fn main() {".to_string(), AuthorId(0)),
            (" run(".to_string(), agent),
            ("1".to_string(), user),
            ("); ".to_string(), agent),
            ("}\n".to_string(), AuthorId(0)),
        ]
    );
    assert_eq!(buffer.author(agent), Some(&test_authors()[1]));
    assert_eq!(buffer.author_at(16).map(|(_, a)| a), Some(user));
    assert_eq!(buffer.author_at(0), Some((OpId::BASE, AuthorId(0))));
    assert_eq!(buffer.author_at(buffer.len()), None);
    // A range is clipped to what was asked for.
    let clipped: Vec<_> = buffer.spans_in_range(13..18).map(|s| s.range).collect();
    assert_eq!(clipped, [13..16, 16..17, 17..18]);
}

#[test]
fn positions_can_be_points_and_anchors_and_mid_char_offsets_are_clipped() {
    let (mut buffer, user, _) = buffer("ab\ncé€\n");
    // Row 1, column 1 is the 'é' (2 bytes); an offset inside it clips to a side first.
    let left = buffer.anchor_at(5, Bias::Left);
    let right = buffer.anchor_at(5, Bias::Right);
    assert_eq!((buffer.resolve(&left), buffer.resolve(&right)), (4, 6));
    assert_eq!(
        buffer.anchor_after(Point::new(1, 1)),
        buffer.anchor_after(4)
    );

    let start = buffer.anchor_after(Point::new(1, 0));
    let end = buffer.anchor_before(Point::new(1, 6));
    buffer.edit(user, [(0..0, "top\n")]).unwrap().unwrap();
    // The anchors now name row 2; replace that whole row through them.
    buffer.edit(user, [(start..end, "row")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "top\nab\nrow\n");
    // Both anchors were tied to replaced chars, so they are where the old row was: before "row".
    assert_eq!(
        crate::ToPoint::to_point(&start, &buffer.snapshot()),
        Point::new(2, 0)
    );
    assert_eq!(
        crate::ToPoint::to_point(&end, &buffer.snapshot()),
        Point::new(2, 0)
    );
}

#[test]
fn anchors_at_the_very_ends_of_an_insertion_resolve_to_its_edges() {
    // `anchor_at` never makes these (it ties them to the neighbouring text instead), but an
    // anchor is plain data, so they must still mean something sensible.
    let (mut buffer, user, _) = buffer("base");
    let typed = buffer.edit(user, [(2..2, "XY")]).unwrap().unwrap().id;
    assert_eq!(buffer.text(), "baXYse");
    let at = |insertion, offset, bias| Anchor {
        insertion,
        offset,
        bias,
    };
    for (anchor, want) in [
        (at(OpId::BASE, 0, Bias::Left), 0),
        (at(OpId::BASE, 0, Bias::Right), 0),
        (at(OpId::BASE, 2, Bias::Left), 2),
        (at(OpId::BASE, 2, Bias::Right), 4),
        (at(OpId::BASE, 4, Bias::Left), 6),
        (at(OpId::BASE, 4, Bias::Right), 6),
        (at(typed, 0, Bias::Left), 2),
        (at(typed, 0, Bias::Right), 2),
        (at(typed, 2, Bias::Left), 4),
        (at(typed, 2, Bias::Right), 4),
    ] {
        assert_eq!(buffer.try_resolve(&anchor), Some(want), "{anchor:?}");
        assert_eq!(buffer.resolve_many([&anchor, &anchor]), [want, want]);
        // The walking paths either find it or give up; they never answer wrongly.
        let many = vec![&anchor; 40];
        assert_eq!(buffer.resolve_many(many.iter().copied()), vec![want; 40]);
        for walked in [
            buffer.resolve_by_walks(&many),
            buffer.resolve_in_order(&many),
        ] {
            assert!(walked.is_none_or(|got| got == vec![want; 40]), "{anchor:?}");
        }
    }
    // Past the end of an insertion, or in an operation that does not exist: unknown.
    let unknown = OpId {
        lamport: 9,
        replica: ReplicaId(0),
    };
    for anchor in [
        at(OpId::BASE, 5, Bias::Left),
        at(OpId::BASE, 5, Bias::Right),
        at(typed, 3, Bias::Left),
        at(typed, 3, Bias::Right),
        at(unknown, 0, Bias::Right),
    ] {
        assert_eq!(buffer.try_resolve(&anchor), None, "{anchor:?}");
    }
    // The same holds when text was typed in front of the base text and its start was deleted.
    buffer
        .edit(user, [(0..0, ">"), (0..1, "")])
        .unwrap()
        .unwrap();
    assert_eq!(buffer.text(), ">aXYse");
    assert_eq!(buffer.resolve(&at(OpId::BASE, 0, Bias::Left)), 1);
    assert_eq!(buffer.resolve(&at(OpId::BASE, 1, Bias::Left)), 1);
    assert_eq!(buffer.resolve(&at(OpId::BASE, 1, Bias::Right)), 1);
}

#[test]
fn anchors_keep_their_order_even_inside_deleted_text() {
    let (mut buffer, user, _) = buffer("0123456789");
    let anchors: Vec<Anchor> = (0..=10)
        .flat_map(|at| [buffer.anchor_before(at), buffer.anchor_after(at)])
        .collect();
    buffer.edit(user, [(2..8, "")]).unwrap().unwrap();
    buffer.edit(user, [(2..2, "new")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "01new89");
    // Thirteen of them now resolve to the same offset (twelve tied to the six deleted chars, one
    // before the '8'), yet each still has its own place.
    let offsets = buffer.resolve_many(&anchors);
    assert_eq!(offsets.iter().filter(|&&offset| offset == 5).count(), 13);
    for pair in anchors.windows(2) {
        assert_ne!(
            buffer.cmp_anchors(&pair[0], &pair[1]),
            std::cmp::Ordering::Greater
        );
    }
    let mut shuffled: Vec<Anchor> = anchors.iter().rev().copied().collect();
    shuffled.sort_by(|a, b| buffer.cmp_anchors(a, b));
    assert_eq!(buffer.resolve_many(&shuffled), offsets);
    assert_eq!(buffer.full_offset(&Anchor::MIN), FullOffset(0));
    assert_eq!(buffer.full_offset(&Anchor::MAX), FullOffset(13));
    // The anchor after the deleted '4': "01", "new", then "234" of the deleted text.
    assert_eq!(buffer.full_offset(&anchors[10]), FullOffset(8));
}

#[test]
fn one_walk_tolerates_neighbours_listed_the_wrong_way_round() {
    // 40 chars typed one by one: every char is its own fragment.
    let (mut buffer, user, _) = buffer("");
    for at in 0..40 {
        buffer.edit(user, [(at..at, "x")]).unwrap().unwrap();
    }
    // An empty selection at every boundary, written as (start, end) = (tied to the char after,
    // tied to the char before). Both resolve to the same offset, but they name their fragments
    // in reverse document order.
    let anchors: Vec<Anchor> = (1..40)
        .flat_map(|at| [buffer.anchor_after(at), buffer.anchor_before(at)])
        .collect();
    let refs: Vec<&Anchor> = anchors.iter().collect();
    let want: Vec<usize> = (1..40).flat_map(|at| [at, at]).collect();
    assert_eq!(buffer.resolve_in_order(&refs), Some(want.clone()));
    assert_eq!(buffer.resolve_many(&anchors), want);
    // Input that really is out of order is given up on, and the searching path answers.
    let reversed: Vec<&Anchor> = refs.iter().rev().copied().collect();
    assert_eq!(buffer.resolve_in_order(&reversed), None);
    let want: Vec<usize> = want.into_iter().rev().collect();
    assert_eq!(buffer.resolve_many(reversed), want);
}

#[test]
fn a_snapshot_does_not_see_later_edits() {
    let (mut buffer, user, _) = buffer("hello");
    let anchor = buffer.anchor_after(4);
    let snapshot = buffer.snapshot();
    buffer.edit(user, [(0..0, "oh, ")]).unwrap().unwrap();
    assert_eq!(snapshot.text(), "hello");
    assert_eq!(snapshot.resolve(&anchor), 4);
    assert_eq!(buffer.resolve(&anchor), 8);
    assert_ne!(snapshot.version(), buffer.version());
    // An anchor made after the snapshot was taken is unknown to it.
    let later = buffer.anchor_before(2);
    assert_eq!(snapshot.try_resolve(&later), None);
    assert_eq!(buffer.try_resolve(&later), Some(2));
}

#[test]
fn large_deletions_keep_the_deleted_text_in_order() {
    // Over COPY_DELETED_UP_TO bytes, so the tombstone's bytes move as rope slices.
    let line = "0123456789abcdef\n";
    let text = line.repeat(400);
    let (mut buffer, user, _) = buffer(&text);
    buffer.edit(user, [(17..34, "")]).unwrap().unwrap();
    buffer.edit(user, [(0..3_000, "")]).unwrap().unwrap();
    buffer
        .edit(user, [(100..100, "!"), (200..3_600, "")])
        .unwrap()
        .unwrap();
    buffer.check_invariants();
    assert_eq!(buffer.full_text().replace('!', ""), text);
    assert_eq!(buffer.len() + buffer.deleted_rope().len(), text.len() + 1);
}

#[test]
fn apply_refuses_what_is_not_the_next_operation() {
    let (mut source, user, _) = buffer("abc");
    source.edit(user, [(1..1, "X")]).unwrap().unwrap();
    source.edit(user, [(0..1, "")]).unwrap().unwrap();
    let ops = source.operations().to_vec();

    let (mut target, ..) = buffer("abc");
    assert!(matches!(
        target.apply(&ops[1]),
        Err(ApplyError::VersionMismatch { .. })
    ));
    target.apply(&ops[0]).unwrap();
    assert!(matches!(
        target.apply(&ops[0]),
        Err(ApplyError::VersionMismatch { .. })
    ));
    assert_eq!(target.text(), "aXbc");

    let (id, version) = (ops[1].id(), ops[1].version());
    // Hand-made operations on the right state: (start, end) full offsets and their texts.
    let edit = |id, author, ranges: &[(usize, usize)], texts: &[&str]| Operation::Edit {
        id,
        author,
        version,
        ranges: ranges
            .iter()
            .map(|&(start, end)| FullOffset(start)..FullOffset(end))
            .collect(),
        new_text: texts.iter().map(|&text| text.into()).collect(),
    };
    let stale = OpId {
        lamport: 1,
        replica: ReplicaId(5),
    };
    assert_eq!(
        target.apply(&edit(stale, user, &[(0, 1)], &[""])),
        Err(ApplyError::StaleId { id: stale })
    );
    assert_eq!(
        target.apply(&edit(id, AuthorId(99), &[(0, 1)], &[""])),
        Err(ApplyError::UnknownAuthor {
            author: AuthorId(99)
        })
    );
    for bad in [
        edit(id, user, &[(0, 9)], &[""]),
        edit(id, user, &[(2, 1)], &[""]),
        edit(id, user, &[(1, 3), (2, 4)], &["", ""]),
        edit(id, user, &[(0, 1)], &["", ""]),
    ] {
        assert_eq!(target.apply(&bad), Err(ApplyError::BadRanges));
    }
    assert_eq!(
        target.apply(&edit(id, user, &[(1, 1)], &[""])),
        Err(ApplyError::Empty)
    );
    // Nothing above changed the buffer; the real operation still applies.
    assert_eq!(target.text(), "aXbc");
    target.apply(&ops[1]).unwrap();
    assert_eq!(target.text(), "Xbc");
    assert_eq!(target.clock().now(), source.clock().now());
}

#[test]
fn an_edit_that_changes_nothing_is_not_an_operation() {
    let (mut buffer, user, _) = buffer("abc");
    let version = buffer.version();
    assert_eq!(buffer.edit(user, [(1..1, "")]).unwrap(), None);
    assert_eq!(
        buffer
            .edit(user, Vec::<(Range<usize>, &str)>::new())
            .unwrap(),
        None
    );
    assert_eq!(buffer.version(), version);
    assert!(buffer.operations().is_empty());
}

/// Everything about a buffer an edit can change, to show that a refused edit changed nothing.
fn state(
    buffer: &Buffer,
) -> (
    String,
    String,
    crate::Version,
    usize,
    u32,
    Vec<crate::FragmentInfo>,
) {
    (
        buffer.text(),
        buffer.full_text(),
        buffer.version(),
        buffer.operations().len(),
        buffer.clock().now(),
        buffer.fragments_for_test(),
    )
}

/// 5kg8u5: an edit with a wrong range comes back as an error and leaves the buffer as it was.
/// The old code clipped `10..12` and `2..10` to the end (and wrote there) and panicked on `10..2`.
#[test]
#[allow(
    clippy::reversed_empty_ranges,
    reason = "reversed ranges are what is tested"
)]
fn a_range_past_the_end_is_refused_not_clipped() {
    let cases = [
        (
            10..12,
            EditError::BadRange {
                index: 0,
                error: RangeError::PastEnd { end: 12, len: 3 },
            },
        ),
        (
            2..10,
            EditError::BadRange {
                index: 0,
                error: RangeError::PastEnd { end: 10, len: 3 },
            },
        ),
        (
            10..2,
            EditError::BadRange {
                index: 0,
                error: RangeError::Reversed { start: 10, end: 2 },
            },
        ),
        (
            3..4,
            EditError::BadRange {
                index: 0,
                error: RangeError::PastEnd { end: 4, len: 3 },
            },
        ),
        (
            2..1,
            EditError::BadRange {
                index: 0,
                error: RangeError::Reversed { start: 2, end: 1 },
            },
        ),
    ];
    for (range, error) in cases {
        let (mut buffer, user, _) = buffer("abc");
        buffer.edit(user, [(0..1, "A")]).unwrap().unwrap();
        let before = state(&buffer);
        assert_eq!(
            buffer.edit(user, [(range.clone(), "x")]),
            Err(error),
            "{range:?}"
        );
        assert_eq!(state(&buffer), before, "{range:?} changed the buffer");
        // The buffer still takes a right edit, with the next id.
        let next = buffer.edit(user, [(3..3, "!")]).unwrap().unwrap();
        assert_eq!(next.id.lamport, before.4 + 1);
        assert_eq!(buffer.text(), "Abc!");
    }
}

#[test]
fn overlapping_or_unsorted_ranges_are_refused() {
    let (mut buffer, user, _) = buffer("abcdef");
    let before = state(&buffer);
    assert_eq!(
        buffer.edit(user, [(2..4, "x"), (3..5, "y")]),
        Err(EditError::Unsorted { index: 1 })
    );
    assert_eq!(
        buffer.edit(user, [(0..0, "x"), (4..5, "y"), (1..2, "z")]),
        Err(EditError::Unsorted { index: 2 })
    );
    // A bad range after good ones: none of them is applied.
    assert_eq!(
        buffer.edit(user, [(0..1, "x"), (2..3, "y"), (5..9, "z")]),
        Err(EditError::BadRange {
            index: 2,
            error: RangeError::PastEnd { end: 9, len: 6 },
        })
    );
    assert_eq!(state(&buffer), before);
}

#[test]
fn a_range_inside_a_char_is_refused() {
    let (mut buffer, user, _) = buffer("é");
    let before = state(&buffer);
    assert_eq!(
        buffer.edit(user, [(1..2, "")]),
        Err(EditError::BadRange {
            index: 0,
            error: RangeError::InsideChar { offset: 1 },
        })
    );
    // A `Point` column inside the char is refused the same way.
    assert_eq!(
        buffer.edit(user, [(Point::new(0, 1)..Point::new(0, 2), "")]),
        Err(EditError::BadRange {
            index: 0,
            error: RangeError::InsideChar { offset: 1 },
        })
    );
    assert_eq!(state(&buffer), before);
}

/// A language server's positions are points; one the text does not have is refused, not moved.
#[test]
fn a_point_the_text_does_not_have_is_refused() {
    let (mut buffer, user, _) = buffer("ab\n😀c");
    let before = state(&buffer);
    let no_such = |index| Err(EditError::NoSuchPosition { index });
    // Past the end of a row, past the last row.
    assert_eq!(
        buffer.edit(user, [(Point::new(0, 3)..Point::new(0, 3), "x")]),
        no_such(0)
    );
    assert_eq!(
        buffer.edit(user, [(Point::new(2, 0)..Point::new(2, 0), "x")]),
        no_such(0)
    );
    assert_eq!(
        buffer.edit(
            user,
            [
                (Point::new(0, 0)..Point::new(0, 1), "x"),
                (Point::new(1, 9)..Point::new(1, 9), "y")
            ]
        ),
        no_such(1)
    );
    // UTF-16: inside the surrogate pair, past the row's end.
    assert_eq!(
        buffer.edit(user, [(PointUtf16::new(1, 1)..PointUtf16::new(1, 1), "x")]),
        no_such(0)
    );
    assert_eq!(
        buffer.edit(user, [(PointUtf16::new(1, 4)..PointUtf16::new(1, 4), "x")]),
        no_such(0)
    );
    assert_eq!(state(&buffer), before);
    // The ends of rows are positions.
    buffer
        .edit(
            user,
            [
                (Point::new(0, 2)..Point::new(0, 2), "!"),
                (Point::new(1, 5)..Point::new(1, 5), "?"),
            ],
        )
        .unwrap()
        .unwrap();
    buffer
        .edit(user, [(PointUtf16::new(1, 2)..PointUtf16::new(1, 3), "C")])
        .unwrap()
        .unwrap();
    assert_eq!(buffer.text(), "ab!\n😀C?");
}

#[test]
fn an_unknown_author_is_refused() {
    let (mut buffer, _, _) = buffer("abc");
    let before = state(&buffer);
    let stranger = AuthorId(40);
    assert_eq!(
        buffer.edit(stranger, [(0..0, "x")]),
        Err(EditError::UnknownAuthor { author: stranger })
    );
    assert_eq!(
        buffer.start_transaction(stranger, crate::Cause::Typing),
        Err(EditError::UnknownAuthor { author: stranger })
    );
    assert!(!buffer.in_transaction());
    assert_eq!(buffer.author(stranger), None);
    assert_eq!(state(&buffer), before);
}

/// An anchor of another buffer: reads clip it to the start of the text, an edit refuses it.
#[test]
fn a_foreign_anchor_reads_as_the_start_and_is_refused_by_an_edit() {
    let (mut one, user, _) = buffer("abc");
    one.edit(user, [(1..1, "X")]).unwrap().unwrap();
    let anchor = one.anchor_before(2);
    let (mut other, user, _) = buffer("abc");
    assert_eq!(other.try_resolve(&anchor), None);
    assert_eq!(other.resolve(&anchor), 0);
    assert_eq!(other.full_offset(&anchor), FullOffset(0));
    assert_eq!(other.resolve_many([&anchor, &Anchor::MAX]), vec![0, 3]);
    let before = state(&other);
    assert_eq!(
        other.edit(
            user,
            [(Anchor::MIN..Anchor::MIN, "x"), (anchor..Anchor::MAX, "y")]
        ),
        Err(EditError::NoSuchPosition { index: 1 })
    );
    assert_eq!(state(&other), before);
}

/// What `str::replace_range` would take, range by range in order: each range in order, inside
/// the text, on char boundaries, and not before the end of the one before it.
fn str_takes(text: &str, edits: &[(Range<usize>, String)]) -> bool {
    let mut floor = 0;
    edits.iter().all(|(range, _)| {
        let ok = floor <= range.start
            && range.start <= range.end
            && range.end <= text.len()
            && text.is_char_boundary(range.start)
            && text.is_char_boundary(range.end);
        floor = range.end;
        ok
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(512),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// 5kg8u5: any list of byte ranges, right or wrong, never panics. A list `str` would take is
    /// applied as `str` applies it; any other list is an error and changes nothing at all: text,
    /// tombstones, version, log, clock, fragments.
    #[test]
    fn any_ranges_either_apply_like_str_or_change_nothing(
        base in "[ab\n\u{e9}\u{20ac}\u{1f600}]{0,12}",
        history in proptest::collection::vec((0usize..40, 0usize..6), 0..4),
        raw in proptest::collection::vec((0usize..64, 0usize..64, "[xy\u{e9}]{0,3}"), 0..5),
    ) {
        let (mut buffer, user, agent) = buffer(&base);
        // A little history first, so there are tombstones and several insertions.
        for (at, len) in history {
            let text = buffer.text();
            let start = buffer.rope().clip_offset(at % (text.len() + 1), Bias::Left);
            let end = buffer.rope().clip_offset((start + len).min(text.len()), Bias::Right);
            buffer.edit(agent, [(start..end, "k")]).unwrap();
        }
        let text = buffer.text();
        // Bounds reach past the end of the text.
        let reach = text.len() + 8;
        let edits: Vec<(Range<usize>, String)> = raw
            .into_iter()
            .map(|(a, b, t)| (a % reach..b % reach, t))
            .collect();
        let before = state(&buffer);
        let result = buffer.edit(user, edits.iter().map(|(r, t)| (r.clone(), t.as_str())));
        if str_takes(&text, &edits) {
            prop_assert!(result.is_ok(), "{edits:?} refused: {result:?}");
            let mut expected = text.clone();
            for (range, new) in edits.iter().rev() {
                expected.replace_range(range.clone(), new);
            }
            prop_assert_eq!(buffer.text(), expected);
        } else {
            prop_assert!(
                matches!(result, Err(EditError::BadRange { .. } | EditError::Unsorted { .. })),
                "{edits:?} gave {result:?}"
            );
            prop_assert_eq!(state(&buffer), before);
        }
        buffer.check_invariants();
    }
}

/// The sizes the report quotes. An anchor is plain data; a fragment costs its item plus its
/// summary in a leaf of the tree.
#[test]
#[cfg(target_pointer_width = "64")]
fn sizes_are_what_the_report_says() {
    use crate::fragment::{Fragment, FragmentSummary, InsertionPiece};
    use std::mem::size_of;
    assert_eq!(size_of::<Anchor>(), 16);
    assert_eq!(size_of::<OpId>(), 8);
    assert_eq!(size_of::<Fragment>(), 72);
    assert_eq!(size_of::<FragmentSummary>(), 48);
    assert_eq!(size_of::<InsertionPiece>(), 40);
}

/// Order keys stay short under the patterns that could make them long, and anchors survive the
/// renumbering that the worst pattern forces. Prints the sizes (run with `--nocapture`).
#[test]
fn order_keys_stay_short() {
    type Position = fn(usize, usize) -> usize;
    let patterns: [(&str, Position, usize, bool); 5] = [
        ("typing at the end", |_, len| len, 1, false),
        ("typing at the start", |_, _| 0, 2, false),
        ("typing after the first byte", |_, len| 1.min(len), 2, false),
        ("typing in the middle of the base", |i, _| 400 + i, 1, false),
        // Each char lands between the two chars typed just before it: the one pattern that
        // makes keys grow, until the buffer renumbers them.
        ("between the two newest chars", |i, _| 400 + i / 2, 8, true),
    ];
    for (name, position, max_digits, rekeys) in patterns {
        let base = "line of base text\n".repeat(50);
        let mut history = History::new(&base, 500);
        let user = history.authors[0];
        for i in 0..5_000 {
            let at = position(i, history.buffer.len());
            assert!(history.edit(user, vec![(at..at, "k".to_string())]));
            if i % 25 == 0 {
                history.add_anchor(at, Bias::Left);
                history.add_anchor(at + 1, Bias::Right);
                history.add_anchor(i * 7 % history.buffer.len(), Bias::Right);
            }
        }
        history.check();
        history.check_replay(&base);
        let stats = history.buffer.stats();
        println!(
            "{name}: {} fragments, longest key {} digits, mean {:.2}, renumbered {} times",
            stats.fragments,
            stats.max_key_digits,
            stats.total_key_digits as f64 / stats.fragments as f64,
            stats.rekeys
        );
        assert!(
            stats.max_key_digits <= max_digits,
            "{name}: key of {} digits",
            stats.max_key_digits
        );
        assert_eq!(
            stats.rekeys > 0,
            rekeys,
            "{name}: renumbered {} times",
            stats.rekeys
        );
    }
}
