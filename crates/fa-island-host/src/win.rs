//! The Windows host: a WebView2 web view as a child window of the GPUI window.
//!
//! From the S3 host (`s3-chats/src/host_win.rs`) and S1's before it, with one difference:
//! the web views do not live on the window's thread. wry makes a WebView2 view in one
//! blocking call (the environment, the controller and the page's set-up, pumping the message
//! loop while it waits), and on the window's thread that held frames: the first island of a
//! process for half a second, each later one for several frames (the `fa-islands` scene's
//! watchdog on the Windows runners). So, as on Linux, the islands live on one thread of
//! their own that runs a message loop, and every call crosses to it as a queued job
//! ([`queue`]). The window's thread never waits for that thread: [`Web::create`] returns at
//! once and the web view appears when it is made; what is asked of the island before that is
//! done in the order it was asked, after it. The engine's reports come from the island
//! thread, which is why [`Reports`] can cross threads.
//!
//! The island's child window belongs to the island thread and its parent to the window's
//! thread. Windows allows that and ties the two threads' input together.
//!
//! The start URL is the bridge's (`faustian-island://<kind>.localhost/…`), so wry's
//! workaround serves the island at `https://faustian-island.<kind>.localhost/`.
//!
//! File drops (`Spec::with_file_drops`) are not bound here: with a drag handler wry turns
//! WebView2's own drag and drop off for the whole page, so a page could no longer take a
//! drop of text either. A dropped file goes on reaching the page as before, as data.
//!
//! All islands of the process share one user-data folder under the temp directory and the
//! first island's `CoreWebView2Environment` (one browser process); each still gets its own
//! renderer process. The profile is InPrivate: nothing an island stores outlives it.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    num::NonZeroIsize,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use gpui::{AnyElement, AnyWindowHandle, AsyncApp, Window};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_bridge::origin::SCHEME;
use webview2_com::{
    CapturePreviewCompletedHandler, ExecuteScriptCompletedHandler,
    Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::{
        Com::{
            IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
            StructuredStorage::CreateStreamOnHGlobal,
        },
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
        TranslateMessage, WM_APP,
    },
};
use windows::core::HSTRING;
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

use crate::{
    PhysRect, Reports, Spec,
    child::{Change, Slot},
    message, navigation, new_window,
    order::{Call, Order, PROBE, Step},
    respond,
};

thread_local! {
    /// The web views, on the island thread only.
    static VIEWS: RefCell<HashMap<usize, Rc<WebView>>> = RefCell::new(HashMap::new());
    /// What waits to reach each island's page, and in which way it goes ([`crate::order`]),
    /// on the island thread only.
    static ORDERS: RefCell<HashMap<usize, Order>> = RefCell::new(HashMap::new());
}

/// Runs `f` on island `id`'s [`Order`], made if it has none.
fn with_order<T>(id: usize, f: impl FnOnce(&mut Order) -> T) -> T {
    ORDERS.with(|o| f(o.borrow_mut().entry(id).or_default()))
}

/// Runs `f` on island `id`'s [`Order`] if it still has one (WebView2 may answer after the
/// island is gone).
fn if_order<T>(id: usize, f: impl FnOnce(&mut Order) -> T) -> Option<T> {
    ORDERS.with(|o| o.borrow_mut().get_mut(&id).map(f))
}

/// Queues `call` for island `id`'s page and hands over what may go now. On the island thread.
fn send(id: usize, call: Call) {
    with_order(id, |o| o.push(call));
    pump(id);
}

/// Hands island `id`'s page what may go now: web messages until a script, then that script
/// (or the probe it waits behind), and then waits for WebView2 to say it has finished, which
/// calls this again. Neither the order nor the views are kept borrowed across WebView2's calls.
fn pump(id: usize) {
    loop {
        let Some(view) = VIEWS.with(|v| v.borrow().get(&id).cloned()) else {
            return;
        };
        let Some(step) = if_order(id, |o| o.next(Instant::now())).flatten() else {
            return;
        };
        let core = view.webview();
        match step {
            Step::Message(json) => {
                // SAFETY: a call on the island's own web view, on its thread.
                if unsafe { core.PostWebMessageAsJson(&HSTRING::from(json)) }.is_err() {
                    errln!("fa-island-host: island call failed");
                    if_order(id, Order::lost);
                }
            }
            Step::Probe(generation) => {
                execute(&view, PROBE, move |answer| {
                    if_order(id, |o| o.probed(generation, &answer));
                    pump(id);
                });
                return;
            }
            Step::Run(call) => {
                let done = call.done;
                execute(&view, &call.script, move |result| {
                    if_order(id, Order::finished);
                    if let Some(done) = done {
                        done(result);
                    }
                    pump(id);
                });
                return;
            }
        }
    }
}

