//! `t01-drive`: starts the demo app with `--automation`, runs the scenario, writes a report.
//!
//! ```text
//! t01-drive --app <binary> | --open-app <bundle.app>   (macOS: open -g -j -n, never in front)
//!           --out <dir> [--repeat N] [--mutate NAME --expect-red CHECK ...] [--app-arg ARG ...]
//! t01-drive --refusals --app <binary> --out <dir> [--mutate NAME --expect-red CHECK ...]
//! ```
//!
//! Exit 0 when every check passed (or, with `--mutate`, when every `--expect-red` check
//! failed and the report still lists every check); 1 otherwise; 2 on bad arguments.
//!
//! The app gets the runner's one-time token in its environment (`--app`) or, since macOS
//! `open` passes no environment, in an owner-only file in the scratch home that the app
//! deletes on reading (`--open-app`). Never on the command line.
//!
//! `--refusals` starts the app in ways it must refuse, before any window exists: a
//! non-loopback address, a runner that cannot show the token, no token, a home that is not a
//! scratch home, the real `~/.faustian`. Each must end the app with its exit code and reason.

use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use t01_driver::{
    client::{Listener, Scratch},
    proto::AUTH_ENV,
    scenario::{self, CHECKS, Check, Report},
};

/// The refusal checks of `--refusals`.
const REFUSALS: [&str; 5] = [
    "non-loopback address refused",
    "runner without the app's token refused",
    "no runner token refused",
    "not a scratch home refused",
    "real home refused",
];

struct Args {
    app: Option<PathBuf>,
    open_app: Option<PathBuf>,
    out: PathBuf,
    repeat: u32,
    mutate: Option<String>,
    expect_red: Vec<String>,
    app_args: Vec<String>,
    refusals: bool,
}

const USAGE: &str = "usage: t01-drive (--app BIN | --open-app BUNDLE.app) --out DIR [--repeat N] \
                     [--mutate NAME --expect-red CHECK ...] [--app-arg ARG ...]";

fn parse() -> Result<Args, String> {
    let mut a = Args {
        app: None,
        open_app: None,
        out: PathBuf::new(),
        repeat: 1,
        mutate: None,
        expect_red: vec![],
        app_args: vec![],
        refusals: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut v = || it.next().ok_or(format!("{k} needs a value"));
        match k.as_str() {
            "--app" => a.app = Some(v()?.into()),
            "--open-app" => a.open_app = Some(v()?.into()),
            "--out" => a.out = v()?.into(),
            "--repeat" => a.repeat = v()?.parse().map_err(|_| "--repeat N")?,
            "--mutate" => a.mutate = Some(v()?),
            "--expect-red" => {
                let c = v()?;
                if !CHECKS.contains(&c.as_str()) && !REFUSALS.contains(&c.as_str()) {
                    return Err(format!("no check named {c:?}"));
                }
                a.expect_red.push(c)
            }
            "--app-arg" => a.app_args.push(v()?),
            "--refusals" => a.refusals = true,
            _ => return Err(format!("unknown argument {k}")),
        }
    }
    if a.app.is_some() == a.open_app.is_some() {
        return Err("give exactly one of --app and --open-app".into());
    }
    if a.out.as_os_str().is_empty() || a.repeat == 0 {
        return Err("--out DIR is needed; --repeat must be at least 1".into());
    }
    if a.mutate.is_some() != !a.expect_red.is_empty() {
        return Err("--mutate and --expect-red go together".into());
    }
    if a.refusals && a.app.is_none() {
        return Err("--refusals needs --app (the app exits before any window)".into());
    }
    Ok(a)
}

/// The app process as the runner sees it.
enum App {
    /// Started by us: its exit status arrives on `done` (a thread waits on it).
    Child {
        pid: u32,
        done: Receiver<std::io::Result<ExitStatus>>,
        status: Option<ExitStatus>,
    },
    /// Started by macOS `open`: not our child; its pid comes with its hello.
    Opened { pid: Option<u32> },
}

