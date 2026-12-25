//! The Faustian window: the native top bar and, under it, the shell island (v2's shell, its
//! agents area: the chat list and the new agent dialog, drawn from the hub's data by
//! `faustian_app::shell_state`) with the chat island laid over the agents area's middle column
//! (v2's chat page; `fa_chat_live::run` on the hub thread drives its `fa_chat_pane::ChatPane`).
//! A timer takes what the islands and the hub thread said (AppKit and the hub deliver between
//! frames).

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use fa_chat_live::PageIn;
use fa_island_proto::IslandBridge;
use fa_islands::limits::FREEZE_GRACE;
use faustian_app::hub::{self, FromHub, HubThread, ToHub};
use faustian_app::seen::Seen;
use faustian_app::shell_state::{self, Ask, Shell};
use faustian_app::{Args, TOP_BAR_HEIGHT, chat, event_line, shell};
use faustian_hub_client::Account;
use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
    div, px, rgb,
};
use s1_bridge::{envelope::Envelope, origin::Platform, session::Inbound};
use serde_json::{Value, json};
use tokio::sync::mpsc as tmpsc;

#[cfg(any(target_os = "linux", windows))]
use crate::child::host::{Inbox, Incoming, Island, Spec};
use crate::drive;
#[cfg(target_os = "macos")]
use crate::mac::host::{Inbox, Incoming, Island, Spec};

mod focus_glue;

const ISLAND_BG: u32 = 0x0e0e11;
const TICK: Duration = Duration::from_millis(16);
/// The colour of the focus ring on a native stop.
const FOCUS_RING: u32 = 0xffd60a;

/// An island and the bridge session of its page.
struct Page {
    island: Island,
    inbox: Inbox,
    bridge: IslandBridge,
    ready: bool,
}

impl Page {
    fn open(
        kind: &str,
        spec: Spec,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> anyhow::Result<Page> {
        let inbox: Inbox = Rc::default();
        let island = Island::create(spec, inbox.clone(), window, cx)?;
        island.view.set_background(rgb(ISLAND_BG), cx);
        let bridge = IslandBridge::new(kind, Platform::current(), drive::active())
            .ok_or_else(|| anyhow::anyhow!("the schema has no island kind {kind}"))?;
        Ok(Page {
            island,
            inbox,
            bridge,
            ready: false,
        })
    }

    /// What the page said since the last tick, through its bridge (replies are posted here).
    fn take(&mut self) -> Vec<Inbound> {
        let incoming = std::mem::take(&mut *self.inbox.borrow_mut());
        let mut out = Vec::new();
        for item in incoming {
            match item {
                Incoming::Message { at, from, raw } => {
                    let got = self.bridge.receive(&from, &raw, at);
                    if let Some(reply) = &got.reply {
                        self.island.post(&reply.to_page_script());
                    }
                    if matches!(got.inbound, Inbound::Ready(_)) {
                        self.ready = true;
                    }
                    out.push(got.inbound);
                }
                Incoming::NavigationDenied(url) => report("navigation_denied", json!({"url": url})),
                Incoming::NewWindowDenied(url) => report("new_window_denied", json!({"url": url})),
            }
        }
        out
    }
}

/// The chat island and the channels to its pane on the hub thread.
struct ChatIsland {
    /// None while the island is frozen (its web view gone, the pane still following the chat).
    page: Option<Page>,
    /// What the page saved when it was frozen (`sys.stateSave`: its draft), for the next
    /// page's `sys.init.state`.
    saved: Option<serde_json::Value>,
    /// `sys.visibility {freezing}` went out then; the web view goes once the page saved or
    /// [`FREEZE_GRACE`] passed.
    freezing: Option<Instant>,
    chat: String,
    /// What the island said, to the pane (closing it ends the pane).
    to_pane: tmpsc::UnboundedSender<PageIn>,
    /// The pane's envelopes, to post to the island.
    posts: tmpsc::UnboundedReceiver<Envelope>,
    /// What the page was sent.
    seen: Seen,
}

impl ChatIsland {
    /// A freezing page that saved (or ran out of [`FREEZE_GRACE`]): its web view goes, what it
    /// saved is kept, the pane is told the page is gone.
    fn freeze_step(&mut self, started: Instant) {
        let (Some(at), Some(page)) = (self.freezing, &self.page) else {
            return;
        };
        let saved = page.bridge.state().cloned();
        if saved.is_none() && at.elapsed() < FREEZE_GRACE {
            return;
        }
        report(
            "chat_frozen",
            json!({"ms": ms(started), "saved": saved.is_some(), "wait_ms": at.elapsed().as_millis() as u64}),
        );
        self.saved = saved;
        self.page = None;
        self.freezing = None;
        let _ = self.to_pane.send(PageIn::Gone);
    }
}

pub struct AppWindow {
    started: Instant,
    smoke: bool,
    shell: Option<Page>,
    chat: Option<ChatIsland>,
    status: String,
    hub: HubThread,
    hub_state: Option<FromHub>,
    accounts: Vec<Account>,
    /// A chat is being started (`agent.start` sent).
    starting: bool,
    /// `--smoke-chat` / `--smoke-reopen`: the text to send, whether it was, and the page's drawn
    /// text as last read.
    smoke_chat: Option<SmokeChat>,
    /// [`AppWindow::closing`] ran.
    closed: bool,
    /// Keyboard focus between the top bar and the island (`focus_glue`).
    focus_state: focus_glue::FocusState,
    /// `--smoke-shell`.
    smoke_shell: Option<SmokeShell>,
    /// What the shell page draws.
    shell_data: Shell,
    /// Where the shell page has room for the chat (its agents area's middle column), as it last
    /// said: `None` before it said anything (the chat then takes the whole island area),
    /// `Some(None)` when no chat goes there now.
    slot: Option<Option<Slot>>,
    /// The new agent dialog asked for an agent and waits for the answer.
    dialog_starting: bool,
}

/// A place on the shell page, in its CSS pixels (the island area's logical pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Slot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Slot {
    fn of(v: &Value) -> Option<Slot> {
        let n = |k: &str| v[k].as_f64().map(|f| f as f32);
        let slot = Slot {
            x: n("x")?,
            y: n("y")?,
            w: n("w")?,
            h: n("h")?,
        };
        (slot.w >= 1.0 && slot.h >= 1.0).then_some(slot)
    }
}

