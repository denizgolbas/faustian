//! The system pasteboard for the test driver (orm6oj): Düzen's items are sent to a page as the
//! menu bar sends them, and a test reads what they put on the pasteboard. Only a test that may
//! write the pasteboard calls these (on CI, or with `FAUSTIAN_TEST_CLIPBOARD=1`): nothing is
//! kept and put back, since what a person copies meanwhile would be lost.

use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

const TEXT: &std::ffi::CStr = c"public.utf8-plain-text";

fn general() -> *mut AnyObject {
    // SAFETY: NSPasteboard's class method, the shared general pasteboard.
    unsafe { msg_send![class!(NSPasteboard), generalPasteboard] }
}

/// An NSString of `s` (autoreleased).
fn ns_string(s: &std::ffi::CStr) -> *mut AnyObject {
    // SAFETY: a NUL-terminated UTF-8 string.
    unsafe { msg_send![class!(NSString), stringWithUTF8String: s.as_ptr()] }
}

/// A Rust string of an NSString; none for nil.
fn string_of(ns: *mut AnyObject) -> Option<String> {
    if ns.is_null() {
        return None;
    }
    // SAFETY: an NSString; its UTF-8 bytes live as long as it does, copied at once.
    unsafe {
        let p: *const std::ffi::c_char = msg_send![ns, UTF8String];
        (!p.is_null()).then(|| std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned())
    }
}

/// The pasteboard's text and its change count (which moves with each write).
pub fn read() -> (Option<String>, i64) {
    let pb = general();
    // SAFETY: NSPasteboard's methods on the general pasteboard.
    unsafe {
        let text: *mut AnyObject = msg_send![pb, stringForType: ns_string(TEXT)];
        let change: isize = msg_send![pb, changeCount];
        (string_of(text), change as i64)
    }
}

/// Puts `text` on the pasteboard, alone.
pub fn write(text: &str) -> bool {
    let Ok(text) = std::ffi::CString::new(text) else {
        return false;
    };
    let pb = general();
    // SAFETY: NSPasteboard's methods on the general pasteboard.
    unsafe {
        let _: isize = msg_send![pb, clearContents];
        msg_send![pb, setString: ns_string(&text), forType: ns_string(TEXT)]
    }
}
