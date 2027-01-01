//! `cargo xtask schema [--check]`: generates the protocol code from `schema/` (plan/12 §6).
//! `cargo xtask feed …`: edits and re-signs the update feed and `keys.json` (`feed.rs`).
//!
//! Writes:
//! - `schema/ops.json`: every op of every area in one table; `welcome.schema` is its sha256.
//! - `crates/faustian-proto/src/generated/*.rs`: Rust types, the op table, the exit table and the
//!   validator tables (the checks themselves are `faustian-proto/src/validate.rs`).
//! - `schema/gen/proto.js`: the hub's JavaScript validators and a v2-shaped op table.
//! - `schema/gen/protocol.ts`: the phone's TypeScript types and the same validators.
//! - `schema/gen/protocol.md`: the tables for people and agents.
//! - a grants section at the end of the op table's Rust file, proto.js, protocol.ts and
//!   protocol.md, from `schema/hub/grants.json` (`grants.rs`).
//! - `schema/gen/review-ledger.js` and `crates/faustian-review-ledger/src/generated.rs`: the review
//!   ledger's constants, string shapes and field order (`ledger.rs`).
//! - then `schema/tests/golden.json` and `samples.json`, by `schema/tools/golden.js` with v2 at the
//!   commit the schema was exported from (`golden.rs`): a schema change without them is caught here,
//!   not only in CI.
//!
//! `cargo xtask bridge [--check]` does the same for the island bridge (`schema/island-bridge.json`,
//! `bridge.rs`).
//!
//! With `--check` nothing is written: it fails, naming the files, when any differs from what the
//! schema makes now (the CI drift check).

mod bridge;
mod feed;
mod gen_docs;
mod gen_rust;
mod gen_ts;
mod golden;
mod grants;
mod ir;
mod keymap;
mod ledger;
mod tokens;
mod vir;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["schema"] => run(false, true),
        ["schema", "--check"] => run(true, true),
        // The generated files only, not the golden cases (they need v2 and Node.js): for a
        // workflow that checks no more than its own generated file (review-ledger.yml).
        ["schema", "--check", "--no-golden"] => run(true, false),
        ["tokens"] => tokens::run(&repo(), false),
        ["tokens", "--check"] => tokens::run(&repo(), true),
        ["bridge"] => run_bridge(false),
        ["bridge", "--check"] => run_bridge(true),
        ["feed", rest @ ..] => feed::main(rest),
        ["keymap", rest @ ..] => keymap::main(&repo(), rest),
        _ => {
            eprintln!(
                "usage: cargo xtask schema [--check [--no-golden]] | cargo xtask tokens [--check] | cargo xtask bridge [--check] | cargo xtask feed … | cargo xtask keymap --vscode <dir>"
            );
            ExitCode::from(2)
        }
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits in the repository")
        .to_path_buf()
}

fn run(check: bool, golden: bool) -> ExitCode {
    let root = repo();
    let outputs = match generate(&root) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("schema: {e}");
            return ExitCode::from(1);
        }
    };
    let dirs = ["crates/faustian-proto/src/generated", "schema/gen"];
    // schema/gen also holds the bridge's table; it is `cargo xtask bridge`'s, not stale here.
    let code = write_or_check(&root, "schema", check, &outputs, &dirs, bridge::OUTPUTS);
    if code != ExitCode::SUCCESS || !golden {
        return code;
    }
    // The golden cases are made from the generated JavaScript checker, so they come after it.
    match golden::run(&root, check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn run_bridge(check: bool) -> ExitCode {
    let root = repo();
    let outputs = match bridge::generate(&root) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("bridge: {e}");
            return ExitCode::from(1);
        }
    };
    write_or_check(&root, "bridge", check, &outputs, &[], &[])
}

/// Writes `outputs` (or, with `check`, only compares them). A file in one of `dirs` that no
/// output names, and that is not in `others`, is drift too.
fn write_or_check(
    root: &Path,
    what: &str,
    check: bool,
    outputs: &[(String, String)],
    dirs: &[&str],
    others: &[&str],
) -> ExitCode {
    let mut stale = Vec::new();
    for (rel, text) in outputs {
        let path = root.join(rel);
        let now = std::fs::read_to_string(&path).ok();
        if now.as_deref() == Some(text.as_str()) {
            continue;
        }
        stale.push(rel.clone());
        if !check {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).expect("create output folder");
            }
            std::fs::write(&path, text).expect("write output");
        }
    }
    // A generated file nobody makes any more is drift too.
    for dir in dirs {
        if let Ok(list) = std::fs::read_dir(root.join(dir)) {
            for e in list.flatten() {
                let rel = format!("{dir}/{}", e.file_name().to_string_lossy());
                if !outputs.iter().any(|(r, _)| *r == rel) && !others.contains(&rel.as_str()) {
                    stale.push(format!("{rel} (no longer generated)"));
                    if !check {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }
    }
    if check {
        if stale.is_empty() {
            println!("{what}: {} generated files match schema/", outputs.len());
            ExitCode::SUCCESS
        } else {
            eprintln!("{what}: generated files differ from schema/ (run `cargo xtask {what}`):");
            for s in &stale {
                eprintln!("  {s}");
            }
            ExitCode::from(1)
        }
    } else {
        println!("{what}: {} files, {} changed", outputs.len(), stale.len());
        ExitCode::SUCCESS
    }
}

/// Every generated file, as (path from the repository root, contents).
fn generate(root: &Path) -> Result<Vec<(String, String)>, String> {
    let mut s = ir::load(&root.join("schema"))?;
    ir::link_unions(&mut s)?;
    let ops_json = gen_docs::ops_json(&s);
    let hash = gen_docs::sha256_hex(ops_json.as_bytes());
    let tables = vir::tables(&s);
    let mut out = vec![("schema/ops.json".to_string(), ops_json)];
    out.extend(gen_rust::files(&s, &hash, &tables)?);
    out.push(("schema/gen/proto.js".into(), gen_ts::js(&s, &hash, &tables)));
    out.push((
        "schema/gen/protocol.ts".into(),
        gen_ts::ts(&s, &hash, &tables)?,
    ));
    out.push((
        "schema/gen/protocol.md".into(),
        gen_docs::markdown(&s, &hash),
    ));
    grants::append(&grants::load(root, &s.ops)?, &mut out)?;
    out.extend(ledger::files(root)?);
    Ok(out)
}
