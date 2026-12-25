//! `t01-drive`: starts the demo app with `--automation`, runs the scenario, writes a report.
//!
//! ```text
//! t01-drive --app <binary> | --open-app <bundle.app>   (macOS: open -g -j -n, never in front)
//!           --out <dir> [--repeat N] [--mutate NAME --expect-red CHECK ...] [--app-arg ARG ...]
//! ```
//!
//! Exit 0 when every check passed (or, with `--mutate`, when every `--expect-red` check
//! failed and the report still lists every check); 1 otherwise; 2 on bad arguments.

use std::{
    path::PathBuf,
    process::{Child, Command, ExitCode},
    time::{Duration, Instant},
};

use t01_driver::{
    client::{Listener, Scratch},
    scenario::{self, CHECKS, Report},
};

struct Args {
    app: Option<PathBuf>,
    open_app: Option<PathBuf>,
    out: PathBuf,
    repeat: u32,
    mutate: Option<String>,
    expect_red: Vec<String>,
    app_args: Vec<String>,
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
                if !CHECKS.contains(&c.as_str()) {
                    return Err(format!("no check named {c:?}"));
                }
                a.expect_red.push(c)
            }
            "--app-arg" => a.app_args.push(v()?),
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
    Ok(a)
}

fn launch(a: &Args, app_args: &[String]) -> std::io::Result<Option<Child>> {
    if let Some(bin) = &a.app {
        return Command::new(bin).args(app_args).spawn().map(Some);
    }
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
    Ok(None)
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
    let mut child = launch(a, &app_args).map_err(|e| format!("launch: {e}"))?;
    let accepted = listener.accept(&scratch, Duration::from_secs(120));
    let client = match accepted {
        Ok((client, hello)) => {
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
        scenario::run(c, &mut report, started);
    }
    report.fill_missing("not reached");
    if let Some(ch) = child.as_mut() {
        // The app exits on `quit`; if it did not, end it so the run never leaves a window.
        match ch.try_wait() {
            Ok(Some(_)) => {}
            _ => {
                if report.check("quit").is_some_and(|q| q.pass) {
                    let _ = ch.wait();
                } else {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
            }
        }
    }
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
