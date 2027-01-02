//! `schema-compat` (plan/11 §4.2, CLI-1.19): what a new `schema/cli-output.v1.json` breaks of
//! the base one while `v` is the same. CI (schema.yml) runs it against the base branch's file:
//!
//! ```text
//! cargo run -p faustian-cli --example schema-compat -- <base.json> <new.json>
//! ```
//!
//! Exit 0: nothing breaks (or `v` changed: a major bump). Exit 1: each break on its own line.
//! Exit 2: wrong usage or a file that is not JSON.

#[path = "../tests/support/schema.rs"]
mod schema;

fn read(path: &str) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [base, new] = args.as_slice() else {
        eprintln!("usage: schema-compat <base.json> <new.json>");
        std::process::exit(2);
    };
    let (old, new_v) = match (read(base), read(new)) {
        (Ok(o), Ok(n)) => (o, n),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("schema-compat: {e}");
            std::process::exit(2);
        }
    };
    let breaks = schema::compat(&old, &new_v);
    if breaks.is_empty() {
        println!("schema-compat: {new} keeps every field and type of {base}");
        return;
    }
    eprintln!(
        "schema-compat: {new} breaks {base} while v stays the same (plan/11 §4.2: bump v instead):"
    );
    for b in &breaks {
        eprintln!("  {b}");
    }
    std::process::exit(1);
}
