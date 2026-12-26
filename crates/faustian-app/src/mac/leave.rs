//! macOS: a quit that does not come through the window (the Dock's "Çık", the system logging
//! out or shutting down) reaches AppKit's `applicationShouldTerminate:`, which GPUI's app
//! delegate does not answer (so every such quit went at once). [`hook`] gives the delegate one:
//! with an agent at work and the user's own quit, the quit is held back and the window asks
//! (`faustian_app::leave`); the system's quit is never held up.

use std::ffi::{CStr, c_void};

use faustian_app::leave::{self, Quit};
use objc2::ffi;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel};

/// `NSTerminateCancel` and `NSTerminateNow`.
const CANCEL: usize = 0;
const NOW: usize = 1;

/// `keyAEQuitReason` ('why?').
const QUIT_REASON: u32 = u32::from_be_bytes(*b"why?");

/// The quit reason of the Apple event being handled, if it has one: the system's log out,
/// restart or shut down have one; the Dock's "Çık" and `terminate:` from the app have none.
fn quit_reason() -> Option<u32> {
    // SAFETY: Foundation calls on the main thread (AppKit calls the delegate there); every
    // object is checked for nil before use.
    unsafe {
        let manager: *mut AnyObject =
            msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        if manager.is_null() {
            return None;
        }
        let event: *mut AnyObject = msg_send![manager, currentAppleEvent];
        if event.is_null() {
            return None;
        }
        let reason: *mut AnyObject = msg_send![event, attributeDescriptorForKeyword: QUIT_REASON];
        if reason.is_null() {
            return None;
        }
        let code: u32 = msg_send![reason, enumCodeValue];
        Some(code)
    }
}

extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    let system = leave::system_reason(quit_reason());
    let allowed = leave::quit_allowed();
    let working = if system || allowed {
        None
    } else {
        leave::working()
    };
    match leave::on_quit(system, allowed, working) {
        Quit::Now => NOW,
        Quit::Ask => {
            leave::quit_asked();
            CANCEL
        }
    }
}

/// Gives the app delegate `applicationShouldTerminate:` ([`should_terminate`]). Once the app is
/// launched (the delegate is set), on the main thread; a delegate that has one keeps it.
pub fn hook() {
    // SAFETY: AppKit on the main thread; `should_terminate` has the method's signature
    // (`NSApplicationTerminateReply` is an `NSUInteger`; types "Q@:@").
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return;
        }
        let delegate: *mut AnyObject = msg_send![app, delegate];
        if delegate.is_null() {
            return;
        }
        let cls = ffi::object_getClass(delegate) as *mut AnyClass;
        if cls.is_null() {
            return;
        }
        let f: extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize = should_terminate;
        let imp: Imp = std::mem::transmute::<*const c_void, Imp>(f as *const c_void);
        let types: &CStr = c"Q@:@";
        let _ = ffi::class_addMethod(cls, sel!(applicationShouldTerminate:), imp, types.as_ptr());
    }
}

/// TEST ONLY: `[NSApp terminate:]`, as the Dock's "Çık" does (the test driver's
/// `app.terminate`).
#[cfg_attr(not(feature = "automation"), allow(dead_code))]
pub fn terminate() {
    // SAFETY: AppKit on the main thread.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if !app.is_null() {
            let _: () = msg_send![app, terminate: std::ptr::null_mut::<AnyObject>()];
        }
    }
}
