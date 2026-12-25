//! Reading a project's ledger: the segments in order, what a torn write left, versions.

use crate::format::check_shapes;
use crate::generated::{FORMAT, SEGMENT_DIGITS, TYPES, VERSION};
use faustian_proto::LedgerRecord;
use serde_json::{Map, Value};
use std::fmt;
use std::path::{Path, PathBuf};

/// Why a ledger cannot be read, or not acted on.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LedgerError {
    Io {
        path: String,
        error: String,
    },
    /// `format.json` is there but is not a review ledger's.
    BadFormatFile {
        why: String,
    },
    /// The ledger holds something no writer leaves behind: a broken line with records after it,
    /// a broken end of a segment that is not the last, a record that does not fit the schema
    /// (a value a closed enum does not have is one such: `kind`, `state`, `mode`, `diffAlgo`),
    /// or a `seq` that does not rise. Nothing is read from a damaged ledger.
    Damaged {
        segment: u32,
        /// 1-based.
        line: u64,
        /// Byte offset of the line in its segment.
        offset: u64,
        why: String,
    },
    /// A newer major version wrote (part of) this ledger: it is read-only for this build
    /// (plan/04-deep §4.3; the CLI exits 5 with reason `ledger-newer`).
    Newer {
        v: u64,
    },
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LedgerError::Io { path, error } => write!(f, "{path}: {error}"),
            LedgerError::BadFormatFile { why } => write!(f, "format.json: {why}"),
            LedgerError::Damaged {
                segment,
                line,
                offset,
                why,
            } => write!(
                f,
                "the ledger is damaged: {} line {line} (byte {offset}): {why}",
                segment_name(*segment)
            ),
            LedgerError::Newer { v } => write!(
                f,
                "the ledger was written by version {v}; this build reads version {VERSION} and may not change it"
            ),
        }
    }
}

impl std::error::Error for LedgerError {}

/// `000001.jsonl` for 1.
pub fn segment_name(number: u32) -> String {
    format!("{number:0width$}.jsonl", width = SEGMENT_DIGITS)
}

/// The number of a file named as a segment; `None` for any other name.
pub fn segment_number(name: &str) -> Option<u32> {
    let digits = name.strip_suffix(".jsonl")?;
    if digits.len() == SEGMENT_DIGITS && digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

/// What a line holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// A record of this version and of a type this build knows; it fits the schema.
    Record(LedgerRecord),
    /// A record of this version whose type this build does not know. New types keep `v`, so it
    /// is skipped, not refused.
    UnknownType {
        r#type: String,
        raw: Map<String, Value>,
    },
    /// A record a newer major version wrote. It is not interpreted, and the ledger is read-only.
    Newer { v: u64, raw: Map<String, Value> },
}

/// One line of the ledger.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// 0 for a newer version's record without a usable `seq`.
    pub seq: u64,
    /// When the hub wrote it (ms since 1970); order is by `seq`, never by this.
    pub t: u64,
    pub segment: u32,
    /// Byte offset of the line in its segment.
    pub offset: u64,
    pub body: Body,
}

/// The end of the last segment that is not a whole record: a write that was cut off, or one in
/// flight. Readers ignore it; the hub cuts it off when it next opens the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Torn {
    pub segment: u32,
    /// Where the good part ends: the segment's length after the hub's repair.
    pub offset: u64,
    /// How many bytes are ignored.
    pub bytes: u64,
}

/// One segment file as read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub number: u32,
    pub bytes: u64,
    /// Up to where it holds whole lines (`bytes`, except for a torn last segment).
    pub valid_bytes: u64,
}

/// Whether this build may ask for changes to the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    ReadWrite,
    /// `v` is the highest version found, in `format.json` or on a record.
    ReadOnly {
        v: u64,
    },
}

/// A project's ledger as read at one moment. It never changes the files: the hub is the only
/// writer, and a reader running beside it sees a prefix of what the hub has written.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ledger {
    /// Every line, in order.
    pub entries: Vec<Entry>,
    pub segments: Vec<Segment>,
    pub torn: Option<Torn>,
    /// Places where `seq` jumps: (the one before, the one after). Tolerated (§4.3).
    pub gaps: Vec<(u64, u64)>,
    /// `format.json`'s `v`; `None` when the file is missing.
    pub format_v: Option<u64>,
    newest: u64,
}

/// The largest whole number the JavaScript side can tell from its neighbours (2^53 - 1). A
/// larger one in the file reads there as another number, so neither side takes it.
const MAX_WHOLE: u64 = 9_007_199_254_740_991;

/// A whole number from 0 as both sides read it: 3, 3.0 and 3e0 are 3; nothing above 2^53 - 1.
fn whole(n: &Value) -> Option<u64> {
    let Value::Number(n) = n else { return None };
    n.as_u64()
        .or_else(|| {
            n.as_f64()
                .filter(|f| f.fract() == 0.0 && *f >= 0.0 && *f <= MAX_WHOLE as f64)
                .map(|f| f as u64)
        })
        .filter(|n| *n <= MAX_WHOLE)
}

