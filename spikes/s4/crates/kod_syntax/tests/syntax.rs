//! ED-S4-08: incremental reparse over a rope equals a fresh parse; cancel, deadline, window;
//! the background parser keeps only the newest version.

use std::time::{Duration, Instant};

use kod_syntax::{
    BackgroundParser, CancelFlag, ParseOutcome, ParseScope, Rope, apply_edit, fixture, new_parser,
    parse, typescript, window_bytes,
};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn full(rope: &Rope) -> tree_sitter::Tree {
    let mut p = new_parser(&typescript());
    match parse(
        &mut p,
        rope,
        None,
        &ParseScope::Full,
        &CancelFlag::default(),
        None,
    ) {
        ParseOutcome::Done(t) => t,
        o => panic!("{o:?}"),
    }
}

/// Typing-like edits: add or remove an `x` at the end of a word, or add a line break after a
/// `;`. Some make the text invalid (`returnx`); the comparison with a fresh parse covers that.
fn valid_edit(r: &mut Rng, text: &str) -> (std::ops::Range<usize>, &'static str) {
    let b = text.as_bytes();
    loop {
        let at = 1 + (r.next() as usize) % (b.len() - 2);
        let (prev, here) = (b[at - 1], b[at]);
        match r.next() % 3 {
            0 if prev.is_ascii_alphanumeric() && !here.is_ascii_alphanumeric() => {
                return (at..at, "x");
            }
            1 if prev == b'x'
                && b[at - 2].is_ascii_alphanumeric()
                && !here.is_ascii_alphanumeric() =>
            {
                return (at - 1..at, "");
            }
            2 if prev == b';' => return (at..at, "\n"),
            _ => {}
        }
    }
}

#[test]
fn fixture_is_valid_typescript() {
    let rope = Rope::from_str(&fixture::by_lines(3000));
    let t = full(&rope);
    assert!(
        !t.root_node().has_error(),
        "the generator must emit valid TS"
    );
    assert!(rope.max_point().row >= 3000);
}

#[test]
fn incremental_reparse_matches_fresh_parse() {
    let mut text = fixture::by_lines(1500);
    let mut rope = Rope::from_str(&text);
    let mut p = new_parser(&typescript());
    let cancel = CancelFlag::default();
    let mut tree = full(&rope);
    let mut r = Rng(42);
    for step in 0..120 {
        let (range, ins) = valid_edit(&mut r, &text);
        let e = apply_edit(&mut rope, range.clone(), ins);
        text.replace_range(range, ins);
        tree.edit(&e);
        tree = match parse(&mut p, &rope, Some(&tree), &ParseScope::Full, &cancel, None) {
            ParseOutcome::Done(t) => t,
            o => panic!("{o:?}"),
        };
        if step % 20 == 19 {
            assert_eq!(rope.to_string(), text);
            let fresh = full(&rope);
            assert_eq!(
                tree.root_node().to_sexp(),
                fresh.root_node().to_sexp(),
                "step {step}"
            );
        }
    }
}

#[test]
fn cancel_and_deadline_stop_the_parse_and_the_parser_recovers() {
    let rope = Rope::from_str(&fixture::by_bytes(4 << 20));
    let mut p = new_parser(&typescript());
    let cancel = CancelFlag::default();
    cancel.cancel();
    let t = Instant::now();
    let o = parse(&mut p, &rope, None, &ParseScope::Full, &cancel, None);
    assert!(matches!(o, ParseOutcome::Cancelled));
    assert!(t.elapsed() < Duration::from_millis(50));

    let past = Some(Instant::now());
    let o = parse(
        &mut p,
        &rope,
        None,
        &ParseScope::Full,
        &CancelFlag::default(),
        past,
    );
    assert!(matches!(o, ParseOutcome::Cancelled));

    // The same parser parses the whole thing afterwards (reset, no stale resume).
    let o = parse(
        &mut p,
        &rope,
        None,
        &ParseScope::Full,
        &CancelFlag::default(),
        None,
    );
    match o {
        ParseOutcome::Done(t) => {
            assert!(!t.root_node().has_error());
            assert_eq!(t.root_node().end_byte(), rope.len());
        }
        o => panic!("{o:?}"),
    }
}

#[test]
fn window_snaps_to_a_top_level_line_and_stays_inside() {
    let rope = Rope::from_str(&fixture::by_lines(5000));
    for start in [0u32, 1, 17, 1234, 4000] {
        let rows = start..start + 60;
        let w = window_bytes(&rope, rows.clone());
        let p0 = rope.offset_to_point(w.start);
        assert_eq!(p0.column, 0);
        assert!(p0.row <= start);
        let first = rope.chars_at(w.start).next().unwrap();
        assert!(p0.row == 0 || first.is_ascii_alphabetic() || first == '@');
        assert!(w.end >= rope.point_to_offset(kod_rope::Point::new(start + 59, 0)));

        let mut p = new_parser(&typescript());
        let scope = ParseScope::Window { rows };
        match parse(&mut p, &rope, None, &scope, &CancelFlag::default(), None) {
            ParseOutcome::Partial { tree, bytes } => {
                assert_eq!(bytes, w);
                let root = tree.root_node();
                assert!(root.start_byte() >= w.start && root.end_byte() <= w.end);
                assert!(root.named_child_count() > 0);
            }
            o => panic!("{o:?}"),
        }
    }
}

#[test]
fn background_parser_keeps_only_the_newest_version() {
    let mut text = fixture::by_lines(20_000);
    let mut rope = Rope::from_str(&text);
    let mut bg = BackgroundParser::new(typescript());
    bg.submit(0, rope.clone(), Vec::new(), ParseScope::Full);
    let first = bg.recv().unwrap();
    assert_eq!(first.version, 0);
    assert!(first.complete && !first.incremental);

    // A burst of edits faster than the parser: each submit cancels the one before.
    let mut r = Rng(7);
    let mut last = 0;
    for v in 1..=40u64 {
        let (range, ins) = valid_edit(&mut r, &text);
        let e = apply_edit(&mut rope, range.clone(), ins);
        text.replace_range(range, ins);
        bg.submit(v, rope.clone(), vec![e], ParseScope::Full);
        last = v;
    }
    let mut got = Vec::new();
    loop {
        let p = bg
            .recv_timeout(Duration::from_secs(30))
            .expect("a parse arrives");
        got.push(p.version);
        if p.version == last {
            assert!(p.incremental);
            assert_eq!(
                p.tree.root_node().to_sexp(),
                full(&rope).root_node().to_sexp()
            );
            break;
        }
    }
    // Versions only go up, and most of the burst was skipped.
    assert!(got.windows(2).all(|w| w[0] < w[1]));
    assert!(got.len() < 40, "{got:?}");
}
