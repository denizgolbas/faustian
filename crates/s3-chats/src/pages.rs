//! v2's pages as islands (UI-S3.1).
//!
//! The v2 files are not copied into this repository: they are read at start from a checkout
//! of v2's `extension/media` (`--pages`), kept in memory and served by the scheme handler
//! under `/v2/…` on the island's origin. What a VS Code web view gave them and an island
//! does not is added here: the page skeleton (v2 builds it in `extension.js` `html` and in
//! `media/shell/areas/ajanlar.js` `openFrame`, with inline scripts and a nonce; here every
//! script is a file), `acquireVsCodeApi` (`/s3/compat-vscode.js`), the theme variables
//! (`/s3/theme.css`) and the strings (`/s3/boot.js`, from v2's own table, `--strings`).
//!
//! Every response goes out through `s1_bridge::assets::response`, so it carries the island
//! CSP header. The one exception is the origin experiment's "open" page.

use std::{borrow::Cow, collections::HashMap, fs, path::Path};

use http::{Response, StatusCode, header};
use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
};
use serde_json::{Value, json};

use crate::{
    args::OriginMode,
    mutate::{self, Fault},
    synth,
};

/// The chat page's files, as v2's shell gives them to a chat frame (`ajanlar.js` `frameOf`).
pub const CHAT_CSS: [&str; 4] = [
    "shared/tokens.css",
    "steps.css",
    "chat.css",
    "shell/chat-skin.css",
];
pub const CHAT_JS: [&str; 5] = [
    "md.js",
    "steps.js",
    "chat.js",
    "shell/chat-skin.js",
    "shell/chat-clip.js",
];
/// The shell page's files, in the order of `shell/window.js` `html` (areas, panels and pages
/// as `extension.js` registers them; Kod is another page and is not part of the island).
pub const SHELL_CSS: [&str; 3] = ["shared/tokens.css", "shell/shell.css", "shell/states.css"];
pub const SHELL_JS: [&str; 3] = ["shell/states.js", "shell/shell.js", "shell/clip.js"];
pub const SHELL_AREAS: [&str; 3] = ["isler", "ajanlar", "projeler"];
pub const SHELL_PANELS: [&str; 6] = [
    "command",
    "bell",
    "accounts",
    "computers",
    "pair",
    "settings",
];
pub const SHELL_PAGES: [&str; 2] = ["notlar", "ilk-acilis"];
/// The island kinds this spike serves.
pub const KINDS: [&str; 2] = ["chat", "shell"];
/// Host → page message types of each page (`<html data-inbound>`).
const CHAT_INBOUND: &str = "update earlier insert draft";
const SHELL_INBOUND: &str = "state panelMsg areaMsg";

/// The origin experiment's control: a name under IANA's example domain that nobody answers.
/// Looking it up shows that the DNS capture sees this engine's lookups.
pub const CONTROL_HOST: &str = "s3-origin-control.example.com";
/// The origin experiment's fault on purpose: a name that begins like an island's host name,
/// under the same example domain. The DNS check must report it (`--origin-mode planted`).
pub const PLANTED_HOST: &str = "faustian-island.s3-planted.example.com";

/// How the scheme handler serves the files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Serving {
    /// Every file with the plan's CSP.
    Plan,
    /// Every file with [`style_attr_csp`].
    StyleAttr,
    /// The origin scenario: the plan's CSP, and the probe pages that may try the network
    /// ([`OPEN_PAGES`]), which no other scenario serves.
    Experiment,
}

/// The probe pages served without the island CSP, and only in the origin scenario.
pub const OPEN_PAGES: [&str; 2] = ["/origin-probe-open.html", "/origin-probe-planted.html"];

/// Whether `found` (a page's `document.cookie`) holds a cookie set by the origin probe page
/// of `kind`: the probe names its cookies `s3probe_…` and gives them its kind as the value.
pub fn has_probe_cookie_of(found: &str, kind: &str) -> bool {
    found.split(';').any(|cookie| {
        cookie
            .trim()
            .split_once('=')
            .is_some_and(|(name, value)| name.starts_with("s3probe_") && value == kind)
    })
}

