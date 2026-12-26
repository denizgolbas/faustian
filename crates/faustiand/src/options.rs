//! A chat's settings (model, mode, effort) as the agent offers them (ACP `configOptions`), in
//! the rows v2's pages read: `{id, name, category, current, currentName, choices: [{value,
//! name, automatic?}]}`, select options only, grouped choices flattened. `automatic: true`
//! marks a choice that lets the agent act without asking, so a page need not know the rule.
//!
//! A mode that lets the agent act without asking (Claude's bypassPermissions or acceptEdits,
//! others' yolo, full access, "don't ask" and the like) is "automatic": `chat.option` sets one
//! only when it is confirmed, and a chat whose agent starts in one is set back to a mode that
//! asks (the hub never chooses an automatic mode by itself).

use serde_json::{Value, json};

/// Words that make a mode choice automatic (in its value or name, any case).
const AUTOMATIC: [&str; 7] = [
    "bypass", "yolo", "full", "auto", "accept", "never", "danger",
];

/// The rows of the agent's `configOptions` (none when it gave none).
pub fn parse(raw: &Value) -> Vec<Value> {
    raw.as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| {
            let id = o["id"].as_str()?;
            let choices: Vec<Value> = o["options"]
                .as_array()?
                .iter()
                .flat_map(|c| match c["options"].as_array() {
                    Some(group) => group.clone(),
                    None => vec![c.clone()],
                })
                .filter_map(|c| {
                    let value = c["value"].as_str()?;
                    let name = c["name"].as_str().unwrap_or(value);
                    Some(json!({"value": value, "name": name}))
                })
                .collect();
            if choices.is_empty() {
                return None;
            }
            let current = o["currentValue"].as_str().unwrap_or("");
            let current_name = choices
                .iter()
                .find(|c| c["value"] == current)
                .and_then(|c| c["name"].as_str())
                .unwrap_or(current);
            let mut row = json!({
                "id": id,
                "name": o["name"].as_str().unwrap_or(id),
                "category": o["category"].as_str().unwrap_or(""),
                "current": current,
                "currentName": current_name,
                "choices": choices,
            });
            let automatic: Vec<bool> = row["choices"]
                .as_array()?
                .iter()
                .map(|c| is_automatic(&row, c["value"].as_str().unwrap_or("")))
                .collect();
            for (c, a) in row["choices"].as_array_mut()?.iter_mut().zip(automatic) {
                if a {
                    c["automatic"] = json!(true);
                }
            }
            Some(row)
        })
        .collect()
}

/// Whether `option` decides how much the agent may do on its own.
/// ACP's category "mode", or an id that says so. A model or an effort (ACP's "model" and
/// "thought_level") is never a mode, though "model" contains "mode".
pub fn is_mode(option: &Value) -> bool {
    match option["category"].as_str().unwrap_or("") {
        "mode" => return true,
        "model" | "thought_level" => return false,
        _ => {}
    }
    let id = option["id"]
        .as_str()
        .unwrap_or("")
        .to_lowercase()
        .replace("model", "");
    ["mode", "approval", "permission"]
        .iter()
        .any(|w| id.contains(w))
}

