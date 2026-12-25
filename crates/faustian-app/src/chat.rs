//! The chat island's page (Ü0, item 6ywhky): v2's chat files (`assets/v2`, copied from v2's
//! `extension/media`) with `fa_chat_pane`'s shim that runs them on bridge v1, served on the
//! `chat` origin. What a VS Code web view gave v2's page and an island does not is added here:
//! the skeleton (`fa_chat_pane::page::chat_html`), `window.STR` (`/chat/boot.js`, from v2's
//! strings in the system language) and the theme variables (`/chat/theme.css`).

use fa_chat_pane::page::{self, Urls};
use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub const KIND: &str = "chat";
pub const START: &str = "/index.html";

pub const URLS: Urls<'static> = Urls {
    v2: "/v2/",
    compat: "/chat/compat.js",
    // After v2's strings: the focus handover's page script and its start (crate::focus).
    boot: &["/chat/boot.js", "/focus.js", "/chat/focus-start.js"],
    css: &["/chat/theme.css"],
};

const STRINGS: &str = include_str!("../assets/v2/strings.json");

/// v2's chat files, as `/v2/<path>`.
const V2: &[(&str, &[u8])] = &[
    ("md.js", include_bytes!("../assets/v2/md.js")),
    ("steps.js", include_bytes!("../assets/v2/steps.js")),
    ("chat.js", include_bytes!("../assets/v2/chat.js")),
    (
        "shell/chat-skin.js",
        include_bytes!("../assets/v2/shell/chat-skin.js"),
    ),
    (
        "shell/chat-clip.js",
        include_bytes!("../assets/v2/shell/chat-clip.js"),
    ),
    (
        "shared/tokens.css",
        include_bytes!("../assets/v2/shared/tokens.css"),
    ),
    ("steps.css", include_bytes!("../assets/v2/steps.css")),
    ("chat.css", include_bytes!("../assets/v2/chat.css")),
    (
        "shell/chat-skin.css",
        include_bytes!("../assets/v2/shell/chat-skin.css"),
    ),
];

/// `tr` when the system's language is Turkish (`LC_ALL`, `LC_MESSAGES`, `LANG`), else `en`:
/// v2's rule for its own strings.
pub fn language() -> &'static str {
    let asked = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    if asked.to_ascii_lowercase().starts_with("tr") {
        "tr"
    } else {
        "en"
    }
}

/// `window.STR` (v2's strings in `lang`, with `lang` in it) and `window.AGENT`, which v2 wrote
/// into an inline script; `<` is escaped so no string can end a script.
pub fn boot_js(lang: &str) -> String {
    let tables: Value = serde_json::from_str(STRINGS).expect("strings.json is JSON");
    let table = tables.get(lang).unwrap_or(&tables["en"]);
    let text = |v: &Value| v.to_string().replace('<', "\\u003c");
    format!(
        "\"use strict\";\nwindow.STR = {};\nwindow.AGENT = {};\n",
        text(table),
        text(&json!({"name": "", "color": "#a78bfa"}))
    )
}

fn leak(s: String) -> &'static [u8] {
    Box::leak(s.into_boxed_str()).as_bytes()
}

/// The chat page's files; every one gets the CSP header.
pub fn asset(path: &str) -> Option<Asset> {
    static HTML: OnceLock<&'static [u8]> = OnceLock::new();
    static BOOT: OnceLock<&'static [u8]> = OnceLock::new();
    static FOCUS_START: OnceLock<&'static [u8]> = OnceLock::new();
    const JS: &str = "text/javascript; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let (content_type, body): (&'static str, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            HTML.get_or_init(|| leak(page::chat_html(&URLS))),
        ),
        "/chat/compat.js" => (JS, page::COMPAT_JS.as_bytes()),
        "/chat/boot.js" => (JS, BOOT.get_or_init(|| leak(boot_js(language())))),
        "/focus.js" => (JS, crate::focus::PAGE_JS),
        // The composer is v2's `#input`; Escape stays the chat's own key.
        "/chat/focus-start.js" => (
            JS,
            FOCUS_START.get_or_init(|| leak(crate::focus::start_js(Some("#input"), false))),
        ),
        "/chat/theme.css" => (CSS, include_bytes!("../assets/chat/theme.css")),
        p => match p
            .strip_prefix("/v2/")
            .and_then(|f| V2.iter().find(|(n, _)| *n == f))
        {
            Some((name, body)) => (if name.ends_with(".css") { CSS } else { JS }, *body),
            None => return assets::shared(path),
        },
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

pub fn start(platform: Platform) -> String {
    origin::start_url_on(KIND, START, platform)
}

pub fn serve(url: &str, platform: Platform) -> Option<Asset> {
    origin::request_path_on(url, KIND, platform).and_then(asset)
}

pub fn allow(url: &str, platform: Platform) -> bool {
    origin::navigation_allowed(url, KIND, platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every script and stylesheet the page names is served, with the CSP header.
    #[test]
    fn everything_the_page_names_is_served() {
        let html = std::str::from_utf8(asset(START).unwrap().body).unwrap();
        let refs: Vec<&str> = html
            .split(['"'])
            .filter(|s| s.starts_with('/') && (s.ends_with(".js") || s.ends_with(".css")))
            .collect();
        assert_eq!(
            refs.len(),
            2 + URLS.boot.len() + URLS.css.len() + page::CHAT_JS.len() + page::CHAT_CSS.len(),
            "{refs:?}"
        );
        for r in refs {
            let a = serve(&origin::url(KIND, r, Platform::Mac), Platform::Mac)
                .unwrap_or_else(|| panic!("{r} is named by the page but not served"));
            assert!(a.csp_header && !a.body.is_empty(), "{r}");
        }
        assert!(
            !html.contains("<script>"),
            "the island CSP allows no inline script"
        );
        assert!(
            serve(
                &origin::url(KIND, "/v2/extension.js", Platform::Mac),
                Platform::Mac
            )
            .is_none()
        );
        assert!(
            serve(
                &origin::url("shell", "/v2/chat.js", Platform::Mac),
                Platform::Mac
            )
            .is_none()
        );
        assert!(allow(&start(Platform::Mac), Platform::Mac));
        assert!(!allow("https://example.com/", Platform::Mac));
    }

    #[test]
    fn the_strings_are_v2s_in_both_languages() {
        let t: Value = serde_json::from_str(STRINGS).unwrap();
        let (en, tr) = (t["en"].as_object().unwrap(), t["tr"].as_object().unwrap());
        assert_eq!(en.len(), tr.len(), "every table is whole (v2's tables())");
        assert_eq!(
            (t["en"]["lang"].as_str(), t["tr"]["lang"].as_str()),
            (Some("en"), Some("tr"))
        );
        let boot = boot_js("tr");
        assert!(
            boot.starts_with("\"use strict\";\nwindow.STR = {\"lang\":\"tr\""),
            "{}",
            &boot[..80]
        );
        assert!(!boot.contains("</"), "no string can end the script");
        assert!(
            boot_js("xx").contains("\"lang\":\"en\""),
            "an unknown language falls back to English"
        );
        assert!(fa_island_proto::IslandBridge::new(KIND, Platform::Mac, false).is_some());
    }
}
