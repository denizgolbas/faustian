//! A try of the host with a real web view: one island in a GPUI window. The page loads from
//! the scheme handler, says `sys.hello` over the bridge, gets `sys.init` back and says
//! `sys.ready`. Exit 0 when that round trip is done, 1 when it is not done in time. One line
//! per step on stdout. The same code on macOS, Windows and Linux.
//!
//! On macOS the window is never shown or focused (and is drawn by hand). On Windows and
//! Linux the web view is a child window, so the window is a real one: run it on a CI runner
//! or under Xvfb, not on a desk.
//!
//! `--swap` goes on after that: a second island takes the first one's place in the layout
//! (as a chat takes the shell's), must become ready too, and the try then holds for two
//! seconds so that a script can look at the windows (`swapped` is printed first).

use std::time::{Duration, Instant};

use fa_island_host::{Inbox, Incoming, Island, Spec};
use gpui::{
    App, AppContext as _, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window,
    WindowBounds, WindowOptions, div, px, size,
};
use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
    session::{Inbound, Policy, Session},
};

const KIND: &str = "probe";
const LIMIT: Duration = Duration::from_secs(30);
const HIDDEN: bool = cfg!(target_os = "macos");
const INDEX: &[u8] = b"<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>host smoke</title></head><body>\n<script src=\"/bridge.js\"></script>\n\
<script src=\"/smoke.js\"></script>\n</body></html>\n";
// No requestAnimationFrame: a page in a hidden window gets no animation frames.
const SMOKE_JS: &[u8] = b"\"use strict\";\nwindow.faustianBridge\n  \
.hello({ kind: \"probe\", page: \"host-smoke-0.1.0\", caps: [] })\n  \
.then(() => window.faustianBridge.ready());\n";

fn serve(url: &str) -> Option<Asset> {
    let path = origin::request_path(url, KIND)?;
    let (content_type, body) = match path {
        "/" | "/index.html" => ("text/html; charset=utf-8", INDEX),
        "/smoke.js" => ("text/javascript; charset=utf-8", SMOKE_JS),
        _ => return assets::shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

fn allow(url: &str) -> bool {
    origin::navigation_allowed(url, KIND, Platform::current())
}

/// One island with its side of the bridge.
struct Page {
    island: Island,
    inbox: Inbox,
    session: Session,
}

#[derive(Default)]
struct Smoke {
    pages: Vec<Page>,
}

impl Smoke {
    /// Takes what the pages said. True once the newest page is ready.
    fn drain(&mut self) -> bool {
        let newest = self.pages.len().saturating_sub(1);
        let mut ready = false;
        for (n, page) in self.pages.iter_mut().enumerate() {
            for incoming in page.inbox.take() {
                let Incoming::Message { at, from, raw } = incoming else {
                    println!("refused: {incoming:?}");
                    continue;
                };
                let got = page.session.receive(&from, &raw, at);
                if let Some(reply) = got.reply {
                    page.island.post(&reply.to_page_script());
                }
                match got.inbound {
                    Inbound::Hello(_) => println!("hello from {from}"),
                    Inbound::Ready(_) => {
                        println!("ready");
                        ready |= n == newest;
                    }
                    _ => {}
                }
            }
        }
        ready
    }
}

impl Render for Smoke {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // Only the newest island is laid out: the others are left out, as a window does
        // with the shell while a chat is open.
        div()
            .size_full()
            .relative()
            .children(self.pages.last().map(|page| page.island.element()))
    }
}

/// macOS: what draws the hidden window; nothing elsewhere.
#[cfg(target_os = "macos")]
fn pump(window: &Window) -> Option<fa_island_host::mac::Pump> {
    fa_island_host::mac::Pump::new(window)
}

fn fail(why: impl std::fmt::Display) -> ! {
    println!("{why}");
    std::process::exit(1);
}

fn main() {
    let started = Instant::now();
    let app = gpui_platform::application();
    // macOS: the Accessory policy and a window never shown or focused, so nothing comes to
    // the front.
    #[cfg(target_os = "macos")]
    let app = app.with_windowing(gpui::WindowingRequest::Headless);
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(480.0), px(320.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: !HIDDEN,
            focus: !HIDDEN,
            ..Default::default()
        };
        let opened = cx.open_window(options, move |_window: &mut Window, cx: &mut App| {
            cx.new(|_| Smoke::default())
        });
        cx.spawn(async move |cx| {
            let window = match opened.await {
                Ok(window) => window,
                Err(e) => fail(format!("no window: {e}")),
            };
            #[cfg(target_os = "macos")]
            let pump = window
                .update(cx, |_, window, _| pump(window))
                .ok()
                .flatten();
            #[cfg(target_os = "macos")]
            println!("pump: {}", pump.is_some());
            let swap = std::env::args().any(|a| a == "--swap");
            for round in 0..if swap { 2 } else { 1 } {
                let spec = Spec {
                    start: origin::start_url(KIND, "/index.html"),
                    serve,
                    allow,
                };
                let inbox = Inbox::default();
                // Outside any update: WebView2 pumps window messages while it starts.
                let island = match Island::open(spec, inbox.clone(), window.into(), cx) {
                    Ok(island) => island,
                    Err(e) => fail(format!("no island: {e}")),
                };
                println!("island created");
                let page = Page {
                    island,
                    inbox,
                    session: Session::new(Policy::new(KIND, &[], false), Platform::current()),
                };
                if window
                    .update(cx, |smoke, _, cx| {
                        smoke.pages.push(page);
                        cx.notify();
                    })
                    .is_err()
                {
                    fail("the window is gone");
                }
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    // Outside any update: the hidden window is drawn by hand.
                    #[cfg(target_os = "macos")]
                    if let Some(pump) = &pump {
                        pump.draw();
                    }
                    match window.update(cx, |smoke, _, _| smoke.drain()) {
                        Ok(true) => break,
                        Ok(false) => {}
                        Err(_) => fail("the window is gone"),
                    }
                    if started.elapsed() > LIMIT {
                        fail("not ready in time");
                    }
                }
                if round == 1 {
                    println!("swapped");
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                }
            }
            println!("done in {} ms", started.elapsed().as_millis());
            std::process::exit(0);
        })
        .detach();
    });
}
