//! Outside probe used by bench/v2/bench.mjs (and by hand), so v2 and v3 memory, CPU and wakeups
//! are read by the same code.
//!
//!   fbench-probe tree <pid> [--exclude p,q]            JSON: pids and summed memory of the tree
//!   fbench-probe idle <pid> <seconds> [--exclude p,q]  JSON: CPU % of one core and wakeups/s of the tree
//! `--exclude` leaves those pids and their descendants out (the agents, for the editor's share).
//!   fbench-probe start <pid>            JSON: process start time, Unix µs

use faustian_bench::sample;
use serde_json::json;
use std::process::ExitCode;
use std::time::{Duration, Instant};

fn pid(a: Option<&String>) -> Option<u32> {
    a?.parse().ok()
}

/// The tree of `root` without the pids after `--exclude` (comma-separated) and their descendants.
fn tree_without(root: u32, args: &[String]) -> Vec<u32> {
    let procs = sample::all_procs();
    let skip: Vec<u32> = args
        .iter()
        .position(|a| a == "--exclude")
        .and_then(|i| args.get(i + 1))
        .map(|v| v.split(',').filter_map(|p| p.parse().ok()).collect())
        .unwrap_or_default();
    let skip: Vec<u32> = skip
        .iter()
        .flat_map(|&p| sample::tree_of(&procs, p))
        .collect();
    sample::tree_of(&procs, root)
        .into_iter()
        .filter(|p| !skip.contains(p))
        .collect()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = match args.first().map(String::as_str) {
        Some("tree") => pid(args.get(1)).map(|p| {
            let pids = tree_without(p, &args);
            let per: Vec<_> = pids.iter().map(|&q| json!({ "pid": q, "mem": sample::usage(q).map(|u| u.mem) })).collect();
            json!({ "root": p, "procs": per, "mem_mb": sample::usage_sum(&pids).mem as f64 / (1u64 << 20) as f64 })
        }),
        Some("idle") => pid(args.get(1)).map(|p| {
            // The same two snapshots serve the kept tree and the whole tree, so they compare.
            let secs: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10.0);
            let pids = tree_without(p, &args);
            let all = sample::tree(p);
            let (k0, a0, t0) = (sample::usage_sum(&pids), sample::usage_sum(&all), Instant::now());
            std::thread::sleep(Duration::from_secs_f64(secs));
            let (k1, a1) = (sample::usage_sum(&pids), sample::usage_sum(&all));
            let s = t0.elapsed().as_secs_f64();
            let cpu = |a: u64, b: u64| b.saturating_sub(a) as f64 / 1e9 / s * 100.0;
            let rate = |a: u64, b: u64| b.saturating_sub(a) as f64 / s;
            json!({
                "root": p, "procs": pids.len(), "seconds": s,
                "cpu_pct": cpu(k0.cpu_ns, k1.cpu_ns),
                "wakeups_per_s": rate(k0.wakeups, k1.wakeups),
                "mem_mb": k1.mem as f64 / (1u64 << 20) as f64,
                "all_procs": all.len(),
                "all_cpu_pct": cpu(a0.cpu_ns, a1.cpu_ns),
                "all_wakeups_per_s": rate(a0.wakeups, a1.wakeups),
            })
        }),
        Some("start") => pid(args.get(1)).and_then(|p| sample::start_time_us(p).map(|us| json!({ "pid": p, "start_us": us }))),
        _ => None,
    };
    match out {
        Some(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        None => {
            eprintln!(
                "usage: fbench-probe tree <pid> [--exclude p,q] | idle <pid> <seconds> [--exclude p,q] | start <pid>"
            );
            ExitCode::from(2)
        }
    }
}
