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
//! All islands of an island thread share one user-data folder under the temp directory and
//! the first island's `CoreWebView2Environment` (one browser process); each still gets its
//! own renderer process. The profile is InPrivate: nothing an island stores outlives it.
//!
//! A page's start is watched from the window's thread, never from the island thread
//! ([`START_WAIT`], [`Web::gave_up`]): wry's build waits for WebView2 pumping the island
//! thread's messages, so a controller that never comes holds that thread, and every job
//! queued behind it (another island's build, its scripts) waits with it. A page given up
//! leaves its island thread behind, with every island on it (their pages are given up too:
//! their scripts wait behind the build that holds it). From then on each new island starts
//! on a thread of its own, with a user-data folder of its own, that ends with its island: one
//! that is held again holds no other.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    num::NonZeroIsize,
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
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
    CapturePreviewCompletedHandler,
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
        DispatchMessageW, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostQuitMessage,
        PostThreadMessageW, TranslateMessage, WM_APP,
    },
};
#[cfg(feature = "test-hooks")]
use windows::core::HSTRING;
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

use crate::{
    PhysRect, Reports, Spec,
    child::{Change, Slot},
    message, navigation, new_window, respond,
};

thread_local! {
    /// The web views, on the island thread only.
    static VIEWS: RefCell<HashMap<usize, Rc<WebView>>> = RefCell::new(HashMap::new());
}

static NEXT: AtomicUsize = AtomicUsize::new(1);

/// How long the window's thread waits for an island thread to start (once per thread). It
/// waits for nothing else of that thread.
const START: Duration = Duration::from_secs(10);

/// How long a page may take to ask for its first file, from its island's creation, before
/// it is given up ([`Web::gave_up`]). Measured on the Windows runners (44mkbl, runs
/// 52798402703, 52804113036 and 52804127774: 3706 islands, nine runs of the driver's
/// scenarios): from its build's start to its first request half took 0.4 s, 99 in 100 within
/// 2.6 s, the longest that started 11.9 s (a first island on a busy runner); an island queued
/// behind another one's build waits for it too, the longest of those builds 3.9 s. One that
/// never asked held its thread from 7.4 s on, its controller never came (the island host's
/// smoke, a cold start). macOS's 3 s ([`crate::StartWatch::WAIT`]) would give up pages that
/// start here.
pub const START_WAIT: Duration = Duration::from_secs(20);

/// The thread message that tells the island thread to look at its jobs.
const WAKE: u32 = WM_APP + 0x1fa;

type Job = Box<dyn FnOnce() + Send + 'static>;