/// The plan's CSP with style attributes allowed (`style="…"` in markup and through
/// `setAttribute`), and nothing else: `<style>` elements and inline scripts stay blocked.
pub fn style_attr_csp() -> String {
    s1_bridge::origin::CSP.replace(
        "style-src 'self';",
        "style-src 'self'; style-src-attr 'unsafe-inline';",
    )
}

const OPEN_CSP: &str = "default-src 'none'; script-src 'self'; connect-src 'self' https: wss:";

const HTML: &str = "text/html; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";

fn content_type(path: &str) -> Option<&'static str> {
    Some(match path.rsplit('.').next()? {
        "html" => HTML,
        "js" => JS,
        "css" => CSS,
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "txt" => "text/plain; charset=utf-8",
        _ => return None,
    })
}

type Files = HashMap<String, (&'static str, &'static [u8])>;

pub struct Pages {
    /// `<kind><path>` → content type and bytes.
    files: Files,
    v2_files: usize,
    v2_bytes: usize,
    strings: usize,
    meta: Value,
    all_kinds: Vec<Value>,
    shell_states: Vec<Value>,
}

/// Adds `by` to every whole number within 40 days of the fixture's clock.
fn shift_times(value: &mut Value, by: i64) {
    const SPAN: i64 = 40 * 86_400_000;
    match value {
        Value::Number(n) => {
            if let Some(t) = n.as_i64()
                && (t - synth::T0_MS as i64).abs() < SPAN
            {
                *value = (t + by).into();
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| shift_times(v, by)),
        Value::Object(map) => map.values_mut().for_each(|v| shift_times(v, by)),
        _ => {}
    }
}

fn leak(bytes: Vec<u8>) -> &'static [u8] {
    Box::leak(bytes.into_boxed_slice())
}

fn links(hrefs: impl Iterator<Item = String>) -> String {
    hrefs
        .map(|h| format!("  <link rel=\"stylesheet\" href=\"{h}\">\n"))
        .collect()
}

fn scripts(srcs: impl Iterator<Item = String>) -> String {
    srcs.map(|s| format!("  <script src=\"{s}\"></script>\n"))
        .collect()
}

/// The chat island's page: v2's chat markup, every script a file on the island's origin.
pub fn chat_html(fault: bool) -> String {
    let css = std::iter::once("/s3/theme.css".to_string())
        .chain(CHAT_CSS.iter().map(|f| format!("/v2/{f}")));
    let before = [
        "/bridge.js",
        "/s3/probe.js",
        "/s3/compat-vscode.js",
        "/s3/boot.js",
    ];
    let js = before
        .iter()
        .map(|s| s.to_string())
        .chain(CHAT_JS.iter().map(|f| format!("/v2/{f}")))
        .chain(fault.then(|| "/s3/fault.js".to_string()))
        .chain(std::iter::once("/s3/loaded.js".to_string()));
    format!(
        "<!DOCTYPE html>\n<html lang=\"tr\" data-kind=\"chat\" data-inbound=\"{CHAT_INBOUND}\">\n<head>\n  \
         <meta charset=\"utf-8\">\n  <title>Sohbet</title>\n{}</head>\n<body>\n  <div id=\"log\"></div>\n  \
         <div id=\"dock\">\n    <div id=\"queue\"></div>\n    <div id=\"composer\">\n      \
         <textarea id=\"input\" rows=\"1\"></textarea>\n      <div id=\"bar\"></div>\n    </div>\n  </div>\n  \
         <div id=\"menu\" hidden></div>\n{}</body>\n</html>\n",
        links(css),
        scripts(js)
    )
}

