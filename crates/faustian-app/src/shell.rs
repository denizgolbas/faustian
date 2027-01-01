//! The shell island's page: v2's shell (its agents area) unchanged, on bridge v1 through
//! `assets/shell/compat.js`, compiled in and served on `faustian-island://shell/` (macOS
//! spelling; `origin` gives each OS its own). The CSP and `/bridge.js` are s1-bridge's. What
//! the page draws comes from `fa_shell_pane` (g3y7t7), run by `fa_shell_live` on the hub thread.

use s1_bridge::{
    assets::{self, Asset},
    envelope::Envelope,
    origin::{self, Platform},
};

pub const KIND: &str = "shell";
pub const START: &str = "/index.html";

/// v2's shell files (`assets/v2`, see its README), by their path under `/v2/`.
const V2: &[(&str, &[u8])] = &[
    (
        "shared/tokens.css",
        include_bytes!("../assets/v2/shared/tokens.css"),
    ),
    (
        "shell/shell.css",
        include_bytes!("../assets/v2/shell/shell.css"),
    ),
    (
        "shell/states.css",
        include_bytes!("../assets/v2/shell/states.css"),
    ),
    (
        "shell/areas/ajanlar.css",
        include_bytes!("../assets/v2/shell/areas/ajanlar.css"),
    ),
    (
        "shell/states.js",
        include_bytes!("../assets/v2/shell/states.js"),
    ),
    (
        "shell/shell.js",
        include_bytes!("../assets/v2/shell/shell.js"),
    ),
    (
        "shell/clip.js",
        include_bytes!("../assets/v2/shell/clip.js"),
    ),
    (
        "shell/chat-order.js",
        include_bytes!("../assets/v2/shell/chat-order.js"),
    ),
    (
        "shell/areas/ajanlar.js",
        include_bytes!("../assets/v2/shell/areas/ajanlar.js"),
    ),
    (
        "tools/claude.svg",
        include_bytes!("../assets/v2/tools/claude.svg"),
    ),
];

/// Where the page finds the tools' logos (v2's state `logoBase`).
pub const LOGO_BASE: &str = "/v2/tools/";

