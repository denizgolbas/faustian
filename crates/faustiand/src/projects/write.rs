//! Writing a work item's status (dvvkc0): `item.setStatus`, `item.accept`, `item.reopen`,
//! `item.drop`, as v2's projects service applies them (`setStatus`), with stricter writing:
//!
//! - only the `status`, `updated` and `rev` lines of the front matter change, in place; every other
//!   byte of the file stays as it was (v2 writes the whole file again, which reorders the fields
//!   of a file it did not write), and a missing line goes where v2 would put it;
//! - the file's line endings are kept (CRLF stays CRLF);
//! - the file is written whole or not at all (a temporary file, then a rename), and only when it
//!   is on disk as it was read: a file that changed meanwhile is refused (CONFLICT), as is an
//!   `expectRev` that is not its revision;
//! - the log gets lines at its end only;
//! - nothing is written through a link (symlink): not the item's file, its log, its temporary file
//!   or the folder they are in ([`super::plain`]).
//!
//! Every caller here is the user (a window or the CLI): agents reach items another way.

use super::frontmatter;
use super::model::{Item, STATUSES};
use super::plain;
use super::{Project, Projects};
use faustian_hub_wire::HubError;
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::io::Write as _;
use std::path::Path;
use std::sync::Mutex;

/// The ops this module answers.
pub const OPS: [&str; 5] = [
    "item.setStatus",
    "item.accept",
    "item.reopen",
    "item.drop",
    "item.answer",
];

/// One write at a time in this hub (v2 queues them per project).
pub(super) static WRITING: Mutex<()> = Mutex::new(());

/// v2's order of the front matter fields: a missing line goes after the last field before it.
const FIELD_ORDER: [&str; 16] = [
    "id",
    "parent",
    "order",
    "title",
    "status",
    "flags",
    "owner",
    "folder",
    "branch",
    "blockedBy",
    "pr",
    "createdBy",
    "draft",
    "created",
    "updated",
    "rev",
];

pub(super) fn bad(msg: impl Into<String>) -> HubError {
    HubError::new(ErrorCode::BadArgs, msg)
}

/// A refused call (BAD_ARGS) with its code and args (`{code, args}`), for a page to say it in its
/// own words; the message stays v2's English.
pub(super) fn bad_coded(code: &str, args: Value, msg: impl Into<String>) -> HubError {
    let mut e = bad(msg);
    e.detail = json!({"code": code, "args": args}).as_object().cloned();
    e
}

pub(super) fn conflict(msg: impl Into<String>) -> HubError {
    HubError::new(ErrorCode::Conflict, msg)
}

pub(super) fn failed(msg: impl Into<String>) -> HubError {
    HubError::new(ErrorCode::Failed, msg)
}

/// v2's `str(v, max)`: a string argument cut to `max` characters; anything else is empty.
fn text(args: &Map<String, Value>, key: &str, max: usize) -> String {
    match args.get(key) {
        Some(Value::String(s)) => s.chars().take(max).collect(),
        _ => String::new(),
    }
}

