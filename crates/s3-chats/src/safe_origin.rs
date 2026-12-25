//! The island origin on WebView2, with a reserved suffix.
//!
//! Bridge v0 (s1-bridge) spells `faustian-island://<kind>/` on WebView2 as
//! `https://faustian-island.<kind>/`: wry's custom-protocol workaround puts the URL's host
//! after `https://<scheme>.`. That makes the island kind a top-level domain, and `chat`,
//! `shell` and `web` are delegated TLDs (IANA root zone), so `faustian-island.chat` is a name
//! somebody else can register. This module spells the same origin with a suffix after the
//! kind (`https://faustian-island.<kind>.localhost/`), and is the one place in this spike
//! that knows about it.
//!
//! s1-bridge is not changed here. Its `Session` still compares the sender with today's
//! spelling, so the host checks the real engine URL against the suffixed origin first and
//! then hands the session the URL in the spelling it knows ([`to_bridge_url`]).
//! `spikes/psd1cs/origin-localhost.patch` is the change to `s1-bridge/src/origin.rs` that
//! makes this module unnecessary.

use s1_bridge::origin::{self, Platform, SCHEME};

/// What the origin experiment tries, in order. `""` is bridge v0 as merged.
pub const CANDIDATES: [&str; 5] = ["", ".localhost", ".invalid", ".test", ".example"];

/// The suffix this spike runs on.
pub const CHOSEN: &str = ".localhost";

/// A suffix is empty or dot-separated lowercase labels (`.localhost`).
pub fn valid_suffix(suffix: &str) -> bool {
    suffix.is_empty()
        || (suffix.starts_with('.')
            && suffix[1..]
                .split('.')
                .all(|l| !l.is_empty() && l.bytes().all(|c| c.is_ascii_lowercase())))
}

/// The suffix in use on `platform`: only WebView2 has host names.
fn used(platform: Platform, suffix: &str) -> &str {
    match platform {
        Platform::Win => suffix,
        Platform::Mac | Platform::Linux => "",
    }
}

/// The origin as the engine reports it (`location.origin`, the IPC source, navigations).
pub fn engine_origin(kind: &str, platform: Platform, suffix: &str) -> String {
    format!(
        "{}{}",
        origin::origin(kind, platform),
        used(platform, suffix)
    )
}

/// The start URL for wry's builder. wry turns `faustian-island://<host>/…` into
/// `https://faustian-island.<host>/…` on WebView2, so the suffix goes after the kind.
pub fn start_url(kind: &str, path: &str, platform: Platform, suffix: &str) -> String {
    debug_assert!(path.starts_with('/'));
    format!("{SCHEME}://{kind}{}{path}", used(platform, suffix))
}

/// True when `url` is on `kind`'s origin: the origin itself, or followed by `/`, `?` or `#`.
pub fn same_origin(url: &str, kind: &str, platform: Platform, suffix: &str) -> bool {
    rest(url, kind, platform, suffix).is_some()
}

fn rest<'a>(url: &'a str, kind: &str, platform: Platform, suffix: &str) -> Option<&'a str> {
    let rest = url.strip_prefix(engine_origin(kind, platform, suffix).as_str())?;
    match rest.as_bytes().first() {
        None | Some(b'/' | b'?' | b'#') => Some(rest),
        Some(_) => None,
    }
}

/// An engine URL on `kind`'s suffixed origin, in the spelling s1-bridge's session and
/// navigation rule know. `None` for any other URL: the caller treats that as foreign.
pub fn to_bridge_url(url: &str, kind: &str, platform: Platform, suffix: &str) -> Option<String> {
    rest(url, kind, platform, suffix)
        .map(|rest| format!("{}{rest}", origin::origin(kind, platform)))
}