impl App {
    /// Waits up to `limit` for the process to end; `Ok(description)` if it exited 0.
    fn exited(&mut self, limit: Duration) -> Result<String, String> {
        match self {
            App::Child { done, status, .. } => {
                if status.is_none() {
                    match done.recv_timeout(limit) {
                        Ok(Ok(s)) => *status = Some(s),
                        Ok(Err(e)) => return Err(format!("wait: {e}")),
                        Err(_) => return Err(format!("still running {limit:?} after quit")),
                    }
                }
                let s = status.expect("set");
                if s.success() {
                    Ok("the process exited 0".into())
                } else {
                    Err(format!("the process ended with {s}"))
                }
            }
            App::Opened { pid } => {
                let Some(pid) = *pid else {
                    return Err("no pid (the app never said hello)".into());
                };
                wait_gone(pid, limit)?;
                Ok("the process ended (an `open`ed app is not our child: no exit code)".into())
            }
        }
    }

    /// Ends the app if it is still there, so a run never leaves a window behind.
    fn end(&mut self) {
        let pid = match self {
            App::Child { pid, status, done } => {
                if status.is_some() || done.try_recv().is_ok() {
                    return;
                }
                *pid
            }
            App::Opened { pid: Some(pid) } => *pid,
            App::Opened { pid: None } => return,
        };
        kill(pid);
        if let App::Child { done, .. } = self {
            let _ = done.recv_timeout(Duration::from_secs(10));
        }
    }
}

