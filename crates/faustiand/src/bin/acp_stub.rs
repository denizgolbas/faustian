//! `faustian-acp-stub`: a test stand-in for an ACP agent (faustiand's tests use it through
//! `FAUSTIAN_TEST_ACP`; never used otherwise). It answers `initialize` and `session/new`, and a
//! `session/prompt` with "echo: <text>" sent in three `agent_message_chunk` updates. A prompt
//! containing "permission" first asks for a permission (options `allow` = allow once, `reject` =
//! reject once; "permission-forever": also `always` = allow always), waits for the answer and adds it to the echo ("(allowed)", "(rejected)",
//! "(cancelled)"); one containing "exit" ends the process (of the first message of a handover
//! its old chat could not write, only the first paragraph is read for these cues, not the old
//! chat's words after it); one containing "refuse" ends its turn
//! with `stopReason` "refusal". `session/new` writes the stub's pid to `stub.pid` in the session's
//! folder (on Unix its parent's to `stub.ppid`); in a folder whose name contains "no-session" it then fails. `session/load` replays a
//! line of history and writes the session id to `loaded` in the folder ("no-load": it fails).
//! Started in a folder whose name contains "cannot-load", it does not say it loads sessions
//! (`agentCapabilities.loadSession` false), as an agent without `session/load`.
//! While the session's folder holds a file `hold-start`, neither is answered (see `held_at_start`).
//! What comes beside a prompt's text is said after the echo: " [image <type>, <n> bytes]", " [link
//! <name> <uri>]" (" [link <name> <uri> <type>]" with a type); it takes images (`promptCapabilities.image`) but in a folder whose name
//! contains "no-images".
//! It writes those files only in a scratch folder (under the system's temporary folder): in any
//! other folder it writes nothing and still answers.
//! Started in a folder whose name contains "exit-at-start", or that holds a file of that name
//! (deleted, the install is mended), it writes a Node.js-like error to stderr and exits at once
//! (as a broken adapter install does); in one containing "no-answer",
//! `session/new` is never answered (an agent that hangs).
//! A prompt containing "slow" streams a long answer, one numbered line every 50 ms for at most
//! 30 s (or the n seconds that "slow <n>s" says, 1 to 30; or until the n lines that
//! "slow <n> lines" says are out, 1 to 600, however long that takes), until a `session/cancel`
//! comes; it then ends its turn with `stopReason` "cancelled".
//! One containing "no-balance" fails its turn with a provider's "402 Insufficient Balance",
//! unless the model is "zen-free": a free model that a folder whose name contains "with-free"
//! adds to the models.
//! One containing "hang-turn" starts a command (`toolu_hang`, in progress), says "hanging" and
//! never ends its turn, a `session/cancel` too (v2's stub `HANG`): the next prompt is answered
//! as ever. Each `session/cancel` it takes outside a slow answer is counted in `stub.cancels`
//! in its session's folder (a scratch one only), so a test can tell a stop that never reached
//! it from one it was given.
//! Started in a folder whose name contains "can-steer", it says it takes messages into a running
//! turn (`_meta.steering.supported`): during a slow answer a `_session/steering` is taken in
//! (outcome "injected", then a line "steered: <text>"), unless its text contains "decline"
//! (outcome "idle", as when no turn runs).
//!
//! Settings as Claude's adapter gives them (ACP `configOptions`, in the `session/new` and
//! `session/load` answers): `mode` (default, acceptEdits, plan, bypassPermissions) and `model`
//! (default, opus, haiku); `session/set_config_option` sets one and answers with them all
//! (never, in a folder whose name contains "deaf-settings"). In a
//! folder whose name contains "with-effort" there is also an `effort` (thought_level: low, medium,
//! high; settable). In a folder whose name contains "auto-mode" the session starts in bypassPermissions ("stuck-mode":
//! and the mode cannot be set). A prompt containing "options?" adds "[mode=… model=…]" to its
//! echo; one containing "account?" adds "[account=…]", its account folder's name (the last part
//! of `CLAUDE_CONFIG_DIR`, "none" without one); one containing "switch" first sends its own `config_option_update` (mode plan), then
//! a subagent's (mode acceptEdits, to be ignored); one containing "mode-self" says the mode
//! Claude Code went to by itself (`current_mode_update`, default).
//!
//! A prompt containing "say-notice" first says a notice of the adapter's ("Model fallback"): as
//! a notice when the client said it takes them (`session.notices`), else as a quoted line of
//! the answer, as the adapter does.
//!
//! A prompt containing "say-mcp" first says, as notices (to a client that takes them), the MCP
//! servers that did not start, as the adapter words them: "pg" (its error has a path),
//! "linear" (needs a sign-in), "db" and "web" in one notice, then "pg" again.
//!
//! A prompt containing "mcp-sign-in" first has Claude Code's stand-in tool of an MCP server
//! that needs a sign-in (`mcp__linear__authenticate`) give its page's address
//! ([`SIGN_IN_URL`]), which the agent then says too ("mcp-sign-in-again", "mcp-sign-in-later": the
//! same by another tool call); one containing "use-linear" uses a tool of
//! that server (`mcp__linear__list_issues`).
//!
//! The sign-in ended: a prompt containing "auth-required" fails its turn as Claude's adapter
//! does then, with ACP's `authRequired` (-32000, "Authentication required"); the next prompt is
//! answered as ever (the adapter starts Claude Code anew once signed in).
//!
//! Who it is signed in as, as Claude's adapter says it at the start of a prompt
//! (`_auth/status_update`): a prompt containing "auth-account" says a Claude subscription
//! ("Claude Max"), "auth-api-key" an API key, "auth-none" signed out; the prompt is answered as
//! ever after.
//!
//! What a turn spent: a prompt containing "spend" sends a `usage_update` whose `cost` (the
//! session's so far, in USD) grows by 0.25, and its answer says `usage` (100 in, 20 out, 120).
//!
//! The usage limit: a prompt containing "hit-limit" is answered (as an ordinary end of turn)
//! "You've hit your limit · resets 7pm (Europe/Istanbul)"; one containing "quota-error" fails its
//! turn with "Claude AI usage limit reached|1767225600". Claude Code's rate limit events, as
//! the adapter gives them: one containing "rate-warning" sends a `usage_update` whose `_meta`
//! has `_claude/rateLimit` (allowed_warning, five_hour, utilization 0.8, resets at 1830297600);
//! one containing "rate-rejected" fails its turn with "Internal error" and the data
//! `{errorKind: "rate_limit", rateLimit: {status: rejected, seven_day, 1830297600}}` (no limit
//! in its words). One containing "rate-passed" sends a `usage_update` whose `_claude/rateLimit`
//! is rejected (seven_day, utilization 1) with a reset long past (1767225600). One containing
//! "rate-windows" sends one as Claude Code 2 does, the use only in `unifiedWindows` (allowed,
//! seven_day; seven_day 0.23 and five_hour 0.5, each with its reset). A word
//! "rate-use:<type>:<utilization>[:<resetsAt>]" sends one of that type and use (allowed_warning,
//! resets at 1830297600 unless given).
//!
//! Tool calls: a prompt containing "run-tools" first runs two, as Claude's adapter reports them:
//! a command (`tool_call` pending, then `tool_call_update`s in progress and completed with its
//! output in a console fence) and an edit (one `tool_call`, completed, with a diff and where).
//! One containing "run-term" runs commands as Claude's adapter reports them to a client that
//! asked for `_meta.terminal_output_delta` at `initialize` (m8yolw): each `tool_call` with
//! `terminal_info` and a terminal mark for content, its input (`rawInput.command`) in an update
//! after it, and its result with the output in `terminal_output_delta` and its
//! `terminal_exit`: "pnpm test" printing "3 passed" (code 0), then "false" printing "boom"
//! (code 1); then "sleep 30" begins and is not said to end (it runs until the agent ends). To a
//! client that did not ask, the same commands as "run-tools"' (output in `content`, no `_meta`).
//! One containing "long-edit" makes one edit of two diffs whose lines are not said: one of 700
//! lines changed (too long for v2 to draw), one short.
//! One containing "edit-here" edits `src/topla.py` in its own folder, said as the real path its
//! process works in (`/private/var/…` on macOS where the folder was given as `/var/…`), as
//! Claude's adapter says it.
//! One containing "spawn-child" leaves a process of its own running under it (itself, with
//! `--linger`: it waits 20 s and ends; its pid in `child.pid`, in a scratch folder only), as a
//! background shell does. One containing "schedule-wakeup" calls ScheduleWakeup (delaySeconds
//! 600, completed), a timer inside the agent. One containing "burn-cpu" keeps a core of its own
//! process busy (no process under it, nothing said) until a file `cool` is in its folder, for at
//! most 30 s. One containing "leave-server" starts itself with `--linger` as an MCP server
//! would be, but in a process group of its own (on Unix), so stopping the stub's group leaves it
//! running (its pid in `server.pid`, in a scratch folder only).
//! One containing "dial-hub" (o29j8t) leaves four processes that dial the hub as the CLI does
//! (role `cli`, named `tree-direct`, `tree-orphan`, `tree-setsid`, `tree-session`) and stay
//! until it goes: one right under the stub, one whose parent ends at once (a double fork: it is
//! left to init), one of those that starts a session of its own first (on Unix; on Windows one
//! detached from its console in a process group of its own, asked first to break away from its
//! job: whether Windows let it goes in `breakaway` in its folder, `refused` or `allowed`), and
//! one that starts a session of its own right under the stub (Unix). The hub's root is
//! read from `hub-home` in its folder; its own pid goes in `agent.pid` there (a scratch folder
//! only).
//! One containing "dial-ui" (ehv13x) leaves one such process under the stub, named `ui-agent`,
//! dialing with the `calls-ui-agent.json` of its folder (role `ui`, no key: an agent's process
//! that read the cookie); with `"onFree": true` there it dials again once the proven window's
//! place is free (`ui.free`), as the app does, and writes whether it is proven then in
//! `free-ui-agent.json` (`{"proven": bool}`); `listening-ui-agent` says it hears `ui.free`.
//! One containing "make-plan" sends a plan of three steps, then the same plan with the first
//! done (each turn the same: a turn's plan is one item). One containing "usage?" sends a
//! `usage_update` (52 000 of 200 000 tokens, by `claude-opus-5-5` in its `_claude/model`). One containing "commands?" sends an
//! `available_commands_update`: review and compact, with login and logout among them. One
//! containing "mcp?" sends one with Claude Code's `mcp` (the composer's ↻ is drawn for it).
//!
//! A recorded turn: a prompt containing "play-subagent-start" plays the first part of
//! `tests/fixtures/streams/subagent-turn.json` (Claude Code's adapter running a subagent, whose
//! own session also says its settings, commands, words and usage), and leaves the subagent
//! running; one containing "play-subagent-end" plays the rest.
//!
//! Subagents: a prompt containing "run-subagent" runs one, as Claude's adapter reports it when
//! asked to: the Task tool call (`toolu_task`), the subagent starting (`subagent_update`, session
//! "sub-1"), the task handed to it (`session_message`), its tool call (`toolu_sub_read`, from its
//! own session, naming the Task as its parent) with its own text, plan and usage (not the chat's),
//! the tool call's end (without the parent), its report, its end, and the Task's end. With
//! "leave-running" in the prompt it is session "sub-2" and stops after its tool call, running.
//!
//! More of what Claude's adapter sends: a prompt containing "think" first sends its reasoning in
//! two `agent_thought_chunk`s ("Let me look" and " at the code."). One containing "tool-error"
//! runs a command that fails (`toolu_fail`: pending, in progress, then failed with the compiler's
//! error in a console fence); one containing "long-output" runs one whose output is 25 000
//! characters (`toolu_long`, completed). One containing "fail-midway" streams "Working on it",
//! starts a tool call (`toolu_mid`, in progress) and then fails its turn ("API Error: Connection
//! error."); one containing "die-midway" does the same (its tool call `toolu_die`), then the
//! process exits (code 3).
//!
//! The team ("Ekip"): the MCP servers `session/new` and `session/load` give are written to
//! `mcp.json` in the session's folder (a scratch one only, as `stub.pid`). A prompt containing
//! "team-call <tool> <json args>" (to the line's end; no args: `{}`; "team-repeat <n> <tool>
//! <json args>": the same call n times, one after the other) starts the "faustian"
//! server as given, speaks MCP to it (initialize, then tools/call) and adds " [team <tool>:
//! <the result's text>]" to its echo (" [team <tool> refused: <text>]" when the result is an
//! error, or the answer a JSON-RPC error; " [no team]" without the server); "team-tools" adds " [tools <names>]". In a folder
//! whose name contains "mcp-http" it says it takes MCP servers over HTTP
//! (`mcpCapabilities.http`), and a server given as `{type: "http", url, headers}` is spoken to
//! by HTTP posts to its url with those headers.
//!
//! Compaction: a prompt containing "compact-now" sends a compaction of the context as Claude's
//! adapter reports it when asked to (`compaction_update` "cmp-1": in progress, then completed
//! with a summary of two lines); one containing "compact-fail" sends one that fails ("cmp-2",
//! in progress, then failed with an error). One containing "compact-slow" is a slow answer (as
//! "slow") during a compaction ("cmp-3"), in progress until the turn ends: then cancelled when
//! the turn was, else completed.

