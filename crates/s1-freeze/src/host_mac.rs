//! macOS host: the app's own island host (`fa_island_host::Island`), a wry-built WKWebView
//! handed to GPUI as a `NativeView`. GPUI composites the view beneath what it paints after it
//! and leaves it out of a frame that does not lay it out, so this host hides the web view by
//! leaving it out of the next frame ([`Host::element`]), and a popup painted over the slot
//! covers it in the popup's own frame. The freeze test's own additions:
//! - a snapshot (WKWebView's `takeSnapshotWithConfiguration`, as a PNG, decoded on the CPU);
//! - the window's pixels from the window server (`CGWindowListCreateImage` of this window,
//!   its content area cut out), which needs no screen recording permission for a window of
//!   the process itself;
//! - key presses through AppKit's event queue (`-[NSApplication postEvent:atStart:]`): the
//!   window system's own path (`CGEventPost`) would need the Accessibility permission, which
//!   a CI runner does not give a new binary.
//!
//! Everything runs on the main thread, as GPUI and WebKit do; the capture thread only calls
//! CoreGraphics.
//!
//! A window that is never shown (a desk Mac, `Args::shown`) gets no frames of its own: the
//! host draws it by hand ([`Pump`]), and the window server has no picture of it, so the
//! screen part of the test cannot pass there.

use std::{
    cell::Cell,
    ffi::{CString, c_void},
    rc::Rc,
    time::{Duration, Instant},
};

use fa_island_host::{Inbox, Incoming, Island, Spec, mac::Pump};
use gpui::{AnyElement, App, Focusable as _, IntoElement as _, Window};
use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_freeze::{frames::Capture, page};

use crate::{
    app::{Ev, Host, Tx, snap_from_png},
    capture::Capturer,
};

/// Headless (no Dock icon, never activated) unless the window is to be shown.
pub fn application(shown: bool) -> gpui::Application {
    let app = gpui_platform::application();
    if shown {
        app
    } else {
        app.with_windowing(gpui::WindowingRequest::Headless)
    }
}

/// How often the page's messages are taken from the island's inbox (and, in a window that is
/// never shown, how often it is drawn by hand: every fourth time).
const INBOX_EVERY: Duration = Duration::from_millis(4);

/// GPUI leaves a laid-out native view a clear hole in its frame and hides a view left out of a
/// frame at once, before that frame is on screen. Left out in the same frame the snapshot
/// first covers it, the hole showed the window's black for a frame (macos-15-intel, run
/// 52474823871). So the snapshot is painted above the view, which stays laid out under it
/// for this many frames after it is hidden or shown again.
const SETTLE_FRAMES: u8 = 2;

/// Whether the web view is to be seen, and how many frames it stays laid out under the
/// snapshot after that changed.
struct Showing {
    shown: Cell<bool>,
    settle: Cell<u8>,
}

impl Default for Showing {
    fn default() -> Self {
        Self {
            shown: Cell::new(true),
            settle: Cell::new(0),
        }
    }
}

impl Showing {
    fn set(&self, visible: bool) {
        if self.shown.replace(visible) != visible {
            self.settle.set(SETTLE_FRAMES);
        }
    }

    /// Whether the view is laid out this frame; asked once per frame, after [`Self::cover`].
    fn laid_out(&self) -> bool {
        let settle = self.settle.get();
        self.settle.set(settle.saturating_sub(1));
        self.shown.get() || settle > 0
    }

    /// Whether the snapshot is above the view this frame.
    fn cover(&self) -> bool {
        !self.shown.get() || self.settle.get() > 0
    }

    fn settling(&self) -> bool {
        self.settle.get() > 0
    }
}

pub struct MacHost {
    island: Island,
    /// Whether the web view is to be seen, and laid out ([`Host::element`]).
    showing: Showing,
    /// GPUI's NSView of the window.
    view: Retained<AnyObject>,
    tx: Tx,
}

