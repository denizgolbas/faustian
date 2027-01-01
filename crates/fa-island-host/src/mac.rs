//! The macOS host: a wry-built WKWebView handed to GPUI as a `NativeView`.
//!
//! wry gives the web view, the `faustian-island://` scheme handler, page → host messages and
//! the navigation delegate; the view is then taken out of GPUI's own NSView and handed to
//! GPUI as a `NativeView`, which owns its frame, visibility and stacking. So an island is
//! placed like any other element: put [`Island::view`] in the layout, and leave it out to
//! hide it. (As S1.2's `s1-island` did for one island and S3's `s3-chats` for seven.)
//!
//! Everything runs on the main thread. There is no process lever on macOS (plan/03 §4.2):
//! every WKWebView gets its own web content process.
//!
//! A window that is never shown gets no display-link frames, so GPUI never places the
//! native views; [`Pump`] makes it draw by hand. A page in such a window is
//! `visibilityState: hidden` and gets **no animation frames at all**: a page must not wait
//! for `requestAnimationFrame` before it says it is ready.

use std::{
    cell::{Cell, OnceCell},
    ptr::NonNull,
    rc::{Rc, Weak},
    sync::{Arc, Mutex, MutexGuard},
};

use gpui::{AnyElement, AnyWindowHandle, App, AsyncApp, IntoElement, NativeView, Window};
use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_bridge::origin::SCHEME;
use wry::{
    NewWindowResponse, PageLoadEvent, WebView, WebViewBuilder, WebViewBuilderExtDarwin,
    WebViewExtMacOS, WryWebView,
};

use crate::{
    FileDrops, Inbox, Spec, StartWatch, dragged, message, navigation, new_window, respond,
};

#[cfg(feature = "test-hooks")]
thread_local! {
    /// TEST ONLY: the next island made on this thread never starts.
    static NEVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// TEST ONLY: the next island made on this thread never loads its start page, as a web view
/// that never asks for it: the host's watch gives the page up ([`Island::gave_up`]), and an
/// island made after it starts as ever. So that a test need not wait three seconds, this
/// island's watch waits [`NEVER_WAIT`] instead of `StartWatch::WAIT`.
#[cfg(feature = "test-hooks")]
pub fn never_start_for_test() {
    NEVER.with(|n| n.set(true));
}

/// TEST ONLY: how long the watch of an island made after [`never_start_for_test`] waits.
#[cfg(feature = "test-hooks")]
pub const NEVER_WAIT: std::time::Duration = std::time::Duration::from_millis(200);

/// The island's start watch. wry wants a scheme handler that could be called from any thread,
/// so the watch is behind a lock; a panic while it was held leaves a watch that is still one.
fn locked(watch: &Mutex<StartWatch>) -> MutexGuard<'_, StartWatch> {
    watch.lock().unwrap_or_else(|e| e.into_inner())
}

/// One island: its web view and the element that shows it.
pub struct Island {
    /// Keeps wry's delegates and scheme handler alive.
    webview: Rc<WebView>,
    /// Whether the page started, and how often it was loaded again ([`Island::restarts`]).
    watch: Arc<Mutex<StartWatch>>,
    _wk: Retained<WryWebView>,
    /// Whether wry's first navigation was committed: before it wry keeps the scripts it is
    /// given and runs them then, in their order ([`Island::try_post`]).
    committed: Rc<Cell<bool>>,
    /// Put this in the window's layout where the island belongs. A view that is not in the
    /// layout is not shown.
    pub view: NativeView,
    /// Where files dropped on this island go, if it takes them (`Spec::with_file_drops`).
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    drops: Option<FileDrops>,
}

impl Island {
    /// Creates the island in `window`, from a task (outside any window update). The same
    /// call on every OS.
    pub fn open(
        spec: Spec,
        inbox: Inbox,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        window.update(cx, |_, window, cx| Self::create(spec, inbox, window, cx))?
    }

    /// The island as an element: it is shown where this is laid out.
    pub fn element(&self) -> AnyElement {
        self.view.clone().into_any_element()
    }

    /// Nothing to do on macOS: a `NativeView` that is not in the layout is not shown. The
    /// other hosts need the call, so shared code makes it.
    pub fn set_visible(&self, _visible: bool) {}

    /// The web view's size now, in points (its frame, as the last draw placed it). The test
    /// driver reads it after drawing a hidden window by hand ([`Pump`]).
    pub fn size(&self) -> (f64, f64) {
        // SAFETY: main thread; `frame` is a plain NSView getter on the live web view.
        let frame: Rect = unsafe { msg_send![&*self._wk, frame] };
        (frame.size.width, frame.size.height)
    }

