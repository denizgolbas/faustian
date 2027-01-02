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
//! - "Giriş yap" ([`PageIn::SignIn`]): the hub's `accounts.signIn` opens the account's sign-in
//!   in a terminal of its own (Claude Code in the account's folder; the hub's, as is what it
//!   runs), and the drawer shows it. Its program ending, Enter gives the user's terminal back.
//! - Tabs ([`tabs`]): one per terminal of the hub's the drawer can show (the user's, a
//!   sign-in's), the shown one selected; the page says `term.pick {term}` for a tab,
//!   `term.new` for a new terminal ("+", ⌃⇧`) and `term.close {term}` for a tab's ×, which
//!   closes the terminal in the hub; while another program than the terminal's own runs in it
//!   (term.list `busy`, or where the hub does not say), `term.ask` asks first. The tabs are
//!   the hub's list, so a window opened again has them back. A tab is renamed with
//!   `term.rename {term, title}` (the hub's, an empty title its first name again); every
//!   window's tabs follow the hub's `term.list` event ([`term_lists`]), a rename in another
//!   window or a terminal it opened or closed.
//! - An agent's terminal (m8yolw): the hub shows the commands a chat's agent runs itself in a
//!   terminal of that chat's (`purpose` agent). It has a tab of its own, read-only
//!   (`readOnly`, and `busy` while one of its commands runs): the page types nothing into it
//!   and says why, and [`run`] sends it no `term.input` and no dropped paths, whatever the page
//!   says (the hub refuses them too, `agent_term_read_only`). Closing it asks nothing: the
//!   agent's commands go on; its next one opens it again, empty.
//! - Files dropped on the drawer ([`PageIn::Dropped`]; macOS and Linux, where the host gives
//!   the window their paths): their paths are typed into the shown terminal, quoted as its
//!   program reads them ([`dropped_text`]: the hub's `command`, never the tab's name, which
//!   the user may have changed), as v2's terminal (VS Code's) does. Never Enter: the
//!   user runs the line. A name with a line break or another control character is not typed.

use std::sync::OnceLock;

use faustian_hub_client::AppHub;
use faustian_link::{EventStream, LinkError, Resume, StreamItem, Subscription};
use s1_bridge::{
    assets::{self, Asset},
    envelope::Envelope,
    origin::{self, Platform},
};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc;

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
    /// Not the page's: the window's, for "Giriş yap" of this account. The drawer shows the
    /// terminal the hub opens for its sign-in (`accounts.signIn`).
    SignIn(String),
    /// Not the page's: the window's, for a shell in this container (the shell page's
    /// `dockerShell`), as `user` when given. The drawer shows the terminal the hub opens for it
    /// (`docker.shell`).
    Docker {
        container: String,
        user: Option<String>,
    },
    /// Files dropped on the drawer, by their paths: typed into the shown terminal
    /// ([`typed_paths`]).
    Dropped(Vec<String>),
    /// Not the page's: the window dials again for the proven window's place (ehv13x). With no
    /// terminal shown (it was refused one), the drawer is opening, not refused, until
    /// [`PageIn::Back`].
    Rejoining,
    /// Not the page's: the window is back after [`PageIn::Rejoining`]. With no terminal shown,
    /// the drawer asks for one again (refused again, it says so again).
    Back,
}

/// How a terminal's program reads a quoted word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quoting {
    /// sh, bash, zsh, fish, …: single quotes, a `'` in the name as `'\''`.
    Posix,
    /// PowerShell (pwsh, powershell): single quotes, a quote mark in the name doubled.
    PowerShell,
    /// cmd: double quotes, which a Windows file name cannot have.
    Cmd,
}

/// The quoting of the program a terminal runs, by its file name (`term.list`'s `command`:
/// `zsh`, `pwsh`, `cmd.exe`; a full path is read the same).
fn quoting(program: &str) -> Quoting {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let name = name.to_ascii_lowercase();
    match name.strip_suffix(".exe").unwrap_or(&name) {
        "pwsh" | "powershell" => Quoting::PowerShell,
        "cmd" => Quoting::Cmd,
        _ => Quoting::Posix,
    }
}

/// One path as `q`'s program reads it as one word: as it is when every character is plain
/// for it, else quoted. None for a path cmd cannot quote (a `"` in it).
fn quote(path: &str, q: Quoting) -> Option<String> {
    let plain = |extra: &str| {
        !path.is_empty()
            && path
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-./:".contains(c) || extra.contains(c))
    };
    Some(match q {
        Quoting::Posix if plain("@+,") => path.to_string(),
        Quoting::Posix => format!("'{}'", path.replace('\'', "'\\''")),
        Quoting::PowerShell if plain("\\") => path.to_string(),
        // PowerShell takes the typographic single quotes as quote marks too.
        Quoting::PowerShell => {
            let mut out = String::from("'");
            for c in path.chars() {
                if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
                    out.push(c);
                }
                out.push(c);
            }
            out.push('\'');
            out
        }
        Quoting::Cmd if path.contains('"') => return None,
        Quoting::Cmd if plain("\\") => path.to_string(),
        // %NAME% is still read in double quotes; the user sees the line before running it.
        Quoting::Cmd => format!("\"{path}\""),
    })
}

/// What dropping `paths` types into a terminal running `program`: each path quoted for it
/// ([`quote`]), with a space between, and no Enter. None, so nothing is typed, when a name
/// has a line break or another control character (typing it would press that key) or cmd
/// cannot quote it.
/// What dropping `paths` on terminal `term` types, by `list` (a `term.list` answer): quoted
/// for the program it runs (its `command`), not by its tab's name; POSIX when the hub does not
/// say. None when the terminal is not in the list or [`typed_paths`] types nothing.
pub fn dropped_text(list: &Value, term: &str, paths: &[String]) -> Option<String> {
    let row = list["terms"]
        .as_array()?
        .iter()
        .find(|t| t["term"] == term)
        .filter(|t| t["purpose"] != AGENT)?;
    typed_paths(paths, row["command"].as_str().unwrap_or_default())
}

