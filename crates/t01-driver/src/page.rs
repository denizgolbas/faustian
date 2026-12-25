//! The demo island (kind `demo`, `faustian-island://demo/`) and the driver's page script.

use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
    session::Policy,
};

pub const KIND: &str = "demo";
pub const START: &str = "/index.html";

/// The page-side driver. Never served: the host evaluates it in automation builds only, and a
/// build without the feature does not contain it (ci/marker.sh).
#[cfg(feature = "automation")]
pub const DRIVER_JS: &str = include_str!("../assets/driver.js");

/// The driver script as the host evaluates it: with a fault named only in a `test-hooks`
/// build's self-test, else exactly [`DRIVER_JS`].
#[cfg(feature = "automation")]
pub fn driver_js(fault: Option<&str>) -> String {
    match fault {
        Some(f) => DRIVER_JS.replacen(
            "/*FAULT*/ \"\"",
            &format!("/*FAULT*/ {}", serde_json::to_string(f).expect("a string")),
            1,
        ),
        None => DRIVER_JS.to_string(),
    }
}

/// The demo page's own messages, and `drv` (the driver's replies and events) in automation
/// builds. Without automation the page cannot send `drv.*` at all (`denied`).
pub fn policy(automation: bool) -> Policy {
    if automation {
        Policy::new(KIND, &["demo", "drv"], true)
    } else {
        Policy::new(KIND, &["demo"], false)
    }
}

pub fn asset(path: &str) -> Option<Asset> {
    let (content_type, body): (_, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/island/index.html"),
        ),
        "/island.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../assets/island/island.css"),
        ),
        "/island.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../assets/island/island.js"),
        ),
        _ => return assets::shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

/// What the scheme handler answers for a request URL.
pub fn serve(url: &str) -> Option<Asset> {
    origin::request_path(url, KIND).and_then(asset)
}

/// The navigation rule: only the demo origin.
pub fn allow(url: &str) -> bool {
    origin::navigation_allowed(url, KIND, Platform::current())
}

pub fn start_url() -> String {
    origin::start_url(KIND, START)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "automation")]
    #[test]
    fn driver_fault_slot_is_there_once() {
        assert_eq!(DRIVER_JS.matches("/*FAULT*/ \"\"").count(), 1);
        assert_eq!(driver_js(None), DRIVER_JS);
        assert!(
            driver_js(Some("island-poll")).contains("const FAULT = /*FAULT*/ \"island-poll\";")
        );
    }

    #[test]
    fn serves_pages_and_bridge_not_driver() {
        // The request URL is spelled per OS (`<kind>.localhost` as the host on WebView2).
        let at = |kind: &str, path: &str| origin::start_url(kind, path);
        assert_eq!(at(KIND, START), start_url());
        assert!(serve(&at(KIND, "/index.html")).is_some());
        assert!(serve(&at(KIND, "/bridge.js")).is_some());
        assert!(serve(&at(KIND, "/island.js")).is_some());
        // The driver script is never a URL: a page cannot load it by itself.
        assert!(serve(&at(KIND, "/driver.js")).is_none());
        assert!(serve(&at("bridge", "/index.html")).is_none());
        let other = match Platform::current() {
            Platform::Win => Platform::Linux,
            Platform::Mac | Platform::Linux => Platform::Win,
        };
        assert!(serve(&origin::start_url_on(KIND, "/index.html", other)).is_none());
        assert!(serve("https://example.com/index.html").is_none());
    }

    #[test]
    fn navigation_stays_on_demo_origin() {
        assert!(allow(&origin::url(
            KIND,
            "/index.html",
            Platform::current()
        )));
        assert!(!allow("https://example.com/"));
        assert!(!allow("faustian-island://bridge/"));
    }

    #[test]
    fn drv_area_only_with_automation() {
        assert!(policy(true).areas.iter().any(|a| a == "drv"));
        assert!(!policy(false).areas.iter().any(|a| a == "drv"));
        assert!(policy(true).test);
        assert!(!policy(false).test);
    }

    #[cfg(feature = "automation")]
    #[test]
    fn driver_script_has_every_handler() {
        for t in [
            "drv.query",
            "drv.click",
            "drv.type",
            "drv.wait",
            "drv.attached",
        ] {
            assert!(DRIVER_JS.contains(t), "{t}");
        }
    }
}
