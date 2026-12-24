//! Item runner contract (7yk7kf): a project item's agent starts with the tool, model, effort,
//! mode and account written on the item itself.
//!
//! The values allowed come from `schema/hub/item-run.json`, which the JS hub (`hub/item-run`)
//! reads too. `schema/hub/item-run.cases.json` is the golden file both must reproduce; the Rust
//! side serves `faustian item start` and the Rust hub port.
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
    pub never_from_item: NeverFromItem,
    pub project_defaults: ProjectDefaults,
    pub tools: BTreeMap<String, ToolRules>,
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

/// The parsed contract.
pub fn schema() -> &'static Schema {
    static S: OnceLock<Schema> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str(SCHEMA_JSON).expect("schema/hub/item-run.json parses"))
}

/// The tool names in the order the contract file lists them (as JS `Object.keys` does).
fn tool_names() -> Vec<String> {
    let v: Value = serde_json::from_str(SCHEMA_JSON).expect("schema parses");
    v["tools"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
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

/// Lower case as `toLocaleLowerCase('tr-TR')`: dotted and dotless I keep their dots.
fn tr_lower(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'I' => "ı".to_string(),
            'İ' => "i".to_string(),
            c => c.to_lowercase().collect(),
        })
        .collect()
}

fn group_key(g: &str) -> String {
    tr_lower(&g.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        other => other.to_string(),
    }
}

/// A field as written: on the item itself, or (v2 keeps unknown front matter there) in `extra`.
pub fn field(item: &Value, name: &str) -> String {
    let raw = match item.get(name) {
        Some(v) => v,
        None => item
            .get("extra")
            .and_then(|e| e.get(name))
            .unwrap_or(&Value::Null),
    };
    s(raw).trim().to_string()
}

fn text(v: Option<&Value>) -> String {
    v.map(s).unwrap_or_default()
}

/// `a || b || c` over strings, as the JS does.
fn first(xs: &[String]) -> String {
    xs.iter()
        .find(|x| !x.is_empty())
        .cloned()
        .unwrap_or_default()
}

fn find_account<'a>(accounts: &'a [Value], wanted: &str) -> Option<&'a Value> {
    let w = wanted.trim();
    accounts
        .iter()
        .find(|a| text(a.get("id")) == w)
        .or_else(|| {
            accounts.iter().find(|a| {
                let l = text(a.get("label"));
                !l.is_empty() && tr_lower(&l) == tr_lower(w)
            })
        })
}

fn problem(field: &str, value: &str, allowed: &[String], message: String) -> Value {
    json!({ "field": field, "value": value, "allowed": allowed, "message": message })
}

fn check_account(input: &Value, tool: &str, wanted: &str, f: &str) -> Result<Value, Value> {
    let empty = vec![];
    let accounts = input
        .get("accounts")
        .and_then(Value::as_array)
        .unwrap_or(&empty);
    let project_group = text(input.get("project").and_then(|p| p.get("group")));
    let in_group = |a: &Value| {
        text(a.get("tool")) == tool && group_key(&text(a.get("group"))) == group_key(&project_group)
    };
    let usable: Vec<String> = accounts
        .iter()
        .filter(|a| in_group(a))
        .map(|a| text(a.get("id")))
        .collect();
    let err = |value: &str, message: String, allowed: &[String]| {
        let tail = if allowed.is_empty() {
            "; no account of this tool is in the project's group".to_string()
        } else {
            format!("; accounts allowed: {}", allowed.join(", "))
        };
        problem(f, value, allowed, format!("{message}{tail}"))
    };
    if wanted.is_empty() {
        return Err(err(
            "",
            format!("{f} is missing: which account? give {f} on the item or account when starting"),
            &usable,
        ));
    }
    let Some(a) = find_account(accounts, wanted) else {
        return Err(err(
            wanted,
            format!("{f} \"{wanted}\" is not an account set up in Faustian"),
            &usable,
        ));
    };
    let id = text(a.get("id"));
    let a_tool = text(a.get("tool"));
    if a_tool != tool {
        return Err(err(
            &id,
            format!("{f} \"{id}\" is a {a_tool} account, the tool is {tool}"),
            &usable,
        ));
    }
    let a_group = text(a.get("group"));
    if group_key(&a_group) != group_key(&project_group) {
        let said = |g: &str| {
            if g.trim().is_empty() {
                "no group".to_string()
            } else {
                format!("the group \"{}\"", g.trim())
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
        ));
    }
    if a.get("limitFull").and_then(Value::as_bool).unwrap_or(false) {
        let others: Vec<String> = accounts
            .iter()
            .filter(|x| {
                text(x.get("id")) != id
                    && in_group(x)
                    && !x.get("limitFull").and_then(Value::as_bool).unwrap_or(false)
            })
            .map(|x| text(x.get("id")))
            .collect();
        let resets = text(a.get("resetsAt"));
        let until = if resets.is_empty() {
            String::new()
        } else {
            format!(" until {resets}")
        };
        return Err(err(&id, format!("{f} \"{id}\" has reached its usage limit{until}; Faustian does not move to another account by itself, give another account to start now"), &others));
    }
    Ok(a.clone())
}

fn fail(errors: Vec<Value>) -> Value {
    let message = errors
        .iter()
        .map(|e| text(e.get("message")))
        .collect::<Vec<_>>()
        .join(". ");
    json!({ "ok": false, "errors": errors, "message": message })
}

