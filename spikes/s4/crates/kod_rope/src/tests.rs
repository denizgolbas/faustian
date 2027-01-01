//! ED-S4-02 acceptance: every §2.1 conversion agrees with a plain `String` model.
//!
//! The model (`Model`) works on a `String` with per-byte tables built by one obvious walk over
//! `char_indices`; it shares no code with the rope. Each proptest runs 10,000 cases.
//! Ropes are built either with normal chunks or with tiny ones (4–32 bytes) so short texts still
//! give deep trees and many chunk boundaries.

use proptest::prelude::*;

use crate::{Bias, CHUNK_MAX, OffsetUtf16, Point, PointUtf16, RangeError, Rope, TextSummary};

/// 10,000 cases per proptest (ED-S4-02); `PROPTEST_CASES` overrides it for quick local runs.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000)
}

/// Per-byte tables of a `String`, built by one walk over `char_indices`.
struct Model {
    text: String,
    /// For each byte offset 0..=len (mid-char offsets keep their byte column).
    point: Vec<Point>,
    /// For each byte offset: the UTF-16 point of the start of the char holding it.
    point_utf16: Vec<PointUtf16>,
    utf16: Vec<usize>,
    chars: Vec<usize>,
    boundary: Vec<bool>,
    row_starts: Vec<usize>,
}

impl Model {
    fn new(text: &str) -> Self {
        let len = text.len();
        let mut m = Model {
            text: text.to_string(),
            point: vec![Point::default(); len + 1],
            point_utf16: vec![PointUtf16::default(); len + 1],
            utf16: vec![0; len + 1],
            chars: vec![0; len + 1],
            boundary: vec![false; len + 1],
            row_starts: vec![0],
        };
        let (mut row, mut row_start, mut units, mut chars, mut row_units) = (0u32, 0, 0, 0, 0u32);
        for (i, ch) in text.char_indices() {
            for o in i..i + ch.len_utf8() {
                m.point[o] = Point::new(row, (o - row_start) as u32);
                m.point_utf16[o] = PointUtf16::new(row, row_units);
                m.utf16[o] = units;
                m.chars[o] = chars;
                m.boundary[o] = o == i;
            }
            chars += 1;
            units += ch.len_utf16();
            row_units += ch.len_utf16() as u32;
            if ch == '\n' {
                row += 1;
                row_start = i + 1;
                row_units = 0;
                m.row_starts.push(row_start);
            }
        }
        m.point[len] = Point::new(row, (len - row_start) as u32);
        m.point_utf16[len] = PointUtf16::new(row, row_units);
        m.utf16[len] = units;
        m.chars[len] = chars;
        m.boundary[len] = true;
        m
    }

    fn len(&self) -> usize {
        self.text.len()
    }

    fn rows(&self) -> u32 {
        self.row_starts.len() as u32
    }

    /// (start, end) of `row` without its `\n`.
    fn row_span(&self, row: u32) -> Option<(usize, usize)> {
        let start = *self.row_starts.get(row as usize)?;
        let end = self
            .row_starts
            .get(row as usize + 1)
            .map_or(self.len(), |next| next - 1);
        Some((start, end))
    }

    fn clip_left(&self, o: usize) -> usize {
        let mut o = o.min(self.len());
        while !self.boundary[o] {
            o -= 1;
        }
        o
    }

    fn clip_offset(&self, o: usize, bias: Bias) -> usize {
        let mut o = o.min(self.len());
        while !self.boundary[o] {
            match bias {
                Bias::Left => o -= 1,
                Bias::Right => o += 1,
            }
        }
        o
    }

    fn offset_to_point(&self, o: usize) -> Point {
        self.point[o.min(self.len())]
    }

    fn point_to_offset(&self, p: Point) -> usize {
        match self.row_span(p.row) {
            Some((start, end)) => (start + p.column as usize).min(end),
            None => self.len(),
        }
    }

    fn offset_to_point_utf16(&self, o: usize) -> PointUtf16 {
        self.point_utf16[o.min(self.len())]
    }

