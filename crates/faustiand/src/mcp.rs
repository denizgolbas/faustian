//! `faustiand mcp`: the stdio MCP server a team chat's agent runs ([`crate::team`]), and an MCP
//! client outside Faustian through it (with its client token, [`clients::TOKEN_ENV`]; `--home`
//! names the data root, else the usual one). JSON-RPC 2.0, one message per line. It only
//! translates: each tool call goes to the hub over the team socket with the chat's token
//! ([`crate::team::TOKEN_ENV`]) or the client's; the hub applies every rule. Its errors never
//! carry the token.

pub mod clients;
pub mod keep;
pub mod launcher;
pub mod serve;
pub mod servers;

use crate::team::{self, LINE_MAX};
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader, ReadHalf, WriteHalf};

/// MCP versions spoken, newest first (v2's server). One not among them gets the newest.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Whether `protocol` has structured results (`outputSchema`, `structuredContent`): they came
/// with 2025-06-18.
fn structured(protocol: &str) -> bool {
    matches!(protocol, "2025-11-25" | "2025-06-18")
}

/// What `initialize` tells an agent, and an outside client, the server is for (v2's words).
const AGENT_INSTRUCTIONS: &str = "Reach the other agents open in Faustian: list them, read their chats, message them and wait for their replies, start agents.";
const OUTSIDE_INSTRUCTIONS: &str =
    "See and steer the agent chats running in Faustian on this computer.";

/// Everyone's words when the hub is not there, an agent's and an outside client's alike (v2's
/// mcp-server/server.js): agents decide what to do from them, as they did with v2. A hub started
/// again does not take the old chat token; the call after it says so (`team_off`).
pub const NOT_RUNNING: &str = "Faustian is not running. Open Faustian and try again.";
/// Everyone's words when the hub took the connection and said nothing in [`HELLO_WAIT`]: it is
/// running, but not answering (v2's server).
pub const NOT_ANSWERING: &str =
    "Faustian did not answer in time. Try again; if it keeps happening, restart Faustian.";
pub const OUTSIDE_NOT_CONNECTED: &str = "not connected: run \"Faustian: Connect An MCP Client\" in Faustian and set the FAUSTIAN_MCP_TOKEN it gives.";

/// Runs the server on stdin and stdout until stdin ends; the exit code. A chat's token wins
/// (v2): an agent whose tool also reads a `faustian` server set up with a client token acts as
/// its chat. Without one, an outside client of the data root `home` (or the usual one).
pub fn run(home: Option<&str>) -> i32 {
    let chat = std::env::var(team::TOKEN_ENV).unwrap_or_default();
    let (token, address, outside) = if chat.is_empty() {
        let root = home
            .map(faustian_hub_life::Root::from_flag)
            .or_else(faustian_hub_life::Root::from_env);
        let address = root.map_or_else(String::new, |r| {
            team::address_text(&team::address(r.path(), &r.address()))
        });
        (
            std::env::var(clients::TOKEN_ENV).unwrap_or_default(),
            address,
            true,
        )
    } else {
        (
            chat,
            std::env::var(team::ADDRESS_ENV).unwrap_or_default(),
            false,
        )
    };
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("faustiand mcp: {e}");
            return 1;
        }
    };
    rt.block_on(serve(token, address, outside));
    0
}

/// The tools, as `tools/list` gives them.
pub fn tools() -> Value {
    json!([
        team_words(
            "chats.list",
            "The chats of your team (the chats started with the team on, yours among them, marked \"you\"): each one's key, nickname, state, account and folder, and whether it is closed.",
        ),
        team_words(
            "chat.read",
            "A page of a team chat, newest last, in short text: what the user and the agents wrote, and the titles of the agent's tool calls. Each item has its position (at); nextBefore, when there are earlier ones, is the before of the page before it.",
        ),
        team_tool(
            "chat.send",
            &["chat", "text", "wait", "timeoutSeconds"],
            "Sends a message to another chat of your team. It waits its turn there as the user's messages do; the agent there answers it, and the answer comes back to your chat as a new message. With wait, the answer comes in this call instead (when it comes within timeoutSeconds). A chain of messages between agents stops after a few in a row; the user's next message starts a new one.",
            &[
                (
                    "chat",
                    "The chat's key or nickname (list_chats gives them)."
                ),
                (
                    "wait",
                    "Wait for the answer in this call (false by default)."
                ),
                (
                    "timeoutSeconds",
                    "With wait, how long to wait (45 when not given)."
                ),
            ],
        ),
        team_tool(
            "agent.start",
            &[
                "account",
                "folder",
                "prompt",
                "nickname",
                "model",
                "effort",
                "mode",
                "wait",
                "timeoutSeconds"
            ],
            "Starts a new agent in a new chat of your team, with an account of your own account group (yours, or another of it), in your folder or a folder inside it, or in a known project (a folder the user's chats work in), never in Faustian's own data, nor in your home folder unless you work there. nickname, model, effort and mode are set before its first message (none given: the account's default model, as the user set it). prompt is its first message, from you: its answer comes back to your chat as a new message (with wait, in this call); without one the chat starts and waits. The new chat says you started it; the user sees it and may stop it. Only a few may be open at a time, and a chain of agents starting agents is short. When the user has turned agents starting agents off in Faustian's settings, none starts. An account that has as many agents at work as its limit allows (accounts.parallelPerAccount; you are one of yours while in a turn) is refused with account_parallel_full {account, most}: start it once one of them has finished, or with another account of your group.",
            &[
                (
                    "account",
                    "The account it runs on (its id or name; list_accounts gives them): yours, or another of your own group (the user's account groups); another group's is refused."
                ),
                (
                    "folder",
                    "Where it works: your folder, a folder inside it (a full path, or one relative to your folder), or a known project's folder (a full path)."
                ),
                ("prompt", "Its first message."),
                ("nickname", "The chat's name (Chat N by default)."),
                (
                    "model",
                    "The model to start on: a choice value of the tool's model option (list_chats options[].choices[].value). One it does not offer is not set; the new chat says so."
                ),
                (
                    "effort",
                    "The reasoning effort to start on, where the tool has one: a choice value of its effort option."
                ),
                (
                    "mode",
                    "The mode to start in (such as plan): a choice value of its mode option; one that acts without asking is the user's choice only, never set here."
                ),
                (
                    "wait",
                    "Wait for its answer to the first message in this call (false by default)."
                ),
                (
                    "timeoutSeconds",
                    "With wait, how long to wait (45 when not given)."
                ),
            ],
        ),
        from_ops("reply.wait"),
        from_ops("chat.stop"),
        from_ops("chat.flag"),
        from_ops("accounts.list"),
        from_ops("projects.list"),
        from_ops("chat.setOption"),
        from_ops("project.create"),
        from_ops("items.create"),
        from_ops("items.update"),
        from_ops("limits.list"),
        team_tool(
            "limits.agentSet",
            &["key", "value", "values", "choice"],
            "Changes a limit Faustian applies (get_limits lists them, each with its class and safe range): its value (a limit of one part), its values (one of parts, in order, or a list) or its choice (by its word). A neutral limit changes at once. A protective or security one changes only once the user allows it on a card in your chat: this call waits for the answer, and when the user denies it or does not answer in 2 minutes it is refused (limit_not_allowed) and nothing changes; ask the user in your reply instead. A value outside its range is refused with the range (limit_refused), never clipped. The answer is the limit's row as it is then.",
            &[
                ("key", "The limit's key (get_limits gives them)."),
                ("value", "The value of a limit of one part, in its unit."),
                (
                    "values",
                    "The values of a limit of more than one part, in its parts' order, or of a list."
                ),
                ("choice", "A choice's word, of a limit of choices."),
            ],
        ),
        not_yet("machines.list"),
        not_yet("jobs.list"),
        not_yet("jobs.run"),
        not_yet("jobs.history"),
        not_yet("runs.get"),
        not_yet("runs.cancel"),
        not_yet("browser.open"),
        not_yet("browser.list"),
        not_yet("browser.navigate"),
        not_yet("browser.read"),
        not_yet("browser.screenshot"),
        not_yet("browser.click"),
        not_yet("browser.type"),
        not_yet("browser.close"),
    ])
}

