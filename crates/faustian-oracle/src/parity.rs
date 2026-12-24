//! The CLI column of `acceptance/v2-parity.yaml`, registered with the oracle: each row's CLI
//! counterpart, its state, and the v2 tests its `denetim` names that are in the oracle set (so a
//! row's v2 behaviour is checked against each hub by the oracle run).
//!
//! The file is written by hand in a fixed shape (`  - id:` starts a row, `    key: value`
//! fields), so a line reader is enough; no YAML dependency.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ParityRow {
    pub id: String,
    pub cli: String,
    pub cli_durum: String,
    /// `x.test.js` names from `denetim: "v2-test: …"` that the oracle runs.
    pub oracle_tests: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ParityCli {
    pub var: usize,
    pub new_item: usize,
    pub exception: usize,
    pub missing: usize,
    pub rows: Vec<ParityRow>,
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    v.strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .unwrap_or(v)
        .to_string()
}

/// `v2-test: session-exit, stub-agent (faustiand'a karşı)` → `["session-exit", "stub-agent"]`.
fn v2_tests(denetim: &str) -> Vec<String> {
    let Some(rest) = denetim.split("v2-test:").nth(1) else {
        return Vec::new();
    };
    let rest = rest.split(['(', ';']).next().unwrap_or("");
    rest.split(',')
        .map(|s| s.trim().trim_end_matches(".test.js").to_string())
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .collect()
}

pub fn parse(yaml: &str, oracle_set: &[String]) -> ParityCli {
    let mut rows: Vec<ParityRow> = Vec::new();
    let mut denetim = String::new();
    let finish = |rows: &mut Vec<ParityRow>, denetim: &mut String| {
        if let Some(r) = rows.last_mut() {
            r.oracle_tests = v2_tests(denetim)
                .into_iter()
                .map(|t| format!("{t}.test.js"))
                .filter(|t| oracle_set.contains(t))
                .collect();
        }
        denetim.clear();
    };
    for line in yaml.lines() {
        if let Some(id) = line.strip_prefix("  - id:") {
            finish(&mut rows, &mut denetim);
            rows.push(ParityRow {
                id: unquote(id),
                cli: String::new(),
                cli_durum: String::new(),
                oracle_tests: Vec::new(),
            });
        } else if let (Some(r), Some(field)) = (rows.last_mut(), line.strip_prefix("    "))
            && let Some((k, v)) = field.split_once(':')
        {
            match k {
                "cli" => r.cli = unquote(v),
                "cli_durum" => r.cli_durum = unquote(v),
                "denetim" => denetim = unquote(v),
                _ => {}
            }
        }
    }
    finish(&mut rows, &mut denetim);
    let count = |p: &str| rows.iter().filter(|r| r.cli_durum.starts_with(p)).count();
    ParityCli {
        var: count("var"),
        new_item: count("yeni-madde"),
        exception: count("istisna"),
        missing: rows.iter().filter(|r| r.cli_durum.is_empty()).count(),
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rows_and_maps_v2_tests_to_the_oracle_set() {
        let y = r#"satirlar:
  - id: SOH-01
    denetim: "v2-test: session-exit, phone-ask (faustiand'a karşı)"
    cli: "faustian start --tool <araç>"
    cli_durum: "var"
  - id: SOH-03
    denetim: "madde ölçütü"
    cli: "faustian send <sohbet> --now"
    cli_durum: "yeni-madde r88avc"
  - id: X-1
    cli: "—"
    cli_durum: "istisna"
"#;
        let p = parse(y, &["phone-ask.test.js".to_string()]);
        assert_eq!(p.rows.len(), 3);
        assert_eq!(p.rows[0].oracle_tests, vec!["phone-ask.test.js"]);
        assert!(p.rows[1].oracle_tests.is_empty());
        assert_eq!((p.var, p.new_item, p.exception, p.missing), (1, 1, 1, 0));
        assert_eq!(p.rows[1].cli, "faustian send <sohbet> --now");
    }
}
