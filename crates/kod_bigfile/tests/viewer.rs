//! ED-S4-09: the viewer core against a naive `split('\n')`, plus truncation while viewing.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicU64;

use kod_bigfile::{
    BigFile, CancelFlag, Change, IndexState, MAX_LINE_BYTES, NotIndexedYet, SCAN_CHUNK, search,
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

fn write(path: &Path, data: &[u8]) {
    File::create(path).unwrap().write_all(data).unwrap();
}

fn naive_lines(data: &[u8]) -> Vec<String> {
    if data.is_empty() {
        return Vec::new();
    }
    let body = data.strip_suffix(b"\n").unwrap_or(data);
    body.split(|&b| b == b'\n')
        .map(|l| {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            String::from_utf8_lossy(&l[..l.len().min(MAX_LINE_BYTES)]).into_owned()
        })
        .collect()
}

fn indexed(path: &Path) -> BigFile {
    let f = BigFile::open(path).unwrap();
    f.start_index(4).wait();
    f
}

/// ~10 MB over 3 chunks: random short lines, a few empty ones, one line longer than 64 KB, and
/// newlines placed right at the chunk edges.
fn fixture(seed: u64) -> Vec<u8> {
    let mut r = Rng(seed);
    let mut data = Vec::new();
    while data.len() < 2 * SCAN_CHUNK + SCAN_CHUNK / 2 {
        if data.len() + 1 == SCAN_CHUNK || data.len() == 2 * SCAN_CHUNK {
            data.push(b'\n');
            continue;
        }
        let n = (r.next() % 120) as usize;
        data.extend((0..n).map(|i| b'a' + ((i as u64 + r.next()) % 26) as u8));
        if r.next().is_multiple_of(50) {
            data.extend_from_slice("é\r".as_bytes());
        }
        data.push(b'\n');
    }
    data.extend(std::iter::repeat_n(b'x', MAX_LINE_BYTES * 2 + 17));
    data.push(b'\n');
    data.extend_from_slice(b"tail without newline");
    data
}

#[test]
fn small_files_match_naive() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.txt");
    for case in [
        &b""[..],
        b"\n",
        b"\n\n",
        b"one",
        b"one\n",
        b"one\ntwo",
        b"one\r\ntwo\r\n",
        b"\nlead",
    ] {
        write(&p, case);
        let f = indexed(&p);
        let want = naive_lines(case);
        let idx = f.index().unwrap();
        assert_eq!(idx.lines(), want.len() as u64, "{case:?}");
        assert_eq!(f.lines(0..100).unwrap().unwrap(), want, "{case:?}");
        assert_eq!(f.first_lines(100).unwrap(), want, "{case:?}");
        assert_eq!(f.last_lines(100).unwrap(), want, "{case:?}");
        let tail = want.len().saturating_sub(1);
        assert_eq!(f.last_lines(1).unwrap(), want[tail..].to_vec(), "{case:?}");
    }
}

#[test]
fn multi_chunk_file_matches_naive() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.txt");
    let data = fixture(7);
    write(&p, &data);
    let want = naive_lines(&data);
    let f = BigFile::open(&p).unwrap();
    assert_eq!(f.lines(0..1).unwrap(), Err(NotIndexedYet));
    assert_eq!(f.first_lines(60).unwrap(), want[..60].to_vec());
    assert_eq!(f.last_lines(60).unwrap(), want[want.len() - 60..].to_vec());

    f.start_index(3).wait();
    let n = want.len() as u64;
    assert_eq!(f.index_state(None), IndexState::Ready { lines: n });
    let mut r = Rng(99);
    for _ in 0..300 {
        let a = r.next() % n;
        let b = (a + r.next() % 70).min(n);
        let got = f.lines(a..b).unwrap().unwrap();
        assert_eq!(got, want[a as usize..b as usize].to_vec(), "rows {a}..{b}");
    }
    // Past the end: clipped, not an error.
    assert_eq!(f.lines(n - 2..n + 50).unwrap().unwrap().len(), 2);
    assert!(f.index().unwrap().heap_bytes() < 64 * 1024);
}

