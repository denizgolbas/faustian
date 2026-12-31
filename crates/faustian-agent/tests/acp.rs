//! The ACP conversation against a fake agent: this test binary again, filtered to `fake_agent`,
//! which answers ACP on stdin/stdout the way Claude Code's adapter does. No network, no account.

use faustian_agent::{
    ADAPTERS_ENV, Agent, AgentError, AgentEvent, AgentSpec, ClaudeOpts, KEEP_ENV, LOOKED_IN,
    PermAnswer, PermissionPolicy, SessionId, SessionOpts, StopReason, TEST_ACP_ENV,
    TEST_PROGRAM_DIRS_ENV, adapter_entry, claude_spec_in, install_hint, setup_in,
};
use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

const FAKE: &str = "FAUSTIAN_AGENT_TEST_FAKE";
const STUBBORN: &str = "FAUSTIAN_AGENT_TEST_STUBBORN";
const X: &str = "FAUSTIAN_AGENT_TEST_X";
/// Windows: a handle of the test's (its value, `|`, the file it is of) the fake agent looks for.
#[cfg_attr(not(windows), allow(dead_code))]
const HANDLE: &str = "FAUSTIAN_AGENT_TEST_HANDLE";
/// What [`fake_left`] is: `middle` (starts a `sleeper`, says its pid, ends), `sleeper`.
const LEFT: &str = "FAUSTIAN_AGENT_TEST_LEFT";

// ------------------------------------------------------------------ the fake agent

fn send(out: &mut std::io::Stdout, v: Value) {
    writeln!(out, "{v}").unwrap();
    out.flush().unwrap();
}

fn update(sid: &str, u: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid, "update": u}})
}

/// The fake agent's settings (ACP `configOptions`): one mode option, at `mode`.
fn modes(mode: &str) -> Value {
    json!([{"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": mode,
        "options": [{"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"},
            {"value": "acceptEdits", "name": "Accept Edits"}]}])
}

fn chunk(sid: &str, kind: &str, text: &str) -> Value {
    update(
        sid,
        json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}}),
    )
}

/// Windows: whether the test's handle ([`HANDLE`]) is open in this process on the test's file
/// (`inherited`), and, so a `false` there means something, whether the same look finds the
/// file on a handle of this process's own (`probe`). Null elsewhere, or when not asked.
fn handle_seen() -> Value {
    #[cfg(windows)]
    if let Some(v) = std::env::var(HANDLE).ok()
        && let Some((value, path)) = v.split_once('|')
        && let Ok(value) = value.parse::<usize>()
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
        let is_the_file = |h: usize| {
            let mut buf = vec![0u16; 1024];
            // SAFETY: any value may be asked about: one that is no handle (or no file's) fails.
            let n = unsafe { GetFinalPathNameByHandleW(h as _, buf.as_mut_ptr(), 1024, 0) };
            n > 0
                && (n as usize) < buf.len()
                && String::from_utf16_lossy(&buf[..n as usize]).to_lowercase()
                    == path.to_lowercase()
        };
        let own = std::fs::File::open(path).ok();
        let probe = own.is_some_and(|f| is_the_file(f.as_raw_handle() as usize));
        return json!({"inherited": is_the_file(value), "probe": probe});
    }
    Value::Null
}

/// Not a test of its own: the processes the fake agent's "spawn-orphan" leaves ([`LEFT`]).
#[test]
#[allow(clippy::zombie_processes)] // the sleeper is left on purpose; the agent's stop ends it
fn fake_left() {
    match std::env::var(LEFT).as_deref() {
        Ok("middle") => {
            let sleeper = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "fake_left", "--nocapture", "--test-threads=1"])
                .env(LEFT, "sleeper")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            println!("\nleft={}", sleeper.id());
        }
        // sleep-ok: the process left behind on purpose; it ends by itself if a stop missed it
        Ok("sleeper") => std::thread::sleep(Duration::from_secs(600)),
        _ => {}
    }
}

