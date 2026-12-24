//! Small portable helpers: JSON strings and the policy names.

/// A JSON string literal for `s`.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `PROCESS_CREATION_DESKTOP_APP_*` value for a policy name. `none` means: pass no attribute at all.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn policy_value(name: &str) -> Option<Option<u32>> {
    match name {
        "none" => Some(None),
        "enable" => Some(Some(0x01)),   // BREAKAWAY_ENABLE_PROCESS_TREE
        "disable" => Some(Some(0x02)),  // BREAKAWAY_DISABLE_PROCESS_TREE
        "override" => Some(Some(0x04)), // BREAKAWAY_OVERRIDE
        "inside" => Some(Some(0x06)), // OVERRIDE | DISABLE_PROCESS_TREE: itself inside, and its children too
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes() {
        assert_eq!(json_str("a\"b\\c\n\u{1}"), "\"a\\\"b\\\\c\\n\\u0001\"");
        assert_eq!(json_str("C:\\x ğ"), "\"C:\\\\x ğ\"");
    }

    #[test]
    fn policies() {
        assert_eq!(policy_value("none"), Some(None));
        assert_eq!(policy_value("enable"), Some(Some(1)));
        assert_eq!(policy_value("disable"), Some(Some(2)));
        assert_eq!(policy_value("override"), Some(Some(4)));
        assert_eq!(policy_value("inside"), Some(Some(6)));
        assert_eq!(policy_value("x"), None);
    }
}
