//! The scene driver: a GPUI window with a native top bar, the islands in S3's pane grid, the
//! island manager deciding and the frame scheduler carrying its commands out, one scripted run.
//! Everything it learns goes to `<out>/report.json`; progress is one JSON object per line on
//! stdout.
//!
//! The scene (`chats-5` of plan/09, then what the manager must do around it):
//!
//! 1. `create`: chats 0–4 shown, chat 5 hidden (no web view), the shell shown.
//! 2. `chats5`: the five chats each stream one turn, then the state is held (`--steady-ms`)
//!    and the engine's memory is measured (`--sample-ms`).
//! 3. `dynamics`: two chats hidden (warm), chat 5 shown (created), a third hidden (the warm
//!    cap freezes the one hidden longest), all six shown again.
//! 4. `limits`: `ui.liveIslands` lowered to 3 (three shown chats are paused with a snapshot),
//!    a chat hidden, `ui.islandMemoryBudget` lowered to 128 MB (the warm one is frozen, then
//!    the breach is reported), out-of-range values refused, both back to the scene's (six live,
//!    the default budget).
//!
//! After each step (a checkpoint): the scheduler is idle, every live shown island drew its
//! page, the manager had a memory sample for each island it may freeze; then the host-truth
//! rules (`crate::truth`) and the manager's own check. Each phase ends with the watchdog's
//! verdict: no late frame with more than 16 ms of island work (UI-1.31).
//!
//! Island work runs from this async task between GPUI updates, never inside a render: wry's
//! WebView2 creation pumps the message loop and must not find GPUI's state borrowed. Frames are
//! marked from the root view's render, which asks for the next frame every time.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI32, Ordering},
    },
    time::{Duration, Instant},
};

use fa_islands::{
    Cmd, IslandId, IslandManager, Kind, Limits, State,
    limits::{LIVE_ISLANDS, MEMORY_BUDGET, MemLimits, Platform as LimitPlatform, WARM_MAX},
    sched::Scheduler,
    watchdog::{LongCall, MACHINE_CALLS_ALLOWED, Watchdog},
};
use gpui::{
    AnyElement, App, AppContext as _, AsyncApp, BackgroundExecutor, Bounds, Context, IntoElement,
    ParentElement as _, Render, Styled as _, TitlebarOptions, Window, WindowBounds, WindowOptions,
    div, px, rgb, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_bridge::origin::{self, Platform};
use s3_chats::{
    PhysRect, Serve,
    control::{Controller, Island, Kind as PageKind},
    hub::Feed,
    layout::{CHATS, Layout, TOP_BAR},
    mem,
    pages::{Pages, Serving},
};
use serde_json::{Value, json};

#[cfg(target_os = "linux")]
use crate::host_linux::Hosts;
#[cfg(windows)]
use crate::host_win::Hosts;
use crate::{
    args::Args,
    fault::{self, Fault},
    truth::{self, View, Views},
};

/// Island ids: chats 0 to 5, then the shell.
const SHELL: usize = CHATS;
const WINDOW: (f32, f32) = (1280.0, 760.0);
/// How often the driver looks for work between frames.
const TICK: Duration = Duration::from_millis(4);
/// The scheduler runs once per drawn frame; if no frame comes for this long, it runs anyway.
const NO_FRAME: Duration = Duration::from_millis(50);
/// The scene's `ui.liveIslands`: its six chats all live (the registry's default is 4).
const SCENE_LIVE: i64 = 6;
/// What one more island is assumed to cost before it is measured (`IslandManager::new`):
/// S3 measured ~56–66 MB per WebView2 chat island; WebKitGTK with one web process for all
/// islands grows by less per island.
const ESTIMATE_MB: u64 = if cfg!(windows) { 60 } else { 30 };
/// B14 (plan/03 §11) and its share for islands, as the report quotes them.
const B14: &str = "total 400 MB on R-mac, 500 MB elsewhere; islands 195 MB, hub 70 MB, mcp 25 MB";

static EXIT_CODE: AtomicI32 = AtomicI32::new(3);

pub(crate) fn emit(event: &str, mut fields: Value) {
    if let Some(map) = fields.as_object_mut() {
        map.insert("event".into(), event.into());
    }
    println!("{fields}");
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 10_000.0).round() / 10.0
}

