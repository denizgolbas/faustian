//! The `ITEM:` lines an item's agent ends its reply with, as v2 reads them (`protocol.js`'s
//! `itemLines`) and acts on them at the end of its turn (`window.js`'s `turnEnded`): each line
//! one operation on the chat's own item, made as that agent, so [`model::may`] judges it by its
//! role. Only the agent's own reply is read (the hub gives it), and only its closing lines.
//!
//! `done`, `review`, `ask` and `flag` act here, one by one; a reviewer's `finding` and `verdict`
//! lines are sent together after them (v2's `review.submit`). A planner's lines are not read:
//! v2 reads its `faustian-items` block instead ([`items_block`]), whose items become its item's
//! draft, made by the hub as the planner's own `items.create` ([`Plan`]). A chat no item names
//! is not read.

use super::frontmatter::{js_space, js_trim};
use super::write::{self, bad};
use super::{Projects, Seqs, agent, edit, model, plan, start, truthy};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::Path;

/// One `ITEM:` line, as v2's `itemLines` reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Done(String),
    Review(String),
    Ask(String),
    Flag {
        add: Vec<String>,
        remove: Vec<String>,
    },
    Finding {
        severity: String,
        file: String,
        /// JavaScript's `Number` of its digits.
        line: Option<f64>,
        text: String,
    },
    Verdict {
        verdict: String,
        comment: String,
    },
}

/// What a reply's closing lines say: the operations, and the lines not read, in v2's words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lines {
    pub actions: Vec<Action>,
    pub problems: Vec<String>,
}

/// The first `n` UTF-16 units of `s`, as v2's `slice(0, n)` (a pair split there is left out).
fn head(s: &str, n: usize) -> String {
    edit::text(Some(&json!(s)), n)
}

/// What JavaScript's `.` does not match: `(.*)$` fails on any of them.
fn has_line_end(s: &str) -> bool {
    s.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// `s` without the JavaScript white space it starts with.
fn skip_space(s: &str) -> &str {
    s.trim_start_matches(js_space)
}

/// `s` after `word` (ASCII letters in any case, as JavaScript's `/i` without `u` matches them).
fn after_word<'a>(s: &'a str, word: &str) -> Option<&'a str> {
    let head = s.get(..word.len())?;
    head.eq_ignore_ascii_case(word).then(|| &s[word.len()..])
}

/// v2's `^(done|review|ask|flag|finding|verdict)\s*:\s*(.*)$` (`/i`): the kind, lower case, and
/// what follows it.
fn kind_of(line: &str) -> Option<(&'static str, &str)> {
    ["done", "review", "ask", "flag", "finding", "verdict"]
        .into_iter()
        .find_map(|k| {
            let rest = skip_space(after_word(line, k)?).strip_prefix(':')?;
            let rest = skip_space(rest);
            (!has_line_end(rest)).then_some((k, rest))
        })
}

/// v2's `^(\w+)\s+(\S+?)(?::(\d+))?\s+(.+)$`: severity, file, line and text.
fn finding(rest: &str) -> Option<(String, String, Option<f64>, String)> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let sev_end = rest.find(|c: char| !word(c))?;
    if sev_end == 0 {
        return None;
    }
    let after = &rest[sev_end..];
    let tail = skip_space(after);
    if tail.len() == after.len() {
        return None;
    }
    // `.+$` after white space: at least one character, none a line end.
    let text_of = |s: &str| -> Option<String> {
        let t = skip_space(s);
        (t.len() < s.len() && !t.is_empty() && !has_line_end(t)).then(|| t.to_string())
    };
    // The file is the shortest run of non-space characters the rest fits after.
    let run = tail.find(js_space).unwrap_or(tail.len());
    let severity = rest[..sev_end].to_ascii_lowercase();
    for k in tail[..run].char_indices().map(|(i, c)| i + c.len_utf8()) {
        let (file, next) = tail.split_at(k);
        if let Some(digits) = next.strip_prefix(':') {
            let n = digits
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(digits.len());
            if n > 0
                && let Some(t) = text_of(&digits[n..])
            {
                let line = digits[..n].parse::<f64>().ok();
                return Some((severity, file.into(), line, t));
            }
        }
        if let Some(t) = text_of(next) {
            return Some((severity, file.into(), None, t));
        }
    }
    None
}

/// v2's `^(accept|reopen)\s*(?::\s*(.*))?$` (`/i`): the verdict, lower case, and its comment.
fn verdict(rest: &str) -> Option<(String, String)> {
    let (word, after) = ["accept", "reopen"]
        .into_iter()
        .find_map(|w| after_word(rest, w).map(|a| (w, a)))?;
    let after = skip_space(after);
    if after.is_empty() {
        return Some((word.into(), String::new()));
    }
    let comment = skip_space(after.strip_prefix(':')?);
    (!has_line_end(comment)).then(|| (word.into(), js_trim(comment).to_string()))
}

