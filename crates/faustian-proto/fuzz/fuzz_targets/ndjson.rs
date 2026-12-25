//! Fuzz target for the NDJSON codec. Any bytes, cut into reads of a size the input picks:
//! - the decoder never panics, and gives the same results however the bytes are cut (but the
//!   `len` of a line refused before its newline, which is the bytes read so far);
//! - a fatal error comes once, and nothing after it;
//! - every message it reads is written back and read again as the same message, but one holding
//!   a value read as `Unknown` (a newer peer's word), which the writer refuses and leaves no
//!   bytes for;
//! - `detect` never panics on the first bytes.
#![no_main]

use faustian_proto::ndjson::{self, NdjsonDecoder};
use faustian_proto::{CodecError, Msg, detect};
use libfuzzer_sys::fuzz_target;

fn read(bytes: &[u8], step: usize, max_line: usize) -> Vec<Result<Msg, CodecError>> {
    let mut d = NdjsonDecoder::with_max_line(max_line);
    let mut out = Vec::new();
    for part in bytes.chunks(step) {
        d.push(part);
        while let Some(r) = d.next_msg() {
            out.push(r);
        }
    }
    out
}

/// `len` of TooLarge set aside: it is only a lower bound when the line ended later.
fn same_but_len(a: &[Result<Msg, CodecError>], b: &[Result<Msg, CodecError>]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| match (x, y) {
            (
                Err(CodecError::TooLarge { len: l1, max: m1 }),
                Err(CodecError::TooLarge { len: l2, max: m2 }),
            ) => m1 == m2 && *l1 > *m1 && *l2 > *m2,
            _ => x == y,
        })
}

fuzz_target!(|data: &[u8]| {
    let Some((&knobs, bytes)) = data.split_first() else {
        return;
    };
    let _ = detect(bytes);
    let step = 1 + (knobs & 0x0f) as usize;
    // A small line limit half the time, so the fuzzer reaches the over-limit paths.
    let max_line = if knobs & 0x10 != 0 {
        64
    } else {
        usize::MAX >> 1
    };
    let whole = read(bytes, bytes.len().max(1), max_line);
    let cut = read(bytes, step, max_line);
    assert!(
        same_but_len(&whole, &cut),
        "results depend on how the bytes are cut:\n{whole:?}\n{cut:?}"
    );
    if let Some(at) = whole
        .iter()
        .position(|r| matches!(r, Err(e) if e.is_fatal()))
    {
        assert_eq!(
            at,
            whole.len() - 1,
            "something was read after a fatal error"
        );
    }
    for m in whole.into_iter().flatten() {
        if m == Msg::Unknown {
            continue;
        }
        let mut line = Vec::new();
        match ndjson::encode(&m, &mut line) {
            Ok(()) => {}
            // A newer peer's word (a role, a code) is read as Unknown and never written back.
            Err(CodecError::NotSendable(_)) => {
                assert!(format!("{m:?}").contains("Unknown"), "not written: {m:?}");
                assert!(line.is_empty(), "half-written");
                continue;
            }
            Err(e) => panic!("a message read is a message written: {e}"),
        }
        assert_eq!(line.iter().filter(|b| **b == b'\n').count(), 1);
        let again = read(&line, line.len(), usize::MAX >> 1);
        assert_eq!(again, vec![Ok(m)], "a message changed on the way back");
    }
});
