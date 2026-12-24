//! The probe page, compiled into the binary and served on the island's own origin
//! (`faustian-island://<kind>/`, plan/03 §4). No file or network access is involved.

pub const SCHEME: &str = "faustian-island";
pub const ENTRY_URL: &str = "faustian-island://chat/index.html";

/// Sent as a response header with every file. No inline script, no network.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'none'";

/// Returns the MIME type and bytes for a path under the origin.
pub fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    match path {
        "/" | "/index.html" => Some((
            "text/html; charset=utf-8",
            include_bytes!("../assets/index.html"),
        )),
        "/island.css" => Some((
            "text/css; charset=utf-8",
            include_bytes!("../assets/island.css"),
        )),
        "/island.js" => Some((
            "text/javascript; charset=utf-8",
            include_bytes!("../assets/island.js"),
        )),
        _ => None,
    }
}

/// Only the island's own origin may be loaded in the island.
pub fn navigation_allowed(url: &str) -> bool {
    url.starts_with("faustian-island://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_the_three_files_and_nothing_else() {
        for path in ["/", "/index.html", "/island.css", "/island.js"] {
            assert!(asset(path).is_some(), "{path}");
        }
        assert!(asset("/../Cargo.toml").is_none());
        assert!(asset("/other.js").is_none());
    }

    #[test]
    fn page_has_no_inline_script_besides_the_canary() {
        let html = std::str::from_utf8(asset("/index.html").unwrap().1).unwrap();
        assert_eq!(html.matches("<script").count(), 2);
        assert!(html.contains("window.__inlineRan = true"));
        assert!(html.contains(r#"<script src="island.js">"#));
    }

    #[test]
    fn navigation_stays_on_the_island_origin() {
        assert!(navigation_allowed(ENTRY_URL));
        assert!(!navigation_allowed("https://example.com/"));
        assert!(!navigation_allowed("file:///etc/passwd"));
    }
}
