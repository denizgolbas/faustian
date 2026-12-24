//! S8 spike: the smallest GPUI window, used as the payload of the release pipeline.
//! `--version` prints the version baked in at build time (`S8_VERSION`).
//! `--smoke` reports the first frame as a JSON line and quits (30 s limit). Install smoke tests
//! grep for `"event":"first_frame"`.
//! `--hidden` opens the window without showing or focusing it and without a Dock icon (macOS:
//! a full frame is still rendered offscreen). Used on macOS so a test never comes to the front.

use std::time::{Duration, Instant};

use gpui::{
    ActivationPolicy, App, AppContext as _, Bounds, Context, IntoElement, ParentElement, Render, Styled,
    Window, WindowBounds, WindowOptions, div, px, rgb, size,
};

const VERSION: &str = match option_env!("S8_VERSION") {
    Some(v) => v,
    None => "0.0.0-dev",
};

struct Hello;

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .justify_center()
            .items_center()
            .bg(rgb(0x1e1f24))
            .text_color(rgb(0xf2f2f2))
            .child(div().text_2xl().child("Merhaba, S8"))
            .child(div().text_sm().child(format!(
                "s8-hello {VERSION} · {}-{}",
                std::env::consts::ARCH,
                std::env::consts::OS
            )))
    }
}

fn report(event: &str, started: Instant) {
    println!(
        "{{\"event\":\"{event}\",\"version\":\"{VERSION}\",\"target\":\"{}-{}\",\"ms\":{}}}",
        std::env::consts::ARCH,
        std::env::consts::OS,
        started.elapsed().as_millis()
    );
}

fn main() {
    let started = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut smoke = false;
    let mut hidden = false;
    for a in &args {
        match a.as_str() {
            "--version" => {
                println!("s8-hello {VERSION}");
                return;
            }
            "--smoke" => smoke = true,
            "--hidden" => hidden = true,
            other => {
                eprintln!(
                    "s8-hello: unknown argument {other}\nusage: s8-hello [--version] [--smoke] [--hidden]"
                );
                std::process::exit(2);
            }
        }
    }

    gpui_platform::application().run(move |cx: &mut App| {
        if hidden {
            cx.set_activation_policy(ActivationPolicy::Accessory);
        }
        let bounds = Bounds::centered(None, size(px(480.), px(300.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            show: !hidden,
            focus: !hidden,
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            report("window_open", started);
            window.on_next_frame(move |_window, cx| {
                report("first_frame", started);
                if smoke {
                    cx.quit();
                }
            });
            cx.new(|_| Hello)
        });
        cx.spawn(async move |cx| {
            if let Err(e) = opened.await {
                println!("{{\"event\":\"error\",\"msg\":{:?}}}", e.to_string());
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        if smoke {
            cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_secs(30)).await;
                report("timeout_quit", started);
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
    });
}
