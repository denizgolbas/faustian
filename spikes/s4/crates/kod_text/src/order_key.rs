//! `OrderKey`: a dense, totally ordered key that fixes a fragment's place in the document.
//!
//! Fragments move as text is edited, so "the 17th fragment" is not a stable name. Each fragment
//! instead gets a key such that document order equals key order, and a key never changes while the
//! fragment lives. Between any two keys there is always room for another one, so inserting never
//! renumbers the neighbours.
//!
//! A key is a string of `u64` digits compared lexicographically (a prefix sorts before its
//! extensions). This is the dense-identifier idea of Logoot (Weiss, Urso, Molli, 2009) and LSEQ
//! (Nédelec et al., 2013), also known as fractional indexing. The allocation rule here is our own:
//! take a fixed step away from one neighbour while the gap is wide, and halve the gap when it is
//! not, so that a run of insertions in one direction costs no extra digits.
//!
//! Keys never leave the buffer (anchors and operations do not contain them), so the buffer may
//! renumber all of them at any time. It does so when a key grows past a few digits, which only
//! happens when text keeps being inserted between the two most recent insertions.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

/// Digits kept inline. Longer keys go to the heap.
const INLINE: usize = 2;

#[derive(Clone)]
pub(crate) struct OrderKey(Repr);

#[derive(Clone)]
enum Repr {
    Inline { len: u8, digits: [u64; INLINE] },
    Heap(Arc<[u64]>),
}

impl OrderKey {
    /// Sorts before every key a fragment can have. Never given to a fragment.
    pub(crate) const MIN: OrderKey = OrderKey(Repr::Inline {
        len: 0,
        digits: [0; INLINE],
    });

    /// Step for newly inserted text: 2^40 insertions in a row fit in one digit.
    pub(crate) const INSERT_STEP: u64 = 1 << 24;
    /// Step for the tail of a split fragment. It is wide so that the text typed at the split
    /// (which lands between the new text and this tail) can keep taking `INSERT_STEP`s.
    pub(crate) const TAIL_STEP: u64 = 1 << 48;

    pub(crate) fn digits(&self) -> &[u64] {
        match &self.0 {
            Repr::Inline { len, digits } => digits.get(..*len as usize).unwrap_or(digits),
            Repr::Heap(digits) => digits,
        }
    }

    pub(crate) fn is_min(&self) -> bool {
        self.digits().is_empty()
    }

    /// The first digit (0 for [`OrderKey::MIN`]). Keys compare by it first, so it is a cheap
    /// first sort key that needs no look at the rest.
    pub(crate) fn first_digit(&self) -> u64 {
        self.digits().first().copied().unwrap_or(0)
    }

    /// The key of fragment `index` when a buffer's fragments are renumbered: one digit, evenly
    /// spread, so every gap is as wide as it can be.
    pub(crate) fn spaced(index: usize, count: usize) -> OrderKey {
        let spacing = (u64::MAX / (count as u64 + 1)).max(1);
        let mut digits = [0; INLINE];
        digits[0] = (index as u64 + 1) * spacing;
        OrderKey(Repr::Inline { len: 1, digits })
    }