/// v2's tools whose hub ops v3 does not have yet, each with its team op and the work item that
/// brings the op: listed as v2 listed them (its name and arguments, as the op table has them),
/// so an agent or a client written for v2 finds them, and a call is refused `not_yet` naming
/// the item ([`not_yet_notice`]), never "Unknown tool". v2's server listed its tools from its
/// op table whatever the hub had; an unknown tool was one v2 never had. The hub still checks
/// such a call's grant and arguments first, as it will once the op is there.
pub const NOT_YET: &[(&str, &str, &str, &str)] = &[
    (
        "list_machines",
        "team.machines",
        "53q4cd",
        "other computers",
    ),
    ("list_jobs", "team.jobs", "ffpya0", "jobs"),
    ("run_job", "team.runJob", "ffpya0", "jobs"),
    ("job_history", "team.jobHistory", "ffpya0", "jobs"),
    ("get_run", "team.run", "ffpya0", "jobs"),
    ("cancel_run", "team.cancelRun", "ffpya0", "jobs"),
    ("create_job", "team.createJob", "ffpya0", "jobs"),
    ("update_job", "team.updateJob", "ffpya0", "jobs"),
    (
        "open_browser_page",
        "team.browserOpen",
        "n7aczp",
        "the agent browser's pages",
    ),
    (
        "list_browser_pages",
        "team.browserList",
        "n7aczp",
        "the agent browser's pages",
    ),
    (
        "navigate_page",
        "team.browserNavigate",
        "n7aczp",
        "the agent browser's pages",
    ),
    (
        "read_page",
        "team.browserRead",
        "n7aczp",
        "the agent browser's pages",
    ),
    (
        "screenshot_page",
        "team.browserScreenshot",
        "n7aczp",
        "the agent browser's pages",
    ),
    (
        "click_element",
        "team.browserClick",
        "n7aczp",
        "the agent browser's pages",
    ),
    (
        "type_in_page",
        "team.browserType",
        "n7aczp",
        "the agent browser's pages",
    ),
    (
        "close_browser_page",
        "team.browserClose",
        "n7aczp",
        "the agent browser's pages",
    ),
];

/// The tool of op `name`, one of [`NOT_YET`]'s: the table's, its words saying it is not here yet.
fn not_yet(name: &str) -> Value {
    let mut tool = from_ops(name);
    let (_, _, item, _) = NOT_YET
        .iter()
        .find(|t| tool["name"] == t.0)
        .expect("a tool of NOT_YET");
    let words = format!(
        "{} Not in this Faustian yet (work item {item}): a call is refused with not_yet.",
        tool["description"].as_str().unwrap_or_default()
    );
    tool["description"] = json!(words);
    tool
}

/// The hub's refusal of team op `op` when it is one of [`NOT_YET`]'s: what the caller is told,
/// so it does not try again and says so to the user.
pub fn not_yet_notice(op: &str) -> Option<(&'static str, &'static str, String)> {
    let (tool, _, item, what) = NOT_YET.iter().find(|t| t.1 == op)?;
    Some((
        tool,
        item,
        format!(
            "{tool} is not in this Faustian yet: {what} come with work item {item}. Nothing was \
             done; trying again will not help until then. Tell the user if the task needs it."
        ),
    ))
}

/// The tools only an outside client lists, as its grants allow: answer_permission (v2's, with the
/// permissions grant; agents never answer the user's questions).
fn client_only_tools() -> Value {
    json!([
        from_ops("permission.answer"),
        from_ops("mcpServers.list"),
        from_ops("chat.mcp"),
        from_ops("mcpServers.add"),
        from_ops("mcpServers.edit"),
        from_ops("mcpServers.set"),
        from_ops("mcpServers.remove"),
        from_ops("chat.mcpSet"),
        not_yet("jobs.create"),
        not_yet("jobs.update"),
    ])
}

/// Every tool: the agents' ([`tools`]) and the outside clients' own ([`client_only_tools`]).
fn all_tools() -> Value {
    let mut all = tools();
    if let (Some(a), Value::Array(more)) = (all.as_array_mut(), client_only_tools()) {
        a.extend(more);
    }
    all
}

/// The op table (`schema/ops.json`), as the hub's `hub.ops` gives it.
const OPS_JSON: &str = include_str!("../../../schema/ops.json");

/// The MCP tool of hub op `name` as the op table has it, so its name, arguments, limits and
/// words are the table's (v2's, for a v2 op): the arguments for the user's terminal only
/// (`x-cli`) are left out, and `folders`, which only the app gives
/// ([`crate::projects::only_the_app_gives_folders`]).
fn from_ops(name: &str) -> Value {
    let op = kept_ops()
        .iter()
        .find(|o| o["name"] == name)
        .expect("an op of the table");
    let mut schema = op["args"].clone();
    let cli: Vec<String> = schema["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, p)| p["x-cli"] == true)
        .map(|(k, _)| k.clone())
        .chain(["folders".to_string()])
        .collect();
    if let Some(props) = schema["properties"].as_object_mut() {
        props.retain(|k, _| !cli.contains(k));
        // A string argument with no length of its own is at most 10000 characters, as v2's
        // server said every one.
        for p in props.values_mut() {
            if p["type"] == "string" && p.get("maxLength").is_none() {
                p["maxLength"] = json!(10_000);
            }
            // The table's own marks (`x-maxJson`: the most of an object's JSON) are the hub's
            // to check, not a tool's schema (v2's server gave none).
            if let Some(o) = p.as_object_mut() {
                o.retain(|k, _| !k.starts_with("x-"));
            }
        }
    }
    if let Some(required) = schema["required"].as_array_mut() {
        required.retain(|r| r.as_str().is_none_or(|r| !cli.iter().any(|c| c == r)));
    }
    let description = agents_words(name).map_or_else(|| op["description"].clone(), |d| json!(d));
    json!({"name": op["tool"], "description": description, "inputSchema": schema})
}

/// What the server keeps of the op table: [`TABLE_OPS`]' ops, read once, nothing else.
fn kept_ops() -> &'static [Value] {
    static TABLE: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| table_ops(TABLE_OPS))
}

