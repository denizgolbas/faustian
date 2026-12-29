//! macOS: a shown GPUI window, keys posted to it as AppKit events, and Metal's presented handler
//! for the time each frame reached the screen.
//!
//! - **Key in.** Each key is an `NSEvent` key-down made here with the current host time as its
//!   timestamp and posted to the application's event queue (`postEvent:atStart:`). AppKit takes it
//!   from the queue and sends it down its normal path (`sendEvent:` → the key window → GPUI's view
//!   `keyDown:`), where GPUI handles it and may draw at once (`draw_after_input`). No keyboard, no
//!   accessibility permission: the keyboard's and WindowServer's share before the event is not in
//!   the number.
//! - **Frame out.** Only in this process, `presentDrawable:` of the Metal command buffer class is
//!   wrapped: before the original runs, the drawable gets a presented handler, which reports
//!   `presentedTime` (host time, the same clock as the key's timestamp) once the frame is on the
//!   screen. GPUI's own code is not changed; the wrap is in this binary only.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use block2::RcBlock;
use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement, Render, Styled, Window, WindowBounds, WindowOptions, div, px, rgb,
    size,
};
use objc2::encode::{Encode, Encoding};
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{class, msg_send, sel};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s4_type_probe::{Frame, Key, Kind, pace_ms, pair, result};

use crate::Args;

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
}
#[link(name = "Metal", kind = "framework")]
unsafe extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

fn now() -> f64 {
    unsafe { CACurrentMediaTime() }
}

/// The key count the view drew last (set in `render`, read when the frame is handed over).
static DRAWN: AtomicU64 = AtomicU64::new(0);
/// While set, the view asks for every frame: the display's pace is read from those frames.
static ANIMATE: AtomicBool = AtomicBool::new(false);
/// 0: not recording; 1: the pace phase; 2: the key phase.
static PHASE: AtomicU64 = AtomicU64::new(0);
/// Every frame handed over while recording, with the phase it was in.
static FRAMES: Mutex<Vec<(u64, Frame)>> = Mutex::new(Vec::new());
/// How many presented handlers ran, and how many of them said the drawable was never shown
/// (`presentedTime` 0).
static HANDLED: AtomicU64 = AtomicU64::new(0);
static NOT_SHOWN: AtomicU64 = AtomicU64::new(0);
/// The command buffer class's own `presentDrawable:`.
static ORIGINAL: OnceLock<Imp> = OnceLock::new();

type PresentFn = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

/// The wrapped `-[MTLCommandBuffer presentDrawable:]`.
unsafe extern "C-unwind" fn present_drawable(
    this: *mut AnyObject,
    cmd: Sel,
    drawable: *mut AnyObject,
) {
    let phase = PHASE.load(Ordering::SeqCst);
    if phase != 0 && !drawable.is_null() {
        let index = {
            let mut f = FRAMES.lock().unwrap_or_else(|e| e.into_inner());
            f.push((
                phase,
                Frame {
                    tag: DRAWN.load(Ordering::SeqCst),
                    call_t: now(),
                    presented_t: 0.0,
                },
            ));
            f.len() - 1
        };
        let handler = RcBlock::new(move |d: *mut AnyObject| {
            // SAFETY: `d` is the drawable this handler was added to; `presentedTime` is a plain
            // CFTimeInterval property (macOS 10.15.4+), 0 when the drawable was never shown.
            let t: f64 = unsafe { msg_send![d, presentedTime] };
            HANDLED.fetch_add(1, Ordering::SeqCst);
            if t <= 0.0 {
                NOT_SHOWN.fetch_add(1, Ordering::SeqCst);
            }
            if let Ok(mut f) = FRAMES.lock() {
                f[index].1.presented_t = t;
            }
        });
        // SAFETY: `drawable` is the `id<MTLDrawable>` GPUI passes; the handler block is copied by
        // Metal.
        let _: () = unsafe { msg_send![drawable, addPresentedHandler: &*handler] };
    }
    if let Some(original) = ORIGINAL.get() {
        // SAFETY: `original` is the IMP this method had, with this very signature.
        let original: PresentFn = unsafe { std::mem::transmute::<Imp, PresentFn>(*original) };
        unsafe { original(this, cmd, drawable) };
    }
}