/// Whole numbers written with a fraction or an exponent (`3.0`, `1e3`) as plain integers, so
/// the typed records read them as the validator and the JavaScript side do.
fn plain_numbers(value: &mut Value) {
    match value {
        Value::Number(n) if !n.is_u64() && !n.is_i64() => {
            if let Some(f) = n
                .as_f64()
                .filter(|f| f.fract() == 0.0 && f.abs() <= MAX_WHOLE as f64)
            {
                *value = if f >= 0.0 {
                    Value::from(f as u64)
                } else {
                    Value::from(f as i64)
                };
            }
        }
        Value::Array(list) => list.iter_mut().for_each(plain_numbers),
        Value::Object(map) => map.values_mut().for_each(plain_numbers),
        _ => {}
    }
}

fn blank(line: &[u8]) -> bool {
    line.iter().all(|b| matches!(b, b' ' | b'\t' | b'\r'))
}

/// A line as a JSON object, or why it is not one.
fn object(line: &[u8]) -> Result<Map<String, Value>, String> {
    match serde_json::from_slice::<Value>(line) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("not a JSON object".into()),
        Err(error) => Err(format!("not JSON ({error})")),
    }
}

struct Scan {
    /// (offset, 1-based line number, object).
    lines: Vec<(u64, u64, Map<String, Value>)>,
    valid_bytes: u64,
    /// (offset, line number, why) of the first line that is not a record, when nothing but
    /// more of the same follows it.
    broken: Option<(u64, u64, String)>,
}

/// Splits one segment into lines. A line that is not a JSON object is damage when a record
/// follows it; otherwise it starts the torn end.
fn scan(number: u32, bytes: &[u8]) -> Result<Scan, LedgerError> {
    let mut lines = Vec::new();
    let mut broken: Option<(u64, u64, String)> = None;
    let mut pos = 0usize;
    let mut line_no = 0u64;
    while pos < bytes.len() {
        line_no += 1;
        let Some(len) = bytes[pos..].iter().position(|b| *b == b'\n') else {
            if broken.is_none() {
                broken = Some((pos as u64, line_no, "no line end".into()));
            }
            break;
        };
        let line = &bytes[pos..pos + len];
        if !blank(line) {
            match object(line) {
                Ok(map) => {
                    if let Some((offset, line, why)) = broken {
                        return Err(LedgerError::Damaged {
                            segment: number,
                            line,
                            offset,
                            why: format!("{why}, and records follow it"),
                        });
                    }
                    lines.push((pos as u64, line_no, map));
                }
                Err(why) => {
                    if broken.is_none() {
                        broken = Some((pos as u64, line_no, why));
                    }
                }
            }
        }
        pos += len + 1;
    }
    let valid_bytes = broken.as_ref().map_or(bytes.len() as u64, |b| b.0);
    Ok(Scan {
        lines,
        valid_bytes,
        broken,
    })
}