/// The shell page's files; every one gets the CSP header.
pub fn asset(path: &str) -> Option<Asset> {
    const JS: &str = "text/javascript; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let (content_type, body): (&'static str, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/shell/index.html"),
        ),
        "/shell/compat.js" => (JS, include_bytes!("../assets/shell/compat.js")),
        "/shell/rowmenu.js" => (JS, include_bytes!("../assets/shell/rowmenu.js")),
        // The hand-over menu: "Devret" and the like offer the other accounts.
        "/shell/handover.js" => (JS, include_bytes!("../assets/shell/handover.js")),
        "/shell/handover.css" => (CSS, include_bytes!("../assets/shell/handover.css")),
        // The new agent dialog's error line goes once another folder is picked.
        "/shell/dialog.js" => (JS, include_bytes!("../assets/shell/dialog.js")),
        // A chat in a worktree the hub made says its branch under its row.
        "/shell/worktree.js" => (JS, include_bytes!("../assets/shell/worktree.js")),
        "/shell/worktree.css" => (CSS, include_bytes!("../assets/shell/worktree.css")),
        // A chat's team ("Ekip"): its header says it is on, and turns it off or stops it.
        "/shell/team.js" => (JS, include_bytes!("../assets/shell/team.js")),
        // The chat's MCP servers (98k3ly): its head's "MCP N" chip and the panel under it.
        "/shell/mcp.js" => (JS, include_bytes!("../assets/shell/mcp.js")),
        "/shell/mcp.css" => (CSS, include_bytes!("../assets/shell/mcp.css")),
        // The projects and their work items beside the rail.
        "/shell/projects.js" => (JS, include_bytes!("../assets/shell/projects.js")),
        "/shell/projects.css" => (CSS, include_bytes!("../assets/shell/projects.css")),
        // Bekleyenler beside the rail (⌘I): the permission questions the chats wait on.
        "/shell/pending.js" => (JS, include_bytes!("../assets/shell/pending.js")),
        "/shell/pending.css" => (CSS, include_bytes!("../assets/shell/pending.css")),
        // The accounts beside the rail, and "Hesap ekle".
        "/shell/accounts.js" => (JS, include_bytes!("../assets/shell/accounts.js")),
        "/shell/accounts.css" => (CSS, include_bytes!("../assets/shell/accounts.css")),
        // The settings beside the rail (⌘,): whom agents may reach.
        "/shell/settings.js" => (JS, include_bytes!("../assets/shell/settings.js")),
        "/shell/settings.css" => (CSS, include_bytes!("../assets/shell/settings.css")),
        // The review beside the rail: its columns.
        "/shell/review.css" => (CSS, include_bytes!("../assets/shell/review.css")),
        // The rail as a 56 px strip of icons under 960 px (design/'s narrow rail).
        "/shell/rail.css" => (CSS, include_bytes!("../assets/shell/rail.css")),
        "/shell/team.css" => (CSS, include_bytes!("../assets/shell/team.css")),
        // A chat's ✕ the hub wants confirmed asks as v2 does ("Durdur ve kapat").
        "/shell/close.js" => (JS, include_bytes!("../assets/shell/close.js")),
        // An image pasted or dropped in the new agent dialog goes with its first message: the
        // chat page's hand-over (fa-chat-pane's), and the dialog's part.
        "/shell/attach-tray.js" => (JS, fa_chat_pane::page::ATTACH_TRAY_JS.as_bytes()),
        "/shell/attach-tray.css" => (CSS, fa_chat_pane::page::ATTACH_TRAY_CSS.as_bytes()),
        "/shell/attach.js" => (JS, include_bytes!("../assets/shell/attach.js")),
        // The first screen while no account is signed in: how to sign in, not "+ Yeni ajan".
        "/shell/firstrun.js" => (JS, include_bytes!("../assets/shell/firstrun.js")),
        "/shell/made.js" => (JS, include_bytes!("../assets/shell/made.js")),
        // The owner's cards (98k3ly): a change to the MCP servers asked from outside the
        // window, answered only here, in a layer of their own over any page.
        "/shell/owner.js" => (JS, include_bytes!("../assets/shell/owner.js")),
        "/shell/owner.css" => (CSS, include_bytes!("../assets/shell/owner.css")),
        // The app's rules over v2's (what is hidden until the app can do it).
        "/shell/app.css" => (CSS, include_bytes!("../assets/shell/app.css")),
        // The focus handover (crate::focus): the page's parts and its list's keys; Escape
        // stays v2's own key (it closes its menus, dialogs and panels).
        "/focus.js" => (JS, crate::focus::PAGE_JS),
        // (Made once: it begins with the page's language, from `crate::lang`.)
        "/shell/focus-start.js" => (JS, {
            static START: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();
            START.get_or_init(|| {
                Box::leak(crate::focus::shell_start_js().into_boxed_str()).as_bytes()
            })
        }),
        // The theme variables a VS Code web view gave v2's pages: the chat page's.
        "/shell/theme.css" => (CSS, include_bytes!("../assets/chat/theme.css")),
        p => match p
            .strip_prefix("/v2/")
            .and_then(|f| V2.iter().find(|(n, _)| *n == f))
        {
            Some((name, body)) => (
                if name.ends_with(".css") {
                    CSS
                } else if name.ends_with(".svg") {
                    "image/svg+xml"
                } else {
                    JS
                },
                *body,
            ),
            None => return assets::shared(path),
        },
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

