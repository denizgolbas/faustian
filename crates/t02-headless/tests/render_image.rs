//! Layer 3 of plan/10-testing.md §2.3: render a GPUI view to an image with no window, no
//! display server and no focus. Uses gpui 0.3.0's `HeadlessAppContext` (test platform +
//! real text system + an offscreen renderer).
//!
//! Prints one JSON object per line. Environment:
//! - `T02_RENDERER`: `platform` (default; `gpui_platform::current_headless_renderer`) or
//!   `wgpu` (Windows only: gpui's wgpu headless renderer, Vulkan/GL backends).
//! - `T02_OUT`: directory for PNGs (default `target/t02` at the workspace root).
//! - `T02_REQUIRE_IMAGE=1`: fail when no renderer is available instead of reporting it.

use std::{path::PathBuf, sync::Arc, time::Instant};

use anyhow::{Context as _, Result, bail, ensure};
use gpui::{AppContext as _, HeadlessAppContext, PlatformHeadlessRenderer, Window, px, size};
use image::RgbaImage;
use t02_headless::{PROBE_SIZE, Probe, check_probe_image};

type Factory = fn() -> Result<Option<Box<dyn PlatformHeadlessRenderer>>>;

fn report(event: &str, fields: &str) {
    println!(
        "{{\"event\":\"{event}\",\"os\":\"{}\",\"arch\":\"{}\"{fields}}}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
}

fn platform_factory() -> Result<Option<Box<dyn PlatformHeadlessRenderer>>> {
    gpui_platform::current_headless_renderer()
}

#[cfg(target_os = "windows")]
fn wgpu_factory() -> Result<Option<Box<dyn PlatformHeadlessRenderer>>> {
    Ok(Some(Box::new(
        gpui_renderer_wgpu::WgpuHeadlessRenderer::new()?,
    )))
}

/// Lists what wgpu can see, so the report names the adapter (GPU, lavapipe, llvmpipe, WARP…).
#[cfg(any(target_os = "windows", target_os = "linux"))]
fn report_adapters() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = gpui::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    if adapters.is_empty() {
        report("adapter", ",\"none\":true");
    }
    for a in adapters {
        let i = a.get_info();
        report(
            "adapter",
            &format!(
                ",\"name\":{:?},\"backend\":\"{:?}\",\"type\":\"{:?}\",\"driver\":{:?}",
                i.name, i.backend, i.device_type, i.driver
            ),
        );
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn report_adapters() {}

fn pick_factory(name: &str) -> Result<Factory> {
    match name {
        "platform" => Ok(platform_factory),
        #[cfg(target_os = "windows")]
        "wgpu" => Ok(wgpu_factory),
        other => bail!("unknown T02_RENDERER {other:?} on this OS"),
    }
}

fn check(img: &RgbaImage, scale: f32) -> Result<usize> {
    check_probe_image(img, scale).map_err(anyhow::Error::msg)
}

fn run() -> Result<()> {
    let renderer = std::env::var("T02_RENDERER").unwrap_or_else(|_| "platform".into());
    let require = std::env::var_os("T02_REQUIRE_IMAGE").is_some();
    // cargo runs tests in the crate folder, so the default is anchored to the workspace root.
    let out = std::env::var_os("T02_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/t02"));
    std::fs::create_dir_all(&out)?;
    report_adapters();

    let factory = pick_factory(&renderer)?;
    let t = Instant::now();
    let probe = factory();
    let init_ms = t.elapsed().as_secs_f64() * 1e3;
    match probe {
        Ok(Some(_)) => report(
            "renderer",
            &format!(",\"renderer\":\"{renderer}\",\"ok\":true,\"init_ms\":{init_ms:.1}"),
        ),
        Ok(None) | Err(_) => {
            let msg = match probe {
                Err(e) => format!("{e:#}"),
                _ => "no headless renderer for this platform".into(),
            };
            report(
                "renderer",
                &format!(",\"renderer\":\"{renderer}\",\"ok\":false,\"msg\":{msg:?}"),
            );
            if require {
                bail!("no headless renderer: {msg}");
            }
            return Ok(());
        }
    }

    let t = Instant::now();
    let text_system = gpui_platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), factory);
    let window = cx
        .open_window(size(px(PROBE_SIZE.0), px(PROBE_SIZE.1)), |_, cx| {
            cx.new(|_| Probe::new())
        })
        .context("open headless window")?;
    cx.run_until_parked();
    report(
        "context",
        &format!(",\"ms\":{:.1}", t.elapsed().as_secs_f64() * 1e3),
    );

    for scale in [1.0f32, 2.0] {
        cx.simulate_window_scale_factor_change(window.into(), scale);
        cx.update_window(window.into(), |_, w: &mut Window, cx| w.draw(cx).clear(cx))?;
        let t = Instant::now();
        let img = cx.capture_screenshot(window.into())?;
        let first_ms = t.elapsed().as_secs_f64() * 1e3;
        let colours = check(&img, scale)?;
        let path = out.join(format!("probe@{scale}x-{}.png", renderer));
        img.save(&path)?;

        // Same scene again: repeatability and steady-state cost.
        let mut times = Vec::new();
        let mut identical = true;
        for _ in 0..20 {
            let t = Instant::now();
            let again = cx.capture_screenshot(window.into())?;
            times.push(t.elapsed().as_secs_f64() * 1e3);
            identical &= again.as_raw() == img.as_raw();
        }
        times.sort_by(f64::total_cmp);
        report(
            "image",
            &format!(
                ",\"renderer\":\"{renderer}\",\"scale\":{scale},\"w\":{},\"h\":{},\
                 \"first_ms\":{first_ms:.1},\"p50_ms\":{:.1},\"max_ms\":{:.1},\
                 \"title_colours\":{colours},\"repeat_identical\":{identical},\"png\":{:?}",
                img.width(),
                img.height(),
                times[times.len() / 2],
                times[times.len() - 1],
                path.display().to_string()
            ),
        );
        ensure!(identical, "same scene gave different pixels");
    }
    Ok(())
}

fn main() {
    // `cargo test` passes harness flags (e.g. `--quiet`); this test takes none.
    let t = Instant::now();
    match run() {
        Ok(()) => report(
            "done",
            &format!(",\"ok\":true,\"ms\":{:.1}", t.elapsed().as_secs_f64() * 1e3),
        ),
        Err(e) => {
            report(
                "done",
                &format!(",\"ok\":false,\"msg\":{:?}", format!("{e:#}")),
            );
            std::process::exit(1);
        }
    }
}
