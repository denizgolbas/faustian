//! What a scenario drives. The product app implements [`Target`] on its GPUI window, with
//! input times from the OS event (`NSEvent.timestamp`, `GetMessageTime`, Wayland event time) and
//! present times from the compositor (`CAMetalDrawable` presented handler, DXGI frame statistics,
//! `wp_presentation`), plan/09 §4.
//!
//! Until there is a window, [`Headless`] stands in: the same buffer and visible-line layout work
//! with no GPU, and the monotonic clock in place of OS timestamps. Its numbers are the CPU floor
//! of the harness itself, not B4/B7 measurements; result files say `target: v3-headless`.

use std::time::Instant;

/// One input event and when its frame was ready, in nanoseconds on one clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub input_ns: u64,
    pub present_ns: u64,
}

impl Stamp {
    pub fn ms(&self) -> f64 {
        self.present_ns.saturating_sub(self.input_ns) as f64 / 1e6
    }
}

pub trait Target {
    /// `v3-headless`, `v3`.
    fn name(&self) -> &'static str;
    /// Shows `lines` with the cursor on line `cursor`; returns when the first frame is ready.
    fn open_text(&mut self, lines: Vec<String>, cursor: usize);
    /// Types one character at the cursor and draws.
    fn key(&mut self, ch: char) -> Stamp;
    /// Scrolls by `lines` and draws one frame; returns the frame's CPU time in ns.
    fn scroll_frame(&mut self, lines: i64) -> u64;
}

/// Visible rows of the stand-in window.
pub const ROWS: usize = 60;

pub struct Headless {
    clock: Instant,
    lines: Vec<String>,
    top: usize,
    cursor: (usize, usize),
    /// Laid-out rows of the last frame (kept so the layout work is not optimised away).
    pub frame: Vec<(usize, u32)>,
}

impl Default for Headless {
    fn default() -> Self {
        Headless {
            clock: Instant::now(),
            lines: Vec::new(),
            top: 0,
            cursor: (0, 0),
            frame: Vec::with_capacity(ROWS),
        }
    }
}

impl Headless {
    fn now(&self) -> u64 {
        self.clock.elapsed().as_nanos() as u64
    }

    /// Lays out the visible rows: per-character advance widths, as a text shaper's cache lookup would.
    fn layout(&mut self) {
        self.frame.clear();
        let end = (self.top + ROWS).min(self.lines.len());
        for (i, line) in self.lines[self.top..end].iter().enumerate() {
            let width: u32 = line
                .chars()
                .map(|c| match c {
                    '\t' => 32,
                    c if c.is_ascii() => 8,
                    _ => 16,
                })
                .sum();
            self.frame.push((self.top + i, width));
        }
    }
}

impl Target for Headless {
    fn name(&self) -> &'static str {
        "v3-headless"
    }

    fn open_text(&mut self, lines: Vec<String>, cursor: usize) {
        self.lines = lines;
        let cursor = cursor.min(self.lines.len().saturating_sub(1));
        self.cursor = (cursor, 0);
        self.top = cursor.saturating_sub(ROWS / 2);
        self.layout();
    }

    fn key(&mut self, ch: char) -> Stamp {
        let input_ns = self.now();
        let (row, col) = self.cursor;
        if let Some(line) = self.lines.get_mut(row) {
            let at = line
                .char_indices()
                .nth(col)
                .map(|(i, _)| i)
                .unwrap_or(line.len());
            line.insert(at, ch);
            self.cursor.1 += 1;
        }
        self.layout();
        Stamp {
            input_ns,
            present_ns: self.now(),
        }
    }

    fn scroll_frame(&mut self, lines: i64) -> u64 {
        let t = self.now();
        let max_top = self.lines.len().saturating_sub(ROWS) as i64;
        self.top = (self.top as i64 + lines).clamp(0, max_top) as usize;
        self.layout();
        self.now() - t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_types_and_scrolls() {
        let mut t = Headless::default();
        t.open_text((0..1000).map(|i| format!("line {i}")).collect(), 500);
        assert_eq!(t.frame.len(), ROWS);
        let s = t.key('x');
        assert!(s.present_ns >= s.input_ns);
        assert_eq!(t.lines[500], "xline 500");
        t.scroll_frame(10_000);
        assert_eq!(t.frame.last().unwrap().0, 999);
        t.scroll_frame(-10_000);
        assert_eq!(t.frame[0].0, 0);
    }
}