/// The shell island's page, from the files `has` says exist.
pub fn shell_html(has: impl Fn(&str) -> bool) -> String {
    let parts = |ext: &str| -> Vec<String> {
        let group = |dir: &str, names: &[&str]| -> Vec<String> {
            names
                .iter()
                .map(|n| format!("shell/{dir}/{n}.{ext}"))
                .filter(|f| has(f))
                .collect()
        };
        [
            group("areas", &SHELL_AREAS),
            group("panels", &SHELL_PANELS),
            group("pages", &SHELL_PAGES),
        ]
        .concat()
    };
    let css = std::iter::once("/s3/theme.css".to_string()).chain(
        SHELL_CSS
            .iter()
            .map(|f| f.to_string())
            .chain(parts("css"))
            .map(|f| format!("/v2/{f}")),
    );
    let js = [
        "/bridge.js",
        "/s3/probe.js",
        "/s3/compat-vscode.js",
        "/s3/boot.js",
    ]
    .iter()
    .map(|s| s.to_string())
    .chain(
        SHELL_JS
            .iter()
            .map(|f| f.to_string())
            .chain(parts("js"))
            .map(|f| format!("/v2/{f}")),
    )
    .chain(std::iter::once("/s3/loaded.js".to_string()));
    format!(
        "<!DOCTYPE html>\n<html lang=\"tr\" data-kind=\"shell\" data-inbound=\"{SHELL_INBOUND}\">\n<head>\n  \
         <meta charset=\"utf-8\">\n  <title>Kabuk</title>\n{}</head>\n<body>\n  \
         <main id=\"root\" aria-live=\"polite\"></main>\n{}</body>\n</html>\n",
        links(css),
        scripts(js)
    )
}

fn origin_probe_html(kind: &str, mode: OriginMode) -> String {
    let planted = if mode == OriginMode::Planted {
        format!(" data-planted=\"{PLANTED_HOST}\"")
    } else {
        String::new()
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\" data-kind=\"{kind}\" data-mode=\"{}\" data-control=\"{CONTROL_HOST}\"{planted}>\n\
         <head><meta charset=\"utf-8\"><title>origin probe</title></head>\n<body>\n  \
         <script src=\"/bridge.js\"></script>\n  <script src=\"/s3/origin-probe.js\"></script>\n</body>\n</html>\n",
        mode.name()
    )
}

/// `window.STR` and `window.AGENT`, which v2 writes into an inline script.
pub fn boot_js(strings: &Value) -> String {
    let text = |v: &Value| v.to_string().replace('<', "\\u003c");
    let agent = json!({ "name": "Ajan Deneme", "color": "#a78bfa" });
    format!(
        "\"use strict\";\nwindow.STR = {};\nwindow.AGENT = {};\n",
        text(strings),
        text(&agent)
    )
}

/// Walks `dir` and takes every file with a known type, as `<prefix>/<relative path>`.
fn read_tree(dir: &Path, prefix: &str, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries.flatten() {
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
            // pdf.js, highlight.js and the phone pages are not part of these two islands.
            if !matches!(rel.as_str(), "pdfjs" | "hljs" | "remote") {
                read_tree(&path, &rel, out)?;
            }
        } else if content_type(&rel).is_some() {
            out.push((
                rel,
                fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?,
            ));
        }
    }
    Ok(())
}

impl Pages {
    /// Reads v2's `extension/media` from `media` and v2's strings from `strings` (the JSON
    /// that `ci/prepare.sh` writes from v2's `i18n.js`).
    pub fn load(media: &Path, strings: Option<&Path>) -> Result<Self, String> {
        let mut tree = Vec::new();
        read_tree(media, "", &mut tree)?;
        let strings = match strings {
            Some(path) => {
                let text = fs::read_to_string(path)
                    .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?
            }
            None => json!({ "lang": "tr" }),
        };
        Self::build(tree, &strings)
    }

