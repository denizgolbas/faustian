//! Another computer over SSH (plan/11 §6.3): the client runs the system `ssh` (no SSH crate, no
//! OpenSSL) as `ssh -T [-p port] [options] destination faustian daemon dial-stdio`. The far side
//! connects to its own local hub and copies bytes both ways ([`crate::dial`]); it also answers the
//! hub's cookie challenge itself, so the cookie never crosses the wire and this side sends no
//! `auth`. Auth is the user's SSH key. This is Docker's `DOCKER_HOST=ssh://` model.

use super::{BoxIo, Dialed};
use crate::LinkError;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, ReadBuf};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::{oneshot, watch};

/// The command run on the far side unless another is given.
pub const DEFAULT_COMMAND: [&str; 3] = ["faustian", "daemon", "dial-stdio"];

/// What stderr text is kept to explain a failure.
const STDERR_KEEP: usize = 4096;

/// An SSH target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshTarget {
    /// `[user@]host`.
    pub destination: String,
    pub port: Option<u16>,
    /// The ssh program (`ssh` on PATH by default).
    pub program: PathBuf,
    /// More ssh arguments, before the destination (`-i key`, `-o Option=value`, `-F file`).
    pub options: Vec<String>,
    /// The command on the far side: [`DEFAULT_COMMAND`] unless set.
    pub command: Vec<String>,
    /// Environment for the ssh process itself.
    pub env: Vec<(String, String)>,
}

impl SshTarget {
    /// `[user@]host`, default port, default command.
    pub fn new(destination: impl Into<String>) -> Self {
        SshTarget {
            destination: destination.into(),
            port: None,
            program: PathBuf::from("ssh"),
            options: Vec::new(),
            command: DEFAULT_COMMAND.iter().map(|s| s.to_string()).collect(),
            env: Vec::new(),
        }
    }

    /// `ssh://[user@]host[:port]` (`-H` / `FAUSTIAN_HOST`).
    pub fn parse(url: &str) -> Result<Self, String> {
        let rest = url
            .strip_prefix("ssh://")
            .ok_or_else(|| format!("not an ssh:// address: {url}"))?;
        let rest = rest.trim_end_matches('/');
        if rest.is_empty() || rest.contains('/') {
            return Err(format!("expected ssh://[user@]host[:port], got {url}"));
        }
        let (user, hostport) = match rest.rsplit_once('@') {
            Some((u, h)) => (Some(u), h),
            None => (None, rest),
        };
        let (host, port) = if let Some(inner) = hostport.strip_prefix('[') {
            // [v6]:port
            let (h, after) = inner
                .split_once(']')
                .ok_or_else(|| format!("bad address in {url}"))?;
            let port = match after.strip_prefix(':') {
                Some(p) => Some(parse_port(p).ok_or_else(|| format!("bad port in {url}"))?),
                None if after.is_empty() => None,
                None => return Err(format!("bad address in {url}")),
            };
            (h, port)
        } else if hostport.matches(':').count() == 1 {
            let (h, p) = hostport.split_once(':').expect("one colon");
            (
                h,
                Some(parse_port(p).ok_or_else(|| format!("bad port in {url}"))?),
            )
        } else {
            (hostport, None)
        };
        let host = match user {
            Some(u) if !host.is_empty() => format!("{u}@{host}"),
            _ => host.to_string(),
        };
        if host.is_empty() || host.ends_with('@') || user == Some("") {
            return Err(format!("no host in {url}"));
        }
        if hostport.is_empty() {
            return Err(format!("no host in {url}"));
        }
        check_destination(&host).map_err(|why| format!("{why} in {url}"))?;
        let mut t = SshTarget::new(host);
        t.port = port;
        Ok(t)
    }