/// The ops of the table the tools are made of ([`from_ops`]).
const TABLE_OPS: &[&str] = &[
    "chats.list",
    "chat.read",
    "agent.start",
    "chat.send",
    "reply.wait",
    "chat.stop",
    "chat.flag",
    "accounts.list",
    "projects.list",
    "chat.setOption",
    "project.create",
    "permission.answer",
    "items.create",
    "items.update",
    "limits.list",
    "limits.agentSet",
    "mcpServers.list",
    "chat.mcp",
    "mcpServers.add",
    "mcpServers.edit",
    "mcpServers.set",
    "mcpServers.remove",
    "chat.mcpSet",
    "machines.list",
    "jobs.list",
    "jobs.run",
    "jobs.history",
    "runs.get",
    "runs.cancel",
    "jobs.create",
    "jobs.update",
    "browser.open",
    "browser.list",
    "browser.navigate",
    "browser.read",
    "browser.screenshot",
    "browser.click",
    "browser.type",
    "browser.close",
];

/// The ops named `wanted` of the op table, read in one pass and each other op passed over
/// unbuilt: a chat's MCP server keeps a few ops, not the whole table (its memory is each
/// chat's, as v2's was; g19yb1).
fn table_ops(wanted: &[&str]) -> Vec<Value> {
    use serde::de::{self, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
    use std::fmt;

    struct Ops<'a>(&'a [&'a str]);
    impl<'de> Visitor<'de> for Ops<'_> {
        type Value = Vec<Value>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("the op table's ops")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut kept = Vec::new();
            while let Some(op) = seq.next_element_seed(One(self.0))? {
                kept.extend(op);
            }
            Ok(kept)
        }
    }
    impl<'de> DeserializeSeed<'de> for Ops<'_> {
        type Value = Vec<Value>;
        fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
            d.deserialize_seq(self)
        }
    }
    /// One op: built when it is wanted (its name comes first in the table), else passed over.
    struct One<'a>(&'a [&'a str]);
    impl<'de> Visitor<'de> for One<'_> {
        type Value = Option<Value>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("an op")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut op = serde_json::Map::new();
            while let Some(key) = map.next_key::<String>()? {
                if key == "name" {
                    let name: String = map.next_value()?;
                    if !self.0.contains(&name.as_str()) {
                        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                        return Ok(None);
                    }
                    op.insert(key, Value::String(name));
                } else {
                    op.insert(key, map.next_value()?);
                }
            }
            Ok(Some(Value::Object(op)))
        }
    }
    impl<'de> DeserializeSeed<'de> for One<'_> {
        type Value = Option<Value>;
        fn deserialize<D: de::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
            d.deserialize_map(self)
        }
    }
    struct Table<'a>(&'a [&'a str]);
    impl<'de> Visitor<'de> for Table<'_> {
        type Value = Vec<Value>;
        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("the op table")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut ops = Vec::new();
            while let Some(key) = map.next_key::<String>()? {
                if key == "ops" {
                    ops = map.next_value_seed(Ops(self.0))?;
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            Ok(ops)
        }
    }
    let mut d = serde_json::Deserializer::from_str(OPS_JSON);
    de::Deserializer::deserialize_map(&mut d, Table(wanted)).expect("schema/ops.json")
}

/// The MCP tool of hub op `name` with the op table's arguments (v2's) and the team's own
/// `words`: what the team's op does is narrower than the op's (its chats, its items).
fn team_words(name: &str, words: &str) -> Value {
    let mut tool = from_ops(name);
    tool["description"] = json!(words);
    tool
}

/// The table's op `name` as a team tool: only the arguments `keep` (v2's tool's, and what the
/// team adds: `start_agent`'s nickname; never the app's own, as attachments), each with its
/// schema from the table, in the team's `words` (for the tool, and for those of `args` named).
fn team_tool(name: &str, keep: &[&str], words: &str, args: &[(&str, &str)]) -> Value {
    let mut tool = team_words(name, words);
    let schema = &mut tool["inputSchema"];
    // An argument named here that the table does not have would be left out unseen: a test
    // building the tools fails on it instead (`every_tools_arguments_are_the_op_tables`).
    for k in keep.iter().chain(args.iter().map(|(k, _)| k)) {
        debug_assert!(
            schema["properties"].get(*k).is_some(),
            "{name}: {k} is no argument of the op table's"
        );
    }
    if let Some(props) = schema["properties"].as_object_mut() {
        props.retain(|k, _| keep.contains(&k.as_str()));
        for (k, said) in args {
            if let Some(p) = props.get_mut(*k) {
                p["description"] = json!(said);
            }
        }
    }
    if let Some(required) = schema["required"].as_array_mut() {
        required.retain(|r| r.as_str().is_some_and(|r| keep.contains(&r)));
    }
    tool
}

/// A tool's words where an agent gets less than the op's caller: `list_accounts` gives no
/// sign-in command, `auth` or `setup` ([`crate::hub`]'s team tools), so its words do not name
/// them.
fn agents_words(op: &str) -> Option<&'static str> {
    if op == "limits.list" {
        return Some(
            "The limits Faustian applies (its limit registry): each one's key, class (neutral; \
             protective: spending, quotas, rate limits; security: approvals, file access), its \
             parts with their unit, default, safe range (min, max) or choices, and the value that \
             applies now, and whether the user set it; or only the one named (key). set_limit \
             changes one; a protective or security one only once the user allows it.",
        );
    }
    (op == "accounts.list").then_some(
        "The agent accounts set up in Faustian, with each one's group, plan and usage limits \
         (percent used, when the limit resets) where its tool reports them. Its label is its \
         name; color (#rrggbb), group, defaultModel and defaultEffort are its card's, when it \
         says them. An account with a zero balance (balanceEmpty, balanceNote) is still usable: \
         it runs free models; prefer one with credit for paid models. An account's rateLimit \
         {status: allowed, allowed_warning or rejected; type: five_hour, seven_day…; \
         utilization: its type's window's; resetsAt (ms); windows: each window by its type, \
         {utilization?, resetsAt? (ms), status?}; seenAt (ms)} is what its agents last said of \
         its rate limit, allowed again without utilization once its resetsAt has passed; limit \
         and resetsAt say an account whose last turn stopped at its limit. One not signed in \
         has signedIn false and signInNote: the user signs it in.",
    )
}

/// The hub op behind a tool.
/// What is wrong with `args` of the team op `op`, as v2's hub said it (`link/ops.js` check()):
/// an argument the op's tool does not list (`chat.read: unknown argument x`), or one the op
/// table refuses (`chat.read: limit must be at most 100`); None when nothing is (link-hub 18,
/// 19). The hub checks it, not this server: an agent may call the team socket itself.
pub fn bad_args(op: &str, args: &serde_json::Map<String, Value>) -> Option<String> {
    static TOOLS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let tools = TOOLS.get_or_init(all_tools);
    let tool = tools
        .as_array()?
        .iter()
        .find(|t| t["name"].as_str().and_then(op_of) == Some(op))?;
    let name = tool["name"].as_str()?;
    let table = faustian_proto::OPS
        .iter()
        .find(|o| o.tool == Some(name))?
        .name;
    let listed = tool["inputSchema"]["properties"].as_object();
    if let Some(k) = args
        .keys()
        .find(|k| listed.is_none_or(|p| !p.contains_key(*k)))
    {
        return Some(format!("{table}: unknown argument {k}"));
    }
    let why = faustian_proto::check_args(table, Some(&Value::Object(args.clone())));
    (!why.is_empty()).then_some(why)
}

/// What an agent inside Faustian may do with its chat's token: v2's `AGENT_GRANTS`
/// (extension/remote/agents.js). Never `permissions` (answering the user's questions) nor
/// `autoChats`; `items` because a chat's token is bound to its chat.
pub const AGENT_GRANTS: [&str; 6] = ["read", "message", "start", "items", "jobs", "browser"];

