//! A hidden try of the macOS host: one island in a window that is never shown or focused.
//! The page loads from the scheme handler, says `sys.hello` over the bridge, gets `sys.init`
//! back and says `sys.ready`. Exit 0 when that round trip is done, 1 when it is not done in
//! time. One line per step on stdout.

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("fa-island-host-smoke: macOS only so far");
    std::process::exit(3);
}

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::time::{Duration, Instant};

    use fa_island_host::{
        Inbox, Incoming, Spec,
        mac::{Island, Pump},
        take,
    };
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
    const LIMIT: Duration = Duration::from_secs(20);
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
        origin::navigation_allowed(url, KIND, Platform::Mac)
    }

    struct Smoke {
        island: Option<Island>,
        inbox: Inbox,
        session: Session,
    }

    impl Smoke {
        /// Takes what the page said. True once the page is ready.
        fn drain(&mut self) -> bool {
            for incoming in take(&self.inbox) {
                let Incoming::Message { at, from, raw } = incoming else {
                    println!("refused: {incoming:?}");
                    continue;
                };
                let got = self.session.receive(&from, &raw, at);
                if let (Some(reply), Some(island)) = (got.reply, &self.island) {
                    island.post(&reply.to_page_script());
                }
                match got.inbound {
                    Inbound::Hello(_) => println!("hello from {from}"),
                    Inbound::Ready(_) => {
                        println!("ready");
                        return true;
                    }
                    _ => {}
                }
            }
            false
        }
    }

    impl Render for Smoke {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(self.island.as_ref().map(|i| i.view.clone()))
        }
    }

    pub fn run() {
        let started = Instant::now();
        // Accessory policy and a window never shown or focused: nothing comes to the front.
        let app = gpui_platform::application().with_windowing(gpui::WindowingRequest::Headless);
        app.run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(480.0), px(320.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                show: false,
                focus: false,
                ..Default::default()
            };
            let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
                let inbox = Inbox::default();
                let spec = Spec {
                    start: origin::start_url_on(KIND, "/index.html", Platform::Mac),
                    serve,
                    allow,
                };
                let island = match Island::create(spec, inbox.clone(), window, cx) {
                    Ok(island) => {
                        println!("island created");
                        Some(island)
                    }
                    Err(e) => {
                        println!("no island: {e}");
                        std::process::exit(1);
                    }
                };
                let pump = Pump::new(window);
                println!("pump: {}", pump.is_some());
                let session = Session::new(Policy::new(KIND, &[], false), Platform::Mac);
                let view = cx.new(|_| Smoke {
                    island,
                    inbox,
                    session,
                });
                let weak = view.downgrade();
                cx.spawn(async move |cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await;
                        // Outside any update: the hidden window is drawn by hand.
                        if let Some(pump) = &pump {
                            pump.draw();
                        }
                        match weak.update(cx, |smoke, _| smoke.drain()) {
                            Ok(true) => {
                                println!("done in {} ms", started.elapsed().as_millis());
                                std::process::exit(0);
                            }
                            Ok(false) => {}
                            Err(_) => break,
                        }
                        if started.elapsed() > LIMIT {
                            println!("not ready in time");
                            std::process::exit(1);
                        }
                    }
                })
                .detach();
                view
            });
            cx.spawn(async move |_cx| {
                if let Err(e) = opened.await {
                    println!("no window: {e}");
                    std::process::exit(1);
                }
            })
            .detach();
        });
    }
}
