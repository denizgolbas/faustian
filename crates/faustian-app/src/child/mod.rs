//! Linux and Windows: the app's run loop for the shared window (`crate::window`).
//!
//! On these two an island's web view is a child window of the GPUI window (WebKitGTK on X11,
//! WebView2), from the shared `fa-island-host` crate, with the same interface as on macOS.

use std::time::Instant;

use crate::drive;
use crate::window::{AppWindow, ms};
use faustian_app::Args;
use gpui::{App, AppContext as _, Window, WindowOptions};
use serde_json::json;

/// Opens the window and runs until it is closed, the exit timer fires, or a smoke run is
/// done (exit 0). A window that cannot open, or a smoke run not ready before the exit
/// timer, exits 1. The same as `mac::run`, except for hidden runs: here the web view is a
/// child window, and a page in a window that is not shown gets no frames and never says it
/// is ready (seen with WebKitGTK: it still calls itself visible). So a hidden run on Linux
/// and Windows shows the window without giving it the focus, and says so (`shown_anyway`).
/// Hidden runs here are for CI runners and Xvfb, not for a desk.
pub fn run(args: Args) -> i32 {
    let started = Instant::now();
    // The test driver connects before any window exists: a refused run draws nothing.
    if let Err(e) = drive::start(&args) {
        faustian_app::outln!(
            "{}",
            faustian_app::event_line("error", json!({"stage": "automation", "msg": e}))
        );
        return 3;
    }
    let exit_after = args.effective_exit_after();
    let smoke =
        args.smoke || args.smoke_chat.is_some() || args.smoke_reopen || args.smoke_shell.is_some();
    // The top bar's icons (`window::icons`).
    let app = gpui_platform::application().with_assets(crate::window::icons::Icons);
    app.run(move |cx: &mut App| {
        // The last window closed: the app ends (the window has told the hub by then).
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        // The menu bar (macOS's; GPUI keeps it on the others for their keys).
        crate::window::menus::install(cx);
        // Where it was when it last closed, else 1280 × 800 in the middle (`opening_bounds`).
        if args.hidden {
            faustian_app::outln!(
                "{}",
                faustian_app::event_line(
                    "shown_anyway",
                    json!({"msg": "a hidden run shows its window on this OS, without focus"})
                )
            );
        }
        let mut options = WindowOptions {
            window_bounds: Some(crate::window::opening_bounds(cx)),
            show: true,
            focus: !args.hidden,
            ..Default::default()
        };
        drive::window_options(&mut options);
        let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            faustian_app::outln!(
                "{}",
                faustian_app::event_line("window_open", json!({"ms": ms(started)}))
            );
            cx.new(|cx| AppWindow::new(&args, started, window, cx))
        });
        cx.spawn(async move |_cx| {
            if let Err(e) = opened.await {
                faustian_app::outln!(
                    "{}",
                    faustian_app::event_line(
                        "error",
                        json!({"stage": "open_window", "msg": e.to_string()})
                    )
                );
                // GPUI's quit ends the process with 0: a failure exits here.
                std::process::exit(1);
            }
        })
        .detach();
        if let Some(after) = exit_after {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(after).await;
                faustian_app::outln!(
                    "{}",
                    faustian_app::event_line("timeout_quit", json!({"ms": ms(started)}))
                );
                if smoke {
                    // Not ready in time; GPUI's quit would end the process with 0.
                    std::process::exit(1);
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
    0
}