/// Now as v2 writes it: seconds, UTC, `Z`.
pub fn now_iso() -> String {
    jiff::Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

/// A plain scalar YAML would read back as something else needs quotes (v2's `needsQuotes`).
fn needs_quotes(s: &str) -> bool {
    if s.is_empty() || s.starts_with(frontmatter::js_space) || s.ends_with(frontmatter::js_space) {
        return true;
    }
    if s.starts_with([
        '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@',
        '`',
    ]) {
        return true;
    }
    if (s.contains(": ") || s.ends_with(':') || s.contains(" #")) && s.contains([':', '#']) {
        return true;
    }
    if s.contains([',', '[', ']', '{', '}']) {
        return true;
    }
    if s.chars().any(|c| c.is_control() || c == '\\') {
        return true;
    }
    let lower = s.to_ascii_lowercase();
    if [
        "true", "false", "yes", "no", "on", "off", "null", "~", "y", "n",
    ]
    .contains(&lower.as_str())
    {
        return true;
    }
    // Anything a number reader would take, as v2 tells it.
    let unsigned = s.strip_prefix(['-', '+']).unwrap_or(s);
    number_like(s)
        || lower.starts_with("0x")
        || lower.starts_with("0o")
        || matches!(unsigned.to_ascii_lowercase().as_str(), ".inf" | ".nan")
}

/// v2's number test, `/^[-+]?(\d[\d_]*)?(\.\d+)?([eE][-+]?\d+)?$/`: a sign, digits (with `_`
/// after the first), a fraction, an exponent, each optional, in that order. So `12e345` and
/// `e12345` are numbers and `12345e`, `1e2e34` or `2026-12-28` are not (written plain).
fn number_like(s: &str) -> bool {
    let b = s.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    if digit(i) {
        i += 1;
        while digit(i) || b.get(i) == Some(&b'_') {
            i += 1;
        }
    }
    if b.get(i) == Some(&b'.') {
        if !digit(i + 1) {
            return false;
        }
        i += 1;
        while digit(i) {
            i += 1;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !digit(i) {
            return false;
        }
        while digit(i) {
            i += 1;
        }
    }
    i == b.len()
}

/// A value as v2 writes it in front matter: a list as `[a, b]`, each part a string.
pub fn write_scalar(v: &Value) -> String {
    match v {
        Value::String(s) if needs_quotes(s) => serde_json::to_string(s).unwrap_or_default(),
        Value::String(s) => s.clone(),
        Value::Array(list) => {
            let parts: Vec<String> = list
                .iter()
                .map(|x| match x {
                    Value::String(s) => write_scalar(&json!(s)),
                    other => write_scalar(&json!(other.to_string())),
                })
                .collect();
            format!("[{}]", parts.join(", "))
        }
        other => other.to_string(),
    }
}

/// Where v2 puts a key: its known fields in their order, then any other in sorted order.
fn v2_rank(key: &str) -> (usize, &str) {
    match FIELD_ORDER.iter().position(|k| *k == key) {
        Some(i) => (i, ""),
        None => (FIELD_ORDER.len(), key),
    }
}

/// Whether v2 leaves the line out: no value, or an empty list but `flags`'s.
fn left_out(key: &str, v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(l) => l.is_empty() && key != "flags",
        _ => false,
    }
}

/// `text` with the front matter's `fields` set: each line `key: …` replaced in place, or a new
/// line where v2's order puts it, or taken out where v2 leaves it out (`null`, an empty list
/// but `flags`); nothing else changes, and the file's line ending is kept.
pub fn set_fields(text: &str, fields: &[(&str, Value)]) -> Result<String, HubError> {
    let (bom, body) = match text.strip_prefix('\u{feff}') {
        Some(b) => ("\u{feff}", b),
        None => ("", text),
    };
    let eol = if body.starts_with("---\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    // Lines with their endings.
    let mut lines: Vec<String> = body.split_inclusive('\n').map(String::from).collect();
    let bare = |l: &str| l.trim_end_matches('\n').trim_end_matches('\r').to_string();
    if lines.first().map(|l| bare(l)) != Some("---".into()) {
        return Err(failed("no front matter"));
    }
    let Some(close) = lines.iter().skip(1).position(|l| bare(l) == "---") else {
        return Err(failed("front matter is not closed"));
    };
    let mut close = close + 1;
    let key_of = |l: &str| -> Option<String> {
        let b = bare(l);
        let (k, rest) = b.split_once(':')?;
        (!k.is_empty()
            && !k.starts_with(frontmatter::js_space)
            && (rest.is_empty() || rest.starts_with(' ')))
        .then(|| k.to_string())
    };
    for (key, value) in fields {
        let line = format!("{key}: {}", write_scalar(value));
        let at = (1..close).find(|i| key_of(&lines[*i]).as_deref() == Some(*key));
        if left_out(key, value) {
            if let Some(at) = at {
                lines.remove(at);
                close -= 1;
            }
            continue;
        }
        if let Some(at) = at {
            let ending = &lines[at][bare(&lines[at]).len()..];
            lines[at] = format!("{line}{ending}");
            continue;
        }
        let rank = v2_rank(key);
        let after = (1..close)
            .filter(|i| key_of(&lines[*i]).is_some_and(|k| v2_rank(&k) < rank))
            .max()
            .unwrap_or(0);
        lines.insert(after + 1, format!("{line}{eol}"));
        close += 1;
    }
    Ok(format!("{bom}{}", lines.concat()))
}

/// v2's `stringifyBody`: the description, then `## Acceptance` as a checklist, then `## Result`,
/// each only when it has something.
pub fn stringify_body(b: &frontmatter::Body) -> String {
    let mut parts = Vec::new();
    let description = frontmatter::js_trim(&b.description);
    if !description.is_empty() {
        parts.push(description.to_string());
    }
    if !b.criteria.is_empty() {
        let lines: Vec<String> = b
            .criteria
            .iter()
            .map(|(text, done)| {
                // Its lines as one: v2's `replace(/\s*\n\s*/g, ' ')`, then a trim.
                let one: Vec<&str> = text
                    .split('\n')
                    .map(frontmatter::js_trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                let one = one.join(" ");
                format!(
                    "- [{}] {}",
                    if *done { 'x' } else { ' ' },
                    frontmatter::js_trim(&one)
                )
            })
            .collect();
        parts.push(format!("## Acceptance\n\n{}", lines.join("\n")));
    }
    let result = frontmatter::js_trim(&b.result);
    if !result.is_empty() {
        parts.push(format!("## Result\n\n{result}"));
    }
    parts.join("\n\n")
}

/// `text` with its body (all after the front matter) written again from `b`, as v2's
/// `stringify` ends a file: the body without trailing white space, then one line end. The front
/// matter stays as it is, and the file's line ending is kept.
pub fn set_body(text: &str, b: &frontmatter::Body) -> Result<String, HubError> {
    let (bom, rest) = match text.strip_prefix('\u{feff}') {
        Some(r) => ("\u{feff}", r),
        None => ("", text),
    };
    let eol = if rest.starts_with("---\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<&str> = rest.split_inclusive('\n').collect();
    let bare = |l: &str| l.trim_end_matches('\n').trim_end_matches('\r').to_string();
    if lines.first().map(|l| bare(l)) != Some("---".into()) {
        return Err(failed("no front matter"));
    }
    let Some(close) = lines.iter().skip(1).position(|l| bare(l) == "---") else {
        return Err(failed("front matter is not closed"));
    };
    let mut head: String = lines[..close + 2].concat();
    if !head.ends_with('\n') {
        head.push_str(eol);
    }
    let body = stringify_body(b).replace("\r\n", "\n");
    let body = body.trim_end_matches(frontmatter::js_space);
    if body.is_empty() {
        return Ok(format!("{bom}{head}"));
    }
    Ok(format!("{bom}{head}{}{eol}", body.replace('\n', eol)))
}

/// Writes `new` over `file` only if it still holds `old` (`None`: only if it is not there yet): a
/// temporary file beside it, then a rename, so a reader sees one or the other.
pub(super) fn replace(file: &Path, old: Option<&[u8]>, new: &str) -> Result<(), HubError> {
    let tmp = file.with_file_name(format!(
        "{}.{}.tmp",
        file.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    let written = (|| -> std::io::Result<()> {
        // A new file of its own: not one left there, and not through a link put at its name.
        match std::fs::remove_file(&tmp) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(new.as_bytes())?;
        f.sync_all()
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(failed(format!("the item's file could not be written: {e}")));
    }
    // Read again just before: a change made meanwhile (by hand, by v2, by git) is not lost.
    if plain::read(file).ok().as_deref() != old {
        let _ = std::fs::remove_file(&tmp);
        return Err(conflict("the item's file changed meanwhile; read it again"));
    }
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        failed(format!("the item's file could not be written: {e}"))
    })
}

/// Adds `entry` (with `at` first) as a line at the end of the item's log; what is there is never
/// rewritten (a last line without its newline gets one first).
pub fn append_log(dir: &Path, id: &str, entry: Map<String, Value>) -> Result<(), HubError> {
    append_logs(dir, id, vec![entry])
}

/// [`append_log`] for several lines, in one write: all of them are added or none.
pub(super) fn append_logs(
    dir: &Path,
    id: &str,
    entries: Vec<Map<String, Value>>,
) -> Result<(), HubError> {
    let file = dir.join("items").join(format!("{id}.log.jsonl"));
    let at = now_iso();
    let mut text = String::new();
    for entry in entries {
        let mut line = Map::new();
        line.insert("at".into(), json!(at));
        line.extend(entry);
        text.push_str(&serde_json::to_string(&Value::Object(line)).unwrap_or_default());
        text.push('\n');
    }
    let cannot = |e: std::io::Error| failed(format!("the item's log could not be written: {e}"));
    let ends_open = match plain::read(&file) {
        Ok(b) => b.last().is_some_and(|c| *c != b'\n'),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(cannot(e)),
    };
    if ends_open {
        text.insert(0, '\n');
    }
    plain::open(&file, std::fs::OpenOptions::new().create(true).append(true))
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(cannot)
}

/// The item's folder and log can be written: the folder is one itself, and the log is a plain
/// file or not there yet. Asked before the item's file changes, so a log that cannot be written
/// leaves the file as it was.
pub(super) fn writable(p: &Project, id: &str) -> Result<(), HubError> {
    let items = p.dir.join("items");
    if !plain::is_dir(&p.dir) || !plain::is_dir(&items) {
        return Err(failed(
            "the project's items folder is a link (or gone); nothing is written",
        ));
    }
    let log = items.join(format!("{id}.log.jsonl"));
    match std::fs::symlink_metadata(&log) {
        Ok(m) if !m.is_file() => Err(failed(
            "the item's log is not a plain file (a link, a pipe or a device); nothing is written",
        )),
        _ => Ok(()),
    }
}

/// A question the item asked is answered once it leaves running (v2's `setStatus`): the runtime
/// file says so. Only the item's `question` changes.
fn clear_question(home_base: &Path, project: &str, id: &str) -> Result<(), HubError> {
    let file = home_base.join(project).join("runtime.json");
    let Ok(bytes) = plain::read(&file) else {
        return Ok(());
    };
    let Ok(mut runtime) = serde_json::from_slice::<Value>(&bytes) else {
        return Ok(());
    };
    let Some(r) = runtime
        .get_mut("items")
        .and_then(|i| i.get_mut(id))
        .and_then(Value::as_object_mut)
    else {
        return Ok(());
    };
    r.insert("question".into(), Value::Null);
    let text = serde_json::to_string_pretty(&runtime).unwrap_or_default();
    replace(&file, Some(&bytes), &text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// What a status op answers (v2's `brief`).
fn brief(p: &Project, it: &Item, status: &str, rev: i64) -> Value {
    let idx = super::model::index(&p.items, &p.root_id());
    let mut m = Map::new();
    m.insert("project".into(), json!(p.id));
    m.insert("id".into(), json!(it.id));
    m.insert(
        "number".into(),
        json!(idx.numbers.get(&it.id).cloned().unwrap_or_default()),
    );
    m.insert("title".into(), json!(it.title));
    m.insert("status".into(), json!(status));
    m.insert("flags".into(), json!(it.flags));
    m.insert("rev".into(), json!(rev));
    if it.draft {
        m.insert("draft".into(), json!(true));
    }
    Value::Object(m)
}

/// Sets the item's status (`to`) and logs it, as v2's `setStatus` does: the file only when the
/// status changes, the log always.
pub(super) fn set_status(
    all: &Projects,
    p: &Project,
    it: &Item,
    to: &str,
    args: &Map<String, Value>,
    extra: Map<String, Value>,
) -> Result<Value, HubError> {
    set_status_by(all, p, it, to, args, extra, "user", None)
}

/// [`set_status`] by `by` (the user, or an agent as its log names it), with the item's result
/// (`## Result`) as `result` says when given: written with the status, as v2 writes the result
/// it set only when the status changes.
#[allow(clippy::too_many_arguments)]
pub(super) fn set_status_by(
    all: &Projects,
    p: &Project,
    it: &Item,
    to: &str,
    args: &Map<String, Value>,
    extra: Map<String, Value>,
    by: &str,
    result: Option<&str>,
) -> Result<Value, HubError> {
    let file = p.dir.join("items").join(format!("{}.md", it.id));
    let old = plain::read(&file).map_err(|e| failed(format!("the item's file: {e}")))?;
    let Ok(text) = std::str::from_utf8(&old) else {
        return Err(failed("the item's file is not UTF-8; it is not written"));
    };
    // The file as it is now, not as the call began.
    let now = match super::model::read_item(text, &it.id, "", "") {
        super::model::Entry::Item(i) => i,
        super::model::Entry::Error { error, .. } => {
            return Err(failed(format!(
                "the file of item {} cannot be read ({error}); fix it by hand",
                it.id
            )));
        }
    };
    if let Some(want) = args.get("expectRev").and_then(Value::as_i64)
        && want != now.rev
    {
        let mut e = conflict(format!(
            "changed meanwhile (revision {}, not {want})",
            now.rev
        ));
        e.detail = json!({"current": p.detail(&now)}).as_object().cloned();
        return Err(e);
    }
    let from = now.status.clone();
    let mut rev = now.rev;
    if from != to {
        rev += 1;
        let mut new = set_fields(
            text,
            &[
                ("status", json!(to)),
                ("updated", json!(now_iso())),
                ("rev", json!(rev)),
            ],
        )?;
        if let Some(r) = result {
            let mut body = now.body.clone();
            body.result = r.to_string();
            new = set_body(&new, &body)?;
        }
        replace(&file, Some(&old), &new)?;
    } else if let Some(r) = result.filter(|r| frontmatter::js_trim(r) != now.body.result) {
        // A new result with the status as it was: v2 keeps it in memory and writes it with the
        // item's next change; v3 keeps no item in memory, so it is written now.
        rev += 1;
        let new = set_fields(text, &[("updated", json!(now_iso())), ("rev", json!(rev))])?;
        let mut body = now.body.clone();
        body.result = r.to_string();
        replace(&file, Some(&old), &set_body(&new, &body)?)?;
    }
    if to != "running" && p.needs_you(&it.id) {
        clear_question(&all.base, &p.id, &it.id)?;
    }
    let mut entry = Map::new();
    entry.insert("by".into(), json!(by));
    entry.insert("kind".into(), json!("status"));
    entry.insert("from".into(), json!(from));
    entry.insert("to".into(), json!(to));
    entry.extend(extra);
    append_log(&p.dir, &it.id, entry)?;
    Ok(brief(p, &now, to, rev))
}

/// v2's `claims`: per criterion, whether it is met and one line of evidence.
fn claims(list: &[Value]) -> Value {
    Value::Array(
        list.iter()
            .take(50)
            .map(|c| match c {
                Value::Object(o) => json!({
                    "met": o.get("met").is_some_and(super::truthy),
                    "evidence": o.get("evidence").and_then(Value::as_str).map(|s| s.chars().take(500).collect::<String>()).unwrap_or_default(),
                }),
                other => json!({"met": super::truthy(other), "evidence": ""}),
            })
            .collect(),
    )
}

/// Answers one of [`OPS`].
pub fn call(all: &Projects, op: &str, args: &Map<String, Value>) -> Result<Value, HubError> {
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let p = all.project_for_item(args)?;
    let it = p.item_of(args.get("item").and_then(Value::as_str))?;
    writable(p, &it.id)?;
    let comment = |max: usize| {
        let c = text(args, "comment", max);
        let mut m = Map::new();
        if !c.is_empty() {
            m.insert("comment".into(), json!(c));
        }
        m
    };
    match op {
        "item.setStatus" => {
            let status = match args.get("status") {
                Some(Value::String(s)) => s.clone(),
                _ => String::new(),
            };
            if !STATUSES.contains(&status.as_str()) {
                return Err(bad(format!(
                    "status must be one of {}",
                    STATUSES.join(", ")
                )));
            }
            if status == "reopened" && text(args, "comment", 10000).trim().is_empty() {
                return Err(bad("reopening needs a comment for the agent"));
            }
            // The result is the body's, which this slice does not write.
            if !text(args, "summary", 10000).is_empty() {
                return Err(bad("summary is not written yet; set the status without it"));
            }
            if let Some(Value::Array(list)) = args.get("criteria") {
                let mut entry = Map::new();
                entry.insert("by".into(), json!("user"));
                entry.insert("kind".into(), json!("claims"));
                entry.insert("criteria".into(), claims(list));
                append_log(&p.dir, &it.id, entry)?;
            }
            set_status(all, p, it, &status, args, comment(10000))
        }
        "item.accept" => set_status(all, p, it, "accepted", args, comment(4000)),
        "item.reopen" => {
            let c = text(args, "comment", 8000).trim().to_string();
            if c.is_empty() {
                return Err(bad("reopening needs a comment for the agent"));
            }
            let mut extra = Map::new();
            extra.insert("comment".into(), json!(c));
            set_status(all, p, it, "reopened", args, extra)
        }
        // v2's `item.answer`: the item's question is answered (its runtime says none), and its
        // log says so; the answer goes to its agent's chat (the hub sends it). Only the user
        // answers, as in v2: an agent has no tool for it, nor an `ITEM:` line. An empty answer
        // answers nothing and the question stays open (v3, coordinator 28 Dec; v2 cleared it).
        "item.answer" => {
            if frontmatter::js_trim(&super::edit::text(args.get("answer"), 10000)).is_empty() {
                return Err(bad("an answer is needed"));
            }
            let file = all.base.join(&p.id).join("runtime.json");
            let (old, mut runtime) = super::start::read_runtime(&file, &p.folder);
            super::start::item_entry(&mut runtime, &it.id).insert("question".into(), Value::Null);
            super::start::save_runtime(&file, old.as_deref(), &runtime)?;
            let mut entry = Map::new();
            entry.insert("by".into(), json!("user"));
            entry.insert("kind".into(), json!("answer"));
            append_log(&p.dir, &it.id, entry)?;
            Ok(json!({}))
        }
        "item.drop" => {
            if it.id == p.root_id() {
                return Err(bad("the project's goal cannot be dropped"));
            }
            set_status(all, p, it, "dropped", args, comment(4000))
        }
        other => Err(HubError::new(
            ErrorCode::UnknownOp,
            format!("unknown operation: {other}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Strings that may read as numbers, each with whether v2's `needsQuotes` quotes it (its
    /// answers, from v2's frontmatter.js).
    const V2_QUOTES: [(&str, bool); 23] = [
        ("12e345", true),
        ("0x7a9b", true),
        ("e12345", true),
        ("12345e", false),
        ("1e2e34", false),
        ("12ee34", false),
        ("1.2.3", false),
        ("1-2", false),
        ("2026-12-28", false),
        ("+", true),
        ("1_000", true),
        ("1.5", true),
        ("1.5e-3", true),
        (".5", true),
        ("-1e+5", true),
        ("1e", false),
        ("e", false),
        ("hjk2m3", false),
        ("1234ab", false),
        ("0o17", true),
        ("+.inf", true),
        ("1__2", true),
        ("_12", false),
    ];

    /// A string that reads as a number is quoted exactly where v2's `needsQuotes` quotes it (its
    /// answers, from v2's frontmatter.js): a random id may be one (`12e345`, `e12345`), and a
    /// date or version is not (`2026-12-28`, `1.2.3`).
    #[test]
    fn a_number_like_string_is_quoted_where_v2_quotes_it() {
        let v2 = V2_QUOTES;
        let wrong: Vec<_> = v2
            .iter()
            .filter(|(s, quoted)| needs_quotes(s) != *quoted)
            .collect();
        assert!(wrong.is_empty(), "not as v2 quotes them: {wrong:?}");
    }

    /// Each of those strings, written into an item as its title, owner and a blocker, is read back
    /// by v3's own item reader as the same string: one written plain (`2026-12-28`, `12345e`,
    /// `1.2.3`) is not read as a date or a number.
    #[test]
    fn a_number_like_string_written_plain_is_read_back_as_written() {
        let text = "---\nid: ab12cd\ntitle: T\nstatus: todo\n---\nBody\n";
        let wrong: Vec<String> = V2_QUOTES
            .iter()
            .filter_map(|(s, _)| {
                let out = set_fields(
                    text,
                    &[
                        ("title", json!(s)),
                        ("owner", json!(s)),
                        ("blockedBy", json!([s, "hjk2m3"])),
                    ],
                )
                .unwrap();
                let entry = super::super::model::read_item(&out, "ab12cd", "ab12cd.md", "p");
                let Some(it) = entry.item() else {
                    return Some(format!("{s:?} not read: {entry:?}\n{out}"));
                };
                let back = (it.title.as_str(), it.owner.as_str(), it.blocked_by.clone());
                (back != (*s, *s, vec![s.to_string(), "hjk2m3".into()]))
                    .then(|| format!("{s:?} read back as {back:?} from\n{out}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// v2's writer: a list as `[a, b]`, quoted where YAML needs it; a line taken out where v2
    /// leaves it out (no value, an empty list but `flags`'s); a new field that is not one of
    /// v2's known ones goes among the others in sorted order.
    #[test]
    fn lists_and_left_out_lines_are_written_as_v2_writes_them() {
        let text = "---\nid: ab12cd\ntitle: T\nflags: []\nblockedBy: [x1]\npr: http://p\nrev: 2\naccount: a\ntool: claude\n---\nBody\n";
        let out = set_fields(
            text,
            &[
                ("flags", json!(["risky", "needs design"])),
                ("blockedBy", json!([])),
                ("pr", Value::Null),
                ("size", json!("M")),
                ("rev", json!(3)),
            ],
        )
        .unwrap();
        assert_eq!(
            out,
            "---\nid: ab12cd\ntitle: T\nflags: [risky, needs design]\nrev: 3\naccount: a\nsize: M\ntool: claude\n---\nBody\n"
        );
        let out = set_fields(
            &out,
            &[("flags", json!([])), ("blockedBy", json!(["a,b", "yes"]))],
        )
        .unwrap();
        assert!(out.contains("flags: []\n"), "{out}");
        assert!(out.contains("blockedBy: [\"a,b\", \"yes\"]\n"), "{out}");
    }

    /// v2's body: the description, `## Acceptance` as a checklist (a criterion's lines as one),
    /// `## Result`, each only when it has something; one line end at the end of the file. The
    /// front matter stays, and a CRLF file stays CRLF.
    #[test]
    fn a_body_is_written_as_v2_writes_it() {
        let b = |d: &str, c: &[(&str, bool)], r: &str| frontmatter::Body {
            description: d.into(),
            criteria: c.iter().map(|(t, d)| (t.to_string(), *d)).collect(),
            result: r.into(),
        };
        let text =
            "---\nid: ab12cd\nmodel: opus\n---\nold body\n\n## Acceptance\n\n- [ ] Old\n\n\n";
        assert_eq!(
            set_body(
                text,
                &b(
                    "  New words.\n",
                    &[("One", false), ("Two\n\n  lines ", true)],
                    ""
                )
            )
            .unwrap(),
            "---\nid: ab12cd\nmodel: opus\n---\nNew words.\n\n## Acceptance\n\n- [ ] One\n- [x] Two lines\n"
        );
        assert_eq!(
            set_body(text, &b("", &[], "Done.")).unwrap(),
            "---\nid: ab12cd\nmodel: opus\n---\n## Result\n\nDone.\n"
        );
        assert_eq!(
            set_body(text, &b(" ", &[], "")).unwrap(),
            "---\nid: ab12cd\nmodel: opus\n---\n"
        );
        let crlf = "---\r\nid: ab12cd\r\n---\r\nOld\r\n";
        assert_eq!(
            set_body(crlf, &b("a\nb", &[("c", false)], "")).unwrap(),
            "---\r\nid: ab12cd\r\n---\r\na\r\nb\r\n\r\n## Acceptance\r\n\r\n- [ ] c\r\n"
        );
    }

    #[test]
    fn only_the_named_lines_change_and_line_endings_stay() {
        let text = "---\nid: ab12cd\ncreatedBy: agent\nowner: x\nstatus: todo\nrev: 4\nmodel: opus\n---\nBody\n\n## Acceptance\n\n- [ ] One\n";
        let out = set_fields(text, &[("status", json!("done")), ("rev", json!(5))]).unwrap();
        assert_eq!(
            out,
            "---\nid: ab12cd\ncreatedBy: agent\nowner: x\nstatus: done\nrev: 5\nmodel: opus\n---\nBody\n\n## Acceptance\n\n- [ ] One\n"
        );
        let crlf =
            "---\r\nid: ab12cd\r\nstatus: todo\r\ncreated: 2026-01-01T00:00:00Z\r\n---\r\nBody\r\n";
        let out = set_fields(
            crlf,
            &[
                ("status", json!("running")),
                ("updated", json!("2026-12-27T10:00:00Z")),
                ("rev", json!(1)),
            ],
        )
        .unwrap();
        assert_eq!(
            out,
            "---\r\nid: ab12cd\r\nstatus: running\r\ncreated: 2026-01-01T00:00:00Z\r\nupdated: 2026-12-27T10:00:00Z\r\nrev: 1\r\n---\r\nBody\r\n"
        );
    }

    #[test]
    fn a_missing_line_goes_where_v2_orders_it() {
        let text = "---\nid: ab12cd\ntitle: T\nflags: []\nrev: 2\n---\n";
        let out = set_fields(text, &[("status", json!("done"))]).unwrap();
        assert_eq!(
            out,
            "---\nid: ab12cd\ntitle: T\nstatus: done\nflags: []\nrev: 2\n---\n"
        );
        // A key that only starts like another is not it.
        let text = "---\nstatusx: a\n---\n";
        let out = set_fields(text, &[("status", json!("done"))]).unwrap();
        assert_eq!(out, "---\nstatus: done\nstatusx: a\n---\n");
    }

    #[test]
    fn values_are_written_as_v2_writes_them() {
        assert_eq!(
            write_scalar(&json!("2026-12-27T10:00:00Z")),
            "2026-12-27T10:00:00Z"
        );
        assert_eq!(write_scalar(&json!("toReview")), "toReview");
        assert_eq!(write_scalar(&json!(7)), "7");
        assert_eq!(write_scalar(&json!("y")), "\"y\"");
        assert_eq!(write_scalar(&json!("12")), "\"12\"");
        assert_eq!(write_scalar(&json!("a: b")), "\"a: b\"");
        assert_eq!(write_scalar(&json!("")), "\"\"");
    }

    #[test]
    fn the_log_only_grows() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("items")).unwrap();
        let log = dir.path().join("items/ab12cd.log.jsonl");
        std::fs::write(&log, "{\"a\": 1}").unwrap();
        let mut e = Map::new();
        e.insert("kind".into(), json!("status"));
        append_log(dir.path(), "ab12cd", e).unwrap();
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.starts_with("{\"a\": 1}\n{\"at\":\""), "{text}");
        assert!(text.ends_with("\"kind\":\"status\"}\n"), "{text}");
    }
}
