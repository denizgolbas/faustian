//! Linux and Windows: the island host (`host`) for the shared window (`crate::window`), and
//! until that window is built here, a smoke run of the host with the shell page.
//!
//! On these two the web view is a child window of the GPUI window (WebKitGTK on X11,
//! WebView2), from the shared `fa-island-host` crate; `host` gives it the interface the
//! window already uses on macOS (`crate::mac::host`).

pub mod host;

use std::{
    rc::Rc,
    sync::mpsc,
    time::{Duration, Instant},
};

use fa_island_proto::IslandBridge;
use faustian_app::{Args, TOP_BAR_HEIGHT, event_line, shell};
use gpui::{
    App, AppContext as _, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window,
    WindowBounds, WindowOptions, div, px, rgb, size,
};
use host::{Inbox, Incoming, Island, Spec};
use s1_bridge::{origin::Platform, session::Inbound};
use serde_json::json;

const TICK: Duration = Duration::from_millis(16);
/// A smoke run without `--exit-after-ms` ends after this long.
const SMOKE_LIMIT: Duration = Duration::from_secs(60);

fn report(event: &str, fields: serde_json::Value) {
    println!("{}", event_line(event, fields));
}

fn ms(since: Instant) -> f64 {
    (since.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}

/// The shell island under a top bar, as the window lays it out.
struct ShellOnly {
    island: Island,
    inbox: Inbox,
    bridge: IslandBridge,
}

impl ShellOnly {
    /// What the page said since the last tick. True once it said it is ready.
    fn take(&mut self) -> bool {
        let incoming = std::mem::take(&mut *self.inbox.borrow_mut());
        let mut ready = false;
        for item in incoming {
            match item {
                Incoming::Message { at, from, raw } => {
                    let got = self.bridge.receive(&from, &raw, at);
                    if let Some(reply) = &got.reply {
                        self.island.post(&reply.to_page_script());
                    }
                    ready |= matches!(got.inbound, Inbound::Ready(_));
                }
                Incoming::NavigationDenied(url) => report("navigation_denied", json!({"url": url})),
                Incoming::NewWindowDenied(url) => report("new_window_denied", json!({"url": url})),
            }
        }
        ready
    }
}

impl Render for ShellOnly {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x1e1f24))
            .child(div().h(px(TOP_BAR_HEIGHT)).flex_none().bg(rgb(0x2a2c33)))
            .child(div().flex_1().relative().child(self.island.view.clone()))
    }
}

/// The shell page as this OS's island: its files and its navigation rule, under the plan's
/// island CSP.
fn shell_spec() -> Spec {
    Spec::new(
        shell::start(Platform::current()),
        |url| shell::serve(url, Platform::current()),
        |url| shell::allow(url, Platform::current()),
    )
}

/// `--smoke` on Linux and Windows: a window with the shell island, through `host`. Exit 0
/// when the shell page said `sys.ready` over the bridge and its title was read back, 1 when
/// that did not happen in time. The window is a real one (the web view is its child
/// window): for CI runners and Xvfb.
///
/// Anything else is not there yet: the app's window is built for macOS only (exit 3).
pub fn run(args: Args) -> i32 {
    if !args.smoke {
        report(
            "unsupported",
            json!({"msg": "the app's window is macOS-only so far; --smoke tries the island host"}),
        );
        return 3;
    }
    let started = Instant::now();
    let limit = args.exit_after.unwrap_or(SMOKE_LIMIT);
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(900.0), px(600.0 + TOP_BAR_HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            report("window_open", json!({"ms": ms(started)}));
            let platform = Platform::current();
            let spec = shell_spec();
            let inbox: Inbox = Rc::default();
            // Inside the update, as the shared window calls it.
            let island = match Island::create(spec, inbox.clone(), window, cx) {
                Ok(island) => island,
                Err(e) => {
                    report("error", json!({"stage": "island", "msg": e.to_string()}));
                    std::process::exit(1);
                }
            };
            island.view.set_background(rgb(0x0e0e11), cx);
            report("island_created", json!({"ms": ms(started)}));
            let bridge = IslandBridge::new(shell::KIND, platform, false)
                .expect("the schema knows the shell kind");
            cx.new(|_| ShellOnly {
                island,
                inbox,
                bridge,
            })
        });
        cx.spawn(async move |cx| {
            let window = match opened.await {
                Ok(window) => window,
                Err(e) => {
                    report(
                        "error",
                        json!({"stage": "open_window", "msg": e.to_string()}),
                    );
                    std::process::exit(1);
                }
            };
            // The page's answer to a read may come on the engine's thread.
            let (title_tx, title_rx) = mpsc::channel::<String>();
            let mut ready = false;
            loop {
                cx.background_executor().timer(TICK).await;
                let tx = title_tx.clone();
                let now_ready = window.update(cx, |shell, _, _| {
                    let ready = shell.take();
                    if ready {
                        shell.island.read("document.title", move |json| {
                            let _ = tx.send(json);
                        });
                    }
                    ready
                });
                match now_ready {
                    Ok(true) => {
                        ready = true;
                        report("ready", json!({"ms": ms(started)}));
                    }
                    Ok(false) => {}
                    Err(_) => std::process::exit(1),
                }
                if let Ok(title) = title_rx.try_recv() {
                    report("page_read", json!({"ms": ms(started), "title": title}));
                    std::process::exit(if ready { 0 } else { 1 });
                }
                if started.elapsed() > limit {
                    report("timeout_quit", json!({"ms": ms(started)}));
                    std::process::exit(1);
                }
            }
        })
        .detach();
    });
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the smoke run gives the host: the shell's own start page is served, another
    /// island's is not, and the page may not connect anywhere.
    #[test]
    fn the_shell_spec_serves_its_start_page_under_a_csp_that_does_not_connect() {
        let spec = shell_spec();
        let page = fa_island_host::respond(&spec, &spec.start);
        assert_eq!(page.status().as_u16(), 200, "{}", spec.start);
        let csp = page.headers()["content-security-policy"].to_str().unwrap();
        assert!(csp.contains("connect-src 'none'"), "{csp}");
        assert_eq!(fa_island_host::csp_of(&spec), s1_bridge::origin::CSP);
        let other = s1_bridge::origin::start_url("chat", "/index.html");
        assert_eq!(
            fa_island_host::respond(&spec, &other).status().as_u16(),
            404
        );
        assert!((spec.allow)(&s1_bridge::origin::url(
            shell::KIND,
            "/index.html",
            Platform::current()
        )));
        assert!(!(spec.allow)("https://example.com/"));
    }
}
