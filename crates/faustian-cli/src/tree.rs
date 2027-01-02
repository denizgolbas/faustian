//! The clap tree, built from [`crate::spec`]: nouns, verbs, v2's aliases and the global flags
//! (plan/11 §3.2). Also what runs when argv names no command (§12's dispatch rule), what a noun
//! alone runs (§3.1), and the tree as data for `help --json`.

use crate::spec::{self, COMMANDS, Cmd, NOUNS, V2_HIDDEN};
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde::Serialize;
use std::collections::BTreeMap;

/// One argument of a command, read from its spec. (A field left out when empty has
/// `serde(default)`, so the schema does not require it.)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ArgSpec {
    /// Its id (a positional's name, a flag's long name).
    pub name: String,
    /// `positional` or `flag`.
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<char>,
    pub required: bool,
    /// Several values (a positional's `...`, a flag given several times).
    pub multiple: bool,
    /// The value's name in the help (`S`, `FILE`); none for a switch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The only values it takes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// The environment variable that gives it (global flags).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<&'static str>,
    #[serde(default, skip_serializing_if = "str::is_empty")]
    pub about: &'static str,
}

impl ArgSpec {
    /// v2's `help --json` option type: `bool`, `string`, `list` or `enum`.
    pub fn type_word(&self) -> &'static str {
        match (&self.value, self.multiple, self.values.is_empty()) {
            (None, _, _) => "bool",
            (Some(_), true, _) => "list",
            (Some(_), false, false) => "enum",
            (Some(_), false, true) => "string",
        }
    }

    /// How the help writes it: `<chat>`, `[paths]...`, `--out FILE`, `--wait`.
    pub fn label(&self) -> String {
        let dots = if self.multiple { "..." } else { "" };
        if self.kind == "positional" {
            return if self.required {
                format!("<{}>{dots}", self.name)
            } else {
                format!("[{}]{dots}", self.name)
            };
        }
        let mut s = format!("--{}", self.name);
        if let Some(v) = &self.value {
            let v = if self.values.is_empty() {
                v.clone()
            } else {
                self.values.join("|")
            };
            s.push(' ');
            s.push_str(&v);
            s.push_str(dots);
        }
        s
    }
}

/// Reads a spec's `args` (the grammar in [`crate::spec`]). Panics on a spec that does not follow
/// it: the table is ours, and a unit test reads every row.
pub fn parse_args(args: &str) -> Vec<ArgSpec> {
    let toks: Vec<&str> = args.split_whitespace().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let t = toks[i];
        if let Some(inner) = t
            .strip_prefix('<')
            .map(|s| (s, true))
            .or_else(|| t.strip_prefix('[').map(|s| (s, false)))
        {
            let (body, required) = inner;
            let multiple = body.ends_with("...");
            let body = body.trim_end_matches("...");
            let body = body
                .strip_suffix(if required { '>' } else { ']' })
                .unwrap_or_else(|| panic!("bad positional {t:?} in {args:?}"));
            let (name, values) = match body.split_once(':') {
                Some((n, v)) => (n, v.split('|').map(str::to_string).collect()),
                None => (body, Vec::new()),
            };
            out.push(ArgSpec {
                name: name.to_string(),
                kind: "positional",
                short: None,
                required,
                multiple,
                value: Some(name.to_string()),
                values,
                env: None,
                about: "",
            });
            i += 1;
            continue;
        }
        let (short, long) = if let Some(rest) = t.strip_prefix('-').filter(|r| !r.starts_with('-'))
        {
            let (s, l) = rest
                .split_once("/--")
                .unwrap_or_else(|| panic!("a short flag needs its long form: {t:?} in {args:?}"));
            (s.chars().next(), l)
        } else {
            (
                None,
                t.strip_prefix("--")
                    .unwrap_or_else(|| panic!("bad token {t:?} in {args:?}")),
            )
        };
        let mut spec = ArgSpec {
            name: long.to_string(),
            kind: "flag",
            short,
            required: false,
            multiple: false,
            value: None,
            values: Vec::new(),
            env: None,
            about: "",
        };
        if let Some(v) = toks
            .get(i + 1)
            .filter(|v| !v.starts_with('-') && !v.starts_with('<') && !v.starts_with('['))
        {
            let mut v = *v;
            if let Some(r) = v.strip_suffix('!') {
                spec.required = true;
                v = r;
            }
            if let Some(r) = v.strip_suffix("...") {
                spec.multiple = true;
                v = r;
            }
            if v.contains('|') {
                spec.values = v.split('|').map(str::to_string).collect();
                spec.value = Some("VALUE".into());
            } else {
                spec.value = Some(v.to_string());
            }
            i += 1;
        }
        out.push(spec);
        i += 1;
    }
    out
}

