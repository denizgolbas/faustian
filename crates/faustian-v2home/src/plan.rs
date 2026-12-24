//! The rows of plan/08-platforms-release-deep.md §2.3-2.5, read from the Markdown: the first cell
//! of every table row after the header and separator lines.

/// One table row of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRow {
    pub section: String,
    pub line: u32,
    pub cell: String,
}

/// The first cells that head a table (not rows).
const HEADERS: &[&str] = &[
    "v2 (writer)",
    "Slot (v2 writer)",
    "v2 state (where)",
    "v2 key(s)",
];

/// The data rows of the tables in sections `### 2.3`, `### 2.4` and `### 2.5` (up to `### 2.6`).
pub fn rows(markdown: &str) -> Vec<PlanRow> {
    let mut out = Vec::new();
    let mut section: Option<String> = None;
    for (i, line) in markdown.lines().enumerate() {
        if let Some(h) = line.strip_prefix("### ") {
            section = h
                .split_whitespace()
                .next()
                .filter(|n| crate::PLAN_SECTIONS.contains(n))
                .map(str::to_string);
            continue;
        }
        let Some(section) = &section else { continue };
        if !line.starts_with('|') || line.chars().all(|c| matches!(c, '|' | '-' | ' ' | ':')) {
            continue;
        }
        let cell = line
            .trim()
            .trim_matches('|')
            .split('|')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if HEADERS.contains(&cell.as_str()) {
            continue;
        }
        out.push(PlanRow {
            section: section.clone(),
            line: (i + 1) as u32,
            cell,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::rows;

    #[test]
    fn reads_first_cells_and_skips_headers_and_other_sections() {
        let md = "### 2.2 x\n| a | b |\n|---|---|\n| nope | 1 |\n### 2.3 Files\n| v2 (writer) | Preview |\n|---|---|\n| `a.json` (W) | copy |\n| `b.json` | x |\n### 2.6 Jobs\n| later | y |\n";
        let r = rows(md);
        assert_eq!(r.len(), 2);
        assert_eq!(
            (r[0].section.as_str(), r[0].line, r[0].cell.as_str()),
            ("2.3", 8, "`a.json` (W)")
        );
        assert_eq!(r[1].cell, "`b.json`");
    }
}