fn mb(kb: u64) -> f64 {
    (kb as f64 / 102.4).round() / 10.0
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn limit_platform() -> LimitPlatform {
    LimitPlatform::current()
}

/// What the check "no frame over 16 ms from island work" says with its verdict. A frame is
/// over when it was late, more than 16 ms of it was island work and it would have been on
/// time without that work (`fa_islands::watchdog`). `late_anyway` are the late frames with
/// that much island work that the machine had made late already: counted here so that they
/// are seen, not judged (run 51920105899, x64 Windows: one frame of 89.9 ms with a 16.6 ms
/// `ipc` in it was the scene's only red check).
fn over_detail(report: &fa_islands::watchdog::Report) -> Value {
    json!({
        "frames_over": report.frames_over,
        "late_anyway": report.frames_late_anyway,
        "frames_late": report.frames_late,
        "worst_frame_island_ms": report.worst_frame_ms,
        "worst_call": report.worst_call,
        "over": report.over,
        "long_calls": report.long_calls,
        "machine_calls": report.machine_calls,
    })
}

/// The run's check on the calls the watchdog set down to the machine (a page's message the
/// machine stopped, told by the UI thread's CPU time, Windows): at most
/// [`MACHINE_CALLS_ALLOWED`] in the whole run, so that setting calls down is no quiet way past
/// the 16 ms check. Each of them is in the detail with both its times.
fn machine_check(count: u64, calls: &[LongCall]) -> (bool, Value) {
    (
        count <= MACHINE_CALLS_ALLOWED,
        json!({ "machine_calls": count, "allowed": MACHINE_CALLS_ALLOWED, "calls": calls }),
    )
}

/// The longest a frame may take while a web view is being made on another thread (Windows).
///
/// Why this is what is judged there, and not "no late frame while a web view is made": the
/// runners draw late frames by themselves. With the host that makes web views on their own
/// thread (run 51907996930), of the frames drawn during the seven creations at the start
/// 19 % (x64) and 30 % (arm64) were late, against 4 % and 5 % of the others; but in the
/// chats5 phase of the same run, with no creation at all, 9 % and 28 % were late. A late
/// frame there measures the runner, not the islands. What the blocking creation did was of
/// another size: it held one frame for 521 ms (x64) and 159 ms (arm64) (run 51898892264,
/// the scene's old host); with the new host the longest frame during a creation was 46.6 ms
/// and 33.4 ms. So the longest frame is judged, with room for a few missed refreshes, and
/// how often frames were late is in the check's detail, beside the other frames'.
const CREATION_FRAME_MS: u32 = 100;

type Snaps = Rc<RefCell<BTreeMap<usize, (PhysRect, bool)>>>;

/// What a host wants done at every frame of the window, and the elements it wants laid out
/// with their rectangles. Windows: the islands of `fa-island-host` follow elements in the
/// root view, and their inboxes are emptied once a frame. Linux has none.
type FrameHook = Rc<RefCell<Option<Box<dyn Fn() -> Vec<(PhysRect, AnyElement)>>>>>;

/// The root view: the top bar and the snapshots of frozen shown panes. Its render marks the
/// frame for the watchdog and asks for the next one.
struct Scene {
    wd: Rc<RefCell<Watchdog>>,
    frames: Rc<Cell<u64>>,
    /// Renders that found the watchdog borrowed (none expected: it is never held across a call).
    missed: Rc<Cell<u64>>,
    snaps: Snaps,
    scale: Rc<Cell<f32>>,
    hook: FrameHook,
}

impl Render for Scene {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        match self.wd.try_borrow_mut() {
            Ok(mut wd) => wd.frame_at(Instant::now()),
            Err(_) => self.missed.set(self.missed.get() + 1),
        }
        self.frames.set(self.frames.get() + 1);
        window.request_animation_frame();
        // After the frame's mark: what the host does here belongs to the next interval.
        let islands = self.hook.borrow().as_ref().map(|each| each());
        let scale = self.scale.get().max(0.1);
        let lp = move |v: i32| px(v as f32 / scale);
        let snaps: Vec<(usize, PhysRect, bool)> = self
            .snaps
            .borrow()
            .iter()
            .map(|(id, (r, paused))| (*id, *r, *paused))
            .collect();
        div()
            .size_full()
            .relative()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(
                div()
                    .h(px(TOP_BAR))
                    .flex()
                    .items_center()
                    .px_3()
                    .bg(rgb(0x2a2c33))
                    .child(div().text_sm().child("3d71k6 · ada yöneticisi, chats-5")),
            )
            .children(snaps.into_iter().map(move |(id, r, paused)| {
                div()
                    .absolute()
                    .left(lp(r.x))
                    .top(lp(r.y))
                    .w(lp(r.w))
                    .h(lp(r.h))
                    .bg(rgb(0x30323a))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .child(if paused {
                        format!("sohbet {id}: bellek için duraklatıldı")
                    } else {
                        format!("sohbet {id}: anlık görüntü")
                    })
            }))
            .children(
                islands
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |(r, island)| {
                        div()
                            .absolute()
                            .left(lp(r.x))
                            .top(lp(r.y))
                            .w(lp(r.w))
                            .h(lp(r.h))
                            .child(island)
                    }),
            )
    }
}

/// Carries the manager's commands out on the host. Every host call is bracketed for the
/// watchdog, which is never held across the call.
struct Exec {
    hosts: Hosts,
    ctl: Arc<Mutex<Controller>>,
    pages: Arc<Pages>,
    layout: Layout,
    platform: Platform,
    wd: Rc<RefCell<Watchdog>>,
    snaps: Snaps,
    /// The panes the user shows (the scene's own record, not the manager's).
    shown: RefCell<BTreeSet<usize>>,
    chat_items: usize,
    /// Chats created before: only the first creation gets a turn to stream.
    seen: RefCell<BTreeSet<usize>>,
    phase: Cell<&'static str>,
    counts: RefCell<BTreeMap<&'static str, u64>>,
}

impl Exec {
    fn call<R>(&self, name: &'static str, f: impl FnOnce() -> R) -> R {
        self.wd.borrow_mut().begin(name, Instant::now());
        let r = f();
        self.wd.borrow_mut().end(Instant::now());
        r
    }

    fn count(&self, what: &'static str) {
        *self.counts.borrow_mut().entry(what).or_default() += 1;
    }