/// A global flag (plan/11 §3.2): `(long, short, value name, env, help)`.
pub struct Global {
    pub long: &'static str,
    pub short: Option<char>,
    /// `None` for a switch.
    pub value: Option<&'static str>,
    pub env: Option<&'static str>,
    pub help: &'static str,
}

const fn g(
    long: &'static str,
    short: Option<char>,
    value: Option<&'static str>,
    env: Option<&'static str>,
    help: &'static str,
) -> Global {
    Global {
        long,
        short,
        value,
        env,
        help,
    }
}

/// Every global flag, in plan/11 §3.2's order.
pub const GLOBALS: &[Global] = &[
    g(
        "json",
        None,
        None,
        Some("FAUSTIAN_JSON"),
        "One JSON document per command (JSON Lines for streams)",
    ),
    g(
        "json-version",
        None,
        Some("N"),
        Some("FAUSTIAN_JSON_VERSION"),
        "Pin the output schema's major",
    ),
    g(
        "fields",
        None,
        Some("A,B.C"),
        None,
        "With --json: keep only these fields of each list item",
    ),
    g(
        "quiet",
        Some('q'),
        None,
        None,
        "No notes on stderr; data only",
    ),
    g(
        "color",
        None,
        None,
        None,
        "Colour even when stdout is not a terminal",
    ),
    g("no-color", None, None, None, "No colour (also NO_COLOR)"),
    g(
        "machine",
        Some('m'),
        Some("C"),
        Some("FAUSTIAN_MACHINE"),
        "Act on a paired computer through this hub",
    ),
    g(
        "host",
        Some('H'),
        Some("URL"),
        Some("FAUSTIAN_HOST"),
        "Reach a hub directly: unix:///path, npipe:////./pipe/name, ssh://[user@]host[:port]",
    ),
    g(
        "home",
        None,
        Some("DIR"),
        Some("FAUSTIAN_HOME"),
        "Data root (default: the app's data root)",
    ),
    g(
        "socket",
        None,
        Some("PATH"),
        Some("FAUSTIAN_SOCKET"),
        "Override only the hub's socket",
    ),
    g(
        "timeout",
        None,
        Some("S"),
        Some("FAUSTIAN_TIMEOUT"),
        "Deadline for the command, waits included (seconds)",
    ),
    g(
        "launch",
        None,
        None,
        Some("FAUSTIAN_LAUNCH"),
        "Start the app window if needed",
    ),
    g(
        "launch-timeout",
        None,
        Some("S"),
        None,
        "How long --launch waits (default 30)",
    ),
    g(
        "no-start",
        None,
        None,
        Some("FAUSTIAN_NO_START"),
        "Never start faustiand",
    ),
    g("yes", Some('y'), None, None, "Confirm in a script"),
    g(
        "verbose",
        Some('v'),
        None,
        None,
        "Protocol trace on stderr (repeat for more; FAUSTIAN_LOG=debug)",
    ),
    g("version", None, None, None, "Print the version"),
];

/// The flags that take a value: argv scanning skips their value.
fn takes_value(word: &str) -> bool {
    GLOBALS.iter().any(|g| {
        g.value.is_some()
            && (word == format!("--{}", g.long) || g.short.is_some_and(|s| word == format!("-{s}")))
    })
}

fn clap_arg(a: &ArgSpec) -> Arg {
    let mut arg = Arg::new(a.name.clone());
    if a.kind == "positional" {
        arg = arg.value_name(a.name.to_uppercase()).required(a.required);
        arg = if a.multiple {
            arg.num_args(if a.required { 1.. } else { 0.. })
                .action(ArgAction::Append)
        } else {
            arg.action(ArgAction::Set)
        };
    } else {
        arg = arg.long(a.name.clone());
        if let Some(s) = a.short {
            arg = arg.short(s);
        }
        arg = match &a.value {
            None => arg.action(ArgAction::SetTrue),
            Some(v) => arg
                .value_name(v.clone())
                .required(a.required)
                .action(if a.multiple {
                    ArgAction::Append
                } else {
                    ArgAction::Set
                }),
        };
    }
    if !a.values.is_empty() {
        arg = arg.value_parser(clap::builder::PossibleValuesParser::new(a.values.clone()));
    }
    arg
}