/// Creates the island in `window`, inside a window update on the main thread.
pub fn create(window: &mut Window, cx: &mut App, tx: Tx) -> Result<Rc<dyn Host>, String> {
    let view = gpui_view(window).ok_or("the window has no AppKit view")?;
    let inbox: Inbox = Rc::default();
    let spec = Spec::new(
        s1_bridge::origin::start_url(page::KIND, page::START),
        page::serve,
        page::allow,
    );
    let island = Island::create(spec, inbox.clone(), window, cx)
        .map_err(|e| format!("WKWebView island: {e}"))?;
    // A window that is never shown is drawn by hand; one that is shown draws itself.
    let pump = if is_visible(&view) {
        None
    } else {
        Pump::new(window)
    };
    let pages = tx.clone();
    cx.spawn(async move |cx| {
        let mut n = 0u32;
        loop {
            cx.background_executor().timer(INBOX_EVERY).await;
            for incoming in inbox.take() {
                match incoming {
                    Incoming::Message { at, from, raw } => {
                        if pages
                            .unbounded_send(Ev::Page {
                                from,
                                body: raw,
                                at,
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                    other => eprintln!("freeze: the island reported {other:?}"),
                }
            }
            n += 1;
            if n.is_multiple_of(4)
                && let Some(p) = &pump
            {
                p.draw();
            }
        }
    })
    .detach();
    Ok(Rc::new(MacHost {
        island,
        showing: Showing::default(),
        view,
        tx,
    }))
}

fn gpui_view(window: &Window) -> Option<Retained<AnyObject>> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: the handle's view is GPUI's live NSView; retaining it keeps it alive.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }
}

/// The NSWindow of GPUI's view (nil-checked by the caller).
fn ns_window(view: &AnyObject) -> *mut AnyObject {
    // SAFETY: main thread; `window` is a plain NSView getter.
    unsafe { msg_send![view, window] }
}

fn is_visible(view: &AnyObject) -> bool {
    let window = ns_window(view);
    // SAFETY: main thread; nil-checked; `isVisible` is a plain NSWindow getter.
    !window.is_null() && unsafe { msg_send![window, isVisible] }
}

impl Host for MacHost {
    /// Nothing to do: the native view is where its element is laid out.
    fn set_bounds(&self, _: s1_freeze::PhysRect) {}

    /// To be seen or not from the next frame on, which the caller asks for. Either way the
    /// view stays laid out, under the snapshot, for [`SETTLE_FRAMES`] frames.
    fn set_visible(&self, visible: bool) {
        self.showing.set(visible);
    }

    /// GPUI gives the view the keyboard while its focus handle is focused.
    fn focus_island(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.island.view.focus_handle(cx), cx);
    }

    /// The GPUI window has the keyboard as long as no native view's handle is focused; the
    /// popup's own handle is focused right after this.
    fn focus_window(&self, _: &mut Window, _: &mut App) {}

    fn post(&self, script: String) {
        self.island.post(&script);
    }

    fn snapshot(&self, requested: Instant, by_service: bool) {
        let tx = self.tx.clone();
        self.island.snapshot(move |png| {
            let got = Instant::now();
            let result = png.and_then(|png| snap_from_png(&png, requested, got));
            let _ = tx.unbounded_send(Ev::Snap {
                requested,
                by_service,
                result,
            });
        });
    }

    fn capturer(&self) -> Result<Box<dyn Capturer>, String> {
        let window = ns_window(&self.view);
        if window.is_null() {
            return Err("the view has no window".into());
        }
        // SAFETY: main thread; `window` is GPUI's live NSWindow; plain getters.
        let (number, frame, content): (isize, Rect, Rect) = unsafe {
            let number: isize = msg_send![window, windowNumber];
            let frame: Rect = msg_send![window, frame];
            let content: Rect = msg_send![window, contentRectForFrameRect: frame];
            (number, frame, content)
        };
        let id = u32::try_from(number).map_err(|_| format!("window number {number}"))?;
        Ok(Box::new(CgCapture {
            id,
            frame_w: frame.size.width,
            content: (content.size.width, content.size.height),
        }))
    }

    fn type_key(&self, ch: char) -> Result<(), String> {
        let code = key_code(ch).ok_or_else(|| format!("no key for {ch:?}"))?;
        let window = ns_window(&self.view);
        if window.is_null() {
            return Err("the view has no window".into());
        }
        let text = CString::new(ch.to_string()).map_err(|e| e.to_string())?;
        // SAFETY: main thread; every object is nil-checked before it is used; the selectors
        // are AppKit's (`+[NSEvent keyEventWithType:…]`, `-[NSApplication postEvent:atStart:]`).
        unsafe {
            let number: isize = msg_send![window, windowNumber];
            let chars: *mut AnyObject =
                msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()];
            let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            if chars.is_null() || info.is_null() || app.is_null() {
                return Err("AppKit gave no string, process info or application".into());
            }
            for kind in [NS_KEY_DOWN, NS_KEY_UP] {
                let now: f64 = msg_send![info, systemUptime];
                let event: *mut AnyObject = msg_send![
                    class!(NSEvent),
                    keyEventWithType: kind,
                    location: Point { x: 0.0, y: 0.0 },
                    modifierFlags: 0usize,
                    timestamp: now,
                    windowNumber: number,
                    context: std::ptr::null_mut::<AnyObject>(),
                    characters: chars,
                    charactersIgnoringModifiers: chars,
                    isARepeat: Bool::NO,
                    keyCode: code
                ];
                if event.is_null() {
                    return Err("AppKit made no key event".into());
                }
                let _: () = msg_send![app, postEvent: event, atStart: Bool::NO];
            }
        }
        Ok(())
    }

    /// Laid out while it is to be seen, and in the frames after a change (one frame fewer
    /// each time it is asked, once per frame).
    fn element(&self) -> Option<AnyElement> {
        self.showing
            .laid_out()
            .then(|| self.island.view.clone().into_any_element())
    }

    fn cover(&self) -> bool {
        self.showing.cover()
    }

    fn settling(&self) -> bool {
        self.showing.settling()
    }
}

