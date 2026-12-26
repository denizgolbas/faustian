//! What the window looks like, without showing it: the app opens hidden (test driver,
//! `t01-driver`, as in `tests/focus.rs`) against the real hub and faustiand's stand-in agent;
//! the driver's `window.render` draws the window's own frame offscreen (GPUI's scene: the native
//! top bar), and `island.snapshot` takes WKWebView's own picture of each island; neither is a
//! screen capture or needs a permission. Two looks are put together, the frame with the shell
//! page and the chat island laid over it at the places the shell gave them:
//! - `1-empty.png`: the shell before any chat;
//! - `2-chat.png`: a chat opened from the top bar and answered, in the shell's middle column.
//!
//! The pictures go to `FAUSTIAN_LOOK_DIR` when it is set (to look at them), else to the
//! scratch folder. The test checks that the top bar and each island drew something (not one
//! flat colour) and that the chat's place lies inside the shell page. The system's menu bar is
//! not the window's: what it holds is checked by `menu.items` (`tests/drive.rs`).

#![cfg(target_os = "macos")]

mod common;

use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use common::Scratch;
use image::{Rgba, RgbaImage, imageops};
use serde_json::{Value, json};
use t01_driver::client::{self, Listener};

const ACP: &str = env!("CARGO_BIN_EXE_faustian-app-acp-stub");
const CALL: Duration = Duration::from_secs(30);
/// The native top bar's height (`faustian_app::TOP_BAR_HEIGHT`, `window.rs`).
const TOP_BAR: f32 = faustian_app::TOP_BAR_HEIGHT;

/// The shell page's size in CSS px (the island area's logical size).
const AREA_JS: &str = "return [innerWidth, innerHeight];";

/// How many colours a picture has, up to `cap`: a page that drew nothing has one or two.
fn colours(img: &RgbaImage, cap: usize) -> usize {
    let mut seen = std::collections::HashSet::new();
    for p in img.pixels().step_by(7) {
        seen.insert(p.0);
        if seen.len() >= cap {
            break;
        }
    }
    seen.len()
}

/// The window's frame (`window.render`) with the shell's picture over the island area under the
/// top bar, and the chat's at `place` (CSS px) if given.
fn window_look(
    frame: &RgbaImage,
    shell: &RgbaImage,
    area_w: f64,
    chat: Option<(&RgbaImage, [f64; 4])>,
) -> RgbaImage {
    let scale = f64::from(shell.width()) / area_w;
    let bar = (f64::from(TOP_BAR) * scale).round() as u32;
    let mut out = RgbaImage::from_pixel(shell.width(), shell.height() + bar, Rgba([0, 0, 0, 255]));
    imageops::overlay(&mut out, frame, 0, 0);
    imageops::overlay(&mut out, shell, 0, i64::from(bar));
    if let Some((pic, [x, y, w, h])) = chat {
        let (w, h) = ((w * scale).round() as u32, (h * scale).round() as u32);
        let pic = if pic.dimensions() == (w, h) {
            pic.clone()
        } else {
            imageops::resize(pic, w, h, imageops::FilterType::Triangle)
        };
        let (x, y) = ((x * scale).round() as i64, (y * scale).round() as i64);
        imageops::overlay(&mut out, &pic, x, y + i64::from(bar));
    }
    out
}