    /// Which web view this is, while it lives (the test driver keeps each one's [`Self::size`]
    /// by it: a name such as "chat" moves to another island when another chat is shown).
    pub fn view_id(&self) -> usize {
        Retained::as_ptr(&self._wk) as usize
    }

    /// Creates the web view and loads `spec.start`. Call inside a window update on the main
    /// thread. The web view is never focused here: wry would activate the app.
    pub fn create(
        spec: Spec,
        inbox: Inbox,
        window: &mut Window,
        cx: &mut App,
    ) -> anyhow::Result<Self> {
        let start = spec.start.clone();
        let drops = spec.drops.clone();
        let (files, rule) = (spec.clone(), spec);
        let (nav, popups, messages) = (inbox.clone(), inbox.clone(), inbox);
        // The page's start is watched (`StartWatch`): its first request, and its process.
        let watch = Arc::new(Mutex::new(StartWatch::default()));
        let (asked, ended) = (watch.clone(), watch.clone());
        let view: Rc<OnceCell<Weak<WebView>>> = Rc::default();
        let (ended_view, ended_start) = (view.clone(), start.clone());
        let committed = Rc::new(Cell::new(false));
        let seen = committed.clone();
        let mut builder = WebViewBuilder::new()
            .with_focused(false)
            .with_visible(true)
            .with_incognito(true)
            .with_devtools(false)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                locked(&asked).asked();
                respond(&files, &request.uri().to_string())
            })
            .with_on_web_content_process_terminate_handler(move || {
                let again = locked(&ended).ended();
                let n = locked(&ended).restarts();
                if again && let Some(webview) = ended_view.get().and_then(Weak::upgrade) {
                    errln!("fa-island-host: the web content process ended; loading again ({n})");
                    let _ = webview.load_url(&ended_start);
                }
            })
            .with_navigation_handler(move |url| navigation(&rule, &nav, url))
            .with_new_window_req_handler(move |url, _| {
                new_window(&popups, url);
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            // Told before wry runs the scripts it kept, on the main thread as a post is.
            .with_on_page_load_handler(move |event, _| {
                if matches!(event, PageLoadEvent::Started) {
                    seen.set(true);
                }
            })
            .with_ipc_handler(move |request| {
                let from = request.uri().to_string();
                message(&messages, from, request.into_body());
            });
        // (TEST ONLY: an island may be made without its start page.)
        #[cfg(feature = "test-hooks")]
        let never = NEVER.with(|n| n.replace(false));
        #[cfg(not(feature = "test-hooks"))]
        let never = false;
        if !never {
            builder = builder.with_url(start);
        }
        #[cfg(feature = "test-hooks")]
        let wait = if never { NEVER_WAIT } else { StartWatch::WAIT };
        #[cfg(not(feature = "test-hooks"))]
        let wait = StartWatch::WAIT;
        // Only an island that asked for file drops gets wry's drag handler: without one a
        // drag is WebKit's alone, as before.
        if let Some(drops) = drops.clone() {
            builder = builder.with_drag_drop_handler(move |event| dragged(&drops, event));
        }
        let webview = Rc::new(builder.build_as_child(&*window)?);
        let _ = view.set(Rc::downgrade(&webview));
        // A page that has not asked for its first file after a while is given up: the window
        // makes the island anew (loading the page again never brought such a web view back).
        // The island going away ends the watch.
        let (waiting, held) = (watch.clone(), Rc::downgrade(&webview));
        cx.spawn(async move |cx| {
            cx.background_executor().timer(wait).await;
            if held.upgrade().is_some() && locked(&waiting).waited() {
                errln!("fa-island-host: the page did not start; it is given up");
            }
        })
        .detach();
        let wk = webview.webview();
        // wry put the view inside GPUI's NSView; NativeView wants it outside any hierarchy.
        wk.removeFromSuperview();
        let ptr = NonNull::new(Retained::as_ptr(&wk).cast_mut().cast())
            .ok_or_else(|| anyhow::anyhow!("null WKWebView"))?;
        // SAFETY: `ptr` is a live NSView (held by `wk`), just removed from its superview; this
        // runs on the main thread inside a window update.
        let view = unsafe { NativeView::new(ptr, window, cx)? };
        Ok(Self {
            webview,
            watch,
            _wk: wk,
            committed,
            view,
            drops,
        })
    }

    /// How often the host loaded the page again because its web content process had ended.
    /// Each time is also said on stderr.
    pub fn restarts(&self) -> u32 {
        locked(&self.watch).restarts()
    }

    /// The page did not ask for its first file in [`StartWatch::WAIT`]: its pane stays
    /// empty. Loading it again never brought such a web view back and a new one did, so the
    /// window should make the island anew, and tell its user when that one is given up too
    /// ([`StartWatch::gave_up`]).
    pub fn gave_up(&self) -> bool {
        locked(&self.watch).gave_up()
    }

    /// Whether a page was given up only because its island thread was left (Windows): never
    /// on macOS, where only a page that did not start is.
    pub fn left_behind(&self) -> bool {
        false
    }

    /// TEST ONLY: what the engine's drag handler does when `paths` are dropped at `x`, `y`
    /// of the page, without a mouse. True when the island took the drop (it takes file drops
    /// and `paths` is not empty); the engine's own delivery of a real drag is not part of it.
    #[cfg(feature = "test-hooks")]
    pub fn drop_for_test(&self, paths: Vec<std::path::PathBuf>, x: i32, y: i32) -> bool {
        let drop = wry::DragDropEvent::Drop {
            paths,
            position: (x, y),
        };
        self.drops.as_ref().is_some_and(|d| dragged(d, drop))
    }

    /// Draws the page at `zoom` times its CSS size (WKWebView's pageZoom): the page lays
    /// out in a viewport that much smaller, so its vh and vw follow.
    pub fn set_zoom(&self, zoom: f64) {
        if self.webview.zoom(zoom).is_err() {
            errln!("fa-island-host: the zoom was refused");
        }
    }

    /// Hands the page one script (a bridge envelope's `to_page_script`). False when the
    /// engine refused the call.
    ///
    /// An envelope goes as the argument of a script that is always the same
    /// ([`s1_bridge::envelope::page_json`]): WebKit keeps each script it ran by its text, and a
    /// script per envelope kept one more each time (a turn's updates, a few MB a turn). Before
    /// wry's first navigation is committed, and for any other script, it goes to wry as ever:
    /// wry keeps those until then and runs them first, so the page gets them in their order.
    pub fn try_post(&self, script: &str) -> bool {
        if self.committed.get()
            && let Some(json) = s1_bridge::envelope::page_json(script)
            && self.receive(json)
        {
            return true;
        }
        self.webview.evaluate_script(script).is_ok()
    }

    /// `json` handed to the page's `window.__faustian.receive` by WKWebView's
    /// `callAsyncJavaScript` (macOS 11), as the argument `s` of a body that never changes. It
    /// runs in the page's own world and main frame, as `evaluateJavaScript` does, and the two
    /// go to the page in the order they were called. False when the text cannot be made an
    /// NSString (it never holds a NUL: JSON escapes it).
    fn receive(&self, json: &str) -> bool {
        use objc2::class;
        const BODY: &std::ffi::CStr =
            c"window.__faustian&&window.__faustian.receive(JSON.parse(s));";
        let Ok(json) = std::ffi::CString::new(json) else {
            return false;
        };
        objc2::rc::autoreleasepool(|_| {
            // SAFETY: main thread, on the live web view; every object is a plain Foundation or
            // WebKit one, nil-checked before it is used. No completion block, as wry's own
            // `evaluate_script` gives none.
            unsafe {
                let text = |c: &std::ffi::CStr| -> *mut AnyObject {
                    msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()]
                };
                let (body, arg, key) = (text(BODY), text(&json), text(c"s"));
                if body.is_null() || arg.is_null() || key.is_null() {
                    return false;
                }
                let args: *mut AnyObject =
                    msg_send![class!(NSDictionary), dictionaryWithObject: arg, forKey: key];
                let world: *mut AnyObject = msg_send![class!(WKContentWorld), pageWorld];
                if args.is_null() || world.is_null() {
                    return false;
                }
                let done: Option<&block2::Block<dyn Fn(*mut AnyObject, *mut AnyObject)>> = None;
                let _: () = msg_send![
                    &*self._wk,
                    callAsyncJavaScript: body,
                    arguments: args,
                    inFrame: std::ptr::null_mut::<AnyObject>(),
                    inContentWorld: world,
                    completionHandler: done
                ];
                true
            }
        })
    }

    /// [`Island::try_post`], with a refusal written to stderr.
    pub fn post(&self, script: &str) {
        if !self.try_post(script) {
            errln!("fa-island-host: island call failed");
        }
    }

    /// Runs `js` in the page and hands its result, as JSON, to `done`.
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        if self
            .webview
            .evaluate_script_with_callback(js, done)
            .is_err()
        {
            errln!("fa-island-host: island read failed");
        }
    }

    /// Loads another URL of the island's origin (the navigation rule still applies).
    pub fn load(&self, url: &str) -> bool {
        self.webview.load_url(url).is_ok()
    }

    /// The page's `clip.readFiles` refused at once ([`crate::no_clipboard_read`]): WKWebView
    /// gives the page the pasted picture itself, so the host reads no clipboard for it.
    pub fn pasted_image(
        &self,
        done: impl FnOnce(Result<Option<Vec<u8>>, &'static str>) + Send + 'static,
    ) {
        crate::no_clipboard_read(done);
    }

    /// WKWebView's picture of the page as it is drawn now, as PNG bytes, handed to `done` on
    /// the main thread. It works in a window that is never shown (the test driver's
    /// `island.snapshot` in faustian-app).
    pub fn snapshot(&self, done: impl FnOnce(Result<Vec<u8>, String>) + 'static) {
        use objc2::class;
        let done = std::cell::Cell::new(Some(done));
        let block = block2::RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
            let Some(done) = done.take() else {
                return;
            };
            if image.is_null() {
                done(Err("the web view gave no picture".into()));
                return;
            }
            // SAFETY: `image` is the NSImage WebKit hands the block; every object made from
            // it is nil-checked before it is used, and the bytes are copied out at once.
            let png = unsafe {
                let tiff: *mut AnyObject = msg_send![image, TIFFRepresentation];
                let rep: *mut AnyObject = if tiff.is_null() {
                    std::ptr::null_mut()
                } else {
                    msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff]
                };
                let props: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
                // NSBitmapImageFileTypePNG
                let data: *mut AnyObject = if rep.is_null() {
                    std::ptr::null_mut()
                } else {
                    msg_send![rep, representationUsingType: 4usize, properties: props]
                };
                if data.is_null() {
                    None
                } else {
                    let len: usize = msg_send![data, length];
                    let bytes: *const u8 = msg_send![data, bytes];
                    copied(bytes, len)
                }
            };
            done(png.ok_or_else(|| "the picture could not be made a PNG".into()));
        });
        // SAFETY: main thread; a nil configuration means the whole visible page.
        unsafe {
            let _: () = msg_send![
                &*self._wk,
                takeSnapshotWithConfiguration: std::ptr::null_mut::<AnyObject>(),
                completionHandler: &*block
            ];
        }
    }
}