/// Whether choosing `value` for `option` lets the agent act without asking.
pub fn is_automatic(option: &Value, value: &str) -> bool {
    if !is_mode(option) {
        return false;
    }
    let name = option["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["value"] == value)
        .and_then(|c| c["name"].as_str())
        .unwrap_or("");
    // "Don't ask" as "dont ask".
    let text = format!("{value} {name}")
        .to_lowercase()
        .replace(['\'', '\u{2019}'], "");
    AUTOMATIC.iter().any(|w| text.contains(w)) || dont_ask(&text)
}

/// "dont ask", "dontAsk", "dont-ask" and the like ("dont", at most one character, "ask").
fn dont_ask(text: &str) -> bool {
    text.match_indices("dont").any(|(i, _)| {
        let rest = &text[i + 4..];
        rest.starts_with("ask")
            || rest
                .chars()
                .next()
                .is_some_and(|c| rest[c.len_utf8()..].starts_with("ask"))
    })
}

/// A mode option whose current choice is automatic, and the choice that asks to set instead
/// ("default" when there is one, else the first that asks): `(option id, value, the current
/// choice's name, the new one's name)`.
pub fn safe_start(options: &[Value]) -> Option<(String, String, String, String)> {
    options.iter().find_map(|o| {
        let current = o["current"].as_str()?;
        if !is_automatic(o, current) {
            return None;
        }
        let choices = o["choices"].as_array()?;
        let asks = |c: &&Value| c["value"].as_str().is_some_and(|v| !is_automatic(o, v));
        let to = choices
            .iter()
            .filter(asks)
            .find(|c| c["value"] == "default")
            .or_else(|| choices.iter().find(asks))?;
        Some((
            o["id"].as_str()?.to_string(),
            to["value"].as_str()?.to_string(),
            o["currentName"].as_str().unwrap_or(current).to_string(),
            to["name"].as_str().unwrap_or("").to_string(),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claude(mode: &str) -> Value {
        json!([
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": mode,
             "options": [
                {"value": "default", "name": "Default"},
                {"value": "acceptEdits", "name": "Accept Edits"},
                {"value": "plan", "name": "Plan Mode"},
                {"value": "bypassPermissions", "name": "Bypass Permissions"}]},
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus",
             "options": [{"group": "Claude", "name": "Claude", "options": [
                {"value": "default", "name": "Default (recommended)"},
                {"value": "opus", "name": "Opus"}]}]},
            {"id": "broken"},
            {"id": "empty", "options": []}
        ])
    }

    #[test]
    fn options_read_as_v2s_rows() {
        let rows = parse(&claude("default"));
        assert_eq!(rows.len(), 2, "select options with choices only");
        assert_eq!(rows[0]["currentName"], "Default");
        assert_eq!(
            rows[1]["choices"].as_array().unwrap().len(),
            2,
            "groups flattened"
        );
        assert_eq!(
            (&rows[1]["current"], &rows[1]["currentName"]),
            (&json!("opus"), &json!("Opus"))
        );
        assert!(parse(&Value::Null).is_empty());
    }

    #[test]
    fn modes_that_act_without_asking_are_automatic_and_never_the_start() {
        let rows = parse(&claude("default"));
        let (mode, model) = (&rows[0], &rows[1]);
        assert!(is_automatic(mode, "bypassPermissions"));
        assert!(is_automatic(mode, "acceptEdits"));
        assert!(!is_automatic(mode, "plan") && !is_automatic(mode, "default"));
        assert!(!is_automatic(model, "opus"), "a model is no mode");
        let other = json!({"id": "approval", "choices": [{"value": "dontAsk", "name": "Don't ask"}, {"value": "dont-ask"}]});
        assert!(is_automatic(&other, "dontAsk") && is_automatic(&other, "dont-ask"));
        assert!(!is_automatic(&other, "ask"));
        let named =
            json!({"id": "approval", "choices": [{"value": "x", "name": "Don\u{2019}t ask"}]});
        assert!(is_automatic(&named, "x"), "an apostrophe in the name");

        // A model is no mode, whatever its id or choices say.
        let auto_model =
            json!({"id": "model", "category": "", "choices": [{"value": "auto", "name": "Auto"}]});
        assert!(
            !is_automatic(&auto_model, "auto"),
            "\"model\" contains \"mode\""
        );
        let effort = json!({"id": "mode_effort", "category": "thought_level", "choices": [{"value": "full"}]});
        assert!(!is_automatic(&effort, "full"));
        let custom =
            json!({"id": "permission_mode", "category": "_perms", "choices": [{"value": "yolo"}]});
        assert!(
            is_automatic(&custom, "yolo"),
            "a custom category goes by its id"
        );

        // Each row says which of its choices are automatic.
        let marked = |row: &Value| -> Vec<String> {
            row["choices"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["automatic"] == true)
                .map(|c| c["value"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(marked(mode), ["acceptEdits", "bypassPermissions"]);
        assert!(marked(model).is_empty());
        assert!(
            mode["choices"][0].get("automatic").is_none(),
            "absent, not false"
        );

        assert_eq!(safe_start(&rows), None, "a mode that asks stays");
        let auto = parse(&claude("bypassPermissions"));
        assert_eq!(
            safe_start(&auto),
            Some((
                "mode".into(),
                "default".into(),
                "Bypass Permissions".into(),
                "Default".into()
            ))
        );
    }
}