    /// From files already in memory: `(path under media/, bytes)`.
    pub fn build(tree: Vec<(String, Vec<u8>)>, strings: &Value) -> Result<Self, String> {
        let has = |f: &str| tree.iter().any(|(p, _)| p == f);
        for needed in CHAT_CSS
            .iter()
            .chain(&CHAT_JS)
            .chain(&SHELL_CSS)
            .chain(&SHELL_JS)
        {
            if !has(needed) {
                return Err(format!("not a v2 media directory: {needed} is missing"));
            }
        }
        let shell = shell_html(has);
        let v2_files = tree.len();
        let v2_bytes = tree.iter().map(|(_, b)| b.len()).sum();
        let mut files: Files = HashMap::new();
        let boot = boot_js(strings);
        for kind in ["chat", "shell"] {
            for (path, bytes) in &tree {
                let ctype = content_type(path).expect("read_tree keeps known types only");
                files.insert(format!("{kind}/v2/{path}"), (ctype, leak(bytes.clone())));
            }
            let own: [(&str, &[u8]); 7] = [
                (
                    "/s3/compat-vscode.js",
                    include_bytes!("../assets/compat-vscode.js"),
                ),
                ("/s3/probe.js", include_bytes!("../assets/probe.js")),
                ("/s3/loaded.js", include_bytes!("../assets/loaded.js")),
                ("/s3/fault.js", include_bytes!("../assets/fault.js")),
                ("/s3/theme.css", include_bytes!("../assets/theme.css")),
                (
                    "/s3/origin-probe.js",
                    include_bytes!("../assets/origin-probe.js"),
                ),
                (
                    "/s3/origin-probe.txt",
                    include_bytes!("../assets/origin-probe.txt"),
                ),
            ];
            for (path, bytes) in own {
                let ctype = content_type(path).expect("own assets have known types");
                files.insert(format!("{kind}{path}"), (ctype, bytes));
            }
            files.insert(
                format!("{kind}/s3/boot.js"),
                (JS, leak(boot.clone().into_bytes())),
            );
        }
        files.insert(
            "chat/index.html".into(),
            (
                HTML,
                leak(chat_html(mutate::on(Fault::PageError)).into_bytes()),
            ),
        );
        files.insert("shell/index.html".into(), (HTML, leak(shell.into_bytes())));
        for kind in KINDS {
            for mode in OriginMode::ALL {
                files.insert(
                    format!("{kind}{}", mode.page()),
                    (HTML, leak(origin_probe_html(kind, mode).into_bytes())),
                );
            }
        }

        let fixture =
            |text: &str| -> Value { serde_json::from_str(text).expect("fixture is JSON") };
        let mut shell_states = vec![fixture(include_str!("../assets/fixtures/shell-state.json"))];
        if let Value::Array(more) = fixture(include_str!("../assets/fixtures/shell-states.json")) {
            shell_states.extend(more);
        }
        let Value::Array(all_kinds) = fixture(include_str!("../assets/fixtures/chat-items.json"))
        else {
            return Err("chat-items.json is not a list".into());
        };
        Ok(Self {
            files,
            v2_files,
            v2_bytes,
            strings: strings.as_object().map_or(0, serde_json::Map::len),
            meta: fixture(include_str!("../assets/fixtures/chat-meta.json")),
            all_kinds,
            shell_states,
        })
    }

    pub fn summary(&self) -> Value {
        json!({ "files": self.v2_files, "bytes": self.v2_bytes, "strings": self.strings })
    }

    /// The file behind `path` on `kind`'s origin. `/bridge.js` is s1-bridge's own.
    pub fn asset(&self, kind: &str, path: &str) -> Option<Asset> {
        if let Some(shared) = assets::shared(path) {
            return matches!(kind, "chat" | "shell").then_some(shared);
        }
        let path = if path == "/" { "/index.html" } else { path };
        let (content_type, body) = *self.files.get(&format!("{kind}{path}"))?;
        Some(Asset {
            content_type,
            body,
            csp_header: true,
        })
    }

