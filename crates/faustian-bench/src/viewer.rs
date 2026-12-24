//! A read-only large-file viewer core for `open-1gb` (B9–B11): positioned reads (`pread`) only,
//! no mmap and no whole-file buffer (04-deep §5.2). The first screen and the last screen need no
//! index; the line index is sparse (one offset per `every` lines) and built in the background.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

const BLOCK: usize = 1 << 20;

pub struct Viewer {
    file: File,
    pub len: u64,
}

/// A sparse line index: `offsets[i]` is where line `i * every` starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    pub every: u64,
    pub lines: u64,
    pub offsets: Vec<u64>,
}

impl LineIndex {
    pub fn bytes(&self) -> usize {
        self.offsets.len() * std::mem::size_of::<u64>()
    }
}

fn read_at(f: &File, buf: &mut [u8], at: u64) -> io::Result<usize> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_at(f, buf, at)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::FileExt::seek_read(f, buf, at)
    }
}

impl Viewer {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Viewer { file, len })
    }

    fn read(&self, at: u64, n: usize) -> io::Result<Vec<u8>> {
        let mut buf = vec![0; n.min((self.len.saturating_sub(at)) as usize)];
        let mut got = 0;
        while got < buf.len() {
            let r = read_at(&self.file, &mut buf[got..], at + got as u64)?;
            if r == 0 {
                break;
            }
            got += r;
        }
        buf.truncate(got);
        Ok(buf)
    }

    /// The first `n` lines, from one small read.
    pub fn first_screen(&self, n: usize) -> io::Result<Vec<String>> {
        let buf = self.read(0, 64 * 1024)?;
        Ok(buf
            .split(|&b| b == b'\n')
            .take(n)
            .map(|l| String::from_utf8_lossy(l).into_owned())
            .collect())
    }

    /// The last `n` lines, reading backwards from the end in 64 KB steps.
    pub fn last_screen(&self, n: usize) -> io::Result<Vec<String>> {
        let step = 64 * 1024u64;
        let mut start = self.len;
        let mut tail: Vec<u8> = Vec::new();
        loop {
            let from = start.saturating_sub(step);
            let mut chunk = self.read(from, (start - from) as usize)?;
            chunk.extend_from_slice(&tail);
            tail = chunk;
            start = from;
            let body = tail.strip_suffix(b"\n").unwrap_or(&tail);
            if memchr::memchr_iter(b'\n', body).count() >= n || start == 0 {
                let mut lines: Vec<String> = body
                    .rsplit(|&b| b == b'\n')
                    .take(n)
                    .map(|l| String::from_utf8_lossy(l).into_owned())
                    .collect();
                lines.reverse();
                return Ok(lines);
            }
        }
    }

    /// Counts every line and keeps one offset per `every` lines.
    pub fn index(&self, every: u64) -> io::Result<LineIndex> {
        let mut idx = LineIndex {
            every,
            lines: 0,
            offsets: vec![0],
        };
        let mut buf = vec![0u8; BLOCK];
        let mut at = 0u64;
        while at < self.len {
            let n = read_at(&self.file, &mut buf, at)?;
            if n == 0 {
                break;
            }
            for i in memchr::memchr_iter(b'\n', &buf[..n]) {
                idx.lines += 1;
                if idx.lines.is_multiple_of(every) {
                    idx.offsets.push(at + i as u64 + 1);
                }
            }
            at += n as u64;
        }
        if self.len > 0 && idx.offsets.last() != Some(&self.len) && !self.ends_with_newline()? {
            idx.lines += 1;
        }
        Ok(idx)
    }

    fn ends_with_newline(&self) -> io::Result<bool> {
        Ok(self.read(self.len - 1, 1)?.first() == Some(&b'\n'))
    }

    /// Byte offset of the first match of `needle` in the whole file.
    pub fn search(&self, needle: &[u8]) -> io::Result<Option<u64>> {
        let finder = memchr::memmem::Finder::new(needle);
        let overlap = needle.len().saturating_sub(1);
        let mut buf = vec![0u8; BLOCK + overlap];
        let mut at = 0u64;
        while at < self.len {
            let n = read_at(&self.file, &mut buf, at)?;
            if n == 0 {
                break;
            }
            if let Some(i) = finder.find(&buf[..n]) {
                return Ok(Some(at + i as u64));
            }
            if (n as u64) + at >= self.len {
                break;
            }
            at += (n - overlap.min(n)) as u64;
        }
        Ok(None)
    }
}