fn global_arg(g: &Global) -> Arg {
    let mut a = Arg::new(g.long).long(g.long).global(true).help(g.help);
    if let Some(s) = g.short {
        a = a.short(s);
    }
    a = match (g.value, g.long) {
        (None, "verbose") => a.action(ArgAction::Count),
        // From the environment: `0`, `false`, `no`, `off` (and empty) are off, anything else on.
        (None, _) => a
            .action(ArgAction::SetTrue)
            .value_parser(clap::builder::FalseyValueParser::new()),
        (Some(v), _) => a.value_name(v).action(ArgAction::Set),
    };
    if let Some(e) = g.env {
        // The variable's name in the help, never its value (a host, a socket of the caller's).
        a = a.env(e).hide_env_values(true);
    }
    a
}

fn leaf(cmd: &Cmd, name: &str) -> Command {
    leaf_with(cmd, name, cmd.args)
}

fn leaf_with(cmd: &Cmd, name: &str, args: &str) -> Command {
    let mut c = Command::new(name.to_string())
        .about(cmd.about)
        .hide(cmd.hidden);
    for a in parse_args(args) {
        c = c.arg(clap_arg(&a));
    }
    c
}

/// Adds `leaf` under `parent` at `words` (making the nodes between).
fn insert(parent: Command, words: &[&str], leaf: Command) -> Command {
    let [first, rest @ ..] = words else {
        return parent;
    };
    if rest.is_empty() {
        return parent.subcommand(leaf.name(first.to_string()));
    }
    let exists = parent.get_subcommands().any(|s| s.get_name() == *first);
    if exists {
        parent.mut_subcommand(*first, |sub| insert(sub, rest, leaf))
    } else {
        let mut node = Command::new(first.to_string()).subcommand_required(false);
        if let Some(noun) = spec::noun(first).filter(|_| parent.get_name() == "faustian") {
            node = node.about(noun.about);
            if let Some(v2) = noun.v2 {
                node = node.alias(v2);
            }
        }
        parent.subcommand(insert(node, rest, leaf))
    }
}

/// Whether v2's form `words` is parsed by a v3 command's own leaf: its path, or its path through
/// a v2 noun alias (`machine accept` is `computer accept`).
fn v2_form_is_the_leaf(words: &str, cmd: &Cmd) -> bool {
    if words == cmd.path {
        return true;
    }
    let mut w: Vec<&str> = words.split(' ').collect();
    if let Some(n) = w
        .first()
        .and_then(|f| NOUNS.iter().find(|n| n.v2 == Some(*f)))
    {
        w[0] = n.word;
    }
    w.join(" ") == cmd.path
}

const AFTER_HELP: &str =
    "Text output may change in any release; scripts use --json (plan/11 §4.2).";

/// `--help`'s list of v2's commands (rfmv8x): each word v2 took at the top, and the command
/// it runs here. v2's scripts and its test look for `  status`, `  chats`, … in it.
pub fn v2_words_help() -> String {
    let mut rows: Vec<(&str, &str)> = Vec::new();
    for (form, _) in spec::V2_FORMS {
        if form.contains(' ') || rows.iter().any(|(w, _)| w == form) {
            continue;
        }
        let path = COMMANDS
            .iter()
            .find(|c| c.v2.contains(form))
            .map(|c| c.path)
            .or_else(|| spec::find(form).map(|c| c.path))
            .unwrap_or("");
        rows.push((form, path));
    }
    let width = rows.iter().map(|(w, _)| w.len()).max().unwrap_or(0) + 2;
    let mut out = String::from("v2's commands (they still run; the same command here):");
    for (word, path) in rows {
        out.push_str(&format!("\n  {word:<width$}{path}"));
    }
    out
}