/// Runs `js` in the page with WebView2's `ExecuteScript`, and `done` with its result (JSON)
/// when it has finished, or with "" when it could not run. `done` is called once whatever
/// happened, which wry's `evaluate_script_with_callback` does not promise (it drops a failed
/// run's callback), and the order waits for it.
fn execute(view: &WebView, js: &str, done: impl FnOnce(String) + 'static) {
    let done = Rc::new(Cell::new(Some(Box::new(done) as Box<dyn FnOnce(String)>)));
    let in_handler = done.clone();
    let handler = ExecuteScriptCompletedHandler::create(Box::new(move |_, result| {
        if let Some(done) = in_handler.take() {
            done(result);
        }
        Ok(())
    }));
    // SAFETY: a call on the island's own web view, on its thread, with a handler WebView2
    // holds until it is called.
    if unsafe { view.webview().ExecuteScript(&HSTRING::from(js), &handler) }.is_err() {
        errln!("fa-island-host: island call failed");
        if let Some(done) = done.take() {
            done(String::new());
        }
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(1);

/// How long the window's thread waits for the island thread to start (once per process).
/// It waits for nothing else of that thread.
const START: Duration = Duration::from_secs(10);

/// The thread message that tells the island thread to look at its jobs.
const WAKE: u32 = WM_APP + 0x1fa;

type Job = Box<dyn FnOnce() + Send + 'static>;

/// The island thread: its Windows thread id and the way to hand it a job.
struct IslandThread {
    id: u32,
    jobs: Mutex<mpsc::Sender<Job>>,
}

/// Runs the jobs that are waiting, oldest first. A job may pump messages (wry does while
/// WebView2 makes a view) and so take the wake-up of a job queued meanwhile; that job is
/// still in the list, and this loop finds it when the running one returns. Only this
/// function runs jobs, and it is never entered twice: jobs run one after the other.
fn run_jobs(jobs: &mpsc::Receiver<Job>) {
    while let Ok(job) = jobs.try_recv() {
        job();
    }
}

/// The island thread, started at the first island. None if it could not start (said once).
fn island_thread() -> Option<&'static IslandThread> {
    static THREAD: OnceLock<Option<IslandThread>> = OnceLock::new();
    THREAD
        .get_or_init(|| {
            let (jobs, waiting) = mpsc::channel::<Job>();
            let (started, start) = mpsc::channel();
            let spawned = thread::Builder::new()
                .name("fa-islands".into())
                .spawn(move || {
                    let mut msg = MSG::default();
                    // SAFETY: plain Win32 calls on this thread, with a MSG it owns. The
                    // first call makes the thread's message queue, so that a wake-up
                    // posted right after the id is known is not refused.
                    unsafe {
                        let _ = PeekMessageW(&mut msg, None, WM_APP, WM_APP, PM_NOREMOVE);
                        let _ = started.send(GetCurrentThreadId());
                        // The thread is never ended: it goes with the process.
                        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                            if msg.hwnd.is_invalid() && msg.message == WAKE {
                                run_jobs(&waiting);
                            } else {
                                let _ = TranslateMessage(&msg);
                                DispatchMessageW(&msg);
                            }
                        }
                    }
                });
            let id = spawned.ok().and_then(|_| start.recv_timeout(START).ok());
            if id.is_none() {
                errln!("fa-island-host: the island thread did not start");
            }
            id.map(|id| IslandThread {
                id,
                jobs: Mutex::new(jobs),
            })
        })
        .as_ref()
}

