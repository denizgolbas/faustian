//! Island origins, the navigation rule and the CSP (plan/03-ui-stack-deep.md §4.5).
//!
//! Each island kind is its own origin, `faustian-island://<kind>/`. One engine needs another
//! spelling: WebView2 only serves a custom scheme through wry's workaround, which turns
//! `faustian-island://<kind>/` into `https://faustian-island.<kind>/` (wry 0.58.2,
//! `custom_protocol_workaround`, with `with_https_scheme(true)`). wry converts only the
//! builder's start URL; `load_url`, the navigation handler and the IPC handler all see the
//! https spelling. So every host asks this module for its URLs and checks, and the rule is
//! the same everywhere: a page may only reach documents of its own kind's origin.

/// The scheme all three hosts register.
pub const SCHEME: &str = "faustian-island";

/// The CSP from plan §4.5. Sent as a response header; [`csp_meta`] is the `<meta>` form.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
img-src 'self' data: blob: faustian-file:; font-src 'self'; media-src 'self' blob:; \
connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; object-src 'none'; \
base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Win,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(windows) {
            Self::Win
        } else {
            Self::Linux
        }
    }

    /// The `platform` value of `sys.init` (plan §4.4).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mac => "mac",
            Self::Win => "win",
            Self::Linux => "linux",
        }
    }
}

/// `kind` must be lowercase ASCII letters: it becomes a host name.
pub fn valid_kind(kind: &str) -> bool {
    !kind.is_empty() && kind.len() <= 16 && kind.bytes().all(|c| c.is_ascii_lowercase())
}

/// The origin pages of `kind` have on `platform`, as `location.origin` reports it.
pub fn origin(kind: &str, platform: Platform) -> String {
    debug_assert!(valid_kind(kind));
    match platform {
        Platform::Win => format!("https://{SCHEME}.{kind}"),
        Platform::Mac | Platform::Linux => format!("{SCHEME}://{kind}"),
    }
}

/// The URL of `path` (starting with `/`) on `kind`'s origin, in the spelling `load_url` needs
/// on `platform`.
pub fn url(kind: &str, path: &str, platform: Platform) -> String {
    debug_assert!(path.starts_with('/'));
    format!("{}{path}", origin(kind, platform))
}

/// The start URL to give wry's builder. wry converts this one itself on Windows, so it is
/// the canonical spelling everywhere.
pub fn start_url(kind: &str, path: &str) -> String {
    format!("{SCHEME}://{kind}{path}")
}

/// True when `url` is on `kind`'s origin on `platform`: the origin itself, or the origin
/// followed by `/`, `?` or `#`. Anything else (http, https elsewhere, file, data, blob,
/// about:blank, another kind, `faustian-island://kind.evil`) is false.
pub fn same_origin(url: &str, kind: &str, platform: Platform) -> bool {
    let origin = origin(kind, platform);
    match url.strip_prefix(origin.as_str()) {
        Some("") => true,
        Some(rest) => matches!(rest.as_bytes()[0], b'/' | b'?' | b'#'),
        None => false,
    }
}

/// The navigation rule: a navigation is allowed only inside the island's own origin.
pub fn navigation_allowed(url: &str, kind: &str, platform: Platform) -> bool {
    if crate::mutate::on(crate::mutate::Mutation::AllowOutside)
        && url.starts_with(crate::test_run::OUTSIDE)
    {
        return true;
    }
    same_origin(url, kind, platform)
}

/// Turns a request URL as the scheme handler sees it into a path on `kind`'s origin.
/// wry hands the handler the canonical spelling on every engine (it reverts the Windows
/// workaround first). `None` for another scheme or kind. Query and fragment are dropped.
pub fn request_path<'a>(url: &'a str, kind: &str) -> Option<&'a str> {
    let rest = url
        .strip_prefix(SCHEME)?
        .strip_prefix("://")?
        .strip_prefix(kind)?;
    let path = match rest.as_bytes().first() {
        None => "/",
        Some(b'/') => rest,
        Some(b'?' | b'#') => "/",
        Some(_) => return None,
    };
    Some(path.split(['?', '#']).next().unwrap_or("/"))
}

