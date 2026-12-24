use std::time::Instant;

use gpui::{App, AppContext as _, Bounds, Window, WindowBounds, WindowOptions, px, size};
use s1_hello::{GPUI_VERSION, HelloView, parse_args, target_label};

/// One JSON object per line on stdout so CI can grep the numbers.
fn report(event: &str, fields: &str) {
    println!(
        "{{\"event\":\"{event}\",\"gpui\":\"{GPUI_VERSION}\",\"target\":\"{}\"{fields}}}",
        target_label()
    );
}

fn main() {
    let started = Instant::now();
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-hello: {e}");
            eprintln!(
                "usage: faustian-hello [--screenshot out.png] [--hidden] [--exit-after-ms N]"
            );
            std::process::exit(2);
        }
    };

    let app = gpui_platform::application();
    // macOS: headless = Accessory policy, set before NSApplication finishes launching, so the
    // app never registers in the Dock or menu bar and is never activated. Windows still open
    // and render. Not used on Linux, where headless means "no display server at all".
    #[cfg(target_os = "macos")]
    let app = if args.hidden {
        app.with_windowing(gpui::WindowingRequest::Headless)
    } else {
        app
    };
    let exit_after = args.effective_exit_after();
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(640.), px(400.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: !args.hidden,
            focus: !args.hidden,
            ..Default::default()
        };
        let screenshot = args.screenshot.clone();
        let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            report(
                "window_open",
                &format!(",\"ms\":{}", started.elapsed().as_millis()),
            );
            window.on_next_frame(move |window, cx| {
                report(
                    "first_frame",
                    &format!(",\"ms\":{}", started.elapsed().as_millis()),
                );
                // On failure keep the window up so an OS-level grab can take it
                // (Linux: gpui 0.3.0's wgpu renderer has no render_to_image).
                if let Some(path) = screenshot
                    && capture(window, &path)
                {
                    cx.quit();
                }
            });
            cx.new(|_| HelloView::new())
        });
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                report(
                    "error",
                    &format!(",\"stage\":\"open_window\",\"msg\":{:?}", e.to_string()),
                );
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        if let Some(after) = exit_after {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(after).await;
                report(
                    "timeout_quit",
                    &format!(",\"ms\":{}", started.elapsed().as_millis()),
                );
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
}

#[cfg(feature = "screenshot")]
fn capture(window: &mut Window, path: &std::path::Path) -> bool {
    let t = Instant::now();
    let result = window.render_to_image().and_then(|img| {
        let (w, h) = img.dimensions();
        img.save(path)?;
        Ok((w, h))
    });
    let (ok, fields) = match result {
        Ok((w, h)) => (
            true,
            format!(
                ",\"ok\":true,\"method\":\"render_to_image\",\"w\":{w},\"h\":{h},\"ms\":{}",
                t.elapsed().as_millis()
            ),
        ),
        Err(e) => (
            false,
            format!(
                ",\"ok\":false,\"method\":\"render_to_image\",\"msg\":{:?}",
                e.to_string()
            ),
        ),
    };
    report("screenshot", &fields);
    ok
}

#[cfg(not(feature = "screenshot"))]
fn capture(_window: &mut Window, _path: &std::path::Path) -> bool {
    report(
        "screenshot",
        ",\"ok\":false,\"msg\":\"built without the screenshot feature\"",
    );
    false
}
