//! macOS self-probe: read the window's accessibility tree back through NSAccessibility, from
//! inside the process.
//!
//! VoiceOver and every other AX client end up calling these same NSAccessibility methods on
//! the objects `accesskit_macos` hangs under GPUI's content view. A cross-process AX client
//! (what VoiceOver is) needs the Accessibility permission, which this machine's tools do not
//! have and which we must not grant. `ci/probe-macos.swift` makes that cross-process read in
//! CI when the runner happens to be trusted. This self-probe works everywhere: the adapter's
//! real objects, the real activation path, the real actions — but not the AX IPC hop and not
//! VoiceOver.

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
    pub subrole: Option<String>,
    pub title: Option<String>,
    pub label: Option<String>,
    pub id: Option<String>,
    pub value: Option<String>,
}

unsafe fn describe(o: Obj, depth: usize) -> AxNode {
    AxNode {
        depth,
        role: ax_string!(o, accessibilityRole),
        subrole: ax_string!(o, accessibilitySubrole),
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

/// The ten elements under the window, as an AX client must see them: id, AX role, where the
/// spoken text is (AXTitle, or AXValue for static text) and the exact text. `as_intended` is
/// false where AccessKit's macOS mapping is not what the app asked for (still checked exactly).
struct Expected {
    id: &'static str,
    role: &'static str,
    /// Checked when set: a list item and a plain group are both AXGroup on macOS and differ
    /// only here (Group has AXApplicationGroup, ListItem none).
    subrole: Option<&'static str>,
    from_value: bool,
    name: &'static str,
    as_intended: bool,
}

const EXPECTED: [Expected; 10] = [
    Expected {
        id: ids::HEADING,
        role: "Heading",
        subrole: None,
        from_value: false,
        name: "Ekran okuyucu denemesi",
        as_intended: false,
    },
    Expected {
        id: ids::LIST,
        role: "AXList",
        subrole: None,
        from_value: false,
        name: "Ajanlar",
        as_intended: true,
    },
    Expected {
        id: "agent-0",
        role: "AXGroup",
        subrole: Some("AXUnknown"),
        from_value: false,
        name: "Test onarımı",
        as_intended: false,
    },
    Expected {
        id: "agent-1",
        role: "AXGroup",
        subrole: Some("AXUnknown"),
        from_value: false,
        name: "Belge yazımı",
        as_intended: false,
    },
    Expected {
        id: "agent-2",
        role: "AXGroup",
        subrole: Some("AXUnknown"),
        from_value: false,
        name: "Kod incelemesi",
        as_intended: false,
    },
    Expected {
        id: ids::FIELD,
        role: "AXTextField",
        subrole: None,
        from_value: false,
        name: "Mesaj",
        as_intended: true,
    },
    Expected {
        id: ids::SEND,
        role: "AXButton",
        subrole: None,
        from_value: false,
        name: "Gönder",
        as_intended: true,
    },
    Expected {
        id: ids::STATUS,
        role: "AXStaticText",
        subrole: None,
        from_value: true,
        name: "Durum: hazır",
        as_intended: true,
    },
    Expected {
        id: ids::EDITOR,
        role: "AXTextArea",
        subrole: None,
        from_value: false,
        name: "Editör: main.rs",
        as_intended: true,
    },
    Expected {
        id: ids::CARET,
        role: "AXStaticText",
        subrole: None,
        from_value: true,
        name: "Satır 1, sütun 1: fn main() {",
        as_intended: true,
    },
];

/// Number of `check` lines a complete self-probe writes (10 elements + 3 interactions).
pub const CHECKS: usize = 13;

fn element_check(id: &str, ok: bool, as_intended: bool, detail: &str) {
    report(
        "check",
        &format!(
            ",\"name\":{},\"ok\":{ok},\"element\":true,\"as_intended\":{as_intended},\"detail\":{}",
            js(&format!("element:{id}")),
            js(detail)
        ),
    );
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
            for e in EXPECTED {
                let got = nodes
                    .iter()
                    .find(|(_, n)| n.id.as_deref() == Some(e.id))
                    .map(|(_, n)| n.clone());
                let name = got.as_ref().and_then(|n| match e.from_value {
                    true => n.value.clone(),
                    false => n.title.clone(),
                });
                let ok = got
                    .as_ref()
                    .is_some_and(|n| {
                        n.role.as_deref() == Some(e.role)
                            && e.subrole.is_none_or(|sr| n.subrole.as_deref() == Some(sr))
                    })
                    && name.as_deref() == Some(e.name);
                element_check(e.id, ok, e.as_intended, &format!("{got:?}"));
            }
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
            let text = status.as_ref().and_then(|n| n.value.clone());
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
                .and_then(|(_, n)| n.value.clone());
            check(
                "editor_line",
                line == 2
                    && text.as_deref().is_some_and(|t| t.contains("println!"))
                    && caret
                        .as_deref()
                        .is_some_and(|c| c.starts_with("Satır 3, sütun 5")),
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

#[cfg(test)]
mod tests {
    #[test]
    fn check_count_matches_the_script() {
        // ci/self-probe-macos.sh hard-codes this number.
        assert_eq!(super::CHECKS, super::EXPECTED.len() + 3);
        assert_eq!(super::CHECKS, 13);
    }
}
