//! The spike window: a native GPUI top bar with the web island under it, plus the
//! hidden-mode driver that pings the bridge and sweeps the window size, or runs the
//! scripted bridge test (`--bridge-test`).

use std::{
    cell::{Cell, RefCell},
    io::Write as _,
    rc::Rc,
    time::Instant,
};

use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, canvas, div, px, rgb};
use s1_bridge::{
    assets,
    origin::{self, Platform},
    session::{Inbound, Policy, Session},
    test_run::{self, Action, BridgeTest, Input, OUTSIDE},
};
use s1_island::{
    Args, TOP_BAR_HEIGHT,
    lag::{self, FrameSample, PageSample, Size},
    page, sweep_size,
};
use serde_json::{Value, json};

use crate::{
    mac::{FramePump, Handler, Inbox, Incoming, Island, Spec},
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
    /// The probe page's bridge session.
    session: Session,
    /// Set with `--bridge-test`: the island shows the bridge test pages instead.
    /// Its input runs in the engine callbacks, so a message is handled when it arrives,
    /// not on the next timer tick.
    test: Option<Rc<RefCell<BridgeTest>>>,
    ping_ms: Vec<f64>,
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
        let spec = if args.bridge_test {
            Spec {
                start: test_run::start_url(),
                serve: assets::serve_bridge_test,
                allow: |url| test_run::navigation_allowed(url, Platform::Mac),
            }
        } else {
            Spec {
                start: origin::start_url(page::KIND, page::START),
                serve: page::serve,
                allow: page::allow,
            }
        };
        let test = args
            .bridge_test
            .then(|| Rc::new(RefCell::new(BridgeTest::new(Platform::Mac, Instant::now()))));
        let handler: Handler = match &test {
            Some(test) => {
                let test = test.clone();
                Rc::new(move |item| {
                    let input = match item {
                        Incoming::Message { from, raw, .. } => Input::Message { from, raw },
                        Incoming::NavigationDenied(url) => Input::NavigationDenied(url),
                        Incoming::NewWindowDenied(url) => Input::NewWindowDenied(url),
                    };
                    test.borrow_mut().input(input, Instant::now())
                })
            }
            None => {
                let inbox = inbox.clone();
                Rc::new(move |item| {
                    inbox.borrow_mut().push(item);
                    Vec::new()
                })
            }
        };
        let island = match Island::create(spec, handler, window, cx) {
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
            session: Session::new(Policy::new(page::KIND, &["probe"], false), Platform::Mac),
            test,
            ping_ms: Vec::new(),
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

    fn post(&self, script: &str) {
        if let Some(island) = &self.island {
            island.post(script);
        }
    }

    fn apply(&self, actions: Vec<Action>) {
        if let Some(island) = &self.island {
            island.apply(actions);
        }
    }

    fn send_ping(&mut self) {
        let ping = self.session.ping(Instant::now());
        self.post(&ping.to_page_script());
    }

    fn drain_inbox(&mut self) {
        let incoming = std::mem::take(&mut *self.inbox.borrow_mut());
        for item in incoming {
            let (at, from, raw) = match item {
                Incoming::Message { at, from, raw } => (at, from, raw),
                Incoming::NavigationDenied(url) => {
                    report("navigation_denied", &format!(",\"url\":{url:?}"));
                    continue;
                }
                Incoming::NewWindowDenied(url) => {
                    report("new_window_denied", &format!(",\"url\":{url:?}"));
                    continue;
                }
            };
            let got = self.session.receive(&from, &raw, at);
            if let Some(reply) = &got.reply {
                self.post(&reply.to_page_script());
            }
            let at_ms = at.duration_since(self.started).as_secs_f64() * 1000.0;
            match got.inbound {
                Inbound::Hello(_) => report("hello", &format!(",\"ms\":{at_ms:.1}")),
                Inbound::Ready(r) => {
                    report(
                        "ready",
                        &format!(",\"ms\":{at_ms:.1},\"painted_ms\":{}", r.painted_ms),
                    );
                    if self.phase == Phase::Loading {
                        self.phase = Phase::Pinging;
                        // The navigation rule must cancel this.
                        if let Some(island) = &self.island {
                            island.load_url(OUTSIDE);
                        }
                        self.send_ping();
                    }
                }
                Inbound::Pong { rtt, .. } => {
                    self.ping_ms.push(rtt.as_secs_f64() * 1000.0);
                    if self.ping_ms.len() < self.args.pings {
                        self.send_ping();
                    }
                }
                Inbound::App(env) => {
                    let b = env.b.unwrap_or(Value::Null);
                    match env.t.as_str() {
                        "probe.state" => report("state", &format!(",\"page\":{b}")),
                        "probe.resize" => {
                            match (b["w"].as_f64(), b["h"].as_f64(), b["kind"].as_str()) {
                                (Some(w), Some(h), Some(kind)) => self.pages.push(PageSample {
                                    at_ms,
                                    size: (w as f32, h as f32),
                                    kind: kind.into(),
                                }),
                                _ => self.bad_messages += 1,
                            }
                        }
                        _ => self.bad_messages += 1,
                    }
                }
                Inbound::Dropped(why) => {
                    self.bad_messages += 1;
                    report("bad_message", &format!(",\"why\":{}", json!(why)));
                }
                Inbound::Reply(_) => {}
            }
        }
    }

    /// `--bridge-test`: one tick of the scripted test; at the end, its report and the exit.
    /// NSApplication's terminate: always exits 0, so the code is set here, after the report
    /// is flushed.
    fn drive_test(&mut self) {
        let Some(test) = &self.test else { return };
        // The borrow ends before the engine is called.
        let (actions, report_json) = {
            let mut test = test.borrow_mut();
            let actions = test.tick(Instant::now());
            (actions, test.finished().map(|r| (json!(r), r.pass)))
        };
        self.apply(actions);
        if let Some((json, pass)) = report_json {
            let fields = json.to_string();
            report("bridge_test", &format!(",{}", &fields[1..fields.len() - 1]));
            report("done", &ms(self.started));
            let _ = std::io::stdout().flush();
            std::process::exit(if pass { 0 } else { 1 });
        }
    }

    /// Moves the driver along once per tick. Returns the window content size to apply this
    /// tick, if any, and whether a frame should be pumped.
    fn drive(&mut self, tick: u64, cx: &mut Context<Self>) -> (Option<Size>, bool) {
        if self.test.is_some() {
            self.drive_test();
            return (None, false);
        }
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
                    ",\"frame_in_window\":{},\"top_bar_h\":{TOP_BAR_HEIGHT},\"navigations_denied\":{},\"bad_messages\":{},\"bridge\":{}",
                    serde_json::to_string(&island.frame_in_window()).unwrap(),
                    island.navigations_denied.get(),
                    self.bad_messages,
                    json!(self.session.counts),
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