/// Not a test of its own: the fake agent, when started by `spec()`.
#[test]
fn fake_agent() {
    if std::env::var_os(FAKE).is_none() {
        return;
    }
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let mut out = std::io::stdout();
    // The harness has printed `test fake_agent ... ` without a newline: start on a fresh line.
    writeln!(out).unwrap();
    let mut init = Value::Null;
    let mut waiting: Option<Value> = None; // a prompt waiting for session/cancel
    while let Some(Ok(line)) = lines.next() {
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = m.get("id").cloned().unwrap_or(Value::Null);
        let params = m.get("params").cloned().unwrap_or(Value::Null);
        let sid = params["sessionId"].as_str().unwrap_or("").to_string();
        let done = |out: &mut std::io::Stdout, reason: &str| {
            send(
                out,
                json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}),
            )
        };
        match m["method"].as_str() {
            Some("initialize") => {
                init = params;
                send(
                    &mut out,
                    json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true, "promptCapabilities": {"image": true}}, "agentInfo": {"name": "fake"}, "_meta": {"steering": {"supported": true}}}}),
                );
            }
            Some("session/new") => {
                send(
                    &mut out,
                    json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "s1", "configOptions": modes("default")}}),
                );
                let names: Vec<String> = std::env::vars_os()
                    .map(|(k, _)| k.to_string_lossy().into_owned())
                    .collect();
                send(
                    &mut out,
                    update(
                        "s1",
                        json!({"sessionUpdate": "x_seen", "init": init, "new": params,
                               "env": names, "x": std::env::var(X).ok(),
                               "handle": handle_seen()}),
                    ),
                );
            }
            // Replays the session's history, then answers.
            Some("session/load") => {
                let sid = params["sessionId"].as_str().unwrap_or("").to_string();
                send(&mut out, chunk(&sid, "user_message_chunk", "earlier"));
                send(&mut out, chunk(&sid, "agent_message_chunk", "replayed"));
                send(
                    &mut out,
                    json!({"jsonrpc": "2.0", "id": id, "result": {"configOptions": modes("plan")}}),
                );
            }
            // Sets the mode; answers with the settings now.
            Some("session/set_config_option") => {
                let value = params["value"].as_str().unwrap_or("");
                send(
                    &mut out,
                    json!({"jsonrpc": "2.0", "id": id, "result": {"configOptions": modes(value)}}),
                );
            }
            // Takes "in" into the turn, and answers it at once; anything else finds no turn to
            // go into.
            Some("_session/steering") => {
                let text = params["prompt"][0]["text"].as_str().unwrap_or("");
                let idle = params["_meta"]["steering"]["idleBehavior"] == "promptRequired";
                let outcome = if text == "in" && idle {
                    "injected"
                } else {
                    "idle"
                };
                send(
                    &mut out,
                    json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}}),
                );
                if outcome == "injected" {
                    let sid = params["sessionId"].as_str().unwrap_or("");
                    send(&mut out, chunk(sid, "agent_message_chunk", "took in"));
                }
            }
            Some("session/cancel") => {
                if let Some(pid) = waiting.take() {
                    send(
                        &mut out,
                        json!({"jsonrpc": "2.0", "id": pid, "result": {"stopReason": "cancelled"}}),
                    );
                }
            }
            Some("session/prompt") => {
                let text = params["prompt"][0]["text"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                // Sends a request to the client and waits for its answer.
                let mut ask = |out: &mut std::io::Stdout, rid: u64, method: &str, p: Value| {
                    send(
                        out,
                        json!({"jsonrpc": "2.0", "id": rid, "method": method, "params": p}),
                    );
                    for l in lines.by_ref() {
                        let r: Value = serde_json::from_str(&l.unwrap()).unwrap();
                        if r["id"] == json!(rid) && r.get("method").is_none() {
                            return r;
                        }
                    }
                    std::process::exit(9);
                };
                match text.as_str() {
                    // Says who its process is signed in as (Claude's adapter's extension), once
                    // with an e-mail that must not be kept, and once with no kind (not an event).
                    "auth" => {
                        send(
                            &mut out,
                            json!({"jsonrpc": "2.0", "method": "_auth/status_update", "params": {"authStatus": {"kind": "account", "label": "Claude Max", "account": {"email": "someone@example.com"}}}}),
                        );
                        send(
                            &mut out,
                            json!({"jsonrpc": "2.0", "method": "_auth/status_update", "params": {"authStatus": {"label": "?"}}}),
                        );
                        send(
                            &mut out,
                            json!({"jsonrpc": "2.0", "method": "_auth/status_update", "params": {"authStatus": {"kind": "none", "label": "Not logged in"}}}),
                        );
                        done(&mut out, "end_turn");
                    }
                    // Says the message's blocks back as it got them.
                    "blocks" => {
                        let got = params["prompt"].to_string();
                        send(&mut out, chunk(&sid, "agent_message_chunk", &got));
                        done(&mut out, "end_turn");
                    }
                    "hello" => {
                        send(&mut out, chunk(&sid, "agent_thought_chunk", "hmm"));
                        send(&mut out, chunk(&sid, "agent_message_chunk", "Hel"));
                        send(&mut out, chunk(&sid, "agent_message_chunk", "lo"));
                        send(
                            &mut out,
                            update(
                                &sid,
                                json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read a.txt", "kind": "read", "status": "pending"}),
                            ),
                        );
                        send(
                            &mut out,
                            update(
                                &sid,
                                json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"}),
                            ),
                        );
                        send(
                            &mut out,
                            update(&sid, json!({"sessionUpdate": "plan", "entries": []})),
                        );
                        done(&mut out, "end_turn");
                    }
                    "permission" => {
                        let r = ask(
                            &mut out,
                            900,
                            "session/request_permission",
                            json!({
                                "sessionId": sid,
                                "toolCall": {"toolCallId": "t2", "title": "Run ls", "kind": "execute",
                                    "rawInput": {"command": "ls"}},
                                "options": [
                                    {"optionId": "a", "name": "Always", "kind": "allow_always"},
                                    {"optionId": "o", "name": "Once", "kind": "allow_once"},
                                    {"optionId": "r", "name": "No", "kind": "reject_once"}
                                ]
                            }),
                        );
                        let o = &r["result"]["outcome"];
                        let said = o["optionId"]
                            .as_str()
                            .unwrap_or(o["outcome"].as_str().unwrap_or("?"));
                        send(
                            &mut out,
                            chunk(&sid, "agent_message_chunk", &format!("chose {said}")),
                        );
                        done(&mut out, "end_turn");
                    }
                    "unknown" => {
                        let r = ask(
                            &mut out,
                            901,
                            "fs/read_text_file",
                            json!({"sessionId": sid, "path": "/x"}),
                        );
                        send(
                            &mut out,
                            chunk(
                                &sid,
                                "agent_message_chunk",
                                &format!("error {}", r["error"]["code"]),
                            ),
                        );
                        done(&mut out, "end_turn");
                    }
                    // The agent changes its mode itself; then a subagent's change.
                    "settings" => {
                        send(
                            &mut out,
                            update(
                                &sid,
                                json!({"sessionUpdate": "config_option_update", "configOptions": modes("acceptEdits")}),
                            ),
                        );
                        send(
                            &mut out,
                            update(
                                &sid,
                                json!({"sessionUpdate": "config_option_update", "configOptions": modes("default"),
                                    "_meta": {"claudeCode": {"parentToolUseId": "toolu_1"}}}),
                            ),
                        );
                        done(&mut out, "end_turn");
                    }
                    // Claude Code goes to another mode by itself (said only as the current
                    // mode); then a subagent's.
                    "mode-self" => {
                        send(
                            &mut out,
                            update(
                                &sid,
                                json!({"sessionUpdate": "current_mode_update", "currentModeId": "plan"}),
                            ),
                        );
                        send(
                            &mut out,
                            update(
                                &sid,
                                json!({"sessionUpdate": "current_mode_update", "currentModeId": "default",
                                    "_meta": {"claudeCode": {"parentToolUseId": "toolu_1"}}}),
                            ),
                        );
                        done(&mut out, "end_turn");
                    }
                    "error" => send(
                        &mut out,
                        json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "nope", "data": {"why": "a test"}}}),
                    ),
                    // Says it has the prompt, then waits for session/cancel.
                    "wait" => {
                        send(&mut out, chunk(&sid, "agent_message_chunk", "waiting"));
                        waiting = Some(id.clone());
                    }
                    "crash" => {
                        eprintln!("fake: going down");
                        std::process::exit(3);
                    }
                    // A child that starts a process and ends at once, leaving it: its pid.
                    // Its line is read, not its whole output: on Windows the process it leaves
                    // inherits its stdout, which then never ends while that one runs.
                    "spawn-orphan" => {
                        let mut middle =
                            std::process::Command::new(std::env::current_exe().unwrap())
                                .args(["--exact", "fake_left", "--nocapture", "--test-threads=1"])
                                .env(LEFT, "middle")
                                .stdin(std::process::Stdio::null())
                                .stdout(std::process::Stdio::piped())
                                .stderr(std::process::Stdio::null())
                                .spawn()
                                .unwrap();
                        let said = std::io::BufReader::new(middle.stdout.take().unwrap());
                        let pid = said
                            .lines()
                            .map_while(Result::ok)
                            .find_map(|l| l.strip_prefix("left=").map(|p| p.trim().to_string()))
                            .unwrap_or_default();
                        let _ = middle.wait();
                        send(&mut out, chunk(&sid, "agent_message_chunk", &pid));
                        done(&mut out, "end_turn");
                    }
                    #[cfg(unix)]
                    #[allow(clippy::zombie_processes)]
                    // ended by the client's group kill
                    "spawn" => {
                        let c = std::process::Command::new("sleep")
                            .arg("600")
                            .spawn()
                            .unwrap();
                        send(
                            &mut out,
                            chunk(&sid, "agent_message_chunk", &c.id().to_string()),
                        );
                        done(&mut out, "end_turn");
                    }
                    other => {
                        send(&mut out, chunk(&sid, "agent_message_chunk", other));
                        // What the turn spent comes with its answer.
                        send(
                            &mut out,
                            json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "max_tokens",
                                "usage": {"inputTokens": 3, "outputTokens": 1, "totalTokens": 4},
                                "_meta": {"quota": {}}}}),
                        );
                    }
                }
            }
            _ => {}
        }
    }
    // End of input: an ACP agent exits. A stubborn one does not.
    if std::env::var_os(STUBBORN).is_some() {
        loop {
            std::thread::park();
        }
    }
    std::process::exit(0);
}

