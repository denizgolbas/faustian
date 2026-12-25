//! The Faustian window: the native top bar and, under it, a web island: the shell until a chat
//! is open, then the chat (v2's chat page, `fa_chat_pane::ChatPane` between it and the hub).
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

use fa_chat_pane::{Call, ChatPane, Out};
use fa_island_proto::IslandBridge;
use faustian_app::hub::{self, FromHub, HubThread, ToHub};
use faustian_app::{Args, TOP_BAR_HEIGHT, chat, event_line, shell};
use faustian_hub_client::Account;
use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window,
    div, px, rgb,
};
use s1_bridge::{origin::Platform, session::Inbound};
use serde_json::json;

#[cfg(target_os = "macos")]
use crate::mac::{
    drive,
    host::{Inbox, Incoming, Island, Spec},
};

const ISLAND_BG: u32 = 0x0e0e11;
const TICK: Duration = Duration::from_millis(16);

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
        let bridge = IslandBridge::new(kind, Platform::Mac, drive::active())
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

pub struct AppWindow {
    started: Instant,
    smoke: bool,
    shell: Option<Page>,
    chat: Option<(Page, ChatPane)>,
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
}

struct SmokeChat {
    /// What to send; none for `--smoke-reopen` (the reopened chat's answer is already there).
    text: Option<String>,
    sent: bool,
    /// The chat's state from the deltas' `meta` (`idle` once the turn is over).
    state: String,
    drawn: Arc<Mutex<Option<String>>>,
    ticks: u32,
    /// A permission card's "allow once" was pressed.
    allowed: Arc<AtomicBool>,
}

/// Presses the first open permission card's "allow once" button (`--smoke-chat`).
const ALLOW_JS: &str = "(() => { const b = document.querySelector('button[data-act=\"decide\"].pri'); \
     if (!b) return 'none'; b.click(); return 'clicked'; })()";

/// How long the closing window waits for the hub thread's [`FromHub::Closed`].
const CLOSE_WAIT: Duration = Duration::from_secs(3);

fn report(event: &str, fields: serde_json::Value) {
    drive::emit(event, &fields);
    println!("{}", event_line(event, fields));
}

