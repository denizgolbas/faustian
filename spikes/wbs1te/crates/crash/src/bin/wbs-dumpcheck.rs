//! `wbs-dumpcheck <crash-dir> --expect panic|native|hang [--forbid <text>]… [--symbol <name>]`
//!
//! Checks the newest report in `<crash-dir>`:
//! - the kind is the expected one;
//! - no forbidden text is in `report.json` or in the minidump (UTF-8 or UTF-16LE);
//! - for a minidump: it parses, and the marker function is where it should be — on top of the
//!   crashing thread for `native`, on top of some other thread for `hang`;
//! - with `--symbol`: after symbolication from the local binaries, that function name shows up
//!   in the stack that holds the marker.
//!
//! Prints one JSON summary line. Exit code 0 only if every check passed.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use minidump::Minidump;
use minidump_unwind::debuginfo::DebugInfoSymbolProvider;
use wbs_crash::{Kind, Report};

/// A marker function is at most this long; a frame inside the window counts as "in it".
const PROBE_SPAN: u64 = 256;

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

fn forbid_check(what: &str, data: &[u8], forbidden: &[String]) -> Result<()> {
    for f in forbidden {
        let utf16: Vec<u8> = f.encode_utf16().flat_map(u16::to_le_bytes).collect();
        ensure!(
            !contains(data, f.as_bytes()),
            "{what} contains the forbidden text {f:?} (UTF-8)"
        );
        ensure!(
            !contains(data, &utf16),
            "{what} contains the forbidden text {f:?} (UTF-16)"
        );
    }
    Ok(())
}

fn newest(dir: &Path) -> Result<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("read {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("report.json").exists())
        .collect();
    entries.sort();
    entries.pop().context("no report in the crash folder")
}

async fn check_dump(path: &Path, report: &Report, symbol: Option<&str>) -> Result<serde_json::Value> {
    let dump = Minidump::read_path(path).map_err(|e| anyhow::anyhow!("minidump does not parse: {e}"))?;
    let system = dump.get_stream::<minidump::MinidumpSystemInfo>()?;
    let modules = dump.get_stream::<minidump::MinidumpModuleList>()?;
    let provider = DebugInfoSymbolProvider::builder()
        .symbols(symbol.is_some())
        .build(&system, &modules)
        .await;
    let state = minidump_processor::process_minidump(&dump, &provider).await?;

    let probe = match report.kind {
        Kind::Hang => "hang_site",
        _ => "crash_site",
    };
    let addr = *report
        .probes
        .get(probe)
        .with_context(|| format!("no {probe} probe in the report"))?;
    let inside = |pc: u64| pc >= addr && pc < addr + PROBE_SPAN;
    let requesting = state.requesting_thread;
    // Which thread has the marker function as its innermost frame?
    let holder = state
        .threads
        .iter()
        .position(|t| t.frames.first().is_some_and(|f| inside(f.instruction)));
    let holder = holder.with_context(|| format!("no thread is inside {probe} (0x{addr:x})"))?;
    match report.kind {
        Kind::Native => ensure!(
            Some(holder) == requesting,
            "the crashing thread is not the one in {probe}"
        ),
        Kind::Hang => ensure!(Some(holder) != requesting, "the hung thread must not be the watchdog"),
        Kind::Panic => {}
    }
    let frames = &state.threads[holder].frames;
    let names: Vec<String> = frames.iter().filter_map(|f| f.function_name.clone()).collect();
    if let Some(sym) = symbol {
        ensure!(
            names.iter().any(|n| n.contains(sym)),
            "symbol {sym:?} is not in the stack; got {names:?}"
        );
    }
    Ok(serde_json::json!({
        "os": state.system_info.os.to_string(),
        "cpu": state.system_info.cpu.to_string(),
        "reason": state.exception_info.as_ref().map(|e| e.reason.to_string()),
        "threads": state.threads.len(),
        "modules": modules.iter().count(),
        "marker_thread_frames": frames.len(),
        "marker_thread_symbols": names.iter().take(6).collect::<Vec<_>>(),
        "dump_bytes": std::fs::metadata(path)?.len(),
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(
        args.first()
            .context("usage: wbs-dumpcheck <crash-dir> --expect <kind> …")?,
    );
    let mut expect = None;
    let mut forbidden = Vec::new();
    let mut symbol = None;
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let v = it.next().with_context(|| format!("{a} needs a value"))?.clone();
        match a.as_str() {
            "--expect" => expect = Some(v),
            "--forbid" => forbidden.push(v),
            "--symbol" => symbol = Some(v),
            _ => bail!("unknown option {a}"),
        }
    }
    let folder = newest(&dir)?;
    let raw = std::fs::read(folder.join("report.json"))?;
    forbid_check("report.json", &raw, &forbidden)?;
    let report: Report = serde_json::from_slice(&raw)?;
    let kind = serde_json::to_value(report.kind)?
        .as_str()
        .unwrap_or_default()
        .to_string();
    if let Some(e) = &expect {
        ensure!(&kind == e, "expected a {e} report, found {kind}");
    }
    let mut summary = serde_json::json!({"kind": kind, "report_bytes": raw.len(),
        "backtrace_lines": report.backtrace.len(), "minidump_scrubbed": report.minidump_scrubbed});
    match report.kind {
        Kind::Panic => {
            ensure!(report.backtrace.len() > 3, "a panic report needs a backtrace");
            ensure!(report.message.is_some(), "a panic report needs a message");
        }
        Kind::Native | Kind::Hang => {
            let name = report.minidump.as_deref().context("the report names no minidump")?;
            let path = folder.join(name);
            forbid_check("minidump", &std::fs::read(&path)?, &forbidden)?;
            let rt = tokio::runtime::Builder::new_current_thread().build()?;
            summary["minidump"] = rt.block_on(check_dump(&path, &report, symbol.as_deref()))?;
        }
    }
    println!("{summary}");
    Ok(())
}
