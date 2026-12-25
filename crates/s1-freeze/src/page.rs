//! The freeze test page, compiled into the binary and served on its own origin,
//! `faustian-island://freeze/`. Origin rule, CSP and `/bridge.js` come from s1-bridge.

use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
};

pub const KIND: &str = "freeze";
pub const START: &str = "/index.html";
/// Message areas the page may send besides `sys` (s1_bridge::session::Policy).
pub const AREAS: &[&str] = &["freeze", "focus"];

/// The file behind a request URL: only on the freeze origin.
pub fn serve(url: &str) -> Option<Asset> {
    origin::request_path(url, KIND).and_then(asset)
}

/// Navigation rule: the page's own origin only.
pub fn allow(url: &str) -> bool {
    origin::navigation_allowed(url, KIND, Platform::current())
}

pub fn asset(path: &str) -> Option<Asset> {
    let (content_type, body): (_, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/index.html"),
        ),
        "/page.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../assets/page.css"),
        ),
        "/page.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../assets/page.js"),
        ),
        _ => return assets::shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_its_files_and_the_shared_bridge_only() {
        for path in ["/", "/index.html", "/page.css", "/page.js", "/bridge.js"] {
            assert!(asset(path).is_some_and(|a| a.csp_header), "{path}");
        }
        assert_eq!(asset("/bridge.js").unwrap().body, assets::BRIDGE_JS);
        assert!(asset("/../Cargo.toml").is_none());
        // The request URL is spelled per OS (`<kind>.localhost` as the host on WebView2).
        assert!(serve(&origin::start_url(KIND, "/page.js")).is_some());
        assert!(serve(&origin::start_url("probe", "/page.js")).is_none());
        let other = match Platform::current() {
            Platform::Win => Platform::Linux,
            Platform::Mac | Platform::Linux => Platform::Win,
        };
        assert!(serve(&origin::start_url_on(KIND, "/page.js", other)).is_none());
        assert!(!allow("https://example.com/"));
    }

    #[test]
    fn page_colours_match_the_classifier() {
        let css = std::str::from_utf8(asset("/page.css").unwrap().body).unwrap();
        for (i, rgb) in crate::frames::QUADRANTS.iter().enumerate() {
            let hex = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
            assert!(
                css.contains(&format!(".q{i} {{ background: {hex}; }}")),
                "q{i} {hex}"
            );
        }
        let html = std::str::from_utf8(asset("/index.html").unwrap().body).unwrap();
        assert!(!html.contains("<script>"), "no inline script");
    }
}