/// Whether a chat's agent may call `op`, as v2's hub let it (`refusal` in remote/agents.js): an
/// op agents may call at all (not `agents: false`), whose grant, or whose `agentGrant` (the
/// grant an agent reaches it with instead), is one of [`AGENT_GRANTS`]. A setting it also needs
/// (`agentsIf`) is the op's own to check.
pub fn agent_may(op: &faustian_proto::OpInfo) -> bool {
    op.agents
        && (AGENT_GRANTS.contains(&op.grant)
            || op.agent_grant.is_some_and(|g| AGENT_GRANTS.contains(&g)))
}

/// The op table's row behind a team op (`team.list`: `chats.list`), through its tool.
pub fn table_op(team_op: &str) -> Option<&'static faustian_proto::OpInfo> {
    faustian_proto::OPS
        .iter()
        .find(|o| o.tool.and_then(op_of) == Some(team_op))
}

/// The ops only the user calls, whatever the table lets agents do, with v2's refusal for anyone
/// else (`workitems/service.js`: `if (caller.kind !== 'user') fail(...)`): a chat's or an
/// outside client's token, or a connection that is neither the app nor the user's terminal.
/// Here rather than only by having no route, so a route added later cannot open one.
pub fn user_only(op: &str) -> Option<(&'static str, &'static str)> {
    match op {
        "item.answer" => Some((
            "item_answer_user_only",
            "not allowed: only the user answers",
        )),
        "project.commit" => Some((
            "project_commit_user_only",
            "not allowed: only the user commits",
        )),
        _ => None,
    }
}

/// Why a chat's agent may not call `op`, in v2's words; `None` when it may.
pub fn agent_refusal(op: &faustian_proto::OpInfo) -> Option<String> {
    if !op.agents {
        return Some(format!(
            "{}: agents cannot do this; only the user can (in the chat tab or on the phone)",
            op.name
        ));
    }
    (!agent_may(op)).then(|| format!("not allowed: {} needs the {} grant", op.name, op.grant))
}

fn op_of(tool: &str) -> Option<&'static str> {
    match tool {
        "list_chats" => Some("team.list"),
        "read_chat" => Some("team.read"),
        "send_message" => Some("team.send"),
        "start_agent" => Some("team.start"),
        "wait_reply" => Some("team.wait"),
        "stop" => Some("team.stopTurn"),
        "set_chat_flag" => Some("team.flag"),
        "list_accounts" => Some("team.accounts"),
        "list_projects" => Some("team.projects"),
        "set_chat_option" => Some("team.option"),
        "create_project" => Some("team.createProject"),
        "answer_permission" => Some("team.permission"),
        "create_items" => Some("team.createItems"),
        "update_items" => Some("team.updateItems"),
        "get_limits" => Some("team.limits"),
        "set_limit" => Some("team.setLimit"),
        // An outside client's own (98k3ly): the MCP servers, each change an owner card.
        "list_mcp_servers" => Some("team.mcpServers"),
        "list_chat_mcp_servers" => Some("team.chatMcp"),
        "add_mcp_server" => Some("team.mcpAdd"),
        "edit_mcp_server" => Some("team.mcpEdit"),
        "set_mcp_server" => Some("team.mcpSet"),
        "remove_mcp_server" => Some("team.mcpRemove"),
        "set_chat_mcp_server" => Some("team.chatMcpSet"),
        _ => NOT_YET.iter().find(|t| t.0 == tool).map(|t| t.1),
    }
}

pub(crate) struct Conn {
    reader: BufReader<ReadHalf<faustian_link::transport::BoxIo>>,
    writer: WriteHalf<faustian_link::transport::BoxIo>,
    next: u64,
}

async fn serve(token: String, address: String, outside: bool) {
    let mut stdin = BufReader::new(tokio::io::stdin());
    // One writer: each answer is one whole line, whichever call ends first.
    let (out, mut lines) = tokio::sync::mpsc::unbounded_channel::<String>();
    let mut writer = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(line) = lines.recv().await {
            if stdout.write_all(line.as_bytes()).await.is_err() || stdout.flush().await.is_err() {
                return;
            }
        }
    });
    let session = std::sync::Arc::new(Session {
        idle: std::sync::Mutex::new(Vec::new()),
        protocol: std::sync::Mutex::new(VERSIONS[0]),
        token,
        address,
        outside,
    });
    let mut calls = tokio::task::JoinSet::new();
    loop {
        let line = tokio::select! {
            read = team::read_line(&mut stdin, LINE_MAX) => match read {
                Ok(Some(line)) => line,
                _ => break,
            },
            // Its reader is gone: nothing more can be answered.
            _ = &mut writer => return,
        };
        while calls.try_join_next().is_some() {}
        if line.trim().is_empty() {
            continue;
        }
        // A line that is not one JSON-RPC message is answered as v2's server answers it.
        let m = match serde_json::from_str::<Value>(&line) {
            Err(_) => {
                say(&out, &rpc_error(Value::Null, -32700, "Parse error"));
                continue;
            }
            Ok(m) if !m.is_object() => {
                say(&out, &rpc_error(Value::Null, -32600, "Invalid request"));
                continue;
            }
            Ok(m) => m,
        };
        // `initialize` needs no hub, and what it agrees on is for the messages after it: answered
        // here, before the next line is read.
        if m["method"] == "initialize" {
            if let Some(answer) = session.answer(&m).await {
                say(&out, &answer);
            }
            continue;
        }
        // Each other message on its own (v2's server handled each as it came): a call that
        // waits, for the user's card or an agent's reply, holds no other one up.
        let (session, out) = (session.clone(), out.clone());
        calls.spawn(async move {
            if let Some(answer) = session.answer(&m).await {
                say(&out, &answer);
            }
        });
    }
    // The client said all it had to say: what it asked is still answered, then the server ends
    // (v2's ended at once, and an answer on its way was lost).
    while calls.join_next().await.is_some() {}
    drop(out);
    let _ = writer.await;
}

/// `answer` as one line to the writer.
fn say(out: &tokio::sync::mpsc::UnboundedSender<String>, answer: &Value) {
    let mut line = answer.to_string();
    line.push('\n');
    let _ = out.send(line);
}

/// How many connections to the hub a stdio server keeps open between calls: one is all a client
/// that asks one thing at a time needs; those opened for calls at the same time beyond it close
/// once their call is answered.
const IDLE_KEPT: usize = 1;

/// A stdio server's session: its connections to the hub that no call is using, and the version
/// its `initialize` agreed on.
struct Session {
    idle: std::sync::Mutex<Vec<Conn>>,
    protocol: std::sync::Mutex<&'static str>,
    token: String,
    address: String,
    outside: bool,
}

impl Session {
    /// [`answer`] on a connection of its own: one no call is using, else a new one.
    async fn answer(&self, m: &Value) -> Option<Value> {
        let mut hub = self.idle.lock().unwrap().pop();
        let mut protocol = *self.protocol.lock().unwrap();
        let answered = answer(
            m,
            &mut hub,
            &mut protocol,
            &self.token,
            &self.address,
            self.outside,
        )
        .await;
        if m["method"] == "initialize" {
            *self.protocol.lock().unwrap() = protocol;
        }
        if let Some(conn) = hub {
            let mut idle = self.idle.lock().unwrap();
            if idle.len() < IDLE_KEPT {
                idle.push(conn);
            }
        }
        answered.map(|(a, _)| a)
    }
}

