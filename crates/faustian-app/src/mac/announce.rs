//! macOS: a line said to a screen reader wherever the VoiceOver cursor is. The window's own
//! elements (the top bar and the lines under it) are in its accessibility tree now
//! (`faustian_app::skeleton`); while `skeleton::MAC_ANNOUNCES`, the lines this says have no
//! live region there, so each is said once. It goes in its own change, after a listening
//! session hears the tree alone say them. The pages have their own live regions (`assets/*/a11y.js`); this is for
//! what must be said when no page can say it.

use std::ffi::CString;

use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSAccessibilityAnnouncementRequestedNotification: *mut AnyObject;
    static NSAccessibilityAnnouncementKey: *mut AnyObject;
    static NSAccessibilityPriorityKey: *mut AnyObject;
    fn NSAccessibilityPostNotificationWithUserInfo(
        element: *mut AnyObject,
        notification: *mut AnyObject,
        user_info: *mut AnyObject,
    );
}

/// `NSAccessibilityPriorityHigh`: said at once, before what is being read.
const HIGH: isize = 90;

/// Asks AppKit to have `text` spoken, for the app's window. False when there was nothing to
/// ask (no application object, or a text with a NUL in it). Main thread only.
pub fn say(text: &str) -> bool {
    let Ok(text) = CString::new(text) else {
        return false;
    };
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return false;
        }
        // The announcement is the window's; before a window is the main one, the first.
        let mut element: *mut AnyObject = msg_send![app, mainWindow];
        if element.is_null() {
            let windows: *mut AnyObject = msg_send![app, windows];
            if !windows.is_null() {
                element = msg_send![windows, firstObject];
            }
        }
        if element.is_null() {
            element = app;
        }
        let line: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()];
        let priority: *mut AnyObject = msg_send![class!(NSNumber), numberWithInteger: HIGH];
        let info: *mut AnyObject = msg_send![class!(NSMutableDictionary), dictionary];
        if line.is_null() || info.is_null() {
            return false;
        }
        let _: () = msg_send![info, setObject: line, forKey: NSAccessibilityAnnouncementKey];
        let _: () = msg_send![info, setObject: priority, forKey: NSAccessibilityPriorityKey];
        NSAccessibilityPostNotificationWithUserInfo(
            element,
            NSAccessibilityAnnouncementRequestedNotification,
            info,
        );
    }
    true
}
