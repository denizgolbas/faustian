//! `term.*`: a terminal lives in the hub. The app opens one, types in it and sees its output; the
//! app goes away and comes back, and finds it again with a snapshot of its screen, or with the
//! bytes it missed from its ring. Only the hub's proven window (the app that started it,
//! plan/19-pencere-kaniti-tr.md) reaches terminals, and what is typed and printed in one never
//! reaches the hub's log.
//!
//! No real shell: each terminal runs this test binary again as a small probe program
//! (`FT_PROBE=echo`, the `probe` test below) that answers each line it reads with `got:<line>`.

mod guard;
mod window;

use base64::Engine;

use faustian_hub_client::{HubClient, HubOpts, HubProgram};
use faustian_hub_life::Root;
use faustian_hub_life::liveness::pid_alive;
use faustian_hub_wire::encode::Rejoin;
use faustian_link::auth::{self, UiKey};
use faustian_link::transport::{BoxIo, Target};
use faustian_link::{EventStream, LinkError, Resume, StreamItem, Subscription};
use faustian_proto::{
    Auth, Call, ClientInfo, ErrorCode, Event, Hello, Msg, NdjsonDecoder, Role, ndjson,
};
use serde_json::{Map, Value, json};
use std::io::BufRead;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};

/// The probe program. Not a test of its own: without `FT_PROBE` it returns at once.
#[test]
fn probe() {
    match std::env::var("FT_PROBE").as_deref() {
        Ok("echo") => {}
        // Ignores the hang-up a closed terminal sends (Unix), then waits.
        Ok("stubborn") => {
            // SAFETY: setting a signal disposition; no handler code runs.
            #[cfg(unix)]
            unsafe {
                libc::signal(libc::SIGHUP, libc::SIG_IGN)
            };
            println!("ready");
            loop {
                std::thread::park();
            }
        }
        _ => return,
    }
    println!("ready");
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let line = line.trim_end_matches('\r');
        if line == "quit" {
            std::process::exit(0);
        }
        // Runs a child as a shell runs a program, until it ends (on Unix: hands it the
        // foreground, in a group of its own; Windows has no groups, the child is only started).
        if line == "fg" {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child
                .args(["probe", "--exact", "--nocapture", "--test-threads=1", "-q"])
                .env("FT_PROBE", "stubborn");
            #[cfg(unix)]
            std::os::unix::process::CommandExt::process_group(&mut child, 0);
            let mut child = child.spawn().unwrap();
            let pid = child.id();
            // SAFETY: a signal disposition, and the foreground group of this process's own
            // terminal.
            #[cfg(unix)]
            unsafe {
                libc::signal(libc::SIGTTOU, libc::SIG_IGN);
                libc::tcsetpgrp(0, pid as libc::pid_t);
            }
            println!("fg={pid};");
            let _ = child.wait();
            // SAFETY: as above.
            #[cfg(unix)]
            unsafe {
                libc::tcsetpgrp(0, libc::getpgrp())
            };
            println!("back");
            continue;
        }
        // Starts a stubborn child that is not the terminal's to end: it ignores the hang-up
        // (Unix) and has no console to be closed with (Windows); only ending the whole tree, the
        // group or the job, ends it.
        if line == "child" {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child
                .args(["probe", "--exact", "--nocapture", "--test-threads=1", "-q"])
                .env("FT_PROBE", "stubborn")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const DETACHED_PROCESS: u32 = 0x0000_0008;
                child.creation_flags(DETACHED_PROCESS);
            }
            let mut child = child.spawn().unwrap();
            println!("child={};", child.id());
            // Reaped should it end while the probe runs.
            std::thread::spawn(move || child.wait());
            continue;
        }
        // Prints about `n` MB of lines, then `flooded`.
        if let Some(n) = line.strip_prefix("flood ") {
            use std::io::Write;
            let row = format!("{}\n", "x".repeat(99));
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            for _ in 0..n.parse::<usize>().unwrap() * 1024 * 1024 / row.len() {
                out.write_all(row.as_bytes()).unwrap();
            }
            writeln!(out, "flooded").unwrap();
            out.flush().unwrap();
            // Said in a file of its folder too: a test whose only window reads nothing yet
            // knows it is out.
            std::fs::write("flooded", b"").unwrap();
            continue;
        }
        println!("got:{line}");
    }
    std::process::exit(0);
}

fn scratch_dir() -> tempfile::TempDir {
    // A short path: a Unix socket path has a length limit.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .prefix("ft")
        .tempdir_in("/tmp")
        .unwrap();
    #[cfg(not(unix))]
    return tempfile::tempdir().unwrap();
}

/// The test's scratch folder: its hubs end with it, a failed test's too ([`guard::Scratch`]).
fn scratch() -> guard::Scratch {
    guard::Scratch::new(scratch_dir())
}

fn opts(root: &Root, role: Role) -> HubOpts {
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = role;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    o
}

/// The app's connection: the Faustian window, proven by `key` (only it reaches the hub's
/// terminals, plan/19-pencere-kaniti-tr.md §3); a hub it starts gets `key` on its stdin.
fn as_app(o: HubOpts, key: &UiKey) -> HubOpts {
    let mut o = window::window(o, key);
    o.starter.ui_key = Some(key.clone());
    o
}

/// `term.open` of the probe, in `home`.
fn open_args(home: &std::path::Path) -> Value {
    let exe = std::env::current_exe().unwrap();
    json!({
        "cmd": exe.to_string_lossy(),
        "args": ["probe", "--exact", "--nocapture", "--test-threads=1", "-q"],
        "cwd": home.to_string_lossy(),
        "env": {"FT_PROBE": "echo", "HOME": home.to_string_lossy()},
        "cols": 80,
        "rows": 24,
        "title": "probe",
    })
}

fn subscription(term: &str, since: Option<u64>) -> Subscription {
    let mut args = Map::new();
    args.insert("term".into(), json!(term));
    if let Some(s) = since {
        args.insert("since".into(), json!(s));
    }
    Subscription {
        op: "term.subscribe".into(),
        args,
        resume: Resume::Seq,
    }
}

