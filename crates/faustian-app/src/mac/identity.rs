//! macOS: the app's name and icon when no `.app` is around the binary (`cargo run`). Without
//! these the Dock and the menu bar show the binary's name, `faustian-app`, and the generic icon
//! of a command-line tool. A packaged app's `Info.plist` already names it and gives its icon
//! (`ci/mac_preview_app.sh`); `name` and `icon` then leave the bundle alone.

use std::ffi::{CStr, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};

/// The name the Dock and the menu bar show.
pub const NAME: &CStr = c"Faustian";

/// v2's app icon (`assets/v2/README.md`).
static ICON: &[u8] = include_bytes!("../../assets/v2/icon-512.png");

/// An `NSString` for `s` (autoreleased).
unsafe fn ns_string(s: &CStr) -> *mut AnyObject {
    unsafe { msg_send![class!(NSString), stringWithUTF8String: s.as_ptr()] }
}

/// Whether `icon` gave the application v2's icon (no bundle's icon was there).
static GAVE_ICON: AtomicBool = AtomicBool::new(false);

/// The main bundle's `Info.plist` keys (for an unbundled binary, the ones AppKit made up).
unsafe fn info() -> *mut AnyObject {
    let bundle: *mut AnyObject = unsafe { msg_send![class!(NSBundle), mainBundle] };
    if bundle.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { msg_send![bundle, infoDictionary] }
}

/// Whether the main bundle's `Info.plist` has `key` (a packaged app's has its name and icon).
unsafe fn has(key: &CStr) -> bool {
    unsafe {
        let info = info();
        if info.is_null() {
            return false;
        }
        let value: *mut AnyObject = msg_send![info, objectForKey: ns_string(key)];
        !value.is_null()
    }
}

/// Names the process "Faustian" before the application starts: the menu bar takes the
/// bundle's `CFBundleName` and the Dock the process's name when the app registers, so this
/// runs before `gpui_platform::application()`. A packaged app (its `Info.plist` has a
/// `CFBundleName`) is left as it is. On the main thread.
pub fn name() {
    // SAFETY: Foundation calls on the main thread before AppKit starts. The info dictionary of
    // an unbundled binary is the mutable one CFBundle made; it is only written when it has no
    // `CFBundleName`.
    unsafe {
        if has(c"CFBundleName") {
            return;
        }
        let name = ns_string(NAME);
        let process: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
        if !process.is_null() {
            let _: () = msg_send![process, setProcessName: name];
        }
        let info = info();
        if !info.is_null() {
            let mutable: Bool = msg_send![info, respondsToSelector: objc2::sel!(setObject:forKey:)];
            if mutable.as_bool() {
                let _: () = msg_send![info, setObject: name, forKey: ns_string(c"CFBundleName")];
            }
        }
    }
}

/// v2's icon as an `NSImage` (+1 retained); nil if it does not decode.
unsafe fn v2_icon() -> *mut AnyObject {
    unsafe {
        let data: *mut AnyObject = msg_send![
            class!(NSData),
            dataWithBytes: ICON.as_ptr().cast::<c_void>(),
            length: ICON.len()
        ];
        if data.is_null() {
            return std::ptr::null_mut();
        }
        let image: *mut AnyObject = msg_send![class!(NSImage), alloc];
        msg_send![image, initWithData: data]
    }
}

/// Gives the running application v2's icon (the Dock's, and the About panel's), unless it is a
/// packaged app with its own (`CFBundleIconFile`). After the application has started, on the
/// main thread.
pub fn icon() {
    // SAFETY: AppKit calls on the main thread once NSApplication exists (GPUI's launch
    // callback). The application keeps its own copy; ours is released.
    unsafe {
        if has(c"CFBundleIconFile") {
            return;
        }
        let image = v2_icon();
        if image.is_null() {
            return;
        }
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if !app.is_null() {
            let _: () = msg_send![app, setApplicationIconImage: image];
            GAVE_ICON.store(true, Ordering::Relaxed);
        }
        let _: () = msg_send![image, release];
    }
}

#[cfg(feature = "automation")]
pub use check::report;

/// What the test driver reads back (`app.identity`); a build without the driver has none of it.
#[cfg(feature = "automation")]
mod check {
    use super::*;
    use objc2::encode::{Encode, Encoding};
    use serde_json::{Value, json};
    use std::ffi::c_char;