/// Wraps `presentDrawable:` of the command buffer class this machine's Metal device makes;
/// returns the class's name.
fn wrap_present() -> Result<String, String> {
    // SAFETY: plain Metal and Objective-C runtime calls on the main thread. The device and queue
    // are kept for the process's life on purpose.
    unsafe {
        let device = MTLCreateSystemDefaultDevice();
        if device.is_null() {
            return Err("no Metal device".into());
        }
        let queue: *mut AnyObject = msg_send![device, newCommandQueue];
        let buffer: *mut AnyObject = msg_send![queue, commandBuffer];
        if buffer.is_null() {
            return Err("no command buffer".into());
        }
        let class: &AnyClass = (*buffer).class();
        let method = class
            .instance_method(sel!(presentDrawable:))
            .ok_or("the command buffer class has no presentDrawable:")?;
        let ours: PresentFn = present_drawable;
        let old = method.set_implementation(std::mem::transmute::<PresentFn, Imp>(ours));
        ORIGINAL.set(old).map_err(|_| "wrapped twice")?;
        Ok(class.name().to_string_lossy().into_owned())
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}
// SAFETY: the same layout and encoding as CGPoint / NSPoint on 64-bit macOS.
unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

/// Posts one key-down for `ch` to the app's own event queue, stamped now; returns the stamp.
fn post_key(window_number: isize, ch: &std::ffi::CStr) -> f64 {
    let t = now();
    // SAFETY: AppKit calls on the main thread (GPUI's foreground executor runs there).
    unsafe {
        let s: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: ch.as_ptr()];
        let event: *mut AnyObject = msg_send![
            class!(NSEvent),
            keyEventWithType: 10usize, // NSEventTypeKeyDown
            location: Point { x: 0.0, y: 0.0 },
            modifierFlags: 0usize,
            timestamp: t,
            windowNumber: window_number,
            context: std::ptr::null_mut::<AnyObject>(),
            characters: s,
            charactersIgnoringModifiers: s,
            isARepeat: Bool::NO,
            keyCode: 0u16
        ];
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, postEvent: event, atStart: Bool::NO];
    }
    t
}

/// What AppKit says about the screens and the window: a probe that sees no presented frame
/// needs this to say why.
fn screen_note(window: &Window) -> String {
    let Some(RawWindowHandle::AppKit(h)) = HasWindowHandle::window_handle(window)
        .ok()
        .map(|h| h.as_raw())
    else {
        return "screens: no AppKit window".into();
    };
    let view = h.ns_view.as_ptr().cast::<AnyObject>();
    // SAFETY: AppKit property reads on the main thread; `view` is GPUI's live content view.
    unsafe {
        let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
        let count: usize = if screens.is_null() {
            0
        } else {
            msg_send![screens, count]
        };
        let main: *mut AnyObject = msg_send![class!(NSScreen), mainScreen];
        let fps: isize = if main.is_null() {
            0
        } else {
            msg_send![main, maximumFramesPerSecond]
        };
        let ns_window: *mut AnyObject = msg_send![view, window];
        let (visible, occlusion, key) = if ns_window.is_null() {
            (false, 0usize, false)
        } else {
            let v: Bool = msg_send![ns_window, isVisible];
            let o: usize = msg_send![ns_window, occlusionState];
            let k: Bool = msg_send![ns_window, isKeyWindow];
            (v.as_bool(), o, k.as_bool())
        };
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let active: Bool = msg_send![app, isActive];
        format!(
            "screens {count}, main screen max {fps} fps; window visible {visible}, occlusion state {occlusion:#x} (0x2 = visible), key {key}; app active {}",
            active.as_bool()
        )
    }
}

/// The window's AppKit window number, for the posted events.
fn window_number(window: &Window) -> Option<isize> {
    let RawWindowHandle::AppKit(h) = HasWindowHandle::window_handle(window).ok()?.as_raw() else {
        return None;
    };
    let view = h.ns_view.as_ptr().cast::<AnyObject>();
    // SAFETY: `view` is GPUI's live content view.
    unsafe {
        let ns_window: *mut AnyObject = msg_send![view, window];
        if ns_window.is_null() {
            return None;
        }
        Some(msg_send![ns_window, windowNumber])
    }
}

struct Probe {
    focus: FocusHandle,
    keys: u64,
    frames: u64,
}

impl Probe {
    fn on_key(&mut self, _: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.keys += 1;
        cx.notify();
    }
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        DRAWN.store(self.keys, Ordering::SeqCst);
        if ANIMATE.load(Ordering::SeqCst) {
            self.frames += 1;
            window.request_animation_frame();
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .text_3xl()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .child(format!("{} · {}", self.keys, self.frames))
    }
}

/// A tiny deterministic generator for the 30–50 ms gaps (no extra crate for one number).
struct Gaps(u64);
impl Gaps {
    fn next_ms(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        30 + (self.0 >> 33) % 21
    }
}

