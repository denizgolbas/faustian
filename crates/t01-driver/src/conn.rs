//! The app's end of the driver connection (feature `automation` only).
//!
//! The app connects to the runner's loopback address, sends [`Hello`] with the token the
//! runner left in the scratch home, then reads requests on a reader thread and hands each to
//! `on_request` (which wakes the GUI's task: no polling on either side). Replies go through a
//! writer thread, so the UI thread never blocks on the socket.

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

use crate::proto::{Hello, MARKER, Request, Response, SCRATCH_MARK, TOKEN_FILE};

/// Where `--automation` points: the runner's address and the scratch home.
#[derive(Debug, Clone)]
pub struct Target {
    pub addr: SocketAddr,
    pub home: PathBuf,
}

/// Refuses to run outside a scratch home made by the runner (plan/10 §2.4: "refuses to start
/// outside a scratch `FAUSTIAN_HOME`"), and returns its token.
pub fn check_home(home: &Path) -> Result<String, String> {
    if !home.join(SCRATCH_MARK).is_file() {
        return Err(format!(
            "{} is not a scratch home (no {SCRATCH_MARK}); refusing automation",
            home.display()
        ));
    }
    if let Some(real) = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".faustian"))
        && home.canonicalize().ok() == real.canonicalize().ok()
    {
        return Err("refusing automation in the real ~/.faustian".into());
    }
    let token = std::fs::read_to_string(home.join(TOKEN_FILE))
        .map_err(|e| format!("token: {e}"))?
        .trim()
        .to_string();
    if token.len() < 16 {
        return Err("token too short".into());
    }
    Ok(token)
}

enum Out {
    Line(String),
    /// Write everything before it, then say so.
    Close(mpsc::Sender<()>),
}

/// Sends replies; cheap to clone.
#[derive(Clone)]
pub struct Outbox(mpsc::Sender<Out>);

impl Outbox {
    pub fn send(&self, r: &Response) {
        let line = serde_json::to_string(r).expect("response serializes");
        let _ = self.0.send(Out::Line(line));
    }

    /// Returns once every reply sent before it is written (or the socket is gone).
    pub fn close(self) {
        let (tx, rx) = mpsc::channel();
        if self.0.send(Out::Close(tx)).is_ok() {
            let _ = rx.recv_timeout(std::time::Duration::from_secs(5));
        }
    }
}

/// Connects, says hello, and starts the reader and writer threads. `on_request` runs on the
/// reader thread for each request; `on_close` once when the runner goes away.
pub fn connect(
    target: &Target,
    on_request: impl Fn(Request) + Send + 'static,
    on_close: impl FnOnce() + Send + 'static,
) -> Result<Outbox, String> {
    let token = check_home(&target.home)?;
    let stream = TcpStream::connect(target.addr).map_err(|e| format!("connect: {e}"))?;
    stream.set_nodelay(true).ok();
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    let hello = Hello {
        hello: MARKER.into(),
        token,
        pid: std::process::id(),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
    };
    let line = serde_json::to_string(&hello).expect("hello serializes");
    writeln!(writer, "{line}").map_err(|e| format!("hello: {e}"))?;
    let (tx, rx) = mpsc::channel::<Out>();
    thread::Builder::new()
        .name("driver-write".into())
        .spawn(move || {
            for out in rx {
                match out {
                    Out::Line(line) => {
                        if writeln!(writer, "{line}").is_err() {
                            break;
                        }
                    }
                    Out::Close(done) => {
                        let _ = writer.flush();
                        let _ = writer.shutdown(std::net::Shutdown::Write);
                        let _ = done.send(());
                        break;
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let errors = Outbox(tx.clone());
    thread::Builder::new()
        .name("driver-read".into())
        .spawn(move || {
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                match serde_json::from_str::<Request>(&line) {
                    Ok(req) => on_request(req),
                    Err(e) => errors.send(&Response::err(0, "bad_request", e.to_string())),
                }
            }
            on_close();
        })
        .map_err(|e| e.to_string())?;
    Ok(Outbox(tx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_without_mark_is_refused() {
        let dir = std::env::temp_dir().join(format!("t01-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(check_home(&dir).unwrap_err().contains("not a scratch home"));
        std::fs::write(dir.join(SCRATCH_MARK), "").unwrap();
        assert!(check_home(&dir).unwrap_err().contains("token"));
        std::fs::write(dir.join(TOKEN_FILE), "short").unwrap();
        assert!(check_home(&dir).unwrap_err().contains("short"));
        std::fs::write(dir.join(TOKEN_FILE), "0123456789abcdef0123\n").unwrap();
        assert_eq!(check_home(&dir).unwrap(), "0123456789abcdef0123");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
