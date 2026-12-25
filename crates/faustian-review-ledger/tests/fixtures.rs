//! The reader against the fixtures the Node writer made (schema/tests/review-ledger, written by
//! hub/review-ledger/tools/fixtures.js; CI checks they are what the writer makes today):
//! golden records (JS writes, Rust reads), the torn-line corpus, newer versions, string shapes.

use faustian_review_ledger::format::{check_shapes, fits};
use faustian_review_ledger::generated::{FORMATS, SHAPES, TYPES};
use faustian_review_ledger::{
    Access, BlobRef, Body, ChangeSetId, ContentHash, HunkId, Ledger, LedgerError, LedgerRecord,
    RelPath, Sha256, segment_number,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/tests/review-ledger")
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Numbers compared as JSON readers see them: 1 and 1.0 are the same number.
fn numbers(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(a) => Value::Array(a.iter().map(numbers).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), numbers(x))).collect()),
        _ => v.clone(),
    }
}

fn kind(body: &Body) -> &'static str {
    match body {
        Body::Record(_) => "record",
        Body::UnknownType { .. } => "unknown",
        Body::Newer { .. } => "newer",
    }
}

fn golden_dir() -> (PathBuf, Value) {
    let expect = read_json(&fixtures().join("golden/expect.json"));
    let key = expect["key"].as_str().expect("key").to_string();
    (fixtures().join("golden/review").join(key), expect)
}

#[test]
fn golden_records_written_by_the_node_writer_read_back_the_same() {
    let (dir, expect) = golden_dir();
    let ledger = Ledger::open(&dir).expect("the golden ledger reads");
    let records = expect["records"].as_array().expect("records");
    assert!(
        records.len() >= 25,
        "the golden ledger has every record type"
    );
    assert_eq!(ledger.entries.len(), records.len());
    assert_eq!(
        ledger.segments.len() as u64,
        expect["segments"].as_u64().unwrap()
    );
    assert!(
        ledger.segments.len() >= 3,
        "the golden ledger spans segments"
    );
    assert_eq!(ledger.torn, None);
    assert!(ledger.gaps.is_empty());
    assert_eq!(ledger.format_v, Some(1));
    assert_eq!(ledger.access(), Access::ReadWrite);
    assert_eq!(ledger.check_writable(), Ok(()));
    assert_eq!(ledger.last_seq(), records.len() as u64);
    let mut seen = std::collections::BTreeSet::new();
    for (entry, wrote) in ledger.entries.iter().zip(records) {
        let Body::Record(record) = &entry.body else {
            panic!("seq {}: not a record: {:?}", entry.seq, entry.body);
        };
        let read = serde_json::to_value(record).expect("a record is JSON");
        assert_eq!(numbers(&read), numbers(wrote), "seq {}", entry.seq);
        assert_eq!(Some(entry.seq), wrote["seq"].as_u64());
        assert_eq!(Some(entry.t), wrote["t"].as_u64());
        seen.insert(wrote["type"].as_str().unwrap().to_string());
    }
    let all: std::collections::BTreeSet<String> =
        TYPES.iter().map(|(name, _, _)| name.to_string()).collect();
    assert_eq!(seen, all, "every record type is in the golden ledger");
}

#[test]
fn every_id_in_the_golden_ledger_reads_as_its_type() {
    let (dir, _) = golden_dir();
    let ledger = Ledger::open(&dir).unwrap();
    let mut hunks = 0;
    for (_, record) in ledger.records() {
        match record {
            LedgerRecord::CsOpen(r) => {
                r.cs.parse::<ChangeSetId>().unwrap();
            }
            LedgerRecord::FileObserved(r) => {
                assert_eq!(r.cs.parse::<ChangeSetId>().unwrap().to_string(), r.cs);
                let path: RelPath = r.path.parse().unwrap();
                assert_eq!(path.as_str(), r.path);
                assert_eq!(r.before.parse::<BlobRef>().unwrap().to_string(), r.before);
                assert_ne!(r.after.parse::<BlobRef>().unwrap(), BlobRef::Unknown);
                assert!(u16::try_from(r.file).is_ok());
            }
            LedgerRecord::HunkDecided(r) => {
                assert_eq!(r.hunk.parse::<HunkId>().unwrap().to_string(), r.hunk);
                assert_eq!(
                    r.content_hash.parse::<ContentHash>().unwrap().to_string(),
                    r.content_hash
                );
                if let Some(hash) = &r.written_hash {
                    assert_eq!(&hash.parse::<Sha256>().unwrap().to_string(), hash);
                }
                hunks += 1;
            }
            LedgerRecord::CsClosed(r) => {
                r.cs.parse::<ChangeSetId>().unwrap();
            }
            LedgerRecord::PathMoved(r) => {
                r.from.parse::<RelPath>().unwrap();
                r.to.parse::<RelPath>().unwrap();
            }
            LedgerRecord::AskSent(r) => {
                r.hunk.parse::<HunkId>().unwrap();
            }
            LedgerRecord::ChainFolded(r) => {
                r.path.parse::<RelPath>().unwrap();
                r.new_base.parse::<Sha256>().unwrap();
            }
            LedgerRecord::StaleMarked(r) => {
                for hunk in &r.hunks {
                    hunk.parse::<HunkId>().unwrap();
                }
            }
            LedgerRecord::Unknown => panic!("a known type read as unknown"),
        }
    }
    assert!(hunks >= 4);
}