pub fn typed_paths(paths: &[String], program: &str) -> Option<String> {
    if paths.is_empty() || paths.iter().any(|p| p.chars().any(char::is_control)) {
        return None;
    }
    let q = quoting(program);
    let words: Option<Vec<String>> = paths.iter().map(|p| quote(p, q)).collect();
    Some(words?.join(" "))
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

/// `term.state` for a terminal that did not open, with why when the hub said a reason the page
/// words: `sign_in_no_claude` (no Claude Code to sign in with) and the command that installs it;
/// `sign_in_no_program` (no program of another tool) and the tool's name, and the one whose
/// program it runs on; `proven_window_only` (this window did not start the hub, plan/19 3d).
fn failed(e: &LinkError) -> Envelope {
    let mut b = json!({ "state": "failed" });
    let LinkError::Hub {
        detail: Some(detail),
        ..
    } = e
    else {
        return Envelope::event("term.state", Some(b));
    };
    let cut = |v: &Value, n: usize| v.as_str().map(|s| s.chars().take(n).collect::<String>());
    match detail.get("code").and_then(Value::as_str) {
        Some("sign_in_no_claude") => {
            b["why"] = json!("sign_in_no_claude");
            if let Some(command) = cut(&detail["args"]["command"], 1000) {
                b["command"] = json!(command);
            }
        }
        Some("proven_window_only") => b["why"] = json!("proven_window_only"),
        Some("sign_in_no_program") => {
            if let Some(tool) = cut(&detail["args"]["name"], 64) {
                b["why"] = json!("sign_in_no_program");
                b["tool"] = json!(tool);
                if let Some(via) = cut(&detail["args"]["via"], 64) {
                    b["via"] = json!(via);
                }
            }
        }
        _ => {}
    }
    Envelope::event("term.state", Some(b))
}

/// `term.state` for a terminal whose program ended (`exit` as the hub says it).
fn exited(title: &str, exit: &Value) -> Envelope {
    let mut b = json!({ "state": "exited", "title": title });
    if let Some(code) = exit["code"].as_i64().filter(|_| exit["signal"].is_null()) {
        b["code"] = json!(code);
    }
    if let Some(signal) = exit["signal"].as_str() {
        b["signal"] = json!(signal.chars().take(64).collect::<String>());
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

/// The hub's `purpose` of an agent's terminal: read-only, the commands a chat's agent runs.
const AGENT: &str = "agent";

/// The hub's `purpose` of a container's shell (`docker.shell`): its tab says the container.
const DOCKER: &str = "docker";

/// The user's terminals, the sign-ins', the agents' and the containers' shells in a `term.list`
/// answer, in the hub's
/// order but each group's together, where its first one is (the terminals side by side in one
/// tab).
fn shown_rows(list: &Value) -> Vec<&Value> {
    let rows: Vec<&Value> = list["terms"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter(|t| {
                    t["purpose"] == "user"
                        || t["purpose"] == "signin"
                        || t["purpose"] == AGENT
                        || t["purpose"] == DOCKER
                })
                .collect()
        })
        .unwrap_or_default();
    // An agent's is a group of its own.
    let group = |t: &Value| {
        let own = t["purpose"] == AGENT;
        t["group"]
            .as_str()
            .filter(|_| !own)
            .or(t["term"].as_str())
            .map(str::to_string)
    };
    let mut out: Vec<&Value> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    for t in &rows {
        let Some(g) = group(t) else { continue };
        if done.contains(&g) {
            continue;
        }
        out.extend(rows.iter().filter(|r| group(r).as_ref() == Some(&g)));
        done.push(g);
    }
    out
}

/// The terminal shown beside `term` (the drawer's split): the first other one of its group in
/// a `term.list` answer, if any.
pub fn partner(list: &Value, term: &str) -> Option<String> {
    // An agent's is never in a split: it has a tab of its own.
    let rows: Vec<&Value> = shown_rows(list)
        .into_iter()
        .filter(|t| t["purpose"] != AGENT)
        .collect();
    let g = rows
        .iter()
        .find(|t| t["term"] == term)
        .and_then(|t| t["group"].as_str())?;
    rows.iter()
        .filter(|t| t["group"] == g && t["term"] != term)
        .find_map(|t| t["term"].as_str())
        .map(str::to_string)
}

/// `term.layout`: the terminals the drawer shows, left to right.
pub fn layout(terms: &[&str]) -> Envelope {
    Envelope::event("term.layout", Some(json!({ "terms": terms })))
}

/// What the page gets for a shown terminal, each naming it (`term`), so that in a split the
/// page writes it to that terminal's emulator.
pub fn tagged(envs: Vec<Envelope>, term: &str) -> Vec<Envelope> {
    envs.into_iter()
        .map(|mut e| {
            if matches!(e.t.as_str(), "term.output" | "term.reset" | "term.state")
                && let Some(Value::Object(b)) = e.b.as_mut()
            {
                b.insert("term".into(), json!(term));
            }
            e
        })
        .collect()
}

/// `term.tabs` for the page from a `term.list` answer: the user's terminals, the sign-ins', the
/// agents' and the containers' shells, in the hub's order with a group's together
/// ([`shown_rows`]; the bridge's first 64), each with its title, whether its program ended and
/// whether with an error ([`ended_badly`]), and its group when it shares a tab; an agent's is
/// `readOnly`, `busy` while one of its commands runs; a sign-in's is `signIn`; a container's
/// shell says its `container`; `shown` is the one the drawer shows first.
pub fn tabs(list: &Value, shown: Option<&str>) -> Envelope {
    let rows = shown_rows(list);
    let shared = |g: &str| {
        rows.iter()
            .filter(|t| t["group"] == g && t["purpose"] != AGENT)
            .count()
            > 1
    };
    let tabs: Vec<Value> = rows
        .iter()
        .take(64)
        .map(|t| {
            let mut tab = json!({
                "term": t["term"],
                "title": t["title"],
                "ended": t.get("exit").is_some_and(|e| !e.is_null()),
            });
            if ended_badly(&t["exit"]) {
                tab["failed"] = json!(true);
            }
            // A sign-in's band says the sign-in did not finish, and offers to try again.
            if t["purpose"] == "signin" {
                tab["signIn"] = json!(true);
            }
            if t["purpose"] == DOCKER
                && let Some(c) = t["container"].as_str()
            {
                tab["container"] = json!(c);
            }
            if t["purpose"] == AGENT {
                tab["readOnly"] = json!(true);
                tab["busy"] = json!(t["busy"] == true);
                if let Some(chat) = t["chat"].as_str() {
                    tab["chat"] = json!(chat);
                }
            }
            if let Some(g) = t["group"]
                .as_str()
                .filter(|g| shared(g) && t["purpose"] != AGENT)
            {
                tab["group"] = json!(g);
            }
            tab
        })
        .collect();
    let mut b = json!({ "tabs": tabs });
    if let Some(shown) = shown {
        b["shown"] = json!(shown);
    }
    Envelope::event("term.tabs", Some(b))
}

/// `term.tabs` ([`tabs`]) with each agent's tab given its chat's name (`chatName`, the
/// nickname of its row in `chats`, a `chats.list` answer), for its avatar, as the rail draws
/// a chat's: none where the chat is not in it.
fn named_tabs(mut tabs: Envelope, chats: &Value) -> Envelope {
    let rows = chats.as_array();
    if let Some(list) = tabs.b.as_mut().and_then(|b| b["tabs"].as_array_mut()) {
        for tab in list {
            let name = tab["chat"].as_str().and_then(|chat| {
                rows?.iter().find(|r| r["key"] == chat)?["nickname"]
                    .as_str()
                    .map(|n| n.chars().take(200).collect::<String>())
            });
            if let Some(name) = name {
                tab["chatName"] = json!(name);
            }
        }
    }
    tabs
}

/// [`named_tabs`], with the hub's chats now; as they are when an agent has no tab, or the
/// chats cannot be read.
async fn with_names(app: &AppHub, tabs: Envelope) -> Envelope {
    let agents = tabs
        .b
        .as_ref()
        .and_then(|b| b["tabs"].as_array())
        .is_some_and(|l| l.iter().any(|t| t["chat"].is_string()));
    if !agents {
        return tabs;
    }
    match app.hub().call_raw("chats.list", json!({})).await {
        Ok(chats) => named_tabs(tabs, &chats),
        Err(_) => tabs,
    }
}

/// The terminals a `term.tabs` envelope ([`tabs`]) says are read-only: the agents'.
fn read_only_of(tabs: &Envelope) -> std::collections::HashSet<String> {
    tabs.b
        .as_ref()
        .and_then(|b| b["tabs"].as_array())
        .map(|l| {
            l.iter()
                .filter(|t| t["readOnly"] == true)
                .filter_map(|t| t["term"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// `term.ask` for closing `term` while its program runs, from a `term.list` answer read just
/// now: none once the program has ended or when only the terminal's own program is in its
/// foreground (`busy` false). Where the hub does not say (`busy` absent), or the list
/// could not be read, it asks; it names the foreground program when the hub gives it.
fn asks(list: Option<&Value>, term: &str) -> Option<Envelope> {
    let row = list.and_then(|l| {
        l["terms"]
            .as_array()?
            .iter()
            .find(|t| t["term"] == term)
            .cloned()
    });
    // An agent's: closing it stops none of its commands.
    if let Some(row) = &row
        && (row.get("exit").is_some_and(|e| !e.is_null())
            || row["busy"] == false
            || row["purpose"] == AGENT)
    {
        return None;
    }
    if list.is_some() && row.is_none() {
        // Not the hub's any more: closing it is a no-op.
        return None;
    }
    let mut b = json!({ "term": term });
    if let Some(program) = row.as_ref().and_then(|r| r["program"].as_str()) {
        b["program"] = json!(program.chars().take(64).collect::<String>());
    }
    Some(Envelope::event("term.ask", Some(b)))
}

/// Whether a program ended with an error, from the hub's `exit` (`{code, signal?, closed}`):
/// a code other than 0 or a signal, unless the terminal was closed (the user's doing).
fn ended_badly(exit: &Value) -> bool {
    exit.is_object()
        && exit["closed"] != true
        && (exit["code"].as_i64().is_some_and(|c| c != 0) || exit["signal"].is_string())
}

/// What the window gets for the message box of the chat in front ("Hatayı ajana ver"): v2's
/// `chat.insert`, which the chat's page adds to its message box and never sends. Not the drawer's.
pub const TO_CHAT: &str = "chat.insert";

/// What the window tells the drawer's page on ⌘L (`agent.give`) while the terminal has the
/// keyboard: the error band's "Hatayı ajana ver", when it shows one.
pub const GIVE: &str = "term.give";

/// A terminal's lines as they may go to a chat: the home folder's full path said as `~`, and
/// the value of each environment variable whose name looks secret (a token, key, secret,
/// password, credential) said as its name, `$NAME`.
fn for_a_chat(text: &str, home: &str, env: impl Iterator<Item = (String, String)>) -> String {
    let mut text = text.to_string();
    let secret = |name: &str| {
        let n = name.to_ascii_uppercase();
        [
            "TOKEN",
            "KEY",
            "SECRET",
            "PASSWORD",
            "PASSWD",
            "CREDENTIAL",
            "AUTH",
        ]
        .iter()
        .any(|w| n.contains(w))
    };
    let mut values: Vec<(String, String)> = env
        .filter(|(name, value)| secret(name) && value.chars().count() >= 8)
        .collect();
    // The longest first: a value inside another is not said half.
    values.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for (name, value) in values {
        text = text.replace(&value, &format!("${name}"));
    }
    let home = home.trim_end_matches(['/', '\\']);
    if home.len() <= 1 {
        return text;
    }
    // Only the folder itself: `/home/ad` in `/home/ad/x` and `/home/ad`, not in `/home/adam`.
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find(home) {
        let after = &rest[at + home.len()..];
        let whole = after
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '.')));
        out.push_str(&rest[..at]);
        out.push_str(if whole { "~" } else { home });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The first tab of a `term.list` answer ([`tabs`]) other than `but` and not an agent's: what
/// the drawer shows after the shown tab was closed (with none, a terminal of the user's).
fn first_tab(list: &Value, but: &str) -> Option<String> {
    tabs(list, None).b?["tabs"]
        .as_array()?
        .iter()
        .filter(|t| t["readOnly"] != true)
        .filter_map(|t| t["term"].as_str())
        .find(|t| *t != but)
        .map(str::to_string)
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

/// `events.subscribe` for the hub's `term.list` only: its terminals, each time they change.
fn term_lists() -> Subscription {
    let mut args = Map::new();
    args.insert("kinds".into(), json!(["term.list"]));
    Subscription::events(args)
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
    open_new(app, folder, size).await
}

/// A new terminal of the user's in `folder` (the hub's home when none), of the page's size.
async fn open_new(
    app: &AppHub,
    folder: Option<&str>,
    size: (u64, u64),
) -> Result<(String, String), LinkError> {
    let mut args = json!({ "cols": size.0, "rows": size.1 });
    if let Some(f) = folder {
        args["cwd"] = json!(f);
    }
    let opened = app.hub().call_raw("term.open", args).await?;
    let term = opened["term"].as_str().unwrap_or_default().to_string();
    // `term.open` answers with the id; the title the hub gave it is in the list.
    let list = app.hub().call_raw("term.list", json!({})).await?;
    let title = title_of(&list, &term).unwrap_or_default();
    Ok((term, title))
}

/// A new terminal of the user's beside `term`, in its tab (the hub's `term.open` `beside`), in
/// `folder` (the hub's home when none), of the size of its room.
async fn open_beside(
    app: &AppHub,
    folder: Option<&str>,
    size: (u64, u64),
    term: &str,
) -> Result<String, LinkError> {
    let mut args = json!({ "cols": size.0, "rows": size.1, "beside": term });
    if let Some(f) = folder {
        args["cwd"] = json!(f);
    }
    let opened = app.hub().call_raw("term.open", args).await?;
    Ok(opened["term"].as_str().unwrap_or_default().to_string())
}

/// `term.tabs` as the hub's list is now ([`tabs`]); none when the hub does not answer.
async fn tabs_now(app: &AppHub, shown: Option<&str>) -> Option<Envelope> {
    let list = app.hub().call_raw("term.list", json!({})).await.ok()?;
    Some(with_names(app, tabs(&list, shown)).await)
}

/// What the drawer shows next.
enum Show {
    /// The shown terminal again, else the user's ([`find`]).
    Again,
    /// "Giriş yap" of this account ([`sign_in`]).
    SignIn(String),
    /// A shell in this container, as this user ([`docker_shell`]).
    Docker {
        container: String,
        user: Option<String>,
    },
    /// The tab of this terminal.
    Tab(String),
    /// A new terminal of the user's.
    New,
}

/// The hub calls of the page's input and sizes, in order: a key typed after another reaches the
/// program after it.
async fn calls(app: AppHub, mut queue: mpsc::UnboundedReceiver<(&'static str, Value)>) {
    while let Some((op, args)) = queue.recv().await {
        let _ = app.hub().call_raw(op, args).await;
    }
}

/// Runs the terminal island against the hub until `page` closes: what the page says comes in on
/// `page`, the envelopes to post to it go out on `post`. `folder`: where a new terminal starts.
/// A [`PageIn::SignIn`] or [`PageIn::Docker`] before the page is ready waits for it.
///
/// The drawer shows one terminal, or two side by side: the shown one and its group's other
/// ([`partner`]; the hub's `term.open` `beside`, asked for with `term.beside`). Each is
/// subscribed on its own, and what the page gets names it ([`tagged`], after a
/// [`layout`]); what the page sends names the one it is for (`term`, the first when absent).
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
    // The one beside it, in a split.
    let mut side_events: Option<EventStream> = None;
    let mut side: Option<(String, String)> = None;
    let mut side_size: (u64, u64) = (80, 24);
    let mut ready = false;
    // "Giriş yap" or a container's shell asked before the page was ready.
    let mut asked: Option<Show> = None;
    // The agents' terminals, as the last tabs the page got say: nothing is typed into them.
    let read_only = std::sync::Mutex::new(std::collections::HashSet::<String>::new());
    let send = |envs: Vec<Envelope>| {
        envs.into_iter().all(|e| {
            if e.t == "term.tabs" {
                *read_only.lock().unwrap() = read_only_of(&e);
            }
            post.send(e).is_ok()
        })
    };
    let typed_into = |t: &str| !read_only.lock().unwrap().contains(t);
    // The tabs follow the hub's list, whichever window changed it.
    let mut lists = app.hub().subscribe(term_lists()).await.ok().map(|(_, s)| s);
    loop {
        let mut show: Option<Show> = None;
        let shown = term.as_ref().map(|t| t.0.clone());
        // Which shown terminal the page means: the one beside when it names it, else the first.
        let beside = |b: &Value| {
            side.as_ref()
                .is_some_and(|(s, _)| b["term"].as_str() == Some(s.as_str()))
        };
        tokio::select! {
            got = page.recv() => match got {
                Some(PageIn::Ready) => {
                    ready = true;
                    show = Some(asked.take().unwrap_or(Show::Again));
                }
                Some(PageIn::SignIn(account)) => {
                    if ready {
                        show = Some(Show::SignIn(account));
                    } else {
                        asked = Some(Show::SignIn(account));
                    }
                }
                Some(PageIn::Docker { container, user }) => {
                    let wanted = Show::Docker { container, user };
                    if ready {
                        show = Some(wanted);
                    } else {
                        asked = Some(wanted);
                    }
                }
                Some(PageIn::Gone) => {
                    events = None;
                    side_events = None;
                }
                Some(PageIn::Rejoining) => {
                    if ready && term.is_none() {
                        let clear = Envelope::event(
                            "term.reset",
                            Some(json!({ "data": "", "cols": size.0, "rows": size.1 })),
                        );
                        let opening = Envelope::event("term.state", Some(json!({ "state": "opening" })));
                        if !send(vec![clear, opening]) {
                            break;
                        }
                    }
                }
                Some(PageIn::Back) => {
                    if ready && term.is_none() {
                        show = Some(Show::Again);
                    }
                }
                Some(PageIn::Dropped(paths)) => {
                    if let Some((t, _)) = &term
                        && typed_into(t)
                        && let Ok(list) = app.hub().call_raw("term.list", json!({})).await
                        && let Some(data) = dropped_text(&list, t, &paths)
                    {
                        let _ = queue.send(("term.input", json!({ "term": t, "data": data })));
                    }
                }
                Some(PageIn::App(env)) => {
                    let b = env.b.clone().unwrap_or(Value::Null);
                    // The terminal it is for, and the other one shown, if any.
                    let (target, other) = if beside(&b) {
                        (side.clone(), term.clone())
                    } else {
                        (term.clone(), side.clone())
                    };
                    match env.t.as_str() {
                        "term.input" => {
                            if let (Some((t, _)), Some(data)) = (&target, b["data"].as_str())
                                && typed_into(t)
                            {
                                let _ = queue.send(("term.input", json!({ "term": t, "data": data })));
                            }
                        }
                        "term.resize" => {
                            if let (Some(c), Some(r)) = (b["cols"].as_u64(), b["rows"].as_u64()) {
                                if beside(&b) {
                                    side_size = (c, r);
                                } else {
                                    size = (c, r);
                                }
                                if let Some((t, _)) = &target {
                                    let _ = queue.send(("term.resize", json!({ "term": t, "cols": c, "rows": r })));
                                }
                            }
                        }
                        "term.restart" => {
                            if let Some((t, _)) = &target {
                                let _ = app.hub().call_raw("term.close", json!({ "term": t })).await;
                            }
                            show = Some(match &other {
                                // In a split: a new one beside the other, in its place.
                                Some((o, _)) => {
                                    let at = if beside(&b) { side_size } else { size };
                                    let _ = open_beside(&app, folder.as_deref(), at, o).await;
                                    Show::Tab(o.clone())
                                }
                                None => {
                                    events = None;
                                    term = None;
                                    Show::Again
                                }
                            });
                        }
                        "term.toChat" => {
                            if let Some(text) = b["text"].as_str() {
                                let home = std::env::var("HOME")
                                    .or_else(|_| std::env::var("USERPROFILE"))
                                    .unwrap_or_default();
                                let text = for_a_chat(text, &home, std::env::vars());
                                if !send(vec![Envelope::event(TO_CHAT, Some(json!({ "text": text })))]) {
                                    break;
                                }
                            }
                        }
                        "term.rerun" => {
                            if let (Some((t, _)), Some(first)) = (&target, &shown) {
                                let at = if beside(&b) { side_size } else { size };
                                let args = json!({ "term": t, "cols": at.0, "rows": at.1 });
                                show = Some(match app.hub().call_raw("term.rerun", args).await {
                                    // The first one's own again, or (again) the account's other
                                    // sign-in, which runs; beside it, both as they are now.
                                    Ok(r) if !beside(&b) => {
                                        Show::Tab(r["term"].as_str().map_or(first.clone(), str::to_string))
                                    }
                                    // Gone, or running again: as it is now.
                                    _ => Show::Tab(first.clone()),
                                });
                            }
                        }
                        "term.beside" => {
                            if let (Some(first), None, Some(c), Some(r)) =
                                (&shown, &side, b["cols"].as_u64(), b["rows"].as_u64())
                            {
                                side_size = (c, r);
                                match open_beside(&app, folder.as_deref(), side_size, first).await {
                                    Ok(_) => show = Some(Show::Tab(first.clone())),
                                    // Not opened: the drawer shows the one it had, and says why.
                                    Err(e) => {
                                        if !send(vec![layout(&[first]), failed(&e)]) {
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                        "term.pick" => {
                            if let Some(t) = b["term"].as_str()
                                && shown.as_deref() != Some(t)
                            {
                                show = Some(Show::Tab(t.to_string()));
                            }
                        }
                        "term.new" => show = Some(Show::New),
                        "term.rename" => {
                            if let (Some(t), Some(title)) = (b["term"].as_str(), b["title"].as_str()) {
                                let args = json!({ "term": t, "title": title });
                                let _ = app.hub().call_raw("term.rename", args).await;
                                // The names the hub has now, refused or not.
                                if let Some(tabs) = tabs_now(&app, shown.as_deref()).await
                                    && !send(vec![tabs])
                                {
                                    break;
                                }
                            }
                        }
                        "term.close" => {
                            if let Some(t) = b["term"].as_str() {
                                if b["sure"] != true {
                                    // Asked again now: a program may have started or ended since.
                                    let list = app.hub().call_raw("term.list", json!({})).await;
                                    if let Some(ask) = asks(list.ok().as_ref(), t) {
                                        if !send(vec![ask]) {
                                            break;
                                        }
                                        continue;
                                    }
                                }
                                let _ = app.hub().call_raw("term.close", json!({ "term": t })).await;
                                let side_id = side.as_ref().map(|s| s.0.clone());
                                if side_id.as_deref() == Some(t) {
                                    // The one beside: the first has the drawer to itself.
                                    show = shown.clone().map(Show::Tab);
                                } else if shown.as_deref() == Some(t) {
                                    events = None;
                                    term = None;
                                    show = Some(match side_id {
                                        // The first of a split: the one beside it takes its room.
                                        Some(s) => Show::Tab(s),
                                        // The shown one: the first tab left, else a new terminal.
                                        None => {
                                            let list = app.hub().call_raw("term.list", json!({})).await;
                                            list.ok()
                                                .and_then(|l| first_tab(&l, t))
                                                .map_or(Show::Again, Show::Tab)
                                        }
                                    });
                                } else if let Some(tabs) = tabs_now(&app, shown.as_deref()).await
                                    && !send(vec![tabs])
                                {
                                    break;
                                }
                            }
                        }
                        _ => {}
                    }
                }
                None => break,
            },
            Some(item) = next(&mut lists) => match item {
                StreamItem::Event(ev) if ev.event == "term.list" => {
                    let list = json!({ "terms": ev.data.get("terms").cloned().unwrap_or_default() });
                    for (t, title) in term.iter_mut().chain(side.iter_mut()) {
                        if let Some(now) = title_of(&list, t) {
                            *title = now;
                        }
                    }
                    if ready && !send(vec![with_names(&app, tabs(&list, shown.as_deref())).await]) {
                        break;
                    }
                }
                StreamItem::End(_) => lists = None,
                _ => {}
            },
            Some(item) = next(&mut events) => {
                let (t, title) = term.clone().unwrap_or_default();
                if matches!(item, StreamItem::End(_)) {
                    events = None;
                }
                let ended = matches!(&item, StreamItem::Event(ev) if ev.event == "term.exit");
                if !send(tagged(on_item(&item, &title), &t)) {
                    break;
                }
                // Its tab says so.
                if ended
                    && let Some(tabs) = tabs_now(&app, shown.as_deref()).await
                    && !send(vec![tabs])
                {
                    break;
                }
            }
            Some(item) = next(&mut side_events) => {
                let (t, title) = side.clone().unwrap_or_default();
                if matches!(item, StreamItem::End(_)) {
                    side_events = None;
                }
                let ended = matches!(&item, StreamItem::Event(ev) if ev.event == "term.exit");
                if !send(tagged(on_item(&item, &title), &t)) {
                    break;
                }
                if ended
                    && let Some(tabs) = tabs_now(&app, shown.as_deref()).await
                    && !send(vec![tabs])
                {
                    break;
                }
            }
        }
        let Some(show) = show else {
            continue;
        };
        events = None;
        side_events = None;
        side = None;
        if !send(vec![Envelope::event(
            "term.state",
            Some(json!({ "state": "opening" })),
        )]) {
            break;
        }
        let shown = match (show, term.clone()) {
            // "Giriş yap": the hub's terminal for the account's sign-in.
            (Show::SignIn(a), _) => sign_in(&app, &a, size).await,
            // A container's shell: the hub's terminal for it.
            (Show::Docker { container, user }, _) => {
                docker_shell(&app, &container, user.as_deref(), size).await
            }
            (Show::Tab(t), _) => match app.hub().call_raw("term.list", json!({})).await {
                Ok(list) => {
                    let title = title_of(&list, &t).unwrap_or_default();
                    attach(&app, (t, title), size).await
                }
                Err(e) => Err(e),
            },
            (Show::New, _) => match open_new(&app, folder.as_deref(), size).await {
                Ok(t) => attach(&app, t, size).await,
                Err(e) => Err(e),
            },
            // The shown terminal again, else the user's.
            (Show::Again, Some(t)) => attach(&app, t, size).await,
            (Show::Again, None) => open(&app, folder.as_deref(), size).await,
        };
        match shown {
            Ok((t, stream, envs)) => {
                // Its group's other, beside it.
                let list = app.hub().call_raw("term.list", json!({})).await.ok();
                let mut side_envs = Vec::new();
                if let Some(list) = &list
                    && let Some(mate) = partner(list, &t.0)
                {
                    let title = title_of(list, &mate).unwrap_or_default();
                    if let Ok((s, stream, envs)) = attach(&app, (mate, title), side_size).await {
                        side = Some(s);
                        side_events = Some(stream);
                        side_envs = envs;
                    }
                }
                let mut terms = vec![t.0.as_str()];
                terms.extend(side.as_ref().map(|s| s.0.as_str()));
                // The tabs first: the page knows an agent's is read-only before its screen and
                // its end come (its end is no program's, and Enter asks for nothing there).
                let mut out = Vec::new();
                if let Some(l) = &list {
                    out.push(with_names(&app, tabs(l, Some(&t.0))).await);
                }
                out.push(layout(&terms));
                out.extend(tagged(envs, &t.0));
                if let Some((s, _)) = &side {
                    out.extend(tagged(side_envs, s));
                }
                events = Some(stream);
                term = Some(t);
                if !send(out) {
                    break;
                }
            }
            Err(e) => {
                term = None;
                if !send(vec![failed(&e)]) {
                    break;
                }
            }
        }
        if let Some(tabs) = tabs_now(&app, term.as_ref().map(|t| t.0.as_str())).await
            && !send(vec![tabs])
        {
            break;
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
    attach(app, found, size).await
}

/// `term` sized to the page and subscribed: the stream and what the page gets first.
async fn attach(
    app: &AppHub,
    (t, title): (String, String),
    size: (u64, u64),
) -> Result<((String, String), EventStream, Vec<Envelope>), LinkError> {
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
    Ok(((t, title), stream, envs))
}

/// The terminal the hub opens for "Giriş yap" of `account` (`accounts.signIn`: Claude Code in
/// the account's folder, or the one still running from before), subscribed as [`attach`]; its
/// title is the one `term.list` gives it (the account's name).
async fn sign_in(
    app: &AppHub,
    account: &str,
    size: (u64, u64),
) -> Result<((String, String), EventStream, Vec<Envelope>), LinkError> {
    let (op, args) = sign_in_call(account, size);
    let answer = app.hub().call_raw(op, args).await?;
    let list = app.hub().call_raw("term.list", json!({})).await?;
    let shown = signed_in(&answer, &list, account).ok_or_else(|| LinkError::Hub {
        code: None,
        message: "accounts.signIn named no terminal".into(),
        detail: None,
        retry_after_ms: None,
    })?;
    attach(app, shown, size).await
}

/// The terminal the hub opens for a shell in `container` (`docker.shell`, as `user` when given),
/// subscribed as [`attach`]; its title is the one `term.list` gives it (the container's name).
async fn docker_shell(
    app: &AppHub,
    container: &str,
    user: Option<&str>,
    size: (u64, u64),
) -> Result<((String, String), EventStream, Vec<Envelope>), LinkError> {
    let (op, args) = docker_shell_call(container, user, size);
    let answer = app.hub().call_raw(op, args).await?;
    let list = app.hub().call_raw("term.list", json!({})).await?;
    let shown = signed_in(&answer, &list, container).ok_or_else(|| LinkError::Hub {
        code: None,
        message: "docker.shell named no terminal".into(),
        detail: None,
        retry_after_ms: None,
    })?;
    attach(app, shown, size).await
}

/// The hub call for a shell in `container` at the page's size: `docker.shell` with the
/// container, the user when given, and the size. The hub checks the names, finds docker (or
/// podman) and runs it; the app sends no command of its own.
fn docker_shell_call(
    container: &str,
    user: Option<&str>,
    size: (u64, u64),
) -> (&'static str, Value) {
    let mut args = json!({ "container": container, "cols": size.0, "rows": size.1 });
    if let Some(u) = user {
        args["user"] = json!(u);
    }
    ("docker.shell", args)
}

/// The hub call for "Giriş yap" of `account` at the page's size: `accounts.signIn` with the
/// account and the size only. The hub picks the program, its folder and its environment; the
/// app sends no command, no folder and no environment of its own.
fn sign_in_call(account: &str, size: (u64, u64)) -> (&'static str, Value) {
    (
        "accounts.signIn",
        json!({ "id": account, "cols": size.0, "rows": size.1 }),
    )
}

/// The terminal to show for an `accounts.signIn` answer, titled as `term.list` has it (the
/// account's name; `account` when the list lacks it). With `again: true` (the sign-in still
/// running from before) the answer names the same terminal, so the drawer goes back to it.
/// None when the answer names no terminal.
fn signed_in(answer: &Value, list: &Value, account: &str) -> Option<(String, String)> {
    let t = answer["term"].as_str().filter(|t| !t.is_empty())?;
    let title = title_of(list, t).unwrap_or_else(|| account.to_string());
    Some((t.to_string(), title))
}

/// A terminal's title in a `term.list` answer.
fn title_of(list: &Value, term: &str) -> Option<String> {
    list["terms"]
        .as_array()?
        .iter()
        .find(|t| t["term"] == term)?["title"]
        .as_str()
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// "Giriş yap" asks the hub's `accounts.signIn` for the account at the page's size, and
    /// nothing more: the command is the hub's (it runs Claude Code with the account's folder
    /// itself), so the app sends no command, no folder (no home spelled out or as `$HOME`) and
    /// no environment.
    #[test]
    fn the_sign_in_command_is_the_hubs_with_the_home_as_home() {
        let (op, args) = sign_in_call("claude", (120, 30));
        assert_eq!(op, "accounts.signIn");
        assert_eq!(args, json!({"id": "claude", "cols": 120, "rows": 30}));
    }

    /// A container's shell asks the hub's `docker.shell` for the container (and the user, when
    /// given) at the page's size, and nothing more: the command is the hub's.
    #[test]
    fn a_containers_shell_is_the_hubs_docker_shell() {
        assert_eq!(
            docker_shell_call("shop-db-1", None, (120, 30)),
            (
                "docker.shell",
                json!({"container": "shop-db-1", "cols": 120, "rows": 30})
            )
        );
        assert_eq!(
            docker_shell_call("shop-db-1", Some("node:node"), (80, 24)).1,
            json!({"container": "shop-db-1", "user": "node:node", "cols": 80, "rows": 24})
        );
    }

    /// The drawer subscribes to the terminal `accounts.signIn` names, titled as `term.list`
    /// has it; `again: true` names the one from before, so the drawer goes back to the same
    /// terminal. An answer with no terminal gives none (the drawer says it did not open).
    #[test]
    fn a_subscribe_answer_says_whether_the_program_printed() {
        let list = json!({"terms": [
            {"term": "t1", "title": "sh", "purpose": "user"},
            {"term": "t2", "title": "İş", "purpose": "signin", "account": "claude"},
        ]});
        let first = signed_in(&json!({"term": "t2", "pid": 42}), &list, "claude");
        assert_eq!(first, Some(("t2".to_string(), "İş".to_string())));
        let again = json!({"term": "t2", "again": true, "then": "/login"});
        assert_eq!(
            signed_in(&again, &list, "claude"),
            first,
            "the same terminal"
        );
        assert_eq!(
            signed_in(&json!({"term": "t9"}), &list, "claude"),
            Some(("t9".to_string(), "claude".to_string())),
            "not in the list yet: the account's id"
        );
        assert_eq!(signed_in(&json!({}), &list, "claude"), None);
        assert_eq!(signed_in(&json!({"term": ""}), &list, "claude"), None);
    }

    /// The tabs are the user's terminals, the sign-ins', the agents' and the containers' shells,
    /// in the hub's order, each saying whether its program ended, and whether with an error (a
    /// code other than 0 or a signal; not when the user closed it); an agent's is read-only and
    /// says whether one of its commands runs; a sign-in's says so; a container's shell says its
    /// container; another purpose's are not shown, and no shown one is absent.
    #[test]
    fn the_tabs_are_the_users_and_the_sign_ins_terminals() {
        let list = json!({"terms": [
            {"term": "t1", "title": "zsh", "purpose": "user", "exit": null, "group": "t1"},
            {"term": "t2", "title": "İş", "purpose": "signin", "exit": {"code": 0}},
            {"term": "t3", "title": "Ödeme · pnpm test", "purpose": "agent", "chat": "w:c",
             "busy": true, "group": "t3"},
            {"term": "t4", "title": "zsh", "purpose": "user", "group": "t4"},
            {"term": "t9", "title": "Fatura", "purpose": "agent", "chat": "w:d",
             "exit": {"code": 0, "closed": false}},
            {"term": "t10", "title": "x", "purpose": "other"},
            {"term": "t5", "title": "make", "purpose": "user", "exit": {"code": 2, "closed": false}},
            {"term": "t6", "title": "vim", "purpose": "user",
             "exit": {"code": 1, "signal": "Hangup", "closed": true}},
            {"term": "t7", "title": "sleep", "purpose": "user",
             "exit": {"code": 1, "signal": "Terminated", "closed": false}},
            {"term": "t8", "title": "sh", "purpose": "user", "group": "t1"},
            {"term": "t11", "title": "shop-db-1", "purpose": "docker", "container": "shop-db-1",
             "exit": {"code": 137, "closed": false}},
        ]});
        let env = tabs(&list, Some("t2"));
        assert_eq!(env.t, "term.tabs");
        assert_eq!(
            env.b.clone().unwrap(),
            json!({"tabs": [
                {"term": "t1", "title": "zsh", "ended": false, "group": "t1"},
                {"term": "t8", "title": "sh", "ended": false, "group": "t1"},
                {"term": "t2", "title": "İş", "ended": true, "signIn": true},
                {"term": "t3", "title": "Ödeme · pnpm test", "ended": false, "readOnly": true, "busy": true, "chat": "w:c"},
                {"term": "t4", "title": "zsh", "ended": false},
                {"term": "t9", "title": "Fatura", "ended": true, "readOnly": true, "busy": false, "chat": "w:d"},
                {"term": "t5", "title": "make", "ended": true, "failed": true},
                {"term": "t6", "title": "vim", "ended": true},
                {"term": "t7", "title": "sleep", "ended": true, "failed": true},
                {"term": "t11", "title": "shop-db-1", "ended": true, "failed": true,
                 "container": "shop-db-1"},
            ], "shown": "t2"})
        );
        assert_eq!(
            tabs(&json!({"terms": []}), None).b.unwrap(),
            json!({"tabs": []})
        );
        // The shown tab closed: the first one left (the one beside it first).
        assert_eq!(first_tab(&list, "t1").as_deref(), Some("t8"));
        assert_eq!(first_tab(&list, "t2").as_deref(), Some("t1"));
        assert_eq!(first_tab(&json!({"terms": []}), "t1"), None);
        // Never an agent's: with none of the user's left, a new terminal of the user's.
        let agents = json!({"terms": [
            {"term": "t1", "purpose": "user"},
            {"term": "t3", "purpose": "agent"},
        ]});
        assert_eq!(first_tab(&agents, "t1"), None);
        // The agents' are the ones nothing is typed into.
        assert_eq!(
            read_only_of(&env),
            ["t3".to_string(), "t9".to_string()].into_iter().collect()
        );
        assert!(read_only_of(&tabs(&json!({"terms": []}), None)).is_empty());
        // An agent's tab is given its chat's name, as the hub's chats say it, for its avatar.
        let chats = json!([
            {"key": "w:c", "nickname": "Ödeme akışı"},
            {"key": "w:x", "nickname": "Başka"},
        ]);
        let named = named_tabs(env, &chats).b.unwrap();
        let of = |t: &str| {
            named["tabs"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["term"] == t)
                .unwrap()["chatName"]
                .clone()
        };
        assert_eq!(of("t3"), json!("Ödeme akışı"));
        assert_eq!(of("t9"), Value::Null, "its chat is not in the list");
        assert_eq!(of("t1"), Value::Null, "the user's");
    }

    /// The drawer's split: the terminal beside one is the other of its group (none for one
    /// alone, also once the other closed, or one the hub does not have), the page is told which it shows, and what the
    /// page gets for a terminal names it (output, a reset, a state), nothing else.
    #[test]
    fn a_split_shows_a_groups_two_and_names_each_ones_output() {
        let list = json!({"terms": [
            {"term": "t1", "purpose": "user", "group": "t1"},
            {"term": "t2", "purpose": "user", "group": "t2"},
            {"term": "t3", "purpose": "agent", "group": "t1"},
            {"term": "t4", "purpose": "user", "group": "t1"},
            {"term": "t6", "purpose": "user", "group": "t5"},
        ]});
        assert_eq!(partner(&list, "t1").as_deref(), Some("t4"));
        assert_eq!(partner(&list, "t6"), None, "the other of its group closed");
        let shown = tabs(&list, None).b.unwrap();
        let t6 = shown["tabs"]
            .as_array()
            .and_then(|t| t.iter().find(|t| t["term"] == "t6"))
            .cloned()
            .unwrap();
        assert_eq!(t6.get("group"), None, "a tab of its own again: {shown}");
        assert_eq!(partner(&list, "t4").as_deref(), Some("t1"));
        assert_eq!(partner(&list, "t2"), None, "alone");
        assert_eq!(partner(&list, "t9"), None, "not the hub's");
        let l = layout(&["t1", "t4"]);
        assert_eq!(
            (l.t.as_str(), l.b),
            ("term.layout", Some(json!({"terms": ["t1", "t4"]})))
        );
        let got = tagged(
            vec![
                Envelope::event("term.output", Some(json!({"data": "eA=="}))),
                Envelope::event("term.reset", Some(json!({}))),
                Envelope::event("term.state", Some(json!({"state": "running"}))),
                Envelope::event("term.tabs", Some(json!({"tabs": []}))),
            ],
            "t4",
        );
        let terms: Vec<Value> = got
            .iter()
            .map(|e| e.b.as_ref().unwrap()["term"].clone())
            .collect();
        assert_eq!(terms, [json!("t4"), json!("t4"), json!("t4"), Value::Null]);
    }

    /// A terminal's lines on their way to a chat: the home folder's full path is said as `~`
    /// (only the folder itself, not a longer name that begins with it), and a secret-looking
    /// variable's value as its name, the longest value first; a short or plain one stays.
    #[test]
    fn lines_for_a_chat_say_no_home_and_no_secret() {
        let env = || {
            [
                ("DEMO_API_TOKEN", "zz-not-a-real-token-4711"),
                ("GH_TOKEN_PART", "zz-not-a"),
                ("PASSWORD", "short"),
                ("EDITOR", "zz-not-a-real-token-4711-editor"),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
        };
        let text = "at /home/ad/proj and /home/ad, not /home/adam\n\
                    token zz-not-a-real-token-4711 password short";
        assert_eq!(
            for_a_chat(text, "/home/ad/", env()),
            "at ~/proj and ~, not /home/adam\ntoken $DEMO_API_TOKEN password short"
        );
        assert_eq!(for_a_chat("a / b", "/", env()), "a / b", "no home to say");
        assert_eq!(
            for_a_chat(r"C:\Users\ad\x", r"C:\Users\ad", env()),
            r"~\x",
            "Windows"
        );
    }

    /// Closing a tab asks only while another program than the terminal's own runs in it, as
    /// the hub says just now, naming it when the hub does; where the hub does not say (Windows)
    /// or could not be asked, it asks; an ended one, one the hub no longer has, or an agent's
    /// (its commands go on), closes.
    #[test]
    fn closing_asks_only_while_another_program_runs() {
        let list = json!({"terms": [
            {"term": "t1", "purpose": "user", "busy": false},
            {"term": "t2", "purpose": "user", "busy": true, "program": "vim"},
            {"term": "t3", "purpose": "user", "busy": true},
            {"term": "t4", "purpose": "user"},
            {"term": "t5", "purpose": "user", "exit": {"code": 0}},
            {"term": "t6", "purpose": "user", "busy": true, "program": "p".repeat(80)},
            {"term": "t7", "purpose": "agent", "busy": true, "program": "pnpm"},
        ]});
        let asked = |t: &str| asks(Some(&list), t).map(|e| (e.t, e.b.unwrap()));
        assert_eq!(asked("t1"), None, "at its prompt");
        let ask = |b: Value| Some(("term.ask".to_string(), b));
        assert_eq!(asked("t2"), ask(json!({"term": "t2", "program": "vim"})));
        assert_eq!(asked("t3"), ask(json!({"term": "t3"})), "no name");
        assert_eq!(
            asked("t4"),
            ask(json!({"term": "t4"})),
            "the hub does not say"
        );
        assert_eq!(asked("t5"), None, "ended");
        assert_eq!(asked("t9"), None, "not the hub's");
        assert_eq!(asked("t7"), None, "an agent's: its commands go on");
        let long = asks(Some(&list), "t6").unwrap().b.unwrap();
        assert_eq!(long["program"].as_str().unwrap().chars().count(), 64);
        assert_eq!(
            asks(None, "t1").map(|e| e.b.unwrap()),
            Some(json!({"term": "t1"})),
            "no list: it asks"
        );
    }

    /// A terminal that did not open says why when the hub's reason is one the page words: no
    /// Claude Code to sign in with, and the command that installs it. Any other error is the
    /// plain failed state.
    #[test]
    fn no_claude_to_sign_in_with_says_how_to_install_it() {
        let refused = |code: &str, args: Value| LinkError::Hub {
            code: None,
            message: "refused".into(),
            detail: json!({"code": code, "args": args}).as_object().cloned(),
            retry_after_ms: None,
        };
        let command = "curl -fsSL https://claude.ai/install.sh | bash";
        let said = failed(&refused("sign_in_no_claude", json!({"command": command})));
        assert_eq!(said.t, "term.state");
        assert_eq!(
            said.b.unwrap(),
            json!({"state": "failed", "why": "sign_in_no_claude", "command": command})
        );
        assert_eq!(
            failed(&refused("account_unknown", json!({}))).b.unwrap(),
            json!({"state": "failed"})
        );
        // Another tool's program: its name, and the one it runs on.
        let codex = json!({"tool": "codex", "name": "Codex", "program": "codex"});
        assert_eq!(
            failed(&refused("sign_in_no_program", codex)).b.unwrap(),
            json!({"state": "failed", "why": "sign_in_no_program", "tool": "Codex"})
        );
        let deepseek = json!({"tool": "deepseek", "name": "DeepSeek", "program": "opencode",
                              "via": "OpenCode"});
        assert_eq!(
            failed(&refused("sign_in_no_program", deepseek)).b.unwrap(),
            json!({"state": "failed", "why": "sign_in_no_program", "tool": "DeepSeek",
                   "via": "OpenCode"})
        );
        // This window did not start the hub (plan/19 3d): why, for the drawer to say it.
        assert_eq!(
            failed(&refused("proven_window_only", json!({}))).b.unwrap(),
            json!({"state": "failed", "why": "proven_window_only"})
        );
        assert_eq!(
            failed(&LinkError::Timeout("slow".into())).b.unwrap(),
            json!({"state": "failed"})
        );
    }

    /// A terminal's title is read off `term.list` by its id (the sign-in's is the account's
    /// name); none for one the list lacks.
    #[test]
    fn a_terminals_title_is_the_lists() {
        let list = json!({"terms": [
            {"term": "t1", "title": "zsh", "purpose": "user"},
            {"term": "t2", "title": "İş", "purpose": "signin", "account": "claude"},
        ]});
        assert_eq!(title_of(&list, "t2").as_deref(), Some("İş"));
        assert_eq!(title_of(&list, "t1").as_deref(), Some("zsh"));
        assert_eq!(title_of(&list, "t9"), None);
        assert_eq!(title_of(&json!({}), "t1"), None);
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
            "Terminal açılamadı. Yeni terminal için Enter'a bas.",
            "The terminal did not open. Press Enter for a new terminal.",
            "Claude Code bu bilgisayarda kurulu değil; giriş onunla yapılıyor.",
            "Claude Code is not installed on this computer; signing in runs it.",
            "terminalinde ${p} çalışıyor. Kapatılsın mı?",
            "${p} is running in the ${t} terminal. Close it?",
            "tabFailed: \"hata ile çıktı\"",
            "tabFailed: \"exited with an error\"",
            "Süreç ${c} koduyla çıktı.",
            "The process exited with code ${c}.",
            "rerun: \"Yeniden çalıştır\"",
            "rerun: \"Run again\"",
            "toAgent: \"Hatayı ajana ver\"",
            "toAgent: \"Give the error to an agent\"",
            "terminalinin son satırları:",
            "Last lines of the ${t} terminal:",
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
        // Ended by a signal: no code, the signal.
        let e = exited(
            "zsh",
            &json!({"code": 1, "signal": "Hangup", "closed": true}),
        );
        assert_eq!(
            e.b,
            Some(json!({"state": "exited", "title": "zsh", "signal": "Hangup"}))
        );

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

    #[test]
    fn dropped_paths_are_typed_quoted_for_the_terminals_program() {
        let typed = |paths: &[&str], program: &str| {
            let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
            typed_paths(&paths, program)
        };
        // A POSIX shell: plain paths as they are, the rest in single quotes, a ' in it as '\''.
        assert_eq!(
            typed(&["/tmp/a.txt", "/tmp/bir dosya's.txt"], "zsh").as_deref(),
            Some("/tmp/a.txt '/tmp/bir dosya'\\''s.txt'")
        );
        for odd in [
            "/tmp/$(x)",
            "/tmp/a;b",
            "/tmp/`x`",
            "/tmp/~",
            "/tmp/*",
            "/tmp/ğ",
        ] {
            assert_eq!(
                typed(&[odd], "/bin/bash"),
                Some(format!("'{odd}'")),
                "{odd}"
            );
        }
        // PowerShell: single quotes, a quote mark doubled (the typographic ones too).
        assert_eq!(
            typed(&[r"C:\Users\a\x.txt", r"C:\Users\a\b c's ’.txt"], "pwsh").as_deref(),
            Some(r"C:\Users\a\x.txt 'C:\Users\a\b c''s ’’.txt'")
        );
        assert_eq!(
            quoting(r"C:\Program Files\PowerShell\7\PowerShell.EXE"),
            Quoting::PowerShell
        );
        // cmd: double quotes when needed; a " cannot be quoted.
        assert_eq!(
            typed(
                &[r"C:\a\x.txt", r"C:\a b\y&z.txt"],
                r"C:\Windows\System32\cmd.exe"
            )
            .as_deref(),
            Some(r#"C:\a\x.txt "C:\a b\y&z.txt""#)
        );
        assert_eq!(typed(&["a\"b"], "cmd"), None);
        // Never a line break or another control character, so never a key pressed: the whole
        // drop is not typed.
        for bad in [
            "/tmp/a\nb",
            "/tmp/a\rb",
            "/tmp/a\u{3}b",
            "/tmp/a\u{1b}[31mb",
            "/tmp/a\u{85}b",
        ] {
            assert_eq!(typed(&["/tmp/ok", bad], "zsh"), None, "{bad:?}");
            assert_eq!(typed(&[bad], "pwsh"), None, "{bad:?}");
        }
        assert_eq!(typed(&[], "zsh"), None);
        // By what the terminal runs (the hub's command), never by its tab's name: a pwsh tab
        // renamed "zsh" quotes for PowerShell, a zsh tab named "pwsh" for POSIX.
        let list = json!({"terms": [
            {"term": "t1", "title": "zsh", "command": "pwsh"},
            {"term": "t2", "title": "pwsh", "command": "zsh"},
            {"term": "t3", "title": "cmd"},
            {"term": "t4", "title": "Ödeme · pnpm test", "command": "zsh", "purpose": "agent"}]});
        let paths = vec!["/tmp/a b's".to_string()];
        assert_eq!(
            dropped_text(&list, "t1", &paths).as_deref(),
            Some("'/tmp/a b''s'")
        );
        assert_eq!(
            dropped_text(&list, "t2", &paths).as_deref(),
            Some("'/tmp/a b'\\''s'")
        );
        assert_eq!(
            dropped_text(&list, "t3", &paths).as_deref(),
            Some("'/tmp/a b'\\''s'"),
            "POSIX when the hub does not say"
        );
        assert_eq!(dropped_text(&list, "t9", &paths), None, "not in the list");
        assert_eq!(
            dropped_text(&list, "t4", &paths),
            None,
            "an agent's: read-only"
        );
    }
}