/// Queues `f` for the island thread. Always queued, never run inline, and never waited for.
fn queue(f: impl FnOnce() + Send + 'static) {
    let Some(thread) = island_thread() else {
        return;
    };
    let sent = thread
        .jobs
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .send(Box::new(f))
        .is_ok();
    // SAFETY: posts a message with no pointers in it to a thread of this process.
    let woken =
        sent && unsafe { PostThreadMessageW(thread.id, WAKE, WPARAM(0), LPARAM(0)) }.is_ok();
    if !woken {
        errln!("fa-island-host: the island thread took no job");
    }
}

/// Runs `f` with island `id`'s web view on the island thread, if it has one. The web view is
/// not kept borrowed: `f` may pump messages.
fn on_view(id: usize, f: impl FnOnce(&WebView) + Send + 'static) {
    queue(move || {
        let view = VIEWS.with(|v| v.borrow().get(&id).cloned());
        if let Some(view) = view {
            f(&view);
        }
    });
}

struct Parent(NonZeroIsize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the HWND belongs to the GPUI window the island lives in; a window that
        // is gone by the time the island thread uses it makes the creation fail, no more.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn hwnd(window: &Window) -> anyhow::Result<NonZeroIsize> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => Ok(h.hwnd),
        other => Err(anyhow::anyhow!("not a Win32 window: {other:?}")),
    }
}

fn data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("faustian-islands-{}", std::process::id()))
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32).into(),
    }
}