/// `NSEventTypeKeyDown`, `NSEventTypeKeyUp`.
const NS_KEY_DOWN: usize = 10;
const NS_KEY_UP: usize = 11;

/// The ANSI key code (`kVK_ANSI_*`) of a letter or digit the test types.
fn key_code(ch: char) -> Option<u16> {
    const LETTERS: [u16; 26] = [
        0x00, 0x0B, 0x08, 0x02, 0x0E, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2E, 0x2D, 0x1F,
        0x23, 0x0C, 0x0F, 0x01, 0x11, 0x20, 0x09, 0x0D, 0x07, 0x10, 0x06,
    ];
    const DIGITS: [u16; 10] = [0x1D, 0x12, 0x13, 0x14, 0x15, 0x17, 0x16, 0x1A, 0x1C, 0x19];
    let c = ch.to_ascii_lowercase();
    match c {
        'a'..='z' => Some(LETTERS[(c as u8 - b'a') as usize]),
        '0'..='9' => Some(DIGITS[(c as u8 - b'0') as usize]),
        _ => None,
    }
}

/// The window's content area as the window server has it, physical px, BGRA.
struct CgCapture {
    id: u32,
    /// The window's frame width and its content area's size, points (`-[NSWindow frame]`,
    /// `contentRectForFrameRect:`): the picture is the whole frame, title bar included.
    frame_w: f64,
    content: (f64, f64),
}

