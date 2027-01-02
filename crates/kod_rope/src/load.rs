//! ED-S4-03: build a rope from a reader on several threads (the Zed PR #7731 idea, plan/04 §2.1).
//!
//! The calling thread reads fixed-size blocks; each block is cut at a char boundary (an incomplete
//! char at its end moves to the next block) and handed to a rayon task. A task checks UTF-8, cuts
//! its block into chunks and builds a sub-tree; the caller then links the sub-trees in order. At
//! most `threads + 2` blocks are in memory at once, so the peak is the rope plus a few blocks,
//! not the rope plus the whole file.

use std::io::{self, Read};
#[cfg(test)]
use std::sync::Condvar;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use kod_sum_tree::SumTree;

use crate::chunk::{self, CHUNK_MAX, Chunk};
use crate::{CancelFlag, Rope};

/// Bytes per block: 4096 full chunks (4 MiB at the default `CHUNK_MAX` 1024). A block's chunks never span two
/// blocks, so each block leaves one short chunk and a few part-filled tree nodes behind; tying the
/// block to the chunk count keeps that loss near 0.5 % at every chunk size (spikes/zw4cd2/RAPOR.md).
pub const BLOCK: usize = 4096 * CHUNK_MAX;

impl Rope {
    /// Reads `r` to the end and builds the rope on `threads` worker threads (0: the current rayon
    /// pool, which is the global one unless called from inside another pool). The read itself runs
    /// on the calling thread, overlapped with the workers.
    ///
    /// Errors: the reader's own errors; `InvalidData` if the bytes are not UTF-8 (the message gives
    /// the offset of the first bad byte); `Interrupted` if `cancel` is set before the end; `Other`
    /// if a worker could not build its block (no rope is better than one with a hole in it).
    /// Line endings are kept as they are (the rope counts rows by `\n` only).
    ///
    /// A task that panics is not turned into an error: the panic goes on in the caller, once the
    /// other tasks are done.
    pub fn from_reader_parallel(
        r: impl Read,
        threads: usize,
        cancel: &CancelFlag,
    ) -> io::Result<Self> {
        Self::load_blocks(r, threads, cancel, BLOCK, Shared::default())
    }

    /// [`Rope::from_reader_parallel`] with a chosen block size (at least 4). Tests use tiny blocks
    /// to put many block seams into a short text.
    #[cfg(test)]
    pub(crate) fn from_reader_parallel_with_block(
        r: impl Read,
        threads: usize,
        cancel: &CancelFlag,
        block: usize,
    ) -> io::Result<Self> {
        Self::load_blocks(r, threads, cancel, block, Shared::default())
    }

    pub(crate) fn load_blocks(
        mut r: impl Read,
        threads: usize,
        cancel: &CancelFlag,
        block: usize,
        shared: Shared,
    ) -> io::Result<Self> {
        // A block must hold a whole char.
        let block = block.max(4);
        let read = if threads == 0 {
            let in_flight = rayon::current_num_threads() + 2;
            // The caller may be a worker of this pool: while it waits for a token it must run the
            // pool's tasks itself, or a full pool waits on itself forever.
            rayon::in_place_scope(|s| {
                read_blocks(&mut r, cancel, block, in_flight, &shared, s, Wait::HelpPool)
            })
        } else {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .map_err(io::Error::other)?;
            // The caller is never a worker of a pool built here, so a plain wait is safe.
            pool.in_place_scope(|s| {
                read_blocks(&mut r, cancel, block, threads + 2, &shared, s, Wait::Block)
            })
        };
        // The scope has joined: every task is done.
        read?;
        let failed = shared.failed.load(Ordering::Relaxed);
        if let Some(offset) = shared
            .bad_utf8
            .into_inner()
            .unwrap_or_else(|e| e.into_inner())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("not UTF-8 at byte {offset}"),
            ));
        }
        // `failed` with no bad byte: a task's token was dropped while its thread was unwinding.
        // That task may have finished and the scope returned normally, so a block may be
        // missing; say so instead of handing back a rope with a hole in it (review of PR #134).
        if failed {
            return Err(io::Error::other("a block's task failed"));
        }
        if cancel.is_cancelled() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        let mut trees = shared.trees.into_inner().unwrap_or_else(|e| e.into_inner());
        trees.sort_unstable_by_key(|&(index, _)| index);
        let mut chunks = SumTree::new(());
        for (_, tree) in trees {
            chunks.append(tree, ());
        }
        Ok(Rope { chunks })
    }
}

/// What the tasks hand back.
#[derive(Default)]
pub(crate) struct Shared {
    /// (block index, sub-tree), in completion order.
    trees: Mutex<Vec<(usize, SumTree<Chunk>)>>,
    /// Smallest byte offset of a UTF-8 error.
    bad_utf8: Mutex<Option<usize>>,
    /// Set on a UTF-8 error, so the reader and the other tasks stop early.
    failed: AtomicBool,
    /// Tests only: tasks for blocks from this index on panic.
    #[cfg(test)]
    panic_from_block: Option<usize>,
}

