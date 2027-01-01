//! `faustian-ime-field`: a test tool, GPUI's own text field ([`TextField`]) alone in a window,
//! the "gpui" place of the IME and clipboard matrix at depth 0 (y78ybh D, UI-S1.8;
//! `crates/faustian-app/tests/ime.rs`). Real input methods type into it as into the islands'
//! boxes, and the clipboard's cells copy and paste through GPUI's own clipboard.
//!
//! **Opens a focused window and reads real keys**: only the matrix starts it, on a CI runner
//! that lets a window come to the front. It writes JSON lines on its standard output:
//!
//! * `{"ready": true}` once, when its window is open and the field has the focus;
//! * at each Pause key: `{"text": .., "marked": .., "enter": ..}`: what the field holds, the
//!   composition still open in it (or null), and what Return submitted since the last Pause (or
//!   null). Then the field is emptied, as the islands' boxes are at their mark.
//! * at each Shift+Pause, the same line with nothing emptied or taken: the clipboard's cells
//!   copy and cut out of what a paste left (`peek`).
//! * Windows: `{"down": n}` at each key down that is no modifier's, the n-th since the last mark
//!   (a cell typed a key at a time waits for each), and in the mark's line `took`, the keys the
//!   input method took since the last mark, and `eaten`, whether it took the Pause itself.
//!
//! The mark is the Pause key, as for the islands and the reference views: no input method
//! takes it, and GPUI gives it to the window as the key `pause` (X11: its keysym's name). GPUI
//! on Windows gives no key for Pause (its table has none, and it has no character), so there
//! the window's thread sees each key as it leaves the queue, after the input method, and makes
//! Pause F24 for GPUI ([`keys`]): the input method still gets Pause, as the RichEdit reference's.
//!
//! It reads JSON lines on its standard input, for a cell that ends on its text (Microsoft
//! Pinyin, `Cell::ends`), as the RichEdit reference does it with no Pause:
//!
//! * `{"settle": {"keys": n, "ends": ".."}}`: the mark's line once `n` keys have come, no reading
//!   is open and the text ends with `ends` (an empty end: once a reading has closed);
//! * `"drop"`: that wait given up; `{"dropped": ..}`, what the field holds, and the field
//!   emptied.
//! * `"trace"`: `{"trace": {"before": [..], "after": [..], "dropped": n}}`, the field's trace of
//!   the last cell ([`trace`]): its lines up to the mark, those since, and how many of the
//!   oldest a full buffer let go. Asked only of a cell that lost its tail (6oc9ly), so a clean
//!   run writes none of it.
//!
//! Return with no composition open submits, as a chat's composer sends: the text is kept as
//! `enter` and the field emptied. Escape does nothing in the field. Copy, cut and paste (and
//! Shift+Insert) are this window's, not the field's: the clipboard's cells need them, and the
//! field itself stays as it is. It ends when killed.

use futures::StreamExt as _;
use gpui::{
    App, Bounds, ClipboardItem, Context, Entity, Focusable, KeyBinding, Window, WindowBounds,
    WindowOptions, actions, div, prelude::*, px, rgb, size,
};
use s11_ime::field::{TextField, bind_keys, pasted_text};

/// The mark's key as GPUI names it: Pause, made F24 on Windows ([`keys`]).
#[cfg(not(windows))]
const MARK_KEYS: [&str; 2] = ["pause", "shift-pause"];
#[cfg(windows)]
const MARK_KEYS: [&str; 2] = ["f24", "shift-f24"];

actions!(ime_field, [Mark, Peek, Copy, Cut, Paste]);

#[cfg(target_os = "macos")]
const CLIPBOARD_KEYS: [(&str, Clip); 3] = [
    ("cmd-c", Clip::Copy),
    ("cmd-x", Clip::Cut),
    ("cmd-v", Clip::Paste),
];
// Shift+Insert pastes too, as in GTK's and Windows' own text boxes.
#[cfg(not(target_os = "macos"))]
const CLIPBOARD_KEYS: [(&str, Clip); 4] = [
    ("ctrl-c", Clip::Copy),
    ("ctrl-x", Clip::Cut),
    ("ctrl-v", Clip::Paste),
    ("shift-insert", Clip::Paste),
];

#[derive(Clone, Copy)]
enum Clip {
    Copy,
    Cut,
    Paste,
}

/// The field's keys, the mark's and the clipboard's.
fn bind(cx: &mut App) {
    bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new(MARK_KEYS[0], Mark, Some("ImeField")),
        KeyBinding::new(MARK_KEYS[1], Peek, Some("ImeField")),
    ]);
    for (key, what) in CLIPBOARD_KEYS {
        cx.bind_keys([match what {
            Clip::Copy => KeyBinding::new(key, Copy, Some("ImeField")),
            Clip::Cut => KeyBinding::new(key, Cut, Some("ImeField")),
            Clip::Paste => KeyBinding::new(key, Paste, Some("ImeField")),
        }]);
    }
}