/// The answer to one JSON-RPC message (none for a notification: `notifications/initialized`, a
/// cancel), and whether the hub said the token no longer opens anything (`team_off`). `outside`:
/// for an MCP client outside Faustian, which lists the tools of its grants and is told what v2
/// told it. `protocol`: the version the session's `initialize` agreed on (the newest before
/// one).
pub(crate) async fn answer(
    m: &Value,
    hub: &mut Option<Conn>,
    protocol: &mut &'static str,
    token: &str,
    address: &str,
    outside: bool,
) -> Option<(Value, bool)> {
    let id = m.get("id").cloned()?;
    let mut off = false;
    let answer = match m["method"].as_str().unwrap_or("") {
        "initialize" => {
            let asked = m["params"]["protocolVersion"].as_str().unwrap_or("");
            *protocol = VERSIONS
                .into_iter()
                .find(|v| *v == asked)
                .unwrap_or(VERSIONS[0]);
            let instructions = if outside {
                OUTSIDE_INSTRUCTIONS
            } else {
                AGENT_INSTRUCTIONS
            };
            json!({"jsonrpc": "2.0", "id": id, "result": {
                "protocolVersion": *protocol,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "faustian", "title": "Faustian",
                    "version": env!("CARGO_PKG_VERSION")},
                "instructions": instructions,
            }})
        }
        "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
        "tools/list" => {
            let me = whoami(hub, token, address).await;
            let tools = if outside {
                client_tools(&grants_of(me.as_ref()))
            } else {
                agent_tools(me.as_ref())
            };
            json!({"jsonrpc": "2.0", "id": id, "result": {"tools": spoken(tools, protocol)}})
        }
        "tools/call" => {
            let name = m["params"]["name"].as_str().unwrap_or("");
            match op_of(name) {
                None => rpc_error(id, -32602, &format!("Unknown tool: {name}")),
                Some(op) => {
                    let (result, gone) =
                        call(hub, token, address, op, &m["params"], outside, protocol).await;
                    off = gone;
                    json!({"jsonrpc": "2.0", "id": id, "result": result})
                }
            }
        }
        "resources/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"resources": []}}),
        "prompts/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"prompts": []}}),
        method => rpc_error(id, -32601, &format!("Method not found: {method}")),
    };
    Some((answer, off))
}

/// A tool call's MCP result: the hub's answer as text (and structured), or its refusal; and
/// whether that refusal was `team_off`.
async fn call(
    hub: &mut Option<Conn>,
    token: &str,
    address: &str,
    op: &str,
    params: &Value,
    outside: bool,
    protocol: &str,
) -> (Value, bool) {
    let args = match &params["arguments"] {
        Value::Null => json!({}),
        a => a.clone(),
    };
    // What the caller reads of a refusal: an outside client whose token opens nothing is told
    // how to connect, as v2 told it.
    let refused = |e: &Value| {
        if outside && is_off(e) {
            OUTSIDE_NOT_CONNECTED.to_string()
        } else {
            refusal(e)
        }
    };
    if outside && token.is_empty() {
        return (failed(OUTSIDE_NOT_CONNECTED), false);
    }
    if hub.is_none() {
        match connect(token, address).await {
            Ok(c) => *hub = Some(c),
            Err(Dial::Refused(e)) => return (failed(&refused(&e)), is_off(&e)),
            Err(Dial::Down) => return (failed(NOT_RUNNING), false),
            Err(Dial::Silent) => return (failed(NOT_ANSWERING), false),
        }
    }
    let conn = hub.as_mut().expect("connected above");
    conn.next += 1;
    let id = conn.next;
    match ask(conn, &json!({"id": id, "op": op, "args": args})).await {
        Some(r) if r.get("result").is_some() => {
            let result = r["result"].clone();
            let text = serde_json::to_string_pretty(&result).unwrap_or_default();
            let mut answer = json!({"content": [{"type": "text", "text": text}]});
            if structured(protocol) {
                answer["structuredContent"] = result;
            }
            (answer, false)
        }
        Some(r) => (failed(&refused(&r["error"])), is_off(&r["error"])),
        None => {
            // The connection ended under the call: whether the token still opens anything (a
            // removed client's does not) is asked again; the call is not sent twice.
            *hub = None;
            match connect(token, address).await {
                Err(Dial::Refused(e)) => (failed(&refused(&e)), is_off(&e)),
                Ok(c) => {
                    *hub = Some(c);
                    (failed(NOT_RUNNING), false)
                }
                Err(Dial::Down) => (failed(NOT_RUNNING), false),
                Err(Dial::Silent) => (failed(NOT_ANSWERING), false),
            }
        }
    }
}

/// The grants of the outside client `token` is the token of, as the hub says them; v2's
/// defaults (reading and messaging) when the hub is not there or does not know the token.
/// Who the caller is, as the hub says it (`team.whoami`): an outside client's grants, or for a
/// chat's agent the user's switches its tools hang on (`agentsIf`); none without the hub.
async fn whoami(hub: &mut Option<Conn>, token: &str, address: &str) -> Option<Value> {
    if hub.is_none() {
        *hub = Some(connect(token, address).await.ok()?);
    }
    let conn = hub.as_mut().expect("connected above");
    conn.next += 1;
    let id = conn.next;
    match ask(conn, &json!({"id": id, "op": "team.whoami", "args": {}})).await {
        Some(r) => r.get("result").cloned(),
        None => {
            *hub = None;
            None
        }
    }
}

/// An outside client's grants as [`whoami`] gave them; v2's defaults without the hub.
fn grants_of(me: Option<&Value>) -> Vec<String> {
    match me.and_then(|m| m["grants"].as_array()) {
        Some(g) => g
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        None => clients::GRANTS
            .iter()
            .filter(|(_, on)| *on)
            .map(|(g, _)| (*g).to_string())
            .collect(),
    }
}

/// The tools a chat's agent lists: [`tools`], but for one whose op is the agent's only while the
/// user lets it (`agentsIf`, as `mayCreateProjects` for create_project) and the user does not,
/// or the hub does not say so (v2's server: such a tool is not listed then).
fn agent_tools(me: Option<&Value>) -> Value {
    let open = |tool: &Value| {
        let row = tool["name"].as_str().and_then(op_of).and_then(table_op);
        match row.and_then(|r| r.agents_if) {
            Some(flag) => me.is_some_and(|m| m[flag] == true),
            None => true,
        }
    };
    Value::Array(
        tools()
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| open(t))
            .cloned()
            .collect(),
    )
}

/// The tools an outside client with `grants` lists: those of its grants among the ones open to
/// outside clients ([`clients::CLIENT_OPS`]).
fn client_tools(grants: &[String]) -> Value {
    let open = |tool: &Value| {
        let op = tool["name"].as_str().and_then(op_of);
        op.is_some_and(|op| clients::CLIENT_OPS.contains(&op))
            && op
                .and_then(table_op)
                .is_some_and(|row| grants.iter().any(|g| g == row.grant))
    };
    Value::Array(
        all_tools()
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| open(t))
            .cloned()
            .collect(),
    )
}

/// The hub's refusal of a token that opens nothing (a chat closed, a session ended).
fn is_off(e: &Value) -> bool {
    e["code"] == "team_off"
}

