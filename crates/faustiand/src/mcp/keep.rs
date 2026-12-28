//! The hub's one `faustiand mcp serve` (HUB-31): started with the hub, started again when it
//! ends, a second later and then up to 30 s apart (a second again once one has run a minute),
//! and ended with the hub. It runs with `--hub`: it says its port on its first line out, and
//! ends when its input closes, so one is never left behind by a hub that went away.
//!
//! Its port is all the hub keeps of it; no token goes to it from here (an agent gives its own).
//! What it says on its error output goes to the hub's log (`mcp.serve.said`); it never says a
//! token.

use crate::hub::Say;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::watch;

/// The first wait before it is started again, and the longest.
const FIRST: Duration = Duration::from_secs(1);
const LONGEST: Duration = Duration::from_secs(30);
/// Once one has run this long, the next wait is [`FIRST`] again.
const RAN: Duration = Duration::from_secs(60);
/// How long a started one may take to say its port.
const SAYS_PORT: Duration = Duration::from_secs(10);

/// Keeps `exe mcp serve --home root --hub` running while the hub runs; `port` is its port
/// while there is one. Runs until the hub drops it (the child is killed with it).
pub async fn keep(exe: PathBuf, root: PathBuf, say: Say, port: watch::Sender<Option<u16>>) {
    let mut wait = FIRST;
    // The port it had: the next one is asked to take it again.
    let mut had: Option<u16> = None;
    loop {
        let started = Instant::now();
        match start(&exe, &root, had) {
            Ok(mut child) => {
                let pid = child.id();
                // Held here, not in the child: its `wait` closes the input it holds.
                let input = child.stdin.take();
                if let Some(err) = child.stderr.take() {
                    let say = say.clone();
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(err).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            let line: String = line.chars().take(300).collect();
                            say("mcp.serve.said", json!({"pid": pid, "line": line}));
                        }
                    });
                }
                match said_port(&mut child).await {
                    Some(p) => {
                        had = Some(p);
                        port.send_replace(Some(p));
                        say("mcp.serve", json!({"pid": pid, "port": p}));
                    }
                    None => say("mcp.serve.noPort", json!({"pid": pid})),
                }
                let code = child.wait().await.ok().and_then(|s| s.code());
                drop(input);
                port.send_replace(None);
                say("mcp.serve.ended", json!({"pid": pid, "code": code}));
            }
            Err(e) => say("mcp.serve.failed", json!({"error": e.to_string()})),
        }
        if started.elapsed() >= RAN {
            wait = FIRST;
        }
        // sleep-ok: the wait before the endpoint is started again; nothing to wait on but time
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(LONGEST);
    }
}

fn start(exe: &Path, root: &Path, port: Option<u16>) -> std::io::Result<Child> {
    let mut c = Command::new(exe);
    c.args(["mcp", "serve", "--hub", "--home"]).arg(root);
    if let Some(p) = port {
        c.arg("--port").arg(p.to_string());
    }
    c
        // Held open while the hub runs: it ends when this closes.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // No console window of its own.
        c.creation_flags(0x0800_0000);
    }
    c.spawn()
}

/// The port its first line out says (`{"port": N}`), when it says one in time.
async fn said_port(child: &mut Child) -> Option<u16> {
    let out = child.stdout.take()?;
    let mut out = BufReader::new(out);
    let mut line = String::new();
    tokio::time::timeout(SAYS_PORT, out.read_line(&mut line))
        .await
        .ok()?
        .ok()?;
    let v: serde_json::Value = serde_json::from_str(&line).ok()?;
    v["port"].as_u64().and_then(|p| u16::try_from(p).ok())
}
