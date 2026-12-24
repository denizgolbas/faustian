//! The page outline for `read_page`: Chrome's accessibility tree (`Accessibility.getFullAXTree`)
//! written as an indented list, in the shape of v2's Playwright snapshot:
//!
//! ```text
//! - heading "Example Domain" [level=1] [ref=e5]
//! - link "Learn more" [ref=e9]
//! ```
//!
//! A ref is `e` + the node's `backendDOMNodeId`, so `click_element` needs no lookup table: the ref
//! itself names the DOM node. It stays valid while the node lives; after a navigation Chrome says
//! the node is gone and the tool says the ref is stale.

use serde_json::Value;
use std::collections::HashMap;
use std::fmt::Write;

/// Roles that only wrap other nodes; they are left out unless they carry a name.
const WRAPPERS: &[&str] = &[
    "generic",
    "none",
    "presentation",
    "GenericContainer",
    "Section",
    "LayoutTable",
    "LayoutTableRow",
    "LayoutTableCell",
    "Pre",
    "LineBreak",
    "InlineTextBox",
    "group",
];

/// Properties worth showing after the name.
const PROPS: &[&str] = &[
    "level", "checked", "pressed", "expanded", "selected", "disabled", "required", "readonly",
];

#[derive(Debug, Default)]
pub struct Outline {
    pub text: String,
    /// How many lines carry a ref.
    pub refs: usize,
    /// How many AX nodes Chrome returned.
    pub nodes: usize,
}

struct Node<'a> {
    role: &'a str,
    name: &'a str,
    ignored: bool,
    backend: Option<i64>,
    children: Vec<&'a str>,
    value: Option<String>,
    props: Vec<(String, String)>,
}