    fn rect(&self, id: usize) -> PhysRect {
        if id == SHELL {
            self.layout.shell()
        } else {
            self.layout.chat(id)
        }
    }

    fn run(&self, cmd: Cmd) -> Duration {
        let start = Instant::now();
        let id = cmd.id().0 as usize;
        match cmd {
            Cmd::Create(_) => {
                let now = Instant::now();
                let kind = if id == SHELL {
                    PageKind::Shell
                } else {
                    PageKind::Chat
                };
                {
                    let mut ctl = self.ctl.lock().unwrap();
                    if id == SHELL {
                        let shell_origin = origin::origin("shell", self.platform);
                        let first = self
                            .pages
                            .shell_states(&shell_origin, now_ms())
                            .into_iter()
                            .take(1)
                            .collect();
                        ctl.add(SHELL, kind, None, first, now);
                    } else {
                        let prefix = format!("s{id}");
                        let seed = 1000 + id as u64;
                        let mut feed =
                            Feed::new(self.pages.chat_meta(id), seed, &prefix, self.chat_items);
                        if self.seen.borrow_mut().insert(id) {
                            feed = feed.with_stream(seed, &prefix, 1);
                        }
                        ctl.add(id, kind, Some(feed), vec![], now);
                    }
                }
                // The bridge's one origin function decides the URL (s1-bridge `origin.rs`).
                let url = origin::start_url(kind.name(), "/index.html");
                self.count("create");
                self.call("create", || self.hosts.create(id, url, self.rect(id)));
                if fault::on(Fault::CreationHolds) {
                    // Outside the call: this is the UI thread held while the web view is
                    // made, not the host's own work.
                    std::thread::sleep(Duration::from_millis(300));
                }
            }
            Cmd::SetVisible(_, visible) => {
                self.call("set_visible", || self.hosts.set_visible(id, visible))
            }
            Cmd::SetMemoryLow(_, low) => {
                if self.call("set_memory_low", || self.hosts.set_memory_low(id, low)) {
                    self.count("memory_level_set");
                }
            }
            Cmd::Visibility(_, state) => {
                let script = self
                    .ctl
                    .lock()
                    .unwrap()
                    .event("sys.visibility", json!({ "state": state.word() }));
                self.count("sys.visibility");
                self.call("post", || self.hosts.post(id, script));
            }
            // The freeze cache is 8vqsp0's; this scene draws a plain pane instead.
            Cmd::Snapshot(_) => self.count("snapshot"),
            Cmd::Destroy(_) => {
                if fault::on(Fault::NoFreeze) && !self.shown.borrow().contains(&id) {
                    self.count("destroy_kept_by_fault");
                } else {
                    self.count("destroy");
                    self.call("destroy", || self.hosts.destroy(id));
                    self.ctl.lock().unwrap().remove(id);
                }
            }
            Cmd::ShowSnapshot(_, paused) => {
                self.snaps.borrow_mut().insert(id, (self.rect(id), paused));
            }
            Cmd::HideSnapshot(_) => {
                self.snaps.borrow_mut().remove(&id);
            }
        }
        start.elapsed()
    }

    /// The page of `id` drew since its web view was made (chat: its chat; shell: its scripts ran).
    fn drew(&self, id: usize) -> bool {
        let ctl = self.ctl.lock().unwrap();
        ctl.islands.get(&id).is_some_and(|i: &Island| {
            if id == SHELL {
                i.times.loaded.is_some()
            } else {
                i.times.rendered.is_some()
            }
        })
    }
}

struct Driver {
    x: Exec,
    mgr: IslandManager,
    sched: Scheduler,
    reg: MemLimits,
    exec: BackgroundExecutor,
    frames: Rc<Cell<u64>>,
    missed: Rc<Cell<u64>>,
    frame_seen: u64,
    sched_at: Instant,
    sample_every: Duration,
    steady: Duration,
    next_sample: Instant,
    samples_taken: u64,
    last_engine_kb: Option<u64>,
    samples: Vec<Value>,
    checks: Vec<Value>,
    phases: Vec<Value>,
    phase_began: Instant,
    /// The calls set down to the machine in every phase so far: how many, and which.
    machine_calls: u64,
    machine_list: Vec<LongCall>,
    checkpoints: Vec<Value>,
    began: Instant,
}

impl Driver {
    fn check(&mut self, name: impl Into<String>, pass: bool, detail: Value) {
        let name = name.into();
        emit(
            "check",
            json!({ "name": name, "pass": pass, "detail": detail }),
        );
        self.checks
            .push(json!({ "name": name, "pass": pass, "detail": detail }));
    }

    fn limits(&self) -> Limits {
        Limits::read(&self.reg, limit_platform()).expect("the registry refuses bad values")
    }

    /// The limits the manager gets: the registry's, unless a fault says otherwise.
    fn apply_limits(&mut self) {
        let mut l = self.limits();
        if fault::on(Fault::CapIgnored) {
            l.live = 16;
        }
        if fault::on(Fault::BudgetBlind) {
            l.budget_kb = 4096 * 1024;
        }
        self.mgr.set_limits(l, Instant::now());
        self.sched.push(self.mgr.take_cmds());
    }

    fn open(&mut self, id: usize, kind: Kind, visible: bool) {
        if visible {
            self.x.shown.borrow_mut().insert(id);
        }
        self.mgr
            .open(IslandId(id as u32), kind, visible, Instant::now());
        self.sched.push(self.mgr.take_cmds());
    }

