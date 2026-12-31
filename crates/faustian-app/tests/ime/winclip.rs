//! The clipboard cells' Windows side (y78ybh, UI-S1.8): the clipboard's other end, the keys of
//! the cells, and the menus that open.
//!
//! - The clipboard is written and read through Win32 (`OpenClipboard`, `SetClipboardData`) by a
//!   window of the test's own (a message-only one, on a thread of its own that runs its
//!   messages): text, HTML Format, a picture (PNG and a DIB) and a file (`CF_HDROP`). A copy in
//!   a box shows as the clipboard changing after the test's own write (`WM_CLIPBOARDUPDATE`).
//! - Keys go through the OS (`SendInput`) as a keyboard's: Ctrl with a letter by its virtual key,
//!   Insert as the extended key it is.
//! - A menu is a pop-up window of another process shown (`EVENT_OBJECT_SHOW`, from a WinEvent hook
//!   on a thread of its own); its picture is taken off the runner's own screen, its rectangle only.
//!
//! Only on a CI runner, under the clipboard cells' guards.

use super::driven::WAIT_MS;
use super::plan::Key;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats,
    GetClipboardData, GetClipboardFormatNameW, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_ESCAPE, VK_F10, VK_INSERT, VK_PAUSE, VK_RETURN, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DispatchMessageW, EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW, GA_ROOT, GWL_STYLE, GetAncestor, GetClassNameW,
    GetMessageW, GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    HWND_MESSAGE, IsWindowVisible, MSG, OBJID_WINDOW, PostMessageW, RegisterClassW,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CLIPBOARDUPDATE, WNDCLASSW, WS_POPUP,
};
use windows::core::{PCWSTR, PWSTR, w};

/// How long a copy is waited for: the clipboard changing after the test's own write.
const OWNER_WAIT: Duration = Duration::from_secs(30);

/// How long the clipboard is tried for when another program has it open.
const OPEN_WAIT: Duration = Duration::from_secs(5);

// --- keys -------------------------------------------------------------------------------------