/// v2's `itemLines`: the `ITEM:` lines at the end of `text` (only the closing ones count, so an
/// agent quoting the protocol mid-reply does not trigger it); malformed ones are problems.
pub fn item_lines(text: &str) -> Lines {
    let mut out = Lines::default();
    let lines: Vec<&str> = text.trim_end_matches(js_space).split('\n').collect();
    let closing = |l: &str| js_trim(l).is_empty() || skip_space(l).starts_with("ITEM:");
    let from = lines.iter().rposition(|l| !closing(l)).map_or(0, |i| i + 1);
    for raw in &lines[from..] {
        let trimmed = js_trim(raw);
        if trimmed.is_empty() {
            continue;
        }
        let line = trimmed.strip_prefix("ITEM:").map_or(trimmed, skip_space);
        let Some((kind, rest)) = kind_of(line) else {
            out.problems
                .push(format!("not understood: ITEM: {}", head(line, 60)));
            continue;
        };
        let rest = js_trim(rest);
        match kind {
            "flag" => {
                let (mut add, mut remove) = (Vec::new(), Vec::new());
                for word in rest
                    .split(|c: char| js_space(c) || c == ',')
                    .filter(|w| !w.is_empty())
                {
                    match word.strip_prefix('-') {
                        Some(w) => remove.push(w.to_string()),
                        None => add.push(word.strip_prefix('+').unwrap_or(word).to_string()),
                    }
                }
                if add.is_empty() && remove.is_empty() {
                    out.problems.push("ITEM: flag: without flags".into());
                    continue;
                }
                add.retain(|w| !w.is_empty());
                remove.retain(|w| !w.is_empty());
                out.actions.push(Action::Flag { add, remove });
            }
            "finding" => match finding(rest) {
                Some((severity, file, line, text)) => out.actions.push(Action::Finding {
                    severity,
                    file,
                    line,
                    text,
                }),
                None => out.problems.push(format!(
                    "ITEM: finding: needs a severity, a file and text: {}",
                    head(rest, 60)
                )),
            },
            "verdict" => match verdict(rest) {
                Some((verdict, comment)) => out.actions.push(Action::Verdict { verdict, comment }),
                None => out.problems.push(format!(
                    "ITEM: verdict: must be accept or reopen: {}",
                    head(rest, 60)
                )),
            },
            _ if rest.is_empty() && kind != "review" => {
                out.problems.push(format!("ITEM: {kind}: needs text"));
            }
            "done" => out.actions.push(Action::Done(rest.into())),
            "review" => out.actions.push(Action::Review(rest.into())),
            _ => out.actions.push(Action::Ask(rest.into())),
        }
    }
    out
}

/// One item of a planner's `faustian-items` block, as v2's `itemsBlock` reads it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Planned {
    pub title: String,
    pub description: String,
    pub criteria: Vec<String>,
    pub after: Vec<String>,
    pub children: Vec<Planned>,
    /// `S`, `M` or `L`, from a `size:` line.
    pub size: Option<String>,
}

impl Planned {
    /// As v2 sends it to `items.create`.
    fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("title".into(), json!(self.title));
        out.insert("description".into(), json!(self.description));
        out.insert("criteria".into(), json!(self.criteria));
        out.insert("after".into(), json!(self.after));
        let children: Vec<Value> = self.children.iter().map(Planned::to_json).collect();
        out.insert("children".into(), Value::Array(children));
        if let Some(size) = &self.size {
            out.insert("size".into(), json!(size));
        }
        Value::Object(out)
    }
}

/// v2's `countItems`: the items of `list` and everything under them.
fn count_planned(list: &[Planned]) -> usize {
    list.iter().map(|x| 1 + count_planned(&x.children)).sum()
}

/// What a planner's `faustian-items` block says: its items, and the lines not read, in v2's
/// words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Block {
    pub items: Vec<Planned>,
    pub problems: Vec<String>,
}

/// The inside of the last `faustian-items` block of `text`, as v2's
/// `` /```faustian-items[^\n]*\n([\s\S]*?)```/g `` finds them.
fn last_block(text: &str) -> Option<&str> {
    const OPEN: &str = "```faustian-items";
    let mut last = None;
    let mut from = 0;
    while let Some(i) = text[from..].find(OPEN).map(|i| i + from) {
        let Some(nl) = text[i + OPEN.len()..].find('\n') else {
            break;
        };
        let start = i + OPEN.len() + nl + 1;
        let Some(end) = text[start..].find("```").map(|e| e + start) else {
            break;
        };
        last = Some(&text[start..end]);
        from = end + 3;
    }
    last
}

