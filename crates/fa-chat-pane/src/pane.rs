//! The pane's state machine: what the page and the hub said in, what to post and call out.
//!
//! Page side (bridge v1, chat kind): the page's `sys.ready` asks for the whole chat
//! (`chat.update {full: true}`); `chat.send` becomes the hub's `chat.send`, `chat.cancel` its
//! `chat.stop`, `chat.decide` (a click on a permission card, see [`page_item`]) its `permission.answer`, `chat.fetchEarlier` its `chat.page {before}` (the page asks when it scrolls up
//! to a [`crate::model::placeholder`]). Hub side: `chat.subscribe`'s
//! `ChatPage` loads the model, each `chat.delta` becomes a partial `chat.update` with the items
//! it touched.

use fa_island_proto::check_host;
use jiff::{Timestamp, tz::TimeZone};
use s1_bridge::envelope::{Envelope, ErrorCode};
use serde_json::{Map, Value, json};

use crate::attach::Attachments;
use crate::drafts::Drafts;
use crate::model::{Applied, ChatModel};
use crate::outcome;
use crate::views::Views;

/// How many items one `chat.update` carries at most (bridge v1: chunks of 256).
pub const CHUNK: usize = 256;
/// The tail `chat.subscribe` asks for.
pub const TAIL: u64 = 50;

/// What the hub said, as the app's hub client hands it over.
#[derive(Debug, Clone)]
pub enum HubIn {
    /// `chat.subscribe`'s reply (`ChatPage`).
    Page(Value),
    /// One `chat.delta` event's body.
    Delta(Value),
    /// `chat.page`'s reply (`ChatPage`) to the call [`Out::Hub`] marked with `tag`.
    Paged { tag: u32, page: Value },
    /// `chat.signin`'s answer: `{chat, state, url?}`.
    SignedIn(Value),
    /// A call failed. `tag` is the call's, when it had one; `code` the hub's error code
    /// (`CONFLICT`, `NOT_FOUND`…) when it gave one.
    Failed {
        op: String,
        tag: Option<u32>,
        msg: String,
        code: Option<String>,
    },
    /// A call the hub refused with a code and args beside its message: its error's `detail
    /// {code, args}`. A message that comes back to the box says why
    /// ([`crate::notice::refused_in`], else `msg`), as does any call refused `proven_window_only`;
    /// any other call is as [`HubIn::Failed`].
    Refused {
        op: String,
        tag: Option<u32>,
        msg: String,
        detail: Value,
    },
    /// `accounts.list`'s reply (`{accounts: [...]}`): the accounts the chat can be handed to.
    Accounts(Value),
    /// `chat.handover`'s reply (`{chat, nickname, state, from}`): the new chat goes on.
    HandedOver(Value),
    /// `chat.unqueue`'s reply (`{chat, text, queued}`): the message taken back, for the box.
    Unqueued(Value),
    /// `limits.list {key: "chat.draftMax"}`'s reply (`{limits: [row]}`): the most characters a
    /// message may have, which the page says while it is typed past ([`ChatPane::start`]).
    Limits(Value),
}

/// A hub call to make. `tag` comes back in [`HubIn::Paged`] / [`HubIn::Failed`].
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub op: &'static str,
    pub args: Value,
    pub tag: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Post to the chat island.
    Page(Envelope),
    /// Call on the hub.
    Hub(Call),
}

/// What a `chat.page` call is for.
#[derive(Debug)]
enum Paging {
    /// The page's `chat.fetchEarlier` request.
    Earlier(Envelope),
    /// Item `n` fell out of step.
    Refetch(u64),
}

#[derive(Debug)]
pub struct ChatPane {
    chat: String,
    model: Option<ChatModel>,
    /// The page said `sys.ready` and has not been sent the whole chat yet.
    page_waiting: bool,
    page_ready: bool,
    /// `chat.page` calls out, by tag.
    paging: Vec<(u32, Paging)>,
    next_tag: u32,
    /// `accounts.list`'s rows (`[]` until it answers).
    accounts: Vec<Value>,
    /// `accounts.list` answered.
    accounts_read: bool,
    /// The shell asked for the account menu ([`ChatPane::pick_account`]): the next update
    /// drawn with the accounts says so once (`meta.pickAccount`).
    pick: bool,
    /// The item the shell asked to show ([`ChatPane::reveal`]): the next update says so once
    /// (`meta.revealItem`).
    reveal: Option<String>,
    /// Images the page handed over for the next message ([`crate::attach`]).
    attachments: Attachments,
    /// Messages with images out to the hub, by tag: a refused one's text goes back in the
    /// message box (its images are gone; the page says to add them again).
    sending: Vec<(u32, String)>,
    /// Where the chat's half-typed message is kept on disk ([`crate::drafts`]); none: only the
    /// page holds it.
    drafts: Option<Drafts>,
    /// Where the chat's pages were when they went ([`crate::views`]), shared by every pane;
    /// none: a new page starts at the end.
    views: Option<Views>,
    /// chat.draftMax as the hub last said it (`limits.list` when the pane started, a
    /// `message_too_long` refusal's `max`); none until it did. The page gets it as
    /// `chat.limits` and says, beside the box, when the message typed is longer. The hub reads
    /// it again at every send: its refusal is the last word.
    draft_max: Option<u64>,
}

/// The limit registry's row of the most characters a message may have (plan/18).
pub const DRAFT_MAX: &str = "chat.draftMax";

/// The page's envelope (never posted to it; the window takes it) saying the chat was handed
/// over: `{chat, from}`, the new chat to show.
pub const HANDED_OVER: &str = "chat.handedOver";

/// The page's envelope (never posted to it; the window takes it) asking for a chat to be shown:
/// `{chat}`, opened again first when it is closed (a handed-over chat's note, "Sohbeti aç": the
/// one it took the work over from).
pub const OPEN_CHAT: &str = "chat.openChat";

/// The page's envelope (never posted to it; the window takes it) with an MCP sign-in page to
/// open in the default browser: `{url}`, the hub's answer to the card's "Giriş yap". The page
/// never has the address.
pub const OPEN_SIGN_IN: &str = "chat.openSignIn";

/// The sign-in page an [`OPEN_SIGN_IN`] envelope asks to open, as [`link_to_open`] takes one
/// (`http` or `https`, one line, at most [`LINK_MAX`] characters), with its host; none for
/// anything else.
pub fn sign_in_to_open(env: &Envelope) -> Option<(String, String)> {
    if env.t != OPEN_SIGN_IN {
        return None;
    }
    let link = Envelope::event("link.open", env.b.clone());
    let url = link_to_open(&link)?;
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    let host = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    (!host.is_empty()).then_some((url, host))
}