    /// The scheme handler's answer for `url`, which is spelled as the bridge spells requests
    /// on `platform` (`s1_bridge::origin`).
    pub fn respond(
        &self,
        url: &str,
        platform: Platform,
        serving: Serving,
    ) -> Response<Cow<'static, [u8]>> {
        let found = KINDS.iter().find_map(|kind| {
            origin::request_path_on(url, kind, platform).map(|path| (*kind, path))
        });
        let Some((kind, path)) = found else {
            return assets::response(None);
        };
        let open = OPEN_PAGES.contains(&path);
        if open && serving != Serving::Experiment {
            return assets::response(None);
        }
        let csp = if open {
            // On purpose without the island CSP: these pages must be allowed to try the
            // network.
            Some(OPEN_CSP.to_string())
        } else {
            (serving == Serving::StyleAttr).then(style_attr_csp)
        };
        match (self.asset(kind, path), csp) {
            (Some(asset), Some(csp)) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CACHE_CONTROL, "no-store")
                .header(header::CONTENT_TYPE, asset.content_type)
                .header(header::CONTENT_SECURITY_POLICY, csp)
                .body(Cow::Borrowed(asset.body))
                .expect("static headers are valid"),
            // Every other response is the one s1-bridge sends, island CSP included.
            (asset, _) => assets::response(asset),
        }
    }

    /// The `meta` of synthetic chat `i`: the fixture with its own name, colour and ids.
    pub fn chat_meta(&self, i: usize) -> Value {
        const COLORS: [&str; 6] = [
            "#d97757", "#a78bfa", "#2dd4bf", "#6ea8fe", "#f472b6", "#a3e635",
        ];
        let mut meta = self.meta.clone();
        meta["nickname"] = format!("Ajan {}", i + 1).into();
        meta["sessionId"] = format!("sess-{}", 101 + i).into();
        meta["account"]["color"] = COLORS[i % COLORS.len()].into();
        meta["state"] = "idle".into();
        meta
    }

    /// One item of every kind v2's chat page can paint, with ids of their own.
    pub fn all_kinds(&self) -> Vec<Value> {
        self.all_kinds
            .iter()
            .enumerate()
            .map(|(n, item)| {
                let mut item = item.clone();
                item["id"] = format!("kind-{n}").into();
                item
            })
            .collect()
    }

    /// The shell's `state` messages: Pano first, then every area, page and panel the shell
    /// page draws itself. `logoBase` points at v2's tool logos on the shell island's origin.
    /// The fixture's times are around [`synth::T0_MS`]; v2's Pano compares them with the
    /// clock ("finished" is under 30 minutes ago), so they are moved to `now_ms`.
    pub fn shell_states(&self, shell_origin: &str, now_ms: u64) -> Vec<Value> {
        self.shell_states
            .iter()
            .map(|s| {
                let mut s = s.clone();
                shift_times(&mut s, now_ms as i64 - synth::T0_MS as i64);
                s["logoBase"] = format!("{shell_origin}/v2/tools/").into();
                s
            })
            .collect()
    }
}

