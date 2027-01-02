//! macOS: the app's run loop. The window itself is `crate::window`, shared with Linux and
//! Windows; its islands are `fa-island-host`'s WKWebViews.

pub mod announce;
pub mod identity;
pub mod leave;
#[cfg(feature = "automation")]
pub mod pasteboard;

use std::time::Instant;

use crate::drive;
use crate::window::{AppWindow, ms};
use faustian_app::Args;
use gpui::{App, AppContext as _, TitlebarOptions, Window, WindowOptions, point, px};
use serde_json::json;

/// Opens the window and runs until it is closed, the exit timer fires, or (`--smoke`) the
/// shell is ready (exit 0). A window that cannot open, or a smoke run not ready before the
/// exit timer, exits 1.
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
    // "Faustian" in the Dock and the menu bar, not the binary's name (`identity`).
    identity::name();
    // The top bar's icons (`window::icons`).
    let app = gpui_platform::application().with_assets(crate::window::icons::Icons);
    // Hidden: the Accessory policy before launch finishes and a window never shown or
    // focused (S1.1's hidden mode), so nothing comes to the front.
    let app = if args.hidden {
        app.with_windowing(gpui::WindowingRequest::Headless)
    } else {
        app
    };
    let exit_after = args.effective_exit_after();
    let smoke =
        args.smoke || args.smoke_chat.is_some() || args.smoke_reopen || args.smoke_shell.is_some();
    // The timer below runs on GPUI's loop: a hidden run whose loop never starts, or whose quit
    // hangs, is ended a little later all the same (exit 1: it did not end as asked).
    if let Some(after) = exit_after {
        faustian_app::exit_backstop(after + faustian_app::BACKSTOP_GRACE, move || {
            faustian_app::outln!(
                "{}",
                faustian_app::event_line("timeout_exit", json!({"ms": ms(started)}))
            );
            std::process::exit(1);
        });
    }
    app.run(move |cx: &mut App| {
        identity::icon();
        // The Dock's "Çık" with an agent at work asks first (`leave`).
        leave::hook();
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
        let mut options = WindowOptions {
            window_bounds: Some(crate::window::opening_bounds(cx)),
            show: !args.hidden,
            focus: !args.hidden,
            // No system title bar: the window's top bar is it, with the window's buttons at its
            // left, in its middle (`crate::window`'s `TRAFFIC_LIGHTS`).
            titlebar: Some(TitlebarOptions {
                title: Some("Faustian".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.0), px(13.0))),
            }),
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
                // A timer's quit is no one's to ask about.
                faustian_app::leave::allow_quit();
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
    0
}
