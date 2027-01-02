//! Every `faustian` command (plan/11 §3.3, §2.2, §12), as data. The clap tree ([`crate::tree`]),
//! `help --json` and the op coverage all read this one table.
//!
//! A command's `args` are written as plan/11 writes them:
//!
//! | Token | Meaning |
//! |---|---|
//! | `<chat>` / `[chat]` | a required / optional positional |
//! | `<file>...` | a positional that takes several values |
//! | `<state:on\|off>` | a positional with these values only |
//! | `--wait` | a switch |
//! | `--timeout S` | a flag with a value (`S` is its name in the help) |
//! | `--attach FILE...` | a flag that may be given several times |
//! | `--until idle\|end` | a flag with these values only |
//! | `--account A!` | a required flag |
//! | `-o/--out FILE` | a flag with a short form |
//!
//! A command whose handler is not written yet still parses; running it says so
//! (`not-available`, exit 1). The items that write them (b5s5ej, rfmv8x, …) add a handler in
//! [`crate::cmd`] and never touch this table for that.

/// What a command prints (plan/11 §3.3's "Out" column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    /// One JSON document with `--json`, text without.
    Json,
    /// JSON Lines, one event a line (plan/11 §4.1 "Stream").
    Stream,
    /// A document, or a stream when it waits (`--wait`, `--stream`).
    JsonOrStream,
    /// Text only (a completion script, a unified diff).
    Text,
    /// Its own protocol on stdio, or an interactive terminal (`mcp serve`, `docker shell`).
    Interactive,
}

impl Out {
    pub fn word(self) -> &'static str {
        match self {
            Out::Json => "json",
            Out::Stream => "stream",
            Out::JsonOrStream => "json|stream",
            Out::Text => "text",
            Out::Interactive => "interactive",
        }
    }
}

/// One command.
#[derive(Debug, Clone, Copy)]
pub struct Cmd {
    /// Its words after `faustian`: `"chat send"`.
    pub path: &'static str,
    /// Its arguments, in the grammar of the module docs.
    pub args: &'static str,
    pub out: Out,
    /// v2's top-level words that run it (`"chats"` for `chat list`): hidden aliases, never
    /// removed (plan/11 §12). A word with a space is an alias under a noun (`"machine accept"`).
    pub v2: &'static [&'static str],
    pub about: &'static str,
    /// Left out of the short help (`help --all` lists it).
    pub hidden: bool,
}

const fn c(path: &'static str, args: &'static str, out: Out, about: &'static str) -> Cmd {
    Cmd {
        path,
        args,
        out,
        v2: &[],
        about,
        hidden: false,
    }
}

const fn v2(
    path: &'static str,
    args: &'static str,
    out: Out,
    v2: &'static [&'static str],
    about: &'static str,
) -> Cmd {
    Cmd {
        path,
        args,
        out,
        v2,
        about,
        hidden: false,
    }
}

const fn hidden(path: &'static str, args: &'static str, out: Out, about: &'static str) -> Cmd {
    Cmd {
        path,
        args,
        out,
        v2: &[],
        about,
        hidden: true,
    }
}

use Out::{Interactive as I, Json as J, JsonOrStream as JS, Stream as S, Text as T};

/// A noun: its word, what it is, and whether `faustian <noun>` alone runs its `list`
/// (plan/11 §3.1; a noun without one prints its help).
#[derive(Debug, Clone, Copy)]
pub struct Noun {
    pub word: &'static str,
    pub about: &'static str,
    /// The verb `faustian <noun>` alone runs.
    pub default: Option<&'static str>,
    /// v2's word for the noun (`machine` for `computer`).
    pub v2: Option<&'static str>,
}

const fn n(word: &'static str, about: &'static str, default: Option<&'static str>) -> Noun {
    Noun {
        word,
        about,
        default,
        v2: None,
    }
}