/// An island thread: its Windows thread id, the way to hand it a job, which one of the
/// process it is (its user-data folder's name), whether it is one island's alone (it ends
/// with it) and whether it was left ([`leave`]).
struct IslandThread {
    id: u32,
    jobs: Mutex<mpsc::Sender<Job>>,
    n: usize,
    alone: bool,
    left: AtomicBool,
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

/// The island thread new islands go to, started at the first island and again after a page
/// was given up ([`leave`]). None if it could not start (said).
static CURRENT: Mutex<Option<Arc<IslandThread>>> = Mutex::new(None);

/// How many island threads the process started.
static THREADS: AtomicUsize = AtomicUsize::new(0);

/// Whether a thread was left: each island then starts on a thread of its own.
static ALONE: AtomicBool = AtomicBool::new(false);

/// The island thread a new island goes to: the shared one (started if there is none), or a
/// new one of its own once a thread was left.
fn island_thread() -> Option<Arc<IslandThread>> {
    if ALONE.load(Ordering::Relaxed) {
        return start_thread(true).map(Arc::new);
    }
    let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    if current.is_none() {
        *current = start_thread(false).map(Arc::new);
    }
    current.clone()
}

/// Leaves `thread` with the islands it has (their pages are given up, [`Web::gave_up`]): no
/// island starts on it any more. Its jobs stay queued there and run if it ever comes back.
fn leave(thread: &Arc<IslandThread>) {
    thread.left.store(true, Ordering::Relaxed);
    ALONE.store(true, Ordering::Relaxed);
    let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    if current.as_ref().is_some_and(|c| Arc::ptr_eq(c, thread)) {
        *current = None;
    }
}

/// Starts the next island thread of the process: a message loop that runs its jobs, until a
/// thread of one island's own (`alone`) is told to end ([`Web`]'s drop).
fn start_thread(alone: bool) -> Option<IslandThread> {
    let n = THREADS.fetch_add(1, Ordering::Relaxed) + 1;
    let (jobs, waiting) = mpsc::channel::<Job>();
    let (started, start) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name(format!("fa-islands-{n}"))
        .spawn(move || {
            let mut msg = MSG::default();
            // SAFETY: plain Win32 calls on this thread, with a MSG it owns. The
            // first call makes the thread's message queue, so that a wake-up
            // posted right after the id is known is not refused.
            unsafe {
                let _ = PeekMessageW(&mut msg, None, WM_APP, WM_APP, PM_NOREMOVE);
                let _ = started.send(GetCurrentThreadId());
                // The shared thread is never ended: it goes with the process.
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
        n,
        alone,
        left: AtomicBool::new(false),
    })
}

/// Queues `f` for the island thread new islands go to.
#[cfg(test)]
fn queue(f: impl FnOnce() + Send + 'static) {
    if let Some(thread) = island_thread() {
        queue_on(&thread, f);
    }
}

/// Queues `f` for `thread`. Always queued, never run inline, and never waited for.
fn queue_on(thread: &IslandThread, f: impl FnOnce() + Send + 'static) {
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

/// Runs `f` with island `id`'s web view on its island thread, if it has one. The web view is
/// not kept borrowed: `f` may pump messages.
fn on_view(thread: &IslandThread, id: usize, f: impl FnOnce(&WebView) + Send + 'static) {
    queue_on(thread, move || {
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

/// The user-data folder of island thread `n`: one browser process each, so that a new thread
/// does not wait on the one a thread left behind holds.
fn data_dir(n: usize) -> PathBuf {
    std::env::temp_dir().join(format!("faustian-islands-{}-{n}", std::process::id()))
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32).into(),
    }
}

/// Makes island `id`'s web view on island thread `n`, its page's first request said to
/// `asked`. On that thread; wry pumps its messages while WebView2 starts.
fn build(
    id: usize,
    n: usize,
    spec: Spec,
    inbox: Reports,
    parent: NonZeroIsize,
    asked: Arc<AtomicBool>,
) -> Result<(), String> {
    let start = spec.start.clone();
    let (files, rule) = (spec.clone(), spec);
    let (nav, popups, messages) = (inbox.clone(), inbox.clone(), inbox);
    let mut context = WebContext::new(Some(data_dir(n)));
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
            asked.store(true, Ordering::Relaxed);
            respond(&files, &request.uri().to_string())
        })
        .with_navigation_handler(move |url| navigation(&rule, &nav, url))
        .with_new_window_req_handler(move |url, _| {
            new_window(&popups, url);
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, _| false)
        .with_initialization_script(ESCAPE_IN_READING)
        .with_ipc_handler(move |request| {
            // On the island thread, at once: the input method's reading is open now.
            if request.body() == READING_ESCAPED {
                cancel_reading();
                return;
            }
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

/// What a page posts when Escape's key goes up in an input method's reading ([`cancel_reading`]).
const READING_ESCAPED: &str = "faustian:reading-escaped";

/// Every island's page, before its own scripts (jncu5t): Escape's key up while a reading is open
/// tells the host. Only listened to, in the capture phase: the page's own handlers get the key
/// down and the key up as before.
const ESCAPE_IN_READING: &str = r#"addEventListener("keyup", (e) => {
  if (e.isTrusted && e.code === "Escape" && e.isComposing && window.ipc) {
    try { window.ipc.postMessage("faustian:reading-escaped"); } catch (_) {}
  }
}, true);"#;

/// The input method's reading cancelled, as a RichEdit control's is at Escape (jncu5t): WebView2
/// with Microsoft IME gives the page Escape's key down and key up and leaves the reading open
/// (the IME matrix's Japanese cancel; a plain textarea the same, runs 52974419363, 52974423205,
/// 52974427161). The window with the keyboard is WebView2's, of its browser process, where
/// IMM32's calls on an input context do not reach (`ImmGetContext` gives none, runs
/// 53134299640, 53134305897, 53134312097); its default IME window takes `WM_IME_CONTROL` from
/// any process. Closing the input method drops the reading (the page gets an empty
/// `compositionupdate`, `input` and `compositionend`, the box as before the reading); it is
/// opened again and its conversion mode put back, as the user had them. Nothing when the input
/// method is not open.
fn cancel_reading() {
    use windows::Win32::{
        Foundation::HWND,
        UI::{
            Input::Ime::ImmGetDefaultIMEWnd,
            WindowsAndMessaging::{
                GUITHREADINFO, GetGUIThreadInfo, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
                WM_IME_CONTROL,
            },
        },
    };
    // imm.h's `IMC_*`, not in the windows crate but the last.
    const GET_MODE: usize = 0x0001;
    const SET_MODE: usize = 0x0002;
    const GET_OPEN: usize = 0x0005;
    const SET_OPEN: usize = windows::Win32::UI::Input::Ime::IMC_SETOPENSTATUS as usize;
    let control = |ime: HWND, what: usize, value: isize| {
        let mut got = 0usize;
        // SAFETY: a message with no pointer in it, to a window that may be of another process;
        // a hung one is given up after a moment.
        let sent = unsafe {
            SendMessageTimeoutW(
                ime,
                WM_IME_CONTROL,
                WPARAM(what),
                LPARAM(value),
                SMTO_ABORTIFHUNG,
                500,
                Some(&mut got),
            )
        };
        (sent.0 != 0).then_some(got)
    };
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the foreground thread's state into a struct of ours, its size set; the island's
    // child window shares that thread's input, so its focus is the key's window.
    if unsafe { GetGUIThreadInfo(0, &mut info) }.is_err() || info.hwndFocus.is_invalid() {
        errln!("fa-island-host: no window with the keyboard to cancel the reading in");
        return;
    }
    // SAFETY: a plain query of a window.
    let ime = unsafe { ImmGetDefaultIMEWnd(info.hwndFocus) };
    if ime.is_invalid() {
        errln!("fa-island-host: no input method window to cancel the reading with");
        return;
    }
    if control(ime, GET_OPEN, 0).is_none_or(|open| open == 0) {
        return;
    }
    let mode = control(ime, GET_MODE, 0);
    let closed = control(ime, SET_OPEN, 0).is_some();
    let opened = control(ime, SET_OPEN, 1).is_some();
    if let Some(mode) = mode
        && control(ime, GET_MODE, 0) != Some(mode)
    {
        let _ = control(ime, SET_MODE, mode as isize);
    }
    if !(closed && opened) {
        errln!("fa-island-host: the input method did not take the cancel of its reading");
    }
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

/// TEST ONLY: the next island's build holds its island thread as a WebView2 controller that
/// never comes does (it pumps the thread's messages and never returns), and its page is
/// given up after [`STALL_WAIT`] instead of [`START_WAIT`].
#[cfg(feature = "test-hooks")]
pub fn stall_for_test() {
    STALL.store(true, Ordering::Relaxed);
}

#[cfg(feature = "test-hooks")]
static STALL: AtomicBool = AtomicBool::new(false);

/// TEST ONLY: how long the watch of an island made after [`stall_for_test`] waits.
#[cfg(feature = "test-hooks")]
pub const STALL_WAIT: Duration = Duration::from_millis(500);

/// TEST ONLY: a build that never ends, pumping the thread's messages as wry's does.
#[cfg(feature = "test-hooks")]
fn stall() {
    let mut msg = MSG::default();
    // SAFETY: plain Win32 calls on this thread, with a MSG it owns.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Whether an island's page started, watched from the window's thread ([`Web::gave_up`]).
struct Watch {
    made_at: Instant,
    wait: Duration,
    asked: Arc<AtomicBool>,
    gave_up: Cell<bool>,
}

impl Watch {
    /// Why the page is given up at `now`, the first time only: it asked for no file in its
    /// wait, or its island thread was left (`left`), so its scripts wait behind the build that
    /// holds it, though it started.
    fn give_up(&self, now: Instant, left: bool) -> Option<&'static str> {
        if self.gave_up.get() {
            return None;
        }
        let why = if !self.asked.load(Ordering::Relaxed)
            && now.duration_since(self.made_at) >= self.wait
        {
            "the page did not start"
        } else if left {
            "its island thread was left"
        } else {
            return None;
        };
        self.gave_up.set(true);
        Some(why)
    }
}

/// One island: its web view lives on its island thread, this is its handle.
pub struct Web {
    id: usize,
    thread: Arc<IslandThread>,
    slot: Rc<Slot>,
    made: Made,
    watch: Watch,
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
        let Some(thread) = island_thread() else {
            anyhow::bail!("the island thread did not start");
        };
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let made = Made::default();
        let done = made.clone();
        let asked = Arc::new(AtomicBool::new(false));
        let watch = Watch {
            made_at: Instant::now(),
            wait: START_WAIT,
            asked: asked.clone(),
            gave_up: Cell::new(false),
        };
        #[cfg(feature = "test-hooks")]
        let (watch, stalled) = if STALL.swap(false, Ordering::Relaxed) {
            (
                Watch {
                    wait: STALL_WAIT,
                    ..watch
                },
                true,
            )
        } else {
            (watch, false)
        };
        let n = thread.n;
        queue_on(&thread, move || {
            #[cfg(feature = "test-hooks")]
            if stalled {
                stall();
            }
            let result = build(id, n, spec, inbox, parent, asked);
            if let Err(e) = &result {
                errln!("fa-island-host: the island could not be created: {e}");
            }
            done.set(result);
        });
        let to = thread.clone();
        let slot = Slot::new(move |change| {
            on_view(&to, id, move |view| {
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
            thread,
            slot,
            made,
            watch,
            parent,
        })
    }

    /// The page did not ask for its first file in [`START_WAIT`] from the island's creation
    /// (its pane stays empty, and its island thread may be held: the build of this island or
    /// of one before it never ended), or its island thread was left for another island's
    /// page. Asked on the window's thread, whatever the island thread does. The thread is
    /// left ([`leave`]): the island the window makes in its place, and every later one, starts
    /// on a thread of its own.
    pub fn gave_up(&self) -> bool {
        let left = self.thread.left.load(Ordering::Relaxed);
        if let Some(why) = self.watch.give_up(Instant::now(), left) {
            leave(&self.thread);
            errln!("fa-island-host: {why}; the page is given up");
        }
        self.watch.gave_up.get()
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
        on_view(&self.thread, self.id, move |view| {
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
        on_view(&self.thread, self.id, move |view| {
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
        on_view(&self.thread, self.id, move |view| {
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
    pub fn post(&self, script: &str) {
        let script = script.to_string();
        on_view(&self.thread, self.id, move |view| {
            if view.evaluate_script(&script).is_err() {
                errln!("fa-island-host: island call failed");
            }
        });
    }

    /// Runs `js` in the page and hands its result, as JSON, to `done` (called on the island
    /// thread).
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        let js = js.to_string();
        on_view(&self.thread, self.id, move |view| {
            if view.evaluate_script_with_callback(&js, done).is_err() {
                errln!("fa-island-host: island read failed");
            }
        });
    }

    /// Gives the web view the keyboard (WebView2's `MoveFocus`), on the island thread.
    pub fn focus(&self) {
        on_view(&self.thread, self.id, |view| {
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
        queue_on(&self.thread, move || {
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
        on_view(&self.thread, self.id, move |view| {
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
        let (id, n, alone) = (self.id, self.thread.n, self.thread.alone);
        queue_on(&self.thread, move || {
            let view = VIEWS.with(|v| v.borrow_mut().remove(&id));
            let last = VIEWS.with(|v| v.borrow().is_empty());
            // Outside the borrow: destroying a web view sends window messages.
            drop(view);
            if last {
                // Best effort, and only once the thread's last web view is gone: the browser
                // process may still hold files for a moment.
                let _ = std::fs::remove_dir_all(data_dir(n));
                if alone {
                    // SAFETY: ends this thread's own message loop.
                    unsafe { PostQuitMessage(0) };
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watch(asked: bool) -> Watch {
        Watch {
            made_at: Instant::now(),
            wait: START_WAIT,
            asked: Arc::new(AtomicBool::new(asked)),
            gave_up: Cell::new(false),
        }
    }

    /// A page that asked for no file is given up once its wait is over, not before, and
    /// only once; one that asked is not, whatever the time.
    #[test]
    fn a_page_that_asked_for_nothing_in_its_wait_is_given_up_once() {
        let silent = watch(false);
        let at = silent.made_at;
        assert_eq!(silent.give_up(at + START_WAIT / 2, false), None);
        assert_eq!(
            silent.give_up(at + START_WAIT, false),
            Some("the page did not start")
        );
        assert!(silent.gave_up.get());
        assert_eq!(silent.give_up(at + START_WAIT * 2, true), None, "only once");
        let started = watch(true);
        assert_eq!(
            started.give_up(started.made_at + START_WAIT * 10, false),
            None
        );
    }

    /// A page that started is given up when its island thread was left: its scripts wait
    /// behind the build that holds the thread.
    #[test]
    fn a_page_on_a_left_thread_is_given_up_though_it_started() {
        let started = watch(true);
        let at = started.made_at;
        assert_eq!(
            started.give_up(at, true),
            Some("its island thread was left")
        );
        assert_eq!(started.give_up(at, true), None);
    }

    /// Each island thread has a user-data folder of its own: a new one never waits on the
    /// browser process of one that was left.
    #[test]
    fn each_island_thread_has_a_user_data_folder_of_its_own() {
        assert_ne!(data_dir(1), data_dir(2));
        assert!(data_dir(2).starts_with(std::env::temp_dir()));
    }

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
        // (The other tests of this module do not leave a thread: it is the same throughout.)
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