/// Makes island `id`'s web view. On the island thread; wry pumps this thread's messages
/// while WebView2 starts.
fn build(id: usize, spec: Spec, inbox: Reports, parent: NonZeroIsize) -> Result<(), String> {
    let start = spec.start.clone();
    let (files, rule) = (spec.clone(), spec);
    let (nav, popups, messages) = (inbox.clone(), inbox.clone(), inbox);
    let mut context = WebContext::new(Some(data_dir()));
    let mut builder = WebViewBuilder::new_with_web_context(&mut context)
        // Out of sight until the layout places it.
        .with_bounds(to_wry(PhysRect {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
        }))
        .with_visible(false)
        .with_incognito(true)
        // Creating an island must not move keyboard focus.
        .with_focused(false)
        .with_devtools(false)
        .with_https_scheme(true)
        .with_custom_protocol(SCHEME.into(), move |_id, request| {
            respond(&files, &request.uri().to_string())
        })
        .with_navigation_handler(move |url| {
            let allowed = navigation(&rule, &nav, url);
            // A new document: its bridge has had no message and has not spoken yet.
            if allowed {
                if_order(id, Order::restart);
            }
            allowed
        })
        .with_new_window_req_handler(move |url, _| {
            new_window(&popups, url);
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, _| false)
        .with_ipc_handler(move |request| {
            // The page's bridge is there and listens for web messages ([`crate::order`]).
            with_order(id, Order::spoke);
            let from = request.uri().to_string();
            message(&messages, from, request.into_body());
        })
        .with_url(start);
    // Taken out of the list before the build: the build pumps messages.
    let first = VIEWS.with(|v| v.borrow().values().next().cloned());
    if let Some(first) = first {
        builder = builder.with_environment(first.environment());
    }
    let view = builder
        .build_as_child(&Parent(parent))
        .map_err(|e| format!("web view: {e}"))?;
    VIEWS.with(|v| v.borrow_mut().insert(id, Rc::new(view)));
    Ok(())
}

/// Whether an island's web view was made yet: written once by the island thread, read by
/// whoever holds the island.
#[derive(Debug, Clone, Default)]
struct Made(Arc<Mutex<Option<Result<(), String>>>>);

impl Made {
    fn set(&self, result: Result<(), String>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
    }

    fn get(&self) -> Option<Result<(), String>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// One island: its web view lives on the island thread, this is its handle.
pub struct Web {
    id: usize,
    slot: Rc<Slot>,
    made: Made,
    /// The GPUI window's HWND: [`Web::unfocus`] gives it the keyboard back.
    parent: NonZeroIsize,
}

impl Web {
    /// Starts the island in `window`, from a task or an update. The same call on every OS,
    /// but here it does not wait for the web view: see [`Web::create`].
    pub fn open(
        spec: Spec,
        inbox: Reports,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        let parent = window.update(cx, |_, window, _| hwnd(window))??;
        Self::create(spec, inbox, parent)
    }

    /// `parent` is the GPUI window's HWND. Returns at once: the web view is made on the
    /// island thread and appears when it is there. A web view that cannot be made is said
    /// on stderr, and the island stays empty.
    pub fn create(spec: Spec, inbox: Reports, parent: NonZeroIsize) -> anyhow::Result<Self> {
        if island_thread().is_none() {
            anyhow::bail!("the island thread did not start");
        }
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let made = Made::default();
        let done = made.clone();
        queue(move || {
            let result = build(id, spec, inbox, parent);
            if let Err(e) = &result {
                errln!("fa-island-host: the island could not be created: {e}");
            }
            done.set(result);
        });
        let slot = Slot::new(move |change| {
            on_view(id, move |view| {
                let done = match change {
                    Change::Bounds(rect) => view.set_bounds(to_wry(rect)),
                    Change::Visible(visible) => view.set_visible(visible),
                };
                if done.is_err() {
                    errln!("fa-island-host: the child window refused a change");
                }
            });
        });
        Ok(Self {
            id,
            slot,
            made,
            parent,
        })
    }

    /// Whether the web view was made: None while the island thread is still at it, then
    /// `Ok`, or why it could not be made. Nothing waits here.
    pub fn made(&self) -> Option<Result<(), String>> {
        self.made.get()
    }

    /// The island as an element: the child window follows where this is laid out, and is
    /// hidden after a draw that leaves the element out.
    pub fn element(&self) -> AnyElement {
        self.slot.element()
    }

    /// Hides an island that is still in the layout, or lets it be shown again.
    pub fn set_visible(&self, visible: bool) {
        self.slot.set_visible(visible);
    }

    /// The warm state of plan/03 §4.8: WebView2's `MemoryUsageTargetLevel`, `Low` while the
    /// island is hidden. The level is set on the island thread, so this cannot tell whether
    /// the engine took it: true means it was asked.
    pub fn set_memory_low(&self, low: bool) -> bool {
        let level = if low {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        };
        on_view(self.id, move |view| {
            if view.set_memory_usage_level(level).is_err() {
                errln!("fa-island-host: the memory level was refused");
            }
        });
        true
    }

    /// TEST ONLY: the page's script heap after a full garbage collection, as the DevTools
    /// protocol says it (`HeapProfiler.collectGarbage`, then `Runtime.getHeapUsage`): that
    /// call's JSON (`usedSize`, `totalSize`), or why there is none. What a page holds, without
    /// the garbage it has not collected yet.
    #[cfg(feature = "test-hooks")]
    pub fn heap_after_gc_for_test(
        &self,
        done: impl FnOnce(Result<String, String>) + Send + 'static,
    ) {
        on_view(self.id, move |view| {
            let core = view.webview();
            let again = core.clone();
            devtools(
                &core,
                "HeapProfiler.collectGarbage",
                move |collected| match collected {
                    Ok(_) => devtools(&again, "Runtime.getHeapUsage", done),
                    Err(e) => done(Err(e)),
                },
            );
        });
    }

    /// Draws the page at `zoom` times its CSS size (the engine's ZoomFactor).
    pub fn set_zoom(&self, zoom: f64) {
        on_view(self.id, move |view| {
            if view.zoom(zoom).is_err() {
                errln!("fa-island-host: the zoom was refused");
            }
        });
    }

    /// Queues one script for the page (a bridge envelope's `to_page_script`). The call
    /// happens on the island thread, so this cannot tell whether the engine took it.
    pub fn try_post(&self, script: &str) -> bool {
        self.post(script);
        true
    }

    /// Hands the page one script; a refusal is written to stderr.
    ///
    /// Once the page's bridge has spoken, an envelope ([`s1_bridge::envelope::page_json`])
    /// goes as a web message (`PostWebMessageAsJson`), which the bridge listens for: WebView2
    /// keeps each script it ran by its text, and a script per envelope kept one more each
    /// time. Any other script, and an envelope before that, goes as a script. The page gets
    /// them in the order they were posted, reads among them ([`crate::order`]).
    pub fn post(&self, script: &str) {
        let (id, script) = (self.id, script.to_string());
        on_view(id, move |_| send(id, Call { script, done: None }));
    }

    /// Runs `js` in the page and hands its result, as JSON, to `done` (called on the island
    /// thread), after what was posted before it.
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        let (id, script) = (self.id, js.to_string());
        on_view(id, move |_| {
            send(
                id,
                Call {
                    script,
                    done: Some(Box::new(done)),
                },
            )
        });
    }

    /// Gives the web view the keyboard (WebView2's `MoveFocus`), on the island thread.
    pub fn focus(&self) {
        on_view(self.id, |view| {
            if view.focus().is_err() {
                errln!("fa-island-host: the web view did not take the focus");
            }
        });
    }

    /// Gives the keyboard back to the GPUI window, from the window's own thread (the caller's):
    /// asked on the island thread (`focus_parent`), a window that is not the foreground one
    /// did not take it (pull request #538). The two threads' input is tied together (a child
    /// window of another thread), so the window's thread may move the focus off the child.
    /// True if the window has the focus afterwards (`SetFocus` answers with the window that
    /// had it before, none when that one was another thread's, so its answer does not say).
    pub fn unfocus(&self) -> bool {
        use windows::Win32::{
            Foundation::HWND,
            UI::Input::KeyboardAndMouse::{GetFocus, SetFocus},
        };
        let parent = HWND(self.parent.get() as *mut core::ffi::c_void);
        // SAFETY: the GPUI window's own HWND, on the thread that made it; neither call takes a
        // pointer but the handle.
        let took = unsafe {
            let _ = SetFocus(Some(parent));
            GetFocus() == parent
        };
        if !took {
            errln!("fa-island-host: the window did not take the focus back");
        }
        took
    }

    /// A picture of the page as WebView2 draws it (`CapturePreview`), as PNG bytes, handed
    /// to `done` on the island thread; a refusal, or an island with no web view, answers
    /// with the reason.
    pub fn snapshot(&self, done: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static) {
        let id = self.id;
        queue(move || {
            let view = VIEWS.with(|v| v.borrow().get(&id).cloned());
            match view {
                Some(view) => capture(&view, done),
                None => done(Err("the web view is not there".into())),
            }
        });
    }

    /// Loads another URL of the island's origin (the navigation rule still applies). True
    /// means it was asked: the load happens on the island thread.
    pub fn load(&self, url: &str) -> bool {
        let url = url.to_string();
        on_view(self.id, move |view| {
            if view.load_url(&url).is_err() {
                errln!("fa-island-host: load failed");
            }
        });
        true
    }
}

/// WebView2's picture of `view`, as PNG bytes. On the island thread.
fn capture(view: &WebView, done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
    type Done = Box<dyn FnOnce(Result<Vec<u8>, String>)>;
    // Shared by the handler and this call: whichever ends the snapshot takes it.
    let done: Rc<Cell<Option<Done>>> = Rc::new(Cell::new(Some(Box::new(done))));
    let answer = |done: &Cell<Option<Done>>, picture: Result<Vec<u8>, String>| {
        if let Some(done) = done.take() {
            done(picture);
        }
    };
    // SAFETY: COM calls on the thread that owns the web view; the stream and the handler
    // are reference counted and live until the handler has run.
    let stream: IStream = match unsafe { CreateStreamOnHGlobal(Default::default(), true) } {
        Ok(stream) => stream,
        Err(e) => return answer(&done, Err(format!("stream: {e}"))),
    };
    let (read_from, in_handler) = (stream.clone(), done.clone());
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
        let picture = match hr {
            Ok(()) => read_png(&read_from),
            Err(e) => Err(format!("CapturePreview failed: {e}")),
        };
        answer(&in_handler, picture);
        Ok(())
    }));
    let core = view.webview();
    // SAFETY: as above.
    if let Err(e) = unsafe {
        core.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
            &stream,
            &handler,
        )
    } {
        answer(&done, Err(format!("CapturePreview: {e}")));
    }
}

