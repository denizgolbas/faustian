//! The output layer (plan/11 §4.1, CLI-1.3): every JSON document is one line with `v`, `type`
//! and `ok`; an error with `--json` goes to **stdout** (a pipe sees it) and without it to stderr;
//! a stream is JSON Lines; `--fields` keeps some fields of each list item; colour only on a
//! terminal and never with `NO_COLOR`. A closed stdout (`faustian chat list | head -1`) ends the
//! command quietly with exit 0.

use crate::exit::CliError;
use serde::Serialize;
use serde_json::{Map, Value};
use std::io::{self, Write};

/// The `v` of every document: the major of `schema/cli-output.v1.json` (plan/11 §4.2).
pub const SCHEMA_V: u32 = 1;

/// A document type: its `type` and its fields' schema (`schema/cli-output.v1.json`).
pub trait Documented: Serialize + schemars::JsonSchema {
    const TYPE: &'static str;
}

/// What a write that failed means: stdout was closed (the reader has all it wanted), or a real
/// error.
pub fn io_error(e: io::Error) -> CliError {
    if e.kind() == io::ErrorKind::BrokenPipe {
        CliError::new(BROKEN_PIPE, 0, "stdout was closed")
    } else {
        CliError::failed(format!("cannot write: {e}"))
    }
}

/// The word of [`io_error`]'s closed stdout: never shown, the command ends with exit 0.
pub const BROKEN_PIPE: &str = "broken-pipe";

/// `--fields a,b.c`: field paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fields(pub Vec<Vec<String>>);

impl Fields {
    pub fn parse(s: &str) -> Result<Self, CliError> {
        let paths: Vec<Vec<String>> = s
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| p.split('.').map(str::to_string).collect())
            .collect();
        if paths.is_empty() || paths.iter().flatten().any(String::is_empty) {
            return Err(CliError::usage(format!(
                "--fields `{s}`: name fields as a,b.c"
            )));
        }
        Ok(Fields(paths))
    }

    /// Keeps only these paths of `item` (an object; anything else is left as it is).
    pub fn keep(&self, item: &Value) -> Value {
        let Value::Object(o) = item else {
            return item.clone();
        };
        let mut out = Map::new();
        for path in &self.0 {
            copy_path(o, path, &mut out);
        }
        Value::Object(out)
    }

    /// Applies to each object of each top-level list of `doc` (plan/11 §3.2: "each list item").
    pub fn apply(&self, doc: &mut Map<String, Value>) {
        for v in doc.values_mut() {
            if let Value::Array(items) = v {
                for it in items.iter_mut() {
                    if it.is_object() {
                        *it = self.keep(it);
                    }
                }
            }
        }
    }
}

