//! The accessibility contract: every component carries a role, an accessible name (where the
//! catalogue says it needs one) and a stable `test_id` (`design/components.md`).
//!
//! [`TestId`] and [`Name`] can only be built through validating constructors, and every
//! component constructor takes them as arguments, so a component without either does not
//! compile. [`lint`] is the second line: it checks the [`Spec`]s of a built screen against the
//! catalogue (`faustian_tokens::COMPONENTS`) and is what CI runs, because GPUI builds its
//! accessibility tree only while a screen reader is connected (spike zna5th), so a live tree is
//! not there to inspect at build time.

use std::collections::HashSet;
use std::fmt;

use faustian_tokens::{COMPONENTS, Component};

/// A validated `test_id`: `<scope>.<component>.<name>[.<sub>]`, at least three parts, the
/// pattern of `design/catalogue/components.json` › `testIdPattern`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TestId(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestIdError {
    TooFewParts(String),
    BadPart { id: String, part: String },
}

impl fmt::Display for TestIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewParts(id) => {
                write!(f, "test_id `{id}` needs at least 3 dot-separated parts")
            }
            Self::BadPart { id, part } => write!(f, "test_id `{id}`: bad part `{part}`"),
        }
    }
}

impl std::error::Error for TestIdError {}

/// One part: lower-case letters and digits, groups joined by single `-`.
fn part_ok(part: &str, first_is_letter: bool) -> bool {
    !part.is_empty()
        && part.split('-').enumerate().all(|(i, g)| {
            !g.is_empty()
                && g.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                && !(first_is_letter && i == 0 && !g.as_bytes()[0].is_ascii_lowercase())
        })
}

impl TestId {
    pub fn new(id: impl Into<String>) -> Result<Self, TestIdError> {
        let id = id.into();
        let parts: Vec<&str> = id.split('.').collect();
        if parts.len() < 3 {
            return Err(TestIdError::TooFewParts(id));
        }
        for (i, p) in parts.iter().enumerate() {
            if !part_ok(p, i == 0) {
                return Err(TestIdError::BadPart {
                    id: id.clone(),
                    part: (*p).to_string(),
                });
            }
        }
        Ok(Self(id))
    }

    /// For literals in code and tests: a bad id is a programming error and stops at once.
    #[track_caller]
    pub fn lit(id: &str) -> Self {
        Self::new(id).unwrap_or_else(|e| panic!("{e}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The component part (second segment).
    pub fn component(&self) -> &str {
        self.0.split('.').nth(1).unwrap_or("")
    }
}

impl fmt::Display for TestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An accessible name that is not empty and not only white space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmptyName;

impl fmt::Display for EmptyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an accessible name must not be empty")
    }
}

impl std::error::Error for EmptyName {}

impl Name {
    pub fn new(name: impl Into<String>) -> Result<Self, EmptyName> {
        let name = name.into();
        if name.trim().is_empty() {
            Err(EmptyName)
        } else {
            Ok(Self(name))
        }
    }