/// The CSP as a `<meta http-equiv>` element. `frame-ancestors` is ignored in a meta CSP
/// (CSP3 §6.2), so it is left out rather than reported as an error by the engine.
pub fn csp_meta() -> String {
    let policy = CSP
        .split("; ")
        .filter(|d| !d.starts_with("frame-ancestors"))
        .collect::<Vec<_>>()
        .join("; ");
    format!(r#"<meta http-equiv="Content-Security-Policy" content="{policy}">"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Platform; 3] = [Platform::Mac, Platform::Win, Platform::Linux];

    #[test]
    fn origins_per_platform() {
        assert_eq!(origin("bridge", Platform::Mac), "faustian-island://bridge");
        assert_eq!(
            origin("bridge", Platform::Linux),
            "faustian-island://bridge"
        );
        assert_eq!(
            origin("bridge", Platform::Win),
            "https://faustian-island.bridge"
        );
        assert_eq!(
            url("bridge", "/meta.html", Platform::Win),
            "https://faustian-island.bridge/meta.html"
        );
        assert_eq!(
            start_url("bridge", "/index.html"),
            "faustian-island://bridge/index.html"
        );
    }

    #[test]
    fn navigation_stays_inside_the_origin() {
        for p in ALL {
            for path in ["/index.html", "/", "?x", "#top", ""] {
                let u = format!("{}{path}", origin("bridge", p));
                assert!(navigation_allowed(&u, "bridge", p), "{u}");
            }
            for u in [
                "https://example.com/",
                "http://localhost/",
                "file:///etc/hosts",
                "about:blank",
                "data:text/html,hi",
                "blob:faustian-island://bridge/1",
                "javascript:alert(1)",
                "faustian-island://probe/index.html",
                "faustian-island://bridgex/index.html",
                "faustian-island://bridge.evil/index.html",
                "https://faustian-island.bridge.evil/",
                "https://faustian-island.bridgex/",
                "http://faustian-island.bridge/",
            ] {
                assert!(!navigation_allowed(u, "bridge", p), "{p:?} {u}");
            }
        }
        // Each platform accepts only its own spelling.
        assert!(!navigation_allowed(
            "https://faustian-island.bridge/",
            "bridge",
            Platform::Mac
        ));
        assert!(!navigation_allowed(
            "faustian-island://bridge/",
            "bridge",
            Platform::Win
        ));
    }

    #[test]
    fn request_paths() {
        assert_eq!(
            request_path("faustian-island://bridge/index.html", "bridge"),
            Some("/index.html")
        );
        assert_eq!(
            request_path("faustian-island://bridge", "bridge"),
            Some("/")
        );
        assert_eq!(
            request_path("faustian-island://bridge/a.js?x=1#y", "bridge"),
            Some("/a.js")
        );
        for bad in [
            "faustian-island://bridgex/index.html",
            "faustian-island://probe/index.html",
            "https://faustian-island.bridge/index.html",
            "other://bridge/index.html",
        ] {
            assert_eq!(request_path(bad, "bridge"), None, "{bad}");
        }
    }

    #[test]
    fn csp_blocks_inline_script_network_and_frames() {
        assert!(CSP.contains("script-src 'self';"));
        assert!(!CSP.contains("unsafe-"));
        assert!(CSP.contains("connect-src 'none'"));
        assert!(CSP.contains("frame-src 'none'"));
        assert!(CSP.contains("frame-ancestors 'none'"));
        let meta = csp_meta();
        assert!(meta.contains("script-src 'self'; style-src 'self'"));
        assert!(!meta.contains("frame-ancestors"));
        assert!(meta.ends_with("form-action 'none'\">"));
    }
}