fn unb64(v: &Value) -> String {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(v.as_str().expect("base64 text"))
        .unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The lines of a `term.subscribe` answer's snapshot (none when it replays), as one text.
fn screen(first: &Value) -> String {
    first["snapshot"]["lines"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// Reads `term.output` until the text so far has `want`; the text and the last seq.
async fn output_until(events: &mut EventStream, mut text: String, want: &str) -> (String, u64) {
    let mut seq = 0;
    tokio::time::timeout(Duration::from_secs(20), async {
        while !text.contains(want) {
            match events.next().await.expect("the stream goes on") {
                StreamItem::Event(ev) if ev.event == "term.output" => {
                    let at = ev.data["at"].as_u64().unwrap();
                    let data = unb64(&ev.data["data"]);
                    seq = ev.seq.unwrap();
                    assert_eq!(seq, at + data.len() as u64, "seq is the offset reached");
                    text.push_str(&data);
                }
                other => panic!("{other:?}"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {want:?} in time; so far {text:?}"));
    (text, seq)
}

async fn stop(c: HubClient, root: &Root) {
    let pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    c.call_raw("hub.stop", json!({})).await.unwrap();
    c.close().await;
    drop(c);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub ends within 10 s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_terminal_lives_in_the_hub_and_the_app_finds_it_again() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();

    // The app opens a terminal, types in it, sees the answer.
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    let opened = app.call_raw("term.open", open_args(&home)).await.unwrap();
    let term = opened["term"].as_str().unwrap().to_string();
    let (first, mut events) = app.subscribe(subscription(&term, None)).await.unwrap();
    assert_eq!(first["term"], term.as_str());
    let snap = &first["snapshot"];
    assert_eq!(
        (snap["cols"].as_u64(), snap["rows"].as_u64()),
        (Some(80), Some(24))
    );
    let shown = snap["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_string());
    let text: String = shown.collect::<Vec<_>>().join("\n");
    let (_, _) = output_until(&mut events, text, "ready").await;
    app.call_raw("term.input", json!({"term": term, "data": "hello\r"}))
        .await
        .unwrap();
    let (_, seen_up_to) = output_until(&mut events, String::new(), "got:hello").await;

    // The app goes away; the terminal goes on in the hub.
    let gone = app.welcome().client;
    let watch = HubClient::connect(opts(&root, Role::Cli)).await.unwrap();
    app.close().await;
    drop(events);
    drop(app);

    // One proven window at a time: the place is free once the old one reads no more, and it
    // leaves `hub.metrics` after that (hub-wire `server.rs`). A window that came sooner would be
    // let in unproven, and refused `proven_window_only`.
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            last = watch.call_raw("hub.metrics", json!({})).await.unwrap();
            if !last["clients"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["id"] == gone.as_str())
            {
                return;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the app's connection {gone} is still in {last}"));
    let back = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    // Asked on its own connection, as the app asks it: the hub answers it only once it is let in.
    let metrics = back.call_raw("hub.metrics", json!({})).await.unwrap();
    let mine = back.welcome().client;
    assert!(
        metrics["clients"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == mine.as_str() && r["provenUi"] == true),
        "the app is back, proven: {metrics}"
    );
    watch.close().await;
    let list = back.call_raw("term.list", json!({})).await.unwrap();
    let row = &list["terms"][0];
    assert_eq!(row["term"], term.as_str());
    assert_eq!(row["title"], "probe");
    assert_eq!(row["purpose"], "user");
    assert!(row.get("exit").is_none(), "{row}");
    assert!(row["offset"].as_u64().unwrap() >= seen_up_to);
    serde_json::from_value::<faustian_proto::generated::types::TermInfo>(row.clone()).unwrap();
    // At its prompt, nothing else in its foreground.
    assert_eq!(row["busy"], false, "{row}");

    // A snapshot of its screen, then what comes next.
    let (again, mut events) = back.subscribe(subscription(&term, None)).await.unwrap();
    let lines: Vec<&str> = again["snapshot"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    assert!(lines.contains(&"got:hello"), "{lines:?}");
    assert!(again["snapshot"]["ansi"].is_string());
    back.call_raw("term.input", json!({"term": term, "data": "again\r"}))
        .await
        .unwrap();
    output_until(&mut events, String::new(), "got:again").await;

    // A program it runs in the foreground: busy, with its name, until it ends.
    {
        back.call_raw("term.input", json!({"term": term, "data": "fg\r"}))
            .await
            .unwrap();
        // The whole pid: it ends with ";" (the echo of the input has none).
        let (text, _) = output_until(&mut events, String::new(), ";").await;
        let child: u32 = text
            .split("fg=")
            .nth(1)
            .unwrap()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap();
        let list = back.call_raw("term.list", json!({})).await.unwrap();
        let row = &list["terms"][0];
        assert_eq!(row["busy"], true, "{row}");
        let exe = std::env::current_exe().unwrap();
        let exe = exe.file_name().unwrap().to_string_lossy().to_string();
        let name = row["program"].as_str().expect("its name");
        assert!(
            !name.is_empty() && exe.starts_with(name),
            "{name:?} of {exe:?}"
        );
        serde_json::from_value::<faustian_proto::generated::types::TermInfo>(row.clone()).unwrap();
        guard::end_process(child, true);
        output_until(&mut events, String::new(), "back").await;
        let list = back.call_raw("term.list", json!({})).await.unwrap();
        assert_eq!(list["terms"][0]["busy"], false, "{list}");
        assert!(list["terms"][0].get("program").is_none(), "{list}");
    }

    // Coming back from where it left: the bytes it missed, from the ring.
    let (missed, _ev) = back
        .subscribe(subscription(&term, Some(seen_up_to)))
        .await
        .unwrap();
    assert!(missed.get("snapshot").is_none());
    assert!(unb64(&missed["replay"]).contains("got:again"), "{missed}");

    // Closed: the watchers hear it, and it leaves the list.
    back.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    let exit = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match events.next().await.expect("the stream goes on") {
                StreamItem::Event(ev) if ev.event == "term.exit" => return ev,
                StreamItem::Event(ev) if ev.event == "term.output" => {}
                other => panic!("{other:?}"),
            }
        }
    })
    .await
    .expect("term.exit in time");
    assert_eq!(exit.data["closed"], true, "{exit:?}");
    let list = back.call_raw("term.list", json!({})).await.unwrap();
    assert_eq!(list["terms"], json!([]));
    stop(back, &root).await;
}

/// Only the window that started the hub reaches its terminals (plan/19-pencere-kaniti-tr.md
/// §3): a client, the CLI, an agent's MCP connection and another window are refused every
/// `term.*` (`proven_window_only`), and no agent has a tool for one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_app_reaches_terminals() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    // `Role::Ui` here has no window key: a window that did not start the hub (plan/19 §3).
    for role in [Role::Client, Role::Cli, Role::Mcp, Role::Ui] {
        // The first starts the hub: it gives the app's key to it, and proves nothing itself.
        let mut o = opts(&root, role);
        o.starter.ui_key = Some(key.clone());
        let c = HubClient::connect(o).await.unwrap();
        for (op, args) in [
            ("term.open", open_args(&home)),
            ("term.list", json!({})),
            ("term.subscribe", json!({"term": "t1"})),
            ("term.input", json!({"term": "t1", "data": "x"})),
            ("term.resize", json!({"term": "t1", "cols": 80, "rows": 24})),
            ("term.close", json!({"term": "t1"})),
            ("term.rerun", json!({"term": "t1"})),
            ("term.rename", json!({"term": "t1", "title": "x"})),
        ] {
            match c.call_raw(op, args).await {
                Err(LinkError::Hub { code, detail, .. }) => assert_eq!(
                    (code, detail.map(|d| d["code"].clone())),
                    (Some(ErrorCode::Refused), Some(json!("proven_window_only"))),
                    "{op} as {role:?}"
                ),
                other => panic!("{op} as {role:?}: {other:?}"),
            }
        }
        c.close().await;
    }
    // No agent reaches them either: the op table says so.
    for op in faustian_proto::OPS.iter().filter(|o| o.area == "term") {
        assert!(!op.agents && op.tool.is_none(), "{}", op.name);
        assert_eq!(op.grant, "ui", "{}", op.name);
    }
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    assert_eq!(
        app.call_raw("term.list", json!({})).await.unwrap()["terms"],
        json!([])
    );
    stop(app, &root).await;
}

/// What the container engine's stand-in (`docker.shell`) was given, once it ran: its name, then
/// its arguments.
async fn engine_seen(seen: &std::path::Path) -> Vec<String> {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            if let Ok(text) = std::fs::read_to_string(seen)
                && text.ends_with('\n')
            {
                return text.lines().map(str::to_string).collect();
            }
        }
    })
    .await
    .expect("the engine's stand-in runs in time")
}

/// `docker.shell` (xxn13c, HUB-34): a shell in a container in a terminal of the hub, as v2's
/// `terminalCommand` opens it: `docker exec -it [--user <user>] <container> sh -c '…'`, which
/// runs bash when the container has it, else sh; with podman where there is no docker. Its
/// `term.list` row has purpose `docker`, its container, and the container as its title. Only the
/// app opens one; a container or user that is not a plain name is refused before any program
/// runs (none is read as one of docker's options); with no engine, the refusal says so. The
/// engine is the stand-in (`faustian-signin-stub` as `docker` or `podman`), which writes what it
/// was given and ends.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shell_in_a_container_is_docker_exec_in_a_terminal_of_the_hub() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let programs = dir.path().join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let seen = dir.path().join("engine-seen.txt");
    let key = UiKey::new().unwrap();
    let with_programs = |role: Role| {
        let mut o = opts(&root, role);
        o.starter.program = o
            .starter
            .program
            .take()
            .map(|p| p.env("FAUSTIAN_TEST_PROGRAM_DIRS", &programs));
        o
    };
    let shell = |container: &str| json!({"container": container, "cols": 80, "rows": 24});
    let refusal = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub { code, detail, .. }) => (code, detail.map(|d| d["code"].clone())),
        other => panic!("not refused: {other:?}"),
    };

    // Another connection than the app's: refused.
    let mut first = with_programs(Role::Cli);
    first.starter.ui_key = Some(key.clone());
    let cli = HubClient::connect(first).await.unwrap();
    assert_eq!(
        refusal(cli.call_raw("docker.shell", shell("web")).await),
        (Some(ErrorCode::Refused), Some(json!("proven_window_only")))
    );
    cli.close().await;
    let app = HubClient::connect(as_app(with_programs(Role::Ui), &key))
        .await
        .unwrap();

    // No docker, no podman.
    assert_eq!(
        refusal(app.call_raw("docker.shell", shell("web")).await),
        (Some(ErrorCode::Refused), Some(json!("docker_not_found")))
    );
    let stub = |name: &str| {
        let file = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        };
        std::fs::copy(
            env!("CARGO_BIN_EXE_faustian-signin-stub"),
            programs.join(file),
        )
        .unwrap();
    };
    let inner = [
        "sh",
        "-c",
        "command -v bash >/dev/null && exec bash || exec sh",
    ];

    // Podman alone.
    stub("podman");
    let r = app.call_raw("docker.shell", shell("web-1")).await.unwrap();
    let term = r["term"].as_str().expect("its terminal").to_string();
    let mut want = vec!["podman", "exec", "-it", "web-1"];
    want.extend(inner);
    assert_eq!(engine_seen(&seen).await, want);
    let rows = app.call_raw("term.list", json!({})).await.unwrap()["terms"].clone();
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["term"] == term.as_str())
        .unwrap_or_else(|| panic!("no {term}: {rows}"))
        .clone();
    assert_eq!(
        (&row["purpose"], &row["container"], &row["title"]),
        (&json!("docker"), &json!("web-1"), &json!("web-1")),
        "{row}"
    );
    assert!(
        row["command"].as_str().unwrap().starts_with("podman"),
        "{row}"
    );

    // Docker is taken before podman; a user, with its group.
    std::fs::remove_file(&seen).unwrap();
    stub("docker");
    let mut args = shell("3f2a9c");
    args["user"] = json!("node:node");
    app.call_raw("docker.shell", args).await.unwrap();
    let mut want = vec!["docker", "exec", "-it", "--user", "node:node", "3f2a9c"];
    want.extend(inner);
    assert_eq!(engine_seen(&seen).await, want);

    // Not plain names: refused, and nothing runs.
    std::fs::remove_file(&seen).unwrap();
    for (container, user) in [
        ("--privileged", None),
        ("-e", None),
        ("web 1", None),
        ("web;sh", None),
        ("web", Some("-u")),
        ("web", Some("root sh")),
    ] {
        let mut args = shell(container);
        if let Some(u) = user {
            args["user"] = json!(u);
        }
        let (code, _) = refusal(app.call_raw("docker.shell", args).await);
        assert_eq!(code, Some(ErrorCode::BadArgs), "{container:?} {user:?}");
    }
    assert!(!seen.exists(), "no engine ran");
    stop(app, &root).await;
}