fn copy_path(from: &Map<String, Value>, path: &[String], to: &mut Map<String, Value>) {
    let [first, rest @ ..] = path else { return };
    let Some(v) = from.get(first) else { return };
    if rest.is_empty() {
        to.insert(first.clone(), v.clone());
        return;
    }
    if let Value::Object(inner) = v {
        let slot = to
            .entry(first.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(slot) = slot {
            copy_path(inner, rest, slot);
        }
    }
}

/// Whether text output is coloured: `--no-color` and a non-empty `NO_COLOR` turn it off
/// (no-color.org), `--color` turns it on, otherwise only on a terminal.
pub fn colour(flag_on: bool, flag_off: bool, no_color_env: Option<&str>, tty: bool) -> bool {
    if flag_off {
        return false;
    }
    if flag_on {
        return true;
    }
    if no_color_env.is_some_and(|v| !v.is_empty()) {
        return false;
    }
    tty
}

/// Where a command writes.
pub struct Output {
    pub json: bool,
    pub color: bool,
    pub quiet: bool,
    pub fields: Option<Fields>,
    out: Box<dyn Write>,
    err: Box<dyn Write>,
}

impl Output {
    pub fn new(json: bool, color: bool, quiet: bool, fields: Option<Fields>) -> Self {
        Self::with(
            json,
            color,
            quiet,
            fields,
            Box::new(io::stdout()),
            Box::new(io::stderr()),
        )
    }

    /// With other writers (tests).
    pub fn with(
        json: bool,
        color: bool,
        quiet: bool,
        fields: Option<Fields>,
        out: Box<dyn Write>,
        err: Box<dyn Write>,
    ) -> Self {
        Output {
            json,
            color,
            quiet,
            fields,
            out,
            err,
        }
    }

    /// One document: `{"v":1,"type":…,"ok":…, …fields}` with `--json`, else `text`'s words.
    pub fn doc<T: Documented>(
        &mut self,
        value: &T,
        text: impl FnOnce(&mut dyn Write) -> io::Result<()>,
    ) -> Result<(), CliError> {
        if self.json {
            let v = serde_json::to_value(value).map_err(|e| CliError::failed(e.to_string()))?;
            self.doc_value(T::TYPE, true, v)
        } else {
            text(&mut *self.out)
                .and_then(|()| self.out.flush())
                .map_err(io_error)
        }
    }

    /// A document from a value (its `v`, `type` and `ok` put first, any of its own replaced).
    pub fn doc_value(&mut self, kind: &str, ok: bool, value: Value) -> Result<(), CliError> {
        let mut fields = match value {
            Value::Object(o) => o,
            Value::Null => Map::new(),
            other => {
                let mut m = Map::new();
                m.insert("data".into(), other);
                m
            }
        };
        for k in ["v", "type", "ok"] {
            // (`shift_remove`: the other fields keep their order.)
            fields.shift_remove(k);
        }
        if let Some(sel) = &self.fields {
            sel.apply(&mut fields);
        }
        let line = envelope(kind, Some(ok), fields);
        writeln!(self.out, "{line}")
            .and_then(|()| self.out.flush())
            .map_err(io_error)
    }

    /// One line of a stream: `{"v":1,"type":"event", …}` (plan/11 §4.1).
    pub fn event(&mut self, value: Value) -> Result<(), CliError> {
        let mut fields = match value {
            Value::Object(o) => o,
            other => {
                let mut m = Map::new();
                m.insert("data".into(), other);
                m
            }
        };
        for k in ["v", "type"] {
            fields.shift_remove(k);
        }
        let line = envelope("event", None, fields);
        writeln!(self.out, "{line}")
            .and_then(|()| self.out.flush())
            .map_err(io_error)
    }

    /// Plain text on stdout (help, a script).
    pub fn text(&mut self, s: &str) -> Result<(), CliError> {
        self.out
            .write_all(s.as_bytes())
            .and_then(|()| self.out.flush())
            .map_err(io_error)
    }

    /// A note for a person on stderr; none with `-q`.
    pub fn note(&mut self, msg: impl std::fmt::Display) {
        if !self.quiet {
            let _ = writeln!(self.err, "{msg}");
        }
    }

    /// An error: the error document on stdout with `--json`, `faustian: …` on stderr without.
    pub fn error(&mut self, e: &CliError) {
        if self.json {
            let mut err = Map::new();
            err.insert("code".into(), e.code.clone().into());
            err.insert("message".into(), e.message.clone().into());
            err.insert("exit".into(), e.exit.into());
            if let Some(d) = &e.detail {
                err.insert("detail".into(), Value::Object((**d).clone()));
            }
            let mut fields = Map::new();
            fields.insert("error".into(), Value::Object(err));
            let line = envelope("error", Some(false), fields);
            let _ = writeln!(self.out, "{line}").and_then(|()| self.out.flush());
        } else {
            let _ = writeln!(self.err, "faustian: {}", e.message);
        }
    }
}

/// `{"v":1,"type":…,"ok":…}` and the other fields, in that order, on one line.
pub fn envelope(kind: &str, ok: Option<bool>, fields: Map<String, Value>) -> String {
    #[derive(Serialize)]
    struct Head<'a> {
        v: u32,
        #[serde(rename = "type")]
        kind: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        ok: Option<bool>,
    }
    let head = serde_json::to_string(&Head {
        v: SCHEMA_V,
        kind,
        ok,
    })
    .expect("a head serializes");
    if fields.is_empty() {
        return head;
    }
    let rest = serde_json::to_string(&Value::Object(fields)).expect("a value serializes");
    format!("{},{}", &head[..head.len() - 1], &rest[1..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);
    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    impl Buf {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }

    fn out(json: bool, fields: Option<Fields>) -> (Output, Buf, Buf) {
        let (o, e) = (Buf::default(), Buf::default());
        (
            Output::with(
                json,
                false,
                false,
                fields,
                Box::new(o.clone()),
                Box::new(e.clone()),
            ),
            o,
            e,
        )
    }

    #[test]
    fn a_document_starts_with_v_type_and_ok_on_one_line() {
        let (mut o, buf, _) = out(true, None);
        o.doc_value(
            "chat.list",
            true,
            json!({"chats": [{"key": "a"}], "ok": false, "v": 9}),
        )
        .unwrap();
        assert_eq!(
            buf.text(),
            "{\"v\":1,\"type\":\"chat.list\",\"ok\":true,\"chats\":[{\"key\":\"a\"}]}\n"
        );
        let (mut o, buf, _) = out(true, None);
        o.doc_value("version", true, Value::Null).unwrap();
        assert_eq!(buf.text(), "{\"v\":1,\"type\":\"version\",\"ok\":true}\n");
    }

    #[test]
    fn an_error_goes_to_stdout_with_json_and_to_stderr_without() {
        let mut e = CliError::usage("no such flag");
        e.detail = Some(Box::new(
            json!({"what": "flag"}).as_object().cloned().unwrap(),
        ));
        let (mut o, so, se) = out(true, None);
        o.error(&e);
        assert_eq!(
            serde_json::from_str::<Value>(so.text().trim()).unwrap(),
            json!({"v": 1, "type": "error", "ok": false,
                "error": {"code": "usage", "message": "no such flag", "exit": 2, "detail": {"what": "flag"}}})
        );
        assert_eq!(se.text(), "");
        let (mut o, so, se) = out(false, None);
        o.error(&e);
        assert_eq!(so.text(), "");
        assert_eq!(se.text(), "faustian: no such flag\n");
    }

    #[test]
    fn a_stream_line_is_an_event_without_ok() {
        let (mut o, buf, _) = out(true, None);
        o.event(json!({"event": "end", "seq": 3, "reason": "idle"}))
            .unwrap();
        assert_eq!(
            buf.text(),
            "{\"v\":1,\"type\":\"event\",\"event\":\"end\",\"seq\":3,\"reason\":\"idle\"}\n"
        );
    }

    #[test]
    fn fields_keep_only_the_named_fields_of_each_list_item() {
        let f = Fields::parse("key, state,account.label").unwrap();
        let (mut o, buf, _) = out(true, Some(f));
        o.doc_value(
            "chat.list",
            true,
            json!({"chats": [
                {"key": "a", "state": "idle", "folder": "/x", "account": {"label": "work", "tool": "claude"}},
                {"key": "b", "nickname": "Recep"}
            ], "count": 2}),
        )
        .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(buf.text().trim()).unwrap(),
            json!({"v": 1, "type": "chat.list", "ok": true, "count": 2, "chats": [
                {"key": "a", "state": "idle", "account": {"label": "work"}},
                {"key": "b"}
            ]})
        );
        for bad in ["", ",", "a..b", ".a"] {
            assert_eq!(Fields::parse(bad).unwrap_err().exit, 2, "{bad:?}");
        }
    }

    #[test]
    fn a_closed_stdout_ends_quietly_with_exit_0() {
        let mut o = Output::with(
            true,
            false,
            false,
            None,
            Box::new(Closed),
            Box::new(io::sink()),
        );
        let e = o
            .doc_value("chat.list", true, json!({"chats": []}))
            .unwrap_err();
        assert_eq!((e.code.as_str(), e.exit), (BROKEN_PIPE, 0));
        let mut o = Output::with(
            false,
            false,
            false,
            None,
            Box::new(Closed),
            Box::new(io::sink()),
        );
        assert_eq!(o.text("a\n").unwrap_err().code, BROKEN_PIPE);
        let other = io_error(io::Error::other("disk full"));
        assert_eq!((other.code.as_str(), other.exit), ("failed", 1));
    }

    #[test]
    fn colour_follows_the_flags_then_no_color_then_the_terminal() {
        assert!(colour(false, false, None, true));
        assert!(!colour(false, false, None, false));
        assert!(!colour(false, false, Some("1"), true), "NO_COLOR");
        assert!(
            colour(false, false, Some(""), true),
            "an empty NO_COLOR is not set"
        );
        assert!(colour(true, false, Some("1"), false), "--color wins");
        assert!(!colour(true, true, None, true), "--no-color wins");
    }

    #[test]
    fn notes_go_to_stderr_unless_quiet() {
        let (mut o, so, se) = out(false, None);
        o.note("started");
        assert_eq!(
            (so.text(), se.text()),
            (String::new(), "started\n".to_string())
        );
        let (o2, e2) = (Buf::default(), Buf::default());
        let mut q = Output::with(false, false, true, None, Box::new(o2), Box::new(e2.clone()));
        q.note("started");
        assert_eq!(e2.text(), "");
    }
}