    fn point_utf16_to_offset(&self, p: PointUtf16) -> usize {
        let Some((start, end)) = self.row_span(p.row) else {
            return self.len();
        };
        // The last char boundary in the row whose UTF-16 column is <= p.column.
        (start..=end)
            .rev()
            .find(|&o| self.boundary[o] && self.point_utf16[o].column <= p.column)
            .unwrap_or(start)
    }

    fn offset_to_offset_utf16(&self, o: usize) -> usize {
        self.utf16[o.min(self.len())]
    }

    fn offset_utf16_to_offset(&self, u: usize) -> usize {
        let idx = self.utf16.partition_point(|&v| v <= u);
        self.clip_left(idx.saturating_sub(1))
    }

    fn offset_to_chars(&self, o: usize) -> usize {
        self.chars[o.min(self.len())]
    }

    fn chars_to_offset(&self, n: usize) -> usize {
        self.text
            .char_indices()
            .nth(n)
            .map_or(self.len(), |(i, _)| i)
    }

    fn clip_point(&self, p: Point, bias: Bias) -> Point {
        if p.row >= self.rows() {
            return self.point[self.len()];
        }
        self.point[self.clip_offset(self.point_to_offset(p), bias)]
    }

    fn clip_point_utf16(&self, p: PointUtf16, bias: Bias) -> PointUtf16 {
        let Some((_, end)) = self.row_span(p.row) else {
            return self.point_utf16[self.len()];
        };
        let mut o = self.point_utf16_to_offset(p);
        if bias == Bias::Right && self.point_utf16[o].column < p.column && o < end {
            o = self.clip_offset(o + 1, Bias::Right);
        }
        self.point_utf16[o]
    }

    fn line_len(&self, row: u32) -> u32 {
        self.row_span(row).map_or(0, |(s, e)| (e - s) as u32)
    }

    fn line_len_utf16(&self, row: u32) -> u32 {
        self.row_span(row)
            .map_or(0, |(s, e)| self.text[s..e].encode_utf16().count() as u32)
    }

    fn summary(&self) -> TextSummary {
        let rows: Vec<&str> = self.text.split('\n').collect();
        let row_chars: Vec<u32> = rows.iter().map(|r| r.chars().count() as u32).collect();
        let max = *row_chars.iter().max().unwrap();
        let longest = row_chars.iter().position(|&c| c == max).unwrap();
        let last = rows.last().unwrap();
        TextSummary {
            len: self.len(),
            chars: self.text.chars().count(),
            len_utf16: OffsetUtf16(self.text.encode_utf16().count()),
            lines: Point::new(rows.len() as u32 - 1, last.len() as u32),
            first_line_chars: row_chars[0],
            last_line_chars: *row_chars.last().unwrap(),
            last_line_len_utf16: last.encode_utf16().count() as u32,
            longest_row: longest as u32,
            longest_row_chars: max,
        }
    }
}

/// Text made of runs that stress every width: ASCII, `\n`, 2-, 3- and 4-byte chars.
fn text_strategy(max_atoms: usize) -> impl Strategy<Value = String> {
    let atom = prop_oneof![
        8 => "[a-z ]{1,24}",
        3 => Just("\n".to_string()),
        1 => Just("\n\n".to_string()),
        2 => "[éßñü]{1,4}",
        2 => "[€한中]{1,4}",
        2 => "[😀𝄞🦀]{1,3}",
        1 => "[a😀\n]{1,8}",
    ];
    prop::collection::vec(atom, 0..max_atoms).prop_map(|atoms| atoms.concat())
}

/// `None`: normal chunks; `Some(n)`: chunks of at most n bytes.
fn chunk_max_strategy() -> impl Strategy<Value = Option<usize>> {
    prop_oneof![1 => Just(None), 2 => (4usize..=32).prop_map(Some)]
}