pub fn run(args: Args) {
    let singles = if args.quick { 40 } else { 200 };
    let bursts = if args.quick { 20 } else { 100 };
    let app = gpui_platform::application();
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(480.), px(240.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: true,
            focus: true,
            ..Default::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| Probe {
                focus: cx.focus_handle(),
                keys: 0,
                frames: 0,
            });
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            view
        });
        cx.activate(true);
        cx.spawn(async move |cx| {
            let fail = |cx: &mut gpui::AsyncApp, msg: String| {
                eprintln!("fa-type-probe: {msg}");
                cx.update(|cx| cx.quit());
            };
            let handle = match opened.await {
                Ok(h) => h,
                Err(e) => return fail(cx, format!("open_window: {e}")),
            };
            let exec = cx.background_executor().clone();
            let timer = move |ms: u64| exec.timer(Duration::from_millis(ms));
            // Let the window come up, take focus and settle.
            timer(1000).await;
            let mut notes = Vec::new();
            match wrap_present() {
                Ok(class) => notes.push(format!("presentDrawable: wrapped on {class} (this binary only; GPUI unchanged)")),
                Err(e) => return fail(cx, format!("could not wrap presentDrawable: {e}")),
            }
            let number = match handle.update(cx, |_, window, _| window_number(window)) {
                Ok(Some(n)) => n,
                _ => return fail(cx, "no AppKit window number".into()),
            };
            let key_window: bool = handle
                .update(cx, |_, window, _| window.is_window_active())
                .unwrap_or(false);
            notes.push(format!("window active (key) before the keys: {key_window}"));
            if let Ok(n) = handle.update(cx, |_, window, _| screen_note(window)) {
                notes.push(n);
            }

            // The pace: 1 s of a frame every refresh.
            PHASE.store(1, Ordering::SeqCst);
            ANIMATE.store(true, Ordering::SeqCst);
            let _ = handle.update(cx, |_, _, cx| cx.notify());
            timer(1000).await;
            ANIMATE.store(false, Ordering::SeqCst);
            timer(300).await;

            // The keys: singles, then bursts of two back to back.
            PHASE.store(2, Ordering::SeqCst);
            let mut keys = Vec::new();
            let mut gaps = Gaps(0x5eed_1234);
            let chars = [c"a", c"b", c"c", c"d", c"e", c"f", c"g", c"h", c"i", c"j"];
            let mut n = 0u64;
            for i in 0..singles {
                timer(gaps.next_ms()).await;
                n += 1;
                let t = cx.update(|_| post_key(number, chars[i % 10]));
                keys.push(Key { n, t, kind: Kind::Single });
            }
            for i in 0..bursts {
                timer(gaps.next_ms()).await;
                let (t1, t2) = cx.update(|_| (post_key(number, chars[i % 10]), post_key(number, chars[(i + 1) % 10])));
                n += 1;
                keys.push(Key { n, t: t1, kind: Kind::BurstFirst });
                n += 1;
                keys.push(Key { n, t: t2, kind: Kind::BurstSecond });
            }
            // The last presented handlers come a refresh or two later.
            timer(500).await;
            PHASE.store(0, Ordering::SeqCst);
            timer(200).await;

            let got = handle.update(cx, |v, _, _| v.keys).unwrap_or(0);
            let frames = FRAMES.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let pace: Vec<f64> = frames
                .iter()
                .filter(|(p, f)| *p == 1 && f.presented_t > 0.0)
                .map(|(_, f)| f.presented_t)
                .collect();
            let key_frames: Vec<Frame> = frames.iter().filter(|(p, _)| *p == 2).map(|(_, f)| *f).collect();
            notes.push(format!(
                "keys sent {n}, keys the view counted {got}; frames handed over: {} in the pace phase, {} in the key phase ({} never presented)",
                frames.iter().filter(|(p, _)| *p == 1).count(),
                key_frames.len(),
                key_frames.iter().filter(|f| f.presented_t <= 0.0).count()
            ));
            notes.push(format!(
                "presented handlers run: {}, of them presentedTime 0 (never shown): {}",
                HANDLED.load(Ordering::SeqCst),
                NOT_SHOWN.load(Ordering::SeqCst)
            ));
            notes.push(format!(
                "pattern: {singles} single keys 30–50 ms apart, then {bursts} bursts of two keys posted back to back, 30–50 ms apart"
            ));
            notes.push("key timestamp: an NSEvent made and posted in-process (host time); presented: Metal's presentedTime".into());
            let pace_ms = pace_ms(&pace);
            if let Some(p) = pace_ms {
                notes.push(format!("display pace seen: {p:.2} ms ({:.1} Hz), from presentedTime intervals while redrawing every frame", 1000.0 / p));
            } else {
                notes.push("display pace: no presented frames in the pace phase".into());
            }
            let r = result(&pair(&keys, &key_frames), pace_ms, notes);
            let ok = got == n;
            match serde_json::to_string_pretty(&r) {
                Ok(s) => {
                    if let Err(e) = std::fs::write(&args.out, s + "\n") {
                        eprintln!("fa-type-probe: writing {}: {e}", args.out.display());
                    }
                }
                Err(e) => eprintln!("fa-type-probe: {e}"),
            }
            if !ok {
                eprintln!("fa-type-probe: the view counted {got} of {n} keys");
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
