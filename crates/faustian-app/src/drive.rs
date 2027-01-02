//! The test driver in the app (`t01-driver`, plan/10 §2.4): with the cargo feature
//! `automation` and `--automation ADDR --automation-home DIR`, the app connects to a test
//! runner on loopback and answers its calls. Nothing comes to the front: the window is hidden,
//! native clicks enter through GPUI's `Window::dispatch_event`, island calls run as scripts in
//! the page. A build without the feature has none of it (the functions below do nothing, and
//! `--automation` is refused). On macOS the hidden window is drawn by hand (the host's
//! `Pump`); on Linux and Windows a hidden run shows its window without the focus
//! (`child::run`: for CI runners and Xvfb, not for a desk), so it draws itself and is only
//! asked for its next frame.
//!
//! Calls: `query`, `tree`, `events`, `wait_for` (an app event: each `report` line is one; or an
//! element's text or presence), `click` (a tagged native element), `island.query`,
//! `island.click`, `island.type`, `island.eval` (a synchronous function body), `island.wait_for`
//! (a selector whose text contains `text`, or `until`: a function body whose value, once it is
//! not null, false or undefined, is the answer; a MutationObserver in the page answers through
//! the bridge's `test.event`, and while it waits the driver asks the page to look again every
//! 250 ms (`LOOK_AGAIN`): on macOS and Windows runners a hidden or unfocused page's observer was seen
//! not to wake for a change a test's script made, and each time asks how it stands too: one
//! unanswered at its deadline fails `island_timeout` saying whether the page went silent ("the
//! page did not answer in time", with its last answer's age) or answered while what the call
//! waits for did not come (with how many looks it answered, whether it still has its wait,
//! whether it is shown and focused, and what the selector matches); with
//! `until_event: {event, after}` it ends
//! too, answered `{"event": …}`, once the app says that event after `after`: a wait for what the
//! page has that the app may make needless, as a place said again), `island.snapshot` (the web view's picture of an island,
//! as PNG), `close` (the window, as its close button), `quit`, `menu.items` and `menu.run` (the
//! menu bar; Düzen's items on macOS down the window's responder chain), `clipboard.read`,
//! `clipboard.write` (macOS's pasteboard). The island calls take
//! `island: "shell" | "chat"`; without it they go to the chat once one is open. On every system
//! one to an island that is there but not drawn (the chat behind another place of the rail, a
//! pane the layout leaves out) is answered at once with the error `hidden`, and
//! `island.hidden` says whether one is: a hidden web view may never answer (WebView2's). The
//! app's own messages to such an island go as they always do. The rule is the driver's, the
//! wait is the harness's: the driver never waits for an island to be drawn; a test's harness
//! asks `island.hidden` until it is (20 s at most, no sleep), and asks a call answered `hidden`
//! again, as the driver ran nothing.

#[cfg(feature = "automation")]
pub use on::*;

#[cfg(not(feature = "automation"))]
pub use off::*;

#[cfg(not(feature = "automation"))]
mod off {
    use crate::window::AppWindow;
    use faustian_app::Args;
    use gpui::{AnyElement, AsyncWindowContext, Div, WeakEntity, WindowOptions};
    use s1_bridge::envelope::Envelope;

    pub fn start(args: &Args) -> Result<(), String> {
        match args.automation {
            Some(_) => Err("this build has no driver (cargo feature `automation`)".into()),
            None => Ok(()),
        }
    }
    pub fn active() -> bool {
        false
    }
    pub fn window_options(_: &mut WindowOptions) {}
    pub fn emit(_: &str, _: &serde_json::Value) {}
    pub fn tag(el: Div, _: String, _: &str) -> Div {
        el
    }
    pub fn frame_end() -> Option<AnyElement> {
        None
    }
    pub fn on_page(_: &Envelope) -> bool {
        false
    }
    pub fn tick(_: &WeakEntity<AppWindow>, _: &mut AsyncWindowContext) -> bool {
        false
    }
}

#[cfg(feature = "automation")]
mod on {
    use std::{
        cell::RefCell,
        collections::{HashMap, HashSet},
        net::SocketAddr,
        path::PathBuf,
        sync::{Arc, Mutex, mpsc},
        time::{Duration, Instant},
    };

    use crate::window::AppWindow;
    #[cfg(target_os = "macos")]
    use fa_island_host::mac::Pump;
    use faustian_app::{Args, TOP_BAR_HEIGHT};
    use gpui::{
        AnyElement, AsyncWindowContext, Bounds, Div, IntoElement, Modifiers, MouseButton,
        MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, PlatformInput, Styled,
        WeakEntity, WindowOptions, canvas, point, px,
    };
    use s1_bridge::envelope::Envelope;
    use serde_json::{Value, json};
    use t01_driver::{
        conn,
        core::Core,
        proto::{Cond, Node, Request, Response},
    };

    /// A call's deadline when it gives none.
    const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

    /// `window.activate`'s refusal: the window would come to the front of a desk.
    const REFUSED_ACTIVATE: &str = "window.activate: only on a CI runner that allows it \
        (CI=true and FAUSTIAN_TEST_MAY_ACTIVATE=1, not macOS); a test window never comes to \
        the front of a desk";

    /// Whether `window.activate` may make the window the active one: on a CI runner (GitHub
    /// sets `CI=true`) whose workflow allows it, and never on macOS, where tests stay hidden.
    fn may_activate() -> bool {
        may_activate_with(
            std::env::var("CI").ok().as_deref(),
            std::env::var("FAUSTIAN_TEST_MAY_ACTIVATE").ok().as_deref(),
        )
    }

    pub(super) fn may_activate_with(ci: Option<&str>, allowed: Option<&str>) -> bool {
        !cfg!(target_os = "macos") && ci == Some("true") && allowed == Some("1")
    }

    /// How often a page that waits (`island.wait_for`, a click or typing whose element is out of
    /// view) is asked to look again, besides its MutationObserver and `resize`.
    pub const LOOK_AGAIN: Duration = Duration::from_millis(250);

    /// What a page runs when the hidden window resized its web view (macOS: [`resized`]): the
    /// steps of a page's resize that macOS 15's WebKit runs only in a frame, which a window
    /// that is never shown does not get. Its elements are laid out again from their style (a
    /// sheet of the driver's takes the body out of the layout for a moment and gives it back:
    /// a style change alone is not taken there, nor a new `100vh`; a sheet is no change to the
    /// page's elements, which a page's own observer would see), with the focus, the caret and
    /// every scrolled box where they were, then `resize` comes as it would. A page still loading
    /// does it once it has loaded.
    #[cfg(target_os = "macos")]
    const RESIZED_JS: &str = "(() => { const run = () => { const b = document.body; if (!b) return; \
        const focused = document.activeElement; \
        let caret = null; try { if (focused && typeof focused.selectionStart === 'number') \
          caret = [focused.selectionStart, focused.selectionEnd, focused.selectionDirection]; } catch (e) {} \
        const scrolled = [...document.querySelectorAll('*')].filter((e) => e.scrollTop || e.scrollLeft) \
          .map((e) => [e, e.scrollTop, e.scrollLeft]); \
        const at = [window.scrollX, window.scrollY]; \
        const off = new CSSStyleSheet(); off.replaceSync('body { display: none !important; }'); \
        const sheets = [...document.adoptedStyleSheets]; \
        document.adoptedStyleSheets = [...sheets, off]; void b.offsetWidth; \
        document.adoptedStyleSheets = sheets; void b.offsetWidth; \
        for (const [e, top, left] of scrolled) { e.scrollTop = top; e.scrollLeft = left; } \
        window.scrollTo(at[0], at[1]); \
        if (focused && focused !== document.activeElement && focused.focus) { \
          focused.focus({ preventScroll: true }); \
          if (caret) try { focused.setSelectionRange(caret[0], caret[1], caret[2]); } catch (e) {} } \
        window.dispatchEvent(new Event('resize')); }; \
        if (document.readyState === 'complete') run(); \
        else window.addEventListener('load', run, { once: true }); })();";