/// Every way a write can be cut short: each prefix of the golden ledger gives exactly the
/// records whose lines it holds whole, and is never taken for damage.
#[test]
fn every_prefix_of_the_golden_ledger_reads_as_its_whole_lines() {
    let (dir, _) = golden_dir();
    let mut names: Vec<(u32, PathBuf)> = std::fs::read_dir(dir.join("ledger"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter_map(|e| segment_number(&e.file_name().to_string_lossy()).map(|n| (n, e.path())))
        .collect();
    names.sort();
    let segments: Vec<(u32, Vec<u8>)> = names
        .iter()
        .map(|(n, p)| (*n, std::fs::read(p).unwrap()))
        .collect();
    let mut prefixes = 0;
    // The cut is in the last segment there is: every segment in turn is that one.
    for last in 0..segments.len() {
        let whole_before: usize = segments[..last]
            .iter()
            .map(|(_, b)| b.iter().filter(|c| **c == b'\n').count())
            .sum();
        let bytes = &segments[last].1;
        for len in 0..=bytes.len() {
            let mut given: Vec<(u32, &[u8])> = segments[..last]
                .iter()
                .map(|(n, b)| (*n, b.as_slice()))
                .collect();
            given.push((segments[last].0, &bytes[..len]));
            let ledger = Ledger::parse(None, &given)
                .unwrap_or_else(|e| panic!("segment {} cut at {len}: {e}", segments[last].0));
            let lines = bytes[..len].iter().filter(|c| **c == b'\n').count();
            let end_of_lines = bytes[..len]
                .iter()
                .rposition(|c| *c == b'\n')
                .map_or(0, |i| i + 1);
            assert_eq!(ledger.entries.len(), whole_before + lines, "cut at {len}");
            match ledger.torn {
                None => assert_eq!(end_of_lines, len, "cut at {len}"),
                Some(torn) => {
                    assert_ne!(end_of_lines, len, "cut at {len}");
                    assert_eq!(torn.segment, segments[last].0);
                    assert_eq!(torn.offset as usize, end_of_lines);
                    assert_eq!(torn.bytes as usize, len - end_of_lines);
                }
            }
            assert_eq!(ledger.last_seq() as usize, whole_before + lines);
            prefixes += 1;
        }
    }
    assert!(prefixes > 4000, "{prefixes}");
}

#[test]
fn the_torn_line_corpus() {
    let dir = fixtures().join("torn");
    let cases = read_json(&dir.join("cases.json"));
    let cases = cases["cases"].as_array().expect("cases");
    assert!(cases.len() >= 60, "{}", cases.len());
    let (mut torn, mut damaged, mut clean) = (0, 0, 0);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let segments: Vec<(u32, Vec<u8>)> = case["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|file| {
                let file = file.as_str().unwrap();
                let bytes = std::fs::read(dir.join(name).join(file))
                    .unwrap_or_else(|e| panic!("{name}/{file}: {e}"));
                (segment_number(file).expect("a segment name"), bytes)
            })
            .collect();
        let given: Vec<(u32, &[u8])> = segments.iter().map(|(n, b)| (*n, b.as_slice())).collect();
        let result = Ledger::parse(None, &given);
        let expect = &case["reader"];
        if let Some(d) = expect.get("damaged") {
            damaged += 1;
            match result {
                Err(LedgerError::Damaged {
                    segment,
                    line,
                    offset,
                    ..
                }) => assert_eq!(
                    json!({"segment": segment, "line": line, "offset": offset}),
                    *d,
                    "{name}"
                ),
                other => panic!("{name}: must be damage, is {other:?}"),
            }
            continue;
        }
        let ledger = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        let entries: Vec<Value> = ledger
            .entries
            .iter()
            .map(|e| json!({"seq": e.seq, "segment": e.segment, "offset": e.offset, "kind": kind(&e.body)}))
            .collect();
        assert_eq!(Value::Array(entries), expect["entries"], "{name}: entries");
        let torn_now = ledger
            .torn
            .map(|t| json!({"segment": t.segment, "offset": t.offset, "bytes": t.bytes}))
            .unwrap_or(Value::Null);
        assert_eq!(torn_now, expect["torn"], "{name}: torn");
        assert_eq!(json!(ledger.gaps), expect["gaps"], "{name}: gaps");
        assert_eq!(
            json!(ledger.last_seq()),
            expect["lastSeq"],
            "{name}: lastSeq"
        );
        // A torn end never makes a ledger read-only, and what is before it stays in the file.
        assert_eq!(ledger.access(), Access::ReadWrite, "{name}");
        if let Some(t) = ledger.torn {
            torn += 1;
            let last = ledger.segments.last().unwrap();
            assert_eq!(
                (last.number, last.valid_bytes),
                (t.segment, t.offset),
                "{name}"
            );
            assert_eq!(last.bytes, t.offset + t.bytes, "{name}");
        } else {
            clean += 1;
            assert!(
                ledger.segments.iter().all(|s| s.bytes == s.valid_bytes),
                "{name}"
            );
        }
    }
    assert!(
        torn >= 25 && damaged >= 25 && clean >= 10,
        "{torn} {damaged} {clean}"
    );
}

