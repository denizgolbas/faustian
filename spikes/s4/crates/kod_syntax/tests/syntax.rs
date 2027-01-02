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

/// Every node in preorder with its kind and byte and point ranges. Unlike `to_sexp`, this
/// catches a wrong edit conversion that shifts offsets but keeps the shape.
type NodeRow = (
    u16,
    bool,
    usize,
    usize,
    tree_sitter::Point,
    tree_sitter::Point,
);

fn nodes(tree: &tree_sitter::Tree) -> Vec<NodeRow> {
    let mut out = Vec::new();
    let mut c = tree.walk();
    loop {
        let n = c.node();
        out.push((
            n.kind_id(),
            n.is_named(),
            n.start_byte(),
            n.end_byte(),
            n.start_position(),
            n.end_position(),
        ));
        if c.goto_first_child() || c.goto_next_sibling() {
            continue;
        }
        loop {
            if !c.goto_parent() {
                return out;
            }
            if c.goto_next_sibling() {
                break;
            }
        }
    }
}

fn assert_same_tree(got: &tree_sitter::Tree, want: &tree_sitter::Tree, what: &str) {
    assert_eq!(
        got.root_node().to_sexp(),
        want.root_node().to_sexp(),
        "{what}"
    );
    let (a, b) = (nodes(got), nodes(want));
    assert_eq!(a.len(), b.len(), "{what}: node count");
    if let Some(i) = (0..a.len()).find(|&i| a[i] != b[i]) {
        panic!("{what}: node {i} differs: {:?} vs {:?}", a[i], b[i]);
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
        let e = apply_edit(&mut rope, range.clone(), ins).unwrap();
        text.replace_range(range, ins);
        tree.edit(&e);
        tree = match parse(&mut p, &rope, Some(&tree), &ParseScope::Full, &cancel, None) {
            ParseOutcome::Done(t) => t,
            o => panic!("{o:?}"),
        };
        if step % 20 == 19 {
            assert_eq!(rope.to_string(), text);
            assert_same_tree(&tree, &full(&rope), &format!("step {step}"));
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
        let e = apply_edit(&mut rope, range.clone(), ins).unwrap();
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
            assert_same_tree(&p.tree, &full(&rope), "newest version");
            break;
        }
    }
    // Versions only go up, and most of the burst was skipped.
    assert!(got.windows(2).all(|w| w[0] < w[1]));
    assert!(got.len() < 40, "{got:?}");
}

/// Review of PR #139: thousands of cancels in a row must not start a thread each, and each
/// cancel must still take effect within 5 ms (deadline passed → `parse` returns).
#[test]
fn many_cancels_use_a_bounded_number_of_threads() {
    let rope = Rope::from_str(&fixture::by_bytes(2 << 20));
    let mut p = new_parser(&typescript());
    let cancel = CancelFlag::default();
    let before = kod_syntax::cleanup_threads_started();
    let mut late = Vec::new();
    let mut cancelled = 0;
    for _ in 0..3000 {
        let deadline = Instant::now() + Duration::from_micros(300);
        let o = parse(
            &mut p,
            &rope,
            None,
            &ParseScope::Full,
            &cancel,
            Some(deadline),
        );
        if matches!(o, ParseOutcome::Cancelled) {
            cancelled += 1;
            late.push(Instant::now().saturating_duration_since(deadline));
        }
    }
    assert!(cancelled > 2900, "{cancelled}");
    let started = kod_syntax::cleanup_threads_started() - before;
    assert!(
        started <= 1,
        "{started} cleanup threads for {cancelled} cancels"
    );
    late.sort();
    let p95 = late[late.len() * 95 / 100];
    assert!(p95 <= Duration::from_millis(5), "p95 {p95:?}");
    // The parser still works after all that.
    match parse(&mut p, &rope, None, &ParseScope::Full, &cancel, None) {
        ParseOutcome::Done(t) => assert_eq!(t.root_node().end_byte(), rope.len()),
        o => panic!("{o:?}"),
    }
}

/// The edit conversion itself, against a naive scan of the text (row = newlines before, column
/// = bytes since the last one). A reparse heals wrong points (the edited region is re-lexed),
/// so the tree comparisons above cannot catch them; the interpolated tree between an edit and
/// its reparse would still be wrong.
#[test]
fn input_edit_matches_naive_points() {
    fn point(text: &str, at: usize) -> tree_sitter::Point {
        let before = &text[..at];
        let row = before.matches('\n').count();
        let col = at - before.rfind('\n').map_or(0, |i| i + 1);
        tree_sitter::Point::new(row, col)
    }
    let pieces = ["a", "é", "\n", "xyz", "日本", "\r\n", "  ", "😀", "\n\n"];
    let mut r = Rng(5);
    let mut text = String::new();
    for _ in 0..400 {
        text.push_str(pieces[(r.next() % pieces.len() as u64) as usize]);
    }
    let mut rope = Rope::from_str(&text);
    let bounds = |t: &str, r: &mut Rng| loop {
        let i = (r.next() as usize) % (t.len() + 1);
        if t.is_char_boundary(i) {
            return i;
        }
    };
    for step in 0..500 {
        let (a, b) = (bounds(&text, &mut r), bounds(&text, &mut r));
        let range = a.min(b)..a.max(b).min(a.min(b) + 40);
        let range = range.start
            ..(range.start..=range.end)
                .rev()
                .find(|&i| text.is_char_boundary(i))
                .unwrap();
        let mut ins = String::new();
        for _ in 0..(r.next() % 4) {
            ins.push_str(pieces[(r.next() % pieces.len() as u64) as usize]);
        }
        let start = point(&text, range.start);
        let old_end = point(&text, range.end);
        let e = apply_edit(&mut rope, range.clone(), &ins).unwrap();
        text.replace_range(range.clone(), &ins);
        let new_end = point(&text, range.start + ins.len());
        assert_eq!(
            (e.start_byte, e.old_end_byte, e.new_end_byte),
            (range.start, range.end, range.start + ins.len()),
            "step {step}"
        );
        assert_eq!(
            (e.start_position, e.old_end_position, e.new_end_position),
            (start, old_end, new_end),
            "step {step}: {range:?} {ins:?}"
        );
    }
    assert_eq!(rope.to_string(), text);
}
