//! The app's end of the driver connection (feature `automation` only).
//!
//! The app makes exactly one connection, to the runner's loopback address (anything that is
//! not loopback is refused at start), and listens on nothing. Both ends prove themselves:
//! - the app sends [`Hello`] with the token the runner left in the scratch home (the runner
//!   checks it, so a stray process cannot pose as the app);
//! - the runner's first line must be `{"auth": <token>}` with the one-time token it handed the
//!   app at launch: in the environment ([`AUTH_ENV`]) when it starts the app itself, or, when
//!   macOS `open` starts it (which passes no environment), in an owner-only file in the scratch
//!   home that the app reads and deletes at once. Never on the command line. A wrong or missing
//!   token ends the app before any call is read.
//!
//! Requests are read on a reader thread and handed to `on_request` (which wakes the GUI's
//! task: no polling on either side). Replies go through a writer thread, so the UI thread never
//! blocks on the socket.

use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use crate::proto::{
    AUTH_ENV, AUTH_FILE, Hello, MARKER, Request, Response, SCRATCH_MARK, TOKEN_FILE, auth_ok,
};

/// Where `--automation` points: the runner's address and the scratch home.
#[derive(Debug, Clone)]
pub struct Target {
    pub addr: SocketAddr,
    pub home: PathBuf,
}

/// `--automation` takes a loopback address only.
pub fn check_addr(addr: &SocketAddr) -> Result<(), String> {
    if addr.ip().is_loopback() || crate::mutate::on(crate::mutate::Mutation::LoopbackOff) {
        Ok(())
    } else {
        Err(format!(
            "--automation {addr}: only a loopback address is allowed"
        ))
    }
}

/// The real data homes this user may have: `~/.faustian` under `HOME` and, on Windows,
/// `USERPROFILE`.
pub fn real_homes() -> Vec<PathBuf> {
    ["HOME", "USERPROFILE"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|h| PathBuf::from(h).join(".faustian"))
        .collect()
}

/// Refuses to run outside a scratch home made by the runner (plan/10 §2.4: "refuses to start
/// outside a scratch `FAUSTIAN_HOME`") or in a real one, and returns the app's token.
pub fn check_home(home: &Path, real: &[PathBuf]) -> Result<String, String> {
    let canon = home
        .canonicalize()
        .map_err(|e| format!("{}: {e}", home.display()))?;
    if !crate::mutate::on(crate::mutate::Mutation::RealHomeOff)
        && real
            .iter()
            .any(|r| r.canonicalize().is_ok_and(|r| r == canon))
    {
        return Err("refusing automation in the real ~/.faustian".into());
    }
    if !home.join(SCRATCH_MARK).is_file() {
        return Err(format!(
            "{} is not a scratch home (no {SCRATCH_MARK}); refusing automation",
            home.display()
        ));
    }
    read_token(&home.join(TOKEN_FILE))
}

fn read_token(path: &Path) -> Result<String, String> {
    let token = std::fs::read_to_string(path)
        .map_err(|e| format!("token: {e}"))?
        .trim()
        .to_string();
    if token.len() < 16 {
        return Err("token too short".into());
    }
    Ok(token)
}

/// The runner's one-time token: from the environment, or from the scratch home's file, which
/// is deleted as soon as it is read. Call once, at start, before any thread is spawned.
pub fn take_runner_token(home: &Path) -> Result<String, String> {
    if let Some(t) = std::env::var_os(AUTH_ENV) {
        // SAFETY: called at the very start of `main`, before any other thread exists.
        unsafe { std::env::remove_var(AUTH_ENV) };
        let t = t.to_string_lossy().trim().to_string();
        return if t.len() >= 16 {
            Ok(t)
        } else {
            Err("runner token too short".into())
        };
    }
    let path = home.join(AUTH_FILE);
    let t = read_token(&path).map_err(|e| format!("no runner token ({AUTH_ENV} or file): {e}"))?;
    std::fs::remove_file(&path).map_err(|e| format!("runner token file: {e}"))?;
    Ok(t)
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
            let _ = rx.recv_timeout(Duration::from_secs(5));
        }
    }
}

