//! The IME matrix's keys and its reference on Windows (y78ybh, UI-S1.8): keys typed through the
//! OS (`SendInput`), each the virtual key and scan code the active layout gives a letter, as a
//! keyboard's; the input method switched as the language bar does (`WM_INPUTLANGCHANGEREQUEST`
//! to the window with the keyboard, then the IME's own on key); and a RichEdit control
//! (msftedit) in a window of the test's own, the input methods' own kind of client. The control
//! talks to the input method through IMM32, where TSF's input methods run too: a key the input
//! method takes comes to it as `VK_PROCESSKEY`, so a Pause taken in a reading is still seen.

use super::plan::{Input, Key};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Input::Ime::{
    CPS_CANCEL, GCS_COMPSTR, ImmGetCompositionStringW, ImmGetContext, ImmGetOpenStatus,
    ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ACTIVATE_KEYBOARD_LAYOUT_FLAGS, GetKeyboardLayout, GetKeyboardLayoutList, HKL, INPUT, INPUT_0,
    INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, LoadKeyboardLayoutW,
    MAPVK_VK_TO_VSC, MapVirtualKeyExW, SendInput, SetFocus, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE,
    VK_HANGUL, VK_IME_OFF, VK_IME_ON, VK_MENU, VK_PAUSE, VK_PROCESSKEY, VK_RETURN, VK_SHIFT,
    VK_TAB, VkKeyScanExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, ES_MULTILINE, ES_WANTRETURN, EnumWindows,
    GUITHREADINFO, GetClientRect, GetForegroundWindow, GetGUIThreadInfo, GetMessageW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, KillTimer,
    MSG, PostMessageW, PostQuitMessage, RegisterClassW, SC_KEYMENU, SetForegroundWindow, SetTimer,
    SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_DESTROY,
    WM_INPUTLANGCHANGEREQUEST, WM_KEYDOWN, WM_SETFOCUS, WM_SYSCOMMAND, WNDCLASSW, WS_CHILD,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{BOOL, PCWSTR, w};

fn send(inputs: &[INPUT]) -> Result<(), String> {
    // SAFETY: a slice of initialised INPUTs and their size; SendInput reads them only.
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(format!("SendInput took {sent} of {} inputs", inputs.len()))
    }
}

fn input(vk: VIRTUAL_KEY, hkl: HKL, up: bool) -> INPUT {
    // SAFETY: a lookup in the layout's table.
    let scan = unsafe { MapVirtualKeyExW(vk.0 as u32, MAPVK_VK_TO_VSC, Some(hkl)) } as u16;
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                ..Default::default()
            },
        },
    }
}

/// Key `vk` pressed and let go with `mods` held (pressed before it, let go after it).
fn chord(vk: VIRTUAL_KEY, mods: &[VIRTUAL_KEY], hkl: HKL) -> Result<(), String> {
    let mut all: Vec<INPUT> = mods.iter().map(|&m| input(m, hkl, false)).collect();
    all.push(input(vk, hkl, false));
    all.push(input(vk, hkl, true));
    all.extend(mods.iter().rev().map(|&m| input(m, hkl, true)));
    send(&all)
}

/// The layouts and input methods of the matrix, by their keyboard layout ids.
pub struct Layouts {
    loaded: Vec<(Input, HKL)>,
}

