//! `when` expressions: the part of VS Code's grammar plan/03 §3.5 keeps.
//!
//! `&&`, `||`, `!`, `==`, `!=`, parentheses, `in` and `not in`; `true` and `false`. A value
//! after `==` is a quoted string (`'chat'`, `"chat"`), a bare word (`grid`, `.md`) or a
//! number. No regular expressions (`=~`) and no ordering (`<`, `>=`, …): an expression that
//! uses them does not parse, so a VS Code binding that needs them is dropped and reported, not
//! half understood.
//!
//! An expression is evaluated against a [`Context`], the keys the focused elements set (plan/03
//! §3.5's table: `editorTextFocus`, `islandFocus`, `islandKind`, `paneKind`, `cardFocus`, …).
//! A key that is not set is false, and compares equal to nothing.

use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

/// The context keys and their values where a key was pressed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context(BTreeMap<String, Value>);

impl Context {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a key: `true` for a flag (`editorTextFocus`), a string for a kind (`islandKind`),
    /// a list for `in` (`resourceScheme in supportedSchemes`).
    pub fn set(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.0.insert(key.to_string(), value.into());
        self
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }
}

/// A parsed `when` expression.
#[derive(Clone, Debug, PartialEq)]
pub struct When(Expr);

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Const(bool),
    Key(String),
    Not(Box<Expr>),
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Eq(String, String),
    Ne(String, String),
    In(String, String),
    NotIn(String, String),
}

impl When {
    pub fn parse(text: &str) -> Result<When, String> {
        let tokens = lex(text)?;
        let mut p = Parser { tokens, at: 0 };
        let e = p.or()?;
        match p.peek() {
            None => Ok(When(e)),
            Some(t) => Err(format!("`{text}`: unexpected {t} after the expression")),
        }
    }

    pub fn eval(&self, cx: &Context) -> bool {
        eval(&self.0, cx)
    }

    /// The context keys the expression reads, sorted, each once.
    pub fn keys(&self) -> Vec<String> {
        let mut out = Vec::new();
        keys(&self.0, &mut out);
        out.sort();
        out.dedup();
        out
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Str(String),
    And,
    Or,
    Not,
    Eq,
    Ne,
    Open,
    Close,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Word(w) => write!(f, "`{w}`"),
            Tok::Str(s) => write!(f, "'{s}'"),
            Tok::And => f.write_str("`&&`"),
            Tok::Or => f.write_str("`||`"),
            Tok::Not => f.write_str("`!`"),
            Tok::Eq => f.write_str("`==`"),
            Tok::Ne => f.write_str("`!=`"),
            Tok::Open => f.write_str("`(`"),
            Tok::Close => f.write_str("`)`"),
        }
    }
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '-' | '/' | '$')
}

fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            c if c.is_whitespace() => i += 1,
            '&' if next == Some('&') => {
                out.push(Tok::And);
                i += 2;
            }
            '|' if next == Some('|') => {
                out.push(Tok::Or);
                i += 2;
            }
            '=' if next == Some('=') => {
                // VS Code also takes `===`.
                out.push(Tok::Eq);
                i += if chars.get(i + 2) == Some(&'=') { 3 } else { 2 };
            }
            '!' if next == Some('=') => {
                out.push(Tok::Ne);
                i += if chars.get(i + 2) == Some(&'=') { 3 } else { 2 };
            }
            '!' => {
                out.push(Tok::Not);
                i += 1;
            }
            '(' => {
                out.push(Tok::Open);
                i += 1;
            }
            ')' => {
                out.push(Tok::Close);
                i += 1;
            }
            '\'' | '"' => {
                let end = chars[i + 1..]
                    .iter()
                    .position(|&d| d == c)
                    .ok_or_else(|| format!("`{text}`: a string is not closed"))?;
                out.push(Tok::Str(chars[i + 1..i + 1 + end].iter().collect()));
                i += end + 2;
            }
            c if word_char(c) => {
                let len = chars[i..].iter().take_while(|&&d| word_char(d)).count();
                out.push(Tok::Word(chars[i..i + len].iter().collect()));
                i += len;
            }
            other => {
                return Err(format!(
                    "`{text}`: `{other}` is not part of the grammar kept"
                ));
            }
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.tokens.get(self.at).cloned();
        self.at += 1;
        t
    }

    fn or(&mut self) -> Result<Expr, String> {
        let mut all = vec![self.and()?];
        while self.peek() == Some(&Tok::Or) {
            self.at += 1;
            all.push(self.and()?);
        }
        Ok(if all.len() == 1 {
            all.remove(0)
        } else {
            Expr::Or(all)
        })
    }

    fn and(&mut self) -> Result<Expr, String> {
        let mut all = vec![self.unary()?];
        while self.peek() == Some(&Tok::And) {
            self.at += 1;
            all.push(self.unary()?);
        }
        Ok(if all.len() == 1 {
            all.remove(0)
        } else {
            Expr::And(all)
        })
    }

    fn unary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::Not) => Ok(Expr::Not(Box::new(self.unary()?))),
            Some(Tok::Open) => {
                let e = self.or()?;
                match self.next() {
                    Some(Tok::Close) => Ok(e),
                    _ => Err("a `(` is not closed".into()),
                }
            }
            Some(Tok::Word(w)) => self.term(w),
            Some(t) => Err(format!("{t} where a context key was expected")),
            None => Err("the expression ends where a context key was expected".into()),
        }
    }

    fn term(&mut self, key: String) -> Result<Expr, String> {
        match key.as_str() {
            "true" => return Ok(Expr::Const(true)),
            "false" => return Ok(Expr::Const(false)),
            _ => {}
        }
        match self.peek() {
            Some(Tok::Eq) | Some(Tok::Ne) => {
                let eq = self.next() == Some(Tok::Eq);
                let value = match self.next() {
                    Some(Tok::Word(w)) | Some(Tok::Str(w)) => w,
                    Some(t) => return Err(format!("{t} where a value was expected")),
                    None => return Err("the expression ends where a value was expected".into()),
                };
                Ok(if eq {
                    Expr::Eq(key, value)
                } else {
                    Expr::Ne(key, value)
                })
            }
            Some(Tok::Word(w)) if w == "in" => {
                self.at += 1;
                Ok(Expr::In(key, self.list_key()?))
            }
            Some(Tok::Word(w)) if w == "not" => {
                self.at += 1;
                match self.next() {
                    Some(Tok::Word(w)) if w == "in" => Ok(Expr::NotIn(key, self.list_key()?)),
                    _ => Err("`not` is only kept before `in`".into()),
                }
            }
            Some(Tok::Word(w)) => Err(format!(
                "`{w}` after `{key}`: an operator the grammar kept was expected"
            )),
            _ => Ok(Expr::Key(key)),
        }
    }

    fn list_key(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Word(w)) => Ok(w),
            _ => Err("`in` needs a context key after it".into()),
        }
    }
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