    /// A key strictly between `lo` and `hi`; `hi = None` means "no upper bound".
    ///
    /// At the first digit where there is room, the result is one `step` away from the neighbour
    /// named by `near`, or the midpoint when the gap is narrower than two steps. When the two keys
    /// are adjacent at a digit, the result extends `lo` by one more digit.
    ///
    /// The caller passes the neighbour it expects the *next* insertion to stay away from: `Lo` when
    /// typing forwards (the next key will go after this one), `Hi` when text keeps being put before
    /// the last insertion. Either run then takes whole steps and never adds a digit.
    ///
    /// A key never ends in digit 0, which keeps room below every key.
    ///
    /// Needs `lo < hi`. Should a caller break that, the result is still above `lo` (the bound
    /// `hi` is dropped from the digit where it stops being above `lo`), and a debug build stops.
    pub(crate) fn between(lo: &OrderKey, hi: Option<&OrderKey>, step: u64, near: Near) -> OrderKey {
        let lo = lo.digits();
        let mut hi = hi.map(OrderKey::digits);
        let mut inline = [0u64; INLINE];
        let mut spilled: Vec<u64> = Vec::new();
        let mut n = 0;
        let mut push = |digit: u64| {
            if let Some(slot) = inline.get_mut(n) {
                *slot = digit;
            } else {
                if n == INLINE {
                    spilled.extend_from_slice(&inline);
                }
                spilled.push(digit);
            }
            n += 1;
        };

        for i in 0.. {
            let low = lo.get(i).copied().unwrap_or(0);
            // `hi`'s digit here; none left, or one below `lo`'s, means `hi <= lo`.
            let bound = hi.map(|hi| hi.get(i).map(|&digit| digit as u128));
            let high: u128 = match bound {
                Some(Some(digit)) if digit >= low as u128 => digit,
                None => 1 << 64,
                Some(_) => {
                    // `hi` is `Some` here, so a debug build stops.
                    debug_assert!(hi.is_none(), "OrderKey::between needs lo < hi");
                    hi = None;
                    1 << 64
                }
            };
            let gap = high - low as u128;
            if gap >= 2 {
                let step = (step.max(1) as u128).min(gap / 2);
                push(match near {
                    Near::Lo => (low as u128 + step) as u64,
                    Near::Hi => (high - step) as u64,
                });
                break;
            }
            push(low);
            if gap == 1 {
                // The result now sorts below `hi` whatever follows.
                hi = None;
            }
        }

        if n <= INLINE {
            OrderKey(Repr::Inline {
                len: n as u8,
                digits: inline,
            })
        } else {
            OrderKey(Repr::Heap(spilled.into()))
        }
    }
}

/// Which neighbour a new key stays close to; see [`OrderKey::between`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Near {
    Lo,
    Hi,
}

impl PartialEq for OrderKey {
    fn eq(&self, other: &Self) -> bool {
        self.digits() == other.digits()
    }
}

impl Eq for OrderKey {}

impl PartialOrd for OrderKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.digits().cmp(other.digits())
    }
}

impl fmt::Debug for OrderKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Key{:x?}", self.digits())
    }
}

impl Default for OrderKey {
    fn default() -> Self {
        OrderKey::MIN
    }
}

