//! The server-side screen of one terminal (plan/05-deep §6.2): an `alacritty_terminal` grid fed
//! the same bytes as every viewer. It is used for two things only:
//!
//! - **snapshots** for a viewer that attaches late or fell behind ([`Snapshot`]);
//! - **answers to terminal queries** (cursor position `ESC[6n`, device attributes, colours).
//!   TUIs such as `claude` wait for them and print nothing until they come (S6 finding 1), so
//!   the hub answers even when nobody watches. Viewers' own emulators must not answer as well:
//!   the program would get two replies. Only the hub answers.

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, Osc52, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor, Rgb, StdSyncHandler};

use crate::Size;

/// What a fresh emulator needs to show what the terminal shows now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The output offset the snapshot covers: bytes from `at` on come after it.
    pub at: u64,
    pub size: Size,
    /// The visible rows as text, trailing blanks trimmed (for the CLI, the phone, tests).
    pub lines: Vec<String>,
    /// Cursor row and column, from 0.
    pub cursor: (u16, u16),
    /// The program uses the alternate screen (a TUI: `vim`, `less`, `claude`).
    pub alt_screen: bool,
    /// Bytes that, fed to a fresh emulator of `size`, draw the scrollback the screen keeps, then
    /// the visible rows with their colours and attributes, put the cursor back and set the
    /// modes the program set (cursor keys, bracketed paste, mouse reports, hidden cursor).
    pub ansi: Vec<u8>,
}

/// The grid's answers to terminal queries, collected while bytes are fed.
#[derive(Clone)]
struct Answers {
    out: Arc<Mutex<Vec<u8>>>,
    size: Arc<Mutex<Size>>,
}

impl EventListener for Answers {
    fn send_event(&self, ev: Event) {
        let reply = match ev {
            Event::PtyWrite(s) => s,
            // 256 = foreground, 257 = background (the app's dark theme); others: a neutral grey.
            Event::ColorRequest(i, f) => f(match i {
                256 => Rgb {
                    r: 0xdd,
                    g: 0xdd,
                    b: 0xdd,
                },
                257 => Rgb {
                    r: 0x1e,
                    g: 0x1e,
                    b: 0x1e,
                },
                _ => Rgb {
                    r: 0x80,
                    g: 0x80,
                    b: 0x80,
                },
            }),
            Event::TextAreaSizeRequest(f) => {
                let s = *self.size.lock().unwrap_or_else(|e| e.into_inner());
                f(WindowSize {
                    num_lines: s.rows,
                    num_cols: s.cols,
                    cell_width: 8,
                    cell_height: 16,
                })
            }
            _ => return,
        };
        self.out
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(reply.as_bytes());
    }
}

struct Dims(Size);

impl Dimensions for Dims {
    fn total_lines(&self) -> usize {
        self.0.rows as usize
    }
    fn screen_lines(&self) -> usize {
        self.0.rows as usize
    }
    fn columns(&self) -> usize {
        self.0.cols as usize
    }
}

/// The server-side grid of one terminal.
pub struct Screen {
    term: Term<Answers>,
    answers: Answers,
    parser: Processor<StdSyncHandler>,
}

impl Screen {
    /// A blank screen of `size` that keeps `history` lines of scrollback.
    pub fn new(size: Size, history: usize) -> Screen {
        let size = size.at_least_one();
        let cfg = Config {
            scrolling_history: history,
            // The clipboard is the app's: the hub's grid neither copies nor pastes.
            osc52: Osc52::Disabled,
            ..Config::default()
        };
        let answers = Answers {
            out: Arc::default(),
            size: Arc::new(Mutex::new(size)),
        };
        Screen {
            term: Term::new(cfg, &Dims(size), answers.clone()),
            answers,
            parser: Processor::new(),
        }
    }

