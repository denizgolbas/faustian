//! What a command runs with: the global flags (plan/11 §3.2) read once, the output layer, and
//! the hub, reached on first use and never started (the commands that start one say so).

use crate::exit::CliError;
use crate::output::{Fields, Output, colour};
use clap::ArgMatches;
use faustian_hub_life::Root;
use faustian_link::{ConnectOpts, Link, SshTarget, Target};
use faustian_proto::Role;
use serde_json::Value;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The link's `hello.client.name`.
pub const CLIENT_NAME: &str = "faustian-cli";

/// The global flags and the environment they come from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Global {
    pub json: bool,
    pub json_version: u32,
    pub fields: Option<Fields>,
    pub quiet: bool,
    pub color: bool,
    pub no_color: bool,
    pub machine: Option<String>,
    pub host: Option<String>,
    pub home: Option<PathBuf>,
    pub socket: Option<PathBuf>,
    pub timeout: Option<Duration>,
    pub launch: bool,
    pub launch_timeout: Duration,
    pub no_start: bool,
    pub yes: bool,
    /// `-v` repeated; `FAUSTIAN_LOG=debug` is one.
    pub verbose: u8,
    pub version: bool,
    /// `FAUSTIAN_CHAT`: the agent's chat, forwarded (plan/11 §3.2).
    pub chat: Option<String>,
    /// `FAUSTIAN_CHAT_TOKEN`, else `FAUSTIAN_TOKEN` (alias `FAUSTIAN_MCP_TOKEN`).
    pub token: Option<String>,
}

static DEFAULT_ROOT_FORBIDDEN: AtomicBool = AtomicBool::new(false);

/// For tests: from now on, a command of this process that would use the default data root
/// (the user's real one) panics instead. Every test names a temp root.
pub fn forbid_default_root() {
    DEFAULT_ROOT_FORBIDDEN.store(true, Ordering::SeqCst);
}

/// An environment variable, unless empty.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

fn seconds(flag: &str, v: &str) -> Result<Duration, CliError> {
    v.parse::<f64>()
        .ok()
        .filter(|s| s.is_finite() && *s >= 0.0)
        .map(Duration::from_secs_f64)
        .ok_or_else(|| CliError::usage(format!("--{flag} `{v}`: give seconds")))
}

impl Global {
    /// Reads the global flags from a run's matches (any level: they are global) and the
    /// variables that have no flag.
    pub fn read(m: &ArgMatches, env: Env) -> Result<Self, CliError> {
        let s = |id: &str| m.get_one::<String>(id).cloned();
        let on = |id: &str| m.get_flag(id);
        let json_version = match s("json-version") {
            None => 1,
            Some(v) => v.parse::<u32>().ok().filter(|v| *v == 1).ok_or_else(|| {
                CliError::usage(format!(
                    "--json-version {v}: this faustian writes schema version 1 only"
                ))
            })?,
        };
        let mut verbose = m.get_count("verbose");
        if verbose == 0 && env("FAUSTIAN_LOG").is_some_and(|l| l.eq_ignore_ascii_case("debug")) {
            verbose = 1;
        }
        Ok(Global {
            json: on("json"),
            json_version,
            fields: s("fields").map(|f| Fields::parse(&f)).transpose()?,
            quiet: on("quiet"),
            color: on("color"),
            no_color: on("no-color"),
            machine: s("machine").filter(|v| !v.is_empty()),
            host: s("host").filter(|v| !v.is_empty()),
            // (`FAUSTIAN_HOME` of the process comes through clap; `env` may give it too.)
            home: s("home")
                .filter(|v| !v.is_empty())
                .or_else(|| env("FAUSTIAN_HOME"))
                .map(PathBuf::from),
            socket: s("socket").filter(|v| !v.is_empty()).map(PathBuf::from),
            timeout: s("timeout").map(|v| seconds("timeout", &v)).transpose()?,
            launch: on("launch"),
            launch_timeout: s("launch-timeout")
                .map(|v| seconds("launch-timeout", &v))
                .transpose()?
                .unwrap_or(Duration::from_secs(30)),
            no_start: on("no-start"),
            yes: on("yes"),
            verbose,
            version: on("version"),
            chat: env("FAUSTIAN_CHAT"),
            token: env("FAUSTIAN_CHAT_TOKEN")
                .or_else(|| env("FAUSTIAN_TOKEN"))
                .or_else(|| env("FAUSTIAN_MCP_TOKEN")),
        })
    }

    /// The data root: `--home`, else `FAUSTIAN_HOME`, else the default root the app and
    /// faustiand use (`Root::from_env`: `~/.faustian-preview`). A test that gets this far with
    /// neither panics ([`forbid_default_root`]).
    pub fn root(&self) -> Result<Root, CliError> {
        match &self.home {
            Some(h) => Ok(Root::from_flag(h)),
            None => {
                assert!(
                    !DEFAULT_ROOT_FORBIDDEN.load(Ordering::SeqCst),
                    "a test reached the default data root (the user's own): give it --home or FAUSTIAN_HOME"
                );
                Root::from_env().ok_or_else(|| {
                    CliError::failed("no home folder; pass --home or set FAUSTIAN_HOME")
                })
            }
        }
    }