fn input(vk: VIRTUAL_KEY, up: bool, extended: bool) -> INPUT {
    // SAFETY: a lookup in the active layout's table.
    let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

/// Key `vk` pressed and let go with `mods` held.
fn chord(vk: VIRTUAL_KEY, mods: &[VIRTUAL_KEY], extended: bool) -> Result<(), String> {
    let mut all: Vec<INPUT> = mods.iter().map(|&m| input(m, false, false)).collect();
    all.push(input(vk, false, extended));
    all.push(input(vk, true, extended));
    all.extend(mods.iter().rev().map(|&m| input(m, true, false)));
    // SAFETY: a slice of initialised INPUTs and their size; SendInput reads them only.
    let sent = unsafe { SendInput(&all, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == all.len() {
        Ok(())
    } else {
        Err(format!("SendInput took {sent} of {} inputs", all.len()))
    }
}

/// The clipboard cells' keys, typed into the window with the keyboard. A letter with Ctrl is its
/// virtual key (the letter's own on every Latin layout), so no input method composes it.
pub struct Keys;

impl Keys {
    pub fn press(&self, k: Key) -> Result<(), String> {
        super::winkeys::traced(&format!("{k:?}"), || self.press_untraced(k))
    }

    fn press_untraced(&self, k: Key) -> Result<(), String> {
        match k {
            Key::Ctrl(c) if c.is_ascii_alphabetic() => chord(
                VIRTUAL_KEY(c.to_ascii_uppercase() as u16),
                &[VK_CONTROL],
                false,
            ),
            Key::ShiftInsert => chord(VK_INSERT, &[VK_SHIFT], true),
            Key::ShiftF10 => chord(VK_F10, &[VK_SHIFT], false),
            Key::Tab => chord(VK_TAB, &[], false),
            Key::Return => chord(VK_RETURN, &[], false),
            Key::Escape => chord(VK_ESCAPE, &[], false),
            Key::Pause => chord(VK_PAUSE, &[], false),
            // GPUI's field: what it holds, kept (`faustian-ime-field`'s peek).
            Key::ShiftPause => chord(VK_PAUSE, &[VK_SHIFT], false),
            other => Err(format!("{other:?} is not a key of the clipboard cells")),
        }
    }
}

// --- the clipboard ----------------------------------------------------------------------------

type Job = Box<dyn FnOnce(HWND) + Send>;

thread_local! {
    /// The clipboard window's thread: where each change goes (its sequence number).
    static CHANGED: RefCell<Option<Sender<u32>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn clip_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        // SAFETY: a plain query.
        let seq = unsafe { GetClipboardSequenceNumber() };
        CHANGED.with(|c| {
            if let Some(tell) = c.borrow().as_ref() {
                let _ = tell.send(seq);
            }
        });
        return LRESULT(0);
    }
    if msg == WM_APP {
        // SAFETY: the pointer is the Box `Clipboard::on_thread` posted, taken back once.
        let job = unsafe { Box::from_raw(lp.0 as *mut Job) };
        job(hwnd);
        return LRESULT(0);
    }
    // SAFETY: the window's own message, passed on.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// The clipboard's other end: a message-only window that owns what the test writes and hears
/// every change.
pub struct Clipboard {
    hwnd: isize,
    changed: Receiver<u32>,
    /// The sequence number after the test's own last write.
    mine: u32,
}

/// A run of bytes as a moveable global block, as the clipboard takes it.
fn global(bytes: &[u8]) -> Result<HGLOBAL, String> {
    // SAFETY: a block of `bytes.len()` bytes, locked, filled and unlocked; freed by the caller
    // if the clipboard does not take it.
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).map_err(|e| e.to_string())?;
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return Err("GlobalLock gave nothing".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(h);
        Ok(h)
    }
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(|u| u.to_le_bytes())
        .collect()
}

/// `html` as the clipboard's HTML Format: a header of byte offsets, then the document.
fn cf_html(html: &str) -> Vec<u8> {
    let head_len = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\n\
                    StartFragment:0000000000\r\nEndFragment:0000000000\r\n"
        .len();
    let before = "<html><body><!--StartFragment-->";
    let after = "<!--EndFragment--></body></html>";
    let start_frag = head_len + before.len();
    let end_frag = start_frag + html.len();
    let end = end_frag + after.len();
    let mut s = format!(
        "Version:0.9\r\nStartHTML:{head_len:010}\r\nEndHTML:{end:010}\r\n\
         StartFragment:{start_frag:010}\r\nEndFragment:{end_frag:010}\r\n"
    );
    s.push_str(before);
    s.push_str(html);
    s.push_str(after);
    let mut b = s.into_bytes();
    b.push(0);
    b
}

/// A picture made in memory (16 by 16, two colours), as PNG and as a DIB (32 bits, bottom up).
fn made_picture() -> Result<(Vec<u8>, Vec<u8>), String> {
    let (w, h) = (16u32, 16u32);
    let px = |x: u32, y: u32| -> [u8; 4] {
        if (x / 4 + y / 4).is_multiple_of(2) {
            [0xd0, 0x30, 0x30, 0xff]
        } else {
            [0x30, 0x60, 0xd0, 0xff]
        }
    };
    let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba(px(x, y)));
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let mut dib = Vec::new();
    for v in [40u32, w, h] {
        dib.extend(v.to_le_bytes());
    }
    dib.extend(1u16.to_le_bytes());
    dib.extend(32u16.to_le_bytes());
    for v in [0u32, w * h * 4, 0, 0, 0, 0] {
        dib.extend(v.to_le_bytes());
    }
    for y in (0..h).rev() {
        for x in 0..w {
            let [r, g, b, a] = px(x, y);
            dib.extend([b, g, r, a]);
        }
    }
    Ok((png.into_inner(), dib))
}

/// Files as `CF_HDROP` takes them: a DROPFILES header (wide names), then each path, then an
/// empty one.
fn hdrop(paths: &[String]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(20u32.to_le_bytes()); // pFiles: the names after the header
    b.extend(0i32.to_le_bytes()); // pt.x
    b.extend(0i32.to_le_bytes()); // pt.y
    b.extend(0u32.to_le_bytes()); // fNC
    b.extend(1u32.to_le_bytes()); // fWide
    for p in paths {
        b.extend(utf16z(p));
    }
    b.extend([0, 0]);
    b
}

/// A clipboard format's name.
fn format_name(f: u32) -> String {
    match f {
        1 => "CF_TEXT".into(),
        2 => "CF_BITMAP".into(),
        7 => "CF_OEMTEXT".into(),
        8 => "CF_DIB".into(),
        13 => "CF_UNICODETEXT".into(),
        15 => "CF_HDROP".into(),
        16 => "CF_LOCALE".into(),
        17 => "CF_DIBV5".into(),
        _ => {
            let mut buf = [0u16; 128];
            // SAFETY: a buffer and its length.
            let n = unsafe { GetClipboardFormatNameW(f, &mut buf) }.max(0) as usize;
            if n == 0 {
                format!("#{f}")
            } else {
                String::from_utf16_lossy(&buf[..n])
            }
        }
    }
}

/// The clipboard opened for `hwnd`, tried for [`OPEN_WAIT`] while another program has it.
fn open(hwnd: HWND) -> Result<(), String> {
    let until = Instant::now() + OPEN_WAIT;
    loop {
        // SAFETY: the clipboard opened for a window of this thread; closed by the caller.
        match unsafe { OpenClipboard(Some(hwnd)) } {
            Ok(()) => return Ok(()),
            Err(e) if Instant::now() >= until => {
                return Err(format!("the clipboard stayed open elsewhere: {e}"));
            }
            Err(_) => std::thread::yield_now(),
        }
    }
}

impl Clipboard {
    pub fn start() -> Result<Self, String> {
        let (tell, changed) = channel();
        let (made, hwnd) = channel();
        std::thread::spawn(move || {
            CHANGED.with(|c| *c.borrow_mut() = Some(tell));
            // SAFETY: the window and its class made on this thread, which runs their messages
            // below and nothing else.
            let window = unsafe {
                (|| -> Result<HWND, String> {
                    let instance = GetModuleHandleW(PCWSTR::null()).map_err(|e| e.to_string())?;
                    let class = w!("ime-clip");
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(clip_proc),
                        hInstance: instance.into(),
                        lpszClassName: class,
                        ..Default::default()
                    };
                    if RegisterClassW(&wc) == 0 {
                        return Err("the clipboard window's class was not registered".into());
                    }
                    let hwnd = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        class,
                        w!("ime-clip"),
                        WINDOW_STYLE(0),
                        0,
                        0,
                        0,
                        0,
                        Some(HWND_MESSAGE),
                        None,
                        Some(instance.into()),
                        None,
                    )
                    .map_err(|e| format!("the clipboard window: {e}"))?;
                    AddClipboardFormatListener(hwnd)
                        .map_err(|e| format!("the clipboard's listener: {e}"))?;
                    Ok(hwnd)
                })()
            };
            match window {
                Ok(h) => {
                    let _ = made.send(Ok(h.0 as isize));
                }
                Err(e) => {
                    let _ = made.send(Err(e));
                    return;
                }
            }
            let mut msg = MSG::default();
            // SAFETY: this thread's own message queue.
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                // SAFETY: a message of this thread's queue, passed on as a message loop does.
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        });
        let hwnd = hwnd
            .recv_timeout(Duration::from_millis(WAIT_MS))
            .map_err(|_| "the clipboard window was not made in time".to_string())??;
        Ok(Clipboard {
            hwnd,
            changed,
            mine: 0,
        })
    }

    /// `f` run on the clipboard window's thread, with its window.
    fn on_thread<T: Send + 'static>(
        &self,
        f: impl FnOnce(HWND) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        let (tell, said) = channel();
        let job: Job = Box::new(move |h| {
            let _ = tell.send(f(h));
        });
        let raw = Box::into_raw(Box::new(job));
        // SAFETY: a message to the window of this process; its procedure takes the Box back.
        if let Err(e) = unsafe {
            PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                WM_APP,
                WPARAM(0),
                LPARAM(raw as isize),
            )
        } {
            // SAFETY: not posted: the Box is still this thread's.
            drop(unsafe { Box::from_raw(raw) });
            return Err(format!("the clipboard window: {e}"));
        }
        said.recv_timeout(Duration::from_millis(WAIT_MS))
            .map_err(|_| "the clipboard window did not answer".to_string())?
    }

    /// The clipboard the test's, holding what `own` says: `text`, `html` (with `text` beside
    /// it), `image` (a picture made here, PNG and a DIB) or `uris` (`file://` paths, as files).
    pub fn own(&mut self, own: Value) -> Result<(), String> {
        let (png, dib) = made_picture()?;
        self.on_thread(move |hwnd| {
            open(hwnd)?;
            let put = |format: u32, bytes: &[u8]| -> Result<(), String> {
                let h = global(bytes)?;
                // SAFETY: the clipboard is open for this window; the block is the system's
                // once it is taken, freed here when it is not.
                unsafe {
                    SetClipboardData(format, Some(HANDLE(h.0)))
                        .map(drop)
                        .map_err(|e| {
                            let _ = GlobalFree(Some(h));
                            format!("{}: {e}", format_name(format))
                        })
                }
            };
            let done = (|| -> Result<(), String> {
                // SAFETY: the clipboard is open for this window.
                unsafe { EmptyClipboard() }.map_err(|e| e.to_string())?;
                if let Some(html) = own["html"].as_str() {
                    // SAFETY: a format's name.
                    let f = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
                    put(f, &cf_html(html))?;
                }
                if let Some(text) = own["text"].as_str() {
                    put(CF_UNICODETEXT.0 as u32, &utf16z(text))?;
                }
                if own["image"] == true {
                    // SAFETY: a format's name.
                    let f = unsafe { RegisterClipboardFormatW(w!("PNG")) };
                    put(f, &png)?;
                    put(CF_DIB.0 as u32, &dib)?;
                }
                if let Some(uris) = own["uris"].as_array() {
                    let paths: Vec<String> = uris
                        .iter()
                        .filter_map(|u| u.as_str())
                        .map(|u| u.trim_start_matches("file://").to_string())
                        .collect();
                    put(CF_HDROP.0 as u32, &hdrop(&paths))?;
                }
                Ok(())
            })();
            // SAFETY: opened above.
            let _ = unsafe { CloseClipboard() };
            done
        })?;
        // SAFETY: a plain query.
        self.mine = unsafe { GetClipboardSequenceNumber() };
        while self.changed.try_recv().is_ok() {}
        Ok(())
    }

    /// Whether the clipboard changed after the test's own last write, within [`OWNER_WAIT`]:
    /// a copy or a cut in a box.
    pub fn owner_changed(&mut self) -> bool {
        let until = Instant::now() + OWNER_WAIT;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match self.changed.recv_timeout(left) {
                Ok(seq) if seq > self.mine => return true,
                Ok(_) => continue,
                Err(_) => return false,
            }
        }
        false
    }

    /// What the clipboard holds: its text, and its formats by name.
    pub fn read(&self) -> Result<Value, String> {
        self.on_thread(|hwnd| {
            open(hwnd)?;
            // SAFETY: the clipboard is open for this window; the text's block is read while
            // locked, and not freed (the clipboard's).
            let got = unsafe {
                let mut targets = Vec::new();
                let mut f = 0;
                loop {
                    f = EnumClipboardFormats(f);
                    if f == 0 {
                        break;
                    }
                    targets.push(format_name(f));
                }
                let text = GetClipboardData(CF_UNICODETEXT.0 as u32)
                    .ok()
                    .and_then(|h| {
                        let h = HGLOBAL(h.0);
                        let p = GlobalLock(h) as *const u16;
                        if p.is_null() {
                            return None;
                        }
                        let mut n = 0;
                        while *p.add(n) != 0 {
                            n += 1;
                        }
                        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
                        let _ = GlobalUnlock(h);
                        Some(s)
                    });
                json!({"text": text, "targets": targets})
            };
            // SAFETY: opened above.
            let _ = unsafe { CloseClipboard() };
            Ok(got)
        })
    }
}

