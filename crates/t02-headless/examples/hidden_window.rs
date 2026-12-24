//! T-0.2 fallback probe for platforms without a headless renderer (Windows in gpui 0.3.0):
//! open a real window that is never shown or focused, draw it once by hand and read it back
//! with the OS renderer's `render_to_image` (D3D11 on Windows, Metal on macOS).
//!
//! It does not wait for a frame callback: a window that is never shown may never get one
//! (seen on windows-2025 with s1-hello `--hidden`).
//!
//! usage: hidden_window <out.png>. Prints JSON lines; exits 1 if no valid image came back.

use std::time::{Duration, Instant};

use gpui::{App, AppContext as _, Bounds, Window, WindowBounds, WindowOptions, point, px, size};
use t02_headless::{PROBE_SIZE, Probe, check_probe_image};

fn report(event: &str, fields: &str) {
    println!(
        "{{\"event\":\"{event}\",\"os\":\"{}\",\"arch\":\"{}\"{fields}}}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
}

fn capture(window: &mut Window, cx: &mut App, path: &std::path::Path) -> Result<String, String> {
    let t = Instant::now();
    window.draw(cx).clear(cx);
    let draw_ms = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    let img = window.render_to_image().map_err(|e| format!("{e:#}"))?;
    let read_ms = t.elapsed().as_secs_f64() * 1e3;
    let scale = img.width() as f32 / PROBE_SIZE.0;
    let colours = check_probe_image(&img, scale)?;
    img.save(path).map_err(|e| e.to_string())?;
    Ok(format!(
        ",\"ok\":true,\"w\":{},\"h\":{},\"scale\":{scale},\"draw_ms\":{draw_ms:.1},\
         \"render_to_image_ms\":{read_ms:.1},\"title_colours\":{colours}",
        img.width(),
        img.height()
    ))
}

fn main() {
    let started = Instant::now();
    let Some(out) = std::env::args().nth(1).map(std::path::PathBuf::from) else {
        eprintln!("usage: hidden_window <out.png>");
        std::process::exit(2);
    };
    let app = gpui_platform::application();
    // macOS: Accessory policy before launch, so nothing reaches the Dock or the front.
    #[cfg(target_os = "macos")]
    let app = app.with_windowing(gpui::WindowingRequest::Headless);
    app.run(move |cx: &mut App| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(PROBE_SIZE.0), px(PROBE_SIZE.1)),
            ))),
            show: false,
            focus: false,
            ..Default::default()
        };
        let opened = cx.open_window(options, |_, cx| cx.new(|_| Probe::new()));
        cx.spawn(async move |cx| {
            let result = match opened.await {
                Ok(handle) => {
                    report(
                        "window_open",
                        &format!(",\"ms\":{}", started.elapsed().as_millis()),
                    );
                    // `update_window`, not `handle.update`: the latter leases the root view,
                    // and `draw` renders that same view again (double-lease panic).
                    cx.update_window(handle.into(), |_, window, cx| capture(window, cx, &out))
                        .map_err(|e| format!("{e:#}"))
                        .and_then(|r| r)
                }
                Err(e) => Err(format!("open_window: {e:#}")),
            };
            let ok = result.is_ok();
            match result {
                Ok(fields) => report("hidden_capture", &fields),
                Err(msg) => report("hidden_capture", &format!(",\"ok\":false,\"msg\":{msg:?}")),
            }
            cx.update(|cx| cx.quit());
            if !ok {
                std::process::exit(1);
            }
        })
        .detach();
        // Never hang CI.
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_secs(30))
                .await;
            report("timeout_quit", "");
            cx.update(|cx| cx.quit());
            std::process::exit(1);
        })
        .detach();
    });
}