struct FieldWindow {
    field: Entity<TextField>,
    /// What Return submitted since the last mark.
    enter: Option<String>,
    ready: bool,
    /// A cell that ends on its text: how many keys, and the text's end.
    want: Option<(u32, String)>,
    /// Whether a reading was open at the field's last change.
    composing: bool,
    /// Readings closed since the last mark.
    ended: u32,
}

/// A line of the standard input.
#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Command {
    Settle { keys: u32, ends: String },
    Drop,
    Trace,
}

impl FieldWindow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let mut f = TextField::new(cx);
            f.trace = Some(trace::note);
            f
        });
        // A submit is taken as soon as the field says it changed, before the next key.
        cx.observe_in(&field, window, |this, field, window, cx| {
            if field.update(cx, |f, _| std::mem::take(&mut f.submitted)) {
                this.enter = Some(field.read(cx).text().to_string());
                field.update(cx, |f, cx| {
                    f.model.clear();
                    cx.notify();
                });
            }
            {
                let f = field.read(cx);
                trace::note(format!(
                    "the field holds {:?}, marked {:?}",
                    f.text(),
                    f.model.marked_text()
                ));
            }
            let composing = field.read(cx).model.is_composing();
            if std::mem::replace(&mut this.composing, composing) && !composing {
                this.ended += 1;
            }
            if let Some(line) = this.settle(window, cx) {
                println!("{line}");
            }
        })
        .detach();
        Self {
            field,
            enter: None,
            ready: false,
            want: None,
            composing: false,
            ended: 0,
        }
    }

    /// A command of the standard input, and the line it has said now, if any.
    fn command(
        &mut self,
        c: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<serde_json::Value> {
        match c {
            Command::Settle { keys, ends } => {
                self.want = Some((keys, ends));
                self.settle(window, cx)
            }
            Command::Drop => {
                self.want = None;
                let line = self.take_mark(window, cx);
                Some(serde_json::json!({ "dropped": line }))
            }
            Command::Trace => Some(serde_json::json!({ "trace": trace::last() })),
        }
    }

    /// The mark's line, once the cell waited for has its keys and its text with no reading
    /// open (as the page's box and the RichEdit reference are waited for).
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<serde_json::Value> {
        let (keys, ends) = self.want.as_ref()?;
        let f = self.field.read(cx);
        let done = settled(
            keys::downs(),
            *keys,
            f.model.is_composing(),
            f.text(),
            ends,
            self.ended,
        );
        if !done {
            return None;
        }
        self.want = None;
        Some(self.take_mark(window, cx))
    }

    /// The mark's line: what the field holds, its open composition, what Return submitted;
    /// the field emptied.
    fn take_mark(&mut self, window: &mut Window, cx: &mut Context<Self>) -> serde_json::Value {
        let mut line = self.peeked(cx);
        let (took, eaten) = keys::taken();
        line["took"] = took.into();
        line["eaten"] = eaten.into();
        trace::note(format!("mark taken: {line}"));
        trace::marked();
        self.enter = None;
        self.ended = 0;
        self.edit(window, cx, |f| f.model.clear());
        line
    }

    /// The mark's line with the field and `enter` left as they are.
    fn peeked(&self, cx: &App) -> serde_json::Value {
        let f = self.field.read(cx);
        serde_json::json!({"text": f.text(), "marked": f.model.marked_text(),
            "enter": self.enter})
    }

    fn mark(&mut self, _: &Mark, window: &mut Window, cx: &mut Context<Self>) {
        let line = self.take_mark(window, cx);
        println!("{line}");
    }

    fn peek(&mut self, _: &Peek, _: &mut Window, cx: &mut Context<Self>) {
        println!("{}", self.peeked(cx));
    }

    /// The field's selection, none while a composition is open (the input method owns the
    /// keys then).
    fn selected(&self, cx: &App) -> Option<String> {
        let f = self.field.read(cx);
        let r = f.model.selection();
        (!f.model.is_composing() && r.start != r.end).then(|| f.text()[r].to_string())
    }

    fn edit(&self, window: &mut Window, cx: &mut Context<Self>, how: impl FnOnce(&mut TextField)) {
        self.field.update(cx, |f, cx| {
            how(f);
            cx.notify();
        });
        window.notify_text_input_changed(&self.field.focus_handle(cx));
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected(cx) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.edit(window, cx, |f| f.model.backspace());
        }
    }

    /// The clipboard's text in place of the selection; a clipboard with no text (a picture,
    /// files) leaves the field as it was.
    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if self.field.read(cx).model.is_composing() {
            return;
        }
        if let Some(text) = cx.read_from_clipboard().as_ref().and_then(pasted_text) {
            self.edit(window, cx, |f| f.model.replace_text_in_range(None, &text));
        }
    }
}