/// v2's `^[-*]\s+`: what follows a list mark and its white space.
fn after_mark(body: &str) -> Option<&str> {
    let rest = body.strip_prefix(['-', '*'])?;
    let after = skip_space(rest);
    (after.len() < rest.len()).then_some(after)
}

/// `(.+)$`: at least one character, none a line end.
fn rest_of_line(s: &str) -> Option<&str> {
    (!s.is_empty() && !has_line_end(s)).then_some(s)
}

/// v2's `^[-*]\s+\[([ xX])\]\s+(.+)$`: a criterion's text.
fn criterion(body: &str) -> Option<&str> {
    let rest = after_mark(body)?;
    let rest = ["[ ]", "[x]", "[X]"]
        .into_iter()
        .find_map(|m| rest.strip_prefix(m))?;
    let text = skip_space(rest);
    if text.len() == rest.len() {
        return None;
    }
    rest_of_line(text).map(js_trim)
}

/// v2's `^size:\s*([sml])\s*$` (`/i`): the size, upper case.
fn size_line(body: &str) -> Option<String> {
    let rest = skip_space(after_word(body, "size:")?);
    let c = rest.chars().next().filter(|c| "smlSML".contains(*c))?;
    rest[1..]
        .chars()
        .all(js_space)
        .then(|| c.to_ascii_uppercase().to_string())
}

/// v2's `^after:\s*(.*)$` (`/i`): the titles or ids it names.
fn after_line(body: &str) -> Option<Vec<String>> {
    let rest = skip_space(after_word(body, "after:")?);
    (!has_line_end(rest)).then(|| {
        rest.split(',')
            .map(|s| js_trim(s).to_string())
            .filter(|s| !s.is_empty())
            .collect()
    })
}

/// The item at `path` (each step a child's place) under `roots`.
fn planned_at<'a>(roots: &'a mut [Planned], path: &[usize]) -> &'a mut Planned {
    let (first, rest) = path.split_first().expect("a path to an item");
    rest.iter()
        .fold(&mut roots[*first], |it, i| &mut it.children[*i])
}

/// v2's `itemsBlock`: the items of the last `faustian-items` block in `text`, or none when
/// there is no block. `- Title` starts an item, the lines deeper than it are its description,
/// `- [ ]` lines its criteria, `after:` its dependencies, `size:` its size, and deeper
/// `- Title` lines its children.
pub fn items_block(text: &str) -> Option<Block> {
    let inside = last_block(text)?.replace('\t', "  ");
    let mut out = Block::default();
    // Each open item: its line's indent and where it is.
    let mut stack: Vec<(usize, Vec<usize>)> = Vec::new();
    for (n, line) in inside.split('\n').enumerate() {
        let body = js_trim(line);
        if body.is_empty() {
            continue;
        }
        // In UTF-16 units, as v2 counts them (JavaScript's white space is all one unit each).
        let indent = line.chars().take_while(|c| js_space(*c)).count();
        // Lines that belong to an item are deeper than its `- `.
        while stack.last().is_some_and(|(i, _)| *i >= indent) {
            stack.pop();
        }
        let owner = stack.last().map(|(_, path)| path.clone());
        let line_no = n + 1;
        if let Some(text) = criterion(body) {
            match &owner {
                Some(path) => planned_at(&mut out.items, path)
                    .criteria
                    .push(text.to_string()),
                None => out
                    .problems
                    .push(format!("line {line_no}: a criterion outside an item")),
            }
            continue;
        }
        if let Some(size) = size_line(body) {
            match &owner {
                Some(path) => planned_at(&mut out.items, path).size = Some(size),
                None => out
                    .problems
                    .push(format!("line {line_no}: size: outside an item")),
            }
            continue;
        }
        if let Some(after) = after_line(body) {
            match &owner {
                Some(path) => planned_at(&mut out.items, path).after.extend(after),
                None => out
                    .problems
                    .push(format!("line {line_no}: after: outside an item")),
            }
            continue;
        }
        if let Some(title) = after_mark(body).and_then(rest_of_line) {
            let item = Planned {
                title: head(js_trim(title), 200),
                ..Planned::default()
            };
            let path = match &owner {
                Some(path) => {
                    let parent = planned_at(&mut out.items, path);
                    parent.children.push(item);
                    let mut p = path.clone();
                    p.push(parent.children.len() - 1);
                    p
                }
                None => {
                    out.items.push(item);
                    vec![out.items.len() - 1]
                }
            };
            stack.push((indent, path));
            continue;
        }
        match &owner {
            Some(path) => {
                let it = planned_at(&mut out.items, path);
                if !it.description.is_empty() {
                    it.description.push('\n');
                }
                it.description.push_str(body);
            }
            None => out
                .problems
                .push(format!("line {line_no}: text outside an item")),
        }
    }
    Some(out)
}

