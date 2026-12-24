//! Item runner contract (7yk7kf): a project item's agent starts with the tool, model, effort,
//! mode and account written on the item itself.
//!
//! The values allowed, and the rules for odd input, come from `schema/hub/item-run.json`, which
//! the JS hub (`hub/item-run`) reads too. `schema/hub/item-run.cases.json` is the golden file
//! both must reproduce; the Rust side serves `faustian item start` and the Rust hub port.
//!
//! Rules, the same as the JS hub:
//! - An explicit `account` from the caller wins, then the item's field, then the account the
//!   item last used, then the project's default. Other fields: the item's, then the project's.
//! - A value that does not fit the tool, or an account outside the project's group, is refused
//!   with a message naming the field and the allowed values. Every problem is listed.
//! - `mode: bypassPermissions` is never taken from an item: the tool's default mode is used and
//!   a warning is returned for the item's log.
//! - An account whose limit is full is refused with its reset time; never another account.

use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The contract file, compiled in.
pub const SCHEMA_JSON: &str = include_str!("../../../schema/hub/item-run.json");

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    pub version: u32,
    pub fields: Vec<String>,
    pub fold_table: FoldTable,
    pub never_from_item: NeverFromItem,
    pub project_defaults: ProjectDefaults,
    pub tools: BTreeMap<String, ToolRules>,
}

/// Code points as hex; ranges are `[from, to, delta, step]`.
#[derive(Debug, Deserialize)]
pub struct FoldTable {
    pub drop: Vec<String>,
    pub map: BTreeMap<String, String>,
    pub ranges: Vec<(String, String, i64, u32)>,
}

#[derive(Debug, Deserialize)]
pub struct NeverFromItem {
    pub mode: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ProjectDefaults {
    pub tool: String,
    pub mode: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolRules {
    pub models: Vec<String>,
    pub model_pattern: String,
    pub model_pattern_hint: String,
    pub efforts: Vec<String>,
    pub modes: Vec<String>,
}

struct Compiled {
    schema: Schema,
    /// Tool names in the order the file lists them (as JS `Object.keys` gives them).
    tool_names: Vec<String>,
    patterns: BTreeMap<String, Regex>,
    fold_drop: Vec<u32>,
    fold_map: BTreeMap<u32, u32>,
    fold_ranges: Vec<(u32, u32, i64, u32)>,
}

fn hex(h: &str) -> u32 {
    u32::from_str_radix(h, 16).expect("foldTable code point is hex")
}

fn compiled() -> &'static Compiled {
    static C: OnceLock<Compiled> = OnceLock::new();
    C.get_or_init(|| {
        let schema: Schema =
            serde_json::from_str(SCHEMA_JSON).expect("schema/hub/item-run.json parses");
        let raw: Value = serde_json::from_str(SCHEMA_JSON).expect("schema parses");
        let tool_names = raw["tools"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        let patterns = schema
            .tools
            .iter()
            .map(|(k, t)| {
                (
                    k.clone(),
                    Regex::new(&t.model_pattern).expect("model pattern compiles"),
                )
            })
            .collect();
        let ft = &schema.fold_table;
        let fold_drop = ft.drop.iter().map(|h| hex(h)).collect();
        let fold_map = ft.map.iter().map(|(k, v)| (hex(k), hex(v))).collect();
        let fold_ranges = ft
            .ranges
            .iter()
            .map(|(a, b, d, st)| (hex(a), hex(b), *d, *st))
            .collect();
        Compiled {
            schema,
            tool_names,
            patterns,
            fold_drop,
            fold_map,
            fold_ranges,
        }
    })
}

/// The parsed contract.
pub fn schema() -> &'static Schema {
    &compiled().schema
}

/// Start the item's worker, or its reviewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Start,
    Review,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "start" => Some(Kind::Start),
            "review" => Some(Kind::Review),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------ text rules (schema "rules")

/// Exactly the space characters of schema rules.space (the same set as the JS hub).
fn is_space(c: char) -> bool {
    matches!(c,
        '\u{0009}'..='\u{000D}' | '\u{0020}' | '\u{0085}' | '\u{00A0}' | '\u{1680}'
        | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}'
        | '\u{3000}' | '\u{FEFF}')
}

fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// Group names and labels compare by this (schema rules.fold).
pub fn fold(s: &str) -> String {
    let c = compiled();
    let collapsed = trim(s)
        .split(is_space)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = String::new();
    for ch in collapsed.chars() {
        let cp = ch as u32;
        if c.fold_drop.contains(&cp) {
            continue;
        }
        let folded = c.fold_map.get(&cp).copied().unwrap_or_else(|| {
            c.fold_ranges
                .iter()
                .find(|(from, to, _, step)| {
                    cp >= *from && cp <= *to && (cp - from).is_multiple_of(*step)
                })
                .map(|(_, _, delta, _)| (cp as i64 + delta) as u32)
                .unwrap_or(cp)
        });
        out.push(char::from_u32(folded).unwrap_or(ch));
    }
    out
}

/// A value that is not the item's own: a string, trimmed; anything else counts as absent.
fn txt(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => trim(s).to_string(),
        _ => String::new(),
    }
}

fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Array(_) => "a list",
        Value::Number(_) => "a number",
        Value::Bool(_) => "true/false",
        _ => "an object",
    }
}

fn obj(v: Option<&Value>) -> Option<&Map<String, Value>> {
    v.and_then(Value::as_object)
}

/// A value the caller gave for `name`: text, absent, or refused naming the field.
fn given(raw: Option<&Value>, name: &str) -> Result<String, Value> {
    match raw {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => Ok(trim(s).to_string()),
        Some(other) => Err(
            json!({ "field": name, "value": "", "allowed": [], "message": format!("{name} must be text, not {}", kind_of(other)) }),
        ),
    }
}

/// A field as written on the item, or (v2 keeps unknown front matter there) in `extra`.
fn item_field(item: Option<&Map<String, Value>>, name: &str) -> Result<String, Value> {
    let mut raw = item.and_then(|i| i.get(name));
    if matches!(raw, None | Some(Value::Null)) {
        raw = obj(item.and_then(|i| i.get("extra"))).and_then(|e| e.get(name));
    }
    given(raw, name)
}

/// Just the value written on the item (empty when absent or not text).
pub fn field(item: &Value, name: &str) -> String {
    item_field(item.as_object(), name).unwrap_or_default()
}

// ------------------------------------------------------------------ accounts

type Account = Map<String, Value>;

fn is_full(a: &Account) -> bool {
    !matches!(
        a.get("limitFull"),
        None | Some(Value::Null) | Some(Value::Bool(false))
    )
}

enum Found<'a> {
    One(&'a Account),
    None,
    Ambiguous,
}

fn find_account<'a>(accounts: &[&'a Account], wanted: &str) -> Found<'a> {
    let w = trim(wanted);
    if w.is_empty() {
        return Found::None;
    }
    if let Some(a) = accounts.iter().find(|a| txt(a.get("id")) == w) {
        return Found::One(a);
    }
    let f = fold(w);
    let by_label: Vec<&&Account> = accounts
        .iter()
        .filter(|a| {
            let l = txt(a.get("label"));
            !l.is_empty() && fold(&l) == f
        })
        .collect();
    match by_label.len() {
        0 => Found::None,
        1 => Found::One(by_label[0]),
        _ => Found::Ambiguous,
    }
}

fn problem(field: &str, value: &str, allowed: &[String], message: String) -> Value {
    json!({ "field": field, "value": value, "allowed": allowed, "message": message })
}

const NO_ACCOUNT: &str = "no account of this tool is in the project's group";