/// Resolve the options an item's agent starts with. `input` is
/// `{ item, project?: {group?, defaults?}, accounts?, args?: {account?}, lastAccount? }`;
/// the answer is `{ok: true, options, warnings}` or `{ok: false, errors, message}`,
/// exactly as `hub/item-run` gives it.
pub fn resolve(kind: Kind, input: &Value) -> Value {
    let sc = schema();
    let null = Value::Null;
    let item = input.get("item").unwrap_or(&null);
    let defaults = input
        .get("project")
        .and_then(|p| p.get("defaults"))
        .unwrap_or(&null);
    let def = |k: &str| text(defaults.get(k));
    let arg_account = text(input.get("args").and_then(|a| a.get("account")));
    let empty = vec![];
    let accounts = input
        .get("accounts")
        .and_then(Value::as_array)
        .unwrap_or(&empty);

    let mut errors: Vec<Value> = vec![];
    let mut warnings: Vec<Value> = vec![];
    let mut options = Map::new();

    let mut tool = first(&[
        field(item, "tool"),
        def("tool"),
        sc.project_defaults.tool.clone(),
    ]);
    if kind == Kind::Review {
        let wanted = first(&[
            arg_account.clone(),
            field(item, "reviewAccount"),
            def("reviewAccount"),
        ]);
        if let Some(ra) = find_account(accounts, &wanted) {
            let t = text(ra.get("tool"));
            if sc.tools.contains_key(&t) {
                tool = t;
            }
        }
    }
    let Some(t) = sc.tools.get(&tool) else {
        let allowed = tool_names();
        errors.push(problem(
            "tool",
            &tool,
            &allowed,
            format!("tool \"{tool}\" is not known: use {}", allowed.join(", ")),
        ));
        return fail(errors);
    };
    options.insert("tool".into(), json!(tool));

    let model_field = if kind == Kind::Review {
        "reviewModel"
    } else {
        "model"
    };
    let model = first(&[
        field(item, model_field),
        def(if kind == Kind::Review {
            "reviewModel"
        } else {
            "model"
        }),
    ]);
    if !model.is_empty() {
        let re = Regex::new(&t.model_pattern).expect("model pattern compiles");
        if t.models.contains(&model) || re.is_match(&model) {
            options.insert("model".into(), json!(model));
        } else {
            errors.push(problem(
                model_field,
                &model,
                &t.models,
                format!(
                    "{model_field} \"{model}\" does not fit the tool {tool}: use {}, or {}",
                    t.models.join(", "),
                    t.model_pattern_hint
                ),
            ));
        }
    }

    if kind == Kind::Start {
        let effort = first(&[field(item, "effort"), def("effort")]);
        if !effort.is_empty() {
            if t.efforts.contains(&effort) {
                options.insert("effort".into(), json!(effort));
            } else {
                errors.push(problem(
                    "effort",
                    &effort,
                    &t.efforts,
                    format!(
                        "effort \"{effort}\" does not fit the tool {tool}: use {}",
                        t.efforts.join(", ")
                    ),
                ));
            }
        }
    }

    let never = &sc.never_from_item.mode;
    let dmode = def("mode");
    let fallback_mode = if !dmode.is_empty() && t.modes.contains(&dmode) && !never.contains(&dmode)
    {
        dmode
    } else {
        sc.project_defaults
            .mode
            .get(&tool)
            .cloned()
            .unwrap_or_default()
    };
    let mode = if kind == Kind::Start {
        field(item, "mode")
    } else {
        String::new()
    };
    if !mode.is_empty() && never.contains(&mode) {
        options.insert("mode".into(), json!(fallback_mode));
        warnings.push(json!({ "field": "mode", "value": mode, "message": format!("mode \"{mode}\" is never taken from an item; started in {fallback_mode} mode") }));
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
        let m = if mode.is_empty() { fallback_mode } else { mode };
        options.insert("mode".into(), json!(m));
    }

    let account_field = if kind == Kind::Review {
        "reviewAccount"
    } else {
        "account"
    };
    let wanted = first(&[
        arg_account,
        field(item, account_field),
        if kind == Kind::Start {
            text(input.get("lastAccount"))
        } else {
            String::new()
        },
        def(if kind == Kind::Review {
            "reviewAccount"
        } else {
            "account"
        }),
    ])
    .trim()
    .to_string();
    match check_account(input, &tool, &wanted, account_field) {
        Ok(a) => {
            options.insert("account".into(), json!(text(a.get("id"))));
        }
        Err(e) => errors.push(e),
    }

    if !errors.is_empty() {
        return fail(errors);
    }
    if kind == Kind::Review {
        let wa = field(item, "account");
        let wm = field(item, "model");
        let acc = text(options.get("account"));
        let om = text(options.get("model"));
        if !wa.is_empty() && wa == acc && wm == om {
            warnings.push(json!({ "field": "reviewAccount", "value": acc, "message": "the reviewer runs with the same model and account as the writer" }));
        }
    }
    json!({ "ok": true, "options": Value::Object(options), "warnings": warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_loads() {
        assert_eq!(schema().version, 1);
        assert_eq!(tool_names(), vec!["claude", "deepseek"]);
        assert!(schema().fields.iter().any(|f| f == "reviewAccount"));
    }

    #[test]
    fn turkish_lower() {
        assert_eq!(group_key("  İş  Yeri "), "iş yeri");
        assert_eq!(group_key("ISI"), "ısı");
    }
}