#[test]
fn search_counts_across_chunk_edges() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.txt");
    let mut data = fixture(3);
    let needle = b"NEEDLE-42";
    for at in [
        0,
        SCAN_CHUNK - 4,
        SCAN_CHUNK * 2 - 1,
        data.len() - needle.len(),
    ] {
        data[at..at + needle.len()].copy_from_slice(needle);
    }
    write(&p, &data);
    let want: Vec<u64> = memchr::memmem::find_iter(&data, needle)
        .map(|p| p as u64)
        .collect();
    let r = search(
        &p,
        data.len() as u64,
        needle,
        4,
        &CancelFlag::default(),
        &AtomicU64::new(0),
    )
    .unwrap()
    .unwrap();
    assert_eq!(r.matches, want.len() as u64);
    assert_eq!(r.first, want);
    assert_eq!(r.scanned_bytes, data.len() as u64);
}

#[test]
fn cancel_stops_the_index() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.txt");
    write(&p, &fixture(5));
    let f = BigFile::open(&p).unwrap();
    let h = f.start_index(1);
    h.cancel.cancel();
    h.wait();
    // Either it finished before the flag was seen or it stopped; never a half index.
    match f.index_state(None) {
        IndexState::Cancelled => assert!(f.index().is_none()),
        IndexState::Ready { .. } => assert!(f.index().is_some()),
        s => panic!("{s:?}"),
    }
}

#[test]
fn truncation_while_viewing_does_not_crash() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.txt");
    let data = fixture(11);
    write(&p, &data);
    let mut f = indexed(&p);
    let n = f.index().unwrap().lines();
    // Warm the cache near the end, then cut the file to a third under the viewer.
    f.lines(n - 100..n).unwrap().unwrap();
    let cut = data.len() as u64 / 3;
    OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(cut)
        .unwrap();

    // Reads past the new end give fewer lines, never a panic or an error.
    let tail = f.lines(n - 100..n).unwrap().unwrap();
    assert!(tail.len() <= 100);
    let last = f.last_lines(5).unwrap();
    assert!(last.len() <= 5);
    let r = search(
        &p,
        data.len() as u64,
        b"zz",
        2,
        &CancelFlag::default(),
        &AtomicU64::new(0),
    )
    .unwrap()
    .unwrap();
    assert!(r.truncated_during_scan && r.scanned_bytes == cut);

    // The viewer notices, drops cache and index, and reindexes the shorter file.
    assert_eq!(
        f.refresh().unwrap(),
        Change::Shrunk {
            from: data.len() as u64,
            to: cut
        }
    );
    assert_eq!(f.lines(0..1).unwrap(), Err(NotIndexedYet));
    f.start_index(4).wait();
    let want = naive_lines(&data[..cut as usize]);
    assert_eq!(f.index().unwrap().lines(), want.len() as u64);
    let m = want.len() as u64;
    assert_eq!(
        f.lines(m - 3..m).unwrap().unwrap(),
        want[want.len() - 3..].to_vec()
    );
}

#[test]
fn truncation_during_index_build_does_not_crash() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.txt");
    let data = fixture(13);
    for round in 0..20u64 {
        write(&p, &data);
        let f = BigFile::open(&p).unwrap();
        let h = f.start_index(2);
        let cut = data.len() as u64 * (round + 1) / 23;
        OpenOptions::new()
            .write(true)
            .open(&p)
            .unwrap()
            .set_len(cut)
            .unwrap();
        h.wait();
        // Whatever the race gave, every query answers.
        if let Some(idx) = f.index() {
            assert!(idx.scanned_bytes <= data.len() as u64);
            let n = idx.lines();
            let _ = f.lines(n.saturating_sub(10)..n + 10).unwrap().unwrap();
        }
        let _ = f.last_lines(10).unwrap();
        let _ = f.first_lines(10).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn replaced_file_is_reopened() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.log");
    write(&p, b"old 1\nold 2\n");
    let mut f = indexed(&p);
    // Log rotation by rename: the path now names a new file.
    std::fs::rename(&p, dir.path().join("f.log.1")).unwrap();
    write(&p, b"new 1\n");
    assert_eq!(f.refresh().unwrap(), Change::Replaced);
    assert_eq!(f.first_lines(10).unwrap(), vec!["new 1".to_string()]);
}

