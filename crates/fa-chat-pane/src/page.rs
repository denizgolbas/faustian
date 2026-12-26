//! The chat island's page: v2's chat files with the shim that runs them on bridge v1.
//!
//! v2's files are not in this repository; the app serves them from a checkout of v2's
//! `extension/media` (as `crates/s3-chats` does) under a prefix it picks. This module gives
//! the page skeleton and the shim, [`COMPAT_JS`] (`assets/chat-compat.js`).

/// The shim between v2's `chat.js` and bridge v1; the image tray ([`ATTACH_TRAY_JS`]) comes
/// first in it.
pub const COMPAT_JS: &str = concat!(
    include_str!("../assets/attach-tray.js"),
    include_str!("../assets/chat-compat.js")
);

/// Images added to a message (`assets/attach-tray.js`): their chips and their hand-over to the
/// host over bridge v1 (`attach.*`). The chat page has it in [`COMPAT_JS`]; the shell page's
/// new agent dialog serves it on its own.
pub const ATTACH_TRAY_JS: &str = include_str!("../assets/attach-tray.js");

/// The tray's chips (`assets/attach-tray.css`); in [`PANE_CSS`] too.
pub const ATTACH_TRAY_CSS: &str = include_str!("../assets/attach-tray.css");

/// fa-chat-pane's rules over v2's chat page (`assets/chat-pane.css`): it hides the buttons
/// nothing answers yet (the composer's "+", "/" and work mode; a change's "Kodda aç" and
/// "Geri al"), and a file path no longer looks like a link.
pub const PANE_CSS: &str = concat!(
    include_str!("../assets/chat-pane.css"),
    "\n",
    include_str!("../assets/attach-tray.css")
);

/// v2's chat stylesheets, in the order v2's shell gives them to a chat frame.
pub const CHAT_CSS: [&str; 4] = [
    "shared/tokens.css",
    "steps.css",
    "chat.css",
    "shell/chat-skin.css",
];
/// v2's chat scripts, in that order.
pub const CHAT_JS: [&str; 5] = [
    "md.js",
    "steps.js",
    "chat.js",
    "shell/chat-skin.js",
    "shell/chat-clip.js",
];

/// Where the page's parts are served on the island's origin.
#[derive(Debug, Clone)]
pub struct Urls<'a> {
    /// Prefix of v2's `extension/media` files, e.g. `/v2/`.
    pub v2: &'a str,
    /// [`COMPAT_JS`], e.g. `/chat/compat.js`.
    pub compat: &'a str,
    /// Scripts that run before v2's (after the shim): `window.STR` (v2's strings) and the like.
    pub boot: &'a [&'a str],
    /// Stylesheets before v2's (the theme's variables).
    pub css: &'a [&'a str],
    /// [`PANE_CSS`], after v2's stylesheets, e.g. `/chat/pane.css`.
    pub pane_css: &'a str,
}

fn attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

/// The chat page: v2's markup, every script a file (the island CSP allows no inline script).
pub fn chat_html(urls: &Urls) -> String {
    let css = urls
        .css
        .iter()
        .map(|s| s.to_string())
        .chain(CHAT_CSS.iter().map(|f| format!("{}{f}", urls.v2)))
        .chain([urls.pane_css.to_string()]);
    let js = ["/bridge.js", urls.compat]
        .into_iter()
        .chain(urls.boot.iter().copied())
        .map(str::to_string)
        .chain(CHAT_JS.iter().map(|f| format!("{}{f}", urls.v2)));
    let links: String = css
        .map(|h| format!("  <link rel=\"stylesheet\" href=\"{}\">\n", attr(&h)))
        .collect();
    let scripts: String = js
        .map(|s| format!("  <script src=\"{}\"></script>\n", attr(&s)))
        .collect();
    format!(
        "<!DOCTYPE html>\n<html data-kind=\"chat\">\n<head>\n  <meta charset=\"utf-8\">\n  \
         <title>Chat</title>\n{links}</head>\n<body>\n  <div id=\"log\"></div>\n  \
         <div id=\"dock\">\n    <div id=\"queue\"></div>\n    <div id=\"composer\">\n      \
         <textarea id=\"input\" rows=\"1\"></textarea>\n      <div id=\"bar\"></div>\n    </div>\n  </div>\n  \
         <div id=\"menu\" hidden></div>\n{scripts}</body>\n</html>\n"
    )
}
