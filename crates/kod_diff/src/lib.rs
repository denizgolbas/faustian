//! `kod_diff` (spike subset): the deterministic line diff of two texts.
//!
//! plan/04-editor-core-deep.md §2.8 gives `diff_texts` one hard rule: the same two texts give the
//! same hunks on every OS and in every run, because hunk ids in the review ledger are positions in
//! its result (§3.5). This crate is that one function, for `apply_at` (ED-S4-06) and ledger replay
//! (ED-S4-12). `BufferDiff`, word diffs and git bases are ED-M1-26 and are not here.
//!
//! The diff is imara-diff's histogram algorithm over lines, followed by its slider pass with the
//! indentation heuristic (the same idea as git's `--indent-heuristic`). Nothing in it depends on
//! time, on thread count or on hash order: lines are numbered in order of first appearance and
//! the algorithm only sees those numbers.

use std::ops::Range;

use imara_diff::{Algorithm, Diff, InternedInput};

/// Names the algorithm and its settings. A ledger records it with every observed file; a change
/// that can move a hunk needs a new name (§4.3).
pub const DIFF_ALGO: &str = "histogram-v1";

/// One replaced run of lines.
///
/// A line is everything up to and including its `\n`; text after the last `\n` is a line without
/// one. So the byte ranges always cover whole lines, and replacing `before` in the old text with
/// the bytes of `after` in the new text, for every hunk, turns the old text into the new one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextHunk {
    /// Lines of the old text that go.
    pub before_rows: Range<u32>,
    /// Lines of the new text that come.
    pub after_rows: Range<u32>,
    /// `before_rows` as bytes of the old text.
    pub before: Range<usize>,
    /// `after_rows` as bytes of the new text.
    pub after: Range<usize>,
}

/// The hunks that turn `old` into `new`, in order. Hunks never touch each other: at least one
/// unchanged line lies between two of them.
pub fn diff_texts(old: &str, new: &str) -> Vec<TextHunk> {
    let input = InternedInput::new(old, new);
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    let old_starts = line_starts(old);
    let new_starts = line_starts(new);
    diff.hunks()
        .map(|hunk| TextHunk {
            before: old_starts[hunk.before.start as usize]..old_starts[hunk.before.end as usize],
            after: new_starts[hunk.after.start as usize]..new_starts[hunk.after.end as usize],
            before_rows: hunk.before,
            after_rows: hunk.after,
        })
        .collect()
}

/// Where each line starts, plus the length of the text: `starts[row]..starts[row + 1]` is a line.
/// Uses the diff's own line splitter, so rows here are rows there.
fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    let mut at = 0;
    for line in imara_diff::sources::lines(text) {
        at += line.len();
        starts.push(at);
    }
    debug_assert_eq!(at, text.len());
    starts
}

/// `old` with `hunks` applied, taking the new lines from `new`.
pub fn apply_hunks(old: &str, new: &str, hunks: &[TextHunk]) -> String {
    let mut out = String::with_capacity(new.len());
    let mut at = 0;
    for hunk in hunks {
        out.push_str(&old[at..hunk.before.start]);
        out.push_str(&new[hunk.after.clone()]);
        at = hunk.before.end;
    }
    out.push_str(&old[at..]);
    out
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn hunks_are_whole_lines_with_their_endings() {
        let old = "a\nb\nc\nd\n";
        let new = "a\nB\nc\nd\ne";
        let hunks = diff_texts(old, new);
        assert_eq!(
            hunks,
            [
                TextHunk {
                    before_rows: 1..2,
                    after_rows: 1..2,
                    before: 2..4,
                    after: 2..4,
                },
                TextHunk {
                    before_rows: 4..4,
                    after_rows: 4..5,
                    before: 8..8,
                    after: 8..9,
                },
            ]
        );
        assert_eq!(apply_hunks(old, new, &hunks), new);
    }

    #[test]
    fn a_missing_final_newline_is_part_of_the_last_line() {
        let (old, new) = ("x\ny", "x\ny\nz\n");
        let hunks = diff_texts(old, new);
        assert_eq!(hunks.len(), 1);
        assert_eq!(
            (&old[hunks[0].before.clone()], &new[hunks[0].after.clone()]),
            ("y", "y\nz\n")
        );
        assert_eq!(apply_hunks(old, new, &hunks), new);
        assert!(diff_texts(old, old).is_empty());
        assert_eq!(diff_texts("", "a\n").len(), 1);
        assert_eq!(diff_texts("a\n", "").len(), 1);
        assert!(diff_texts("", "").is_empty());
    }

    fn lines() -> impl Strategy<Value = String> {
        let line = prop_oneof![
            4 => "[ab]{0,2}",
            1 => Just("    }".to_string()),
            1 => Just("é€".to_string()),
        ];
        (prop::collection::vec(line, 0..24), any::<bool>()).prop_map(|(lines, newline)| {
            let mut text = lines.join("\n");
            if newline && !text.is_empty() {
                text.push('\n');
            }
            text
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 2_000,
            failure_persistence: None,
            ..ProptestConfig::default()
        })]

        /// The hunks turn the old text into the new one, lie on line boundaries, are in order and
        /// apart, and come out the same when asked again.
        #[test]
        fn hunks_rebuild_the_new_text(old in lines(), new in lines()) {
            let hunks = diff_texts(&old, &new);
            prop_assert_eq!(apply_hunks(&old, &new, &hunks), new.clone());
            prop_assert_eq!(&diff_texts(&old, &new), &hunks);
            let (mut old_at, mut new_at) = (0, 0);
            for (i, hunk) in hunks.iter().enumerate() {
                prop_assert!(!hunk.before.is_empty() || !hunk.after.is_empty());
                prop_assert!(hunk.before.start >= old_at && hunk.after.start >= new_at);
                if i > 0 {
                    prop_assert!(hunk.before.start > old_at, "hunks touch");
                }
                for (text, at) in [(&old, hunk.before.start), (&new, hunk.after.start)] {
                    prop_assert!(at == 0 || text.as_bytes()[at - 1] == b'\n');
                }
                (old_at, new_at) = (hunk.before.end, hunk.after.end);
            }
        }
    }
}