fn spec(stubborn: bool) -> AgentSpec {
    let mut s = AgentSpec::new(std::env::current_exe().unwrap(), std::env::temp_dir());
    s.args = ["--exact", "fake_agent", "--nocapture", "--test-threads=1"]
        .map(String::from)
        .to_vec();
    s.env = vec![(FAKE.into(), "1".into()), (X.into(), "x".into())];
    if stubborn {
        s.env.push((STUBBORN.into(), "1".into()));
    }
    s
}

async fn start(policy: PermissionPolicy) -> (Agent, UnboundedReceiver<AgentEvent>, SessionId) {
    let (agent, events) = Agent::start(spec(false), policy).await.unwrap();
    let s = agent
        .new_session(&std::env::temp_dir(), &SessionOpts::default())
        .await
        .unwrap();
    (agent, events, s)
}

/// Events received so far (after a turn ended they have all arrived: the turn's end is
/// emitted before `prompt` returns).
fn drain(events: &mut UnboundedReceiver<AgentEvent>) -> Vec<AgentEvent> {
    let mut v = Vec::new();
    while let Ok(e) = events.try_recv() {
        v.push(e);
    }
    v
}

fn text_of(events: &[AgentEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

// ------------------------------------------------------------------ tests

/// Linux (o29j8t): an agent given a cgroup writes itself into it before it runs anything; one
/// whose cgroup cannot be written does not start, rather than run outside it.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn an_agent_whose_cgroup_cannot_be_written_does_not_start() {
    let mut s = spec(false);
    s.cgroup = Some("/nonexistent-o29j8t/cgroup.procs".into());
    let started = Agent::start(s, PermissionPolicy::Reject).await;
    let Err(AgentError::Spawn(e)) = started else {
        panic!("started, or failed otherwise");
    };
    assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
}

/// Windows (o29j8t): the agent gets its three pipes and no other handle of its parent's, not
/// even an inheritable one (the hub's own standard handles are; the window's key came on one).
#[cfg(windows)]
#[tokio::test]
async fn an_agent_inherits_no_handle_but_its_own_pipes() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("the-hubs-own");
    let file = std::fs::File::create(&path).unwrap();
    let h = file.as_raw_handle();
    // SAFETY: the handle is open (the file is held to the end of the test).
    let set = unsafe { SetHandleInformation(h as _, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    assert_ne!(set, 0, "{}", std::io::Error::last_os_error());
    let path = std::fs::canonicalize(&path).unwrap();
    let mut s = spec(false);
    s.env
        .push((HANDLE.into(), format!("{}|{}", h as usize, path.display())));
    let (agent, mut events) = Agent::start(s, PermissionPolicy::Reject).await.unwrap();
    let opts = SessionOpts {
        persist: false,
        ..SessionOpts::default()
    };
    agent.new_session(dir.path(), &opts).await.unwrap();
    let Some(AgentEvent::Other { update: seen, .. }) = events.recv().await else {
        panic!()
    };
    assert_eq!(
        seen["handle"],
        json!({"inherited": false, "probe": true}),
        "{seen}"
    );
    agent.shutdown().await;
    drop(file);
}

/// Windows (o29j8t): an agent given a job runs in it from the start, and its stop ends the job.
#[cfg(windows)]
#[tokio::test]
async fn an_agent_runs_in_the_job_its_spec_gives() {
    let job = std::sync::Arc::new(faustian_agent::Job::new().unwrap());
    let mut s = spec(false);
    s.job = Some(job.clone());
    let (agent, _events) = Agent::start(s, PermissionPolicy::Reject).await.unwrap();
    assert!(agent.in_job());
    let pid = agent.pid().unwrap();
    assert!(job.holds(pid).unwrap(), "the agent is in its job");
    assert!(!job.holds(std::process::id()).unwrap(), "the test is not");
    agent.shutdown().await;
    assert!(agent.has_exited());
}

/// Windows: a batch file is not started as an agent (`cmd.exe` would read its arguments again).
#[cfg(windows)]
#[tokio::test]
async fn a_batch_file_is_not_started_as_an_agent() {
    let dir = tempfile::tempdir().unwrap();
    let bat = dir.path().join("agent.cmd");
    let ran = dir.path().join("ran");
    std::fs::write(
        &bat,
        format!("@echo off\r\necho ran> \"{}\"\r\n", ran.display()),
    )
    .unwrap();
    let s = AgentSpec::new(&bat, dir.path());
    let Err(AgentError::Spawn(e)) = Agent::start(s, PermissionPolicy::Reject).await else {
        panic!("started, or failed otherwise");
    };
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidInput, "{e}");
    // Why, and what to do instead.
    let said = e.to_string();
    assert!(
        said.contains("cmd.exe") && said.contains("node.exe"),
        "{said}"
    );
    // Refused before anything was started.
    assert!(!ran.exists(), "the batch file ran");
}

/// Claude's adapter says who its process is signed in as (`_auth/status_update`): an `Auth`
/// event with its kind and label only (no e-mail); one with no kind is none.
#[tokio::test]
async fn the_agent_says_who_it_is_signed_in_as() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    assert_eq!(agent.prompt(&s, "auth").await.unwrap(), StopReason::EndTurn);
    let auth: Vec<AgentEvent> = drain(&mut events)
        .into_iter()
        .filter(|e| matches!(e, AgentEvent::Auth { .. }))
        .collect();
    assert_eq!(
        auth,
        [
            AgentEvent::Auth {
                kind: "account".into(),
                label: "Claude Max".into()
            },
            AgentEvent::Auth {
                kind: "none".into(),
                label: "Not logged in".into()
            },
        ]
    );
}

#[tokio::test]
async fn a_loaded_session_goes_on_without_its_replayed_history() {
    let (agent, mut events) = Agent::start(spec(false), PermissionPolicy::Reject)
        .await
        .unwrap();
    assert!(agent.can_load_session());
    let s = SessionId("s9".into());
    agent.load_session(&s, &std::env::temp_dir()).await.unwrap();
    assert_eq!(
        agent.prompt(&s, "hello").await.unwrap(),
        StopReason::EndTurn
    );
    let seen = drain(&mut events);
    assert_eq!(
        text_of(&seen),
        "Hello",
        "the replay is not reported: {seen:?}"
    );
    agent.shutdown().await;
}

