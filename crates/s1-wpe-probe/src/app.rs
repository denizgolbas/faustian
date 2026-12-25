//! The probe app: one GPUI window on native Wayland whose whole content is the WPE page, drawn
//! from the frames WPE exports. Mouse and key events GPUI receives are forwarded to WPE.
//! Every event is one JSON object per line on stdout; ci/run.sh reads them.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, AppContext as _, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Render, RenderImage, Styled as _, Window, WindowBounds, WindowOptions,
    WindowingModes, div, img, px, rgb, size,
};
use s1_wpe_probe::{copy_frame, keysym};
use serde_json::{Value, json};

const PAGE: &str = include_str!("../assets/page.html");

#[repr(C)]
struct Probe {
    _private: [u8; 0],
}

type FrameFn = extern "C" fn(*mut c_void, *const c_char, *const u8, u32, u32, u32, u32);
type EventFn = extern "C" fn(*mut c_void, *const c_char, *const c_char);
type StartedFn = extern "C" fn(*mut c_void, *mut Probe);

unsafe extern "C" {
    fn probe_run(
        width: u32,
        height: u32,
        html: *const c_char,
        egl_mode: c_int,
        on_frame: FrameFn,
        on_event: EventFn,
        started: StartedFn,
        ud: *mut c_void,
    ) -> c_int;
    fn probe_pointer(p: *mut Probe, kind: u32, x: c_int, y: c_int, button: u32, state: u32);
    fn probe_key(p: *mut Probe, keysym: u32, pressed: c_int);
    fn probe_resize(p: *mut Probe, width: u32, height: u32);
    fn probe_quit(p: *mut Probe);
    fn probe_versions(out: *mut c_char, len: usize);
}

struct Frame {
    seq: u64,
    width: u32,
    height: u32,
    bgra: Vec<u8>,
    at: Instant,
}

enum Wake {
    Frame,
    Page(String),
}

/// State both threads touch.
struct Shared {
    started: Instant,
    probe: AtomicPtr<Probe>,
    /// Set before quitting; nothing is sent to WPE after that.
    closing: AtomicBool,
    latest: Mutex<Option<Frame>>,
    frames: AtomicU64,
    /// When the last mouse down / key down was forwarded, for the page's answer.
    mouse_sent: Mutex<Option<Instant>>,
    key_sent: Mutex<Option<Instant>>,
    tx: mpsc::UnboundedSender<Wake>,
}

impl Shared {
    fn us(&self) -> u64 {
        self.started.elapsed().as_micros() as u64
    }

    fn report(&self, event: &str, mut fields: Value) {
        let map = fields.as_object_mut().expect("fields is an object");
        map.insert("event".into(), event.into());
        map.insert("t_us".into(), self.us().into());
        println!("{fields}");
    }

    fn probe(&self) -> Option<*mut Probe> {
        let p = self.probe.load(Ordering::Acquire);
        (!p.is_null() && !self.closing.load(Ordering::Acquire)).then_some(p)
    }

    fn pointer(&self, kind: u32, x: f32, y: f32, button: u32, state: u32) {
        if let Some(p) = self.probe() {
            // SAFETY: `p` came from probe_run's `started` and stays valid until process exit;
            // probe_pointer only queues the event for the WPE thread.
            unsafe {
                probe_pointer(
                    p,
                    kind,
                    x.round() as c_int,
                    y.round() as c_int,
                    button,
                    state,
                )
            };
        }
    }

    fn key(&self, sym: u32, pressed: bool) {
        if let Some(p) = self.probe() {
            // SAFETY: as in `pointer`.
            unsafe { probe_key(p, sym, c_int::from(pressed)) };
        }
    }
}

