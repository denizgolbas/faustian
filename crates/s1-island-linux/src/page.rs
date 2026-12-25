//! The probe page, compiled into the binary and served on the island's own origin
//! (`faustian-island://probe/`, plan/03 §4.5). No file or network access is involved. The
//! origin rule, the CSP and `/bridge.js` come from s1-bridge, as on the other two hosts.

use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
};

/// This host's own page kind (the bridge test uses `s1_bridge::assets::TEST_KIND`).
pub const KIND: &str = "probe";
pub const START: &str = "/index.html";

const HTML: &str = "text/html; charset=utf-8";

/// The file behind a request URL: only on the probe origin. This host is the Linux one, so
/// the request has the Linux spelling whatever OS this code is tested on.
pub fn serve(url: &str) -> Option<Asset> {
    origin::request_path_on(url, KIND, Platform::Linux).and_then(asset)
}

/// The navigation rule of the probe page: its own origin only.
pub fn allow(url: &str) -> bool {
    origin::navigation_allowed(url, KIND, Platform::Linux)
}

/// The file behind a path on the probe origin. Every file gets the CSP header.
pub fn asset(path: &str) -> Option<Asset> {
    let (content_type, body): (_, &'static [u8]) = match path {
        "/" | "/index.html" => (HTML, include_bytes!("../assets/index.html")),
        "/island.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../assets/island.css"),
        ),
        "/island.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../assets/island.js"),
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
    fn serves_the_page_files_and_the_shared_bridge() {
        for path in [
            "/",
            "/index.html",
            "/island.css",
            "/island.js",
            "/bridge.js",
        ] {
            assert!(asset(path).is_some_and(|a| a.csp_header), "{path}");
        }
        assert_eq!(asset("/bridge.js").unwrap().body, assets::BRIDGE_JS);
        assert!(serve("faustian-island://probe/island.js").is_some());
        assert!(serve("faustian-island://bridge/index.html").is_none());
        // This host has no host names: the WebView2 spelling is not its origin.
        assert!(serve("faustian-island://probe.localhost/island.js").is_none());
        assert!(serve("https://faustian-island.probe.localhost/island.js").is_none());
        assert!(allow("faustian-island://probe/index.html"));
        assert!(!allow("faustian-island://stranger/index.html"));
        assert!(!allow("https://example.com/"));
        assert!(asset("/../Cargo.toml").is_none());
        assert!(asset("/other.js").is_none());
    }

    #[test]
    fn page_has_no_inline_script_besides_the_canary() {
        let html = std::str::from_utf8(asset("/index.html").unwrap().body).unwrap();
        assert_eq!(html.matches("<script").count(), 3);
        assert!(html.contains("window.__inlineRan = true"));
        assert!(html.contains(r#"<script src="/bridge.js"></script>"#));
        assert!(html.contains(r#"<script src="/island.js"></script>"#));
    }
}
