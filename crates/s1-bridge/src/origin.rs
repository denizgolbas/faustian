//! Island origins, the navigation rule and the CSP (plan/03-ui-stack-deep.md §4.5).
//!
//! Each island kind is its own origin, `faustian-island://<kind>/`. One engine needs another
//! spelling: WebView2 only serves a custom scheme through wry's workaround, which turns
//! `faustian-island://<host>/` into `https://faustian-island.<host>/` (wry 0.58.2,
//! `custom_protocol_workaround`, with `with_https_scheme(true)`). The host there is
//! `<kind>.localhost`, never the bare kind: a bare kind would be the top-level domain of a
//! public host name, and `chat`, `shell` and `web` are delegated TLDs, so
//! `faustian-island.chat` is a name anyone can register. `.localhost` is reserved (RFC 6761)
//! and Chromium resolves it to loopback itself, without a DNS query (spikes/psd1cs/RAPOR.md).
//! wry converts only the builder's start URL; `load_url`, the navigation handler and the IPC
//! handler all see the https spelling. So every host asks this module for its URLs and
//! checks, and the rule is the same everywhere: a page may only reach documents of its own
//! kind's origin.

/// The scheme all three hosts register.
pub const SCHEME: &str = "faustian-island";

/// What follows the kind in the island's host name on WebView2 (see the module comment).
pub const WIN_HOST_SUFFIX: &str = ".localhost";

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
        Platform::Win => format!("https://{SCHEME}.{kind}{WIN_HOST_SUFFIX}"),
        Platform::Mac | Platform::Linux => format!("{SCHEME}://{kind}"),
    }
}

/// The URL of `path` (starting with `/`) on `kind`'s origin, in the spelling `load_url` needs
/// on `platform`.
pub fn url(kind: &str, path: &str, platform: Platform) -> String {
    debug_assert!(path.starts_with('/'));
    format!("{}{path}", origin(kind, platform))
}

/// The start URL to give wry's builder on this OS.
pub fn start_url(kind: &str, path: &str) -> String {
    start_url_on(kind, path, Platform::current())
}

/// The start URL to give wry's builder on `platform`. wry converts this one itself on
/// Windows (`faustian-island://<host>/` to `https://faustian-island.<host>/`), so the host
/// carries [`WIN_HOST_SUFFIX`] there.
pub fn start_url_on(kind: &str, path: &str, platform: Platform) -> String {
    match platform {
        Platform::Win => format!("{SCHEME}://{kind}{WIN_HOST_SUFFIX}{path}"),
        Platform::Mac | Platform::Linux => format!("{SCHEME}://{kind}{path}"),
    }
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

/// Turns a request URL as the scheme handler sees it on this OS into a path on `kind`'s
/// origin. `None` for another scheme or kind. Query and fragment are dropped.
pub fn request_path<'a>(url: &'a str, kind: &str) -> Option<&'a str> {
    request_path_on(url, kind, Platform::current())
}

/// [`request_path`] for `platform`. wry hands the handler `faustian-island://<host>/…` on
/// every engine (it reverts the Windows workaround first); the host is the kind, followed by
/// [`WIN_HOST_SUFFIX`] on Windows.
pub fn request_path_on<'a>(url: &'a str, kind: &str, platform: Platform) -> Option<&'a str> {
    let rest = url
        .strip_prefix(SCHEME)?
        .strip_prefix("://")?
        .strip_prefix(kind)?;
    let rest = match platform {
        Platform::Win => rest.strip_prefix(WIN_HOST_SUFFIX)?,
        Platform::Mac | Platform::Linux => rest,
    };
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
            "https://faustian-island.bridge.localhost"
        );
        assert_eq!(
            url("bridge", "/meta.html", Platform::Win),
            "https://faustian-island.bridge.localhost/meta.html"
        );
        assert_eq!(
            start_url_on("bridge", "/index.html", Platform::Linux),
            "faustian-island://bridge/index.html"
        );
        // What wry turns into the Windows origin above.
        assert_eq!(
            start_url_on("bridge", "/index.html", Platform::Win),
            "faustian-island://bridge.localhost/index.html"
        );
        assert_eq!(
            start_url("bridge", "/index.html"),
            start_url_on("bridge", "/index.html", Platform::current())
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
                "http://faustian-island.bridge.localhost/",
                "https://faustian-island.bridge.localhost./",
                "https://faustian-island.bridge.localhost.evil/",
                "https://faustian-island.bridge.localhost:8443/",
                "https://faustian-island.probe.localhost/",
            ] {
                assert!(!navigation_allowed(u, "bridge", p), "{p:?} {u}");
            }
        }
        // Each platform accepts only its own spelling, and the kind as a bare TLD is nobody's.
        assert!(!navigation_allowed(
            "https://faustian-island.bridge.localhost/",
            "bridge",
            Platform::Mac
        ));
        assert!(!navigation_allowed(
            "https://faustian-island.bridge/",
            "bridge",
            Platform::Win
        ));
        assert!(!navigation_allowed(
            "faustian-island://bridge/",
            "bridge",
            Platform::Win
        ));
    }

    #[test]
    fn request_paths() {
        let l = Platform::Linux;
        assert_eq!(
            request_path_on("faustian-island://bridge/index.html", "bridge", l),
            Some("/index.html")
        );
        assert_eq!(
            request_path_on("faustian-island://bridge", "bridge", l),
            Some("/")
        );
        assert_eq!(
            request_path_on("faustian-island://bridge/a.js?x=1#y", "bridge", l),
            Some("/a.js")
        );
        for bad in [
            "faustian-island://bridgex/index.html",
            "faustian-island://probe/index.html",
            "faustian-island://bridge.localhost/index.html",
            "https://faustian-island.bridge/index.html",
            "other://bridge/index.html",
        ] {
            assert_eq!(request_path_on(bad, "bridge", l), None, "{bad}");
        }
        // Windows: the handler sees the host wry was given, kind and suffix.
        let w = Platform::Win;
        assert_eq!(
            request_path_on("faustian-island://bridge.localhost/a.js?x", "bridge", w),
            Some("/a.js")
        );
        assert_eq!(
            request_path_on("faustian-island://bridge.localhost", "bridge", w),
            Some("/")
        );
        for bad in [
            "faustian-island://bridge/index.html",
            "faustian-island://bridge.localhost.evil/index.html",
            "faustian-island://bridge.localhostx/index.html",
            "faustian-island://probe.localhost/index.html",
        ] {
            assert_eq!(request_path_on(bad, "bridge", w), None, "{bad}");
        }
        // Every start URL comes back as its path on its own platform, and only there.
        for p in ALL {
            let start = start_url_on("bridge", "/index.html", p);
            assert_eq!(request_path_on(&start, "bridge", p), Some("/index.html"));
            assert!(same_origin(&url("bridge", "/index.html", p), "bridge", p));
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
