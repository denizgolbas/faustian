//! `s10-gpui --frames DIR [--fps 15] [--secs 30] [--warmup 3] [--w 400] [--h 870]`
//!
//! Plays the frame set at a fixed rate into a GPUI window and prints one JSON line with the CPU it
//! took. The window lives on GPUI's benchmark platform with the real Metal offscreen renderer
//! (`gpui_platform::current_headless_renderer`): every frame is decoded, uploaded to the sprite
//! atlas and drawn on the GPU exactly as for a window, but nothing is ever put on screen, so the
//! check can run on a desk machine without a window coming forward. What it leaves out is the
//! final present to a CAMetalLayer and WindowServer's compositing (see RAPOR.md).

use criterion::Criterion;
use gpui::{
    BenchAppContext, BenchMeasurement, Context, ImageSource, IntoElement, ObjectFit, ParentElement,
    Render, RenderImage, Styled, StyledImage, Window, div, img, px, rgb, size,
};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

struct Args {
    frames: PathBuf,
    fps: u32,
    secs: f64,
    warmup: f64,
    w: f32,
    h: f32,
    shot: Option<PathBuf>,
}

fn args() -> Args {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| {
        a.iter()
            .position(|x| x == k)
            .and_then(|i| a.get(i + 1))
            .cloned()
    };
    let num = |k: &str, d: f64| get(k).and_then(|s| s.parse().ok()).unwrap_or(d);
    let Some(frames) = get("--frames") else {
        eprintln!(
            "usage: s10-gpui --frames DIR [--fps 15] [--secs 30] [--warmup 3] [--w 400] [--h 870]"
        );
        std::process::exit(2);
    };
    Args {
        frames: frames.into(),
        fps: num("--fps", sim_kare::V2_FPS as f64) as u32,
        secs: num("--secs", 30.0),
        warmup: num("--warmup", 3.0),
        w: num("--w", 400.0) as f32,
        h: num("--h", 870.0) as f32,
        shot: get("--shot").map(PathBuf::from),
    }
}

/// The preview's simulator area: one image, fitted.
struct SimView {
    image: Option<Arc<RenderImage>>,
    renders: u64,
}

impl Render for SimView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.renders += 1;
        // Like v2's .simwrap / .simimg: 12 px padding, fitted, rounded 22 px (no shadow).
        let mut root = div().size_full().p(px(12.)).bg(rgb(0x1e1e1e));
        if let Some(i) = &self.image {
            root = root.child(
                img(ImageSource::Render(i.clone()))
                    .size_full()
                    .rounded(px(22.))
                    .object_fit(ObjectFit::Contain),
            );
        }
        root
    }
}

fn main() {
    let a = args();
    let frames = Arc::new(sim_kare::load_frames(&a.frames).expect("read frames"));
    assert!(!frames.is_empty(), "no *.jpg in {}", a.frames.display());

    // BenchAppContext needs a Criterion bencher. Criterion calls the routine several times;
    // the experiment runs on the first call only, the rest just satisfy Criterion.
    static DONE: AtomicBool = AtomicBool::new(false);
    let mut c = Criterion::default()
        .with_measurement(BenchMeasurement::new(criterion::measurement::WallTime))
        .sample_size(10)
        .warm_up_time(Duration::from_millis(1))
        .measurement_time(Duration::from_millis(1))
        .without_plots();
    c.bench_function("s10", |b| {
        if DONE.swap(true, Ordering::SeqCst) {
            b.iter(|| ());
            return;
        }
        run(
            &a,
            Arc::clone(&frames),
            BenchAppContext::new(platform(), Some("s10"), b),
        );
    });
}

fn platform() -> std::rc::Rc<dyn gpui::Platform> {
    gpui::bench_platform(
        Some(Box::new(gpui_platform::current_headless_renderer)),
        gpui_platform::bench_text_system(),
    )
}