    /// Where the hub is: `--host`, else `--socket`, else the data root's address. The role is
    /// `cli`, except at the data root's address, where [`local_role`] chooses it.
    pub fn connect_opts(&self) -> Result<ConnectOpts, CliError> {
        // The user's terminal (plan/19: the hub asks the owner for what only the owner allows).
        let cli = |target| {
            let mut o = ConnectOpts::new(target, CLIENT_NAME);
            o.role = Role::Cli;
            o
        };
        let mut o = if let Some(host) = &self.host {
            cli(host_target(host)?)
        } else if let Some(sock) = &self.socket {
            let s = sock.to_string_lossy();
            if s.starts_with(r"\\.\pipe\") {
                cli(Target::Pipe(s.into_owned()))
            } else {
                cli(Target::Socket(sock.clone()))
            }
        } else {
            let root = self.root()?;
            let mut o = ConnectOpts::local(root.data_root(), CLIENT_NAME);
            o.role = local_role(&root);
            o
        };
        o.version = env!("CARGO_PKG_VERSION").into();
        o.token = self.token.clone();
        o.chat = self.chat.clone();
        if let Some(t) = self.timeout {
            o.timeout = t;
        }
        Ok(o)
    }

    /// Text colour (see [`colour`]).
    pub fn colour(&self, env: Env) -> bool {
        colour(
            self.color,
            self.no_color,
            env("NO_COLOR").as_deref(),
            std::io::stdout().is_terminal(),
        )
    }
}

/// The role the CLI says to the hub at `root`'s own address, chosen before it connects (plan/19).
/// faustiand writes `hub.json` before it listens and knows the user's terminal as `cli`. v2's hub
/// writes no `hub.json` and knows only `client`: a `cli` it takes for a window (it counts it,
/// broadcasts to it, and drops it as a window when it goes). So a `hub.json` is faustiand's only
/// when its process is alive and its `socket` is the address the CLI dials; then the CLI says
/// `cli`. With none, or one an earlier faustiand left (a dead process, or another address), the
/// hub there is v2's, and the CLI says `client`. One it cannot read (a link there) is left to
/// faustiand.
pub fn local_role(root: &Root) -> Role {
    match faustian_hub_life::hub_json::read(&root.hub_json()) {
        Ok(Some(j))
            if faustian_hub_life::liveness::same_process(j.pid, j.pid_start)
                && j.socket == root.address_text() =>
        {
            Role::Cli
        }
        Ok(_) => Role::Client,
        Err(_) => Role::Cli,
    }
}

/// `-H URL` (plan/11 §3.2): `unix:///path`, `npipe:////./pipe/name`, `ssh://[user@]host[:port]`.
pub fn host_target(url: &str) -> Result<Target, CliError> {
    if let Some(p) = url.strip_prefix("unix://") {
        if p.starts_with('/') {
            return Ok(Target::Socket(PathBuf::from(p)));
        }
    } else if let Some(p) = url.strip_prefix("npipe://") {
        let name = p.replace('/', "\\");
        if name.starts_with(r"\\.\pipe\") && name.len() > r"\\.\pipe\".len() {
            return Ok(Target::Pipe(name));
        }
    } else if url.starts_with("ssh://") {
        return SshTarget::parse(url)
            .map(Target::Ssh)
            .map_err(|e| CliError::usage(format!("-H: {e}")));
    }
    Err(CliError::usage(format!(
        "-H `{url}`: give unix:///path, npipe:////./pipe/name or ssh://[user@]host[:port]"
    )))
}

/// A command's world.
pub struct Ctx {
    pub global: Global,
    pub out: Output,
    rt: Option<tokio::runtime::Runtime>,
    link: Option<Link>,
}

impl Ctx {
    pub fn new(global: Global, out: Output) -> Self {
        Ctx {
            global,
            out,
            rt: None,
            link: None,
        }
    }

    fn rt(&mut self) -> Result<&tokio::runtime::Runtime, CliError> {
        if self.rt.is_none() {
            self.rt = Some(
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| CliError::failed(format!("cannot start: {e}")))?,
            );
        }
        Ok(self.rt.as_ref().expect("made above"))
    }

    /// Runs `f` to its end on this command's runtime.
    pub fn block_on<F: std::future::Future>(&mut self, f: F) -> Result<F::Output, CliError> {
        Ok(self.rt()?.block_on(f))
    }

    /// The hub, reached now if not yet. It is never started here: none answering is
    /// `not-running` (exit 3).
    pub fn link(&mut self) -> Result<&Link, CliError> {
        if self.link.is_none() {
            let opts = self.global.connect_opts()?;
            let link = self.block_on(Link::connect(opts))??;
            self.link = Some(link);
        }
        Ok(self.link.as_ref().expect("connected above"))
    }

    /// One op; `-m` names the computer for an op that can go there.
    pub fn call(&mut self, op: &str, args: Value) -> Result<Value, CliError> {
        self.call_within(op, args, None)
    }

    /// [`Ctx::call`] with its own answer time (`None`: the link's); `--timeout` still wins.
    pub fn call_within(
        &mut self,
        op: &str,
        mut args: Value,
        timeout: Option<Duration>,
    ) -> Result<Value, CliError> {
        if let Some(m) = self.global.machine.clone() {
            let routable = faustian_proto::op(op).is_some_and(|o| o.routable);
            if !routable {
                return Err(CliError::usage(format!(
                    "-m: {op} does not act on another computer"
                )));
            }
            if let Value::Object(o) = &mut args {
                o.entry("machine").or_insert(Value::String(m));
            }
        }
        let timeout = self.global.timeout.or(timeout);
        self.link()?;
        let link = self.link.as_ref().expect("connected above");
        let fut = link.call_raw(op, args, timeout);
        let rt = self.rt.as_ref().expect("made by link()");
        Ok(rt.block_on(fut)?)
    }

    /// Closes the link, if one was opened.
    pub fn close(&mut self) {
        if let (Some(link), Some(rt)) = (self.link.take(), self.rt.as_ref()) {
            rt.block_on(link.close());
        }
    }
}