    /// Refuses what ssh could read as an option or the far side's shell could split: see
    /// [`check_destination`]; the command, options and program carry no control characters, and
    /// the command is not empty. [`SshTarget::dial`] runs it, as the fields are public.
    pub fn check(&self) -> Result<(), String> {
        check_destination(&self.destination)?;
        if self.port == Some(0) {
            return Err("port 0".into());
        }
        if self.command.is_empty() {
            return Err("no command for the far side".into());
        }
        let program = self.program.to_string_lossy();
        for (what, v) in std::iter::once(("program", program.as_ref()))
            .chain(self.options.iter().map(|o| ("option", o.as_str())))
            .chain(self.command.iter().map(|c| ("command word", c.as_str())))
        {
            if v.is_empty() || v.chars().any(char::is_control) {
                return Err(format!(
                    "the ssh {what} {v:?} is empty or has a control character"
                ));
            }
        }
        Ok(())
    }

    /// The host part, for messages.
    pub fn host(&self) -> &str {
        self.destination
            .rsplit('@')
            .next()
            .unwrap_or(&self.destination)
    }

    /// ssh's arguments.
    pub fn args(&self) -> Vec<String> {
        let mut a = vec!["-T".to_string()];
        if let Some(p) = self.port {
            a.push("-p".into());
            a.push(p.to_string());
        }
        a.extend(self.options.iter().cloned());
        // Whatever the destination is, ssh never reads it as an option.
        a.push("--".into());
        a.push(self.destination.clone());
        // ssh joins the command with spaces for the far side's shell: quote what needs it.
        a.extend(self.command.iter().map(|c| shell_quote(c)));
        a
    }

    pub(crate) async fn dial(&self) -> Result<Dialed, LinkError> {
        self.check().map_err(|why| LinkError::Hub {
            code: Some(faustian_proto::ErrorCode::BadArgs),
            message: format!("refusing the ssh target: {why}"),
            detail: None,
            retry_after_ms: None,
        })?;
        let mut cmd = Command::new(&self.program);
        cmd.args(self.args())
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        let mut child = cmd.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                LinkError::NotRunning(format!("no ssh program ({}): {e}", self.program.display()))
            }
            _ => LinkError::Io(e),
        })?;
        let stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let mut stderr = child.stderr.take().expect("piped");
        let said = Arc::new(Mutex::new(Vec::new()));
        {
            let said = said.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                while let Ok(n) = stderr.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    let mut s = said.lock().unwrap();
                    s.extend_from_slice(&buf[..n]);
                    if s.len() > STDERR_KEEP {
                        let cut = s.len() - STDERR_KEEP;
                        s.drain(..cut);
                    }
                }
            });
        }
        let (status_tx, status_rx) = watch::channel(None);
        let (kill_tx, kill_rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            tokio::select! {
                st = child.wait() => {
                    let _ = status_tx.send(Some(st.ok().and_then(|s| s.code())));
                }
                _ = kill_rx => {
                    let _ = child.kill().await;
                    let _ = status_tx.send(Some(None));
                }
            }
        });
        let io: BoxIo = Box::new(SshIo {
            stdin: Some(stdin),
            stdout,
            _kill: kill_tx,
        });
        Ok(Dialed {
            io,
            ssh: Some(Diagnosis {
                host: self.host().to_string(),
                said,
                status: status_rx,
            }),
        })
    }
}

/// What ssh said and how it ended.
#[derive(Debug, Clone)]
pub struct Diagnosis {
    host: String,
    said: Arc<Mutex<Vec<u8>>>,
    status: watch::Receiver<Option<Option<i32>>>,
}

