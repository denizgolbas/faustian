//! The end of the user's session on Windows (yhlmru): logging off, shutting down or restarting
//! the machine. Faustian starts the hub with no console (`DETACHED_PROCESS`, `CREATE_NO_WINDOW`),
//! so no console event (`CTRL_LOGOFF_EVENT`, `CTRL_SHUTDOWN_EVENT`) reaches it; Windows tells
//! the session's end to top-level windows instead, hidden ones too (`WM_QUERYENDSESSION`, then
//! `WM_ENDSESSION`). The hub has one for that: a window no one sees, on a thread of its own
//! with its message loop ([`listen`]).
//!
//! - Not a message-only window (`HWND_MESSAGE`): those get no broadcast, so neither message.
//! - Seen nowhere: never shown (no `WS_VISIBLE`), no title, a tool window (`WS_EX_TOOLWINDOW`:
//!   not in the taskbar nor in Alt+Tab), never activated (`WS_EX_NOACTIVATE`).
//! - `WM_QUERYENDSESSION`: yes; the hub never holds the session up.
//! - `WM_ENDSESSION` that ends the session: the hub is told ([`SessionEnd::ended`]) and stops
//!   as on a signal; the window answers once the hub has stopped, at most [`HOLD`] later.
//! - No window (it could not be made, or its thread ended): the hub runs on all the same, and
//!   `hub.metrics` says why (`sessionEnd`, [`SessionEnd::note`]).

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use faustian_hub_wire::Note;
use serde_json::Value;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassExW,
    WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

/// The session window's class: a test finds the hub's window by it, and sends it what Windows
/// sends.
pub const CLASS: &str = "FaustianHubSession";

/// How long the window holds `WM_ENDSESSION` at most while the hub stops. Once the window
/// answers it, Windows may end the process at any moment, so it answers only once the hub has
/// stopped: its agents and terminals ended (a second each, at once) and its files written,
/// about 2 s. Windows gives a window 5 s before it says the app keeps the session from ending
/// and offers to end it anyway; 4 s stays inside that, with room for a busy machine.
pub const HOLD: Duration = Duration::from_secs(4);

/// The hub's ear for the session's end ([`listen`]).
pub struct SessionEnd {
    /// Says once when the session ends; `None` without a window.
    pub ended: Option<UnboundedReceiver<()>>,
    /// What `hub.metrics` says (`sessionEnd`): `"window"`, or `"no window: …"` and why.
    pub note: Note,
    /// The hub has stopped once this is dropped: the window answers `WM_ENDSESSION` then.
    pub finished: Finished,
}

/// Dropped when the hub has stopped ([`SessionEnd::finished`]).
pub struct Finished(Arc<Done>);

impl Drop for Finished {
    fn drop(&mut self) {
        *self.0.stopped.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.0.cv.notify_all();
    }
}

#[derive(Default)]
struct Done {
    stopped: Mutex<bool>,
    cv: Condvar,
}

impl Done {
    /// Until the hub has stopped, at most `limit`.
    fn wait(&self, limit: Duration) {
        let stopped = self.stopped.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.cv.wait_timeout_while(stopped, limit, |s| !*s);
    }
}

/// What the window's procedure reaches: it has no other way to the hub.
struct Shared {
    tell: UnboundedSender<()>,
    done: Arc<Done>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

/// Makes the session window on a thread of its own and waits (at most 5 s) to know whether it
/// was made.
pub fn listen() -> SessionEnd {
    let note: Note = Arc::new(Mutex::new(Value::from("no window: not made yet")));
    let done = Arc::new(Done::default());
    let (tell, ended) = unbounded_channel();
    *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Shared {
        tell,
        done: done.clone(),
    });
    let say = |v: String| *note.lock().unwrap_or_else(|e| e.into_inner()) = Value::from(v);
    let (made_tx, made) = std::sync::mpsc::channel::<Result<(), String>>();
    let later = note.clone();
    let spawned = std::thread::Builder::new()
        .name("faustiand-session".into())
        .spawn(move || {
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if let Err(why) = make_window() {
                    let _ = made_tx.send(Err(why));
                    return None;
                }
                let _ = made_tx.send(Ok(()));
                Some(pump())
            }));
            let why = match ran {
                Ok(None) => return,
                Ok(Some(why)) => why,
                Err(_) => "its thread panicked".to_string(),
            };
            *later.lock().unwrap_or_else(|e| e.into_inner()) =
                Value::from(format!("no window: {why}"));
        });
    let ended = match spawned {
        Err(e) => {
            say(format!("no window: no thread for it ({e})"));
            None
        }
        Ok(_) => match made.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => {
                say("window".into());
                Some(ended)
            }
            Ok(Err(why)) => {
                say(format!("no window: {why}"));
                None
            }
            Err(_) => {
                say("no window: not made within 5 s".into());
                None
            }
        },
    };
    SessionEnd {
        ended,
        note,
        finished: Finished(done),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// The hidden top-level window, on this thread.
fn make_window() -> Result<HWND, String> {
    let class = wide(CLASS);
    // SAFETY: plain Win32 calls; the structure and the class name live across them, and the
    // system copies the name.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(procedure),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        if RegisterClassExW(&wc) == 0 {
            let e = GetLastError();
            if e != ERROR_CLASS_ALREADY_EXISTS {
                return Err(format!("RegisterClassExW failed ({e})"));
            }
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return Err(format!("CreateWindowExW failed ({})", GetLastError()));
        }
        Ok(hwnd)
    }
}

/// The window's message loop, until it ends: why it did.
fn pump() -> String {
    // SAFETY: a zeroed MSG is a valid one to be filled; the loop is this thread's own.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        loop {
            match GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) {
                0 => return "its message loop was told to quit".into(),
                -1 => return format!("GetMessageW failed ({})", GetLastError()),
                _ => {
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

/// The window's procedure. It must not panic (a panic cannot leave it): no unwrap.
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        // Yes: the hub never holds the session up.
        WM_QUERYENDSESSION => 1,
        // `w` is nonzero when the session does end (zero: another app held it up, it goes on).
        WM_ENDSESSION => {
            if w != 0 {
                let shared = SHARED
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                    .map(|s| (s.tell.clone(), s.done.clone()));
                if let Some((tell, done)) = shared {
                    let _ = tell.send(());
                    done.wait(HOLD);
                }
            }
            0
        }
        // SAFETY: the system's default for every other message, with what it gave.
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}