impl AppWindow {
    pub fn new(args: &Args, started: Instant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let spec = Spec {
            start: shell::start(Platform::Mac),
            serve: |url| shell::serve(url, Platform::Mac),
            allow: |url| shell::allow(url, Platform::Mac),
        };
        let shell = match Page::open(shell::KIND, spec, window, cx) {
            Ok(p) => {
                report("island_created", json!({"ms": ms(started)}));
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
            smoke_chat: (args.smoke_chat.is_some() || args.smoke_reopen).then(|| SmokeChat {
                text: args.smoke_chat.clone(),
                sent: false,
                state: String::new(),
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
        if let Some(page) = self.shell.as_mut() {
            for inbound in page.take() {
                match inbound {
                    Inbound::Ready(r) => {
                        report(
                            "ready",
                            json!({"ms": ms(self.started), "painted_ms": r.painted_ms}),
                        );
                        self.status = "hazır".into();
                        cx.notify();
                        self.smoke_done(cx);
                    }
                    Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                    _ => {}
                }
            }
        }
        let mut outs = Vec::new();
        if let Some((page, pane)) = self.chat.as_mut() {
            for inbound in page.take() {
                match inbound {
                    Inbound::Ready(_) => {
                        report(
                            "chat_ready",
                            json!({"ms": ms(self.started), "chat": pane.chat()}),
                        );
                        outs.extend(pane.on_page_ready());
                        if let Some(sc) = self.smoke_chat.as_mut().filter(|sc| !sc.sent) {
                            sc.sent = true;
                            if let Some(text) = &sc.text {
                                outs.push(Out::Hub(Call {
                                    op: "chat.send",
                                    args: json!({"chat": pane.chat(), "text": text}),
                                    tag: None,
                                }));
                            }
                        }
                    }
                    Inbound::App(env) if drive::on_page(&env) => {}
                    Inbound::App(env) => outs.extend(pane.on_page(&env)),
                    Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                    _ => {}
                }
            }
        }
        self.route(outs);
        self.smoke_chat_tick(window);
    }

    /// `--smoke-chat`: every quarter second, read the chat page's text; done when the agent's
    /// whole answer (the pane's model, its turn over) is on the page.
    fn smoke_chat_tick(&mut self, window: &mut Window) {
        let (Some(sc), Some((page, pane))) = (self.smoke_chat.as_mut(), self.chat.as_ref()) else {
            return;
        };
        if !sc.sent {
            return;
        }
        sc.ticks += 1;
        // A reopened chat's turn is over (or goes on; its last answer is what was drawn).
        let idle = sc.state == "idle" || sc.text.is_none();
        let answer = pane.model().and_then(|m| {
            m.items()
                .filter(|i| i["kind"] == "agent")
                .last()
                .and_then(|i| i["text"].as_str())
                .filter(|t| idle && !t.is_empty())
                .map(str::to_string)
        });
        let drawn = sc.drawn.lock().unwrap().clone();
        if let (Some(answer), Some(drawn)) = (&answer, &drawn)
            && drawn.contains(answer.as_str())
        {
            let event = if sc.text.is_some() {
                "chat_drawn"
            } else {
                "chat_reopened"
            };
            report(event, json!({"ms": ms(self.started), "answer": answer}));
            self.close(window);
            return;
        }
        if sc.ticks.is_multiple_of(15) {
            // A permission card on the page: press its "allow once" button the way a click
            // would (the page's own handler sends `chat.decide`).
            if pane.model().is_some_and(|m| {
                m.items()
                    .any(|i| i["kind"] == "permission" && i["state"] == "open")
            }) && !sc.allowed.load(Ordering::Relaxed)
            {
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
                if self.smoke_chat.as_ref().is_some_and(|sc| sc.text.is_some()) {
                    let id = accounts
                        .first()
                        .map_or_else(|| "claude".to_string(), |a| a.id.clone());
                    self.start_chat(id, cx);
                } else if self.chat.is_none() && !self.smoke {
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
                self.open_chat(&chat, window, cx);
            }
            FromHub::StartFailed { why } => {
                self.starting = false;
                report("chat_start_failed", json!({"why": why}));
                self.status = format!("sohbet başlamadı: {why}");
            }
            FromHub::NothingToReopen => {
                if self.smoke_chat.as_ref().is_some_and(|sc| sc.text.is_none()) {
                    report("nothing_to_reopen", json!({"ms": ms(self.started)}));
                    self.close(window);
                }
            }
            FromHub::Closed => {}
            FromHub::Pane(input) => {
                if let (Some(sc), fa_chat_pane::HubIn::Delta(d)) =
                    (self.smoke_chat.as_mut(), &input)
                    && let Some(state) = d
                        .get("meta")
                        .and_then(|m| m.get("state"))
                        .and_then(|s| s.as_str())
                    && sc.sent
                {
                    sc.state = state.to_string();
                }
                let outs = match self.chat.as_mut() {
                    Some((_, pane)) => pane.on_hub(input),
                    None => vec![],
                };
                self.route(outs);
            }
        }
        cx.notify();
    }

    /// The island shown: the chat's once one is open, else the shell's.
    pub(crate) fn island(&self) -> Option<&Island> {
        match (&self.chat, &self.shell) {
            (Some((page, _)), _) => Some(&page.island),
            (None, Some(page)) => Some(&page.island),
            (None, None) => None,
        }
    }

    /// Posts a pane's envelopes to its island and its calls to the hub thread.
    fn route(&mut self, outs: Vec<Out>) {
        for out in outs {
            match out {
                Out::Page(env) => {
                    if let Some((page, _)) = &self.chat {
                        page.island.post(&env.to_page_script());
                    }
                }
                Out::Hub(call) => self.hub.ask(ToHub::Pane(call)),
            }
        }
    }

    fn start_chat(&mut self, account: String, cx: &mut Context<Self>) {
        if self.starting {
            return;
        }
        self.starting = true;
        self.status = format!("{account} ile sohbet başlıyor");
        self.hub.ask(ToHub::StartChat {
            account,
            folder: faustian_app::chat_folder(
                std::env::current_dir().ok(),
                faustian_link::discover::home_from_env(),
            ),
        });
        cx.notify();
    }

    fn open_chat(&mut self, chat_key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let spec = Spec {
            start: chat::start(Platform::Mac),
            serve: |url| chat::serve(url, Platform::Mac),
            allow: |url| chat::allow(url, Platform::Mac),
        };
        match Page::open(chat::KIND, spec, window, cx) {
            Ok(mut page) => {
                page.bridge.set_bind(Some(chat_key), None);
                let mut pane = ChatPane::new(chat_key);
                let outs = pane.start();
                self.chat = Some((page, pane));
                self.status = "sohbet".into();
                self.route(outs);
            }
            Err(e) => report(
                "error",
                json!({"stage": "chat island", "msg": e.to_string()}),
            ),
        }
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
        let buttons = if self.chat.is_none() {
            ids.into_iter()
                .map(|(id, label)| {
                    let text = format!("＋ {label}");
                    let test_id = format!("app.button.account-{id}");
                    drive::tag(div(), test_id, &text)
                        .px_2()
                        .py_1()
                        .rounded_md()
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
        let island = self.island().map(|i| i.view.clone());
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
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
                            .child("Faustian")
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
                    .children(island),
            )
            .children(drive::frame_end())
    }
}