impl Render for FieldWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.field.focus_handle(cx);
        if !focus.is_focused(window) {
            window.focus(&focus, cx);
            cx.notify();
        } else if !std::mem::replace(&mut self.ready, true) {
            println!("{}", serde_json::json!({"ready": true}));
        }
        div()
            .key_context("ImeField")
            .on_action(cx.listener(Self::mark))
            .on_action(cx.listener(Self::peek))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .size_full()
            .p_4()
            .bg(rgb(0xf4f4f6))
            .child(self.field.clone())
    }
}

/// Whether a cell that ends on its text has come: its `keys` key downs (where they are counted:
/// `downs`), no reading open, the text ending with `ends`, and for an empty end a reading closed
/// (`ended`) since the last mark.
fn settled(
    downs: Option<u32>,
    keys: u32,
    composing: bool,
    text: &str,
    ends: &str,
    ended: u32,
) -> bool {
    downs.is_none_or(|n| n >= keys)
        && !composing
        && text.ends_with(ends)
        && (!ends.is_empty() || ended > 0)
}

/// Each line of the standard input, to the window's thread.
fn commands() -> futures::channel::mpsc::UnboundedReceiver<Command> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str(&line) {
                Ok(c) => {
                    if tx.unbounded_send(c).is_err() {
                        break;
                    }
                }
                Err(e) => eprintln!("{line}: {e}"),
            }
        }
    });
    rx
}

fn main() {
    if let Err(e) = keys::watch() {
        eprintln!("the keys not watched: {e}");
        std::process::exit(1);
    }
    let mut commands = commands();
    gpui_platform::application().run(move |cx: &mut App| {
        bind(cx);
        let bounds = Bounds::centered(None, size(px(640.), px(80.)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("ime-field".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| FieldWindow::new(window, cx)),
        );
        cx.spawn(async move |cx| {
            let window = match opened.await {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("could not open the window: {e}");
                    cx.update(|cx| cx.quit());
                    return;
                }
            };
            while let Some(c) = commands.next().await {
                if let Ok(Some(line)) =
                    window.update(cx, |view, window, cx| view.command(c, window, cx))
                {
                    println!("{line}");
                }
            }
        })
        .detach();
    });
}

/// The keys as the window's thread takes them off its queue, on Windows: after the input method
/// has seen them (it takes a key as `VK_PROCESSKEY`), before GPUI. A Pause, or a Pause the input
/// method took, goes on to GPUI as F24, which GPUI names (Pause it gives no key at all); the
/// keys the input method took are counted, as the RichEdit reference counts them.
#[cfg(windows)]
mod keys {
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::Ime::{
        CPS_CANCEL, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MAPVK_VK_TO_VSC, MapVirtualKeyW, VK_F24, VK_PAUSE, VK_PROCESSKEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, MSG, PM_REMOVE, SetWindowsHookExW, WH_GETMESSAGE, WM_KEYDOWN, WM_KEYUP,
    };

    /// Key downs that are no modifier's, since the last mark.
    static DOWNS: AtomicU32 = AtomicU32::new(0);
    /// Whether the hook is on ([`watch`]): with none (GPUI's headless tests), no key is
    /// counted, and a wait asks for none.
    static WATCHING: AtomicBool = AtomicBool::new(false);
    /// Keys the input method took, since the last mark.
    static TOOK: AtomicU32 = AtomicU32::new(0);
    /// The input method took the last Pause into a reading; its window.
    static EATEN: AtomicBool = AtomicBool::new(false);
    static EATEN_IN: AtomicIsize = AtomicIsize::new(0);

    /// A key down that is a modifier's, by its scan code (Shift, Ctrl, Alt, the Windows keys).
    fn modifier(scan: u32) -> bool {
        matches!(scan, 0x2a | 0x36 | 0x1d | 0x38 | 0x5b | 0x5c)
    }

