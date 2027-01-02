//! `kod_bigfile`: big-file viewer core (`pread` block cache, parallel line index). ED-S4-09.
//!
//! Design: plan/04-editor-core-deep.md §2.10 and §5.2. Read-only. No mmap, no GPUI.
//!
//! - Every read is positional (`pread` on Unix, `ReadFile` with an offset on Windows), so a
//!   file that another process truncates just returns fewer bytes: no SIGBUS, and on Windows
//!   nothing blocks the writer's `SetEndOfFile` (there is no mapping).
//! - Display reads go through an LRU of 64 KB blocks, capped at 16 MB.
//! - The line index is sparse: a checkpoint at most every 1024 lines, built by N threads over
//!   4 MB chunks. Each worker opens its own handle, because Windows serialises reads on one
//!   synchronous handle.
//! - The first and last screens need no index: one 64 KB read from the start, a backward scan
//!   from the end.
//!
//! Spike scope: growth ("follow"), UTF-16 transcoding, regex search and `posix_fadvise` /
//! `F_RDAHEAD` hints are left for ED-M1-21 (see spikes/1p6q73/RAPOR.md).

use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;

/// Block size of the display cache and of the first-screen read.
pub const BLOCK: usize = 64 * 1024;
/// Display cache cap.
pub const CACHE_CAP_BYTES: usize = 16 << 20;
/// Chunk size of the parallel scans (index and search).
pub const SCAN_CHUNK: usize = 4 << 20;
/// At most this many lines between two index checkpoints.
pub const INDEX_STRIDE: u64 = 1024;
/// Lines longer than this are cut to this many bytes for display.
pub const MAX_LINE_BYTES: usize = 64 * 1024;
/// Largest single `read_cached` (longer requests are cut): bounds the allocation a caller's
/// `len` can cause.
pub const MAX_READ: usize = 16 << 20;
/// Longest search needle: each worker's buffer is `SCAN_CHUNK + needle.len() - 1`.
pub const MAX_NEEDLE: usize = 64 * 1024;
/// `last_lines` gives up after scanning this many bytes backwards.
const MAX_BACKWARD_SCAN: u64 = (MAX_READ - BLOCK) as u64;

// ---------------------------------------------------------------------------------------------
// ByteSource
// ---------------------------------------------------------------------------------------------

/// Who the file is. A change means the path now names another file (rotation by rename).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    /// Device (Unix) or 0 (Windows).
    pub dev: u64,
    /// Inode (Unix) or creation time in 100 ns units (Windows; std has no stable file id).
    pub ino: u64,
}

/// Random-access bytes. `PreadSource` is the default on every OS (§5.2).
pub trait ByteSource: Send + Sync {
    /// Current length, read from the file system each time (it can shrink under us).
    fn len(&self) -> io::Result<u64>;
    fn is_empty(&self) -> io::Result<bool> {
        Ok(self.len()? == 0)
    }
    /// Fills `buf` from `offset` as far as the file goes; returns the bytes read (short at EOF).
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize>;
    fn identity(&self) -> io::Result<FileIdentity>;
}

/// Positional reads on a plain file handle.
pub struct PreadSource {
    file: File,
}

impl PreadSource {
    pub fn open(path: &Path) -> io::Result<Self> {
        // Rust's default Windows share mode is READ | WRITE | DELETE, so the writer can still
        // truncate, rename or delete the file while we hold it.
        Ok(Self {
            file: File::open(path)?,
        })
    }

    /// Length and modification time: what the cache checks to notice a changed file.
    fn stamp(&self) -> io::Result<Stamp> {
        let m = self.file.metadata()?;
        Ok(Stamp {
            len: m.len(),
            modified: m.modified().ok(),
        })
    }

    fn read_once(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        #[cfg(unix)]
        {
            std::os::unix::fs::FileExt::read_at(&self.file, buf, offset)
        }
        #[cfg(windows)]
        {
            std::os::windows::fs::FileExt::seek_read(&self.file, buf, offset)
        }
    }
}

