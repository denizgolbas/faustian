//! `wbs-dumpcheck <envelope> --expect panic|native|hang [--forbid <text>]… [--symbol <name>]
//!               [--symbols-from <binary>]…`
//!
//! Checks one envelope **as it reached the endpoint** (`wbs-fake-sentry` saved its bytes):
//! - no forbidden text is anywhere in it — the envelope and item headers, the event, the
//!   minidump — as UTF-8 or as UTF-16LE;
//! - the event's kind is the expected one;
//! - for a panic: a message and a backtrace; with `--symbol`, that name is in the backtrace;
//! - for a minidump: it parses, and the marker function is where it should be — on top of the
//!   crashing thread for `native`, on top of some other thread for `hang`;
//! - with `--symbol`: after symbolication, that function name is in the stack holding the marker.
//!   The minidump was scrubbed, so its module paths no longer lead anywhere. `--symbols-from`
//!   names local binaries; a module whose **debug id** equals one of theirs is read from that
//!   binary (its PDB on Windows, its debug map or dSYM on macOS). This is how a symbol server
//!   finds files: by id, not by path.
//!
//! Prints one JSON summary line. Exit code 0 only if every check passed.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use minidump::{Minidump, MinidumpModule, MinidumpModuleList, Module};
use minidump_unwind::debuginfo::DebugInfoSymbolProvider;
use wbs_crash::{Kind, Report};

/// A marker function is at most this long; a frame inside the window counts as "in it".
const PROBE_SPAN: u64 = 256;

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

/// The message names a forbidden text by its place among the `--forbid` options, never by its
/// value: the checker's own output must not carry what it looks for.
fn forbid_check(what: &str, data: &[u8], forbidden: &[String]) -> Result<()> {
    for (n, f) in forbidden.iter().enumerate() {
        let n = n + 1;
        let utf16: Vec<u8> = f.encode_utf16().flat_map(u16::to_le_bytes).collect();
        ensure!(
            !contains(data, f.as_bytes()),
            "{what} contains forbidden text #{n} (UTF-8)"
        );
        ensure!(!contains(data, &utf16), "{what} contains forbidden text #{n} (UTF-16)");
    }
    Ok(())
}

/// Point every module whose debug id matches a local binary at that binary.
async fn modules_by_debug_id(
    modules: &MinidumpModuleList,
    local: &[PathBuf],
) -> Result<(MinidumpModuleList, Vec<String>)> {
    let mut ids = Vec::new();
    for path in local {
        let info = wholesym::SymbolManager::library_info_for_binary_at_path(path, None)
            .await
            .with_context(|| format!("read {}", path.display()))?;
        let id = info
            .debug_id
            .with_context(|| format!("{} has no debug id", path.display()))?;
        ids.push((id, path.clone()));
    }
    let mut matched = Vec::new();
    let list: Vec<MinidumpModule> = modules
        .iter()
        .cloned()
        .map(|mut m| {
            if let Some((_, path)) = ids.iter().find(|(id, _)| Some(*id) == m.debug_identifier()) {
                matched.push(format!(
                    "{} → {}",
                    m.debug_identifier()
                        .map(|d| d.breakpad().to_string())
                        .unwrap_or_default(),
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
                m.name = path.to_string_lossy().into_owned();
            }
            m
        })
        .collect();
    Ok((MinidumpModuleList::from_modules(list), matched))
}

async fn check_dump(
    bytes: &[u8],
    report: &Report,
    symbol: Option<&str>,
    local: &[PathBuf],
) -> Result<serde_json::Value> {
    let dump = Minidump::read(bytes).map_err(|e| anyhow::anyhow!("minidump does not parse: {e}"))?;
    let system = dump.get_stream::<minidump::MinidumpSystemInfo>()?;
    let modules = dump.get_stream::<minidump::MinidumpModuleList>()?;
    let (by_id, matched) = modules_by_debug_id(&modules, local).await?;
    if symbol.is_some() && !local.is_empty() {
        ensure!(
            !matched.is_empty(),
            "no module in the dump has the debug id of {local:?}"
        );
    }
    let provider = DebugInfoSymbolProvider::builder()
        .symbols(symbol.is_some())
        .build(&system, &by_id)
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
        "by_debug_id": matched,
        "marker_thread_frames": frames.len(),
        "marker_thread_symbols": names.iter().take(6).collect::<Vec<_>>(),
        "dump_bytes": bytes.len(),
    }))
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = PathBuf::from(
        args.first()
            .context("usage: wbs-dumpcheck <envelope> --expect <kind> …")?,
    );
    let mut expect = None;
    let mut forbidden = Vec::new();
    let mut symbol = None;
    let mut local = Vec::new();
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let v = it.next().with_context(|| format!("{a} needs a value"))?.clone();
        match a.as_str() {
            "--expect" => expect = Some(v),
            "--forbid" => forbidden.push(v),
            "--symbol" => symbol = Some(v),
            "--symbols-from" => local.push(PathBuf::from(v)),
            _ => bail!("unknown option {a}"),
        }
    }
    check(&file, expect.as_deref(), &forbidden, symbol.as_deref(), &local)
}

fn check(
    file: &Path,
    expect: Option<&str>,
    forbidden: &[String],
    symbol: Option<&str>,
    local: &[PathBuf],
) -> Result<()> {
    let raw = std::fs::read(file).with_context(|| format!("read {}", file.display()))?;
    let (_, items) = wbs_crash::envelope::parse(&raw)?;
    let event = items
        .iter()
        .find(|i| i.header["type"] == "event")
        .context("the envelope has no event")?;
    let dump = items.iter().find(|i| i.header["attachment_type"] == "event.minidump");
    forbid_check("the event", &event.payload, forbidden)?;
    if let Some(d) = dump {
        forbid_check("the minidump", &d.payload, forbidden)?;
    }
    forbid_check("the envelope", &raw, forbidden)?;

    let ev: serde_json::Value = serde_json::from_slice(&event.payload)?;
    let report: Report = serde_json::from_value(ev["extra"]["report"].clone()).context("extra.report")?;
    let kind = ev["tags"]["kind"].as_str().unwrap_or_default().to_string();
    ensure!(
        serde_json::to_value(report.kind)? == kind.as_str(),
        "the event's kind tag {kind:?} is not the report's"
    );
    if let Some(e) = expect {
        ensure!(kind == e, "expected a {e} report, found {kind}");
    }
    let mut summary = serde_json::json!({"kind": kind, "envelope_bytes": raw.len(),
        "items": items.len(), "backtrace_lines": report.backtrace.len(),
        "minidump_scrubbed": report.minidump_scrubbed});
    match report.kind {
        Kind::Panic => {
            ensure!(report.backtrace.len() > 3, "a panic report needs a backtrace");
            ensure!(report.message.is_some(), "a panic report needs a message");
            if let Some(sym) = symbol {
                ensure!(
                    report.backtrace.iter().any(|l| l.contains(sym)),
                    "symbol {sym:?} is not in the backtrace; it begins {:?}",
                    report.backtrace.iter().take(12).collect::<Vec<_>>()
                );
            }
        }
        Kind::Native | Kind::Hang => {
            let d = dump.context("the envelope carries no minidump")?;
            let rt = tokio::runtime::Builder::new_current_thread().build()?;
            summary["minidump"] = rt.block_on(check_dump(&d.payload, &report, symbol, local))?;
        }
    }
    println!("{summary}");
    Ok(())
}
