//! Writes seed inputs for the fuzz targets (crates/faustian-proto/fuzz) from
//! schema/tests/samples.json, so the fuzzers start from real messages and reach the round-trip
//! checks at once:
//!
//!   cargo run -p faustian-proto --example fuzz_seeds -- crates/faustian-proto/fuzz/corpus
//!
//! Each input is a knob byte (the read size, whether the magic is put in front, the limits; see
//! the targets) and the bytes: one message, then all of them, as NDJSON lines and as frames. The
//! inputs that once crashed a target (fuzz/regressions/<target>/) are copied in as well.

use faustian_proto::frame::{self, Frame};
use faustian_proto::{Msg, ndjson};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: fuzz_seeds <corpus dir>"),
    );
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schema/tests/samples.json"
    ))?;
    let v: Value = serde_json::from_str(&text).expect("samples.json");
    let msgs: Vec<Msg> = v["types"]["Msg"]
        .as_array()
        .expect("types.Msg")
        .iter()
        .map(|m| serde_json::from_value(m.clone()).expect("a sample message"))
        .collect();
    let mut frames: Vec<Frame> = msgs.iter().cloned().map(Frame::Msg).collect();
    let header: Map<String, Value> = json!({"t": "chunk", "id": 4, "n": 1, "of": 2})
        .as_object()
        .cloned()
        .unwrap_or_default();
    frames.push(Frame::Bin {
        header,
        body: b"raw bytes".to_vec(),
    });
    frames.push(Frame::Ping(1));
    frames.push(Frame::Pong(1));

    let lines_dir = dir.join("ndjson");
    let frames_dir = dir.join("frame");
    std::fs::create_dir_all(&lines_dir)?;
    std::fs::create_dir_all(&frames_dir)?;
    let mut all_lines = vec![0x00];
    for (i, m) in msgs.iter().enumerate() {
        let mut one = vec![(i % 16) as u8];
        ndjson::encode(m, &mut one).expect("encode");
        ndjson::encode(m, &mut all_lines).expect("encode");
        std::fs::write(lines_dir.join(format!("seed-{i:02}")), one)?;
    }
    std::fs::write(lines_dir.join("seed-all"), &all_lines)?;
    // 0x10: the target puts the magic in front.
    let mut all_frames = vec![0x10];
    for (i, f) in frames.iter().enumerate() {
        let mut one = vec![0x10 | (i % 16) as u8];
        frame::encode(f, &mut one).expect("encode");
        frame::encode(f, &mut all_frames).expect("encode");
        std::fs::write(frames_dir.join(format!("seed-{i:02}")), one)?;
    }
    std::fs::write(frames_dir.join("seed-all"), &all_frames)?;
    let mut regressions = 0;
    for target in ["ndjson", "frame"] {
        let from =
            PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/fuzz/regressions")).join(target);
        for entry in std::fs::read_dir(&from)? {
            let path = entry?.path();
            let name = path
                .file_name()
                .expect("a file name")
                .to_string_lossy()
                .into_owned();
            std::fs::copy(&path, dir.join(target).join(format!("regression-{name}")))?;
            regressions += 1;
        }
    }
    println!(
        "{} NDJSON seeds, {} frame seeds, {regressions} regression inputs in {}",
        msgs.len() + 1,
        frames.len() + 1,
        dir.display()
    );
    Ok(())
}
