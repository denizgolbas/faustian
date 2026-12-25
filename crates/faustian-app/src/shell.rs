//! The shell island's page, compiled in and served on `faustian-island://shell/` (macOS
//! spelling; `origin` gives each OS its own). The CSP and `/bridge.js` are s1-bridge's.

use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
};

pub const KIND: &str = "shell";
pub const START: &str = "/index.html";

/// The shell page's files; every one gets the CSP header.
pub fn asset(path: &str) -> Option<Asset> {
    let (content_type, body): (_, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/shell/index.html"),
        ),
        "/shell.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../assets/shell/shell.css"),
        ),
        "/shell.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../assets/shell/shell.js"),
        ),
        _ => return assets::shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

/// The start URL on `platform`.
pub fn start(platform: Platform) -> String {
    origin::start_url_on(KIND, START, platform)
}

/// What the scheme handler answers for `url` on `platform`: the shell origin only.
pub fn serve(url: &str, platform: Platform) -> Option<Asset> {
    origin::request_path_on(url, KIND, platform).and_then(asset)
}

/// The shell may navigate only within its own origin.
pub fn allow(url: &str, platform: Platform) -> bool {
    origin::navigation_allowed(url, KIND, platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_the_shell_and_the_shared_bridge_on_its_origin_only() {
        let p = Platform::Mac;
        for url in [
            start(p),
            origin::url(KIND, "/shell.js", p),
            origin::url(KIND, "/shell.css?v=1", p),
            origin::url(KIND, "/bridge.js", p),
        ] {
            let a = serve(&url, p).unwrap_or_else(|| panic!("{url} not served"));
            assert!(a.csp_header, "{url} without the CSP header");
        }
        assert!(serve(&origin::url(KIND, "/nope.js", p), p).is_none());
        assert!(serve(&origin::url("chat", "/shell.js", p), p).is_none());
        assert!(allow(&start(p), p));
        assert!(!allow("https://example.com/", p));
    }

    #[test]
    fn the_page_speaks_bridge_v1_as_a_shell() {
        let html = std::str::from_utf8(asset(START).unwrap().body).unwrap();
        assert!(html.contains("/bridge.js") && html.contains("/shell.js"));
        assert!(
            !html.contains("<script>"),
            "the island CSP allows no inline script"
        );
        let js = std::str::from_utf8(asset("/shell.js").unwrap().body).unwrap();
        assert!(js.contains("kind: \"shell\"") && js.contains("bridge.ready()"));
        assert!(fa_island_proto::IslandBridge::new(KIND, Platform::Mac, false).is_some());
    }
}
