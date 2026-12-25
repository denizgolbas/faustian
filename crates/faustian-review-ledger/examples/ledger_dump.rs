//! Prints what the reader makes of a ledger, as JSON: the other half of the cross-tests in
//! `hub/review-ledger/cross.test.js` (the Node writer writes, this reads).
//!
//! ```text
//! ledger_dump read <review root>/<project key>     the ledger of one project
//! ledger_dump segments <file>...                   segment files, numbered by their names
//! ledger_dump key <project root>                   the project's canonical root and key
//! ```
//!
//! Exit: 0 read (also read-only, also with a torn end), 1 damaged or unreadable, 2 usage.

use faustian_review_ledger::{
    Access, Body, Ledger, LedgerError, canonical_root, project_key, segment_number,
};
use serde_json::{Value, json};
use std::path::Path;
use std::process::ExitCode;

fn dump(ledger: &Ledger) -> Value {
    let entries: Vec<Value> = ledger
        .entries
        .iter()
        .map(|entry| {
            let mut out = json!({
                "seq": entry.seq,
                "t": entry.t,
                "segment": entry.segment,
                "offset": entry.offset,
            });
            match &entry.body {
                Body::Record(record) => {
                    out["kind"] = json!("record");
                    out["record"] = serde_json::to_value(record).unwrap_or(Value::Null);
                }
                Body::UnknownType { r#type, raw } => {
                    out["kind"] = json!("unknown");
                    out["type"] = json!(r#type);
                    out["raw"] = Value::Object(raw.clone());
                }
                Body::Newer { v, raw } => {
                    out["kind"] = json!("newer");
                    out["v"] = json!(v);
                    out["raw"] = Value::Object(raw.clone());
                }
            }
            out
        })
        .collect();
    let (access, v) = match ledger.access() {
        Access::ReadWrite => ("read-write", faustian_review_ledger::VERSION),
        Access::ReadOnly { v } => ("read-only", v),
    };
    json!({
        "access": access,
        "v": v,
        "formatV": ledger.format_v,
        "lastSeq": ledger.last_seq(),
        "torn": ledger.torn.map(|t| json!({"segment": t.segment, "offset": t.offset, "bytes": t.bytes})),
        "gaps": ledger.gaps,
        "segments": ledger.segments.iter().map(|s| json!({"number": s.number, "bytes": s.bytes, "validBytes": s.valid_bytes})).collect::<Vec<_>>(),
        "entries": entries,
    })
}

fn error(e: &LedgerError) -> Value {
    match e {
        LedgerError::Damaged {
            segment,
            line,
            offset,
            why,
        } => {
            json!({"error": {"kind": "damaged", "segment": segment, "line": line, "offset": offset, "why": why}})
        }
        other => json!({"error": {"kind": "other", "why": other.to_string()}}),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["read", dir] => Ledger::open(Path::new(dir)),
        ["segments", files @ ..] if !files.is_empty() => {
            let mut segments = Vec::new();
            for file in files {
                let name = Path::new(file)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let (Some(number), Ok(bytes)) = (segment_number(&name), std::fs::read(file)) else {
                    eprintln!("ledger_dump: {file}: not a readable segment file");
                    return ExitCode::from(2);
                };
                segments.push((number, bytes));
            }
            segments.sort_by_key(|(number, _)| *number);
            let borrowed: Vec<(u32, &[u8])> =
                segments.iter().map(|(n, b)| (*n, b.as_slice())).collect();
            Ledger::parse(None, &borrowed)
        }
        ["key", root] => match canonical_root(Path::new(root)) {
            Ok(root) => {
                println!("{}", json!({"root": root, "key": project_key(&root)}));
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("ledger_dump: {root}: {e}");
                return ExitCode::from(1);
            }
        },
        _ => {
            eprintln!(
                "usage: ledger_dump read <project dir> | segments <file>... | key <project root>"
            );
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(ledger) => {
            println!("{}", dump(&ledger));
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("{}", error(&e));
            eprintln!("ledger_dump: {e}");
            ExitCode::from(1)
        }
    }
}