    /// For text that comes from a text table (`i18n`), which is checked to be non-empty.
    #[track_caller]
    pub fn lit(name: &str) -> Self {
        Self::new(name).unwrap_or_else(|e| panic!("{e}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a built component says about itself; the lint reads these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    /// Catalogue id (`button`, `toggle`, …).
    pub component: &'static str,
    /// WAI-ARIA role the component claims (must equal the catalogue's).
    pub role: &'static str,
    pub test_id: Option<String>,
    /// The accessible name as given to the platform, `None` when none was given.
    pub name: Option<String>,
    /// How the text is given to AccessKit: `label` or `value` (zna5th: static text is a value).
    pub text_via: &'static str,
}

pub trait Accessible {
    fn spec(&self) -> Spec;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Violation {
    UnknownComponent {
        component: String,
    },
    MissingTestId {
        component: String,
    },
    BadTestId {
        test_id: String,
        why: String,
    },
    TestIdComponentMismatch {
        test_id: String,
        component: String,
    },
    DuplicateTestId {
        test_id: String,
    },
    MissingName {
        test_id: String,
        component: String,
    },
    RoleMismatch {
        test_id: String,
        claimed: String,
        catalogue: String,
    },
    StaticTextAsLabel {
        test_id: String,
        component: String,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn find(id: &str) -> Option<&'static Component> {
    COMPONENTS.iter().find(|c| c.id == id)
}

/// Checks a set of specs (one screen, or everything a test built) against the catalogue.
pub fn lint(specs: &[Spec]) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for s in specs {
        let Some(c) = find(s.component) else {
            out.push(Violation::UnknownComponent {
                component: s.component.to_string(),
            });
            continue;
        };
        let tid = match &s.test_id {
            None => {
                out.push(Violation::MissingTestId {
                    component: s.component.to_string(),
                });
                String::new()
            }
            Some(t) => {
                match TestId::new(t.clone()) {
                    Err(e) => out.push(Violation::BadTestId {
                        test_id: t.clone(),
                        why: e.to_string(),
                    }),
                    Ok(id) => {
                        if id.component() != c.id {
                            out.push(Violation::TestIdComponentMismatch {
                                test_id: t.clone(),
                                component: c.id.to_string(),
                            });
                        }
                    }
                }
                if !seen.insert(t.clone()) {
                    out.push(Violation::DuplicateTestId { test_id: t.clone() });
                }
                t.clone()
            }
        };
        if c.name != "none" && s.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
            out.push(Violation::MissingName {
                test_id: tid.clone(),
                component: c.id.to_string(),
            });
        }
        if s.role != c.role {
            out.push(Violation::RoleMismatch {
                test_id: tid.clone(),
                claimed: s.role.to_string(),
                catalogue: c.role.to_string(),
            });
        }
        if c.gpui_text == "value" && s.text_via != "value" {
            out.push(Violation::StaticTextAsLabel {
                test_id: tid,
                component: c.id.to_string(),
            });
        }
    }
    out
}

/// Source patterns of an interactive element wired by hand. Components (`gpui_ui`) are the only
/// place that may do this, because only they take the name and `test_id` as arguments.
const RAW_INTERACTIVE: &[&str] = &[
    ".on_click(",
    ".on_mouse_down(",
    ".on_mouse_up(",
    ".on_a11y_action(",
    ".role(",
    ".accessibility_id(",
    ".aria_label(",
    ".aria_value(",
];

/// The raw-interactive patterns found in `source` (doc and line comments do not count).
pub fn raw_interactive_hits(source: &str) -> Vec<&'static str> {
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    RAW_INTERACTIVE
        .iter()
        .copied()
        .filter(|p| code.contains(p))
        .collect()
}

/// Scans every `.rs` file under `dir` (except those whose file name is in `exempt`) and returns
/// `(file, patterns)` for the ones that wire an interactive element by hand. A screen crate runs
/// this over its own `src` in a test, so it cannot bypass the components.
pub fn scan_dir(
    dir: &std::path::Path,
    exempt: &[&str],
) -> std::io::Result<Vec<(String, Vec<&'static str>)>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs")
                && !exempt
                    .iter()
                    .any(|x| p.file_name().is_some_and(|f| f == *x))
            {
                let hits = raw_interactive_hits(&std::fs::read_to_string(&p)?);
                if !hits.is_empty() {
                    out.push((p.display().to_string(), hits));
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_id_pattern() {
        for ok in [
            "pano.button.open",
            "katalog.segmented.default.1",
            "a.b-c.d2",
        ] {
            assert!(TestId::new(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "pano.button",
            "Pano.button.open",
            "1pano.button.open",
            "pano..open",
            "pano.button.-x",
            "pano.button.x-",
            "pano.button.a b",
            "pano.button.ğ",
        ] {
            assert!(TestId::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn name_must_not_be_blank() {
        assert!(Name::new("").is_err());
        assert!(Name::new("  \t").is_err());
        assert!(Name::new("Gönder").is_ok());
    }

    fn spec(
        component: &'static str,
        role: &'static str,
        tid: &str,
        name: Option<&str>,
        via: &'static str,
    ) -> Spec {
        Spec {
            component,
            role,
            test_id: Some(tid.into()),
            name: name.map(Into::into),
            text_via: via,
        }
    }

    #[test]
    fn a_clean_set_is_green() {
        let specs = [
            spec("button", "button", "pano.button.open", Some("Aç"), "label"),
            spec("badge", "text", "pano.badge.count", None, "value"),
        ];
        assert_eq!(lint(&specs), vec![]);
    }

    // Planted faults: each one must turn the lint red (a check that cannot fail proves nothing).
    #[test]
    fn every_planted_fault_is_caught() {
        let good = || spec("button", "button", "pano.button.open", Some("Aç"), "label");
        let cases: Vec<(&str, Spec)> = vec![
            (
                "no name",
                Spec {
                    name: None,
                    ..good()
                },
            ),
            (
                "blank name",
                Spec {
                    name: Some("  ".into()),
                    ..good()
                },
            ),
            (
                "no test_id",
                Spec {
                    test_id: None,
                    ..good()
                },
            ),
            (
                "malformed test_id",
                Spec {
                    test_id: Some("Open".into()),
                    ..good()
                },
            ),
            (
                "test_id of another component",
                Spec {
                    test_id: Some("pano.toggle.open".into()),
                    ..good()
                },
            ),
            (
                "wrong role",
                Spec {
                    role: "link",
                    ..good()
                },
            ),
            (
                "unknown component",
                Spec {
                    component: "nope",
                    ..good()
                },
            ),
            (
                "static text as label",
                spec("badge", "text", "pano.badge.count", None, "label"),
            ),
        ];
        for (what, s) in cases {
            assert!(!lint(&[s]).is_empty(), "lint stayed green for: {what}");
        }
        assert!(
            lint(&[good(), good()])
                .iter()
                .any(|v| matches!(v, Violation::DuplicateTestId { .. })),
            "duplicate test_id not caught"
        );
    }

    /// `TestId::new` is a hand-written parser; the pattern in the catalogue is the rule. They
    /// must agree on every string over a small alphabet that has all the interesting characters.
    #[test]
    fn test_id_parser_agrees_with_the_catalogue_pattern() {
        let re = regex::Regex::new(faustian_tokens::TEST_ID_PATTERN).unwrap();
        let alphabet = ['a', '0', '-', '.', 'A'];
        let mut n = 0u32;
        let mut stack: Vec<String> = vec![String::new()];
        while let Some(s) = stack.pop() {
            assert_eq!(TestId::new(s.clone()).is_ok(), re.is_match(&s), "{s:?}");
            n += 1;
            if s.chars().count() < 7 {
                for c in alphabet {
                    stack.push(format!("{s}{c}"));
                }
            }
        }
        assert!(n > 90_000);
        for s in [
            "katalog.segmented.default.1",
            "pano.button.open",
            "a.b.c",
            "a.b-c.d",
        ] {
            assert_eq!(TestId::new(s).is_ok(), re.is_match(s), "{s}");
        }
    }

    /// `scan_dir` is what screen crates call: it must report a planted file, honour `exempt`,
    /// and stay quiet about a clean one.
    #[test]
    fn scan_dir_reports_a_planted_file_in_a_directory() {
        let dir = std::env::temp_dir().join(format!("fa-ui-scan-{}", std::process::id()));
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(
            sub.join("screen.rs"),
            "fn f() { div().id(\"x\").on_click(|_, _, _| {}); }",
        )
        .unwrap();
        std::fs::write(dir.join("clean.rs"), "fn g() { let a = 1; }").unwrap();
        let hits = scan_dir(&dir, &[]).unwrap();
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert!(hits[0].0.ends_with("screen.rs") && hits[0].1.contains(&".on_click("));
        assert!(scan_dir(&dir, &["screen.rs"]).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_source_scan_sees_raw_interactive_elements() {
        assert!(!raw_interactive_hits("div().id(\"x\").on_click(|_, _, _| {})").is_empty());
        assert!(!raw_interactive_hits("div().role(Role::Button)").is_empty());
        assert!(!raw_interactive_hits("d.aria_label(\"x\")").is_empty());
        assert!(raw_interactive_hits("// .on_click( in a comment\nlet a = 1;").is_empty());
    }
}