/// A JSON-RPC error answer.
fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// `tools` as `protocol` has them (v2's server): each with its annotations (read-only when its
/// op is of the read grant; nothing outside Faustian), and with structured results an output
/// schema.
fn spoken(tools: Value, protocol: &str) -> Value {
    let mut tools = tools;
    for tool in tools.as_array_mut().into_iter().flatten() {
        let read = tool["name"]
            .as_str()
            .and_then(op_of)
            .and_then(table_op)
            .is_some_and(|row| row.grant == "read");
        tool["annotations"] = json!({"readOnlyHint": read, "openWorldHint": false});
        if structured(protocol) {
            tool["outputSchema"] = json!({"type": "object", "additionalProperties": true});
        }
    }
    tools
}

fn failed(message: &str) -> Value {
    json!({"content": [{"type": "text", "text": message}], "isError": true})
}

/// A refusal as the agent reads it: its code, then the hub's words.
fn refusal(e: &Value) -> String {
    let message = e["message"].as_str().unwrap_or("refused");
    match e["code"].as_str() {
        Some(code) => format!("{code}: {message}"),
        None => message.to_string(),
    }
}

/// Why the team socket was not opened: the hub refused the token (its error), it is not
/// reachable, or it took the connection and said nothing in [`HELLO_WAIT`] (it hangs).
pub(crate) enum Dial {
    Refused(Value),
    Down,
    Silent,
}

/// How long the hub has to answer a connection's token, from when it took the connection (a hub
/// that is still starting is not timed before it takes it). One that says nothing (it hangs) is
/// not waited for longer: the call is answered here, [`NOT_ANSWERING`] (v2's server: 3 s).
pub const HELLO_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// The team socket at `address`, opened with `token` (the hub checks it): its answer waited
/// for [`HELLO_WAIT`] once the hub took the connection.
pub(crate) async fn connect(token: &str, address: &str) -> Result<Conn, Dial> {
    if token.is_empty() || address.is_empty() {
        return Err(Dial::Down);
    }
    let target = faustian_link::Target::from(team::address_from(address));
    let dialed = target.dial().await.map_err(|_| Dial::Down)?;
    let (r, w) = tokio::io::split(dialed.io);
    let mut conn = Conn {
        reader: BufReader::new(r),
        writer: w,
        next: 0,
    };
    match tokio::time::timeout(HELLO_WAIT, ask(&mut conn, &json!({"token": token}))).await {
        Ok(Some(r)) if r["ok"] == true => Ok(conn),
        Ok(Some(r)) => Err(Dial::Refused(r["error"].clone())),
        Ok(None) => Err(Dial::Down),
        Err(_) => Err(Dial::Silent),
    }
}

/// Sends one line and reads the answer; none when the connection broke.
/// Whether the hub still takes the connection's token: asked (`team.check`) at each request
/// the endpoint answers itself (`initialize`, `tools/list`, `ping`), so that one whose chat
/// slept or closed is refused there too, not only at its next tool call.
pub(crate) async fn still_open(hub: &mut Option<Conn>) -> bool {
    let Some(conn) = hub.as_mut() else {
        return false;
    };
    conn.next += 1;
    let id = conn.next;
    ask(conn, &json!({"id": id, "op": "team.check", "args": {}}))
        .await
        .is_some_and(|r| r.get("result").is_some())
}

