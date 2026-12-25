use std::time::{Duration, Instant};

use gpui::{
    App, AppContext as _, Bounds, Focusable as _, TitlebarOptions, Window, WindowBounds,
    WindowOptions, px, size,
};
use s2_a11y::{
    js, parse_args, report,
    view::{Break, ProbeView, WINDOW_TITLE, bind_keys},
};

fn main() {
    let started = Instant::now();
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("faustian-a11y-probe: {e}");
            eprintln!(
                "usage: faustian-a11y-probe [--hidden] [--exit-after-ms N] [--dump-tree out.json] [--self-probe] [--measure]"
            );
            std::process::exit(2);
        }
    };

    // CI mutation runs: one deliberate defect in the tree (see `view::Break`).
    let brk = match std::env::var("S2_A11Y_BREAK") {
        Ok(name) if !name.is_empty() => match Break::parse(&name) {
            Some(b) => {
                report("break", &format!(",\"name\":{}", js(&name)));
                Some(b)
            }
            None => {
                eprintln!("faustian-a11y-probe: unknown S2_A11Y_BREAK={name}");
                std::process::exit(2);
            }
        },
        _ => None,
    };

    let app = gpui_platform::application();
    // macOS: Accessory policy before launch finishes, so the app is never in the Dock and never
    // activated (same mode as the S1 hello window's local checks).
    #[cfg(target_os = "macos")]
    let app = if args.hidden {
        app.with_windowing(gpui::WindowingRequest::Headless)
    } else {
        app
    };
    let exit_after = args.effective_exit_after();
    app.run(move |cx: &mut App| {
        bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(560.), px(480.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(WINDOW_TITLE.into()),
                ..Default::default()
            }),
            show: !args.hidden,
            focus: !args.hidden,
            ..Default::default()
        };
        let window = cx.open_window(options, move |window: &mut Window, cx: &mut App| {
            let view = cx.new(|cx| {
                let mut v = ProbeView::new(cx);
                v.brk = brk;
                v
            });
            let focus = view.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            window.on_next_frame(move |_, _| {
                report(
                    "first_frame",
                    &format!(",\"ms\":{}", started.elapsed().as_millis()),
                )
            });
            view
        });
        let dump = args.dump_tree.clone();
        let self_probe = args.self_probe;
        let hidden = args.hidden;
        let args_measure = args.measure;
        cx.spawn(async move |cx| {
            let window = match window.await {
                Ok(w) => w,
                Err(e) => {
                    report(
                        "error",
                        &format!(",\"stage\":\"open_window\",\"msg\":{}", js(&e.to_string())),
                    );
                    cx.update(|cx| cx.quit());
                    return;
                }
            };
            #[cfg(target_os = "macos")]
            if self_probe {
                cx.update(|cx| s2_a11y::macos_probe::spawn(window.into(), cx));
            }
            #[cfg(target_os = "macos")]
            if args_measure {
                cx.update(|cx| s2_a11y::macos_probe::spawn_measure(window.into(), cx));
            }
            #[cfg(not(target_os = "macos"))]
            if self_probe || args_measure {
                report("self_probe", ",\"ok\":false,\"msg\":\"macOS only\"");
            }
            // Watch for assistive technology connecting, and keep GPUI's own dump of the tree
            // fresh so a CI run can compare it with what the OS API returned.
            let mut was_active = false;
            let mut last = String::new();
            let mut draws = [(0u128, 0u128); 2];
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let any: gpui::AnyWindowHandle = window.into();
                let Ok((active, json, drew)) = any.update(cx, |_, window, cx| {
                    // A window that is never shown gets no frames from the platform (no display
                    // link), so the tree GPUI builds at the end of each frame would never be
                    // sent. Hidden mode draws the frame itself.
                    let drew = hidden.then(|| {
                        let t = Instant::now();
                        window.draw(cx).clear(cx);
                        t.elapsed()
                    });
                    (window.is_a11y_active(), window.debug_a11y_tree_json(), drew)
                }) else {
                    break;
                };
                // Full-frame draw time with the tree off and on: the cost of building it.
                if let Some(d) = drew {
                    let s = &mut draws[active as usize];
                    s.0 += 1;
                    s.1 += d.as_micros();
                    if s.0 % 20 == 0 {
                        report(
                            "draw_stats",
                            &format!(
                                ",\"a11y_active\":{active},\"frames\":{},\"mean_us\":{}",
                                s.0,
                                s.1 / s.0
                            ),
                        );
                    }
                }
                if active != was_active {
                    was_active = active;
                    report(
                        "a11y_active",
                        &format!(
                            ",\"active\":{active},\"ms\":{}",
                            started.elapsed().as_millis()
                        ),
                    );
                }
                if let (Some(path), Some(json)) = (&dump, json)
                    && json != last
                {
                    if let Err(e) = std::fs::write(path, &json) {
                        report(
                            "error",
                            &format!(",\"stage\":\"dump\",\"msg\":{}", js(&e.to_string())),
                        );
                    }
                    last = json;
                }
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