    /// After a hand-drawn frame: each web view the frame gave another size than the last runs
    /// [`RESIZED_JS`], and so does one seen the first time: a new web view (a chat shown again
    /// gets one) may have laid its page out at the size it was made with, before this frame.
    /// A web view gone has its size dropped, so a new one at its address is seen the first time.
    #[cfg(target_os = "macos")]
    fn resized(w: &AppWindow) {
        let islands = w.islands_for_driver();
        let live: Vec<usize> = islands.iter().map(|i| i.view_id()).collect();
        with(|d| d.sizes.retain(|id, _| live.contains(id)));
        for island in islands {
            let size = island.size();
            let before = with(|d| d.sizes.insert(island.view_id(), size)).flatten();
            if before != Some(size) {
                island.post(RESIZED_JS);
            }
        }
    }

    /// The page script that looks again for call `re` (a no-op where it does not wait).
    fn look_again(re: u64) -> String {
        format!(
            "(() => {{ const f = window.__faAgain && window.__faAgain.get({re}); if (f) f(); }})();"
        )
    }

    /// What the driver heard from the page while an island call was open, for the error of one
    /// that ends unanswered: "the page did not answer" (it went silent) is told apart from "the
    /// page answered, what the call waits for did not come" (a wait whose condition never held).
    struct Look {
        /// The call's island (`None`: the one in front) and the selector it waits for, if any.
        island: Option<String>,
        selector: Option<String>,
        at: Instant,
        /// The page's answers to the call's [`pulse`]s, and the pulses sent.
        heard: u32,
        asked: u32,
        last_heard: Option<Instant>,
        /// The last pulse's answer: the page's state as it waited.
        last: Value,
    }

    /// A page whose last answer is older than this at a call's deadline counts as silent: it
    /// is asked every [`LOOK_AGAIN`] while it waits.
    const SILENT: Duration = Duration::from_secs(2);

    /// The page script that says how call `re` waits ([`Look`]): whether the page still has its
    /// wait, whether it is shown and focused, and what its selector matches now.
    fn pulse(re: u64, selector: Option<&str>) -> String {
        let sel = json!(selector);
        format!(
            "(() => {{ const w = window.__faAgain; let m = null; \
               try {{ const sel = {sel}; if (sel) {{ const all = document.querySelectorAll(sel); \
                 m = {{n: all.length, first: all[0] ? all[0].outerHTML.slice(0, 200) : null}}; }} }} \
               catch (e) {{ m = String(e); }} \
               return JSON.stringify({{pulse: {re}, wait: !!(w && w.has({re})), \
                 shown: document.visibilityState, focused: document.hasFocus(), m}}); }})()"
        )
    }

    enum Msg {
        Req(Request),
        Closed,
    }

    /// A page's answer to a script: the call, and the script's result (a JSON text).
    type Answers = Arc<Mutex<Vec<(u64, String)>>>;

    struct Drive {
        core: Core,
        outbox: Option<conn::Outbox>,
        rx: mpsc::Receiver<Msg>,
        /// Every open call's deadline.
        deadlines: HashMap<u64, Instant>,
        /// Island calls in flight (the page answers them, not the core).
        island: HashSet<u64>,
        /// The island calls whose page waits (it answered `pending`), and when it is next asked
        /// to look again ([`LOOK_AGAIN`]).
        waiting: HashMap<u64, Instant>,
        /// The scripts of the `island.wait_for` calls in flight, with their island, to run
        /// again when the page's answer is empty: WebView2's word for a script that did not run
        /// to its end, as when the page under it goes while it loads. A wait only reads, so it
        /// is asked again until its deadline.
        waits: HashMap<u64, (Option<String>, String)>,
        /// The waits whose script is to run again, and when ([`LOOK_AGAIN`] after it was cut).
        rerun: HashMap<u64, Instant>,
        /// The `island.wait_for` calls that an app event ends too: its name, and after which seq.
        until_event: HashMap<u64, (String, u64)>,
        /// What the page said while each island call was open ([`Look`]).
        looks: HashMap<u64, Look>,
        answers: Answers,
        /// The pages' answers to [`pulse`]s, kept apart: an empty one is no cut-off wait.
        pulses: Answers,
        #[cfg(target_os = "macos")]
        pump: Option<Pump>,
        /// Each web view's size after the last hand-drawn frame, by its id ([`resized`]).
        #[cfg(target_os = "macos")]
        sizes: HashMap<usize, (f64, f64)>,
    }

    thread_local! {
        static DRIVE: RefCell<Option<Drive>> = const { RefCell::new(None) };
    }

    fn with<R>(f: impl FnOnce(&mut Drive) -> R) -> Option<R> {
        DRIVE.with(|d| d.borrow_mut().as_mut().map(f))
    }