    fn show(&mut self, id: usize) {
        self.x.shown.borrow_mut().insert(id);
        self.mgr.show(IslandId(id as u32), Instant::now());
        self.sched.push(self.mgr.take_cmds());
    }

    fn hide(&mut self, id: usize) {
        self.x.shown.borrow_mut().remove(&id);
        self.mgr.hide(IslandId(id as u32), Instant::now());
        self.sched.push(self.mgr.take_cmds());
    }

    /// One turn of the loop: streamed updates, snapshots the new pages replace, the manager's
    /// clock, one scheduler frame per drawn frame, a memory sample when due.
    async fn step(&mut self) {
        let now = Instant::now();
        let due = self.x.ctl.lock().unwrap().tick(now);
        for (id, script) in due {
            self.x.count("chat.update");
            let slow = fault::on(Fault::SlowIsland)
                && self.x.phase.get() == "chats5"
                && self.x.counts.borrow()["chat.update"].is_multiple_of(10);
            self.x.call("post", || {
                self.x.hosts.post(id, script);
                if slow {
                    std::thread::sleep(Duration::from_millis(30));
                }
            });
        }
        let drawn: Vec<usize> = self
            .x
            .snaps
            .borrow()
            .keys()
            .copied()
            .filter(|id| self.mgr.state(IslandId(*id as u32)) == Some(State::Live))
            .collect();
        for id in drawn {
            if self.x.drew(id) {
                self.x.snaps.borrow_mut().remove(&id);
            }
        }
        self.mgr.tick(now);
        self.sched.push(self.mgr.take_cmds());
        let frame = self.frames.get();
        if !self.sched.is_idle()
            && (frame != self.frame_seen || now.duration_since(self.sched_at) >= NO_FRAME)
        {
            self.frame_seen = frame;
            self.sched_at = now;
            let x = &self.x;
            self.sched.frame(|cmd| x.run(cmd));
        }
        if now >= self.next_sample {
            self.next_sample = now + self.sample_every;
            self.sample().await;
        }
        self.exec.timer(TICK).await;
    }

    async fn sample(&mut self) {
        let s = self.exec.spawn(async { mem::sample() }).await;
        let (engine, total) = (s.engine_kb(), s.total_kb());
        self.mgr.memory(engine, &[], Instant::now());
        self.sched.push(self.mgr.take_cmds());
        self.samples_taken += 1;
        self.last_engine_kb = Some(engine);
        let st = self.mgr.status();
        self.samples.push(json!({
            "t_ms": self.began.elapsed().as_millis() as u64, "phase": self.x.phase.get(),
            "engine_mb": mb(engine), "total_mb": mb(total), "app_mb": mb(s.role_kb(mem::Role::App)),
            "web_processes": s.count(mem::Role::Web),
            "live": st.live, "warm": st.warm, "frozen": st.frozen, "paused": st.paused,
            "over_budget": st.over_budget.is_some(),
        }));
    }

    async fn until(&mut self, limit: Duration, done: impl Fn(&Driver) -> bool) -> bool {
        let end = Instant::now() + limit;
        loop {
            if done(self) {
                return true;
            }
            if Instant::now() >= end {
                return false;
            }
            self.step().await;
        }
    }

    async fn hold(&mut self, d: Duration) {
        let end = Instant::now() + d;
        self.until(d + Duration::from_secs(5), |_| Instant::now() >= end)
            .await;
    }

    /// Every live shown island drew its page.
    fn all_drawn(&self) -> bool {
        let shown: Vec<usize> = self.x.shown.borrow().iter().copied().collect();
        shown
            .into_iter()
            .all(|id| self.mgr.state(IslandId(id as u32)) != Some(State::Live) || self.x.drew(id))
    }

    fn views(&self) -> Result<Views, String> {
        Ok(self
            .x
            .hosts
            .views()?
            .into_iter()
            .map(|(id, visible)| {
                (
                    id,
                    View {
                        chat: id != SHELL,
                        visible,
                    },
                )
            })
            .collect())
    }

