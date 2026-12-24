//! `s7 <url> <link text> <out dir>`: the spike's measured run on a real page.
//!
//! Starts a headless Chrome over the pipe, opens `url` in a fresh browser context with the
//! screencast running, reads the outline, clicks the first link whose name contains `link text`,
//! waits for the next page, reads it again. Writes the outlines, every streamed frame, a
//! self-contained `onizleme.html` that replays the stream, and `olcum.json` with the timings.

use ajan_tarayici::browser::{Browser, Frame, find_chrome};
use base64::Engine as _;
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 10_000.0).round() / 10.0
}

fn main() -> Res<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [url, want, out] = a.as_slice() else {
        eprintln!("usage: s7 <url> <link text> <out dir>");
        std::process::exit(2);
    };
    let out = PathBuf::from(out);
    fs::create_dir_all(out.join("frames"))?;
    let chrome = find_chrome().ok_or("no Chrome, Edge or Chromium found")?;

    let t = Instant::now();
    let b = Browser::launch(&chrome)?;
    let launch = t.elapsed();
    let version = b.version()?;

    let t = Instant::now();
    let p = b.new_page()?;
    let new_page = t.elapsed();

    let frames: Arc<Mutex<Vec<Frame>>> = Arc::default();
    let f2 = Arc::clone(&frames);
    let cast = p.screencast(1280, 800, move |f| f2.lock().unwrap().push(f))?;
    // Marks below are `Instant`s; frames carry the `Instant` they arrived, so both share one clock.
    let cast_start = cast.start;

    let t = Instant::now();
    p.navigate(url, Duration::from_secs(30))?;
    let navigate = t.elapsed();

    let t = Instant::now();
    let o1 = p.outline()?;
    let outline1 = t.elapsed();
    fs::write(out.join("outline-1.txt"), &o1.text)?;

    let w = want.to_lowercase();
    let line = o1
        .text
        .lines()
        .find(|l| l.trim_start().starts_with("- link \"") && l.to_lowercase().contains(&w))
        .ok_or_else(|| format!("no link with \"{want}\" in the outline"))?;
    let r = line
        .split("[ref=")
        .nth(1)
        .and_then(|s| s.split(']').next())
        .ok_or("link has no ref")?
        .to_string();

    let rss_before_click = b.rss_kib();
    let load = p.events("Page.loadEventFired");
    let t = Instant::now();
    let pt = p.click(&r)?;
    let click_call = t.elapsed();
    // `click` returns after Chrome acknowledged mouseReleased; frames before this (including the
    // hover paint from mouseMoved) are not the click's.
    let clicked = Instant::now();
    let click_at = clicked - cast_start;
    load.recv_timeout(Duration::from_secs(30))
        .map_err(|_| "the click did not load a page")?;
    let click_to_load = t.elapsed();
    let url2 = p.url()?;

    let t = Instant::now();
    let o2 = p.outline()?;
    let outline2 = t.elapsed();
    fs::write(out.join("outline-2.txt"), &o2.text)?;
    std::thread::sleep(Duration::from_millis(800));
    let rss = b.rss_kib();
    drop(cast);
    let shot = p.screenshot()?;
    fs::write(out.join("son.jpg"), &shot)?;

    let frames = std::mem::take(&mut *frames.lock().unwrap());
    let first_after_click = frames
        .iter()
        .find(|f| f.received > clicked)
        .map(|f| ms(f.received - clicked));
    let mut html_frames = Vec::new();
    for (i, f) in frames.iter().enumerate() {
        fs::write(out.join(format!("frames/{i:04}.jpg")), &f.jpeg)?;
        html_frames.push(json!({
            "t": ms(f.at),
            "src": format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(&f.jpeg)),
        }));
    }
    let span = frames.last().map(|f| f.at).unwrap_or_default();
    let bytes: usize = frames.iter().map(|f| f.jpeg.len()).sum();

    let report = json!({
        "chrome": version,
        "load_avg": load_avg(),
        "url": url, "clicked": { "ref": r, "line": line.trim(), "x": pt.x, "y": pt.y }, "url_after": url2,
        "ms": {
            "launch_to_first_reply": ms(launch), "new_context_page": ms(new_page),
            "navigate_to_load": ms(navigate),
            "read_page_1": ms(outline1), "read_page_2": ms(outline2),
            "click_call": ms(click_call), "click_to_next_load": ms(click_to_load),
            "click_released_to_first_frame": first_after_click,
        },
        "outline_1": { "ax_nodes": o1.nodes, "refs": o1.refs, "bytes": o1.text.len(), "lines": o1.text.lines().count() },
        "outline_2": { "ax_nodes": o2.nodes, "refs": o2.refs, "bytes": o2.text.len(), "lines": o2.text.lines().count() },
        "screencast": {
            "frames": frames.len(), "span_ms": ms(span), "jpeg_bytes": bytes,
            "avg_frame_bytes": if frames.is_empty() { 0 } else { bytes / frames.len() },
        },
        "rss_mib": { "before_click": rss_before_click / 1024, "end": rss / 1024 },
    });
    fs::write(
        out.join("olcum.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    fs::write(
        out.join("onizleme.html"),
        viewer(&html_frames, url, &r, click_at),
    )?;
    drop(p);
    drop(b);
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn load_avg() -> String {
    std::process::Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// A page that replays the stream at its own pace, the way the preview would show it live.
fn viewer(frames: &[serde_json::Value], url: &str, r: &str, click_at: Duration) -> String {
    format!(
        r#"<!doctype html><meta charset=utf-8><title>S7 ekran akışı</title>
<style>body{{font:13px system-ui;margin:12px;background:#1e1e1e;color:#ddd}}img{{width:100%;max-width:1280px;border:1px solid #444}}#s{{margin:6px 0}}</style>
<div>Deneme S7 · {url} · tıklanan ref {r} (akışın {click} ms'sinde)</div>
<div id=s></div><img id=i>
<script>const F={frames};let k=0;const i=document.getElementById('i'),s=document.getElementById('s');
function show(){{const f=F[k];i.src=f.src;s.textContent='kare '+(k+1)+'/'+F.length+' · '+f.t+' ms';
const n=F[k+1];k=(k+1)%F.length;setTimeout(show,n?Math.max(16,n.t-f.t):1500)}}if(F.length)show();</script>"#,
        url = esc(url),
        r = esc(r),
        click = ms(click_at),
        frames = serde_json::to_string(frames)
            .unwrap_or_else(|_| "[]".into())
            .replace("</", "<\\/"),
    )
}
