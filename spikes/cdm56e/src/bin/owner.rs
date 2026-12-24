//! Spike owner: stands in for faustiand / the app as the sidecar's client.
//!
//!   owner hold   <sock> <marker-cmd> <marker> [--spawn <faustian-term> <log>]
//!                open a shell, run a command, print TERM <id>, then hold forever;
//!                with --spawn, start the sidecar detached first (as faustiand would)
//!   owner attach <sock> <term> <cmd> <marker>   re-attach: print the snapshot, run cmd, wait for marker
//!   owner signin <sock> <prompt> <answer> -- <cmd> [args]   sign-in card: 80x24 terminal, answer the prompt, report exit
//!   owner peek   <sock> <secs> -- <cmd> [args]  open, wait, print the screen, close (look at a real login screen)
//!   owner list   <sock> | owner shutdown <sock>
//!
//! `\r` in command strings is turned into a carriage return. Exit 0 on success.

use std::process::ExitCode;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use faustian_term_spike::{Client, Ev, Req, b64, read_ev, send_req, unb64};

const TIMEOUT: Duration = Duration::from_secs(20);

fn unescape(s: &str) -> String {
    s.replace("\\r", "\r").replace("\\n", "\n")
}

/// The test shell: a plain shell with a fixed prompt, never the user's own config.
fn shell() -> Req {
    let env = vec![("FT_MARK".to_string(), "42".to_string())];
    #[cfg(unix)]
    let (cmd, args, env) = {
        let mut env = env;
        env.push(("PS1".into(), "$ ".into()));
        env.push(("ENV".into(), "/dev/null".into()));
        ("/bin/sh".to_string(), vec!["-i".to_string()], env)
    };
    #[cfg(windows)]
    let (cmd, args, env) = {
        let mut env = env;
        env.push(("PROMPT".into(), "$G$S".into()));
        ("cmd.exe".to_string(), vec!["/Q".to_string()], env)
    };
    Req::Open {
        cmd,
        args,
        env,
        cwd: None,
        cols: 100,
        rows: 30,
    }
}

fn expect_opened(c: &mut Client) -> anyhow::Result<(String, Option<u32>)> {
    loop {
        match c.recv()? {
            Some(Ev::Opened { term, pid }) => return Ok((term, pid)),
            Some(Ev::Error { msg }) => anyhow::bail!(msg),
            Some(_) => {}
            None => anyhow::bail!("sidecar closed"),
        }
    }
}

fn print_rows(tag: &str, rows: &[String]) {
    let last = rows
        .iter()
        .rposition(|r| !r.is_empty())
        .map_or(0, |i| i + 1);
    for r in &rows[..last] {
        println!("{tag}|{r}");
    }
}

/// Attach on a fresh connection and print the current screen.
fn snapshot(sock: &str, term: &str, tag: &str) -> anyhow::Result<Option<u32>> {
    let mut c = Client::connect(sock)?;
    c.send(&Req::Attach { term: term.into() })?;
    loop {
        match c.recv()? {
            Some(Ev::Snapshot { rows, at, exit, .. }) => {
                println!("{tag}-AT {at}");
                print_rows(tag, &rows);
                return Ok(exit);
            }
            Some(Ev::Error { msg }) => anyhow::bail!(msg),
            Some(_) => {}
            None => anyhow::bail!("sidecar closed"),
        }
    }
}

/// Attach, optionally write, and wait until `marker` shows up in new output.
/// Optionally answer `prompt` once. Returns (seen, exit code).
fn run_attached(
    sock: &str,
    term: &str,
    write: Option<String>,
    marker: Option<&str>,
    answer: Option<(&str, String)>,
    wait_exit: bool,
) -> anyhow::Result<(bool, Option<u32>)> {
    let c = Client::connect(sock)?;
    let (mut rx, mut tx) = c.split();
    send_req(&mut tx, &Req::Attach { term: term.into() })?;
    let (etx, erx) = channel();
    thread::spawn(move || {
        while let Ok(Some(ev)) = read_ev(&mut rx) {
            if etx.send(ev).is_err() {
                break;
            }
        }
    });
    let mut text = String::new();
    let mut seen = false;
    let mut answered = answer.is_none();
    let mut exit = None;
    let t0 = Instant::now();
    loop {
        let left = TIMEOUT.saturating_sub(t0.elapsed());
        let ev = match erx.recv_timeout(left) {
            Ok(ev) => ev,
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match ev {
            Ev::Snapshot {
                rows, at, exit: e, ..
            } => {
                println!("SNAP-AT {at}");
                print_rows("SNAP", &rows);
                exit = e;
                // A prompt printed before we attached is only in the snapshot.
                // (Markers are not looked for here: they must be new output.)
                if !answered {
                    let (p, a) = answer.as_ref().unwrap();
                    if rows.iter().any(|r| r.contains(p)) {
                        answered = true;
                        send_req(
                            &mut tx,
                            &Req::Write {
                                term: term.into(),
                                data: b64(a.as_bytes()),
                            },
                        )?;
                    }
                }
                if let Some(w) = &write {
                    send_req(
                        &mut tx,
                        &Req::Write {
                            term: term.into(),
                            data: b64(w.as_bytes()),
                        },
                    )?;
                }
            }
            Ev::Out { data, .. } => {
                text.push_str(&String::from_utf8_lossy(&unb64(&data)));
                if let Some(m) = marker
                    && !seen
                    && text.contains(m)
                {
                    seen = true;
                    if !wait_exit {
                        break;
                    }
                }
                if !answered {
                    let (p, a) = answer.as_ref().unwrap();
                    if text.contains(p) {
                        answered = true;
                        send_req(
                            &mut tx,
                            &Req::Write {
                                term: term.into(),
                                data: b64(a.as_bytes()),
                            },
                        )?;
                    }
                }
            }
            Ev::Exit { code, .. } => {
                exit = Some(code);
                break;
            }
            Ev::Error { msg } => anyhow::bail!(msg),
            _ => {}
        }
        if exit.is_some() {
            break;
        }
    }
    Ok((seen, exit))
}

/// Start `faustian-term` detached from this process, the way faustiand will:
/// own process group / session on Unix, breakaway + new group on Windows, so
/// killing the owner (or its whole group) leaves the sidecar running.
fn ensure_sidecar(sock: &str, exe: &str, log: &str) -> anyhow::Result<()> {
    use std::io::BufRead;
    use std::process::{Command, Stdio};
    if Client::connect(sock).is_ok() {
        return Ok(());
    }
    let mut cmd = Command::new(exe);
    cmd.arg(sock)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(std::fs::File::create(log)?));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        #[cfg(windows)]
        Err(_) => {
            // Not allowed to break away from our job: try without it.
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0000_0008 | 0x0000_0200);
            println!("SIDECAR-BREAKAWAY false");
            cmd.spawn()?
        }
        #[cfg(unix)]
        Err(e) => return Err(e.into()),
    };
    let mut line = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut line)?;
    anyhow::ensure!(line.trim() == "ready", "sidecar did not start: {line:?}");
    println!("SIDECAR-PID {}", child.id());
    Ok(())
}

