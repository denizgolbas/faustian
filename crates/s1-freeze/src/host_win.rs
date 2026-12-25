//! Windows host: a WebView2 child window of the GPUI window, created with wry as in
//! s1-island-win. The freeze test's own additions:
//! - a snapshot (`ICoreWebView2::CapturePreview` into a PNG stream, decoded on the CPU);
//! - the window's pixels from the screen (GDI `BitBlt` of the client area, as DWM composed it);
//! - key presses through `SendInput`.
//!
//! Everything runs on the GPUI (UI) thread; WebView2 calls back on it too.

use std::{cell::Cell, num::NonZeroIsize, path::PathBuf, rc::Rc, time::Instant};

use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_bridge::{assets, origin::SCHEME};
use s1_freeze::{PhysRect, frames::Capture, page};
use webview2_com::{
    CapturePreviewCompletedHandler,
    Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
};
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, ClientToScreen,
        CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    },
    System::Com::{
        IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
        StructuredStorage::CreateStreamOnHGlobal,
    },
    UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
            SendInput, VIRTUAL_KEY,
        },
        WindowsAndMessaging::{GetClientRect, SetForegroundWindow},
    },
};
use wry::{
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    WebViewExtWindows as _,
    dpi::{PhysicalPosition, PhysicalSize},
};

use crate::{
    app::{Ev, Host, Snap, Tx},
    capture::Capturer,
};

pub fn application() -> gpui::Application {
    gpui_platform::application()
}

pub fn parent(window: &gpui::Window) -> Result<NonZeroIsize, String> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => Ok(w.hwnd),
        other => Err(format!("not a Win32 window: {other:?}")),
    }
}

struct Parent(NonZeroIsize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the GPUI window's HWND; the process exits when it closes.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn to_wry(r: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(r.x, r.y).into(),
        size: PhysicalSize::new(r.w, r.h).into(),
    }
}

pub struct WinHost {
    hwnd: isize,
    webview: WebView,
    last: Cell<Option<PhysRect>>,
    data_dir: PathBuf,
    tx: Tx,
}

/// Creates the island. wry pumps messages until WebView2 is up, so call this outside any GPUI
/// update (the test does, from its async driver).
pub fn create(parent: NonZeroIsize, rect: PhysRect, tx: Tx) -> Result<Rc<dyn Host>, String> {
    let data_dir = std::env::temp_dir().join(format!("faustian-s1-freeze-{}", std::process::id()));
    let mut context = WebContext::new(Some(data_dir.clone()));
    let ipc = tx.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_bounds(to_wry(rect))
        .with_incognito(true)
        .with_focused(false)
        .with_https_scheme(true)
        .with_custom_protocol(SCHEME.into(), move |_id, request| {
            assets::response(page::serve(&request.uri().to_string()))
        })
        .with_url(s1_bridge::origin::start_url(page::KIND, page::START))
        .with_ipc_handler(move |request| {
            let at = Instant::now();
            let from = request.uri().to_string();
            let _ = ipc.unbounded_send(Ev::Page {
                from,
                body: request.into_body(),
                at,
            });
        })
        .with_navigation_handler(|url| page::allow(&url))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .build_as_child(&Parent(parent))
        .map_err(|e| format!("WebView2 island: {e}"))?;
    // The test types keys through the system input queue, which goes to the foreground window.
    // SAFETY: a live top-level HWND of this process.
    unsafe {
        let _ = SetForegroundWindow(HWND(parent.get() as _));
    }
    Ok(Rc::new(WinHost {
        hwnd: parent.get(),
        webview,
        last: Cell::new(Some(rect)),
        data_dir,
        tx,
    }))
}

impl Drop for WinHost {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.data_dir);
    }
}

impl Host for WinHost {
    fn set_bounds(&self, rect: PhysRect) {
        if self.last.replace(Some(rect)) != Some(rect) {
            let _ = self.webview.set_bounds(to_wry(rect));
        }
    }

    /// `ShowWindow` on the island's child window and `put_IsVisible`, both synchronous on
    /// this thread; DWM shows the change at its next composition.
    fn set_visible(&self, visible: bool) {
        let _ = self.webview.set_visible(visible);
    }

    fn focus_island(&self) {
        let _ = self.webview.focus();
    }

    fn focus_window(&self) {
        let _ = self.webview.focus_parent();
    }