// --- menus ------------------------------------------------------------------------------------

/// A pop-up window of another process shown or gone.
pub enum Popup {
    Shown(u32),
    Gone(u32),
}

thread_local! {
    static POPUPS: RefCell<Option<Sender<Popup>>> = const { RefCell::new(None) };
}

fn id(h: HWND) -> u32 {
    h.0 as usize as u32
}

fn hwnd(w: u32) -> HWND {
    // Window handles are 32 bits wide, sign-extended on 64-bit Windows.
    HWND(w as i32 as isize as *mut _)
}

unsafe extern "system" fn on_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    h: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    if h.is_invalid() || object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    let seen = if event == EVENT_OBJECT_SHOW {
        // SAFETY: plain queries of a window.
        let popup = unsafe {
            GetAncestor(h, GA_ROOT) == h
                && IsWindowVisible(h).as_bool()
                && (GetWindowLongW(h, GWL_STYLE) as u32 & WS_POPUP.0) != 0
        };
        if !popup {
            return;
        }
        Popup::Shown(id(h))
    } else {
        Popup::Gone(id(h))
    };
    POPUPS.with(|p| {
        if let Some(tell) = p.borrow().as_ref() {
            let _ = tell.send(seen);
        }
    });
}

/// Pop-up windows of other processes, shown and gone, from now on.
pub fn popups_watched() -> Result<Receiver<Popup>, String> {
    let (tell, pops) = channel();
    let (hooked, ok) = channel();
    std::thread::spawn(move || {
        POPUPS.with(|p| *p.borrow_mut() = Some(tell));
        // SAFETY: an out-of-context hook, called on this thread while it runs its messages.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_HIDE,
                None,
                Some(on_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_invalid() {
            let _ = hooked.send(Err("the WinEvent hook was not set".to_string()));
            return;
        }
        let _ = hooked.send(Ok(()));
        let mut msg = MSG::default();
        // SAFETY: this thread's own message queue.
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            // SAFETY: a message of this thread's queue, passed on.
            unsafe {
                DispatchMessageW(&msg);
            }
        }
    });
    ok.recv_timeout(Duration::from_millis(WAIT_MS))
        .map_err(|_| "the WinEvent hook's thread did not start".to_string())??;
    Ok(pops)
}