impl Layouts {
    /// Each one's handle, as the user's language list has it (s1-ime.yml sets the list).
    pub fn load() -> Result<Self, String> {
        let mut loaded = Vec::new();
        for (input, id) in [
            (Input::TurkishQ, w!("0000041F")),
            (Input::TurkishF, w!("0001041F")),
            (Input::Japanese, w!("00000411")),
            (Input::Chinese, w!("00000804")),
            (Input::Korean, w!("00000412")),
        ] {
            // SAFETY: a layout id string; the handle is the system's, the same in every process.
            let hkl = unsafe { LoadKeyboardLayoutW(id, ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)) }
                .map_err(|e| format!("{}: no layout: {e}", input.name()))?;
            loaded.push((input, hkl));
        }
        Ok(Layouts { loaded })
    }

    fn hkl(&self, input: Input) -> HKL {
        self.loaded
            .iter()
            .find(|(i, _)| *i == input)
            .map(|(_, h)| *h)
            .expect("every input is loaded")
    }

    /// The input methods this user has, as words (for the run's log).
    pub fn listed() -> String {
        let mut all = [HKL::default(); 32];
        // SAFETY: a buffer of HKLs and its length.
        let n = unsafe { GetKeyboardLayoutList(Some(&mut all)) }.max(0) as usize;
        all[..n]
            .iter()
            .map(|h| format!("{:08x}", h.0 as usize))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The foreground window, as words: its title and process.
pub fn foreground() -> String {
    // SAFETY: plain queries of the foreground window.
    unsafe {
        let top = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(top, Some(&mut pid));
        format!(
            "{:?} of process {pid} (this one {})",
            text_of(top),
            std::process::id()
        )
    }
}

/// Window `top` made the foreground one, as the app's own `window.activate` does it: a key
/// pressed first (Windows lets the process that typed last take the foreground). Nothing when it
/// is already.
/// Scratch trace (0f6oi8): the Pauses after a window was brought to the front, still to write.
static TRACE_LEFT: AtomicU32 = AtomicU32::new(0);

/// Scratch trace (0f6oi8): the next Pauses (and language requests) written, from GPUI's field's
/// start.
pub fn trace_next_pauses() {
    TRACE_LEFT.store(8, Ordering::Relaxed);
}

/// Scratch trace (qlbceb): a clipboard cell's key, written before and after it is sent while the
/// trace's budget lasts.
pub fn traced(what: &str, press: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let trace = TRACE_LEFT
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
        .is_ok();
    if trace {
        eprintln!("harness {what}: before, {}", front_and_focus());
    }
    let sent = press();
    if trace {
        eprintln!("harness {what}: sent, {}", front_and_focus());
    }
    sent
}

/// Scratch trace (0f6oi8): the performance counter in ms, as the field writes it.
fn qpc() -> String {
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let (mut n, mut f) = (0i64, 0i64);
    // SAFETY: plain queries into locals.
    unsafe {
        let _ = QueryPerformanceCounter(&mut n);
        let _ = QueryPerformanceFrequency(&mut f);
    }
    format!("{:.3}", n as f64 * 1000.0 / f.max(1) as f64)
}

/// Scratch trace (0f6oi8): the foreground window and the foreground thread's focus.
fn front_and_focus() -> String {
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: plain queries; `info` is sized as asked.
    unsafe {
        let front = GetForegroundWindow();
        let ok = GetGUIThreadInfo(0, &mut info).is_ok();
        format!(
            "at {} ms: the foreground {:#x}, its thread's focus {:#x} active {:#x} (read {ok})",
            qpc(),
            front.0 as isize,
            info.hwndFocus.0 as isize,
            info.hwndActive.0 as isize
        )
    }
}

pub fn to_the_front(top: isize) -> Result<(), String> {
    let top = HWND(top as *mut _);
    // SAFETY: a plain query.
    if unsafe { GetForegroundWindow() } == top {
        return Ok(());
    }
    eprintln!(
        "harness to the front of {:#x}: before Alt, {}",
        top.0 as isize,
        front_and_focus()
    );
    chord(VK_MENU, &[], HKL::default())?;
    // SAFETY: a top-level window; a window of another process may be made the foreground one
    // after a key of this one's.
    unsafe {
        let _ = SetForegroundWindow(top);
    }
    eprintln!(
        "harness to the front: after SetForegroundWindow, {}",
        front_and_focus()
    );
    TRACE_LEFT.store(4, Ordering::Relaxed);
    // SAFETY: a plain query.
    if unsafe { GetForegroundWindow() } != top {
        return Err(format!("did not come to the front ({})", foreground()));
    }
    Ok(())
}

/// The shown top-level window of process `pid` (GPUI's field, which has one).
pub fn window_of(pid: u32) -> Result<isize, String> {
    unsafe extern "system" fn each(w: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the (pid, window) pair below, for the enumeration's length.
        let found = unsafe { &mut *(found.0 as *mut (u32, isize)) };
        let mut pid = 0u32;
        // SAFETY: plain queries of a window.
        unsafe { GetWindowThreadProcessId(w, Some(&mut pid)) };
        if pid == found.0 && unsafe { IsWindowVisible(w) }.as_bool() {
            found.1 = w.0 as isize;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut found = (pid, 0isize);
    // SAFETY: the callback reads and writes `found` only while EnumWindows runs.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
    match found.1 {
        0 => Err(format!("no shown window of process {pid}")),
        w => Ok(w),
    }
}

/// The window with the keyboard: the foreground window's focus, or the foreground window.
fn keyboard_window() -> HWND {
    // SAFETY: plain queries of the foreground window and its thread.
    unsafe {
        let top = GetForegroundWindow();
        let thread = GetWindowThreadProcessId(top, None);
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        match GetGUIThreadInfo(thread, &mut info) {
            Ok(()) if !info.hwndFocus.is_invalid() => info.hwndFocus,
            _ => top,
        }
    }
}

/// The keyboard of the window with the keyboard, on `input`'s layout and input method.
pub struct Keyboard<'a> {
    layouts: &'a Layouts,
    input: Input,
}

impl<'a> Keyboard<'a> {
    /// The keys of `input`'s layout, with no switch.
    pub fn on(layouts: &'a Layouts, input: Input) -> Self {
        Keyboard { layouts, input }
    }

    /// `input` made the active one for the window with the keyboard, as the language bar does.
    /// The request is a posted message; the input method it starts may not take keys at once
    /// (the caller waits for a mark after it, then presses [`Keyboard::ime_on`]).
    ///
    /// It returns once the window's thread has the layout. A key typed while the thread is still
    /// to take the request waits in its queue through the switch, and was seen lost there: GPUI's
    /// field, busy 8 ms after its start, took the request after the first Pause had come and
    /// never had the Pause (0f6oi8, run 52944829746).
    pub fn switch(layouts: &'a Layouts, input: Input) -> Result<Self, String> {
        let hkl = layouts.hkl(input);
        let window = keyboard_window();
        if TRACE_LEFT.load(Ordering::Relaxed) > 0 {
            eprintln!(
                "harness language request {:#x} to {:#x}, {}",
                hkl.0 as usize,
                window.0 as isize,
                front_and_focus()
            );
        }
        // SAFETY: a message posted to a window; the HKL goes in its lParam as the docs say.
        unsafe {
            PostMessageW(
                Some(window),
                WM_INPUTLANGCHANGEREQUEST,
                WPARAM(0),
                LPARAM(hkl.0 as isize),
            )
        }
        .map_err(|e| format!("{}: the language request: {e}", input.name()))?;
        // SAFETY: a plain query of the window's thread.
        let thread = unsafe { GetWindowThreadProcessId(window, None) };
        let has = || {
            // SAFETY: a plain query of a thread's layout.
            unsafe { GetKeyboardLayout(thread) }
        };
        let by = std::time::Instant::now() + Duration::from_millis(super::driven::WAIT_MS);
        while has() != hkl {
            if std::time::Instant::now() > by {
                return Err(format!(
                    "{}: the window's thread did not take layout {:08x} in {} s (it has {:08x})",
                    input.name(),
                    hkl.0 as usize,
                    super::driven::WAIT_MS / 1000,
                    has().0 as usize
                ));
            }
            // The deadline is above; no event says another thread's layout changed.
            // sleep-ok: polling another process's thread's layout, there is no event to wait on
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(Keyboard { layouts, input })
    }

    /// The input method's on key: its kana, pinyin or Hangul mode.
    pub fn ime_on(&self) -> Result<(), String> {
        chord(VK_IME_ON, &[], self.layouts.hkl(self.input))
    }

    /// The input method put in its kana, pinyin or Hangul mode again, it having taken no key.
    /// Microsoft's Korean IME was seen stuck in English mode with its off and on keys: its
    /// Hangul key switches between the two. The others get their off and on keys.
    pub fn ime_again(&self) -> Result<(), String> {
        let hkl = self.layouts.hkl(self.input);
        match self.input {
            Input::Korean => chord(VK_HANGUL, &[], hkl),
            _ => chord(VK_IME_OFF, &[], hkl).and_then(|()| chord(VK_IME_ON, &[], hkl)),
        }
    }

    /// The layout the window with the keyboard has now, as its id (for the run's log).
    pub fn active() -> String {
        // SAFETY: plain queries of a window's thread and its layout.
        let hkl = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(keyboard_window(), None)) };
        format!("{:08x}", hkl.0 as usize)
    }

    /// Key `k` pressed and let go: a letter as the virtual key and the modifiers the layout
    /// gives it.
    pub fn press(&self, k: Key) -> Result<(), String> {
        let hkl = self.layouts.hkl(self.input);
        match k {
            Key::Char(c) => {
                let mut units = [0u16; 2];
                let units = c.encode_utf16(&mut units);
                if units.len() != 1 {
                    return Err(format!("{c:?} is no key"));
                }
                // SAFETY: a lookup in the layout's table.
                let scan = unsafe { VkKeyScanExW(units[0], hkl) };
                if scan == -1 {
                    return Err(format!("{c:?}: no key on {}", self.input.name()));
                }
                let vk = VIRTUAL_KEY((scan & 0xff) as u16);
                let shift = (scan >> 8) & 0xff;
                let mut mods = Vec::new();
                if shift & 1 != 0 {
                    mods.push(VK_SHIFT);
                }
                if shift & 2 != 0 {
                    mods.push(VK_CONTROL);
                }
                if shift & 4 != 0 {
                    mods.push(VK_MENU);
                }
                chord(vk, &mods, hkl)
            }
            Key::Tab => chord(VK_TAB, &[], hkl),
            Key::Return => chord(VK_RETURN, &[], hkl),
            Key::Escape => chord(VK_ESCAPE, &[], hkl),
            Key::Pause => {
                let trace = TRACE_LEFT
                    .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
                    .is_ok();
                if trace {
                    eprintln!("harness Pause: before, {}", front_and_focus());
                }
                let sent = chord(VK_PAUSE, &[], hkl);
                if trace {
                    eprintln!("harness Pause: sent, {}", front_and_focus());
                }
                sent
            }
            other => Err(format!("{other:?} is not a key of the IME matrix")),
        }
    }

    /// Each of `keys` pressed, in order.
    pub fn type_keys(&self, keys: &[Key]) -> Result<(), String> {
        keys.iter().try_for_each(|&k| self.press(k))
    }
}

/// What the reference held at a Pause key.
pub struct Held {
    pub text: String,
    /// The input method took the Pause itself (it came as `VK_PROCESSKEY` with Pause's scan
    /// code): a reading was still open, and is not in `text`.
    pub eaten: bool,
    /// How many keys since the last Pause the input method took (`VK_PROCESSKEY`).
    pub ime_took: u32,
    /// Whether the control's input method was on (IMM32's open status, which TSF keeps).
    pub open: bool,
}

/// The reference: a RichEdit control in a window of the test's own, on a thread of its own that
/// runs its messages. Each Pause key it gets is answered with what it holds then (no input
/// method composes with Pause, so it comes after every key before it), and empties it; a cell
/// with no Pause, once its text has come (`settled`).
pub struct RichEdit {
    top: isize,
    said: Receiver<Result<Held, String>>,
    /// A cell that ends on its text (`settled`): how many keys, and the text's end.
    wants: Sender<(u32, String)>,
}

/// The control's key downs since its last answer, for a wait's account of itself.
static DOWNS: AtomicU32 = AtomicU32::new(0);

/// A key down that is a modifier's, by its scan code (Shift, Ctrl, Alt, the Windows keys): not
/// one of a cell's keys.
fn modifier(scan: u32) -> bool {
    matches!(scan, 0x2a | 0x36 | 0x1d | 0x38 | 0x5b | 0x5c)
}

/// The control, for its window to hand the keyboard on to it.
static EDIT: AtomicIsize = AtomicIsize::new(0);

/// The control keeps its text at a Pause key (the clipboard cells: a copy's cell reads what the
/// paste before it left), [`RichEdit::keep`].
static KEEP: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn top_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // The window brought to the front gets the keyboard itself: the control is given it, as a
    // dialog gives its last focused control.
    let edit = EDIT.load(Ordering::Relaxed);
    if msg == WM_SETFOCUS && edit != 0 {
        // SAFETY: on the window's own thread, to its own control.
        let _ = unsafe { SetFocus(Some(HWND(edit as *mut _))) };
        return LRESULT(0);
    }
    // No keyboard menu: the Alt that brings the window to the front may reach it, and a menu
    // loop would take every key after it.
    if msg == WM_SYSCOMMAND && (wp.0 & 0xfff0) as u32 == SC_KEYMENU {
        return LRESULT(0);
    }
    if msg == WM_DESTROY {
        // SAFETY: on the window's own thread.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: the window's own message, passed on.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn text_of(edit: HWND) -> String {
    // SAFETY: a buffer one longer than the text, as GetWindowTextW wants.
    let text = unsafe {
        let n = GetWindowTextLengthW(edit).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let got = GetWindowTextW(edit, &mut buf).max(0) as usize;
        String::from_utf16_lossy(&buf[..got])
    };
    // RichEdit's paragraphs end in CR: a line break as the islands' boxes have it.
    text.replace("\r\n", "\n").replace('\r', "\n")
}

impl RichEdit {
    pub fn start() -> Result<Self, String> {
        let (tell, said) = channel();
        let (shown, top) = channel();
        let (wants, wanted) = channel::<(u32, String)>();
        std::thread::spawn(move || {
            let made = (|| -> Result<(HWND, HWND), String> {
                // SAFETY: the window, its class and its control made on this thread, which
                // runs their messages below and nothing else.
                unsafe {
                    LoadLibraryW(w!("Msftedit.dll")).map_err(|e| format!("Msftedit.dll: {e}"))?;
                    let instance = GetModuleHandleW(PCWSTR::null()).map_err(|e| e.to_string())?;
                    let class = w!("ime-reference");
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(top_proc),
                        hInstance: instance.into(),
                        lpszClassName: class,
                        ..Default::default()
                    };
                    if RegisterClassW(&wc) == 0 {
                        return Err("the window's class was not registered".into());
                    }
                    let top = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        class,
                        w!("ime-reference"),
                        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                        0,
                        0,
                        640,
                        240,
                        None,
                        None,
                        Some(instance.into()),
                        None,
                    )
                    .map_err(|e| format!("the window: {e}"))?;
                    let mut r = RECT::default();
                    GetClientRect(top, &mut r).map_err(|e| e.to_string())?;
                    let edit = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        w!("RICHEDIT50W"),
                        PCWSTR::null(),
                        WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_MULTILINE | ES_WANTRETURN) as u32),
                        0,
                        0,
                        r.right - r.left,
                        r.bottom - r.top,
                        Some(top),
                        None,
                        Some(instance.into()),
                        None,
                    )
                    .map_err(|e| format!("the RichEdit control: {e}"))?;
                    EDIT.store(edit.0 as isize, Ordering::Relaxed);
                    SetFocus(Some(edit)).map_err(|e| format!("the control's focus: {e}"))?;
                    Ok((top, edit))
                }
            })();
            let (top, edit) = match made {
                Ok(m) => m,
                Err(e) => {
                    let _ = shown.send(Err(e));
                    return;
                }
            };
            let _ = shown.send(Ok(top.0 as isize));
            // SAFETY: a lookup in the active layout's table.
            let pause_scan = unsafe { MapVirtualKeyExW(VK_PAUSE.0 as u32, MAPVK_VK_TO_VSC, None) };
            let mut ime_took = 0;
            let mut downs = 0;
            let mut want: Option<(u32, String)> = None;
            let mut msg = MSG::default();
            // SAFETY: this thread's own message queue.
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                // A wait asked for: looked at after every message, and at a timer's at the
                // least, as the input method's text may come with none of this thread's own.
                if msg.message == WM_APP {
                    want = wanted.try_iter().last().or(want);
                    // SAFETY: a timer of this thread's own window.
                    unsafe { SetTimer(Some(top), 1, 50, None) };
                }
                let scan = ((msg.lParam.0 as usize >> 16) & 0xff) as u32;
                let down = msg.message == WM_KEYDOWN;
                let processed = down && msg.wParam.0 == VK_PROCESSKEY.0 as usize;
                let eaten = processed && scan == pause_scan;
                if down && (msg.wParam.0 == VK_PAUSE.0 as usize || eaten) {
                    let text = text_of(edit);
                    // SAFETY: the control is this thread's; its input context is let go. A
                    // reading the Pause was taken in is dropped, as the page's box drops it
                    // when it is emptied.
                    let open = unsafe {
                        let himc = ImmGetContext(edit);
                        let open = ImmGetOpenStatus(himc).as_bool();
                        if eaten {
                            let _ = ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
                        }
                        let _ = ImmReleaseContext(edit, himc);
                        open
                    };
                    let emptied = if KEEP.load(Ordering::Relaxed) {
                        Ok(())
                    } else {
                        // SAFETY: the control is this thread's.
                        unsafe { SetWindowTextW(edit, w!("")) }
                    };
                    let _ = tell.send(
                        emptied
                            .map(|()| Held {
                                text,
                                eaten,
                                ime_took,
                                open,
                            })
                            .map_err(|e| e.to_string()),
                    );
                    ime_took = 0;
                    downs = 0;
                    if !eaten {
                        continue;
                    }
                } else {
                    if processed {
                        ime_took += 1;
                    }
                    if down && !modifier(scan) {
                        downs += 1;
                    }
                }
                DOWNS.store(downs, Ordering::Relaxed);
                // SAFETY: a message of this thread's queue, passed on as a message loop does.
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let Some((keys, ends)) = &want else { continue };
                if downs < *keys {
                    continue;
                }
                let text = text_of(edit);
                // SAFETY: the control is this thread's; its input context is let go.
                let (open, reading) = unsafe {
                    let himc = ImmGetContext(edit);
                    let open = ImmGetOpenStatus(himc).as_bool();
                    let reading = ImmGetCompositionStringW(himc, GCS_COMPSTR, None, 0);
                    let _ = ImmReleaseContext(edit, himc);
                    (open, reading > 0)
                };
                if reading || !text.ends_with(ends.as_str()) {
                    continue;
                }
                // SAFETY: the control and the timer are this thread's.
                let emptied = unsafe {
                    let _ = KillTimer(Some(top), 1);
                    SetWindowTextW(edit, w!(""))
                };
                let _ = tell.send(
                    emptied
                        .map(|()| Held {
                            text,
                            eaten: false,
                            ime_took,
                            open,
                        })
                        .map_err(|e| e.to_string()),
                );
                ime_took = 0;
                downs = 0;
                want = None;
            }
        });
        let top = top
            .recv_timeout(Duration::from_millis(super::driven::WAIT_MS))
            .map_err(|_| "the reference window was not made in time".to_string())??;
        Ok(RichEdit { top, said, wants })
    }

    /// The window made the foreground one, as the app's own `window.activate` does it: a key
    /// pressed first (Windows lets the process that typed last take the foreground). Nothing
    /// when it is already.
    pub fn to_the_front(&self) -> Result<(), String> {
        to_the_front(self.top).map_err(|e| format!("the reference window {e}"))
    }

    /// From now on a Pause key leaves the control's text as it is (the clipboard cells).
    pub fn keep(&self) {
        KEEP.store(true, Ordering::Relaxed);
    }

    /// The control emptied (and its undo with it), as a clipboard cell's start.
    pub fn clear(&self) -> Result<(), String> {
        // SAFETY: WM_SETTEXT sent to the control; its thread runs its messages.
        unsafe { SetWindowTextW(HWND(EDIT.load(Ordering::Relaxed) as *mut _), w!("")) }
            .map_err(|e| format!("the RichEdit control not emptied: {e}"))
    }

    /// What the control holds once `keys` keys have come since its last answer, no reading is
    /// open and its text ends with `ends`: a cell typed with no Pause.
    pub fn settled(&self, keys: usize, ends: &str) -> Result<Held, String> {
        let _ = self.wants.send((keys as u32, ends.to_string()));
        // SAFETY: a message posted to the window's thread, which takes the wait from it.
        unsafe { PostMessageW(Some(HWND(self.top as *mut _)), WM_APP, WPARAM(0), LPARAM(0)) }
            .map_err(|e| format!("the reference window: {e}"))?;
        self.held().map_err(|e| {
            format!(
                "{e}; {} key downs came, it waited for {keys} and {ends:?}",
                DOWNS.load(Ordering::Relaxed)
            )
        })
    }

    /// What the control held at the next Pause key; with none, what it holds now.
    pub fn held(&self) -> Result<Held, String> {
        self.said
            .recv_timeout(Duration::from_millis(super::driven::WAIT_MS))
            .map_err(|_| {
                format!(
                    "the reference said nothing in {} ms (the keyboard's layout {}; it holds \
                     {:?}; the foreground window {})",
                    super::driven::WAIT_MS,
                    Keyboard::active(),
                    text_of(HWND(EDIT.load(Ordering::Relaxed) as *mut _)),
                    foreground()
                )
            })?
    }
}

impl Drop for RichEdit {
    fn drop(&mut self) {
        // SAFETY: a message posted to the window; its thread ends when it is gone.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.top as *mut _)),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}
