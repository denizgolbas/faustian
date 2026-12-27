//! The terminal drawer's island (fpbz85): one of the hub's terminals (`term.*`, HUB-33), drawn by
//! xterm.js in a web island (`assets/term`, its files as published; plan/13: the owner's
//! decision of 27 Dec 2026 instead of drawing it natively with alacritty).
//!
//! - The page: `index.html`, `term.js` (xterm.js tied to the bridge), `term.css`, the words in
//!   the user's language (`/term/boot.js`) and the focus handover (`focus.js`; Escape is the
//!   terminal's own key, so it never leaves the island).
//! - Its CSP is the island CSP with one change: `style-src` also allows inline styles, which
//!   xterm.js draws with (it makes `<style>` elements). Scripts are still the island's own files
//!   only, and the page connects nowhere ([`CSP`]).
//! - [`run`] ties the page to the hub: the first terminal of the user's still running (one is
//!   opened when there is none), `term.subscribe` for what it prints, `term.input` and
//!   `term.resize` for what the page says. The terminal lives in the hub, so the window closing
//!   leaves it running and the next window finds it again.
//! - Only the hub answers a program's terminal queries; `term.js` keeps xterm.js from answering.
//! - "Giriş yap" ([`PageIn::SignIn`]): a terminal of its own for the account's sign-in
//!   (`purpose: "signin"`), shown in the drawer; once its shell has drawn its prompt, the hub's
//!   sign-in command is typed and run in it ([`sign_in_command`]). Its program ending, Enter
//!   gives the user's terminal back.

use std::sync::OnceLock;
use std::time::Duration;

use faustian_hub_client::AppHub;
use faustian_link::{EventStream, LinkError, Resume, StreamItem, Subscription};
use s1_bridge::{
    assets::{self, Asset},
    envelope::Envelope,
    origin::{self, Platform},
};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

pub const KIND: &str = "term";
pub const START: &str = "/index.html";

/// The island CSP ([`origin::CSP`]) with `'unsafe-inline'` in `style-src` only: xterm.js puts
/// its sizes and colours in `<style>` elements it makes. `script-src` stays `'self'` (no inline
/// script), and `connect-src` stays `'none'`.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
img-src 'self' data: blob: faustian-file:; font-src 'self'; media-src 'self' blob:; \
connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; object-src 'none'; \
base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// xterm.js's files, as published (`assets/term/vendor/README.md`).
const VENDOR: &[(&str, &[u8])] = &[
    ("xterm.js", include_bytes!("../assets/term/vendor/xterm.js")),
    (
        "xterm.css",
        include_bytes!("../assets/term/vendor/xterm.css"),
    ),
    (
        "addon-fit.js",
        include_bytes!("../assets/term/vendor/addon-fit.js"),
    ),
];

/// `window.FAUSTIAN_TERM`: the page's language.
pub fn boot_js(lang: &str) -> String {
    format!(
        "\"use strict\";\nwindow.FAUSTIAN_TERM = {};\n",
        json!({ "lang": lang })
    )
}

fn leak(s: String) -> &'static [u8] {
    Box::leak(s.into_boxed_str()).as_bytes()
}