/// `docker.containers` (xxn13c): the containers, read with the engine's own
/// `ps --all --no-trunc --format '{{json .}}'`, docker's or podman's words in one row each as
/// v2's (`{id, name, image, state, status, health?, exitCode?, ports, project?, service?}`):
/// stopped ones too unless `all` is false, one compose project's when asked. It only reads, so a
/// connection other than the app's reads them too. No engine, or one that fails (not running),
/// is refused with what happened. The engine is the stand-in, which says its own containers.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_containers_are_read_with_the_engines_own_ps() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let programs = dir.path().join("programs");
    std::fs::create_dir_all(&programs).unwrap();
    let seen = dir.path().join("engine-seen.txt");
    let mut o = opts(&root, Role::Cli);
    o.starter.program = o
        .starter
        .program
        .take()
        .map(|p| p.env("FAUSTIAN_TEST_PROGRAM_DIRS", &programs));
    let c = HubClient::connect(o).await.unwrap();
    let refusal = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub { code, detail, .. }) => (
            code,
            detail.clone().map(|d| d["code"].clone()),
            detail.map(|d| d["args"].clone()),
        ),
        other => panic!("not refused: {other:?}"),
    };
    let names = |r: &Value| -> Vec<String> {
        r["containers"]
            .as_array()
            .unwrap_or_else(|| panic!("no containers: {r}"))
            .iter()
            .map(|c| c["name"].as_str().unwrap().to_string())
            .collect()
    };

    assert_eq!(
        refusal(c.call_raw("docker.containers", json!({})).await),
        (
            Some(ErrorCode::Refused),
            Some(json!("docker_not_found")),
            Some(json!({}))
        )
    );
    let stub = |name: &str| {
        let file = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        };
        programs.join(file)
    };
    std::fs::copy(env!("CARGO_BIN_EXE_faustian-signin-stub"), stub("docker")).unwrap();

    let r = c.call_raw("docker.containers", json!({})).await.unwrap();
    assert_eq!(
        r["containers"],
        json!([
            {"id": "3f2a9c1b4d5e", "name": "shop-db-1", "image": "postgres:16", "state": "running",
             "status": "Up 2 hours (healthy)", "health": "healthy", "ports": ["5432→5432/tcp"],
             "project": "shop", "service": "db"},
            {"id": "9b8a7c6d5e4f", "name": "old-job", "image": "busybox", "state": "exited",
             "status": "Exited (137) 3 hours ago", "exitCode": 137, "ports": []},
        ]),
        "{r}"
    );
    assert_eq!(
        std::fs::read_to_string(&seen)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "docker",
            "ps",
            "--all",
            "--no-trunc",
            "--format",
            "{{json .}}"
        ]
    );
    let r = c
        .call_raw("docker.containers", json!({"all": false}))
        .await
        .unwrap();
    assert_eq!(names(&r), ["shop-db-1"], "{r}");
    assert!(
        !std::fs::read_to_string(&seen).unwrap().contains("--all"),
        "running ones only"
    );
    let r = c
        .call_raw("docker.containers", json!({"project": "shop"}))
        .await
        .unwrap();
    assert_eq!(names(&r), ["shop-db-1"], "{r}");

    // An engine that is not running.
    std::fs::write(dir.path().join("engine-fails"), "").unwrap();
    let (code, why, args) = refusal(c.call_raw("docker.containers", json!({})).await);
    assert_eq!(
        (code, why),
        (Some(ErrorCode::Refused), Some(json!("docker_failed")))
    );
    assert!(
        args.as_ref()
            .and_then(|a| a["error"].as_str())
            .is_some_and(|e| e.starts_with("Cannot connect to the Docker daemon")),
        "{args:?}"
    );
    std::fs::remove_file(dir.path().join("engine-fails")).unwrap();

    // Podman alone, in its own words.
    std::fs::rename(stub("docker"), stub("podman")).unwrap();
    let r = c.call_raw("docker.containers", json!({})).await.unwrap();
    assert_eq!(
        r["containers"],
        json!([{"id": "5c4d3e2f1a0b", "name": "site-web-1",
            "image": "docker.io/library/nginx:latest", "state": "running",
            "status": "Up 5 minutes", "ports": ["8080→80/tcp"], "project": "site",
            "service": "web"}]),
        "{r}"
    );
    stop(c, &root).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_a_terminal_shows_never_reaches_the_hub_log() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let marker = format!("fpbz85-typed-{}", std::process::id());

    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    let opened = app.call_raw("term.open", open_args(&home)).await.unwrap();
    let term = opened["term"].as_str().unwrap().to_string();
    let (_, mut events) = app.subscribe(subscription(&term, Some(0))).await.unwrap();
    app.call_raw(
        "term.input",
        json!({"term": term, "data": format!("{marker}\r")}),
    )
    .await
    .unwrap();
    output_until(&mut events, String::new(), &format!("got:{marker}")).await;
    app.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    stop(app, &root).await;

    let log = root.log_file();
    let mut all = String::new();
    for f in [
        log.clone(),
        log.with_extension("log.1"),
        log.with_extension("log.2"),
    ] {
        all.push_str(&std::fs::read_to_string(&f).unwrap_or_default());
    }
    assert!(!all.is_empty(), "the hub wrote its log");
    assert!(
        !all.contains(&marker),
        "the hub's log has the terminal's text"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn on_a_framed_connection_the_output_comes_as_binary_frames() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let mut o = opts(&root, Role::Ui);
    o.link.framing = faustian_proto::Framing::Framed;
    let app = HubClient::connect(as_app(o, &key)).await.unwrap();
    let opened = app.call_raw("term.open", open_args(&home)).await.unwrap();
    let term = opened["term"].as_str().unwrap().to_string();
    let (first, mut events) = app.subscribe(subscription(&term, Some(0))).await.unwrap();
    assert!(first.get("replay").is_some());
    app.call_raw("term.input", json!({"term": term, "data": "x\r"}))
        .await
        .unwrap();
    // faustian-link reads binary frames only as result chunks: it counts the terminal's frames
    // as dropped, and no term.output comes as a JSON event.
    let mut look = tokio::time::interval(Duration::from_millis(20));
    tokio::time::timeout(Duration::from_secs(20), async {
        while app.link().stats().dropped == 0 {
            look.tick().await;
        }
    })
    .await
    .expect("binary frames in time");
    assert!(
        tokio::time::timeout(Duration::ZERO, events.next())
            .await
            .is_err(),
        "no JSON term.output on a framed connection"
    );
    app.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    stop(app, &root).await;
}

