//! v2's line reader (`remote/lines.js` `lineReader`), as data: for each case of
//! `testing/oracle/golden/units/remote-lines.json`, [`NdjsonDecoder`] reads the same lines from
//! the same chunks and refuses the same ones as v2 did (its `v2` column, filled by
//! `testing/oracle/units-golden.js`; this test never runs v2), but for the cases listed as
//! diverging, which give theirs (`hub`) and differ from v2's.

use faustian_proto::NdjsonDecoder;
use serde_json::{Value, json};

/// The lines read from `chunks` with a line limit of `limit` bytes (0: the protocol's), and
/// what each chunk gave: false once the decoder refused what waits for a line's end.
fn read(chunks: &[Value], limit: usize) -> Value {
    let mut d = if limit == 0 {
        NdjsonDecoder::new()
    } else {
        NdjsonDecoder::with_max_line(limit)
    };
    let (mut lines, mut ok) = (Vec::new(), Vec::new());
    for c in chunks {
        let bytes: Vec<u8> = match c.as_str() {
            Some(s) => s.as_bytes().to_vec(),
            None => c["bytes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b.as_u64().unwrap() as u8)
                .collect(),
        };
        d.push(&bytes);
        let mut fine = !d.is_closed();
        while let Some(line) = d.next_line() {
            match line {
                Ok(l) => lines.push(String::from_utf8(l.to_vec()).unwrap()),
                Err(_) => fine = false,
            }
        }
        ok.push(fine);
    }
    json!({"lines": lines, "ok": ok})
}

#[test]
fn lines_are_read_from_chunks_as_in_v2() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testing/oracle");
    let file = |p: &str| -> Value {
        serde_json::from_slice(&std::fs::read(root.join(p)).unwrap()).unwrap()
    };
    let golden = file("golden/units/remote-lines.json");
    assert_eq!(golden["v2_commit"], file("units.json")["v2_commit"]);
    let cases = golden["cases"].as_array().unwrap();
    assert!(cases.len() >= 10, "{}", cases.len());
    for c in cases {
        let name = c["name"].as_str().unwrap();
        let v2 = c
            .get("v2")
            .unwrap_or_else(|| panic!("{name}: no v2 column; run testing/oracle/units-golden.js"));
        let args = c["in"].as_array().unwrap();
        let got = read(
            args[0].as_array().unwrap(),
            args[1].as_u64().unwrap() as usize,
        );
        if c.get("diverges").is_some() {
            assert_eq!(got, c["hub"], "{name}: the hub's, listed");
            assert_ne!(&got, v2, "{name}: listed as diverging, but v2's");
        } else {
            assert!(c.get("hub").is_none(), "{name}");
            assert_eq!(&got, v2, "{name}: the hub's, v2's");
        }
    }
}