struct SmokeChat {
    /// What to send; none for `--smoke-reopen` (the reopened chat's answer is already there)
    /// and `--smoke-shell` (the dialog's task is the first message).
    text: Option<String>,
    /// What is reported when the answer is drawn.
    event: &'static str,
    /// Sent (or, reopening, the page had the chat).
    sent: bool,
    drawn: Arc<Mutex<Option<String>>>,
    ticks: u32,
    /// A permission card's "allow once" was pressed.
    allowed: Arc<AtomicBool>,
}

/// `--smoke-shell`: the task, and how far the dialog got (set from the pages' answers).
struct SmokeShell {
    task: String,
    pressed: Arc<AtomicBool>,
    dialog: bool,
    started: Arc<AtomicBool>,
    listed: Arc<AtomicBool>,
    ticks: u32,
}

/// Presses the agents area's "+ Yeni ajan" as a click would.
const NEW_AGENT_JS: &str = "(() => { const b = [...document.querySelectorAll('#root button')]\
     .find((x) => x.textContent.includes('Yeni ajan')); if (!b) return 'none'; b.click(); \
     return 'clicked'; })()";

/// Writes `task` in the new agent dialog and presses "Başlat", as a person would.
fn start_js(task: &str) -> String {
    format!(
        "(() => {{ const ta = document.querySelector('textarea.txt'); const go = \
         [...document.querySelectorAll('button')].find((x) => x.textContent.trim().startsWith('Başlat')); \
         if (!ta || !go || go.disabled) return 'none'; ta.value = {}; \
         ta.dispatchEvent(new Event('input', {{ bubbles: true }})); go.click(); return 'started'; }})()",
        serde_json::to_string(task).expect("a string")
    )
}

/// Presses the first open permission card's "allow once" button (`--smoke-chat`).
const ALLOW_JS: &str = "(() => { const b = document.querySelector('button[data-act=\"decide\"].pri'); \
     if (!b) return 'none'; b.click(); return 'clicked'; })()";

/// What a row's "Devam et" sends to a chat whose turn was cut short.
const CONTINUE: &str = "Devam et";

/// How long the closing window waits for the hub thread's [`FromHub::Closed`].
const CLOSE_WAIT: Duration = Duration::from_secs(3);

fn report(event: &str, fields: serde_json::Value) {
    drive::emit(event, &fields);
    println!("{}", event_line(event, fields));
}