#[tokio::test]
async fn the_sessions_settings_are_kept_and_set() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    let mode = |agent: &Agent, s: &SessionId| agent.config_options(s)[0]["currentValue"].clone();
    assert_eq!(mode(&agent, &s), "default", "from session/new");
    assert_eq!(agent.config_options(&SessionId("none".into())), Value::Null);
    let now = agent.set_config_option(&s, "mode", "plan").await.unwrap();
    assert_eq!(now[0]["currentValue"], "plan");
    assert_eq!(mode(&agent, &s), "plan");

    // The agent's own update is kept, a subagent's is not; both come as events.
    agent.prompt(&s, "settings").await.unwrap();
    assert_eq!(mode(&agent, &s), "acceptEdits");
    let updates = drain(&mut events)
        .into_iter()
        .filter(|e| matches!(e, AgentEvent::Other { update, .. } if update["sessionUpdate"] == "config_option_update"))
        .count();
    assert_eq!(updates, 2);
    // The mode Claude Code went to by itself is kept too, a subagent's is not.
    agent.prompt(&s, "mode-self").await.unwrap();
    assert_eq!(mode(&agent, &s), "plan");

    let loaded = SessionId("s9".into());
    agent
        .load_session(&loaded, &std::env::temp_dir())
        .await
        .unwrap();
    assert_eq!(mode(&agent, &loaded), "plan", "from session/load");
    agent.shutdown().await;
}

/// A message steered in says whether the agent took it, and so does an event by its tag, in the
/// agent's order: before what the agent said after taking it.
#[tokio::test]
async fn a_message_steered_in_says_whether_the_agent_took_it() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    assert!(agent.can_steer());
    assert!(agent.steer(&s, "in", 7).await.unwrap());
    assert!(!agent.steer(&s, "out", 8).await.unwrap());
    let ev = drain(&mut events);
    let said: Vec<String> = ev
        .iter()
        .filter_map(|e| match e {
            AgentEvent::Steered {
                session,
                tag,
                injected,
            } if *session == s => Some(format!("steered {tag} {injected}")),
            AgentEvent::Text { session, text } if *session == s => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["steered 7 true", "took in", "steered 8 false"]);
    agent.shutdown().await;
}

#[tokio::test]
async fn a_message_streams_its_answer_then_the_end_of_the_turn() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    assert_eq!(agent.init_result()["agentInfo"]["name"], "fake");
    assert_eq!(
        agent.prompt(&s, "hello").await.unwrap(),
        StopReason::EndTurn
    );
    let ev = drain(&mut events);
    let s1 = SessionId("s1".into());
    assert!(
        matches!(&ev[0], AgentEvent::Other { update, .. } if update["sessionUpdate"] == "x_seen")
    );
    assert_eq!(
        ev[1..],
        [
            AgentEvent::Thought {
                session: s1.clone(),
                text: "hmm".into()
            },
            AgentEvent::Text {
                session: s1.clone(),
                text: "Hel".into()
            },
            AgentEvent::Text {
                session: s1.clone(),
                text: "lo".into()
            },
            AgentEvent::ToolCall {
                session: s1.clone(),
                id: "t1".into(),
                title: "Read a.txt".into(),
                kind: "read".into(),
                status: "pending".into(),
                update: json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read a.txt", "kind": "read", "status": "pending"})
            },
            AgentEvent::ToolCallUpdate {
                session: s1.clone(),
                id: "t1".into(),
                status: Some("completed".into()),
                title: None,
                update: json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed"})
            },
            AgentEvent::Other {
                session: s1.clone(),
                update: json!({"sessionUpdate": "plan", "entries": []})
            },
            // The end of the turn, in the same stream, after its updates.
            AgentEvent::TurnEnded {
                session: s1.clone(),
                stop: StopReason::EndTurn,
                usage: Value::Null
            },
        ]
    );
    // Another turn on the same session, with another stop reason, and what it spent.
    assert_eq!(
        agent.prompt(&s, "abc").await.unwrap(),
        StopReason::MaxTokens
    );
    let ev = drain(&mut events);
    assert_eq!(text_of(&ev), "abc");
    assert_eq!(
        ev.last(),
        Some(&AgentEvent::TurnEnded {
            session: s1,
            stop: StopReason::MaxTokens,
            usage: json!({"usage": {"inputTokens": 3, "outputTokens": 1, "totalTokens": 4},
                "meta": {"quota": {}}})
        })
    );
    let exit = agent.shutdown().await;
    assert_eq!((exit.code, exit.killed), (Some(0), false));
    assert!(matches!(
        events.recv().await,
        Some(AgentEvent::Exited { code: Some(0), .. })
    ));
    assert!(events.recv().await.is_none(), "Exited is the last event");
}

/// A session's MCP servers go in `session/new` as given.
#[tokio::test]
async fn a_session_gets_the_mcp_servers_it_is_given() {
    let (agent, mut events) = Agent::start(spec(false), PermissionPolicy::Reject)
        .await
        .unwrap();
    let server = json!({"name": "faustian", "command": "/bin/faustiand", "args": ["mcp"],
        "env": [{"name": "A", "value": "b"}]});
    let opts = SessionOpts {
        mcp_servers: vec![server.clone()],
        ..SessionOpts::default()
    };
    agent.new_session(Path::new("/w"), &opts).await.unwrap();
    let Some(AgentEvent::Other { update: seen, .. }) = events.recv().await else {
        panic!()
    };
    assert_eq!(seen["new"]["mcpServers"], json!([server]));
    agent.shutdown().await;
}

