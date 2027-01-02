//! z68jk3 (ED-S4-14): the core's share of B4a, B5, B12 and B20–B23 (`kod_bench::budgets`).
//!
//!     cargo run --release -p kod_bench --example budgets -- <dir> [b4a,b5,b12,b20,b21,b22,b23]
//!
//! Each probe runs in a child process of its own, so no probe inherits another's memory or warm
//! allocator. `<dir>` holds B12's 50 MB file while it runs. One JSON line per probe:
//! `{"probe", "samples", "min_ms", "p50_ms", "p95_ms", "max_ms", "mem_metric", ...extra}`.
//! None of these is a whole budget: the core has no window (see the module docs).

use std::path::Path;
use std::process::Command;

use kod_bench::budgets::{self, Probe};

const ALL: &str = "b4a,b5,b12,b20,b21,b22,b23";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, dir, probe] if cmd == "child" => child(Path::new(dir), probe),
        [dir, rest @ ..] => {
            let probes = rest.first().map_or(ALL, String::as_str);
            parent(Path::new(dir), probes);
        }
        _ => {
            eprintln!("usage: budgets <dir> [{ALL}]");
            std::process::exit(2);
        }
    }
}

fn parent(dir: &Path, probes: &str) {
    std::fs::create_dir_all(dir).expect("dir");
    let me = std::env::current_exe().expect("own path");
    for probe in probes.split(',') {
        let out = Command::new(&me)
            .args(["child", dir.to_str().expect("UTF-8 path"), probe])
            .output()
            .expect("child");
        assert!(out.status.success(), "probe {probe} failed: {out:?}");
        print!("{}", String::from_utf8_lossy(&out.stdout));
    }
}

fn child(dir: &Path, probe: &str) {
    let result = match probe {
        "b4a" => budgets::typing(1_000),
        "b5" => budgets::typing(budgets::BIG_LINES),
        "b12" => {
            let path = dir.join("b12-50mb.ts");
            std::fs::write(&path, budgets::b12_text()).expect("write");
            let p = budgets::open_highlighted(&path);
            std::fs::remove_file(&path).ok();
            p
        }
        "b20" => budgets::hunk_bookkeeping(),
        "b21" => budgets::full_diff(),
        "b22" => {
            let texts: Vec<_> = (0..budgets::REVIEW_FILES)
                .map(budgets::review_file)
                .collect();
            budgets::review_all(&texts)
        }
        "b23" => budgets::acp_edit_to_hunk(),
        other => panic!("unknown probe {other}"),
    };
    println!("{}", json(probe, &result));
}

fn json(probe: &str, p: &Probe) -> String {
    let (min, p50, p95, max) = budgets::stats(&p.samples);
    let mut s = format!(
        "{{\"probe\":\"{probe}\",\"samples\":{},\"min_ms\":{min:.4},\"p50_ms\":{p50:.4},\"p95_ms\":{p95:.4},\"max_ms\":{max:.4},\"mem_metric\":\"{}\"",
        p.samples.len(),
        kod_bench::mem::metric()
    );
    for (k, v) in &p.extra {
        s.push_str(&format!(",\"{k}\":{v:.4}"));
    }
    s.push('}');
    s
}