use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The sign-in page the "mcp-sign-in" cue's stand-in tool gives: an OAuth authorization
/// address, with the one-time values (`state`, the PKCE challenge) that must never be kept.
pub const SIGN_IN_URL: &str = "https://mcp.linear.example/authorize?response_type=code&client_id=fa-test-client&code_challenge=ch4llenge-4b1d&code_challenge_method=S256&redirect_uri=http%3A%2F%2Flocalhost%3A7777%2Fcallback&state=st4te-9f3e7c21";

fn send(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

/// A turn of Claude Code's adapter that runs a subagent, as it streams it
/// (`tests/fixtures/streams/subagent-turn.json`).
const SUBAGENT_TURN: &str = include_str!("../../tests/fixtures/streams/subagent-turn.json");

/// A recorded stream's `part` (its `session/update` params in order), its sessions named:
/// `$main` the chat's, `$sub` the subagent's.
fn recorded(stream: &str, part: &str, main: &str, sub: &str) -> Vec<Value> {
    let all: Value = serde_json::from_str(stream).expect("a recorded stream is JSON");
    let text = all[part]
        .to_string()
        .replace("$main", main)
        .replace("$sub", sub);
    match serde_json::from_str(&text) {
        Ok(Value::Array(list)) => list,
        _ => Vec::new(),
    }
}

/// The stub's settings as ACP `configOptions` (in a folder whose name contains "with-effort",
/// also an effort: low, medium, high, at `effort`).
fn config_options(mode: &str, model: &str, effort: &str) -> Value {
    let mut all = json!([
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": mode,
         "options": [
            {"value": "default", "name": "Default"},
            {"value": "acceptEdits", "name": "Accept Edits"},
            {"value": "plan", "name": "Plan Mode"},
            {"value": "bypassPermissions", "name": "Bypass Permissions"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": model,
         "options": [
            {"value": "default", "name": "Default (recommended)"},
            {"value": "opus", "name": "Opus"},
            {"value": "haiku", "name": "Haiku"}]}
    ]);
    let here = std::env::current_dir().unwrap_or_default();
    // A folder whose name contains "with-free": a free model too (OpenCode Zen's way of
    // naming one), for a zero balance.
    if here.to_string_lossy().contains("with-free")
        && let Some(models) = all[1]["options"].as_array_mut()
    {
        models.push(json!({"value": "zen-free", "name": "Zen (free)"}));
    }
    if here.to_string_lossy().contains("with-effort")
        && let Some(list) = all.as_array_mut()
    {
        list.push(
            json!({"id": "effort", "name": "Effort", "category": "thought_level",
                "type": "select", "currentValue": effort, "options": [
                {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"},
                {"value": "high", "name": "High"}]}),
        );
    }
    all
}

fn main() {
    // The processes "dial-hub" leaves behind.
    if std::env::args().nth(1).as_deref() == Some("--dial") {
        dial();
        return;
    }
    // The process "spawn-child" leaves behind.
    if std::env::args().nth(1).as_deref() == Some("--linger") {
        std::thread::sleep(std::time::Duration::from_secs(20));
        return;
    }
    let here = std::env::current_dir().unwrap_or_default();
    if here.to_string_lossy().contains("exit-at-start") || here.join("exit-at-start").exists() {
        eprintln!("Error: Cannot find module '@anthropic-ai/claude-agent-sdk'");
        std::process::exit(1);
    }
    // stdin on its own thread, so a slow answer can watch for `session/cancel` meanwhile.
    let (tx, lines) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    // Lines that came during a slow answer and were not its cancel.
    let mut held: std::collections::VecDeque<String> = Default::default();
    let mut next = 1000u64;
    let (mut mode, mut model) = ("default".to_string(), "default".to_string());
    let mut effort = "medium".to_string();
    // Whether the client takes notices (`clientCapabilities.session.notices`), as the adapter
    // looks.
    let mut notices = false;
    // Whether the client asked for commands' output in `_meta` (`terminal_output_delta`).
    let mut term_meta = false;
    // The MCP servers its session was given.
    let mut servers: Vec<Value> = Vec::new();
    // What its session has cost so far ("spend").
    let mut spent = 0.0f64;
    // Its session's folder, and how many `session/cancel` it took outside a slow answer.
    let (mut folder, mut cancels) = (String::new(), 0u32);
    let stuck = here.to_string_lossy().contains("stuck-mode");
    if here.to_string_lossy().contains("auto-mode") || stuck {
        mode = "bypassPermissions".into();
    }
    while let Some(line) = held.pop_front().or_else(|| lines.recv().ok()) {
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if m["method"] == "session/cancel" && !folder.is_empty() {
            cancels += 1;
            write_in_scratch(&folder, "stub.cancels", &cancels.to_string());
        }
        let (Some(method), Some(id)) = (m["method"].as_str(), m.get("id").cloned()) else {
            continue;
        };
        match method {
            "initialize" => {
                notices = m["params"]["clientCapabilities"]["session"]["notices"].is_object();
                term_meta =
                    m["params"]["clientCapabilities"]["_meta"]["terminal_output_delta"] == true;
                let images = !here.to_string_lossy().contains("no-images");
                let mut r = json!({"protocolVersion": 1, "agentCapabilities": {"loadSession": true,
                    "promptCapabilities": {"image": images}}});
                if here.to_string_lossy().contains("can-steer") {
                    r["_meta"] = json!({"steering": {"supported": true}});
                }
                if here.to_string_lossy().contains("mcp-http") {
                    r["agentCapabilities"]["mcpCapabilities"] = json!({"http": true});
                }
                if here.to_string_lossy().contains("cannot-load") {
                    r["agentCapabilities"]["loadSession"] = json!(false);
                }
                send(&json!({"jsonrpc": "2.0", "id": id, "result": r}));
            }
            // No turn running: nothing to take the message into.
            "_session/steering" if here.to_string_lossy().contains("can-steer") => {
                send(&json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": "idle"}}))
            }
            "session/new" => {
                let cwd = m["params"]["cwd"].as_str().unwrap_or("");
                folder = cwd.to_string();
                write_in_scratch(cwd, "stub.pid", &std::process::id().to_string());
                // Who started it: the hub, never the app (a Unix process's parent).
                #[cfg(unix)]
                write_in_scratch(
                    cwd,
                    "stub.ppid",
                    &std::os::unix::process::parent_id().to_string(),
                );
                servers = m["params"]["mcpServers"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                write_in_scratch(cwd, "mcp.json", &json!(servers).to_string());
                if cwd.contains("no-answer") {
                    continue;
                }
                match signed_in_as() {
                    Some(("none", label)) => {
                        let status = json!({"jsonrpc": "2.0", "method": "_auth/status_update", "params": {"authStatus": {"kind": "none", "label": label}}});
                        let refused = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Authentication required"}});
                        // `stub-auth-late` in the account folder: the refusal first, what it is
                        // signed in as a second later (as a client may see the two in either order).
                        if auth_late() {
                            send(&refused);
                            std::thread::sleep(std::time::Duration::from_secs(1)); // sleep-ok: the late status is the case under test
                            send(&status);
                        } else {
                            send(&status);
                            send(&refused);
                        }
                        continue;
                    }
                    Some((kind, label)) => send(
                        &json!({"jsonrpc": "2.0", "method": "_auth/status_update", "params": {"authStatus": {"kind": kind, "label": label}}}),
                    ),
                    None => {}
                }
                held_at_start(cwd);
                if cwd.contains("no-session") {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "no session here"}}),
                    );
                } else {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "stub-1",
                        "configOptions": config_options(&mode, &model, &effort)}}),
                    )
                }
            }
            // Replays a line of history, writes the session it took up to `loaded` in the
            // session's folder, then answers; in a folder whose name contains "no-load" it fails.
            "session/load" => {
                let p = &m["params"];
                let sid = p["sessionId"].clone();
                let cwd = p["cwd"].as_str().unwrap_or("");
                if cwd.contains("no-load") {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32002, "message": "no such session"}}),
                    );
                    continue;
                }
                held_at_start(cwd);
                send(
                    &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                    "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "replayed"}}}}),
                );
                write_in_scratch(cwd, "loaded", sid.as_str().unwrap_or(""));
                servers = p["mcpServers"].as_array().cloned().unwrap_or_default();
                write_in_scratch(cwd, "mcp.json", &json!(servers).to_string());
                send(
                    &json!({"jsonrpc": "2.0", "id": id, "result": {"configOptions": config_options(&mode, &model, &effort)}}),
                );
            }
            "session/set_config_option" => {
                // An agent that never answers a setting.
                if here.to_string_lossy().contains("deaf-settings") {
                    continue;
                }
                let p = &m["params"];
                let value = p["value"].as_str().unwrap_or("").to_string();
                let modes = ["default", "acceptEdits", "plan", "bypassPermissions"];
                let free = here.to_string_lossy().contains("with-free");
                let models = ["default", "opus", "haiku"];
                let ok = match p["configId"].as_str() {
                    Some("model") if free && value == "zen-free" => {
                        model = value;
                        true
                    }
                    Some("mode") if !stuck && modes.contains(&value.as_str()) => {
                        mode = value;
                        true
                    }
                    Some("model") if models.contains(&value.as_str()) => {
                        model = value;
                        true
                    }
                    Some("effort")
                        if here.to_string_lossy().contains("with-effort")
                            && ["low", "medium", "high"].contains(&value.as_str()) =>
                    {
                        effort = value;
                        true
                    }
                    _ => false,
                };
                if ok {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "result": {"configOptions": config_options(&mode, &model, &effort)}}),
                    );
                } else {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": "not a setting here"}}),
                    );
                }
            }
            "session/prompt" => {
                let sid = m["params"]["sessionId"].clone();
                let text: String = m["params"]["prompt"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p["text"].as_str())
                    .collect();
                let cue = cue(&text);
                for (mark, kind, label) in [
                    ("auth-account", "account", "Claude Max"),
                    ("auth-api-key", "api_key", "Anthropic API key"),
                    ("auth-none", "none", "Not logged in"),
                ] {
                    if cue.contains(mark) {
                        send(
                            &json!({"jsonrpc": "2.0", "method": "_auth/status_update", "params": {"authStatus": {"kind": kind, "label": label}}}),
                        );
                    }
                }
                if cue.contains("auth-required") {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Authentication required"}}),
                    );
                    continue;
                }
                // Out of balance, as a provider says it, until the free model is on.
                if cue.contains("no-balance") && model != "zen-free" {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "402 Insufficient Balance: top up your account"}}),
                    );
                    continue;
                }
                if cue.contains("quota-error") {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Claude AI usage limit reached|1767225600"}}),
                    );
                    continue;
                }
                if cue.contains("rate-rejected") {
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "Internal error",
                            "data": {"errorKind": "rate_limit", "rateLimit": {"status": "rejected",
                                "rateLimitType": "seven_day", "resetsAt": 1830297600}}}}),
                    );
                    continue;
                }
                if cue.contains("exit") {
                    std::process::exit(3);
                }
                let mut answer = String::new();
                let up = |u: Value| {
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid, "update": u}}),
                    )
                };
                if cue.contains("think") {
                    for t in ["Let me look", " at the code."] {
                        up(
                            json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": t}}),
                        );
                    }
                }
                if cue.contains("compact-now") {
                    up(
                        json!({"sessionUpdate": "compaction_update", "compactionId": "cmp-1", "status": "in_progress"}),
                    );
                    up(
                        json!({"sessionUpdate": "compaction_update", "compactionId": "cmp-1", "status": "completed",
                        "summary": [{"type": "text", "text": "The user asked for a plan."},
                            {"type": "text", "text": "Two steps are done."}]}),
                    );
                }
                if cue.contains("compact-fail") {
                    up(
                        json!({"sessionUpdate": "compaction_update", "compactionId": "cmp-2", "status": "in_progress"}),
                    );
                    up(
                        json!({"sessionUpdate": "compaction_update", "compactionId": "cmp-2", "status": "failed",
                        "error": "The context could not be summarized"}),
                    );
                }
                if cue.contains("fail-midway") || cue.contains("die-midway") {
                    up(
                        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Working on it"}}),
                    );
                    let tool = if cue.contains("die-midway") {
                        "toolu_die"
                    } else {
                        "toolu_mid"
                    };
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": tool, "title": "`cargo test`",
                        "kind": "execute", "status": "in_progress", "rawInput": {"command": "cargo test"},
                        "_meta": {"claudeCode": {"toolName": "Bash"}}}),
                    );
                    if cue.contains("die-midway") {
                        std::process::exit(3);
                    }
                    send(
                        &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "API Error: Connection error."}}),
                    );
                    continue;
                }
                if cue.contains("switch") {
                    mode = "plan".into();
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "config_option_update", "configOptions": config_options(&mode, &model, &effort)}}}),
                    );
                    let sub = config_options("acceptEdits", &model, &effort);
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "config_option_update", "configOptions": sub,
                            "_meta": {"claudeCode": {"parentToolUseId": "toolu_1"}}}}}),
                    );
                }
                if cue.contains("titled") {
                    // The title the adapter gives the session.
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "session_info_update", "title": "Fix the login page",
                            "updatedAt": "2026-12-27T10:00:00.000Z"}}}),
                    );
                }
                if cue.contains("say-notice") {
                    // As the adapter: a notice to a client that takes them, else a quoted line
                    // in the agent's answer.
                    let update = if notices {
                        json!({"sessionUpdate": "notice", "severity": "warning",
                            "title": "Model fallback", "description": "Opus is busy, so Sonnet answers."})
                    } else {
                        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text",
                            "text": "\n\n> **Model fallback:** Opus is busy, so Sonnet answers.\n\n"}})
                    };
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid, "update": update}}),
                    );
                }
                if cue.contains("say-mcp") && notices {
                    // As Claude's adapter tells of the session's MCP servers that did not
                    // start: one, one that needs a sign-in, two that failed alike, the first again.
                    for (title, description) in [
                        (
                            "MCP server \"pg\" failed to start",
                            "Its tools are unavailable in this session. spawn /home/u/bin/pg-mcp ENOENT",
                        ),
                        (
                            "MCP server \"linear\" needs authentication",
                            "Its tools are unavailable until the server is authenticated.",
                        ),
                        (
                            "2 MCP servers failed to start",
                            "The tools of \"db\" and \"web\" are unavailable in this session. connect \"127.0.0.1:5432\" refused",
                        ),
                        (
                            "MCP server \"pg\" failed to start",
                            "Its tools are unavailable in this session. Run /mcp for the error.",
                        ),
                    ] {
                        send(
                            &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                            "update": {"sessionUpdate": "notice", "severity": "warning",
                                "title": title, "description": description}}}),
                        );
                    }
                }
                if cue.contains("mode-self") {
                    mode = "default".into();
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "current_mode_update", "currentModeId": mode}}}),
                    );
                }
                if cue.contains("rate-warning") {
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "usage_update", "used": 1000, "size": 200000,
                            "_meta": {"_claude/rateLimit": {"status": "allowed_warning",
                                "rateLimitType": "five_hour", "utilization": 0.8, "resetsAt": 1830297600}}}}}),
                    );
                }
                if cue.contains("rate-windows") {
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "usage_update", "used": 1000, "size": 200000,
                            "_meta": {"_claude/rateLimit": {"status": "allowed",
                                "rateLimitType": "seven_day", "resetsAt": 1830297600,
                                "overageStatus": "rejected", "isUsingOverage": false,
                                "unifiedWindows": {
                                    "seven_day": {"utilization": 0.23, "resetsAt": 1830297600, "status": "allowed"},
                                    "five_hour": {"utilization": 0.5, "resetsAt": 1830297600, "status": "allowed"}}}}}}}),
                    );
                }
                for word in cue.split_whitespace() {
                    let Some(rest) = word.strip_prefix("rate-use:") else {
                        continue;
                    };
                    let mut part = rest.split(':');
                    let kind = part.next().unwrap_or("five_hour");
                    let used: f64 = part.next().and_then(|u| u.parse().ok()).unwrap_or(0.0);
                    let resets: i64 = part
                        .next()
                        .and_then(|r| r.parse().ok())
                        .unwrap_or(1830297600);
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "usage_update", "used": 1000, "size": 200000,
                            "_meta": {"_claude/rateLimit": {"status": "allowed_warning",
                                "rateLimitType": kind, "utilization": used, "resetsAt": resets}}}}}),
                    );
                }
                if cue.contains("rate-passed") {
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "usage_update", "used": 1000, "size": 200000,
                            "_meta": {"_claude/rateLimit": {"status": "rejected",
                                "rateLimitType": "seven_day", "utilization": 1.0, "resetsAt": 1767225600}}}}}),
                    );
                }
                if cue.contains("usage?") {
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "usage_update", "used": 52000, "size": 200000,
                            "_meta": {"_claude/model": "claude-opus-5-5"}}}}),
                    );
                }
                if cue.contains("commands?") {
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "available_commands_update", "availableCommands": [
                            {"name": "review", "description": "Review the changes", "input": null},
                            {"name": "login", "description": "Sign in"},
                            {"name": "compact"},
                            {"name": "Logout", "description": "Sign out"}]}}}),
                    );
                }
                if cue.contains("mcp?") {
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "available_commands_update", "availableCommands": [
                            {"name": "mcp", "description": "Manage MCP servers"},
                            {"name": "compact"}]}}}),
                    );
                }
                if cue.contains("run-subagent") {
                    let leave = cue.contains("leave-running");
                    let child = if leave { "sub-2" } else { "sub-1" };
                    let up = |from: &str, u: Value| {
                        send(
                            &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": from, "update": u}}),
                        )
                    };
                    let me = sid.as_str().unwrap_or_default();
                    up(
                        me,
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_task", "title": "Task",
                        "kind": "think", "status": "in_progress"}),
                    );
                    up(
                        me,
                        json!({"sessionUpdate": "subagent_update", "sessionId": child,
                        "title": "Find the start", "description": "Explore", "state": {"state": "running"}}),
                    );
                    up(
                        me,
                        json!({"sessionUpdate": "session_message", "senderSessionId": me,
                        "recipientSessionId": child, "messageId": "toolu_task",
                        "content": [{"type": "text", "text": "Find where the hub starts"}]}),
                    );
                    up(
                        child,
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_sub_read",
                        "title": "Read main.rs", "kind": "read", "status": "pending",
                        "rawInput": {"file_path": "src/main.rs"},
                        "_meta": {"claudeCode": {"toolName": "Read", "parentToolUseId": "toolu_task"}}}),
                    );
                    up(
                        child,
                        json!({"sessionUpdate": "agent_message_chunk",
                        "content": {"type": "text", "text": "a subagent's own words"}}),
                    );
                    up(
                        child,
                        json!({"sessionUpdate": "usage_update", "used": 1, "size": 2}),
                    );
                    if !leave {
                        up(
                            child,
                            json!({"sessionUpdate": "tool_call_update", "toolCallId": "toolu_sub_read",
                            "status": "completed"}),
                        );
                        up(
                            me,
                            json!({"sessionUpdate": "session_message", "senderSessionId": child,
                            "recipientSessionId": me,
                            "content": [{"type": "text", "text": "It starts in main.rs"}]}),
                        );
                        up(
                            me,
                            json!({"sessionUpdate": "subagent_update", "sessionId": child,
                            "state": {"state": "completed", "stopReason": "end_turn"}}),
                        );
                        up(
                            me,
                            json!({"sessionUpdate": "tool_call_update", "toolCallId": "toolu_task",
                            "status": "completed"}),
                        );
                    }
                }
                // A recorded turn ([`SUBAGENT_TURN`]): its first part ("play-subagent-start") or
                // its second ("play-subagent-end").
                for (part, cue_word) in [
                    ("start", "play-subagent-start"),
                    ("end", "play-subagent-end"),
                ] {
                    if cue.contains(cue_word) {
                        let me = sid.as_str().unwrap_or_default();
                        for params in recorded(SUBAGENT_TURN, part, me, "sub-rec") {
                            send(
                                &json!({"jsonrpc": "2.0", "method": "session/update", "params": params}),
                            );
                        }
                    }
                }
                if cue.contains("make-plan") {
                    let plan = |first: &str| {
                        json!({"sessionUpdate": "plan", "entries": [
                            {"content": "Read the code", "priority": "high", "status": first},
                            {"content": "Change it", "priority": "medium", "status": "pending"},
                            {"content": "Test it", "priority": "low", "status": "pending"}]})
                    };
                    for first in ["in_progress", "completed"] {
                        send(
                            &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid, "update": plan(first)}}),
                        );
                    }
                }
                if cue.contains("run-term") {
                    for (tool, command, out, code) in [
                        ("toolu_t1", "pnpm test", Some("3 passed\n"), Some(0)),
                        ("toolu_t2", "false", Some("boom\n"), Some(1)),
                        ("toolu_t3", "sleep 30", None, None),
                    ] {
                        let (meta, content) = if term_meta {
                            (
                                json!({"claudeCode": {"toolName": "Bash"},
                                    "terminal_info": {"terminal_id": tool}}),
                                json!([{"type": "terminal", "terminalId": tool}]),
                            )
                        } else {
                            (json!({"claudeCode": {"toolName": "Bash"}}), json!([]))
                        };
                        up(json!({"sessionUpdate": "tool_call", "toolCallId": tool,
                            "title": "Terminal", "kind": "execute", "status": "pending",
                            "rawInput": {}, "content": content, "_meta": meta}));
                        up(
                            json!({"sessionUpdate": "tool_call_update", "toolCallId": tool,
                            "title": format!("`{command}`"), "rawInput": {"command": command}}),
                        );
                        let (Some(out), Some(code)) = (out, code) else {
                            continue;
                        };
                        let status = if code == 0 { "completed" } else { "failed" };
                        if term_meta {
                            up(
                                json!({"sessionUpdate": "tool_call_update", "toolCallId": tool,
                                "status": status,
                                "content": [{"type": "terminal", "terminalId": tool}],
                                "_meta": {"terminal_info": {"terminal_id": tool},
                                    "terminal_output_delta": {"terminal_id": tool, "data": out},
                                    "terminal_exit": {"terminal_id": tool, "exit_code": code,
                                        "signal": null}}}),
                            );
                        } else {
                            up(
                                json!({"sessionUpdate": "tool_call_update", "toolCallId": tool,
                                "status": status, "content": [{"type": "content", "content":
                                    {"type": "text", "text": format!("```console\n{out}```")}}]}),
                            );
                        }
                    }
                }
                if cue.contains("run-tools") {
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_ls", "title": "`ls -la`",
                        "kind": "execute", "status": "pending",
                        "rawInput": {"command": "ls -la", "description": "List the files"},
                        "_meta": {"claudeCode": {"toolName": "Bash"}}}),
                    );
                    up(
                        json!({"sessionUpdate": "tool_call_update", "toolCallId": "toolu_ls", "status": "in_progress"}),
                    );
                    up(
                        json!({"sessionUpdate": "tool_call_update", "toolCallId": "toolu_ls", "status": "completed",
                        "content": [{"type": "content", "content": {"type": "text", "text": "```console\nfile-a\nfile-b\n```"}}]}),
                    );
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_edit", "title": "Edit notes.md",
                        "kind": "edit", "status": "completed",
                        "rawInput": {"file_path": "/work/notes.md", "old_string": "old", "new_string": "new"},
                        "locations": [{"path": "/work/notes.md", "line": 2}],
                        "content": [{"type": "diff", "path": "/work/notes.md", "oldText": "old", "newText": "new"}]}),
                    );
                }
                if cue.contains("mcp-sign-in") {
                    // As Claude Code does for an MCP server that needs a sign-in: its stand-in
                    // tool gives the page's address, and the agent says it too.
                    let id = if cue.contains("mcp-sign-in-again") {
                        "toolu_auth_again"
                    } else if cue.contains("mcp-sign-in-later") {
                        "toolu_auth_later"
                    } else {
                        "toolu_auth"
                    };
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "authenticate",
                        "kind": "other", "status": "pending", "rawInput": {},
                        "_meta": {"claudeCode": {"toolName": "mcp__linear__authenticate"}}}),
                    );
                    up(
                        json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed",
                        "content": [{"type": "content", "content": {"type": "text", "text":
                            format!("Ask the user to open this URL in their browser to authorize the linear MCP server:\n\n{SIGN_IN_URL}\n\nOnce they finish, the server's tools become available.")}}]}),
                    );
                    // In pieces, as an answer streams: the address split in its scheme, its
                    // query and its `state`.
                    let said = format!("Please open {SIGN_IN_URL} to sign in to linear. ");
                    let at = |part: &str| said.find(part).unwrap();
                    let cuts = [
                        0,
                        at("tps://"),
                        at("&client_id") + 4,
                        at("st4te") + 3,
                        said.len(),
                    ];
                    for w in cuts.windows(2) {
                        up(
                            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text",
                                "text": &said[w[0]..w[1]]}}),
                        );
                    }
                }
                if cue.contains("use-linear") {
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_linear", "title": "list_issues",
                        "kind": "other", "status": "completed", "rawInput": {},
                        "_meta": {"claudeCode": {"toolName": "mcp__linear__list_issues"}},
                        "content": [{"type": "content", "content": {"type": "text", "text": "[]"}}]}),
                    );
                }
                if cue.contains("long-edit") {
                    let many = |w: &str| (0..700).map(|i| format!("{w} {i}\n")).collect::<String>();
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_long_edit", "title": "Edit long.md",
                        "kind": "edit", "status": "completed",
                        "rawInput": {"file_path": "/work/long.md"},
                        "locations": [{"path": "/work/long.md"}],
                        "content": [{"type": "diff", "path": "/work/long.md", "oldText": many("old"), "newText": many("new")},
                            {"type": "diff", "path": "/work/where.md", "oldText": "here", "newText": "there"}]}),
                    );
                }
                if cue.contains("spawn-child")
                    && let Ok(me) = std::env::current_exe()
                    && let Ok(mut child) = std::process::Command::new(me)
                        .arg("--linger")
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                {
                    write_in_scratch(
                        &here.to_string_lossy(),
                        "child.pid",
                        &child.id().to_string(),
                    );
                    // Reaped once it ends, so it does not stay under the stub as a zombie.
                    std::thread::spawn(move || child.wait());
                }
                if cue.contains("dial-hub")
                    && let Ok(home) = std::fs::read_to_string(here.join("hub-home"))
                    && let Ok(me) = std::env::current_exe()
                {
                    write_in_scratch(
                        &here.to_string_lossy(),
                        "agent.pid",
                        &std::process::id().to_string(),
                    );
                    for (name, how) in [
                        ("tree-direct", "stay"),
                        ("tree-orphan", "orphan"),
                        ("tree-setsid", "setsid-orphan"),
                        ("tree-session", "session"),
                    ] {
                        if let Ok(mut child) = std::process::Command::new(&me)
                            .args(["--dial", home.trim(), name, how])
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .spawn()
                        {
                            std::thread::spawn(move || child.wait());
                        }
                    }
                }
                if cue.contains("dial-ui")
                    && let Ok(home) = std::fs::read_to_string(here.join("hub-home"))
                    && let Ok(me) = std::env::current_exe()
                    && let Ok(mut child) = std::process::Command::new(&me)
                        .args(["--dial", home.trim(), "ui-agent", "stay"])
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                {
                    std::thread::spawn(move || child.wait());
                }
                if cue.contains("leave-server")
                    && let Ok(me) = std::env::current_exe()
                {
                    let mut cmd = std::process::Command::new(me);
                    cmd.arg("--linger")
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null());
                    #[cfg(unix)]
                    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
                    if let Ok(mut child) = cmd.spawn() {
                        write_in_scratch(
                            &here.to_string_lossy(),
                            "server.pid",
                            &child.id().to_string(),
                        );
                        std::thread::spawn(move || child.wait());
                    }
                }
                if cue.contains("burn-cpu") {
                    let cool = here.join("cool");
                    std::thread::spawn(move || {
                        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
                        let mut n = 0u64;
                        while std::time::Instant::now() < until && !cool.exists() {
                            for i in 0..200_000u64 {
                                n = std::hint::black_box(n.wrapping_mul(31).wrapping_add(i));
                            }
                        }
                    });
                }
                if cue.contains("schedule-wakeup") {
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_wake", "title": "ScheduleWakeup",
                        "kind": "other", "status": "completed", "_meta": {"claudeCode": {"toolName": "ScheduleWakeup"}},
                        "rawInput": {"delaySeconds": 600, "reason": "check again"}}),
                    );
                }
                if cue.contains("edit-here") {
                    let path = here.join("src").join("topla.py").display().to_string();
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_here", "title": "Edit topla.py",
                        "kind": "edit", "status": "completed",
                        "rawInput": {"file_path": path, "old_string": "", "new_string": "def topla(a, b):\n    return a + b"},
                        "locations": [{"path": path, "line": 1}],
                        "content": [{"type": "diff", "path": path, "oldText": "", "newText": "def topla(a, b):\n    return a + b"}]}),
                    );
                }
                if cue.contains("tool-error") {
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_fail", "title": "`cargo build`",
                        "kind": "execute", "status": "pending", "rawInput": {"command": "cargo build"},
                        "_meta": {"claudeCode": {"toolName": "Bash"}}}),
                    );
                    up(
                        json!({"sessionUpdate": "tool_call_update", "toolCallId": "toolu_fail", "status": "in_progress"}),
                    );
                    up(
                        json!({"sessionUpdate": "tool_call_update", "toolCallId": "toolu_fail", "status": "failed",
                        "content": [{"type": "content", "content": {"type": "text",
                            "text": "```console\nerror[E0425]: cannot find value `x` in this scope\n```"}}]}),
                    );
                }
                if cue.contains("long-output") {
                    let long = "0123456789".repeat(2500);
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_long", "title": "`cat big.log`",
                        "kind": "execute", "status": "completed", "rawInput": {"command": "cat big.log"},
                        "content": [{"type": "content", "content": {"type": "text", "text": format!("```console\n{long}\n```")}}]}),
                    );
                }
                // "team-repeat <n> <tool> <json args>": the same call n times in the turn.
                if let Some(at) = cue.find("team-repeat ") {
                    let line = cue[at + "team-repeat ".len()..]
                        .lines()
                        .next()
                        .unwrap_or("");
                    let (n, rest) = line.split_once(' ').unwrap_or((line, ""));
                    let (tool, args) = rest.split_once(' ').unwrap_or((rest, "{}"));
                    let args: Value = serde_json::from_str(args.trim()).unwrap_or(json!({}));
                    for _ in 0..n.parse::<usize>().unwrap_or(0) {
                        answer.push_str(&team_call(&servers, "tools/call", tool, args.clone()));
                    }
                } else if let Some(at) = cue.find("team-call ") {
                    let line = cue[at + "team-call ".len()..].lines().next().unwrap_or("");
                    let (tool, args) = line.split_once(' ').unwrap_or((line, "{}"));
                    let args = serde_json::from_str(args.trim()).unwrap_or(json!({}));
                    answer.push_str(&team_call(&servers, "tools/call", tool, args));
                }
                if cue.contains("team-tools") {
                    answer.push_str(&team_call(&servers, "tools/list", "", json!({})));
                }
                if cue.contains("options?") {
                    answer = format!(" [mode={mode} model={model}]");
                }
                if cue.contains("account?") {
                    let folder = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
                    let name = folder
                        .as_deref()
                        .and_then(Path::file_name)
                        .map_or_else(|| "none".into(), |n| n.to_string_lossy().into_owned());
                    answer = format!(" [account={name}]");
                }
                if cue.contains("permission") {
                    next += 1;
                    let mut options = vec![
                        json!({"optionId": "allow", "name": "Allow", "kind": "allow_once"}),
                        json!({"optionId": "reject", "name": "Reject", "kind": "reject_once"}),
                    ];
                    // "permission-forever": an "always allow" option too.
                    if cue.contains("permission-forever") {
                        options.push(
                            json!({"optionId": "always", "name": "Always allow", "kind": "allow_always"}),
                        );
                    }
                    send(
                        &json!({"jsonrpc": "2.0", "id": next, "method": "session/request_permission",
                        "params": {"sessionId": sid, "toolCall": {"title": "touch a file", "kind": "edit",
                            "rawInput": {"description": "make it", "file_path": "/tmp/stub-file"}}, "options": options}}),
                    );
                    // The answer to this request (a session/cancel may come first: ignored).
                    while let Ok(l) = lines.recv() {
                        let Ok(r) = serde_json::from_str::<Value>(&l) else {
                            continue;
                        };
                        if r["id"] == json!(next) && r.get("method").is_none() {
                            let o = &r["result"]["outcome"];
                            answer = match (o["outcome"].as_str(), o["optionId"].as_str()) {
                                (Some("selected"), Some("allow")) => " (allowed)".into(),
                                (Some("selected"), _) => " (rejected)".into(),
                                _ => " (cancelled)".into(),
                            };
                            break;
                        }
                    }
                }
                if cue.contains("hang-turn") {
                    up(
                        json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_hang", "title": "`sleep 1000`",
                        "kind": "execute", "status": "in_progress", "rawInput": {"command": "sleep 1000"},
                        "_meta": {"claudeCode": {"toolName": "Bash"}}}),
                    );
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "hanging"}}}}),
                    );
                    continue;
                }
                if cue.contains("slow") {
                    let compacting = cue.contains("compact-slow");
                    let compaction = |status: &str| {
                        send(
                            &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                            "update": {"sessionUpdate": "compaction_update", "compactionId": "cmp-3", "status": status}}}),
                        );
                    };
                    if compacting {
                        compaction("in_progress");
                    }
                    let stop = slow(&sid, &lines, &mut held, slow_length(cue));
                    if compacting {
                        compaction(if stop == "cancelled" {
                            "cancelled"
                        } else {
                            "completed"
                        });
                    }
                    send(&json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": stop}}));
                    continue;
                }
                let reply = if cue.contains("hit-limit") {
                    "You've hit your limit · resets 7pm (Europe/Istanbul)".to_string()
                } else {
                    format!("echo: {text}{answer}{}", attached(&m["params"]["prompt"]))
                };
                let third = reply.len().div_ceil(3);
                let chars: Vec<char> = reply.chars().collect();
                for part in chars.chunks(third.max(1)) {
                    let s: String = part.iter().collect();
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": s}}}}),
                    );
                }
                let stop = if cue.contains("refuse") {
                    "refusal"
                } else {
                    "end_turn"
                };
                let mut result = json!({"stopReason": stop});
                if cue.contains("spend") {
                    spent += 0.25;
                    send(
                        &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                        "update": {"sessionUpdate": "usage_update", "used": 1000, "size": 200000,
                            "cost": {"amount": spent, "currency": "USD"}}}}),
                    );
                    result["usage"] =
                        json!({"inputTokens": 100, "outputTokens": 20, "totalTokens": 120});
                }
                send(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
            }
            _ => send(
                &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "not here"}}),
            ),
        }
    }
}