    /// Feeds output; returns the bytes to write back to the program (query answers).
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.parser.advance(&mut self.term, bytes);
        std::mem::take(&mut *self.answers.out.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn resize(&mut self, size: Size) {
        let size = size.at_least_one();
        *self.answers.size.lock().unwrap_or_else(|e| e.into_inner()) = size;
        self.term.resize(Dims(size));
    }

    pub fn size(&self) -> Size {
        *self.answers.size.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What the screen shows now, as of output offset `at`.
    pub fn snapshot(&self, at: u64) -> Snapshot {
        let grid = self.term.grid();
        let mode = *self.term.mode();
        let rows = grid.screen_lines();
        let cols = grid.columns();
        let alt_screen = mode.contains(TermMode::ALT_SCREEN);

        let mut lines = Vec::with_capacity(rows);
        let mut ansi = String::new();
        // A fresh emulator starts in the main screen: scrolled-off lines first, so they land in
        // its scrollback, then the visible rows. The alternate screen keeps no scrollback.
        let history = grid.history_size();
        for back in (1..=history).rev() {
            row_ansi(&mut ansi, &grid[Line(-(back as i32))], cols);
            ansi.push_str("\r\n");
        }
        if alt_screen {
            ansi.push_str("\x1b[?1049h\x1b[H\x1b[2J");
        }
        for l in 0..rows {
            let row = &grid[Line(l as i32)];
            let mut text = String::with_capacity(cols);
            for c in 0..cols {
                let cell = &row[Column(c)];
                if !cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                    text.push(cell.c);
                }
            }
            lines.push(text.trim_end().to_string());
            row_ansi(&mut ansi, row, cols);
            if l + 1 < rows {
                ansi.push_str("\r\n");
            }
        }
        let p = grid.cursor.point;
        let cursor = (p.line.0.max(0) as u16, p.column.0 as u16);
        let _ = write!(ansi, "\x1b[0m\x1b[{};{}H", cursor.0 + 1, cursor.1 + 1);
        modes_ansi(&mut ansi, mode);
        Snapshot {
            at,
            size: Size {
                cols: cols as u16,
                rows: rows as u16,
            },
            lines,
            cursor,
            alt_screen,
            ansi: ansi.into_bytes(),
        }
    }
}

/// One row with its attributes, blanks at the end left out; ends with attributes reset.
fn row_ansi<R>(out: &mut String, row: &R, cols: usize)
where
    R: std::ops::Index<Column, Output = Cell>,
{
    let blank = |c: &Cell| {
        c.c == ' '
            && c.flags.is_empty()
            && c.bg == Color::Named(NamedColor::Background)
            && c.extra.is_none()
    };
    let end = (0..cols)
        .rev()
        .find(|&c| !blank(&row[Column(c)]))
        .map_or(0, |c| c + 1);
    let mut style: Option<(Color, Color, Flags)> = None;
    for c in 0..end {
        let cell = &row[Column(c)];
        if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
            continue;
        }
        let now = (cell.fg, cell.bg, cell.flags & STYLE);
        if style != Some(now) {
            sgr(out, now);
            style = Some(now);
        }
        out.push(if cell.flags.contains(Flags::HIDDEN) {
            ' '
        } else {
            cell.c
        });
        if let Some(zw) = cell.zerowidth() {
            out.extend(zw);
        }
    }
    if style.is_some() {
        out.push_str("\x1b[0m");
    }
}

const STYLE: Flags = Flags::BOLD
    .union(Flags::DIM)
    .union(Flags::ITALIC)
    .union(Flags::ALL_UNDERLINES)
    .union(Flags::INVERSE)
    .union(Flags::HIDDEN)
    .union(Flags::STRIKEOUT);

fn sgr(out: &mut String, (fg, bg, flags): (Color, Color, Flags)) {
    out.push_str("\x1b[0");
    for (flag, code) in [
        (Flags::BOLD, "1"),
        (Flags::DIM, "2"),
        (Flags::ITALIC, "3"),
        (Flags::INVERSE, "7"),
        (Flags::HIDDEN, "8"),
        (Flags::STRIKEOUT, "9"),
    ] {
        if flags.contains(flag) {
            out.push(';');
            out.push_str(code);
        }
    }
    if flags.intersects(Flags::ALL_UNDERLINES) {
        out.push_str(";4");
    }
    color(out, fg, 30, 90, 38);
    color(out, bg, 40, 100, 48);
    out.push('m');
}

/// `base`: the code of colour 0 (30 / 40); `bright`: of colour 8 (90 / 100); `ext`: 38 / 48 for
/// 256 colours and RGB. The default colours need no code: `ESC[0` came first.
fn color(out: &mut String, c: Color, base: u8, bright: u8, ext: u8) {
    match c {
        Color::Named(n) => {
            let i = n as usize;
            let dim = [
                NamedColor::DimBlack,
                NamedColor::DimRed,
                NamedColor::DimGreen,
                NamedColor::DimYellow,
                NamedColor::DimBlue,
                NamedColor::DimMagenta,
                NamedColor::DimCyan,
                NamedColor::DimWhite,
            ]
            .iter()
            .position(|d| *d == n);
            let _ = match (i, dim) {
                (0..=7, _) => write!(out, ";{}", base as usize + i),
                (8..=15, _) => write!(out, ";{}", bright as usize + i - 8),
                (_, Some(d)) => write!(out, ";{}", base as usize + d),
                // Foreground, Background, Cursor and the like: the emulator's own.
                _ => Ok(()),
            };
        }
        Color::Indexed(i) => {
            let _ = write!(out, ";{ext};5;{i}");
        }
        Color::Spec(Rgb { r, g, b }) => {
            let _ = write!(out, ";{ext};2;{r};{g};{b}");
        }
    }
}