/// The terminal page's files; every one gets the CSP header.
pub fn asset(path: &str) -> Option<Asset> {
    static BOOT: OnceLock<&'static [u8]> = OnceLock::new();
    static FOCUS_START: OnceLock<&'static [u8]> = OnceLock::new();
    const JS: &str = "text/javascript; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let (content_type, body): (&'static str, &'static [u8]) = match path {
        "/" | "/index.html" => (
            "text/html; charset=utf-8",
            include_bytes!("../assets/term/index.html"),
        ),
        "/term/term.js" => (JS, include_bytes!("../assets/term/term.js")),
        "/term/term.css" => (CSS, include_bytes!("../assets/term/term.css")),
        "/term/boot.js" => (
            JS,
            BOOT.get_or_init(|| leak(boot_js(crate::chat::language()))),
        ),
        "/focus.js" => (JS, crate::focus::PAGE_JS),
        // xterm.js's own text area takes the keys; Escape is the terminal's.
        "/term/focus-start.js" => (
            JS,
            FOCUS_START.get_or_init(|| {
                leak(crate::focus::start_js(
                    Some(".xterm-helper-textarea"),
                    false,
                ))
            }),
        ),
        p => match p
            .strip_prefix("/term/vendor/")
            .and_then(|f| VENDOR.iter().find(|(n, _)| *n == f))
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

/// What the terminal island said (from `fa_island_proto::IslandBridge::receive`).
#[derive(Debug, Clone)]
pub enum PageIn {
    /// The page can take the terminal: it gets the whole screen.
    Ready,
    /// A `term.*` message of the page.
    App(Envelope),
    /// The page is gone (frozen or closed): nothing is posted until the next [`PageIn::Ready`].
    Gone,
    /// Not the page's: the window's, for "Giriş yap" of this account. The drawer shows a
    /// terminal of its own for the sign-in, and the hub's command is typed in it.
    SignIn(String),
}

/// How long a new sign-in terminal's shell stays quiet after it printed before the command is
/// typed: its prompt is drawn and it reads the keyboard itself (typed earlier, the terminal's
/// own echo would show the command once more, before the prompt).
const QUIET: Duration = Duration::from_millis(300);

/// How long the command waits for a sign-in terminal that printed nothing yet.
const FIRST: Duration = Duration::from_secs(3);

/// The command to type for "Giriş yap" of `account`, from an `accounts.list` answer, and the
/// account's name: the hub's `signIn.command` with the home folder said as `$HOME`
/// ([`fa_shell_pane::state::from_home`], as the new agent dialog shows it), so that the screen
/// does not spell the folder out.
pub fn sign_in_command(
    list: &Value,
    account: &str,
    home: Option<&str>,
) -> Option<(String, String)> {
    let a = list["accounts"]
        .as_array()?
        .iter()
        .find(|a| a["id"] == account)?;
    let command = a["signIn"]["command"]
        .as_str()
        .filter(|c| !c.trim().is_empty())?;
    let command = match home {
        Some(home) => fa_shell_pane::state::from_home(command, home),
        None => command.to_string(),
    };
    let name = a["label"]
        .as_str()
        .filter(|l| !l.is_empty())
        .unwrap_or(account);
    Some((command, name.to_string()))
}

/// Whether a `term.subscribe` answer shows the program printed something already.
fn printed(answer: &Value) -> bool {
    answer["replay"].as_str().is_some_and(|r| !r.is_empty())
        || answer["snapshot"]["lines"].as_array().is_some_and(|l| {
            l.iter()
                .any(|l| l.as_str().is_some_and(|l| !l.trim().is_empty()))
        })
}

/// How much base64 one `term.output` carries at most (512 KiB of bytes; the bridge's
/// `TermBytes.data`).
const PIECE: usize = 699_048;

/// `term.output`s of base64 `data`, cut at whole groups of four so each piece decodes alone.
pub fn output(data: &str) -> Vec<Envelope> {
    data.as_bytes()
        .chunks(PIECE)
        .map(|c| {
            let piece = std::str::from_utf8(c).expect("base64 is ASCII");
            Envelope::event("term.output", Some(json!({ "data": piece })))
        })
        .collect()
}

/// A `term.reset` from a `term.subscribe` answer or a `term.gap`'s `snapshot`.
fn reset(snapshot: &Value) -> Option<Envelope> {
    Some(Envelope::event(
        "term.reset",
        Some(json!({
            "data": snapshot["ansi"].as_str()?,
            "cols": snapshot["cols"].as_u64()?,
            "rows": snapshot["rows"].as_u64()?,
        })),
    ))
}

/// `term.state` for a terminal whose program ended (`exit` as the hub says it).
fn exited(title: &str, exit: &Value) -> Envelope {
    let mut b = json!({ "state": "exited", "title": title });
    if let Some(code) = exit["code"].as_i64().filter(|_| exit["signal"].is_null()) {
        b["code"] = json!(code);
    }
    Envelope::event("term.state", Some(b))
}

/// What the page gets for a `term.subscribe` answer: the screen anew, and whether the program
/// ended.
pub fn first(answer: &Value, title: &str) -> Vec<Envelope> {
    let mut out = Vec::new();
    if let Some(r) = answer.get("snapshot").and_then(reset) {
        out.push(r);
    } else if let Some(data) = answer["replay"].as_str() {
        out.push(Envelope::event(
            "term.reset",
            Some(json!({
                "data": data,
                "cols": answer["cols"].as_u64().unwrap_or(80),
                "rows": answer["rows"].as_u64().unwrap_or(24),
            })),
        ));
    }
    if let Some(exit) = answer.get("exit") {
        out.push(exited(title, exit));
    }
    out
}

/// What the page gets for one item of the subscription.
pub fn on_item(item: &StreamItem, title: &str) -> Vec<Envelope> {
    match item {
        StreamItem::Event(ev) => match ev.event.as_str() {
            "term.output" => ev.data["data"].as_str().map(output).unwrap_or_default(),
            "term.gap" => reset(&ev.data["snapshot"]).into_iter().collect(),
            "term.exit" => vec![exited(title, &Value::Object(ev.data.clone()))],
            _ => Vec::new(),
        },
        // Resumed from where the page was: what came meanwhile, as output.
        StreamItem::Resumed { exact: true, data } => {
            data["replay"].as_str().map(output).unwrap_or_default()
        }
        // Not from there: the screen anew.
        StreamItem::Resumed { exact: false, data } | StreamItem::Reset(data) => first(data, title),
        _ => Vec::new(),
    }
}

/// The terminal to show from a `term.list` answer (`{terms: [...]}`): the first of the
/// user's whose program runs.
pub fn pick(list: &Value) -> Option<(String, String)> {
    list["terms"]
        .as_array()?
        .iter()
        .find(|t| t["purpose"] == "user" && t.get("exit").is_none_or(Value::is_null))
        .map(|t| {
            (
                t["term"].as_str().unwrap_or_default().to_string(),
                t["title"].as_str().unwrap_or_default().to_string(),
            )
        })
}

fn subscription(term: &str) -> Subscription {
    let mut args = Map::new();
    args.insert("term".into(), json!(term));
    Subscription {
        op: "term.subscribe".into(),
        args,
        resume: Resume::Seq,
    }
}

async fn next(events: &mut Option<EventStream>) -> Option<StreamItem> {
    match events {
        Some(s) => s.next().await,
        None => std::future::pending().await,
    }
}

/// The user's terminal: the one running, else a new one in `folder` (the hub's home when none)
/// of the page's size.
async fn find(
    app: &AppHub,
    folder: Option<&str>,
    size: (u64, u64),
) -> Result<(String, String), LinkError> {
    if let Some(found) = pick(&app.hub().call_raw("term.list", json!({})).await?) {
        return Ok(found);
    }
    let mut args = json!({ "cols": size.0, "rows": size.1 });
    if let Some(f) = folder {
        args["cwd"] = json!(f);
    }
    let opened = app.hub().call_raw("term.open", args).await?;
    let term = opened["term"].as_str().unwrap_or_default().to_string();
    // `term.open` answers with the id; the title the hub gave it is in the list.
    let list = app.hub().call_raw("term.list", json!({})).await?;
    let title = list["terms"]
        .as_array()
        .and_then(|l| l.iter().find(|t| t["term"] == term.as_str()))
        .and_then(|t| t["title"].as_str())
        .unwrap_or_default()
        .to_string();
    Ok((term, title))
}

/// The hub calls of the page's input and sizes, in order: a key typed after another reaches the
/// program after it.
async fn calls(app: AppHub, mut queue: mpsc::UnboundedReceiver<(&'static str, Value)>) {
    while let Some((op, args)) = queue.recv().await {
        let _ = app.hub().call_raw(op, args).await;
    }
}

/// Waits until `deadline`; never without one.
async fn at(deadline: Option<Instant>) {
    match deadline {
        Some(d) => tokio::time::sleep_until(d).await,
        None => std::future::pending().await,
    }
}

/// Runs the terminal island against the hub until `page` closes: what the page says comes in on
/// `page`, the envelopes to post to it go out on `post`. `folder`: where a new terminal starts.
/// A [`PageIn::SignIn`] before the page is ready waits for it.
pub async fn run(
    app: AppHub,
    folder: Option<String>,
    mut page: mpsc::UnboundedReceiver<PageIn>,
    post: mpsc::UnboundedSender<Envelope>,
) {
    let (queue, queued) = mpsc::unbounded_channel();
    let calling = tokio::spawn(calls(app.clone(), queued));
    let mut events: Option<EventStream> = None;
    let mut term: Option<(String, String)> = None;
    let mut size: (u64, u64) = (80, 24);
    let mut ready = false;
    // "Giriş yap" asked before the page was ready.
    let mut asked: Option<String> = None;
    // The sign-in command to type, and when (put off while the new shell prints).
    let mut typing: Option<(String, Instant)> = None;
    let send = |envs: Vec<Envelope>| envs.into_iter().all(|e| post.send(e).is_ok());
    let failed = || {
        vec![Envelope::event(
            "term.state",
            Some(json!({ "state": "failed" })),
        )]
    };
    loop {
        // What to show next: the shown terminal again, the user's, or a sign-in's.
        let mut show: Option<Option<String>> = None;
        tokio::select! {
            got = page.recv() => match got {
                Some(PageIn::Ready) => {
                    ready = true;
                    show = Some(asked.take());
                }
                Some(PageIn::SignIn(account)) => {
                    if ready {
                        show = Some(Some(account));
                    } else {
                        asked = Some(account);
                    }
                }
                Some(PageIn::Gone) => events = None,
                Some(PageIn::App(env)) => {
                    let b = env.b.clone().unwrap_or(Value::Null);
                    match env.t.as_str() {
                        "term.input" => {
                            if let (Some((t, _)), Some(data)) = (&term, b["data"].as_str()) {
                                let _ = queue.send(("term.input", json!({ "term": t, "data": data })));
                            }
                        }
                        "term.resize" => {
                            if let (Some(c), Some(r)) = (b["cols"].as_u64(), b["rows"].as_u64()) {
                                size = (c, r);
                                if let Some((t, _)) = &term {
                                    let _ = queue.send(("term.resize", json!({ "term": t, "cols": c, "rows": r })));
                                }
                            }
                        }
                        "term.restart" => {
                            events = None;
                            typing = None;
                            if let Some((t, _)) = term.take() {
                                let _ = app.hub().call_raw("term.close", json!({ "term": t })).await;
                            }
                            show = Some(None);
                        }
                        _ => {}
                    }
                }
                None => break,
            },
            Some(item) = next(&mut events) => {
                let title = term.as_ref().map(|t| t.1.as_str()).unwrap_or_default();
                if matches!(item, StreamItem::End(_)) {
                    events = None;
                }
                // A new sign-in shell still printing: the command waits until it is quiet.
                if let (Some(t), StreamItem::Event(ev)) = (typing.as_mut(), &item)
                    && ev.event == "term.output"
                {
                    t.1 = Instant::now() + QUIET;
                }
                if !send(on_item(&item, title)) {
                    break;
                }
            }
            _ = at(typing.as_ref().map(|t| t.1)) => {
                if let (Some((command, _)), Some((t, _))) = (typing.take(), &term) {
                    let _ = queue.send(("term.input", json!({ "term": t, "data": command })));
                }
            }
        }
        let Some(account) = show else {
            continue;
        };
        events = None;
        if !send(vec![Envelope::event(
            "term.state",
            Some(json!({ "state": "opening" })),
        )]) {
            break;
        }
        let signing = match &account {
            Some(a) => sign_in(&app, a, folder.as_deref(), size).await,
            None => Ok(None),
        };
        let shown = match signing {
            Ok(Some((attached, command))) => {
                let (t, stream, envs, printed) = attached;
                let wait = if printed { QUIET } else { FIRST };
                typing = Some((format!("{command}\r"), Instant::now() + wait));
                Ok((t, stream, envs))
            }
            // No sign-in command (or none asked): the shown terminal again, else the user's.
            Ok(None) => match term.clone() {
                Some(t) => attach(&app, t, size)
                    .await
                    .map(|(t, stream, envs, _)| (t, stream, envs)),
                None => open(&app, folder.as_deref(), size).await,
            },
            Err(e) => Err(e),
        };
        match shown {
            Ok((t, stream, envs)) => {
                events = Some(stream);
                term = Some(t);
                if !send(envs) {
                    break;
                }
            }
            Err(_) => {
                term = None;
                typing = None;
                if !send(failed()) {
                    break;
                }
            }
        }
    }
    calling.abort();
}

/// The terminal ([`find`]), sized to the page, subscribed: its id and title, the stream, and
/// what the page gets first.
async fn open(
    app: &AppHub,
    folder: Option<&str>,
    size: (u64, u64),
) -> Result<((String, String), EventStream, Vec<Envelope>), LinkError> {
    let found = find(app, folder, size).await?;
    let (t, stream, envs, _) = attach(app, found, size).await?;
    Ok((t, stream, envs))
}

/// `term` sized to the page and subscribed: the stream, what the page gets first, and whether
/// its program printed something already.
async fn attach(
    app: &AppHub,
    (t, title): (String, String),
    size: (u64, u64),
) -> Result<((String, String), EventStream, Vec<Envelope>, bool), LinkError> {
    let _ = app
        .hub()
        .call_raw(
            "term.resize",
            json!({ "term": t, "cols": size.0, "rows": size.1 }),
        )
        .await;
    let (answer, stream) = app.hub().subscribe(subscription(&t)).await?;
    let mut envs = vec![Envelope::event(
        "term.state",
        Some(json!({ "state": "running", "title": title })),
    )];
    envs.extend(first(&answer, &title));
    let printed = printed(&answer);
    Ok(((t, title), stream, envs, printed))
}

/// A terminal of its own for "Giriş yap" of `account` ([`sign_in_command`]), in `folder`,
/// subscribed: as [`attach`], with the command to type. None when the hub has no sign-in
/// command for the account.
async fn sign_in(
    app: &AppHub,
    account: &str,
    folder: Option<&str>,
    size: (u64, u64),
) -> Result<Option<(Attached, String)>, LinkError> {
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok();
    let list = app.hub().call_raw("accounts.list", json!({})).await?;
    let Some((command, name)) = sign_in_command(&list, account, home.as_deref()) else {
        return Ok(None);
    };
    let title = format!("{} · {name}", crate::lang::say("Giriş", "Sign in"));
    let mut args = json!({
        "cols": size.0, "rows": size.1, "purpose": "signin", "title": title,
    });
    if let Some(f) = folder {
        args["cwd"] = json!(f);
    }
    let opened = app.hub().call_raw("term.open", args).await?;
    let t = opened["term"].as_str().unwrap_or_default().to_string();
    Ok(Some((attach(app, (t, title), size).await?, command)))
}

/// What [`attach`] gives.
type Attached = ((String, String), EventStream, Vec<Envelope>, bool);

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// "Giriş yap"'s command is the hub's, with the home folder said as `$HOME`, and the
    /// account's name; none for an account the list lacks or one with no command.
    #[test]
    fn the_sign_in_command_is_the_hubs_with_the_home_as_home() {
        let list = json!({"accounts": [
            {"id": "claude", "label": "İş", "signIn": {
                "command": "CLAUDE_CONFIG_DIR='/Users/a/.faustian/accounts/claude' claude",
                "then": "/login"}},
            {"id": "plain", "signIn": {"command": "CLAUDE_CONFIG_DIR='/elsewhere/x' claude"}},
            {"id": "none", "label": "Boş"},
            {"id": "empty", "signIn": {"command": "  "}},
        ]});
        assert_eq!(
            sign_in_command(&list, "claude", Some("/Users/a")),
            Some((
                "CLAUDE_CONFIG_DIR=\"$HOME/.faustian/accounts/claude\" claude".to_string(),
                "İş".to_string()
            ))
        );
        // Outside the home, or with no home known: as the hub says it; no label: its id.
        let as_is = Some((
            "CLAUDE_CONFIG_DIR='/elsewhere/x' claude".to_string(),
            "plain".to_string(),
        ));
        assert_eq!(sign_in_command(&list, "plain", Some("/Users/a")), as_is);
        assert_eq!(sign_in_command(&list, "plain", None), as_is);
        for account in ["none", "empty", "missing"] {
            assert_eq!(
                sign_in_command(&list, account, Some("/Users/a")),
                None,
                "{account}"
            );
        }
    }

    /// A sign-in terminal's command waits for its shell's prompt: a subscribe answer says
    /// whether the program printed already.
    #[test]
    fn a_subscribe_answer_says_whether_the_program_printed() {
        assert!(printed(&json!({"replay": "JCA="})));
        assert!(printed(&json!({"snapshot": {"lines": ["", "$ "]}})));
        assert!(!printed(&json!({"replay": ""})));
        assert!(!printed(&json!({"snapshot": {"lines": ["", "  "]}})));
        assert!(!printed(&json!({})));
    }

    /// Every script and stylesheet the page names is served with the CSP header; nothing else
    /// of the app is.
    #[test]
    fn everything_the_page_names_is_served() {
        let html = std::str::from_utf8(asset(START).unwrap().body).unwrap();
        let refs: Vec<&str> = html
            .split('"')
            .filter(|s| s.starts_with('/') && (s.ends_with(".js") || s.ends_with(".css")))
            .collect();
        assert_eq!(refs.len(), 9, "{refs:?}");
        for r in refs {
            let a = serve(&origin::url(KIND, r, Platform::Mac), Platform::Mac)
                .unwrap_or_else(|| panic!("{r} is named by the page but not served"));
            assert!(a.csp_header && !a.body.is_empty(), "{r}");
        }
        assert!(
            !html.contains("<script>") && !html.contains("style="),
            "no inline script or style attribute in the page"
        );
        for other in [
            "/v2/chat.js",
            "/term/vendor/README.md",
            "/term/vendor/LICENSE.xterm",
        ] {
            assert!(
                serve(&origin::url(KIND, other, Platform::Mac), Platform::Mac).is_none(),
                "{other}"
            );
        }
        assert!(
            serve(
                &origin::url("chat", "/term/vendor/xterm.js", Platform::Mac),
                Platform::Mac
            )
            .is_none()
        );
        assert!(allow(&start(Platform::Mac), Platform::Mac));
        assert!(!allow("https://example.com/", Platform::Mac));
        assert!(fa_island_proto::IslandBridge::new(KIND, Platform::Mac, false).is_some());
    }

    fn directive<'a>(csp: &'a str, name: &str) -> &'a str {
        csp.split(';')
            .map(str::trim)
            .find(|d| d.split(' ').next() == Some(name))
            .unwrap_or_else(|| panic!("no {name} in {csp}"))
    }

    /// The terminal's CSP differs from the island CSP in `style-src` alone, the island host
    /// sends it as it is, and the island CSP the other pages get is unchanged.
    #[test]
    fn only_the_terminal_may_have_inline_styles_and_no_page_inline_scripts() {
        assert_eq!(
            CSP.replace("style-src 'self' 'unsafe-inline'", "style-src 'self'"),
            origin::CSP,
            "only style-src differs"
        );
        assert_eq!(directive(CSP, "script-src"), "script-src 'self'");
        assert_eq!(directive(CSP, "connect-src"), "connect-src 'none'");
        assert_eq!(directive(CSP, "default-src"), "default-src 'none'");
        assert_eq!(directive(origin::CSP, "style-src"), "style-src 'self'");
        let spec = fa_island_host::Spec {
            csp: CSP,
            ..fa_island_host::Spec::new(
                start(Platform::Mac),
                |url| serve(url, Platform::Mac),
                |url| allow(url, Platform::Mac),
            )
        };
        assert_eq!(fa_island_host::csp_of(&spec), CSP);
        let answer = fa_island_host::respond(&spec, &start(Platform::Mac));
        assert_eq!(answer.headers()["content-security-policy"], CSP);
    }

    /// The vendored files are the published ones: their sha256 is the one in the README next to
    /// them, which also names the version, the licence and the npm integrity.
    #[test]
    fn the_vendored_files_are_the_published_ones() {
        let readme = include_str!("../assets/term/vendor/README.md");
        for (name, body) in VENDOR {
            let hex: String = Sha256::digest(body)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert!(
                readme.contains(&format!("- `{name}`: `{hex}`")),
                "{name} is not the published file (sha256 {hex})"
            );
        }
        for word in ["6.0.0", "0.11.0", "MIT", "sha512-"] {
            assert!(readme.contains(word), "{word}");
        }
        let licence = include_str!("../assets/term/vendor/LICENSE.xterm");
        assert!(licence.contains("Permission is hereby granted, free of charge"));
        // No add-on but fit: none that makes links or requests.
        let html = std::str::from_utf8(asset(START).unwrap().body).unwrap();
        let addons: Vec<&str> = html.split('"').filter(|s| s.contains("addon")).collect();
        assert_eq!(addons, ["/term/vendor/addon-fit.js"]);
    }

    /// Text reaches the page through xterm.js's write() only, and the page script keeps
    /// xterm.js from answering the program's queries (the hub does).
    #[test]
    fn the_page_writes_text_only_through_xterm_and_answers_no_query() {
        let js = include_str!("../assets/term/term.js");
        for unsafe_sink in [
            "innerHTML",
            "outerHTML",
            "insertAdjacentHTML",
            "document.write",
        ] {
            assert!(!js.contains(unsafe_sink), "{unsafe_sink}");
        }
        for q in [
            "{ final: \"c\" }",
            "{ prefix: \">\", final: \"c\" }",
            "{ final: \"n\" }",
            "{ prefix: \"?\", final: \"n\" }",
            "{ intermediates: \"$\", final: \"p\" }",
            "registerDcsHandler({ intermediates: \"$\", final: \"q\" }",
            "for (const n of [4, 10, 11, 12])",
        ] {
            assert!(js.contains(q), "{q}");
        }
    }

    #[test]
    fn the_words_are_in_both_languages() {
        let js = include_str!("../assets/term/term.js");
        for w in [
            "Terminali kapat",
            "Close the terminal",
            "Terminal çekmecesi",
            "Terminal drawer",
        ] {
            assert!(js.contains(w), "{w}");
        }
        assert_eq!(
            boot_js("tr"),
            "\"use strict\";\nwindow.FAUSTIAN_TERM = {\"lang\":\"tr\"};\n"
        );
    }

    /// Output larger than one message goes in pieces that each decode alone.
    #[test]
    fn long_output_goes_in_whole_base64_pieces() {
        let data = "QUJD".repeat(PIECE / 4 * 2 + 1);
        let out = output(&data);
        assert_eq!(out.len(), 3);
        let mut joined = String::new();
        for e in &out {
            let piece = e.b.as_ref().unwrap()["data"].as_str().unwrap();
            assert_eq!(piece.len() % 4, 0);
            assert!(piece.len() <= PIECE);
            joined.push_str(piece);
        }
        assert_eq!(joined, data);
        assert_eq!(output("").len(), 0);
    }

    /// The hub's answers, as the page gets them: a snapshot is the screen anew, an exit says
    /// how the program ended; the running terminal of the user's is the one shown.
    #[test]
    fn the_hubs_answers_become_the_pages_messages() {
        let snap = json!({"at": 5, "cols": 100, "rows": 30, "lines": [], "cursor": [0, 0],
            "alt": false, "ansi": "G1sySg=="});
        let envs = first(
            &json!({"sub": "ts1", "seq": 5, "term": "t1", "snapshot": snap, "exit": {"code": 2, "closed": false}}),
            "zsh",
        );
        assert_eq!(envs[0].t, "term.reset");
        assert_eq!(
            envs[0].b,
            Some(json!({"data": "G1sySg==", "cols": 100, "rows": 30}))
        );
        assert_eq!(
            envs[1].b,
            Some(json!({"state": "exited", "title": "zsh", "code": 2}))
        );
        // Ended by a signal: no code.
        let e = exited(
            "zsh",
            &json!({"code": 1, "signal": "Hangup", "closed": true}),
        );
        assert_eq!(e.b, Some(json!({"state": "exited", "title": "zsh"})));

        // As faustiand's `term.list` answers.
        let list = json!({"terms": [
            {"term": "t1", "title": "login", "purpose": "signin", "cols": 80, "rows": 24, "offset": 0},
            {"term": "t2", "title": "zsh", "purpose": "user", "cols": 80, "rows": 24, "offset": 9,
             "exit": {"code": 0, "closed": false}},
            {"term": "t3", "title": "bash", "purpose": "user", "cols": 80, "rows": 24, "offset": 0},
        ]});
        assert_eq!(pick(&list), Some(("t3".into(), "bash".into())));
        assert_eq!(pick(&json!({"terms": []})), None);

        let ev = faustian_proto::Event {
            event: "term.output".into(),
            sub: Some("ts1".into()),
            seq: Some(9),
            data: json!({"term": "t3", "at": 5, "data": "aMSxCg=="})
                .as_object()
                .unwrap()
                .clone(),
        };
        let envs = on_item(&StreamItem::Event(ev), "bash");
        assert_eq!(envs.len(), 1);
        assert_eq!(envs[0].b, Some(json!({"data": "aMSxCg=="})));
    }
}