/// The part of a prompt that cues the stand-in: all of it, but of a handover's first message
/// whose old chat could not write one (its agent at its limit or gone) only its first
/// paragraph: the old chat's words after it are what ended it ("exit", "hit-limit"), no cue
/// for the new chat's agent. A handover by transcript or summary is read whole.
fn cue(text: &str) -> &str {
    if text.starts_with("You are taking over work from another agent")
        && text.contains("which could not write a handover")
    {
        text.split("\n\n").next().unwrap_or("")
    } else {
        text
    }
}

/// Writes `name` in the session's folder `dir` only when that folder is a scratch one, under the
/// system's temporary folder (where every test makes its folders): a stand-in started in a real
/// folder (the user's, by mistake) leaves nothing there. It still answers.
/// What came beside the text: " [image <type>, <n> bytes]" for an image block, " [link <name>
/// <uri>]" for a resource link (" [link <name> <uri> <type>]" with a `mimeType`).
fn attached(prompt: &Value) -> String {
    prompt
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| match b["type"].as_str() {
            Some("image") => {
                // The bytes base64 holds: 3 for each 4 characters, less its padding.
                let data = b["data"].as_str().unwrap_or("").trim();
                let n = data.len() / 4 * 3 - data.bytes().rev().take_while(|&c| c == b'=').count();
                format!(
                    " [image {}, {n} bytes]",
                    b["mimeType"].as_str().unwrap_or("")
                )
            }
            Some("resource_link") => format!(
                " [link {} {}{}]",
                b["name"].as_str().unwrap_or(""),
                b["uri"].as_str().unwrap_or(""),
                b["mimeType"]
                    .as_str()
                    .map(|m| format!(" {m}"))
                    .unwrap_or_default()
            ),
            _ => String::new(),
        })
        .collect()
}