/// Builds the outline from the `nodes` array of `Accessibility.getFullAXTree`.
pub fn build(nodes: &[Value]) -> Outline {
    let mut by_id: HashMap<&str, Node> = HashMap::new();
    let mut root = None;
    for n in nodes {
        let Some(id) = n["nodeId"].as_str() else {
            continue;
        };
        if root.is_none() && n.get("parentId").is_none() {
            root = Some(id);
        }
        let props = n["properties"]
            .as_array()
            .map(|ps| {
                ps.iter()
                    .filter_map(|p| {
                        let name = p["name"].as_str()?;
                        if !PROPS.contains(&name) {
                            return None;
                        }
                        let v = &p["value"]["value"];
                        let v = match v {
                            Value::Bool(false) => return None,
                            Value::String(s) if s == "false" => return None,
                            Value::Bool(true) => String::new(),
                            Value::String(s) if s == "true" => String::new(),
                            Value::String(s) => s.clone(),
                            other => other.to_string(),
                        };
                        Some((name.to_string(), v))
                    })
                    .collect()
            })
            .unwrap_or_default();
        by_id.insert(
            id,
            Node {
                role: n["role"]["value"].as_str().unwrap_or(""),
                name: n["name"]["value"].as_str().unwrap_or(""),
                ignored: n["ignored"].as_bool().unwrap_or(false),
                backend: n["backendDOMNodeId"].as_i64(),
                children: n["childIds"]
                    .as_array()
                    .map(|c| c.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default(),
                value: match &n["value"]["value"] {
                    Value::String(s) if !s.is_empty() => Some(s.clone()),
                    Value::Number(x) => Some(x.to_string()),
                    _ => None,
                },
                props,
            },
        );
    }
    let mut out = Outline {
        nodes: nodes.len(),
        ..Outline::default()
    };
    if let Some(r) = root {
        // The root (RootWebArea) is the page itself: its children are the top level.
        if let Some(n) = by_id.get(r) {
            for c in &n.children {
                walk(&by_id, c, 0, "", &mut out);
            }
        }
    }
    out
}

fn walk(by_id: &HashMap<&str, Node>, id: &str, depth: usize, parent_name: &str, out: &mut Outline) {
    let Some(n) = by_id.get(id) else {
        return;
    };
    // Chrome's per-line text boxes repeat their StaticText; never part of the outline.
    if n.role == "InlineTextBox" {
        return;
    }
    let name = n.name.trim();
    let shown = if n.ignored {
        false
    } else if n.role == "StaticText" {
        // Text that only repeats its parent's name (a link's or button's) adds nothing.
        !name.is_empty() && !parent_name.contains(name)
    } else {
        !(WRAPPERS.contains(&n.role) && name.is_empty())
    };
    if !shown {
        for c in &n.children {
            walk(by_id, c, depth, parent_name, out);
        }
        return;
    }
    let pad = "  ".repeat(depth);
    if n.role == "StaticText" {
        let _ = writeln!(out.text, "{pad}- text: {}", quote(name));
        return;
    }
    let _ = write!(out.text, "{pad}- {}", n.role);
    if !name.is_empty() {
        let _ = write!(out.text, " {}", quote(name));
    }
    for (k, v) in &n.props {
        // Only headings' levels say something; lists and tree items repeat their nesting.
        if k == "level" && n.role != "heading" {
            continue;
        }
        if v.is_empty() {
            let _ = write!(out.text, " [{k}]");
        } else {
            let _ = write!(out.text, " [{k}={v}]");
        }
    }
    if let Some(b) = n.backend {
        let _ = write!(out.text, " [ref=e{b}]");
        out.refs += 1;
    }
    if let Some(v) = &n.value {
        let _ = write!(out.text, ": {}", quote(v));
    }
    out.text.push('\n');
    for c in &n.children {
        walk(by_id, c, depth + 1, name, out);
    }
}

fn quote(s: &str) -> String {
    let mut s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > 200 {
        s = s.chars().take(200).collect::<String>() + "…";
    }
    format!("\"{}\"", s.replace('"', "\\\""))
}

/// The DOM node a ref names (`e123` → 123).
pub fn parse_ref(r: &str) -> Option<i64> {
    r.strip_prefix('e')?.parse().ok().filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(
        id: &str,
        parent: Option<&str>,
        role: &str,
        name: &str,
        kids: &[&str],
        backend: i64,
    ) -> Value {
        let mut n = json!({
            "nodeId": id, "role": {"value": role}, "name": {"value": name},
            "childIds": kids, "backendDOMNodeId": backend, "ignored": false
        });
        if let Some(p) = parent {
            n["parentId"] = json!(p);
        }
        n
    }

    #[test]
    fn writes_roles_names_refs_and_skips_wrappers() {
        let mut h = node("2", Some("1"), "heading", "Example Domain", &["5"], 10);
        h["properties"] = json!([{"name": "level", "value": {"type": "integer", "value": 1}},
                                 {"name": "disabled", "value": {"type": "boolean", "value": false}}]);
        let mut tb = node("7", Some("3"), "textbox", "Search", &[], 14);
        tb["value"] = json!({"type": "string", "value": "rust"});
        let nodes = vec![
            node("1", None, "RootWebArea", "Example", &["2", "3"], 1),
            h,
            node("3", Some("1"), "generic", "", &["4", "6", "7"], 11),
            node("4", Some("3"), "link", "Learn \"more\"", &["8"], 12),
            node("5", Some("2"), "StaticText", "Example Domain", &[], 13),
            node("6", Some("3"), "StaticText", "Some  body\ntext", &["9"], 15),
            node("9", Some("6"), "InlineTextBox", "Some body", &[], 0),
            node("8", Some("4"), "StaticText", "Learn \"more\"", &[], 16),
            tb,
        ];
        let o = build(&nodes);
        assert_eq!(
            o.text,
            "- heading \"Example Domain\" [level=1] [ref=e10]\n\
             - link \"Learn \\\"more\\\"\" [ref=e12]\n\
             - text: \"Some body text\"\n\
             - textbox \"Search\" [ref=e14]: \"rust\"\n"
        );
        assert_eq!(o.refs, 3);
        assert_eq!(o.nodes, 9);
    }

    #[test]
    fn refs_round_trip() {
        assert_eq!(parse_ref("e42"), Some(42));
        assert_eq!(parse_ref("42"), None);
        assert_eq!(parse_ref("e0"), None);
        assert_eq!(parse_ref("ex"), None);
    }
}