/// The accounts v2's page offers to hand the chat to (its account pill's menu, "Başka hesapla" on
/// a limit): `accounts.list`'s but the chat's own, one signed out and one at its usage limit
/// (`limit`: it could not go on either; v2's menu has no way to show one that cannot be
/// picked), as `{id, name, color, noCredit: false}`.
pub fn page_accounts(rows: &[Value], own: &str) -> Value {
    rows.iter()
        .filter(|a| a["signedIn"] != json!(false) && a["limit"] != json!(true))
        .filter_map(|a| {
            let id = a["id"].as_str().filter(|id| !id.is_empty() && *id != own)?;
            let name = a["label"].as_str().filter(|l| !l.is_empty()).unwrap_or(id);
            let tool = a["tool"]
                .as_str()
                .unwrap_or_else(|| id.split(['-', '_', ':', '.']).next().unwrap_or(id));
            let mut row = json!({ "id": id, "name": name, "noCredit": false });
            if tool == "claude" {
                row["color"] = json!(CLAUDE_COLOR);
            }
            Some(row)
        })
        .collect()
}

/// Claude's colour (v2's `TOOL_COLORS.claude`).
pub const CLAUDE_COLOR: &str = "#d97757";

/// The agents' colours, design/tokens.css's `--a1`…`--a8` (its dark theme's).
const AGENT_COLORS: [&str; 8] = [
    "#a993ff", "#36cfb8", "#72adff", "#f27bba", "#a6da52", "#e5c266", "#9299ff", "#5fd1e7",
];

/// A chat's agent's own colour (its avatar in the list and on its page), from its key, which a
/// rename keeps: the hub numbers its chats ("hub:3"), so the ones after each other differ; a key
/// of another shape is hashed.
pub fn agent_color(chat: &str) -> &'static str {
    let digits = chat.trim_end_matches(|c: char| !c.is_ascii_digit());
    let digits = &digits[digits.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
    let n = match digits.parse::<u64>() {
        Ok(n) if !digits.is_empty() => n.wrapping_sub(1),
        _ => chat.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        }),
    };
    AGENT_COLORS[(n % AGENT_COLORS.len() as u64) as usize]
}
/// Claude's logo (`assets/tools/claude.svg`, as v2's `media/tools/claude.svg`).
pub const CLAUDE_SVG: &str = include_str!("../assets/tools/claude.svg");

/// The chat's header as v2's page reads it (and `restartable` for a failed one). v2's page
/// reads `options`, `peers`, `queued` and
/// `commands` as arrays and `account` as an object (`{id, tool, label}`) without checking;
/// faustiand's header is `{nickname, state, cwd, account: "<id>"}`. What is missing is filled
/// in, an account id becomes that object (a Claude one with its `color` and `logoSvg`); a
/// header that has them keeps them.
pub fn page_meta(meta: &Value) -> Value {
    let mut out = match meta {
        Value::Object(o) => o.clone(),
        _ => Default::default(),
    };
    for k in ["options", "peers", "queued", "commands"] {
        if !out.get(k).is_some_and(Value::is_array) {
            out.insert(k.into(), Value::Array(vec![]));
        }
    }
    let account = match out.get("account") {
        Some(Value::Object(_)) => None,
        Some(Value::String(id)) => {
            // An account id starts with its tool ("claude", "claude-2", "codex:work").
            let tool = id.split(['-', '_', ':', '.']).next().unwrap_or(id);
            let mut a = json!({ "id": id, "tool": tool, "label": id });
            // The tool's mark: the bar's account pill and the agent's avatar draw it.
            if tool == "claude" {
                a["color"] = json!(CLAUDE_COLOR);
                a["logoSvg"] = json!(CLAUDE_SVG);
            }
            Some(a)
        }
        _ => Some(json!({ "id": "", "tool": "", "label": "" })),
    };
    if let Some(a) = account {
        out.insert("account".into(), a);
    }
    if let Some(Value::Array(rows)) = out.get_mut("options") {
        for row in rows.iter_mut() {
            hold_back_automatic(row);
            option_words(row);
        }
    }
    // faustiand's `outcome` (with `resetsAt` on a limit): v2's page draws an interrupted or
    // limited chat's last line from `{key, text}` ("Yarım kaldı" with "Devam et", "Limit doldu ·
    // 07:00'de açılır").
    // A v2 header's (the replay's) is `{key, text}` already.
    if let Some(key) = out
        .get("outcome")
        .and_then(Value::as_str)
        .map(str::to_string)
    {
        let at = out.get("resetsAt").and_then(Value::as_i64);
        let text = outcome::words(&key, at, Timestamp::now(), &TimeZone::system());
        out.insert("outcome".into(), json!({ "key": key, "text": text }));
    }
    // No other account to hand the chat to yet: v2 offers "Başka hesapla" on a limit only when
    // `accounts` has one.
    out.insert("accounts".into(), Value::Array(vec![]));
    // A failed chat's agent can be started again (faustiand's `chat.restart`): v2's bar offers
    // "Yeniden başlat" when `restartable`.
    if !out.contains_key("restartable") {
        let failed = out.get("state").and_then(Value::as_str) == Some("failed");
        out.insert("restartable".into(), json!(failed));
    }
    // A waiting message's ↑ (faustiand's `chat.steer`): v2's page draws it where `steerable`
    // says so, which is while a turn runs on an agent that takes messages into it (`canSteer`).
    // A held one (the first `held` of them: they waited when the hub ended, and go only when
    // the user says) has it always: with no turn running the hub sends it at once. One with
    // attachments (`queuedAttachments`, a count each) has none while a turn runs: the hub does
    // not take it into the turn, it goes in a turn of its own; nor has one the hub says it does
    // not take (`queuedSteerable` false: another agent's of the team, `queuedFrom`).
    if !out.contains_key("steerable") {
        let busy = matches!(
            out.get("state").and_then(Value::as_str),
            Some("running" | "permission")
        );
        let can = busy && out.get("canSteer").and_then(Value::as_bool) == Some(true);
        let n = out["queued"].as_array().map_or(0, Vec::len);
        let held = out.get("held").and_then(Value::as_u64).unwrap_or(0) as usize;
        let counts = out.get("queuedAttachments").cloned().unwrap_or(Value::Null);
        let attached = |i: usize| counts[i].as_u64().unwrap_or(0) > 0;
        let taken = out.get("queuedSteerable").cloned().unwrap_or(Value::Null);
        let refused = |i: usize| taken[i] == false;
        let ups: Vec<bool> = (0..n)
            .map(|i| (can && !attached(i) && !refused(i)) || i < held)
            .collect();
        out.insert("steerable".into(), json!(ups));
    }
    Value::Object(out)
}

