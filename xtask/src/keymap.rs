//! `cargo xtask keymap --vscode <checkout>`: VS Code's default key bindings for the commands in
//! `crates/fa-actions/keys/vscode-map.toml`, read from the MIT-licensed `microsoft/vscode`
//! sources (plan/03 §3.5; 00fyzh, UI-1.10).
//!
//! The checkout is data. This reads its TypeScript as text and its commit, tag and licence
//! through `git`; it runs nothing from it. It stops unless the licence at that commit is MIT.
//!
//! VS Code registers a key binding as an object with a `weight: KeybindingWeight.…` property:
//! `KeybindingsRegistry.registerCommandAndKeybindingRule({ id, weight, primary, when, … })`, an
//! `Action2` descriptor's `keybinding: { … }` (or a list of them), or an editor command's
//! `kbOpts: { … }`. This finds those objects, takes the command id from the object or the
//! descriptor around it, and evaluates the keys (`KeyMod.CtrlCmd | KeyCode.KeyP`, `KeyChord`)
//! and the `when` (`ContextKeyExpr.and(…)`, `RawContextKey`s) per OS, following
//! `KeybindingsRegistry.bindToCurrentPlatform` and the default-keybindings sort
//! (weight, then command). The result keeps only the mapped commands: the repository holds
//! those entries, not VS Code's whole table (the coordinator's condition).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use fa_actions::layers::Translation;
use serde_json::{Value, json};