    fn scan(vk: u16) -> u32 {
        // SAFETY: a lookup in the active layout's table.
        unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) }
    }

    unsafe extern "system" fn on_message(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if code >= 0 && wp.0 == PM_REMOVE.0 as usize {
            // SAFETY: WH_GETMESSAGE's lParam is the message about to be returned, ours to change.
            let msg = unsafe { &mut *(lp.0 as *mut MSG) };
            super::trace::posted(msg);
            let down = msg.message == WM_KEYDOWN;
            if down || msg.message == WM_KEYUP {
                let at = ((msg.lParam.0 as usize >> 16) & 0xff) as u32;
                let processed = msg.wParam.0 == VK_PROCESSKEY.0 as usize;
                let eaten = down && processed && at == scan(VK_PAUSE.0);
                if msg.wParam.0 == VK_PAUSE.0 as usize || eaten {
                    if down {
                        EATEN.store(eaten, Ordering::Relaxed);
                        EATEN_IN.store(msg.hwnd.0 as isize, Ordering::Relaxed);
                    }
                    msg.wParam = WPARAM(VK_F24.0 as usize);
                    msg.lParam =
                        LPARAM((msg.lParam.0 & !(0xff << 16)) | ((scan(VK_F24.0) as isize) << 16));
                } else if down {
                    if processed {
                        TOOK.fetch_add(1, Ordering::Relaxed);
                    }
                    if !modifier(at) {
                        let n = DOWNS.fetch_add(1, Ordering::Relaxed) + 1;
                        println!("{}", serde_json::json!({ "down": n }));
                    }
                }
            }
        }
        // SAFETY: the next hook gets the message, as every hook passes it on.
        unsafe { CallNextHookEx(None, code, wp, lp) }
    }

    /// The hook on this thread's queue: GPUI's window runs on it.
    pub fn watch() -> Result<(), String> {
        super::trace::watch()?;
        // SAFETY: a hook of this thread's own, for as long as the process runs.
        unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(on_message), None, GetCurrentThreadId()) }
            .map(|_| WATCHING.store(true, Ordering::Relaxed))
            .map_err(|e| e.to_string())
    }

    /// The key downs since the last mark, where the hook counts them.
    pub fn downs() -> Option<u32> {
        WATCHING
            .load(Ordering::Relaxed)
            .then(|| DOWNS.load(Ordering::Relaxed))
    }

    /// The keys the input method took and whether it took the Pause, since the last mark; a
    /// reading the Pause was taken into is cancelled, as the RichEdit reference cancels it.
    pub fn taken() -> (Option<u32>, Option<bool>) {
        DOWNS.store(0, Ordering::Relaxed);
        let eaten = EATEN.swap(false, Ordering::Relaxed);
        if eaten {
            let hwnd = HWND(EATEN_IN.load(Ordering::Relaxed) as *mut _);
            // SAFETY: the window's own input context, on its thread, let go after.
            unsafe {
                let himc = ImmGetContext(hwnd);
                let _ = ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
                let _ = ImmReleaseContext(hwnd, himc);
            }
        }
        (Some(TOOK.swap(0, Ordering::Relaxed)), Some(eaten))
    }
}

/// Elsewhere GPUI gives Pause to the window itself, and nothing counts the input method's keys.
#[cfg(not(windows))]
mod keys {
    pub fn watch() -> Result<(), String> {
        Ok(())
    }
    pub fn downs() -> Option<u32> {
        None
    }
    pub fn taken() -> (Option<u32>, Option<bool>) {
        (None, None)
    }
}

/// The field's trace (6oc9ly): on the window's thread, the field after each change and the
/// input method's calls into it (`TextField::trace`), the marks, and on Windows the input
/// method's messages, sent (with a composition message's strings, and what the window procedure
/// returned) and taken off the queue (keys and characters). Each line is `field at <ms> ms: ..`,
/// the performance counter's ms on Windows, the one clock of every process there (as the 0f6oi8
/// and qlbceb traces). Kept in memory, at most [`MOST`] lines a cell, and written only when the
/// matrix asks (`"trace"`), so a clean run writes nothing and typing waits on no write.
mod trace {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    /// The lines a cell keeps at most; past it, its oldest go, counted (`dropped`).
    pub const MOST: usize = 4000;

    #[derive(Default)]
    struct Lines {
        /// The cell being typed, since the last mark.
        now: VecDeque<String>,
        dropped_now: usize,
        /// The last cell's, up to its mark.
        last: Vec<String>,
        dropped_last: usize,
    }

    thread_local! {
        static LINES: RefCell<Lines> = RefCell::default();
    }

    #[cfg(windows)]
    fn now() -> String {
        use windows::Win32::System::Performance::{
            QueryPerformanceCounter, QueryPerformanceFrequency,
        };
        let (mut n, mut f) = (0i64, 0i64);
        // SAFETY: plain queries into locals.
        unsafe {
            let _ = QueryPerformanceCounter(&mut n);
            let _ = QueryPerformanceFrequency(&mut f);
        }
        format!("{:.3}", n as f64 * 1000.0 / f.max(1) as f64)
    }
    /// Elsewhere, ms since the field's first line.
    #[cfg(not(windows))]
    fn now() -> String {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let start = START.get_or_init(std::time::Instant::now);
        format!("{:.3}", start.elapsed().as_secs_f64() * 1000.0)
    }