/// The whole tree.
pub fn command() -> Command {
    let mut root = Command::new("faustian")
        // Not argv[0]'s file name: usage and help read `faustian` on every platform (never
        // `faustian.exe`, never a path or a renamed copy).
        .bin_name("faustian")
        .about("Faustian from a terminal: chats, cards, jobs, projects, devices and the hub")
        .after_help(AFTER_HELP)
        .after_long_help(format!("{}\n\n{AFTER_HELP}", v2_words_help()))
        .disable_help_subcommand(true)
        .disable_version_flag(true)
        .subcommand_required(false)
        .args_conflicts_with_subcommands(false);
    for g in GLOBALS {
        root = root.arg(global_arg(g));
    }
    for cmd in COMMANDS {
        let words: Vec<&str> = cmd.path.split(' ').collect();
        root = insert(root, &words, leaf(cmd, words[words.len() - 1]));
        // v2's other forms (`chats`, `item add`): hidden, with v2's args when v2 had them.
        for form in cmd.v2.iter().filter(|w| !v2_form_is_the_leaf(w, cmd)) {
            let words: Vec<&str> = form.split(' ').collect();
            let args = spec::v2_args(form).unwrap_or(cmd.args);
            let l = leaf_with(cmd, words[words.len() - 1], args).hide(true);
            root = insert(root, &words, l);
        }
    }
    for (word, canonical) in V2_HIDDEN {
        let cmd = spec::find(canonical).expect("a v2 word names a command");
        root = root.subcommand(leaf(cmd, word).hide(true));
    }
    root
}

/// v2's top-level words and the command each runs.
pub fn v2_words() -> BTreeMap<&'static str, &'static str> {
    let mut m = BTreeMap::new();
    for cmd in COMMANDS {
        for w in cmd
            .v2
            .iter()
            .filter(|w| !w.contains(' ') && !v2_form_is_the_leaf(w, cmd))
        {
            m.insert(*w, cmd.path);
        }
    }
    for (w, c) in V2_HIDDEN {
        m.insert(*w, *c);
    }
    m
}

/// The words a run's matches name, and its leaf's matches: `(["chat", "send"], m)`.
pub fn words(m: &ArgMatches) -> (Vec<String>, &ArgMatches) {
    let mut words = Vec::new();
    let mut at = m;
    while let Some((name, sub)) = at.subcommand() {
        words.push(name.to_string());
        at = sub;
    }
    (words, at)
}

/// The command a run's words name, with v2's forms read as what they stand for (`chats` →
/// `chat list`, `item add` → `item create`; `machine accept` arrives as `computer accept`, clap
/// giving a noun alias's own name). A noun alone is not resolved here ([`noun_alone`]).
pub fn canonical(words: &[String]) -> Option<&'static Cmd> {
    let mut joined = words.join(" ");
    if let Some(c) = spec::find(&joined) {
        return Some(c);
    }
    if let Some(c) = COMMANDS.iter().find(|c| c.v2.contains(&joined.as_str())) {
        return Some(c);
    }
    if let Some(path) = V2_HIDDEN
        .iter()
        .find(|(w, _)| *w == joined)
        .map(|(_, p)| *p)
    {
        return spec::find(path);
    }
    // A v2 noun given as words (help, `schema machine accept`).
    if let Some((first, rest)) = joined.split_once(' ')
        && let Some(n) = NOUNS.iter().find(|n| n.v2 == Some(first))
    {
        joined = format!("{} {rest}", n.word);
        return spec::find(&joined);
    }
    None
}

/// Where the first word of `argv` (after the program) is, skipping the global flags before it
/// and their values.
fn first_word(argv: &[String]) -> Option<usize> {
    let mut i = 1;
    while i < argv.len() {
        let a = &argv[i];
        if a == "--" {
            return None;
        }
        if a.starts_with('-') && a.len() > 1 {
            i += if takes_value(a) { 2 } else { 1 };
            continue;
        }
        return Some(i);
    }
    None
}

/// Every top-level word the tree knows (commands, nouns, v2's words).
fn known_top(word: &str) -> bool {
    COMMANDS
        .iter()
        .any(|c| c.path.split(' ').next() == Some(word))
        || NOUNS.iter().any(|n| n.word == word || n.v2 == Some(word))
        || v2_words().contains_key(word)
}

/// argv as the tree reads it. `-v` alone at position 1 is `--version` (v2); a first word that is
/// no command opens the app with the arguments (`faustian ./src` = `faustian open ./src`, v2's
/// dispatch rule, plan/11 §12).
pub fn prepare(mut argv: Vec<String>) -> Vec<String> {
    if argv.get(1).map(String::as_str) == Some("-v") {
        argv[1] = "--version".into();
        return argv;
    }
    if let Some(i) = first_word(&argv)
        && !known_top(&argv[i])
    {
        argv.insert(i, "open".into());
    }
    argv
}

