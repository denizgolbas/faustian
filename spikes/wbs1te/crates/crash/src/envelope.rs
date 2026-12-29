//! Sending a report: a Sentry envelope over plain HTTP (spike only).
//!
//! Written from Sentry's public protocol description (develop.sentry.dev, "Envelopes",
//! "Attachments", "Store endpoint" auth header); no SDK. An envelope is:
//!
//! ```text
//! {"event_id":"…"}\n                                  envelope header
//! {"type":"event","length":N}\n<N bytes>\n            the event (JSON)
//! {"type":"attachment","length":M,"filename":"minidump.dmp","attachment_type":"event.minidump"}\n<M bytes>\n
//! ```
//!
//! It is posted to `<scheme>://<host>/api/<project>/envelope/` with an `X-Sentry-Auth` header
//! that carries the DSN's public key. Only `http://` is spoken here: the spike sends to a local
//! fake endpoint. TLS and the real project stay with the owner (the release).
//!
//! Nothing here scrubs: the report and the minidump were scrubbed before they reached the disk,
//! and the bytes on disk are sent as they are. The checker then looks at what arrived.

use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};

use crate::{Kind, Report};

/// `http://<key>@<host>:<port>/<project>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dsn {
    pub key: String,
    pub host: String,
    pub project: String,
}

impl Dsn {
    pub fn parse(dsn: &str) -> Result<Self> {
        let rest = dsn
            .strip_prefix("http://")
            .context("the spike sends over http:// only (to a local endpoint)")?;
        let (key, rest) = rest.split_once('@').context("the DSN has no public key")?;
        let (host, project) = rest.split_once('/').context("the DSN has no project")?;
        ensure!(
            !key.is_empty() && !host.is_empty() && !project.is_empty(),
            "incomplete DSN"
        );
        Ok(Self {
            key: key.into(),
            host: host.into(),
            project: project.trim_end_matches('/').into(),
        })
    }

    pub fn envelope_path(&self) -> String {
        format!("/api/{}/envelope/", self.project)
    }
}