impl Diagnosis {
    /// The error for a connection that closed before the hub's welcome: waits briefly for ssh to
    /// exit, then reads its exit code and stderr. 127 means the far side has no such command (no
    /// `faustian` on its PATH); 255 is ssh's own failure (no route, refused key).
    pub async fn explain(&self) -> LinkError {
        let mut status = self.status.clone();
        let _ =
            tokio::time::timeout(Duration::from_secs(5), status.wait_for(Option::is_some)).await;
        let code = status.borrow().flatten();
        let said = String::from_utf8_lossy(&self.said.lock().unwrap())
            .trim()
            .to_string();
        let said = if said.is_empty() {
            String::new()
        } else {
            format!(": {said}")
        };
        let host = &self.host;
        LinkError::NotRunning(match code {
            Some(127) => {
                format!("install faustian on {host} (the command was not found there{said})")
            }
            Some(255) => format!("ssh could not reach {host}{said}"),
            Some(c) => {
                format!("ssh to {host} ended with exit code {c} before the hub answered{said}")
            }
            None => format!("ssh to {host} ended before the hub answered{said}"),
        })
    }
}

/// ssh's stdout and stdin as one byte stream; dropping it ends ssh.
struct SshIo {
    stdin: Option<ChildStdin>,
    stdout: ChildStdout,
    _kill: oneshot::Sender<()>,
}

impl AsyncRead for SshIo {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stdout).poll_read(cx, buf)
    }
}

impl AsyncWrite for SshIo {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        match self.stdin.as_mut() {
            Some(s) => Pin::new(s).poll_write(cx, buf),
            None => Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into())),
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.stdin.as_mut() {
            Some(s) => Pin::new(s).poll_flush(cx),
            None => Poll::Ready(Ok(())),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        // Closing ssh's stdin ends the far side's input; dial-stdio then closes its hub connection.
        self.stdin = None;
        Poll::Ready(Ok(()))
    }
}

/// A port: 1 to 65535, ASCII digits only (no sign, no spaces).
fn parse_port(p: &str) -> Option<u16> {
    if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    p.parse::<u16>().ok().filter(|&n| n != 0)
}

/// `[user@]host` as this crate lets it reach ssh's command line:
///
/// - **user**: ASCII letters, digits, `.`, `_` and `-`, not starting with `-`;
/// - **host**: ASCII letters, digits, `.`, `_`, `-`, and `:` and `%` for an IPv6 literal (with a
///   zone), not starting with `-`.
///
/// So no word reaches ssh that begins with `-`, holds whitespace or a control character, or
/// carries ssh's own syntax (`@` twice, `[`, `/`, `=`, quotes). `--` before the destination in
/// [`SshTarget::args`] is the second guard.
pub fn check_destination(dest: &str) -> Result<(), String> {
    let (user, host) = match dest.rsplit_once('@') {
        Some((u, h)) => (Some(u), h),
        None => (None, dest),
    };
    let word = |w: &str, what: &str, extra: &[char]| -> Result<(), String> {
        if w.is_empty() {
            return Err(format!("no {what}"));
        }
        // A DNS name is at most 253 characters; a user name is no longer than that either.
        if w.len() > 253 {
            return Err(format!("the {what} is longer than 253 characters"));
        }
        if w.starts_with('-') {
            return Err(format!("the {what} starts with '-'"));
        }
        match w.chars().find(|c| {
            !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') || extra.contains(c))
        }) {
            Some(c) => Err(format!("the {what} has {c:?}, which is not allowed")),
            None => Ok(()),
        }
    };
    if let Some(u) = user {
        word(u, "user", &[])?;
    }
    word(host, "host", &[':', '%'])
}