#[test]
fn a_higher_v_opens_read_only() {
    let dir = fixtures().join("newer");
    let doc = read_json(&dir.join("cases.json"));
    let key = doc["key"].as_str().unwrap();
    let cases = doc["cases"].as_array().unwrap();
    assert!(cases.len() >= 6);
    assert!(cases.iter().any(|c| c["formatFile"] == json!(false)));
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let ledger = Ledger::open(&dir.join(name).join("review").join(key))
            .unwrap_or_else(|e| panic!("{name}: a newer ledger still opens: {e}"));
        let v = case["v"].as_u64().unwrap();
        assert!(v > faustian_review_ledger::VERSION);
        assert_eq!(ledger.access(), Access::ReadOnly { v }, "{name}");
        assert_eq!(
            ledger.check_writable(),
            Err(LedgerError::Newer { v }),
            "{name}"
        );
        let kinds: Vec<&str> = ledger.entries.iter().map(|e| kind(&e.body)).collect();
        assert_eq!(json!(kinds), case["kinds"], "{name}");
        assert_eq!(json!(ledger.last_seq()), case["lastSeq"], "{name}");
        assert_eq!(ledger.torn.is_some(), case["torn"] == json!(true), "{name}");
        // A newer record's seq orders it only when it rises; it never opens a gap.
        assert!(ledger.gaps.is_empty(), "{name}: {:?}", ledger.gaps);
        // What this version understands of it is still read.
        assert_eq!(json!(ledger.records().count()), case["records"], "{name}");
        assert_eq!(
            ledger.format_v.is_some(),
            case["formatFile"] == json!(true),
            "{name}"
        );
    }
    // The same records under a format.json of this version are writable.
    let v1 = std::fs::read(
        dir.join("format-v2/review")
            .join(key)
            .join("ledger/000001.jsonl"),
    )
    .unwrap();
    let format = br#"{"format":"faustian-review","v":1}"#;
    let ledger = Ledger::parse(Some(format), &[(1, &v1)]).unwrap();
    assert_eq!(ledger.access(), Access::ReadWrite);
    // A format.json that is not a review ledger's is refused, whatever its v.
    for bad in [
        &br#"{"format":"something-else","v":1}"#[..],
        b"{}",
        b"[]",
        b"",
        br#"{"format":"faustian-review","v":0}"#,
        br#"{"format":"faustian-review","v":"1"}"#,
    ] {
        assert!(
            matches!(
                Ledger::parse(Some(bad), &[(1, &v1)]),
                Err(LedgerError::BadFormatFile { .. })
            ),
            "{}",
            String::from_utf8_lossy(bad)
        );
    }
}