impl AppWindow {
    pub fn new(args: &Args, started: Instant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let spec = Spec {
            start: shell::start(Platform::current()),
            serve: |url| shell::serve(url, Platform::current()),
            allow: |url| shell::allow(url, Platform::current()),
        };
        let shell = match Page::open(shell::KIND, spec, window, cx) {
            Ok(p) => {
                report("island_created", json!({"ms": ms(started)}));
                focus_glue::reserve(&p.island);
                Some(p)
            }
            Err(e) => {
                report("error", json!({"stage": "island", "msg": e.to_string()}));
                None
            }
        };
        // The close button: the hub stops now if it is idle (no agent at work, no other client).
        let this = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            let _ = this.update(cx, |this, _| this.closing());
            true
        });
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this
                    .update_in(cx, |this, window, cx| this.tick(window, cx))
                    .is_err()
                {
                    break;
                }
                drive::tick(&this, cx);
            }
        })
        .detach();
        Self {
            started,
            smoke: args.smoke,
            status: if shell.is_some() {
                "yükleniyor"
            } else {
                "ada açılamadı"
            }
            .into(),
            shell,
            chat: None,
            hub: hub::spawn(hub::opts()),
            hub_state: None,
            accounts: Vec::new(),
            starting: false,
            closed: false,
            shell_data: Shell::default(),
            slot: None,
            dialog_starting: false,
            focus_state: focus_glue::FocusState::new(cx),
            smoke_shell: args.smoke_shell.clone().map(|task| SmokeShell {
                task,
                pressed: Arc::default(),
                dialog: false,
                started: Arc::default(),
                listed: Arc::default(),
                ticks: 0,
            }),
            smoke_chat: (args.smoke_chat.is_some()
                || args.smoke_reopen
                || args.smoke_shell.is_some())
            .then(|| SmokeChat {
                text: args.smoke_chat.clone(),
                event: if args.smoke_chat.is_some() {
                    "chat_drawn"
                } else if args.smoke_reopen {
                    "chat_reopened"
                } else {
                    "shell_chat_drawn"
                },
                sent: false,
                drawn: Arc::default(),
                ticks: 0,
                allowed: Arc::default(),
            }),
        }
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while let Some(msg) = self.hub.try_recv() {
            self.on_hub(msg, window, cx);
        }
        let said = self.shell.as_mut().map(Page::take).unwrap_or_default();
        for inbound in said {
            match inbound {
                Inbound::Ready(r) => {
                    report(
                        "ready",
                        json!({"ms": ms(self.started), "painted_ms": r.painted_ms}),
                    );
                    self.status = "hazır".into();
                    self.push_shell();
                    cx.notify();
                    // The shell page learns the app's chords; it takes no focus by itself.
                    let reserved = self.focus_state.page_ready(false);
                    if let Some(shell) = &self.shell {
                        shell.island.post(&reserved.to_page_script());
                    }
                    self.smoke_done(cx);
                }
                // The driver's `island.wait_for` answers from either page.
                Inbound::App(env) if drive::on_page(&env) => {}
                Inbound::App(env) if self.focus_state.on_page(&env) => {}
                Inbound::App(env) => self.on_shell(&env, window, cx),
                Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                _ => {}
            }
        }
        if let Some(c) = self.chat.as_mut() {
            let inbound = c.page.as_mut().map(Page::take).unwrap_or_default();
            for inbound in inbound {
                match inbound {
                    Inbound::Ready(_) => {
                        report(
                            "chat_ready",
                            json!({"ms": ms(self.started), "chat": c.chat}),
                        );
                        let _ = c.to_pane.send(PageIn::Ready);
                        // The app's chords, and the keyboard: a chat opens with its composer
                        // focused.
                        let reserved = self.focus_state.page_ready(true);
                        if let Some(page) = &c.page {
                            page.island.post(&reserved.to_page_script());
                        }
                    }
                    Inbound::App(env) if drive::on_page(&env) => {}
                    // `focus.*` and `key.*` are the window's, not the pane's.
                    Inbound::App(env) if self.focus_state.on_page(&env) => {}
                    Inbound::App(env) => {
                        let _ = c.to_pane.send(PageIn::App(env));
                    }
                    Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                    _ => {}
                }
            }
            while let Ok(env) = c.posts.try_recv() {
                c.seen.on_post(&env);
                if let Some(page) = &c.page {
                    page.island.post(&env.to_page_script());
                }
            }
            c.freeze_step(self.started);
            // Once the page has the chat: the smoke's message, as the page's composer sends it.
            if let Some(sc) = self.smoke_chat.as_mut()
                && !sc.sent
                && c.seen.full > 0
            {
                sc.sent = true;
                if let Some(text) = &sc.text {
                    let send = Envelope::event("chat.send", Some(json!({ "text": text })));
                    let _ = c.to_pane.send(PageIn::App(send));
                }
            }
        }
        self.smoke_shell_tick();
        self.focus_tick(window, cx);
        self.smoke_chat_tick(window);
    }

    /// `--smoke-shell`: every quarter second, the next step a person would take in the shell:
    /// press "+ Yeni ajan", then write the task and start, then look for the chat in the list.
    fn smoke_shell_tick(&mut self) {
        let Some(sh) = self.smoke_shell.as_mut() else {
            return;
        };
        let Some(page) = self.shell.as_ref().filter(|p| p.ready) else {
            return;
        };
        if !matches!(self.hub_state, Some(FromHub::Ready { .. })) {
            return;
        }
        sh.ticks += 1;
        if !sh.ticks.is_multiple_of(15) {
            return;
        }
        let started = self.started;
        if !sh.pressed.load(Ordering::Relaxed) {
            let pressed = sh.pressed.clone();
            page.island.read(NEW_AGENT_JS, move |v| {
                if v.contains("clicked") && !pressed.swap(true, Ordering::Relaxed) {
                    report("new_agent_pressed", json!({"ms": ms(started)}));
                }
            });
        } else if sh.dialog && !sh.started.load(Ordering::Relaxed) {
            let done = sh.started.clone();
            page.island.read(&start_js(&sh.task), move |v| {
                if v.contains("started") && !done.swap(true, Ordering::Relaxed) {
                    report("dialog_started", json!({"ms": ms(started)}));
                }
            });
        } else if let Some(name) = self.shell_data.shown.as_ref().and_then(|id| {
            self.shell_data
                .chats
                .iter()
                .find(|c| c["key"] == id.as_str())
                .and_then(|c| c["nickname"].as_str())
                .map(str::to_string)
        }) && !sh.listed.load(Ordering::Relaxed)
        {
            let listed = sh.listed.clone();
            page.island
                .read("document.getElementById('root').innerText", move |v| {
                    let text = serde_json::from_str::<String>(&v).unwrap_or_default();
                    if text.contains(&name) && !listed.swap(true, Ordering::Relaxed) {
                        report("shell_listed", json!({"ms": ms(started), "name": name}));
                    }
                });
        }
    }

    /// `--smoke-chat`: every quarter second, read the chat page's text; done when the agent's
    /// whole answer (as the page was sent it, its turn over) is on the page.
    fn smoke_chat_tick(&mut self, window: &mut Window) {
        let (Some(sc), Some(c)) = (self.smoke_chat.as_mut(), self.chat.as_ref()) else {
            return;
        };
        if !sc.sent {
            return;
        }
        // The shell's run is done only once the chat is in its list too.
        let listed = self
            .smoke_shell
            .as_ref()
            .is_none_or(|sh| sh.listed.load(Ordering::Relaxed));
        sc.ticks += 1;
        // A reopened chat's turn is over (or goes on; its last answer is what was drawn).
        let idle = c.seen.state == "idle" || sc.event == "chat_reopened";
        let answer = c.seen.answer().filter(|_| idle).map(str::to_string);
        let drawn = sc.drawn.lock().unwrap().clone();
        if let (Some(answer), Some(drawn)) = (&answer, &drawn)
            && drawn.contains(answer.as_str())
            && listed
        {
            report(sc.event, json!({"ms": ms(self.started), "answer": answer}));
            self.close(window);
            return;
        }
        // A frozen chat has no page to read.
        if let (true, Some(page)) = (sc.ticks.is_multiple_of(15), &c.page) {
            // A permission card on the page: press its "allow once" button the way a click
            // would (the page's own handler sends `chat.decide`).
            if c.seen.permission_open() && !sc.allowed.load(Ordering::Relaxed) {
                let (started, allowed) = (self.started, sc.allowed.clone());
                page.island.read(ALLOW_JS, move |v| {
                    if v.contains("clicked") && !allowed.swap(true, Ordering::Relaxed) {
                        report("permission_allowed", json!({"ms": ms(started)}));
                    }
                });
            }
            let slot = sc.drawn.clone();
            page.island
                .read("document.getElementById('log').innerText", move |v| {
                    *slot.lock().unwrap() = serde_json::from_str::<String>(&v).ok();
                });
        }
    }

    fn on_hub(&mut self, msg: FromHub, window: &mut Window, cx: &mut Context<Self>) {
        match msg {
            FromHub::Ready { accounts } => {
                let ids: Vec<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
                report(
                    "hub_ready",
                    json!({"ms": ms(self.started), "accounts": ids}),
                );
                self.accounts = accounts.clone();
                self.shell_data.accounts = accounts.clone();
                self.hub.ask(ToHub::WatchChats);
                self.push_shell();
                if self.smoke_chat.as_ref().is_some_and(|sc| sc.text.is_some()) {
                    let id = accounts
                        .first()
                        .map_or_else(|| "claude".to_string(), |a| a.id.clone());
                    self.start_chat(id, cx);
                } else if self.chat.is_none() && !self.smoke && self.smoke_shell.is_none() {
                    // The chat open when the app last ran, if the hub still has it.
                    self.hub.ask(ToHub::Reopen);
                }
                self.hub_state = Some(FromHub::Ready { accounts });
                self.smoke_done(cx);
            }
            FromHub::Failed { word, why } => {
                report("hub_failed", json!({"word": word, "why": why}));
                self.hub_state = Some(FromHub::Failed { word, why });
                self.smoke_done(cx);
            }
            FromHub::Chat { chat } => {
                self.starting = false;
                report("chat_started", json!({"chat": chat}));
                if std::mem::take(&mut self.dialog_starting) {
                    self.to_shell(shell_state::new_done(None));
                }
                self.show_chat(&chat, window, cx);
            }
            FromHub::StartFailed { why } => {
                self.starting = false;
                report("chat_start_failed", json!({"why": why}));
                if std::mem::take(&mut self.dialog_starting) {
                    self.to_shell(shell_state::new_done(Some(&why)));
                }
                self.status = format!("sohbet başlamadı: {why}");
            }
            FromHub::Chats(list) => {
                self.shell_data.chats = list;
                self.push_shell();
            }
            FromHub::NothingToReopen => {
                if self
                    .smoke_chat
                    .as_ref()
                    .is_some_and(|sc| sc.event == "chat_reopened")
                {
                    report("nothing_to_reopen", json!({"ms": ms(self.started)}));
                    self.close(window);
                }
            }
            FromHub::Closed => {}
            FromHub::Called {
                method,
                chat,
                error,
            } => {
                if let Some(e) = &error {
                    self.status = format!("{method}: {e}");
                    cx.notify();
                }
                report(
                    "chat_call",
                    json!({"ms": ms(self.started), "method": method, "chat": chat, "error": error}),
                );
            }
        }
        cx.notify();
    }

    /// The island the driver and the keyboard work in: the chat's once one is open, else the
    /// shell's.
    pub(crate) fn island(&self) -> Option<&Island> {
        match (&self.chat, &self.shell) {
            // A frozen chat shows nothing (no web view) until it is thawed.
            (Some(c), _) => c.page.as_ref().map(|p| &p.island),
            (None, Some(page)) => Some(&page.island),
            (None, None) => None,
        }
    }

    /// One island by name, for the driver's pictures: `shell`, or `chat` (none while frozen).
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn island_named(&self, name: &str) -> Option<&Island> {
        match name {
            "shell" => self.shell.as_ref().map(|p| &p.island),
            "chat" => self.chat.as_ref()?.page.as_ref().map(|p| &p.island),
            _ => None,
        }
    }

    /// Where the chat island is drawn in the island area: `None` when no chat is drawn,
    /// `Some(None)` over the whole area (before the shell said where), else the shell's slot
    /// (logical px: x, y, w, h).
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn chat_place(&self) -> Option<Option<[f32; 4]>> {
        self.chat.as_ref()?;
        Some(match self.slot {
            None => None,
            Some(None) => return None,
            Some(Some(r)) => Some([r.x, r.y, r.w, r.h]),
        })
    }

    fn start_chat(&mut self, account: String, cx: &mut Context<Self>) {
        self.start_agent(
            shell_state::Start {
                account,
                folder: None,
                prompt: None,
                nickname: None,
            },
            cx,
        );
    }

    /// `agent.start`, in the folder asked for or the app's ([`faustian_app::chat_folder`]).
    fn start_agent(&mut self, s: shell_state::Start, cx: &mut Context<Self>) -> bool {
        if self.starting {
            return false;
        }
        self.starting = true;
        self.status = format!("{} ile sohbet başlıyor", s.account);
        self.hub.ask(ToHub::StartChat {
            account: s.account,
            folder: s.folder.map_or_else(app_folder, Into::into),
            prompt: s.prompt,
            nickname: s.nickname,
        });
        cx.notify();
        true
    }

    /// What the shell page asked (`shell.openChat`, `shell.newChat`, `shell.pageMsg`).
    fn on_shell(&mut self, env: &Envelope, window: &mut Window, cx: &mut Context<Self>) {
        let b = env.b.clone().unwrap_or(Value::Null);
        let ask = match (env.t.as_str(), b["page"].as_str()) {
            ("shell.openChat", _) => match b["chat"].as_str() {
                Some(chat) if !chat.is_empty() => Ask::Show(chat.to_string()),
                _ => Ask::Nothing,
            },
            ("shell.newChat", _) => Ask::NewAgent,
            ("shell.pageMsg", Some("layout")) => {
                let slot = Slot::of(&b["msg"]["slot"]);
                if self.slot != Some(slot) {
                    // Said when the chat gets a place or loses it (not the first "none yet").
                    if slot.is_some() || matches!(self.slot, Some(Some(_))) {
                        let at = slot.map(|r| json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h}));
                        report("chat_slot", json!({"ms": ms(self.started), "slot": at}));
                    }
                    self.slot = Some(slot);
                    cx.notify();
                }
                Ask::Nothing
            }
            ("shell.pageMsg", Some("v2")) => shell_state::ask(&b["msg"]),
            _ => Ask::Nothing,
        };
        match ask {
            Ask::Show(chat) => self.show_chat(&chat, window, cx),
            Ask::NewAgent => {
                let data = self.shell_data.new_agent(&app_folder());
                self.to_shell(shell_state::area_msg(
                    json!({"op": "newAgent", "data": data}),
                ));
                report("new_agent_dialog", json!({"ms": ms(self.started)}));
                if let Some(sh) = self.smoke_shell.as_mut() {
                    sh.dialog = true;
                }
            }
            Ask::Start(s) => {
                if self.start_agent(s, cx) {
                    self.dialog_starting = true;
                } else {
                    let busy = "Başka bir ajan başlıyor; biraz sonra yeniden dene.";
                    self.to_shell(shell_state::new_done(Some(busy)));
                }
            }
            Ask::Close { chat, stop } => {
                // The middle column empties at once; the list follows the hub.
                self.drop_shown(&chat, cx);
                self.hub.ask(ToHub::ChatCall {
                    method: "chat.close",
                    chat,
                    args: if stop {
                        json!({"stop": true})
                    } else {
                        json!({})
                    },
                });
            }
            Ask::Rename { name, nickname } => match self.shell_data.key_of(&name) {
                Some(chat) => self.hub.ask(ToHub::ChatCall {
                    method: "chat.rename",
                    chat,
                    args: json!({ "nickname": nickname }),
                }),
                None => report(
                    "chat_call",
                    json!({"method": "chat.rename", "error": "no such chat"}),
                ),
            },
            Ask::Forget(name) => match self.shell_data.key_of(&name) {
                Some(chat) => {
                    self.drop_shown(&chat, cx);
                    self.hub.ask(ToHub::ChatCall {
                        method: "chat.forget",
                        chat,
                        args: json!({}),
                    });
                }
                None => report(
                    "chat_call",
                    json!({"method": "chat.forget", "error": "no such chat"}),
                ),
            },
            Ask::Continue(chat) => self.hub.ask(ToHub::ChatCall {
                method: "chat.send",
                chat,
                args: json!({"text": CONTINUE}),
            }),
            Ask::Nothing => {}
        }
    }

    /// When `chat` is the one shown: its island goes (its pane ends) and the middle column is
    /// empty.
    fn drop_shown(&mut self, chat: &str, cx: &mut Context<Self>) {
        if self.chat.as_ref().is_some_and(|c| c.chat == chat) {
            self.chat = None;
            self.shell_data.shown = None;
            self.push_shell();
            cx.notify();
        }
    }

    /// Shows `chat` in the agents area, its island over the middle column (a new island when
    /// another chat was shown: closing the old one's channels ends its pane).
    fn show_chat(&mut self, chat: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.shell_data.shown = Some(chat.to_string());
        self.push_shell();
        if self.chat.as_ref().is_none_or(|c| c.chat != chat) {
            self.chat = None;
            self.open_chat(chat, window, cx);
        }
        cx.notify();
    }

    /// The shell page's state, once the page can take it.
    fn push_shell(&self) {
        if let Some(page) = self.shell.as_ref().filter(|p| p.ready) {
            let body = json!({"page": "v2", "data": self.shell_data.state()});
            page.island
                .post(&Envelope::event("shell.state", Some(body)).to_page_script());
        }
    }

    /// A v2 message to the shell page (`shell.pageMsg {page: "v2", msg}`).
    fn to_shell(&self, msg: Value) {
        if let Some(page) = self.shell.as_ref().filter(|p| p.ready) {
            let body = json!({"page": "v2", "msg": msg});
            page.island
                .post(&Envelope::event("shell.pageMsg", Some(body)).to_page_script());
        }
    }

    /// A chat island's page, bound to `chat_key`, its `sys.init.state` `saved`.
    fn chat_page(
        chat_key: &str,
        saved: Option<serde_json::Value>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> Option<Page> {
        let spec = Spec {
            start: chat::start(Platform::current()),
            serve: |url| chat::serve(url, Platform::current()),
            allow: |url| chat::allow(url, Platform::current()),
        };
        match Page::open(chat::KIND, spec, window, cx) {
            Ok(mut page) => {
                page.bridge.set_bind(Some(chat_key), None);
                page.bridge.set_state(saved);
                // The app's chords are the app's in this web view too.
                focus_glue::reserve(&page.island);
                Some(page)
            }
            Err(e) => {
                report(
                    "error",
                    json!({"stage": "chat island", "msg": e.to_string()}),
                );
                None
            }
        }
    }

    fn open_chat(&mut self, chat_key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = Self::chat_page(chat_key, None, window, cx) {
            let (to_pane, page_rx) = tmpsc::unbounded_channel();
            let (post, posts) = tmpsc::unbounded_channel();
            self.hub.ask(ToHub::Live {
                chat: chat_key.to_string(),
                page: page_rx,
                post,
            });
            self.chat = Some(ChatIsland {
                page: Some(page),
                saved: None,
                freezing: None,
                chat: chat_key.to_string(),
                to_pane,
                posts,
                seen: Seen::default(),
            });
            self.status = "sohbet".into();
            // The island shows another page: what the old one said about focus is gone.
            self.focus_state.page_changed();
        }
    }

    /// Freezes the chat island (the test driver's `chat.freeze`; Ü0 has no other trigger): the
    /// page is told it freezes and saves its draft, then its web view goes ([`ChatIsland::
    /// freeze_step`]); the pane keeps following the chat. False when there is no live chat page.
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn freeze_chat(&mut self) -> bool {
        let Some(c) = self.chat.as_mut() else {
            return false;
        };
        let Some(page) = c.page.as_mut().filter(|_| c.freezing.is_none()) else {
            return false;
        };
        // The state the page saves now, not one from before.
        page.bridge.set_state(None);
        let env = Envelope::event("sys.visibility", Some(json!({ "state": "freezing" })));
        page.island.post(&env.to_page_script());
        c.freezing = Some(Instant::now());
        report("chat_freezing", json!({"ms": ms(self.started)}));
        true
    }

    /// Makes a frozen chat island again (the driver's `chat.thaw`): a new page, bound to the
    /// same chat and given what the old one saved; its `sys.ready` gets the whole chat from the
    /// same pane. False when the chat is not frozen.
    #[cfg_attr(not(feature = "automation"), allow(dead_code))]
    pub(crate) fn thaw_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(c) = self.chat.as_mut().filter(|c| c.page.is_none()) else {
            return false;
        };
        let Some(page) = Self::chat_page(&c.chat, c.saved.take(), window, cx) else {
            return false;
        };
        c.page = Some(page);
        // A new page in the island: it gets the keyboard again when it is ready.
        self.focus_state.page_changed();
        report("chat_thawed", json!({"ms": ms(self.started)}));
        cx.notify();
        true
    }

    /// The window is closing: asks the hub to stop if idle and closes the connection, waiting
    /// a little for it (the process ends right after the window).
    fn closing(&mut self) {
        if std::mem::replace(&mut self.closed, true) {
            return;
        }
        self.hub.ask(ToHub::Close);
        let until = Instant::now() + CLOSE_WAIT;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match self.hub.recv_timeout(left) {
                Some(FromHub::Closed) | None => break,
                Some(_) => {}
            }
        }
        report("closed", json!({"ms": ms(self.started)}));
    }

    /// Closes the window as its close button would (a smoke run that is done, the driver's
    /// `close`).
    pub(crate) fn close(&mut self, window: &mut Window) {
        self.closing();
        window.remove_window();
    }

    /// `--smoke`: done when the shell is ready and the hub answered; exit 1 without a hub.
    fn smoke_done(&self, cx: &mut Context<Self>) {
        if !self.smoke || !self.shell.as_ref().is_some_and(|p| p.ready) {
            return;
        }
        match &self.hub_state {
            Some(FromHub::Ready { .. }) => cx.quit(),
            // GPUI's quit would end the process with 0.
            Some(FromHub::Failed { .. }) => std::process::exit(1),
            _ => {}
        }
    }
}