/// What the client says in `initialize` and `session/new`, and the environment the agent gets.
#[tokio::test]
async fn the_handshake_and_the_environment() {
    let (agent, mut events) = Agent::start(spec(false), PermissionPolicy::Reject)
        .await
        .unwrap();
    agent
        .new_session(
            Path::new("/w"),
            &SessionOpts {
                persist: false,
                ..SessionOpts::default()
            },
        )
        .await
        .unwrap();
    let Some(AgentEvent::Other { update: seen, .. }) = events.recv().await else {
        panic!()
    };
    let init = &seen["init"];
    assert_eq!(init["protocolVersion"], 1);
    assert_eq!(init["clientCapabilities"]["fs"]["readTextFile"], false);
    assert_eq!(init["clientCapabilities"]["terminal"], false);
    // m8yolw: the agent runs its commands itself; what they print comes in its tool calls'
    // `_meta`, in pieces (`terminal_output_delta`), for the hub to show.
    assert_eq!(
        init["clientCapabilities"]["_meta"],
        json!({"terminal_output": true, "terminal_output_delta": true})
    );
    assert_eq!(init["clientCapabilities"]["subagents"], json!({}));
    assert_eq!(
        init["clientCapabilities"]["session"]["compaction"],
        json!({})
    );
    // The adapter's notices come as notices, not as words of the agent's answer.
    assert_eq!(init["clientCapabilities"]["session"]["notices"], json!({}));
    // A page to visit (an MCP server's sign-in) is handed over as ACP's URL elicitation.
    assert_eq!(
        init["clientCapabilities"]["elicitation"],
        json!({"url": {}})
    );
    assert_eq!(init["clientInfo"]["name"], "faustian");
    assert_eq!(seen["new"]["cwd"], "/w");
    assert_eq!(seen["new"]["mcpServers"], json!([]));
    assert_eq!(
        seen["new"]["_meta"]["claudeCode"]["options"]["persistSession"],
        false
    );
    // An allow-list, not the parent's environment: nothing else reaches the agent.
    assert_eq!(seen["x"], "x");
    let names: Vec<&str> = seen["env"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for n in &names {
        assert!(
            KEEP_ENV.contains(n) || [FAKE, X].contains(n),
            "{n} was passed on"
        );
    }
    assert!(names.contains(&"PATH"));
    agent.shutdown().await;
}

#[tokio::test]
async fn a_persisted_session_sends_no_meta() {
    let (agent, mut events, _s) = start(PermissionPolicy::Reject).await;
    let Some(AgentEvent::Other { update: seen, .. }) = events.recv().await else {
        panic!()
    };
    assert!(seen["new"].get("_meta").is_none());
    agent.shutdown().await;
}

/// The policy answers (never "always"), and the request is still reported so the user can see
/// why the agent stopped.
#[tokio::test]
async fn permission_policies_answer_and_report() {
    for (policy, chosen) in [
        (PermissionPolicy::AllowOnce, "o"),
        (PermissionPolicy::Reject, "r"),
    ] {
        let (agent, mut events, s) = start(policy).await;
        agent.prompt(&s, "permission").await.unwrap();
        let ev = drain(&mut events);
        let reported: Vec<_> = ev
            .iter()
            .filter_map(|e| match e {
                AgentEvent::Permission {
                    title, answered, ..
                } => Some((title.as_str(), answered.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            reported,
            [("Run ls", Some(PermAnswer::Selected(chosen.into())))],
            "{policy:?}"
        );
        assert_eq!(text_of(&ev), format!("chose {chosen}"), "{policy:?}");
        agent.shutdown().await;
    }
}

#[tokio::test]
async fn an_asked_permission_waits_for_the_answer() {
    for (answer, said) in [
        (PermAnswer::Selected("a".into()), "chose a"),
        (PermAnswer::Cancelled, "chose cancelled"),
    ] {
        let (agent, mut events, s) = start(PermissionPolicy::Ask).await;
        let agent = std::sync::Arc::new(agent);
        let turn = tokio::spawn({
            let agent = agent.clone();
            let s = s.clone();
            async move { agent.prompt(&s, "permission").await }
        });
        let (id, options) = loop {
            if let AgentEvent::Permission {
                id,
                title,
                options,
                session,
                answered,
                tool_call,
            } = events.recv().await.unwrap()
            {
                assert_eq!(
                    (title.as_str(), session, answered),
                    ("Run ls", s.clone(), None)
                );
                assert_eq!(tool_call["rawInput"]["command"], "ls", "{tool_call}");
                assert_eq!(tool_call["kind"], "execute");
                break (id, options);
            }
        };
        assert_eq!(
            options.iter().map(|o| o.kind.as_str()).collect::<Vec<_>>(),
            ["allow_always", "allow_once", "reject_once"]
        );
        agent.answer_permission(id, answer);
        // Already answered: ignored.
        agent.answer_permission(id, PermAnswer::Selected("o".into()));
        assert_eq!(turn.await.unwrap().unwrap(), StopReason::EndTurn);
        assert_eq!(text_of(&drain(&mut events)), said);
        agent.shutdown().await;
    }
}

#[tokio::test]
async fn requests_we_did_not_offer_are_method_not_found() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    agent.prompt(&s, "unknown").await.unwrap();
    assert_eq!(text_of(&drain(&mut events)), "error -32601");
    agent.shutdown().await;
}

#[tokio::test]
async fn an_error_answer_fails_the_turn() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    match agent.prompt(&s, "error").await {
        Err(AgentError::Rpc { code, message }) => {
            assert_eq!((code, message.as_str()), (-32000, "nope"))
        }
        other => panic!("{other:?}"),
    }
    assert!(drain(&mut events).iter().any(|e| matches!(e,
        AgentEvent::TurnFailed { session, error, data, sign_in: false }
            if session == &s && error.contains("nope") && data == &serde_json::json!({"why": "a test"}))));
    agent.shutdown().await;
}

/// `cancel` from another task while `prompt` waits (the agent is shared by reference).
#[tokio::test]
async fn cancel_from_another_task_ends_the_turn() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    let agent = std::sync::Arc::new(agent);
    let turn = tokio::spawn({
        let agent = agent.clone();
        let s = s.clone();
        async move { agent.prompt(&s, "wait").await }
    });
    // A cancel that reaches the agent before the prompt is ignored by it: wait until the agent
    // says it has the prompt.
    loop {
        let e = tokio::time::timeout(Duration::from_secs(10), events.recv())
            .await
            .expect("the agent says it is waiting")
            .expect("events go on");
        if matches!(&e, AgentEvent::Text { text, .. } if text == "waiting") {
            break;
        }
    }
    agent.cancel(&s);
    assert_eq!(turn.await.unwrap().unwrap(), StopReason::Cancelled);
    assert!(drain(&mut events).iter().any(|e| matches!(
        e,
        AgentEvent::TurnEnded {
            stop: StopReason::Cancelled,
            ..
        }
    )));
    agent.shutdown().await;
}

/// A turn let go ([`Agent::let_turn_go`], a stop its agent did not answer in time): its answer,
/// when it comes late, still ends its `prompt` call, but it is no event: the next turn's end is
/// the only `TurnEnded`.
#[tokio::test]
async fn a_turn_let_go_ends_with_no_event() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    let agent = std::sync::Arc::new(agent);
    let turn = tokio::spawn({
        let agent = agent.clone();
        let s = s.clone();
        async move { agent.prompt(&s, "wait").await }
    });
    loop {
        let e = tokio::time::timeout(Duration::from_secs(10), events.recv())
            .await
            .expect("the agent says it is waiting")
            .expect("events go on");
        if matches!(&e, AgentEvent::Text { text, .. } if text == "waiting") {
            break;
        }
    }
    agent.let_turn_go(&s);
    // Its late end: the call has it, the events do not.
    agent.cancel(&s);
    assert_eq!(turn.await.unwrap().unwrap(), StopReason::Cancelled);
    assert_eq!(
        agent.prompt(&s, "hello").await.unwrap(),
        StopReason::EndTurn
    );
    let ends: Vec<StopReason> = drain(&mut events)
        .into_iter()
        .filter_map(|e| match e {
            AgentEvent::TurnEnded { stop, .. } => Some(stop),
            _ => None,
        })
        .collect();
    assert_eq!(ends, [StopReason::EndTurn], "only the next turn's end");
    agent.shutdown().await;
}

#[tokio::test]
async fn an_agent_that_dies_fails_the_turn_and_every_later_call() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    match agent.prompt(&s, "crash").await {
        Err(AgentError::Exited { code, stderr_tail }) => {
            assert_eq!(code, Some(3));
            assert!(stderr_tail.contains("fake: going down"), "{stderr_tail}");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        agent.prompt(&s, "hello").await,
        Err(AgentError::Exited { code: Some(3), .. })
    ));
    let last = loop {
        match events.recv().await {
            Some(e @ AgentEvent::Exited { .. }) => break e,
            Some(_) => continue,
            None => panic!("no Exited event"),
        }
    };
    assert!(matches!(last, AgentEvent::Exited { code: Some(3), .. }));
    assert!(events.recv().await.is_none(), "Exited is the last event");
    assert!(agent.has_exited());
    let e = agent.shutdown().await;
    assert_eq!((e.code, e.killed), (Some(3), false));
}