impl Shared {
    /// Tests only: every task for block `from` or later panics.
    #[cfg(test)]
    pub(crate) fn panicking_from(from: usize) -> Self {
        Shared {
            panic_from_block: Some(from),
            ..Shared::default()
        }
    }

    fn stopped(&self, cancel: &CancelFlag) -> bool {
        cancel.is_cancelled() || self.failed.load(Ordering::Relaxed)
    }
}

/// How the reader waits for a free token.
#[derive(Clone, Copy)]
enum Wait {
    /// Block on the channel.
    Block,
    /// Run pending pool tasks while no token is free (the caller may be a pool worker).
    HelpPool,
}

/// Tests only: how many times a reader on a pool worker found nothing to run and waited for a
/// token, and a signal for each time.
#[cfg(test)]
pub(crate) static IDLE_WAITS: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// Takes one token, waiting as `wait` says. A blocking `recv` on a pool worker would hold the very
/// thread that has to run the tasks that give tokens back.
///
/// The reader holds a sender for as long as it takes tokens, so the channel is never closed here;
/// if it were, there would be no token to wait for, and it returns.
fn take_token(tokens: &mpsc::Receiver<()>, wait: Wait) {
    if let Wait::HelpPool = wait {
        loop {
            match tokens.try_recv() {
                Ok(()) | Err(mpsc::TryRecvError::Disconnected) => return,
                Err(mpsc::TryRecvError::Empty) => {}
            }
            match rayon::yield_now() {
                // Ran a task; it may have given a token back.
                Some(rayon::Yield::Executed) => {}
                // Nothing to run here: our tasks are on other workers. Wait a little for a token,
                // then look for work again.
                Some(rayon::Yield::Idle) => {
                    #[cfg(test)]
                    {
                        *lock(&IDLE_WAITS.0) += 1;
                        IDLE_WAITS.1.notify_all();
                    }
                    match tokens.recv_timeout(Duration::from_millis(1)) {
                        Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                }
                // Not a pool thread: nothing to help with.
                None => break,
            }
        }
    }
    // `Err` only when the channel is closed: nothing to wait for.
    let _ = tokens.recv();
}

fn read_blocks<'scope>(
    r: &mut impl Read,
    cancel: &'scope CancelFlag,
    block: usize,
    in_flight: usize,
    shared: &'scope Shared,
    s: &rayon::Scope<'scope>,
    wait: Wait,
) -> io::Result<()> {
    // A token per block that may be in memory; a task gives its token back when it is done.
    let (give_back, tokens) = mpsc::channel::<()>();
    // `tokens` lives until this function returns, so these sends cannot fail.
    for _ in 0..in_flight {
        let _ = give_back.send(());
    }
    let mut carry: Vec<u8> = Vec::new();
    let mut offset = 0;
    let mut index = 0;
    loop {
        if shared.stopped(cancel) {
            return Ok(());
        }
        take_token(&tokens, wait);
        let mut buf = Vec::with_capacity(block + 4);
        buf.append(&mut carry);
        let want = block.saturating_sub(buf.len()).max(1);
        let got = r.by_ref().take(want as u64).read_to_end(&mut buf)?;
        let eof = got < want;
        let cut = if eof {
            buf.len()
        } else {
            complete_prefix(&buf)
        };
        carry = buf.split_off(cut);
        if buf.is_empty() {
            let _ = give_back.send(());
        } else {
            let token = Token {
                give_back: give_back.clone(),
                shared,
            };
            let start = offset;
            s.spawn(move |_| {
                build_block(&buf, start, index, cancel, shared);
                // Free the block before its token lets the reader take another one.
                drop(buf);
                drop(token);
            });
            offset += cut;
            index += 1;
        }
        if eof {
            return Ok(());
        }
    }
}

/// A task's claim on one in-flight block. It goes back to the reader when the task ends, also when
/// the task panics: a lost token would leave the reader waiting forever, and the scope would never
/// get to re-raise the panic.
struct Token<'a> {
    give_back: mpsc::Sender<()>,
    shared: &'a Shared,
}

impl Drop for Token<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            // Stop reading; the scope re-raises the panic once the running tasks are done.
            self.shared.failed.store(true, Ordering::Relaxed);
        }
        // The reader may have returned already (error or cancel); then nobody listens.
        let _ = self.give_back.send(());
    }
}