/// What the chat is told of its lines (v2's notices): its code, arguments and words.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub code: &'static str,
    pub args: Value,
    pub text: String,
}

/// v2's `wiProtocolProblem`.
fn not_read(problem: &str) -> Said {
    Said {
        code: "item_line_not_read",
        args: json!({"problem": problem}),
        text: format!("Work item: not read: {problem}"),
    }
}

/// v2's `wiProtocolRefused`.
fn refused(error: &str) -> Said {
    Said {
        code: "item_line_refused",
        args: json!({"error": error}),
        text: format!("Work item: {error}"),
    }
}

/// v2's `wiVerdictApplied`, with `wiStatus`'s English word for the status.
fn review_applied(status: &str) -> Said {
    let word = match status {
        "accepted" => "Accepted",
        "reopened" => "Reopened",
        other => other,
    };
    Said {
        code: "item_review_applied",
        args: json!({"status": status}),
        text: format!("Review applied: {word}."),
    }
}

/// v2's `wiVerdictRecommended`.
fn review_recommended(verdict: &str) -> Said {
    Said {
        code: "item_review_recommended",
        args: json!({"verdict": verdict}),
        text: format!(
            "Review recorded; the verdict \"{verdict}\" is a recommendation for the user."
        ),
    }
}

/// v2's `wiDraftsMade`.
fn drafts_made(count: usize) -> Said {
    Said {
        code: "item_drafts_made",
        args: json!({"count": count}),
        text: format!(
            "{count} draft items were added to the project. Accept the plan in the Projects view."
        ),
    }
}

/// v2's `wiFindingsLogged`.
fn findings_logged(count: usize) -> Said {
    Said {
        code: "item_findings_logged",
        args: json!({"count": count}),
        text: format!("{count} findings recorded."),
    }
}

/// The agent's item, read now (each line sees what the one before it wrote, as v2's do).
struct Fresh {
    all: Projects,
}

impl Fresh {
    fn read(home: Option<&Path>, folders: &[String]) -> Self {
        Fresh {
            all: Projects::discover(home, folders),
        }
    }

    fn at(&self, w: &agent::Who) -> Result<(&super::Project, &super::model::Item), HubError> {
        let p = self
            .all
            .list
            .iter()
            .find(|p| p.id == w.project)
            .ok_or_else(|| bad("the project is gone"))?;
        let it = p.item_of(Some(&w.item))?;
        Ok((p, it))
    }
}

/// v2's `allow`: what the agent may not do is refused, and its item's log says so.
fn allow(
    p: &super::Project,
    w: &agent::Who,
    action: &str,
    it: &super::model::Item,
) -> Result<(), HubError> {
    let Some(e) = w.refusal(p, &p.items, action, Some(it)) else {
        return Ok(());
    };
    let why = e
        .message
        .strip_prefix("not allowed: ")
        .unwrap_or(&e.message);
    let mut entry = Map::new();
    entry.insert("by".into(), json!(w.by));
    entry.insert("kind".into(), json!("refused"));
    entry.insert("action".into(), json!(action));
    entry.insert("why".into(), json!(why));
    let _ = write::append_log(&p.dir, &it.id, entry);
    Err(e)
}

/// The project's review setting (`project.json`'s `review`): an agent's done goes to review
/// unless it is something other than `always` (v2: `(p.config.review || 'always') === 'always'`).
fn reviewed(p: &super::Project) -> bool {
    match p.config.get("review") {
        Some(v) if truthy(v) => v.as_str() == Some("always"),
        _ => true,
    }
}

/// The ops of the table an agent does with its `ITEM:` lines ([`act`], and a reviewer's
/// findings and verdict together, [`submit`]): its way to them, as it has no tool for them
/// (o29j8t: the hub's socket refuses them to an agent's process).
pub const OPS: [&str; 5] = [
    "item.setStatus",
    "item.requestReview",
    "item.ask",
    "item.flags",
    "review.submit",
];