fn run(a: &Args, frames: Arc<Vec<Vec<u8>>>, mut cx: BenchAppContext<'_, '_>) {
    let mut win = cx.add_empty_window();
    win.simulate_resize(size(px(a.w), px(a.h)));
    let view = win.update(|window, cx| {
        window.replace_root(cx, |_, _| SimView {
            image: None,
            renders: 0,
        })
    });

    // Decoding happens off the main thread, as it would in the app.
    let (want_tx, want_rx) = mpsc::channel::<usize>();
    let (got_tx, got_rx) = mpsc::sync_channel::<(Arc<RenderImage>, Duration)>(1);
    let f2 = Arc::clone(&frames);
    let decoder = std::thread::spawn(move || {
        for i in want_rx {
            let t = Instant::now();
            let img = sim_kare::decode_bgra(&f2[i % f2.len()]).expect("decode");
            if got_tx.send((Arc::new(img), t.elapsed())).is_err() {
                break;
            }
        }
    });

    let period = Duration::from_secs_f64(1.0 / a.fps as f64);
    let start = Instant::now();
    let warm_end = start + Duration::from_secs_f64(a.warmup);
    let end = warm_end + Duration::from_secs_f64(a.secs);
    let mut next = start;
    let mut measuring: Option<(Instant, Duration, u64)> = None;
    let (mut shown, mut late, mut decode_total, mut draw_total) =
        (0u64, 0u64, Duration::ZERO, Duration::ZERO);
    let mut i = 0usize;
    loop {
        let now = Instant::now();
        if measuring.is_none() && now >= warm_end {
            let renders = win.update(|_, cx| view.read(cx).renders);
            measuring = Some((now, sim_kare::cpu_time(), renders));
            shown = 0;
            late = 0;
            decode_total = Duration::ZERO;
            draw_total = Duration::ZERO;
        }
        if now >= end {
            break;
        }
        want_tx.send(i).expect("decoder alive");
        let (image, dt) = got_rx.recv().expect("decoded frame");
        decode_total += dt;
        let t = Instant::now();
        win.update(|window, cx| {
            view.update(cx, |v, cx| {
                if let Some(old) = v.image.replace(image) {
                    // Frees the old frame's atlas texture; a stream would fill the atlas otherwise.
                    let _ = window.drop_image(old);
                }
                cx.notify();
            })
        });
        win.run_until_idle(); // lays out, paints and submits the frame to Metal
        draw_total += t.elapsed();
        shown += 1;
        i += 1;
        next += period;
        let now = Instant::now();
        if now < next {
            std::thread::sleep(next - now);
        } else {
            late += 1;
            next = now;
        }
    }
    let (m_start, cpu0, renders0) = measuring.expect("ran past warm-up");
    let wall = m_start.elapsed();
    let cpu = sim_kare::cpu_time() - cpu0;
    let renders = win.update(|_, cx| view.read(cx).renders) - renders0;
    drop(want_tx);
    let _ = decoder.join();

    let per =
        |d: Duration| (d.as_secs_f64() * 1000.0 / shown.max(1) as f64 * 100.0).round() / 100.0;
    println!(
        "{}",
        json!({
            "side": "v3-gpui",
            "fps_target": a.fps,
            "frames_in_set": frames.len(),
            "window_pt": [a.w, a.h], "scale": 2.0,
            "wall_s": (wall.as_secs_f64() * 100.0).round() / 100.0,
            "frames_shown": shown, "renders": renders, "late_ticks": late,
            "fps_achieved": (shown as f64 / wall.as_secs_f64() * 10.0).round() / 10.0,
            "cpu_s": (cpu.as_secs_f64() * 1000.0).round() / 1000.0,
            "cpu_pct_of_core": (cpu.as_secs_f64() / wall.as_secs_f64() * 1000.0).round() / 10.0,
            "ms_per_frame": { "decode": per(decode_total), "update_layout_paint_submit": per(draw_total) },
        })
    );
    if let Some(path) = &a.shot {
        win.update(|window, _| shot(window, path));
    }
    cx.bench_iter(|_| ());
    cx.teardown();
}

/// Saves what the window last drew, read back from the Metal offscreen target.
#[cfg(feature = "shot")]
fn shot(window: &mut Window, path: &std::path::Path) {
    match window.render_to_image() {
        Ok(img) => {
            img.save(path).expect("save shot");
            eprintln!(
                "shot {}x{} -> {}",
                img.width(),
                img.height(),
                path.display()
            );
        }
        Err(e) => eprintln!("shot failed: {e}"),
    }
}

#[cfg(not(feature = "shot"))]
fn shot(_: &mut Window, _: &std::path::Path) {
    eprintln!("built without the `shot` feature; no image");
}