/// The reasoning effort's row (`category` "thought_level") with its levels in the user's
/// language, and the model's ("model") with its default so named: the agent names them in
/// English ("High", "Default (recommended)"); the chip and the menu draw the names, the values
/// stay what the agent is set with.
fn option_words(row: &mut Value) {
    let name_of: fn(outcome::Lang, &str, &str) -> String = match row["category"].as_str() {
        Some("thought_level") => crate::notice::effort_name,
        Some("model") => crate::notice::model_name,
        _ => return,
    };
    let lang = outcome::language();
    let say = |value: &Value, name: &Value| {
        let value = value.as_str().unwrap_or("");
        json!(name_of(lang, value, name.as_str().unwrap_or(value)))
    };
    let current = say(&row["current"], &row["currentName"]);
    row["currentName"] = current;
    if let Some(Value::Array(choices)) = row.get_mut("choices") {
        for c in choices.iter_mut() {
            let name = say(&c["value"], &c["name"]);
            c["name"] = name;
        }
    }
}

/// The page's menu offers only the choices that ask: one faustiand marks `automatic` (it lets
/// the agent act without asking, and the hub sets it only when confirmed) needs a confirmation
/// this page cannot ask yet. The current one stays, so its name is drawn.
fn hold_back_automatic(row: &mut Value) {
    let current = row["current"].as_str().unwrap_or("").to_string();
    if let Some(Value::Array(choices)) = row.get_mut("choices") {
        choices.retain(|c| c["automatic"] != true || c["value"] == current.as_str());
    }
}

/// The longest web address opened from the page.
pub const LINK_MAX: usize = 2048;

/// The web address the page's `link.open {url, where}` asks to open in the default browser
/// (v2's link menu, "Tarayıcıda aç"): only `http` and `https`, one line, at most [`LINK_MAX`]
/// characters; none for anything else, so no other scheme (`file:`, `javascript:`, an app's own)
/// is handed to the system, whatever the bridge let through. The window opens it; the pane has
/// nothing to do with it.
pub fn link_to_open(env: &Envelope) -> Option<String> {
    if env.t != "link.open" {
        return None;
    }
    let url = env.b.as_ref()?.get("url")?.as_str()?.trim();
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let web = lower.starts_with("http://") || lower.starts_with("https://");
    let host = url.split_once("://").map_or("", |(_, rest)| rest);
    let clean = !url.chars().any(|c| c.is_whitespace() || c.is_control());
    (web && clean && !host.is_empty() && url.chars().count() <= LINK_MAX).then(|| url.to_string())
}

/// How much of a tool call's input or output v2's page shows (its `ioBox`, in UTF-16 units):
/// past it, it cuts and adds "\n…".
pub const IO_SHOWN: usize = 20_000;

/// A tool call's output as v2's page should get it: one the hub cut (faustiand ends it with
/// "\n… (N more characters)") and is still longer than v2 shows has its text shortened, not its
/// note, so the page's own cut does not take how much more there was away.
pub fn page_output(output: &str) -> String {
    let len = |s: &str| s.encode_utf16().count();
    if len(output) <= IO_SHOWN {
        return output.to_string();
    }
    let Some(at) = output.rfind("\n… (") else {
        return output.to_string();
    };
    let note = &output[at..];
    if !note.ends_with(" more characters)") {
        return output.to_string();
    }
    let room = IO_SHOWN.saturating_sub(len(note));
    let mut used = 0;
    let end = output[..at]
        .char_indices()
        .find(|(_, c)| {
            used += c.len_utf16();
            used > room
        })
        .map_or(at, |(i, _)| i);
    format!("{}{note}", &output[..end])
}

/// A tool call, plan, sub-agent or thought with every field v2's page reads to draw it (its
/// `toolHtml`, `subagentHtml` and `paint`): one it reads without a check (`item.diffs.length`,
/// `item.entries.map`) would throw and stop the page drawing the rest. A plan in ACP's shape
/// (`entries: [{content, status}]`) gets v2's (`[{text, done}]`); a diff without its new text
/// is left out.
fn filled_in(item: &Value) -> Value {
    let mut out = item.as_object().cloned().unwrap_or_default();
    let text = |out: &mut Map<String, Value>, k: &str| {
        if !out.get(k).is_some_and(Value::is_string) {
            out.insert(k.into(), json!(""));
        }
    };
    let list = |out: &Map<String, Value>, k: &str| -> Vec<Value> {
        out.get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    match item["kind"].as_str().unwrap_or("") {
        "tool" => {
            for k in ["title", "toolKind", "status", "input", "note", "output"] {
                text(&mut out, k);
            }
            let locations: Vec<Value> = list(&out, "locations")
                .into_iter()
                .filter(|l| l["path"].is_string())
                .collect();
            let diffs: Vec<Value> = list(&out, "diffs")
                .into_iter()
                .filter(|d| d["path"].is_string() && d["newText"].is_string())
                .collect();
            out.insert("locations".into(), Value::Array(locations));
            out.insert("diffs".into(), Value::Array(diffs));
            let output = page_output(out["output"].as_str().unwrap_or(""));
            out.insert("output".into(), json!(output));
        }
        "plan" => {
            let entries: Vec<Value> = list(&out, "entries")
                .into_iter()
                .filter_map(|e| {
                    let text = e["text"].as_str().or(e["content"].as_str())?;
                    let done = e["done"] == true || e["status"] == "completed";
                    Some(json!({ "text": text, "done": done }))
                })
                .collect();
            out.insert("entries".into(), Value::Array(entries));
        }
        "subagent" => {
            for k in ["title", "agentType", "state", "prompt", "report"] {
                text(&mut out, k);
            }
            let tools: Vec<Value> = list(&out, "tools")
                .iter()
                .map(|t| {
                    let mut t = t.clone();
                    t["kind"] = json!("tool");
                    filled_in(&t)
                })
                .collect();
            out.insert("tools".into(), Value::Array(tools));
        }
        _ => text(&mut out, "text"),
    }
    Value::Object(out)
}

/// v2's strings for an option kind (v2's `PERMISSION_LABELS`).
fn option_key(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "allow_once" => "allowOnce",
        "allow_always" => "allowAlways",
        "reject_once" => "rejectOnce",
        "reject_always" => "rejectAlways",
        _ => return None,
    })
}

