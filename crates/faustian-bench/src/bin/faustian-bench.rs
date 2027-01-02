//! `faustian-bench --bench <scenario> [--bench-out result.json] [--runs N] [--quick]`
//!
//! Stand-in for the product binary's bench switch until the app exists; the app keeps the same
//! flags. Its own name, not `faustian`: that is the CLI's (faustian-cli), and two binaries of one
//! name in the workspace clash in the target folder. Exit code: 0 all gates met (or none), 1 a gate missed, 2 the scenario could not run.

use faustian_bench::scenarios::{self, Opts};
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!(
        "usage: faustian-bench --bench <scenario|all> [--bench-out FILE] [--runs N] [--quick] [--data-dir DIR] [--big-log-bytes N]\n\
         scenarios: {}\nby name only (show a window, GitHub-hosted runner only): {}\nlater (need the window): {}",
        scenarios::READY.join(", "),
        scenarios::WINDOWED.join(", "),
        scenarios::LATER.join(", ")
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--bench-child") {
        return match (args.get(1).map(String::as_str), args.get(2)) {
            (Some("start"), Some(layout)) => match scenarios::child_start(layout.as_ref()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("bench child: {e}");
                    ExitCode::from(2)
                }
            },
            _ => usage(),
        };
    }
    let (mut scenario, mut out, mut o) = (None, None, Opts::default());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--bench" => scenario = it.next().cloned(),
            "--bench-out" => out = it.next().cloned(),
            "--runs" => o.runs = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--quick" => o.quick = true,
            "--data-dir" => o.data_dir = it.next().map(Into::into).unwrap_or(o.data_dir),
            "--big-log-bytes" => {
                o.big_log_bytes = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(o.big_log_bytes)
            }
            _ => return usage(),
        }
    }
    let Some(scenario) = scenario else {
        return usage();
    };
    let names: Vec<&str> = if scenario == "all" {
        scenarios::READY.to_vec()
    } else {
        vec![scenario.as_str()]
    };
    let mut results = Vec::new();
    for n in names {
        match scenarios::run(n, &o) {
            Ok(r) => {
                for m in &r.metrics {
                    let gate = match (m.gate, m.pass) {
                        (Some(g), Some(p)) => {
                            format!("  gate {g} {}", if p { "ok" } else { "MISSED" })
                        }
                        _ => String::new(),
                    };
                    eprintln!(
                        "{n:12} {:26} {:>4} p50 {:>10.3} p95 {:>10.3} max {:>10.3} {}{gate}",
                        m.id, m.budget, m.p50, m.p95, m.max, m.unit
                    );
                }
                results.push(r);
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        }
    }
    let json = if results.len() == 1 {
        serde_json::to_string_pretty(&results[0])
    } else {
        serde_json::to_string_pretty(&results)
    }
    .expect("serialisable");
    match out {
        Some(f) => {
            if let Err(e) = std::fs::write(&f, json + "\n") {
                eprintln!("{f}: {e}");
                return ExitCode::from(2);
            }
        }
        None => println!("{json}"),
    }
    if results.iter().all(|r| r.passed()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