#[rustfmt::skip]
pub const NOUNS: &[Noun] = &[
    n("chat", "Chats: list, read, follow, send, start and stop", Some("list")),
    n("perm", "Permission cards: list, wait, answer", Some("list")),
    n("agent", "Agent tools and their adapters", Some("list")),
    n("account", "Accounts and their use", Some("list")),
    n("project", "Projects", Some("list")),
    n("item", "A project's work items", Some("list")),
    n("plan", "An item's plan", None),
    n("review", "Items and change sets waiting for review", Some("list")),
    n("changes", "What agents changed: see, accept, reject", Some("list")),
    n("job", "Scheduled jobs", Some("list")),
    n("run", "Job runs", Some("list")),
    n("browser", "The agent browser's pages", Some("pages")),
    n("preview", "The app's preview pane", None),
    n("device", "Simulators, emulators and their runs", Some("list")),
    n("docker", "Docker engines, projects and containers", None),
    Noun {
        word: "computer",
        about: "Paired computers",
        default: Some("list"),
        v2: Some("machine"),
    },
    n("phone", "Paired phones", Some("list")),
    n("mcp", "The MCP server and outside MCP clients", None),
    n("settings", "Settings", Some("list")),
    n("update", "Updates", None),
    n("daemon", "faustiand: start, stop, logs, service", None),
    n("hub", "The hub's life-cycle files, read without connecting", None),
    n("ui", "The app's windows, panes, actions and keymap", None),
];