impl ByteSource for PreadSource {
    fn len(&self) -> io::Result<u64> {
        Ok(self.file.metadata()?.len())
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        let mut done = 0;
        while done < buf.len() {
            match self.read_once(offset + done as u64, &mut buf[done..]) {
                Ok(0) => break,
                Ok(n) => done += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(done)
    }

    fn identity(&self) -> io::Result<FileIdentity> {
        identity_of(&self.file.metadata()?)
    }
}

fn identity_of(m: &std::fs::Metadata) -> io::Result<FileIdentity> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(FileIdentity {
            dev: m.dev(),
            ino: m.ino(),
        })
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        Ok(FileIdentity {
            dev: 0,
            ino: m.creation_time(),
        })
    }
}

/// What the block cache was filled against. Same-size in-place rewrites within the file
/// system's mtime resolution are not detected (see RAPOR.md, known limits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<std::time::SystemTime>,
}

// ---------------------------------------------------------------------------------------------
// Block cache
// ---------------------------------------------------------------------------------------------

/// Holds full 64 KB blocks only: a short block (the file's last) is returned but never kept, so
/// growth shows on the next read. Every read first compares the file's `Stamp` with the one the
/// blocks were read under and drops them all if it changed.
struct BlockCache {
    blocks: HashMap<u64, (Arc<[u8]>, u64)>,
    tick: u64,
    cap: usize,
    stamp: Option<Stamp>,
}

impl BlockCache {
    fn new(cap_bytes: usize) -> Self {
        Self {
            blocks: HashMap::new(),
            tick: 0,
            cap: (cap_bytes / BLOCK).max(1),
            stamp: None,
        }
    }

    fn get(&mut self, src: &dyn ByteSource, index: u64) -> io::Result<Arc<[u8]>> {
        self.tick += 1;
        let tick = self.tick;
        if let Some((block, used)) = self.blocks.get_mut(&index) {
            *used = tick;
            return Ok(block.clone());
        }
        let mut buf = vec![0u8; BLOCK];
        let n = src.read_at(index * BLOCK as u64, &mut buf)?;
        buf.truncate(n);
        let block: Arc<[u8]> = buf.into();
        if n < BLOCK {
            return Ok(block); // the end of the file can still move: never cache it
        }
        if self.blocks.len() >= self.cap {
            // 256 entries at most: a linear scan for the oldest is cheaper than a linked list.
            if let Some(oldest) = self
                .blocks
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| *k)
            {
                self.blocks.remove(&oldest);
            }
        }
        self.blocks.insert(index, (block.clone(), tick));
        Ok(block)
    }

    /// Drops every block if the file changed since they were read.
    fn validate(&mut self, now: Stamp) {
        if self.stamp != Some(now) {
            self.blocks.clear();
            self.stamp = Some(now);
        }
    }

    fn bytes(&self) -> usize {
        self.blocks.values().map(|(b, _)| b.len()).sum()
    }
}

// ---------------------------------------------------------------------------------------------
// Line index
// ---------------------------------------------------------------------------------------------

/// Sparse line index: `(line, byte offset where that line starts)`, sorted, at most
/// `INDEX_STRIDE` lines apart.
#[derive(Clone, Debug)]
pub struct LineIndex {
    checkpoints: Vec<(u64, u64)>,
    newlines: u64,
    /// Bytes covered by the index.
    pub scanned_bytes: u64,
    last_byte: Option<u8>,
    /// The file got shorter while the index was built; the index stops where the data stopped.
    pub truncated_during_scan: bool,
}

impl LineIndex {
    /// Lines in the indexed range. A last line without `\n` counts; an empty file has 0 lines.
    pub fn lines(&self) -> u64 {
        match self.last_byte {
            None => 0,
            Some(b'\n') => self.newlines,
            Some(_) => self.newlines + 1,
        }
    }

    /// Heap bytes used by the checkpoints.
    pub fn heap_bytes(&self) -> usize {
        self.checkpoints.capacity() * std::mem::size_of::<(u64, u64)>()
    }

