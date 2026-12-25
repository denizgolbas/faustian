//! A throw-away sshd for the ssh tests (Linux CI): its own host key, client key, port, config and
//! HOME in a temp folder, listening on 127.0.0.1 only, run as the current user (as OpenSSH's own
//! regression tests run it). The client side uses `-F /dev/null`, only this key and only this
//! known_hosts file, with HOME set to the temp folder: the user's `~/.ssh` is never read, and no
//! real host is reached.
//!
//! Gated: runs only with `FAUSTIAN_TEST_SSHD=1` (the CI sets it on Linux).

#![allow(dead_code)]

use faustian_link::SshTarget;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub fn enabled() -> bool {
    let on = std::env::var("FAUSTIAN_TEST_SSHD").as_deref() == Ok("1");
    if !on {
        eprintln!(
            "SKIPPED: FAUSTIAN_TEST_SSHD is not 1; the ssh tests did not run (they run on Linux CI)"
        );
    }
    on
}

pub struct Sshd {
    child: std::process::Child,
    pub dir: tempfile::TempDir,
    pub port: u16,
    pub user: String,
}

fn sshd_program() -> String {
    std::env::var("FAUSTIAN_TEST_SSHD_BIN").unwrap_or_else(|_| "/usr/sbin/sshd".into())
}

fn keygen(path: &Path) {
    let st = Command::new("ssh-keygen")
        .args([
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            "faustian-link-test",
            "-f",
        ])
        .arg(path)
        .status()
        .unwrap();
    assert!(st.success(), "ssh-keygen");
}

impl Sshd {
    pub async fn start() -> Sshd {
        let dir = tempfile::Builder::new()
            .prefix("flk-ssh")
            .tempdir_in("/tmp")
            .unwrap();
        let d = dir.path();
        keygen(&d.join("host_key"));
        keygen(&d.join("client_key"));
        std::fs::copy(d.join("client_key.pub"), d.join("authorized_keys")).unwrap();
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let host_pub = std::fs::read_to_string(d.join("host_key.pub")).unwrap();
        let mut parts = host_pub.split_whitespace();
        let (kind, key) = (parts.next().unwrap(), parts.next().unwrap());
        std::fs::write(
            d.join("known_hosts"),
            format!("[127.0.0.1]:{port} {kind} {key}\n"),
        )
        .unwrap();
        let config = format!(
            "Port {port}\nListenAddress 127.0.0.1\nHostKey {d}/host_key\nAuthorizedKeysFile {d}/authorized_keys\n\
             PidFile {d}/sshd.pid\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nPubkeyAuthentication yes\n\
             StrictModes no\nUsePAM no\nAllowTcpForwarding no\nX11Forwarding no\nPermitTTY no\nLogLevel VERBOSE\n",
            d = d.display()
        );
        std::fs::write(d.join("sshd_config"), config).unwrap();
        let mut child = Command::new(sshd_program())
            .args(["-D", "-e", "-f"])
            .arg(d.join("sshd_config"))
            .stderr(std::fs::File::create(d.join("sshd.log")).unwrap())
            .spawn()
            .expect("sshd runs");
        let user = std::env::var("USER")
            .ok()
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| {
                String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout)
                    .unwrap()
                    .trim()
                    .to_string()
            });
        // Real waiting: sshd is an outside process and says nothing when it listens.
        for _ in 0..200 {
            if tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .is_ok()
            {
                return Sshd {
                    child,
                    dir,
                    port,
                    user,
                };
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!(
            "sshd did not listen: {}",
            std::fs::read_to_string(d.join("sshd.log")).unwrap_or_default()
        );
    }

    /// A target for this sshd running `command` on the far side.
    pub fn target(&self, command: Vec<String>) -> SshTarget {
        let d = self.dir.path();
        let mut t = SshTarget::new(format!("{}@127.0.0.1", self.user));
        t.port = Some(self.port);
        t.options = [
            "-F",
            "/dev/null",
            "-o",
            "IdentitiesOnly=yes",
            "-o",
            "BatchMode=yes",
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            "LogLevel=ERROR",
        ]
        .iter()
        .map(|s| s.to_string())
        .chain(["-i".to_string(), d.join("client_key").display().to_string()])
        .chain([
            "-o".to_string(),
            format!("UserKnownHostsFile={}", d.join("known_hosts").display()),
        ])
        .collect();
        t.command = command;
        t.env = vec![("HOME".into(), d.display().to_string())];
        t
    }

    pub fn log(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("sshd.log")).unwrap_or_default()
    }
}

impl Drop for Sshd {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The far side's command: this crate's dial-stdio stand-in.
pub fn dial_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_faustian-link-dial"))
}