/// The window closes with a shell open in the drawer: the hub stays (past its idle time, and
/// `hub.stop {ifIdle}` says no), so the shell lives on. Once the terminal ends, the hub stops
/// when idle as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_running_terminal_keeps_the_hub_until_it_ends() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let mut o = HubOpts::new(root.clone(), "faustian-app").may_start(true);
    o.link.role = Role::Ui;
    o.starter.program = Some(
        HubProgram::new(env!("CARGO_BIN_EXE_faustiand"))
            .own_home()
            .arg("--idle-ms")
            .arg("300")
            .env("FAUSTIAN_TEST_ACP", env!("CARGO_BIN_EXE_faustian-acp-stub")),
    );
    let app = HubClient::connect(as_app(o, &key)).await.unwrap();
    let hub_pid = faustian_hub_life::hub_json::read(&root.hub_json())
        .unwrap()
        .expect("hub.json")
        .pid;
    let opened = app.call_raw("term.open", open_args(&home)).await.unwrap();
    let term = opened["term"].as_str().unwrap().to_string();
    let r = app
        .call_raw("hub.stop", json!({"ifIdle": true}))
        .await
        .unwrap();
    assert_eq!(r["stopping"], false, "{r}");
    assert_eq!(r["terminals"], 1, "{r}");
    app.close().await;
    drop(app);

    // sleep-ok: negative check: the hub must outlive its 300 ms idle time with no client
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(
        pid_alive(hub_pid),
        "the hub stopped with a terminal running"
    );

    // The app comes back (without starting a hub) and closes the terminal, then goes.
    let mut o = HubOpts::new(root.clone(), "faustian-app");
    o.link.role = Role::Ui;
    let back = HubClient::connect(as_app(o, &key)).await.unwrap();
    assert_eq!(
        back.call_raw("term.list", json!({})).await.unwrap()["terms"][0]["term"],
        term.as_str()
    );
    back.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    back.close().await;
    drop(back);
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(hub_pid) {
            check.tick().await;
        }
    })
    .await
    .expect("the hub stops when idle once its terminal ended");
}

/// The rows of the next `term.list` event on `events` (events.subscribe): each terminal's id,
/// title and whether its program ended.
async fn next_list(events: &mut EventStream) -> Vec<(String, String, bool)> {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match events.next().await.expect("the stream goes on") {
                StreamItem::Event(ev) if ev.event == "term.list" => {
                    return ev.data["terms"]
                        .as_array()
                        .expect("terms")
                        .iter()
                        .map(|r| {
                            (
                                r["term"].as_str().unwrap().to_string(),
                                r["title"].as_str().unwrap().to_string(),
                                r.get("exit").is_some(),
                            )
                        })
                        .collect();
                }
                _ => {}
            }
        }
    })
    .await
    .expect("term.list in time")
}