/// The program a window is of: its file's name.
fn program_of(h: HWND) -> String {
    let mut pid = 0u32;
    // SAFETY: plain queries; the process's handle is closed after.
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return format!("process {pid}");
        };
        let mut buf = [0u16; 512];
        let mut n = buf.len() as u32;
        let name =
            QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n)
                .map(|()| String::from_utf16_lossy(&buf[..n as usize]))
                .unwrap_or_default();
        let _ = CloseHandle(p);
        name.rsplit('\\').next().unwrap_or_default().to_string()
    }
}

fn rect_of(h: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: a plain query.
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}

/// A window as words: its class, program, title and place.
pub fn describe(w: u32) -> String {
    let h = hwnd(w);
    let mut class = [0u16; 128];
    let mut title = [0u16; 128];
    // SAFETY: buffers and their lengths.
    let (c, t) = unsafe {
        (
            GetClassNameW(h, &mut class).max(0) as usize,
            GetWindowTextW(h, &mut title).max(0) as usize,
        )
    };
    let r = rect_of(h);
    format!(
        "class {:?}, of {}, title {:?}, at {},{} {}x{}",
        String::from_utf16_lossy(&class[..c]),
        program_of(h),
        String::from_utf16_lossy(&title[..t]),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top
    )
}

/// The picture of window `w`'s rectangle on the runner's screen (that rectangle only), as PNG at
/// `to`; where it was.
pub fn picture(w: u32, to: &std::path::Path) -> Result<String, String> {
    let r = rect_of(hwnd(w));
    let (cx, cy) = (r.right - r.left, r.bottom - r.top);
    if cx <= 0 || cy <= 0 {
        return Err(format!("the window has no size ({cx}x{cy})"));
    }
    let mut px = vec![0u8; (cx * cy * 4) as usize];
    // SAFETY: the screen's DC read into a bitmap of the window's size, its bits copied out top
    // down as 32-bit pixels; every DC and bitmap made here is let go.
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, cx, cy);
        let old = SelectObject(mem, bmp.into());
        let copied = BitBlt(mem, 0, 0, cx, cy, Some(screen), r.left, r.top, SRCCOPY);
        SelectObject(mem, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cx,
                biHeight: -cy,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(
            mem,
            bmp,
            0,
            cy as u32,
            Some(px.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        copied.map_err(|e| format!("BitBlt: {e}"))?;
        if lines != cy {
            return Err(format!("GetDIBits gave {lines} of {cy} lines"));
        }
    }
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 0xff;
    }
    image::RgbaImage::from_raw(cx as u32, cy as u32, px)
        .ok_or("the picture's size")?
        .save(to)
        .map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(format!("{},{} {cx}x{cy}", r.left, r.top))
}
