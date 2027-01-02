//! Prints the registry as `faustian ui actions --json` does. After a deliberate change to the
//! table: `cargo run -q -p fa-actions --example dump > crates/fa-actions/tests/golden/actions.json`.

fn main() {
    let text = serde_json::to_string_pretty(&fa_actions::dump()).expect("the dump serialises");
    println!("{text}");
}