impl Capturer for CgCapture {
    fn capture(&mut self) -> Result<Capture, String> {
        // SAFETY: CoreGraphics calls on objects made and released here; every one is
        // nil-checked; `bgra` has `stride * h` bytes for the bitmap context.
        unsafe {
            let image = CGWindowListCreateImage(
                CG_RECT_NULL,
                K_CG_WINDOW_LIST_OPTION_INCLUDING_WINDOW,
                self.id,
                K_CG_WINDOW_IMAGE_BOUNDS_IGNORE_FRAMING,
            );
            if image.is_null() {
                return Err("the window server gave no picture of the window".into());
            }
            let (iw, ih) = (CGImageGetWidth(image), CGImageGetHeight(image));
            let Some(cut) = content_cut((iw, ih), self.frame_w, self.content) else {
                CGImageRelease(image);
                return Err(format!("a picture of {iw}x{ih} for this window"));
            };
            let part = CGImageCreateWithImageInRect(
                image,
                CgRect {
                    origin: Point {
                        x: 0.0,
                        y: cut.top as f64,
                    },
                    size: Size {
                        width: cut.w as f64,
                        height: cut.h as f64,
                    },
                },
            );
            CGImageRelease(image);
            if part.is_null() {
                return Err("the content area could not be cut out".into());
            }
            let stride = cut.w * 4;
            let mut bgra = vec![0u8; stride * cut.h];
            let space = CGColorSpaceCreateDeviceRGB();
            let ctx = CGBitmapContextCreate(
                bgra.as_mut_ptr().cast(),
                cut.w,
                cut.h,
                8,
                stride,
                space,
                K_CG_IMAGE_ALPHA_NONE_SKIP_FIRST | K_CG_BITMAP_BYTE_ORDER_32_LITTLE,
            );
            CGColorSpaceRelease(space);
            if ctx.is_null() {
                CGImageRelease(part);
                return Err("no bitmap context".into());
            }
            CGContextDrawImage(
                ctx,
                CgRect {
                    origin: Point { x: 0.0, y: 0.0 },
                    size: Size {
                        width: cut.w as f64,
                        height: cut.h as f64,
                    },
                },
                part,
            );
            CGContextRelease(ctx);
            CGImageRelease(part);
            for p in bgra.as_chunks_mut::<4>().0 {
                p[3] = 255;
            }
            Ok(Capture {
                w: cut.w as u32,
                h: cut.h as u32,
                bgra,
            })
        }
    }
}

/// Where the content area is in a picture of the whole window frame, px.
#[derive(Debug, PartialEq, Eq)]
struct Cut {
    top: usize,
    w: usize,
    h: usize,
}

/// The content area of a `(w, h)` px picture of a window `frame_w` points wide whose content
/// area is `content` points: the bottom of the picture (the title bar is on top), at the
/// picture's own scale. None for a picture that cannot be this window's.
fn content_cut(picture: (usize, usize), frame_w: f64, content: (f64, f64)) -> Option<Cut> {
    let (iw, ih) = picture;
    if iw == 0 || ih == 0 || frame_w <= 0.0 {
        return None;
    }
    let scale = iw as f64 / frame_w;
    let w = ((content.0 * scale).round() as usize).min(iw);
    let h = (content.1 * scale).round() as usize;
    if w == 0 || h == 0 || h > ih {
        return None;
    }
    Some(Cut { top: ih - h, w, h })
}

/// AppKit's `NSPoint` (`CGPoint`) and `NSSize` (`CGSize`), two f64 each, and a rect of them.
#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    origin: Point,
    size: Size,
}

/// The same rect, for the CoreGraphics calls.
type CgRect = Rect;