fn build(text: &str, chunk_max: Option<usize>) -> Rope {
    match chunk_max {
        None => Rope::from_str(text),
        Some(n) => Rope::from_str_with_chunk_max(text, n),
    }
}

fn check_structure(rope: &Rope, model: &Model) {
    assert_eq!(rope.to_string(), model.text);
    assert_eq!(rope.len(), model.len());
    assert_eq!(rope.summary(), model.summary());
    assert_eq!(rope.max_point(), model.point[model.len()]);
    assert_eq!(rope.max_point_utf16(), model.point_utf16[model.len()]);
    for chunk in rope.raw_chunks() {
        assert!(!chunk.is_empty() && chunk.len() <= CHUNK_MAX);
        assert_eq!(
            chunk.compute_summary(),
            TextSummary::from_text(chunk.as_str())
        );
    }
}

/// Checks every conversion at one sample. `a`, `b` are raw random numbers mapped into range.
fn check_sample(rope: &Rope, m: &Model, a: usize, b: usize) {
    let len = m.len();
    let rows = m.rows();
    // Offsets go up to 2 past the end; rows 1 past the last; columns past the row end.
    let o = a % (len + 3);
    let row = (a % (rows as usize + 1)) as u32;
    let col = (b % (m.line_len(row) as usize + 4)) as u32;
    let p = Point::new(row, col);
    let pu = PointUtf16::new(row, col);
    let u = b % (m.utf16[len] + 3);
    let n = b % (m.chars[len] + 3);

    assert_eq!(
        rope.offset_to_point(o),
        m.offset_to_point(o),
        "offset_to_point({o})"
    );
    assert_eq!(
        rope.point_to_offset(p),
        m.point_to_offset(p),
        "point_to_offset({p:?})"
    );
    assert_eq!(
        rope.offset_to_point_utf16(o),
        m.offset_to_point_utf16(o),
        "offset_to_point_utf16({o})"
    );
    assert_eq!(
        rope.point_utf16_to_offset(pu),
        m.point_utf16_to_offset(pu),
        "point_utf16_to_offset({pu:?})"
    );
    assert_eq!(
        rope.offset_to_offset_utf16(o).0,
        m.offset_to_offset_utf16(o),
        "offset_to_offset_utf16({o})"
    );
    assert_eq!(
        rope.offset_utf16_to_offset(OffsetUtf16(u)),
        m.offset_utf16_to_offset(u),
        "offset_utf16_to_offset({u})"
    );
    assert_eq!(
        rope.offset_to_chars(o),
        m.offset_to_chars(o),
        "offset_to_chars({o})"
    );
    assert_eq!(
        rope.chars_to_offset(n),
        m.chars_to_offset(n),
        "chars_to_offset({n})"
    );
    assert_eq!(
        rope.point_to_point_utf16(p),
        m.offset_to_point_utf16(m.point_to_offset(p)),
        "point_to_point_utf16({p:?})"
    );
    assert_eq!(
        rope.point_utf16_to_point(pu),
        m.offset_to_point(m.point_utf16_to_offset(pu)),
        "point_utf16_to_point({pu:?})"
    );
    for bias in [Bias::Left, Bias::Right] {
        assert_eq!(
            rope.clip_offset(o, bias),
            m.clip_offset(o, bias),
            "clip_offset({o}, {bias:?})"
        );
        assert_eq!(
            rope.clip_point(p, bias),
            m.clip_point(p, bias),
            "clip_point({p:?}, {bias:?})"
        );
        assert_eq!(
            rope.clip_point_utf16(pu, bias),
            m.clip_point_utf16(pu, bias),
            "clip_point_utf16({pu:?}, {bias:?})"
        );
    }
    assert_eq!(rope.line_len(row), m.line_len(row), "line_len({row})");
    assert_eq!(
        rope.line_len_utf16(row),
        m.line_len_utf16(row),
        "line_len_utf16({row})"
    );
    assert_eq!(
        rope.is_char_boundary(o),
        o <= len && m.boundary[o],
        "is_char_boundary({o})"
    );

    // Range views, between two char boundaries.
    let (x, y) = (m.clip_left(a % (len + 1)), m.clip_left(b % (len + 1)));
    let range = x.min(y)..x.max(y);
    let expected = &m.text[range.clone()];
    assert_eq!(
        rope.chunks_in_range(range.clone()).collect::<String>(),
        expected
    );
    let mut reversed: Vec<&str> = rope.reversed_chunks_in_range(range.clone()).collect();
    reversed.reverse();
    assert_eq!(reversed.concat(), expected);
    assert_eq!(rope.slice(range.clone()).to_string(), expected);
    assert_eq!(
        rope.chars_at(range.start).take(20).collect::<String>(),
        m.text[range.start..].chars().take(20).collect::<String>()
    );
    assert_eq!(
        rope.reversed_chars_at(range.end)
            .take(20)
            .collect::<String>(),
        m.text[..range.end]
            .chars()
            .rev()
            .take(20)
            .collect::<String>()
    );
    // Bytes allow bounds inside a char.
    let (bx, by) = (a % (len + 1), b % (len + 1));
    let brange = bx.min(by)..bx.max(by);
    assert_eq!(
        rope.bytes_in_range(brange.clone()).collect::<Vec<u8>>(),
        m.text.as_bytes()[brange]
    );
}

