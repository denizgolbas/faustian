//! The probe page, compiled into the binary and served on `faustian-island://probe/`. The
//! origin rule, the CSP and `/bridge.js` come from s1-bridge, as on the Windows and Linux
//! hosts; the page itself is this host's own.

use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
};

/// This host's page kind (the bridge test uses `s1_bridge::assets::TEST_KIND`).
pub const KIND: &str = "probe";
pub const START: &str = "/index.html";

/// The probe page's files. Every one gets the CSP header.
pub fn asset(path: &str) -> Option<Asset> {
    let (content_type, body): (_, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/probe/index.html"),
        ),
        "/island.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../assets/probe/island.css"),
        ),
        "/island.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../assets/probe/island.js"),
        ),
        _ => return assets::shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

/// The navigation rule of the probe page: its own origin only.
pub fn allow(url: &str) -> bool {
    origin::navigation_allowed(url, KIND, Platform::Mac)
}

/// What the scheme handler answers for `url` on the probe origin. This host is the macOS
/// one, so the request has the macOS spelling whatever OS this code is tested on.
pub fn serve(url: &str) -> Option<Asset> {
    origin::request_path_on(url, KIND, Platform::Mac).and_then(asset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_the_probe_files_and_the_shared_bridge() {
        for url in [
            "faustian-island://probe/",
            "faustian-island://probe/index.html",
            "faustian-island://probe/island.css?x=1",
            "faustian-island://probe/island.js",
            "faustian-island://probe/bridge.js",
        ] {
            assert!(serve(url).is_some_and(|a| a.csp_header), "{url}");
        }
        assert_eq!(
            serve("faustian-island://probe/bridge.js").unwrap().body,
            assets::BRIDGE_JS
        );
        for url in [
            // This host has no host names: the WebView2 spelling is not its origin.
            "faustian-island://probe.localhost/island.js",
            "https://faustian-island.probe.localhost/island.js",
            "faustian-island://probe/../Cargo.toml",
            "faustian-island://probe/other.js",
            "faustian-island://chat/index.html",
            "faustian-island://probe.evil/index.html",
            "https://probe/index.html",
        ] {
            assert!(serve(url).is_none(), "{url}");
        }
    }

    #[test]
    fn the_page_loads_bridge_js_first_and_has_only_the_canary_inline() {
        let html = std::str::from_utf8(asset("/index.html").unwrap().body).unwrap();
        assert_eq!(html.matches("<script").count(), 3);
        assert!(html.contains("window.__inlineRan = true"));
        let bridge = html.find(r#"<script src="/bridge.js"></script>"#).unwrap();
        let page = html.find(r#"<script src="/island.js"></script>"#).unwrap();
        assert!(bridge < page);
        let js = std::str::from_utf8(asset("/island.js").unwrap().body).unwrap();
        for needle in [
            "window.faustianBridge",
            "bridge.hello(",
            "bridge.ready()",
            r#""probe.resize""#,
            r#""probe.state""#,
        ] {
            assert!(js.contains(needle), "island.js lacks {needle}");
        }
    }
}