    async fn checkpoint(&mut self, name: &str) -> Views {
        let drawn = self
            .until(Duration::from_secs(90), |d| {
                d.sched.is_idle() && d.all_drawn()
            })
            .await;
        // The manager freezes one island per memory sample: give it a sample for each one it
        // may still freeze, then one more to see the result.
        let need = self.samples_taken + WARM_MAX as u64 + 2;
        // A frozen island's web view goes after its page saved or FREEZE_GRACE.
        self.until(Duration::from_secs(60), |d| {
            truth::settled(d.sched.is_idle(), d.samples_taken, need, d.mgr.freezing())
        })
        .await;
        let views = match self.views() {
            Ok(v) => v,
            Err(e) => {
                self.check(format!("{name}: the host answered"), false, json!(e));
                return Views::new();
            }
        };
        let limits = self.limits();
        let st = self.mgr.status();
        let shown = self.x.shown.borrow().clone();
        let snaps: BTreeSet<usize> = self.x.snaps.borrow().keys().copied().collect();
        let panes: BTreeSet<usize> = (0..=SHELL).collect();
        let detail = |r: Result<String, String>| -> (bool, Value) {
            match r {
                Ok(t) => (true, json!(t)),
                Err(t) => (false, json!(t)),
            }
        };
        self.check(
            format!("{name}: every live shown island drew its page"),
            drawn,
            json!({ "shown": shown }),
        );
        let (p, d) = detail(truth::live_cap(&views, limits.live));
        self.check(
            format!("{name}: shown chat web views ≤ ui.liveIslands"),
            p,
            d,
        );
        let (p, d) = detail(truth::warm_cap(&views));
        self.check(format!("{name}: hidden web views ≤ 2"), p, d);
        let (p, d) = detail(truth::budget(
            &views,
            self.last_engine_kb,
            limits.budget_kb,
            st.over_budget.is_some(),
        ));
        self.check(
            format!("{name}: the budget holds or its breach is reported"),
            p,
            d,
        );
        let (p, d) = detail(truth::panes(&views, &shown, &snaps, &panes));
        self.check(
            format!("{name}: every shown pane shows its page or its snapshot"),
            p,
            d,
        );
        let own = self.mgr.check();
        self.check(
            format!("{name}: the manager's own rules hold"),
            own.is_ok(),
            json!(own.err()),
        );
        let views_json: BTreeMap<String, Value> = views
            .iter()
            .map(|(id, v)| (id.to_string(), json!({ "visible": v.visible })))
            .collect();
        self.checkpoints.push(json!({
            "name": name, "t_ms": self.began.elapsed().as_millis() as u64,
            "registry": { "live": limits.live, "budget_mb": limits.budget_kb / 1024 },
            "manager": st, "host_views": views_json, "shown": shown, "snapshots": snaps,
            "engine_mb": self.last_engine_kb.map(mb),
        }));
        views
    }

    /// Ends the running phase with the watchdog's verdict and starts `next` ("" for none).
    fn phase(&mut self, next: &'static str) {
        let report = self.x.wd.replace(Watchdog::default()).report();
        self.machine_calls += report.machine_calls;
        self.machine_list
            .extend(report.long_calls.iter().filter(|l| l.machine).cloned());
        let prev = self.x.phase.replace(next);
        let took = self.phase_began.elapsed();
        self.phase_began = Instant::now();
        if prev.is_empty() {
            return;
        }
        // A frame at least every 100 ms on average: the frame marks really happen.
        let enough = report.frames as f64 >= took.as_secs_f64() * 10.0;
        self.check(
            format!("{prev}: frames were drawn and marked"),
            enough && self.missed.get() == 0,
            json!({ "frames": report.frames, "ms": ms(took), "marks_missed": self.missed.get() }),
        );
        self.check(
            format!("{prev}: no frame over 16 ms from island work"),
            report.frames_over == 0,
            over_detail(&report),
        );
        // Windows, where the host waits for web views that are made on another thread: the
        // longest frame drawn during such a wait.
        if cfg!(windows) {
            let share = |late: u64, frames: u64| {
                (frames > 0).then(|| (late as f64 * 1000.0 / frames as f64).round() / 10.0)
            };
            self.check(
                format!("{prev}: no frame over {CREATION_FRAME_MS} ms while an island was being made"),
                report.waited.max_ms <= CREATION_FRAME_MS as f64,
                // Reported, not judged: how often frames were late during a creation and
                // otherwise (see `CREATION_FRAME_MS`).
                json!({ "while_made": report.waited, "otherwise": report.otherwise,
                        "late_percent_while_made": share(report.waited.late, report.waited.frames),
                        "late_percent_otherwise": share(report.otherwise.late, report.otherwise.frames) }),
            );
        }
        self.phases
            .push(json!({ "phase": prev, "ms": ms(took), "watchdog": report }));
    }