/// AppKit's `NSRect` (`CGRect`), as `frame` gives it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    origin: Pair,
    size: Extent,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Pair {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Extent {
    width: f64,
    height: f64,
}

// SAFETY: the layouts are CoreGraphics' (two f64 each, then two of those), as named.
unsafe impl objc2::Encode for Pair {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: as above.
unsafe impl objc2::Encode for Extent {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
// SAFETY: as above.
unsafe impl objc2::Encode for Rect {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("CGRect", &[Pair::ENCODING, Extent::ENCODING]);
}

/// Draws a hidden window by hand. A window that is never shown (`show: false`, as tests and
/// hidden tries open it) gets no display-link frames, so GPUI neither paints nor places its
/// native views; call [`Pump::draw`] from a timer, outside any GPUI update.
pub struct Pump(Retained<AnyObject>);

impl Pump {
    /// `None` when the window has no AppKit view.
    pub fn new(window: &Window) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        // SAFETY: the handle's view is GPUI's live NSView; retaining it keeps it alive.
        unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }.map(Self)
    }

    /// One frame now, native view placement included (what AppKit's display link does for a
    /// shown window). Main thread, outside any GPUI update.
    pub fn draw(&self) {
        // SAFETY: main thread; the view is GPUI's live NSView (retained); the layer is
        // nil-checked.
        unsafe {
            let layer: *mut AnyObject = msg_send![&*self.0, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setNeedsDisplay];
                let _: () = msg_send![layer, displayIfNeeded];
            }
        }
    }
}