/// Connects, says hello, checks the runner's token, and starts the reader and writer threads.
/// `on_request` runs on the reader thread for each request; `on_close` once when the runner
/// goes away.
pub fn connect(
    target: &Target,
    app_token: &str,
    runner_token: &str,
    on_request: impl Fn(Request) + Send + 'static,
    on_close: impl FnOnce() + Send + 'static,
) -> Result<Outbox, String> {
    check_addr(&target.addr)?;
    let stream = TcpStream::connect(target.addr).map_err(|e| format!("connect: {e}"))?;
    stream.set_nodelay(true).ok();
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    let hello = Hello {
        hello: MARKER.into(),
        token: app_token.into(),
        pid: std::process::id(),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
    };
    let line = serde_json::to_string(&hello).expect("hello serializes");
    writeln!(writer, "{line}").map_err(|e| format!("hello: {e}"))?;

    // The runner's first line: its token, within 10 s. Set and cleared on the handle that
    // reads (a cloned handle may not see options set on another, Windows).
    let mut reader = BufReader::new(stream);
    reader
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    let mut first = String::new();
    reader
        .read_line(&mut first)
        .map_err(|e| format!("runner auth: {e}"))?;
    if !auth_ok(&first, runner_token) && !crate::mutate::on(crate::mutate::Mutation::AuthOff) {
        return Err("the runner did not prove itself (wrong or missing auth line)".into());
    }
    reader
        .get_ref()
        .set_read_timeout(None)
        .map_err(|e| e.to_string())?;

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
            for line in reader.lines() {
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

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("t01-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn home_without_mark_is_refused() {
        let dir = temp("home");
        assert!(
            check_home(&dir, &[])
                .unwrap_err()
                .contains("not a scratch home")
        );
        std::fs::write(dir.join(SCRATCH_MARK), "").unwrap();
        assert!(check_home(&dir, &[]).unwrap_err().contains("token"));
        std::fs::write(dir.join(TOKEN_FILE), "short").unwrap();
        assert!(check_home(&dir, &[]).unwrap_err().contains("short"));
        std::fs::write(dir.join(TOKEN_FILE), "0123456789abcdef0123\n").unwrap();
        assert_eq!(check_home(&dir, &[]).unwrap(), "0123456789abcdef0123");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn real_home_is_refused_even_with_a_mark() {
        let parent = temp("realhome");
        let real = parent.join(".faustian");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(real.join(SCRATCH_MARK), "").unwrap();
        std::fs::write(real.join(TOKEN_FILE), "0123456789abcdef0123").unwrap();
        let err = check_home(&real, std::slice::from_ref(&real)).unwrap_err();
        assert!(err.contains("real"), "{err}");
        // Through a different spelling of the same folder too.
        let other = parent.join(".").join(".faustian");
        assert!(check_home(&other, std::slice::from_ref(&real)).is_err());
        // The same folder is fine when it is not a real home.
        assert!(check_home(&real, &[]).is_ok());
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn only_loopback_addresses() {
        assert!(check_addr(&"127.0.0.1:9".parse().unwrap()).is_ok());
        assert!(check_addr(&"[::1]:9".parse().unwrap()).is_ok());
        for a in [
            "192.168.1.10:9",
            "0.0.0.0:9",
            "10.0.0.1:9",
            "[2001:db8::1]:9",
        ] {
            assert!(check_addr(&a.parse().unwrap()).is_err(), "{a}");
        }
    }

    #[test]
    fn runner_token_file_is_read_once() {
        let dir = temp("auth");
        std::fs::write(dir.join(AUTH_FILE), "fedcba9876543210fedcba").unwrap();
        // The env var is not set in tests, so the file is used and then deleted.
        if std::env::var_os(AUTH_ENV).is_none() {
            assert_eq!(take_runner_token(&dir).unwrap(), "fedcba9876543210fedcba");
            assert!(!dir.join(AUTH_FILE).exists());
            assert!(take_runner_token(&dir).is_err());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