/// TEST ONLY: calls one DevTools protocol method with no parameters, and `done` with its
/// JSON result or why there is none, once.
#[cfg(feature = "test-hooks")]
fn devtools(
    core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2,
    method: &str,
    done: impl FnOnce(Result<String, String>) + 'static,
) {
    let done = Rc::new(Cell::new(Some(
        Box::new(done) as Box<dyn FnOnce(Result<String, String>)>
    )));
    let in_handler = done.clone();
    let name = method.to_string();
    let handler = webview2_com::CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
        move |hr, json| {
            if let Some(done) = in_handler.take() {
                done(hr.map(|()| json).map_err(|e| format!("{name}: {e}")));
            }
            Ok(())
        },
    ));
    // SAFETY: a call on the island's own web view, on its thread, with a handler WebView2
    // holds until it is called.
    if let Err(e) = unsafe {
        core.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from("{}"), &handler)
    } && let Some(done) = done.take()
    {
        done(Err(format!("{method}: {e}")));
    }
}

/// The bytes WebView2 wrote into `stream`.
fn read_png(stream: &IStream) -> Result<Vec<u8>, String> {
    // SAFETY: a live stream this thread owns; `buf` has room for `len` bytes.
    unsafe {
        stream
            .Seek(0, STREAM_SEEK_SET, None)
            .map_err(|e| e.to_string())?;
        let mut stat = STATSTG::default();
        stream
            .Stat(&mut stat, STATFLAG_NONAME)
            .map_err(|e| e.to_string())?;
        let len = stat.cbSize as usize;
        let mut buf = vec![0u8; len];
        let mut read = 0u32;
        stream
            .Read(buf.as_mut_ptr().cast(), len as u32, Some(&mut read))
            .ok()
            .map_err(|e| e.to_string())?;
        buf.truncate(read as usize);
        Ok(buf)
    }
}