fn check_all(rope: &Rope, model: &Model, samples: &[(usize, usize)]) {
    check_structure(rope, model);
    // Every offset of short texts, plus random samples of long ones.
    if model.len() <= 48 {
        for o in 0..model.len() + 3 {
            check_sample(rope, model, o, o * 7 + 1);
        }
    }
    for &(a, b) in samples {
        check_sample(rope, model, a, b);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]

    /// Every §2.1 conversion, clip, slice and iterator against the `String` model.
    #[test]
    fn conversions_match_string_model(
        text in text_strategy(160),
        chunk_max in chunk_max_strategy(),
        samples in prop::collection::vec((any::<usize>(), any::<usize>()), 24),
    ) {
        let rope = build(&text, chunk_max);
        check_all(&rope, &Model::new(&text), &samples);
    }

    /// Random `replace`s (insert, delete, replace) keep the rope equal to the model, and
    /// every conversion stays right on the edited tree.
    #[test]
    fn edits_match_string_model(
        text in text_strategy(120),
        chunk_max in chunk_max_strategy(),
        edits in prop::collection::vec((any::<usize>(), any::<usize>(), text_strategy(6)), 1..8),
        samples in prop::collection::vec((any::<usize>(), any::<usize>()), 8),
    ) {
        let mut rope = build(&text, chunk_max);
        let mut model_text = text;
        for (a, b, insert) in edits {
            let m = Model::new(&model_text);
            let (x, y) = (m.clip_left(a % (m.len() + 1)), m.clip_left(b % (m.len() + 1)));
            let range = x.min(y)..x.max(y);
            rope.replace(range.clone(), &insert).unwrap();
            model_text.replace_range(range, &insert);
            check_all(&rope, &Model::new(&model_text), &samples);
        }
    }

    /// ED-M1-01: ranges as a caller might get them wrong (past the end, far past it, reversed,
    /// inside a char) never panic.
    ///
    /// - Reads clip: `clip_range` follows the rule in the crate docs (checked on the model), and
    ///   each read gives with the raw range what it gives with the clipped one, which is the
    ///   model's text there.
    /// - Writes refuse: `replace` with a wrong range returns the model's reason and leaves the
    ///   rope as it was; with a right one it edits as `String::replace_range` does.
    #[test]
    fn raw_ranges_never_panic_reads_clip_and_writes_refuse(
        text in text_strategy(80),
        chunk_max in chunk_max_strategy(),
        ranges in prop::collection::vec((any::<usize>(), any::<usize>(), text_strategy(4)), 1..6),
    ) {
        let mut rope = build(&text, chunk_max);
        let mut model_text = text;
        for (a, b, insert) in ranges {
            let m = Model::new(&model_text);
            let len = m.len();
            // Mostly near the text; one in eight ends anywhere up to `usize::MAX`.
            let (a, b) = (a % (len + 8), if b % 8 == 0 { b } else { b % (len + 8) });
            let start = m.clip_offset(a, Bias::Left);
            let want = if b <= a { start..start } else { start..m.clip_offset(b, Bias::Right) };
            prop_assert_eq!(rope.clip_range(a..b), want.clone());

            // Reads: the raw range reads as the clipped one, and that is the model's text.
            let piece = &model_text[want.clone()];
            prop_assert_eq!(rope.slice(a..b), rope.slice(want.clone()));
            prop_assert_eq!(rope.slice(a..b).to_string(), piece);
            prop_assert!(rope.chunks_in_range(a..b).eq(rope.chunks_in_range(want.clone())));
            prop_assert_eq!(rope.chunks_in_range(a..b).collect::<String>(), piece);
            prop_assert!(rope
                .reversed_chunks_in_range(a..b)
                .eq(rope.reversed_chunks_in_range(want.clone())));
            let mut back: Vec<&str> = rope.reversed_chunks_in_range(a..b).collect();
            back.reverse();
            prop_assert_eq!(back.concat(), piece);
            // Bytes keep mid-char bounds; only the end of the text and the order are enforced.
            let byte_end = b.min(len);
            let bytes = &model_text.as_bytes()[a.min(byte_end)..byte_end];
            prop_assert!(rope.bytes_in_range(a..b).eq(bytes.iter().copied()));
            prop_assert!(rope.chars_at(a).eq(model_text[start..].chars()));
            prop_assert!(rope.reversed_chars_at(a).eq(model_text[..start].chars().rev()));

            // Writes: refused with the model's reason and no change, or done as `str` does.
            let why = if a > b {
                Some(RangeError::Reversed { start: a, end: b })
            } else if b > len {
                Some(RangeError::PastEnd { end: b, len })
            } else if !m.boundary[a] {
                Some(RangeError::InsideChar { offset: a })
            } else if !m.boundary[b] {
                Some(RangeError::InsideChar { offset: b })
            } else {
                None
            };
            let before = rope.clone();
            let before_chunks = rope.chunk_count();
            match why {
                Some(why) => {
                    prop_assert_eq!(rope.check_range(a..b), Err(why));
                    prop_assert_eq!(rope.replace(a..b, &insert), Err(why));
                    prop_assert_eq!(&rope, &before);
                    prop_assert_eq!(rope.chunk_count(), before_chunks);
                }
                None => {
                    prop_assert_eq!(rope.replace(a..b, &insert), Ok(()));
                    model_text.replace_range(a..b, &insert);
                }
            }
            prop_assert_eq!(rope.to_string(), model_text.clone());
        }
        check_structure(&rope, &Model::new(&model_text));
    }

    /// `TextSummary` += is associative: summing the pieces of any split gives the summary of the whole.
    #[test]
    fn summary_of_pieces_sums_to_whole(
        text in text_strategy(80),
        cuts in prop::collection::vec(any::<usize>(), 0..6),
    ) {
        let model = Model::new(&text);
        let mut cuts: Vec<usize> = cuts.iter().map(|c| model.clip_left(c % (text.len() + 1))).collect();
        cuts.push(0);
        cuts.push(text.len());
        cuts.sort_unstable();
        let mut sum = TextSummary::default();
        for w in cuts.windows(2) {
            sum += &TextSummary::from_text(&text[w[0]..w[1]]);
        }
        prop_assert_eq!(sum, model.summary());
        prop_assert_eq!(TextSummary::from_text(&text), model.summary());
    }
}

