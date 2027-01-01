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
//! their scripts wait behind the build that holds it). The next island starts the next
//! generation: one new island thread with one new user-data folder (one browser process more,
//! about 205 MB of working set on the runners), which every later island shares until it is
//! left too. A left thread ends, and its folder goes, once its last web view is gone; a folder
//! a process left behind (its browser still held it as it ended) goes at the next start.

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

/// An island thread, one generation of islands: its Windows thread id, the way to hand it a
/// job, which one of the process it is (its user-data folder's name) and whether it was left
/// ([`leave`]: it ends with its last web view).
struct IslandThread {
    id: u32,
    jobs: Mutex<mpsc::Sender<Job>>,
    n: usize,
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

/// The island thread a new island goes to: the current generation's, started if there is none
/// (the first island, and the first after a thread was left).
fn island_thread() -> Option<Arc<IslandThread>> {
    let mut current = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
    current_or_started(&mut current, start_thread)
}

/// The thread in `current`, or one `start`ed into it when there is none.
fn current_or_started<T>(
    current: &mut Option<Arc<T>>,
    start: impl FnOnce() -> Option<T>,
) -> Option<Arc<T>> {
    if current.is_none() {
        *current = start().map(Arc::new);
    }
    current.clone()
}

/// Takes `thread` out of `current` if it is the one there: the next island starts another.
fn forget<T>(current: &mut Option<Arc<T>>, thread: &Arc<T>) {
    if current.as_ref().is_some_and(|c| Arc::ptr_eq(c, thread)) {
        *current = None;
    }
}

/// Leaves `thread` with the islands it has (their pages are given up, [`Web::gave_up`]): no
/// island starts on it any more; the next one starts the next generation. Its jobs stay
/// queued there and run if it ever comes back.
fn leave(thread: &Arc<IslandThread>) {
    thread.left.store(true, Ordering::Relaxed);
    forget(
        &mut CURRENT.lock().unwrap_or_else(|e| e.into_inner()),
        thread,
    );
}

/// Starts the next island thread of the process: a message loop that runs its jobs, until a
/// left thread's last web view goes ([`Web`]'s drop). The process's first one first removes
/// the user-data folders processes that ended left behind ([`sweep`]).
fn start_thread() -> Option<IslandThread> {
    static SWEPT: std::sync::Once = std::sync::Once::new();
    SWEPT.call_once(|| sweep(&std::env::temp_dir()));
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
                // A thread that was not left is never ended: it goes with the process.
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
        left: AtomicBool::new(false),
    })
}

/// The name of island thread `n`'s user-data folder in process `pid` ([`data_dir`]).
fn folder_name(pid: u32, n: usize) -> String {
    format!("faustian-islands-{pid}-{n}")
}

/// The process whose island folder `name` is, if it is one ([`folder_name`]).
fn folder_pid(name: &str) -> Option<u32> {
    let (pid, n) = name.strip_prefix("faustian-islands-")?.split_once('-')?;
    n.parse::<usize>().ok()?;
    pid.parse().ok()
}

