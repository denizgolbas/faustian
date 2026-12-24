//! The `faustian-island://` scheme: embedded pages, their CSP, and the navigation rule.
//!
//! Each island kind is its own origin (`faustian-island://<kind>/`, plan/03-deep §4.5).
//! This spike has one kind, `probe`. Pages come from the binary, never from disk.

pub const SCHEME: &str = "faustian-island";
pub const KIND: &str = "probe";

/// The CSP from plan/03-ui-stack-deep.md §4.5, sent as a response header only. The probe page
/// has an inline script that must not run, so the page can tell whether the engine honours a
/// CSP header on a custom-scheme response.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
img-src 'self' data: blob: faustian-file:; font-src 'self'; media-src 'self' blob:; \
connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; object-src 'none'; \
base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// The island's start page.
pub fn entry_url() -> String {
    format!("{SCHEME}://{KIND}/index.html")
}

/// The origin a page of this kind must have, as `location.origin` and the navigation rule see it.
pub fn origin() -> String {
    format!("{SCHEME}://{KIND}")
}

const ASSETS: &[(&str, &str, &[u8])] = &[
    (
        "/index.html",
        "text/html; charset=utf-8",
        include_bytes!("../assets/probe/index.html"),
    ),
    (
        "/island.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../assets/probe/island.js"),
    ),
    (
        "/island.css",
        "text/css; charset=utf-8",
        include_bytes!("../assets/probe/island.css"),
    ),
];

#[derive(Debug, PartialEq, Eq)]
pub struct Served {
    pub status: u16,
    pub content_type: &'static str,
    pub body: &'static [u8],
}

/// Answers one scheme request. Anything but a known asset of this kind is a 404 with an
/// empty body, including other kinds (`faustian-island://chat/...`), queries and `..`.
pub fn serve(url: &str) -> Served {
    let not_found = Served {
        status: 404,
        content_type: "text/plain; charset=utf-8",
        body: b"",
    };
    let Some(rest) = url.strip_prefix(&format!("{SCHEME}://{KIND}")) else {
        return not_found;
    };
    let path = if rest.is_empty() || rest == "/" {
        "/index.html"
    } else {
        rest
    };
    ASSETS
        .iter()
        .find(|(p, _, _)| *p == path)
        .map(|(_, content_type, body)| Served {
            status: 200,
            content_type,
            body,
        })
        .unwrap_or(not_found)
}

/// Navigation rule: a page may only load documents from its own origin. Everything else
/// (http, https, file, data, about:blank, another kind) is cancelled.
pub fn navigation_allowed(url: &str) -> bool {
    let origin = origin();
    url == origin || url.starts_with(&format!("{origin}/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_embedded_assets_with_types() {
        let page = serve(&entry_url());
        assert_eq!(page.status, 200);
        assert!(page.content_type.starts_with("text/html"));
        assert!(
            std::str::from_utf8(page.body)
                .unwrap()
                .contains("island.js")
        );
        assert_eq!(serve("faustian-island://probe/").body, page.body);
        assert_eq!(
            serve("faustian-island://probe/island.js").content_type,
            "text/javascript; charset=utf-8"
        );
    }

    #[test]
    fn everything_else_is_not_found() {
        for url in [
            "faustian-island://probe/nope.js",
            "faustian-island://probe/../index.html",
            "faustian-island://probe/index.html?x=1",
            "faustian-island://chat/index.html",
            "faustian-island://probex/index.html",
            "https://probe/index.html",
            "file:///etc/hosts",
        ] {
            assert_eq!(serve(url).status, 404, "{url}");
        }
    }

    #[test]
    fn navigation_stays_inside_the_origin() {
        assert!(navigation_allowed(&entry_url()));
        assert!(navigation_allowed("faustian-island://probe"));
        for url in [
            "https://example.com/",
            "http://localhost/",
            "file:///etc/hosts",
            "about:blank",
            "data:text/html,hi",
            "faustian-island://chat/index.html",
            "faustian-island://probe.evil/index.html",
        ] {
            assert!(!navigation_allowed(url), "{url}");
        }
    }

    #[test]
    fn csp_blocks_inline_script_network_and_frames() {
        assert!(CSP.contains("script-src 'self';"));
        assert!(!CSP.contains("unsafe-inline"));
        assert!(CSP.contains("connect-src 'none'"));
        assert!(CSP.contains("frame-src 'none'"));
        assert!(CSP.contains("frame-ancestors 'none'"));
        // The page relies on the header alone, so it must not also carry a meta CSP.
        let html = std::str::from_utf8(serve(&entry_url()).body).unwrap();
        assert!(!html.contains("Content-Security-Policy"));
    }
}