extern "C" fn on_frame(
    ud: *mut c_void,
    via: *const c_char,
    data: *const u8,
    w: u32,
    h: u32,
    stride: u32,
    fmt: u32,
) {
    // SAFETY: `ud` is the leaked `Arc<Shared>` pointer given to probe_run; `via` is a static
    // NUL-terminated string.
    let (shared, via) = unsafe {
        (
            &*(ud as *const Shared),
            CStr::from_ptr(via).to_string_lossy(),
        )
    };
    let seq = shared.frames.fetch_add(1, Ordering::Relaxed) + 1;
    let t0 = Instant::now();
    // SAFETY: WPE guarantees `stride * h` readable bytes between begin and end access.
    let src = unsafe { std::slice::from_raw_parts(data, stride as usize * h as usize) };
    let copied = copy_frame(src, w, h, stride, fmt);
    let copy_us = t0.elapsed().as_micros() as u64;
    shared.report(
        "frame",
        json!({ "seq": seq, "kind": "shm", "via": via, "w": w, "h": h, "stride": stride, "fmt": fmt,
                "copy_us": copy_us, "ok": copied.is_some() }),
    );
    if let Some(bgra) = copied {
        *shared.latest.lock().unwrap() = Some(Frame {
            seq,
            width: w,
            height: h,
            bgra,
            at: t0,
        });
        let _ = shared.tx.unbounded_send(Wake::Frame);
    }
}

extern "C" fn on_event(ud: *mut c_void, kind: *const c_char, text: *const c_char) {
    // SAFETY: as in `on_frame`; both strings are NUL-terminated and live for this call.
    let (shared, kind, text) = unsafe {
        (
            &*(ud as *const Shared),
            CStr::from_ptr(kind).to_string_lossy().into_owned(),
            CStr::from_ptr(text).to_string_lossy().into_owned(),
        )
    };
    if kind == "page" {
        let _ = shared.tx.unbounded_send(Wake::Page(text));
    } else {
        shared.report("wpe", json!({ "kind": kind, "text": text }));
    }
}

extern "C" fn on_started(ud: *mut c_void, p: *mut Probe) {
    // SAFETY: as in `on_frame`.
    let shared = unsafe { &*(ud as *const Shared) };
    shared.probe.store(p, Ordering::Release);
    shared.report("wpe_started", json!({ "ok": !p.is_null() }));
}

fn start_wpe(shared: &Arc<Shared>, width: u32, height: u32, egl_mode: bool) {
    let ud = Arc::into_raw(shared.clone()) as usize;
    let html = CString::new(PAGE).expect("page has no NUL");
    std::thread::Builder::new()
        .name("wpe".into())
        .spawn(move || {
            // SAFETY: the callbacks match the C prototypes; `ud` is a leaked Arc that outlives
            // the loop (the process exits after it).
            let code = unsafe {
                probe_run(
                    width,
                    height,
                    html.as_ptr(),
                    c_int::from(egl_mode),
                    on_frame,
                    on_event,
                    on_started,
                    ud as *mut c_void,
                )
            };
            // SAFETY: as above.
            let shared = unsafe { &*(ud as *const Shared) };
            shared.report("wpe_thread_done", json!({ "code": code }));
        })
        .expect("spawn the WPE thread");
}

struct ProbeView {
    shared: Arc<Shared>,
    focus: FocusHandle,
    image: Option<Arc<RenderImage>>,
    image_size: (u32, u32),
    page_size: (u32, u32),
    painted: u64,
}

impl ProbeView {
    fn on_page_message(&mut self, body: &str) {
        let msg: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        let now = Instant::now();
        // Time from forwarding the input to the page's answer about it.
        let since = |sent: &Mutex<Option<Instant>>| {
            sent.lock()
                .unwrap()
                .map(|t| now.duration_since(t).as_micros() as u64)
        };
        let rtt = match msg["t"].as_str() {
            Some("click") => since(&self.shared.mouse_sent),
            Some("input" | "keydown") => since(&self.shared.key_sent),
            _ => None,
        };
        self.shared
            .report("page", json!({ "msg": msg, "input_to_page_us": rtt }));
    }
}

