//! Reads `{kind, input}` JSON lines on stdin and prints each answer on its own line.
//! Used by hub/item-run/differ.js to compare the Rust and JS sides on random input.
use faustian_item_run::{resolve, Kind};
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("stdin");
        let v: serde_json::Value = serde_json::from_str(&line).expect("json line");
        let kind = Kind::parse(v["kind"].as_str().unwrap_or("start")).unwrap_or(Kind::Start);
        println!("{}", resolve(kind, &v["input"]));
    }
}
