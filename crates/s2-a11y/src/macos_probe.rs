//! macOS self-probe: read the window's accessibility tree back through NSAccessibility, from
//! inside the process.
//!
//! VoiceOver and every other AX client end up calling these same NSAccessibility methods on
//! the objects `accesskit_macos` hangs under GPUI's content view. A cross-process AX client
//! (what VoiceOver is) needs the Accessibility permission, which this machine's tools do not
//! have and which we must not grant; GitHub's macOS runners are not available to this project.
//! So this is the strongest automatic macOS check we can make: the adapter's real objects,
//! the real activation path, the real actions — but not the AX IPC hop and not VoiceOver.

use std::{ffi::CStr, time::Duration};

use gpui::{AnyWindowHandle, App, AsyncApp};
use objc2::{
    class,
    encode::{Encode, Encoding},
    msg_send,
    rc::autoreleasepool,
    runtime::{AnyObject, Bool},
    sel,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{js, report, view::ids};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct NSRange {
    location: usize,
    length: usize,
}

unsafe impl Encode for NSRange {
    const ENCODING: Encoding = Encoding::Struct("_NSRange", &[usize::ENCODING, usize::ENCODING]);
}

type Obj = *mut AnyObject;

unsafe fn nsstring_to_string(s: Obj) -> Option<String> {
    if s.is_null() {
        return None;
    }
    let p: *const std::ffi::c_char = unsafe { msg_send![s, UTF8String] };
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

unsafe fn responds(o: Obj, s: objc2::runtime::Sel) -> bool {
    let r: Bool = unsafe { msg_send![o, respondsToSelector: s] };
    r.as_bool()
}

macro_rules! ax_string {
    ($o:expr, $sel:ident) => {{
        let o: Obj = $o;
        if unsafe { responds(o, sel!($sel)) } {
            let v: Obj = unsafe { msg_send![o, $sel] };
            if v.is_null() {
                None
            } else {
                // NSString, NSNumber, NSAttributedString: `description` is a string for all.
                let d: Obj = unsafe { msg_send![v, description] };
                unsafe { nsstring_to_string(d) }
            }
        } else {
            None
        }
    }};
}

unsafe fn children(o: Obj) -> Vec<Obj> {
    if !unsafe { responds(o, sel!(accessibilityChildren)) } {
        return Vec::new();
    }
    let arr: Obj = unsafe { msg_send![o, accessibilityChildren] };
    if arr.is_null() {
        return Vec::new();
    }
    let n: usize = unsafe { msg_send![arr, count] };
    (0..n)
        .map(|i| unsafe { msg_send![arr, objectAtIndex: i] })
        .collect()
}

#[derive(Debug, Default, Clone)]
pub struct AxNode {
    pub depth: usize,
    pub role: Option<String>,
    pub title: Option<String>,
    pub label: Option<String>,
    pub id: Option<String>,
    pub value: Option<String>,
}

unsafe fn describe(o: Obj, depth: usize) -> AxNode {
    AxNode {
        depth,
        role: ax_string!(o, accessibilityRole),
        title: ax_string!(o, accessibilityTitle),
        label: ax_string!(o, accessibilityLabel),
        id: ax_string!(o, accessibilityIdentifier),
        value: ax_string!(o, accessibilityValue),
    }
}

unsafe fn walk(o: Obj, depth: usize, out: &mut Vec<(Obj, AxNode)>) {
    if depth > 12 {
        return;
    }
    for c in unsafe { children(o) } {
        out.push((c, unsafe { describe(c, depth) }));
        unsafe { walk(c, depth + 1, out) };
    }
}

/// The NSWindow's content view: the view `accesskit_macos` subclasses. GPUI's own drawing view
/// (the raw window handle) is a subview of it.
fn content_view(window: &gpui::Window) -> Option<Obj> {
    let gpui_view: Obj = match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::AppKit(h) => h.ns_view.as_ptr().cast(),
        _ => return None,
    };
    let ns_window: Obj = unsafe { msg_send![gpui_view, window] };
    if ns_window.is_null() {
        return None;
    }
    let content: Obj = unsafe { msg_send![ns_window, contentView] };
    (!content.is_null()).then_some(content)
}

/// Runs `f` with the window's content view and the current AX tree under it.
fn with_tree<R>(
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
    f: impl FnOnce(Obj, &[(Obj, AxNode)]) -> R,
) -> Option<R> {
    window
        .update(cx, |_, w, _| {
            let view = content_view(w)?;
            Some(autoreleasepool(|_| {
                let mut nodes = Vec::new();
                unsafe { walk(view, 0, &mut nodes) };
                f(view, &nodes)
            }))
        })
        .ok()
        .flatten()
}

fn find(nodes: &[(Obj, AxNode)], id: &str) -> Option<Obj> {
    nodes
        .iter()
        .find(|(_, n)| n.id.as_deref() == Some(id))
        .map(|(o, _)| *o)
}

/// What VoiceOver speaks as the element's text: AXTitle, AXLabel, or (static text) AXValue.
fn name_of(n: &AxNode) -> Option<&str> {
    n.title
        .as_deref()
        .or(n.label.as_deref())
        .or(n.value.as_deref())
        .filter(|s| !s.is_empty())
}

fn check(name: &str, ok: bool, detail: &str) {
    report(
        "check",
        &format!(
            ",\"name\":{},\"ok\":{ok},\"detail\":{}",
            js(name),
            js(detail)
        ),
    );
}

async fn wait(cx: &mut AsyncApp, ms: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(ms))
        .await;
}