/// The pages of this crate's unit tests: every v2 file the pages list, with a dummy body.
#[cfg(test)]
pub(crate) fn test_pages() -> Pages {
    tests::pages()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<String> = CHAT_CSS
            .iter()
            .chain(&CHAT_JS)
            .chain(&SHELL_CSS)
            .chain(&SHELL_JS)
            .map(|s| s.to_string())
            .collect();
        files.extend(
            [
                "shell/areas/isler.js",
                "shell/areas/isler.css",
                "shell/panels/bell.js",
                "shell/pages/notlar.js",
                "tools/claude.svg",
            ]
            .map(String::from),
        );
        files.sort();
        files.dedup();
        files
            .into_iter()
            .map(|f| (f.clone(), format!("/* {f} */").into_bytes()))
            .collect()
    }

    /// The answer with the plan's CSP.
    fn get(p: &Pages, url: &str, platform: Platform) -> Response<Cow<'static, [u8]>> {
        p.respond(url, platform, Serving::Plan)
    }

    pub(super) fn pages() -> Pages {
        Pages::build(
            tree(),
            &json!({ "lang": "tr", "copy": "Kopyala </script>" }),
        )
        .unwrap()
    }

    #[test]
    fn the_chat_page_is_v2s_markup_with_no_inline_script_or_style() {
        let html = chat_html(false);
        for id in ["log", "dock", "queue", "composer", "input", "bar", "menu"] {
            assert!(html.contains(&format!("id=\"{id}\"")), "{id}");
        }
        // Order: the bridge, the probe, the shim, the strings, v2's files, the end mark.
        let order = [
            "/bridge.js",
            "/s3/probe.js",
            "/s3/compat-vscode.js",
            "/s3/boot.js",
            "/v2/md.js",
            "/v2/steps.js",
            "/v2/chat.js",
            "/v2/shell/chat-skin.js",
            "/v2/shell/chat-clip.js",
            "/s3/loaded.js",
        ];
        let at: Vec<usize> = order
            .iter()
            .map(|s| {
                html.find(&format!("src=\"{s}\""))
                    .unwrap_or_else(|| panic!("{s}"))
            })
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]));
        assert!(!html.contains("style=") && !html.contains("<style") && !html.contains("nonce"));
        assert!(!html.contains("<script>") && !html.contains("fault.js"));
        assert!(chat_html(true).contains("/s3/fault.js"));
    }

    #[test]
    fn the_shell_page_lists_only_files_that_exist() {
        let p = pages();
        let html = std::str::from_utf8(p.asset("shell", "/index.html").unwrap().body).unwrap();
        assert!(html.contains("<main id=\"root\" aria-live=\"polite\"></main>"));
        assert!(
            html.contains("/v2/shell/areas/isler.js") && html.contains("/v2/shell/areas/isler.css")
        );
        assert!(
            html.contains("/v2/shell/panels/bell.js") && html.contains("/v2/shell/pages/notlar.js")
        );
        assert!(!html.contains("ajanlar") && !html.contains("panels/bell.css"));
        assert!(
            html.find("/v2/shell/shell.js").unwrap()
                < html.find("/v2/shell/areas/isler.js").unwrap()
        );
        assert!(html.contains("data-inbound=\"state panelMsg areaMsg\""));
    }

    #[test]
    fn files_are_served_per_kind_with_the_island_csp() {
        let p = pages();
        let w = Platform::Win;
        let ok = get(&p, "faustian-island://chat.localhost/v2/chat.js?x", w);
        assert_eq!(ok.status(), StatusCode::OK);
        assert_eq!(ok.headers()[header::CONTENT_TYPE], JS);
        assert_eq!(ok.headers()[header::CONTENT_SECURITY_POLICY], origin::CSP);
        assert_eq!(ok.body().as_ref(), b"/* chat.js */");
        let index = get(&p, "faustian-island://shell.localhost/", w);
        assert_eq!(index.headers()[header::CONTENT_TYPE], HTML);
        assert_eq!(
            get(&p, "faustian-island://chat.localhost/bridge.js", w).status(),
            StatusCode::OK
        );
        let logo = get(
            &p,
            "faustian-island://shell.localhost/v2/tools/claude.svg",
            w,
        );
        assert_eq!(logo.headers()[header::CONTENT_TYPE], "image/svg+xml");
        for missing in [
            // The kind as a bare top-level domain, another suffix, another kind.
            "faustian-island://chat/v2/chat.js",
            "faustian-island://chat.invalid/v2/chat.js",
            "faustian-island://chat.localhost.localhost/v2/chat.js",
            "faustian-island://web.localhost/index.html",
            "faustian-island://chat.localhost/v2/../chat.js",
            "faustian-island://chat.localhost/v2/nope.js",
        ] {
            assert_eq!(
                get(&p, missing, w).status(),
                StatusCode::NOT_FOUND,
                "{missing}"
            );
        }
        // Linux and macOS have no host name: the kind alone, and never the Windows spelling.
        for unix in [Platform::Linux, Platform::Mac] {
            assert_eq!(
                get(&p, "faustian-island://chat/index.html", unix).status(),
                StatusCode::OK
            );
            assert_eq!(
                get(&p, "faustian-island://chat.localhost/index.html", unix).status(),
                StatusCode::NOT_FOUND
            );
        }
        // What the bridge gives wry as the start URL is what this serves, on every platform.
        for platform in [Platform::Win, Platform::Linux, Platform::Mac] {
            for kind in KINDS {
                let start = origin::start_url_on(kind, "/index.html", platform);
                assert_eq!(
                    get(&p, &start, platform).status(),
                    StatusCode::OK,
                    "{start}"
                );
            }
        }
    }

    /// The two pages that may try the network (open and planted) are the only ones without
    /// the island CSP, and they are served in the origin scenario only.
    #[test]
    fn only_the_open_probe_page_has_another_csp() {
        let p = pages();
        let l = Platform::Linux;
        for kind in KINDS {
            let url = |mode: OriginMode| format!("faustian-island://{kind}{}", mode.page());
            for serving in [Serving::Plan, Serving::StyleAttr, Serving::Experiment] {
                let strict = p.respond(&url(OriginMode::Strict), l, serving);
                assert_eq!(strict.status(), StatusCode::OK);
                let csp = strict.headers()[header::CONTENT_SECURITY_POLICY]
                    .to_str()
                    .unwrap();
                assert!(csp.contains("connect-src 'none'"), "{csp}");
                let html = std::str::from_utf8(strict.body()).unwrap();
                assert!(html.contains(&format!("data-kind=\"{kind}\" data-mode=\"strict\"")));
                assert!(!html.contains("data-planted"));
            }
            for mode in [OriginMode::Open, OriginMode::Planted] {
                assert!(OPEN_PAGES.contains(&mode.page()));
                let open = p.respond(&url(mode), l, Serving::Experiment);
                assert_eq!(open.headers()[header::CONTENT_SECURITY_POLICY], OPEN_CSP);
                let html = std::str::from_utf8(open.body()).unwrap();
                assert!(html.contains(CONTROL_HOST));
                assert_eq!(html.contains(PLANTED_HOST), mode == OriginMode::Planted);
                for serving in [Serving::Plan, Serving::StyleAttr] {
                    assert_eq!(
                        p.respond(&url(mode), l, serving).status(),
                        StatusCode::NOT_FOUND
                    );
                }
            }
        }
        // The planted name is one the DNS check's rule matches: its first label is the scheme.
        assert!(PLANTED_HOST.starts_with(&format!("{}.", origin::SCHEME)));
        assert!(PLANTED_HOST.ends_with(".example.com") && CONTROL_HOST.ends_with(".example.com"));
    }

    /// The condition of the `.localhost` decision (plan/13): a request the host cannot
    /// answer (a WebSocket) would go to 127.0.0.1, so no island page may connect anywhere.
    /// The only exceptions are the origin experiment's two pages.
    #[test]
    fn every_island_file_forbids_connections() {
        let p = pages();
        let mut seen = 0;
        for key in p.files.keys() {
            let (kind, path) = key.split_once('/').unwrap();
            let path = format!("/{path}");
            for serving in [Serving::Plan, Serving::StyleAttr, Serving::Experiment] {
                let url = format!("faustian-island://{kind}{path}");
                let got = p.respond(&url, Platform::Linux, serving);
                if OPEN_PAGES.contains(&path.as_str()) {
                    assert_eq!(
                        serving == Serving::Experiment,
                        got.status() == StatusCode::OK
                    );
                    continue;
                }
                assert_eq!(got.status(), StatusCode::OK, "{url}");
                let csp = got.headers()[header::CONTENT_SECURITY_POLICY]
                    .to_str()
                    .unwrap();
                assert!(csp.contains("connect-src 'none'"), "{url}: {csp}");
                assert!(csp.starts_with("default-src 'none'"), "{url}: {csp}");
                seen += 1;
            }
        }
        assert!(seen > 45, "{seen}");
    }

    /// The other condition: the host gives an island no cookie.
    #[test]
    fn no_response_sets_a_cookie() {
        let p = pages();
        for key in p.files.keys() {
            let (kind, path) = key.split_once('/').unwrap();
            let url = format!("faustian-island://{kind}/{path}");
            for serving in [Serving::Plan, Serving::StyleAttr, Serving::Experiment] {
                let got = p.respond(&url, Platform::Linux, serving);
                assert!(!got.headers().contains_key(header::SET_COOKIE), "{url}");
            }
        }
        let missing = get(&p, "faustian-island://chat/nope.js", Platform::Linux);
        assert!(!missing.headers().contains_key(header::SET_COOKIE));
    }

    #[test]
    fn probe_cookies_are_told_apart_by_kind() {
        let found = "s3probe_host=chat; s3probe_dom_chat_localhost=chat; other=shell";
        assert!(has_probe_cookie_of(found, "chat"));
        // Another page's cookie with the same value is not the probe's.
        assert!(!has_probe_cookie_of(found, "shell"));
        assert!(has_probe_cookie_of(
            "a=b;s3probe_dom_localhost=shell",
            "shell"
        ));
        assert!(!has_probe_cookie_of("", "chat"));
        assert!(!has_probe_cookie_of("s3probe_host=chatty", "chat"));
    }

    #[test]
    fn the_style_attribute_mode_changes_one_directive() {
        let csp = style_attr_csp();
        assert!(csp.contains("style-src 'self'; style-src-attr 'unsafe-inline'; img-src"));
        assert_eq!(
            csp.replace(" style-src-attr 'unsafe-inline';", ""),
            s1_bridge::origin::CSP
        );
        let p = pages();
        let url = "faustian-island://chat/v2/chat.js";
        let relaxed = p.respond(url, Platform::Linux, Serving::StyleAttr);
        assert_eq!(
            relaxed.headers()[header::CONTENT_SECURITY_POLICY],
            csp.as_str()
        );
        assert_eq!(relaxed.body(), get(&p, url, Platform::Linux).body());
        // A missing file is s1-bridge's 404 in both modes.
        let missing = p.respond(
            "faustian-island://chat/nope.js",
            Platform::Linux,
            Serving::StyleAttr,
        );
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn strings_and_fixtures() {
        let boot = boot_js(&json!({ "copy": "</script><b>" }));
        assert!(boot.contains("window.STR = {\"copy\":\"\\u003c/script>\\u003cb>\"};"));
        assert!(boot.contains("window.AGENT = "));
        let p = pages();
        assert_eq!(p.summary()["strings"], 2);
        assert_eq!(p.chat_meta(0)["nickname"], "Ajan 1");
        assert_ne!(
            p.chat_meta(0)["account"]["color"],
            p.chat_meta(1)["account"]["color"]
        );
        assert!(p.chat_meta(2)["options"].is_array());
        let kinds = p.all_kinds();
        assert!(kinds.len() >= 30);
        assert_eq!(kinds[3]["id"], "kind-3");
        let later = synth::T0_MS + 86_400_000;
        let states = p.shell_states("faustian-island://shell", later);
        assert!(states.len() > 10);
        // Times follow the clock given; small numbers (counts, percentages) do not.
        let mut moved = json!({ "last": synth::T0_MS - 60_000, "used": 40, "nested": [{ "at": synth::T0_MS }] });
        shift_times(&mut moved, 1000);
        assert_eq!(
            moved,
            json!({ "last": synth::T0_MS - 59_000, "used": 40, "nested": [{ "at": synth::T0_MS + 1000 }] })
        );
        assert_eq!(states[0]["area"], "pano");
        assert_eq!(states[5]["logoBase"], "faustian-island://shell/v2/tools/");
        assert!(Pages::build(vec![], &json!({})).is_err());
    }

    #[test]
    fn fixtures_hold_nothing_personal() {
        for text in [
            include_str!("../assets/fixtures/shell-state.json"),
            include_str!("../assets/fixtures/shell-states.json"),
            include_str!("../assets/fixtures/chat-items.json"),
            include_str!("../assets/fixtures/chat-meta.json"),
        ] {
            for bad in [
                "/Users/",
                "/home/",
                "@gmail",
                "@icloud",
                "@outlook",
                "C:\\Users",
            ] {
                assert!(!text.contains(bad), "{bad}");
            }
        }
    }
}