/// A context value as the text an `==` compares with.
fn as_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn equals(cx: &Context, key: &str, value: &str) -> bool {
    cx.get(key).and_then(as_text).is_some_and(|t| t == value)
}

fn contains(cx: &Context, key: &str, list: &str) -> bool {
    let Some(item) = cx.get(key).and_then(as_text) else {
        return false;
    };
    match cx.get(list) {
        Some(Value::Array(a)) => a.iter().filter_map(as_text).any(|t| t == item),
        Some(Value::Object(o)) => o.contains_key(&item),
        _ => false,
    }
}

fn eval(e: &Expr, cx: &Context) -> bool {
    match e {
        Expr::Const(b) => *b,
        Expr::Key(k) => truthy(cx.get(k)),
        Expr::Not(e) => !eval(e, cx),
        Expr::And(all) => all.iter().all(|e| eval(e, cx)),
        Expr::Or(all) => all.iter().any(|e| eval(e, cx)),
        Expr::Eq(k, v) => equals(cx, k, v),
        Expr::Ne(k, v) => !equals(cx, k, v),
        Expr::In(k, l) => contains(cx, k, l),
        Expr::NotIn(k, l) => !contains(cx, k, l),
    }
}

fn keys(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Const(_) => {}
        Expr::Key(k) | Expr::Eq(k, _) | Expr::Ne(k, _) => out.push(k.clone()),
        Expr::In(k, l) | Expr::NotIn(k, l) => {
            out.push(k.clone());
            out.push(l.clone());
        }
        Expr::Not(e) => keys(e, out),
        Expr::And(all) | Expr::Or(all) => all.iter().for_each(|e| keys(e, out)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn w(text: &str) -> When {
        When::parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
    }

    #[test]
    fn flags_and_precedence() {
        let cx = Context::new()
            .set("editorTextFocus", true)
            .set("editorReadonly", false);
        assert!(w("editorTextFocus").eval(&cx));
        assert!(!w("terminalFocus").eval(&cx));
        assert!(w("editorTextFocus && !editorReadonly").eval(&cx));
        // `&&` binds tighter than `||`.
        assert!(w("terminalFocus && listFocus || editorTextFocus").eval(&cx));
        assert!(!w("terminalFocus && (listFocus || editorTextFocus)").eval(&cx));
        assert!(w("!(terminalFocus || editorReadonly)").eval(&cx));
        assert!(w("true").eval(&cx) && !w("false").eval(&cx));
    }

    #[test]
    fn equality_with_quoted_bare_and_boolean_values() {
        let cx = Context::new()
            .set("islandKind", "chat")
            .set("layout", "grid")
            .set("resourceExtname", ".md")
            .set("cardFocus", true);
        assert!(w("islandKind == 'chat'").eval(&cx));
        assert!(w("islandKind == \"chat\"").eval(&cx));
        assert!(w("layout == grid").eval(&cx));
        assert!(w("layout === grid").eval(&cx));
        assert!(w("resourceExtname == .md").eval(&cx));
        assert!(w("islandKind != 'shell'").eval(&cx));
        assert!(w("cardFocus == true").eval(&cx));
        // A key that is not set equals nothing, and differs from everything.
        assert!(!w("paneKind == 'chat'").eval(&cx));
        assert!(w("paneKind != 'chat'").eval(&cx));
    }

    #[test]
    fn in_and_not_in() {
        let cx = Context::new()
            .set("resourceScheme", "file")
            .set("schemes", json!(["file", "untitled"]))
            .set("langs", json!({"rust": true}))
            .set("lang", "rust");
        assert!(w("resourceScheme in schemes").eval(&cx));
        assert!(w("lang in langs").eval(&cx));
        assert!(!w("resourceScheme not in schemes").eval(&cx));
        assert!(w("resourceScheme not in nothing").eval(&cx));
    }

    #[test]
    fn what_the_grammar_does_not_keep_is_refused() {
        for text in [
            "resourceFilename =~ /foo/",
            "config.editor.tabSize > 2",
            "a &&",
            "(a || b",
            "a b",
            "a == ",
            "'a'",
            "a not b",
        ] {
            assert!(When::parse(text).is_err(), "{text} parsed");
        }
    }

    #[test]
    fn keys_lists_what_is_read() {
        assert_eq!(
            w("cardFocus && !textInputFocus || islandKind == 'chat' && a in b").keys(),
            ["a", "b", "cardFocus", "islandKind", "textInputFocus"]
        );
    }
}
