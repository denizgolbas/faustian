//! A work item file: Markdown with front matter in the strict subset of YAML that Faustian writes
//! (`key: scalar` and `key: [scalar, ...]`). The format is v2's (`extension/workitems/frontmatter.js`)
//! and stays v2's: v2 and v3 read and write the same files. Anything outside the subset is refused,
//! never guessed at; such an item is shown with its error.
//!
//! The body has the description, then `## Acceptance` as a checklist and `## Result`.

use std::fmt;

/// A front matter value as v2 reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    /// `[a, b]`: always strings.
    List(Vec<String>),
}

impl Scalar {
    /// JavaScript's `String(v)`, which v2 applies to most fields.
    pub fn js_string(&self) -> String {
        match self {
            Scalar::Null => "null".into(),
            Scalar::Bool(b) => b.to_string(),
            Scalar::Int(n) => n.to_string(),
            Scalar::Float(f) => f.to_string(),
            Scalar::Str(s) => s.clone(),
            Scalar::List(l) => l.join(","),
        }
    }

    /// JavaScript's truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Scalar::Null => false,
            Scalar::Bool(b) => *b,
            Scalar::Int(n) => *n != 0,
            Scalar::Float(f) => *f != 0.0 && !f.is_nan(),
            Scalar::Str(s) => !s.is_empty(),
            Scalar::List(_) => true,
        }
    }
}

/// Why a file is not read: v2's English message, and a code with its args a page says in the
/// user's language; the line (1 is the first) when one is to blame.
#[derive(Debug, PartialEq)]
pub struct FrontMatterError {
    pub msg: String,
    pub code: &'static str,
    pub args: Box<serde_json::Value>,
    pub line: Option<usize>,
}

impl FrontMatterError {
    pub fn new(code: &'static str, args: serde_json::Value, msg: impl Into<String>) -> Self {
        FrontMatterError {
            msg: msg.into(),
            code,
            args: Box::new(args),
            line: None,
        }
    }

    /// The same, blamed on `line` unless a line is named already.
    pub fn at(mut self, line: usize) -> Self {
        self.line.get_or_insert(line);
        self
    }
}

impl fmt::Display for FrontMatterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

fn err<T>(
    code: &'static str,
    args: serde_json::Value,
    msg: impl Into<String>,
) -> Result<T, FrontMatterError> {
    Err(FrontMatterError::new(code, args, msg))
}

fn none() -> serde_json::Value {
    serde_json::json!({})
}

/// JavaScript's `\s` (and what `String.prototype.trim` takes off).
pub fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_space)
}

/// The first `n` characters, as v2's `slice(0, n)` in its messages.
fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

struct Read {
    value: Scalar,
    end: usize,
    quoted: bool,
}

/// One scalar starting at `t[i]`; a plain one stops at a `stops` character.
fn read_scalar(t: &[char], mut i: usize, stops: &[char]) -> Result<Read, FrontMatterError> {
    while t.get(i) == Some(&' ') {
        i += 1;
    }
    if t.get(i) == Some(&'"') {
        let mut j = i + 1;
        while j < t.len() && t[j] != '"' {
            j += if t[j] == '\\' { 2 } else { 1 };
        }
        if j >= t.len() {
            return err("unclosed_quote", none(), "unclosed quote");
        }
        let text: String = t[i..=j].iter().collect();
        return match serde_json::from_str::<String>(&text) {
            Ok(s) => Ok(Read {
                value: Scalar::Str(s),
                end: j + 1,
                quoted: true,
            }),
            Err(_) => err("bad_quote", none(), "a quoted value Faustian cannot read"),
        };
    }
    if t.get(i) == Some(&'\'') {
        let mut j = i + 1;
        let mut out = String::new();
        loop {
            if j >= t.len() {
                return err("unclosed_quote", none(), "unclosed quote");
            }
            if t[j] == '\'' {
                if t.get(j + 1) == Some(&'\'') {
                    out.push('\'');
                    j += 2;
                    continue;
                }
                break;
            }
            out.push(t[j]);
            j += 1;
        }
        return Ok(Read {
            value: Scalar::Str(out),
            end: j + 1,
            quoted: true,
        });
    }
    let mut j = i;
    while j < t.len() && !stops.contains(&t[j]) {
        if t[j] == '#' && j > 0 && t[j - 1] == ' ' {
            break;
        }
        j += 1;
    }
    let raw: String = t[i.min(j)..j].iter().collect();
    let raw = js_trim(&raw);
    if raw.starts_with(['&', '*', '!', '|', '>', '{']) {
        return err(
            "yaml_not_read",
            serde_json::json!({"text": head(raw, 20)}),
            format!("YAML Faustian does not read: {}", head(raw, 20)),
        );
    }
    Ok(Read {
        value: plain(raw),
        end: j,
        quoted: false,
    })
}