const OSES: [(&str, Os); 3] = [("mac", Os::Mac), ("win", Os::Win), ("linux", Os::Linux)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Os {
    Mac,
    Win,
    Linux,
}

pub fn main(root: &Path, args: &[&str]) -> ExitCode {
    let ["--vscode", dir] = args else {
        eprintln!("usage: cargo xtask keymap --vscode <checkout of microsoft/vscode>");
        return ExitCode::from(2);
    };
    match run(root, Path::new(dir)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask keymap: {e}");
            ExitCode::FAILURE
        }
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

fn run(root: &Path, dir: &Path) -> Result<(), String> {
    let commit = git(dir, &["rev-parse", "HEAD"])?;
    let version = git(dir, &["describe", "--tags", "--exact-match", "HEAD"])
        .map_err(|e| format!("the checkout must sit on a release tag: {e}"))?;
    let licence = git(dir, &["show", "HEAD:LICENSE.txt"])?;
    if !licence.starts_with("MIT License")
        || !licence.contains("Copyright (c) 2015 - present Microsoft Corporation")
    {
        return Err("LICENSE.txt at this commit is not Microsoft's MIT licence; stopping".into());
    }

    let keys = root.join("crates/fa-actions/keys");
    let map_text = std::fs::read_to_string(keys.join("vscode-map.toml"))
        .map_err(|e| format!("vscode-map.toml: {e}"))?;
    let map = Translation::parse(&map_text)?;
    let mapped: BTreeSet<&str> = map.commands().collect();

    let src = dir.join("src/vs");
    let mut paths = Vec::new();
    walk(&src, &mut paths).map_err(|e| format!("{}: {e}", src.display()))?;
    paths.sort();
    let mut files = Vec::new();
    for p in &paths {
        let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let rel = p
            .strip_prefix(dir)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/");
        files.push(File::new(rel, &text));
    }
    let key_codes = key_codes(&files)?;
    let defs = Defs::collect(&files);

    let mut found = Vec::new();
    let mut unread = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        for (b, kind) in f.keybinding_objects() {
            let cx = Eval {
                files: &files,
                defs: &defs,
                codes: &key_codes,
                file: fi,
                os: Os::Mac,
                depth: 0,
            };
            match read_rule(&cx, b, kind) {
                Ok(Some(rule)) => found.push(rule),
                Ok(None) => {}
                Err(why) => unread.push(json!({
                    "at": format!("{}:{}", f.path, f.toks[b].line),
                    "why": why,
                })),
            }
        }
    }

    let header = header(&version, &commit, &licence);
    let mut coverage = serde_json::Map::new();
    coverage.insert(
        "source".into(),
        json!({"repository": "microsoft/vscode", "version": version, "commit": commit, "licence": "MIT"}),
    );
    let mut cmd_k_unmapped = BTreeSet::new();
    for (name, os) in OSES {
        let mut out: Vec<(i64, String, usize, Value)> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut dropped = Vec::new();
        let mut total = 0;
        let mut unmapped = BTreeSet::new();
        let mut bound = BTreeSet::new();
        for rule in &found {
            let cx = Eval {
                files: &files,
                defs: &defs,
                codes: &key_codes,
                file: rule.file,
                os,
                depth: 0,
            };
            let is_mapped = mapped.contains(rule.command.as_str());
            let bindings = match rule.bindings(&cx) {
                Ok(b) => b,
                Err(why) => {
                    if is_mapped {
                        dropped.push(json!({"command": rule.command, "at": rule.at, "why": why}));
                    }
                    continue;
                }
            };
            if bindings.is_empty() {
                continue;
            }
            let when = match rule.when(&cx) {
                Ok(w) => w,
                Err(why) => {
                    if is_mapped {
                        dropped.push(json!({"command": rule.command, "at": rule.at, "why": why}));
                    }
                    continue;
                }
            };
            for (rank, kb) in bindings.into_iter().enumerate() {
                total += 1;
                let Some(key) = render(kb, os, &key_codes) else {
                    if is_mapped {
                        dropped.push(json!({"command": rule.command, "at": rule.at, "why": format!("key {kb:#x} has no name")}));
                    }
                    continue;
                };
                if !is_mapped {
                    unmapped.insert(rule.command.clone());
                    let lead = if os == Os::Mac { "cmd+k " } else { "ctrl+k " };
                    if key.starts_with(lead) {
                        cmd_k_unmapped.insert(rule.command.clone());
                    }
                    continue;
                }
                if !seen.insert((key.clone(), rule.command.clone(), when.clone())) {
                    continue;
                }
                bound.insert(rule.command.clone());
                let mut e = serde_json::Map::new();
                e.insert("key".into(), json!(key));
                e.insert("command".into(), json!(rule.command));
                if let Some(w) = &when {
                    e.insert("when".into(), json!(w));
                }
                out.push((rule.weight, rule.command.clone(), rank, Value::Object(e)));
            }
        }
        // KeybindingsRegistry's default order: weight, then command, then primary before
        // secondary; a later entry wins a tie, as in VS Code.
        out.sort_by(|a, b| (a.0, &a.1, a.2).cmp(&(b.0, &b.1, b.2)));
        let mut text = header.clone();
        text.push_str("[\n");
        for (i, (_, _, _, e)) in out.iter().enumerate() {
            text.push_str("  ");
            text.push_str(&serde_json::to_string(e).expect("json"));
            text.push_str(if i + 1 < out.len() { ",\n" } else { "\n" });
        }
        text.push_str("]\n");
        let file = keys.join(format!("vscode-base-{name}.json"));
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
        let without: Vec<&str> = mapped
            .iter()
            .copied()
            .filter(|c| !bound.contains(*c))
            .collect();
        coverage.insert(
            name.into(),
            json!({
                "bindings": total,
                "kept": out.len(),
                "unmappedBindings": total - out.len() - dropped.len(),
                "unmappedCommands": unmapped.len(),
                "dropped": dropped,
                "mappedWithoutKey": without,
            }),
        );
        println!(
            "{name}: {} of {total} bindings kept, {} mapped dropped",
            out.len(),
            coverage[name]["dropped"].as_array().map_or(0, Vec::len)
        );
    }
    coverage.insert(
        "cmdKUnmapped".into(),
        json!(cmd_k_unmapped.into_iter().collect::<Vec<_>>()),
    );
    coverage.insert("unread".into(), Value::Array(unread));
    let file = keys.join("vscode-coverage.json");
    let mut text = serde_json::to_string_pretty(&Value::Object(coverage)).expect("json");
    text.push('\n');
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(())
}

fn header(version: &str, commit: &str, licence: &str) -> String {
    let mut h = format!(
        "// Generated by `cargo xtask keymap --vscode <checkout>`; do not edit.\n\
         // VS Code's default key bindings for the commands in vscode-map.toml, read from the\n\
         // microsoft/vscode sources at version {version}, commit {commit}.\n\
         // Only the mapped commands' entries are kept. Those sources are under this licence:\n//\n"
    );
    for line in licence.lines() {
        h.push_str("//");
        if !line.is_empty() {
            h.push(' ');
            h.push_str(line);
        }
        h.push('\n');
    }
    h
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if e.file_type()?.is_dir() {
            // Tests, and the separate Agent Sessions window, are not the editor's defaults.
            if name != "test" && name != "sessions" && name != "node_modules" {
                walk(&p, out)?;
            }
        } else if name.ends_with(".ts") && !name.ends_with(".d.ts") && !name.contains(".test.") {
            out.push(p);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Tokens

#[derive(Clone, Debug, PartialEq)]
enum T {
    Id(String),
    Str(String),
    Num(i64),
    P(&'static str),
    /// A template literal, a regular expression or a character this reader does not need.
    Opaque,
}

#[derive(Clone, Debug)]
struct Tok {
    t: T,
    line: usize,
}

const PUNCT: [&str; 30] = [
    "...", "===", "!==", "=>", "==", "!=", "&&", "||", "??", "?.", "<=", ">=", "(", ")", "[", "]",
    "{", "}", ",", ";", ":", ".", "?", "!", "=", "|", "&", "+", "-", "<",
];

fn lex(src: &str) -> Vec<Tok> {
    let s: Vec<char> = src.chars().collect();
    let mut out: Vec<Tok> = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let regex_may_follow = |out: &Vec<Tok>| match out.last().map(|t| &t.t) {
        None => true,
        Some(T::P(p)) => !matches!(*p, ")" | "]" | "}"),
        Some(T::Id(w)) => matches!(w.as_str(), "return" | "typeof" | "case" | "in" | "of"),
        _ => false,
    };
    while i < s.len() {
        let c = s[i];
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && s.get(i + 1) == Some(&'/') {
            while i < s.len() && s[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && s.get(i + 1) == Some(&'*') {
            i += 2;
            while i < s.len() && !(s[i] == '*' && s.get(i + 1) == Some(&'/')) {
                if s[i] == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 2;
            continue;
        }
        let at = line;
        if c == '\'' || c == '"' {
            let mut v = String::new();
            i += 1;
            while i < s.len() && s[i] != c && s[i] != '\n' {
                if s[i] == '\\' && i + 1 < s.len() {
                    i += 1;
                    v.push(match s[i] {
                        'n' => '\n',
                        't' => '\t',
                        o => o,
                    });
                } else {
                    v.push(s[i]);
                }
                i += 1;
            }
            i += 1;
            out.push(Tok {
                t: T::Str(v),
                line: at,
            });
            continue;
        }
        if c == '`' {
            i += 1;
            let mut depth = 0usize;
            while i < s.len() {
                match s[i] {
                    '\\' => i += 1,
                    '\n' => line += 1,
                    '$' if depth == 0 && s.get(i + 1) == Some(&'{') => {
                        depth = 1;
                        i += 1;
                    }
                    '{' if depth > 0 => depth += 1,
                    '}' if depth > 0 => depth -= 1,
                    '`' if depth == 0 => break,
                    _ => {}
                }
                i += 1;
            }
            i += 1;
            out.push(Tok {
                t: T::Opaque,
                line: at,
            });
            continue;
        }
        if c == '/' && regex_may_follow(&out) {
            i += 1;
            let mut class = false;
            while i < s.len() && s[i] != '\n' {
                match s[i] {
                    '\\' => i += 1,
                    '[' => class = true,
                    ']' => class = false,
                    '/' if !class => break,
                    _ => {}
                }
                i += 1;
            }
            i += 1;
            while i < s.len() && s[i].is_ascii_alphabetic() {
                i += 1;
            }
            out.push(Tok {
                t: T::Opaque,
                line: at,
            });
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let st = i;
            while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == '_' || s[i] == '$') {
                i += 1;
            }
            out.push(Tok {
                t: T::Id(s[st..i].iter().collect()),
                line: at,
            });
            continue;
        }
        if c.is_ascii_digit() {
            let st = i;
            while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == '_' || s[i] == '.') {
                i += 1;
            }
            let w: String = s[st..i].iter().filter(|c| **c != '_').collect();
            let n = if let Some(h) = w.strip_prefix("0x").or_else(|| w.strip_prefix("0X")) {
                i64::from_str_radix(h, 16).ok()
            } else {
                w.parse::<i64>().ok()
            };
            out.push(Tok {
                t: n.map_or(T::Opaque, T::Num),
                line: at,
            });
            continue;
        }
        let rest: String = s[i..(i + 3).min(s.len())].iter().collect();
        if let Some(p) = PUNCT.iter().find(|p| rest.starts_with(**p)) {
            i += p.chars().count();
            out.push(Tok {
                t: T::P(p),
                line: at,
            });
            continue;
        }
        i += 1;
        out.push(Tok {
            t: T::Opaque,
            line: at,
        });
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Files: tokens, matched brackets, and who owns each `{`

struct File {
    path: String,
    toks: Vec<Tok>,
    /// For an opening bracket, the index of its closing one.
    close: Vec<usize>,
    /// The innermost opening bracket that holds the token.
    parent: Vec<Option<usize>>,
}

impl File {
    fn new(path: String, text: &str) -> File {
        let toks = lex(text);
        let n = toks.len();
        let mut close = vec![usize::MAX; n];
        let mut parent = vec![None; n];
        let mut stack: Vec<usize> = Vec::new();
        for (i, t) in toks.iter().enumerate() {
            parent[i] = stack.last().copied();
            match t.t {
                T::P("(" | "[" | "{") => stack.push(i),
                T::P(p @ (")" | "]" | "}")) => {
                    let want = match p {
                        ")" => "(",
                        "]" => "[",
                        _ => "{",
                    };
                    // A stray closer (TypeScript this reader misread) ends the file's brackets.
                    match stack.last() {
                        Some(&o) if toks[o].t == T::P(want) => {
                            close[o] = i;
                            stack.pop();
                            parent[i] = stack.last().copied();
                        }
                        _ => {
                            stack.clear();
                        }
                    }
                }
                _ => {}
            }
        }
        File {
            path,
            toks,
            close,
            parent,
        }
    }

    fn t(&self, i: usize) -> &T {
        self.toks.get(i).map_or(&T::Opaque, |t| &t.t)
    }

    fn is(&self, i: usize, p: &str) -> bool {
        matches!(self.t(i), T::P(q) if *q == p)
    }

    fn id(&self, i: usize) -> Option<&str> {
        match self.t(i) {
            T::Id(w) => Some(w),
            _ => None,
        }
    }

    /// The name a `{` belongs to: `class X {`, `namespace X {`, `enum X {`, `const X = {`.
    fn owner(&self, b: usize) -> Option<String> {
        if b >= 2 && self.is(b - 1, "=") {
            return self.id(b - 2).map(str::to_string);
        }
        let mut k = b;
        while k > 0 && b - k < 40 {
            k -= 1;
            if matches!(self.t(k), T::P(";" | "{" | "}")) {
                break;
            }
            if let Some(w) = self.id(k)
                && matches!(w, "class" | "namespace" | "enum")
            {
                return self.id(k + 1).map(str::to_string);
            }
        }
        None
    }

    /// Top-level `name: value` properties of the object literal opened at `b`, as token ranges.
    fn props(&self, b: usize) -> HashMap<String, (usize, usize)> {
        let mut out = HashMap::new();
        let end = self.close[b];
        if end == usize::MAX {
            return out;
        }
        let mut i = b + 1;
        let mut start = i;
        while i <= end {
            if i == end || self.is(i, ",") {
                if let Some(name) = self.id(start)
                    && self.is(start + 1, ":")
                {
                    out.insert(name.to_string(), (start + 2, i));
                }
                start = i + 1;
                i += 1;
                continue;
            }
            if matches!(self.t(i), T::P("(" | "[" | "{")) && self.close[i] != usize::MAX {
                i = self.close[i] + 1;
            } else {
                i += 1;
            }
        }
        out
    }

    /// Objects with a `weight: KeybindingWeight…` property and some key, and the `keybindings`
    /// of a view's `openCommandActionDescriptor` (`ViewsService` registers those itself).
    fn keybinding_objects(&self) -> Vec<(usize, Kind)> {
        let mut out = Vec::new();
        for i in 0..self.toks.len() {
            if self.id(i) == Some("keybindings")
                && self.is(i + 1, ":")
                && self.is(i + 2, "{")
                && let Some(d) = self.parent[i]
                && d >= 2
                && self.is(d - 1, ":")
                && self.id(d - 2) == Some("openCommandActionDescriptor")
            {
                // `registerViewContainer(…)` adds `!LayoutModeContext`; `registerViews` does not.
                let mut p = self.parent[d];
                let mut container = false;
                while let Some(k) = p {
                    if self.is(k, "(") && k > 0 {
                        match self.id(k - 1) {
                            Some("registerViewContainer") => {
                                container = true;
                                break;
                            }
                            Some("registerViews") => break,
                            _ => {}
                        }
                    }
                    p = self.parent[k];
                }
                out.push((i + 2, Kind::View { container }));
                continue;
            }
            if self.id(i) != Some("weight") || !self.is(i + 1, ":") {
                continue;
            }
            let Some(b) = self.parent[i] else { continue };
            if !self.is(b, "{") || self.close[b] == usize::MAX {
                continue;
            }
            let props = self.props(b);
            let Some(&(ws, we)) = props.get("weight") else {
                continue;
            };
            if !(ws..we).any(|k| self.id(k) == Some("KeybindingWeight")) {
                continue;
            }
            if ["primary", "secondary", "mac", "win", "linux"]
                .iter()
                .any(|p| props.contains_key(*p))
            {
                out.push((b, Kind::Rule));
            }
        }
        out
    }

    /// Where the expression starting at `s` ends: the `;`, `,` or closing bracket after it.
    fn expr_end(&self, s: usize) -> usize {
        let mut end = s;
        while end < self.toks.len() && !matches!(self.t(end), T::P(";" | "," | ")" | "}" | "]")) {
            if matches!(self.t(end), T::P("(" | "[" | "{")) && self.close[end] != usize::MAX {
                end = self.close[end];
            }
            end += 1;
        }
        end
    }

    /// The object around the one opened at `b`, past any `( … )` or `[ … ]` between them.
    fn outer_object(&self, b: usize) -> Option<usize> {
        let mut p = self.parent[b]?;
        while !self.is(p, "{") {
            p = self.parent[p]?;
        }
        Some(p)
    }
}

// ---------------------------------------------------------------------------------------------
// Definitions: string constants, context keys, and constant expressions

#[derive(Clone, Debug, PartialEq)]
enum Def {
    Str(String),
    Key(String),
    Expr(usize, usize, usize),
    Ambiguous,
}

struct Defs {
    global: HashMap<String, Def>,
    local: Vec<HashMap<String, Def>>,
}

impl Defs {
    fn collect(files: &[File]) -> Defs {
        let mut d = Defs {
            global: HashMap::new(),
            local: Vec::new(),
        };
        for (fi, f) in files.iter().enumerate() {
            let mut local = HashMap::new();
            for i in 0..f.toks.len() {
                let Some(name) = f.id(i) else { continue };
                if i > 0 && f.is(i - 1, ".") {
                    continue;
                }
                let (value_at, assigned) = if f.is(i + 1, "=") {
                    (i + 2, true)
                } else if f.is(i + 1, ":") {
                    match (i + 2..(i + 14).min(f.toks.len()))
                        .find(|k| matches!(f.t(*k), T::P("=" | "," | ";" | "}" | ")" | "{" | "(")))
                    {
                        Some(k) if f.is(k, "=") => (k + 1, true),
                        _ => (i + 2, false),
                    }
                } else {
                    continue;
                };
                // `const X = { name: value }`: X's properties are constants too.
                let in_object = f.parent[i].is_some_and(|b| b > 0 && f.is(b - 1, "="));
                let def = if let T::Str(s) = f.t(value_at) {
                    if !(assigned || in_object)
                        || !matches!(f.t(value_at + 1), T::P(";" | "," | "}"))
                    {
                        continue;
                    }
                    Def::Str(s.clone())
                } else if f.id(value_at) == Some("new")
                    && f.id(value_at + 1) == Some("RawContextKey")
                {
                    let mut k = value_at + 2;
                    while k < f.toks.len() && !f.is(k, "(") && k < value_at + 12 {
                        k += 1;
                    }
                    match f.t(k + 1) {
                        T::Str(s) => Def::Key(s.clone()),
                        _ => continue,
                    }
                } else if (assigned && i > 0 && matches!(f.id(i - 1), Some("const" | "readonly")))
                    || (!assigned && in_object)
                {
                    Def::Expr(fi, value_at, f.expr_end(value_at))
                } else {
                    continue;
                };
                let scope = f.parent[i];
                let owner = scope.and_then(|b| f.owner(b));
                let mut names = Vec::new();
                if let Some(o) = &owner {
                    names.push(format!("{o}.{name}"));
                }
                let bare = match scope {
                    None => true,
                    Some(b) => {
                        // Inside a namespace the bare name is in use too.
                        let mut k = b;
                        let mut ns = false;
                        while k > 0 && b - k < 6 {
                            k -= 1;
                            if f.id(k) == Some("namespace") {
                                ns = true;
                            }
                        }
                        ns || owner.is_none()
                    }
                };
                for n in &names {
                    add(&mut local, n, def.clone());
                    add(&mut d.global, n, def.clone());
                }
                if bare {
                    add(&mut local, name, def.clone());
                    if scope.is_none() || owner.is_some() {
                        add(&mut d.global, name, def);
                    }
                }
            }
            d.local.push(local);
        }
        d
    }

    fn get(&self, file: usize, name: &str) -> Option<&Def> {
        self.local[file]
            .get(name)
            .filter(|d| **d != Def::Ambiguous)
            .or_else(|| self.global.get(name))
    }
}

fn add(map: &mut HashMap<String, Def>, name: &str, def: Def) {
    match map.get(name) {
        None => {
            map.insert(name.to_string(), def);
        }
        Some(old) if same(old, &def) => {}
        Some(_) => {
            map.insert(name.to_string(), Def::Ambiguous);
        }
    }
}

fn same(a: &Def, b: &Def) -> bool {
    match (a, b) {
        (Def::Str(x), Def::Str(y)) | (Def::Key(x), Def::Key(y)) => x == y,
        _ => false,
    }
}

/// `KeyCode` member names by value, read from `base/common/keyCodes.ts`.
fn key_codes(files: &[File]) -> Result<HashMap<String, i64>, String> {
    let f = files
        .iter()
        .find(|f| f.path.ends_with("base/common/keyCodes.ts"))
        .ok_or("base/common/keyCodes.ts is missing")?;
    let at = (0..f.toks.len())
        .find(|&i| f.id(i) == Some("enum") && f.id(i + 1) == Some("KeyCode"))
        .ok_or("no enum KeyCode")?;
    let b = at + 2;
    let mut out = HashMap::new();
    let mut next = 0i64;
    let mut i = b + 1;
    while i < f.close[b] {
        if let Some(name) = f.id(i) {
            if f.is(i + 1, "=") {
                next = match (f.t(i + 2), f.t(i + 3)) {
                    (T::P("-"), T::Num(n)) => -n,
                    (T::Num(n), _) => *n,
                    _ => return Err(format!("KeyCode.{name} has an odd value")),
                };
            }
            out.insert(name.to_string(), next);
            next += 1;
            while i < f.close[b] && !f.is(i, ",") {
                i += 1;
            }
        }
        i += 1;
    }
    if out.get("KeyA") != Some(&31) {
        return Err("KeyCode numbering is not the expected one".into());
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// Evaluation

const CTRL_CMD: i64 = 1 << 11;
const SHIFT: i64 = 1 << 10;
const ALT: i64 = 1 << 9;
const WIN_CTRL: i64 = 1 << 8;

#[derive(Clone, Debug)]
enum V {
    Num(i64),
    Str(String),
    Bool(bool),
    Undef,
    /// A `RawContextKey` by its key name.
    Key(String),
    /// A `when` clause and how tightly it binds (0 `||`, 1 `&&`, 2 comparison, 3 atom).
    When(String, u8),
    List(Vec<V>),
    /// An object literal: its file and its `{`.
    Obj(usize, usize),
}

struct Eval<'a> {
    files: &'a [File],
    defs: &'a Defs,
    codes: &'a HashMap<String, i64>,
    file: usize,
    os: Os,
    depth: usize,
}

impl Eval<'_> {
    fn f(&self) -> &File {
        &self.files[self.file]
    }

    fn range(&self, (s, e): (usize, usize)) -> Result<V, String> {
        let mut p = Parser {
            cx: self,
            i: s,
            end: e,
        };
        let v = p.ternary()?;
        if p.i < e {
            return Err(format!(
                "cannot read `{}` (line {})",
                p.show(),
                self.f().toks[p.i].line
            ));
        }
        Ok(v)
    }

    fn with_file(&self, file: usize) -> Result<Eval<'_>, String> {
        if self.depth > 20 {
            return Err("constants nest too deep".into());
        }
        Ok(Eval {
            files: self.files,
            defs: self.defs,
            codes: self.codes,
            file,
            os: self.os,
            depth: self.depth + 1,
        })
    }

    fn path(&self, path: &[String]) -> Result<V, String> {
        let joined = path.join(".");
        let last = path.last().map(String::as_str).unwrap_or_default();
        match path.first().map(String::as_str) {
            Some("KeyMod") => {
                return Ok(V::Num(match last {
                    "CtrlCmd" => CTRL_CMD,
                    "Shift" => SHIFT,
                    "Alt" => ALT,
                    "WinCtrl" => WIN_CTRL,
                    _ => return Err(format!("unknown {joined}")),
                }));
            }
            Some("KeyCode") => {
                return self
                    .codes
                    .get(last)
                    .map(|n| V::Num(*n))
                    .ok_or(format!("unknown {joined}"));
            }
            Some("KeybindingWeight") => {
                return Ok(V::Num(match last {
                    "EditorCore" => 0,
                    "EditorContrib" => 100,
                    "WorkbenchContrib" => 200,
                    "SessionsContrib" => 250,
                    "BuiltinExtension" => 300,
                    "ExternalExtension" => 400,
                    _ => return Err(format!("unknown {joined}")),
                }));
            }
            _ => {}
        }
        match joined.as_str() {
            "undefined" | "null" => return Ok(V::Undef),
            "true" => return Ok(V::Bool(true)),
            "false" => return Ok(V::Bool(false)),
            _ => {}
        }
        // The desktop app: native (Electron), not a web build, not Firefox or iOS.
        let flag = match last {
            "isMacintosh" | "isMac" if path.len() <= 2 => Some(self.os == Os::Mac),
            "isWindows" if path.len() <= 2 => Some(self.os == Os::Win),
            "isLinux" if path.len() <= 2 => Some(self.os == Os::Linux),
            "isNative" | "isElectron" if path.len() <= 2 => Some(true),
            "isWeb" | "isFirefox" | "isIOS" | "isSafari" | "isWebKit" | "isStandalone"
                if path.len() <= 2 =>
            {
                Some(false)
            }
            _ => None,
        };
        if let Some(b) = flag {
            return Ok(V::Bool(b));
        }
        let mut tries = vec![joined.clone()];
        if path.len() > 2 {
            tries.push(path[path.len() - 2..].join("."));
        }
        for name in tries {
            match self.defs.get(self.file, &name) {
                Some(Def::Str(s)) => return Ok(V::Str(s.clone())),
                Some(Def::Key(k)) => return Ok(V::Key(k.clone())),
                Some(Def::Expr(f, s, e)) => return self.with_file(*f)?.range((*s, *e)),
                Some(Def::Ambiguous) => return Err(format!("`{name}` has more than one value")),
                None => {}
            }
        }
        // `obj.prop`, where `obj` is an object literal constant; a missing property is
        // `undefined`, as in JavaScript.
        if path.len() >= 2
            && let Ok(V::Obj(f, b)) = self.path(&path[..path.len() - 1])
        {
            return match self.files[f].props(b).get(last) {
                Some(&r) => self.with_file(f)?.range(r),
                None => Ok(V::Undef),
            };
        }
        Err(format!("unknown `{joined}`"))
    }
}

struct Parser<'a, 'b> {
    cx: &'a Eval<'b>,
    i: usize,
    end: usize,
}

impl Parser<'_, '_> {
    fn t(&self) -> &T {
        if self.i >= self.end {
            return &T::Opaque;
        }
        self.cx.f().t(self.i)
    }

    fn at(&self, p: &str) -> bool {
        self.i < self.end && self.cx.f().is(self.i, p)
    }

    fn eat(&mut self, p: &str) -> bool {
        let yes = self.at(p);
        if yes {
            self.i += 1;
        }
        yes
    }

    fn show(&self) -> String {
        let f = self.cx.f();
        (self.i..(self.i + 6).min(self.end))
            .map(|k| match f.t(k) {
                T::Id(w) => w.clone(),
                T::Str(s) => format!("'{s}'"),
                T::Num(n) => n.to_string(),
                T::P(p) => (*p).to_string(),
                T::Opaque => "…".into(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn fail<X>(&self) -> Result<X, String> {
        let line = self.cx.f().toks.get(self.i).map_or(0, |t| t.line);
        Err(format!("cannot read `{}` (line {line})", self.show()))
    }

    fn ternary(&mut self) -> Result<V, String> {
        let c = self.or()?;
        if !self.eat("?") {
            return Ok(c);
        }
        let yes = truthy(&c)?;
        let a = self.ternary()?;
        if !self.eat(":") {
            return self.fail();
        }
        let b = self.ternary()?;
        Ok(if yes { a } else { b })
    }

    fn or(&mut self) -> Result<V, String> {
        let mut v = self.and()?;
        while self.eat("||") {
            let r = self.and()?;
            v = V::Bool(truthy(&v)? || truthy(&r)?);
        }
        Ok(v)
    }

    fn and(&mut self) -> Result<V, String> {
        let mut v = self.bitor()?;
        while self.eat("&&") {
            let r = self.bitor()?;
            v = V::Bool(truthy(&v)? && truthy(&r)?);
        }
        Ok(v)
    }

    fn bitor(&mut self) -> Result<V, String> {
        let mut v = self.add()?;
        while self.eat("|") {
            let r = self.add()?;
            v = V::Num(num(&v)? | num(&r)?);
        }
        Ok(v)
    }

    fn add(&mut self) -> Result<V, String> {
        let mut v = self.unary()?;
        loop {
            if self.eat("+") {
                let r = self.unary()?;
                v = V::Num(num(&v)? + num(&r)?);
            } else if self.eat("-") {
                let r = self.unary()?;
                v = V::Num(num(&v)? - num(&r)?);
            } else {
                return Ok(v);
            }
        }
    }

    fn unary(&mut self) -> Result<V, String> {
        if self.eat("!") {
            let v = self.unary()?;
            return Ok(V::Bool(!truthy(&v)?));
        }
        if self.eat("-") {
            let v = self.unary()?;
            return Ok(V::Num(-num(&v)?));
        }
        let mut v = self.primary()?;
        // A TypeScript non-null assertion: `expr!`.
        while self.at("!")
            && matches!(
                self.cx.f().t(self.i + 1),
                T::P("," | ")" | ";" | "]" | "}" | ".")
            )
        {
            self.i += 1;
            if self.eat(".") {
                v = self.method(v)?;
            }
        }
        Ok(v)
    }

    fn args(&mut self) -> Result<Vec<V>, String> {
        let mut out = Vec::new();
        if !self.eat("(") {
            return self.fail();
        }
        while !self.eat(")") {
            out.push(self.ternary()?);
            if !self.eat(",") && !self.at(")") {
                return self.fail();
            }
        }
        Ok(out)
    }

    fn method(&mut self, v: V) -> Result<V, String> {
        let T::Id(m) = self.t().clone() else {
            return self.fail();
        };
        self.i += 1;
        let args = self.args()?;
        apply(&v, &m, &args)
    }

    fn primary(&mut self) -> Result<V, String> {
        match self.t().clone() {
            T::Num(n) => {
                self.i += 1;
                Ok(V::Num(n))
            }
            T::Str(s) => {
                self.i += 1;
                Ok(V::Str(s))
            }
            T::P("(") => {
                self.i += 1;
                let v = self.ternary()?;
                if !self.eat(")") {
                    return self.fail();
                }
                self.tail(v)
            }
            T::P("{") if self.cx.f().close[self.i] != usize::MAX => {
                let b = self.i;
                self.i = self.cx.f().close[b] + 1;
                Ok(V::Obj(self.cx.file, b))
            }
            T::P("[") => {
                self.i += 1;
                let mut out = Vec::new();
                while !self.eat("]") {
                    out.push(self.ternary()?);
                    if !self.eat(",") && !self.at("]") {
                        return self.fail();
                    }
                }
                Ok(V::List(out))
            }
            T::Id(_) => {
                let mut path = Vec::new();
                while let T::Id(w) = self.t().clone() {
                    path.push(w);
                    self.i += 1;
                    if !(self.at(".") && matches!(self.cx.f().t(self.i + 1), T::Id(_))) {
                        break;
                    }
                    self.i += 1;
                }
                if self.at("(") {
                    let args = self.args()?;
                    let v = self.call(&path, &args)?;
                    return self.tail(v);
                }
                let v = self.cx.path(&path)?;
                self.tail(v)
            }
            _ => self.fail(),
        }
    }

    /// `.method(…)` calls after a value.
    fn tail(&mut self, mut v: V) -> Result<V, String> {
        loop {
            if self.at(".") && matches!(self.cx.f().t(self.i + 1), T::Id(_)) {
                self.i += 1;
                v = self.method(v)?;
            } else if self.eat("[") {
                let k = num(&self.ternary()?)?;
                if !self.eat("]") {
                    return self.fail();
                }
                v = match v {
                    V::List(l) => l.get(k as usize).cloned().unwrap_or(V::Undef),
                    _ => return Err("an index into something not a list".into()),
                };
            } else {
                return Ok(v);
            }
        }
    }

    fn call(&mut self, path: &[String], args: &[V]) -> Result<V, String> {
        let name = path.join(".");
        if name == "KeyChord" {
            let [a, b] = args else {
                return Err("KeyChord takes two keys".into());
            };
            return Ok(V::Num(num(a)? | ((num(b)? & 0xFFFF) << 16)));
        }
        if let Some(f) = name.strip_prefix("ContextKeyExpr.") {
            return context_key_expr(f, args);
        }
        // `Key.method(…)`: the last part is a method of the value before it.
        if path.len() >= 2 {
            let v = self.cx.path(&path[..path.len() - 1])?;
            return apply(&v, &path[path.len() - 1], args);
        }
        Err(format!("cannot evaluate a call of `{name}`"))
    }
}

fn truthy(v: &V) -> Result<bool, String> {
    match v {
        V::Bool(b) => Ok(*b),
        V::Undef => Ok(false),
        V::Num(n) => Ok(*n != 0),
        V::Str(s) => Ok(!s.is_empty()),
        _ => Err("a context key used as a platform condition".into()),
    }
}

fn num(v: &V) -> Result<i64, String> {
    match v {
        V::Num(n) => Ok(*n),
        V::Undef => Ok(0),
        _ => Err(format!("{v:?} is not a key")),
    }
}

fn literal(v: &V) -> Result<String, String> {
    match v {
        V::Str(s) if !s.contains('\'') => Ok(format!("'{s}'")),
        V::Num(n) => Ok(n.to_string()),
        V::Bool(b) => Ok(b.to_string()),
        _ => Err(format!("{v:?} is not a value for a `when`")),
    }
}

fn key_name(v: &V) -> Result<String, String> {
    match v {
        V::Str(s) | V::Key(s) => Ok(s.clone()),
        _ => Err(format!("{v:?} is not a context key")),
    }
}

/// A value as a `when` clause; `None` for `undefined`.
fn when(v: &V) -> Result<Option<(String, u8)>, String> {
    match v {
        V::Undef => Ok(None),
        V::Key(k) => Ok(Some((k.clone(), 3))),
        V::When(s, p) => Ok(Some((s.clone(), *p))),
        V::Bool(b) => Ok(Some((b.to_string(), 3))),
        _ => Err(format!("{v:?} is not a `when`")),
    }
}

fn join(parts: &[V], op: &str, prec: u8) -> Result<V, String> {
    let mut out = Vec::new();
    for p in parts {
        if let Some((s, q)) = when(p)? {
            out.push(if q < prec { format!("({s})") } else { s });
        }
    }
    Ok(match out.len() {
        0 => V::Undef,
        1 => {
            let (s, p) =
                when(parts.iter().find(|p| !matches!(p, V::Undef)).unwrap())?.expect("one part");
            V::When(s, p)
        }
        _ => V::When(out.join(&format!(" {op} ")), prec),
    })
}

fn not(v: &V) -> Result<V, String> {
    Ok(match when(v)? {
        None => V::Undef,
        Some((s, 3)) => match s.strip_prefix('!') {
            Some(inner) if !inner.starts_with('(') => V::When(inner.to_string(), 3),
            _ => V::When(format!("!{s}"), 3),
        },
        Some((s, _)) => V::When(format!("!({s})"), 3),
    })
}

fn equals(key: &V, value: &V, yes: bool) -> Result<V, String> {
    let k = key_name(key)?;
    Ok(match value {
        V::Bool(b) if *b == yes => V::When(k, 3),
        V::Bool(_) => V::When(format!("!{k}"), 3),
        _ => V::When(
            format!("{k} {} {}", if yes { "==" } else { "!=" }, literal(value)?),
            2,
        ),
    })
}

fn context_key_expr(f: &str, a: &[V]) -> Result<V, String> {
    match (f, a) {
        ("and", _) => join(a, "&&", 1),
        ("or", _) => join(a, "||", 0),
        ("has", [k]) => Ok(V::When(key_name(k)?, 3)),
        ("not", [k]) => Ok(V::When(format!("!{}", key_name(k)?), 3)),
        ("equals", [k, v]) => equals(k, v, true),
        ("notEquals", [k, v]) => equals(k, v, false),
        ("in", [k, v]) => Ok(V::When(format!("{} in {}", key_name(k)?, key_name(v)?), 2)),
        ("notIn", [k, v]) => Ok(V::When(
            format!("{} not in {}", key_name(k)?, key_name(v)?),
            2,
        )),
        ("true", []) => Ok(V::When("true".into(), 3)),
        ("false", []) => Ok(V::When("false".into(), 3)),
        _ => Err(format!(
            "ContextKeyExpr.{f} is outside the `when` subset (plan/03 §3.5)"
        )),
    }
}

fn apply(v: &V, m: &str, a: &[V]) -> Result<V, String> {
    match (m, a) {
        ("toNegated" | "negate", []) => not(v),
        ("isEqualTo", [x]) => equals(v, x, true),
        ("notEqualsTo", [x]) => equals(v, x, false),
        _ => Err(format!(
            ".{m}() is outside the `when` subset (plan/03 §3.5)"
        )),
    }
}

// ---------------------------------------------------------------------------------------------
// Rules

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Rule,
    View { container: bool },
}

struct Rule {
    kind: Kind,
    file: usize,
    /// The key binding object.
    object: usize,
    /// The descriptor around it, when the id is there.
    desc: Option<usize>,
    command: String,
    weight: i64,
    at: String,
}

/// The rule at the object opened at `b`; `None` when it is in a branch the desktop app never
/// takes (`isWeb ? { … } : …`).
fn read_rule(cx: &Eval, b: usize, kind: Kind) -> Result<Option<Rule>, String> {
    let f = cx.f();
    // `cond ? { … } : …`: the condition before the `?`, back to the bracket, `:` or `,`.
    if b > 0 && f.is(b - 1, "?") {
        let mut s = b - 1;
        while s > 0 && !matches!(f.t(s - 1), T::P("(" | "," | ":" | "=" | "{" | "[")) {
            s -= 1;
        }
        if !truthy(&cx.range((s, b - 1))?)? {
            return Ok(None);
        }
    }
    let props = f.props(b);
    let (id_range, desc) = match props.get("id") {
        Some(r) => (*r, None),
        None => {
            let d = f
                .outer_object(b)
                .ok_or("a key binding outside any descriptor")?;
            let r = *f
                .props(d)
                .get("id")
                .ok_or("a key binding with no command id")?;
            (r, Some(d))
        }
    };
    let command = match cx.range(id_range)? {
        V::Str(s) => s,
        v => return Err(format!("the command id is {v:?}")),
    };
    let weight = match kind {
        Kind::Rule => num(&cx.range(props["weight"])?)?,
        Kind::View { .. } => 200,
    };
    Ok(Some(Rule {
        kind,
        file: cx.file,
        object: b,
        desc,
        command,
        weight,
        at: format!("{}:{}", f.path, f.toks[b].line),
    }))
}

impl Rule {
    /// The keys for this OS: the OS's own `{ primary, secondary }` if it has one, else the
    /// rule's (`bindToCurrentPlatform`).
    fn bindings(&self, cx: &Eval) -> Result<Vec<i64>, String> {
        let f = cx.f();
        let props = f.props(self.object);
        let os = match cx.os {
            Os::Mac => "mac",
            Os::Win => "win",
            Os::Linux => "linux",
        };
        let (file, src) = match props.get(os) {
            Some(&r) => match cx.range(r)? {
                V::Undef => (cx.file, props.clone()),
                V::Obj(f2, b2) => (f2, cx.files[f2].props(b2)),
                v => return Err(format!("`{os}:` is {v:?}")),
            },
            None => (cx.file, props.clone()),
        };
        let cx = &cx.with_file(file)?;
        let mut out = Vec::new();
        if let Some(&r) = src.get("primary") {
            let k = num(&cx.range(r)?)?;
            if k != 0 {
                out.push(k);
            }
        }
        if let Some(&r) = src.get("secondary") {
            match cx.range(r)? {
                V::List(l) => {
                    for v in l {
                        let k = num(&v)?;
                        if k != 0 {
                            out.push(k);
                        }
                    }
                }
                V::Undef => {}
                v => return Err(format!("`secondary:` is {v:?}")),
            }
        }
        Ok(out)
    }

    /// The `when`: the rule's own, or for a descriptor the `precondition` and the key binding's
    /// `when` (`kbExpr` for an editor command) together, as `registerAction2` does.
    fn when(&self, cx: &Eval) -> Result<Option<String>, String> {
        let f = cx.f();
        let props = f.props(self.object);
        let own = match props.get("when").or_else(|| props.get("kbExpr")) {
            Some(&r) => cx.range(r)?,
            None => V::Undef,
        };
        let pre = match (self.kind, self.desc.map(|d| f.props(d))) {
            (Kind::View { container: true }, _) => not(&cx.path(&["LayoutModeContext".into()])?)?,
            (Kind::View { container: false }, _) | (Kind::Rule, None) => V::Undef,
            (Kind::Rule, Some(p)) => match p.get("precondition") {
                Some(&r) => cx.range(r)?,
                None => V::Undef,
            },
        };
        Ok(when(&join(&[pre, own], "&&", 1)?)?.map(|(s, _)| s))
    }
}

/// VS Code's user-settings spelling of a key, as in its keybindings.json.
fn render(kb: i64, os: Os, codes: &HashMap<String, i64>) -> Option<String> {
    let first = part(kb & 0xFFFF, os, codes)?;
    let second = (kb >> 16) & 0xFFFF;
    if second == 0 {
        return Some(first);
    }
    Some(format!("{first} {}", part(second, os, codes)?))
}

fn part(p: i64, os: Os, codes: &HashMap<String, i64>) -> Option<String> {
    let code = p & 0xFF;
    let name = codes.iter().find(|(_, v)| **v == code)?.0.as_str();
    let key = label(name)?;
    let mut mods = Vec::new();
    let (ctrl, cmd) = match os {
        Os::Mac => (p & WIN_CTRL != 0, p & CTRL_CMD != 0),
        _ => (p & CTRL_CMD != 0, p & WIN_CTRL != 0),
    };
    if ctrl {
        mods.push("ctrl");
    }
    if p & SHIFT != 0 {
        mods.push("shift");
    }
    if p & ALT != 0 {
        mods.push("alt");
    }
    if cmd {
        mods.push(match os {
            Os::Mac => "cmd",
            Os::Win => "win",
            Os::Linux => "meta",
        });
    }
    mods.push(&key);
    Some(mods.join("+"))
}

fn label(name: &str) -> Option<String> {
    let fixed = match name {
        "Backspace" => "backspace",
        "Tab" => "tab",
        "Enter" => "enter",
        "Escape" => "escape",
        "Space" => "space",
        "PageUp" => "pageup",
        "PageDown" => "pagedown",
        "End" => "end",
        "Home" => "home",
        "LeftArrow" => "left",
        "UpArrow" => "up",
        "RightArrow" => "right",
        "DownArrow" => "down",
        "Insert" => "insert",
        "Delete" => "delete",
        "Semicolon" => ";",
        "Equal" => "=",
        "Comma" => ",",
        "Minus" => "-",
        "Period" => ".",
        "Slash" => "/",
        "Backquote" => "`",
        "BracketLeft" => "[",
        "Backslash" => "\\",
        "BracketRight" => "]",
        "Quote" => "'",
        "ContextMenu" => "contextmenu",
        "PauseBreak" => "pausebreak",
        "CapsLock" => "capslock",
        "NumLock" => "numlock",
        "ScrollLock" => "scrolllock",
        "IntlBackslash" => "oem_102",
        "NumpadMultiply" => "numpad_multiply",
        "NumpadAdd" => "numpad_add",
        "NumpadSubtract" => "numpad_subtract",
        "NumpadDecimal" => "numpad_decimal",
        "NumpadDivide" => "numpad_divide",
        _ => "",
    };
    if !fixed.is_empty() {
        return Some(fixed.into());
    }
    if let Some(d) = name.strip_prefix("Digit") {
        return Some(d.into());
    }
    if let Some(k) = name.strip_prefix("Key")
        && k.len() == 1
    {
        return Some(k.to_lowercase());
    }
    if let Some(n) = name.strip_prefix("Numpad")
        && n.len() == 1
    {
        return Some(format!("numpad{n}"));
    }
    if name.starts_with('F') && name[1..].parse::<u8>().is_ok() {
        return Some(name.to_lowercase());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(src: &str, expr: &str, os: Os) -> Result<V, String> {
        let text = format!(
            "export const enum KeyCode {{ DependsOnKbLayout = -1, Unknown = 0, {} }}\n{src}\nconst __x = {expr};",
            (1..31)
                .map(|i| format!("K{i}"))
                .chain((b'A'..=b'Z').map(|c| format!("Key{}", c as char)))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let files = vec![File::new("src/vs/base/common/keyCodes.ts".into(), &text)];
        let codes = {
            let mut c = key_codes(&files).unwrap();
            c.insert("LeftArrow".into(), 15);
            c
        };
        let defs = Defs::collect(&files);
        let cx = Eval {
            files: &files,
            defs: &defs,
            codes: &codes,
            file: 0,
            os,
            depth: 0,
        };
        cx.path(&["__x".to_string()])
    }

    fn when_of(src: &str, expr: &str) -> String {
        match eval(src, expr, Os::Mac).unwrap() {
            V::When(s, _) | V::Key(s) => s,
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn keys_per_os() {
        let codes: HashMap<String, i64> = [("KeyP".to_string(), 46), ("KeyK".into(), 41)]
            .into_iter()
            .chain([("LeftArrow".to_string(), 15)])
            .collect();
        let v = eval("", "KeyMod.CtrlCmd | KeyMod.Shift | KeyCode.KeyP", Os::Mac).unwrap();
        let kb = num(&v).unwrap();
        assert_eq!(render(kb, Os::Mac, &codes).unwrap(), "shift+cmd+p");
        assert_eq!(render(kb, Os::Win, &codes).unwrap(), "ctrl+shift+p");
        let v = eval(
            "",
            "KeyChord(KeyMod.CtrlCmd | KeyCode.KeyK, KeyMod.WinCtrl | KeyCode.LeftArrow)",
            Os::Mac,
        )
        .unwrap();
        let kb = num(&v).unwrap();
        assert_eq!(render(kb, Os::Mac, &codes).unwrap(), "cmd+k ctrl+left");
        assert_eq!(render(kb, Os::Linux, &codes).unwrap(), "ctrl+k meta+left");
        // Platform branches: the desktop app is native and not Firefox.
        let v = eval(
            "",
            "!isFirefox ? (KeyMod.CtrlCmd | KeyCode.KeyP) : undefined",
            Os::Win,
        )
        .unwrap();
        assert_eq!(render(num(&v).unwrap(), Os::Win, &codes).unwrap(), "ctrl+p");
        let v = eval("", "isWeb ? KeyCode.KeyP : 0", Os::Win).unwrap();
        assert_eq!(num(&v).unwrap(), 0);
    }

    #[test]
    fn when_clauses() {
        let keys = "export const A = new RawContextKey<boolean>('a', false);\n\
                    export namespace EditorContextKeys { export const focus = new RawContextKey<boolean>('editorFocus', false); }\n\
                    const Both = ContextKeyExpr.and(A, EditorContextKeys.focus);";
        assert_eq!(when_of(keys, "A"), "a");
        assert_eq!(when_of(keys, "A.toNegated()"), "!a");
        assert_eq!(when_of(keys, "Both"), "a && editorFocus");
        assert_eq!(
            when_of(
                keys,
                "ContextKeyExpr.or(Both, ContextKeyExpr.equals('view', 'x'))"
            ),
            "a && editorFocus || view == 'x'"
        );
        assert_eq!(
            when_of(
                keys,
                "ContextKeyExpr.and(ContextKeyExpr.or(A, ContextKeyExpr.has('b')), undefined)"
            ),
            "a || b"
        );
        assert_eq!(
            when_of(
                keys,
                "ContextKeyExpr.and(A, ContextKeyExpr.or(A, ContextKeyExpr.has('b')))!"
            ),
            "a && (a || b)"
        );
        assert_eq!(when_of(keys, "Both.negate()"), "!(a && editorFocus)");
        assert_eq!(when_of(keys, "A.isEqualTo(true)"), "a");
        assert!(eval(keys, "ContextKeyExpr.regex('a', /x/)", Os::Mac).is_err());
    }

    #[test]
    fn rules_and_their_ids() {
        let src = "const SPLIT = 'split.editor';\n\
            class Show { static readonly ID = 'show.all'; }\n\
            registerAction2(class extends Action2 { constructor() { super({ id: Show.ID, precondition: ContextKeyExpr.has('p'),\n\
              keybinding: { weight: KeybindingWeight.WorkbenchContrib, when: ContextKeyExpr.has('w'), primary: 1, secondary: [2] } }); } });\n\
            KeybindingsRegistry.registerCommandAndKeybindingRule({ id: SPLIT, weight: KeybindingWeight.EditorContrib + 1,\n\
              handler(a) { if (a) { return; } }, when: undefined, mac: { primary: 3 }, linux: { primary: 4 } });\n\
            const Cut = isNative ? registerCommand(new MultiCommand({ id: 'cut', kbOpts: (isNative ? { primary: 5, weight: KeybindingWeight.EditorContrib } : undefined) })) : undefined;\n\
            const Web = registerCommand(new MultiCommand({ id: 'web', kbOpts: (isWeb ? { primary: 6, weight: KeybindingWeight.EditorContrib } : undefined) }));";
        let files = vec![File::new("x.ts".into(), src)];
        let defs = Defs::collect(&files);
        let codes = HashMap::new();
        let cx = |os| Eval {
            files: &files,
            defs: &defs,
            codes: &codes,
            file: 0,
            os,
            depth: 0,
        };
        let rules: Vec<Rule> = files[0]
            .keybinding_objects()
            .into_iter()
            .filter_map(|(b, kind)| read_rule(&cx(Os::Mac), b, kind).unwrap())
            .collect();
        let got: Vec<_> = rules
            .iter()
            .map(|r| {
                (
                    r.command.as_str(),
                    r.weight,
                    r.bindings(&cx(Os::Mac)).unwrap(),
                    r.bindings(&cx(Os::Win)).unwrap(),
                    r.when(&cx(Os::Mac)).unwrap(),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    "show.all",
                    200,
                    vec![1, 2],
                    vec![1, 2],
                    Some("p && w".to_string())
                ),
                ("split.editor", 101, vec![3], vec![], None),
                ("cut", 100, vec![5], vec![5], None),
            ]
        );
    }
}