/// One line, done as the agent (v2's ops `item.setStatus`, `item.requestReview`, `item.ask`
/// and `item.flags`, as their agent calls them).
fn act(f: &Fresh, w: &agent::Who, a: &Action) -> Result<(), HubError> {
    let (p, it) = f.at(w)?;
    let none = Map::new();
    match a {
        Action::Done(summary) => {
            allow(p, w, "status.done", it)?;
            let summary = edit::text(Some(&json!(summary)), 10000);
            let to = if reviewed(p) { "toReview" } else { "done" };
            write::writable(p, &it.id)?;
            write::set_status_by(&f.all, p, it, to, &none, Map::new(), &w.by, Some(&summary))?;
        }
        Action::Review(note) => {
            allow(p, w, "status.toReview", it)?;
            let mut extra = Map::new();
            if !note.is_empty() {
                extra.insert("note".into(), json!(edit::text(Some(&json!(note)), 4000)));
            }
            write::writable(p, &it.id)?;
            write::set_status_by(&f.all, p, it, "toReview", &none, extra, &w.by, None)?;
        }
        Action::Ask(question) => {
            allow(p, w, "editAppend", it)?;
            let q = js_trim(&edit::text(Some(&json!(question)), 4000)).to_string();
            if q.is_empty() {
                return Err(bad("a question is needed"));
            }
            write::writable(p, &it.id)?;
            let file = f.all.base.join(&p.id).join("runtime.json");
            let (old, mut runtime) = start::read_runtime(&file, &p.folder);
            start::item_entry(&mut runtime, &it.id).insert(
                "question".into(),
                json!({"text": q, "by": w.by, "at": jiff::Timestamp::now().as_millisecond()}),
            );
            start::save_runtime(&file, old.as_deref(), &runtime)?;
            let mut entry = Map::new();
            entry.insert("by".into(), json!(w.by));
            entry.insert("kind".into(), json!("question"));
            entry.insert("text".into(), json!(q));
            write::append_log(&p.dir, &it.id, entry)?;
        }
        Action::Flag { add, remove } => {
            allow(p, w, "flags", it)?;
            let add: Vec<String> = add
                .iter()
                .map(|f| edit::flag_word(&json!(f)))
                .filter(|f| !f.is_empty())
                .collect();
            let mut gone: Vec<String> = Vec::new();
            for r in remove.iter().map(|f| edit::flag_word(&json!(f))) {
                if !gone.contains(&r) {
                    gone.push(r);
                }
            }
            let now = edit::read_now(p, &it.id)?;
            let mut flags: Vec<String> = Vec::new();
            for f in now
                .item
                .flags
                .iter()
                .filter(|f| !gone.contains(f))
                .chain(&add)
            {
                if !flags.contains(f) {
                    flags.push(f.clone());
                }
            }
            flags.truncate(20);
            if flags != now.item.flags {
                now.write(vec![("flags", json!(flags))], None)?;
                let mut entry = Map::new();
                entry.insert("by".into(), json!(w.by));
                entry.insert("kind".into(), json!("flags"));
                entry.insert("add".into(), json!(add));
                entry.insert("remove".into(), json!(gone));
                write::append_log(&p.dir, &it.id, entry)?;
            }
        }
        // Submitted together once the other lines acted ([`submit`]).
        Action::Finding { .. } | Action::Verdict { .. } => {}
    }
    Ok(())
}

/// What a reviewer's `finding` and `verdict` lines submitted ([`submit`]): what the chat is
/// told, whether the verdict was applied, and the comment for the item's agent when it was
/// reopened.
struct Submitted {
    said: Said,
    applied: bool,
    deliver: Option<String>,
}

/// A finding as v2's `submitReview` keeps it: its severity one of high, medium and low (else
/// medium), its file at most 500, its line a whole number or none, its text at most 2000.
fn kept_finding(severity: &str, file: &str, line: Option<f64>, text: &str) -> Value {
    let severity = if matches!(severity, "high" | "medium" | "low") {
        severity
    } else {
        "medium"
    };
    let line = line
        .filter(|l| l.is_finite() && l.fract() == 0.0)
        .map_or(Value::Null, |l| {
            if l.abs() < 9_007_199_254_740_992.0 {
                json!(l as i64)
            } else {
                json!(l)
            }
        });
    json!({"severity": severity, "file": edit::text(Some(&json!(file)), 500), "line": line,
        "text": edit::text(Some(&json!(text)), 2000)})
}