/// Every command, in the order `help` lists them.
#[rustfmt::skip]
pub const COMMANDS: &[Cmd] = &[
    // Overview and introspection
    v2("status", "", J, &["status"], "Whether the hub runs, and what it serves; exit 3 if not"),
    c("whoami", "", J, "Who this caller is to the hub: kind, grants, chat, computer"),
    c("doctor", "--fix", J, "Check sockets, cookie, PATH, agent tools and more; exit 1 if any fails"),
    c("events", "--kind K... --chat C... --since SEQ", S, "Hub-wide events"),
    c("call", "<op> --args JSON --stream", JS, "Call one hub op as it is"),
    c("schema", "[command]... --ops --events --items", J, "JSON Schemas: the CLI's output, the ops, events, chat items"),
    c("version", "", J, "The CLI's, hub's, protocol's and schema's versions, and the channel"),
    c("help", "[words]... --all --agents", J, "Help for a command; --json gives the whole tree"),
    c("usage", "--account A --tool T --since DATE --until DATE --by day|account|tool|model --days 1|7|30", J, "Token use from the usage log"),
    c("open", "[paths]... --line N --new-window --wait", J, "Open files or folders in the app"),
    c("completion", "<shell:bash|zsh|fish|powershell|elvish>", T, "A shell completion script"),
    hidden("__complete", "[words]...", T, "Completion engine (shells call it)"),
    c("bench", "<scenario> -o/--out FILE", J, "Run a benchmark scenario"),
    // Chats
    v2("chat list", "--waiting --tool T --folder F --window W --state S --all-machines", J, &["chats"], "Chats, with their state"),
    v2("chat show", "<chat> --last N --before AT --all --max-chars N --full", J, &["show"], "A chat's messages and steps"),
    v2("chat follow", "<chat> --last N --until idle|end|permission --since SEQ --no-reconnect", S, &["follow"], "Follow a chat as it goes"),
    v2("chat send", "<chat> <text> --stdin --attach FILE... --queue --steer --wait --on-permission fail|ask|wait|reject", JS, &["send"], "Send a message (`-` reads it from stdin)"),
    c("chat wait", "<chat> --message ID --until idle|reply --on-permission fail|ask|wait|reject", JS, "Wait until a chat is idle or replied"),
    v2("chat stop", "<chat>", J, &["stop"], "Stop a chat's turn"),
    v2("chat start", "--account A! --folder F --prompt T --prompt-file F --continue SESSION --nickname N --mode M --model M --wait --on-permission fail|ask|wait|reject", JS, &["start"], "Start an agent in a new chat"),
    v2("chat close", "<chat>", J, &["close"], "Close a chat (--yes if it is at work)"),
    v2("chat rename", "<chat> <nickname>", J, &["rename"], "Rename a chat"),
    v2("chat history", "--account A --folder F --limit N", J, &["history"], "Closed chats"),
    v2("chat resume", "<session> --account A", J, &["resume"], "Open a closed chat again"),
    c("chat export", "<chat> -o/--out FILE --format jsonl|md", J, "Write a chat to a file"),
    v2("chat reveal", "<chat>", J, &["reveal"], "Show a chat in the app's window"),
    v2("chat flag", "<chat> <flag> <state:on|off>", J, &["flag"], "Star or mark a chat"),
    v2("chat forget", "<chat>", J, &["forget"], "Delete a closed chat from the history"),
    c("chat body", "<chat> <item>", J, "One item's full text"),
    c("chat link", "<a> <b>", J, "Link two chats"),
    c("chat handover", "<chat> --to ACCOUNT!", J, "Hand a chat over to another account"),
    v2("chat mode", "<chat> [value]", J, &["mode"], "A chat's mode; with a value, set it"),
    v2("chat model", "<chat> [value]", J, &["model"], "A chat's model; with a value, set it"),
    v2("chat effort", "<chat> [value]", J, &["effort"], "A chat's effort; with a value, set it"),
    v2("chat auto-approve", "<chat> <state:on|off>", J, &["auto-approve"], "Turn a chat's auto-approval on or off"),
    // Permission cards
    v2("perm list", "[chat] --all-machines", J, &["permissions"], "Open permission cards"),
    v2("perm allow", "<chat> --card ID --always", J, &["allow"], "Allow a chat's card"),
    v2("perm reject", "<chat> --card ID", J, &["reject"], "Reject a chat's card"),
    v2("perm decide", "<chat> --card ID! --option ID!", J, &["decide"], "Answer a card with one of its options"),
    c("perm wait", "[chat] --all-machines", J, "Wait for the first open card"),
    c("perm watch", "[chats]... --auto-reject-after S", S, "Watch cards and answer them here"),
    // Agents, accounts
    c("agent list", "", J, "Agent tools: installed, version, adapter"),
    c("agent doctor", "[tool]", J, "Check an agent tool"),
    c("agent install", "<tool>", J, "Install an agent tool's adapter"),
    c("agent update", "[tool]", J, "Update adapters"),
    v2("account list", "--usage", J, &["accounts"], "Accounts, with their use"),
    c("account show", "<account>", J, "One account"),
    c("account add", "--tool T! --label L! --dir D --group G --env-pass NAME... --color C", J, "Add an account"),
    c("account remove", "<account> --keep-files", J, "Remove an account"),
    c("account rename", "<account> <label>", J, "Rename an account"),
    c("account group", "<account> <group>", J, "Move an account to a group"),
    c("account login", "<account>", J, "Sign an account in"),
    c("account logout", "<account>", J, "Sign an account out"),
    // Projects, items, plans, review
    v2("project list", "", J, &["projects"], "Projects"),
    c("project show", "[project]", J, "A project's overview"),
    v2("project create", "<folder> --name N", J, &["project new"], "Make a folder a project"),
    c("project commit", "<project>", J, "Commit a project's item files"),
    v2("item list", "<project> --status S --assignee CHAT", J, &["items"], "A project's items"),
    c("item show", "<item> --project P", J, "One item"),
    v2("item create", "<project> --title T --body-file F --parent ITEM", J, &["item add"], "Add an item"),
    c("item edit", "<item>", J, "Edit an item"),
    c("item move", "<item>", J, "Move an item"),
    c("item delete", "<item>", J, "Delete an item"),
    c("item accept", "<item> --comment T --project P", J, "Accept an item"),
    c("item reopen", "<item> --comment T --project P", J, "Reopen an item"),
    c("item drop", "<item> --comment T --project P", J, "Drop an item"),
    c("item start", "<item> --account A --main --wait --project P", JS, "Start an item's agent"),
    c("item continue", "<item> --account A --wait --project P", JS, "Continue an item's agent"),
    c("item answer", "<item> [answer] --text T --project P", J, "Answer an item's question"),
    c("plan start", "<item>", J, "Start an item's plan"),
    c("plan accept", "<item>", J, "Accept a plan"),
    c("plan discard", "<item>", J, "Discard a plan"),
    c("plan versions", "<item>", J, "A plan's versions"),
    c("plan save", "<item>", J, "Save a plan"),
    c("plan drop", "<item>", J, "Drop a plan"),
    c("review list", "--project P", J, "Items and change sets waiting for review"),
    c("review start", "<item>", J, "Start reviewing an item"),
    c("review submit", "<item> --verdict accept|changes --notes T", J, "Submit a review"),
    c("changes list", "[chat] --project P --status open|all", J, "Change sets"),
    c("changes show", "<set>", J, "A change set's files and hunks"),
    c("changes diff", "<set> --file F --unified N", T, "A change set as a unified diff"),
    c("changes accept", "<set> --file F... --hunk ID... --all", J, "Accept changes"),
    c("changes reject", "<set> --file F... --hunk ID... --all", J, "Reject changes"),
    c("changes ask", "<set> <text> --hunk ID!", J, "Ask the agent about a hunk"),
    c("changes watch", "[chat] --project P", S, "Watch change sets"),
    // Jobs
    v2("job list", "--paused --needs-you --folder F", J, &["jobs"], "Jobs"),
    c("job show", "<job>", J, "One job"),
    c("job pause", "<job>", J, "Pause a job"),
    c("job resume", "<job>", J, "Resume a job"),
    c("job run", "<job> --input T --wait", J, "Run a job now; with --wait, exit with its outcome"),
    c("job new", "--name N --account A --folder F --prompt T --cron C --at T --tz Z", J, "Add a job"),
    c("job edit", "<job> --set KEY=VALUE...", J, "Edit a job"),
    c("job rm", "<job>", J, "Remove a job"),
    v2("run list", "[job] --outcome O --limit N", J, &["runs"], "Job runs"),
    c("run show", "<run>", J, "One run"),
    c("run cancel", "<run>", J, "Cancel a run"),
    c("run wait", "<run>", J, "Wait for a run to end"),
    // Browser and preview
    c("browser pages", "--chat C", J, "The agent browser's pages"),
    c("browser open", "<url> --chat C --new-page", J, "Open a page"),
    c("browser read", "<page> --mode outline|text", J, "Read a page"),
    c("browser screenshot", "<page> -o/--out FILE --full-page", J, "A page's picture"),
    c("browser click", "<page> <target>", J, "Click on a page"),
    c("browser type", "<page> <text>", J, "Type on a page"),
    c("browser navigate", "<page> <url>", J, "Go to a URL"),
    c("browser close", "<page>", J, "Close a page"),
    c("browser release", "<page>", J, "Take a page back from its agent"),
    c("preview open", "<target> --chat C --window W", J, "Open a URL or file in the preview"),
    c("preview reload", "", J, "Reload the preview"),
    c("preview close", "", J, "Close the preview"),
    c("preview screenshot", "-o/--out FILE!", J, "The preview's picture"),
    // Devices
    v2("device list", "--platform ios|android --state S --memory", J, &["devices"], "Simulators and emulators"),
    c("device runtimes", "--platform ios|android", J, "Installed runtimes"),
    c("device boot", "<device>", J, "Boot a device"),
    c("device shutdown", "<device>", J, "Shut a device down"),
    c("device erase", "<device>", J, "Erase a device"),
    c("device delete", "<device>", J, "Delete a device"),
    c("device create", "<name> --type T --runtime R --from D --platform ios|android", J, "Create a device"),
    c("device screenshot", "<device> -o/--out FILE --output FILE", J, "A device's picture"),
    c("device tap", "<device> <x> <y>", J, "Tap"),
    c("device swipe", "<device> <x> <y> <x2> <y2>", J, "Swipe"),
    c("device text", "<device> <text>", J, "Type text"),
    c("device key", "<device> <key:return|delete|escape|tab>", J, "Press a key"),
    c("device home", "<device>", J, "Go home"),
    c("device open-url", "<device> <url>", J, "Open a URL"),
    c("device push", "<device> <payload>", J, "Send a push notification"),
    c("device location", "<device> <lat> <lon>", J, "Set the location"),
    c("device appearance", "<device> <mode:light|dark>", J, "Light or dark"),
    c("device status-bar", "<device> --time T --battery N --clear", J, "Override the status bar"),
    c("device privacy", "<device> <action:grant|revoke|reset> <service> [app]", J, "Privacy permissions"),
    c("device record", "<device> -o/--out FILE!", J, "Record the screen"),
    c("device apps", "<device>", J, "Installed apps"),
    c("device install", "<device> <app>", J, "Install an app"),
    c("device launch", "<device> <app>", J, "Launch an app"),
    c("device terminate", "<device> <app>", J, "Stop an app"),
    c("device uninstall", "<device> <app>", J, "Uninstall an app"),
    c("device run configs", "<folder>", J, "A folder's run configurations"),
    c("device run start", "<folder> --config C --device D --platform ios|android", J, "Build and run on a device"),
    c("device run list", "", J, "Device runs"),
    c("device run status", "[run]", J, "A run's status"),
    c("device run stop", "[run]", J, "Stop a run"),
    c("device run reload", "[run]", J, "Reload a run"),
    c("device run logs", "[run] -f/--follow --filter T", JS, "A run's log; -f follows it"),
    // Docker
    c("docker engines", "", J, "Docker engines"),
    c("docker projects", "", J, "Compose projects"),
    c("docker ps", "", J, "Containers"),
    c("docker images", "", J, "Images"),
    c("docker volumes", "", J, "Volumes"),
    c("docker networks", "", J, "Networks"),
    c("docker inspect", "<target>", J, "Inspect a container"),
    c("docker logs", "<target> --tail N --grep T --stderr -f/--follow", JS, "A container's log"),
    c("docker stats", "--project P", JS, "Resource use"),
    c("docker start", "<target>", J, "Start a container"),
    c("docker stop", "<target>", J, "Stop a container"),
    c("docker restart", "<target>", J, "Restart a container"),
    c("docker pause", "<target>", J, "Pause a container"),
    c("docker unpause", "<target>", J, "Unpause a container"),
    c("docker up", "<project> --build", J, "Start a compose project"),
    c("docker down", "<project> --volumes", J, "Stop a compose project (asks a person)"),
    c("docker rm", "<target> --kind K", J, "Remove a container, image or volume (asks a person)"),
    c("docker kill", "<target>", J, "Kill a container (asks a person)"),
    c("docker prune", "", J, "Prune (asks a person)"),
    c("docker shell", "<target> --cmd C", I, "A shell in a container"),
    // Computers and phones
    v2("computer list", "", J, &["machines"], "Paired computers"),
    v2("computer accept", "--name N", S, &["machine accept"], "Let another computer pair with this one"),
    v2("computer add", "<link>", J, &["machine add"], "Pair with another computer"),
    v2("computer grants", "<computer> --none --see --steer --start --any-folder --agents on|off", J, &["machine grants"], "What a computer may do here"),
    v2("computer revoke", "<computer>", J, &["machine revoke"], "Unpair a computer"),
    v2("computer rename", "<computer> <name>", J, &["machine rename"], "Rename a computer"),
    v2("computer access", "<state:on|off> --hours H", J, &["machine access"], "Let computers reach this one"),
    c("phone pair", "--via lan|tunnel|auto --name N --no-qr", S, "Pair a phone"),
    c("phone list", "", J, "Paired phones"),
    c("phone revoke", "<phone>", J, "Unpair a phone"),
    c("phone rename", "<phone> <name>", J, "Rename a phone"),
    c("phone access", "<state:on|off> --hours H --via lan|tunnel|auto", J, "Let phones reach this computer"),
    c("phone address", "", J, "Where phones reach this computer"),
    // MCP, settings, updates
    c("mcp serve", "", I, "The MCP server on stdio"),
    c("mcp config", "<client:claude-desktop|claude-code|codex|gemini|cursor> --write", J, "An MCP client's config snippet"),
    c("mcp clients list", "", J, "Outside MCP clients"),
    c("mcp clients add", "--name N! --grant G...", J, "Add an outside MCP client (prints its token once)"),
    c("mcp clients remove", "<client>", J, "Remove an outside MCP client"),
    c("mcp clients grants", "<client> --grant G... --revoke G...", J, "An outside MCP client's grants"),
    c("settings list", "--changed --scope user|project", J, "Settings"),
    c("settings get", "<key>", J, "One setting"),
    c("settings set", "<key> <value>", J, "Set a setting (the value is read as JSON, else as text)"),
    c("settings unset", "<key>", J, "Unset a setting"),
    c("settings edit", "--ui", J, "Edit the settings file"),
    c("settings schema", "[key]", J, "The settings' schema"),
    c("settings export", "<file>", J, "Write settings to a file"),
    c("settings import", "[file] --from vscode|cursor|vscodium|windsurf|faustian2 --dry-run", J, "Read settings from a file or another editor"),
    c("update status", "", J, "Update state"),
    c("update check", "--channel C", J, "Look for an update"),
    c("update apply", "--restart-daemon", J, "Download and stage an update"),
    c("update channel", "[channel:stable|preview]", J, "The update channel"),
    // Daemon (plan/11 §2.2)
    c("daemon start", "--wait-ready --log-level L", J, "Start faustiand in the background"),
    c("daemon run", "--ephemeral [command]...", I, "Run faustiand in the foreground, or around a command"),
    c("daemon stop", "--force --grace S", J, "Stop faustiand"),
    c("daemon restart", "", J, "Stop and start faustiand"),
    c("daemon status", "", J, "faustiand's state"),
    c("daemon logs", "-f/--follow --since T --level L --audit", JS, "The hub's log"),
    c("daemon service install", "--start --linger", J, "Start faustiand at login"),
    c("daemon service uninstall", "", J, "Stop starting faustiand at login"),
    c("daemon tick", "", J, "Run due jobs (the OS alarm calls it)"),
    c("daemon dial-stdio", "", I, "The far side of `-H ssh://…`"),
    // The life-cycle files, without connecting (HUB-12's `faustian hub status`)
    c("hub status", "", J, "The hub's state from hub.json, without connecting; exit 3 if not running"),
    // The app's key map, from files: the app need not run (00fyzh, UI-1.11)
    c("ui keymap check", "[file]", J, "Check a keymap.json over the default keys (the data root's when no file is given); exit 1 unless clean"),
];