/// The event id Sentry wants: 32 hex digits. Made from the report id, so a resend is the same
/// event.
pub fn event_id(report: &Report) -> String {
    let mut h: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for b in report.id.bytes() {
        h = (h ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    format!("{h:032x}")
}

/// The event JSON for a report. The report itself rides along in `extra.report`, so a checker on
/// the receiving side has every field (kind, probes) without a second channel.
pub fn event(report: &Report) -> serde_json::Value {
    let kind = match report.kind {
        Kind::Panic => "panic",
        Kind::Native => "native",
        Kind::Hang => "hang",
    };
    let value = report.message.clone().unwrap_or_else(|| kind.to_string());
    serde_json::json!({
        "event_id": event_id(report),
        "platform": "native",
        "level": "fatal",
        "release": report.version,
        "tags": { "kind": kind },
        "contexts": { "os": { "name": report.os }, "device": { "arch": report.arch } },
        "exception": { "values": [{
            "type": kind,
            "value": value,
            "mechanism": { "type": kind, "handled": false },
        }]},
        "extra": { "report": report },
    })
}

/// Build the envelope for the report folder `folder` (its `report.json` and, if named, the
/// minidump beside it).
pub fn build(folder: &Path) -> Result<Vec<u8>> {
    let raw = std::fs::read(folder.join("report.json"))
        .with_context(|| format!("read {}", folder.join("report.json").display()))?;
    let report: Report = serde_json::from_slice(&raw)?;
    let event = serde_json::to_vec(&event(&report))?;
    let mut out = Vec::new();
    writeln!(out, "{}", serde_json::json!({ "event_id": event_id(&report) }))?;
    writeln!(out, "{}", serde_json::json!({ "type": "event", "length": event.len() }))?;
    out.extend_from_slice(&event);
    out.push(b'\n');
    if let Some(name) = &report.minidump {
        let dump = std::fs::read(folder.join(name))?;
        writeln!(
            out,
            "{}",
            serde_json::json!({ "type": "attachment", "length": dump.len(),
                "filename": name, "attachment_type": "event.minidump" })
        )?;
        out.extend_from_slice(&dump);
        out.push(b'\n');
    }
    Ok(out)
}

/// One item of a parsed envelope.
#[derive(Debug)]
pub struct Item {
    pub header: serde_json::Value,
    pub payload: Vec<u8>,
}

/// Split an envelope into its header and items. Every item must carry its `length`.
pub fn parse(data: &[u8]) -> Result<(serde_json::Value, Vec<Item>)> {
    let line = |at: usize| -> Result<(serde_json::Value, usize)> {
        let end = data[at..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(data.len(), |p| at + p);
        Ok((serde_json::from_slice(&data[at..end])?, end + 1))
    };
    let (header, mut at) = line(0).context("envelope header")?;
    let mut items = Vec::new();
    while at < data.len() {
        let (h, start) = line(at).context("item header")?;
        let len = h["length"].as_u64().context("item without a length")? as usize;
        ensure!(start + len <= data.len(), "item runs past the end");
        items.push(Item {
            header: h,
            payload: data[start..start + len].to_vec(),
        });
        at = start + len;
        if data.get(at) == Some(&b'\n') {
            at += 1;
        }
    }
    Ok((header, items))
}

/// Post an envelope to the DSN's envelope endpoint. Returns the event id the server answered.
pub fn send(dsn: &Dsn, envelope: &[u8]) -> Result<String> {
    let mut stream = std::net::TcpStream::connect(&dsn.host).with_context(|| format!("connect to {}", dsn.host))?;
    write!(
        stream,
        "POST {} HTTP/1.1\r\nHost: {}\r\n\
         X-Sentry-Auth: Sentry sentry_version=7, sentry_key={}, sentry_client=wbs-crash/0.0\r\n\
         Content-Type: application/x-sentry-envelope\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        dsn.envelope_path(),
        dsn.host,
        dsn.key,
        envelope.len()
    )?;
    stream.write_all(envelope)?;
    stream.flush()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    let status = answer.lines().next().unwrap_or_default();
    if !status.starts_with("HTTP/1.1 200") {
        bail!("the endpoint refused the envelope: {status}");
    }
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    let id: serde_json::Value = serde_json::from_str(body).context("answer body")?;
    Ok(id["id"].as_str().unwrap_or_default().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(minidump: Option<&str>) -> Report {
        Report {
            id: "0001735480000000-1f".into(),
            kind: Kind::Native,
            version: "3.0.0-spike".into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            thread: None,
            message: None,
            backtrace: Vec::new(),
            minidump: minidump.map(str::to_owned),
            minidump_scrubbed: 2,
            probes: [("crash_site".to_string(), 0x1000u64)].into(),
        }
    }

    #[test]
    fn dsn_parses() {
        let d = Dsn::parse("http://k@127.0.0.1:4100/1").unwrap();
        assert_eq!(
            (d.key.as_str(), d.host.as_str(), d.project.as_str()),
            ("k", "127.0.0.1:4100", "1")
        );
        assert_eq!(d.envelope_path(), "/api/1/envelope/");
        assert!(Dsn::parse("https://k@sentry.invalid/1").is_err());
        assert!(Dsn::parse("http://127.0.0.1:4100/1").is_err());
    }

    #[test]
    fn envelope_round_trip_keeps_the_minidump_bytes() {
        let dir = std::env::temp_dir().join(format!("wbs-envelope-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A payload with newlines and zero bytes: the length, not a line break, ends an item.
        let dump: Vec<u8> = b"MDMP\n\0\n\xff{\"type\":\"x\"}\n".to_vec();
        std::fs::write(dir.join("minidump.dmp"), &dump).unwrap();
        let r = report(Some("minidump.dmp"));
        std::fs::write(dir.join("report.json"), serde_json::to_vec(&r).unwrap()).unwrap();

        let env = build(&dir).unwrap();
        let (header, items) = parse(&env).unwrap();
        assert_eq!(header["event_id"], event_id(&r));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].header["type"], "event");
        let ev: serde_json::Value = serde_json::from_slice(&items[0].payload).unwrap();
        assert_eq!(ev["tags"]["kind"], "native");
        let back: Report = serde_json::from_value(ev["extra"]["report"].clone()).unwrap();
        assert_eq!(back.probes, r.probes);
        assert_eq!(items[1].header["attachment_type"], "event.minidump");
        assert_eq!(items[1].payload, dump);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_panic_has_no_attachment() {
        let dir = std::env::temp_dir().join(format!("wbs-envelope-p-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut r = report(None);
        r.kind = Kind::Panic;
        r.message = Some("boom".into());
        std::fs::write(dir.join("report.json"), serde_json::to_vec(&r).unwrap()).unwrap();
        let (_, items) = parse(&build(&dir).unwrap()).unwrap();
        assert_eq!(items.len(), 1);
        let ev: serde_json::Value = serde_json::from_slice(&items[0].payload).unwrap();
        assert_eq!(ev["exception"]["values"][0]["value"], "boom");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