pub fn spawn(window: AnyWindowHandle, cx: &mut App) {
    cx.spawn(async move |cx| {
        wait(cx, 400).await;
        // 1. First AX request on the view: this is what activates AccessKit (lazy activation).
        let before = with_tree(window, cx, |_, nodes| nodes.len()).unwrap_or(0);
        report("ax_touch", &format!(",\"nodes_before_activation\":{before}"));
        wait(cx, 800).await;

        // 2. The full tree, as an AX client sees it.
        let dumped = with_tree(window, cx, |_, nodes| {
            for (_, n) in nodes {
                report(
                    "ax_node",
                    &format!(
                        ",\"depth\":{},\"role\":{},\"title\":{},\"label\":{},\"id\":{},\"value\":{}",
                        n.depth,
                        js(n.role.as_deref().unwrap_or("")),
                        js(n.title.as_deref().unwrap_or("")),
                        js(n.label.as_deref().unwrap_or("")),
                        js(n.id.as_deref().unwrap_or("")),
                        js(n.value.as_deref().unwrap_or("")),
                    ),
                );
            }
            let by_id = |id: &str| nodes.iter().find(|(_, n)| n.id.as_deref() == Some(id));
            for (id, want_role) in [
                (ids::LIST, "AXList"),
                (ids::SEND, "AXButton"),
                (ids::FIELD, "AXTextField"),
                (ids::EDITOR, "AXTextArea"),
            ] {
                let got = by_id(id).map(|(_, n)| n.clone());
                let ok = got.as_ref().is_some_and(|n| {
                    n.role.as_deref() == Some(want_role) && name_of(n).is_some_and(|s| !s.is_empty())
                });
                check(
                    &format!("role_and_name:{id}"),
                    ok,
                    &format!("{got:?}"),
                );
            }
            let items = nodes
                .iter()
                .filter(|(_, n)| {
                    n.id
                        .as_deref()
                        .is_some_and(|i| i.starts_with(ids::ITEM_PREFIX) && i != ids::LIST)
                })
                .count();
            check("list_items", items == 3, &format!("{items} items"));
            nodes.len()
        });
        report("ax_tree", &format!(",\"nodes\":{}", dumped.unwrap_or(0)));

        // 3. Type into the field the way an AT does it (AXValue), then read it back.
        with_tree(window, cx, |_, nodes| {
            if let Some(f) = find(nodes, ids::FIELD) {
                let s: Obj = unsafe {
                    msg_send![class!(NSString), stringWithUTF8String: c"merhaba ğüş".as_ptr()]
                };
                let _: () = unsafe { msg_send![f, setAccessibilityValue: s] };
            }
        });
        wait(cx, 400).await;
        with_tree(window, cx, |_, nodes| {
            let v = nodes
                .iter()
                .find(|(_, n)| n.id.as_deref() == Some(ids::FIELD))
                .and_then(|(_, n)| n.value.clone());
            check("field_echo", v.as_deref() == Some("merhaba ğüş"), &format!("{v:?}"));
            if let Some(b) = find(nodes, ids::SEND) {
                let r: Bool = unsafe { msg_send![b, accessibilityPerformPress] };
                report("ax_press", &format!(",\"returned\":{}", r.as_bool()));
            }
        });
        wait(cx, 400).await;
        with_tree(window, cx, |_, nodes| {
            let status = nodes
                .iter()
                .find(|(_, n)| n.id.as_deref() == Some(ids::STATUS))
                .map(|(_, n)| n.clone());
            let text = status.as_ref().and_then(|n| name_of(n).map(str::to_string));
            check(
                "button_press",
                text.as_deref() == Some("Gönderildi: merhaba ğüş"),
                &format!("{status:?}"),
            );
        });

        // 4. Editor: where is the caret line, move it as an AT would, read the line back.
        with_tree(window, cx, |_, nodes| {
            if let Some(e) = find(nodes, ids::EDITOR) {
                let line: isize = unsafe { msg_send![e, accessibilityInsertionPointLineNumber] };
                report("ax_caret", &format!(",\"line\":{line}"));
                // Start of line 3 (index 2) is UTF-16 offset 37; put the caret 4 further in.
                let r = NSRange { location: 41, length: 0 };
                let _: () = unsafe { msg_send![e, setAccessibilitySelectedTextRange: r] };
            }
        });
        wait(cx, 400).await;
        with_tree(window, cx, |_, nodes| {
            let Some(e) = find(nodes, ids::EDITOR) else {
                check("editor_line", false, "no editor node");
                return;
            };
            let line: isize = unsafe { msg_send![e, accessibilityInsertionPointLineNumber] };
            let range: NSRange = unsafe { msg_send![e, accessibilityRangeForLine: line] };
            let text: Obj = unsafe { msg_send![e, accessibilityStringForRange: range] };
            let text = unsafe { nsstring_to_string(text) };
            let caret = nodes
                .iter()
                .find(|(_, n)| n.id.as_deref() == Some(ids::CARET))
                .and_then(|(_, n)| name_of(n).map(str::to_string));
            check(
                "editor_line",
                line == 2 && text.as_deref().is_some_and(|t| t.contains("println!")),
                &format!("line={line} range={range:?} text={text:?} caret_label={caret:?}"),
            );
        });
        report("self_probe_done", "");
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// Activation only, for the draw-cost measurement (see `Args::measure`).
pub fn spawn_measure(window: AnyWindowHandle, cx: &mut App) {
    cx.spawn(async move |cx| {
        wait(cx, 4000).await;
        let n = with_tree(window, cx, |_, nodes| nodes.len()).unwrap_or(0);
        report("ax_touch", &format!(",\"nodes_before_activation\":{n}"));
        wait(cx, 4000).await;
        report("measure_done", "");
        cx.update(|cx| cx.quit());
    })
    .detach();
}