#[test]
fn empty_rope() {
    let rope = Rope::new();
    let model = Model::new("");
    check_all(&rope, &model, &[(0, 0), (5, 9)]);
    assert_eq!(rope.chunk_count(), 0);
}

#[test]
fn surrogate_pairs_clip_left_and_right() {
    // "a😀b": 😀 is 4 bytes, 2 UTF-16 units at columns 1..3.
    let rope = Rope::from_str("a😀b\nx");
    assert_eq!(rope.point_utf16_to_offset(PointUtf16::new(0, 2)), 1);
    assert_eq!(
        rope.clip_point_utf16(PointUtf16::new(0, 2), Bias::Left),
        PointUtf16::new(0, 1)
    );
    assert_eq!(
        rope.clip_point_utf16(PointUtf16::new(0, 2), Bias::Right),
        PointUtf16::new(0, 3)
    );
    assert_eq!(rope.offset_to_point_utf16(3), PointUtf16::new(0, 1));
    assert_eq!(rope.offset_to_offset_utf16(5), OffsetUtf16(3));
    assert_eq!(rope.offset_utf16_to_offset(OffsetUtf16(2)), 1);
    assert_eq!(rope.point_to_offset(Point::new(0, 99)), 6);
    assert_eq!(rope.point_to_offset(Point::new(9, 0)), 8);
}