fn after_dashdash(args: &[String]) -> anyhow::Result<(String, Vec<String>)> {
    let i = args
        .iter()
        .position(|a| a == "--")
        .ok_or_else(|| anyhow::anyhow!("missing -- <cmd>"))?;
    let cmd = args
        .get(i + 1)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("missing cmd"))?;
    Ok((cmd, args[i + 2..].to_vec()))
}

fn main() -> anyhow::Result<ExitCode> {
    let a: Vec<String> = std::env::args().collect();
    let sub = a.get(1).map(String::as_str).unwrap_or("");
    let sock = a.get(2).cloned().unwrap_or_default();
    match sub {
        "hold" => {
            if let Some(i) = a.iter().position(|x| x == "--spawn") {
                ensure_sidecar(&sock, &a[i + 1], &a[i + 2])?;
            }
            let mut c = Client::connect(&sock)?;
            c.send(&shell())?;
            let (term, pid) = expect_opened(&mut c)?;
            println!("TERM {term}");
            println!("SHELL-PID {}", pid.unwrap_or(0));
            println!("OWNER-PID {}", std::process::id());
            let (seen, _) = run_attached(
                &sock,
                &term,
                Some(unescape(&a[3])),
                Some(&a[4]),
                None,
                false,
            )?;
            println!("MARK {seen}");
            // Stay connected like a hub would, until killed.
            loop {
                thread::sleep(Duration::from_secs(3600));
            }
        }
        "attach" => {
            let term = a[3].clone();
            let t0 = Instant::now();
            let (seen, _) = run_attached(
                &sock,
                &term,
                Some(unescape(&a[4])),
                Some(&a[5]),
                None,
                false,
            )?;
            println!("NEW-OUTPUT {seen} after {} ms", t0.elapsed().as_millis());
            snapshot(&sock, &term, "AFTER")?;
            Ok(if seen {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        "signin" => {
            let (cmd, args) = after_dashdash(&a)?;
            let mut c = Client::connect(&sock)?;
            c.send(&Req::Open {
                cmd,
                args,
                env: vec![],
                cwd: None,
                cols: 80,
                rows: 24,
            })?;
            let (term, _) = expect_opened(&mut c)?;
            let (_, exit) = run_attached(
                &sock,
                &term,
                None,
                None,
                Some((&a[3], unescape(&a[4]))),
                true,
            )?;
            snapshot(&sock, &term, "CARD")?;
            let code = exit.unwrap_or(255);
            println!("SIGNIN-EXIT {code}");
            println!(
                "CARD-STATE {}",
                if code == 0 {
                    "closed (signed in; re-run usage reader)"
                } else {
                    "kept open with Try again"
                }
            );
            Ok(ExitCode::from(code.min(255) as u8))
        }
        "peek" => {
            let secs: u64 = a[3].parse()?;
            let (cmd, args) = after_dashdash(&a)?;
            let mut c = Client::connect(&sock)?;
            c.send(&Req::Open {
                cmd,
                args,
                env: vec![],
                cwd: None,
                cols: 80,
                rows: 24,
            })?;
            let (term, _) = expect_opened(&mut c)?;
            thread::sleep(Duration::from_secs(secs));
            snapshot(&sock, &term, "PEEK")?;
            c.send(&Req::Close { term })?;
            Ok(ExitCode::SUCCESS)
        }
        "list" => {
            let mut c = Client::connect(&sock)?;
            c.send(&Req::List)?;
            if let Some(Ev::List { terms }) = c.recv()? {
                for t in terms {
                    println!("{} at={} exit={:?}", t.term, t.at, t.exit);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "shutdown" => {
            let mut c = Client::connect(&sock)?;
            c.send(&Req::Shutdown)?;
            let _ = c.recv();
            Ok(ExitCode::SUCCESS)
        }
        _ => {
            eprintln!("usage: owner hold|attach|signin|peek|list|shutdown <sock> ...");
            Ok(ExitCode::from(2))
        }
    }
}