/// The modes a program set that a fresh emulator would not have.
fn modes_ansi(out: &mut String, mode: TermMode) {
    for (m, on) in [
        (TermMode::APP_CURSOR, "\x1b[?1h"),
        (TermMode::APP_KEYPAD, "\x1b="),
        (TermMode::BRACKETED_PASTE, "\x1b[?2004h"),
        (TermMode::MOUSE_REPORT_CLICK, "\x1b[?1000h"),
        (TermMode::MOUSE_DRAG, "\x1b[?1002h"),
        (TermMode::MOUSE_MOTION, "\x1b[?1003h"),
        (TermMode::FOCUS_IN_OUT, "\x1b[?1004h"),
        (TermMode::SGR_MOUSE, "\x1b[?1006h"),
    ] {
        if mode.contains(m) {
            out.push_str(on);
        }
    }
    if !mode.contains(TermMode::SHOW_CURSOR) {
        out.push_str("\x1b[?25l");
    }
    if !mode.contains(TermMode::LINE_WRAP) {
        out.push_str("\x1b[?7l");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(cols: u16, rows: u16) -> Size {
        Size { cols, rows }
    }

    #[test]
    fn snapshot_has_text_and_cursor() {
        let mut s = Screen::new(size(20, 4), 100);
        s.feed(b"hello\r\nworld\x1b[1;1HX");
        let snap = s.snapshot(17);
        assert_eq!(snap.at, 17);
        assert_eq!(snap.lines, ["Xello", "world", "", ""]);
        assert_eq!(snap.cursor, (0, 1));
        assert!(!snap.alt_screen);
    }

    #[test]
    fn answers_cursor_position_and_size_queries() {
        let mut s = Screen::new(size(20, 4), 100);
        assert!(s.feed(b"ab").is_empty());
        assert_eq!(s.feed(b"\x1b[6n"), b"\x1b[1;3R");
        assert_eq!(s.feed(b"\x1b[18t"), b"\x1b[8;4;20t");
    }

    #[test]
    fn snapshot_ansi_redraws_the_same_screen_in_a_fresh_emulator() {
        let mut s = Screen::new(size(30, 3), 100);
        // Four lines on a three-row screen: the first scrolls into history.
        s.feed(b"zero\r\n\x1b[1;31mred\x1b[0m one\r\n\x1b[38;2;1;2;3mrgb\x1b[0m two\r\nthree");
        s.feed(b"\x1b[?2004h\x1b[?25l\x1b[2;5H");
        let snap = s.snapshot(0);

        let mut fresh = Screen::new(size(30, 3), 100);
        fresh.feed(&snap.ansi);
        let again = fresh.snapshot(0);
        assert_eq!(again.lines, snap.lines);
        assert_eq!(again.lines, ["red one", "rgb two", "three"]);
        assert_eq!(again.cursor, (1, 4));
        assert_eq!(*fresh.term.mode(), *s.term.mode());
        let cell = |sc: &Screen, l: i32, c: usize| sc.term.grid()[Line(l)][Column(c)].clone();
        assert_eq!(cell(&fresh, 0, 0).fg, Color::Named(NamedColor::Red));
        assert!(cell(&fresh, 0, 0).flags.contains(Flags::BOLD));
        assert_eq!(cell(&fresh, 1, 0).fg, Color::Spec(Rgb { r: 1, g: 2, b: 3 }));
        assert_eq!(fresh.term.grid().history_size(), 1);
        assert_eq!(cell(&fresh, -1, 0).c, 'z');
    }

    #[test]
    fn snapshot_of_an_alternate_screen_says_so_and_redraws_it() {
        let mut s = Screen::new(size(10, 2), 100);
        s.feed(b"shell\r\n\x1b[?1049h\x1b[Htui");
        let snap = s.snapshot(0);
        assert!(snap.alt_screen);
        assert_eq!(snap.lines, ["tui", ""]);
        let mut fresh = Screen::new(size(10, 2), 100);
        fresh.feed(&snap.ansi);
        assert!(fresh.term.mode().contains(TermMode::ALT_SCREEN));
        assert_eq!(fresh.snapshot(0).lines, ["tui", ""]);
    }

    #[test]
    fn resize_changes_the_snapshot_size() {
        let mut s = Screen::new(size(10, 2), 0);
        s.resize(size(40, 5));
        assert_eq!(s.size(), size(40, 5));
        let snap = s.snapshot(0);
        assert_eq!(snap.size, size(40, 5));
        assert_eq!(snap.lines.len(), 5);
    }
}