    /// `s` as Rust text; `None` for nil.
    unsafe fn text(s: *mut AnyObject) -> Option<String> {
        if s.is_null() {
            return None;
        }
        let utf8: *const c_char = unsafe { msg_send![s, UTF8String] };
        (!utf8.is_null()).then(|| {
            unsafe { CStr::from_ptr(utf8) }
                .to_string_lossy()
                .into_owned()
        })
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size {
        w: f64,
        h: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        origin: Point,
        size: Size,
    }

    // SAFETY: the layouts above are CoreGraphics' CGPoint, CGSize and CGRect on 64-bit macOS.
    unsafe impl Encode for Point {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for Size {
        const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }
    unsafe impl Encode for Rect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
    }

    /// The side of the thumbnails `report` compares.
    const THUMB: usize = 32;

    /// `image` drawn into a THUMB × THUMB RGBA bitmap; `None` if AppKit gives no bitmap.
    unsafe fn thumb(image: *mut AnyObject) -> Option<Vec<u8>> {
        unsafe {
            let rep: *mut AnyObject = msg_send![class!(NSBitmapImageRep), alloc];
            let rep: *mut AnyObject = msg_send![
                rep,
                initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>(),
                pixelsWide: THUMB as isize,
                pixelsHigh: THUMB as isize,
                bitsPerSample: 8isize,
                samplesPerPixel: 4isize,
                hasAlpha: Bool::YES,
                isPlanar: Bool::NO,
                colorSpaceName: ns_string(c"NSDeviceRGBColorSpace"),
                bytesPerRow: (THUMB * 4) as isize,
                bitsPerPixel: 32isize
            ];
            if rep.is_null() {
                return None;
            }
            let context: *mut AnyObject =
                msg_send![class!(NSGraphicsContext), graphicsContextWithBitmapImageRep: rep];
            let mut out = None;
            if !context.is_null() {
                let _: () = msg_send![class!(NSGraphicsContext), saveGraphicsState];
                let _: () = msg_send![class!(NSGraphicsContext), setCurrentContext: context];
                let to = Rect {
                    origin: Point { x: 0.0, y: 0.0 },
                    size: Size {
                        w: THUMB as f64,
                        h: THUMB as f64,
                    },
                };
                let all = Rect {
                    origin: Point { x: 0.0, y: 0.0 },
                    size: Size { w: 0.0, h: 0.0 },
                };
                // NSCompositingOperationCopy.
                let _: () = msg_send![
                    image,
                    drawInRect: to,
                    fromRect: all,
                    operation: 1usize,
                    fraction: 1.0f64
                ];
                let _: () = msg_send![context, flushGraphics];
                let _: () = msg_send![class!(NSGraphicsContext), restoreGraphicsState];
                let bytes: *const u8 = msg_send![rep, bitmapData];
                if !bytes.is_null() {
                    out = Some(std::slice::from_raw_parts(bytes, THUMB * THUMB * 4).to_vec());
                }
            }
            let _: () = msg_send![rep, release];
            out
        }
    }

    /// What the Dock and the menu bar are given, for the test driver (`app.identity`): the
    /// process's name, the bundle's `CFBundleName` and `CFBundleIdentifier`, whether `icon` gave
    /// the application its icon (`gaveIcon`; a packaged app's comes from its bundle), and how
    /// far the application's icon is from
    /// v2's (the mean difference of their 32 px thumbnails' channels, 0–255; AppKit keeps a copy
    /// of the image it is given, so the image itself cannot be compared).
    pub fn report() -> Value {
        // SAFETY: reads on the main thread (the driver's calls run there).
        unsafe {
            let process: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
            let process_name = if process.is_null() {
                None
            } else {
                text(msg_send![process, processName])
            };
            let info = info();
            let key = |k: &CStr| -> Option<String> {
                if info.is_null() {
                    None
                } else {
                    text(msg_send![info, objectForKey: ns_string(k)])
                }
            };
            let bundle_name = key(c"CFBundleName");
            let bundle_id = key(c"CFBundleIdentifier");
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let shown = if app.is_null() {
                None
            } else {
                let image: *mut AnyObject = msg_send![app, applicationIconImage];
                if image.is_null() { None } else { thumb(image) }
            };
            let v2 = v2_icon();
            let wanted = if v2.is_null() {
                None
            } else {
                let t = thumb(v2);
                let _: () = msg_send![v2, release];
                t
            };
            let distance = match (shown, wanted) {
                (Some(a), Some(b)) => {
                    let sum: u64 = a
                        .iter()
                        .zip(&b)
                        .map(|(x, y)| u64::from(x.abs_diff(*y)))
                        .sum();
                    Some(sum as f64 / a.len() as f64)
                }
                _ => None,
            };
            json!({
                "process": process_name,
                "bundle": bundle_name,
                "id": bundle_id,
                "gaveIcon": GAVE_ICON.load(Ordering::Relaxed),
                "iconDistance": distance,
            })
        }
    }
}