/// The reply's findings and last verdict, as v2's `turnEnded` gives them to `review.submit` and
/// as `submitReview` takes them, the agent the caller: its item's log says the review (`kind:
/// review`, `applied`); a verdict its role lets it make is applied (accepted, or reopened with
/// its comment, else the findings, for the item's agent), any other is a recommendation for
/// the user. A reopening with neither is refused once logged, as v2 does.
fn submit(f: &Fresh, w: &agent::Who, actions: &[Action]) -> Result<Submitted, HubError> {
    let (p, it) = f.at(w)?;
    allow(p, w, "review", it)?;
    let mut found = 0;
    let mut findings: Vec<Value> = Vec::new();
    let mut last: Option<(&str, &str)> = None;
    for a in actions {
        match a {
            Action::Finding {
                severity,
                file,
                line,
                text,
            } => {
                found += 1;
                if found <= 100 {
                    findings.push(kept_finding(severity, file, *line, text));
                }
            }
            Action::Verdict { verdict, comment } => last = Some((verdict, comment)),
            _ => {}
        }
    }
    findings.retain(|f| f["text"].as_str().is_some_and(|t| !t.is_empty()));
    let verdict = last
        .map(|(v, _)| v)
        .filter(|v| matches!(*v, "accept" | "reopen"))
        .unwrap_or("");
    let comment = last.map_or("", |(_, c)| c);
    let comment = js_trim(&edit::text(Some(&json!(comment)), 8000)).to_string();
    let status = if verdict == "accept" {
        "accepted"
    } else {
        "reopened"
    };
    let action = format!("status.{status}");
    let applied = !verdict.is_empty() && w.refusal(p, &p.items, &action, Some(it)).is_none();
    let mut entry = Map::new();
    entry.insert("by".into(), json!(w.by));
    entry.insert("kind".into(), json!("review"));
    entry.insert("findings".into(), json!(findings));
    if !verdict.is_empty() {
        entry.insert("verdict".into(), json!(verdict));
    }
    if !comment.is_empty() {
        entry.insert("comment".into(), json!(comment));
    }
    entry.insert("applied".into(), json!(applied));
    write::append_log(&p.dir, &it.id, entry)?;
    if !applied {
        let said = if verdict.is_empty() {
            findings_logged(found)
        } else {
            review_recommended(verdict)
        };
        return Ok(Submitted {
            said,
            applied,
            deliver: None,
        });
    }
    if status == "reopened" && comment.is_empty() && findings.is_empty() {
        return Err(bad("reopening needs a comment for the agent"));
    }
    let text = if comment.is_empty() {
        let line = |f: &Value| {
            let at = f["line"]
                .as_i64()
                .map_or_else(String::new, |l| format!(":{l}"));
            format!(
                "- {} {}{at} {}",
                f["severity"].as_str().unwrap_or(""),
                f["file"].as_str().unwrap_or(""),
                f["text"].as_str().unwrap_or("")
            )
        };
        findings.iter().map(line).collect::<Vec<_>>().join("\n")
    } else {
        comment
    };
    let mut extra = Map::new();
    if !text.is_empty() {
        extra.insert("comment".into(), json!(text));
    }
    extra.insert("reviewer".into(), json!(true));
    write::set_status_by(&f.all, p, it, status, &Map::new(), extra, &w.by, None)?;
    Ok(Submitted {
        said: review_applied(status),
        applied,
        deliver: (status == "reopened").then_some(text),
    })
}

/// The reply of chat `me`'s row last read (`linesRead`, the id of its last agent item then).
const READ: &str = "linesRead";

/// The row of chat `me` in item `item`'s runtime.
fn row_of<'a>(
    runtime: &'a mut Map<String, Value>,
    item: &str,
    me: &str,
) -> Option<&'a mut Map<String, Value>> {
    runtime
        .get_mut("items")?
        .get_mut(item)?
        .get_mut("chats")?
        .as_array_mut()?
        .iter_mut()
        .find(|c| c["chat"] == me)?
        .as_object_mut()
}

/// What the end of a turn did: what the chat is told, and its item's status before its lines
/// acted (none when no line acted).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    pub said: Vec<Said>,
    pub was: Option<String>,
    /// A reviewer's verdict reopened the item: `(project, item, comment)`, for the item's last
    /// worker chat (v2's `reviewMessage`, `Review → <nickname>`).
    pub deliver: Option<(String, String, String)>,
    /// A planner's `faustian-items` block with items in it: the drafts it makes, as its own
    /// `items.create` (the hub's, within the user's limits: [`planned`] says what came of it).
    pub plan: Option<Plan>,
}

/// A planner's block to make (v2's `items.create` of it, as the planner): its args, how many
/// items it has, and its lines not read (said after it).
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub args: Map<String, Value>,
    pub count: usize,
    pub problems: Vec<Said>,
}

/// What a planner's chat is told of its block once its `items.create` is answered (`refused`:
/// the refusal's words): its drafts made, or the refusal, then the lines not read.
pub fn planned(plan: &Plan, refused_with: Option<&str>) -> Vec<Said> {
    let first = match refused_with {
        None => drafts_made(plan.count),
        Some(e) => refused(e),
    };
    std::iter::once(first)
        .chain(plan.problems.iter().cloned())
        .collect()
}

/// Notes in chat `me`'s row of `item` that its reply `turn` was read.
fn mark_read(file: &Path, folder: &Path, item: &str, me: &str, turn: &str) {
    let (old, mut runtime) = start::read_runtime(file, folder);
    if let Some(row) = row_of(&mut runtime, item, me) {
        row.insert(READ.into(), json!(turn));
        let _ = start::save_runtime(file, old.as_deref(), &runtime);
    }
}