/// A window's responder chain, for an edit action sent as the menu bar sends it (orm6oj): Düzen's
/// items are AppKit's `cut:`, `copy:`, `paste:` and `selectAll:` to the first responder, which
/// is the web view of the page being typed in (GPUI ties first responder to its focus). A
/// hidden window is never the key window, so AppKit's own `sendAction:to:nil` would not reach
/// it; [`Responders::perform`] starts at this window's first responder and walks its chain as
/// that does. No key or mouse event is made.
pub struct Responders(Retained<AnyObject>);

impl Responders {
    /// `None` when the window has no AppKit view.
    pub fn new(window: &Window) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        // SAFETY: the handle's view is GPUI's live NSView; retaining it keeps it alive.
        unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }.map(Self)
    }

    /// Sends `action` (`cut`, `copy`, `paste` or `selectAll`) down the window's responder
    /// chain from its first responder: whether a responder took it, and the first responder's
    /// class (`WKWebView` when a page has the keyboard). Main thread, outside any GPUI update.
    pub fn perform(&self, action: &str) -> Result<(bool, String), String> {
        let sel = edit_selector(action).ok_or(format!("no edit action {action:?}"))?;
        // SAFETY: main thread; the view is GPUI's live NSView (retained); the window and its
        // first responder are nil-checked, and `tryToPerform:with:` is NSResponder's.
        unsafe {
            let window: *mut AnyObject = msg_send![&*self.0, window];
            if window.is_null() {
                return Err("the view has no window".into());
            }
            let first: *mut AnyObject = msg_send![window, firstResponder];
            if first.is_null() {
                return Ok((false, "none".into()));
            }
            let class = (*first).class().name().to_string_lossy().into_owned();
            let taken: bool =
                msg_send![first, tryToPerform: sel, with: std::ptr::null::<AnyObject>()];
            Ok((taken, class))
        }
    }
}