/// Removes the island folders under `temp` of processes that are no longer running: a process
/// that ends leaves its last generation's folder (its browser process still holds it as the
/// process goes), and a left one whose thread never came back. Best effort.
fn sweep(temp: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(temp) else {
        return;
    };
    let me = std::process::id();
    for e in entries.flatten() {
        let name = e.file_name();
        let Some(pid) = name.to_str().and_then(folder_pid) else {
            continue;
        };
        if pid != me && !running(pid) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Whether process `pid` is running now.
fn running(pid: u32) -> bool {
    use windows::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER},
        System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    /// `STILL_ACTIVE`: the exit code of a process that has not ended.
    const STILL_ACTIVE: u32 = 259;
    // SAFETY: the process is opened only to read its exit code, into a u32, and closed.
    unsafe {
        let h = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => h,
            // No such process. Any other refusal (another user's): kept, as running.
            Err(e) => return e.code() != ERROR_INVALID_PARAMETER.to_hresult(),
        };
        let mut code = 0u32;
        let read = GetExitCodeProcess(h, &mut code).is_ok();
        let _ = CloseHandle(h);
        !read || code == STILL_ACTIVE
    }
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

/// The user-data folder of island thread `n`: one browser process each, so that a new
/// generation does not wait on the one a thread left behind holds.
fn data_dir(n: usize) -> PathBuf {
    std::env::temp_dir().join(folder_name(std::process::id(), n))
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

// The windows crate's value, where it has one.
const _: () =
    assert!(crate::imc::SET_OPEN == windows::Win32::UI::Input::Ime::IMC_SETOPENSTATUS as usize);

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
    if crate::cancel_reading_with(&mut |what, value| control(ime, what, value)) == Some(false) {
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

/// The host of `start` (`faustian-island://shell.localhost/index.html`: `shell.localhost`), or
/// all of it when it has none.
fn island_name(start: &str) -> String {
    let rest = start.split_once("://").map_or(start, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

/// Whether an island's page started, watched from the window's thread ([`Web::gave_up`]).
struct Watch {
    made_at: Instant,
    wait: Duration,
    asked: Arc<AtomicBool>,
    gave_up: Cell<bool>,
    /// Given up only because its island thread was left ([`Watch::left_behind`]).
    for_thread: Cell<bool>,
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
            self.for_thread.set(true);
            "its island thread was left"
        } else {
            return None;
        };
        self.gave_up.set(true);
        Some(why)
    }

    /// Whether it was given up only because its island thread was left: its page started, or
    /// its build waited behind the one that holds the thread, before its own wait was over.
    fn left_behind(&self) -> bool {
        self.for_thread.get()
    }
}

/// One island: its web view lives on its island thread, this is its handle.
pub struct Web {
    id: usize,
    /// Which island it is, for what is said of it: its start URL's host (`shell.localhost`).
    name: String,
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
        let name = island_name(&spec.start);
        let made = Made::default();
        let done = made.clone();
        let asked = Arc::new(AtomicBool::new(false));
        let watch = Watch {
            made_at: Instant::now(),
            wait: START_WAIT,
            asked: asked.clone(),
            gave_up: Cell::new(false),
            for_thread: Cell::new(false),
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
            name,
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
    /// left ([`leave`]): the island the window makes in its place starts the next generation,
    /// one new island thread that every later island shares.
    pub fn gave_up(&self) -> bool {
        let left = self.thread.left.load(Ordering::Relaxed);
        if let Some(why) = self.watch.give_up(Instant::now(), left) {
            leave(&self.thread);
            errln!(
                "fa-island-host: {} (island thread {}): {why}; the page is given up",
                self.name,
                self.thread.n
            );
        }
        self.watch.gave_up.get()
    }

    /// Whether the page was given up only because its island thread was left for another
    /// island's page ([`Web::gave_up`]), not for its own wait: it started, or its build waited
    /// behind the one that holds the thread.
    pub fn left_behind(&self) -> bool {
        self.watch.left_behind()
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
        let (id, n, thread) = (self.id, self.thread.n, self.thread.clone());
        queue_on(&self.thread, move || {
            let view = VIEWS.with(|v| v.borrow_mut().remove(&id));
            let last = VIEWS.with(|v| v.borrow().is_empty());
            // Outside the borrow: destroying a web view sends window messages.
            drop(view);
            if last {
                // Best effort, and only once the thread's last web view is gone: the browser
                // process may still hold files for a moment.
                let _ = std::fs::remove_dir_all(data_dir(n));
                // A left thread takes no island any more: it ends with its last one.
                if thread.left.load(Ordering::Relaxed) {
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
            for_thread: Cell::new(false),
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
        assert!(!started.left_behind(), "not given up yet");
        assert_eq!(
            started.give_up(at, true),
            Some("its island thread was left")
        );
        assert_eq!(started.give_up(at, true), None);
        assert!(started.left_behind(), "given up for its thread alone");
        // One that has not started yet, its build queued behind the one that holds the thread,
        // is given up for the thread too; one whose own wait ran out is given up for itself.
        let queued = watch(false);
        assert_eq!(
            queued.give_up(queued.made_at, true),
            Some("its island thread was left")
        );
        assert!(queued.left_behind());
        let silent = watch(false);
        assert_eq!(
            silent.give_up(silent.made_at + START_WAIT, true),
            Some("the page did not start")
        );
        assert!(!silent.left_behind());
    }

    /// Each island thread has a user-data folder of its own: a new one never waits on the
    /// browser process of one that was left.
    #[test]
    fn each_island_thread_has_a_user_data_folder_of_its_own() {
        assert_ne!(data_dir(1), data_dir(2));
        assert!(data_dir(2).starts_with(std::env::temp_dir()));
    }

    /// Islands share the current generation's thread; once it is left, the next island starts
    /// one new thread, which every later island shares in turn. Leaving a thread that is no
    /// longer the current one changes nothing.
    #[test]
    fn after_a_thread_is_left_the_later_islands_share_one_new_thread() {
        let mut current = None;
        let mut started = 0;
        let mut next = |current: &mut Option<Arc<usize>>| {
            current_or_started(current, || {
                started += 1;
                Some(started)
            })
        };
        let first = next(&mut current).unwrap();
        assert!(Arc::ptr_eq(&first, &next(&mut current).unwrap()));
        forget(&mut current, &first);
        let second = next(&mut current).unwrap();
        assert_eq!(*second, 2, "a new generation");
        assert!(Arc::ptr_eq(&second, &next(&mut current).unwrap()), "shared");
        forget(&mut current, &first);
        assert!(Arc::ptr_eq(&second, &next(&mut current).unwrap()), "still");
        forget(&mut current, &second);
        assert_eq!(*next(&mut current).unwrap(), 3);
    }

    /// The folders the sweep takes are the island folders by their name, with their process;
    /// no other folder of the temp directory is one.
    #[test]
    fn an_island_folder_is_known_by_its_name_and_its_process() {
        assert_eq!(folder_pid(&folder_name(4242, 3)), Some(4242));
        assert!(data_dir(2).ends_with(folder_name(std::process::id(), 2)));
        for other in [
            "faustian-islands-",
            "faustian-islands-12",
            "faustian-islands-x-1",
            "faustian-islands-12-x",
            "faustian-other-12-1",
        ] {
            assert_eq!(folder_pid(other), None, "{other}");
        }
    }

    /// The sweep removes the island folders of processes that are gone, and keeps this
    /// process's and every other folder.
    #[test]
    fn the_sweep_removes_only_the_folders_of_processes_that_are_gone() {
        let temp = std::env::temp_dir().join(format!("fa-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        // A pid no process has: Windows' pids are multiples of 4.
        let gone = temp.join(folder_name(4_000_001, 1));
        let mine = temp.join(folder_name(std::process::id(), 1));
        let other = temp.join("faustian-other");
        for d in [&gone, &mine, &other] {
            std::fs::create_dir_all(d.join("inner")).unwrap();
        }
        sweep(&temp);
        assert!(!gone.exists(), "a gone process's folder goes");
        assert!(mine.exists() && other.exists());
        let _ = std::fs::remove_dir_all(&temp);
    }

    /// What is said of an island is its start URL's host.
    #[test]
    fn an_island_is_named_by_its_start_urls_host() {
        assert_eq!(
            island_name("faustian-island://chat.localhost/index.html?x=1"),
            "chat.localhost"
        );
        assert_eq!(island_name("odd"), "odd");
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