fn check_account<'a>(
    accounts: &[&'a Account],
    project: Option<&Map<String, Value>>,
    tool: &str,
    wanted: &str,
    f: &str,
) -> Result<&'a Account, Value> {
    let project_group = txt(project.and_then(|p| p.get("group")));
    let pg = fold(&project_group);
    let in_group = |a: &Account| txt(a.get("tool")) == tool && fold(&txt(a.get("group"))) == pg;
    let usable: Vec<String> = accounts
        .iter()
        .filter(|a| in_group(a))
        .map(|a| txt(a.get("id")))
        .collect();
    let err = |value: &str, message: String, allowed: &[String], none: &str| {
        let tail = if allowed.is_empty() {
            none.to_string()
        } else {
            format!("accounts allowed: {}", allowed.join(", "))
        };
        problem(f, value, allowed, format!("{message}; {tail}"))
    };
    let mut seen = std::collections::BTreeSet::new();
    for a in accounts {
        let id = txt(a.get("id"));
        if !seen.insert(id.clone()) {
            return Err(problem(
                f,
                &id,
                &[],
                format!("the account list has more than one record with the id \"{id}\"; Faustian refuses to choose between them"),
            ));
        }
    }
    if wanted.is_empty() {
        return Err(err(
            "",
            format!("{f} is missing: which account? give {f} on the item or account when starting"),
            &usable,
            NO_ACCOUNT,
        ));
    }
    let a = match find_account(accounts, wanted) {
        Found::One(a) => a,
        Found::Ambiguous => {
            return Err(err(
                wanted,
                format!("{f} \"{wanted}\" is the label of more than one account; give its id"),
                &usable,
                NO_ACCOUNT,
            ))
        }
        Found::None => {
            return Err(err(
                wanted,
                format!("{f} \"{wanted}\" is not an account set up in Faustian"),
                &usable,
                NO_ACCOUNT,
            ))
        }
    };
    let id = txt(a.get("id"));
    let a_tool = txt(a.get("tool"));
    if a_tool != tool {
        let what = if a_tool.is_empty() {
            "an account with no tool".to_string()
        } else {
            format!("a {a_tool} account")
        };
        return Err(err(
            &id,
            format!("{f} \"{id}\" is {what}, the tool is {tool}"),
            &usable,
            NO_ACCOUNT,
        ));
    }
    let a_group = txt(a.get("group"));
    if fold(&a_group) != pg {
        let said = |g: &str| {
            if g.is_empty() {
                "no group".to_string()
            } else {
                format!("the group \"{g}\"")
            }
        };
        return Err(err(
            &id,
            format!(
                "{f} \"{id}\" is in {}, the project is in {}",
                said(&a_group),
                said(&project_group)
            ),
            &usable,
            NO_ACCOUNT,
        ));
    }
    if is_full(a) {
        let others: Vec<String> = accounts
            .iter()
            .filter(|x| txt(x.get("id")) != id && in_group(x) && !is_full(x))
            .map(|x| txt(x.get("id")))
            .collect();
        let resets = txt(a.get("resetsAt"));
        let until = if resets.is_empty() {
            String::new()
        } else {
            format!(" until {resets}")
        };
        return Err(err(
            &id,
            format!("{f} \"{id}\" has reached its usage limit{until}; Faustian does not move to another account by itself, give another account to start now"),
            &others,
            "no other account of this tool in the project's group is free",
        ));
    }
    Ok(a)
}

fn fail(errors: Vec<Value>) -> Value {
    let message = errors
        .iter()
        .map(|e| e["message"].as_str().unwrap_or_default().to_string())
        .collect::<Vec<_>>()
        .join(". ");
    json!({ "ok": false, "errors": errors, "message": message })
}

// ------------------------------------------------------------------ resolve

