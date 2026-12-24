//! Reads `{kind, input}` (or `{fold: text}`) JSON lines on stdin and prints each answer on its own line.
//! Used by hub/item-run/differ.js to compare the Rust and JS sides on random input.
use faustian_item_run::{fold, resolve, Kind};
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("stdin");
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
            // JSON that serde does not take (a lone surrogate, 1e999): said, not a panic.
            println!("{{\"unreadable\":true}}");
            continue;
        };
        if let Some(text) = v.get("fold").and_then(|t| t.as_str()) {
            println!("{}", serde_json::json!(fold(text)));
            continue;
        }
        let kind = Kind::parse(v["kind"].as_str().unwrap_or("start")).unwrap_or(Kind::Start);
        println!("{}", resolve(kind, &v["input"]));
    }
}