/// A noun given with no verb: the argv that runs its default verb, or `None` when it has none
/// (it prints its help) or `words` is not a bare noun.
pub fn noun_alone(argv: &[String], words: &[String]) -> Option<Vec<String>> {
    let [word] = words else { return None };
    let noun = NOUNS
        .iter()
        .find(|n| n.word == word || n.v2 == Some(word.as_str()))?;
    let verb = noun.default?;
    let i = first_word(argv)?;
    let mut out = argv.to_vec();
    out.insert(i + 1, verb.to_string());
    Some(out)
}

/// The tree as `help --json` gives it (plan/11 §3.3: "the whole tree with flags and types").
/// `name`, `usage`, `about` and `options` are v2's fields (its `cli/schema.json` `help`).
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct TreeCmd {
    /// Its words after `faustian` (v2: the command's name).
    pub name: String,
    /// `faustian chat send <chat> <text> [--stdin] …`
    pub usage: String,
    pub about: &'static str,
    /// `json`, `stream`, `json|stream`, `text` or `interactive`.
    pub out: &'static str,
    /// Its positionals.
    pub args: Vec<ArgSpec>,
    /// Its own flags (the global ones are the document's `globals`).
    pub options: Vec<TreeOption>,
    /// v2's words for it, kept forever (plan/11 §12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub v2: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Whether this build runs it; one that does not says `not-available` (exit 1).
    pub implemented: bool,
    /// The hub ops whose v2 command this is (schema/ops.json `cli.path`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<&'static str>,
}

/// A flag of a command: v2's `flag`, `type` and `about`, and the rest of its [`ArgSpec`].
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct TreeOption {
    /// `--out`
    pub flag: String,
    /// `bool`, `string`, `list` or `enum`.
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(flatten)]
    pub spec: ArgSpec,
}

impl From<ArgSpec> for TreeOption {
    fn from(spec: ArgSpec) -> Self {
        TreeOption {
            flag: format!("--{}", spec.name),
            kind: spec.type_word(),
            spec,
        }
    }
}

/// One noun of the tree.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct TreeNoun {
    pub word: &'static str,
    pub about: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub v2: Option<&'static str>,
}

pub fn global_specs() -> Vec<ArgSpec> {
    GLOBALS
        .iter()
        .map(|g| ArgSpec {
            name: g.long.to_string(),
            kind: "flag",
            short: g.short,
            required: false,
            multiple: g.long == "verbose",
            value: g.value.map(str::to_string),
            values: Vec::new(),
            env: g.env,
            about: g.help,
        })
        .collect()
}

/// The ops whose `cli.path` runs `cmd`.
pub fn ops_of(cmd: &Cmd) -> Vec<&'static str> {
    faustian_proto::OPS
        .iter()
        .filter(|o| match o.cli {
            faustian_proto::Cli::Path(p) | faustian_proto::Cli::Local(p) => {
                let words: Vec<String> = p.iter().map(|w| w.to_string()).collect();
                canonical(&words).is_some_and(|c| c.path == cmd.path)
            }
            faustian_proto::Cli::None(_) => false,
        })
        .map(|o| o.name)
        .collect()
}

pub fn tree_commands() -> Vec<TreeCmd> {
    COMMANDS
        .iter()
        .map(|c| {
            let mut v2: Vec<String> =
                c.v2.iter()
                    .filter(|w| **w != c.path)
                    .map(|w| w.to_string())
                    .collect();
            v2.extend(
                V2_HIDDEN
                    .iter()
                    .filter(|(_, p)| *p == c.path)
                    .map(|(w, _)| w.to_string()),
            );
            let all = parse_args(c.args);
            let mut usage = format!("faustian {}", c.path);
            for a in &all {
                usage.push(' ');
                if a.kind == "flag" && !a.required {
                    usage.push_str(&format!("[{}]", a.label()));
                } else {
                    usage.push_str(&a.label());
                }
            }
            let (args, flags): (Vec<_>, Vec<_>) =
                all.into_iter().partition(|a| a.kind == "positional");
            TreeCmd {
                name: c.path.to_string(),
                usage,
                about: c.about,
                out: c.out.word(),
                args,
                options: flags.into_iter().map(TreeOption::from).collect(),
                v2,
                hidden: c.hidden,
                implemented: crate::cmd::handler(c.path).is_some(),
                ops: ops_of(c),
            }
        })
        .collect()
}

pub fn tree_nouns() -> Vec<TreeNoun> {
    NOUNS
        .iter()
        .map(|n| TreeNoun {
            word: n.word,
            about: n.about,
            default: n.default,
            v2: n.v2,
        })
        .collect()
}