/// The turn of chat `me` ended with `reply`, its agent's own words in it (the hub's, never the
/// user's message or a tool's output), whose last item is `turn`: its closing `ITEM:` lines act
/// on its item, as v2's `turnEnded` makes them; what the chat is told of them, and its item's
/// status before them. A reply is read
/// once: its row says it was (`linesRead`), so the same reply read again (the hub started
/// again, or its end seen twice) does nothing. `home` and `folders`: the hub's.
pub fn turn_ended(
    home: Option<&Path>,
    folders: &[String],
    me: &str,
    turn: &str,
    reply: &str,
    seqs: &Seqs,
) -> Turn {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let f = Fresh::read(home, folders);
    seqs.seen(&f.all);
    let w = agent::who(&f.all, me);
    if w.item.is_empty() {
        return Turn::default();
    }
    let Ok((p, it)) = f.at(&w) else {
        return Turn::default();
    };
    let file = f.all.base.join(&p.id).join("runtime.json");
    let was = it.status.clone();
    {
        let (_, mut runtime) = start::read_runtime(&file, &p.folder);
        let read = row_of(&mut runtime, &w.item, me).and_then(|r| r.get(READ).cloned());
        if read.as_ref().and_then(Value::as_str) == Some(turn) {
            return Turn::default();
        }
    }
    if w.planner() {
        return plan_ended(&f, &w, &file, me, turn, reply, seqs, home, folders);
    }
    let lines = item_lines(reply);
    let mut said: Vec<Said> = lines.problems.iter().map(|p| not_read(p)).collect();
    let mut acted = false;
    for a in &lines.actions {
        if matches!(a, Action::Finding { .. } | Action::Verdict { .. }) {
            continue;
        }
        match act(&Fresh::read(home, folders), &w, a) {
            Ok(()) => acted = true,
            Err(e) => said.push(refused(&e.message)),
        }
    }
    // Its findings and verdict, together (v2's `review.submit`).
    let mut deliver = None;
    let reviewing = lines
        .actions
        .iter()
        .any(|a| matches!(a, Action::Finding { .. } | Action::Verdict { .. }));
    if reviewing {
        match submit(&Fresh::read(home, folders), &w, &lines.actions) {
            Ok(s) => {
                acted |= s.applied;
                said.push(s.said);
                deliver = s
                    .deliver
                    .map(|text| (w.project.clone(), w.item.clone(), text));
            }
            Err(e) => said.push(refused(&e.message)),
        }
    }
    // A reopened item is running again once its agent has taken the comment up.
    let finished = lines
        .actions
        .iter()
        .any(|a| matches!(a, Action::Done(_) | Action::Review(_)));
    if w.role == "worker" && was == "reopened" && !finished {
        let f = Fresh::read(home, folders);
        if let Ok((p, it)) = f.at(&w)
            && allow(p, &w, "status.running", it).is_ok()
        {
            let to = "running";
            acted |= write::set_status_by(&f.all, p, it, to, &Map::new(), Map::new(), &w.by, None)
                .is_ok();
        }
    }
    if !lines.actions.is_empty() || !lines.problems.is_empty() {
        mark_read(&file, &p.folder, &w.item, me, turn);
    }
    seqs.seen(&Projects::discover(home, folders));
    Turn {
        said,
        was: acted.then_some(was),
        deliver,
        plan: None,
    }
}