#[test]
fn typing_merges_into_neighbouring_chunks() {
    let mut rope = Rope::new();
    let mut text = String::new();
    for i in 0..10_000 {
        let ch = if i % 50 == 49 { "\n" } else { "x" };
        rope.push(ch);
        text.push_str(ch);
    }
    assert_eq!(rope.to_string(), text);
    // Appending one byte at a time must not leave one chunk per keystroke.
    let min_chunks = text.len().div_ceil(CHUNK_MAX);
    assert!(
        rope.chunk_count() <= 2 * min_chunks + 1,
        "{} chunks for {} bytes",
        rope.chunk_count(),
        text.len()
    );
}

#[test]
fn large_rope_spot_checks() {
    // ~600 KB with a deep tree; compares against the model at chosen points.
    let line = "fn main() { let ü = \"😀\"; }\n";
    let text = line.repeat(20_000);
    let rope = Rope::from_str(&text);
    let model = Model::new(&text);
    let samples: Vec<(usize, usize)> = (0..300)
        .map(|i| (i * 1_234_567 + 3, i * 7_654_321 + 5))
        .collect();
    check_all(&rope, &model, &samples);
}

// ---- ED-S4-03: `from_reader_parallel` ----

/// A reader that hands out its bytes in the given read sizes (cycled), to hit every read seam.
struct ShortReads<'a> {
    bytes: &'a [u8],
    sizes: Vec<usize>,
    next: usize,
}

impl std::io::Read for ShortReads<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let size = self.sizes[self.next % self.sizes.len()].max(1);
        self.next += 1;
        let n = size.min(buf.len()).min(self.bytes.len());
        buf[..n].copy_from_slice(&self.bytes[..n]);
        self.bytes = &self.bytes[n..];
        Ok(n)
    }
}

fn load(bytes: &[u8], threads: usize, block: usize, sizes: Vec<usize>) -> std::io::Result<Rope> {
    let reader = ShortReads {
        bytes,
        sizes,
        next: 0,
    };
    Rope::from_reader_parallel_with_block(reader, threads, &crate::CancelFlag::default(), block)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases() / 10, ..ProptestConfig::default() })]

    /// Tiny blocks put block seams inside 2/3/4-byte chars; the result must equal `from_str`
    /// in text, summary and chunk rules, and every conversion must still match the model.
    #[test]
    fn parallel_load_matches_string_model(
        text in text_strategy(160),
        threads in 1usize..4,
        block in 4usize..40,
        sizes in prop::collection::vec(1usize..50, 1..4),
        samples in prop::collection::vec((any::<usize>(), any::<usize>()), 8),
    ) {
        let rope = load(text.as_bytes(), threads, block, sizes).unwrap();
        check_all(&rope, &Model::new(&text), &samples);
    }

    /// One bad byte anywhere: `InvalidData`, and the message names the first bad offset.
    #[test]
    fn parallel_load_reports_first_bad_byte(
        text in text_strategy(80),
        at in any::<usize>(),
        bad in prop_oneof![Just(0x80u8), Just(0xFF), Just(0xC3), Just(0xF0)],
        block in 4usize..40,
    ) {
        let mut bytes = text.into_bytes();
        let at = at % (bytes.len() + 1);
        bytes.insert(at, bad);
        let expected = std::str::from_utf8(&bytes).unwrap_err().valid_up_to();
        let err = load(&bytes, 2, block, vec![7]).unwrap_err();
        prop_assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        prop_assert_eq!(err.to_string(), format!("not UTF-8 at byte {expected}"));
    }
}

