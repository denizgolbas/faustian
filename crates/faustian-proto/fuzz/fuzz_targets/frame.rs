//! Fuzz target for the framed codec. Any bytes (after the magic, or not, as the input picks), cut
//! into reads of a size the input picks:
//! - the decoder never panics, and gives the same results however the bytes are cut;
//! - a fatal error comes once, and nothing after it;
//! - every frame it reads (but an unknown kind, or a message holding a value read as `Unknown`,
//!   which the writer refuses and leaves no bytes for) is written back and read again as the same
//!   frame;
//! - `detect` never panics on the first bytes.
#![no_main]

use faustian_proto::frame::{self, FrameDecoder};
use faustian_proto::{CodecError, Frame, Msg, detect};
use libfuzzer_sys::fuzz_target;

fn read(
    bytes: &[u8],
    step: usize,
    decoder: impl Fn() -> FrameDecoder,
) -> Vec<Result<Frame, CodecError>> {
    let mut d = decoder();
    let mut out = Vec::new();
    for part in bytes.chunks(step) {
        d.push(part);
        while let Some(r) = d.next_frame() {
            out.push(r);
        }
    }
    out
}

fuzz_target!(|data: &[u8]| {
    let Some((&knobs, rest)) = data.split_first() else {
        return;
    };
    let step = 1 + (knobs & 0x0f) as usize;
    // Half the time the magic is put in front, so the fuzzer gets past it at once; the other
    // half the input must bring it (or be refused).
    let mut bytes = Vec::with_capacity(rest.len() + 4);
    if knobs & 0x10 != 0 {
        bytes.extend_from_slice(frame::magic());
    }
    bytes.extend_from_slice(rest);
    let _ = detect(&bytes);
    // A small frame limit sometimes, so the fuzzer reaches the over-limit path.
    let max = if knobs & 0x20 != 0 { 64 } else { 1 << 24 };
    let decoder = || FrameDecoder::new().with_max_frame(max);
    let whole = read(&bytes, bytes.len().max(1), decoder);
    let cut = read(&bytes, step, decoder);
    assert_eq!(whole, cut, "results depend on how the bytes are cut");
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
    for f in whole.into_iter().flatten() {
        if matches!(f, Frame::Unknown { .. } | Frame::Msg(Msg::Unknown)) {
            continue;
        }
        let mut out = Vec::new();
        match frame::encode(&f, &mut out) {
            Ok(()) => {}
            // A newer peer's word (a role, a code) is read as Unknown and never written back.
            Err(CodecError::NotSendable(_)) => {
                assert!(format!("{f:?}").contains("Unknown"), "not written: {f:?}");
                assert!(out.is_empty(), "half-written");
                continue;
            }
            Err(e) => panic!("a frame read is a frame written: {e}"),
        }
        let again = read(&out, out.len(), FrameDecoder::without_magic);
        assert_eq!(again, vec![Ok(f)], "a frame changed on the way back");
    }
});