#[cfg(test)]
impl OrderKey {
    pub(crate) fn test_from(digits: &[u64]) -> Self {
        if digits.len() <= INLINE {
            let mut inline = [0; INLINE];
            inline[..digits.len()].copy_from_slice(digits);
            OrderKey(Repr::Inline {
                len: digits.len() as u8,
                digits: inline,
            })
        } else {
            OrderKey(Repr::Heap(digits.into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn key(digits: &[u64]) -> OrderKey {
        OrderKey::test_from(digits)
    }

    const STEP: u64 = OrderKey::INSERT_STEP;

    fn after(lo: &OrderKey, hi: Option<&OrderKey>) -> OrderKey {
        OrderKey::between(lo, hi, STEP, Near::Lo)
    }

    fn before(lo: &OrderKey, hi: Option<&OrderKey>) -> OrderKey {
        OrderKey::between(lo, hi, STEP, Near::Hi)
    }

    #[test]
    fn between_handles_the_edge_shapes() {
        // The digit one step below the top of the range.
        let top = 0u64.wrapping_sub(STEP);
        // Empty tree: first key.
        assert_eq!(after(&OrderKey::MIN, None), key(&[STEP]));
        assert_eq!(before(&OrderKey::MIN, None), key(&[top]));
        // Appending keeps one digit.
        assert_eq!(after(&key(&[5]), None), key(&[5 + STEP]));
        // Wide gap: one step from the chosen neighbour.
        let wide = key(&[10 * STEP]);
        assert_eq!(after(&key(&[STEP]), Some(&wide)), key(&[2 * STEP]));
        assert_eq!(before(&key(&[STEP]), Some(&wide)), key(&[9 * STEP]));
        // Narrow gap: midpoint, whichever neighbour.
        assert_eq!(after(&key(&[10]), Some(&key(&[20]))), key(&[15]));
        assert_eq!(before(&key(&[10]), Some(&key(&[20]))), key(&[15]));
        // Adjacent digits: extend `lo`.
        assert_eq!(after(&key(&[10]), Some(&key(&[11]))), key(&[10, STEP]));
        assert_eq!(before(&key(&[10]), Some(&key(&[11]))), key(&[10, top]));
        // Below the smallest possible one-digit key.
        assert_eq!(after(&OrderKey::MIN, Some(&key(&[1]))), key(&[0, STEP]));
        // `hi` extends `lo`.
        assert_eq!(after(&key(&[7]), Some(&key(&[7, 9]))), key(&[7, 4]));
        assert_eq!(before(&key(&[7]), Some(&key(&[7, 9]))), key(&[7, 5]));
        assert_eq!(after(&key(&[7]), Some(&key(&[7, 1]))), key(&[7, 0, STEP]));
        // The top of the digit range.
        assert_eq!(after(&key(&[u64::MAX]), None), key(&[u64::MAX, STEP]));
    }

    #[test]
    fn typing_forwards_stays_at_one_digit() {
        let mut last = after(&OrderKey::MIN, None);
        for _ in 0..100_000 {
            let next = after(&last, None);
            assert!(next > last);
            last = next;
        }
        assert_eq!(last.digits().len(), 1);
    }

    #[test]
    fn typing_backwards_stays_at_two_digits() {
        let mut first = after(&OrderKey::MIN, None);
        for _ in 0..100_000 {
            let next = before(&OrderKey::MIN, Some(&first));
            assert!(next < first);
            first = next;
        }
        assert_eq!(first.digits().len(), 2);
    }

    #[test]
    fn spaced_keys_increase_and_leave_room() {
        for count in [1usize, 2, 7, 1_000_000] {
            let first = OrderKey::spaced(0, count);
            let last = OrderKey::spaced(count - 1, count);
            assert!(OrderKey::MIN < first && first <= last);
            assert!(first.digits()[0] >= u64::MAX / (count as u64 + 1));
            if count > 1 {
                assert!(OrderKey::spaced(0, count) < OrderKey::spaced(1, count));
            }
        }
    }

    #[test]
    fn heap_and_inline_keys_compare_by_digits() {
        let long = key(&[3, 0, 0, 9]);
        assert!(matches!(long.0, Repr::Heap(_)));
        assert!(key(&[3]) < long && long < key(&[3, 1]));
        assert_eq!(long, key(&[3, 0, 0, 9]));
        assert!(OrderKey::MIN < key(&[0, 1]));
    }

    proptest! {
        /// Whatever keys exist, a new key between two neighbours sorts strictly between them and
        /// never ends in 0. Tiny steps and a tiny first digit force deep keys.
        #[test]
        fn between_is_strictly_between(
            picks in prop::collection::vec((any::<u16>(), 0u8..4), 1..400),
            first in 1u64..4,
        ) {
            let mut keys = vec![key(&[first])];
            for (pick, kind) in picks {
                let (step, near) = match kind {
                    0 => (1, Near::Lo),
                    1 => (3, Near::Hi),
                    2 => (OrderKey::INSERT_STEP, Near::Hi),
                    _ => (OrderKey::TAIL_STEP, Near::Lo),
                };
                // Insert at slot `at`: between keys[at - 1] (or MIN) and keys[at] (or nothing).
                let at = pick as usize % (keys.len() + 1);
                let lo = if at == 0 { OrderKey::MIN } else { keys[at - 1].clone() };
                let new = OrderKey::between(&lo, keys.get(at), step, near);
                prop_assert!(new > lo, "{new:?} <= {lo:?}");
                if let Some(hi) = keys.get(at) {
                    prop_assert!(&new < hi, "{new:?} >= {hi:?}");
                }
                prop_assert_ne!(*new.digits().last().unwrap(), 0);
                keys.insert(at, new);
            }
        }
    }
}