impl Ledger {
    /// Reads the ledger in `<review root>/<project key>` (see [`crate::project_key`]).
    /// A project with no ledger yet reads as empty.
    pub fn open(project_dir: &Path) -> Result<Ledger, LedgerError> {
        let io = |path: &Path, error: std::io::Error| LedgerError::Io {
            path: path.display().to_string(),
            error: error.to_string(),
        };
        let format_file = project_dir
            .parent()
            .map_or_else(|| PathBuf::from("format.json"), |p| p.join("format.json"));
        let format = match std::fs::read(&format_file) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(io(&format_file, error)),
        };
        let dir = project_dir.join("ledger");
        let mut numbers: Vec<u32> = match std::fs::read_dir(&dir) {
            Ok(list) => list
                .filter_map(|entry| entry.ok())
                .filter_map(|entry| segment_number(&entry.file_name().to_string_lossy()))
                .collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(io(&dir, error)),
        };
        numbers.sort_unstable();
        let mut segments = Vec::new();
        for number in numbers {
            let path = dir.join(segment_name(number));
            match std::fs::read(&path) {
                Ok(bytes) => segments.push((number, bytes)),
                // Collected between the listing and the read.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(io(&path, error)),
            }
        }
        let borrowed: Vec<(u32, &[u8])> =
            segments.iter().map(|(n, b)| (*n, b.as_slice())).collect();
        Ledger::parse(format.as_deref(), &borrowed)
    }

    /// Reads a ledger from memory: `format.json`'s bytes (when there is one) and the segments
    /// in order.
    pub fn parse(format: Option<&[u8]>, segments: &[(u32, &[u8])]) -> Result<Ledger, LedgerError> {
        let mut ledger = Ledger {
            newest: VERSION,
            ..Ledger::default()
        };
        if let Some(bytes) = format {
            let bad = |why: &str| LedgerError::BadFormatFile { why: why.into() };
            let doc = object(bytes).map_err(|why| bad(&why))?;
            if doc.get("format").and_then(Value::as_str) != Some(FORMAT) {
                return Err(bad(&format!("format is not {FORMAT:?}")));
            }
            let v = doc
                .get("v")
                .and_then(whole)
                .filter(|v| *v >= 1)
                .ok_or_else(|| bad("v is not a version"))?;
            ledger.format_v = Some(v);
            ledger.newest = ledger.newest.max(v);
        }
        let mut last_seq = 0u64;
        for (index, (number, bytes)) in segments.iter().enumerate() {
            let scan = scan(*number, bytes)?;
            ledger.segments.push(Segment {
                number: *number,
                bytes: bytes.len() as u64,
                valid_bytes: scan.valid_bytes,
            });
            if let Some((offset, line, why)) = scan.broken {
                if index + 1 != segments.len() {
                    return Err(LedgerError::Damaged {
                        segment: *number,
                        line,
                        offset,
                        why: format!("{why}, in a segment that is not the last"),
                    });
                }
                ledger.torn = Some(Torn {
                    segment: *number,
                    offset,
                    bytes: bytes.len() as u64 - offset,
                });
            }
            for (offset, line, raw) in scan.lines {
                let damaged = |why: String| LedgerError::Damaged {
                    segment: *number,
                    line,
                    offset,
                    why,
                };
                let v = raw
                    .get("v")
                    .and_then(whole)
                    .filter(|v| *v >= 1)
                    .ok_or_else(|| damaged("v is not a version".into()))?;
                if v > VERSION {
                    // Not ours to interpret; its seq orders it when it has one.
                    let seq = raw.get("seq").and_then(whole).filter(|s| *s > last_seq);
                    last_seq = seq.unwrap_or(last_seq);
                    ledger.newest = ledger.newest.max(v);
                    ledger.entries.push(Entry {
                        seq: seq.unwrap_or(0),
                        t: raw.get("t").and_then(whole).unwrap_or(0),
                        segment: *number,
                        offset,
                        body: Body::Newer { v, raw },
                    });
                    continue;
                }
                let seq = raw
                    .get("seq")
                    .and_then(whole)
                    .filter(|s| *s >= 1)
                    .ok_or_else(|| damaged("seq is not a whole number from 1".into()))?;
                if seq <= last_seq {
                    return Err(damaged(format!(
                        "seq {seq} does not rise (after {last_seq})"
                    )));
                }
                if last_seq != 0 && seq != last_seq + 1 {
                    ledger.gaps.push((last_seq, seq));
                }
                last_seq = seq;
                let t = raw
                    .get("t")
                    .and_then(whole)
                    .ok_or_else(|| damaged("t is not a time".into()))?;
                let kind = raw
                    .get("type")
                    .and_then(Value::as_str)
                    .ok_or_else(|| damaged("type is not a string".into()))?
                    .to_string();
                let body = match TYPES.iter().find(|(name, _, _)| *name == kind) {
                    None => Body::UnknownType { r#type: kind, raw },
                    Some((_, def, _)) => {
                        let mut raw = raw;
                        // "unknown" is what leaving attribution out means (plan/04-deep §4.2
                        // lists it as a value; this writer does not write it).
                        if raw.get("attribution").and_then(Value::as_str) == Some("unknown") {
                            raw.remove("attribution");
                        }
                        let mut value = Value::Object(raw);
                        plain_numbers(&mut value);
                        let problem = faustian_proto::validate("LedgerRecord", Some(&value));
                        if !problem.is_empty() {
                            return Err(damaged(problem));
                        }
                        check_shapes(def, &value).map_err(&damaged)?;
                        let record: LedgerRecord = serde_json::from_value(value)
                            .map_err(|error| damaged(error.to_string()))?;
                        Body::Record(record)
                    }
                };
                ledger.entries.push(Entry {
                    seq,
                    t,
                    segment: *number,
                    offset,
                    body,
                });
            }
        }
        Ok(ledger)
    }

    /// Whether this build may ask the hub to change the ledger, or act on it itself.
    pub fn access(&self) -> Access {
        if self.newest > VERSION {
            Access::ReadOnly { v: self.newest }
        } else {
            Access::ReadWrite
        }
    }

    /// `Err(LedgerError::Newer)` for a ledger a newer major version wrote: before a decision, a
    /// lease or anything else that changes it or the files it tracks.
    pub fn check_writable(&self) -> Result<(), LedgerError> {
        match self.access() {
            Access::ReadWrite => Ok(()),
            Access::ReadOnly { v } => Err(LedgerError::Newer { v }),
        }
    }

    /// The records this build understands, in order.
    pub fn records(&self) -> impl Iterator<Item = (&Entry, &LedgerRecord)> {
        self.entries.iter().filter_map(|entry| match &entry.body {
            Body::Record(record) => Some((entry, record)),
            _ => None,
        })
    }

    /// The highest `seq` read; 0 for an empty ledger.
    pub fn last_seq(&self) -> u64 {
        self.entries.iter().map(|e| e.seq).max().unwrap_or(0)
    }
}
