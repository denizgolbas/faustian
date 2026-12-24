//! The small pattern language of `migrate/v2-files.toml`: `*` and `?` stay inside one path segment,
//! `**` as a whole segment matches any number of segments (none included), except as the last
//! segment, where it means "everything inside" and needs at least one more segment (so `x/*/**` is
//! the content of a folder, not a file named like it); the rest is literal.

/// Whether `path` (segments separated by `/`) matches `pattern`.
pub fn matches(pattern: &str, path: &str) -> bool {
    let p: Vec<&str> = pattern.split('/').collect();
    let s: Vec<&str> = path.split('/').collect();
    segs(&p, &s)
}

fn segs(p: &[&str], s: &[&str]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        // Last: everything inside, at least one segment.
        Some((&"**", [])) => !s.is_empty(),
        Some((&"**", rest)) => (0..=s.len()).any(|n| segs(rest, &s[n..])),
        Some((head, rest)) => match s.split_first() {
            Some((seg, more)) => segment(head.as_bytes(), seg.as_bytes()) && segs(rest, more),
            None => false,
        },
    }
}

/// One segment against one pattern segment (`*` any run of characters, `?` one).
fn segment(p: &[u8], s: &[u8]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some((b'*', rest)) => (0..=s.len()).any(|n| segment(rest, &s[n..])),
        Some((b'?', rest)) => !s.is_empty() && segment(rest, &s[1..]),
        Some((c, rest)) => s.first() == Some(c) && segment(rest, &s[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn star_stays_in_a_segment() {
        assert!(matches("jobs/*.json", "jobs/a.json"));
        assert!(!matches("jobs/*.json", "jobs/runs/a.json"));
        assert!(matches("usage/????-??.jsonl", "usage/2026-12.jsonl"));
        assert!(!matches("usage/????-??.jsonl", "usage/chats.jsonl"));
        assert!(matches("a*b", "ab") && matches("a*b", "axxb") && !matches("a*b", "axxc"));
    }

    #[test]
    fn double_star_crosses_segments_and_may_be_empty() {
        assert!(matches("accounts/*/**", "accounts/x/a/b/c"));
        assert!(matches("accounts/*/**", "accounts/x/a"));
        assert!(
            !matches("accounts/*/**", "accounts/x"),
            "a trailing ** needs something inside"
        );
        assert!(!matches("accounts/*/**", "accounts"));
        assert!(matches("a/**/c", "a/c") && matches("a/**/c", "a/b/b/c"));
        assert!(matches("**/a", "a") && matches("**/a", "x/y/a"));
        assert!(matches("projects/*/items/*.md", "projects/p/items/a.md"));
    }

    #[test]
    fn everything_else_is_literal() {
        assert!(matches("faustian.log", "faustian.log"));
        assert!(!matches("faustian.log", "faustianXlog"));
        assert!(!matches("a/b", "a"));
        assert!(!matches("a", "a/b"));
        assert!(matches(".owner-only", ".owner-only"));
    }
}
