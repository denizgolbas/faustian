//! The spike window: a native GPUI top bar with the web island under it, plus the
//! hidden-mode driver that pings the bridge and sweeps the window size.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Instant,
};

use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, canvas, div, px, rgb};
use s1_island::{
    Args, TOP_BAR_HEIGHT,
    bridge::{self, Envelope, ErrorCode, Inbound, ReadyReport},
    lag::{self, FrameSample, PageSample, Size},
    sweep_size,
};
use serde_json::json;

use crate::{
    mac::{FramePump, Inbox, Island},
    report,
};

const ISLAND_BG: u32 = 0xf4efe6;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for `sys.ready`.
    Loading,
    /// Host -> page `sys.ping` round trips.
    Pinging,
    /// One window size per frame.
    Sweeping {
        step: usize,
    },
    /// Let the last page reports arrive, then summarize.
    Settling {
        until_tick: u64,
    },
    Done,
}

pub struct IslandApp {
    args: Args,
    started: Instant,
    island: Option<Island>,
    inbox: Inbox,
    phase: Phase,
    next_id: u32,
    pings_out: HashMap<u32, Instant>,
    ping_ms: Vec<f64>,
    ready: Option<ReadyReport>,
    bad_messages: u32,
    /// Native size read at the start of this render, recorded by this frame's prepaint.
    native_now: Rc<Cell<Option<Size>>>,
    frames: Rc<RefCell<Vec<FrameSample>>>,
    pages: Vec<PageSample>,
    sweep_frame0: usize,
    renders: usize,
}

impl IslandApp {
    pub fn new(args: Args, started: Instant, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let inbox: Inbox = Rc::default();
        // AppKit delivers page messages between frames, and a hidden window gets no
        // display-link frames, so a timer drains the inbox, moves the driver, and pumps one
        // GPUI frame per tick (outside any GPUI update, as AppKit's live resize does).
        let pump = FramePump::new(window);
        if pump.is_none() {
            report(
                "error",
                ",\"stage\":\"frame_pump\",\"msg\":\"no AppKit handle\"",
            );
        }
        let period = std::time::Duration::from_millis(args.period_ms);
        cx.spawn(async move |this, cx| {
            let mut tick = 0u64;
            loop {
                cx.background_executor().timer(period).await;
                tick += 1;
                let step = this.update(cx, |this, cx| {
                    if !this.inbox.borrow().is_empty() {
                        this.drain_inbox();
                    }
                    if tick.is_multiple_of(1000 / period.as_millis().max(1) as u64) {
                        report(
                            "heartbeat",
                            &format!(
                                ",\"renders\":{},\"phase\":\"{:?}\",\"pings\":{},\"page_reports\":{}",
                                this.renders,
                                this.phase,
                                this.ping_ms.len(),
                                this.pages.len()
                            ),
                        );
                    }
                    let step = this.drive(tick, cx);
                    if step.1 {
                        cx.notify();
                    }
                    step
                });
                let Ok((size, pump_frame)) = step else { break };
                if let Some(pump) = pump.as_ref().filter(|_| pump_frame) {
                    if let Some(size) = size {
                        pump.set_content_size(size);
                    }
                    pump.display();
                }
            }
        })
        .detach();
        let island = match Island::create(inbox.clone(), window, cx) {
            Ok(island) => {
                island.view.set_background(rgb(ISLAND_BG), cx);
                report("island_created", &ms(started));
                Some(island)
            }
            Err(e) => {
                report(
                    "error",
                    &format!(",\"stage\":\"island\",\"msg\":{:?}", e.to_string()),
                );
                None
            }
        };
        Self {
            args,
            started,
            island,
            inbox,
            phase: Phase::Loading,
            next_id: 1,
            pings_out: HashMap::new(),
            ping_ms: Vec::new(),
            ready: None,
            bad_messages: 0,
            native_now: Rc::default(),
            frames: Rc::default(),
            pages: Vec::new(),
            sweep_frame0: 0,
            renders: 0,
        }
    }

    fn now_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    fn post(&self, env: &Envelope) {
        if let Some(island) = &self.island {
            island.post(env);
        }
    }

    fn send_ping(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        self.pings_out.insert(id, Instant::now());
        self.post(&Envelope::request("sys.ping", id, None));
    }

    fn drain_inbox(&mut self) {
        let messages = std::mem::take(&mut *self.inbox.borrow_mut());
        for (at, raw) in messages {
            let env = match bridge::parse(&raw) {
                Ok(env) => env,
                Err(e) => {
                    self.bad_messages += 1;
                    report("bad_message", &format!(",\"err\":{:?}", format!("{e:?}")));
                    continue;
                }
            };
            let at_ms = at.duration_since(self.started).as_secs_f64() * 1000.0;
            match bridge::classify(&env) {
                Inbound::Hello { .. } => {
                    report("hello", &format!(",\"ms\":{at_ms:.1}"));
                    self.post(&Envelope::reply_ok(
                        &env,
                        Some(json!({"host": "s1-island", "v": bridge::VERSION})),
                    ));
                    self.post(&Envelope::event(
                        "sys.init",
                        Some(json!({"kind": "probe", "test": false})),
                    ));
                }
                Inbound::Ready(r) => {
                    report(
                        "ready",
                        &format!(
                            ",\"ms\":{at_ms:.1},\"inline_script_ran\":{},\"csp_violations\":{},\"visibility\":{:?}",
                            r.inline_script_ran, r.csp_violations, r.visibility
                        ),
                    );
                    self.ready = Some(r);
                    if self.phase == Phase::Loading {
                        self.phase = Phase::Pinging;
                        if let Some(island) = &self.island {
                            island.try_navigate_away();
                        }
                        self.send_ping();
                    }
                }
                Inbound::Reply { re, .. } => {
                    if let Some(sent) = self.pings_out.remove(&re) {
                        self.ping_ms
                            .push(at.duration_since(sent).as_secs_f64() * 1000.0);
                        if self.ping_ms.len() < self.args.pings {
                            self.send_ping();
                        }
                    }
                }
                Inbound::Size(s) => self.pages.push(PageSample {
                    at_ms,
                    size: (s.w, s.h),
                    kind: s.kind,
                }),
                Inbound::BadBody { id } | Inbound::Unknown { id } => {
                    self.bad_messages += 1;
                    if id.is_some() {
                        let code = if matches!(bridge::classify(&env), Inbound::BadBody { .. }) {
                            ErrorCode::BadBody
                        } else {
                            ErrorCode::UnknownType
                        };
                        self.post(&Envelope::reply_err(&env, code));
                    }
                }
            }
        }
    }