/// Single-quotes a word for a POSIX shell when it has anything but `[A-Za-z0-9_./=:@%+,-]`.
fn shell_quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./=:@%+,-".contains(c))
    {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_addresses() {
        let t = SshTarget::parse("ssh://me@build-box:2222").unwrap();
        assert_eq!(
            (t.destination.as_str(), t.port, t.host()),
            ("me@build-box", Some(2222), "build-box")
        );
        let t = SshTarget::parse("ssh://build-box").unwrap();
        assert_eq!((t.destination.as_str(), t.port), ("build-box", None));
        let t = SshTarget::parse("ssh://me@[::1]:22").unwrap();
        assert_eq!((t.destination.as_str(), t.port), ("me@::1", Some(22)));
        assert!(SshTarget::parse("http://x").is_err());
        assert!(SshTarget::parse("ssh://").is_err());
        assert!(SshTarget::parse("ssh://me@").is_err());
        assert!(SshTarget::parse("ssh://x:notaport").is_err());
        for port in ["0", "+22", " 22", "65536", "22 ", "-1"] {
            assert!(
                SshTarget::parse(&format!("ssh://x:{port}")).is_err(),
                "port {port:?}"
            );
        }
        let t = SshTarget::parse("ssh://ci_user.2@fe80::1%eth0").unwrap();
        assert_eq!(t.destination, "ci_user.2@fe80::1%eth0");
    }

    /// Values that would put an option (or a second word) in front of ssh: every one is refused
    /// by `parse`, and by `check` when set on the public field.
    #[test]
    fn hostile_targets_are_refused() {
        for url in [
            "ssh://-oProxyCommand=evil",
            "ssh://-oProxyCommand=evil@host",
            "ssh://-F@host",
            "ssh://-J",
            "ssh://-J:22",
            "ssh://[-oProxyCommand=x]",
            "ssh://me@-host",
            "ssh://me@ho st",
            "ssh://me@ho\tst",
            "ssh://m e@host",
            "ssh://me\n@host",
            "ssh://me@host\u{0}",
            "ssh://a@b@host",
            "ssh://me@ho'st",
            "ssh://me@host=1",
            "ssh://me@[::1]x",
        ] {
            assert!(SshTarget::parse(url).is_err(), "parse took {url:?}");
        }
        for dest in [
            "-oProxyCommand=evil",
            "x@-F",
            "-x@host",
            "ho st",
            "host\n",
            "",
        ] {
            assert!(SshTarget::new(dest).check().is_err(), "check took {dest:?}");
        }
        assert!(SshTarget::parse(&format!("ssh://{}", "h".repeat(300))).is_err());
        let mut t = SshTarget::new("host");
        t.port = Some(0);
        assert!(t.check().is_err(), "port 0 on the field");
        t.port = None;
        t.command = vec!["faustian".into(), "x\ny".into()];
        assert!(t.check().is_err(), "a control character in the command");
        t.command.clear();
        assert!(t.check().is_err(), "no command");
    }

    /// The final argv: after the options nothing begins with `-` until `--`, and the destination
    /// comes right after `--`.
    #[test]
    fn the_destination_follows_a_double_dash() {
        let mut t = SshTarget::parse("ssh://me@box:2022").unwrap();
        t.options = vec![
            "-o".into(),
            "BatchMode=yes".into(),
            "-i".into(),
            "/k".into(),
        ];
        let a = t.args();
        let dd = a.iter().position(|w| w == "--").expect("a --");
        assert_eq!(a[dd + 1], "me@box");
        assert!(a[dd + 1..].iter().all(|w| !w.starts_with('-')), "{a:?}");
        assert_eq!(a.iter().filter(|w| *w == "--").count(), 1);
    }

    #[test]
    fn args_and_quoting() {
        let mut t = SshTarget::new("me@box");
        t.port = Some(2022);
        t.options = vec!["-o".into(), "BatchMode=yes".into()];
        t.command = vec![
            "/opt/my tools/faustian".into(),
            "daemon".into(),
            "dial-stdio".into(),
            "it's".into(),
        ];
        assert_eq!(
            t.args(),
            [
                "-T",
                "-p",
                "2022",
                "-o",
                "BatchMode=yes",
                "--",
                "me@box",
                "'/opt/my tools/faustian'",
                "daemon",
                "dial-stdio",
                r"'it'\''s'"
            ]
        );
        assert_eq!(
            SshTarget::new("box").command,
            ["faustian", "daemon", "dial-stdio"]
        );
    }
}