/// A request as the scheme handler sees it (wry reverts its workaround first, so the host
/// is `<kind><suffix>` on WebView2 and `<kind>` elsewhere): the kind and the path, without
/// query or fragment. `None` for another scheme, a wrong suffix or a bad kind.
pub fn request<'a>(url: &'a str, platform: Platform, suffix: &str) -> Option<(&'a str, &'a str)> {
    let rest = url.strip_prefix(SCHEME)?.strip_prefix("://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(end);
    let kind = host.strip_suffix(used(platform, suffix))?;
    if !origin::valid_kind(kind) {
        return None;
    }
    let path = if tail.starts_with('/') { tail } else { "/" };
    Some((kind, path.split(['?', '#']).next().unwrap_or("/")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings() {
        assert_eq!(
            engine_origin("chat", Platform::Win, CHOSEN),
            "https://faustian-island.chat.localhost"
        );
        assert_eq!(
            engine_origin("chat", Platform::Win, ""),
            "https://faustian-island.chat"
        );
        assert_eq!(
            engine_origin("chat", Platform::Linux, CHOSEN),
            "faustian-island://chat"
        );
        assert_eq!(
            engine_origin("chat", Platform::Mac, CHOSEN),
            "faustian-island://chat"
        );
        assert_eq!(
            start_url("chat", "/index.html", Platform::Win, CHOSEN),
            "faustian-island://chat.localhost/index.html"
        );
        assert_eq!(
            start_url("chat", "/index.html", Platform::Linux, CHOSEN),
            "faustian-island://chat/index.html"
        );
        for s in CANDIDATES {
            assert!(valid_suffix(s), "{s}");
        }
        for s in ["localhost", ".", ".Local", ".a..b", ".a/b"] {
            assert!(!valid_suffix(s), "{s}");
        }
    }

    #[test]
    fn only_the_suffixed_origin_is_the_island() {
        let p = Platform::Win;
        for ok in [
            "https://faustian-island.chat.localhost",
            "https://faustian-island.chat.localhost/",
            "https://faustian-island.chat.localhost/index.html?x#y",
            "https://faustian-island.chat.localhost?x",
        ] {
            assert!(same_origin(ok, "chat", p, CHOSEN), "{ok}");
        }
        for bad in [
            // Bridge v0's spelling is another origin now, and so is every look-alike.
            "https://faustian-island.chat/",
            "https://faustian-island.chat.localhost./",
            "https://faustian-island.chat.localhost.evil.example/",
            "https://faustian-island.chat.localhostx/",
            "https://faustian-island.chat.localhost:8443/",
            "https://faustian-island.chat.localhost@evil.example/",
            "http://faustian-island.chat.localhost/",
            "https://faustian-island.shell.localhost/",
            "https://evil.faustian-island.chat.localhost/",
            "faustian-island://chat/",
            "about:blank",
            "data:text/html,x",
        ] {
            assert!(!same_origin(bad, "chat", p, CHOSEN), "{bad}");
            assert_eq!(to_bridge_url(bad, "chat", p, CHOSEN), None, "{bad}");
        }
        // Without host names nothing changes.
        assert!(same_origin(
            "faustian-island://chat/x",
            "chat",
            Platform::Linux,
            CHOSEN
        ));
        assert!(!same_origin(
            "faustian-island://chat.localhost/x",
            "chat",
            Platform::Linux,
            CHOSEN
        ));
    }

    #[test]
    fn the_session_gets_the_spelling_it_knows() {
        let got = to_bridge_url(
            "https://faustian-island.chat.localhost/index.html?a=1",
            "chat",
            Platform::Win,
            CHOSEN,
        )
        .unwrap();
        assert_eq!(got, "https://faustian-island.chat/index.html?a=1");
        assert!(origin::same_origin(&got, "chat", Platform::Win));
        let got =
            to_bridge_url("faustian-island://chat/", "chat", Platform::Linux, CHOSEN).unwrap();
        assert!(origin::same_origin(&got, "chat", Platform::Linux));
    }

    #[test]
    fn scheme_handler_requests() {
        let w = Platform::Win;
        assert_eq!(
            request(
                "faustian-island://chat.localhost/v2/chat.js?x=1#y",
                w,
                CHOSEN
            ),
            Some(("chat", "/v2/chat.js"))
        );
        assert_eq!(
            request("faustian-island://shell.localhost", w, CHOSEN),
            Some(("shell", "/"))
        );
        assert_eq!(
            request("faustian-island://shell.localhost?x", w, CHOSEN),
            Some(("shell", "/"))
        );
        assert_eq!(
            request("faustian-island://chat/index.html", w, ""),
            Some(("chat", "/index.html"))
        );
        assert_eq!(
            request("faustian-island://chat/index.html", Platform::Linux, CHOSEN),
            Some(("chat", "/index.html"))
        );
        for bad in [
            "faustian-island://chat/index.html",
            "faustian-island://chat.localhost.evil/index.html",
            "faustian-island://chat.invalid/index.html",
            "faustian-island://.localhost/index.html",
            "faustian-island://Chat.localhost/",
            "https://faustian-island.chat.localhost/",
        ] {
            assert_eq!(request(bad, w, CHOSEN), None, "{bad}");
        }
    }
}