#[tokio::test]
async fn shutdown_twice_reports_the_same_end() {
    let (agent, _events, _s) = start(PermissionPolicy::Reject).await;
    let a = agent.shutdown().await;
    let b = agent.shutdown().await;
    assert_eq!(a, b);
    assert_eq!((a.code, a.killed), (Some(0), false));
}

#[tokio::test]
async fn an_agent_that_ignores_end_of_input_is_killed() {
    let (agent, _events) = Agent::start(spec(true), PermissionPolicy::Reject)
        .await
        .unwrap();
    let e = agent.shutdown_with(Duration::from_millis(300)).await;
    assert!(e.killed);
    // Ended by the kill, not by itself: no code where a signal ends it (Unix), the code the
    // kill gives it elsewhere (Windows: 1); never its own clean end.
    assert_ne!(e.code, Some(0), "{e:?}");
    if cfg!(unix) {
        assert_eq!(e.code, None, "ended by a signal");
    }
}

/// Stopping the agent ends what it started too (its process group).
#[cfg(unix)]
#[tokio::test]
async fn shutdown_ends_what_the_agent_started() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    agent.prompt(&s, "spawn").await.unwrap();
    let pid: i32 = text_of(&drain(&mut events)).parse().unwrap();
    // SAFETY: kill with signal 0 only checks that the process exists.
    let alive = |pid: i32| unsafe { libc::kill(pid, 0) } == 0;
    assert!(alive(pid));
    let e = agent.shutdown().await;
    assert!(!e.killed);
    // Killed at once; it may take a moment to be reaped by init.
    for _ in 0..500 {
        if !alive(pid) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await; // sleep-ok: polls a killed process with a deadline (500 tries)
    }
    panic!("the agent's child {pid} is still running");
}

/// Stopping the agent ends what it started, also a process whose parent (the agent's child)
/// ended and left it: on Unix by the agent's process group, on Windows by its job (o29j8t;
/// `taskkill /T` follows parents, and never reaches it).
#[tokio::test]
async fn stopping_an_agent_ends_what_a_child_of_it_left() {
    #[allow(unused_mut)]
    let mut s = spec(false);
    #[cfg(windows)]
    {
        s.job = Some(std::sync::Arc::new(faustian_agent::Job::new().unwrap()));
    }
    let (agent, mut events) = Agent::start(s, PermissionPolicy::Reject).await.unwrap();
    let session = agent
        .new_session(&std::env::temp_dir(), &SessionOpts::default())
        .await
        .unwrap();
    agent.prompt(&session, "spawn-orphan").await.unwrap();
    let said = text_of(&drain(&mut events));
    let pid: u32 = said.trim().parse().unwrap_or_else(|_| panic!("{said:?}"));
    assert!(alive(pid), "left: {pid}");
    agent.shutdown().await;
    // Killed at once; it may take a moment to be reaped.
    for _ in 0..500 {
        if !alive(pid) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await; // sleep-ok: polls a killed process with a deadline (500 tries)
    }
    panic!("what the agent's child left ({pid}) is still running");
}

/// Whether process `pid` runs.
fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    // SAFETY: kill with signal 0 only checks that the process exists.
    return unsafe { libc::kill(pid as i32, 0) } == 0;
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        // SAFETY: a handle opened to wait on, closed here; checked.
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() {
                return false;
            }
            let running = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
            CloseHandle(h);
            running
        }
    }
}

#[tokio::test]
async fn a_missing_program_is_a_spawn_error() {
    let mut s = spec(false);
    s.executable = std::env::temp_dir().join("no-such-agent-program");
    assert!(matches!(
        Agent::start(s, PermissionPolicy::Reject).await,
        Err(AgentError::Spawn(_))
    ));
}

// ------------------------------------------------------------------ claude_spec

/// Installs a stand-in adapter (an empty entry file and its package.json) in an adapters folder.
fn adapters_in(dir: &Path) -> PathBuf {
    let entry = adapter_entry(dir);
    std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
    std::fs::write(&entry, "").unwrap();
    std::fs::write(
        entry
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("package.json"),
        r#"{"version": "0.116.0"}"#,
    )
    .unwrap();
    entry
}

fn opts(root: &Path) -> ClaudeOpts {
    ClaudeOpts {
        data_root: root.into(),
        account_dir: Some(root.join("accounts").join("claude")),
        cwd: root.join("w"),
        node: Some(root.join("bin-a").join("node")),
        claude: Some(root.join("bin-b").join("claude")),
    }
}

/// The environment `claude_spec` reads, with a home of our own (never the real `~/.faustian`).
fn env_of(pairs: &[(&str, &Path)]) -> impl Fn(&str) -> Option<OsString> + use<> {
    let pairs: Vec<(String, OsString)> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.as_os_str().to_owned()))
        .collect();
    move |k| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
}

const HOME: &str = if cfg!(windows) { "USERPROFILE" } else { "HOME" };

#[test]
fn claude_spec_needs_the_adapter_and_says_how_to_install_it() {
    let d = tempfile::tempdir().unwrap();
    let e = claude_spec_in(&opts(d.path()), &env_of(&[(HOME, d.path())])).unwrap_err();
    let t = e.to_string();
    assert!(matches!(e, AgentError::Missing(_)));
    assert!(
        t.contains("npm install --prefix")
            && t.contains("@agentclientprotocol/claude-agent-acp@0.116.0"),
        "{t}"
    );
}

#[test]
fn claude_spec_runs_the_adapter_on_node_for_the_account() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    let entry = adapters_in(&root.join("adapters"));
    let o = opts(&root);
    let s = claude_spec_in(&o, &env_of(&[(HOME, d.path())])).unwrap();
    assert_eq!(s.executable, root.join("bin-a").join("node"));
    assert_eq!(s.args, [entry.to_string_lossy()]);
    assert_eq!(s.cwd, root.join("w"));
    assert!(s.notes.is_empty(), "{:?}", s.notes);
    assert_eq!(
        s.keep_env,
        KEEP_ENV.iter().map(|s| s.to_string()).collect::<Vec<_>>()
    );
    let env = |k: &str| s.env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(
        env("CLAUDE_CODE_EXECUTABLE"),
        Some(root.join("bin-b").join("claude").to_string_lossy().into())
    );
    assert_eq!(
        env("CLAUDE_CONFIG_DIR"),
        Some(
            root.join("accounts")
                .join("claude")
                .to_string_lossy()
                .into()
        )
    );
    let path = env("PATH").unwrap();
    let dirs: Vec<_> = std::env::split_paths(&path).collect();
    assert_eq!(dirs[..2], [root.join("bin-a"), root.join("bin-b")]);
    for name in [
        "CLAUDECODE",
        "CLAUDE_CODE_ENTRYPOINT",
        "CLAUDE_CONFIG_DIR",
        "ANTHROPIC_API_KEY",
        "FAUSTIAN_CHAT_TOKEN",
    ] {
        assert!(!KEEP_ENV.contains(&name), "{name}");
    }

    // No account: no CLAUDE_CONFIG_DIR at all (Claude Code's own sign-in).
    let s = claude_spec_in(
        &ClaudeOpts {
            account_dir: None,
            ..o
        },
        &env_of(&[(HOME, d.path())]),
    )
    .unwrap();
    assert!(s.env.iter().all(|(n, _)| n != "CLAUDE_CONFIG_DIR"));
}

