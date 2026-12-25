//! The page side of the handover (`focus.js`) and the focus test's island page, compiled in
//! and served on the island's own origin (`faustian-island://focus/`). The origin rule, the
//! CSP, the response and `/bridge.js` are s1-bridge's.

use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
    session::Policy,
};

use crate::msg;

/// The island kind of the focus test page, which is also its origin.
pub const KIND: &str = "focus";
pub const START: &str = "/index.html";

/// The page-side handover, served at `/focus.js`.
pub const FOCUS_JS: &[u8] = include_bytes!("../assets/focus.js");

const JS: &str = "text/javascript; charset=utf-8";

/// The file behind a path on the focus origin. Every file gets the CSP header.
pub fn asset(path: &str) -> Option<Asset> {
    let (content_type, body): (_, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/focus-test/index.html"),
        ),
        "/page.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../assets/focus-test/page.css"),
        ),
        "/page.js" => (JS, include_bytes!("../assets/focus-test/page.js")),
        "/focus.js" => (JS, FOCUS_JS),
        _ => return assets::shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

/// What the scheme handler answers for `url`: only on the focus origin.
pub fn serve(url: &str) -> Option<Asset> {
    origin::request_path(url, KIND).and_then(asset)
}

/// The navigation rule: the island's own origin only.
pub fn allow(url: &str, platform: Platform) -> bool {
    origin::navigation_allowed(url, KIND, platform)
}

/// What the focus island may send: `sys`, `focus`, `key`, and the test page's `probe`.
/// `reserved` goes out in `sys.init`.
pub fn policy(reserved: Vec<String>) -> Policy {
    let mut areas = msg::AREAS.to_vec();
    areas.push("probe");
    let mut policy = Policy::new(KIND, &areas, true);
    policy.reserved = reserved;
    policy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_the_page_the_handover_script_and_the_shared_bridge() {
        for path in [
            "/",
            "/index.html",
            "/page.css",
            "/page.js",
            "/focus.js",
            "/bridge.js",
        ] {
            assert!(asset(path).is_some_and(|a| a.csp_header), "{path}");
        }
        assert_eq!(asset("/bridge.js").unwrap().body, assets::BRIDGE_JS);
        // The scheme handler sees this OS's spelling of the origin (s1_bridge::origin).
        assert!(serve(&origin::start_url(KIND, "/focus.js?x")).is_some());
        assert!(serve(&origin::start_url("bridge", "/focus.js")).is_none());
        assert!(asset("/../Cargo.toml").is_none());
        for platform in [Platform::Linux, Platform::Win, Platform::Mac] {
            assert!(allow(&origin::url(KIND, "/index.html", platform), platform));
            assert!(!allow(
                &origin::url("bridge", "/index.html", platform),
                platform
            ));
            assert!(!allow("https://example.com/", platform));
        }
        let p = policy(vec!["f6".into()]);
        assert_eq!(p.areas, ["sys", "focus", "key", "probe"]);
        assert_eq!(
            (p.kind.as_str(), p.test, p.reserved.len()),
            ("focus", true, 1)
        );
    }

    /// The page obeys the island CSP: no inline script or style, scripts in order.
    #[test]
    fn the_page_has_no_inline_code_and_loads_the_bridge_first() {
        let html = std::str::from_utf8(asset("/index.html").unwrap().body).unwrap();
        assert_eq!(html.matches("<script").count(), 3);
        assert!(!html.contains("style="));
        let at = |needle: &str| html.find(needle).unwrap_or_else(|| panic!("no {needle}"));
        assert!(
            at(r#"<script src="/bridge.js"></script>"#)
                < at(r#"<script src="/focus.js"></script>"#)
        );
        assert!(
            at(r#"<script src="/focus.js"></script>"#) < at(r#"<script src="/page.js"></script>"#)
        );
        // The three stops the test script names, in this order.
        assert!(at(">Bir<") < at(">Alan<") && at(">Alan<") < at(">İki<"));
        let js = std::str::from_utf8(FOCUS_JS).unwrap();
        for needle in [
            "focus.enter",
            "focus.leave",
            "focus.changed",
            "key.chord",
            "key.reserved",
            "isComposing",
            "229",
        ] {
            assert!(js.contains(needle), "focus.js lacks {needle}");
        }
        assert!(!js.contains("navigator.clipboard") && !js.contains("eval("));
    }
}