fn build_block(buf: &[u8], start: usize, index: usize, cancel: &CancelFlag, shared: &Shared) {
    if cancel.is_cancelled() {
        return;
    }
    #[cfg(test)]
    if shared.panic_from_block.is_some_and(|from| index >= from) {
        panic!("test: task for block {index} panics");
    }
    // Validate even after another block failed: an earlier block may hold an earlier error.
    match std::str::from_utf8(buf) {
        Ok(_) if shared.failed.load(Ordering::Relaxed) => {}
        Ok(text) => {
            let tree = SumTree::from_iter(chunk::split_into_chunks(text).map(Chunk::new), ());
            lock(&shared.trees).push((index, tree));
        }
        Err(e) => {
            let at = start + e.valid_up_to();
            let mut bad = lock(&shared.bad_utf8);
            *bad = Some(bad.map_or(at, |b| b.min(at)));
            shared.failed.store(true, Ordering::Relaxed);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Length of the prefix of `buf` that ends on a char boundary: all but an incomplete char at the
/// very end. Bytes that are not UTF-8 at all stay in, for the validator to report.
fn complete_prefix(buf: &[u8]) -> usize {
    let len = buf.len();
    for (back, &b) in buf
        .iter()
        .rev()
        .take(4)
        .enumerate()
        .map(|(i, b)| (i + 1, b))
    {
        // Continuation bytes are 0b10xx_xxxx; anything else starts a char (or is invalid).
        if (b as i8) >= -0x40 {
            let need = match b {
                0xC0..=0xDF => 2,
                0xE0..=0xEF => 3,
                0xF0..=0xF7 => 4,
                _ => 1,
            };
            return if back >= need { len } else { len - back };
        }
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two blocks with a UTF-8 error each, finishing in either order: the error reported is the
    /// earlier one. A task that skips validation once `failed` is set would report the later
    /// block's error when that block finishes first (review of PR #134: the proptest only reached
    /// this order by timing).
    #[test]
    fn lowest_bad_offset_wins_in_any_finish_order() {
        let early = b"ab\xFFcd"; // block 0 at byte 0, bad byte at 2
        let late = b"xyz\xFE"; // block 1 at byte 5, bad byte at 8
        for early_first in [false, true] {
            let shared = Shared::default();
            let cancel = CancelFlag::default();
            let mut order = [(early.as_slice(), 0, 0), (late.as_slice(), 5, 1)];
            if !early_first {
                order.reverse();
            }
            for (buf, start, index) in order {
                build_block(buf, start, index, &cancel, &shared);
            }
            assert!(shared.failed.load(Ordering::Relaxed));
            assert_eq!(
                *lock(&shared.bad_utf8),
                Some(2),
                "early_first: {early_first}"
            );
            assert!(lock(&shared.trees).is_empty());
        }
    }

    /// `failed` set with no bad byte (a token dropped while its thread was unwinding, with the
    /// scope still returning normally) is an error: the blocks after it may never have been
    /// built, and a rope with a hole in it must not come back as `Ok` (review of PR #134).
    #[test]
    fn a_failure_with_no_bad_byte_is_an_error_not_a_short_rope() {
        let shared = Shared::default();
        shared.failed.store(true, Ordering::Relaxed);
        let cancel = CancelFlag::default();
        let got = Rope::load_blocks(&b"abcdefgh"[..], 1, &cancel, 4, shared);
        let err = got.err().map(|e| (e.kind(), e.to_string()));
        assert_eq!(
            err,
            Some((io::ErrorKind::Other, "a block's task failed".to_string()))
        );
    }

    /// A reader on a pool worker with nothing to run (its tasks are elsewhere) waits for a token
    /// and takes it when one comes back: the 1 ms wait of [`take_token`]. The token is sent only
    /// once the reader has said it waits, so the test does not depend on timing.
    #[test]
    fn a_reader_on_an_idle_pool_worker_waits_for_a_token() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let (give_back, tokens) = mpsc::channel::<()>();
        let before = *lock(&IDLE_WAITS.0);
        std::thread::scope(|s| {
            s.spawn(|| {
                let mut waits = lock(&IDLE_WAITS.0);
                while *waits == before {
                    waits = IDLE_WAITS.1.wait(waits).unwrap();
                }
                drop(waits);
                give_back.send(()).unwrap();
            });
            pool.install(move || take_token(&tokens, Wait::HelpPool));
        });
        assert!(*lock(&IDLE_WAITS.0) > before);
    }

    /// A valid block that finishes after another block failed is still checked but not built.
    #[test]
    fn no_tree_is_built_after_a_failure() {
        let shared = Shared::default();
        let cancel = CancelFlag::default();
        build_block(b"x\xFF", 10, 1, &cancel, &shared);
        build_block(b"valid", 0, 0, &cancel, &shared);
        assert_eq!(*lock(&shared.bad_utf8), Some(11));
        assert!(lock(&shared.trees).is_empty());
    }
}