/// An app opened from the Finder gets no shell PATH: `node` and `claude` are still found in the
/// folders they are usually installed in (here the home's `.npm-global/bin` and `.local/bin`),
/// and the agent's PATH starts with their folders.
#[cfg(unix)]
#[test]
fn with_no_path_node_and_claude_are_found_where_they_are_usually_installed() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    let home = d.path().join("home");
    adapters_in(&root.join("adapters"));
    let program = |p: PathBuf| {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    let node = program(home.join(".npm-global/bin/node"));
    let claude = program(home.join(".local/bin/claude"));
    let o = ClaudeOpts {
        node: None,
        claude: None,
        ..opts(&root)
    };
    let empty = PathBuf::new();
    for env in [
        env_of(&[(HOME, &home), ("PATH", &empty)]),
        env_of(&[(HOME, &home)]),
    ] {
        let s = claude_spec_in(&o, &env).unwrap();
        assert_eq!(s.executable, node);
        let var = |k: &str| s.env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(
            var("CLAUDE_CODE_EXECUTABLE"),
            Some(claude.to_string_lossy().into())
        );
        let path = var("PATH").unwrap();
        let dirs: Vec<_> = std::env::split_paths(&path).collect();
        assert_eq!(
            dirs[..2],
            [node.parent().unwrap(), claude.parent().unwrap()]
        );
        assert!(dirs.contains(&PathBuf::from("/usr/bin")), "{dirs:?}");
        // An empty entry would be the working folder.
        assert!(!dirs.contains(&PathBuf::new()), "{dirs:?}");
    }
}

/// A program file the search takes for `node` or `claude` (it is never run here).
#[cfg(unix)]
fn program(p: PathBuf) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// A computer with nothing installed: Node.js, the adapter and `claude` are all missing, in the
/// order to install them, each with how; `FAUSTIAN_TEST_PROGRAM_DIRS` (an empty folder here)
/// stands for the whole search, so this machine's own programs are not found.
#[test]
fn a_bare_computer_needs_node_the_adapter_and_claude_in_that_order() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    let home = d.path().join("home");
    let bin = d.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let needs = setup_in(
        &root,
        &env_of(&[(HOME, &home), (TEST_PROGRAM_DIRS_ENV, &bin)]),
    );
    let what: Vec<&str> = needs.iter().map(|n| n.what).collect();
    assert_eq!(what, ["node", "adapter", "claude"]);
    let rows: Vec<Value> = needs.iter().map(|n| n.to_json()).collect();
    assert_eq!(rows[0]["url"], "https://nodejs.org", "{}", rows[0]);
    if cfg!(target_os = "macos") {
        assert_eq!(rows[0]["command"], "brew install node");
    }
    assert_eq!(
        rows[1],
        json!({"what": "adapter", "command": install_hint(&root)})
    );
    let claude = rows[2]["command"].as_str().unwrap();
    assert!(claude.contains("https://claude.ai/install."), "{claude}");
    assert_eq!(
        claude,
        faustian_agent::claude_install_command(),
        "the one the sign-in card gives too"
    );
    assert!(rows[2].get("url").is_none(), "{}", rows[2]);
    // node and claude say where they were looked for; the adapter is not a program on PATH.
    assert_eq!(rows[0]["looked"], LOOKED_IN);
    assert_eq!(rows[2]["looked"], LOOKED_IN);
    for place in ["PATH", "nvm", "fnm", "Volta", ".local"] {
        assert!(
            LOOKED_IN.to_lowercase().contains(&place.to_lowercase()),
            "{place}: {LOOKED_IN}"
        );
    }
    if !cfg!(windows) {
        // Homebrew's own folder: the Mac's, or Linux's (Linuxbrew).
        let brew = if cfg!(target_os = "macos") {
            "/opt/homebrew/bin"
        } else {
            "/home/linuxbrew/.linuxbrew/bin"
        };
        for place in ["~/.asdf", "mise", brew, "/usr/local/bin"] {
            assert!(LOOKED_IN.contains(place), "{place}: {LOOKED_IN}");
        }
    }
}

/// `node` and `claude` installed in the home by a Node.js version manager (nvm, fnm, asdf,
/// mise) or volta are found though `PATH` does not name them (an app started from the desktop
/// or Finder has a short one): the newest version, by number and not by name, whichever
/// manager has it; a manager's variable (`NVM_DIR`…) moves its folder. All in a scratch home.
#[cfg(unix)]
#[test]
fn programs_a_version_manager_put_in_the_home_are_found_newest_first() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    adapters_in(&root.join("adapters"));
    let o = ClaudeOpts {
        node: None,
        claude: None,
        ..opts(&root)
    };
    let empty = PathBuf::new();
    let started = |env: &dyn Fn(&str) -> Option<OsString>| {
        let s = claude_spec_in(&o, env).unwrap();
        let claude = s
            .env
            .iter()
            .find(|(n, _)| n == "CLAUDE_CODE_EXECUTABLE")
            .map(|(_, v)| PathBuf::from(v));
        (s.executable, claude)
    };

    // Each manager alone, at its own folder.
    let fnm = if cfg!(target_os = "macos") {
        "Library/Application Support/fnm/node-versions/v20.1.0/installation/bin"
    } else {
        ".local/share/fnm/node-versions/v20.1.0/installation/bin"
    };
    for (name, bin) in [
        ("nvm", ".nvm/versions/node/v20.1.0/bin"),
        ("fnm", fnm),
        ("fnm-old", ".fnm/node-versions/v20.1.0/installation/bin"),
        ("asdf", ".asdf/installs/nodejs/20.1.0/bin"),
        ("mise", ".local/share/mise/installs/node/20.1.0/bin"),
        ("volta", ".volta/bin"),
        ("asdf-shims", ".asdf/shims"),
    ] {
        let home = d.path().join(name);
        let node = program(home.join(bin).join("node"));
        let claude = program(home.join(bin).join("claude"));
        let env = env_of(&[(HOME, &home), ("PATH", &empty)]);
        assert_eq!(started(&env), (node, Some(claude)), "{name}");
    }

    // Three managers in one home: the newest version wins, v22 over v9 (not by the name).
    let home = d.path().join("many");
    program(home.join(".nvm/versions/node/v9.11.2/bin/node"));
    program(home.join(".nvm/versions/node/v18.20.4/bin/node"));
    let newest = program(home.join(".asdf/installs/nodejs/22.11.0/bin/node"));
    program(home.join(".local/share/mise/installs/node/20.18.0/bin/node"));
    std::fs::create_dir_all(home.join(".nvm/versions/node/system")).unwrap();
    // claude, installed with npm in one version only, is found in it.
    let claude = program(home.join(".nvm/versions/node/v18.20.4/bin/claude"));
    let env = env_of(&[(HOME, &home), ("PATH", &empty)]);
    assert_eq!(started(&env), (newest.clone(), Some(claude.clone())));
    let s = claude_spec_in(&o, &env).unwrap();
    let path = s.env.iter().find(|(n, _)| n == "PATH").unwrap().1.clone();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    assert_eq!(
        dirs[..2],
        [newest.parent().unwrap(), claude.parent().unwrap()],
        "the agent runs with them first on its PATH"
    );
    // On PATH comes first all the same.
    let on_path = d.path().join("on-path");
    let first = program(on_path.join("node"));
    let env = env_of(&[(HOME, &home), ("PATH", &on_path)]);
    assert_eq!(started(&env).0, first);

    // NVM_DIR names nvm's folder: the one in the home is then not looked at.
    let moved = d.path().join("nvm-elsewhere");
    let node = program(moved.join("versions/node/v30.0.0/bin/node"));
    let home = d.path().join("moved-home");
    program(home.join(".nvm/versions/node/v31.0.0/bin/node"));
    let env = env_of(&[(HOME, &home), ("PATH", &empty), ("NVM_DIR", &moved)]);
    assert_eq!(started(&env).0, node);
}