#[test]
fn parallel_load_edge_cases() {
    assert!(load(b"", 2, 8, vec![3]).unwrap().is_empty());
    // A char cut by end of input is an error, not dropped.
    let err = load("ab😀".as_bytes()[..5].as_ref(), 1, 4, vec![2]).unwrap_err();
    assert_eq!(err.to_string(), "not UTF-8 at byte 2");
    // The default block size and the global pool.
    let text = "satır ünlü 😀 €\n".repeat(200_000); // ~4 MB, several blocks
    let rope =
        Rope::from_reader_parallel(text.as_bytes(), 0, &crate::CancelFlag::default()).unwrap();
    assert_eq!(rope.summary(), TextSummary::from_text(&text));
    assert_eq!(rope.to_string(), text);
    assert!(
        rope.raw_chunks()
            .all(|c| !c.is_empty() && c.len() <= CHUNK_MAX)
    );
}

#[test]
fn parallel_load_stops_when_cancelled() {
    let cancel = crate::CancelFlag::default();
    cancel.cancel();
    let err = Rope::from_reader_parallel("abc\n".repeat(1000).as_bytes(), 2, &cancel).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::Interrupted);
}

/// Runs `f` on its own thread and fails the test if it has not returned after `secs`: a hang
/// becomes a failure instead of a stuck test run.
fn within<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(f());
    });
    wait.recv_timeout(std::time::Duration::from_secs(secs))
        .expect("from_reader_parallel hung")
}

/// `threads = 0` from inside a pool: the caller is a pool worker, so while it waits for a token it
/// has to run the tasks itself (review of PR #134: a 1-thread pool used to wait forever).
#[test]
fn parallel_load_inside_a_pool_does_not_hang() {
    use rayon::prelude::*;
    let text: String = "ab€\ncd😀\n".repeat(40);
    let expected = Rope::from_str(&text);

    let one = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let rope = within(120, {
        let text = text.clone();
        move || one.install(|| load(text.as_bytes(), 0, 8, vec![7]).unwrap())
    });
    assert_eq!(rope.to_string(), text);
    assert_eq!(rope.summary(), expected.summary());

    // Many files opened at once on a small pool: every worker is also a reader.
    let four = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let ropes = within(120, {
        let text = text.clone();
        move || {
            four.install(|| {
                (0..16)
                    .into_par_iter()
                    .map(|_| load(text.as_bytes(), 0, 8, vec![5]).unwrap())
                    .collect::<Vec<_>>()
            })
        }
    });
    for rope in ropes {
        assert_eq!(rope.to_string(), text);
    }
}

/// A task that panics must not take its block token with it: the reader would wait forever and the
/// panic would never reach the caller (review of PR #134). Every task panics here, so with lost
/// tokens the reader stops after `threads + 2` blocks.
#[test]
fn parallel_load_surfaces_a_task_panic() {
    let text = "abc\n".repeat(100);
    for threads in [1, 2, 0] {
        let text = text.clone();
        let result = within(120, move || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let shared = crate::load::Shared::panicking_from(0);
                let cancel = crate::CancelFlag::default();
                Rope::load_blocks(text.as_bytes(), threads, &cancel, 8, shared)
            }))
        });
        let panic = result.expect_err("the task's panic reaches the caller");
        let message = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .unwrap_or_default();
        assert!(message.contains("task for block"), "{message}");
    }
}