async fn ask(conn: &mut Conn, msg: &Value) -> Option<Value> {
    let mut line = msg.to_string();
    line.push('\n');
    conn.writer.write_all(line.as_bytes()).await.ok()?;
    conn.writer.flush().await.ok()?;
    let answer = team::read_line(&mut conn.reader, LINE_MAX).await.ok()??;
    serde_json::from_str(&answer).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tools v2 had take v2's arguments, as v2's server described them
    /// (`tests/fixtures/v2_mcp_tools.json`): each argument's type and limits, and what is
    /// required; an outside client written for v2 calls them unchanged. The words may be the
    /// team's. Apart: `machine` (another computer's chats), which waits for the machines item
    /// (2fv6gv); `start_agent`'s nickname, one more the team takes. Every tool v2 had is
    /// listed, the ones whose ops wait for their items ([`NOT_YET`]) too.
    #[test]
    fn the_tools_v2_had_take_v2s_arguments() {
        let v2: Value =
            serde_json::from_str(include_str!("../tests/fixtures/v2_mcp_tools.json")).unwrap();
        let v2 = v2["tools"].as_object().unwrap();
        let ours = all_tools();
        let ours = ours.as_array().unwrap();
        let words = |p: &Value| {
            let mut p = p.clone();
            if let Some(o) = p.as_object_mut() {
                o.remove("description");
            }
            p
        };
        let mut same = 0;
        for tool in ours {
            let name = tool["name"].as_str().unwrap();
            let Some(theirs) = v2.get(name) else {
                continue;
            };
            same += 1;
            let mine = &tool["inputSchema"];
            let extra: &[&str] = if name == "start_agent" {
                &["nickname"]
            } else {
                &[]
            };
            let props = mine["properties"].as_object().unwrap();
            let wanted = theirs["properties"].as_object().unwrap();
            for (arg, spec) in wanted.iter().filter(|(a, _)| *a != "machine") {
                let Some(have) = props.get(arg) else {
                    panic!("{name} has no argument {arg} (v2's: {spec})");
                };
                assert_eq!(&words(have), spec, "{name}'s {arg}");
            }
            for arg in props.keys() {
                assert!(
                    wanted.contains_key(arg) || extra.contains(&arg.as_str()),
                    "{name} takes {arg}, which v2's did not"
                );
            }
            let required = |s: &Value| -> Vec<String> {
                s["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|r| *r != "machine")
                    .map(str::to_string)
                    .collect()
            };
            assert_eq!(required(mine), required(theirs), "{name}'s required");
            assert_eq!(mine["type"], "object", "{name}");
            assert_eq!(mine["additionalProperties"], false, "{name}");
        }
        // Every tool v2 had is listed (NOT_YET's among them, until their items bring their ops).
        assert_eq!(same, v2.len(), "every tool v2 had");
        for (tool, op, item, _) in NOT_YET {
            assert!(v2.contains_key(*tool), "{tool} is not v2's");
            assert_eq!(op_of(tool), Some(*op), "{tool}");
            let listed = ours.iter().find(|t| t["name"] == *tool).unwrap();
            assert!(
                listed["description"].as_str().unwrap().ends_with(&format!(
                    "(work item {item}): a call is refused with not_yet."
                )),
                "{listed}"
            );
            let (named, said, words) = not_yet_notice(op).unwrap();
            assert_eq!((named, said), (*tool, *item));
            assert!(words.starts_with(&format!("{tool} is not in this Faustian yet")));
        }
    }

    /// HUB-32: what a chat's token may do is v2's table, tool by tool. v2 (extension/remote/
    /// agents.js) gave a chat `AGENT_GRANTS` = read, message, start, items, jobs, browser, and
    /// refused an op `agents: false` or one whose grant (or `agentGrant`) is not among them:
    ///
    /// | tool | op | grant | agent |
    /// |---|---|---|---|
    /// | list_chats, read_chat | chats.list, chat.read | read | yes |
    /// | send_message, wait_reply, stop, set_chat_option | chat.send, reply.wait, chat.stop, chat.setOption | message | yes |
    /// | answer_permission | permission.answer | permissions, `agents: false` | no |
    /// | start_agent | agent.start | start | yes |
    /// | list_accounts, list_projects, list_machines | accounts.list, projects.list, machines.list | read | yes |
    /// | create_project | project.create | projects, `agentGrant` items | yes (while `agentsIf` lets it) |
    /// | create_items, update_items | items.create, items.update | items | yes (as its item lets it) |
    /// | get_limits | limits.list | read | yes (v3's own, plan/18: reading only) |
    /// | set_limit | limits.agentSet | control, `agentGrant` message | yes (v3's own, plan/18 §2: a protective or security limit on the user's card) |
    /// | list_jobs, run_job, job_history, get_run, cancel_run | jobs.* , runs.* | jobs | yes |
    /// | create_job, update_job | jobs.create, jobs.update | jobsAdmin, `agents: false` | no |
    /// | the 8 browser tools | browser.* | browser | yes (while `agentsIf` lets it) |
    ///
    /// v3's own: set_chat_flag (message) yes; changes_* (changes, changesDecide) and editor_apply
    /// (edit) no, by the same rule.
    #[test]
    fn an_agent_may_what_v2s_table_lets_it_and_nothing_else() {
        let yes = [
            "list_chats",
            "read_chat",
            "send_message",
            "wait_reply",
            "stop",
            "start_agent",
            "set_chat_option",
            "set_chat_flag",
            "list_accounts",
            "list_projects",
            "create_project",
            "create_items",
            "update_items",
            "get_limits",
            "set_limit",
            "list_machines",
            "list_jobs",
            "run_job",
            "job_history",
            "get_run",
            "cancel_run",
            "open_browser_page",
            "list_browser_pages",
            "navigate_page",
            "read_page",
            "screenshot_page",
            "click_element",
            "type_in_page",
            "close_browser_page",
        ];
        let no = [
            "answer_permission",
            "list_mcp_servers",
            "list_chat_mcp_servers",
            "add_mcp_server",
            "edit_mcp_server",
            "set_mcp_server",
            "remove_mcp_server",
            "set_chat_mcp_server",
            "create_job",
            "update_job",
            "changes_list",
            "changes_get",
            "changes_diff",
            "changes_decide",
            "editor_apply",
        ];
        let mut seen = Vec::new();
        for op in faustian_proto::OPS.iter().filter(|o| o.tool.is_some()) {
            let tool = op.tool.unwrap();
            let want = if yes.contains(&tool) {
                true
            } else if no.contains(&tool) {
                false
            } else {
                panic!("{tool} is in neither column of the table");
            };
            assert_eq!(agent_may(op), want, "{tool}");
            assert_eq!(agent_refusal(op).is_none(), want, "{tool}");
            seen.push(tool);
        }
        seen.sort();
        let mut all: Vec<&str> = yes.iter().chain(no.iter()).copied().collect();
        all.sort();
        assert_eq!(seen, all, "every tool of the table, once");
        // v2's words.
        let op = |t: &str| {
            faustian_proto::OPS
                .iter()
                .find(|o| o.tool == Some(t))
                .unwrap()
        };
        assert_eq!(
            agent_refusal(op("answer_permission")).unwrap(),
            "permission.answer: agents cannot do this; only the user can (in the chat tab or on \
             the phone)"
        );
        assert_eq!(
            agent_refusal(op("changes_list")).unwrap(),
            "not allowed: changes.list needs the changes grant"
        );
        // What the server lists is all the table lets an agent do, and each is a team op the
        // hub checks again.
        for t in tools().as_array().unwrap() {
            let name = t["name"].as_str().unwrap();
            assert!(agent_may(op(name)), "{name} is listed but not an agent's");
            let team = op_of(name).unwrap();
            assert_eq!(table_op(team).map(|o| o.tool), Some(Some(name)), "{name}");
        }
    }

    /// A team op's arguments are checked as v2's hub checked them: against the tool's own list
    /// (a terminal's argument the tool leaves out is unknown too) and the op table's limits.
    #[test]
    fn a_team_ops_arguments_are_checked_against_its_tool_and_the_table() {
        let args = |v: Value| v.as_object().unwrap().clone();
        assert_eq!(
            bad_args("team.read", &args(json!({"chat": "a", "limit": 100}))),
            None
        );
        assert_eq!(
            bad_args("team.read", &args(json!({"chat": "a", "limit": 1000}))),
            Some("chat.read: limit must be at most 100".into())
        );
        assert_eq!(
            bad_args("team.read", &args(json!({"chat": "a", "nope": 1}))),
            Some("chat.read: unknown argument nope".into())
        );
        assert_eq!(
            bad_args(
                "team.send",
                &args(json!({"chat": "a", "text": "hi", "queue": true}))
            ),
            Some("chat.send: unknown argument queue".into())
        );
        assert_eq!(
            bad_args(
                "team.send",
                &args(json!({"chat": "a", "text": "hi", "wait": true, "timeoutSeconds": 30}))
            ),
            None
        );
        assert!(
            bad_args(
                "team.start",
                &args(json!({"prompt": "go", "worktree": true}))
            )
            .is_some_and(|w| w == "agent.start: unknown argument worktree")
        );
        // A start names its account and folder, as v2's did; its first message is its choice.
        assert_eq!(
            bad_args("team.start", &args(json!({"prompt": "go"}))),
            Some("agent.start: account is required".into())
        );
        assert_eq!(
            bad_args("team.start", &args(json!({"account": "a", "prompt": "go"}))),
            Some("agent.start: folder is required".into())
        );
        let start = json!({"account": "a", "folder": "f"});
        assert_eq!(bad_args("team.start", &args(start)), None);
        assert_eq!(
            bad_args(
                "team.start",
                &args(json!({"account": "a", "folder": "f", "prompt": "x".repeat(100_000)}))
            ),
            None
        );
        assert_eq!(
            bad_args(
                "team.start",
                &args(json!({"account": "a", "folder": "f", "prompt": "x".repeat(100_001)}))
            ),
            Some("agent.start: prompt is too long".into())
        );
        assert_eq!(
            bad_args(
                "team.start",
                &args(json!({"account": "a", "folder": "f", "nickname": "x".repeat(201)}))
            ),
            Some("agent.start: nickname is too long".into())
        );
        assert!(
            bad_args("team.list", &args(json!({"state": 3})))
                .is_some_and(|w| w.starts_with("chats.list:")),
        );
        // A limit's change takes limits.set's arguments, and no chat: the agent's own.
        assert_eq!(
            bad_args(
                "team.setLimit",
                &args(json!({"key": "ui.fontSize", "value": 15}))
            ),
            None
        );
        assert_eq!(
            bad_args("team.setLimit", &args(json!({"value": 15}))),
            Some("limits.agentSet: key is required".into())
        );
        assert_eq!(
            bad_args(
                "team.setLimit",
                &args(json!({"key": "ui.fontSize", "value": "big"}))
            ),
            Some("limits.agentSet: value must be a whole number".into())
        );
        // An op no tool has is the op's own business.
        assert_eq!(bad_args("team.stop", &args(json!({"anything": 1}))), None);
    }

    /// CLI-1.13: the MCP tools are made from the op table (`schema/ops.json`), so a tool and
    /// its op cannot drift apart. Each tool, the agents' and the outside clients' own, is the
    /// table's tool of its op; each of its arguments is one of the op's, with the table's type,
    /// limits and choices (only its words may be the team's); what it requires the op requires;
    /// it takes no other argument. An op given a tool in the table is listed or waits in
    /// `NOT_YET` / the CLI's `NO_TOOL_YET` (`tests/ops_coverage.rs`).
    #[test]
    fn every_tools_arguments_are_the_op_tables() {
        let without_words = |v: &Value| {
            let mut v = v.clone();
            if let Some(o) = v.as_object_mut() {
                o.remove("description");
            }
            v
        };
        let tools = all_tools();
        assert!(tools.as_array().unwrap().len() > 30);
        for t in tools.as_array().unwrap() {
            let name = t["name"].as_str().unwrap();
            let op = faustian_proto::generated::ops::OPS
                .iter()
                .find(|o| o.tool == Some(name))
                .unwrap_or_else(|| panic!("{name} is no tool of the op table"));
            let table = from_ops(op.name);
            assert_eq!(table["name"], name);
            let (mine, theirs) = (&t["inputSchema"], &table["inputSchema"]);
            assert_eq!(mine["type"], "object", "{name}");
            assert_eq!(
                mine["additionalProperties"], theirs["additionalProperties"],
                "{name}"
            );
            for (k, p) in mine["properties"].as_object().unwrap() {
                let Some(q) = theirs["properties"].get(k) else {
                    panic!("{name}: {k} is no argument of {}", op.name);
                };
                assert_eq!(without_words(p), without_words(q), "{name}.{k}");
            }
            let required = |s: &Value| -> Vec<String> {
                s["required"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|r| r.as_str().map(str::to_string))
                    .collect()
            };
            let kept = mine["properties"].as_object().unwrap();
            let want: Vec<String> = required(theirs)
                .into_iter()
                .filter(|r| kept.contains_key(r))
                .collect();
            assert_eq!(required(mine), want, "{name}: required");
        }
    }

    /// Once the tools are listed, what the server keeps of the op table is the ops its tools are
    /// made of, each once, and no other op: a chat's server does not hold the whole table.
    #[test]
    fn the_tools_keep_only_their_ops_of_the_table() {
        // The agents' tools and the outside clients' own (answer_permission).
        let tools = all_tools();
        let mut kept: Vec<&str> = kept_ops()
            .iter()
            .map(|o| o["name"].as_str().unwrap())
            .collect();
        kept.sort_unstable();
        let mut wanted = TABLE_OPS.to_vec();
        wanted.sort_unstable();
        assert_eq!(kept, wanted);
        assert!(kept.len() < faustian_proto::generated::ops::OPS.len());
        // Each kept op is one a listed tool is made of.
        for op in TABLE_OPS {
            let tool = faustian_proto::generated::ops::OPS
                .iter()
                .find(|o| o.name == *op)
                .and_then(|o| o.tool)
                .unwrap_or_else(|| panic!("{op} has no tool"));
            assert!(
                tools.as_array().unwrap().iter().any(|t| t["name"] == tool),
                "{op} is kept, but no tool {tool} is listed"
            );
        }
    }

    /// Each tool is a tool of the op table (v2's name; `create_items` the name v2's planner's
    /// prompt gives it and `update_items` its pair, where v2's table had no tool for either) and reaches a hub
    /// op; the ones made from the table take what it says, as v2's tools did, without the
    /// terminal's arguments.
    #[test]
    fn the_tools_are_v2s_tools_and_each_reaches_the_hub() {
        let tools = tools();
        let mut names = Vec::new();
        for t in tools.as_array().unwrap() {
            let name = t["name"].as_str().unwrap();
            assert!(op_of(name).is_some(), "{name} reaches no hub op");
            let op = faustian_proto::generated::ops::OPS
                .iter()
                .find(|o| o.tool == Some(name))
                .unwrap_or_else(|| panic!("{name} is no tool of the op table"));
            if [
                "list_chats",
                "read_chat",
                "wait_reply",
                "stop",
                "set_chat_flag",
                "list_accounts",
                "list_projects",
                "set_chat_option",
                "create_project",
                "create_items",
                "update_items",
                "get_limits",
            ]
            .contains(&name)
            {
                let schema = &t["inputSchema"];
                // Never the folders to look in: the app's only.
                let args: Vec<&str> = op
                    .args
                    .iter()
                    .filter(|a| !a.cli && a.name != "folders")
                    .map(|a| a.name)
                    .collect();
                let props = schema["properties"].as_object().unwrap();
                assert_eq!(props.keys().map(String::as_str).collect::<Vec<_>>(), args);
                let required: Vec<&str> = op
                    .args
                    .iter()
                    .filter(|a| a.required)
                    .map(|a| a.name)
                    .collect();
                assert_eq!(schema["required"], json!(required), "{name}");
                assert_eq!(schema["additionalProperties"], false, "{name}");
                // The team's own words where its op is narrower ([`team_words`]).
                if !["list_chats", "read_chat"].contains(&name) {
                    let words = agents_words(op.name).unwrap_or(op.description);
                    assert_eq!(t["description"], words, "{name}");
                }
            }
            assert!(!names.contains(&name), "{name} twice");
            names.push(name);
        }
        assert_eq!(
            names,
            [
                "list_chats",
                "read_chat",
                "send_message",
                "start_agent",
                "wait_reply",
                "stop",
                "set_chat_flag",
                "list_accounts",
                "list_projects",
                "set_chat_option",
                "create_project",
                "create_items",
                "update_items",
                "get_limits",
                "set_limit",
                "list_machines",
                "list_jobs",
                "run_job",
                "job_history",
                "get_run",
                "cancel_run",
                "open_browser_page",
                "list_browser_pages",
                "navigate_page",
                "read_page",
                "screenshot_page",
                "click_element",
                "type_in_page",
                "close_browser_page"
            ]
        );
        // A page is v2's, and the hub reads it within the same bounds.
        let page = &tools[1]["inputSchema"]["properties"];
        assert_eq!(page["limit"]["maximum"], json!(team::limits::READ_LIMIT));
        assert_eq!(
            (&page["maxChars"]["minimum"], &page["maxChars"]["maximum"]),
            (
                &json!(team::limits::READ_ITEM_MIN),
                &json!(team::limits::READ_ITEM_MAX)
            )
        );
        // The table's limits come along: the team waits as long as they say at most.
        let wait = &tools[4]["inputSchema"]["properties"]["timeoutSeconds"];
        assert_eq!(wait["maximum"], json!(team::limits::WAIT_MAX));
        let flag = &tools[6]["inputSchema"]["properties"]["flag"];
        assert_eq!(flag["enum"], json!(["starred", "important"]));
    }

    /// What an agent never gets is not named in its tool's words either.
    #[test]
    fn list_accounts_names_nothing_its_agent_does_not_get() {
        let words = from_ops("accounts.list")["description"].to_string();
        for field in ["signIn ", "signIn {", "setup", "auth", "keychain", "folder"] {
            assert!(!words.contains(field), "{field:?}: {words}");
        }
        assert!(words.contains("rateLimit") && words.contains("signInNote"));
    }

    /// An argument for the user's terminal only is not the agent's.
    #[test]
    fn a_terminals_argument_is_left_out_of_a_tool() {
        let send = from_ops("chat.send");
        assert!(
            send["inputSchema"]["properties"].get("queue").is_none(),
            "{send}"
        );
        assert!(send["inputSchema"]["properties"].get("text").is_some());
    }
}