    /// Moves the driver along once per tick. Returns the window content size to apply this
    /// tick, if any, and whether a frame should be pumped.
    fn drive(&mut self, tick: u64, cx: &mut Context<Self>) -> (Option<Size>, bool) {
        match self.phase {
            Phase::Loading => (None, false),
            Phase::Pinging => {
                if self.ping_ms.len() >= self.args.pings {
                    let st = lag::stats(&self.ping_ms);
                    report(
                        "bridge_ping",
                        &format!(",\"stats_ms\":{}", serde_json::to_string(&st).unwrap()),
                    );
                    if self.args.resize_test {
                        self.phase = Phase::Sweeping { step: 0 };
                        self.sweep_frame0 = self.frames.borrow().len();
                    } else {
                        self.finish(cx);
                    }
                }
                (None, false)
            }
            Phase::Sweeping { step } => {
                if step >= self.args.steps {
                    // About 500 ms for the last page reports to arrive.
                    self.phase = Phase::Settling {
                        until_tick: tick + 500 / self.args.period_ms.max(1),
                    };
                    (None, true)
                } else {
                    let (w, h) = sweep_size(step, self.args.steps);
                    self.phase = Phase::Sweeping { step: step + 1 };
                    (Some((w, h + TOP_BAR_HEIGHT)), true)
                }
            }
            Phase::Settling { until_tick } => {
                if tick >= until_tick {
                    self.summarize();
                    self.finish(cx);
                }
                (None, true)
            }
            Phase::Done => (None, false),
        }
    }

    fn summarize(&self) {
        let frames = self.frames.borrow();
        let sweep = &frames[self.sweep_frame0.min(frames.len())..];
        let period = lag::frame_period_ms(sweep);
        let (native, missed) = lag::native_lags(sweep);
        let resize_ms = lag::page_lags_ms(sweep, &self.pages, "resize");
        let raf_ms = lag::page_lags_ms(sweep, &self.pages, "raf");
        let in_frames = |v: &[f64]| -> Vec<f64> {
            period.map_or(Vec::new(), |p| v.iter().map(|x| x / p).collect())
        };
        let j = |v: Option<lag::Stats>| serde_json::to_string(&v).unwrap();
        report(
            "resize_lag",
            &format!(
                ",\"frames\":{},\"frame_period_ms\":{},\"native_lag_frames\":{},\"native_missed\":{},\
\"page_resize_ms\":{},\"page_raf_ms\":{},\"page_raf_frames\":{},\"sizes_never_reported\":{},\
\"page_reports\":{}",
                sweep.len(),
                serde_json::to_string(&period).unwrap(),
                j(lag::stats(&native)),
                missed,
                j(lag::stats(&resize_ms)),
                j(lag::stats(&raf_ms)),
                j(lag::stats(&in_frames(&raf_ms))),
                lag::sizes_never_reported(sweep, &self.pages),
                self.pages.len(),
            ),
        );
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        self.phase = Phase::Done;
        if let Some(island) = &self.island {
            report(
                "island_state",
                &format!(
                    ",\"frame_in_window\":{},\"top_bar_h\":{TOP_BAR_HEIGHT},\"navigations_denied\":{},\"foreign_messages\":{},\"bad_messages\":{}",
                    serde_json::to_string(&island.frame_in_window()).unwrap(),
                    island.navigations_denied.get(),
                    island.foreign_messages.get(),
                    self.bad_messages
                ),
            );
        }
        report("done", &ms(self.started));
        cx.quit();
    }
}

pub fn ms(started: Instant) -> String {
    format!(",\"ms\":{}", started.elapsed().as_millis())
}

impl Render for IslandApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        let at_ms = self.now_ms();
        self.native_now
            .set(self.island.as_ref().and_then(|i| i.native_size()));
        self.drain_inbox();

        let frames = self.frames.clone();
        let native_now = self.native_now.clone();
        let probe = canvas(
            move |bounds, _, _| {
                let s = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
                frames.borrow_mut().push(FrameSample {
                    at_ms,
                    island: s,
                    native: native_now.get(),
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();

        let status = match (&self.island, self.phase) {
            (None, _) => "ada açılamadı".to_string(),
            (Some(_), Phase::Loading) => "ada yükleniyor".into(),
            (Some(_), p) => format!("{p:?}"),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(
                // Native top bar (GPUI), never covered by the island.
                div()
                    .h(px(TOP_BAR_HEIGHT))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .bg(rgb(0x2a2c33))
                    .child(div().text_sm().child("Faustian · yerel üst çubuk"))
                    .child(div().text_xs().text_color(rgb(0xa0a4ad)).child(status)),
            )
            .child(
                div()
                    .flex_1()
                    .relative()
                    .bg(rgb(ISLAND_BG))
                    .children(self.island.as_ref().map(|i| i.view.clone()))
                    .child(probe),
            )
    }
}
