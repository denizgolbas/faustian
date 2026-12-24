//! ED-S4-10: the `rope_edits` fuzz target's checked-in corpus, replayed on stable Rust.
//!
//! The fuzzer itself needs nightly and runs in one CI job on Linux. This test runs the same
//! function over the same inputs on every OS the workspace is tested on, so a corpus entry that
//! once found a bug keeps guarding against it everywhere. It also feeds the function a few
//! thousand made-up inputs, as a cheap fuzz run without the fuzzer.

use std::path::PathBuf;

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/corpus/rope_edits")
}

#[test]
fn the_checked_in_corpus_passes() {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(corpus_dir())
        .expect("the corpus directory is checked in")
        .map(|entry| entry.expect("a readable directory entry").path())
        .filter(|path| path.is_file())
        .collect();
    entries.sort();
    assert!(
        entries.len() >= 20,
        "the corpus has only {} entries",
        entries.len()
    );
    let mut bytes = 0;
    for path in &entries {
        let data = std::fs::read(path).expect("a readable corpus entry");
        bytes += data.len();
        kod_text::fuzzing::run(&data);
    }
    println!("corpus: {} entries, {bytes} bytes", entries.len());
}

/// xorshift64*: made-up inputs that are the same on every machine.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

#[test]
fn made_up_inputs_pass() {
    let cases = std::env::var("KOD_TEXT_CASES_X")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        * 3_000;
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for _ in 0..cases {
        let len = (random.next() % 300) as usize;
        let data: Vec<u8> = (0..len).map(|_| (random.next() >> 32) as u8).collect();
        kod_text::fuzzing::run(&data);
    }
}
