//! Pages and scripts every host serves from the binary, never from disk.

use crate::origin;

/// The island kind of the bridge test pages. Its own origin, apart from each host's page.
pub const TEST_KIND: &str = "bridge";

/// The page-side bridge, served at `/bridge.js` on every island origin.
pub const BRIDGE_JS: &[u8] = include_bytes!("../assets/bridge.js");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asset {
    pub content_type: &'static str,
    pub body: &'static [u8],
    /// Send [`origin::CSP`] as a response header. Off only for the page that tests the
    /// `<meta>` form.
    pub csp_header: bool,
}

const JS: &str = "text/javascript; charset=utf-8";
const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";

/// `/bridge.js`, the one asset shared by every kind.
pub fn shared(path: &str) -> Option<Asset> {
    (path == "/bridge.js").then_some(Asset {
        content_type: JS,
        body: BRIDGE_JS,
        csp_header: true,
    })
}

/// The bridge test pages, on the [`TEST_KIND`] origin.
pub fn bridge_test(path: &str) -> Option<Asset> {
    let (content_type, body, csp_header): (_, &'static [u8], _) = match path {
        "/" | "/index.html" => (
            HTML,
            include_bytes!("../assets/bridge-test/index.html"),
            true,
        ),
        "/meta.html" => (
            HTML,
            include_bytes!("../assets/bridge-test/meta.html"),
            false,
        ),
        "/test.js" => (JS, include_bytes!("../assets/bridge-test/test.js"), true),
        "/test.css" => (CSS, include_bytes!("../assets/bridge-test/test.css"), true),
        _ => return shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header,
    })
}

/// What a host's scheme handler answers for `url` when it serves the bridge test.
pub fn serve_bridge_test(url: &str) -> Option<Asset> {
    origin::request_path(url, TEST_KIND).and_then(bridge_test)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(a: Asset) -> &'static str {
        std::str::from_utf8(a.body).unwrap()
    }

    #[test]
    fn pages_and_csp_delivery() {
        let header = bridge_test("/index.html").unwrap();
        assert!(header.csp_header);
        assert!(!text(header).contains("Content-Security-Policy"));
        let meta = bridge_test("/meta.html").unwrap();
        assert!(!meta.csp_header);
        // The meta page carries exactly the policy the header carries (minus frame-ancestors).
        assert!(text(meta).contains(&origin::csp_meta()));
        for page in [header, meta] {
            let html = text(page);
            // Each page has an inline script and an inline style the CSP must block.
            assert!(html.contains("<script>window.__inlineRan = true;</script>"));
            assert!(html.contains(r#"style="width: 123px""#));
            assert!(html.contains(r#"<script src="/bridge.js"></script>"#));
        }
        assert_eq!(bridge_test("/"), Some(header));
        assert_eq!(bridge_test("/bridge.js").unwrap().body, BRIDGE_JS);
        assert_eq!(bridge_test("/nope.js"), None);
        assert_eq!(bridge_test("/../index.html"), None);
    }

    #[test]
    fn served_only_on_the_test_origin() {
        assert!(serve_bridge_test("faustian-island://bridge/index.html").is_some());
        assert!(serve_bridge_test("faustian-island://bridge/meta.html?x").is_some());
        assert!(serve_bridge_test("faustian-island://probe/index.html").is_none());
        assert_eq!(shared("/bridge.js").map(|a| a.body), Some(BRIDGE_JS));
        assert_eq!(shared("/index.html"), None);
    }
}