/// `FAUSTIAN_TEST_PROGRAM_DIRS` replaces `PATH` and the home's folders as well, not only the
/// usual install folders: `node` and `claude` in either are not found, nor started.
#[cfg(unix)]
#[test]
fn the_test_program_folders_replace_the_whole_search() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    let home = d.path().join("home");
    let on_path = d.path().join("on-path");
    let bin = d.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    adapters_in(&root.join("adapters"));
    program(home.join(".local/bin/claude"));
    program(home.join(".npm-global/bin/node"));
    program(on_path.join("node"));
    program(on_path.join("claude"));
    let env = env_of(&[
        (HOME, &home),
        ("PATH", &on_path),
        (TEST_PROGRAM_DIRS_ENV, &bin),
    ]);
    let what: Vec<&str> = setup_in(&root, &env).iter().map(|n| n.what).collect();
    assert_eq!(what, ["node", "claude"], "the adapter is installed");
    let o = ClaudeOpts {
        node: None,
        claude: None,
        ..opts(&root)
    };
    let e = claude_spec_in(&o, &env).unwrap_err();
    assert!(e.to_string().contains("Node.js"), "{e}");

    // Installed in the given folder: nothing is missing, and they are the ones started.
    let node = program(bin.join("node"));
    let claude = program(bin.join("claude"));
    assert_eq!(setup_in(&root, &env), []);
    let s = claude_spec_in(&o, &env).unwrap();
    assert_eq!(s.executable, node);
    let var = |k: &str| s.env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(
        var("CLAUDE_CODE_EXECUTABLE"),
        Some(claude.to_string_lossy().into())
    );
    assert_eq!(
        var("PATH"),
        Some(bin.to_string_lossy().into()),
        "nothing of the machine's"
    );
}

/// The stand-in agent of the tests needs nothing installed.
#[test]
fn with_the_stand_in_agent_nothing_is_missing() {
    let d = tempfile::tempdir().unwrap();
    let bin = d.path().join("bin");
    let stub = d.path().join("stub");
    let env = env_of(&[
        (HOME, d.path()),
        (TEST_PROGRAM_DIRS_ENV, &bin),
        (TEST_ACP_ENV, &stub),
    ]);
    assert_eq!(setup_in(&d.path().join("root"), &env), []);
}

/// FAUSTIAN_ACP_ADAPTERS, then `<root>/adapters`, then v2's install (read only, with a note).
#[test]
fn the_adapter_is_looked_for_in_order() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    let home = d.path().join("home");
    let v2 = adapters_in(&home.join(".faustian").join("adapters"));
    let env = env_of(&[(HOME, &home)]);
    let s = claude_spec_in(&opts(&root), &env).unwrap();
    assert_eq!(s.args, [v2.to_string_lossy()]);
    // Said on its own (a code of its own at the hub: the folder, the command), not as a free
    // note.
    let fallback = s.adapter_fallback.expect("v2's install is said");
    assert_eq!(fallback.entry, v2);
    assert_eq!(fallback.dir, home.join(".faustian").join("adapters"));
    assert_eq!(fallback.install, install_hint(&root));
    let text = fallback.text();
    assert!(
        text.contains("v2's adapter install")
            && text.contains("read only")
            && text.ends_with(&fallback.install),
        "{text}"
    );
    assert!(s.notes.is_empty(), "{:?}", s.notes);

    let own = adapters_in(&root.join("adapters"));
    let s = claude_spec_in(&opts(&root), &env).unwrap();
    assert_eq!(s.args, [own.to_string_lossy()]);
    assert!(s.notes.is_empty());
    assert_eq!(s.adapter_fallback, None);

    let named_dir = d.path().join("named");
    let named = adapters_in(&named_dir);
    std::fs::write(
        named
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("package.json"),
        r#"{"version": "0.200.0"}"#,
    )
    .unwrap();
    let s = claude_spec_in(
        &opts(&root),
        &env_of(&[(HOME, &home), (ADAPTERS_ENV, &named_dir)]),
    )
    .unwrap();
    assert_eq!(s.args, [named.to_string_lossy()]);
    assert_eq!(s.adapter_fallback, None);
    // Another version: said on its own (a code of its own at the hub), not as a free note.
    let version = s.version.expect("another version is said");
    assert_eq!(version.found.as_deref(), Some("0.200.0"));
    assert!(version.text().contains("0.116.0"), "{}", version.text());
    assert!(s.notes.is_empty(), "{:?}", s.notes);
}

/// FAUSTIAN_TEST_ACP replaces the whole command (faustiand's and the app's tests use it).
#[test]
fn the_test_stand_in_replaces_the_command() {
    let d = tempfile::tempdir().unwrap();
    let stub = d.path().join("stub");
    let s = claude_spec_in(
        &opts(d.path()),
        &env_of(&[(HOME, d.path()), (TEST_ACP_ENV, &stub)]),
    )
    .unwrap();
    assert_eq!(s.executable, stub);
    assert!(s.args.is_empty());
    assert_eq!(
        s.env,
        [(
            "CLAUDE_CONFIG_DIR".to_string(),
            d.path()
                .join("accounts")
                .join("claude")
                .to_string_lossy()
                .into_owned()
        )]
    );
}

#[tokio::test]
async fn a_message_goes_as_the_blocks_given_and_the_agent_says_it_takes_images() {
    let (agent, mut events, s) = start(PermissionPolicy::Reject).await;
    assert!(agent.takes_images());
    let blocks = vec![
        json!({"type": "text", "text": "blocks"}),
        json!({"type": "image", "mimeType": "image/png", "data": "iVBORw=="}),
        json!({"type": "resource_link", "uri": "file:///w/a.txt", "name": "a.txt"}),
    ];
    assert_eq!(
        agent.prompt_blocks(&s, blocks.clone()).await.unwrap(),
        StopReason::EndTurn
    );
    let said: String = drain(&mut events)
        .into_iter()
        .filter_map(|e| match e {
            AgentEvent::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(
        serde_json::from_str::<Value>(&said).unwrap(),
        Value::Array(blocks)
    );
    agent.shutdown().await;
}