/// A planner's turn ended (v2's `turnEnded` for one): the last `faustian-items` block of its
/// reply, if any. One with items replaces the item's draft (the planner answers a change with the
/// whole block again): the drafts under it go first, as v2's window discards them, then its
/// items are for the hub to make as the planner's own `items.create`. A block's lines not read
/// are said.
#[allow(clippy::too_many_arguments)]
fn plan_ended(
    f: &Fresh,
    w: &agent::Who,
    file: &Path,
    me: &str,
    turn: &str,
    reply: &str,
    seqs: &Seqs,
    home: Option<&Path>,
    folders: &[String],
) -> Turn {
    let Some(block) = items_block(reply) else {
        return Turn::default();
    };
    let Ok((p, _)) = f.at(w) else {
        return Turn::default();
    };
    mark_read(file, &p.folder, &w.item, me, turn);
    let problems: Vec<Said> = block.problems.iter().map(|x| not_read(x)).collect();
    if block.items.is_empty() {
        return Turn {
            said: problems,
            ..Turn::default()
        };
    }
    let drafted = p.items.values().any(|e| {
        matches!(e, model::Entry::Item(i) if i.draft && i.parent.as_deref() == Some(w.item.as_str()))
    });
    if drafted {
        // v2's window does not look at what its discard answers.
        let _ = plan::discard(&f.all, p, &w.item);
        seqs.seen(&Projects::discover(home, folders));
    }
    let mut args = Map::new();
    args.insert("project".into(), json!(w.project));
    args.insert("item".into(), json!(w.item));
    args.insert("parent".into(), json!(w.item));
    let items: Vec<Value> = block.items.iter().map(Planned::to_json).collect();
    args.insert("items".into(), Value::Array(items));
    Turn {
        plan: Some(Plan {
            args,
            count: count_planned(&block.items),
            problems,
        }),
        ..Turn::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flag(add: &[&str], remove: &[&str]) -> Action {
        Action::Flag {
            add: add.iter().map(|s| s.to_string()).collect(),
            remove: remove.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// v2's workitems.test.js, its `itemLines` cases: the closing lines are read, in order.
    #[test]
    fn item_lines_are_read_at_the_end_of_a_reply_as_v2_reads_them() {
        let lines = item_lines(
            "I finished.\nITEM: flag: +risky -needs-design\nITEM: done: Added the page and 14 tests.\n",
        );
        assert_eq!(
            lines.actions,
            [
                flag(&["risky"], &["needs-design"]),
                Action::Done("Added the page and 14 tests.".into())
            ]
        );
        assert!(lines.problems.is_empty());
    }

    /// v2's workitems.test.js: a line quoting the protocol mid-reply is not read.
    #[test]
    fn item_lines_in_the_middle_of_a_reply_are_not_read() {
        let mid = item_lines("Use ITEM: done: x to report.\nThen I stopped.");
        assert_eq!(mid, Lines::default());
        let quoted = item_lines("ITEM: done: x\nThen I stopped.");
        assert_eq!(quoted, Lines::default());
    }

    /// v2's workitems.test.js: findings and verdicts; malformed lines are problems.
    #[test]
    fn findings_and_verdicts_are_read_and_malformed_lines_are_problems() {
        let rev = item_lines(
            "Review.\nITEM: finding: high src/a.js:42 Shown as a toast.\nITEM: verdict: reopen: Show it under the field.\nITEM: nonsense\nITEM: done:",
        );
        assert_eq!(
            rev.actions,
            [
                Action::Finding {
                    severity: "high".into(),
                    file: "src/a.js".into(),
                    line: Some(42.0),
                    text: "Shown as a toast.".into()
                },
                Action::Verdict {
                    verdict: "reopen".into(),
                    comment: "Show it under the field.".into()
                }
            ]
        );
        assert_eq!(
            rev.problems,
            ["not understood: ITEM: nonsense", "ITEM: done: needs text"]
        );
    }

    /// What v2's `itemLines` gives for these, asked of v2's protocol.js.
    #[test]
    fn item_lines_read_each_kind_as_v2s_protocol_does() {
        let one = |s: &str| item_lines(s);
        assert_eq!(one("x\nitem: done: a").actions, []);
        assert_eq!(
            one("x\n  ITEM:DONE : a b ").actions,
            [Action::Done("a b".into())]
        );
        assert_eq!(
            one("x\r\nITEM: review:\r\n").actions,
            [Action::Review(String::new())]
        );
        assert_eq!(
            one("x\nITEM: ask: Which one?").actions,
            [Action::Ask("Which one?".into())]
        );
        assert_eq!(one("x\nITEM: ask:").problems, ["ITEM: ask: needs text"]);
        assert_eq!(
            one("x\nITEM: flag: a,b -c +").actions,
            [flag(&["a", "b"], &["c"])]
        );
        assert_eq!(one("x\nITEM: flag: -").actions, [flag(&[], &[])]);
        assert_eq!(
            one("x\nITEM: flag:").problems,
            ["ITEM: flag: without flags"]
        );
        assert_eq!(
            one("x\nITEM: finding: Low C:\\a.js:7 t").actions,
            [Action::Finding {
                severity: "low".into(),
                file: "C:\\a.js".into(),
                line: Some(7.0),
                text: "t".into()
            }]
        );
        assert_eq!(
            one("x\nITEM: finding: medium a.js:x text").actions,
            [Action::Finding {
                severity: "medium".into(),
                file: "a.js:x".into(),
                line: None,
                text: "text".into()
            }]
        );
        assert_eq!(
            one("x\nITEM: finding: high a.js").problems,
            ["ITEM: finding: needs a severity, a file and text: high a.js"]
        );
        assert_eq!(
            one("x\nITEM: verdict: ACCEPT").actions,
            [Action::Verdict {
                verdict: "accept".into(),
                comment: String::new()
            }]
        );
        assert_eq!(
            one("x\nITEM: verdict: accept it").problems,
            ["ITEM: verdict: must be accept or reopen: accept it"]
        );
        let long = format!("x\nITEM: {}", "é".repeat(70));
        assert_eq!(
            one(&long).problems,
            [format!("not understood: ITEM: {}", "é".repeat(60))]
        );
        assert_eq!(one(""), Lines::default());
    }
}
