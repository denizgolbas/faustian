//! The byte ring of one terminal: the last `cap` bytes of its output, addressed by `u64` offsets
//! counted from the terminal's first byte (plan/05-deep §6.2, "Scrollback").

use std::collections::VecDeque;

/// The last `cap` bytes a terminal printed.
#[derive(Debug)]
pub struct Ring {
    buf: VecDeque<u8>,
    cap: usize,
    /// Offset of `buf[0]`: how many bytes fell out of the ring so far.
    start: u64,
}

impl Ring {
    /// An empty ring that keeps at most `cap` bytes.
    pub fn new(cap: usize) -> Ring {
        Ring {
            buf: VecDeque::new(),
            cap,
            start: 0,
        }
    }

    /// Offset of the oldest byte still kept.
    pub fn start(&self) -> u64 {
        self.start
    }

    /// Offset just past the newest byte: the number of bytes printed so far.
    pub fn end(&self) -> u64 {
        self.start + self.buf.len() as u64
    }

    /// Adds `bytes` at the end, dropping the oldest bytes over the cap.
    pub fn push(&mut self, bytes: &[u8]) {
        if bytes.len() >= self.cap {
            self.start += (self.buf.len() + bytes.len() - self.cap) as u64;
            self.buf.clear();
            self.buf.extend(&bytes[bytes.len() - self.cap..]);
            return;
        }
        let over = (self.buf.len() + bytes.len()).saturating_sub(self.cap);
        self.buf.drain(..over);
        self.start += over as u64;
        self.buf.extend(bytes);
    }

    /// The bytes from offset `from` to the end; `None` when some of them fell out of the ring
    /// already (or `from` lies past the end).
    pub fn since(&self, from: u64) -> Option<Vec<u8>> {
        if from < self.start || from > self.end() {
            return None;
        }
        let skip = (from - self.start) as usize;
        Some(self.buf.range(skip..).copied().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_offsets_while_old_bytes_fall_out() {
        let mut r = Ring::new(4);
        r.push(b"ab");
        assert_eq!((r.start(), r.end()), (0, 2));
        assert_eq!(r.since(0).unwrap(), b"ab");
        r.push(b"cde");
        assert_eq!((r.start(), r.end()), (1, 5));
        assert_eq!(r.since(1).unwrap(), b"bcde");
        assert_eq!(r.since(3).unwrap(), b"de");
        assert_eq!(r.since(5).unwrap(), b"");
        assert!(r.since(0).is_none(), "byte 0 fell out");
        assert!(r.since(6).is_none(), "past the end");
    }

    #[test]
    fn a_push_larger_than_the_ring_keeps_its_tail() {
        let mut r = Ring::new(3);
        r.push(b"x");
        r.push(b"123456");
        assert_eq!((r.start(), r.end()), (4, 7));
        assert_eq!(r.since(4).unwrap(), b"456");
    }
}