/// Who Claude Code is signed in as with the account folder (`CLAUDE_CONFIG_DIR`), as Claude's
/// adapter finds it at `session/new`, for a folder Claude Code has been run with (its
/// `.claude.json` is there) and names no `oauthAccount`: an `apiKeyHelper` in its
/// `settings.json` is an API key; else none, and the session is refused (ACP's `authRequired`).
/// No folder, a fresh one or one signed in: nothing is said here and the session opens (most
/// tests; the cues say who it is signed in as).
fn signed_in_as() -> Option<(&'static str, &'static str)> {
    let dir = PathBuf::from(std::env::var_os("CLAUDE_CONFIG_DIR")?);
    let read = |name: &str| -> Option<Value> {
        serde_json::from_slice(&std::fs::read(dir.join(name)).ok()?).ok()
    };
    let claude = read(".claude.json")?;
    if claude.get("oauthAccount").is_some_and(|a| !a.is_null()) {
        return None;
    }
    if read("settings.json").is_some_and(|s| s["apiKeyHelper"].is_string()) {
        return Some(("api_key", "Anthropic API key"));
    }
    Some(("none", "Not logged in"))
}

/// The account folder (`CLAUDE_CONFIG_DIR`) has `stub-auth-late`: [`signed_in_as`]'s "none" comes
/// after the refusal.
fn auth_late() -> bool {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .is_some_and(|d| PathBuf::from(d).join("stub-auth-late").exists())
}