/// v2's hidden top-level words that are not a canonical command's alias (plan/11 §12).
#[rustfmt::skip]
pub const V2_HIDDEN: &[(&str, &str)] = &[
    ("__jobs-tick", "daemon tick"),
    ("__mcp-server", "mcp serve"),
];

/// v2's commands as v2 takes them (`extension/cli/faustian.js` `COMMANDS` and the tables of
/// `items.js`, `devices.js`, `machines.js`, `jobs/cli.js`), in this module's grammar: v2's words
/// and its arguments. The flags every command takes (`--json`, `--timeout`, `--yes`, `--launch`,
/// `-m`) are global here and left out. A v2 noun's flags are the ones its usage names per verb.
///
/// A form whose words are a v3 command's path (`item show`) or reach it through a noun alias
/// (`machine accept`) is parsed by that command, so its args take v2's too; any other form
/// (`items`, `item add`) is a hidden command of its own with these args. A test parses every
/// row both ways: every argument given, and only the required ones. (A positional that v2 also
/// took as a flag has another name here, `items [which] --project P`: clap ids are unique.)
#[rustfmt::skip]
pub const V2_FORMS: &[(&str, &str)] = &[
    ("status", ""),
    ("chats", "--waiting --tool T --folder F --window W --all-machines"),
    ("show", "<chat> --last N"),
    ("follow", "<chat> --last N --until idle"),
    ("permissions", "[chat]"),
    ("accounts", ""),
    ("usage", "--account A --days 1|7|30"),
    ("projects", ""),
    ("send", "<chat> [text]... --stdin --attach FILE... --queue --wait --on-permission fail|ask|wait"),
    ("stop", "<chat>"),
    ("start", "--account A --folder F --prompt T --model M --effort E --mode M --continue SESSION --wait --on-permission fail|ask|wait"),
    ("close", "<chat>"),
    ("reveal", "<chat>"),
    ("allow", "<chat> --card ID --always"),
    ("reject", "<chat> --card ID"),
    ("decide", "<chat> --card ID --option ID"),
    ("mode", "<chat> [value]..."),
    ("model", "<chat> [value]..."),
    ("effort", "<chat> [value]..."),
    ("auto-approve", "<chat> <state:on|off>"),
    ("project list", ""),
    ("project new", "--title T --folder F --goal G --base B --personal"),
    ("project show", "[project]"),
    ("items", "[which] --status S --item I --depth N --project P"),
    ("item show", "<item> --project P"),
    ("item add", "<title> --parent I --description D --criteria T... --size S|M|L --draft --project P"),
    ("item start", "<item> --account A --main --project P"),
    ("item continue", "<item> --project P"),
    ("item accept", "<item> --comment T --project P"),
    ("item reopen", "<item> --comment T --project P"),
    ("item answer", "<item> [answer] --project P"),
    ("item drop", "<item> --comment T --project P"),
    ("devices", "--platform ios|android --booted --memory"),
    ("device boot", "<device>"),
    ("device shutdown", "<device>"),
    ("device apps", "<device>"),
    ("device screenshot", "<device> --output FILE"),
    ("device open-url", "<device> <url>"),
    ("machines", ""),
    ("machine accept", "--name N"),
    ("machine add", "<link>"),
    ("machine grants", "<computer> --none --see --steer --start --any-folder --agents on|off"),
    ("machine revoke", "<computer>"),
    ("machine rename", "<computer> <name>"),
    ("machine access", "<state:on|off> --hours H"),
    ("jobs", "--paused --needs-you"),
    ("job show", "<job>"),
    ("job run", "<job> --input T --wait"),
    ("job pause", "<job>"),
    ("job resume", "<job>"),
    ("job new", "--name N --account A --folder F --prompt T --cron C --at T --tz Z"),
    ("job edit", "<job>"),
    ("job rm", "<job>"),
    ("runs", "[job] --outcome O --limit N"),
    ("run show", "<run>"),
    ("run cancel", "<run>"),
    ("run wait", "<run>"),
    ("open", "[path]"),
    ("completion", "<shell:zsh|bash|fish>"),
    ("help", "[command]"),
];

/// v2's args for the form `words`, when v2 had it.
pub fn v2_args(words: &str) -> Option<&'static str> {
    V2_FORMS.iter().find(|(w, _)| *w == words).map(|(_, a)| *a)
}

/// The command at `path`.
pub fn find(path: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.path == path)
}

/// The noun `word`.
pub fn noun(word: &str) -> Option<&'static Noun> {
    NOUNS.iter().find(|n| n.word == word)
}