#[test]
fn the_shell_and_the_chat_draw_something_where_they_belong() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    drv.write_auth_file().unwrap();
    let listener = Listener::bind().unwrap();
    std::fs::create_dir_all(s.work()).unwrap();
    let dir: PathBuf = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = Command::new(env!("CARGO_BIN_EXE_faustian-app"))
        .current_dir(s.work())
        .args([
            "--automation",
            &listener.addr.to_string(),
            "--automation-home",
            drv.dir.to_str().unwrap(),
            "--exit-after-ms",
            "120000",
        ])
        .env("FAUSTIAN_HOME", s.home())
        .env("FAUSTIAN_TEST_ACP", ACP)
        .env_remove("FAUSTIAN_HUBD")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = app.stdout.take().unwrap();
    let lines = std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect::<Vec<_>>()
    });

    let run = || -> Result<(), String> {
        let (c, _, _) = listener.accept(&drv, Duration::from_secs(30))?;
        let call = |m: &str, p: Value| c.call(m, p, CALL).map_err(|f| format!("{m}: {f:?}"));
        let snap = |island: &str, path: &Path| -> Result<(RgbaImage, Value), String> {
            let got = call(
                "island.snapshot",
                json!({"island": island, "path": path, "timeout_ms": 20000}),
            )?;
            let img = image::open(path).map_err(|e| format!("{path:?}: {e}"))?;
            Ok((img.to_rgba8(), got))
        };
        let last_seq = || -> Result<u64, String> {
            Ok(call("events", json!({}))?
                .as_array()
                .and_then(|e| e.last())
                .and_then(|e| e["seq"].as_u64())
                .unwrap_or(0))
        };

        let ready = call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": 20000}),
        )?;
        call(
            "wait_for",
            json!({"cond": {"event": "ready"}, "timeout_ms": 20000}),
        )?;
        // Before a chat, `island.eval` runs in the shell page.
        let area = call("island.eval", json!({"js": AREA_JS}))?;
        let area_w = area[0].as_f64().ok_or(format!("area {area}"))?;

        // The window's own frame: its top bar drew the app's name and the account's button.
        let frame = |path: &Path| -> Result<RgbaImage, String> {
            call("window.render", json!({"path": path}))?;
            let img = image::open(path)
                .map_err(|e| format!("{path:?}: {e}"))?
                .to_rgba8();
            let bar = (f64::from(TOP_BAR) * f64::from(img.width()) / area_w).round() as u32;
            let strip = imageops::crop_imm(&img, 0, 0, img.width(), bar).to_image();
            assert!(colours(&strip, 30) >= 8, "the top bar drew nothing");
            Ok(img)
        };

        // 1. The shell alone.
        let (shell, _) = snap("shell", &dir.join("shell-empty.png"))?;
        assert!(colours(&shell, 50) >= 20, "the shell page drew nothing");
        let window = frame(&dir.join("frame-empty.png"))?;
        window_look(&window, &shell, area_w, None)
            .save(dir.join("1-empty.png"))
            .map_err(|e| e.to_string())?;

        // 2. A chat from the top bar, answered, in the shell's middle column.
        let account = ready["event"]["data"]["accounts"][0]
            .as_str()
            .unwrap_or("claude")
            .to_string();
        let button = format!("app.button.account-{account}");
        call(
            "wait_for",
            json!({"cond": {"test_id": button, "exists": true}, "timeout_ms": 10000}),
        )?;
        let before = last_seq()?;
        call("click", json!({"test_id": button}))?;
        call(
            "wait_for",
            json!({"cond": {"event": "chat_ready", "after": before}, "timeout_ms": 20000}),
        )?;
        call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        call("island.click", json!({"selector": "#go"}))?;
        call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": 20000}),
        )?;
        call(
            "wait_for",
            json!({"cond": {"event": "chat_slot", "after": before}, "timeout_ms": 10000}),
        )?;
        // The shell's list has the chat's turn over too (its row says so).
        call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .list", "text": "Bitti", "timeout_ms": 10000}),
        )?;
        let (shell, _) = snap("shell", &dir.join("shell-chat.png"))?;
        let (chat, got) = snap("chat", &dir.join("chat.png"))?;
        assert!(colours(&chat, 50) >= 10, "the chat page drew nothing");
        let place = got["place"]
            .as_array()
            .and_then(|p| p.iter().map(Value::as_f64).collect::<Option<Vec<_>>>())
            .ok_or(format!("the chat has no place in the shell: {got}"))?;
        let [x, y, w, h] = [place[0], place[1], place[2], place[3]];
        let area_h = area[1].as_f64().unwrap_or(0.0);
        assert!(
            x > 0.0
                && y >= 0.0
                && w > 100.0
                && h > 100.0
                && x + w <= area_w + 1.0
                && y + h <= area_h + 1.0,
            "the chat's place {place:?} is not inside the shell page ({area_w} x {area_h})"
        );
        let window = frame(&dir.join("frame-chat.png"))?;
        window_look(&window, &shell, area_w, Some((&chat, [x, y, w, h])))
            .save(dir.join("2-chat.png"))
            .map_err(|e| e.to_string())?;
        println!("look: {}", dir.display());

        call("quit", json!({}))?;
        assert!(
            c.wait_closed(Duration::from_secs(10)),
            "the app did not close"
        );
        Ok(())
    };
    let result = run();
    if result.is_err() {
        let _ = app.kill();
    }
    let status = app.wait().unwrap();
    let lines = lines.join().unwrap();
    result.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
    assert!(status.success(), "exit {status:?}; app said {lines:#?}");
}
