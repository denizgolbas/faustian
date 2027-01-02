//! ED-S4-10: edits, selective undo and made-up log entries on `kod_text::Buffer` and on a bare
//! `kod_rope::Rope`. The body is `kod_text::fuzzing::run`, which the corpus test also runs on
//! stable Rust.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    kod_text::fuzzing::run(data);
});
