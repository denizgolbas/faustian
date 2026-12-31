//! The matrix's "gpui" place (y78ybh D, UI-S1.8): GPUI's own text field alone in a window of
//! its own, `faustian-ime-field` (`crates/s11-ime/src/bin/field.rs`), the depth-0 measure's
//! GPUI side beside the islands' boxes. The keys come through the OS as for the islands, and
//! the field says what it holds at each Pause key, on a line of its standard output, then
//! empties itself: as the islands' pages do with their mark.
//!
//! The mark is the Pause key, not F24: GPUI gives Pause to the window (as `pause`) and no input
//! method takes it, the same mark as the islands' and the reference views'. On Windows, where
//! GPUI gives Pause no key, the field's own thread makes it F24 for GPUI after the input method
//! has had it: the input method still gets the Pause.
//!
//! On Windows it also says each key down (`{"down": n}`), and a cell that ends on its text
//! (Microsoft Pinyin's, `Cell::ends`) is waited for in the field itself, asked on its standard
//! input ([`Field::settled`]).
//!
//! `FAUSTIAN_IME_FIELD_BIN` names the program (`ci/ime/run-linux.sh` and the Windows job build
//! it).

use super::driven;
#[cfg(target_os = "linux")]
use super::plan::Key;
#[cfg(target_os = "linux")]
use super::xkeys::Keyboard;
use serde_json::Value;
use std::io::BufRead as _;
#[cfg(windows)]
use std::io::Write as _;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

pub struct Field {
    child: std::process::Child,
    /// Its commands (Windows: a cell that ends on its text); elsewhere kept open only.
    #[cfg_attr(not(windows), allow(dead_code))]
    stdin: std::process::ChildStdin,
    /// Its lines, read by a thread of their own: a mark that does not come is an error after
    /// the driver's wait, not a run that hangs.
    lines: Receiver<std::io::Result<String>>,
    /// Its key downs so far (Windows), counted by that thread.
    #[cfg_attr(not(windows), allow(dead_code))]
    downs: Arc<(Mutex<u64>, Condvar)>,
    /// Its window: the X window (Linux), the HWND (Windows).
    pub window: isize,
}

impl Field {
    /// The field's window, open and the field focused in it; `except`: the test's other
    /// windows still open (Linux: the GTK program's).
    pub fn start(except: &[u32]) -> Result<Self, String> {
        let bin = std::env::var_os("FAUSTIAN_IME_FIELD_BIN").ok_or(
            "FAUSTIAN_IME_FIELD_BIN is not set: the matrix's job builds faustian-ime-field and \
             names it",
        )?;
        let mut child = std::process::Command::new(&bin)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}", bin.to_string_lossy()))?;
        let out = child.stdout.take().ok_or("no stdout")?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let (tx, lines) = std::sync::mpsc::channel();
        let downs = Arc::new((Mutex::new(0u64), Condvar::new()));
        let counted = Arc::clone(&downs);
        std::thread::spawn(move || {
            for l in std::io::BufReader::new(out).lines() {
                if let Ok(l) = &l
                    && l.starts_with("{\"down\"")
                {
                    let (n, seen) = &*counted;
                    *n.lock().unwrap() += 1;
                    seen.notify_all();
                    continue;
                }
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        let mut field = Field {
            child,
            stdin,
            lines,
            downs,
            window: 0,
        };
        let ready = field.line()?;
        if ready["ready"] != true {
            return Err(format!("the field said {ready}, not that it is ready"));
        }
        #[cfg(target_os = "linux")]
        {
            field.window = Keyboard::new()?.child_window(except)? as isize;
        }
        #[cfg(windows)]
        {
            let _ = except;
            field.window = super::winkeys::window_of(field.child.id())?;
        }
        Ok(field)
    }

    /// Its next line.
    pub fn line(&mut self) -> Result<Value, String> {
        self.line_in(driven::WAIT_MS)
    }

    /// Its next line, in `ms` at most.
    pub fn line_in(&mut self, ms: u64) -> Result<Value, String> {
        let l = self
            .lines
            .recv_timeout(Duration::from_millis(ms))
            .map_err(|_| {
                format!(
                    "no line from the field in {} s (exited: {:?})",
                    ms / 1000,
                    self.child.try_wait().ok().flatten()
                )
            })?
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&l).map_err(|e| format!("{l}: {e}"))
    }

    /// What it holds now: a Pause typed, and its mark (it is emptied then).
    #[cfg(target_os = "linux")]
    pub fn mark(&mut self, kb: &Keyboard) -> Result<Value, String> {
        kb.press(Key::Pause)?;
        self.line()
    }

    /// Its key downs so far.
    #[cfg(windows)]
    pub fn downs(&self) -> u64 {
        *self.downs.0.lock().unwrap()
    }

    /// Once it has said a key down past `after`, in the driver's wait at most.
    #[cfg(windows)]
    pub fn down_after(&self, after: u64) -> Result<(), String> {
        let (n, seen) = &*self.downs;
        let (n, wait) = seen
            .wait_timeout_while(
                n.lock().unwrap(),
                Duration::from_millis(driven::WAIT_MS),
                |n| *n <= after,
            )
            .unwrap();
        if wait.timed_out() {
            return Err(format!("no key down in the field after {after} ({})", *n));
        }
        Ok(())
    }

    /// The next mark taken once no reading is open, not at its Pause: a cell whose end needs
    /// the reading closed (a cancelled one, 8ibi5f).
    #[cfg(target_os = "linux")]
    pub fn closed(&mut self) -> Result<(), String> {
        writeln!(self.stdin, "\"closed\"").map_err(|e| e.to_string())
    }

    /// A cell that ends on its text: its mark once `keys` keys have come, no reading is open
    /// and the text ends with `ends` (an empty end: once a reading has closed), in `ms` at most.
    /// With none, the wait is given up and the field emptied; the error says what it held.
    #[cfg(windows)]
    pub fn settled(&mut self, keys: usize, ends: &str, ms: u64) -> Result<Value, String> {
        let ask = serde_json::json!({"settle": {"keys": keys, "ends": ends}});
        writeln!(self.stdin, "{ask}").map_err(|e| e.to_string())?;
        match self.line_in(ms) {
            Ok(mark) => Ok(mark),
            Err(e) => {
                let held = self.dropped();
                Err(format!(
                    "{e}: it held {held:?} after {} key downs, waited for {keys} and {ends:?}",
                    self.downs()
                ))
            }
        }
    }

    /// The wait given up: what the field held, and the field emptied. A mark that came late is
    /// passed over.
    #[cfg(windows)]
    fn dropped(&mut self) -> Result<Value, String> {
        writeln!(self.stdin, "\"drop\"").map_err(|e| e.to_string())?;
        loop {
            let l = self.line()?;
            if let Some(held) = l.get("dropped") {
                return Ok(held.clone());
            }
        }
    }
}

impl Drop for Field {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
