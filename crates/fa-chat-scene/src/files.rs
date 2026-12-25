//! What the chat island's origin serves in the scene: the page skeleton and the shim
//! (`fa-chat-pane`), `/bridge.js` (s1-bridge), v2's `extension/media` files read from a checkout
//! (never copied into this repository), the theme variables and v2's strings.

use std::{borrow::Cow, collections::HashMap, fs, path::Path};

use fa_chat_pane::page::{COMPAT_JS, PANE_CSS, Urls, chat_html};
use serde_json::Value;

/// S3's VS Code theme variables, which v2's stylesheets read.
const THEME_CSS: &str = include_str!("../../s3-chats/assets/theme.css");

pub const URLS: Urls<'static> = Urls {
    v2: "/v2/",
    compat: "/chat/compat.js",
    boot: &["/chat/boot.js"],
    css: &["/chat/theme.css"],
    pane_css: "/chat/pane.css",
};

/// The island CSP as the app sends it (s1-bridge's): no inline script, no style attributes.
/// v2's page writes a few `style="…"`; fa-chat-pane's shim applies them through the CSSOM.
pub fn csp() -> &'static str {
    s1_bridge::origin::CSP
}

pub fn content_type(path: &str) -> Option<&'static str> {
    Some(match path.rsplit('.').next()? {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        _ => return None,
    })
}

/// `window.STR` (v2's strings) and `window.AGENT`, as a file: the CSP allows no inline script.
pub fn boot_js(strings: &Value) -> String {
    let text = |v: &Value| v.to_string().replace('<', "\\u003c");
    format!(
        "\"use strict\";\nwindow.STR = {};\nwindow.AGENT = {};\n",
        text(strings),
        text(&serde_json::json!({ "name": "Scene", "color": "#d97757" }))
    )
}

pub struct Files {
    v2: HashMap<String, Vec<u8>>,
    boot: String,
    index: String,
}

impl Files {
    pub fn new(v2: HashMap<String, Vec<u8>>, strings: &Value) -> Self {
        Self {
            v2,
            boot: boot_js(strings),
            index: chat_html(&URLS),
        }
    }

    /// Reads `media` (v2's `extension/media`) and `strings` (`s3-chats/ci/prepare.sh`'s JSON).
    pub fn load(media: &Path, strings: &Path) -> Result<Self, String> {
        let mut v2 = HashMap::new();
        read_tree(media, "", &mut v2)?;
        let text =
            fs::read_to_string(strings).map_err(|e| format!("{}: {e}", strings.display()))?;
        let strings: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(Self::new(v2, &strings))
    }

    pub fn v2_files(&self) -> usize {
        self.v2.len()
    }

    /// The content type and body for `path` on the chat island's origin.
    pub fn get(&self, path: &str) -> Option<(&'static str, Cow<'_, [u8]>)> {
        let text = |s: &'static str| Some(("", Cow::Borrowed(s.as_bytes())));
        let (ct, body) = match path {
            "/" | "/index.html" => ("", Cow::Borrowed(self.index.as_bytes())),
            "/chat/compat.js" => text(COMPAT_JS)?,
            "/chat/theme.css" => text(THEME_CSS)?,
            "/chat/pane.css" => text(PANE_CSS)?,
            "/chat/boot.js" => ("", Cow::Borrowed(self.boot.as_bytes())),
            "/bridge.js" => {
                let a = s1_bridge::assets::shared(path)?;
                (a.content_type, Cow::Borrowed(a.body))
            }
            p => {
                let rel = p.strip_prefix("/v2/")?;
                ("", Cow::Borrowed(self.v2.get(rel)?.as_slice()))
            }
        };
        let ct = if ct.is_empty() {
            content_type(if path == "/" { "/index.html" } else { path })?
        } else {
            ct
        };
        Some((ct, body))
    }
}

fn read_tree(dir: &Path, prefix: &str, out: &mut HashMap<String, Vec<u8>>) -> Result<(), String> {
    for entry in fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
    {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let rel = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            if !matches!(rel.as_str(), "pdfjs" | "hljs" | "remote") {
                read_tree(&path, &rel, out)?;
            }
        } else if content_type(&rel).is_some() {
            out.insert(rel, fs::read(&path).map_err(|e| e.to_string())?);
        }
    }
    Ok(())
}
