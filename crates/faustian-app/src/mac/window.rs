//! The Faustian window: the native top bar and the shell island under it. A timer takes what
//! the page said (AppKit delivers it between frames) through the bridge (`IslandBridge`, v1).

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use fa_island_proto::IslandBridge;
use faustian_app::hub::{self, FromHub, HubThread};
use faustian_app::{Args, TOP_BAR_HEIGHT, event_line, shell};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px, rgb};
use s1_bridge::{origin::Platform, session::Inbound};
use serde_json::json;

use super::host::{Inbox, Incoming, Island, Spec};

const ISLAND_BG: u32 = 0xf4efe6;
const TICK: Duration = Duration::from_millis(16);

pub struct AppWindow {
    started: Instant,
    smoke: bool,
    island: Option<Island>,
    inbox: Inbox,
    bridge: IslandBridge,
    status: String,
    hub: HubThread,
    hub_state: Option<FromHub>,
    island_ready: bool,
}

fn report(event: &str, fields: serde_json::Value) {
    println!("{}", event_line(event, fields));
}

impl AppWindow {
    pub fn new(args: &Args, started: Instant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let inbox: Inbox = Rc::default();
        let spec = Spec {
            start: shell::start(Platform::Mac),
            serve: |url| shell::serve(url, Platform::Mac),
            allow: |url| shell::allow(url, Platform::Mac),
        };
        let island = match Island::create(spec, inbox.clone(), window, cx) {
            Ok(island) => {
                island.view.set_background(rgb(ISLAND_BG), cx);
                report("island_created", json!({"ms": ms(started)}));
                Some(island)
            }
            Err(e) => {
                report("error", json!({"stage": "island", "msg": e.to_string()}));
                None
            }
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.drain(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let bridge = IslandBridge::new(shell::KIND, Platform::Mac, false)
            .expect("the schema knows the shell kind");
        Self {
            started,
            smoke: args.smoke,
            status: if island.is_some() {
                "yükleniyor"
            } else {
                "ada açılamadı"
            }
            .into(),
            island,
            inbox,
            bridge,
            hub: hub::spawn(hub::opts()),
            hub_state: None,
            island_ready: false,
        }
    }

    fn drain(&mut self, cx: &mut Context<Self>) {
        while let Some(msg) = self.hub.try_recv() {
            match &msg {
                FromHub::Ready { accounts } => {
                    let ids: Vec<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
                    report(
                        "hub_ready",
                        json!({"ms": ms(self.started), "accounts": ids}),
                    );
                }
                FromHub::Failed { word, why } => {
                    report("hub_failed", json!({"word": word, "why": why}));
                }
            }
            self.hub_state = Some(msg);
            cx.notify();
            self.smoke_done(cx);
        }
        let incoming = std::mem::take(&mut *self.inbox.borrow_mut());
        for item in incoming {
            let (at, from, raw) = match item {
                Incoming::Message { at, from, raw } => (at, from, raw),
                Incoming::NavigationDenied(url) => {
                    report("navigation_denied", json!({"url": url}));
                    continue;
                }
                Incoming::NewWindowDenied(url) => {
                    report("new_window_denied", json!({"url": url}));
                    continue;
                }
            };
            let got = self.bridge.receive(&from, &raw, at);
            if let (Some(reply), Some(island)) = (&got.reply, &self.island) {
                island.post(&reply.to_page_script());
            }
            match got.inbound {
                Inbound::Ready(r) => {
                    report(
                        "ready",
                        json!({"ms": ms(self.started), "painted_ms": r.painted_ms}),
                    );
                    self.status = "hazır".into();
                    self.island_ready = true;
                    cx.notify();
                    self.smoke_done(cx);
                }
                Inbound::Dropped(why) => report("dropped", json!({"why": format!("{why:?}")})),
                _ => {}
            }
        }
    }
}

impl AppWindow {
    /// `--smoke`: done when the shell is ready and the hub answered; exit 1 without a hub.
    fn smoke_done(&self, cx: &mut Context<Self>) {
        if !self.smoke || !self.island_ready {
            return;
        }
        match &self.hub_state {
            Some(FromHub::Ready { .. }) => cx.quit(),
            // GPUI's quit would end the process with 0.
            Some(FromHub::Failed { .. }) => std::process::exit(1),
            None => {}
        }
    }
}

pub fn ms(since: Instant) -> f64 {
    (since.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}

impl Render for AppWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(div().text_sm().child("Faustian"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0xa0a4ad))
                            .child(self.status.clone()),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .relative()
                    .bg(rgb(ISLAND_BG))
                    .children(self.island.as_ref().map(|i| i.view.clone())),
            )
    }
}