/// While the session's folder holds a file `hold-start` (30 s at most), `session/new` and
/// `session/load` are not answered: the agent is starting for as long as a test needs to see it so.
fn held_at_start(dir: &str) {
    let gate = std::path::Path::new(dir).join("hold-start");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while gate.exists() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20)); // sleep-ok: polls the test's gate file
    }
}

fn write_in_scratch(dir: &str, name: &str, body: &str) {
    let real = |p: &std::path::Path| std::fs::canonicalize(p).ok();
    let mut scratch = vec![std::env::temp_dir()];
    if cfg!(unix) {
        scratch.push("/tmp".into());
    }
    let inside = real(std::path::Path::new(dir)).is_some_and(|d| {
        scratch
            .iter()
            .filter_map(|t| real(t))
            .any(|t| d.starts_with(t))
    });
    if inside {
        let _ = std::fs::write(std::path::Path::new(dir).join(name), body);
    } else {
        eprintln!("stand-in agent: {name} not written: the folder is not a scratch one");
    }
}

/// How long a slow answer runs.
#[derive(Debug, PartialEq, Eq)]
enum Length {
    /// So long, by the clock.
    For(Duration),
    /// Until so many lines are out, however long that takes: a test that waits for a line while
    /// the turn still runs asks this way, as a busy runner writes fewer lines a second (a macOS
    /// runner was seen at 56 to 59 lines in 10 s, drive.rs:254).
    Lines(u32),
}

