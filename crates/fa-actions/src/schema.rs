//! The part of JSON Schema the registry's argument schemas use, checked by hand: `type`
//! (object, string, integer, boolean), `properties`, `required`, `additionalProperties: false`,
//! `enum`, `minimum`, `maximum` and `minLength`. A schema that uses anything else is refused,
//! so a new keyword cannot be silently ignored (tests/registry.rs checks every built-in one).

use serde_json::Value;

const KEYWORDS: [&str; 8] = [
    "type",
    "properties",
    "required",
    "additionalProperties",
    "enum",
    "minimum",
    "maximum",
    "minLength",
];

/// `Ok` if `value` fits `schema`; otherwise what does not, naming the argument.
pub fn validate(schema: &Value, value: &Value) -> Result<(), String> {
    at(schema, value, "")
}

fn at(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    let s = schema
        .as_object()
        .ok_or_else(|| format!("{}: the schema is not an object", name(path)))?;
    if let Some(k) = s.keys().find(|k| !KEYWORDS.contains(&k.as_str())) {
        return Err(format!(
            "{}: the schema uses `{k}`, which is not checked",
            name(path)
        ));
    }
    if let Some(t) = s.get("type").and_then(Value::as_str) {
        let fits = match t {
            "object" => value.is_object(),
            "string" => value.is_string(),
            "integer" => value.is_i64() || value.is_u64(),
            "boolean" => value.is_boolean(),
            other => return Err(format!("{}: unknown type `{other}`", name(path))),
        };
        if !fits {
            return Err(format!("{}: must be {}, is {value}", name(path), a(t)));
        }
    }
    if let Some(list) = s.get("enum").and_then(Value::as_array)
        && !list.contains(value)
    {
        let allowed: Vec<String> = list.iter().map(Value::to_string).collect();
        return Err(format!(
            "{}: must be one of {}",
            name(path),
            allowed.join(", ")
        ));
    }
    if let Some(n) = value.as_i64() {
        if let Some(min) = s.get("minimum").and_then(Value::as_i64)
            && n < min
        {
            return Err(format!("{}: must be at least {min}", name(path)));
        }
        if let Some(max) = s.get("maximum").and_then(Value::as_i64)
            && n > max
        {
            return Err(format!("{}: must be at most {max}", name(path)));
        }
    }
    if let (Some(text), Some(min)) = (value.as_str(), s.get("minLength").and_then(Value::as_u64))
        && (text.chars().count() as u64) < min
    {
        return Err(format!(
            "{}: must have at least {min} characters",
            name(path)
        ));
    }
    if let Some(obj) = value.as_object() {
        let props = s.get("properties").and_then(Value::as_object);
        for r in s
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let r = r.as_str().unwrap_or_default();
            if !obj.contains_key(r) {
                return Err(format!("{}: is required", name(&join(path, r))));
            }
        }
        for (k, v) in obj {
            match props.and_then(|p| p.get(k)) {
                Some(sub) => at(sub, v, &join(path, k))?,
                None if s.get("additionalProperties") == Some(&Value::Bool(false)) => {
                    return Err(format!("{}: is not an argument here", name(&join(path, k))));
                }
                None => {}
            }
        }
    }
    Ok(())
}

/// `Ok` if `schema` uses only the keywords [`validate`] checks, at every level, and its
/// `type`s are ones it knows.
pub fn check_schema(schema: &Value) -> Result<(), String> {
    walk(schema, "")
}

fn walk(schema: &Value, path: &str) -> Result<(), String> {
    let s = schema
        .as_object()
        .ok_or_else(|| format!("{}: the schema is not an object", name(path)))?;
    if let Some(k) = s.keys().find(|k| !KEYWORDS.contains(&k.as_str())) {
        return Err(format!(
            "{}: the schema uses `{k}`, which is not checked",
            name(path)
        ));
    }
    if let Some(t) = s.get("type")
        && !matches!(
            t.as_str(),
            Some("object" | "string" | "integer" | "boolean")
        )
    {
        return Err(format!("{}: unknown type {t}", name(path)));
    }
    for (k, sub) in s
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        walk(sub, &join(path, k))?;
    }
    Ok(())
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() {
        key.to_string()
    } else {
        format!("{path}.{key}")
    }
}

fn name(path: &str) -> String {
    if path.is_empty() {
        "the arguments".to_string()
    } else {
        format!("`{path}`")
    }
}

fn a(t: &str) -> String {
    match t {
        "object" => "an object".into(),
        "integer" => "an integer".into(),
        other => format!("a {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "index": { "type": "integer", "minimum": 1, "maximum": 9 },
                "mode": { "type": "string", "enum": ["grid", "stack"] },
                "task": { "type": "string", "minLength": 1 }
            },
            "required": ["index"],
            "additionalProperties": false
        })
    }

    #[test]
    fn fits() {
        validate(&schema(), &json!({"index": 3})).unwrap();
        validate(
            &schema(),
            &json!({"index": 9, "mode": "stack", "task": "x"}),
        )
        .unwrap();
    }

    #[test]
    fn each_rule_names_the_argument() {
        let s = schema();
        let err = |v: Value| validate(&s, &v).unwrap_err();
        assert_eq!(err(json!({})), "`index`: is required");
        assert_eq!(err(json!({"index": 0})), "`index`: must be at least 1");
        assert_eq!(err(json!({"index": 10})), "`index`: must be at most 9");
        assert_eq!(
            err(json!({"index": 1.5})),
            "`index`: must be an integer, is 1.5"
        );
        assert_eq!(
            err(json!({"index": "1"})),
            "`index`: must be an integer, is \"1\""
        );
        assert_eq!(
            err(json!({"index": 1, "mode": "focus"})),
            "`mode`: must be one of \"grid\", \"stack\""
        );
        assert_eq!(
            err(json!({"index": 1, "task": ""})),
            "`task`: must have at least 1 characters"
        );
        assert_eq!(
            err(json!({"index": 1, "extra": true})),
            "`extra`: is not an argument here"
        );
        assert_eq!(err(json!([1])), "the arguments: must be an object, is [1]");
    }

    #[test]
    fn an_unchecked_keyword_is_refused() {
        let s = json!({"type": "object", "pattern": "x"});
        assert_eq!(
            validate(&s, &json!({})).unwrap_err(),
            "the arguments: the schema uses `pattern`, which is not checked"
        );
    }
}
