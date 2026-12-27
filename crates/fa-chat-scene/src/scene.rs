//! The scene on Linux: GTK on the main thread, the hub client and the pane on a Tokio runtime.

use std::{
    borrow::Cow,
    cell::RefCell,
    collections::VecDeque,
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use fa_chat_live::{PageIn, run};
use fa_island_proto::IslandBridge;
use faustian_hub_client::{AppHub, HubOpts, HubProgram};
use faustian_hub_life::Root;
use gtk::{glib, prelude::*};
use http::{Response, StatusCode, header};
use s1_bridge::{
    envelope::Envelope,
    origin::{self, Platform, SCHEME},
    session::Inbound,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix};

use fa_chat_scene::{
    checks::{self, Seen},
    files::{self, Files},
};

/// In the scene folder's name: tells the stand-in agent apart.
const MARK: &str = "fachatscene";
const ROLE: &str = "FA_CHAT_SCENE_ROLE";
const SENT: &str = "hello scene";
const ANSWER: &str = "echo: hello scene";
const DRAFT: &str = "yarım kalan mesaj ğüşiöç";
/// The whole scene, at most.
const LIMIT: Duration = Duration::from_secs(120);

pub fn main() -> ExitCode {
    if std::env::var(ROLE).as_deref() == Ok("hub") {
        let root = Root::from_env().expect("the client gives the hub its root");
        let opts = faustiand::daemon::Opts {
            idle: Duration::from_secs(60),
        };
        std::process::exit(faustiand::daemon::run(&root, &opts));
    }
    if std::env::var("CLAUDE_CONFIG_DIR").is_ok_and(|d| d.contains(MARK)) {
        agent();
        return ExitCode::SUCCESS;
    }
    match scene() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("fa-chat-scene: {e}");
            ExitCode::from(2)
        }
    }
}

fn say(v: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

/// The stand-in agent (ACP over stdio): "echo: <text>" in five pieces, 150 ms apart, so the
/// page has time to draw each.
fn agent() {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(m) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let (Some(method), Some(id)) = (m["method"].as_str(), m.get("id").cloned()) else {
            continue;
        };
        let result = match method {
            "initialize" => json!({ "protocolVersion": 1, "agentCapabilities": {} }),
            "session/new" => json!({ "sessionId": "scene-1" }),
            "session/prompt" => {
                let sid = m["params"]["sessionId"].clone();
                let text: String = m["params"]["prompt"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| p["text"].as_str())
                    .collect();
                let answer: Vec<char> = format!("echo: {text}").chars().collect();
                for piece in answer.chunks(answer.len().div_ceil(5).max(1)) {
                    std::thread::sleep(Duration::from_millis(150));
                    let s: String = piece.iter().collect();
                    say(
                        &json!({ "jsonrpc": "2.0", "method": "session/update", "params": {
                            "sessionId": sid,
                            "update": { "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": s } }
                        }}),
                    );
                }
                json!({ "stopReason": "end_turn" })
            }
            _ => {
                say(
                    &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "no" } }),
                );
                continue;
            }
        };
        say(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }
}

struct Args {
    media: PathBuf,
    strings: PathBuf,
    out: PathBuf,
}

fn args() -> Result<Args, String> {
    let mut a = std::env::args().skip(1);
    let (mut media, mut strings, mut out) = (None, None, None);
    while let Some(k) = a.next() {
        let v = a
            .next()
            .map(PathBuf::from)
            .ok_or(format!("{k} needs a value"))?;
        match k.as_str() {
            "--media" => media = Some(v),
            "--strings" => strings = Some(v),
            "--out" => out = Some(v),
            _ => return Err(format!("unknown argument {k}")),
        }
    }
    Ok(Args {
        media: media.ok_or("--media is needed")?,
        strings: strings.ok_or("--strings is needed")?,
        out: out.ok_or("--out is needed")?,
    })
}

/// What the island's IPC handler and the pane's forwarder leave for the scene.
#[derive(Default)]
struct Shared {
    /// Scripts to run in the page, in order.
    outbox: VecDeque<String>,
    /// Every `chat.update` body the pane posted.
    updates: Vec<Value>,
    /// The page said chat.rendered (v2's page, after it drew the whole chat).
    rendered: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    WaitChat,
    WaitAnswer { mark: usize },
    Freeze,
    WaitSave { since: Instant },
    WaitBack,
    Done,
}