/// An item as v2's page reads it. A notice of the hub's is said in the user's language
/// ([`crate::notice`]). Of the others only a permission question changes: faustiand's is
/// `{title, options: [{id, name, kind}], state: open|decided|cancelled, chosenId, decision: <kind>,
/// decidedBy}`; v2's page draws each option's `label` (or the string `key` names) and, once
/// `decision` is set, "Decision: <decision>" instead of the buttons. So each option gets
/// `label` (its name) and, when its kind is the only one of that kind, v2's `key`; a decided
/// question's `decision` becomes the chosen option's label (`decisionKey` its key), a cancelled
/// one's "Stopped." (`stopCancelled`), an open one's none. A v2 item (no `state`) keeps what
/// it has.
pub fn page_item(item: &Value) -> Value {
    match item["kind"].as_str() {
        Some("permission") => {}
        Some("tool" | "plan" | "subagent" | "thought") => return filled_in(item),
        Some("notice") => return crate::notice::for_page(item),
        Some("user") => return crate::notice::labelled(item),
        Some("balance") => return crate::notice::balance_card(item),
        _ => return item.clone(),
    }
    let mut out = item.as_object().cloned().unwrap_or_default();
    // b3's reach question ([`crate::reach`]): its head, what with and its answers in the user's
    // words; the hub's English title only when its `op` is not known here.
    let reach = item["code"] == crate::reach::CODE;
    // dvvkc0's more-items question ([`crate::more`]) is drawn as that card: its head and its
    // answers in the user's words, and the reach card's line when no one answered.
    let more = item["code"] == crate::more::CODE;
    // 0zx3k0's limit question ([`crate::limit`]) is drawn as the more-items card too.
    let limit = item["code"] == crate::limit::CODE;
    let lang = outcome::language();
    let asks = match (more, limit) {
        (true, _) => crate::more::ask(lang, &item["args"]),
        (_, true) => crate::limit::ask(lang, &item["args"]),
        _ => None,
    };
    if let Some(ask) = asks {
        out.insert("ask".into(), json!(ask));
        out.insert("title".into(), json!(""));
    }
    if reach {
        if let Some(ask) = crate::reach::ask(lang, &item["args"]) {
            out.insert("ask".into(), json!(ask));
            out.insert("title".into(), json!(""));
        }
        if let Some(detail) = crate::reach::detail(&item["args"]) {
            out.insert("detail".into(), json!(detail));
        }
        // "Sohbeti aç": the chat that asks, shown (`chat.openFrom`), to see who it is first.
        if item["args"]["from"].as_str().is_some_and(|f| !f.is_empty()) {
            out.insert("openFrom".into(), json!(true));
        }
    }
    let mut options: Vec<Value> = item["options"].as_array().cloned().unwrap_or_default();
    let kinds: Vec<String> = options
        .iter()
        .map(|o| o["kind"].as_str().unwrap_or("").to_string())
        .collect();
    for o in options.iter_mut() {
        let Some(o) = o.as_object_mut() else { continue };
        if !o.contains_key("label") {
            let name = o.get("name").or(o.get("id")).cloned().unwrap_or(json!(""));
            o.insert("label".into(), name);
        }
        let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
        let words = match (reach, more, limit) {
            (true, _, _) => crate::reach::answer(lang, kind),
            (_, true, _) => crate::more::answer(lang, kind),
            (_, _, true) => crate::limit::answer(lang, kind),
            _ => None,
        };
        if let Some(words) = words {
            o.insert("label".into(), json!(words));
            o.remove("key");
            continue;
        }
        let alone = kinds.iter().filter(|k| *k == kind).count() == 1;
        if let (false, true, Some(key)) = (o.contains_key("key"), alone, option_key(kind)) {
            o.insert("key".into(), json!(key));
        }
    }
    let (decision, key) = match item["state"].as_str() {
        None => (None, None),
        // Answered by the chat's automatic approval: v2's "Otomatik onaylandı".
        Some("decided") if item["decidedBy"] == "auto" => {
            let said = match lang {
                outcome::Lang::Tr => "Otomatik onaylandı",
                outcome::Lang::En => "Approved automatically",
            };
            (Some(json!(said)), Some(json!("autoApproved")))
        }
        Some("decided") => {
            let chosen = options.iter().find(|o| o["id"] == item["chosenId"]);
            let label = chosen
                .map(|o| o["label"].clone())
                .or_else(|| item.get("chosenId").cloned())
                .unwrap_or(json!(""));
            (Some(label), chosen.and_then(|o| o.get("key").cloned()))
        }
        // A reach question no one answered, or one whose chat was closed: why it is closed,
        // with no buttons.
        Some(state @ ("expired" | "cancelled")) if reach || more || limit => {
            let by = item["decidedBy"].as_str().unwrap_or("timeout");
            let said = match (more, limit) {
                (true, _) => crate::more::closed(lang, state, by),
                (_, true) => crate::limit::closed(lang, state, by),
                _ => crate::reach::closed(lang, state, by),
            };
            (Some(json!(said)), None)
        }
        Some("cancelled") => (Some(json!("Stopped.")), Some(json!("stopCancelled"))),
        Some(_) => (Some(Value::Null), None),
    };
    if let Some(d) = decision {
        out.insert("decision".into(), d);
        match key {
            Some(k) => out.insert("decisionKey".into(), k),
            None => out.remove("decisionKey"),
        };
    }
    out.insert("options".into(), Value::Array(options));
    Value::Object(out)
}

/// Whether the chat failed before its agent ever started, for a computer that still lacks
/// something it needs or an account that is not signed in: its last item is the hub's
/// `setup_needed` or `sign_in_needed` notice and nothing but the user's messages and notices
/// came before it.
fn waits_for_setup(m: &ChatModel) -> bool {
    m.meta["state"] == "failed"
        && m.above() == 0
        && m.items()
            .last()
            .is_some_and(|i| matches!(i["code"].as_str(), Some("setup_needed" | "sign_in_needed")))
        && m.items()
            .all(|i| matches!(i["kind"].as_str(), Some("user" | "notice")))
}

/// [`HANDED_OVER`] for the window (not the page's, so not checked against its rows).
fn handed_over(b: Value) -> Out {
    Out::Page(Envelope::event(HANDED_OVER, Some(b)))
}

/// The name of a picture pasted from the clipboard ([`ChatPane::pasted`]), as WebKit names one
/// it gives a page.
const PASTED: &str = "image.png";

fn post(env: Envelope) -> Out {
    debug_assert!(
        check_host(&env).is_ok(),
        "{}: {:?}",
        env.t,
        check_host(&env)
    );
    Out::Page(env)
}

impl ChatPane {
    /// A call on the waiting message at the page's `index`, with its text when the chat is drawn.
    fn queued_call(&self, op: &'static str, b: &Value) -> Vec<Out> {
        let Some(index) = b["index"].as_u64() else {
            return vec![];
        };
        let mut args = json!({ "chat": self.chat, "index": index });
        let text = self
            .model
            .as_ref()
            .and_then(|m| m.meta["queued"][index as usize].as_str());
        if let Some(t) = text {
            args["text"] = json!(t);
        }
        vec![Out::Hub(Call {
            op,
            args,
            tag: None,
        })]
    }