/// The hub's answer to a rename asked from the shell page's row menu (`assets/shell/rowmenu.js`):
/// `shell.pageMsg {page: "rename", msg: {chat, error}}`, `error` null when it was renamed. The
/// page keeps its rename box open until then and says a refusal in it (the name another chat's,
/// say), where it was typed.
pub fn rename_answer(chat: &str, error: Option<&str>) -> Envelope {
    Envelope::event(
        "shell.pageMsg",
        Some(serde_json::json!({"page": "rename", "msg": {"chat": chat, "error": error}})),
    )
}

/// A call on a chat the hub refused (closing, deleting, a mark, opening again, sending on, handing
/// over; a rename has [`rename_answer`]): `shell.pageMsg {page: "refused", msg: {method, chat,
/// error}}`. The shell page (`assets/shell/rowmenu.js`) says it in an alert line, in its own
/// words for what did not happen and then the hub's; the op's name is not shown.
pub fn call_refused(method: &str, chat: &str, error: &str) -> Envelope {
    Envelope::event(
        "shell.pageMsg",
        Some(
            serde_json::json!({"page": "refused", "msg": {"method": method, "chat": chat, "error": error}}),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every script, stylesheet and logo the page names is served on the shell origin only.
    #[test]
    fn serves_the_shell_and_the_shared_bridge_on_its_origin_only() {
        let p = Platform::Mac;
        let html = std::str::from_utf8(asset(START).unwrap().body).unwrap();
        let named: Vec<&str> = html
            .split(['"'])
            .filter(|s| s.starts_with('/') && s.len() > 1)
            .collect();
        assert!(named.len() >= 12, "{named:?}");
        let logo = format!("{LOGO_BASE}claude.svg");
        for path in named.iter().copied().chain([logo.as_str()]) {
            let url = origin::url(KIND, path, p);
            let a = serve(&url, p).unwrap_or_else(|| panic!("{url} not served"));
            assert!(a.csp_header && !a.body.is_empty(), "{url}");
        }
        assert!(serve(&origin::url(KIND, "/nope.js", p), p).is_none());
        assert!(serve(&origin::url("chat", "/shell/compat.js", p), p).is_none());
        assert!(allow(&start(p), p));
        assert!(!allow("https://example.com/", p));
    }

    #[test]
    fn the_page_speaks_bridge_v1_as_a_shell() {
        let html = std::str::from_utf8(asset(START).unwrap().body).unwrap();
        assert!(
            !html.contains("<script>"),
            "the island CSP allows no inline script"
        );
        // The bridge and the shim come before v2's scripts, which call acquireVsCodeApi at once.
        let at = |s: &str| html.find(s).unwrap_or_else(|| panic!("no {s}"));
        assert!(at("/bridge.js") < at("/shell/compat.js"));
        assert!(at("/shell/compat.js") < at("/v2/shell/states.js"));
        // The focus handover after the bridge, its start after it; Escape stays the page's.
        assert!(at("/bridge.js") < at("/focus.js"));
        assert!(at("/focus.js") < at("/shell/focus-start.js"));
        let start = std::str::from_utf8(asset("/shell/focus-start.js").unwrap().body).unwrap();
        assert!(start.contains("F.start(") && start.contains("escape: false"));
        assert!(!start.contains("data-composer"));
        // A message of this app's own to the page is passed on as an event.
        let compat = std::str::from_utf8(asset("/shell/compat.js").unwrap().body).unwrap();
        assert!(compat.contains("faustian-page"));
        assert!(at("/v2/shell/shell.js") < at("/v2/shell/areas/ajanlar.js"));
        let js = std::str::from_utf8(asset("/shell/compat.js").unwrap().body).unwrap();
        assert!(js.contains("kind: \"shell\"") && js.contains("B.ready()"));
        // What the page's CSP stops is said to the host (the window's `page_log`).
        assert!(js.contains("securitypolicyviolation") && js.contains("\"sys.log\""));
        assert!(js.contains("acquireVsCodeApi"));
        assert!(fa_island_proto::IslandBridge::new(KIND, Platform::Mac, false).is_some());
    }

    /// A skin order from another window is not read (v2's shell-ajanlar: the chat skin "takes
    /// skin orders only from the shell page"). In v3 the chat page is a window of its own, its
    /// `window.parent` itself, and its `chat-compat.js` posts the skin's `{ faustianSkin }` there;
    /// a window it opened, or one that opened it, may post to it too, and the skin reads none of
    /// theirs. The check is the first thing the skin does with such a message.
    #[test]
    fn a_skin_order_from_another_window_is_not_read() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("v2/shell/chat-skin.js");
        let text = std::fs::read_to_string(&path).unwrap();
        let open = "if (m.faustianSkin) {";
        let at = text
            .find(open)
            .unwrap_or_else(|| panic!("chat-skin.js reads no {{ faustianSkin }} message"));
        assert_eq!(text.matches(open).count(), 1, "one place reads skin orders");
        let first = text[at + open.len()..].trim_start();
        assert!(
            first.starts_with("if (e.source !== window.parent) { return; }"),
            "a skin order is read before its sender is looked at: {}",
            &first[..first.len().min(120)]
        );
    }

    /// v2's rules for its page code: none builds HTML from text, and no colour is written by
    /// hand (the theme's tokens only). Every file of the shell's own pages (`assets/shell`),
    /// and the v2 page and chat skin this shell serves, which may read `outerHTML` but set no
    /// HTML.
    #[test]
    fn no_page_code_builds_html_from_text_or_writes_a_colour_by_hand() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut files: Vec<_> = std::fs::read_dir(dir.join("shell"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        files.sort();
        assert!(files.len() > 20, "{files:?}");
        let colour = |text: &str| -> Vec<String> {
            let words: Vec<char> = text.chars().collect();
            let mut out = Vec::new();
            for (i, c) in words.iter().enumerate() {
                let hex = words[i + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .count();
                let next = words.get(i + 1 + hex).copied().unwrap_or(' ');
                if *c == '#' && (3..=8).contains(&hex) && !next.is_alphanumeric() {
                    out.push(words[i..=i + hex].iter().collect());
                }
            }
            for f in ["rgb(", "rgba(", "hsl(", "hsla("] {
                if text.contains(f) {
                    out.push(f.to_string());
                }
            }
            out
        };
        // A comment says things like "#576"; only what the page does counts.
        let code = |text: &str| -> String {
            let mut out = String::new();
            let mut rest = text;
            while let Some(at) = rest.find("/*") {
                out.push_str(&rest[..at]);
                rest = rest[at..]
                    .find("*/")
                    .map_or("", |end| &rest[at + end + 2..]);
            }
            out.push_str(rest);
            out.lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        for f in &files {
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            let text = code(&std::fs::read_to_string(f).unwrap());
            match f.extension().and_then(|e| e.to_str()) {
                Some("js") => {
                    for sink in [
                        "innerHTML",
                        "outerHTML",
                        "insertAdjacentHTML",
                        "document.write",
                    ] {
                        assert!(!text.contains(sink), "{name}: {sink}");
                    }
                    assert_eq!(colour(&text), Vec::<String>::new(), "{name}");
                }
                Some("css") => assert_eq!(colour(&text), Vec::<String>::new(), "{name}"),
                _ => {}
            }
        }
        // Set: the name, then `=` (not `==`).
        let sets = |text: &str, name: &str| {
            text.match_indices(name).any(|(at, _)| {
                let after = text[at + name.len()..].trim_start();
                after.starts_with('=') && !after.starts_with("==")
            })
        };
        for v2 in ["v2/shell/areas/ajanlar.js", "v2/shell/chat-skin.js"] {
            let text = code(&std::fs::read_to_string(dir.join(v2)).unwrap());
            for name in ["innerHTML", "outerHTML"] {
                assert!(!sets(&text, name), "{v2}: {name} set");
            }
            for sink in ["insertAdjacentHTML", "document.write"] {
                assert!(!text.contains(sink), "{v2}: {sink}");
            }
        }
    }
}