    fn checkpoint_for(&self, line: u64) -> (u64, u64) {
        let i = self.checkpoints.partition_point(|&(l, _)| l <= line);
        self.checkpoints[i.saturating_sub(1)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexState {
    NotStarted,
    Building { scanned: u64, total: u64 },
    Ready { lines: u64 },
    Cancelled,
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub struct NotIndexedYet;

#[derive(Debug, PartialEq, Eq)]
pub struct Cancelled;

#[derive(Default)]
struct ChunkScan {
    newlines: u64,
    /// `(newline number within the chunk + 1, offset after that newline)` every STRIDE newlines.
    marks: Vec<(u64, u64)>,
    len: usize,
    last_byte: Option<u8>,
}

/// Shared cancellation flag.
#[derive(Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Runs `per_chunk` on `threads` workers over `[0, total)` in `SCAN_CHUNK` pieces, each worker
/// with its own file handle and buffer. `extra` bytes past each chunk are read as well (search
/// overlap). Results come back in chunk order; a chunk that read short ends the list.
fn parallel_chunks<T: Send>(
    path: &Path,
    total: u64,
    threads: usize,
    extra: usize,
    cancel: &CancelFlag,
    progress: &AtomicU64,
    per_chunk: impl Fn(u64, &[u8], usize) -> T + Sync,
) -> io::Result<Result<Vec<(T, bool)>, Cancelled>> {
    let chunks = total.div_ceil(SCAN_CHUNK as u64) as usize;
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<(T, bool)>>> = Mutex::new((0..chunks).map(|_| None).collect());
    let first_err: Mutex<Option<io::Error>> = Mutex::new(None);
    thread::scope(|s| {
        for _ in 0..threads.max(1).min(chunks.max(1)) {
            s.spawn(|| {
                let src = match PreadSource::open(path) {
                    Ok(s) => s,
                    Err(e) => {
                        first_err.lock().unwrap().get_or_insert(e);
                        cancel.cancel();
                        return;
                    }
                };
                let mut buf = vec![0u8; SCAN_CHUNK + extra];
                loop {
                    if cancel.is_cancelled() {
                        return;
                    }
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= chunks {
                        return;
                    }
                    let start = i as u64 * SCAN_CHUNK as u64;
                    let want = (total - start).min(SCAN_CHUNK as u64) as usize;
                    let n = match src.read_at(start, &mut buf[..want + extra]) {
                        Ok(n) => n,
                        Err(e) => {
                            first_err.lock().unwrap().get_or_insert(e);
                            cancel.cancel();
                            return;
                        }
                    };
                    let body = n.min(want);
                    let short = body < want;
                    let out = per_chunk(start, &buf[..n], body);
                    progress.fetch_add(body as u64, Ordering::Relaxed);
                    results.lock().unwrap()[i] = Some((out, short));
                }
            });
        }
    });
    if let Some(e) = first_err.into_inner().unwrap() {
        return Err(e);
    }
    if cancel.is_cancelled() {
        return Ok(Err(Cancelled));
    }
    let mut out = Vec::with_capacity(chunks);
    for r in results.into_inner().unwrap() {
        let r = r.expect("every chunk ran");
        let short = r.1;
        out.push(r);
        if short {
            break;
        }
    }
    Ok(Ok(out))
}

fn scan_chunk(start: u64, data: &[u8], body: usize) -> ChunkScan {
    let data = &data[..body];
    let mut c = ChunkScan {
        len: body,
        last_byte: data.last().copied(),
        ..Default::default()
    };
    for pos in memchr::memchr_iter(b'\n', data) {
        if c.newlines.is_multiple_of(INDEX_STRIDE) {
            c.marks.push((c.newlines + 1, start + pos as u64 + 1));
        }
        c.newlines += 1;
    }
    c
}

/// Builds the index of `path` over `[0, total)`.
pub fn build_index(
    path: &Path,
    total: u64,
    threads: usize,
    cancel: &CancelFlag,
    progress: &AtomicU64,
) -> io::Result<Result<LineIndex, Cancelled>> {
    let chunks = match parallel_chunks(path, total, threads, 0, cancel, progress, scan_chunk)? {
        Ok(c) => c,
        Err(Cancelled) => return Ok(Err(Cancelled)),
    };
    let mut idx = LineIndex {
        checkpoints: vec![(0, 0)],
        newlines: 0,
        scanned_bytes: 0,
        last_byte: None,
        truncated_during_scan: false,
    };
    for (c, short) in chunks {
        for (local_line, off) in c.marks {
            idx.checkpoints.push((idx.newlines + local_line, off));
        }
        idx.newlines += c.newlines;
        idx.scanned_bytes += c.len as u64;
        if c.last_byte.is_some() {
            idx.last_byte = c.last_byte;
        }
        idx.truncated_during_scan |= short;
    }
    // A checkpoint for a line that starts exactly at the end is not a line.
    while idx.checkpoints.len() > 1 && idx.checkpoints.last().unwrap().1 >= idx.scanned_bytes {
        idx.checkpoints.pop();
    }
    idx.checkpoints.shrink_to_fit();
    Ok(Ok(idx))
}

// ---------------------------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct SearchResult {
    pub matches: u64,
    /// Byte offsets of the first matches, in file order (at most `SEARCH_KEEP`).
    pub first: Vec<u64>,
    pub scanned_bytes: u64,
    pub truncated_during_scan: bool,
}

pub const SEARCH_KEEP: usize = 1000;

/// Literal search over the whole file, in parallel chunks with `needle.len() - 1` bytes of
/// overlap so matches across a chunk edge are found once. A needle over `MAX_NEEDLE` bytes is
/// refused (`InvalidInput`), so a worker buffer is at most `SCAN_CHUNK + MAX_NEEDLE - 1`.
pub fn search(
    path: &Path,
    total: u64,
    needle: &[u8],
    threads: usize,
    cancel: &CancelFlag,
    progress: &AtomicU64,
) -> io::Result<Result<SearchResult, Cancelled>> {
    if needle.is_empty() {
        return Ok(Ok(SearchResult::default()));
    }
    if needle.len() > MAX_NEEDLE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "search text longer than MAX_NEEDLE",
        ));
    }
    let finder = memchr::memmem::Finder::new(needle);
    let per = |start: u64, data: &[u8], body: usize| {
        let mut n = 0u64;
        let mut first = Vec::new();
        for pos in finder.find_iter(data) {
            if pos >= body {
                break; // starts in the overlap: the next chunk counts it
            }
            n += 1;
            if first.len() < SEARCH_KEEP {
                first.push(start + pos as u64);
            }
        }
        (n, first, body)
    };
    let extra = needle.len() - 1;
    let chunks = match parallel_chunks(path, total, threads, extra, cancel, progress, per)? {
        Ok(c) => c,
        Err(Cancelled) => return Ok(Err(Cancelled)),
    };
    let mut r = SearchResult::default();
    for ((n, first, body), short) in chunks {
        r.matches += n;
        r.scanned_bytes += body as u64;
        r.truncated_during_scan |= short;
        let room = SEARCH_KEEP - r.first.len();
        r.first.extend(first.into_iter().take(room));
    }
    Ok(Ok(r))
}