/// What a plain (unquoted) scalar means.
fn plain(raw: &str) -> Scalar {
    match raw {
        "" | "~" | "null" => return Scalar::Null,
        "true" => return Scalar::Bool(true),
        "false" => return Scalar::Bool(false),
        _ => {}
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let unsigned = raw.strip_prefix('-').unwrap_or(raw);
    if digits(unsigned) {
        // JavaScript's numbers: past 2^53 the text is kept.
        if let Ok(f) = raw.parse::<f64>()
            && f.abs() <= 9_007_199_254_740_991.0
        {
            return Scalar::Int(f as i64);
        }
        return Scalar::Str(raw.into());
    }
    if let Some((a, b)) = unsigned.split_once('.')
        && digits(a)
        && digits(b)
        && let Ok(f) = raw.parse::<f64>()
    {
        // As JavaScript writes it back: 3.0 is 3.
        if f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0 {
            return Scalar::Int(f as i64);
        }
        return Scalar::Float(f);
    }
    Scalar::Str(raw.into())
}

fn rest(t: &[char], i: usize) -> Result<(), FrontMatterError> {
    let after: String = t[i.min(t.len())..].iter().collect();
    let after = js_trim(&after);
    if !after.is_empty() && !after.starts_with('#') {
        return err(
            "unexpected_text",
            serde_json::json!({"text": head(after, 20)}),
            format!("unexpected text: {}", head(after, 20)),
        );
    }
    Ok(())
}

/// A key as v2's `/^([A-Za-z_][\w-]*):(?: |$)(.*)$/` reads it: the key and the value's text.
fn key_line(line: &str) -> Option<(&str, &str)> {
    let colon = line.find(':')?;
    let key = &line[..colon];
    let mut chars = key.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    let after = &line[colon + 1..];
    let value = if after.is_empty() {
        after
    } else {
        after.strip_prefix(' ')?
    };
    // `.` matches no line ending.
    if value.contains(['\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    Some((key, value))
}

/// The front matter, in its order, and the body. Refuses anything outside the subset.
/// A front matter key with its value and its line (1 is the first, the opening `---`).
pub type Field = (String, Scalar, usize);

fn not_closed(key: &str, at: usize) -> FrontMatterError {
    FrontMatterError::new(
        "list_not_closed",
        serde_json::json!({"key": key}),
        format!("{key}: list is not closed"),
    )
    .at(at)
}

pub fn parse(text: &str) -> Result<(Vec<Field>, String), FrontMatterError> {
    let src = text.strip_prefix('\u{feff}').unwrap_or(text);
    let src = src.replace("\r\n", "\n");
    if !src.starts_with("---\n") {
        return Err(FrontMatterError::new("no_front_matter", none(), "no front matter").at(1));
    }
    let Some(close) = src[3..].find("\n---").map(|c| c + 3) else {
        return Err(
            FrontMatterError::new("not_closed", none(), "front matter is not closed").at(1),
        );
    };
    if let Some(b) = src.as_bytes().get(close + 4)
        && *b != b'\n'
    {
        return Err(
            FrontMatterError::new("not_closed", none(), "front matter is not closed").at(1),
        );
    }
    let block = if close > 4 { &src[4..close] } else { "" };
    let body = src.get(close + 5..).unwrap_or("");
    let body = body.strip_prefix('\n').unwrap_or(body).to_string();
    let mut data: Vec<Field> = Vec::new();
    for (n, line) in block.split('\n').enumerate() {
        // The block starts on the second line.
        let at = n + 2;
        let t = js_trim(line);
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if line.starts_with(js_space) {
            return Err(FrontMatterError::new(
                "nested",
                none(),
                "nested or multi-line values are not read",
            )
            .at(at));
        }
        let Some((key, value)) = key_line(line) else {
            return Err(FrontMatterError::new(
                "bad_line",
                serde_json::json!({"text": head(line, 30)}),
                format!("a line Faustian cannot read: {}", head(line, 30)),
            )
            .at(at));
        };
        if data.iter().any(|(k, _, _)| k == key) {
            return Err(FrontMatterError::new(
                "given_twice",
                serde_json::json!({"key": key}),
                format!("{key} is given twice"),
            )
            .at(at));
        }
        let v: Vec<char> = value.chars().collect();
        let scalar = if js_trim(value).starts_with('[') {
            let mut list = Vec::new();
            let mut i = v.iter().position(|c| *c == '[').unwrap_or(0) + 1;
            loop {
                while v.get(i) == Some(&' ') {
                    i += 1;
                }
                if v.get(i) == Some(&']') {
                    i += 1;
                    break;
                }
                if i >= v.len() {
                    return Err(not_closed(key, at));
                }
                let item = read_scalar(&v, i, &[',', ']']).map_err(|e| e.at(at))?;
                if item.value != Scalar::Null || item.quoted {
                    list.push(item.value.js_string());
                }
                i = item.end;
                while v.get(i) == Some(&' ') {
                    i += 1;
                }
                match v.get(i) {
                    Some(',') => i += 1,
                    Some(']') => {
                        i += 1;
                        break;
                    }
                    _ => return Err(not_closed(key, at)),
                }
            }
            rest(&v, i).map_err(|e| e.at(at))?;
            Scalar::List(list)
        } else {
            let s = read_scalar(&v, 0, &[]).map_err(|e| e.at(at))?;
            rest(&v, s.end).map_err(|e| e.at(at))?;
            s.value
        };
        data.push((key.to_string(), scalar, at));
    }
    Ok((data, body))
}

/// An item's body: the description, the acceptance criteria and the result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
    pub description: String,
    pub criteria: Vec<(String, bool)>,
    pub result: String,
}

/// v2's `trim` of a section: leading blank lines and trailing white space off.
fn trim_section(lines: &[&str]) -> String {
    let text = lines.join("\n");
    let lead = text.len() - text.trim_start_matches(js_space).len();
    let text = match text[..lead].rfind('\n') {
        Some(n) => &text[n + 1..],
        None => &text[..],
    };
    text.trim_end_matches(js_space).to_string()
}

/// A `## Heading` line's heading.
fn heading(line: &str) -> Option<&str> {
    let after = line.strip_prefix("##")?;
    if !after.starts_with(js_space) {
        return None;
    }
    let h = js_trim(after);
    (!h.is_empty()).then_some(h)
}

/// A `- [ ] text` line: whether it is ticked, and its text.
fn criterion(line: &str) -> Option<(bool, &str)> {
    let l = line.trim_start_matches(js_space);
    let l = l.strip_prefix(['-', '*'])?;
    if !l.starts_with(js_space) {
        return None;
    }
    let l = l.trim_start_matches(js_space).strip_prefix('[')?;
    let mut c = l.chars();
    let mark = c.next()?;
    if !matches!(mark, ' ' | 'x' | 'X') {
        return None;
    }
    let l = c.as_str().strip_prefix(']')?;
    if !l.starts_with(js_space) {
        return None;
    }
    Some((mark != ' ', js_trim(l)))
}

pub fn parse_body(body: &str) -> Body {
    let mut description: Vec<&str> = Vec::new();
    let mut acceptance: Vec<&str> = Vec::new();
    let mut result: Vec<&str> = Vec::new();
    #[derive(PartialEq)]
    enum At {
        Description,
        Acceptance,
        Result,
    }
    let mut at = At::Description;
    for line in body.split('\n') {
        match heading(line) {
            Some(h) if h.eq_ignore_ascii_case("acceptance") => {
                at = At::Acceptance;
                acceptance.clear();
                continue;
            }
            Some(h) if h.eq_ignore_ascii_case("result") => {
                at = At::Result;
                result.clear();
                continue;
            }
            _ => {}
        }
        match at {
            At::Description => description.push(line),
            At::Acceptance => acceptance.push(line),
            At::Result => result.push(line),
        }
    }
    let mut criteria: Vec<(String, bool)> = Vec::new();
    for line in &acceptance {
        if let Some((done, text)) = criterion(line) {
            criteria.push((text.to_string(), done));
        } else if !js_trim(line).is_empty()
            && let Some(last) = criteria.last_mut()
        {
            last.0.push(' ');
            last.0.push_str(js_trim(line));
        }
    }
    Body {
        description: trim_section(&description),
        criteria,
        result: trim_section(&result),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get<'a>(d: &'a [Field], k: &str) -> &'a Scalar {
        &d.iter().find(|(x, _, _)| x == k).unwrap().1
    }

    #[test]
    fn reads_the_subset_faustian_writes() {
        let (d, body) = parse(
            "---\nid: ab12cd\norder: \"y\"\ntitle: 'It''s: here'\nflags: [p1, \"a, b\", hub]\nblockedBy: []\ndraft: true\nrev: 7\nsize: M # a comment\npr: https://example.com/pull/1\nempty:\n---\nBody\n",
        )
        .unwrap();
        assert_eq!(get(&d, "id"), &Scalar::Str("ab12cd".into()));
        assert_eq!(get(&d, "order"), &Scalar::Str("y".into()));
        assert_eq!(get(&d, "title"), &Scalar::Str("It's: here".into()));
        assert_eq!(
            get(&d, "flags"),
            &Scalar::List(vec!["p1".into(), "a, b".into(), "hub".into()])
        );
        assert_eq!(get(&d, "blockedBy"), &Scalar::List(vec![]));
        assert_eq!(get(&d, "draft"), &Scalar::Bool(true));
        assert_eq!(get(&d, "rev"), &Scalar::Int(7));
        assert_eq!(get(&d, "size"), &Scalar::Str("M".into()));
        assert_eq!(
            get(&d, "pr"),
            &Scalar::Str("https://example.com/pull/1".into())
        );
        assert_eq!(get(&d, "empty"), &Scalar::Null);
        assert_eq!(body, "Body\n");
    }

    #[test]
    fn refuses_what_is_outside_the_subset() {
        let no = |t: &str| parse(t).unwrap_err().msg;
        assert_eq!(no("id: x\n"), "no front matter");
        assert_eq!(no("---\nid: x\n"), "front matter is not closed");
        assert_eq!(no("---\nid: x\n---x\n"), "front matter is not closed");
        assert_eq!(
            no("---\nid: x\n  more: y\n---\n"),
            "nested or multi-line values are not read"
        );
        assert_eq!(no("---\nid: x\nid: y\n---\n"), "id is given twice");
        assert_eq!(
            no("---\na: &x y\n---\n"),
            "YAML Faustian does not read: &x y"
        );
        assert_eq!(no("---\na: [x, y\n---\n"), "a: list is not closed");
        assert_eq!(no("---\na: \"x\" y\n---\n"), "unexpected text: y");
        assert_eq!(no("---\na: \"x\n---\n"), "unclosed quote");
        assert_eq!(no("---\n- x\n---\n"), "a line Faustian cannot read: - x");
    }

    #[test]
    fn a_refusal_says_its_code_and_its_line() {
        let e = parse("---\nid: x\ntitle: [a\n---\n").unwrap_err();
        assert_eq!((e.code, e.line), ("list_not_closed", Some(3)));
        assert_eq!(*e.args, serde_json::json!({"key": "title"}));
        let e = parse("---\r\nid: x\r\nid: y\r\n---\r\n").unwrap_err();
        assert_eq!((e.code, e.line), ("given_twice", Some(3)));
        let e = parse("id: x\n").unwrap_err();
        assert_eq!((e.code, e.line), ("no_front_matter", Some(1)));
        let e = parse("---\na: \"x\" y\n---\n").unwrap_err();
        assert_eq!((e.code, e.line), ("unexpected_text", Some(2)));
        assert_eq!(*e.args, serde_json::json!({"text": "y"}));
    }

    #[test]
    fn numbers_as_javascript_reads_them() {
        let one = |v: &str| {
            let (d, _) = parse(&format!("---\na: {v}\n---\n")).unwrap();
            d[0].1.clone()
        };
        assert_eq!(one("007"), Scalar::Int(7));
        assert_eq!(one("-3"), Scalar::Int(-3));
        assert_eq!(one("3.0"), Scalar::Int(3));
        assert_eq!(one("2.5"), Scalar::Float(2.5));
        assert_eq!(one("1e5"), Scalar::Str("1e5".into()));
        assert_eq!(
            one("99999999999999999999"),
            Scalar::Str("99999999999999999999".into())
        );
    }

    #[test]
    fn crlf_and_a_byte_order_mark_are_read() {
        let (d, body) = parse("\u{feff}---\r\nid: x\r\n---\r\nText\r\n").unwrap();
        assert_eq!(d[0].1, Scalar::Str("x".into()));
        assert_eq!(body, "Text\n");
    }

    #[test]
    fn the_body_has_description_criteria_and_result() {
        let b = parse_body(
            "\n\nWhat to do.\n\nMore.\n\n## Atama\n\n- x\n\n## Acceptance\n\n- [ ] First\n  goes on\n- [x] Second\n* [X] Third\n\n## Result\n\nIt works.\n\n",
        );
        assert_eq!(b.description, "What to do.\n\nMore.\n\n## Atama\n\n- x");
        assert_eq!(
            b.criteria,
            vec![
                ("First goes on".to_string(), false),
                ("Second".to_string(), true),
                ("Third".to_string(), true)
            ]
        );
        assert_eq!(b.result, "It works.");
    }
}
