//! Tries an agent from the command line: starts Claude Code through its ACP adapter, sends one
//! message, prints the answer as it streams, and stops the agent.
//!
//! ```text
//! faustian-agent-try [--data-root DIR] [--account ID | --account-dir DIR] [--cwd DIR]
//!                    [--allow-tools] [--keep-transcript] [--timeout SECS] MESSAGE
//! ```
//!
//! `--account ID` is `<data root>/accounts/ID` (signed in once with
//! `CLAUDE_CONFIG_DIR=<that folder> claude` and `/login`); `--account-dir` names any Claude Code
//! config folder; with neither, Claude Code's own sign-in. The answer goes to stdout; thinking, tool calls and the end report go to stderr. Tools the
//! agent asks to run are refused unless `--allow-tools` (then allowed once each). The session's
//! transcript is not kept unless `--keep-transcript`. Exit code: 0 when the turn ended normally,
//! 1 otherwise, 2 for a usage error, 124 on timeout.

use faustian_agent::{
    Agent, AgentEvent, ClaudeOpts, PermAnswer, PermissionPolicy, SessionOpts, StopReason,
    account_dir, check_account, claude_spec,
};
use faustian_link::discover::{Channel, DataRoot};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

const USAGE: &str = "usage: faustian-agent-try [--data-root DIR] [--account ID | --account-dir DIR] [--cwd DIR] [--allow-tools] [--keep-transcript] [--timeout SECS] MESSAGE";

struct Args {
    data_root: Option<PathBuf>,
    account: Option<String>,
    account_dir: Option<PathBuf>,
    cwd: Option<PathBuf>,
    allow_tools: bool,
    keep: bool,
    timeout: Duration,
    message: String,
}

fn parse() -> Result<Args, String> {
    let mut a = Args {
        data_root: None,
        account: None,
        account_dir: None,
        cwd: None,
        allow_tools: false,
        keep: false,
        timeout: Duration::from_secs(300),
        message: String::new(),
    };
    let mut words = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "--data-root" => a.data_root = Some(value("--data-root")?.into()),
            "--account" => {
                let id = value("--account")?;
                check_account(&id)?;
                a.account = Some(id);
            }
            "--account-dir" => a.account_dir = Some(value("--account-dir")?.into()),
            "--cwd" => a.cwd = Some(value("--cwd")?.into()),
            "--timeout" => {
                let v = value("--timeout")?;
                a.timeout =
                    Duration::from_secs(v.parse().map_err(|_| format!("bad --timeout {v}"))?);
            }
            "--allow-tools" => a.allow_tools = true,
            "--keep-transcript" => a.keep = true,
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ => words.push(arg),
        }
    }
    a.message = words.join(" ");
    if a.message.trim().is_empty() {
        return Err("no message".into());
    }
    Ok(a)
}

#[tokio::main]
async fn main() {
    let args = match parse() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    std::process::exit(run(args).await);
}

async fn run(args: Args) -> i32 {
    let data_root = match args
        .data_root
        .clone()
        .or_else(|| DataRoot::from_env(Channel::Preview).map(|r| r.path().to_path_buf()))
    {
        Some(r) => r,
        None => {
            eprintln!("no home folder; give --data-root");
            return 2;
        }
    };
    let cwd = match args.cwd.clone().map_or_else(std::env::current_dir, Ok) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no working folder: {e}");
            return 2;
        }
    };
    let account = args
        .account
        .as_deref()
        .map(|id| account_dir(&data_root, id))
        .or(args.account_dir.clone());
    let spec = match claude_spec(&ClaudeOpts {
        data_root,
        account_dir: account,
        cwd: cwd.clone(),
        node: None,
        claude: None,
    }) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    for note in spec
        .version
        .iter()
        .map(|v| v.text())
        .chain(spec.adapter_fallback.iter().map(|f| f.text()))
        .chain(spec.notes.clone())
    {
        eprintln!("[note] {note}");
    }
    let policy = if args.allow_tools {
        PermissionPolicy::AllowOnce
    } else {
        PermissionPolicy::Reject
    };
    let (agent, mut events) = match Agent::start(spec, policy).await {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let printer = tokio::spawn(async move {
        let mut out = std::io::stdout();
        while let Some(ev) = events.recv().await {
            match ev {
                AgentEvent::Text { text, .. } => {
                    let _ = out.write_all(text.as_bytes());
                    let _ = out.flush();
                }
                AgentEvent::Thought { .. } => {}
                AgentEvent::ToolCall { title, status, .. } => {
                    eprintln!("\n[tool] {title} ({status})")
                }
                AgentEvent::ToolCallUpdate {
                    status: Some(status),
                    ..
                } => eprintln!("[tool] {status}"),
                AgentEvent::Permission {
                    title, answered, ..
                } => {
                    let how = match answered {
                        Some(PermAnswer::Selected(o)) => o,
                        _ => "cancelled".into(),
                    };
                    eprintln!("\n[permission] {title}: {how}");
                }
                AgentEvent::Exited { .. } => break,
                _ => {}
            }
        }
    });
    let session = match agent
        .new_session(
            &cwd,
            &SessionOpts {
                persist: args.keep,
                ..SessionOpts::default()
            },
        )
        .await
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            agent.shutdown().await;
            return 1;
        }
    };
    let turn = tokio::time::timeout(args.timeout, agent.prompt(&session, &args.message)).await;
    let code = match turn {
        Ok(Ok(StopReason::EndTurn)) => {
            println!();
            eprintln!("[stop: end_turn]");
            0
        }
        Ok(Ok(other)) => {
            println!();
            eprintln!("[stop: {}]", other.as_str());
            1
        }
        Ok(Err(e)) => {
            eprintln!("\n{e}");
            1
        }
        Err(_) => {
            agent.cancel(&session);
            eprintln!("\n[timed out after {} s]", args.timeout.as_secs());
            124
        }
    };
    let exit = agent.shutdown().await;
    let _ = printer.await;
    eprintln!(
        "[agent exited: {}{}]",
        exit.code
            .map_or("signal".to_string(), |c| format!("code {c}")),
        if exit.killed {
            ", killed after the grace time"
        } else {
            ""
        }
    );
    code
}