    pub fn new(chat: &str) -> Self {
        Self {
            chat: chat.to_string(),
            model: None,
            page_waiting: false,
            page_ready: false,
            paging: Vec::new(),
            next_tag: 1,
            accounts: Vec::new(),
            accounts_read: false,
            pick: false,
            reveal: None,
            attachments: Attachments::default(),
            sending: Vec::new(),
            drafts: None,
            views: None,
            draft_max: None,
        }
    }

    /// The pane keeps where the chat's page is scrolled to and what it opened in `views`
    /// ([`crate::views`]): what the page sends as `chat.view`; the next page of the chat gets it
    /// in its first full update and is put back there.
    pub fn keeping_views(mut self, views: Option<Views>) -> Self {
        self.views = views;
        self
    }

    /// The pane keeps the chat's half-typed message in `drafts` ([`crate::drafts`]): what the
    /// page sends as `chat.draft`, until it is sent; the next page of the chat gets it back.
    pub fn keeping_drafts(mut self, drafts: Option<Drafts>) -> Self {
        self.drafts = drafts;
        self
    }

    /// Keeps `text` as the chat's draft (empty: none). A folder that cannot be written to is
    /// no error to the user: the page still has it.
    fn keep_draft(&self, text: &str) {
        if let Some(d) = &self.drafts {
            let _ = d.keep(&self.chat, text);
        }
    }

    pub fn chat(&self) -> &str {
        &self.chat
    }

    pub fn model(&self) -> Option<&ChatModel> {
        self.model.as_ref()
    }

    /// The first calls: open the chat, read the accounts it can be handed to, and read
    /// chat.draftMax (the most characters a message may have, said on the page while it is
    /// typed past).
    pub fn start(&mut self) -> Vec<Out> {
        vec![
            self.subscribe(),
            Out::Hub(Call {
                op: "accounts.list",
                args: json!({}),
                tag: None,
            }),
            Out::Hub(Call {
                op: "limits.list",
                args: json!({ "key": DRAFT_MAX }),
                tag: None,
            }),
        ]
    }

    /// `chat.limits {draftMax}` for the page, once it is ready and the limit is known.
    fn limits_for_page(&self) -> Option<Out> {
        let most = self.draft_max.filter(|_| self.page_ready)?;
        Some(post(Envelope::event(
            "chat.limits",
            Some(json!({ "draftMax": most })),
        )))
    }

    /// chat.draftMax is now `most`: the page told when it changed.
    fn draft_max_is(&mut self, most: Option<u64>) -> Option<Out> {
        let most = most.filter(|m| (1..=1_000_000).contains(m))?;
        if self.draft_max == Some(most) {
            return None;
        }
        self.draft_max = Some(most);
        self.limits_for_page()
    }

    /// Whether the page offers `account` to hand the chat to ([`page_accounts`]).
    fn offers(&self, account: &str) -> bool {
        let own = self
            .model
            .as_ref()
            .map_or("", |m| m.meta["account"].as_str().unwrap_or(""));
        page_accounts(&self.accounts, own)
            .as_array()
            .is_some_and(|a| a.iter().any(|r| r["id"] == account))
    }

    /// The chat's header for the page: [`page_meta`], with the accounts it can be handed to.
    /// A chat that never started because something is not installed yet or its account is not
    /// signed in offers nothing but its notice (the step's command, then send again): no "Yarım
    /// kaldı · Devam et", no "Yeniden başlat".
    fn meta_for_page(&self, meta: &Value) -> Value {
        let mut out = page_meta(meta);
        // The agent's own colour, as the shell's list draws its avatar.
        out["agentColor"] = json!(agent_color(&self.chat));
        let own = meta["account"].as_str().unwrap_or("");
        out["accounts"] = page_accounts(&self.accounts, own);
        if let (Some(m), Some(o)) = (&self.model, out.as_object_mut())
            && waits_for_setup(m)
        {
            o.remove("outcome");
            o.insert("restartable".into(), json!(false));
        }
        out
    }

    /// The shell's "Devret", "Başka hesapla" on a row stopped by its limit, or the history's
    /// "Başka hesapla devam et": the page opens its account menu (its pill's, the same one the
    /// user picks from on the page) once, when it next draws the chat with the accounts read.
    /// Nothing is handed over until the user picks an account there.
    pub fn pick_account(&mut self) -> Vec<Out> {
        self.pick = true;
        self.partial(&[]).into_iter().collect()
    }

    /// A file row of the shell's right panel was clicked: the page shows the card of item `id`
    /// (the file's last change), scrolled to and focused, once (drawing earlier items when it
    /// is above those drawn).
    pub fn reveal(&mut self, id: &str) -> Vec<Out> {
        self.reveal = Some(id.to_string());
        self.partial(&[]).into_iter().collect()
    }

    /// Paths picked with the page's "+" (the host's file picker after `attach.pick`), each with
    /// what is there ([`crate::attach::found`]): the files kept by their path for the next
    /// message, the page told (`attach.added`, with why one was not taken). Nothing picked
    /// (the picker closed) tells the page nothing.
    pub fn picked(&mut self, files: &[(String, crate::attach::Found)]) -> Vec<Out> {
        self.attachments
            .add_paths(files)
            .map(Out::Page)
            .into_iter()
            .collect()
    }

    /// The page's `clip.readFiles` request (a paste that gave the page no file: WebKitGTK gives
    /// it no picture) answered with what the host read off the clipboard after the user's paste
    /// key: the picture kept for the next message as pasted bytes
    /// ([`crate::attach::Attachments::add_bytes`]), `{files: [{name, mime, size, token}]}`;
    /// `{files: []}` when there was no picture. Refused with the host's code (no paste key:
    /// `clip_no_paste_key`) or the limits' (`attachment_too_large` and the like), in the error's
    /// message as `attach.begin`'s.
    pub fn pasted(&mut self, req: &Envelope, got: Result<Option<Vec<u8>>, &str>) -> Vec<Out> {
        let files = match got {
            Ok(None) => Ok(vec![]),
            Ok(Some(png)) => self
                .attachments
                .add_bytes(PASTED, "image/png", &png)
                .map(|file| vec![file])
                .map_err(crate::attach::Refused::code),
            Err(code) => Err(code),
        };
        vec![post(match files {
            Ok(files) => Envelope::reply_ok(req, &req.t, Some(json!({ "files": files }))),
            Err(code) => Envelope::reply_err(req, ErrorCode::Denied, Some(code)),
        })]
    }