/// `term.rename` gives a tab another name, without the spaces around it: `term.list` has it
/// from then on, with what the terminal runs still by the
/// program's file name (`command`), and `term.rerun` keeps it; an empty name gives
/// back the one it was opened with. A line break or another control character is refused, as an
/// unknown terminal is. The proven window (the app's windows share its one connection) hears of
/// each change (`term.list` on events.subscribe: opened, renamed, ended, started again, closed),
/// and only of a change: the same name again, or an empty one on a tab with its starting name,
/// sends none (the event that comes next is the next change's). A window that did not start the
/// hub neither hears of them nor reaches them (`proven_window_only`, plan/19 3d), and a
/// connection that is not the app's, subscribed to every event, hears of none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_renamed_tab_keeps_its_name_and_every_window_hears_of_it() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    // Another window of the app: it neither hears of the terminals nor reaches them (it did not
    // start the hub).
    let window = HubClient::connect(opts(&root, Role::Ui)).await.unwrap();
    let outsider = HubClient::connect(opts(&root, Role::Client)).await.unwrap();
    let mut only = Map::new();
    only.insert("kinds".into(), json!(["term.list"]));
    let (_, mut lists) = app.subscribe(Subscription::events(only)).await.unwrap();
    let (_, mut all) = outsider
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    let (_, mut second) = window
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();

    let term = app.call_raw("term.open", open_args(&home)).await.unwrap()["term"]
        .as_str()
        .unwrap()
        .to_string();
    let row = |title: &str, ended: bool| vec![(term.clone(), title.to_string(), ended)];
    assert_eq!(next_list(&mut lists).await, row("probe", false), "opened");

    let renamed = app
        .call_raw(
            "term.rename",
            json!({"term": term, "title": "  derleme 1  "}),
        )
        .await
        .unwrap();
    assert_eq!(renamed, json!({"term": term, "title": "derleme 1"}));
    assert_eq!(
        next_list(&mut lists).await,
        row("derleme 1", false),
        "renamed"
    );
    // The app's list has it; the other window's reaches none (plan/19-pencere-kaniti-tr.md §3).
    match window.call_raw("term.list", json!({})).await {
        Err(LinkError::Hub {
            detail: Some(d), ..
        }) => assert_eq!(d["code"], "proven_window_only"),
        other => panic!("another window listed the terminals: {other:?}"),
    }
    let list = app.call_raw("term.list", json!({})).await.unwrap();
    assert_eq!(list["terms"][0]["title"], "derleme 1", "{list}");
    // What it runs is still said by the program's file name, not the tab's: no folder.
    let exe = std::env::current_exe().unwrap();
    let file = exe.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(list["terms"][0]["command"], file.as_str(), "{list}");

    let code = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub { code, .. }) => code,
        other => panic!("{other:?}"),
    };
    for bad in ["a\nb", "a\rb", "x\u{1b}[31m", "\u{7}", "a\u{85}b"] {
        let r = app
            .call_raw("term.rename", json!({"term": term, "title": bad}))
            .await;
        assert_eq!(code(r), Some(ErrorCode::BadArgs), "{bad:?}");
    }
    let long = "x".repeat(201);
    let r = app
        .call_raw("term.rename", json!({"term": term, "title": long}))
        .await;
    assert_eq!(code(r), Some(ErrorCode::BadArgs), "201 characters");
    let r = app
        .call_raw("term.rename", json!({"term": "t99", "title": "x"}))
        .await;
    assert_eq!(code(r), Some(ErrorCode::NotFound));
    let list = app.call_raw("term.list", json!({})).await.unwrap();
    assert_eq!(list["terms"][0]["title"], "derleme 1", "refused: as it was");
    // The same name again, spaces or not, is answered and changes nothing: no event.
    for same in ["derleme 1", " derleme 1 "] {
        let r = app
            .call_raw("term.rename", json!({"term": term, "title": same}))
            .await
            .unwrap();
        assert_eq!(r, json!({"term": term, "title": "derleme 1"}), "{same:?}");
    }

    // Its program ends, it runs again: the name stays.
    app.call_raw("term.input", json!({"term": term, "data": "quit\r"}))
        .await
        .unwrap();
    assert_eq!(
        next_list(&mut lists).await,
        row("derleme 1", true),
        "ended, the same name having sent nothing"
    );
    app.call_raw("term.rerun", json!({"term": term}))
        .await
        .unwrap();
    assert_eq!(
        next_list(&mut lists).await,
        row("derleme 1", false),
        "again"
    );

    // Empty: the name it was opened with.
    let back = app
        .call_raw("term.rename", json!({"term": term, "title": " "}))
        .await
        .unwrap();
    assert_eq!(back["title"], "probe");
    assert_eq!(
        next_list(&mut lists).await,
        row("probe", false),
        "named back"
    );
    // Empty or its starting name, on a tab that has it: no event either.
    for same in ["", "probe"] {
        let r = app
            .call_raw("term.rename", json!({"term": term, "title": same}))
            .await
            .unwrap();
        assert_eq!(r["title"], "probe", "{same:?}");
    }
    app.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    assert_eq!(
        next_list(&mut lists).await,
        vec![],
        "closed, the starting name again having sent nothing"
    );

    // The outsider and the other window heard of none of it: every event went to every
    // subscriber at once, the proven window has had its last, so theirs would have come by now.
    for (who, events) in [("the outsider", &mut all), ("another window", &mut second)] {
        let heard = tokio::time::timeout(Duration::from_millis(500), async {
            loop {
                match events.next().await {
                    Some(StreamItem::Event(ev)) if ev.event.starts_with("term.") => return ev,
                    Some(_) => {}
                    None => std::future::pending::<()>().await,
                }
            }
        })
        .await;
        assert!(
            heard.is_err(),
            "{who}, not the proven window, yet told: {heard:?}"
        );
    }
    outsider.close().await;
    window.close().await;
    stop(app, &root).await;
}

/// A terminal opened beside another (`term.open` `beside`: the drawer's split) shares its tab:
/// `term.list` gives both the same group, the first one's id; one opened on its own is its own
/// group. Beside a terminal that is not there is NOT_FOUND, and nothing
/// starts. When the first one closes the second is left alone in the group, a tab of its own
/// again (no other row has its group), and a third beside it joins it. Each runs its own
/// program.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_terminal_opened_beside_another_shares_its_group() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    let open = |beside: Option<&str>| {
        let mut args = open_args(&home);
        if let Some(b) = beside {
            args["beside"] = json!(b);
        }
        args
    };
    let id = |v: Value| v["term"].as_str().unwrap().to_string();
    let first = id(app.call_raw("term.open", open(None)).await.unwrap());
    let second = id(app.call_raw("term.open", open(Some(&first))).await.unwrap());
    let alone = id(app.call_raw("term.open", open(None)).await.unwrap());
    let groups = || async {
        let list = app.call_raw("term.list", json!({})).await.unwrap();
        list["terms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                (
                    t["term"].as_str().unwrap().to_string(),
                    t["group"].as_str().unwrap_or("none").to_string(),
                    t["pid"].as_u64(),
                )
            })
            .collect::<Vec<_>>()
    };
    let now = groups().await;
    let group_of = |now: &[(String, String, Option<u64>)], t: &str| {
        now.iter()
            .find(|(term, ..)| term == t)
            .map(|(_, g, _)| g.clone())
    };
    assert_eq!(group_of(&now, &first).as_deref(), Some(first.as_str()));
    assert_eq!(
        group_of(&now, &second).as_deref(),
        Some(first.as_str()),
        "{now:?}"
    );
    assert_eq!(group_of(&now, &alone).as_deref(), Some(alone.as_str()));
    let pids: Vec<_> = now.iter().map(|(.., p)| *p).collect();
    assert!(
        pids.iter().all(Option::is_some) && pids[0] != pids[1],
        "each its own program: {now:?}"
    );

    // Beside one that is not there: refused, and no terminal more.
    let r = app.call_raw("term.open", open(Some("t99"))).await;
    match r {
        Err(LinkError::Hub { code, .. }) => assert_eq!(code, Some(ErrorCode::NotFound)),
        other => panic!("{other:?}"),
    }
    assert_eq!(groups().await.len(), 3, "nothing started");

    // The first closes: the second is alone in its group, a tab of its own.
    app.call_raw("term.close", json!({"term": first}))
        .await
        .unwrap();
    let now = groups().await;
    let g = group_of(&now, &second).unwrap();
    assert_eq!(
        now.iter().filter(|(_, other, _)| *other == g).count(),
        1,
        "the second alone: {now:?}"
    );
    // A third beside it joins it.
    let third = id(app
        .call_raw("term.open", open(Some(&second)))
        .await
        .unwrap());
    let now = groups().await;
    assert_eq!(group_of(&now, &first), None, "closed");
    assert_eq!(group_of(&now, &second).as_deref(), Some(first.as_str()));
    assert_eq!(
        group_of(&now, &third).as_deref(),
        Some(first.as_str()),
        "{now:?}"
    );
    stop(app, &root).await;
}

