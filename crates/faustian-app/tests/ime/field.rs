//! The matrix's "gpui" place (y78ybh D, UI-S1.8): GPUI's own text field alone in a window of
//! its own, `faustian-ime-field` (`crates/s11-ime/src/bin/field.rs`), the depth-0 measure's
//! GPUI side beside the islands' boxes. The keys come through the OS as for the islands, and
//! the field says what it holds at each Pause key, on a line of its standard output, then
//! empties itself: as the islands' pages do with their mark.
//!
//! The mark is the Pause key, not F24: GPUI gives Pause to the window (as `pause`) and no input
//! method takes it, the same mark as the islands' and the reference views'.
//!
//! `FAUSTIAN_IME_FIELD_BIN` names the program (`ci/ime/run-linux.sh` builds it).

use super::driven;
use super::plan::Key;
use super::xkeys::Keyboard;
use serde_json::Value;
use std::io::BufRead as _;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub struct Field {
    child: std::process::Child,
    /// Its lines, read by a thread of their own: a mark that does not come is an error after
    /// the driver's wait, not a run that hangs.
    lines: Receiver<std::io::Result<String>>,
    pub xid: u32,
}

impl Field {
    /// The field's window, open and the field focused in it; `except`: the test's other
    /// windows still open (the GTK program's).
    pub fn start(except: &[u32]) -> Result<Self, String> {
        let bin = std::env::var_os("FAUSTIAN_IME_FIELD_BIN").ok_or(
            "FAUSTIAN_IME_FIELD_BIN is not set: ci/ime/run-linux.sh builds faustian-ime-field \
             and names it",
        )?;
        let mut child = std::process::Command::new(&bin)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("{}: {e}", bin.to_string_lossy()))?;
        let out = child.stdout.take().ok_or("no stdout")?;
        let (tx, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for l in std::io::BufReader::new(out).lines() {
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        let mut field = Field {
            child,
            lines,
            xid: 0,
        };
        let ready = field.line()?;
        if ready["ready"] != true {
            return Err(format!("the field said {ready}, not that it is ready"));
        }
        field.xid = Keyboard::new()?.child_window(except)?;
        Ok(field)
    }

    /// Its next line.
    pub fn line(&mut self) -> Result<Value, String> {
        let l = self
            .lines
            .recv_timeout(Duration::from_millis(driven::WAIT_MS))
            .map_err(|_| {
                format!(
                    "no line from the field in {} s (exited: {:?})",
                    driven::WAIT_MS / 1000,
                    self.child.try_wait().ok().flatten()
                )
            })?
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&l).map_err(|e| format!("{l}: {e}"))
    }

    /// What it holds now: a Pause typed, and its mark (it is emptied then).
    pub fn mark(&mut self, kb: &Keyboard) -> Result<Value, String> {
        kb.press(Key::Pause)?;
        self.line()
    }
}

impl Drop for Field {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