/// How long a slow answer runs: "slow <n>s" in the prompt, 1 to 30 s; "slow <n> lines", 1 to
/// 600 lines; else 30 s (a test's answer that should end by itself well within a driver call
/// says how short).
fn slow_length(cue: &str) -> Length {
    cue.match_indices("slow ")
        .find_map(|(at, w)| {
            let rest = &cue[at + w.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let n: u32 = digits.parse().ok()?;
            let after = &rest[digits.len()..];
            if after.starts_with(" lines") {
                (1..=600).contains(&n).then_some(Length::Lines(n))
            } else if after.starts_with('s') {
                (1..=30)
                    .contains(&n)
                    .then(|| Length::For(Duration::from_secs(n.into())))
            } else {
                None
            }
        })
        .unwrap_or(Length::For(Duration::from_secs(30)))
}

/// A long answer: a numbered line every 50 ms until `session/cancel` for `sid` (then
/// "cancelled") or it is `long` (then "end_turn"). Other lines are kept for the main loop.
fn slow(
    sid: &Value,
    lines: &mpsc::Receiver<String>,
    held: &mut std::collections::VecDeque<String>,
    long: Length,
) -> &'static str {
    let began = Instant::now();
    let mut n = 0u32;
    while match long {
        Length::For(d) => began.elapsed() < d,
        Length::Lines(last) => n < last,
    } {
        n += 1;
        send(
            &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
            "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": format!("slow line {n}\n")}}}}),
        );
        match lines.recv_timeout(Duration::from_millis(50)) {
            Ok(l) => {
                let m: Value = serde_json::from_str(&l).unwrap_or(Value::Null);
                if m["method"] == "session/cancel" && m["params"]["sessionId"] == *sid {
                    return "cancelled";
                }
                if m["method"] == "_session/steering" && m["params"]["sessionId"] == *sid {
                    let text = m["params"]["prompt"][0]["text"].as_str().unwrap_or("");
                    let taken = !text.contains("decline");
                    let outcome = if taken { "injected" } else { "idle" };
                    send(&json!({"jsonrpc": "2.0", "id": m["id"], "result": {"outcome": outcome}}));
                    if taken {
                        send(
                            &json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": sid,
                            "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": format!("steered: {text}\n")}}}}),
                        );
                    }
                    continue;
                }
                held.push_back(l);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return "cancelled",
        }
    }
    "end_turn"
}