fn kill(pid: u32) {
    #[cfg(windows)]
    let mut c = Command::new("taskkill");
    #[cfg(windows)]
    c.args(["/F", "/T", "/PID", &pid.to_string()]);
    #[cfg(not(windows))]
    let mut c = Command::new("kill");
    #[cfg(not(windows))]
    c.args(["-9", &pid.to_string()]);
    let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Blocks until process `pid` (not our child) is gone, up to `limit`: kqueue's NOTE_EXIT on
/// macOS, no polling.
#[cfg(target_os = "macos")]
fn wait_gone(pid: u32, limit: Duration) -> Result<(), String> {
    // SAFETY: plain kqueue calls on a descriptor we own and close.
    unsafe {
        let kq = libc::kqueue();
        if kq < 0 {
            return Err("kqueue failed".into());
        }
        let ev = libc::kevent {
            ident: pid as usize,
            filter: libc::EVFILT_PROC,
            flags: libc::EV_ADD | libc::EV_ONESHOT,
            fflags: libc::NOTE_EXIT,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        let mut out: libc::kevent = std::mem::zeroed();
        let ts = libc::timespec {
            tv_sec: limit.as_secs() as libc::time_t,
            tv_nsec: limit.subsec_nanos() as libc::c_long,
        };
        let n = libc::kevent(kq, &ev, 1, &mut out, 1, &ts);
        let err = std::io::Error::last_os_error();
        libc::close(kq);
        match n {
            // Already gone when we asked.
            _ if n < 0 && err.raw_os_error() == Some(libc::ESRCH) => Ok(()),
            n if n < 0 => Err(format!("kevent: {err}")),
            0 => Err(format!("still running {limit:?} after quit")),
            _ if out.flags & libc::EV_ERROR != 0 && out.data == libc::ESRCH as isize => Ok(()),
            _ => Ok(()),
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn wait_gone(_: u32, _: Duration) -> Result<(), String> {
    Err("`--open-app` is macOS only".into())
}

fn spawn(
    bin: &Path,
    args: &[String],
    token: &str,
    stderr: Stdio,
) -> std::io::Result<std::process::Child> {
    Command::new(bin)
        .args(args)
        .env(AUTH_ENV, token)
        .stderr(stderr)
        .spawn()
}

fn launch(a: &Args, app_args: &[String], scratch: &Scratch) -> std::io::Result<App> {
    if let Some(bin) = &a.app {
        let mut child = spawn(bin, app_args, &scratch.auth, Stdio::inherit())?;
        let pid = child.id();
        let (tx, done) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(child.wait());
        });
        return Ok(App::Child {
            pid,
            done,
            status: None,
        });
    }
    scratch.write_auth_file()?;
    // macOS (RULES.md UPDATE 2): background, hidden, new instance; the bundle is LSUIElement.
    let bundle = a.open_app.as_ref().expect("checked");
    let status = Command::new("open")
        .args(["-g", "-j", "-n", "-a"])
        .arg(bundle)
        .arg("--stdout")
        .arg(a.out.join("app-stdout.txt"))
        .arg("--stderr")
        .arg(a.out.join("app-stderr.txt"))
        .arg("--args")
        .args(app_args)
        .status()?;
    if !status.success() {
        return Err(std::io::Error::other(format!("open failed: {status}")));
    }
    Ok(App::Opened { pid: None })
}

fn one_run(a: &Args, i: u32) -> Result<Report, String> {
    let mut report = Report::new(a.mutate.clone());
    let started = Instant::now();
    let scratch = Scratch::new(&a.out).map_err(|e| format!("scratch home: {e}"))?;
    let listener = Listener::bind().map_err(|e| format!("bind: {e}"))?;
    let mut app_args = vec![
        "--automation".to_string(),
        listener.addr.to_string(),
        "--automation-home".into(),
        scratch.dir.to_string_lossy().into_owned(),
    ];
    if let Some(m) = &a.mutate {
        app_args.extend(["--mutate".into(), m.clone()]);
    }
    app_args.extend(a.app_args.iter().cloned());
    let mut app = launch(a, &app_args, &scratch).map_err(|e| format!("launch: {e}"))?;
    let accepted = listener.accept(&scratch, Duration::from_secs(120));
    let client = match accepted {
        Ok((client, hello, skipped)) => {
            if !skipped.is_empty() {
                eprintln!("t01-drive: skipped connections: {skipped:?}");
            }
            if let App::Opened { pid } = &mut app {
                *pid = Some(hello.pid);
            }
            report.numbers.connect_ms = started.elapsed().as_secs_f64() * 1e3;
            let ms = report.numbers.connect_ms;
            report.run("connect", |_| {
                Ok(format!(
                    "pid {} {}/{} after {ms:.0} ms",
                    hello.pid, hello.os, hello.arch
                ))
            });
            Some(client)
        }
        Err(e) => {
            report.run("connect", |_| Err(e.clone()));
            None
        }
    };
    if let Some(c) = &client {
        scenario::run(c, &mut report, started, &mut |limit| app.exited(limit));
    }
    report.fill_missing("not reached");
    app.end();
    let _ = std::fs::remove_dir_all(&scratch.dir);
    let path = a.out.join(if a.repeat > 1 {
        format!("report-{i}.json")
    } else {
        "report.json".into()
    });
    std::fs::write(&path, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(report)
}

#[derive(Serialize)]
struct Refusals {
    os: String,
    arch: String,
    mutate: Option<String>,
    checks: Vec<Check>,
}

/// Runs the app once with `args` and the runner token `token`, up to 20 s; returns its exit
/// code and what it wrote to stderr.
fn refused_run(
    bin: &Path,
    args: &[String],
    token: Option<&str>,
) -> Result<(Option<i32>, String), String> {
    let mut cmd = Command::new(bin);
    cmd.args(args).stdout(Stdio::null()).stderr(Stdio::piped());
    match token {
        Some(t) => cmd.env(AUTH_ENV, t),
        None => cmd.env_remove(AUTH_ENV),
    };
    let mut child = cmd.spawn().map_err(|e| format!("spawn: {e}"))?;
    let pid = child.id();
    let mut err = child.stderr.take().expect("piped");
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        let _ = err.read_to_string(&mut text);
        let _ = tx.send((child.wait().ok().and_then(|s| s.code()), text));
    });
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(r) => Ok(r),
        Err(_) => {
            kill(pid);
            let _ = rx.recv_timeout(Duration::from_secs(10));
            Err("the app was still running after 20 s".into())
        }
    }
}

fn refusals(a: &Args) -> Refusals {
    let bin = a.app.as_ref().expect("checked");
    let mut checks = vec![];
    let mutate: Vec<String> = a
        .mutate
        .iter()
        .flat_map(|m| ["--mutate".to_string(), m.clone()])
        .collect();
    let mut record = |name: &str, r: Result<String, String>, ms: f64| {
        let (pass, detail) = match r {
            Ok(d) => (true, d),
            Err(d) => (false, d),
        };
        println!(
            "{} {name} ({ms:.0} ms): {detail}",
            if pass { "PASS" } else { "FAIL" }
        );
        checks.push(Check {
            name: name.into(),
            pass,
            ms,
            detail,
        });
    };
    let expect = |got: Result<(Option<i32>, String), String>, code: i32, says: &str| {
        let (c, text) = got?;
        let text = text.trim().to_string();
        if c == Some(code) && text.contains(says) {
            Ok(format!("exit {code}: {text}"))
        } else {
            Err(format!(
                "want exit {code} saying {says:?}; got {c:?}: {text}"
            ))
        }
    };
    let args = |addr: String, home: &Path| -> Vec<String> {
        let mut v = vec![
            "--automation".into(),
            addr,
            "--automation-home".into(),
            home.to_string_lossy().into_owned(),
            "--hidden".into(),
        ];
        v.extend(mutate.iter().cloned());
        v
    };
    let t = Instant::now();
    let r = (|| {
        let s = Scratch::new(&a.out).map_err(|e| e.to_string())?;
        // Nobody accepts on it: with the rule off, the app connects and then waits in vain.
        let l = Listener::bind().map_err(|e| e.to_string())?;
        let addr = format!("0.0.0.0:{}", l.addr.port());
        let got = refused_run(bin, &args(addr, &s.dir), Some(&s.auth));
        let _ = std::fs::remove_dir_all(&s.dir);
        expect(got, 2, "only a loopback address")
    })();
    record(REFUSALS[0], r, t.elapsed().as_secs_f64() * 1e3);

    let t = Instant::now();
    let r = (|| {
        let s = Scratch::new(&a.out).map_err(|e| e.to_string())?;
        let l = Listener::bind().map_err(|e| e.to_string())?;
        let addr = l.addr.to_string();
        // The app holds a different token than the one this runner shows.
        let other = Scratch::new(&a.out).map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel();
        let accept_s = Scratch {
            dir: s.dir.clone(),
            token: s.token.clone(),
            auth: s.auth.clone(),
        };
        thread::spawn(move || {
            let r = l
                .accept(&accept_s, Duration::from_secs(20))
                .map(|(c, _, _)| {
                    // Whatever the runner asks, an app that refused answers nothing.
                    c.call("query", serde_json::json!({}), Duration::from_secs(10))
                        .map(|_| ())
                        .map_err(|e| e.code)
                });
            let _ = tx.send(r);
        });
        let got = refused_run(bin, &args(addr, &s.dir), Some(&other.auth));
        let served = rx.recv_timeout(Duration::from_secs(30));
        let _ = std::fs::remove_dir_all(&s.dir);
        let _ = std::fs::remove_dir_all(&other.dir);
        let d = expect(got, 3, "did not prove itself")?;
        match served {
            Ok(Ok(Err(code))) if code == "closed" => Ok(format!("{d}; the call got `closed`")),
            other => Err(format!("{d}; but the runner saw {other:?}")),
        }
    })();
    record(REFUSALS[1], r, t.elapsed().as_secs_f64() * 1e3);

    let t = Instant::now();
    let r = (|| {
        let s = Scratch::new(&a.out).map_err(|e| e.to_string())?;
        let got = refused_run(bin, &args("127.0.0.1:9".into(), &s.dir), None);
        let _ = std::fs::remove_dir_all(&s.dir);
        expect(got, 3, "no runner token")
    })();
    record(REFUSALS[2], r, t.elapsed().as_secs_f64() * 1e3);

    let t = Instant::now();
    let r = (|| {
        let dir = a.out.join("not-scratch");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let got = refused_run(
            bin,
            &args("127.0.0.1:9".into(), &dir),
            Some("0123456789abcdef0123"),
        );
        let _ = std::fs::remove_dir_all(&dir);
        expect(got, 3, "not a scratch home")
    })();
    record(REFUSALS[3], r, t.elapsed().as_secs_f64() * 1e3);

    let t = Instant::now();
    let r = (|| {
        // A fake user home whose .faustian has every scratch mark: still refused, as the
        // real one. HOME and USERPROFILE both point at it (Windows reads the latter).
        let home = a.out.join("fake-user");
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
        let s = Scratch::new(&home).map_err(|e| e.to_string())?;
        let real = home.join(".faustian");
        std::fs::rename(&s.dir, &real).map_err(|e| e.to_string())?;
        let cmd_args = args("127.0.0.1:9".into(), &real);
        let got = with_home(&home, || refused_run(bin, &cmd_args, Some(&s.auth)));
        let _ = std::fs::remove_dir_all(&home);
        expect(got, 3, "real ~/.faustian")
    })();
    record(REFUSALS[4], r, t.elapsed().as_secs_f64() * 1e3);

    Refusals {
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        mutate: a.mutate.clone(),
        checks,
    }
}

/// Runs `f` with HOME and USERPROFILE set to `home` for the child it starts.
fn with_home<T>(home: &Path, f: impl FnOnce() -> T) -> T {
    let saved: Vec<_> = ["HOME", "USERPROFILE"]
        .into_iter()
        .map(|k| (k, std::env::var_os(k)))
        .collect();
    // SAFETY: t01-drive runs the refusals one by one on its main thread; the threads it has
    // started read no environment.
    unsafe {
        std::env::set_var("HOME", home);
        std::env::set_var("USERPROFILE", home);
    }
    let r = f();
    for (k, v) in saved {
        // SAFETY: as above.
        unsafe {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
    r
}

fn main() -> ExitCode {
    let a = match parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("t01-drive: {e}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = std::fs::create_dir_all(&a.out) {
        eprintln!("t01-drive: {e}");
        return ExitCode::from(2);
    }
    if a.refusals {
        let r = refusals(&a);
        let path = a.out.join("refusals.json");
        if let Err(e) = std::fs::write(&path, serde_json::to_string_pretty(&r).unwrap()) {
            eprintln!("t01-drive: write {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
        let passed = r.checks.iter().filter(|c| c.pass).count();
        println!("refusals: {passed}/{} checks passed", REFUSALS.len());
        let ok = if a.mutate.is_some() {
            a.expect_red.iter().all(|name| {
                let red = r.checks.iter().any(|c| &c.name == name && !c.pass);
                println!(
                    "expect red {name:?}: {}",
                    if red {
                        "red (caught)"
                    } else {
                        "GREEN (missed)"
                    }
                );
                red
            })
        } else {
            passed == REFUSALS.len()
        };
        return if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let mut ok = true;
    for i in 1..=a.repeat {
        let report = match one_run(&a, i) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("t01-drive: run {i}: {e}");
                ok = false;
                continue;
            }
        };
        println!(
            "run {i}/{}: {}/{} checks passed",
            a.repeat,
            report.passed(),
            CHECKS.len()
        );
        if a.mutate.is_some() {
            for name in &a.expect_red {
                let red = report.check(name).is_some_and(|c| !c.pass);
                println!(
                    "expect red {name:?}: {}",
                    if red {
                        "red (caught)"
                    } else {
                        "GREEN (missed)"
                    }
                );
                ok &= red;
            }
            ok &= report.checks.len() == CHECKS.len();
        } else {
            ok &= report.all_pass();
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