/// A terminal whose program ended starts it again (`term.rerun`): the same program in the
/// same place, under the same id, with no exit; one whose program runs is refused, an unknown one
/// is not found. Started again, it keeps the hub as any running terminal does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_terminal_whose_program_ended_runs_it_again_in_its_place() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    let opened = app.call_raw("term.open", open_args(&home)).await.unwrap();
    let term = opened["term"].as_str().unwrap().to_string();
    let other = app.call_raw("term.open", open_args(&home)).await.unwrap()["term"]
        .as_str()
        .unwrap()
        .to_string();
    let (first, mut events) = app.subscribe(subscription(&term, None)).await.unwrap();
    output_until(&mut events, screen(&first), "ready").await;
    let refused = |r: Result<Value, LinkError>| match r {
        Err(LinkError::Hub { code, .. }) => code,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refused(app.call_raw("term.rerun", json!({"term": term})).await),
        Some(ErrorCode::Refused),
        "its program runs"
    );
    assert_eq!(
        refused(app.call_raw("term.rerun", json!({"term": "t99"})).await),
        Some(ErrorCode::NotFound)
    );

    // Its program ends: the stream says so, the list too.
    app.call_raw("term.input", json!({"term": term, "data": "quit\r"}))
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match events.next().await.expect("the stream goes on") {
                StreamItem::Event(ev) if ev.event == "term.exit" => return ev,
                StreamItem::Event(ev) if ev.event == "term.output" => {}
                other => panic!("{other:?}"),
            }
        }
    })
    .await
    .expect("term.exit in time");
    let list = app.call_raw("term.list", json!({})).await.unwrap();
    assert_eq!(list["terms"][0]["exit"]["code"], 0, "{list}");

    // Again: the same id, first in the list still, no exit, at the size asked; a new program.
    let again = app
        .call_raw("term.rerun", json!({"term": term, "cols": 100, "rows": 30}))
        .await
        .unwrap();
    assert_eq!(again["term"], term.as_str(), "{again}");
    assert!(again.get("again").is_none(), "{again}");
    let list = app.call_raw("term.list", json!({})).await.unwrap();
    let ids: Vec<&str> = list["terms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["term"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [term.as_str(), other.as_str()]);
    let row = &list["terms"][0];
    assert!(row.get("exit").is_none(), "{row}");
    assert_eq!(
        (row["cols"].as_u64(), row["rows"].as_u64()),
        (Some(100), Some(30))
    );
    assert_eq!(row["title"], "probe");
    // What it was opened with is not said: no environment, no folder, no command.
    let said = list.to_string();
    assert!(
        !said.contains("FT_PROBE") && !said.contains("\"cwd\""),
        "{said}"
    );
    let (first, mut events) = app.subscribe(subscription(&term, None)).await.unwrap();
    output_until(&mut events, screen(&first), "ready").await;
    app.call_raw("term.input", json!({"term": term, "data": "hello\r"}))
        .await
        .unwrap();
    output_until(&mut events, String::new(), "got:hello").await;

    // Running again, it keeps the hub.
    app.call_raw("term.close", json!({"term": other}))
        .await
        .unwrap();
    let r = app
        .call_raw("hub.stop", json!({"ifIdle": true}))
        .await
        .unwrap();
    assert_eq!(
        (r["stopping"].as_bool(), r["terminals"].as_u64()),
        (Some(false), Some(1)),
        "{r}"
    );
    stop(app, &root).await;
}

