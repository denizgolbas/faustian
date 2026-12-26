//! `faustian-app` (Ü0, plan/13 "İlk ürün"): the Faustian window. A native GPUI top bar and,
//! under it, the shell as a web island on bridge v1 (`fa-island-proto`, kind `shell`).
//!
//! What is here builds and is tested on every OS without a display: the arguments, the shell
//! page's files and the hub connection ([`hub`]: `AppHub` on its own thread; the app starts
//! faustiand from its own executable, `--hubd`). The window and the island host are `src/mac` (macOS first, Ü0); the
//! Linux and Windows hosts come from S3's.

use std::time::Duration;

/// A line on stdout, as `println!` writes it, but a stdout that is closed (the runner or the
/// terminal that started the app gone) takes nothing and stops nothing: `println!` would
/// panic there, and in a callback of the system's that cannot unwind the app would abort.
#[macro_export]
macro_rules! outln {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout().lock(), $($t)*);
    }};
}

/// [`outln!`] for stderr (`eprintln!`'s place).
#[macro_export]
macro_rules! errln {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr().lock(), $($t)*);
    }};
}

pub mod chat;
pub mod focus;
pub mod hub;
pub mod lang;
pub mod last;
pub mod place;
pub mod seen;
pub mod shell;

/// Height of the native top bar, logical px. The island fills the rest.
pub const TOP_BAR_HEIGHT: f32 = 40.0;

/// A window opened with `--hidden` cannot be closed by hand: without `--exit-after-ms` it
/// quits after this.
pub const HIDDEN_DEFAULT_EXIT: Duration = Duration::from_secs(30);

/// How long past its quit timer a run that has not ended is ended anyway ([`exit_backstop`]).
pub const BACKSTOP_GRACE: Duration = Duration::from_secs(5);

/// The quit timer's backstop, on a thread of its own: `exit` runs `at` from now unless the
/// process has ended by then. The app's own timer runs on GPUI's run loop, so a run whose loop
/// never starts (AppKit's launch does not finish) or whose quit hangs would stay, hidden,
/// without it.
pub fn exit_backstop(at: Duration, exit: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .name("exit-backstop".into())
        .spawn(move || {
            std::thread::sleep(at);
            exit();
        })
        .map(drop)
        .unwrap_or_else(|e| errln!("exit backstop: {e}"));
}

#[derive(Debug, Default, PartialEq)]
pub struct Args {
    /// Never show or focus the window (checks on a desk machine: nothing comes to the front).
    pub hidden: bool,
    /// Quit after this long.
    pub exit_after: Option<Duration>,
    /// Hidden, and quit as soon as the shell page is ready and the hub connected (exit 0), or
    /// with exit 1 when there is no hub or the exit timer comes first.
    pub smoke: bool,
    /// No window: connect to the hub (starting it), print its accounts, exit (0, or 1 when
    /// there is no hub).
    pub hub_check: bool,
    /// No window: start a chat with the first account (else `claude`), send this text through
    /// the chat pane, print the agent's answer when its turn is over, exit.
    pub chat_check: Option<String>,
    /// Hidden: start a chat with the first account (else `claude`) once the hub is there, send
    /// this text, and quit (exit 0) when the agent's whole answer is drawn on the chat page;
    /// exit 1 at the exit timer.
    pub smoke_chat: Option<String>,
    /// Hidden: open the last chat again once the hub is there (`last`), and quit (exit 0) when
    /// its last agent answer is drawn on the chat page, or with `nothing_to_reopen` (exit 0)
    /// when the hub no longer has it; exit 1 at the exit timer.
    pub smoke_reopen: bool,
    /// Hidden: in the shell, press "+ Yeni ajan", write this task in the dialog and start; quit
    /// (exit 0) when the agent's answer is drawn on the chat page and the chat is in the shell's
    /// list; exit 1 at the exit timer.
    pub smoke_shell: Option<String>,
    /// TEST ONLY (cargo feature `automation`): the test runner's loopback address; the app
    /// connects to it and answers its calls (`drive`, macOS only so far). Always hidden.
    pub automation: Option<String>,
    /// The runner's scratch folder for `--automation` (its mark file and tokens).
    pub automation_home: Option<std::path::PathBuf>,
}

impl Args {
    /// The quit timer: the explicit one, or [`HIDDEN_DEFAULT_EXIT`] when hidden.
    pub fn effective_exit_after(&self) -> Option<Duration> {
        self.exit_after
            .or(self.hidden.then_some(HIDDEN_DEFAULT_EXIT))
    }
}

pub const USAGE: &str = "usage: faustian-app [--hidden] [--smoke | --smoke-chat TEXT | --smoke-reopen | --smoke-shell TASK] [--exit-after-ms N] [--automation ADDR --automation-home DIR] | --hub-check | --chat-check TEXT | --hubd";

pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--hidden" => out.hidden = true,
            "--hub-check" => out.hub_check = true,
            "--smoke-chat" => {
                out.smoke_chat = Some(it.next().ok_or("--smoke-chat needs a text")?);
                out.hidden = true;
            }
            "--smoke-shell" => {
                out.smoke_shell = Some(it.next().ok_or("--smoke-shell needs a task")?);
                out.hidden = true;
            }
            "--smoke-reopen" => {
                out.smoke_reopen = true;
                out.hidden = true;
            }
            "--chat-check" => out.chat_check = Some(it.next().ok_or("--chat-check needs a text")?),
            "--smoke" => {
                out.smoke = true;
                out.hidden = true;
            }
            "--automation" => {
                out.automation = Some(it.next().ok_or("--automation needs an address")?);
                out.hidden = true;
            }
            "--automation-home" => {
                out.automation_home =
                    Some(it.next().ok_or("--automation-home needs a folder")?.into());
            }
            "--exit-after-ms" => {
                let v = it.next().ok_or("--exit-after-ms needs a number")?;
                let ms: u64 = v.parse().map_err(|_| format!("bad --exit-after-ms: {v}"))?;
                out.exit_after = Some(Duration::from_millis(ms));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if out.automation.is_some() != out.automation_home.is_some() {
        return Err("--automation and --automation-home go together".into());
    }
    Ok(out)
}

/// Where a new chat's agent works: the folder the app was started in (`cwd`), unless that is
/// a file system root (an app started from the Finder or a launcher gets `/`); then the home
/// folder; `/` only when neither is known.
pub fn chat_folder(
    cwd: Option<std::path::PathBuf>,
    home: Option<std::path::PathBuf>,
) -> std::path::PathBuf {
    cwd.filter(|d| d.parent().is_some())
        .or(home)
        .unwrap_or_else(|| std::path::PathBuf::from("/"))
}

/// One event line on stdout (JSON), for the checks that run the window hidden.
pub fn event_line(event: &str, fields: serde_json::Value) -> String {
    let mut v = serde_json::json!({"event": event, "os": std::env::consts::OS});
    if let (Some(o), serde_json::Value::Object(f)) = (v.as_object_mut(), fields) {
        o.extend(f);
    }
    v.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_exit_backstop_ends_a_run_its_loop_did_not() {
        let (tx, rx) = std::sync::mpsc::channel();
        let asked = std::time::Instant::now();
        exit_backstop(Duration::from_millis(50), move || tx.send(()).unwrap());
        rx.recv_timeout(Duration::from_secs(10))
            .expect("the backstop did not run");
        assert!(asked.elapsed() >= Duration::from_millis(50));
    }

    #[test]
    fn arguments() {
        assert_eq!(parse_args(s(&[])).unwrap(), Args::default());
        assert_eq!(Args::default().effective_exit_after(), None);
        let a = parse_args(s(&["--hidden", "--exit-after-ms", "900"])).unwrap();
        assert!(a.hidden && !a.smoke);
        assert_eq!(a.effective_exit_after(), Some(Duration::from_millis(900)));
        let smoke = parse_args(s(&["--smoke"])).unwrap();
        assert!(smoke.smoke && smoke.hidden, "a smoke run is always hidden");
        assert_eq!(smoke.effective_exit_after(), Some(HIDDEN_DEFAULT_EXIT));
        assert!(parse_args(s(&["--exit-after-ms", "soon"])).is_err());
        let auto = parse_args(s(&[
            "--automation",
            "127.0.0.1:9",
            "--automation-home",
            "/x",
        ]))
        .unwrap();
        assert!(auto.hidden, "a driven run is always hidden");
        assert_eq!(auto.automation.as_deref(), Some("127.0.0.1:9"));
        assert!(parse_args(s(&["--automation", "127.0.0.1:9"])).is_err());
        assert!(parse_args(s(&["--exit-after-ms"])).is_err());
        assert!(parse_args(s(&["--show"])).is_err());
        assert!(parse_args(s(&["--hub-check"])).unwrap().hub_check);
        assert_eq!(
            parse_args(s(&["--chat-check", "hi"]))
                .unwrap()
                .chat_check
                .as_deref(),
            Some("hi")
        );
        assert!(parse_args(s(&["--chat-check"])).is_err());
        let sc = parse_args(s(&["--smoke-chat", "hi"])).unwrap();
        assert!(
            sc.hidden && sc.smoke_chat.as_deref() == Some("hi"),
            "a smoke chat is hidden"
        );
        let re = parse_args(s(&["--smoke-reopen"])).unwrap();
        assert!(re.smoke_reopen && re.hidden, "a smoke reopen is hidden");
        let sh = parse_args(s(&["--smoke-shell", "do it"])).unwrap();
        assert!(sh.hidden && sh.smoke_shell.as_deref() == Some("do it"));
        assert!(parse_args(s(&["--smoke-shell"])).is_err());
    }

    #[test]
    fn a_chat_works_where_the_app_was_started_but_never_in_the_root() {
        use std::path::PathBuf;
        let (work, home) = (PathBuf::from("/srv/work"), PathBuf::from("/home/u"));
        assert_eq!(chat_folder(Some(work.clone()), Some(home.clone())), work);
        assert_eq!(
            chat_folder(Some(PathBuf::from("/")), Some(home.clone())),
            home
        );
        assert_eq!(chat_folder(None, Some(home.clone())), home);
        assert_eq!(
            chat_folder(Some(PathBuf::from("/")), None),
            PathBuf::from("/")
        );
    }

    #[test]
    fn event_lines_are_json_with_the_os() {
        let l: serde_json::Value =
            serde_json::from_str(&event_line("ready", json!({"ms": 12.5}))).unwrap();
        assert_eq!(l["event"], "ready");
        assert_eq!(l["ms"], 12.5);
        assert_eq!(l["os"], std::env::consts::OS);
    }
}