/// Speaks MCP to the session's "faustian" server (started as `session/new` gave it): `method`
/// is "tools/call" (`tool` with `args`) or "tools/list". What the echo then says.
fn team_call(servers: &[Value], method: &str, tool: &str, args: Value) -> String {
    let Some(s) = servers.iter().find(|s| s["name"] == "faustian") else {
        return " [no team]".into();
    };
    let params = if method == "tools/call" {
        json!({"name": tool, "arguments": args})
    } else {
        json!({})
    };
    let r = if s["type"] == "http" {
        match http_call(s, method, params) {
            Some(r) => r,
            None => return " [team server did not answer]".into(),
        }
    } else {
        match stdio_call(s, method, params) {
            Some(r) => r,
            None => return " [team server did not start]".into(),
        }
    };
    if method == "tools/list" {
        let names: Vec<&str> = r["result"]["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["name"].as_str())
            .collect();
        return format!(" [tools {}]", names.join(","));
    }
    // A JSON-RPC error (an unknown tool) is a refusal too, as an agent takes it.
    if let Some(message) = r["error"]["message"].as_str() {
        return format!(" [team {tool} refused: {message}]");
    }
    let text = r["result"]["content"][0]["text"].as_str().unwrap_or("");
    // One line, so the echo stays readable.
    let text =
        serde_json::from_str::<Value>(text).map_or_else(|_| text.to_string(), |v| v.to_string());
    if r["result"]["isError"] == true {
        format!(" [team {tool} refused: {text}]")
    } else {
        format!(" [team {tool}: {text}]")
    }
}

/// MCP over the server's standard input and output: started as given, initialize, then the call.
fn stdio_call(s: &Value, method: &str, params: Value) -> Option<Value> {
    let mut cmd = std::process::Command::new(s["command"].as_str().unwrap_or(""));
    for a in s["args"].as_array().into_iter().flatten() {
        cmd.arg(a.as_str().unwrap_or(""));
    }
    for e in s["env"].as_array().into_iter().flatten() {
        cmd.env(
            e["name"].as_str().unwrap_or(""),
            e["value"].as_str().unwrap_or(""),
        );
    }
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take().expect("piped");
    let mut stdout = std::io::BufReader::new(child.stdout.take().expect("piped"));
    let mut said = move |v: Value| {
        let _ = writeln!(stdin, "{v}");
        let _ = stdin.flush();
    };
    let mut answer = |id: u64| -> Value {
        let mut line = String::new();
        while stdout.read_line(&mut line).unwrap_or(0) > 0 {
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && v["id"] == json!(id)
            {
                return v;
            }
            line.clear();
        }
        Value::Null
    };
    said(
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "stub", "version": "0"}}}),
    );
    answer(1);
    said(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    said(json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": params}));
    let r = answer(2);
    drop(said);
    let _ = child.wait();
    Some(r)
}

/// MCP over HTTP (Streamable HTTP, answered with JSON): each message a POST to the server's
/// url with its headers; initialize, then the call.
fn http_call(s: &Value, method: &str, params: Value) -> Option<Value> {
    use std::io::Read;
    let url = s["url"].as_str()?;
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').map_or((rest, "/"), |(h, p)| (h, p));
    let path = format!("/{}", path.trim_start_matches('/'));
    let headers: Vec<(String, String)> = s["headers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            (
                h["name"].as_str().unwrap_or("").to_string(),
                h["value"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    let post = |m: Value| -> Option<(u16, String)> {
        let body = m.to_string();
        let mut out = format!(
            "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
             Accept: application/json, text/event-stream\r\nContent-Length: {}\r\n\
             Connection: close\r\n",
            body.len()
        );
        for (k, v) in &headers {
            out.push_str(&format!("{k}: {v}\r\n"));
        }
        out.push_str("\r\n");
        out.push_str(&body);
        let mut c = std::net::TcpStream::connect(host).ok()?;
        c.set_read_timeout(Some(std::time::Duration::from_secs(30)))
            .ok()?;
        c.write_all(out.as_bytes()).ok()?;
        let mut got = String::new();
        let _ = c.read_to_string(&mut got);
        let status = got.split(' ').nth(1)?.parse().ok()?;
        let body = got.split_once("\r\n\r\n").map_or("", |(_, b)| b);
        Some((status, body.to_string()))
    };
    let (status, _) = post(
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "stub", "version": "0"}}}),
    )?;
    if status != 200 {
        return None;
    }
    post(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
    let (status, body) =
        post(json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": params}))?;
    if status != 200 {
        return None;
    }
    serde_json::from_str(&body).ok()
}

/// `--dial <home> <name> <how>` ("dial-hub"): `stay` dials the hub at `home` as the CLI does
/// (role `cli`, named `name`) and stays until the hub goes; `orphan` starts one that stays and
/// ends at once, so that one is left to init; `setsid-orphan` the same, with that one in a
/// session of its own (on Unix).
fn dial() {
    let a: Vec<String> = std::env::args().skip(2).collect();
    let (Some(home), Some(name), Some(how)) = (a.first(), a.get(1), a.get(2)) else {
        return;
    };
    let Ok(me) = std::env::current_exe() else {
        return;
    };
    let mut stays = std::process::Command::new(me);
    stays
        .args(["--dial", home, name, "stay"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    match how.as_str() {
        // Not waited for: this process ends now and leaves it.
        "orphan" => drop(stays.spawn()),
        "setsid-orphan" => {
            #[cfg(unix)]
            // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
            unsafe {
                std::os::unix::process::CommandExt::pre_exec(&mut stays, || {
                    setsid();
                    Ok(())
                });
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP, and first CREATE_BREAKAWAY_FROM_JOB.
                const AWAY: u32 = 0x0000_0008 | 0x0000_0200;
                stays.creation_flags(AWAY | 0x0100_0000);
                let broke = stays.spawn();
                let dir = std::env::current_dir().unwrap_or_default();
                let said = if broke.is_ok() { "allowed" } else { "refused" };
                write_in_scratch(&dir.to_string_lossy(), "breakaway", said);
                if broke.is_ok() {
                    return;
                }
                stays.creation_flags(AWAY);
            }
            drop(stays.spawn());
        }
        // A session of its own, its parent (the agent) still there (Unix).
        "session" => {
            #[cfg(unix)]
            // SAFETY: setsid has no memory preconditions; this process leads no group yet.
            unsafe {
                setsid();
            }
            stay(home, name)
        }
        _ => stay(home, name),
    }
}

// The C library's own (this file is also faustian-app's stub, which has no `libc` crate).
#[cfg(unix)]
unsafe extern "C" {
    fn setsid() -> i32;
}

/// Dials the hub at `home` as the CLI does and waits until the hub ends the connection. When
/// its folder (a scratch one) has `calls-<name>.json` (`{"role"?: "ui", "calls": [{op, args}]}`),
/// it dials with that role (`ui` as one that only read the cookie) and makes those calls first,
/// each one's answer in `answers-<name>.json` (`[{op, ok, data} | {op, ok, code, message}]`,
/// written whole once all are made). With `"onFree": true` it dials again once, when the hub
/// says the proven window's place is free (`ui.free`, ehv13x), and writes whether it is the
/// proven window then in `free-<name>.json` (`{"proven": bool}`); `listening-<name>` once it
/// hears `ui.free`.
fn stay(home: &str, name: &str) {
    use faustian_link::{StreamItem, Subscription};
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    let here = std::env::current_dir().unwrap_or_default();
    let asked: Option<serde_json::Value> =
        std::fs::read_to_string(here.join(format!("calls-{name}.json")))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
    rt.block_on(async {
        let mut o = faustian_hub_client::HubOpts::new(faustian_hub_life::Root::new(home), name);
        o.link.role = match asked.as_ref().map(|a| &a["role"]) {
            Some(r) if r == "ui" => faustian_proto::Role::Ui,
            _ => faustian_proto::Role::Cli,
        };
        let on_free = asked.as_ref().is_some_and(|a| a["onFree"] == true);
        o.link.reconnect = on_free.then(|| faustian_link::Backoff {
            first: std::time::Duration::from_millis(100),
            max: std::time::Duration::from_secs(1),
            give_up_after: Some(std::time::Duration::from_secs(30)),
        });
        let Ok(c) = faustian_hub_client::HubClient::connect(o).await else {
            return;
        };
        if let Some(asked) = &asked {
            let mut answers = Vec::new();
            for call in asked["calls"].as_array().into_iter().flatten() {
                let op = call["op"].as_str().unwrap_or_default();
                // One the hub keeps open (a subscription, a wait) is not waited for long.
                let called = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    c.call_raw(op, call["args"].clone()),
                )
                .await;
                let answer = match called {
                    Ok(Ok(data)) => serde_json::json!({"op": op, "ok": true, "data": data}),
                    Ok(Err(faustian_link::LinkError::Hub {
                        message, detail, ..
                    })) => serde_json::json!({"op": op, "ok": false,
                        "code": detail.and_then(|d| d.get("code").cloned()), "message": message}),
                    Ok(Err(e)) => {
                        serde_json::json!({"op": op, "ok": false, "message": e.to_string()})
                    }
                    Err(_) => {
                        serde_json::json!({"op": op, "ok": false, "message": "no answer in 5 s"})
                    }
                };
                answers.push(answer);
            }
            // Whole or not at all: written aside, then put in its place.
            let dir = here.to_string_lossy();
            let body = serde_json::Value::Array(answers).to_string();
            write_in_scratch(&dir, &format!("answers-{name}.part"), &body);
            let _ = std::fs::rename(
                here.join(format!("answers-{name}.part")),
                here.join(format!("answers-{name}.json")),
            );
        }
        let Ok((_, mut events)) = c
            .link()
            .subscribe(Subscription::events(serde_json::Map::new()))
            .await
        else {
            return;
        };
        let dir = here.to_string_lossy().into_owned();
        if on_free {
            write_in_scratch(&dir, &format!("listening-{name}"), "");
        }
        // Dialled again for a `ui.free` (its seq): once for each.
        let mut redialled: Option<u64> = None;
        let mut back = false;
        while let Some(item) = events.next().await {
            match item {
                StreamItem::End(_) => break,
                StreamItem::Event(e) if on_free && e.event == "ui.free" && redialled != e.seq => {
                    redialled = e.seq;
                    back = true;
                    c.link().redial();
                }
                StreamItem::Resumed { .. } | StreamItem::Reset(_) if back => {
                    back = false;
                    let me = c.link().hub().client;
                    let proven = c
                        .call_raw("hub.metrics", serde_json::json!({}))
                        .await
                        .ok()
                        .and_then(|m| {
                            m["clients"]
                                .as_array()?
                                .iter()
                                .find(|r| r["id"] == me.as_str())
                                .map(|r| r["provenUi"] == true)
                        })
                        .unwrap_or(false);
                    write_in_scratch(
                        &dir,
                        &format!("free-{name}.json"),
                        &serde_json::json!({ "proven": proven }).to_string(),
                    );
                }
                _ => {}
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_answer_runs_as_long_as_its_prompt_says_else_30_s() {
        let secs = |n| Length::For(Duration::from_secs(n));
        assert_eq!(slow_length("slow 3s"), secs(3));
        assert_eq!(slow_length("please be slow 12s, thanks"), secs(12));
        assert_eq!(slow_length("slow 200 lines"), Length::Lines(200));
        assert_eq!(slow_length("slow 1 lines report"), Length::Lines(1));
        for long in [
            "slow",
            "slow please",
            "slow 0s",
            "slow 31s",
            "slow 3",
            "slow xs",
            "slow 0 lines",
            "slow 601 lines",
            "slow 20 line",
            "compact-slow",
        ] {
            assert_eq!(slow_length(long), secs(30), "{long}");
        }
    }
}