/// Resolve the options an item's agent starts with. `input` is
/// `{ item, project?: {group?, defaults?}, accounts?, args?: {account?}, lastAccount? }`;
/// the answer is `{ok: true, options, warnings}` or `{ok: false, errors, message}`,
/// exactly as `hub/item-run` gives it.
pub fn resolve(kind: Kind, input: &Value) -> Value {
    let c = compiled();
    let sc = &c.schema;
    let inp = input.as_object();
    let get = |k: &str| inp.and_then(|i| i.get(k));
    let item = obj(get("item"));
    let project = obj(get("project"));
    let defaults = obj(project.and_then(|p| p.get("defaults")));
    let args = obj(get("args"));
    let accounts: Vec<&Account> = get("accounts")
        .and_then(Value::as_array)
        .map(|xs| {
            xs.iter()
                .filter_map(Value::as_object)
                .filter(|a| !txt(a.get("id")).is_empty())
                .collect()
        })
        .unwrap_or_default();
    let def = |k: &str| txt(defaults.and_then(|d| d.get(k)));
    let review = kind == Kind::Review;

    let mut errors: Vec<Value> = vec![];
    let mut warnings: Vec<Value> = vec![];
    let mut options = Map::new();
    // Type errors are kept per field and listed in the fixed order tool, model, effort, mode, account.
    let mut type_err: BTreeMap<String, Value> = BTreeMap::new();
    let mut keep = |r: Result<String, Value>, key: &str| match r {
        Ok(v) => v,
        Err(e) => {
            type_err.entry(key.to_string()).or_insert(e);
            String::new()
        }
    };

    let account_field = if review { "reviewAccount" } else { "account" };
    let model_field = if review { "reviewModel" } else { "model" };
    let arg_account = keep(
        given(args.and_then(|a| a.get("account")), account_field),
        account_field,
    );
    let item_account = keep(item_field(item, account_field), account_field);
    let tool_value = keep(item_field(item, "tool"), "tool");
    let model = keep(item_field(item, model_field), model_field);
    let effort = if review {
        String::new()
    } else {
        keep(item_field(item, "effort"), "effort")
    };
    let mode = if review {
        String::new()
    } else {
        keep(item_field(item, "mode"), "mode")
    };
    let mut typed = |key: &str, errors: &mut Vec<Value>| match type_err.remove(key) {
        Some(e) => {
            errors.push(e);
            true
        }
        None => false,
    };

    if typed("tool", &mut errors) {
        return fail(errors);
    }

    let or = |xs: &[String]| {
        xs.iter()
            .find(|x| !x.is_empty())
            .cloned()
            .unwrap_or_default()
    };
    let mut tool = or(&[tool_value, def("tool"), sc.project_defaults.tool.clone()]);
    if review {
        let wanted = or(&[
            arg_account.clone(),
            item_account.clone(),
            def("reviewAccount"),
        ]);
        if let Found::One(ra) = find_account(&accounts, &wanted) {
            let t = txt(ra.get("tool"));
            if sc.tools.contains_key(&t) {
                tool = t;
            }
        }
    }
    let Some(t) = sc.tools.get(&tool) else {
        let allowed = c.tool_names.clone();
        let message = format!("tool \"{tool}\" is not known: use {}", allowed.join(", "));
        errors.push(problem("tool", &tool, &allowed, message));
        return fail(errors);
    };
    options.insert("tool".into(), json!(tool));

    let model = or(&[model, def(model_field)]);
    if !typed(model_field, &mut errors) && !model.is_empty() {
        if t.models.contains(&model) || c.patterns[&tool].is_match(&model) {
            options.insert("model".into(), json!(model));
        } else {
            let message = format!(
                "{model_field} \"{model}\" does not fit the tool {tool}: use {}, or {}",
                t.models.join(", "),
                t.model_pattern_hint
            );
            errors.push(problem(model_field, &model, &t.models, message));
        }
    }

    if !review {
        let effort = or(&[effort, def("effort")]);
        if !typed("effort", &mut errors) && !effort.is_empty() {
            if t.efforts.contains(&effort) {
                options.insert("effort".into(), json!(effort));
            } else {
                let message = format!(
                    "effort \"{effort}\" does not fit the tool {tool}: use {}",
                    t.efforts.join(", ")
                );
                errors.push(problem("effort", &effort, &t.efforts, message));
            }
        }
    }

    let never = &sc.never_from_item.mode;
    let dmode = def("mode");
    let dmode_ok = !dmode.is_empty() && t.modes.contains(&dmode) && !never.contains(&dmode);
    let fallback_mode = if dmode_ok {
        dmode.clone()
    } else {
        sc.project_defaults
            .mode
            .get(&tool)
            .cloned()
            .unwrap_or_default()
    };
    let use_fallback = |warnings: &mut Vec<Value>| {
        if !dmode.is_empty() && !dmode_ok {
            let why = if never.contains(&dmode) {
                "is never used".to_string()
            } else {
                format!("does not fit the tool {tool}")
            };
            warnings.push(json!({ "field": "mode", "value": dmode, "message": format!("the project's default mode \"{dmode}\" {why}; started in {fallback_mode} mode") }));
        }
        fallback_mode.clone()
    };
    if typed("mode", &mut errors) {
        // listed
    } else if !mode.is_empty() && never.contains(&mode) {
        warnings.push(json!({ "field": "mode", "value": mode, "message": format!("mode \"{mode}\" is never taken from an item; started in {fallback_mode} mode") }));
        let m = use_fallback(&mut warnings);
        options.insert("mode".into(), json!(m));
    } else if !mode.is_empty() && !t.modes.contains(&mode) {
        let allowed: Vec<String> = t
            .modes
            .iter()
            .filter(|m| !never.contains(m))
            .cloned()
            .collect();
        let message = format!(
            "mode \"{mode}\" does not fit the tool {tool}: use {}",
            allowed.join(", ")
        );
        errors.push(problem("mode", &mode, &allowed, message));
    } else {
        let m = if mode.is_empty() {
            use_fallback(&mut warnings)
        } else {
            mode
        };
        options.insert("mode".into(), json!(m));
    }

    if !typed(account_field, &mut errors) {
        let last = if review {
            String::new()
        } else {
            txt(get("lastAccount"))
        };
        let wanted = or(&[arg_account, item_account, last, def(account_field)]);
        match check_account(&accounts, project, &tool, &wanted, account_field) {
            Ok(a) => {
                options.insert("account".into(), json!(txt(a.get("id"))));
            }
            Err(e) => errors.push(e),
        }
    }

    if !errors.is_empty() {
        return fail(errors);
    }
    if review {
        let acc = txt(options.get("account"));
        let writer_account = item_field(item, "account").unwrap_or_default();
        let writer_model = item_field(item, "model").unwrap_or_default();
        if let Found::One(w) = find_account(&accounts, &writer_account) {
            if txt(w.get("id")) == acc && writer_model == txt(options.get("model")) {
                warnings.push(json!({ "field": "reviewAccount", "value": acc, "message": "the reviewer runs with the same model and account as the writer" }));
            }
        }
    }
    json!({ "ok": true, "options": Value::Object(options), "warnings": warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_loads() {
        assert_eq!(schema().version, 3);
        assert_eq!(compiled().tool_names, vec!["claude", "deepseek"]);
        assert!(schema().fields.iter().any(|f| f == "reviewAccount"));
    }

    #[test]
    fn folding() {
        assert_eq!(fold("  İş \u{00A0} Yeri "), "iş yeri");
        assert_eq!(fold("\u{FEFF}FAUSTIAN"), "faustian");
        assert_eq!(fold("ΟΔΟΣ"), fold("οδος"));
        assert_eq!(fold("fi\u{0307}kri"), "fikri");
        assert_eq!(fold("\u{A7DD}"), "\u{A7DD}");
        assert_eq!(fold("\u{212A}"), "\u{212A}");
        assert_eq!(fold("ÇĞÖŞÜ ПРИВЕТ Ё"), "çğöşü привет ё");
    }
}
