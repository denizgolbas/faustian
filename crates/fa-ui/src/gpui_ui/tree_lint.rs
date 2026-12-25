//! Lint over GPUI's own dump of its accessibility tree (`Window::debug_a11y_tree_json`).
//!
//! GPUI builds the tree only while a screen reader is connected (zna5th), so a test that wants
//! to look at it has to switch it on first (`simulate_accessibility_activation` in the headless
//! test context). The dump lists the creating element's id (= the `test_id`) in debug builds,
//! which is where tests run.
//!
//! Every node that is not pure structure must carry a valid `test_id`, whose component segment
//! names a catalogue component, and is then held to that catalogue entry
//! (`faustian_tokens::COMPONENTS`, generated from `design/catalogue/components.json`): the role
//! it renders must be the entry's `gpui_role`, it must have a name when the entry wants one, and
//! static text must arrive as a value and not as a label. There is no second list of roles here.

use faustian_tokens::COMPONENTS;

use crate::a11y::TestId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeViolation {
    /// The node has no element id, or it is not a valid `test_id`.
    NoTestId {
        role: String,
        element: String,
    },
    /// The `test_id`'s component segment is not in the catalogue.
    UnknownComponent {
        test_id: String,
    },
    /// The node renders another role than the catalogue says.
    RoleMismatch {
        test_id: String,
        rendered: String,
        catalogue: String,
    },
    /// The catalogue wants a name and the node has none.
    NoName {
        test_id: String,
    },
    /// Static text without a value.
    NoValue {
        test_id: String,
    },
    /// Static text given as a label (zna5th: it would be nameless on Windows).
    StaticTextAsLabel {
        test_id: String,
    },
    DuplicateTestId {
        test_id: String,
    },
}

/// Roles of nodes that only structure the tree: the window root and unnamed containers without
/// an id of their own.
const STRUCTURAL: &[&str] = &["Window", "GenericContainer", "Unknown"];

pub fn lint_tree(json: &str) -> Result<Vec<TreeViolation>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let nodes = v["nodes"].as_object().ok_or("no `nodes` in the dump")?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for n in nodes.values() {
        let role = n["aria"]["role"].as_str().unwrap_or("");
        // `Name("pano.button.open")` is how the dump prints a named element id.
        let element = n["element_id"].as_str().unwrap_or("");
        let id = element
            .strip_prefix("Name(\"")
            .and_then(|r| r.strip_suffix("\")"));
        // A structural node without an id of its own is fine; with one it is held to the rules
        // like any other (a Tab that renders as a plain container must not hide that way).
        if STRUCTURAL.contains(&role) && id.is_none() {
            continue;
        }
        let Some(Ok(tid)) = id.map(TestId::new) else {
            out.push(TreeViolation::NoTestId {
                role: role.to_string(),
                element: element.to_string(),
            });
            continue;
        };
        let t = tid.as_str().to_string();
        if !seen.insert(t.clone()) {
            out.push(TreeViolation::DuplicateTestId { test_id: t.clone() });
        }
        let Some(c) = COMPONENTS.iter().find(|c| c.id == tid.component()) else {
            out.push(TreeViolation::UnknownComponent { test_id: t });
            continue;
        };
        if role != c.gpui_role {
            out.push(TreeViolation::RoleMismatch {
                test_id: t.clone(),
                rendered: role.to_string(),
                catalogue: c.gpui_role.to_string(),
            });
        }
        let non_empty = |k: &str| n["aria"][k].as_str().is_some_and(|s| !s.trim().is_empty());
        if c.name != "none" && !non_empty("label") {
            out.push(TreeViolation::NoName { test_id: t.clone() });
        }
        if c.gpui_text == "value" {
            if !non_empty("value") {
                out.push(TreeViolation::NoValue { test_id: t.clone() });
            }
            if non_empty("label") {
                out.push(TreeViolation::StaticTextAsLabel { test_id: t });
            }
        }
    }
    Ok(out)
}

/// The accessible name of the node with this `test_id` (for tests that compare it with what a
/// component was given).
pub fn label_of(json: &str, test_id: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let want = format!("Name(\"{test_id}\")");
    v["nodes"]
        .as_object()?
        .values()
        .find(|n| n["element_id"].as_str() == Some(want.as_str()))
        .and_then(|n| n["aria"]["label"].as_str().map(str::to_string))
}

/// The numeric value (AccessKit `numeric_value`) of the node with this `test_id`.
pub fn numeric_value_of(json: &str, test_id: &str) -> Option<f64> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let want = format!("Name(\"{test_id}\")");
    v["nodes"]
        .as_object()?
        .values()
        .find(|n| n["element_id"].as_str() == Some(want.as_str()))
        .and_then(|n| n["aria"]["numeric_value"].as_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump(role: &str, element: &str, label: Option<&str>) -> String {
        let label = label.map_or(String::new(), |l| format!(r#","label":"{l}""#));
        format!(
            r#"{{"nodes":{{"a":{{"element_id":"Name(\"{element}\")","aria":{{"role":"{role}"{label}}}}}}}}}"#
        )
    }

    /// GPUI refuses `role(GenericContainer)` in debug builds, so this case cannot be planted in a
    /// real window; the lint is fed the dump such a node would produce. A structural role that
    /// carries a `test_id` must not hide: it is held to its catalogue entry.
    #[test]
    fn a_structural_role_with_an_id_is_still_checked() {
        let v = lint_tree(&dump("GenericContainer", "t.tab.raw", Some("Genel"))).unwrap();
        assert!(
            v.iter()
                .any(|v| matches!(v, TreeViolation::RoleMismatch { .. })),
            "{v:?}"
        );
        // without an id of its own a container is plain structure
        let plain = r#"{"nodes":{"a":{"aria":{"role":"GenericContainer"}}}}"#;
        assert_eq!(lint_tree(plain).unwrap(), vec![]);
        // and a correct node is green
        assert_eq!(
            lint_tree(&dump("Tab", "t.tab.a", Some("Genel"))).unwrap(),
            vec![]
        );
    }
}