    /// Checks the scratch homes, takes the runner's one-time token and connects (before any
    /// window exists: a refused run draws nothing).
    pub fn start(args: &Args) -> Result<(), String> {
        let Some(addr) = &args.automation else {
            return Ok(());
        };
        let home = args
            .automation_home
            .as_ref()
            .ok_or("--automation needs --automation-home")?;
        let addr: SocketAddr = addr
            .parse()
            .map_err(|e| format!("--automation {addr}: {e}"))?;
        let mut real = conn::real_homes();
        real.extend(std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".faustian-preview")));
        // The app's own data root must be a scratch one too: never a real home.
        let data = std::env::var_os("FAUSTIAN_HOME")
            .map(PathBuf::from)
            .ok_or("--automation needs a scratch FAUSTIAN_HOME")?;
        if real.contains(&data) {
            return Err("--automation: FAUSTIAN_HOME is a real home".into());
        }
        let token = conn::check_home(home, &real)?;
        let runner = conn::take_runner_token(home)?;
        let (tx, rx) = mpsc::channel();
        let closed = tx.clone();
        let target = conn::Target {
            addr,
            home: home.clone(),
        };
        let outbox = conn::connect(
            &target,
            &token,
            &runner,
            move |r| {
                let _ = tx.send(Msg::Req(r));
                faustian_app::wake::wake();
            },
            move || {
                let _ = closed.send(Msg::Closed);
                faustian_app::wake::wake();
            },
        )
        .map_err(|e| format!("driver: {e}"))?;
        DRIVE.with(|d| {
            *d.borrow_mut() = Some(Drive {
                core: Core::new(),
                outbox: Some(outbox),
                rx,
                deadlines: HashMap::new(),
                island: HashSet::new(),
                waiting: HashMap::new(),
                waits: HashMap::new(),
                rerun: HashMap::new(),
                until_event: HashMap::new(),
                looks: HashMap::new(),
                answers: Answers::default(),
                pulses: Answers::default(),
                #[cfg(target_os = "macos")]
                pump: None,
                #[cfg(target_os = "macos")]
                sizes: HashMap::new(),
            })
        });
        Ok(())
    }

    pub fn active() -> bool {
        with(|_| ()).is_some()
    }

    /// GPUI paces an inactive window (a hidden one always is) to one frame per 33 ms, and does
    /// the same in Low Power Mode or under heat; under the driver waits wake on frames.
    pub fn window_options(o: &mut WindowOptions) {
        if active() {
            o.inactive_frame_interval = None;
            o.low_power_frame_interval = None;
            o.thermal_frame_interval = None;
        }
    }

    /// An app event (each `report` line): wakes the waits on it.
    pub fn emit(name: &str, data: &Value) {
        with(|d| {
            d.core.emit(name, data.clone(), Instant::now());
            if let Some(e) = d.core.events().last().cloned() {
                let ended: Vec<u64> = d
                    .until_event
                    .iter()
                    .filter(|(_, (n, after))| *n == e.name && e.seq > *after)
                    .map(|(re, _)| *re)
                    .collect();
                for re in ended {
                    d.end_by_event(re, json!(e));
                }
            }
            d.flush();
        });
    }

    /// Records `el` in each drawn frame under `test_id`, with its bounds.
    pub fn tag(el: Div, test_id: String, text: &str) -> Div {
        if !active() {
            return el;
        }
        let text = text.to_string();
        el.relative().child(
            canvas(
                move |b: Bounds<Pixels>, _, _| {
                    with(|d| {
                        d.core.record(Node {
                            test_id,
                            role: "button".into(),
                            text,
                            bounds: [
                                b.origin.x.into(),
                                b.origin.y.into(),
                                b.size.width.into(),
                                b.size.height.into(),
                            ],
                            focused: false,
                            enabled: true,
                        })
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }

    /// The root's last child: its prepaint comes after every tagged element's, so it ends the
    /// frame (the waits on elements are checked).
    pub fn frame_end() -> Option<AnyElement> {
        active().then(|| {
            canvas(
                |_, _, _| {
                    with(|d| {
                        d.core.end_frame(Instant::now());
                        d.flush();
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
            .into_any_element()
        })
    }

    /// A page message for the driver (`test.event` of an `island.wait_for`, or of a click or
    /// typing that waited for its element to be in view: `act`, its answer): true if taken.
    pub fn on_page(env: &Envelope) -> bool {
        if env.t != "test.event" {
            return false;
        }
        let b = env.b.clone().unwrap_or(Value::Null);
        if let Some(re) = b["wait"].as_u64() {
            let answer = match b.get("act") {
                Some(act) => act.to_string(),
                None => json!({"done": b}).to_string(),
            };
            with(|d| {
                d.answer_island(re, answer);
                d.flush();
            });
        }
        true
    }

    /// After each window tick: the runner's calls, the page's answers, the deadlines, then a
    /// frame (a hidden window gets none by itself). True while a call waits for something (a
    /// deadline is set): the window ticks often then.
    pub fn tick(this: &WeakEntity<AppWindow>, cx: &mut AsyncWindowContext) -> bool {
        let Some(msgs) = with(|d| d.rx.try_iter().collect::<Vec<_>>()) else {
            return false;
        };
        #[cfg(target_os = "macos")]
        if with(|d| d.pump.is_none()) == Some(true) {
            let pump = cx.update(|window, _| Pump::new(window)).ok().flatten();
            with(|d| d.pump = pump);
        }
        for msg in msgs {
            match msg {
                Msg::Req(req) => call(req, this, cx),
                Msg::Closed => {
                    faustian_app::errln!("faustian-app: the test runner went away");
                    let _ = cx.update(|_, cx| cx.quit());
                    return false;
                }
            }
        }
        let now = Instant::now();
        with(|d| {
            let answers = std::mem::take(&mut *d.answers.lock().unwrap());
            for (re, text) in answers {
                d.answer_island(re, text);
            }
            let pulses = std::mem::take(&mut *d.pulses.lock().unwrap());
            for (re, text) in pulses {
                d.pulse_answer(re, &text);
            }
            let due: Vec<u64> = d
                .deadlines
                .iter()
                .filter(|(_, at)| **at <= now)
                .map(|(re, _)| *re)
                .collect();
            for re in due {
                d.deadlines.remove(&re);
                d.waiting.remove(&re);
                d.waits.remove(&re);
                d.rerun.remove(&re);
                d.until_event.remove(&re);
                if d.island.remove(&re) {
                    let msg = d.looks.get(&re).map_or_else(
                        || "the page did not answer in time".to_string(),
                        |l| unanswered(l, now),
                    );
                    d.send(Response::err(re, "island_timeout", msg));
                } else {
                    d.core.expire(re, now);
                }
            }
            d.flush();
        });
        // The pages that wait are asked to look again (each script the page runs is a task, so
        // an observer's late callback runs then too).
        let again: Vec<u64> = with(|d| {
            let due: Vec<u64> = d
                .waiting
                .iter()
                .filter(|(_, at)| **at <= now)
                .map(|(re, _)| *re)
                .collect();
            for re in &due {
                d.waiting.insert(*re, now + LOOK_AGAIN);
            }
            due
        })
        .unwrap_or_default();
        // The waits whose script the page cut off run it again.
        let rerun: Vec<(u64, Option<String>, String, Answers)> = with(|d| {
            let due: Vec<u64> = d
                .rerun
                .iter()
                .filter(|(_, at)| **at <= now)
                .map(|(re, _)| *re)
                .collect();
            due.into_iter()
                .filter_map(|re| {
                    d.rerun.remove(&re);
                    let (island, js) = d.waits.get(&re)?.clone();
                    Some((re, island, js, d.answers.clone()))
                })
                .collect()
        })
        .unwrap_or_default();
        for (re, name, js, answers) in rerun {
            let _ = this.update(cx, |w, _| {
                if let Some(island) = w.island_named(name.as_deref()) {
                    island.read(&js, move |v| {
                        answers.lock().unwrap().push((re, v));
                        faustian_app::wake::wake();
                    });
                }
            });
        }
        if !again.is_empty() {
            let pulses: Vec<(u64, Option<String>, String, Answers)> = with(|d| {
                again
                    .iter()
                    .filter_map(|re| {
                        let l = d.looks.get_mut(re)?;
                        l.asked += 1;
                        let js = pulse(*re, l.selector.as_deref());
                        Some((*re, l.island.clone(), js, d.pulses.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
            let _ = this.update(cx, |w, _| {
                for island in ["shell", "chat"]
                    .into_iter()
                    .filter_map(|n| w.island_named(Some(n)))
                {
                    for re in &again {
                        island.post(&look_again(*re));
                    }
                }
                for (re, name, js, answers) in pulses {
                    if let Some(island) = w.island_named(name.as_deref()) {
                        island.read(&js, move |v| {
                            answers.lock().unwrap().push((re, v));
                            faustian_app::wake::wake();
                        });
                    }
                }
            });
        }
        // Outside any borrow: drawing runs the tag canvases, which borrow the driver.
        #[cfg(target_os = "macos")]
        {
            let pump = with(|d| d.pump.take()).flatten();
            if let Some(p) = pump {
                p.draw();
                with(|d| d.pump = Some(p));
                let _ = this.update(cx, |w, _| resized(w));
            }
        }
        // Linux and Windows: the window is shown there (`child::run`), so it draws itself;
        // it is only asked for its next frame.
        #[cfg(not(target_os = "macos"))]
        let _ = cx.update(|window, _| window.refresh());
        with(|d| !d.deadlines.is_empty()).unwrap_or(false)
    }

    /// A Düzen action sent down the window's responder chain (`menu.run`), outside any GPUI
    /// update: the web view that takes it may call back into the window.
    #[cfg(target_os = "macos")]
    fn edit_action(re: u64, action: &str, cx: &mut AsyncWindowContext) -> Response {
        let chain = cx
            .update(|window, _| fa_island_host::mac::Responders::new(window))
            .ok()
            .flatten();
        match chain.map(|c| c.perform(action)) {
            Some(Ok((taken, first))) => Response::ok(
                re,
                json!({"system": action, "taken": taken, "first_responder": first}),
            ),
            Some(Err(e)) => Response::err(re, "bad_request", e),
            None => Response::err(re, "gone", "the window has no AppKit view".to_string()),
        }
    }
    #[cfg(not(target_os = "macos"))]
    fn edit_action(re: u64, action: &str, _: &mut AsyncWindowContext) -> Response {
        Response::err(
            re,
            "unsupported",
            format!("{action}: on this system the page takes the key itself; the menu has none"),
        )
    }

    /// The `clipboard.*` calls.
    #[cfg(target_os = "macos")]
    fn clipboard(re: u64, m: &str, p: &Value) -> Response {
        use crate::mac::pasteboard;
        match m {
            "clipboard.read" => {
                let (text, change) = pasteboard::read();
                Response::ok(re, json!({"text": text, "change": change}))
            }
            _ => {
                let written = pasteboard::write(p["text"].as_str().unwrap_or_default());
                Response::ok(
                    re,
                    json!({"written": written, "change": pasteboard::read().1}),
                )
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    fn clipboard(re: u64, m: &str, _: &Value) -> Response {
        Response::err(re, "unsupported", format!("{m}: macOS only"))
    }

    fn call(req: Request, this: &WeakEntity<AppWindow>, cx: &mut AsyncWindowContext) {
        let Request { id: re, m, p } = req;
        let timeout = p["timeout_ms"]
            .as_u64()
            .map_or(DEFAULT_TIMEOUT, Duration::from_millis);
        // A call to an island that is there but not drawn (`AppWindow::island_hidden`) is
        // answered at once, the same on every system: a hidden web view may never answer one
        // (WebView2's hidden page, its `CapturePreview`). A test shows the island first.
        if matches!(
            m.as_str(),
            "island.query"
                | "island.click"
                | "island.type"
                | "island.eval"
                | "island.wait_for"
                | "island.snapshot"
        ) {
            let name = p["island"]
                .as_str()
                .or((m == "island.snapshot").then_some("shell"));
            if matches!(this.update(cx, |w, _| w.island_hidden(name)), Ok(true)) {
                let msg = format!("{m}: the {} island is not drawn", name.unwrap_or("chat"));
                with(|d| d.send(Response::err(re, "hidden", msg)));
                return;
            }
        }
        let _ = match m.as_str() {
            // Whether the island `{island}` is there but not drawn, at once: a test waits for
            // one to be drawn before it calls its page.
            "island.hidden" => {
                let hidden = this
                    .update(cx, |w, _| w.island_hidden(p["island"].as_str()))
                    .unwrap_or(false);
                with(|d| d.send(Response::ok(re, json!(hidden))))
            }
            "query" => with(|d| {
                let nodes = d.core.query(&p);
                d.send(Response::ok(re, json!(nodes)));
            }),
            "tree" => with(|d| {
                let r = json!({"frame": d.core.frame(), "nodes": d.core.nodes()});
                d.send(Response::ok(re, r));
            }),
            "events" => with(|d| {
                let after = p["after"].as_u64().unwrap_or(0);
                let ev: Vec<_> = d.core.events().filter(|e| e.seq > after).cloned().collect();
                d.send(Response::ok(re, json!(ev)));
            }),
            "wait_for" => with(
                |d| match serde_json::from_value::<Cond>(p["cond"].clone()) {
                    Ok(cond) => {
                        if d.core.wait(re, cond, Instant::now()) {
                            d.deadlines.insert(re, Instant::now() + timeout);
                        }
                        d.flush();
                    }
                    Err(e) => d.send(Response::err(re, "bad_request", e.to_string())),
                },
            ),
            // A key as GPUI dispatches a typed one, to what has GPUI's focus (a stop of the top
            // bar; a page's keys are pressed in the page): `{keys: "enter"}`, GPUI's keystroke
            // text. The answer says whether something took it.
            "key" => {
                // (GPUI's parser wants a 'static text; a test's few keys are left allocated.)
                let keys: &'static str = Box::leak(p["keys"].as_str().unwrap_or_default().into());
                let key = gpui::Keystroke::parse(keys).map_err(|e| e.to_string());
                let sent = match key {
                    Ok(key) => cx
                        .update(|window, cx| window.dispatch_keystroke(key, cx))
                        .map_err(|e| ("gone", e.to_string())),
                    Err(e) => Err(("bad_request", e)),
                };
                with(|d| {
                    d.send(match sent {
                        Ok(taken) => Response::ok(re, json!({"taken": taken})),
                        Err((code, msg)) => Response::err(re, code, msg),
                    })
                })
            }
            "click" => {
                let r = click(p["test_id"].as_str().unwrap_or_default(), cx);
                with(|d| {
                    d.send(match r {
                        Ok(v) => Response::ok(re, v),
                        Err((code, msg)) => Response::err(re, code, msg),
                    })
                })
            }
            "island.query" | "island.click" | "island.type" | "island.eval" | "island.wait_for" => {
                let Some(answers) = with(|d| {
                    d.island.insert(re);
                    d.deadlines.insert(re, Instant::now() + timeout);
                    let selector = (p["until"].is_null())
                        .then(|| p["selector"].as_str().map(str::to_string))
                        .flatten();
                    d.looks.insert(
                        re,
                        Look {
                            island: p["island"].as_str().map(str::to_string),
                            selector,
                            at: Instant::now(),
                            heard: 0,
                            asked: 0,
                            last_heard: None,
                            last: Value::Null,
                        },
                    );
                    d.answers.clone()
                }) else {
                    return;
                };
                let js = script(&m, &p, re);
                if m == "island.wait_for" {
                    let island = p["island"].as_str().map(str::to_string);
                    with(|d| d.waits.insert(re, (island, js.clone())));
                    if let Some(event) = p["until_event"]["event"].as_str() {
                        let after = p["until_event"]["after"].as_u64().unwrap_or(0);
                        // Said already: answered at once, the page asked nothing.
                        let said = with(|d| {
                            let e = d
                                .core
                                .events()
                                .find(|e| e.name == event && e.seq > after)
                                .cloned();
                            match e {
                                Some(e) => {
                                    d.end_by_event(re, json!(e));
                                    true
                                }
                                None => {
                                    d.until_event.insert(re, (event.to_string(), after));
                                    false
                                }
                            }
                        });
                        if said == Some(true) {
                            return;
                        }
                    }
                }
                // "island": "shell" | "chat" names one; without it, the one in front.
                let sent = this.update(cx, |w, _| match w.island_named(p["island"].as_str()) {
                    Some(island) => {
                        island.read(&js, move |v| {
                            answers.lock().unwrap().push((re, v));
                            faustian_app::wake::wake();
                        });
                        true
                    }
                    None => false,
                });
                if !matches!(sent, Ok(true)) {
                    with(|d| d.answer_island(re, json!({"err": "no island"}).to_string()));
                }
                Some(())
            }
            // A picture of one island (`shell`, `chat` or `side`) as its web view draws it,
            // written as PNG to `path`; the answer has its pixel size and, for a chat, where it
            // is drawn.
            "island.snapshot" => {
                let Some(answers) = with(|d| {
                    d.island.insert(re);
                    d.deadlines.insert(re, Instant::now() + timeout);
                    d.answers.clone()
                }) else {
                    return;
                };
                let name = p["island"].as_str().unwrap_or("shell").to_string();
                let path = PathBuf::from(p["path"].as_str().unwrap_or_default());
                let sent = this.update(cx, |w, _| {
                    let place = match name.as_str() {
                        "side" => w.side_place(0).map(Some),
                        n if n.starts_with("side:") => n["side:".len()..]
                            .parse::<usize>()
                            .ok()
                            .and_then(|n| w.side_place(n.checked_sub(1)?))
                            .map(Some),
                        _ => w.chat_place(),
                    };
                    let Some(island) = w.island_named(Some(&name)) else {
                        return false;
                    };
                    island.snapshot(move |png| {
                        let answer = png
                            .and_then(|png| {
                                std::fs::write(&path, &png).map_err(|e| e.to_string())?;
                                let size = |at: usize| {
                                    png.get(at..at + 4)
                                        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                                };
                                Ok(json!({"ok": {
                                    "path": path, "w": size(16), "h": size(20), "place": place,
                                }}))
                            })
                            .unwrap_or_else(|e| json!({ "err": e }));
                        answers.lock().unwrap().push((re, answer.to_string()));
                        faustian_app::wake::wake();
                    });
                    true
                });
                if !matches!(sent, Ok(true)) {
                    with(|d| d.answer_island(re, json!({"err": "no such island"}).to_string()));
                }
                Some(())
            }
            // As the close button: the window tells the hub, then the app ends.
            "close" => {
                with(|d| {
                    d.send(Response::ok(re, json!({})));
                    if let Some(o) = d.outbox.take() {
                        o.close();
                    }
                });
                let _ = this.update_in(cx, |w, window, _| w.close(window));
                Some(())
            }
            // The window's content size in points, for how the pages lay out in a narrow
            // window (h5mf9j). The window is resized as it is: a hidden one stays hidden.
            "window.resize" => {
                let side = |k: &str| gpui::px(p[k].as_f64().unwrap_or(0.0) as f32);
                let (w, h) = (side("w"), side("h"));
                let done = this.update_in(cx, |_, window, _| window.resize(gpui::size(w, h)));
                with(|d| {
                    d.send(match done {
                        Ok(()) => Response::ok(re, json!({})),
                        Err(e) => Response::err(re, "window", e.to_string()),
                    })
                })
            }
            // The chat island frozen (its page saves its draft, its web view goes) and made
            // again; the app's `chat_frozen` / `chat_ready` events say when each is done.
            "chat.freeze" | "chat.thaw" => {
                let done = this.update_in(cx, |w, window, cx| match m.as_str() {
                    "chat.freeze" => w.freeze_chat(),
                    _ => w.thaw_chat(window, cx),
                });
                with(|d| {
                    d.send(match done {
                        Ok(true) => Response::ok(re, json!({})),
                        _ => Response::err(re, "no_chat", format!("{m}: no chat in that state")),
                    })
                })
            }
            // The pages drawn `{zoom}` times their CSS size, as the text size will set it
            // (`AppWindow::set_zoom`): out of 0.5–3 it is refused.
            "window.zoom" => {
                let zoom = p["zoom"].as_f64().filter(|z| (0.5..=3.0).contains(z));
                let done = zoom.map(|z| this.update(cx, |w, cx| w.set_zoom(z, cx)));
                with(|d| {
                    d.send(match done {
                        Some(Ok(())) => Response::ok(re, json!({})),
                        Some(Err(_)) => Response::err(re, "no_window", "window.zoom: no window"),
                        None => Response::err(re, "bad_zoom", "window.zoom: zoom is 0.5–3"),
                    })
                })
            }
            // An island limit (`{key, value}`: `ui.liveIslands`, `ui.islandMemoryBudget`) set as
            // the limit registry will (not written yet, 0zx3k0): out of range it is refused.
            "limits.set" => {
                let key = p["key"].as_str().unwrap_or_default().to_string();
                let value = p["value"].as_i64().unwrap_or(-1);
                let done = this.update(cx, |w, _| w.set_limit(&key, value));
                with(|d| {
                    d.send(match done {
                        Ok(Ok(())) => Response::ok(re, json!({})),
                        Ok(Err(e)) => Response::err(re, "bad_limit", e),
                        Err(_) => Response::err(re, "no_window", "limits.set: no window"),
                    })
                })
            }
            // A new chat with the defaults on `{account}` (the first account when none is
            // named), as ⌘J starts one: the top bar has no account buttons to click.
            "chat.start" => {
                let account = p["account"].as_str().map(str::to_string);
                let done = this.update(cx, |w, _| w.drive_start_chat(account));
                with(|d| {
                    d.send(match done {
                        Ok(account) => Response::ok(re, json!({ "account": account })),
                        Err(e) => Response::err(re, "gone", e.to_string()),
                    })
                })
            }
            // The folder the system's picker would give after "Klasör seç…" (no panel opens
            // under the driver): `{path}`, or no path for a closed picker.
            "folder.pick" => {
                let path = p["path"].as_str().map(str::to_string);
                let done = this.update(cx, |w, _| w.folder_picked(path));
                with(|d| {
                    d.send(match done {
                        Ok(()) => Response::ok(re, json!({})),
                        Err(e) => Response::err(re, "gone", e.to_string()),
                    })
                })
            }
            // The files the system's picker would give after the chat page's "+" (no panel
            // opens under the driver): `{paths}`, none for a closed picker.
            "files.pick" => {
                let paths = p["paths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect();
                let done = this.update(cx, |w, _| w.files_picked(paths));
                with(|d| {
                    d.send(match done {
                        Ok(()) => Response::ok(re, json!({})),
                        Err(e) => Response::err(re, "gone", e.to_string()),
                    })
                })
            }
            // Files dropped on one island (`island` "shell" or "chat") at `x`, `y` of its page,
            // without a mouse: what the engine's drag handler does on a drop
            // (`Island::drop_for_test`). `{taken}`: the host took it (macOS and Linux; on
            // Windows the page reads a drop itself and this takes nothing).
            "island.drop" => {
                let paths = p["paths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(PathBuf::from))
                    .collect();
                let at = |k: &str| {
                    p[k].as_i64()
                        .and_then(|v| i32::try_from(v).ok())
                        .unwrap_or(0)
                };
                let (x, y) = (at("x"), at("y"));
                let name = p["island"].as_str().unwrap_or("chat").to_string();
                let done = this.update(cx, |w, _| {
                    w.island_named(Some(&name))
                        .map(|island| island.drop_for_test(paths, x, y))
                });
                with(|d| {
                    d.send(match done {
                        Ok(Some(taken)) => Response::ok(re, json!({ "taken": taken })),
                        Ok(None) => Response::err(re, "no_island", format!("no island {name}")),
                        Err(e) => Response::err(re, "gone", e.to_string()),
                    })
                })
            }
            // The window made the active one for real, as a click on it does: for a test whose
            // keys come from the OS (h5mf9j, UI-S1.7). Refused but on a CI runner that allows
            // it ([`may_activate`]): on a desk it would bring a test window to the front.
            "window.activate" => {
                let done = if may_activate() {
                    this.update_in(cx, |_, window, _| window.activate_window())
                        .map_err(|e| ("window", e.to_string()))
                } else {
                    Err(("refused", REFUSED_ACTIVATE.to_string()))
                };
                with(|d| {
                    d.send(match done {
                        Ok(()) => Response::ok(re, json!({})),
                        Err((code, e)) => Response::err(re, code, e),
                    })
                })
            }
            // As if the window became the active one (a hidden window never does).
            "window.activated" => {
                let done = this.update(cx, |w, _| w.activated());
                with(|d| {
                    d.send(match done {
                        Ok(()) => Response::ok(re, json!({})),
                        Err(e) => Response::err(re, "gone", e.to_string()),
                    })
                })
            }
            // Where the window is: x, y, w, h in screen points, and whether it fills the screen.
            // The window's own frame (GPUI's scene: the native top bar and the islands'
            // background) drawn offscreen into a PNG at `{path}`, as GPUI's visual tests do: no
            // screen capture and no permission for one, and the window need not be shown. The
            // islands are WKWebViews over it, taken by `island.snapshot`.
            "window.render" => {
                let path = p["path"].as_str().map(std::path::PathBuf::from);
                let drawn = cx.update(|window, _| window.render_to_image());
                let saved = match (path, drawn) {
                    (None, _) => Err(("bad_args", "window.render needs a path".to_string())),
                    (_, Err(e)) => Err(("gone", e.to_string())),
                    (_, Ok(Err(e))) => Err(("failed", e.to_string())),
                    (Some(path), Ok(Ok(img))) => {
                        let (w, h) = img.dimensions();
                        img.save(&path)
                            .map(|()| (w, h))
                            .map_err(|e| ("failed", e.to_string()))
                    }
                };
                with(|d| {
                    d.send(match saved {
                        Ok((w, h)) => Response::ok(re, json!({"w": w, "h": h})),
                        Err((code, msg)) => Response::err(re, code, msg),
                    })
                })
            }
            "window.place" => {
                let place = cx.update(|window, cx| {
                    (
                        crate::window::place_of(window),
                        crate::window::screen_of(window, cx),
                    )
                });
                with(|d| {
                    d.send(match place {
                        Ok((p, screen)) => Response::ok(
                            re,
                            json!({"x": p.x, "y": p.y, "w": p.w, "h": p.h, "maximized": p.maximized,
                                "screen": screen.map(|(x, y, w, h)| json!({"x": x, "y": y, "w": w, "h": h}))}),
                        ),
                        Err(e) => Response::err(re, "gone", e.to_string()),
                    })
                })
            }
            // The menu bar as set (each item's name, chord and system action), and an item of
            // the app's run as choosing it does.
            // The name and icon the Dock and the menu bar are given (macOS; `{}` elsewhere).
            "app.identity" => {
                #[cfg(target_os = "macos")]
                let identity = crate::mac::identity::report();
                #[cfg(not(target_os = "macos"))]
                let identity = json!({});
                with(|d| d.send(Response::ok(re, identity)))
            }
            "menu.items" => {
                let items = cx.update(|_, cx| crate::window::menus::items(cx));
                with(|d| {
                    d.send(match items {
                        Ok(items) => Response::ok(re, items),
                        Err(e) => Response::err(re, "gone", e.to_string()),
                    })
                })
            }
            // An item of the menu bar by its name, as choosing it does. Düzen's (Kes, Kopyala,
            // Yapıştır, Tümünü seç) are the system's action to the first responder: on macOS
            // sent down the window's responder chain from its first responder, as the menu bar
            // sends it to a key window (a hidden one never is); answered with whether a
            // responder took it and the first responder's class (orm6oj). Elsewhere the page
            // takes those keys itself and the menu has none.
            "menu.run" => {
                let name = p["name"].as_str().unwrap_or_default().to_string();
                let ran = cx.update(|_, cx| crate::window::menus::run(&name, cx));
                let answer = match ran {
                    Ok(true) => Response::ok(re, json!({})),
                    _ => match cx
                        .update(|_, cx| crate::window::menus::system_action(&name, cx))
                        .ok()
                        .flatten()
                    {
                        Some(action) => edit_action(re, action, cx),
                        None => Response::err(re, "no_item", format!("no menu item {name:?}")),
                    },
                };
                with(|d| d.send(answer))
            }
            // The system pasteboard (macOS, orm6oj): `clipboard.read` its text and change count,
            // `clipboard.write` {text}. A test calls them only where it may write the pasteboard
            // (on CI, or with `FAUSTIAN_TEST_CLIPBOARD=1`).
            "clipboard.read" | "clipboard.write" => {
                let answer = clipboard(re, &m, &p);
                with(|d| d.send(answer))
            }
            // The run is over: the app quits without the close question.
            "quit" => {
                with(|d| {
                    d.send(Response::ok(re, json!({})));
                    if let Some(o) = d.outbox.take() {
                        o.close();
                    }
                });
                faustian_app::leave::allow_quit();
                let _ = cx.update(|_, cx| cx.quit());
                Some(())
            }
            // The window's close button (✕): closed, or kept while the close question is asked.
            "window.close_button" => {
                let closed = this.update(cx, |w, cx| w.close_button(cx)).unwrap_or(true);
                with(|d| {
                    d.send(Response::ok(re, json!({"closed": closed})));
                    // The answer is out before the window goes and the app with it (as `close`).
                    if closed && let Some(o) = d.outbox.take() {
                        o.close();
                    }
                });
                if closed {
                    let _ = this.update_in(cx, |_, window, _| window.remove_window());
                }
                Some(())
            }
            // The Dock's "Çık" (macOS: `terminate:`, as the Dock asks for it).
            "app.terminate" => {
                with(|d| d.send(Response::ok(re, json!({}))));
                #[cfg(target_os = "macos")]
                let _ = cx.update(|_, _| crate::mac::leave::terminate());
                Some(())
            }
            other => with(|d| {
                d.send(Response::err(
                    re,
                    "unknown_call",
                    format!("this app has no call {other}"),
                ))
            }),
        };
    }

    /// A left click at a tagged element's centre, through the window's input dispatch.
    fn click(test_id: &str, cx: &mut AsyncWindowContext) -> Result<Value, (&'static str, String)> {
        let node = with(|d| d.core.find(test_id).cloned()).flatten().ok_or((
            "not_found",
            format!("no element {test_id} in the last frame"),
        ))?;
        let seq = with(|d| d.core.seq()).unwrap_or(0);
        let (x, y) = node.center();
        let position = point(px(x), px(y));
        cx.update(|window, cx| {
            let modifiers = Modifiers::default();
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers,
                    click_count: 1,
                    first_mouse: false,
                }),
                cx,
            );
            window.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers,
                    click_count: 1,
                }),
                cx,
            );
        })
        .map_err(|e| ("window", e.to_string()))?;
        Ok(json!({"x": x, "y": y, "seq": seq}))
    }

    /// The page script of an island call. It returns a JSON text: `{"ok": value}`,
    /// `{"err": msg}`, or (`island.wait_for`) `{"done": …}` / `{"pending": true}`.
    fn script(m: &str, p: &Value, re: u64) -> String {
        let sel = json!(p["selector"].as_str().unwrap_or_default());
        let body = match m {
            "island.query" => format!(
                "return [...document.querySelectorAll({sel})].map(e => {{ \
                   const r = e.getBoundingClientRect(); \
                   return {{tag: e.tagName.toLowerCase(), id: e.id, text: e.textContent, \
                     value: e.value ?? null, rect: [r.x, r.y + {TOP_BAR_HEIGHT}, r.width, r.height]}}; }});"
            ),
            "island.click" => format!(
                "const e = document.querySelector({sel}); \
                 if (!e) throw new Error('no element ' + {sel}); e.click(); return {{}};"
            ),
            "island.type" => {
                let text = json!(p["text"].as_str().unwrap_or_default());
                format!(
                    "const e = document.querySelector({sel}); \
                     if (!e) throw new Error('no element ' + {sel}); \
                     window.__faSeen(e, 'typing in'); \
                     e.value = {text}; e.dispatchEvent(new Event('input', {{bubbles: true}})); \
                     return {{value: e.value}};"
                )
            }
            "island.eval" => p["js"].as_str().unwrap_or_default().to_string(),
            _ => {
                // island.wait_for: answered now, or through the bridge when the page changes or
                // is resized (a window laid out anew changes no element). The document itself is
                // watched: a page that has no element yet (a web view early in its load, as
                // WebView2's can be) has a null `documentElement`, and observing that throws.
                let text = json!(p["text"].as_str());
                let until = match p["until"].as_str() {
                    Some(body) => format!(
                        "const v = (() => {{ {body} }})(); \
                         return v === null || v === undefined || v === false ? null \
                           : typeof v === 'string' ? v : JSON.stringify(v);"
                    ),
                    None => "const e = document.querySelector(sel); \
                         if (!e) return null; const s = e.textContent; \
                         return want === null || s.includes(want) ? s : null;"
                        .to_string(),
                };
                return format!(
                    "(() => {{ try {{ const sel = {sel}, want = {text}, t0 = performance.now(); \
                       let evals = 0; \
                       const check = () => {{ evals++; {until} }}; \
                       const hit = check(); \
                       if (hit !== null) return JSON.stringify({{done: {{text: hit, evals, waited_ms: 0}}}}); \
                       const again = () => {{ const h = check(); if (h === null) return; \
                         o.disconnect(); window.removeEventListener('resize', again); window.__faAgain.delete({re}); \
                         window.ipc.postMessage(JSON.stringify({{v: 1, t: 'test.event', \
                           b: {{wait: {re}, text: h, evals, waited_ms: performance.now() - t0}}}})); }}; \
                       const o = new MutationObserver(again); \
                       o.observe(document, {{subtree: true, childList: true, characterData: true, attributes: true}}); \
                       window.addEventListener('resize', again); \
                       (window.__faAgain = window.__faAgain || new Map()).set({re}, again); \
                       return JSON.stringify({{pending: true}}); \
                     }} catch (e) {{ return JSON.stringify({{err: String(e)}}); }} }})()"
                );
            }
        };
        // A test clicks and types as a user does: on what the user can see. While the test's
        // script runs, a click it makes itself (not one the page makes in answer to it) on an
        // element that is not shown, has no size, is see-through, or lies under something else
        // fails, saying so ([`SEEN_JS`]).
        let act = format!(
            "(() => {{ window.__faDriving = 1; \
               try {{ const v = (() => {{ {body} }})(); return {{ok: v ?? null}}; }} \
               catch (e) {{ return {{err: String(e)}}; }} \
               finally {{ window.__faDriving = 0; }} }})"
        );
        if !matches!(m, "island.click" | "island.type") {
            return format!("(() => {{ {SEEN_JS} return JSON.stringify({act}()); }})()");
        }
        // The element of a click or of typing that is only out of view, though scrolled to (its
        // page not laid out yet for the window's size, as on Linux a moment after a view
        // changes): the user waits until it is in view, then clicks or types. So does the call:
        // done once the page changes or is resized and it is, answered through the bridge as a
        // wait is. Any other reason it is not seen fails at once.
        format!(
            "(() => {{ {SEEN_JS} const sel = {sel}, act = {act}; \
               const ready = () => {{ const e = document.querySelector(sel); \
                 return !e || window.__faWhy(e) !== 'out of view'; }}; \
               if (ready()) return JSON.stringify(act()); \
               const again = () => {{ if (!ready()) return; \
                 o.disconnect(); window.removeEventListener('resize', again); window.__faAgain.delete({re}); \
                 window.ipc.postMessage(JSON.stringify({{v: 1, t: 'test.event', \
                   b: {{wait: {re}, act: act()}}}})); }}; \
               const o = new MutationObserver(again); \
               o.observe(document, {{subtree: true, childList: true, characterData: true, attributes: true}}); \
               window.addEventListener('resize', again); \
               (window.__faAgain = window.__faAgain || new Map()).set({re}, again); \
               return JSON.stringify({{pending: true}}); }})()"
        )
    }

    /// Installed once in a page by every island call but a wait: `window.__faSeen(el, what)`
    /// throws when a user could not do `what` to `el` (`window.__faWhy(el)`: why, or null),
    /// and a test's own `click()` asks it.
    /// An element out of view, out of the window or cut off by a box that scrolls it (a table's
    /// lower rows, cut off above the details in a small window), is scrolled to first, as the
    /// user would scroll; one a style shows while the pointer is over it or its row (`:hover`)
    /// counts as seen, as the user would point at it first.
    const SEEN_JS: &str = "if (!window.__faSeen) { \
          const name = (e) => e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') \
            + (typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\\s+/).join('.') : ''); \
          const onHover = (e) => { \
            for (const sheet of document.styleSheets) { let rules; try { rules = sheet.cssRules; } catch (x) { continue; } \
              for (const r of rules) { \
                if (!r.selectorText || !r.selectorText.includes(':hover') || !r.style) continue; \
                if (!['display', 'opacity', 'visibility'].some((k) => r.style.getPropertyValue(k))) continue; \
                for (const one of r.selectorText.split(',')) { \
                  if (!one.includes(':hover')) continue; \
                  try { if (e.matches(one.replace(/:hover/g, ''))) return true; } catch (x) {} } } } \
            return false; }; \
          const why = (e) => { \
            if (!e.isConnected) return 'not in the page'; \
            if (!e.getClientRects().length) return onHover(e) ? null : 'not shown'; \
            for (let a = e; a && a.nodeType === 1; a = a.parentElement) { \
              const cs = getComputedStyle(a); \
              if (cs.visibility !== 'visible' && a === e) return 'hidden'; \
              if (parseFloat(cs.opacity) === 0 && !onHover(a)) return 'see-through (' + name(a) + ')'; } \
            let r = e.getBoundingClientRect(); \
            if (r.width < 1 || r.height < 1) return 'of no size'; \
            const inside = () => { const x = r.left + r.width / 2, y = r.top + r.height / 2; \
              if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) return false; \
              for (let a = e; a.parentElement && a.parentElement !== document.body; a = a.parentElement) { \
                if (getComputedStyle(a).position === 'fixed') break; \
                const p = a.parentElement, cs = getComputedStyle(p); \
                if (cs.overflowX === 'visible' && cs.overflowY === 'visible') continue; \
                const b = p.getBoundingClientRect(); \
                if (x < b.left || y < b.top || x >= b.right || y >= b.bottom) return false; } \
              return true; }; \
            if (!inside()) { e.scrollIntoView({ block: 'nearest', inline: 'nearest' }); r = e.getBoundingClientRect(); } \
            if (!inside()) { window.__faUnseen = { what: name(e), at: [r.left, r.top, r.width, r.height].map(Math.round), \
              view: [innerWidth, innerHeight], page: [document.documentElement.clientWidth, document.documentElement.clientHeight, \
                document.documentElement.scrollHeight], scrolled: [scrollX, scrollY], when: Math.round(performance.now()) }; \
              return 'out of view'; } \
            const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); \
            if (at && at !== e && !e.contains(at)) return 'under ' + name(at); \
            return null; }; \
          window.__faWhy = why; \
          window.__faSeen = (e, what) => { const w = why(e); \
            if (w) throw new Error('a user cannot see what the test is ' + what + ': ' + name(e) \
              + ' (\"' + (e.textContent || '').trim().slice(0, 40) + '\") is ' + w); }; \
          const click = HTMLElement.prototype.click; \
          HTMLElement.prototype.click = function () { \
            if (window.__faDriving !== 1) return click.call(this); \
            window.__faDriving = 2; \
            try { window.__faSeen(this, 'clicking'); return click.call(this); } \
            finally { window.__faDriving = 1; } }; }";

    /// [`unanswered`] of a call that waited 20 s, last heard `ago` before its deadline.
    #[cfg(test)]
    pub(super) fn unanswered_for_test(
        ago: Option<Duration>,
        heard: u32,
        asked: u32,
        last: Value,
    ) -> String {
        let at = Instant::now();
        let now = at + Duration::from_secs(20);
        let l = Look {
            island: None,
            selector: None,
            at,
            heard,
            asked,
            last_heard: ago.map(|a| now - a),
            last,
        };
        unanswered(&l, now)
    }

    /// The error of island call `l` unanswered at its deadline (`now`): whether the page went
    /// silent or answered while what the call waits for did not come, and how it waited.
    fn unanswered(l: &Look, now: Instant) -> String {
        let waited = now.duration_since(l.at).as_millis();
        let looks = format!("{} of {} looks answered", l.heard, l.asked);
        match l.last_heard {
            None => format!("the page did not answer in time: no answer in {waited} ms"),
            Some(t) if now.duration_since(t) > SILENT => format!(
                "the page did not answer in time: its last answer came {} ms before the deadline \
                 ({looks}, the call waited {waited} ms)",
                now.duration_since(t).as_millis()
            ),
            Some(t) => {
                let s = &l.last;
                let state = if s.is_null() {
                    String::new()
                } else {
                    format!(
                        "; the page {} its wait, is {}{}{}",
                        if s["wait"] == true {
                            "has"
                        } else {
                            "no longer has"
                        },
                        s["shown"].as_str().unwrap_or("?"),
                        if s["focused"] == true {
                            ", focused"
                        } else {
                            ", not focused"
                        },
                        if s["m"].is_null() {
                            String::new()
                        } else {
                            format!(", the selector matches {}", s["m"])
                        },
                    )
                };
                format!(
                    "the page answered, but what the call waits for did not come in {waited} ms \
                     ({looks}, the last {} ms before the deadline{state})",
                    now.duration_since(t).as_millis()
                )
            }
        }
    }

    impl Drive {
        fn send(&mut self, r: Response) {
            self.deadlines.remove(&r.re);
            self.looks.remove(&r.re);
            if let Some(o) = &self.outbox {
                o.send(&r);
            }
        }

        /// The core's ready replies.
        fn flush(&mut self) {
            for r in self.core.take_out() {
                self.send(r);
            }
        }

        /// An `island.wait_for` ended by the app's event `e` (its `until_event`): the page's
        /// answer, if one comes after, finds the call gone.
        fn end_by_event(&mut self, re: u64, e: Value) {
            self.island.remove(&re);
            self.waiting.remove(&re);
            self.waits.remove(&re);
            self.rerun.remove(&re);
            self.until_event.remove(&re);
            self.send(Response::ok(re, json!({ "event": e })));
        }

        /// A page's answer to a [`pulse`] of call `re`, still open.
        fn pulse_answer(&mut self, re: u64, text: &str) {
            let Some(l) = self.looks.get_mut(&re) else {
                return;
            };
            l.heard += 1;
            l.last_heard = Some(Instant::now());
            l.last = serde_json::from_str::<String>(text)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .or_else(|| serde_json::from_str(text).ok())
                .unwrap_or_else(|| json!({ "raw": text }));
        }

        /// A page's answer (`text`: what the script returned, as wry gives it) to call `re`.
        fn answer_island(&mut self, re: u64, text: String) {
            if !self.island.contains(&re) {
                return;
            }
            if let Some(l) = self.looks.get_mut(&re) {
                l.last_heard = Some(Instant::now());
            }
            // wry hands the script's value as JSON: here a JSON text inside a JSON string.
            let v: Value = serde_json::from_str::<String>(&text)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .or_else(|| serde_json::from_str(&text).ok())
                .unwrap_or(Value::Null);
            if v["pending"] == true {
                self.waiting.insert(re, Instant::now() + LOOK_AGAIN);
                return;
            }
            if text.is_empty() && self.waits.contains_key(&re) {
                self.rerun.insert(re, Instant::now() + LOOK_AGAIN);
                return;
            }
            self.island.remove(&re);
            self.waiting.remove(&re);
            self.waits.remove(&re);
            self.until_event.remove(&re);
            let r = if let Some(err) = v["err"].as_str() {
                Response::err(re, "island", err)
            } else if let Some(done) = v.get("done") {
                Response::ok(re, done.clone())
            } else if let Some(ok) = v.get("ok") {
                Response::ok(re, ok.clone())
            } else {
                Response::err(re, "island", format!("the page answered {text}"))
            };
            self.send(r);
        }
    }
}

#[cfg(all(test, feature = "automation"))]
mod look_tests {
    use super::on::{LOOK_AGAIN, unanswered_for_test as said};
    use serde_json::json;
    use std::time::Duration;

    /// An island call unanswered at its deadline says whether the page went silent or answered
    /// while what the call waits for did not come.
    #[test]
    fn an_unanswered_island_call_says_whether_the_page_answered() {
        let none = said(None, 0, 0, json!(null));
        assert!(
            none.starts_with("the page did not answer in time: no answer in 20000 ms"),
            "{none}"
        );
        let silent = said(Some(Duration::from_secs(5)), 20, 60, json!(null));
        assert!(
            silent.starts_with("the page did not answer in time: its last answer came 5000 ms"),
            "{silent}"
        );
        assert!(silent.contains("20 of 60 looks answered"), "{silent}");
        let state = json!({"pulse": 7, "wait": true, "shown": "visible", "focused": false,
            "m": {"n": 0, "first": null}});
        let unmet = said(Some(LOOK_AGAIN), 79, 79, state);
        assert!(
            unmet.starts_with("the page answered, but what the call waits for did not come"),
            "{unmet}"
        );
        for part in [
            "79 of 79 looks answered",
            "the last 250 ms before the deadline",
            "the page has its wait, is visible, not focused",
            "the selector matches {",
            r#""n":0"#,
        ] {
            assert!(unmet.contains(part), "{part:?} not in {unmet}");
        }
    }
}

#[cfg(all(test, feature = "automation"))]
mod activate_tests {
    /// The window is made the active one only where both say so, and never on macOS: a test
    /// run on a desk refuses `window.activate`.
    #[test]
    fn the_window_is_made_active_only_on_a_ci_runner_that_allows_it() {
        use super::on::may_activate_with as may;
        let anywhere = !cfg!(target_os = "macos");
        assert_eq!(may(Some("true"), Some("1")), anywhere);
        assert!(!may(None, Some("1")), "not on a CI runner");
        assert!(!may(Some("false"), Some("1")));
        assert!(!may(Some("true"), None), "the workflow did not allow it");
        assert!(!may(Some("true"), Some("0")));
        assert!(!may(None, None));
    }
}
