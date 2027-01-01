//! UI-1.28 (vzc23z): a window with the app's GPUI skeleton ([`faustian_app::skeleton`]) in one
//! view, for `ci/a11y/` to read through the system's own accessibility API: AT-SPI on Linux,
//! UI Automation on Windows, NSAccessibility inside the process on macOS (`--self-probe`).
//!
//! The view is a chat's top bar (project, branch, status, gear) with the hub failure band
//! under it: a toolbar, a button, a polite line and an assertive one on every system. Every
//! [`CHANGE_AFTER`] the band's line and the status change (back and forth), so a reader that
//! follows live regions is told of both (AT-SPI's announcement event).
//!
//! `--break live` draws the band with no live region, `--break band` without the band: each
//! probe must fail on it (the `a11y` job of `.github/workflows/faustian-app.yml`).
//!
//! On Windows, `--uia-live HWND` draws nothing: it reads another window's nodes with the COM
//! UI Automation client, as NVDA does, and prints each one's AutomationId and LiveSetting
//! (.NET's managed client, which the PowerShell probe reads the rest with, has no LiveSetting).
//!
//! usage: skeleton_probe [--exit-after-ms N] [--hidden] [--self-probe] [--dump-tree FILE]
//!                       [--break live|band]
//!        skeleton_probe --uia-live HWND   (Windows)

use std::rc::Rc;
use std::time::Duration;

use faustian_app::skeleton::{self, Band, BandKind, Hooks, Skeleton};
use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, IntoElement, ParentElement, Render, Styled,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, size,
};

/// The window's title, as the probes find it.
const TITLE: &str = "Faustian a11y skeleton probe";
/// When the lines change.
const CHANGE_AFTER: Duration = Duration::from_secs(4);
/// The band's line before and after.
pub const LINE: [&str; 2] = ["Hub'a ulaşılamadı.", "Hub'a yine ulaşılamadı."];
/// The status before and after.
pub const STATUS: [&str; 2] = ["Bağlanıyor", "Bağlı değil"];

struct Probe {
    title: FocusHandle,
    gear: FocusHandle,
    /// How many times the lines changed.
    changed: usize,
    brk: Option<Break>,
}

/// A defect the probes must find.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Break {
    Live,
    Band,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let n = self.changed % 2;
        let s = Skeleton {
            project: Some("Ödeme".into()),
            branch: Some("main".into()),
            status: STATUS[n].into(),
            keyed: false,
            bands: (self.brk != Some(Break::Band))
                .then(|| Band {
                    kind: BandKind::HubFailure,
                    line: LINE[n].into(),
                    more: None,
                    buttons: vec![],
                    told: self.brk == Some(Break::Live)
                        || skeleton::told(BandKind::HubFailure, false),
                })
                .into_iter()
                .collect(),
            turkish: true,
        };
        let hooks = Hooks {
            title: self.title.clone(),
            gear: self.gear.clone(),
            press: Rc::new(|p, _, _| println!("{{\"event\":\"press\",\"what\":\"{p:?}\"}}")),
            key: Rc::new(|_, _, _, _| {}),
            tag: skeleton::untagged,
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(skeleton::island_bg())
            .children(skeleton::top(&s, &hooks))
    }
}

struct Args {
    exit_after: Duration,
    hidden: bool,
    self_probe: bool,
    dump: Option<std::path::PathBuf>,
    brk: Option<Break>,
}

