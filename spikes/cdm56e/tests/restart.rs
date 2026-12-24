//! HUB-03 / S6 end-to-end checks, run as real processes on every OS.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const TERM: &str = env!("CARGO_BIN_EXE_faustian-term");
const OWNER: &str = env!("CARGO_BIN_EXE_owner");
const FAKE: &str = env!("CARGO_BIN_EXE_fake-login");

fn sock(tag: &str) -> String {
    let n = format!("ft-{tag}-{}", std::process::id());
    if cfg!(windows) {
        n
    } else {
        std::env::temp_dir().join(n).to_string_lossy().into_owned()
    }
}

/// The marker is printed by the shell from an env var, so it never matches the typed command.
fn cmd(var_tag: &str, then: &str) -> String {
    if cfg!(windows) {
        format!("echo {var_tag}%FT_MARK%{var_tag}{then}\\r")
    } else {
        format!("echo {var_tag}${{FT_MARK}}{var_tag}{then}\\r")
    }
}

/// Shuts the sidecar down even when a test fails, so nothing is left running.
struct Shutdown(String);

impl Drop for Shutdown {
    fn drop(&mut self) {
        let _ = Command::new(OWNER)
            .args(["shutdown", &self.0])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn kill_owner(p: &mut Child) {
    #[cfg(unix)]
    {
        // Kill the owner's whole process group, like a crash of the hub tree.
        let _ = Command::new("kill")
            .args(["-9", "--", &format!("-{}", p.id())])
            .status();
    }
    #[cfg(windows)]
    {
        let _ = p.kill();
    }
    let _ = p.wait();
}

fn alive(pid: u32) -> bool {
    if cfg!(windows) {
        let out = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).contains(&pid.to_string())
    } else {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .unwrap()
            .success()
    }
}

fn owner(args: &[&str]) -> (bool, String) {
    let out = Command::new(OWNER).args(args).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout).into_owned();
    eprintln!(
        "owner {args:?}\n{s}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), s)
}

#[test]
fn pty_survives_owner_restart() {
    let s = sock("restart");
    let _guard = Shutdown(s.clone());
    let log = std::env::temp_dir().join(format!("ft-side-{}.log", std::process::id()));
    // While nobody is attached the shell keeps printing: the orphan phase.
    let orphan_then = if cfg!(windows) {
        " & ping -n 2 127.0.0.1 >NUL & echo O%FT_MARK%O"
    } else {
        "; sleep 1; echo O${FT_MARK}O"
    };
    let first = cmd("A", orphan_then);
    let mut hold = Command::new(OWNER);
    hold.args([
        "hold",
        &s,
        &first,
        "A42A",
        "--spawn",
        TERM,
        log.to_str().unwrap(),
    ])
    .stdout(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        hold.process_group(0);
    }
    let mut hold = hold.spawn().unwrap();
    let mut out = BufReader::new(hold.stdout.take().unwrap());
    let (mut term, mut sidecar, mut shell) = (String::new(), 0u32, 0u32);
    let mut line = String::new();
    loop {
        line.clear();
        assert!(out.read_line(&mut line).unwrap() > 0, "owner ended early");
        eprint!("hold: {line}");
        let l = line.trim();
        if let Some(v) = l.strip_prefix("TERM ") {
            term = v.into();
        } else if let Some(v) = l.strip_prefix("SIDECAR-PID ") {
            sidecar = v.parse().unwrap();
        } else if let Some(v) = l.strip_prefix("SHELL-PID ") {
            shell = v.parse().unwrap();
        } else if l.starts_with("MARK ") {
            assert_eq!(l, "MARK true");
            break;
        }
    }
    let t_kill = Instant::now();
    kill_owner(&mut hold);
    assert!(alive(sidecar), "sidecar died with its owner");
    assert!(alive(shell), "shell died with its owner");

    std::thread::sleep(Duration::from_millis(2500));
    let second = cmd("C", "");
    let (ok, text) = owner(&["attach", &s, &term, &second, "C42C"]);
    eprintln!(
        "re-attach {} ms after the kill",
        t_kill.elapsed().as_millis()
    );
    assert!(ok, "no new output after re-attach");
    let snap: Vec<&str> = text.lines().filter(|l| l.starts_with("SNAP|")).collect();
    assert!(
        snap.iter().any(|l| l.contains("A42A")),
        "snapshot lost pre-kill output"
    );
    assert!(
        snap.iter().any(|l| l.contains("O42O")),
        "snapshot lost orphan-time output"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("AFTER|") && l.contains("C42C"))
    );
    owner(&["shutdown", &s]);
}

#[test]
fn signin_card_success_and_failure() {
    let s = sock("signin");
    let _guard = Shutdown(s.clone());
    let mut side = Command::new(TERM)
        .arg(&s)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut l = String::new();
    BufReader::new(side.stdout.take().unwrap())
        .read_line(&mut l)
        .unwrap();
    let (ok, text) = owner(&["signin", &s, "paste code:", "ok-code\\r", "--", FAKE]);
    assert!(ok, "sign-in should exit 0");
    assert!(text.contains("CARD|Logged in."));
    assert!(text.contains("SIGNIN-EXIT 0"));
    let (ok, text) = owner(&["signin", &s, "paste code:", "bad\\r", "--", FAKE]);
    assert!(!ok);
    assert!(text.contains("SIGNIN-EXIT 1"));
    assert!(text.contains("Try again"));
    owner(&["shutdown", &s]);
    let _ = side.wait();
}

#[test]
fn orphan_timeout_closes_terminals() {
    let s = sock("orphan");
    let _guard = Shutdown(s.clone());
    let mut side = Command::new(TERM)
        .args([s.as_str(), "--orphan-secs", "1"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut l = String::new();
    BufReader::new(side.stdout.take().unwrap())
        .read_line(&mut l)
        .unwrap();
    let t0 = Instant::now();
    loop {
        if let Some(st) = side.try_wait().unwrap() {
            assert!(st.success());
            break;
        }
        assert!(
            t0.elapsed() < Duration::from_secs(10),
            "sidecar never timed out"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}
