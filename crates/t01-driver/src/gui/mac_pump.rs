//! macOS hidden mode: a window that is never shown gets no display-link frames, so the app
//! draws one by hand after anything changed (the same two calls as `s1-island`'s `FramePump`,
//! wqeph2): ask GPUI's layer to display, which runs GPUI's frame at once. Call it outside any
//! GPUI update.

use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use raw_window_handle::RawWindowHandle;

pub struct FramePump {
    view: Retained<AnyObject>,
}

impl FramePump {
    pub fn new(raw: RawWindowHandle) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = raw else {
            return None;
        };
        // SAFETY: the handle's view is GPUI's live NSView; retaining it keeps it alive.
        let view = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }?;
        Some(Self { view })
    }

    pub fn display(&self) {
        // SAFETY: main thread; the layer is nil-checked.
        unsafe {
            let layer: *mut AnyObject = msg_send![&*self.view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setNeedsDisplay];
                let _: () = msg_send![layer, displayIfNeeded];
            }
        }
    }
}
