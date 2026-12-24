//! S6 / HUB-03 spike: shared bits of the `faustian-term` sidecar and its test owner.
//!
//! Wire: one JSON object per line in both directions. PTY bytes are base64.
//! Requests: open, attach, write, resize, list, close, shutdown.
//! Events: opened, snapshot, out, exit, list, ok, error.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::Arc;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Processor, Rgb, StdSyncHandler};
use base64::Engine;
use interprocess::local_socket::{Name, Stream, prelude::*};
use serde::{Deserialize, Serialize};

pub fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn unb64(s: &str) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(s)
        .unwrap_or_default()
}

/// Socket name: a file path on Unix, a named pipe name on Windows.
pub fn sock_name(s: &str) -> io::Result<Name<'static>> {
    #[cfg(unix)]
    {
        s.to_string()
            .to_fs_name::<interprocess::local_socket::GenericFilePath>()
    }
    #[cfg(windows)]
    {
        s.to_string()
            .to_ns_name::<interprocess::local_socket::GenericNamespaced>()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Req {
    Open {
        cmd: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        env: Vec<(String, String)>,
        #[serde(default)]
        cwd: Option<String>,
        cols: u16,
        rows: u16,
    },
    Attach {
        term: String,
    },
    Write {
        term: String,
        data: String,
    },
    Resize {
        term: String,
        cols: u16,
        rows: u16,
    },
    List,
    Close {
        term: String,
    },
    Shutdown,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TermInfo {
    pub term: String,
    pub at: u64,
    pub exit: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Ev {
    Opened {
        term: String,
        pid: Option<u32>,
    },
    Snapshot {
        term: String,
        /// Byte offset of the PTY output already reflected in `rows`.
        at: u64,
        rows: Vec<String>,
        cursor: (usize, usize),
        exit: Option<u32>,
    },
    Out {
        term: String,
        at: u64,
        data: String,
    },
    Exit {
        term: String,
        code: u32,
    },
    List {
        terms: Vec<TermInfo>,
    },
    Ok,
    Error {
        msg: String,
    },
}

struct Size {
    cols: usize,
    rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Collects the grid's answers to terminal queries (cursor position, device
/// attributes, colors). Programs like TUIs block until they get them, so the
/// sidecar must answer when no viewer is attached.
#[derive(Clone, Default)]
pub struct Answers(Arc<std::sync::Mutex<Vec<u8>>>);

impl EventListener for Answers {
    fn send_event(&self, ev: Event) {
        let reply = match ev {
            Event::PtyWrite(s) => s,
            Event::ColorRequest(i, f) => f(match i {
                // 256 = foreground, 257 = background; others: a neutral grey.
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
            _ => return,
        };
        self.0.lock().unwrap().extend_from_slice(reply.as_bytes());
    }
}

/// Server-side grid for one terminal (snapshots and query answers).
pub struct Screen {
    term: Term<Answers>,
    answers: Answers,
    parser: Processor<StdSyncHandler>,
}

impl Screen {
    pub fn new(cols: u16, rows: u16) -> Self {
        let cfg = Config {
            scrolling_history: 10_000,
            ..Config::default()
        };
        let size = Size {
            cols: cols as usize,
            rows: rows as usize,
        };
        let answers = Answers::default();
        Screen {
            term: Term::new(cfg, &size, answers.clone()),
            answers,
            parser: Processor::new(),
        }
    }

    /// Feeds PTY output. Returns bytes to write back to the PTY (query answers).
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.parser.advance(&mut self.term, bytes);
        std::mem::take(&mut *self.answers.0.lock().unwrap())
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.term.resize(Size {
            cols: cols as usize,
            rows: rows as usize,
        });
    }

    /// Visible rows as text (trailing spaces trimmed) plus cursor (row, col).
    pub fn snapshot(&self) -> (Vec<String>, (usize, usize)) {
        let grid = self.term.grid();
        let mut rows = Vec::with_capacity(grid.screen_lines());
        for l in 0..grid.screen_lines() {
            let row = &grid[Line(l as i32)];
            let mut s = String::with_capacity(grid.columns());
            for c in 0..grid.columns() {
                s.push(row[Column(c)].c);
            }
            rows.push(s.trim_end().to_string());
        }
        let p = grid.cursor.point;
        (rows, (p.line.0.max(0) as usize, p.column.0))
    }
}

/// A shared local-socket stream; `&Stream` reads and writes, so one reader
/// thread and one writer thread can share it.
#[derive(Clone)]
pub struct Conn(pub Arc<Stream>);

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(buf)
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self.0).write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

/// Line-JSON client used by the owner binary and the tests.
pub struct Client {
    rx: BufReader<Conn>,
    tx: Conn,
}

impl Client {
    pub fn connect(sock: &str) -> io::Result<Client> {
        let c = Conn(Arc::new(Stream::connect(sock_name(sock)?)?));
        Ok(Client {
            rx: BufReader::new(c.clone()),
            tx: c,
        })
    }

    pub fn send(&mut self, r: &Req) -> io::Result<()> {
        let mut line = serde_json::to_string(r)?;
        line.push('\n');
        self.tx.write_all(line.as_bytes())?;
        self.tx.flush()
    }

    /// Blocks for the next event. `Ok(None)` on EOF.
    pub fn recv(&mut self) -> io::Result<Option<Ev>> {
        let mut line = String::new();
        if self.rx.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        serde_json::from_str(&line)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    pub fn split(self) -> (BufReader<Conn>, Conn) {
        (self.rx, self.tx)
    }
}

pub fn read_ev(rx: &mut BufReader<Conn>) -> io::Result<Option<Ev>> {
    let mut line = String::new();
    if rx.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    serde_json::from_str(&line)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn send_req(tx: &mut Conn, r: &Req) -> io::Result<()> {
    let mut line = serde_json::to_string(r)?;
    line.push('\n');
    tx.write_all(line.as_bytes())?;
    tx.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_renders_text_and_cursor() {
        let mut s = Screen::new(20, 4);
        s.feed(b"hello\r\nworld\x1b[1;1HX");
        let (rows, cur) = s.snapshot();
        assert_eq!(rows[0], "Xello");
        assert_eq!(rows[1], "world");
        assert_eq!(cur, (0, 1));
    }

    #[test]
    fn screen_answers_cursor_position_query() {
        let mut s = Screen::new(20, 4);
        assert!(s.feed(b"ab").is_empty());
        assert_eq!(s.feed(b"\x1b[6n"), b"\x1b[1;3R");
    }

    #[test]
    fn wire_roundtrip() {
        let r = Req::Write {
            term: "t1".into(),
            data: b64(b"ls\r"),
        };
        let j = serde_json::to_string(&r).unwrap();
        assert!(j.contains("\"t\":\"write\""));
        match serde_json::from_str::<Req>(&j).unwrap() {
            Req::Write { data, .. } => assert_eq!(unb64(&data), b"ls\r"),
            _ => panic!(),
        }
    }
}