    /// What this update asks of the page once (`pickAccount`, `revealItem`), and the asks used
    /// up.
    fn take_once(&mut self) -> Vec<(&'static str, Value)> {
        let mut out = Vec::new();
        if !self.page_ready || self.model.is_none() {
            return out;
        }
        if self.pick && self.accounts_read {
            self.pick = false;
            out.push(("pickAccount", json!(true)));
        }
        if let Some(id) = self.reveal.take() {
            out.push(("revealItem", json!(id)));
        }
        out
    }

    fn subscribe(&self) -> Out {
        Out::Hub(Call {
            op: "chat.subscribe",
            args: json!({ "chat": self.chat, "tail": TAIL, "form": "full" }),
            tag: None,
        })
    }

    /// The page's `sys.ready` (`fa_island_proto::Inbound::Ready`): it can take the chat now.
    /// A page made again (its island reloaded) says it again and gets the whole chat again.
    /// The draft kept on disk goes back in the message box (v2 puts it there only when the box
    /// is empty: what the page itself kept, a frozen page's draft, comes first).
    pub fn on_page_ready(&mut self) -> Vec<Out> {
        self.page_ready = true;
        self.page_waiting = true;
        let mut out = self.flush_full();
        out.extend(self.limits_for_page());
        if let Some(text) = self.drafts.as_ref().and_then(|d| d.load(&self.chat)) {
            out.push(post(Envelope::event(
                "chat.draft",
                Some(json!({ "text": text })),
            )));
        }
        out
    }

    /// The page is gone (its island frozen or closed). Until a new page says `sys.ready`, the
    /// pane keeps following the chat (deltas go into the model) and posts nothing; the new
    /// page then gets the whole chat in one full update, with no new subscription. An earlier
    /// page asked for by the old page is dropped when it comes (its request was that page's).
    pub fn on_page_gone(&mut self) {
        self.page_ready = false;
        self.page_waiting = false;
        self.paging
            .retain(|(_, p)| !matches!(p, Paging::Earlier(_)));
    }

    fn flush_full(&mut self) -> Vec<Out> {
        if !self.page_waiting {
            return vec![];
        }
        if self.model.is_none() {
            return vec![];
        }
        let once = self.take_once();
        let Some(m) = &self.model else {
            return vec![];
        };
        self.page_waiting = false;
        let items: Vec<Value> = m.items().map(page_item).collect();
        let order = m.order();
        let chunks: Vec<&[Value]> = if items.is_empty() {
            vec![&[]]
        } else {
            items.chunks(CHUNK).collect()
        };
        let last = chunks.len() - 1;
        chunks
            .into_iter()
            .enumerate()
            .map(|(i, chunk)| {
                // The page draws on the full update, so it comes last, with every item held.
                let mut meta = self.meta_for_page(&m.meta);
                if i == last {
                    for (k, v) in &once {
                        meta[*k] = v.clone();
                    }
                }
                let mut b =
                    json!({ "meta": meta, "order": order, "items": chunk, "full": i == last });
                // Where this chat's last page was: a new page draws from there (v2 reads it only
                // on its first full update).
                if let Some(view) = self
                    .views
                    .as_ref()
                    .filter(|_| i == last)
                    .and_then(|v| v.get(&self.chat))
                {
                    b["view"] = view;
                }
                post(Envelope::event("chat.update", Some(b)))
            })
            .collect()
    }

    fn partial(&mut self, ids: &[String]) -> Option<Out> {
        // No page, or one not ready yet: its full update will carry these.
        if !self.page_ready {
            return None;
        }
        let once = self.take_once();
        let m = self.model.as_ref()?;
        let items: Vec<Value> = ids
            .iter()
            .filter_map(|id| m.by_id(id))
            .map(page_item)
            .collect();
        let mut meta = self.meta_for_page(&m.meta);
        for (k, v) in once {
            meta[k] = v;
        }
        let b = json!({ "meta": meta, "order": m.order(), "items": items, "full": false });
        Some(post(Envelope::event("chat.update", Some(b))))
    }

