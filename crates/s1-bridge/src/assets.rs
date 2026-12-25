//! Pages and scripts every host serves from the binary, never from disk, and the one
//! response every host's scheme handler sends for them.

use std::borrow::Cow;

use http::{Response, StatusCode, header};

use crate::{
    mutate::{self, Mutation},
    origin,
};

/// The island kind of the bridge test pages. Its own origin, apart from each host's page.
pub const TEST_KIND: &str = "bridge";
/// A second kind the bridge test loads to send messages from a foreign origin.
pub const STRANGER_KIND: &str = "stranger";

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

/// The stranger page, on the [`STRANGER_KIND`] origin.
pub fn stranger(path: &str) -> Option<Asset> {
    let (content_type, body): (_, &'static [u8]) = match path {
        "/" | "/index.html" => (HTML, include_bytes!("../assets/stranger/index.html")),
        "/stranger.js" => (JS, include_bytes!("../assets/stranger/stranger.js")),
        _ => return shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

/// What a host's scheme handler answers for `url` when it serves the bridge test: the test
/// pages on their origin, the stranger page on its own.
pub fn serve_bridge_test(url: &str) -> Option<Asset> {
    match origin::request_path(url, TEST_KIND) {
        Some(path) => bridge_test(path),
        None => origin::request_path(url, STRANGER_KIND).and_then(stranger),
    }
}

/// A scheme handler's response body.
pub type Body = Cow<'static, [u8]>;

/// The one response every host's scheme handler sends: the file with its content type, the
/// CSP header (left out only for the meta-CSP test page) and `no-store`; or a plain 404.
pub fn response(asset: Option<Asset>) -> Response<Body> {
    let builder = Response::builder().header(header::CACHE_CONTROL, "no-store");
    match asset {
        Some(a) => {
            let mut builder = builder
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, a.content_type);
            if a.csp_header && !mutate::on(Mutation::NoCspHeader) {
                builder = builder.header(header::CONTENT_SECURITY_POLICY, origin::CSP);
            }
            builder.body(Cow::Borrowed(a.body))
        }
        None => builder
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Cow::Borrowed(&b"not found"[..])),
    }
    .expect("static headers are valid")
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
    fn served_only_on_the_test_origins() {
        // The request URL as the scheme handler sees it on this OS (on Windows the host
        // carries the reserved suffix).
        let at = |kind: &str, path: &str| origin::start_url(kind, path);
        assert!(serve_bridge_test(&at("bridge", "/index.html")).is_some());
        assert!(serve_bridge_test(&at("bridge", "/meta.html?x")).is_some());
        assert!(serve_bridge_test(&at("probe", "/index.html")).is_none());
        let page = serve_bridge_test(&at("stranger", "/")).unwrap();
        assert!(page.csp_header);
        assert!(text(page).contains(r#"<script src="/stranger.js"></script>"#));
        assert!(serve_bridge_test(&at("stranger", "/test.js")).is_none());
        assert!(serve_bridge_test(&at("stranger", "/bridge.js")).is_some());
        assert!(serve_bridge_test(&at("bridge", "/stranger.js")).is_none());
        // The other platforms' spelling of the same file is not this platform's origin.
        let other = if origin::Platform::current() == origin::Platform::Win {
            origin::Platform::Linux
        } else {
            origin::Platform::Win
        };
        assert!(serve_bridge_test(&origin::start_url_on("bridge", "/index.html", other)).is_none());
        assert_eq!(shared("/bridge.js").map(|a| a.body), Some(BRIDGE_JS));
        assert_eq!(shared("/index.html"), None);
    }

    #[test]
    fn one_response_for_every_host() {
        let ok = response(bridge_test("/index.html"));
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(ok.headers()[header::CONTENT_SECURITY_POLICY], origin::CSP);
        assert_eq!(ok.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(ok.headers()[header::CONTENT_TYPE], HTML);
        let meta = response(bridge_test("/meta.html"));
        assert_eq!(meta.status(), StatusCode::OK);
        assert!(
            meta.headers()
                .get(header::CONTENT_SECURITY_POLICY)
                .is_none()
        );
        let missing = response(None);
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(missing.body().as_ref(), b"not found");
    }
}