/// The hub stops with terminals open: their programs end with it, even one that ignores the
/// hang-up (Unix; on Windows the plain probe, ended by the terminal's job object).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_terminal_outlives_the_hub() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    let mut args = open_args(&home);
    if cfg!(unix) {
        args["env"]["FT_PROBE"] = json!("stubborn");
    }
    let opened = app.call_raw("term.open", args).await.unwrap();
    let term = opened["term"].as_str().unwrap().to_string();
    let pid = opened["pid"].as_u64().expect("a pid") as u32;
    let (first, mut events) = app.subscribe(subscription(&term, Some(0))).await.unwrap();
    output_until(&mut events, unb64(&first["replay"]), "ready").await;
    assert!(pid_alive(pid));
    drop(events);
    stop(app, &root).await;
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(10), async {
        while pid_alive(pid) {
            check.tick().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the terminal's program {pid} outlived the hub"));
}

/// The app's connection by hand, on the protocol's codecs: it reads only when the test says, as
/// an app too busy to read its socket would. (faustian-link's client ends a stream it cannot
/// keep up with, so it cannot be the slow viewer.)
struct Raw {
    r: ReadHalf<BoxIo>,
    w: WriteHalf<BoxIo>,
    nd: NdjsonDecoder,
    rejoin: Rejoin,
    buf: Vec<u8>,
}

impl Raw {
    /// Connected to the hub at `root` as the app (`ui`), signed with the root's cookie and, with
    /// `key`, proven by the window's key (the hub's proven window, when it has none yet).
    async fn open(root: &Root, key: Option<&UiKey>) -> Raw {
        let io = Target::from(root.address()).dial().await.unwrap().io;
        let (r, w) = tokio::io::split(io);
        let mut raw = Raw {
            r,
            w,
            nd: NdjsonDecoder::new(),
            rejoin: Rejoin::default(),
            buf: vec![0; 64 * 1024],
        };
        let name = "faustian-app";
        raw.send(&Msg::Hello(Hello {
            role: Role::Ui,
            protocol: Some(faustian_proto::PROTOCOL.into()),
            client: Some(ClientInfo {
                name: name.into(),
                version: Some("0".into()),
                build: None,
            }),
            features: None,
            token: None,
            chat: None,
            resume: None,
        }))
        .await;
        let Some(Msg::Welcome(w)) = raw.next().await else {
            panic!("no welcome")
        };
        let nonce = w.nonce.expect("a local hub asks for its cookie");
        let cookie = auth::read_cookie(&auth::cookie_path(root.path())).unwrap();
        let mac = auth::mac(&cookie, &nonce, name);
        let ui = key.map(|k| auth::ui_mac(k, &nonce, name));
        raw.send(&Msg::Auth(Auth { mac, ui })).await;
        raw
    }

    async fn send(&mut self, msg: &Msg) {
        let mut out = Vec::new();
        ndjson::encode(msg, &mut out).unwrap();
        self.w.write_all(&out).await.unwrap();
        self.w.flush().await.unwrap();
    }

    /// A call sent, its answer not waited for (read later among the events, which skip it).
    async fn ask(&mut self, id: u64, op: &str, args: Value) {
        let Value::Object(args) = args else {
            panic!("{args}")
        };
        self.send(&Msg::Call(Call {
            id,
            op: op.into(),
            args: Some(args),
        }))
        .await;
    }

    /// The answer to a call.
    async fn call(&mut self, id: u64, op: &str, args: Value) -> Value {
        self.ask(id, op, args).await;
        loop {
            match self.next().await.expect("the hub answers") {
                Msg::Result(r) if r.id == id => {
                    assert!(r.ok, "{op}: {:?}", r.error);
                    return r.data.unwrap_or_default();
                }
                _ => {}
            }
        }
    }

    /// The next event of stream `sub`.
    async fn event(&mut self, sub: &str) -> Event {
        loop {
            match self.next().await.expect("the stream goes on") {
                Msg::Event(ev) if ev.sub.as_deref() == Some(sub) => return ev,
                _ => {}
            }
        }
    }

    /// The next message, chunks joined; `None` at the end of the connection.
    async fn next(&mut self) -> Option<Msg> {
        loop {
            while let Some(m) = self.nd.next_msg() {
                match m.unwrap() {
                    Msg::Chunk(c) => {
                        if let Some(m) = self.rejoin.add_msg(&c).unwrap() {
                            return Some(m);
                        }
                    }
                    m => return Some(m),
                }
            }
            match self.r.read(&mut self.buf).await {
                Ok(0) | Err(_) => return None,
                Ok(n) => self.nd.push(&self.buf[..n]),
            }
        }
    }
}

/// HUB-33, end to end: an app that stops reading its connection while its terminal prints far
/// more than it can take is not queued the flood. Once it reads again it gets what was sent
/// before, then `term.gap` from where that ended with a snapshot of the screen, then the output
/// after the snapshot, with no byte missing in between. The app here is the hub's proven window
/// on one connection by hand: it opens, types and is the slow viewer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_slow_viewer_gets_a_gap_with_a_snapshot() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    // The slow viewer is the app's window: the hub's only proven connection (plan/19 §3), so it
    // opens the terminal and types in it too. The CLI starts the hub with the window's key.
    let mut o = opts(&root, Role::Cli);
    o.starter.ui_key = Some(key.clone());
    let cli = HubClient::connect(o).await.unwrap();
    let mut slow = Raw::open(&root, Some(&key)).await;
    let opened = slow.call(1, "term.open", open_args(&home)).await;
    let term = opened["term"].as_str().unwrap().to_string();
    let first = slow.call(2, "term.subscribe", json!({"term": term})).await;
    let sub = first["sub"].as_str().unwrap().to_string();
    let mut reached = first["seq"].as_u64().unwrap();
    // The probe reads what is typed once it says it is ready.
    let mut said = screen(&first);
    tokio::time::timeout(Duration::from_secs(20), async {
        while !said.contains("ready") {
            let ev = slow.event(&sub).await;
            assert_eq!(ev.event, "term.output", "{:?}", ev.data);
            assert_eq!(ev.data["at"].as_u64(), Some(reached), "no byte missing");
            let data = unb64(&ev.data["data"]);
            reached += data.len() as u64;
            said.push_str(&data);
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the probe is not ready; it said {said:?}"));

    // 16 MB while the slow viewer reads nothing; the probe says when it is all out.
    slow.ask(3, "term.input", json!({"term": term, "data": "flood 16\r"}))
        .await;
    let mut look = tokio::time::interval(Duration::from_millis(100));
    tokio::time::timeout(Duration::from_secs(60), async {
        while !home.join("flooded").exists() {
            look.tick().await;
        }
    })
    .await
    .expect("the flood is out in time");

    // It reads again: what came before, then the gap.
    let (from, at, snapshot) = tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            let ev = slow.event(&sub).await;
            match ev.event.as_str() {
                "term.output" => {
                    let at = ev.data["at"].as_u64().unwrap();
                    assert_eq!(at, reached, "no byte missing before the gap");
                    let len = base64::engine::general_purpose::STANDARD
                        .decode(ev.data["data"].as_str().unwrap())
                        .unwrap()
                        .len() as u64;
                    reached = at + len;
                }
                "term.gap" => {
                    return (
                        ev.data["from"].as_u64().unwrap(),
                        ev.seq.unwrap(),
                        ev.data["snapshot"].clone(),
                    );
                }
                other => panic!("{other}: {:?}", ev.data),
            }
        }
    })
    .await
    .expect("a term.gap in time");
    assert_eq!(from, reached, "the gap starts where the output sent ended");
    assert!(at > from, "something was skipped: {from}..{at}");
    assert_eq!(snapshot["at"].as_u64(), Some(at), "{snapshot}");
    let lines = screen(&json!({ "snapshot": snapshot }));
    assert!(lines.contains("flooded"), "the screen at the gap: {lines}");
    assert!(
        reached < 16 * 1024 * 1024,
        "the flood was queued for it: {reached} bytes"
    );

    // Then the output after the snapshot, from where it ends.
    slow.ask(4, "term.input", json!({"term": term, "data": "after\r"}))
        .await;
    let mut text = String::new();
    let mut next = at;
    tokio::time::timeout(Duration::from_secs(20), async {
        while !text.contains("got:after") {
            let ev = slow.event(&sub).await;
            assert_eq!(ev.event, "term.output", "{:?}", ev.data);
            assert_eq!(ev.data["at"].as_u64(), Some(next), "from the snapshot on");
            let data = unb64(&ev.data["data"]);
            next += data.len() as u64;
            text.push_str(&data);
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no got:after in time; so far {text:?}"));
    slow.call(5, "term.close", json!({"term": term})).await;
    drop(slow);
    stop(cli, &root).await;
}

/// HUB-33: closing a terminal ends its program and everything it started, on every system: a
/// child that ignores the hang-up and the console's close (it has none) ends with the
/// program's process group (Unix) or job object (Windows).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_a_terminal_ends_every_process_it_started() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    let opened = app.call_raw("term.open", open_args(&home)).await.unwrap();
    let term = opened["term"].as_str().unwrap().to_string();
    let pid = opened["pid"].as_u64().expect("a pid") as u32;
    let (first, mut events) = app.subscribe(subscription(&term, None)).await.unwrap();
    output_until(&mut events, screen(&first), "ready").await;
    app.call_raw("term.input", json!({"term": term, "data": "child\r"}))
        .await
        .unwrap();
    // The whole pid: it ends with ";" (the echo of the input has none).
    let (text, _) = output_until(&mut events, String::new(), ";").await;
    let child: u32 = text
        .split("child=")
        .nth(1)
        .unwrap()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap();
    assert!(pid_alive(child) && pid_alive(pid));

    app.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let ended = tokio::time::timeout(Duration::from_secs(15), async {
        while pid_alive(pid) || pid_alive(child) {
            check.tick().await;
        }
    })
    .await;
    if ended.is_err() {
        // Not left running when the test fails.
        #[cfg(unix)]
        // SAFETY: ends the child the probe started.
        unsafe {
            libc::kill(child as i32, libc::SIGKILL)
        };
        panic!(
            "left running after the close: program {pid} {}, child {child} {}",
            pid_alive(pid),
            pid_alive(child)
        );
    }
    stop(app, &root).await;
}

/// A test that fails with a terminal open leaves nothing running: its hub and the terminal's
/// program (one that ignores the hang-up, on Unix) end with the guard on its root.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failing_test_leaves_no_hub_and_no_terminal_running() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let failed = tokio::spawn(async move {
        let _hub = guard::HubGuard(root.clone());
        let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
            .await
            .unwrap();
        let mut args = open_args(&home);
        if cfg!(unix) {
            args["env"]["FT_PROBE"] = json!("stubborn");
        }
        let opened = app.call_raw("term.open", args).await.unwrap();
        let term = opened["term"].as_str().unwrap().to_string();
        let (first, mut events) = app.subscribe(subscription(&term, Some(0))).await.unwrap();
        output_until(&mut events, unb64(&first["replay"]), "ready").await;
        let hub = faustian_hub_life::hub_json::read(&root.hub_json())
            .unwrap()
            .expect("hub.json")
            .pid;
        tx.send((hub, opened["pid"].as_u64().unwrap() as u32))
            .unwrap();
        panic!("this test fails here on purpose, with its terminal open");
    })
    .await;
    assert!(failed.unwrap_err().is_panic());
    let (hub, program) = rx.recv().unwrap();
    let mut check = tokio::time::interval(Duration::from_millis(50));
    tokio::time::timeout(Duration::from_secs(20), async {
        while pid_alive(hub) || pid_alive(program) {
            check.tick().await;
        }
    })
    .await
    .unwrap_or_else(|_| {
        panic!(
            "left running: hub {hub} {}, program {program} {}",
            pid_alive(hub),
            pid_alive(program)
        )
    });
}