    /// A page → host envelope the island bridge let through (`Inbound::App`).
    pub fn on_page(&mut self, env: &Envelope) -> Vec<Out> {
        let b = env.b.as_ref().unwrap_or(&Value::Null);
        match env.t.as_str() {
            "chat.send" => {
                let text = b["text"].as_str().unwrap_or("");
                if text.trim().is_empty() {
                    return vec![];
                }
                // Sent: no longer a draft, even if the app ends before the page says so.
                self.keep_draft("");
                let tokens: Vec<&str> = b["attachments"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let images = self.attachments.take(&tokens);
                // The others whole were taken off the page.
                self.attachments.drop_ended();
                let mut args = json!({
                    "chat": self.chat,
                    "text": text,
                    // queue: wait for the running turn; steer: join it when the agent can take it in.
                    "queue": b["mode"] != "steer",
                });
                // A refusal (the text longer than chat.draftMax, an image of a type or a size the
                // hub will not take) brings the text back to the message box, whole.
                if !images.is_empty() {
                    args["attachments"] = Value::Array(images);
                }
                let tag = self.next_tag;
                self.next_tag += 1;
                self.sending.push((tag, text.to_string()));
                if self.sending.len() > 16 {
                    self.sending.remove(0);
                }
                vec![Out::Hub(Call {
                    op: "chat.send",
                    args,
                    tag: Some(tag),
                })]
            }
            // An image taken off the page before its message went.
            "attach.cancel" => {
                self.attachments.cancel(b["token"].as_str().unwrap_or(""));
                vec![]
            }
            "attach.begin" | "attach.chunk" | "attach.end" if env.is_request() => {
                self.attachments.answer(env).map(post).into_iter().collect()
            }
            "chat.cancel" => vec![Out::Hub(Call {
                op: "chat.stop",
                args: json!({ "chat": self.chat }),
                tag: None,
            })],
            "chat.fetchEarlier" if env.is_request() => self.fetch_earlier(env, b),
            // A setting picked in the bar's menus (the model, the work mode).
            "chat.option" => match (b["key"].as_str(), b["value"].as_str()) {
                (Some(option), Some(value)) => vec![Out::Hub(Call {
                    op: "chat.option",
                    args: json!({ "chat": self.chat, "option": option, "value": value }),
                    tag: None,
                })],
                _ => vec![],
            },
            // Faustian's "İzinleri otomatik onayla" in the work mode menu (`chat.autoApprove`):
            // on only as the page confirmed it with the user, which the hub checks again.
            "chat.autoApprove" => match b["on"].as_bool() {
                Some(on) => {
                    let mut args = json!({ "chat": self.chat, "on": on });
                    if on && b["confirmed"] == "yes" {
                        args["confirmed"] = json!("yes");
                    }
                    vec![Out::Hub(Call {
                        op: "chat.autoApprove",
                        args,
                        tag: None,
                    })]
                }
                None => vec![],
            },
            "chat.decide" => match (b["item"].as_str(), b["option"].as_str()) {
                (Some(item), Some(option)) => vec![Out::Hub(Call {
                    op: "permission.answer",
                    args: json!({ "chat": self.chat, "item": item, "option": option }),
                    tag: None,
                })],
                _ => vec![],
            },
            // An MCP sign-in card's "Giriş yap" (accept) or "Geç": the hub answers the first
            // with the page's address, which the window opens ([`OPEN_SIGN_IN`]).
            "chat.signin" => match (b["item"].as_str(), b["accept"].as_bool()) {
                (Some(item), Some(accept)) => vec![Out::Hub(Call {
                    op: "chat.signin",
                    args: json!({ "chat": self.chat, "item": item, "accept": accept }),
                    tag: None,
                })],
                _ => vec![],
            },
            // The composer's ↻: the agent reconnects its MCP servers (a message of Faustian's
            // own that waits for a running turn).
            "chat.mcpRefresh" => vec![Out::Hub(Call {
                op: "chat.mcpRefresh",
                args: json!({ "chat": self.chat }),
                tag: None,
            })],
            // "Yeniden başlat" on a failed chat: its agent starts again, the chat goes on.
            "chat.restart" => vec![Out::Hub(Call {
                op: "chat.restart",
                args: json!({ "chat": self.chat }),
                tag: None,
            })],
            // The note of a chat handed over to this one: its "Sohbeti aç" shows the chat it took
            // the work over from (closed by then, so opened again).
            "chat.openHandedFrom" => self
                .model
                .as_ref()
                .and_then(|m| m.meta["handedFrom"]["chat"].as_str())
                .map(|chat| {
                    let b = json!({ "chat": chat });
                    Out::Page(Envelope::event(OPEN_CHAT, Some(b)))
                })
                .into_iter()
                .collect(),
            // A reach card's "Sohbeti aç": the chat that asks to reach this one, shown (opened
            // again first when it is closed). Only a reach card's, by its own `from`.
            "chat.openFrom" => self
                .model
                .as_ref()
                .and_then(|m| b["item"].as_str().and_then(|id| m.by_id(id)))
                .filter(|it| it["code"] == crate::reach::CODE)
                .and_then(|it| it["args"]["from"].as_str().filter(|f| !f.is_empty()))
                .map(|chat| {
                    let b = json!({ "chat": chat });
                    Out::Page(Envelope::event(OPEN_CHAT, Some(b)))
                })
                .into_iter()
                .collect(),
            // A waiting message's ✕: taken back; its ↑: sent into the running turn. Each with
            // its text, so one sent meanwhile is not taken in its stead.
            "chat.unqueue" => self.queued_call("chat.unqueue", b),
            "chat.steerQueued" => self.queued_call("chat.steer", b),
            // The account pill's menu and a limit's "Başka hesapla": the chat goes on with the
            // account the user picked there (none picked: nothing).
            "chat.handover" => match b["account"].as_str().filter(|a| self.offers(a)) {
                Some(account) => vec![Out::Hub(Call {
                    op: "chat.handover",
                    args: json!({ "chat": self.chat, "account": account }),
                    tag: None,
                })],
                None => vec![],
            },
            // A balance card's "Ücretsiz modelle devam et": the free model the card names goes
            // on, and the message the turn failed on goes again (the hub's chat.balanceFree).
            "chat.balanceFree" => match b["item"].as_str() {
                Some(item) => vec![Out::Hub(Call {
                    op: "chat.balanceFree",
                    args: json!({ "chat": self.chat, "item": item }),
                    tag: None,
                })],
                None => vec![],
            },
            // The account picked from a balance card's "Başka hesap seç": the chat goes on with
            // it, as from the account pill's menu, which answers the card (state other).
            "chat.balanceOther" => match b["account"].as_str().filter(|a| self.offers(a)) {
                Some(account) => vec![Out::Hub(Call {
                    op: "chat.handover",
                    args: json!({ "chat": self.chat, "account": account }),
                    tag: None,
                })],
                None => vec![],
            },
            // What is in the message box, kept on disk.
            "chat.draft" => {
                if let Some(text) = b["text"].as_str() {
                    self.keep_draft(text);
                }
                vec![]
            }
            // Where the page is scrolled to, what it opened: kept for its next page.
            "chat.view" => {
                if let Some(v) = &self.views {
                    v.keep(&self.chat, b);
                }
                vec![]
            }
            // chat.rendered: nothing for the hub in Ü0.
            _ => vec![],
        }
    }

    fn fetch_earlier(&mut self, env: &Envelope, b: &Value) -> Vec<Out> {
        let before = self
            .model
            .as_ref()
            .and_then(|m| b["before"].as_str().and_then(|id| m.n_of(id)));
        let Some(before) = before else {
            return vec![post(Envelope::reply_ok(
                env,
                "chat.fetchEarlier",
                Some(json!({ "items": [], "earlier": 0 })),
            ))];
        };
        let limit = b["count"].as_u64().unwrap_or(50).clamp(1, 200);
        let args = json!({ "chat": self.chat, "before": before, "limit": limit, "form": "full" });
        vec![self.page_call(args, Paging::Earlier(env.clone()))]
    }

    fn page_call(&mut self, args: Value, why: Paging) -> Out {
        let tag = self.next_tag;
        self.next_tag += 1;
        self.paging.push((tag, why));
        Out::Hub(Call {
            op: "chat.page",
            args,
            tag: Some(tag),
        })
    }

    fn take_paging(&mut self, tag: u32) -> Option<Paging> {
        let at = self.paging.iter().position(|(t, _)| *t == tag)?;
        Some(self.paging.remove(at).1)
    }

    /// `chat.page {around: n}` for each item out of step, unless one is out already.
    fn refetch(&mut self, ns: Vec<u64>) -> Vec<Out> {
        let mut out = Vec::new();
        for n in ns {
            let asked = self
                .paging
                .iter()
                .any(|(_, p)| matches!(p, Paging::Refetch(m) if *m == n));
            if !asked {
                let args = json!({ "chat": self.chat, "around": n, "limit": 1, "form": "full" });
                out.push(self.page_call(args, Paging::Refetch(n)));
            }
        }
        out
    }

    pub fn on_hub(&mut self, input: HubIn) -> Vec<Out> {
        match input {
            HubIn::Page(page) => match ChatModel::from_page(&page) {
                Ok(m) => {
                    self.model = Some(m);
                    // A new subscription (first, or after a reset): the page draws it anew.
                    self.page_waiting = self.page_ready;
                    self.flush_full()
                }
                Err(_) => vec![],
            },
            HubIn::Delta(delta) => {
                let Some(m) = self.model.as_mut() else {
                    return vec![];
                };
                match m.apply(&delta) {
                    Applied::Changed { ids, refetch } => {
                        let mut out = self.refetch(refetch);
                        if !ids.is_empty() || delta.get("meta").is_some() {
                            out.extend(self.partial(&ids));
                        }
                        out
                    }
                    Applied::Resubscribe(_) => {
                        self.model = None;
                        self.paging.retain(|(_, p)| matches!(p, Paging::Earlier(_)));
                        vec![self.subscribe()]
                    }
                }
            }
            HubIn::Paged { tag, page } => match self.take_paging(tag) {
                Some(Paging::Earlier(req)) => self.earlier_came(req, &page),
                Some(Paging::Refetch(_)) => {
                    match self.model.as_mut().map(|m| m.refresh(&page)) {
                        Some(Ok(ids)) => self.partial(&ids).into_iter().collect(),
                        // Another epoch: the deltas say so too and resubscribe.
                        _ => vec![],
                    }
                }
                None => vec![],
            },
            HubIn::Accounts(list) => {
                self.accounts = list["accounts"].as_array().cloned().unwrap_or_default();
                self.accounts_read = true;
                // Drawn already: its header again, now with them.
                self.partial(&[]).into_iter().collect()
            }
            HubIn::Limits(list) => {
                let row = list["limits"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|r| r["key"] == DRAFT_MAX));
                let most = row.and_then(|r| r["parts"][0]["value"].as_u64());
                self.draft_max_is(most).into_iter().collect()
            }
            // "Giriş yap" answered: the page's address goes to the window, not to the page.
            HubIn::SignedIn(done) => match done["url"].as_str() {
                Some(url) => vec![Out::Page(Envelope::event(
                    OPEN_SIGN_IN,
                    Some(json!({ "url": url })),
                ))],
                None => vec![],
            },
            HubIn::HandedOver(done) => vec![handed_over(json!({
                "chat": done["chat"],
                "from": self.chat,
            }))],
            // Back in the message box, before what is typed there (v2's "draft" with prepend).
            HubIn::Unqueued(done) => match done["text"].as_str() {
                Some(text) if !text.is_empty() && done["chat"] == json!(self.chat) => {
                    vec![post(Envelope::event(
                        "chat.draft",
                        Some(json!({ "text": text, "prepend": true })),
                    ))]
                }
                _ => vec![],
            },
            // A balance card's free model the hub did not put on: why, in the page's words,
            // beside the message box (the card still asks).
            HubIn::Failed { op, code, .. } if op == "chat.balanceFree" => {
                let note = crate::notice::balance_free_failed(outcome::language(), code.as_deref());
                vec![post(Envelope::event(
                    "chat.draft",
                    Some(json!({ "text": "", "note": note })),
                ))]
            }
            HubIn::Failed { op, msg, .. } if op == "chat.handover" => {
                vec![handed_over(json!({ "from": self.chat, "error": msg }))]
            }
            HubIn::Refused {
                op,
                tag: Some(tag),
                msg,
                detail,
            } if op == "chat.send" && self.sending.iter().any(|(t, _)| *t == tag) => {
                let why = crate::notice::refused_in(outcome::language(), &detail).unwrap_or(msg);
                // Too long: the limit it was refused by is the one the page says from now on.
                let mut out: Vec<Out> = if detail["code"] == "message_too_long" {
                    self.draft_max_is(detail["args"]["max"].as_u64())
                        .into_iter()
                        .collect()
                } else {
                    Vec::new()
                };
                out.extend(self.sent_back(tag, why));
                out
            }
            // Only the window that started the hub answers cards and sets automatic approval
            // (plan/19): why, beside the box, which keeps what is typed (the card still asks).
            HubIn::Refused { msg, detail, .. } if detail["code"] == "proven_window_only" => {
                let note = crate::notice::refused_in(outcome::language(), &detail).unwrap_or(msg);
                vec![post(Envelope::event(
                    "chat.draft",
                    Some(json!({ "text": "", "note": note })),
                ))]
            }
            HubIn::Refused { op, tag, msg, .. } => self.on_hub(HubIn::Failed {
                op,
                tag,
                msg,
                code: None,
            }),
            HubIn::Failed {
                op,
                tag: Some(tag),
                msg,
                ..
            } if op == "chat.send" && self.sending.iter().any(|(t, _)| *t == tag) => {
                self.sent_back(tag, msg)
            }
            HubIn::Failed { tag, msg, .. } => match tag.and_then(|t| self.take_paging(t)) {
                Some(Paging::Earlier(req)) => vec![post(Envelope::reply_err(
                    &req,
                    ErrorCode::Failed,
                    Some(&msg),
                ))],
                // An item that cannot be fetched again: the whole chat then.
                Some(Paging::Refetch(_)) => {
                    self.model = None;
                    vec![self.subscribe()]
                }
                None => vec![],
            },
        }
    }