/// The AppKit action of an edit item's name ([`Responders::perform`]): `cut:`, `copy:`,
/// `paste:`, `selectAll:`; none for another name.
fn edit_selector(action: &str) -> Option<objc2::runtime::Sel> {
    Some(match action {
        "cut" => objc2::sel!(cut:),
        "copy" => objc2::sel!(copy:),
        "paste" => objc2::sel!(paste:),
        "selectAll" => objc2::sel!(selectAll:),
        _ => return None,
    })
}

/// `len` bytes at `bytes` (an NSData's), copied out; none for an empty or nil buffer (an empty
/// NSData may give a nil `bytes`, which `slice::from_raw_parts` must not get).
///
/// # Safety
/// A non-nil `bytes` must point at `len` readable bytes.
unsafe fn copied(bytes: *const u8, len: usize) -> Option<Vec<u8>> {
    if bytes.is_null() || len == 0 {
        return None;
    }
    // SAFETY: non-nil, and the caller's `len` bytes are readable.
    Some(unsafe { std::slice::from_raw_parts(bytes, len) }.to_vec())
}

#[cfg(test)]
mod tests {
    use super::{Rect, copied, edit_selector};

    /// Düzen's four items are AppKit's own actions, the ones a text view and WKWebView answer;
    /// nothing else is sent down the responder chain.
    #[test]
    fn the_edit_items_are_appkits_cut_copy_paste_and_select_all() {
        let name = |a: &str| edit_selector(a).map(|s| s.name().to_string_lossy().into_owned());
        assert_eq!(name("cut").as_deref(), Some("cut:"));
        assert_eq!(name("copy").as_deref(), Some("copy:"));
        assert_eq!(name("paste").as_deref(), Some("paste:"));
        assert_eq!(name("selectAll").as_deref(), Some("selectAll:"));
        for other in ["undo", "delete", "select_all", ""] {
            assert!(edit_selector(other).is_none(), "{other:?}");
        }
    }

    /// The rect [`Island::size`](super::Island::size) reads `frame` into is the type the
    /// runtime says `-[NSView frame]` gives (a wrong one would read garbage or be refused).
    #[test]
    fn a_web_views_size_is_read_as_its_frames_own_type() {
        use objc2::Encode;
        use objc2::runtime::AnyClass;
        let view = AnyClass::get(c"NSView").expect("AppKit's NSView");
        let frame = view
            .instance_method(objc2::sel!(frame))
            .expect("-[NSView frame]");
        let given = frame.return_type();
        let given = given.to_str().unwrap();
        assert!(
            Rect::ENCODING.equivalent_to_str(given),
            "{given} is not {}",
            Rect::ENCODING
        );
    }

    #[test]
    fn a_snapshots_bytes_are_copied_and_an_empty_or_nil_buffer_is_no_picture() {
        let png = [0x89u8, b'P', b'N', b'G'];
        // SAFETY: `png` has 4 readable bytes; the others are nil or empty.
        unsafe {
            assert_eq!(copied(png.as_ptr(), png.len()), Some(png.to_vec()));
            assert_eq!(copied(std::ptr::null(), 0), None);
            assert_eq!(copied(std::ptr::null(), 4), None);
            assert_eq!(copied(png.as_ptr(), 0), None);
        }
    }
}