impl Render for ProbeView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        let scale = window.scale_factor();
        let want = (
            (f32::from(vp.width) * scale).round() as u32,
            (f32::from(vp.height) * scale).round() as u32,
        );
        if want != self.page_size && want.0 > 0 && want.1 > 0 {
            self.page_size = want;
            self.shared.report(
                "resize",
                json!({ "w": want.0, "h": want.1, "scale": scale }),
            );
            if let Some(p) = self.shared.probe() {
                // SAFETY: as in `Shared::pointer`.
                unsafe { probe_resize(p, want.0, want.1) };
            }
        }
        let next = self.shared.latest.lock().unwrap().take();
        if let Some(f) = next {
            let lat = f.at.elapsed().as_micros() as u64;
            let t0 = Instant::now();
            let buf = image::RgbaImage::from_raw(f.width, f.height, f.bgra)
                .expect("copy_frame gives w*h*4 bytes");
            let fresh = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
            if let Some(old) = self.image.replace(fresh) {
                let _ = window.drop_image(old);
            }
            self.image_size = (f.width, f.height);
            self.painted += 1;
            self.shared.report(
                "paint",
                json!({ "seq": f.seq, "n": self.painted, "export_to_render_us": lat,
                        "wrap_us": t0.elapsed().as_micros() as u64,
                        "active": window.is_window_active() }),
            );
        }

        let (down, up, moved) = (
            self.shared.clone(),
            self.shared.clone(),
            self.shared.clone(),
        );
        let (kd, ku) = (self.shared.clone(), self.shared.clone());
        let focus = self.focus.clone();
        let mut root = div()
            .id("root")
            .size_full()
            .relative()
            .bg(rgb(0x111111))
            .track_focus(&self.focus)
            .on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, window, cx| {
                window.focus(&focus, cx);
                let (x, y) = (f32::from(e.position.x), f32::from(e.position.y));
                *down.mouse_sent.lock().unwrap() = Some(Instant::now());
                down.report("mouse_down", json!({ "x": x, "y": y }));
                down.pointer(0, x, y, 0, 0);
                down.pointer(1, x, y, 1, 1);
            })
            .on_mouse_up(MouseButton::Left, move |e: &MouseUpEvent, _, _| {
                let (x, y) = (f32::from(e.position.x), f32::from(e.position.y));
                up.report("mouse_up", json!({ "x": x, "y": y }));
                up.pointer(1, x, y, 1, 0);
            })
            .on_mouse_move(move |e: &MouseMoveEvent, _, _| {
                moved.pointer(0, f32::from(e.position.x), f32::from(e.position.y), 0, 0);
            })
            .on_key_down(move |e: &KeyDownEvent, _, _| {
                let k = &e.keystroke;
                let sym = keysym(&k.key, k.key_char.as_deref());
                kd.report(
                    "key_down",
                    json!({ "key": k.key, "key_char": k.key_char, "keysym": sym }),
                );
                if let Some(sym) = sym {
                    *kd.key_sent.lock().unwrap() = Some(Instant::now());
                    kd.key(sym, true);
                }
            })
            .on_key_up(move |e: &KeyUpEvent, _, _| {
                let k = &e.keystroke;
                if let Some(sym) = keysym(&k.key, k.key_char.as_deref()) {
                    ku.key(sym, false);
                }
            });
        if let Some(image) = &self.image {
            // Physical frame pixels shown 1:1, so the page's CSS pixels match GPUI's.
            root = root.child(
                img(image.clone())
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(self.image_size.0 as f32 / scale))
                    .h(px(self.image_size.1 as f32 / scale)),
            );
        }
        root
    }
}

/// The value after `--<name>` on the command line.
fn arg(name: &str) -> Option<String> {
    let flag = format!("--{name}");
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == flag {
            return args.next();
        }
    }
    None
}

