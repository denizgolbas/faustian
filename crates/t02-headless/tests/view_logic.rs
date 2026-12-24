//! Layers 1 and 2 of plan/10-testing.md §2.3 on GPUI's test platform: no GPU, no window
//! server, no real fonts (`NoopTextSystem`). They must give the same result on every OS.

use gpui::{
    AppContext as _, Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, Window,
    WindowBounds, WindowOptions, point, px, size,
};
use t02_headless::{Counter, Increment, PROBE_SIZE, Probe, Reset, bind_keys, probe_selectors};

fn focused_counter(cx: &mut TestAppContext) -> (Entity<Counter>, &mut VisualTestContext) {
    cx.update(bind_keys);
    let (view, cx) = cx.add_window_view(|_, cx| Counter::new(cx));
    cx.update(|window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    (view, cx)
}

// ---- layer 1: view logic on the test executor ----

#[gpui::test]
fn keystrokes_drive_the_view(cx: &mut TestAppContext) {
    let (view, cx) = focused_counter(cx);
    cx.simulate_keystrokes("up up up down");
    assert_eq!(view.read_with(cx, |v, _| v.count), 2);
    cx.simulate_keystrokes("escape");
    assert_eq!(view.read_with(cx, |v, _| v.count), 0);
}

#[gpui::test]
fn actions_dispatch_to_the_focused_view(cx: &mut TestAppContext) {
    let (view, cx) = focused_counter(cx);
    cx.dispatch_action(Increment);
    cx.dispatch_action(Increment);
    assert_eq!(view.read_with(cx, |v, _| v.count), 2);
    cx.dispatch_action(Reset);
    assert_eq!(view.read_with(cx, |v, _| v.count), 0);
}

#[gpui::test]
fn a_click_at_the_drawn_button_lands_on_it(cx: &mut TestAppContext) {
    let (view, cx) = focused_counter(cx);
    redraw(cx);
    let plus = cx
        .debug_bounds("plus")
        .expect("plus button drawn (debug build)");
    cx.simulate_click(plus.center(), Modifiers::none());
    cx.simulate_click(plus.center(), Modifiers::none());
    assert_eq!(view.read_with(cx, |v, _| v.count), 2);
    // A click outside the button does nothing.
    cx.simulate_click(
        point(plus.right() + px(50.), plus.center().y),
        Modifiers::none(),
    );
    assert_eq!(view.read_with(cx, |v, _| v.count), 2);
}

// ---- layer 2: text snapshot of the drawn frame ----

fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window: &mut Window, cx| window.draw(cx).clear(cx));
}

fn open_probe(cx: &mut TestAppContext) -> (Entity<Probe>, VisualTestContext) {
    let bounds = Bounds::new(
        point(px(0.), px(0.)),
        size(px(PROBE_SIZE.0), px(PROBE_SIZE.1)),
    );
    let window = cx
        .update(|cx| {
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    focus: false,
                    show: false,
                    ..Default::default()
                },
                |_, cx| cx.new(|_| Probe::new()),
            )
        })
        .unwrap();
    let view = window.root(cx).unwrap();
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    redraw(&mut vcx);
    (view, vcx)
}

fn fmt_bounds(b: Bounds<Pixels>) -> String {
    let f = |p: Pixels| format!("{:.1}", f32::from(p));
    format!(
        "x={} y={} w={} h={}",
        f(b.origin.x),
        f(b.origin.y),
        f(b.size.width),
        f(b.size.height)
    )
}

/// One line per tagged element: selector, bounds in logical pixels, and the view text it shows.
fn dump(view: &Entity<Probe>, cx: &mut VisualTestContext) -> String {
    let (title, items, selected) =
        view.read_with(cx, |v, _| (v.title.clone(), v.items.clone(), v.selected));
    let mut out = String::new();
    for sel in probe_selectors(items.len()) {
        let b = cx
            .debug_bounds(sel)
            .unwrap_or_else(|| panic!("{sel} not drawn"));
        let text = match sel {
            "title" => format!(" text={title:?}"),
            s if s.starts_with("item-") => {
                let i: usize = s[5..].parse().unwrap();
                let mark = if i == selected { " selected" } else { "" };
                format!(" text={:?}{mark}", items[i])
            }
            _ => String::new(),
        };
        out.push_str(&format!("{sel:<8} {}{text}\n", fmt_bounds(b)));
    }
    out
}

/// Compares with `tests/snapshots/<name>.txt`. `T02_BLESS=1` rewrites the file.
fn assert_snapshot(name: &str, actual: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"));
    if std::env::var_os("T02_BLESS").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing {}; run with T02_BLESS=1", path.display()));
    assert_eq!(
        expected.replace("\r\n", "\n"),
        actual,
        "frame dump changed: {}",
        path.display()
    );
}

#[gpui::test]
fn frame_dump_matches_snapshot(cx: &mut TestAppContext) {
    let (view, mut cx) = open_probe(cx);
    assert_snapshot("probe_frame", &dump(&view, &mut cx));
}

#[gpui::test]
fn frame_dump_follows_state_and_resize(cx: &mut TestAppContext) {
    let (view, mut cx) = open_probe(cx);
    view.update(&mut cx, |v, cx| {
        v.items.pop();
        v.selected = 0;
        cx.notify();
    });
    cx.simulate_resize(size(px(320.), px(300.)));
    redraw(&mut cx);
    assert_snapshot("probe_frame_after", &dump(&view, &mut cx));
}
