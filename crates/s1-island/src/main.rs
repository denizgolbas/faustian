//! `faustian-island`: S1.2 spike binary. One JSON object per line on stdout.
//!
//! `--hidden` uses the macOS hidden mode from S1.1: `WindowingRequest::Headless` (Accessory
//! policy, set before launch finishes) plus a window that is never shown or focused, and a
//! 30 s default exit. No window ever comes to the front.

#[cfg(target_os = "macos")]
mod app;
#[cfg(target_os = "macos")]
mod mac;

use s1_island::{GPUI_VERSION, parse_args};

pub(crate) fn report(event: &str, fields: &str) {
    println!(
        "{{\"event\":\"{event}\",\"gpui\":\"{GPUI_VERSION}\",\"os\":\"{}\"{fields}}}",
        std::env::consts::OS
    );
}

fn main() {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-island: {e}");
            eprintln!(
                "usage: faustian-island [--hidden] [--resize-test] [--bridge-test] [--steps N] \
                 [--pings N] [--exit-after-ms N]"
            );
            std::process::exit(2);
        }
    };
    #[cfg(target_os = "macos")]
    macos::run(args);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = args;
        // Windows (UI-S1.3) and Linux (UI-S1.4) bring their own island engines.
        report(
            "unsupported",
            ",\"msg\":\"island host is macOS-only in UI-S1.2\"",
        );
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::time::Instant;

    use gpui::{App, AppContext as _, Bounds, Window, WindowBounds, WindowOptions, px, size};
    use s1_island::{Args, TOP_BAR_HEIGHT, sweep_size};

    use crate::{
        app::{IslandApp, ms},
        report,
    };

    pub fn run(args: Args) {
        let started = Instant::now();
        let app = gpui_platform::application();
        let app = if args.hidden {
            app.with_windowing(gpui::WindowingRequest::Headless)
        } else {
            app
        };
        let exit_after = args.effective_exit_after();
        app.run(move |cx: &mut App| {
            let (w, h) = sweep_size(0, args.steps);
            let bounds = Bounds::centered(None, size(px(w), px(h + TOP_BAR_HEIGHT)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                show: !args.hidden,
                focus: !args.hidden,
                ..Default::default()
            };
            let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
                report("window_open", &ms(started));
                cx.new(|cx| IslandApp::new(args, started, window, cx))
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
                    report("timeout_quit", &ms(started));
                    cx.update(|cx| cx.quit());
                })
                .detach();
            }
        });
    }
}