// ---------------------------------------------------------------------------------------------
// BigFile
// ---------------------------------------------------------------------------------------------

/// What `refresh` found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Same,
    Grew {
        from: u64,
        to: u64,
    },
    /// Shorter than when opened: cache and index were dropped.
    Shrunk {
        from: u64,
        to: u64,
    },
    /// The path names a different file now: reopened, cache and index dropped.
    Replaced,
}

struct IndexSlot {
    state: IndexState,
    index: Option<Arc<LineIndex>>,
}

/// A read-only view of one big file.
pub struct BigFile {
    path: PathBuf,
    src: Arc<PreadSource>,
    cache: Mutex<BlockCache>,
    len_at_open: u64,
    identity: FileIdentity,
    slot: Arc<RwLock<IndexSlot>>,
}

/// A running background index build.
pub struct IndexHandle {
    pub cancel: CancelFlag,
    pub progress: Arc<AtomicU64>,
    join: Option<thread::JoinHandle<()>>,
}

impl IndexHandle {
    pub fn wait(mut self) {
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl BigFile {
    /// Opens without reading the file (the first read is `first_lines`).
    pub fn open(path: &Path) -> io::Result<Self> {
        let src = PreadSource::open(path)?;
        let len_at_open = src.len()?;
        let identity = src.identity()?;
        Ok(Self {
            path: path.to_path_buf(),
            src: Arc::new(src),
            cache: Mutex::new(BlockCache::new(CACHE_CAP_BYTES)),
            len_at_open,
            identity,
            slot: Arc::new(RwLock::new(IndexSlot {
                state: IndexState::NotStarted,
                index: None,
            })),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len_at_open(&self) -> u64 {
        self.len_at_open
    }

    /// Bytes held by the display cache now.
    pub fn cache_bytes(&self) -> usize {
        self.cache.lock().unwrap().bytes()
    }

    /// Reads `[offset, offset + len)` through the block cache; short at EOF. `len` is cut to
    /// `MAX_READ` and the allocation to what the file still holds.
    pub fn read_cached(&self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let now = self.src.stamp()?;
        let len = len
            .min(MAX_READ)
            .min(now.len.saturating_sub(offset) as usize);
        let mut out = Vec::with_capacity(len);
        let mut cache = self.cache.lock().unwrap();
        cache.validate(now);
        let mut pos = offset;
        while out.len() < len {
            let bi = pos / BLOCK as u64;
            let block = cache.get(self.src.as_ref(), bi)?;
            let at = (pos - bi * BLOCK as u64) as usize;
            if at >= block.len() {
                break;
            }
            let take = (block.len() - at).min(len - out.len());
            out.extend_from_slice(&block[at..at + take]);
            pos += take as u64;
            if block.len() < BLOCK {
                break;
            }
        }
        Ok(out)
    }

    /// The first `n` lines, from one 64 KB read. No index needed.
    pub fn first_lines(&self, n: usize) -> io::Result<Vec<String>> {
        let data = self.read_cached(0, BLOCK)?;
        Ok(split_lines(&data, n, data.len() < BLOCK))
    }

    /// The last `n` lines, by scanning backwards from the current end. No index needed.
    pub fn last_lines(&self, n: usize) -> io::Result<Vec<String>> {
        let end = self.src.len()?;
        if end == 0 || n == 0 {
            return Ok(Vec::new());
        }
        // Find the start of the n-th line from the end. A final '\n' ends the last line.
        let mut need = n;
        let mut pos = end;
        let mut skip_final = true;
        let mut start = 0;
        'outer: while pos > 0 && end - pos < MAX_BACKWARD_SCAN {
            let from = pos.saturating_sub(BLOCK as u64);
            let data = self.read_cached(from, (pos - from) as usize)?;
            let mut upto = data.len();
            if upto == 0 {
                break; // shrank under us
            }
            if skip_final {
                skip_final = false;
                if data[upto - 1] == b'\n' {
                    upto -= 1;
                }
            }
            for p in memchr::memrchr_iter(b'\n', &data[..upto]) {
                need -= 1;
                if need == 0 {
                    start = from + p as u64 + 1;
                    break 'outer;
                }
            }
            pos = from;
            start = from;
        }
        let data = self.read_cached(start, (end - start) as usize)?;
        Ok(split_lines(&data, n, true))
    }

    /// Starts the parallel index build in the background.
    pub fn start_index(&self, threads: usize) -> IndexHandle {
        let cancel = CancelFlag::default();
        let progress = Arc::new(AtomicU64::new(0));
        let total = self.src.len().unwrap_or(self.len_at_open);
        {
            let mut slot = self.slot.write().unwrap();
            slot.state = IndexState::Building { scanned: 0, total };
            slot.index = None;
        }
        let (path, slot, c, p) = (
            self.path.clone(),
            self.slot.clone(),
            cancel.clone(),
            progress.clone(),
        );
        let join = thread::spawn(move || {
            let r = build_index(&path, total, threads, &c, &p);
            let mut slot = slot.write().unwrap();
            match r {
                Ok(Ok(idx)) => {
                    slot.state = IndexState::Ready { lines: idx.lines() };
                    slot.index = Some(Arc::new(idx));
                }
                Ok(Err(Cancelled)) => slot.state = IndexState::Cancelled,
                Err(_) => slot.state = IndexState::Failed,
            }
        });
        IndexHandle {
            cancel,
            progress,
            join: Some(join),
        }
    }

    pub fn index_state(&self, handle: Option<&IndexHandle>) -> IndexState {
        let slot = self.slot.read().unwrap();
        match (slot.state, handle) {
            (IndexState::Building { total, .. }, Some(h)) => IndexState::Building {
                scanned: h.progress.load(Ordering::Relaxed),
                total,
            },
            (s, _) => s,
        }
    }

    pub fn index(&self) -> Option<Arc<LineIndex>> {
        self.slot.read().unwrap().index.clone()
    }

    /// Lines `rows` (0-based). Needs the index; walks at most `INDEX_STRIDE` lines from the
    /// nearest checkpoint through the block cache. Rows past the end are left out.
    pub fn lines(&self, rows: Range<u64>) -> io::Result<Result<Vec<String>, NotIndexedYet>> {
        let Some(idx) = self.index() else {
            return Ok(Err(NotIndexedYet));
        };
        let end = idx.scanned_bytes.min(self.src.len()?);
        let rows = rows.start..rows.end.min(idx.lines());
        if rows.is_empty() {
            return Ok(Ok(Vec::new()));
        }
        let (mut line, mut off) = idx.checkpoint_for(rows.start);
        while line < rows.start && off < end {
            off = self.skip_line(off, end)?;
            line += 1;
        }
        let mut out = Vec::with_capacity((rows.end - rows.start) as usize);
        while line < rows.end && off < end {
            let (text, next) = self.read_line(off, end)?;
            out.push(text);
            off = next;
            line += 1;
        }
        Ok(Ok(out))
    }

    /// Offset after the next '\n' at or after `off` (or `end`).
    fn skip_line(&self, mut off: u64, end: u64) -> io::Result<u64> {
        while off < end {
            let want = ((end - off) as usize).min(BLOCK);
            let data = self.read_cached(off, want)?;
            if data.is_empty() {
                return Ok(end);
            }
            if let Some(p) = memchr::memchr(b'\n', &data) {
                return Ok(off + p as u64 + 1);
            }
            off += data.len() as u64;
        }
        Ok(end)
    }

    fn read_line(&self, off: u64, end: u64) -> io::Result<(String, u64)> {
        let want = ((end - off) as usize).min(MAX_LINE_BYTES);
        let data = self.read_cached(off, want)?;
        match memchr::memchr(b'\n', &data) {
            Some(p) => Ok((line_text(&data[..p]), off + p as u64 + 1)),
            None if data.len() < want || off + data.len() as u64 >= end => {
                Ok((line_text(&data), end))
            }
            None => {
                // Longer than MAX_LINE_BYTES: show the first slice, skip the rest.
                let next = self.skip_line(off + data.len() as u64, end)?;
                Ok((line_text(&data), next))
            }
        }
    }

    /// Checks the file against what was opened. On shrink or replacement the cache and index
    /// are dropped (and the file reopened if replaced); the caller keeps its scroll line and
    /// rebuilds the index.
    pub fn refresh(&mut self) -> io::Result<Change> {
        let meta = std::fs::metadata(&self.path)?;
        let now_id = identity_of(&meta)?;
        let change = if now_id != self.identity {
            self.src = Arc::new(PreadSource::open(&self.path)?);
            self.identity = self.src.identity()?;
            Change::Replaced
        } else {
            let to = self.src.len()?;
            match to.cmp(&self.len_at_open) {
                std::cmp::Ordering::Equal => Change::Same,
                std::cmp::Ordering::Greater => Change::Grew {
                    from: self.len_at_open,
                    to,
                },
                std::cmp::Ordering::Less => Change::Shrunk {
                    from: self.len_at_open,
                    to,
                },
            }
        };
        if matches!(change, Change::Shrunk { .. } | Change::Replaced) {
            *self.cache.lock().unwrap() = BlockCache::new(CACHE_CAP_BYTES);
            *self.slot.write().unwrap() = IndexSlot {
                state: IndexState::NotStarted,
                index: None,
            };
            self.len_at_open = self.src.len()?;
        }
        Ok(change)
    }
}

fn line_text(bytes: &[u8]) -> String {
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_LINE_BYTES)]).into_owned()
}

/// Splits up to `n` lines. If `complete` is false the data was cut, so a last line without
/// '\n' is shown only if no full line came before it (a single very long line).
fn split_lines(data: &[u8], n: usize, complete: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0;
    for p in memchr::memchr_iter(b'\n', data) {
        if out.len() == n {
            return out;
        }
        out.push(line_text(&data[start..p]));
        start = p + 1;
    }
    if out.len() < n && start < data.len() && (complete || out.is_empty()) {
        out.push(line_text(&data[start..]));
    }
    out
}