    async fn scene(&mut self) -> Result<Value, String> {
        let reg_err = |e: fa_islands::LimitError| format!("{e:?}");

        self.phase("create");
        let began = Instant::now();
        for i in 0..CHATS {
            self.open(i, Kind::Chat, i < 5);
        }
        self.open(SHELL, Kind::Shell, true);
        self.checkpoint("after creation").await;
        let created_ms = ms(began.elapsed());

        self.phase("chats5");
        {
            let now = Instant::now();
            let mut ctl = self.x.ctl.lock().unwrap();
            for c in 0..5 {
                if let Some(feed) = ctl.islands.get_mut(&c).and_then(|i| i.feed.as_mut()) {
                    feed.start(now);
                }
            }
        }
        let streamed = self
            .until(Duration::from_secs(120), |d| {
                let ctl = d.x.ctl.lock().unwrap();
                (0..5).all(|c| {
                    ctl.islands
                        .get(&c)
                        .and_then(|i| i.feed.as_ref())
                        .is_some_and(Feed::finished)
                })
            })
            .await;
        self.check(
            "chats-5: the five chats streamed their turn",
            streamed,
            json!(null),
        );
        self.hold(self.steady).await;
        self.checkpoint("chats-5 steady").await;

        self.phase("dynamics");
        self.hide(3);
        self.hide(4);
        self.checkpoint("two chats hidden").await;
        self.show(5);
        self.checkpoint("chat 5 shown").await;
        self.hide(2);
        self.checkpoint("a third chat hidden").await;
        self.show(3);
        self.show(4);
        self.show(2);
        self.checkpoint("six chats shown").await;

        self.phase("limits");
        self.reg.set(LIVE_ISLANDS.key, 3).map_err(reg_err)?;
        self.apply_limits();
        let views = self.checkpoint("ui.liveIslands lowered to 3").await;
        let paused: Vec<usize> = self
            .x
            .snaps
            .borrow()
            .iter()
            .filter(|(_, (_, p))| *p)
            .map(|(id, _)| *id)
            .collect();
        self.check(
            "ui.liveIslands 3: three shown chats stay live, the other three are paused with a snapshot",
            truth::visible_chats(&views) == 3 && paused.len() == 3,
            json!({ "shown_chat_views": truth::visible_chats(&views), "paused": paused }),
        );
        self.hide(4);
        self.checkpoint("a chat hidden under the lowered cap").await;
        self.reg.set(MEMORY_BUDGET.key, 128).map_err(reg_err)?;
        self.apply_limits();
        self.checkpoint("ui.islandMemoryBudget lowered to 128 MB")
            .await;
        let refused = [
            (LIVE_ISLANDS.key, 0),
            (LIVE_ISLANDS.key, 17),
            (MEMORY_BUDGET.key, 127),
            (MEMORY_BUDGET.key, 4097),
        ]
        .into_iter()
        .filter(|(k, v)| self.reg.set(k, *v).is_err())
        .count();
        let kept = self.limits();
        self.check(
            "out-of-range registry values are refused and the limits stay",
            refused == 4 && kept.live == 3 && kept.budget_kb == 128 * 1024,
            json!({ "refused": refused, "live": kept.live, "budget_mb": kept.budget_kb / 1024 }),
        );
        self.reg
            .set(LIVE_ISLANDS.key, SCENE_LIVE)
            .map_err(reg_err)?;
        self.reg.reset(MEMORY_BUDGET.key);
        self.apply_limits();
        self.show(4);
        let views = self.checkpoint("limits back to the scene's").await;
        self.check(
            "the scene's limits again: the six shown chats are live",
            truth::visible_chats(&views) == 6,
            json!({ "shown_chat_views": truth::visible_chats(&views) }),
        );
        self.phase("");
        let (few, detail) = machine_check(self.machine_calls, &self.machine_list);
        self.check(
            format!("at most {MACHINE_CALLS_ALLOWED} calls set down to the machine"),
            few,
            detail,
        );

        let errors = self.x.hosts.errors_now();
        self.check(
            "every web view was created",
            errors.is_empty(),
            json!(errors),
        );
        let mut why: BTreeMap<String, u64> = BTreeMap::new();
        for t in self.mgr.transitions() {
            let key = format!(
                "{:?}->{:?} ({:?})",
                t.from.map_or("none".to_string(), |s| format!("{s:?}")),
                t.to,
                t.why
            )
            .replace('"', "");
            *why.entry(key).or_default() += 1;
        }
        Ok(json!({
            "created_ms": created_ms,
            "estimate_mb": ESTIMATE_MB,
            "default_limits": { "live": LIVE_ISLANDS.default,
                                "budget_mb": fa_islands::limits::default_budget_mb(limit_platform()) },
            "b14": B14,
            "phases": self.phases, "checkpoints": self.checkpoints, "samples": self.samples,
            "host_calls": *self.x.counts.borrow(), "transitions": why,
        }))
    }
}

#[cfg(target_os = "linux")]
fn application() -> gpui::Application {
    // Islands are X11 child windows: on a Wayland session the app runs through XWayland.
    gpui_platform::linux(gpui::WindowingModes::X11)
}

#[cfg(windows)]
fn application() -> gpui::Application {
    gpui_platform::application()
}

#[cfg(target_os = "linux")]
fn hosts(
    window: &Window,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    _pages: Arc<Pages>,
    _wd: Rc<RefCell<Watchdog>>,
    _hook: &FrameHook,
) -> Result<Hosts, String> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xcb(h)) => Hosts::new(h.window.get(), ctl, serve),
        other => Err(format!("not an X11 window: {other:?}")),
    }
}

#[cfg(windows)]
fn hosts(
    window: &Window,
    ctl: Arc<Mutex<Controller>>,
    _serve: Serve,
    pages: Arc<Pages>,
    wd: Rc<RefCell<Watchdog>>,
    hook: &FrameHook,
) -> Result<Hosts, String> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => {
            let hosts = Hosts::new(h.hwnd, ctl, pages, wd)?;
            *hook.borrow_mut() = Some(hosts.frame_hook());
            Ok(hosts)
        }
        other => Err(format!("not a Win32 window: {other:?}")),
    }
}