/// Where a new chat's agent works when the dialog names no folder.
fn app_folder() -> std::path::PathBuf {
    faustian_app::chat_folder(
        std::env::current_dir().ok(),
        faustian_link::discover::home_from_env(),
    )
}

pub fn ms(since: Instant) -> f64 {
    (since.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}

impl Render for AppWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Before a chat: one button per account (a new root has none: `claude`, the folder
        // agent.start makes; sign it in with `CLAUDE_CONFIG_DIR=<root>/accounts/claude claude`).
        let mut ids: Vec<(String, String)> = self
            .accounts
            .iter()
            .map(|a| {
                (
                    a.id.clone(),
                    a.label.clone().unwrap_or_else(|| a.id.clone()),
                )
            })
            .collect();
        if ids.is_empty() && matches!(self.hub_state, Some(FromHub::Ready { .. })) {
            ids.push(("claude".into(), "claude".into()));
        }
        // Every button is a stop of the focus ring (Tab, then Enter or Space).
        let stops: Vec<gpui::FocusHandle> = ids
            .iter()
            .map(|(id, _)| {
                self.focus_state
                    .handle(&faustian_app::focus::account_stop(id), cx)
            })
            .collect();
        let title = self.focus_state.handle(faustian_app::focus::TITLE, cx);
        let buttons = if self.chat.is_none() {
            ids.into_iter()
                .zip(stops)
                .map(|((id, label), stop)| {
                    let text = format!("＋ {label}");
                    let test_id = format!("app.button.account-{id}");
                    drive::tag(div(), test_id, &text)
                        .track_focus(&stop)
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(0x3a3d47))
                        .focus(|style| style.border_color(rgb(FOCUS_RING)))
                        .bg(rgb(0x3a3d47))
                        .cursor_pointer()
                        .child(text)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| this.start_chat(id.clone(), cx)),
                        )
                })
                .collect()
        } else {
            Vec::new()
        };
        let shell_view = self.shell.as_ref().map(|p| p.island.view.clone());
        // The chat over the shell's middle column; over the whole area until the shell said
        // where; not shown while the shell has no room for it (the new agent dialog is open).
        // A frozen chat has no page, so nothing is drawn for it.
        let chat_view = self.chat.as_ref().and_then(|c| {
            let view = c.page.as_ref()?.island.view.clone();
            match self.slot {
                None => Some(div().absolute().size_full().child(view)),
                Some(Some(r)) => Some(
                    div()
                        .absolute()
                        .left(px(r.x))
                        .top(px(r.y))
                        .w(px(r.w))
                        .h(px(r.h))
                        .child(view),
                ),
                Some(None) => None,
            }
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .track_focus(&self.focus_state.root)
            .on_key_down(cx.listener(Self::focus_key))
            .child(
                div()
                    .h(px(TOP_BAR_HEIGHT))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .bg(rgb(0x2a2c33))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .child(
                                // The top bar's first stop: Tab and F6 land here from the
                                // island when no button is drawn.
                                drive::tag(div(), "app.label.title".into(), "Faustian")
                                    .track_focus(&title)
                                    .px_1()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(rgb(0x2a2c33))
                                    .focus(|style| style.border_color(rgb(FOCUS_RING)))
                                    .child("Faustian"),
                            )
                            .children(buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .text_xs()
                            .text_color(rgb(0xa0a4ad))
                            .child(hub::status_text(self.hub_state.as_ref()))
                            .child(self.status.clone()),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .relative()
                    .bg(rgb(ISLAND_BG))
                    .children(shell_view)
                    .children(chat_view),
            )
            .children(drive::frame_end())
    }
}
