//! Linux and Windows: the app's run loop and the island host (`host`) for the shared window
//! (`crate::window`).
//!
//! On these two the web view is a child window of the GPUI window (WebKitGTK on X11,
//! WebView2), from the shared `fa-island-host` crate; `host` gives it the interface the
//! window already uses on macOS (`crate::mac::host`).

pub mod host;

use std::time::Instant;

use crate::drive;
use crate::window::{AppWindow, ms};
use faustian_app::Args;
use gpui::{App, AppContext as _, Bounds, Window, WindowBounds, WindowOptions, px, size};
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
        println!(
            "{}",
            faustian_app::event_line("error", json!({"stage": "automation", "msg": e}))
        );
        return 3;
    }
    let exit_after = args.effective_exit_after();
    let smoke =
        args.smoke || args.smoke_chat.is_some() || args.smoke_reopen || args.smoke_shell.is_some();
    gpui_platform::application().run(move |cx: &mut App| {
        // The last window closed: the app ends (the window has told the hub by then).
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        // 1280 × 800: v2's pages keep their third column (the history's card, a chat's
        // panel) beside the others from 1120 px up.
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        if args.hidden {
            println!(
                "{}",
                faustian_app::event_line(
                    "shown_anyway",
                    json!({"msg": "a hidden run shows its window on this OS, without focus"})
                )
            );
        }
        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: true,
            focus: !args.hidden,
            ..Default::default()
        };
        drive::window_options(&mut options);
        let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            println!(
                "{}",
                faustian_app::event_line("window_open", json!({"ms": ms(started)}))
            );
            cx.new(|cx| AppWindow::new(&args, started, window, cx))
        });
        cx.spawn(async move |_cx| {
            if let Err(e) = opened.await {
                println!(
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
                println!(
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

#[cfg(test)]
mod tests {
    use faustian_app::shell;
    use s1_bridge::origin::{self, Platform};

    use fa_island_host::Spec;

    /// The shell page as this OS's island, as the window hands it to the host: its own start
    /// page is served, another island's is not, and the page may not connect anywhere.
    #[test]
    fn the_shell_spec_serves_its_start_page_under_a_csp_that_does_not_connect() {
        let spec = Spec::new(
            shell::start(Platform::current()),
            |url| shell::serve(url, Platform::current()),
            |url| shell::allow(url, Platform::current()),
        );
        let page = fa_island_host::respond(&spec, &spec.start);
        assert_eq!(page.status().as_u16(), 200, "{}", spec.start);
        let csp = page.headers()["content-security-policy"].to_str().unwrap();
        assert!(csp.contains("connect-src 'none'"), "{csp}");
        assert_eq!(fa_island_host::csp_of(&spec), origin::CSP);
        let other = origin::start_url("chat", "/index.html");
        assert_eq!(
            fa_island_host::respond(&spec, &other).status().as_u16(),
            404
        );
        assert!((spec.allow)(&origin::url(
            shell::KIND,
            "/index.html",
            Platform::current()
        )));
        assert!(!(spec.allow)("https://example.com/"));
    }
}
