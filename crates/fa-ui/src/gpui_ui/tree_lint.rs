//! Lint over GPUI's own dump of its accessibility tree (`Window::debug_a11y_tree_json`).
//!
//! GPUI builds the tree only while a screen reader is connected (zna5th), so a test that wants
//! to look at it has to switch it on first (`simulate_accessibility_activation` in the headless
//! test context). This catches what the type system cannot: an element that bypassed the
//! components and claims an interactive role without a name, or any node without a test_id.
//! The dump lists the creating element's id (= the `test_id`) in debug builds, which is where
//! tests run.

use crate::a11y::TestId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeViolation {
    /// A role that must carry a name has none.
    NoName {
        role: String,
        element: String,
    },
    /// Static text (`Label`) without a value.
    NoValue {
        element: String,
    },
    /// The node has no element id, or it is not a valid `test_id`.
    NoTestId {
        role: String,
        element: String,
    },
    DuplicateTestId {
        test_id: String,
    },
}

const NAMED: &[&str] = &[
    "Button",
    "Switch",
    "CheckBox",
    "RadioButton",
    "RadioGroup",
    "TextInput",
    "MultilineTextInput",
    "Tab",
    "ListBoxOption",
    "Meter",
    "Group",
    "Link",
    "ComboBox",
    "Slider",
];

/// Roles that structure the tree and need no test_id of their own.
const STRUCTURAL: &[&str] = &["Window", "GenericContainer", "Unknown"];

pub fn lint_tree(json: &str) -> Result<Vec<TreeViolation>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let nodes = v["nodes"].as_object().ok_or("no `nodes` in the dump")?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for n in nodes.values() {
        let role = n["aria"]["role"].as_str().unwrap_or("");
        if STRUCTURAL.contains(&role) {
            continue;
        }
        // `Name("pano.button.open")` is how the dump prints a named element id.
        let element = n["element_id"].as_str().unwrap_or("");
        let id = element
            .strip_prefix("Name(\"")
            .and_then(|r| r.strip_suffix("\")"));
        match id.map(TestId::new) {
            Some(Ok(_)) => {
                if !seen.insert(id.unwrap_or_default().to_string()) {
                    out.push(TreeViolation::DuplicateTestId {
                        test_id: id.unwrap_or_default().to_string(),
                    });
                }
            }
            _ => out.push(TreeViolation::NoTestId {
                role: role.to_string(),
                element: element.to_string(),
            }),
        }
        let non_empty = |k: &str| n["aria"][k].as_str().is_some_and(|s| !s.trim().is_empty());
        if NAMED.contains(&role) && !non_empty("label") {
            out.push(TreeViolation::NoName {
                role: role.to_string(),
                element: element.to_string(),
            });
        }
        if role == "Label" && !non_empty("value") {
            out.push(TreeViolation::NoValue {
                element: element.to_string(),
            });
        }
    }
    Ok(out)
}
