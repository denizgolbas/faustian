//! `kod_sum_tree`: the one door to the sum-tree for every `kod_*` crate.
//!
//! The code is Zed's `gpui_sum_tree` 0.3.0 (Apache-2.0), vendored unchanged under
//! `vendor/gpui_sum_tree`; see `NOTICE` in this crate. Other crates depend on
//! `kod_sum_tree`, never on the vendored package directly, so that swapping or
//! patching the tree later touches one place.

pub use sum_tree::*;

#[cfg(test)]
mod tests {
    use super::*;

    /// A chunk that only knows its length: enough to prove the re-export, summaries and seeking.
    #[derive(Clone, Debug)]
    struct Chunk(usize);

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
    struct Len(usize);

    impl ContextLessSummary for Len {
        fn zero() -> Self {
            Len(0)
        }
        fn add_summary(&mut self, other: &Self) {
            self.0 += other.0;
        }
    }

    impl Item for Chunk {
        type Summary = Len;
        fn summary(&self, _: ()) -> Len {
            Len(self.0)
        }
    }

    #[test]
    fn summary_sums_over_items() {
        let tree = SumTree::from_iter((1..=100).map(Chunk), ());
        assert_eq!(*tree.summary(), Len(5050));
        assert_eq!(tree.items(()).len(), 100);
    }

    #[test]
    fn seek_by_dimension_finds_the_item() {
        // Chunks of length 1..=100; offset 5050 - 100 = 4950 starts the last one.
        let tree = SumTree::from_iter((1..=100).map(Chunk), ());
        let mut cursor = tree.cursor::<Len>(());
        cursor.seek(&Len(4950), Bias::Right);
        assert_eq!(cursor.item().map(|c| c.0), Some(100));
        assert_eq!(*cursor.start(), Len(4950));
    }
}
