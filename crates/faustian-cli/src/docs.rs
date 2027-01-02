//! The document types this build prints, and `schema/cli-output.v1.json` generated from them
//! with schemars (plan/11 §4.3): each type is a `$defs` entry keyed by its `type`, on top of the
//! envelope (`v`, `type`, `ok`). The file is checked in; a test fails when it is not what this
//! build generates (`faustian schema > schema/cli-output.v1.json` writes it).
//!
//! A command that prints a new type adds it here ([`defs`]); changing or removing a field
//! while `v` stays 1 is what `schema-compat` refuses (plan/11 §4.2).

use crate::output::{Documented, SCHEMA_V};
use crate::tree::{ArgSpec, TreeCmd, TreeNoun};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value, json};

/// `{"type":"error"}`: what failed (plan/11 §4.1). Written by [`crate::output::Output::error`].
#[derive(Debug, Serialize, JsonSchema)]
pub struct ErrorDoc {
    pub error: ErrorBody,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ErrorBody {
    /// The word of plan/11 §4.4 (`no-chat`, `ambiguous`, `not-running`, …).
    pub code: String,
    pub message: String,
    /// The process's exit code for it.
    pub exit: i32,
    /// What the hub added: `candidates`, `what`, `resetsAt`, `retryAfterMs`, …
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Map<String, Value>>,
}

impl Documented for ErrorDoc {
    const TYPE: &'static str = "error";
}

/// `{"type":"event"}`: one line of a stream (plan/11 §4.1). The last line of a stream is
/// `event: "end"` with its `reason`, and its `error` when it failed.
#[derive(Debug, Serialize, JsonSchema)]
pub struct EventDoc {
    /// `sent`, `state`, `item`, `permission`, `end`, … (an open set: ignore unknown ones).
    #[schemars(extend("x-open-enum" = true))]
    pub event: String,
    /// The hub's event counter, the same for every client.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

impl Documented for EventDoc {
    const TYPE: &'static str = "event";
}

/// `faustian call <op>`: the hub's answer as it is.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CallDoc {
    pub op: String,
    pub data: Value,
}

impl Documented for CallDoc {
    const TYPE: &'static str = "call";
}

/// `faustian version`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct VersionDoc {
    /// This CLI's version (v2's field).
    pub version: String,
    /// The Link protocol it speaks.
    pub protocol: u32,
    /// The oldest hub protocol it talks to.
    #[serde(rename = "minProtocol")]
    pub min_protocol: u32,
    /// The `v` of its documents.
    pub schema: u32,
    /// `stable` or `preview`.
    pub channel: String,
    /// The hub as its `hub.json` says, read without connecting.
    pub hub: VersionHub,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct VersionHub {
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<u32>,
}

impl Documented for VersionDoc {
    const TYPE: &'static str = "version";
}

/// `faustian help --json`: the whole tree with flags and types (plan/11 §3.3).
#[derive(Debug, Serialize, JsonSchema)]
pub struct HelpDoc {
    pub name: String,
    pub version: String,
    /// The flags every command takes, with their environment variables.
    pub globals: Vec<ArgSpec>,
    pub nouns: Vec<TreeNoun>,
    pub commands: Vec<TreeCmd>,
    /// Each exit code and what it means (plan/11 §4.4), keyed by the code.
    #[serde(rename = "exitCodes")]
    #[schemars(with = "std::collections::BTreeMap<String, String>")]
    pub exit_codes: Map<String, Value>,
}

impl Documented for HelpDoc {
    const TYPE: &'static str = "help";
}

/// `faustian status`: whether Faustian runs (exit 3 when not), in v2's fields (`status` and
/// `status.running` of v2's `cli/schema.json`), and the rest of the hub's `hub.status`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct StatusDoc {
    pub running: bool,
    /// The hub's Link protocol (0: a hub that did not say).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<u64>,
    /// Whether phone access is on (v3: always off; its hub says null).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<bool>,
    /// The app's windows the hub has, the proven one marked (`proven`, v3's hub only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windows: Option<Vec<StatusWindow>>,
    /// The chats, by state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chats: Option<ChatCounts>,
    /// The hub's other fields (`version`, `pid`, `epoch`, `headless`, …), as `hub.status` gives
    /// them.
    #[serde(flatten)]
    pub hub: Map<String, Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StatusWindow {
    pub id: String,
    pub label: String,
    /// The chats it shows.
    pub chats: u64,
    /// The rest of the hub's row (`proven`).
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ChatCounts {
    pub total: u64,
    /// At work (state `running`).
    pub working: u64,
    /// Waiting for a permission answer (state `permission`).
    pub waiting: u64,
    pub idle: u64,
}

impl Documented for StatusDoc {
    const TYPE: &'static str = "status";
}

/// `faustian chat list` (v2's `chats`): the chats, v2's fields first (`chats` of v2's
/// `cli/schema.json`), then what the hub adds.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ChatListDoc {
    pub chats: Vec<ChatRow>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ChatRow {
    /// `<window>:<chat>`: what the other commands take.
    pub key: String,
    /// The window's id (v3: the hub's, empty when it did not say).
    pub window: String,
    pub nickname: String,
    /// The agent tool's id (`claude`, `codex`, …).
    pub tool: String,
    #[serde(rename = "toolName")]
    pub tool_name: String,
    /// The account's label.
    pub account: String,
    pub folder: String,
    /// `starting`, `idle`, `running`, `permission`, `failed`, … (an open set).
    #[schemars(extend("x-open-enum" = true))]
    pub state: String,
    #[serde(rename = "waitingPermission")]
    pub waiting_permission: bool,
    #[serde(rename = "autoApprove")]
    pub auto_approve: bool,
    /// The rest of the hub's row (`windowLabel`, `project`, `title`, `lastActivity`, …).
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

impl Documented for ChatListDoc {
    const TYPE: &'static str = "chat.list";
}

/// `faustian chat show` (v2's `show`): a page of a chat, as the hub's `chat.read` gives it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ChatShowDoc {
    pub chat: String,
    pub nickname: String,
    pub state: String,
    /// The chat's items in all.
    pub total: u64,
    /// Where the page before this one ends (`--before`); null at the chat's start.
    #[serde(rename = "nextBefore")]
    pub next_before: Option<u64>,
    /// The items, oldest first, each with its place (`at`) and `kind` (`schema/chat-items.json`).
    pub items: Vec<Value>,
    /// The chat's open permission card, if one is.
    pub permission: Option<Value>,
}

impl Documented for ChatShowDoc {
    const TYPE: &'static str = "chat.show";
}

/// `faustian account list` (v2's `accounts`).
#[derive(Debug, Serialize, JsonSchema)]
pub struct AccountListDoc {
    pub accounts: Vec<AccountRow>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AccountRow {
    pub id: String,
    #[serde(rename = "toolName")]
    pub tool_name: String,
    pub label: String,
    /// The rest of the hub's row (`tool`, `signedIn`, `plan`, `usage`, …).
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

impl Documented for AccountListDoc {
    const TYPE: &'static str = "account.list";
}

/// `faustian project list` (v2's `projects`): the folders Faustian knows.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ProjectListDoc {
    pub projects: Vec<ProjectRow>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ProjectRow {
    pub name: String,
    pub path: String,
    /// The rest of the hub's row (`display`, `open`, `id`, `items`, …).
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

impl Documented for ProjectListDoc {
    const TYPE: &'static str = "project.list";
}

/// `faustian perm list` (v2's `permissions`): the open permission cards, oldest chat first.
#[derive(Debug, Serialize, JsonSchema)]
pub struct PermListDoc {
    pub permissions: Vec<PermCard>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct PermCard {
    /// The chat's key.
    pub chat: String,
    pub nickname: String,
    /// The card's id (`--card`).
    pub id: String,
    pub title: String,
    /// `{id, label, kind}` each.
    pub options: Vec<Value>,
    /// The rest of the card (`detail`, `toolKind`).
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

impl Documented for PermListDoc {
    const TYPE: &'static str = "perm.list";
}

/// `faustian mcp clients list`: the MCP clients outside Faustian the user connected. Never a
/// token: the hub keeps only its hash and gives neither.
#[derive(Debug, Serialize, JsonSchema)]
pub struct McpClientListDoc {
    pub clients: Vec<McpClientRow>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct McpClientRow {
    /// Its id (`<client>`).
    pub id: String,
    pub name: String,
    /// What it may do: `read`, `message`, `autoChats`, `start`, `permissions`, `jobs`,
    /// `jobsAdmin`, each true or false.
    pub grants: Map<String, Value>,
    /// When it was added, ms since the epoch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<u64>,
    /// When it last connected, ms since the epoch; 0: never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<u64>,
    /// How many of its connections are open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub online: Option<u64>,
}

impl Documented for McpClientListDoc {
    const TYPE: &'static str = "mcp.clients.list";
}

/// `faustian mcp clients add`: the client the owner allowed, with its token. The only document
/// with a token, and this is the only time it is given.
#[derive(Debug, Serialize, JsonSchema)]
pub struct McpClientAddDoc {
    pub id: String,
    pub name: String,
    /// `FAUSTIAN_MCP_TOKEN` of the client's settings.
    pub token: String,
    /// What it may do, as asked.
    pub grants: Map<String, Value>,
    /// What the client runs: Faustian's MCP server, or `cmd` on Windows.
    pub command: String,
    /// Its arguments: none, or on Windows `/c` and the command.
    pub args: Vec<String>,
}

impl Documented for McpClientAddDoc {
    const TYPE: &'static str = "mcp.clients.add";
}

/// `faustian mcp clients grants`: what a client may do (after the change, when one was asked).
#[derive(Debug, Serialize, JsonSchema)]
pub struct McpClientGrantsDoc {
    pub id: String,
    pub name: String,
    pub grants: Map<String, Value>,
    /// Whether the grants were changed now (`--grant`, `--revoke`) or only read.
    pub changed: bool,
}

impl Documented for McpClientGrantsDoc {
    const TYPE: &'static str = "mcp.clients.grants";
}

/// `faustian mcp clients remove`: the client removed; its token opens nothing any more.
#[derive(Debug, Serialize, JsonSchema)]
pub struct McpClientRemoveDoc {
    pub id: String,
    pub name: String,
}

impl Documented for McpClientRemoveDoc {
    const TYPE: &'static str = "mcp.clients.remove";
}

/// `faustian completion <shell>`: the script (its text is the script alone).
#[derive(Debug, Serialize, JsonSchema)]
pub struct CompletionDoc {
    /// `zsh`, `bash` or `fish`.
    pub shell: String,
    pub script: String,
}

impl Documented for CompletionDoc {
    const TYPE: &'static str = "completion";
}

/// `faustian hub status`: the life-cycle files, read without connecting (HUB-12).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct HubStatusDoc(pub faustian_hub_life::HubStatus);

impl Documented for HubStatusDoc {
    const TYPE: &'static str = "hub.status";
}

/// `faustian schema --json`: a schema in a document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SchemaDoc {
    /// `cli-output`, `ops` or `items`.
    pub name: String,
    pub schema: Value,
}

impl Documented for SchemaDoc {
    const TYPE: &'static str = "schema";
}

/// `faustian ui keymap check`: a keymap.json over the default keys (plan/03 §3.5, 00fyzh
/// UI-1.11). Read from files only: the app need not run.
#[derive(Debug, Serialize, JsonSchema)]
pub struct KeymapCheckDoc {
    /// The file checked; null when none was given and the data root has no keymap.json.
    pub file: Option<String>,
    /// Whose keys were checked: `mac`, `win` or `linux` (this computer's).
    pub os: String,
    /// Nothing to fix: the file reads, every entry of it was taken, no layer has duplicates.
    /// Shadowing across layers (the Faustian keys over VS Code's) does not count.
    pub clean: bool,
    /// Where the file stops reading as JSON. The app ignores such a file and keeps the
    /// defaults; the rest of this document is the defaults' report.
    pub invalid: Option<KeymapInvalid>,
    /// The file's entries that were taken (bindings and `-command` removals).
    pub taken: usize,
    /// The file's entries that were not, and why.
    pub dropped: Vec<KeymapDropped>,
    /// The bindings of the map in force: VS Code's base, Faustian's keys and the file's.
    pub bindings: usize,
    /// Two bindings of one layer on the same keys and `when`, doing different things: the
    /// earlier never runs.
    pub duplicates: Vec<KeymapConflict>,
    /// A binding a higher layer takes over (same keys, no `when` or the same one).
    pub shadowed: Vec<KeymapConflict>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KeymapInvalid {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KeymapDropped {
    /// The entry's `key` as written.
    pub key: String,
    /// The entry's `command` as written.
    pub command: String,
    pub reason: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KeymapConflict {
    /// The chord, VS Code's way round with a space between keys (`cmd-k cmd-s`).
    pub keys: String,
    /// The binding that never runs.
    pub loser: KeymapBinding,
    /// The one that runs instead.
    pub winner: KeymapBinding,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KeymapBinding {
    pub action: String,
    pub args: Option<Value>,
    pub when: Option<String>,
    /// `base` (VS Code's defaults), `faustian` or `user`.
    pub layer: String,
}

impl Documented for KeymapCheckDoc {
    const TYPE: &'static str = "ui.keymap.check";
}

/// `(type, $defs entry)` for every document type.
fn defs(g: &mut schemars::SchemaGenerator) -> Vec<(&'static str, Value)> {
    fn one<T: Documented>(g: &mut schemars::SchemaGenerator) -> (&'static str, Value) {
        (T::TYPE, g.subschema_for::<T>().to_value())
    }
    vec![
        one::<ErrorDoc>(g),
        one::<EventDoc>(g),
        one::<CallDoc>(g),
        one::<VersionDoc>(g),
        one::<HelpDoc>(g),
        one::<StatusDoc>(g),
        one::<ChatListDoc>(g),
        one::<ChatShowDoc>(g),
        one::<AccountListDoc>(g),
        one::<ProjectListDoc>(g),
        one::<PermListDoc>(g),
        one::<McpClientListDoc>(g),
        one::<McpClientAddDoc>(g),
        one::<McpClientGrantsDoc>(g),
        one::<McpClientRemoveDoc>(g),
        one::<CompletionDoc>(g),
        one::<HubStatusDoc>(g),
        one::<SchemaDoc>(g),
        one::<KeymapCheckDoc>(g),
    ]
}

/// `schema/cli-output.v1.json`.
pub fn cli_output_schema() -> Value {
    let mut g = schemars::generate::SchemaSettings::draft2020_12().into_generator();
    let types = defs(&mut g);
    let mut all = g.take_definitions(true);
    let mut out = Map::new();
    out.insert(
        "envelope".into(),
        json!({
            "type": "object",
            "required": ["v", "type"],
            "properties": {
                "v": {"const": SCHEMA_V},
                "type": {"type": "string"},
                "ok": {"type": "boolean"}
            }
        }),
    );
    let mut one_of = Vec::new();
    for (kind, fields) in &types {
        let ok = match *kind {
            "error" => json!({"const": false}),
            "event" => json!(false),
            _ => json!({"const": true}),
        };
        let mut props = Map::new();
        props.insert("type".into(), json!({"const": kind}));
        let mut required = vec![json!("type")];
        if ok.is_object() {
            props.insert("ok".into(), ok.clone());
            required.push(json!("ok"));
        }
        out.insert(
            (*kind).to_string(),
            json!({
                "allOf": [{"$ref": "#/$defs/envelope"}, fields],
                "properties": props,
                "required": required,
            }),
        );
        one_of.push(json!({"$ref": format!("#/$defs/{kind}")}));
    }
    for (k, v) in std::mem::take(&mut all) {
        out.insert(k, v);
    }
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://faustian.dev/schema/cli-output.v1.json",
        "title": "faustian CLI output, v1",
        "$comment": "Generated from faustian-cli's document types (crates/faustian-cli/src/docs.rs): do not edit. `faustian schema > schema/cli-output.v1.json` writes it. Consumers ignore unknown fields and unknown values of open enums (x-open-enum); v changes only when a field is removed, renamed or retyped (plan/11 §4.2).",
        "oneOf": one_of,
        "$defs": out,
    })
}

/// [`cli_output_schema`] as the checked-in file has it.
pub fn cli_output_schema_text() -> String {
    let mut s = serde_json::to_string_pretty(&cli_output_schema()).expect("a schema serializes");
    s.push('\n');
    s
}