impl Drop for Web {
    /// Asks the island thread to destroy the web view and does not wait for it: the window's
    /// thread goes on, and a window that closes first takes its child windows with it.
    fn drop(&mut self) {
        let id = self.id;
        queue(move || {
            let view = VIEWS.with(|v| v.borrow_mut().remove(&id));
            ORDERS.with(|o| o.borrow_mut().remove(&id));
            let last = VIEWS.with(|v| v.borrow().is_empty());
            // Outside the borrow: destroying a web view sends window messages.
            drop(view);
            if last {
                // Best effort, and only once the last web view is gone: the browser process
                // may still hold files for a moment.
                let _ = std::fs::remove_dir_all(data_dir());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the island thread writes when a web view is made is what its holder reads, and
    /// until then there is nothing to read.
    #[test]
    fn whether_a_web_view_was_made_is_read_from_the_other_thread() {
        let made = Made::default();
        assert_eq!(made.get(), None);
        let theirs = made.clone();
        let (said, heard) = mpsc::channel();
        queue(move || {
            theirs.set(Err("web view: no runtime".into()));
            let _ = said.send(());
        });
        heard.recv_timeout(START).expect("the job ran");
        assert_eq!(made.get(), Some(Err("web view: no runtime".to_string())));
        made.set(Ok(()));
        assert_eq!(made.get(), Some(Ok(())));
    }

    /// Jobs queued from another thread run on the island thread, one after the other in the
    /// order they were queued; a job queued by a running job runs after it, not inside it.
    #[test]
    fn jobs_run_on_the_island_thread_in_the_order_they_were_queued() {
        let thread = island_thread().expect("the island thread starts").id;
        let (said, heard) = mpsc::channel::<(u32, &'static str)>();
        // SAFETY: asks Windows for the calling thread's id.
        let here = move || unsafe { GetCurrentThreadId() };
        let (first, second, inner) = (said.clone(), said.clone(), said);
        // The first job starts only when the second is queued behind it, so that what it
        // queues itself comes after the second whatever the threads' timing.
        let (go, gate) = mpsc::channel::<()>();
        queue(move || {
            let _ = gate.recv_timeout(START);
            // Queued while this job runs: it must wait for the job to end.
            queue(move || {
                let _ = inner.send((here(), "queued by the first"));
            });
            let _ = first.send((here(), "first"));
        });
        queue(move || {
            let _ = second.send((here(), "second"));
        });
        go.send(()).unwrap();
        let got: Vec<_> = (0..3)
            .map(|_| heard.recv_timeout(START).expect("the job ran"))
            .collect();
        assert_eq!(
            got,
            [
                (thread, "first"),
                (thread, "second"),
                (thread, "queued by the first")
            ]
        );
        // SAFETY: as above.
        assert_ne!(thread, unsafe { GetCurrentThreadId() });
    }
}