/// plan/13, "inceleme defteri v1 biçim seçimleri": the enums for display are open, the ones a
/// reader acts on are closed.
#[test]
fn open_enums_read_as_other_and_closed_ones_are_damage() {
    use faustian_review_ledger::generated::OPEN_ENUMS;
    use faustian_review_ledger::{
        LedgerActorKind, LedgerAskVerb, LedgerAttribution, LedgerEol, LedgerSource,
        LedgerStaleReason,
    };
    let cs = "01jg7k00000000000000000001";
    let read = |line: String| Ledger::parse(None, &[(1, format!("{line}\n").as_bytes())]);
    let one = |line: String| -> LedgerRecord {
        let ledger = read(line.clone()).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(ledger.access(), Access::ReadWrite);
        ledger.records().next().expect("one record").1.clone()
    };
    let open = |source: &str| {
        format!(
            r##"{{"v":1,"seq":1,"t":0,"type":"cs.open","cs":"{cs}","chat":"","agentName":"","color":"#000000","source":"{source}"}}"##
        )
    };
    let observed = |extra: &str| {
        format!(
            r#"{{"v":1,"seq":1,"t":0,"type":"file.observed","cs":"{cs}","file":0,"path":"a","before":"absent","after":"absent","kind":"deleted","diffAlgo":"histogram-v1"{extra}}}"#
        )
    };
    let decided = |extra: &str| {
        format!(
            r#"{{"v":1,"seq":1,"t":0,"type":"hunk.decided","hunk":"{cs}:0:0","contentHash":"0123456789abcdef"{extra}}}"#
        )
    };

    let LedgerRecord::CsOpen(r) = one(open("voice")) else {
        panic!()
    };
    assert_eq!(r.source, LedgerSource::Unknown);
    let LedgerRecord::CsOpen(r) = one(open("watcher")) else {
        panic!()
    };
    assert_eq!(r.source, LedgerSource::Watcher);

    let LedgerRecord::FileObserved(r) = one(observed(r#","eol":"cr","attribution":"likely""#))
    else {
        panic!()
    };
    assert_eq!(
        (r.eol, r.attribution),
        (Some(LedgerEol::Unknown), Some(LedgerAttribution::Unknown))
    );
    // plan/04-deep §4.2 lists "unknown" as a value: it is what leaving the field out means.
    let LedgerRecord::FileObserved(r) = one(observed(r#","attribution":"unknown""#)) else {
        panic!()
    };
    assert_eq!(r.attribution, None);
    let LedgerRecord::FileObserved(r) = one(observed(r#","attribution":"probable""#)) else {
        panic!()
    };
    assert_eq!(r.attribution, Some(LedgerAttribution::Probable));
    let LedgerRecord::FileObserved(r) = one(observed("")) else {
        panic!()
    };
    assert_eq!(r.attribution, None);

    let LedgerRecord::HunkDecided(r) =
        one(decided(r#","state":"accepted","by":{"kind":"schedule"}"#))
    else {
        panic!()
    };
    assert_eq!(r.by.kind, LedgerActorKind::Unknown);
    let LedgerRecord::AskSent(r) = one(format!(
        r#"{{"v":1,"seq":1,"t":0,"type":"ask.sent","hunk":"{cs}:0:0","chat":"c","verb":"rewrite"}}"#
    )) else {
        panic!()
    };
    assert_eq!(r.verb, LedgerAskVerb::Unknown);
    let LedgerRecord::StaleMarked(r) = one(
        r#"{"v":1,"seq":1,"t":0,"type":"stale.marked","hunks":[],"reason":"moved-away"}"#
            .to_string(),
    ) else {
        panic!()
    };
    assert_eq!(r.reason, LedgerStaleReason::Unknown);

    // Closed: kind, state, mode, diffAlgo.
    for line in [
        observed("").replace(r#""kind":"deleted""#, r#""kind":"renamed""#),
        observed("").replace("histogram-v1", "myers-v1"),
        decided(r#","state":"approved","by":{"kind":"user"}"#),
        decided(r#","state":"rejected","mode":"force","by":{"kind":"user"}"#),
    ] {
        assert!(
            matches!(read(line.clone()), Err(LedgerError::Damaged { .. })),
            "{line}"
        );
    }
    // Exactly the six fields the decision names are open.
    let mut fields: Vec<String> = OPEN_ENUMS
        .iter()
        .map(|(_, steps, _)| steps.join("."))
        .collect();
    fields.sort();
    assert_eq!(
        fields,
        ["attribution", "by.kind", "eol", "reason", "source", "verb"]
    );
}

/// A path is held to its shape, not to one system's rules: a backslash is part of a name and a
/// path that is not NFC is read (the writer refuses to append one).
#[test]
fn paths_with_a_backslash_or_not_nfc_are_read() {
    let cs = "01jg7k00000000000000000001";
    for path in [r"a\\b/..\\c\\", "cafe\u{301}/e\u{301}.txt"] {
        let line = format!(
            r#"{{"v":1,"seq":1,"t":0,"type":"file.observed","cs":"{cs}","file":0,"path":"{path}","before":"absent","after":"absent","kind":"deleted","diffAlgo":"histogram-v1"}}"#
        );
        let ledger = Ledger::parse(None, &[(1, format!("{line}\n").as_bytes())]).unwrap();
        let (_, LedgerRecord::FileObserved(r)) = ledger.records().next().unwrap() else {
            panic!()
        };
        let rel: RelPath = r.path.parse().unwrap();
        // Where it becomes a file name, Windows refuses the backslash; other systems keep it.
        let under = rel.under(Path::new("root"));
        if cfg!(windows) && r.path.contains('\\') {
            assert_eq!(under, None);
        } else {
            assert!(under.is_some_and(|p| p.starts_with("root")));
        }
    }
}

#[test]
fn a_project_without_a_ledger_reads_as_empty() {
    let ledger = Ledger::open(&fixtures().join("golden/review/0000000000000000")).unwrap();
    assert!(ledger.entries.is_empty() && ledger.segments.is_empty());
    assert_eq!(ledger.format_v, Some(1));
    assert_eq!(ledger.last_seq(), 0);
    let nowhere = Ledger::open(&fixtures().join("no-such-root/no-such-project")).unwrap();
    assert_eq!(
        (nowhere.format_v, nowhere.access()),
        (None, Access::ReadWrite)
    );
}

#[test]
fn the_string_shapes_agree_with_the_format_cases() {
    let doc = read_json(&fixtures().join("formats.json"));
    let mut names: Vec<&str> = Vec::new();
    for (name, cases) in doc.as_object().unwrap() {
        if name.starts_with('$') {
            continue;
        }
        names.push(name);
        for text in cases["valid"].as_array().unwrap() {
            let text = text.as_str().unwrap();
            assert_eq!(fits(name, text), Some(true), "{name}: {text:?} must fit");
        }
        for text in cases["invalid"].as_array().unwrap() {
            let text = text.as_str().unwrap();
            assert_eq!(
                fits(name, text),
                Some(false),
                "{name}: {text:?} must not fit"
            );
        }
        assert!(cases["valid"].as_array().unwrap().len() >= 2);
        assert!(cases["invalid"].as_array().unwrap().len() >= 5);
    }
    // Every format of the schema has cases and a check here, and no field names another one.
    let schema: Vec<&str> = FORMATS.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    let mut sorted = schema.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    for (def, steps, format) in SHAPES {
        assert!(schema.contains(format), "{def}.{steps:?}: {format}");
        assert!(fits(format, "").is_some());
    }
    assert_eq!(fits("no-such-format", "x"), None);
}

#[test]
fn shapes_are_checked_in_lists_and_named_like_the_writer_names_them() {
    let cs = "01jg7k00000000000000000001";
    let good = json!({"hunks": [format!("{cs}:0:0"), format!("{cs}:1:2")], "reason": "deleted"});
    assert_eq!(check_shapes("LedgerStaleMarked", &good), Ok(()));
    let bad = json!({"hunks": [format!("{cs}:0:0"), format!("{cs}:1")], "reason": "deleted"});
    assert_eq!(
        check_shapes("LedgerStaleMarked", &bad),
        Err("LedgerStaleMarked.hunks[1] is not a valid hunk".to_string())
    );
    assert_eq!(
        check_shapes("LedgerPathMoved", &json!({"from": "a", "to": "../b"})),
        Err("LedgerPathMoved.to is not a valid path".to_string())
    );
    // Absent, null and wrongly typed fields are the validator's business, not this check's.
    assert_eq!(
        check_shapes("LedgerPathMoved", &json!({"from": null, "to": 7})),
        Ok(())
    );
    assert_eq!(check_shapes("NoSuchDef", &json!({"cs": "x"})), Ok(()));
}