/// The agent terminal of `chat` in `term.list`, once `ok` holds for it.
async fn agent_row(app: &HubClient, chat: &str, ok: impl Fn(&Value) -> bool) -> Value {
    let mut check = tokio::time::interval(Duration::from_millis(50));
    let mut last = Value::Null;
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            check.tick().await;
            last = app.call_raw("term.list", json!({})).await.unwrap();
            let row = last["terms"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["purpose"] == "agent" && r["chat"] == chat)
                .cloned();
            if let Some(row) = row.filter(|r| ok(r)) {
                return row;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no such agent terminal of {chat}; the list: {last}"))
}

/// m8yolw: an agent runs its commands itself (ACP `terminal: false`); its adapter says what they
/// printed in its tool calls' `_meta` (as Claude's does to a client that asks for
/// `terminal_output_delta`). The proven window sees them in the chat's agent terminal, under a
/// `$` line each, a failed one's exit said; it is read-only; the chat's tool cards have the
/// output too; the terminal ends with the agent and stays in the list.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agents_commands_show_read_only_in_its_chats_terminal() {
    let dir = scratch();
    let root = Root::from_flag(dir.path().join("h"));
    let key = UiKey::new().unwrap();
    let _hub = guard::HubGuard(root.clone());
    let folder = dir.path().join("work");
    std::fs::create_dir_all(&folder).unwrap();
    let app = HubClient::connect(as_app(opts(&root, Role::Ui), &key))
        .await
        .unwrap();
    let r = app
        .call_raw(
            "agent.start",
            json!({"account": "claude", "folder": folder.to_string_lossy(), "prompt": "run-term"}),
        )
        .await
        .unwrap();
    let chat = r["chat"].as_str().unwrap().to_string();

    // "sleep 30" began last and has not ended: the tab says it, and that it is busy with it.
    // Busy from its first tool call on; the third one running means the first two are shown.
    let row = agent_row(&app, &chat, |r| {
        r["busy"] == true && r["program"] == "sleep"
    })
    .await;
    assert_eq!(
        (
            &row["program"],
            &row["command"],
            row.get("pid"),
            row.get("exit")
        ),
        (&json!("sleep"), &json!("sleep"), None, None),
        "{row}"
    );
    let title = row["title"].as_str().unwrap();
    assert!(title.ends_with(" · sleep 30"), "{title}");
    let term = row["term"].as_str().unwrap().to_string();

    let (first, _events) = app.subscribe(subscription(&term, None)).await.unwrap();
    let shown = screen(&first);
    for line in ["$ pnpm test", "3 passed", "$ false", "boom", "[exit 1]"] {
        assert!(
            shown.lines().any(|l| l.trim_end() == line),
            "{line:?} on its screen:\n{shown}"
        );
    }
    assert!(
        !shown.contains("[exit 0]"),
        "a command that ended well: no line\n{shown}"
    );

    // Read-only: no input, no rerun; none is opened by hand.
    for (op, args) in [
        ("term.input", json!({"term": term, "data": "rm -rf ~\r"})),
        ("term.rerun", json!({"term": term})),
    ] {
        match app.call_raw(op, args).await {
            Err(LinkError::Hub { code, detail, .. }) => assert_eq!(
                (code, detail.map(|d| d["code"].clone())),
                (
                    Some(ErrorCode::Refused),
                    Some(json!("agent_term_read_only"))
                ),
                "{op}"
            ),
            other => panic!("{op}: {other:?}"),
        }
    }
    let mut by_hand = open_args(&folder);
    by_hand["purpose"] = json!("agent");
    match app.call_raw("term.open", by_hand).await {
        Err(LinkError::Hub { code, .. }) => assert_eq!(code, Some(ErrorCode::BadArgs)),
        other => panic!("term.open purpose agent: {other:?}"),
    }

    // The chat's cards have what the commands printed, though it came in `_meta`.
    let page = app
        .call_raw("chat.page", json!({"chat": chat, "form": "full"}))
        .await
        .unwrap();
    let outputs: Vec<(&str, &str)> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["kind"] == "tool")
        .map(|i| (i["input"].as_str().unwrap(), i["output"].as_str().unwrap()))
        .collect();
    assert_eq!(
        outputs,
        [
            ("pnpm test", "3 passed\n"),
            ("false", "boom\n"),
            ("sleep 30", "")
        ]
    );

    // A size is its screen's only: what the snapshot wraps at; it takes no input still.
    app.call_raw("term.resize", json!({"term": term, "cols": 5, "rows": 30}))
        .await
        .unwrap();
    let (first, _events) = app.subscribe(subscription(&term, None)).await.unwrap();
    let shown = screen(&first);
    assert!(
        shown.lines().any(|l| l == "$ fal") && shown.lines().all(|l| l.chars().count() <= 5),
        "wrapped at 5:\n{shown}"
    );
    match app
        .call_raw("term.input", json!({"term": term, "data": "x"}))
        .await
    {
        Err(LinkError::Hub { detail, .. }) => {
            assert_eq!(detail.unwrap()["code"], "agent_term_read_only")
        }
        other => panic!("term.input after a resize: {other:?}"),
    }
    let row = agent_row(&app, &chat, |_| true).await;
    assert_eq!((row.get("pid"), &row["cols"]), (None, &json!(5)), "{row}");

    // Closed, it goes; the chat's next command shows in a new one, empty before it.
    app.call_raw("term.close", json!({"term": term}))
        .await
        .unwrap();
    let list = app.call_raw("term.list", json!({})).await.unwrap();
    assert_eq!(list["terms"], json!([]), "{list}");
    match app.subscribe(subscription(&term, None)).await {
        Err(LinkError::Hub { code, .. }) => assert_eq!(code, Some(ErrorCode::NotFound)),
        Err(other) => panic!("the closed one: {other:?}"),
        Ok((first, _)) => panic!("the closed one is still there: {first}"),
    }
    app.call_raw("chat.send", json!({"chat": chat, "text": "run-term"}))
        .await
        .unwrap();
    let again = agent_row(&app, &chat, |r| {
        r["busy"] == true && r["program"] == "sleep"
    })
    .await;
    let term_again = again["term"].as_str().unwrap().to_string();
    assert_ne!(term_again, term, "a new one");
    let (first, _events) = app
        .subscribe(subscription(&term_again, None))
        .await
        .unwrap();
    let shown = screen(&first);
    assert_eq!(
        shown
            .lines()
            .filter(|l| l.trim_end() == "$ pnpm test")
            .count(),
        1,
        "only what came after:\n{shown}"
    );

    // Its agent ends: the terminal ends too, and stays in the list with its exit.
    app.call_raw("chat.close", json!({"chat": chat, "stop": true}))
        .await
        .unwrap();
    let row = agent_row(&app, &chat, |r| r.get("exit").is_some()).await;
    assert_eq!(row.get("busy"), None, "{row}");
    stop(app, &root).await;
}