pub fn main() {
    let started = Instant::now();
    let (tx, mut rx) = mpsc::unbounded::<Wake>();
    let shared = Arc::new(Shared {
        started,
        probe: AtomicPtr::new(std::ptr::null_mut()),
        closing: AtomicBool::new(false),
        latest: Mutex::new(None),
        frames: AtomicU64::new(0),
        mouse_sent: Mutex::new(None),
        key_sent: Mutex::new(None),
        tx,
    });
    let mut versions = [0 as c_char; 128];
    // SAFETY: the buffer is writable for its length; snprintf NUL-terminates.
    unsafe { probe_versions(versions.as_mut_ptr(), versions.len()) };
    // SAFETY: NUL-terminated by probe_versions.
    let versions = unsafe { CStr::from_ptr(versions.as_ptr()) }.to_string_lossy();
    let env = |n: &str| std::env::var(n).unwrap_or_default();
    shared.report(
        "start",
        json!({ "versions": versions, "wayland_display": env("WAYLAND_DISPLAY"),
                "display": env("DISPLAY"), "gpui_backend": "wayland" }),
    );
    let exit_after = arg("exit-after-ms")
        .and_then(|v| v.parse().ok())
        .map(Duration::from_millis);
    // `--export egl`: the dmabuf attempt (shim/wpe_shim.c). The default is SHM.
    let egl_mode = match arg("export").as_deref() {
        None | Some("shm") => false,
        Some("egl") => true,
        Some(other) => {
            eprintln!("faustian-wpe-probe: bad --export {other} (shm or egl)");
            std::process::exit(2);
        }
    };
    shared.report(
        "export_mode",
        json!({ "mode": if egl_mode { "egl" } else { "shm" } }),
    );

    // Native Wayland only: GPUI may not fall back to an X server.
    gpui_platform::linux(WindowingModes::WAYLAND).run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            // GPUI caps a window without keyboard focus at ~30 fps by default. Under headless
            // mutter the window has focus only while a RemoteDesktop session exists, so the
            // cap made the frame rate depend on the test driver. A texture island would
            // inherit the same cap unless this is set.
            inactive_frame_interval: None,
            ..Default::default()
        };
        let view_shared = shared.clone();
        let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            // Fullscreen puts the page at the screen's origin, so ci/run.sh can aim the pointer.
            window.toggle_fullscreen();
            let vp = window.viewport_size();
            let scale = window.scale_factor();
            view_shared.report(
                "window_open",
                json!({ "w": f32::from(vp.width), "h": f32::from(vp.height), "scale": scale }),
            );
            let gpu = window.gpu_specs();
            view_shared.report(
                "gpu",
                json!({
                    "device": gpu.as_ref().map(|g| g.device_name.clone()),
                    "driver": gpu.as_ref().map(|g| g.driver_name.clone()),
                    "driver_info": gpu.as_ref().map(|g| g.driver_info.clone()),
                    "software": gpu.as_ref().map(|g| g.is_software_emulated),
                }),
            );
            start_wpe(
                &view_shared,
                (f32::from(vp.width) * scale).round() as u32,
                (f32::from(vp.height) * scale).round() as u32,
                egl_mode,
            );
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            cx.new(|cx: &mut Context<ProbeView>| {
                cx.spawn(async move |this, cx| {
                    while let Some(wake) = rx.next().await {
                        let alive = this.update(cx, |view, cx| {
                            if let Wake::Page(body) = wake {
                                view.on_page_message(&body);
                            }
                            cx.notify();
                        });
                        if alive.is_err() {
                            break;
                        }
                    }
                })
                .detach();
                ProbeView {
                    shared: view_shared,
                    focus,
                    image: None,
                    image_size: (0, 0),
                    page_size: (0, 0),
                    painted: 0,
                }
            })
        });
        let shared = shared.clone();
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                shared.report(
                    "error",
                    json!({ "stage": "open_window", "msg": e.to_string() }),
                );
                cx.update(|cx| cx.quit());
                return;
            }
            if let Some(after) = exit_after {
                cx.background_executor().timer(after).await;
                shared.report(
                    "quit",
                    json!({ "frames": shared.frames.load(Ordering::Relaxed) }),
                );
                if let Some(p) = shared.probe() {
                    shared.closing.store(true, Ordering::Release);
                    // SAFETY: as in `Shared::pointer`.
                    unsafe { probe_quit(p) };
                }
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