fn args() -> Args {
    let mut a = Args {
        exit_after: Duration::from_secs(60),
        hidden: false,
        self_probe: false,
        dump: None,
        brk: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--exit-after-ms" => {
                let ms = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .expect("--exit-after-ms N");
                a.exit_after = Duration::from_millis(ms);
            }
            "--hidden" => a.hidden = true,
            "--self-probe" => a.self_probe = true,
            "--dump-tree" => a.dump = Some(it.next().expect("--dump-tree FILE").into()),
            "--break" => {
                a.brk = Some(match it.next().as_deref() {
                    Some("live") => Break::Live,
                    Some("band") => Break::Band,
                    _ => {
                        eprintln!("skeleton_probe: --break live|band");
                        std::process::exit(2);
                    }
                })
            }
            other => {
                eprintln!("skeleton_probe: unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    a
}

fn main() {
    #[cfg(windows)]
    if let Some(hwnd) = std::env::args().skip_while(|a| a != "--uia-live").nth(1) {
        let hwnd = hwnd.parse().expect("--uia-live HWND");
        if let Err(e) = uia::live(hwnd) {
            eprintln!("skeleton_probe: UI Automation: {e}");
            std::process::exit(1);
        }
        return;
    }
    let a = args();
    let app = gpui_platform::application();
    #[cfg(target_os = "macos")]
    let app = if a.hidden {
        app.with_windowing(gpui::WindowingRequest::Headless)
    } else {
        app
    };
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(720.), px(240.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(TITLE.into()),
                ..Default::default()
            }),
            show: !a.hidden,
            focus: !a.hidden,
            ..Default::default()
        };
        let brk = a.brk;
        let window = cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| Probe {
                title: cx.focus_handle(),
                gear: cx.focus_handle(),
                changed: 0,
                brk,
            });
            let title = view.read(cx).title.clone();
            window.focus(&title, cx);
            view
        });
        println!("{{\"event\":\"open\",\"pid\":{}}}", std::process::id());
        let (hidden, self_probe, dump, exit_after) = (a.hidden, a.self_probe, a.dump, a.exit_after);
        cx.spawn(async move |cx| {
            let Ok(window) = window.await else {
                eprintln!("skeleton_probe: no window");
                cx.update(|cx| cx.quit());
                return;
            };
            let started = std::time::Instant::now();
            let mut last = String::new();
            let mut changes = 0u32;
            let mut probed = false;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let elapsed = started.elapsed();
                if elapsed >= CHANGE_AFTER * (changes + 1) {
                    changes += 1;
                    let _ = window.update(cx, |view, _, cx| {
                        view.changed += 1;
                        println!("{{\"event\":\"changed\",\"n\":{}}}", view.changed);
                        cx.notify();
                    });
                }
                let any: gpui::AnyWindowHandle = window.into();
                let Ok(json) = any.update(cx, |_, window, cx| {
                    if hidden {
                        // A window never shown gets no frames: draw it here.
                        window.draw(cx).clear(cx);
                    }
                    #[cfg(target_os = "macos")]
                    if self_probe {
                        // The first request activates the tree; read it once it is built.
                        let nodes = mac::read(window);
                        if !probed && window.is_a11y_active() && nodes.len() > 1 {
                            probed = true;
                            for n in &nodes {
                                println!("{n}");
                            }
                            println!("{{\"event\":\"self_probe_done\"}}");
                        }
                    }
                    #[cfg(not(target_os = "macos"))]
                    let _ = (self_probe, &mut probed);
                    window.debug_a11y_tree_json()
                }) else {
                    break;
                };
                if let (Some(path), Some(json)) = (&dump, json)
                    && json != last
                {
                    let _ = std::fs::write(path, &json);
                    last = json;
                }
                if elapsed >= exit_after || (self_probe && probed && changes > 0) {
                    break;
                }
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

/// macOS: the window's tree read back through NSAccessibility from inside the process: the
/// same objects AccessKit's macOS adapter gives VoiceOver and every other AX client. A read
/// from another process needs the Accessibility permission, which CI runners do not have and
/// which is never asked for here.
#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::CStr;

    use objc2::{msg_send, rc::autoreleasepool, runtime::AnyObject, runtime::Bool, sel};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use serde_json::json;

    type Obj = *mut AnyObject;

    unsafe fn string(s: Obj) -> Option<String> {
        if s.is_null() {
            return None;
        }
        let responds: Bool = unsafe { msg_send![s, respondsToSelector: sel!(UTF8String)] };
        if !responds.as_bool() {
            return None;
        }
        let p: *const std::ffi::c_char = unsafe { msg_send![s, UTF8String] };
        (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }

    unsafe fn attr(o: Obj, s: objc2::runtime::Sel) -> Option<String> {
        let responds: Bool = unsafe { msg_send![o, respondsToSelector: s] };
        if !responds.as_bool() {
            return None;
        }
        let v: Obj = unsafe { msg_send![o, performSelector: s] };
        unsafe { string(v) }
    }

    unsafe fn children(o: Obj) -> Vec<Obj> {
        let responds: Bool =
            unsafe { msg_send![o, respondsToSelector: sel!(accessibilityChildren)] };
        if !responds.as_bool() {
            return vec![];
        }
        let list: Obj = unsafe { msg_send![o, accessibilityChildren] };
        if list.is_null() {
            return vec![];
        }
        let n: usize = unsafe { msg_send![list, count] };
        (0..n)
            .map(|i| unsafe { msg_send![list, objectAtIndex: i] })
            .collect()
    }

    unsafe fn walk(o: Obj, depth: usize, out: &mut Vec<serde_json::Value>) {
        if depth > 12 {
            return;
        }
        for c in unsafe { children(o) } {
            out.push(json!({
                "event": "ax",
                "depth": depth,
                "role": unsafe { attr(c, sel!(accessibilityRole)) },
                "id": unsafe { attr(c, sel!(accessibilityIdentifier)) },
                "label": unsafe { attr(c, sel!(accessibilityLabel)) },
                "title": unsafe { attr(c, sel!(accessibilityTitle)) },
                "value": unsafe { attr(c, sel!(accessibilityValue)) },
            }));
            unsafe { walk(c, depth + 1, out) };
        }
    }

    /// Every node under the window's content view (the view AccessKit's adapter answers for).
    pub fn read(window: &gpui::Window) -> Vec<serde_json::Value> {
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return vec![];
        };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else {
            return vec![];
        };
        let view: Obj = h.ns_view.as_ptr().cast();
        let ns_window: Obj = unsafe { msg_send![view, window] };
        if ns_window.is_null() {
            return vec![];
        }
        let content: Obj = unsafe { msg_send![ns_window, contentView] };
        if content.is_null() {
            return vec![];
        }
        autoreleasepool(|_| {
            let mut out = Vec::new();
            unsafe { walk(content, 0, &mut out) };
            out
        })
    }
}

/// Windows: the COM UI Automation client, from another process than the window's.
#[cfg(windows)]
mod uia {
    use serde_json::json;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::System::Variant::VT_I4;
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_LiveSettingPropertyId,
    };

    /// Every node under the window `hwnd` that has an AutomationId, with its LiveSetting
    /// (UIAutomationCore.h: 0 off, 1 polite, 2 assertive; null when it is no VT_I4).
    pub fn live(hwnd: isize) -> windows::core::Result<()> {
        // SAFETY: COM is started on this thread before any call, and every pointer comes from
        // UI Automation's own results; the VARIANT's union is read only when its tag is VT_I4.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let window = uia.ElementFromHandle(HWND(hwnd as *mut core::ffi::c_void))?;
            let all = window.FindAll(TreeScope_Descendants, &uia.CreateTrueCondition()?)?;
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let id = e.CurrentAutomationId()?.to_string();
                if id.is_empty() {
                    continue;
                }
                let v = e.GetCurrentPropertyValue(UIA_LiveSettingPropertyId)?;
                let inner = &v.Anonymous.Anonymous;
                let live = (inner.vt == VT_I4).then(|| inner.Anonymous.lVal);
                println!("{}", json!({"event": "uia_live", "id": id, "live": live}));
            }
        }
        Ok(())
    }
}