    fn post(&self, script: String) {
        let _ = self.webview.evaluate_script(&script);
    }

    fn snapshot(&self, requested: Instant, by_service: bool) {
        let tx = self.tx.clone();
        let fail = |tx: &Tx, e: String| {
            let _ = tx.unbounded_send(Ev::Snap {
                requested,
                by_service,
                result: Err(e),
            });
        };
        // SAFETY: COM calls on the UI thread that owns the web view; the stream and handler
        // are reference counted and live until the callback has run.
        let stream: IStream = match unsafe { CreateStreamOnHGlobal(Default::default(), true) } {
            Ok(s) => s,
            Err(e) => return fail(&tx, format!("stream: {e}")),
        };
        let read_from = stream.clone();
        let done = tx.clone();
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
            let got = Instant::now();
            let result = if hr.is_ok() {
                read_png(&read_from).and_then(|png| decode(&png, requested, got))
            } else {
                Err(format!("CapturePreview failed: {hr:?}"))
            };
            let _ = done.unbounded_send(Ev::Snap {
                requested,
                by_service,
                result,
            });
            Ok(())
        }));
        let core = self.webview.webview();
        // SAFETY: as above.
        if let Err(e) = unsafe {
            core.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            )
        } {
            fail(&tx, format!("CapturePreview: {e}"));
        }
    }

    fn capturer(&self) -> Result<Box<dyn Capturer>, String> {
        Ok(Box::new(GdiCapture { hwnd: self.hwnd }))
    }

    fn type_key(&self, ch: char) -> Result<(), String> {
        let c = ch.to_ascii_uppercase();
        if !c.is_ascii_alphanumeric() {
            return Err(format!("no key for {ch:?}"));
        }
        let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(c as u16),
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
        // SAFETY: a valid array of keyboard inputs.
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent == 2 {
            Ok(())
        } else {
            Err(format!("SendInput sent {sent} of 2"))
        }
    }
}

fn read_png(stream: &IStream) -> Result<Vec<u8>, String> {
    // SAFETY: a live stream this thread owns; `buf` has room for `len` bytes.
    unsafe {
        stream
            .Seek(0, STREAM_SEEK_SET, None)
            .map_err(|e| e.to_string())?;
        let mut stat = STATSTG::default();
        stream
            .Stat(&mut stat, STATFLAG_NONAME)
            .map_err(|e| e.to_string())?;
        let len = stat.cbSize as usize;
        let mut buf = vec![0u8; len];
        let mut read = 0u32;
        stream
            .Read(buf.as_mut_ptr().cast(), len as u32, Some(&mut read))
            .ok()
            .map_err(|e| e.to_string())?;
        buf.truncate(read as usize);
        Ok(buf)
    }
}

fn decode(png: &[u8], requested: Instant, got: Instant) -> Result<Snap, String> {
    let t0 = Instant::now();
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| format!("png: {e}"))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let mut bgra = img.into_raw();
    for p in bgra.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        p[3] = 255;
    }
    Ok(Snap {
        w,
        h,
        bgra,
        engine_ms: (got - requested).as_secs_f64() * 1e3,
        convert_ms: t0.elapsed().as_secs_f64() * 1e3,
    })
}

/// The client area as the screen shows it (DWM's composition, child windows included).
struct GdiCapture {
    hwnd: isize,
}

impl Capturer for GdiCapture {
    fn capture(&mut self) -> Result<Capture, String> {
        let hwnd = HWND(self.hwnd as _);
        // SAFETY: plain GDI calls on handles created and released here.
        unsafe {
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc).map_err(|e| e.to_string())?;
            let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
            if w <= 0 || h <= 0 {
                return Err(format!("client area {w}x{h}"));
            }
            let mut origin = POINT::default();
            let _ = ClientToScreen(hwnd, &mut origin);
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp.into());
            let ok = BitBlt(
                mem,
                0,
                0,
                w,
                h,
                Some(screen),
                origin.x,
                origin.y,
                SRCCOPY | CAPTUREBLT,
            );
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let lines = GetDIBits(
                mem,
                bmp,
                0,
                h as u32,
                Some(bgra.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            ok.map_err(|e| format!("BitBlt: {e}"))?;
            if lines != h {
                return Err(format!("GetDIBits copied {lines} of {h} lines"));
            }
            Ok(Capture {
                w: w as u32,
                h: h as u32,
                bgra,
            })
        }
    }
}