struct Scene {
    step: Step,
    view: Option<WebView>,
    bridge: Rc<RefCell<IslandBridge>>,
    seen: Arc<Mutex<Option<Seen>>>,
    /// Distinct agent texts the page showed while the answer came.
    drawn: Vec<String>,
    results: Vec<Value>,
    started: Instant,
    probed: Instant,
}

impl Scene {
    fn check(&mut self, name: &str, pass: bool, detail: Value) {
        let line = json!({ "check": name, "pass": pass, "detail": detail });
        println!("{line}");
        self.results.push(line);
    }
}

fn scene() -> Result<bool, String> {
    let a = args()?;
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    let files = Arc::new(Files::load(&a.media, &a.strings)?);
    println!("{}", json!({ "v2_files": files.v2_files() }));
    // A short folder: a Unix socket path has a length limit.
    let dir = PathBuf::from(format!("/tmp/{MARK}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folder = dir.join("work");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut opts = HubOpts::new(Root::from_flag(dir.join("h")), "fa-chat-scene").may_start(true);
    opts.starter.program = Some(
        HubProgram::new(&me)
            .env(ROLE, "hub")
            .env("FAUSTIAN_TEST_ACP", &me),
    );

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let (app, chat) = rt.block_on(async {
        let app = AppHub::open_with(opts).await.map_err(|e| e.to_string())?;
        let chat = app
            .start_chat("claude", &folder, None)
            .await
            .map_err(|e| e.to_string())?
            .chat;
        Ok::<_, String>((app, chat))
    })?;
    println!("{}", json!({ "chat": chat }));

    let shared = Arc::new(Mutex::new(Shared::default()));
    let (page_tx, page_rx) = mpsc::unbounded_channel();
    let (post_tx, mut post_rx) = mpsc::unbounded_channel::<Envelope>();
    rt.spawn(run(app.clone(), chat.clone(), page_rx, post_tx, None));
    let fwd = shared.clone();
    rt.spawn(async move {
        while let Some(env) = post_rx.recv().await {
            let mut s = fwd.lock().unwrap();
            if env.t == "chat.update"
                && let Some(b) = &env.b
            {
                s.updates.push(b.clone());
            }
            s.outbox.push_back(env.to_page_script());
        }
    });

    gtk::gdk::set_allowed_backends("x11");
    gtk::init().map_err(|e| format!("gtk init: {e}"))?;
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(900, 700);
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.add(&container);
    window.show_all();

    let bridge = Rc::new(RefCell::new(new_bridge(&chat, None)?));
    let view = make_view(&container, &bridge, &files, &page_tx, &shared)?;
    let now = Instant::now();
    let st = Rc::new(RefCell::new(Scene {
        step: Step::WaitChat,
        view: Some(view),
        bridge,
        seen: Arc::new(Mutex::new(None)),
        drawn: Vec::new(),
        results: Vec::new(),
        started: now,
        probed: now,
    }));

    let out = a.out.clone();
    let tick_st = st.clone();
    glib::timeout_add_local(Duration::from_millis(30), move || {
        let mut s = tick_st.borrow_mut();
        let scripts: Vec<String> = shared.lock().unwrap().outbox.drain(..).collect();
        if let Some(v) = &s.view {
            for js in scripts {
                let _ = v.evaluate_script(&js);
            }
        }
        if s.started.elapsed() > LIMIT && s.step != Step::Done {
            let step = format!("{:?}", s.step);
            s.check("in time", false, json!({ "stuck at": step }));
            s.step = Step::Done;
        }
        step(&mut s, &shared, &container, &files, &page_tx, &chat, &out);
        if s.step == Step::Done {
            gtk::main_quit();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    gtk::main();

    let s = st.borrow();
    let pass = !s.results.is_empty() && s.results.iter().all(|r| r["pass"] == true);
    let report = json!({ "pass": pass, "checks": s.results });
    let _ = std::fs::write(
        a.out.join("scene.json"),
        serde_json::to_string_pretty(&report).unwrap_or_default(),
    );
    rt.block_on(async {
        let _ = app.hub().call_raw("hub.stop", json!({})).await;
        app.close().await;
    });
    rt.shutdown_timeout(Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(&dir);
    println!("{}", json!({ "scene": if pass { "pass" } else { "fail" } }));
    Ok(pass)
}

fn new_bridge(chat: &str, state: Option<Value>) -> Result<IslandBridge, String> {
    let mut b = IslandBridge::new("chat", Platform::Linux, false).ok_or("no chat bridge")?;
    b.set_bind(Some(chat), None);
    b.set_state(state);
    Ok(b)
}

fn serve(files: &Files, url: &str) -> Response<Cow<'static, [u8]>> {
    let found = origin::request_path_on(url, "chat", Platform::Linux).and_then(|p| files.get(p));
    match found {
        Some((ct, body)) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::CONTENT_TYPE, ct)
            .header(header::CONTENT_SECURITY_POLICY, files::csp())
            .body(Cow::Owned(body.into_owned()))
            .expect("static headers"),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Borrowed(&b"not found"[..]))
            .expect("static headers"),
    }
}

fn make_view(
    container: &gtk::Box,
    bridge: &Rc<RefCell<IslandBridge>>,
    files: &Arc<Files>,
    page_tx: &mpsc::UnboundedSender<PageIn>,
    shared: &Arc<Mutex<Shared>>,
) -> Result<WebView, String> {
    let files = files.clone();
    let bridge = bridge.clone();
    let page_tx = page_tx.clone();
    let shared = shared.clone();
    let view = WebViewBuilder::new()
        .with_url(origin::start_url_on("chat", "/index.html", Platform::Linux))
        .with_custom_protocol(SCHEME.into(), move |_id, request| {
            serve(&files, &request.uri().to_string())
        })
        .with_ipc_handler(move |request| {
            let from = request.uri().to_string();
            let got = bridge
                .borrow_mut()
                .receive(&from, request.body(), Instant::now());
            let mut s = shared.lock().unwrap();
            if let Some(reply) = got.reply {
                s.outbox.push_back(reply.to_page_script());
            }
            match got.inbound {
                Inbound::Ready(_) => {
                    let _ = page_tx.send(PageIn::Ready);
                }
                Inbound::App(env) => {
                    if env.t == "chat.rendered" {
                        s.rendered += 1;
                    }
                    let _ = page_tx.send(PageIn::App(env));
                }
                _ => {}
            }
        })
        .build_gtk(container)
        .map_err(|e| format!("web view: {e}"))?;
    container.show_all();
    Ok(view)
}

fn screenshot(out: &Path, name: &str) -> Value {
    let path = out.join(name);
    let ok = Command::new("import")
        .args(["-window", "root"])
        .arg(&path)
        .status()
        .is_ok_and(|s| s.success());
    json!({ "file": name, "taken": ok })
}

fn probe(s: &mut Scene) -> Option<Seen> {
    if s.probed.elapsed() >= Duration::from_millis(100)
        && let Some(v) = &s.view
    {
        s.probed = Instant::now();
        let seen = s.seen.clone();
        let _ = v.evaluate_script_with_callback(checks::PROBE_JS, move |r| {
            *seen.lock().unwrap() = checks::parse_probe(&r);
        });
    }
    s.seen.lock().unwrap().clone()
}

#[allow(clippy::too_many_arguments)]
fn step(
    s: &mut Scene,
    shared: &Arc<Mutex<Shared>>,
    container: &gtk::Box,
    files: &Arc<Files>,
    page_tx: &mpsc::UnboundedSender<PageIn>,
    chat: &str,
    out: &Path,
) {
    match s.step {
        Step::WaitChat => {
            let (full, rendered) = {
                let sh = shared.lock().unwrap();
                (sh.updates.iter().any(|u| u["full"] == true), sh.rendered)
            };
            if full && rendered > 0 {
                // Read before anything is typed: WebKit lets a script run by
                // evaluate_script (and what it draws on the spot) past the CSP.
                let Some(seen) = probe(s) else { return };
                if seen.dot_style.is_empty() {
                    return;
                }
                let ms = s.started.elapsed().as_millis() as u64;
                s.check(
                    "the page opened and drew the chat",
                    true,
                    json!({ "ms": ms }),
                );
                s.check(
                    "the page's style attributes apply under the island CSP",
                    checks::styled(&seen, checks::CLAUDE_DOT),
                    json!({ "style": seen.dot_style, "background": seen.dot_bg, "want": checks::CLAUDE_DOT }),
                );
                let mark = shared.lock().unwrap().updates.len();
                if let Some(v) = &s.view {
                    let _ = v.evaluate_script(&checks::type_and_send(SENT));
                }
                s.step = Step::WaitAnswer { mark };
            }
        }
        Step::WaitAnswer { mark } => {
            let Some(seen) = probe(s) else { return };
            if let Some(at) = seen.log.find("echo:") {
                let shown = seen.log[at..].lines().next().unwrap_or("").to_string();
                if s.drawn.last() != Some(&shown) {
                    s.drawn.push(shown);
                }
            }
            let (pieces, idle) = {
                let sh = shared.lock().unwrap();
                let mut pieces: Vec<String> = Vec::new();
                for u in &sh.updates[mark..] {
                    for t in checks::agent_texts(u) {
                        if pieces.last() != Some(&t) {
                            pieces.push(t);
                        }
                    }
                }
                let idle = sh.updates[mark..]
                    .iter()
                    .rev()
                    .find_map(|u| u["meta"]["state"].as_str())
                    == Some("idle");
                (pieces, idle)
            };
            if idle && seen.log.contains(ANSWER) {
                let shot = screenshot(out, "answer.png");
                let sent_drawn = seen.log.contains(SENT);
                s.check(
                    "the sent message and the answer are drawn",
                    sent_drawn,
                    json!({ "log": seen.log, "screenshot": shot }),
                );
                let streamed = checks::streamed(&pieces, ANSWER);
                s.check(
                    "the answer came to the page in pieces",
                    streamed.is_ok(),
                    json!({ "pieces": pieces, "error": streamed.err() }),
                );
                let drawn = s.drawn.clone();
                s.check(
                    "the page drew the answer as it grew",
                    drawn.len() >= 2,
                    json!({ "drawn": drawn }),
                );
                if let Some(v) = &s.view {
                    let _ = v.evaluate_script(&checks::type_only(DRAFT));
                }
                s.step = Step::Freeze;
            }
        }
        Step::Freeze => {
            // The draft is in the box: the island manager freezes the island.
            let freezing = Envelope::event("sys.visibility", Some(json!({ "state": "freezing" })));
            shared
                .lock()
                .unwrap()
                .outbox
                .push_back(freezing.to_page_script());
            s.step = Step::WaitSave {
                since: Instant::now(),
            };
        }
        Step::WaitSave { since } => {
            let saved = s.bridge.borrow().state().cloned();
            let has_draft = saved.as_ref().is_some_and(|v| v["draft"] == DRAFT);
            if !has_draft && since.elapsed() < Duration::from_secs(5) {
                return;
            }
            let ms = since.elapsed().as_millis() as u64;
            s.check(
                "the page saved the draft when told it freezes",
                has_draft,
                json!({ "state": saved, "ms": ms }),
            );
            // Destroyed, then made again with what was saved (fa-islands: saved → Destroy;
            // shown again → Create, sys.init.state).
            s.view = None;
            *s.seen.lock().unwrap() = None;
            match new_bridge(chat, saved) {
                Ok(b) => *s.bridge.borrow_mut() = b,
                Err(e) => {
                    s.check("a new island", false, json!({ "error": e }));
                    s.step = Step::Done;
                    return;
                }
            }
            match make_view(container, &s.bridge, files, page_tx, shared) {
                Ok(v) => s.view = Some(v),
                Err(e) => {
                    s.check("a new island", false, json!({ "error": e }));
                    s.step = Step::Done;
                    return;
                }
            }
            s.step = Step::WaitBack;
        }
        Step::WaitBack => {
            let Some(seen) = probe(s) else { return };
            if seen.input == DRAFT && seen.log.contains(ANSWER) {
                let shot = screenshot(out, "back.png");
                s.check(
                    "after the freeze the draft is back in the box and the chat drawn again",
                    true,
                    json!({ "input": seen.input, "screenshot": shot }),
                );
                s.step = Step::Done;
            }
        }
        Step::Done => {}
    }
}