    /// A message the hub would not take: its text back to the box, and why (the page says it
    /// beside the box).
    fn sent_back(&mut self, tag: u32, why: String) -> Vec<Out> {
        let at = self
            .sending
            .iter()
            .position(|(t, _)| *t == tag)
            .unwrap_or(0);
        let (_, text) = self.sending.remove(at);
        let note: String = why.chars().take(2000).collect();
        vec![post(Envelope::event(
            "chat.draft",
            Some(json!({ "text": text, "prepend": true, "note": note })),
        ))]
    }

    fn earlier_came(&mut self, req: Envelope, page: &Value) -> Vec<Out> {
        let ids = match self.model.as_mut().map(|m| m.prepend(page)) {
            Some(Ok(ids)) => ids,
            _ => {
                return vec![post(Envelope::reply_err(
                    &req,
                    ErrorCode::Failed,
                    Some("the chat changed"),
                ))];
            }
        };
        let m = self.model.as_ref().expect("prepend needed the model");
        let items: Vec<Value> = ids
            .iter()
            .filter_map(|id| m.by_id(id))
            .map(page_item)
            .collect();
        // The new order first (their placeholders become their ids), then the reply.
        let reply = json!({ "items": items, "earlier": m.above() });
        let mut out: Vec<Out> = self.partial(&ids).into_iter().collect();
        out.push(post(Envelope::reply_ok(
            &req,
            "chat.fetchEarlier",
            Some(reply),
        )));
        out
    }
}