// --- the file changes under the viewer without refresh() (review of PR #137) ----------------

fn append(path: &Path, data: &[u8]) {
    OpenOptions::new()
        .append(true)
        .open(path)
        .unwrap()
        .write_all(data)
        .unwrap();
}

#[test]
fn growth_after_reading_the_tail_is_seen_without_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.log");
    // Smaller than one block, so the tail block is short when first read.
    write(&p, b"one\ntwo\n");
    let f = BigFile::open(&p).unwrap();
    assert_eq!(f.last_lines(2).unwrap(), vec!["one", "two"]);
    append(&p, b"three\nfour\n");
    assert_eq!(f.last_lines(2).unwrap(), vec!["three", "four"]);
    assert_eq!(
        f.first_lines(10).unwrap(),
        vec!["one", "two", "three", "four"]
    );

    // Same at a block edge: a full block followed by a short one that grows.
    let mut big = vec![b'a'; kod_bigfile::BLOCK - 1];
    big.push(b'\n');
    big.extend_from_slice(b"x\n");
    write(&p, &big);
    let f = BigFile::open(&p).unwrap();
    assert_eq!(f.last_lines(1).unwrap(), vec!["x"]);
    append(&p, b"y\n");
    assert_eq!(f.last_lines(1).unwrap(), vec!["y"]);
}

#[test]
fn rewrite_after_reading_the_middle_is_seen_without_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.log");
    let line = |tag: &str, i: usize| format!("{tag} {i:08}\n");
    let old: String = (0..300_000).map(|i| line("old", i)).collect();
    write(&p, old.as_bytes());
    let f = BigFile::open(&p).unwrap();
    let mid = old.len() as u64 / 2;
    let before = f.read_cached(mid, 4096).unwrap();
    assert_eq!(
        &before[..],
        &old.as_bytes()[mid as usize..mid as usize + 4096]
    );

    // Log rewritten in place: cut to a third, then new text past the old middle.
    let cut = old.len() / 3;
    OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(cut as u64)
        .unwrap();
    let new: String = (0..200_000).map(|i| line("new", i)).collect();
    append(&p, new.as_bytes());
    let now = std::fs::read(&p).unwrap();
    let after = f.read_cached(mid, 4096).unwrap();
    assert_eq!(&after[..], &now[mid as usize..mid as usize + 4096]);

    // And cut below the middle: nothing old comes back.
    OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(cut as u64)
        .unwrap();
    assert!(f.read_cached(mid, 4096).unwrap().is_empty());
}

#[test]
fn cache_never_exceeds_its_bound() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.bin");
    let blocks = kod_bigfile::CACHE_CAP_BYTES / kod_bigfile::BLOCK + 100;
    write(&p, &vec![b'z'; blocks * kod_bigfile::BLOCK]);
    let f = BigFile::open(&p).unwrap();
    for i in 0..blocks as u64 {
        // Odd sizes and offsets that straddle two blocks.
        f.read_cached(i * kod_bigfile::BLOCK as u64 + 100, kod_bigfile::BLOCK)
            .unwrap();
        assert!(
            f.cache_bytes() <= kod_bigfile::CACHE_CAP_BYTES,
            "after block {i}"
        );
    }
    assert!(f.cache_bytes() >= kod_bigfile::CACHE_CAP_BYTES - kod_bigfile::BLOCK);
}

#[test]
fn allocation_sizes_are_capped() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("f.txt");
    write(&p, b"short file\n");
    let f = BigFile::open(&p).unwrap();
    // A huge len allocates only what the file holds.
    let got = f.read_cached(0, usize::MAX).unwrap();
    assert_eq!(got, b"short file\n");
    assert!(got.capacity() <= 11);
    assert!(f.read_cached(1 << 40, usize::MAX).unwrap().is_empty());
    // A needle over MAX_NEEDLE is refused, not allocated per worker.
    let long = vec![b'a'; kod_bigfile::MAX_NEEDLE + 1];
    let r = search(&p, 11, &long, 4, &CancelFlag::default(), &AtomicU64::new(0));
    assert_eq!(r.unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
}