// SAFETY: the layouts are CoreGraphics' (two f64 each, then two of those), as named.
unsafe impl objc2::Encode for Point {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: as above.
unsafe impl objc2::Encode for Size {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: as above.
unsafe impl objc2::Encode for Rect {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
}

/// `CGRectNull`: the window's own bounds.
const CG_RECT_NULL: CgRect = CgRect {
    origin: Point {
        x: f64::INFINITY,
        y: f64::INFINITY,
    },
    size: Size {
        width: 0.0,
        height: 0.0,
    },
};
const K_CG_WINDOW_LIST_OPTION_INCLUDING_WINDOW: u32 = 1 << 3;
const K_CG_WINDOW_IMAGE_BOUNDS_IGNORE_FRAMING: u32 = 1 << 0;
const K_CG_IMAGE_ALPHA_NONE_SKIP_FIRST: u32 = 6;
const K_CG_BITMAP_BYTE_ORDER_32_LITTLE: u32 = 2 << 12;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCreateImage(
        bounds: CgRect,
        list_option: u32,
        window: u32,
        image_option: u32,
    ) -> *mut c_void;
    fn CGImageGetWidth(image: *mut c_void) -> usize;
    fn CGImageGetHeight(image: *mut c_void) -> usize;
    fn CGImageCreateWithImageInRect(image: *mut c_void, rect: CgRect) -> *mut c_void;
    fn CGImageRelease(image: *mut c_void);
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
    ) -> *mut c_void;
    fn CGContextDrawImage(ctx: *mut c_void, rect: CgRect, image: *mut c_void);
    fn CGContextRelease(ctx: *mut c_void);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame as the render asks: is the snapshot above, is the view laid out.
    fn frame(s: &Showing) -> (bool, bool) {
        let cover = s.cover();
        (cover, s.laid_out())
    }

    #[test]
    fn the_view_stays_under_the_snapshot_for_two_frames_after_a_change() {
        let s = Showing::default();
        assert_eq!(frame(&s), (false, true), "live");
        assert!(!s.settling());
        s.set(false);
        assert!(s.settling());
        assert_eq!(
            frame(&s),
            (true, true),
            "hidden: first frame covers the view"
        );
        assert_eq!(frame(&s), (true, true), "hidden: second frame");
        assert_eq!(frame(&s), (true, false), "hidden: then left out");
        assert!(!s.settling());
        s.set(false);
        assert!(!s.settling(), "hiding again changes nothing");
        s.set(true);
        assert_eq!(frame(&s), (true, true), "shown: the snapshot still above");
        assert_eq!(frame(&s), (true, true));
        assert_eq!(frame(&s), (false, true), "shown: live");
        assert!(!s.settling());
    }

    #[test]
    fn the_content_area_is_the_bottom_of_the_frames_picture() {
        // 900x600 points of content under a 28 point title bar, at 1x and at 2x.
        assert_eq!(
            content_cut((900, 628), 900.0, (900.0, 600.0)),
            Some(Cut {
                top: 28,
                w: 900,
                h: 600
            })
        );
        assert_eq!(
            content_cut((1800, 1256), 900.0, (900.0, 600.0)),
            Some(Cut {
                top: 56,
                w: 1800,
                h: 1200
            })
        );
        // A picture smaller than the content area, or none, is not this window's.
        assert_eq!(content_cut((900, 500), 900.0, (900.0, 600.0)), None);
        assert_eq!(content_cut((0, 0), 900.0, (900.0, 600.0)), None);
    }

    #[test]
    fn the_keys_the_test_types_have_their_ansi_codes() {
        // kVK_ANSI_A, kVK_ANSI_X, kVK_ANSI_Y (Carbon's Events.h).
        assert_eq!(key_code('a'), Some(0x00));
        assert_eq!(key_code('X'), Some(0x07));
        assert_eq!(key_code('y'), Some(0x10));
        assert_eq!(key_code('0'), Some(0x1D));
        assert_eq!(key_code('!'), None);
    }

    /// The rects and points passed to AppKit are the types the runtime says it takes.
    #[test]
    fn the_structs_are_appkits_own_types() {
        use objc2::{Encode, runtime::AnyClass};
        let window = AnyClass::get(c"NSWindow").expect("AppKit's NSWindow");
        let frame = window
            .instance_method(objc2::sel!(frame))
            .expect("-[NSWindow frame]");
        let given = frame.return_type();
        assert!(Rect::ENCODING.equivalent_to_str(given.to_str().unwrap()));
    }
}