/// Runs the scene and returns the process exit code: 0 every check passed, 1 a check failed,
/// 3 it could not run.
pub fn run(args: Args) -> i32 {
    #[cfg(feature = "test-hooks")]
    if let Some(f) = args.mutate {
        fault::set(f);
        eprintln!("islands-e2e: fault on purpose: {}", f.name());
    }
    let pages = match Pages::load(&args.pages, args.strings.as_deref()) {
        Ok(pages) => Arc::new(pages),
        Err(e) => {
            eprintln!("islands-e2e: {e}");
            return 3;
        }
    };
    if let Err(e) = std::fs::create_dir_all(&args.out) {
        eprintln!("islands-e2e: cannot create {}: {e}", args.out.display());
        return 3;
    }
    let platform = Platform::current();
    // Every origin comes from s1-bridge's one function (plan/13 "ada kaynak adresi
    // .localhost": `https://faustian-island.<kind>.localhost` on WebView2).
    let mut controller = Controller::new(platform);
    controller.verbose = args.verbose;
    let ctl = Arc::new(Mutex::new(controller));
    let serve: Serve = {
        let pages = pages.clone();
        Arc::new(move |url: &str| -> http::Response<Cow<'static, [u8]>> {
            pages.respond(url, platform, Serving::Plan)
        })
    };
    let started = Instant::now();
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(WINDOW.0), px(WINDOW.1)), cx);
        let wd = Rc::new(RefCell::new(Watchdog::default()));
        let frames = Rc::new(Cell::new(0));
        let missed = Rc::new(Cell::new(0));
        let snaps: Snaps = Rc::default();
        let scale = Rc::new(Cell::new(1.0));
        let hook: FrameHook = Rc::default();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Faustian ada yöneticisi denemesi".into()),
                ..Default::default()
            }),
            show: true,
            focus: false,
            // A window that is never active must not have its frames deferred (#166's review):
            // the watchdog needs every frame.
            inactive_frame_interval: None,
            low_power_frame_interval: None,
            thermal_frame_interval: None,
            ..Default::default()
        };
        let scene = {
            let (wd, frames, missed, snaps, scale, hook) = (
                wd.clone(),
                frames.clone(),
                missed.clone(),
                snaps.clone(),
                scale.clone(),
                hook.clone(),
            );
            move |_window: &mut Window, cx: &mut App| {
                cx.new(|_| Scene {
                    wd,
                    frames,
                    missed,
                    snaps,
                    scale,
                    hook,
                })
            }
        };
        let opened = cx.open_window(options, scene);
        let exit_after = args.exit_after;
        cx.spawn(async move |cx: &mut AsyncApp| {
            cx.background_executor().timer(exit_after).await;
            emit(
                "timeout_quit",
                json!({ "ms": exit_after.as_millis() as u64 }),
            );
            std::process::exit(3);
        })
        .detach();
        cx.spawn(async move |cx: &mut AsyncApp| {
            let made = match opened.await {
                Ok(window) => window
                    .update(cx, |_, window, _| {
                        let viewport = window.viewport_size();
                        let layout = Layout {
                            width: viewport.width.into(),
                            height: viewport.height.into(),
                            scale: window.scale_factor(),
                        };
                        hosts(
                            window,
                            ctl.clone(),
                            serve.clone(),
                            pages.clone(),
                            wd.clone(),
                            &hook,
                        )
                        .map(|h| (h, layout))
                    })
                    .map_err(|e| e.to_string())
                    .and_then(|r| r),
                Err(e) => Err(format!("window did not open: {e}")),
            };
            let (hosts, layout) = match made {
                Ok(made) => made,
                Err(e) => {
                    emit("error", json!({ "msg": e }));
                    cx.update(|cx| cx.quit());
                    return;
                }
            };
            scale.set(layout.scale);
            emit(
                "window",
                json!({ "width": layout.width, "height": layout.height, "scale": layout.scale }),
            );
            let reg = scene_registry();
            let limits =
                Limits::read(&reg, limit_platform()).expect("the scene's limits are in range");
            let now = Instant::now();
            let mut driver = Driver {
                x: Exec {
                    hosts,
                    ctl,
                    pages: pages.clone(),
                    layout,
                    platform,
                    wd,
                    snaps,
                    shown: RefCell::default(),
                    chat_items: args.chat_items,
                    seen: RefCell::default(),
                    phase: Cell::new(""),
                    counts: RefCell::default(),
                },
                mgr: IslandManager::new(limits, ESTIMATE_MB * 1024),
                sched: Scheduler::default(),
                reg,
                exec: cx.background_executor().clone(),
                frames,
                missed,
                frame_seen: 0,
                sched_at: now,
                sample_every: args.sample,
                steady: args.steady,
                next_sample: now,
                samples_taken: 0,
                last_engine_kb: None,
                samples: Vec::new(),
                checks: Vec::new(),
                phases: Vec::new(),
                phase_began: now,
                machine_calls: 0,
                machine_list: Vec::new(),
                checkpoints: Vec::new(),
                began: now,
            };
            driver.apply_limits();
            let result = driver.scene().await;
            let (data, error) = match result {
                Ok(data) => (data, None),
                Err(e) => (Value::Null, Some(e)),
            };
            if let Some(e) = &error {
                driver.check("the scene ran to its end", false, json!(e));
            }
            let pass = !driver.checks.is_empty() && driver.checks.iter().all(|c| c["pass"] == true);
            let closed = driver.x.hosts.close_all();
            let report = json!({
                "scene": "chats-5",
                "pass": pass,
                "target": format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
                "platform": platform.as_str(),
                "webkit_compositing_disabled": std::env::var("WEBKIT_DISABLE_COMPOSITING_MODE").is_ok_and(|v| v == "1"),
                "mutation": args.mutate.map(Fault::name),
                "window": { "width": layout.width, "height": layout.height, "scale": layout.scale },
                "chat_items": args.chat_items,
                "steady_ms": args.steady.as_millis() as u64,
                "sample_ms": args.sample.as_millis() as u64,
                "ran_ms": started.elapsed().as_millis() as u64,
                "islands_closed": closed,
                "checks": driver.checks,
                "data": data,
            });
            let path = args.out.join("report.json");
            if let Err(e) = std::fs::write(&path, format!("{report:#}\n")) {
                eprintln!("islands-e2e: cannot write {}: {e}", path.display());
            }
            emit("report", json!({ "pass": pass, "path": path }));
            EXIT_CODE.store(if pass { 0 } else { 1 }, Ordering::SeqCst);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
    EXIT_CODE.load(Ordering::SeqCst)
}

/// The registry the scene starts from: the defaults, but `ui.liveIslands` [`SCENE_LIVE`] so
/// its six chats are all live (the registry's default is 4).
fn scene_registry() -> MemLimits {
    let mut reg = MemLimits::default();
    reg.set(LIVE_ISLANDS.key, SCENE_LIVE)
        .expect("the scene's cap is in range");
    reg
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scene shows six chats and checks that all six are live: it starts with
    /// `ui.liveIslands` at six, above the registry's default, and the memory budget as given.
    #[test]
    fn the_scene_keeps_its_six_chats_live_over_the_default_cap() {
        let default = Limits::read(&MemLimits::default(), limit_platform()).unwrap();
        let scene = Limits::read(&scene_registry(), limit_platform()).unwrap();
        assert!(default.live < 6, "{default:?}");
        assert_eq!(scene.live, 6);
        assert_eq!(scene.budget_kb, default.budget_kb);
    }

    /// The 16 ms check's detail says how many late frames the machine had made late
    /// already, beside the ones that are over: a stall of the runner is seen, not judged.
    #[test]
    fn the_frame_checks_detail_counts_the_frames_that_were_late_anyway() {
        let t0 = Instant::now();
        let at = |micros: u64| t0 + Duration::from_micros(micros);
        let mut wd = Watchdog::default();
        wd.frame_at(t0);
        wd.begin("ipc", at(60_000));
        wd.end(at(76_600));
        wd.frame_at(at(89_900));
        let stalled = over_detail(&wd.report());
        assert_eq!(
            (&stalled["frames_over"], &stalled["late_anyway"]),
            (&json!(0), &json!(1)),
            "{stalled}"
        );
        wd.begin("post", at(90_000));
        wd.end(at(120_000));
        wd.frame_at(at(135_900));
        let slow = over_detail(&wd.report());
        assert_eq!(
            (&slow["frames_over"], &slow["late_anyway"]),
            (&json!(1), &json!(1)),
            "{slow}"
        );
        assert_eq!(slow["over"][0]["calls"][0][0], "post");
        // A message handler the machine stopped (its CPU time given): listed with both times
        // and counted, and the frame is not over.
        wd.begin("ipc", at(136_000));
        let long = wd.end_cpu(at(232_900), Some(Duration::from_millis(7)));
        wd.frame_at(at(233_600));
        let stopped = over_detail(&wd.report());
        assert_eq!(stopped["frames_over"], json!(1), "{stopped}");
        assert_eq!(stopped["machine_calls"], json!(1));
        // After the stalled 16.6 ms `ipc` (no CPU time: `null`) and the 30 ms post.
        let long_calls = &stopped["long_calls"];
        assert_eq!(long_calls[0]["cpu_ms"], Value::Null);
        assert_eq!(long_calls[2]["wall_ms"], json!(96.9));
        assert_eq!(long_calls[2]["cpu_ms"], json!(7.0));
        // The run is red past three such calls.
        let calls = vec![long.unwrap(); 4];
        assert!(machine_check(3, &calls[..3]).0);
        let (pass, detail) = machine_check(4, &calls);
        assert!(!pass);
        assert_eq!(detail["calls"].as_array().map(Vec::len), Some(4));
    }

    /// The app gives a host the bridge's start URL and hands the page's messages to S3's
    /// controller. Both must mean the same origin on every OS: on WebView2
    /// `https://faustian-island.<kind>.localhost` (plan/13), where the controller used to
    /// take a suffix of its own.
    #[test]
    fn the_start_url_is_on_the_origin_the_controller_accepts() {
        for platform in [Platform::Win, Platform::Linux, Platform::Mac] {
            let mut ctl = Controller::new(platform);
            for (id, kind) in [(0, PageKind::Chat), (1, PageKind::Shell)] {
                let start = origin::start_url_on(kind.name(), "/index.html", platform);
                assert_eq!(ctl.start_url(kind, "/index.html"), start);
                // wry turns the start URL into the engine's URL on WebView2 only.
                let engine = match platform {
                    Platform::Win => {
                        start.replacen("faustian-island://", "https://faustian-island.", 1)
                    }
                    Platform::Mac | Platform::Linux => start.clone(),
                };
                ctl.add(id, kind, None, vec![], Instant::now());
                assert!(ctl.navigation_allowed(id, &engine), "{engine}");
                assert!(engine.starts_with(&ctl.origin(kind)), "{engine}");
            }
        }
        // This OS's start URL, the one `apply` gives the host, is the controller's.
        assert_eq!(
            origin::start_url("chat", "/index.html"),
            Controller::new(Platform::current()).start_url(PageKind::Chat, "/index.html")
        );
        assert_eq!(
            Controller::new(Platform::Win).origin(PageKind::Chat),
            "https://faustian-island.chat.localhost"
        );
    }
}