    pub fn note(what: String) {
        let line = format!("field at {} ms: {what}", now());
        LINES.with_borrow_mut(|l| {
            if l.now.len() == MOST {
                l.now.pop_front();
                l.dropped_now += 1;
            }
            l.now.push_back(line);
        });
    }

    /// At a mark: the cell's lines kept as the last cell's, the next cell's begun.
    pub fn marked() {
        LINES.with_borrow_mut(|l| {
            l.last = std::mem::take(&mut l.now).into();
            l.dropped_last = std::mem::take(&mut l.dropped_now);
        });
    }

    /// The last cell's lines up to its mark, the lines since, and how many its buffer let go.
    pub fn last() -> serde_json::Value {
        LINES.with_borrow(|l| {
            serde_json::json!({"before": l.last, "after": l.now,
                "dropped": l.dropped_last + l.dropped_now})
        })
    }

    #[cfg(windows)]
    fn name(message: u32) -> Option<&'static str> {
        Some(match message {
            0x0100 => "WM_KEYDOWN",
            0x0101 => "WM_KEYUP",
            0x0102 => "WM_CHAR",
            0x0104 => "WM_SYSKEYDOWN",
            0x0105 => "WM_SYSKEYUP",
            0x010d => "WM_IME_STARTCOMPOSITION",
            0x010e => "WM_IME_ENDCOMPOSITION",
            0x010f => "WM_IME_COMPOSITION",
            0x0281 => "WM_IME_SETCONTEXT",
            0x0282 => "WM_IME_NOTIFY",
            0x0283 => "WM_IME_CONTROL",
            0x0284 => "WM_IME_COMPOSITIONFULL",
            0x0285 => "WM_IME_SELECT",
            0x0286 => "WM_IME_CHAR",
            0x0288 => "WM_IME_REQUEST",
            0x0290 => "WM_IME_KEYDOWN",
            0x0291 => "WM_IME_KEYUP",
            _ => return None,
        })
    }

    /// A composition message's strings, read before the window procedure has them.
    #[cfg(windows)]
    fn strings(hwnd: windows::Win32::Foundation::HWND, lparam: isize) -> String {
        use windows::Win32::UI::Input::Ime::{
            GCS_COMPSTR, GCS_RESULTSTR, IME_COMPOSITION_STRING, ImmGetCompositionStringW,
            ImmGetContext, ImmReleaseContext,
        };
        let mut out = String::new();
        // SAFETY: the window's own input context, on its thread, let go after; each string
        // read into a buffer of the size asked for.
        unsafe {
            let himc = ImmGetContext(hwnd);
            if himc.is_invalid() {
                return " (no input context)".into();
            }
            for (flag, what) in [(GCS_RESULTSTR, "result"), (GCS_COMPSTR, "composition")] {
                if lparam as u32 & flag.0 == 0 {
                    continue;
                }
                let kind = IME_COMPOSITION_STRING(flag.0);
                let len = ImmGetCompositionStringW(himc, kind, None, 0);
                let mut buf = vec![0u16; (len.max(0) as usize) / 2];
                if len > 0 {
                    ImmGetCompositionStringW(himc, kind, Some(buf.as_mut_ptr().cast()), len as u32);
                }
                out.push_str(&format!(" {what} {:?}", String::from_utf16_lossy(&buf)));
            }
            let _ = ImmReleaseContext(hwnd, himc);
        }
        out
    }

    #[cfg(windows)]
    unsafe extern "system" fn on_sent(
        code: i32,
        wp: windows::Win32::Foundation::WPARAM,
        lp: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        use windows::Win32::UI::WindowsAndMessaging::{CWPSTRUCT, CallNextHookEx};
        if code >= 0 {
            // SAFETY: WH_CALLWNDPROC's lParam is the message being sent, to read.
            let m = unsafe { &*(lp.0 as *const CWPSTRUCT) };
            if let Some(name) = name(m.message) {
                let strings = if m.message == 0x010f {
                    strings(m.hwnd, m.lParam.0)
                } else {
                    String::new()
                };
                note(format!(
                    "sent {name} wparam {:#x} lparam {:#x} to {:?}{strings}",
                    m.wParam.0, m.lParam.0, m.hwnd.0
                ));
            }
        }
        // SAFETY: the next hook gets the message, as every hook passes it on.
        unsafe { CallNextHookEx(None, code, wp, lp) }
    }

    #[cfg(windows)]
    unsafe extern "system" fn on_returned(
        code: i32,
        wp: windows::Win32::Foundation::WPARAM,
        lp: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        use windows::Win32::UI::WindowsAndMessaging::{CWPRETSTRUCT, CallNextHookEx};
        if code >= 0 {
            // SAFETY: WH_CALLWNDPROCRET's lParam is the message just handled, to read.
            let m = unsafe { &*(lp.0 as *const CWPRETSTRUCT) };
            // WM_IME_NOTIFY's answers say nothing the field acts on.
            if let Some(name) = name(m.message)
                && m.message != 0x0282
            {
                note(format!("returned {name}: {:#x}", m.lResult.0));
            }
        }
        // SAFETY: the next hook gets the message, as every hook passes it on.
        unsafe { CallNextHookEx(None, code, wp, lp) }
    }

    /// A message taken off the queue, before the keys' hook makes Pause F24.
    #[cfg(windows)]
    pub fn posted(m: &windows::Win32::UI::WindowsAndMessaging::MSG) {
        if let Some(name) = name(m.message) {
            note(format!(
                "posted {name} wparam {:#x} lparam {:#x} to {:?}",
                m.wParam.0, m.lParam.0, m.hwnd.0
            ));
        }
    }

    /// The hooks on the messages sent to this thread's windows.
    #[cfg(windows)]
    pub fn watch() -> Result<(), String> {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowsHookExW, WH_CALLWNDPROC, WH_CALLWNDPROCRET,
        };
        // SAFETY: hooks of this thread's own, for as long as the process runs.
        unsafe {
            let tid = GetCurrentThreadId();
            SetWindowsHookExW(WH_CALLWNDPROC, Some(on_sent), None, tid)
                .and_then(|_| SetWindowsHookExW(WH_CALLWNDPROCRET, Some(on_returned), None, tid))
        }
        .map(drop)
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    //! The window on GPUI's headless test platform: no real window, no input method; the keys
    //! go through GPUI's own dispatch, as the matrix's go through the OS.
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};
    use s11_ime::ime_sim::{ImeEvent, ImeSink as _};

    fn window(cx: &mut TestAppContext) -> (Entity<FieldWindow>, &mut VisualTestContext) {
        cx.update(bind);
        let (view, cx) = cx.add_window_view(FieldWindow::new);
        cx.run_until_parked();
        (view, cx)
    }

    /// The mark's line, with what only Windows counts (`took`, `eaten`) left out.
    fn mark(view: &Entity<FieldWindow>, cx: &mut VisualTestContext) -> serde_json::Value {
        let mut line = view.update_in(cx, |w, window, cx| w.take_mark(window, cx));
        let o = line.as_object_mut().expect("an object");
        assert!(o.remove("took").is_some() && o.remove("eaten").is_some());
        line
    }

    fn command(
        view: &Entity<FieldWindow>,
        cx: &mut VisualTestContext,
        c: &str,
    ) -> Option<serde_json::Value> {
        let c = serde_json::from_str(c).expect("a command");
        view.update_in(cx, |w, window, cx| w.command(c, window, cx))
    }

    /// A cell's wait (Microsoft Pinyin's): all its key downs where the hook counts them, no
    /// reading open, the text's end; an empty end once a reading has closed.
    #[test]
    fn a_wait_asks_for_every_key_no_reading_and_the_end() {
        assert!(
            !settled(Some(5), 6, false, "你好", "你好", 0),
            "a key still to come"
        );
        assert!(settled(Some(6), 6, false, "你好", "你好", 0));
        assert!(
            settled(None, 6, false, "你好", "你好", 0),
            "no hook: no key counted"
        );
        assert!(
            !settled(Some(6), 6, true, "你好", "你好", 0),
            "a reading open"
        );
        assert!(
            !settled(Some(6), 6, false, "你", "你好", 0),
            "not its end yet"
        );
        assert!(
            !settled(Some(5), 5, false, "", "", 0),
            "no reading closed yet"
        );
        assert!(settled(Some(5), 5, false, "", "", 1));
    }

    /// A cell that ends on its text (Microsoft Pinyin's, with no Pause) is marked once its text
    /// has come with no reading open, an empty end once a reading has closed; a wait given up
    /// says what the field held and empties it.
    #[gpui::test]
    fn a_cell_that_ends_on_its_text_is_marked_once_it_has_come(cx: &mut TestAppContext) {
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        let text = |cx: &mut VisualTestContext| field.read_with(cx, |f, _| f.text().to_string());
        let waiting = |cx: &mut VisualTestContext| view.read_with(cx, |w, _| w.want.is_some());
        let mut sink = s11_ime::field::FieldSink {
            field: field.clone(),
            cx,
        };
        sink.apply(&ImeEvent::Mark("nihao".into(), None));
        let said = command(&view, sink.cx, r#"{"settle": {"keys": 6, "ends": "你好"}}"#);
        assert_eq!(said, None, "a reading is open");
        sink.apply(&ImeEvent::Commit("你好".into()));
        sink.cx.run_until_parked();
        assert!(!waiting(sink.cx), "marked at the commit");
        assert_eq!(text(sink.cx), "", "and emptied");

        sink.apply(&ImeEvent::Mark("にほんご".into(), None));
        assert_eq!(
            command(&view, sink.cx, r#"{"settle": {"keys": 5, "ends": ""}}"#),
            None
        );
        sink.apply(&ImeEvent::Mark(String::new(), None));
        sink.cx.run_until_parked();
        assert!(
            !waiting(sink.cx),
            "an empty end: marked once the reading has closed"
        );

        sink.cx.simulate_input("ni");
        assert_eq!(
            command(&view, sink.cx, r#"{"settle": {"keys": 2, "ends": "你"}}"#),
            None
        );
        let dropped = command(&view, sink.cx, r#""drop""#).expect("a line");
        assert_eq!(dropped["dropped"]["text"], "ni");
        assert!(!waiting(sink.cx));
        assert_eq!(text(sink.cx), "");
    }

    /// Each mark says what the field held and what Return sent since the last one, and empties
    /// it; Return with a composition open is the input method's, not a send.
    #[gpui::test]
    fn the_mark_says_what_the_field_held_and_what_return_sent(cx: &mut TestAppContext) {
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        cx.simulate_input("merhaba");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("dünya");
        let peek = view.read_with(cx, |w, cx| w.peeked(cx));
        assert_eq!(
            peek,
            serde_json::json!({"text": "dünya", "marked": null, "enter": "merhaba"})
        );
        assert_eq!(
            field.read_with(cx, |f, _| f.text().to_string()),
            "dünya",
            "a peek empties nothing"
        );
        assert_eq!(
            mark(&view, cx),
            serde_json::json!({"text": "dünya", "marked": null, "enter": "merhaba"})
        );
        assert_eq!(
            mark(&view, cx),
            serde_json::json!({"text": "", "marked": null, "enter": null})
        );
        let mut sink = s11_ime::field::FieldSink {
            field: field.clone(),
            cx,
        };
        sink.apply(&ImeEvent::Mark("きょう".into(), None));
        sink.cx.simulate_keystrokes("enter");
        assert_eq!(
            mark(&view, sink.cx),
            serde_json::json!({"text": "きょう", "marked": "きょう", "enter": null})
        );
    }

    /// The trace asked for (`"trace"`) is the last cell's, up to its mark, with the input
    /// method's calls and the field after each, and what came after the mark; a mark begins the
    /// next cell's. Nothing of it is written unasked (6oc9ly).
    #[gpui::test]
    fn the_trace_is_the_last_cells_and_what_came_after_its_mark(cx: &mut TestAppContext) {
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        let mut sink = s11_ime::field::FieldSink {
            field: field.clone(),
            cx,
        };
        sink.apply(&ImeEvent::Mark("ですね".into(), None));
        sink.apply(&ImeEvent::Commit("ですね。".into()));
        mark(&view, sink.cx);
        sink.apply(&ImeEvent::Mark("わ".into(), None));
        let said = command(&view, sink.cx, r#""trace""#).expect("the trace");
        let lines = |at: &str| -> Vec<String> {
            said["trace"][at]
                .as_array()
                .expect("lines")
                .iter()
                .map(|l| {
                    let l = l.as_str().expect("a line");
                    assert!(l.starts_with("field at "), "{l}");
                    l.split_once(" ms: ").expect("its time").1.to_string()
                })
                .collect()
        };
        let before = lines("before");
        for want in [
            r#"replace_and_mark_text_in_range None "ですね" None"#,
            r#"the field holds "ですね", marked Some("ですね")"#,
            r#"replace_text_in_range None "ですね。""#,
            r#"the field holds "ですね。", marked None"#,
        ] {
            assert!(
                before.iter().any(|l| l == want),
                "{want} not in {before:#?}"
            );
        }
        assert!(
            before.last().is_some_and(
                |l| l.starts_with("mark taken: ") && l.contains(r#""text":"ですね。""#)
            ),
            "{before:#?}"
        );
        assert!(!before.iter().any(|l| l.contains('わ')), "{before:#?}");
        assert!(
            lines("after").iter().any(|l| l.contains(r#""わ""#)),
            "{said}"
        );
        assert_eq!(said["trace"]["dropped"], 0);
        mark(&view, sink.cx);
        let said = command(&view, sink.cx, r#""trace""#).expect("the trace");
        let before = said["trace"]["before"].to_string();
        assert!(
            before.contains('わ') && !before.contains("ですね。"),
            "{before}"
        );
    }

    /// A cell keeps its last `MOST` lines, and says how many it let go.
    #[test]
    fn a_cells_trace_keeps_its_last_lines() {
        for n in 0..trace::MOST + 10 {
            trace::note(format!("line {n}"));
        }
        trace::marked();
        let last = trace::last();
        let before = last["before"].as_array().expect("lines");
        assert_eq!(before.len(), trace::MOST);
        assert!(
            before[0].as_str().unwrap().ends_with(": line 10"),
            "{}",
            before[0]
        );
        assert_eq!(last["dropped"], 10);
        assert_eq!(last["after"], serde_json::json!([]));
    }

    /// A reading cancelled, as an input method says it (an empty preedit), leaves the field
    /// empty and nothing marked: the matrix's ja and zh `cancel` cells, red on X11, are not the
    /// field's.
    #[gpui::test]
    fn an_empty_preedit_takes_the_cancelled_reading_out(cx: &mut TestAppContext) {
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        let mut sink = s11_ime::field::FieldSink { field, cx };
        sink.apply(&ImeEvent::Mark("にほんご".into(), None));
        sink.apply(&ImeEvent::Mark(String::new(), None));
        assert_eq!(
            mark(&view, sink.cx),
            serde_json::json!({"text": "", "marked": null, "enter": null})
        );
    }

    /// Copy, cut and paste through GPUI's own clipboard: the selection out, the clipboard's
    /// text in its place; nothing while a composition is open.
    #[gpui::test]
    fn the_clipboard_keys_copy_cut_and_paste_through_gpuis_clipboard(cx: &mut TestAppContext) {
        let m = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        let keys = |k: &str| {
            k.split(' ')
                .map(|k| format!("{m}-{k}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        let text = |cx: &mut VisualTestContext| field.read_with(cx, |f, _| f.text().to_string());
        let clip = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| cx.read_from_clipboard().and_then(|i| i.text()))
        };
        cx.simulate_input("Iğdır'da çay");
        cx.simulate_keystrokes(&keys("a c"));
        assert_eq!(clip(cx).as_deref(), Some("Iğdır'da çay"));
        assert_eq!(text(cx), "Iğdır'da çay", "copy leaves the text");
        cx.simulate_keystrokes(&keys("a x"));
        assert_eq!(text(cx), "", "cut takes it out");
        cx.simulate_keystrokes(&keys("v v"));
        assert_eq!(text(cx), "Iğdır'da çayIğdır'da çay");
        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("今日は".into())));
        cx.simulate_keystrokes(&keys("a v"));
        assert_eq!(text(cx), "今日は", "pasted over the selection");
        if !cfg!(target_os = "macos") {
            cx.simulate_keystrokes("shift-insert");
            assert_eq!(text(cx), "今日は今日は", "Shift+Insert pastes too");
        }
        let mut sink = s11_ime::field::FieldSink {
            field: field.clone(),
            cx,
        };
        sink.apply(&ImeEvent::Mark("きょう".into(), None));
        sink.cx.simulate_keystrokes(&keys("x v"));
        assert_eq!(
            field.read_with(&*sink.cx, |f, _| f.model.marked_text().map(str::to_string)),
            Some("きょう".into()),
            "the keys do nothing while composing"
        );
        assert_eq!(clip(sink.cx).as_deref(), Some("今日は"));
    }

    /// A copied file pastes no text: not its path, as GPUI's `ClipboardItem::text()` would give
    /// it (Windows reads a copied file as its path), nor the paths of several glued (cd5cck).
    #[gpui::test]
    fn a_pasted_file_leaves_the_field_as_it_was(cx: &mut TestAppContext) {
        let paste = if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        };
        let (view, cx) = window(cx);
        let field = view.read_with(cx, |w, _| w.field.clone());
        cx.simulate_input("İzmir");
        for paths in [
            vec![r"D:\a\_temp\yapıştırılan.txt"],
            vec!["/tmp/bir.txt", "/tmp/iki.txt"],
        ] {
            let files = gpui::ExternalPaths(
                paths
                    .into_iter()
                    .map(std::path::PathBuf::from)
                    .collect::<Vec<_>>()
                    .into(),
            );
            cx.update(|_, cx| {
                cx.write_to_clipboard(ClipboardItem {
                    entries: vec![gpui::ClipboardEntry::ExternalPaths(files)],
                })
            });
            cx.simulate_keystrokes(paste);
            assert_eq!(field.read_with(cx, |f, _| f.text().to_string()), "İzmir");
        }
    }
}