/// The log line `i` of the generated test file (about 110 bytes).
pub fn log_line(i: u64) -> String {
    format!(
        "2026-12-24T12:{:02}:{:02}.{:03}Z level=info id={i:08} worker={} msg=\"request handled in {} ms\" path=/api/v1/items/{}\n",
        (i / 60_000) % 60,
        (i / 1000) % 60,
        i % 1000,
        i % 8,
        i % 97,
        i % 100_003
    )
}

/// The marker the search scenario looks for; written once, near the end of the file.
pub const NEEDLE: &str = "NEEDLE-S12-END";

/// Writes a log of at least `size` bytes to `path` unless one of that size is already there.
pub fn ensure_log(path: &Path, size: u64) -> io::Result<u64> {
    if let Ok(m) = std::fs::metadata(path)
        && m.len() >= size
    {
        return Ok(m.len());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("part");
    let mut w = io::BufWriter::with_capacity(8 << 20, File::create(&tmp)?);
    let (mut written, mut i) = (0u64, 0u64);
    let mut marked = false;
    while written < size {
        let line = if !marked && written > size - size / 1000 {
            marked = true;
            format!("2026-12-24T23:59:59.999Z level=warn id={i:08} msg=\"{NEEDLE}\"\n")
        } else {
            log_line(i)
        };
        w.write_all(line.as_bytes())?;
        written += line.len() as u64;
        i += 1;
    }
    w.flush()?;
    drop(w);
    std::fs::rename(&tmp, path)?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpfile(name: &str, body: &[u8]) -> std::path::PathBuf {
        let p =
            std::env::temp_dir().join(format!("faustian-bench-test-{}-{name}", std::process::id()));
        std::fs::write(&p, body).unwrap();
        p
    }

    #[test]
    fn screens_index_and_search() {
        let mut body = String::new();
        for i in 0..5000 {
            body.push_str(&log_line(i));
        }
        body.push_str("last line without newline");
        let p = tmpfile("v", body.as_bytes());
        let v = Viewer::open(&p).unwrap();
        let first = v.first_screen(3).unwrap();
        assert!(first[0].contains("id=00000000") && first[2].contains("id=00000002"));
        let last = v.last_screen(2).unwrap();
        assert_eq!(last.len(), 2);
        assert!(last[0].contains("id=00004999"));
        assert_eq!(last[1], "last line without newline");
        let idx = v.index(1000).unwrap();
        assert_eq!(idx.lines, 5001);
        assert_eq!(idx.offsets.len(), 6);
        assert!(body[idx.offsets[1] as usize..].starts_with(&log_line(1000)));
        let at = v.search(b"id=00004321").unwrap().unwrap();
        assert!(body[at as usize..].starts_with("id=00004321"));
        assert_eq!(v.search(b"absent-needle").unwrap(), None);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn search_across_block_edges() {
        let mut body = vec![b'x'; BLOCK - 3];
        body.extend_from_slice(b"NEEDLE");
        let p = tmpfile("edge", &body);
        assert_eq!(
            Viewer::open(&p).unwrap().search(b"NEEDLE").unwrap(),
            Some((BLOCK - 3) as u64)
        );
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn generated_log_has_the_marker() {
        let p = std::env::temp_dir().join(format!(
            "faustian-bench-test-{}-gen.log",
            std::process::id()
        ));
        let n = ensure_log(&p, 2_000_000).unwrap();
        assert!(n >= 2_000_000);
        let v = Viewer::open(&p).unwrap();
        assert!(v.search(NEEDLE.as_bytes()).unwrap().unwrap() > 1_900_000);
        std::fs::remove_file(p).unwrap();
    }
}
