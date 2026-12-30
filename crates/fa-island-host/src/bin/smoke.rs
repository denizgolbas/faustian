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
//!
//! `--quit` ends by quitting the GPUI app while the island still exists, as an app does:
//! the window goes first and the web view with it, and the exit code must still be 0.
//!
//! `--drop` makes the island one that takes file drops (`Spec::with_file_drops`) and drops a
//! file on it without a mouse (`Island::drop_for_test`): on macOS and Linux the drop must be
//! taken and queued with its path and place, and a drop without files must be left to the
//! page; on Windows, where file drops are not bound, nothing may be taken.
//!
//! `--close-early` quits the app right after the island was asked for, while its web view is
//! still being made (on Windows and Linux that happens after `Island::create` returns, on
//! Windows on a thread of its own): the process must end by itself, with 0, and not hang.
//!
//! `--focus` (Windows) gives the web view the keyboard and takes it back: the page must say
//! it has the focus (`document.hasFocus()`), then that it has not. The web view's window
//! belongs to another thread than the GPUI window; this is what that must not break.
//!
//! `--late-start` (macOS) makes the island without its start page, as a web view that never
//! asks for it: the host must give the page up, and the island made anew in its place, as a
//! window does then, must become ready as ever.
//!
//! `--never-start` (macOS) makes an island whose page never starts: the host must say it
//! gave the page up, without loading it again.
//!
//! `--picture` takes the engine's picture of the island that is laid out
//! (`Island::snapshot`): it must be a PNG at least as wide as the island's 480 px slot.
//!
//! `--order` posts [`ORDER`] pings at once, every third one as a script that is no envelope's
//! (the host's other path to the page): the page must answer each, in the order they were
//! posted.
//!
//! `--memory old|new` (Linux, Windows) posts 4000 envelopes, each 12 KB and unlike the others,
//! in batches the page must have run before the next goes, and says the memory of the engine's
//! page process before and after: the WebKitWebProcess's resident memory on Linux, the
//! WebView2 renderer's working set and private bytes on Windows. `new` posts them as the host
//! posts an envelope; `old` as a script that is no envelope's, the path every envelope took
//! before (one script text per envelope, which WebKit keeps). On Windows the two are the same
//! path: the host posts every script there as a script of its own. There the memory before is
//! mostly garbage not collected yet, so Windows also says it after a full collection (the
//! DevTools protocol's, `Island::heap_after_gc_for_test`): the page's script heap and the
//! renderer's memory then. And it goes twice over one page ([`MEMORY_ROUNDS`]): a growth that
//! goes on is told from one that stops.

use std::time::{Duration, Instant};

use fa_island_host::{FileDrop, FileDrops, Inbox, Incoming, Island, Spec};
use gpui::{
    App, AppContext as _, Bounds, Context, IntoElement, ParentElement, Render, Styled, Window,
    WindowBounds, WindowOptions, div, px, size,
};
use s1_bridge::{
    assets::{self, Asset},
    origin::{self, Platform},
    session::{Inbound, Policy, Session},
};

/// The first island's kind, and the kind of the one that takes its place with `--swap`: two
/// origins, each with its own files, as the shell and a chat are.
const KINDS: [&str; 2] = ["probe", "stranger"];
const LIMIT: Duration = Duration::from_secs(30);
/// How many pings `--order` posts at once.
const ORDER: u32 = 400;
/// `--memory`: how many envelopes, how many in a batch the page must have run before the next
/// goes, and how long each one's body is.
#[cfg(any(target_os = "linux", windows))]
const MEMORY_ENVELOPES: u32 = 4000;
#[cfg(any(target_os = "linux", windows))]
const MEMORY_BATCH: u32 = 200;
#[cfg(any(target_os = "linux", windows))]
const MEMORY_PAD: usize = 12_000;
/// `--memory`: how many rounds of [`MEMORY_ENVELOPES`] on one page.
#[cfg(target_os = "linux")]
const MEMORY_ROUNDS: u32 = 1;
#[cfg(windows)]
const MEMORY_ROUNDS: u32 = 2;
const HIDDEN: bool = cfg!(target_os = "macos");
// Ready as the app's pages say it: after the first animation frame, or on the next task when
// the page is hidden (a page in a hidden window gets no frames). `frame()` is for `--swap`:
// the page answers when it has had a frame. The page's kind is in its own markup.
const SMOKE_JS: &[u8] = b"\"use strict\";\n(() => {\n  const B = window.faustianBridge;\n  \
const kind = document.documentElement.dataset.kind;\n  \
window.frame = () => requestAnimationFrame(() => B.send(\"probe.frame\", {}));\n  \
B.hello({ kind, page: \"host-smoke-0.3.0\", caps: [] }).then(() => {\n    \
let said = false;\n    const ready = () => {\n      if (said) return;\n      said = true;\n      \
B.ready();\n    };\n    if (document.visibilityState === \"hidden\") setTimeout(ready, 0);\n    \
else {\n      document.addEventListener(\"visibilitychange\", () => setTimeout(ready, 0), { once: true });\n      \
requestAnimationFrame(ready);\n    }\n  });\n})();\n";

/// The files of one kind's island. Each kind has its own page; neither serves the other's.
fn files(url: &str, kind: &str, index: &'static [u8]) -> Option<Asset> {
    let path = origin::request_path(url, kind)?;
    let (content_type, body) = match path {
        "/" | "/index.html" => ("text/html; charset=utf-8", index),
        "/smoke.js" => ("text/javascript; charset=utf-8", SMOKE_JS),
        _ => return assets::shared(path),
    };
    Some(Asset {
        content_type,
        body,
        csp_header: true,
    })
}

fn serve_first(url: &str) -> Option<Asset> {
    const INDEX: &[u8] = b"<!DOCTYPE html>\n<html lang=\"en\" data-kind=\"probe\"><head>\
<meta charset=\"utf-8\"><title>host smoke</title></head><body>\n\
<script src=\"/bridge.js\"></script>\n<script src=\"/smoke.js\"></script>\n</body></html>\n";
    files(url, KINDS[0], INDEX)
}

fn serve_second(url: &str) -> Option<Asset> {
    const INDEX: &[u8] = b"<!DOCTYPE html>\n<html lang=\"en\" data-kind=\"stranger\"><head>\
<meta charset=\"utf-8\"><title>host smoke, second</title></head><body>\n\
<script src=\"/bridge.js\"></script>\n<script src=\"/smoke.js\"></script>\n</body></html>\n";
    files(url, KINDS[1], INDEX)
}

fn allow_first(url: &str) -> bool {
    origin::navigation_allowed(url, KINDS[0], Platform::current())
}

fn allow_second(url: &str) -> bool {
    origin::navigation_allowed(url, KINDS[1], Platform::current())
}

/// The page of round `n` of the try.
fn spec(n: usize) -> Spec {
    let start = origin::start_url(KINDS[n], "/index.html");
    if n == 0 {
        Spec::new(start, serve_first, allow_first)
    } else {
        Spec::new(start, serve_second, allow_second)
    }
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
    /// The page that is laid out; the others are left out of the layout.
    shown: usize,
    /// Pages that said they had an animation frame (`--swap`).
    frames: Vec<usize>,
    /// The pings answered, in the order the answers came (`--order`).
    pongs: Vec<u32>,
}

impl Smoke {
    /// Takes what the pages said. True once the newest page is ready.
    fn drain(&mut self) -> bool {
        let newest = self.pages.len().saturating_sub(1);
        let mut ready = false;
        let (frames, pongs) = (&mut self.frames, &mut self.pongs);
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
                    Inbound::App(env) if env.t == "probe.frame" => frames.push(n),
                    Inbound::Pong { n, .. } => pongs.push(n),
                    _ => {}
                }
            }
        }
        ready
    }
}

impl Render for Smoke {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // Only one island is laid out: the others are left out, as a window does with the
        // shell while a chat is open.
        div()
            .size_full()
            .relative()
            .children(self.pages.get(self.shown).map(|page| page.island.element()))
    }
}

/// macOS: what draws the hidden window; nothing elsewhere.
#[cfg(target_os = "macos")]
fn pump(window: &Window) -> Option<fa_island_host::mac::Pump> {
    fa_island_host::mac::Pump::new(window)
}

/// Whether the try's window is the one the user's keys go to: without that, what a page
/// says about its focus says nothing about the host.
#[cfg(windows)]
fn foreground(window: &gpui::WindowHandle<Smoke>, cx: &mut gpui::AsyncApp) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let ours = window.update(cx, |_, window, _| {
        match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => 0,
        }
    });
    // SAFETY: asks Windows which window is in front.
    let front = unsafe { GetForegroundWindow() }.0 as isize;
    ours.is_ok_and(|ours| ours != 0 && ours == front)
}

/// `--memory old|new`: which path the envelopes go by.
#[cfg(any(target_os = "linux", windows))]
fn memory_path() -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != "--memory").skip(1);
    match args.next().as_deref() {
        None => None,
        Some(p @ ("old" | "new")) => Some(p.to_string()),
        Some(other) => fail(format!("--memory takes old or new, not {other}")),
    }
}

/// Envelope `k` of `--memory`: an event no handler takes, with a body of [`MEMORY_PAD`]
/// characters that no other envelope has, as a chat's updates differ.
#[cfg(any(target_os = "linux", windows))]
fn big_envelope(k: u32) -> String {
    let mut pad = format!("{k:08}:");
    let mut x = k.wrapping_mul(2_654_435_761) | 1;
    while pad.len() < MEMORY_PAD {
        // xorshift: letters that differ from one envelope to the next all along the body.
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        pad.push(char::from(b'a' + (x % 26) as u8));
    }
    let raw = format!(r#"{{"v":1,"t":"probe.load","b":{{"pad":"{pad}"}}}}"#);
    match s1_bridge::envelope::parse(&raw) {
        Ok(env) => env.to_page_script(),
        Err(e) => fail(format!("envelope {k}: {e:?}")),
    }
}

/// The processes under `pid` (its children, theirs, and so on), from `(pid, parent, name)` of
/// every process: a sandbox or the engine's own browser process may stand between.
#[cfg(any(target_os = "linux", windows))]
fn descendants(procs: &[(u32, u32, String)], pid: u32) -> Vec<u32> {
    let mut under = vec![pid];
    let mut i = 0;
    while let Some(&p) = under.get(i) {
        for c in procs {
            // A process is its own parent at the root of some systems' trees (pid 0).
            if c.1 == p && c.0 != p && !under.contains(&c.0) {
                under.push(c.0);
            }
        }
        i += 1;
    }
    under.remove(0);
    under
}

/// The engine's page process, whose memory [`web_memory`] reads (in KB, by name).
#[cfg(target_os = "linux")]
const PAGE_PROCESS: &str = "WebKitWebProcess";
#[cfg(windows)]
const PAGE_PROCESS: &str = "WebView2 renderer";
/// Where the first line of `--memory` stands: on Windows a second line says the memory after
/// a full garbage collection.
#[cfg(target_os = "linux")]
const BEFORE_GC: &str = "";
#[cfg(windows)]
const BEFORE_GC: &str = " before a full collection,";

/// The resident memory of the WebKitWebProcess processes under `pid` (its children, and theirs:
/// a sandbox may stand between), from `/proc/<pid>/status`. None when there is none.
#[cfg(target_os = "linux")]
fn web_memory(pid: u32) -> Option<Vec<(&'static str, u64)>> {
    web_rss_kb(pid).map(|kb| vec![("RSS", kb)])
}

#[cfg(target_os = "linux")]
fn web_rss_kb(pid: u32) -> Option<u64> {
    // (pid, parent, name) of every process, from `/proc/<pid>/stat`: "pid (name) state ppid".
    let procs: Vec<(u32, u32, String)> = std::fs::read_dir("/proc")
        .ok()?
        .flatten()
        .filter_map(|e| {
            let stat = std::fs::read_to_string(e.path().join("stat")).ok()?;
            let (head, rest) = stat.split_once(" (")?;
            let (name, rest) = rest.rsplit_once(") ")?;
            let ppid = rest.split_whitespace().nth(1)?.parse().ok()?;
            Some((head.parse().ok()?, ppid, name.to_string()))
        })
        .collect();
    let under = descendants(&procs, pid);
    // The kernel keeps 15 characters of a name: "WebKitWebProces".
    let web: Vec<u32> = procs
        .iter()
        .filter(|c| under.contains(&c.0) && c.2.starts_with("WebKitWebProc"))
        .map(|c| c.0)
        .collect();
    if web.is_empty() {
        return None;
    }
    let mut kb = 0;
    for p in web {
        let status = std::fs::read_to_string(format!("/proc/{p}/status")).ok()?;
        let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
        kb += line.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    }
    Some(kb)
}

/// The working set and private bytes of the WebView2 renderers under `pid`: the
/// `msedgewebview2.exe` processes among its descendants (the browser process is its child, the
/// renderers are the browser's) whose command line has `--type=renderer`. None when there is
/// none.
#[cfg(windows)]
fn web_memory(pid: u32) -> Option<Vec<(&'static str, u64)>> {
    let (working, private) = renderer_memory_kb(pid)?;
    Some(vec![("working set", working), ("private bytes", private)])
}

#[cfg(windows)]
fn renderer_memory_kb(pid: u32) -> Option<(u64, u64)> {
    use windows::Wdk::System::Threading::{
        NtQueryInformationProcess, ProcessCommandLineInformation,
    };
    use windows::Win32::Foundation::{CloseHandle, UNICODE_STRING};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    // (pid, parent, exe name) of every process.
    let mut procs: Vec<(u32, u32, String)> = Vec::new();
    // SAFETY: a snapshot of the processes, read with an entry whose size is set, then closed.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let len = e
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            procs.push((e.th32ProcessID, e.th32ParentProcessID, name));
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    let under = descendants(&procs, pid);
    let mut found = None;
    for (p, _, name) in &procs {
        if !under.contains(p) || !name.eq_ignore_ascii_case("msedgewebview2.exe") {
            continue;
        }
        // SAFETY: the process is opened to read its command line and memory counters, into
        // buffers of the sizes given, and closed.
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *p) else {
                continue;
            };
            let mut len = 0u32;
            let _ = NtQueryInformationProcess(
                h,
                ProcessCommandLineInformation,
                std::ptr::null_mut(),
                0,
                &mut len,
            );
            // u64s: the UNICODE_STRING at its head is aligned.
            let mut buf = vec![0u64; (len as usize).div_ceil(8).max(4)];
            let read = NtQueryInformationProcess(
                h,
                ProcessCommandLineInformation,
                buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32,
                &mut len,
            );
            let renderer = read.is_ok() && {
                let line = &*buf.as_ptr().cast::<UNICODE_STRING>();
                let text = std::slice::from_raw_parts(line.Buffer.0, usize::from(line.Length) / 2);
                String::from_utf16_lossy(text).contains("--type=renderer")
            };
            let mut counters = PROCESS_MEMORY_COUNTERS_EX {
                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                ..Default::default()
            };
            let counted = renderer
                && GetProcessMemoryInfo(
                    h,
                    (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
                    counters.cb,
                )
                .is_ok();
            let _ = CloseHandle(h);
            if counted {
                let (w, v) = found.unwrap_or((0, 0));
                found = Some((
                    w + counters.WorkingSetSize as u64 / 1024,
                    v + counters.PrivateUsage as u64 / 1024,
                ));
            }
        }
    }
    found
}

/// WebView2: the shown page's script heap in use after a full garbage collection, in KB
/// (`Island::heap_after_gc_for_test`).
#[cfg(windows)]
async fn heap_kb(window: &gpui::WindowHandle<Smoke>, cx: &mut gpui::AsyncApp) -> u64 {
    let (tx, rx) = std::sync::mpsc::channel();
    let asked = window.update(cx, |smoke, _, _| {
        smoke.pages[smoke.shown]
            .island
            .heap_after_gc_for_test(move |heap| drop(tx.send(heap)));
    });
    if asked.is_err() {
        fail("the window is gone");
    }
    let since = Instant::now();
    let json = loop {
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
        match rx.try_recv() {
            Ok(Ok(json)) => break json,
            Ok(Err(e)) => fail(format!("no script heap: {e}")),
            Err(_) if since.elapsed() > Duration::from_secs(20) => fail("no script heap in time"),
            Err(_) => {}
        }
    };
    used_kb(&json).unwrap_or_else(|| fail(format!("no usedSize in {json}")))
}

/// `usedSize` of the DevTools protocol's `Runtime.getHeapUsage` result
/// (`{"usedSize":123,"totalSize":456}`, in bytes), in KB.
#[cfg(any(target_os = "linux", windows))]
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn used_kb(json: &str) -> Option<u64> {
    let rest = json.split("\"usedSize\":").nth(1)?;
    let number = rest
        .trim_start()
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()?;
    let bytes: f64 = number.parse().ok()?;
    Some((bytes / 1024.0) as u64)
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
            let rounds = if swap { 2 } else { 1 };
            // The first island takes file drops when asked to (`--drop`).
            let drops = FileDrops::default();
            let dropping = std::env::args().any(|a| a == "--drop");
            #[cfg(target_os = "macos")]
            let late = std::env::args().any(|a| a == "--late-start");
            #[cfg(target_os = "macos")]
            let never = std::env::args().any(|a| a == "--never-start");
            #[cfg(target_os = "macos")]
            if late || never {
                fa_island_host::mac::never_start_for_test();
            }
            for (round, kind) in KINDS.into_iter().enumerate().take(rounds) {
                let spec = match round {
                    0 if dropping => spec(round).with_file_drops(&drops),
                    _ => spec(round),
                };
                let inbox = Inbox::default();
                // Inside a window update, as a window creates its islands. On Windows and
                // Linux the web view itself comes a moment later.
                let made = window.update(cx, |smoke, window, cx| {
                    let island = Island::create(spec, inbox.clone(), window, cx)?;
                    smoke.pages.push(Page {
                        island,
                        inbox,
                        session: Session::new(
                            Policy::new(kind, &["probe"], false),
                            Platform::current(),
                        ),
                    });
                    smoke.shown = smoke.pages.len() - 1;
                    cx.notify();
                    anyhow::Ok(())
                });
                match made {
                    Ok(Ok(())) => println!("island created"),
                    Ok(Err(e)) => fail(format!("no island: {e}")),
                    Err(_) => fail("the window is gone"),
                }
                // An island whose page never starts says nothing: the host must give it up.
                #[cfg(target_os = "macos")]
                if (never || late) && round == 0 {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await;
                        if let Some(pump) = &pump {
                            pump.draw();
                        }
                        let state = window.update(cx, |smoke, _, _| {
                            let island = &smoke.pages[0].island;
                            (island.gave_up(), island.restarts())
                        });
                        match state {
                            Ok((true, n)) => {
                                println!("gave up, loaded again {n} times");
                                break;
                            }
                            Ok((false, _)) => {}
                            Err(_) => fail("the window is gone"),
                        }
                        if started.elapsed() > LIMIT {
                            fail("the host did not give the page up in time");
                        }
                    }
                    if never {
                        std::process::exit(0);
                    }
                    // As a window does with an island the host gave up: a new one in its
                    // place (the old web view goes with its island).
                    let inbox = Inbox::default();
                    let made = window.update(cx, |smoke, window, cx| {
                        let island = Island::create(crate::spec(0), inbox.clone(), window, cx)?;
                        smoke.pages[0] = Page {
                            island,
                            inbox,
                            session: Session::new(
                                Policy::new(kind, &["probe"], false),
                                Platform::current(),
                            ),
                        };
                        cx.notify();
                        anyhow::Ok(())
                    });
                    match made {
                        Ok(Ok(())) => println!("made anew"),
                        Ok(Err(e)) => fail(format!("no island anew: {e}")),
                        Err(_) => fail("the window is gone"),
                    }
                }
                if std::env::args().any(|a| a == "--close-early") {
                    // The window and the island that is still starting are torn down by
                    // GPUI; whoever runs this gives it a time limit.
                    println!("closing with an island still starting");
                    cx.update(|cx| cx.quit());
                    return;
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
                // The page must be as wide as its slot (the window is 480 px wide): a web view
                // that keeps the size it was created with draws a page 1 px wide.
                let (tx, rx) = std::sync::mpsc::channel::<String>();
                let asked = Instant::now();
                let width = loop {
                    let tx = tx.clone();
                    let read = window.update(cx, |smoke, _, _| {
                        smoke.pages[round]
                            .island
                            .read("innerWidth", move |v| drop(tx.send(v)));
                    });
                    if read.is_err() {
                        fail("the window is gone");
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(200))
                        .await;
                    #[cfg(target_os = "macos")]
                    if let Some(pump) = &pump {
                        pump.draw();
                    }
                    let last = rx
                        .try_iter()
                        .last()
                        .and_then(|v| v.trim().parse::<f64>().ok());
                    match last {
                        Some(w) if w >= 400.0 => break w,
                        last if asked.elapsed() > Duration::from_secs(5) => {
                            fail(format!("the page is {last:?} px wide in a 480 px slot"))
                        }
                        _ => {}
                    }
                };
                println!("page width {width}");
                if round == 1 {
                    println!("swapped");
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                }
            }
            // The first island comes back into the layout and must draw again. Where the
            // window is shown, the page has to get an animation frame after its return.
            if swap && !HIDDEN {
                let back = window.update(cx, |smoke, _, cx| {
                    smoke.shown = 0;
                    smoke.frames.clear();
                    smoke.pages[0].island.post("window.frame()");
                    cx.notify();
                });
                if back.is_err() {
                    fail("the window is gone");
                }
                let asked = Instant::now();
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    let framed = window.update(cx, |smoke, _, _| {
                        smoke.drain();
                        smoke.frames.contains(&0)
                    });
                    match framed {
                        Ok(true) => break,
                        Ok(false) => {}
                        Err(_) => fail("the window is gone"),
                    }
                    if asked.elapsed() > Duration::from_secs(10) {
                        fail("the island that came back got no animation frame");
                    }
                }
                println!("back, with a frame");
                cx.background_executor().timer(Duration::from_secs(2)).await;
                // And it must still be as wide as its slot: a web view that was hidden and
                // shown again must not fall back to the size it was created with.
                let (tx, rx) = std::sync::mpsc::channel::<String>();
                let read = window.update(cx, |smoke, _, _| {
                    smoke.pages[0]
                        .island
                        .read("innerWidth", move |v| drop(tx.send(v)));
                });
                if read.is_err() {
                    fail("the window is gone");
                }
                let asked = Instant::now();
                let width = loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    match rx.try_recv() {
                        Ok(v) => break v.trim().parse::<f64>().unwrap_or(0.0),
                        Err(_) if asked.elapsed() > Duration::from_secs(5) => {
                            fail("the island that came back did not answer")
                        }
                        Err(_) => {}
                    }
                };
                if width < 400.0 {
                    fail(format!(
                        "the island that came back is {width} px wide in a 480 px slot"
                    ));
                }
                println!("back, page width {width}");
            }
            // A page that has been idle asks for one animation frame and must get it: a chat
            // page draws an arriving answer in one, long after its first frame.
            if std::env::args().any(|a| a == "--idle-frame") && !HIDDEN {
                for round in 0..3 {
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    let asked = window.update(cx, |smoke, _, _| {
                        smoke.frames.clear();
                        smoke.pages[0].island.post("window.frame()");
                    });
                    if asked.is_err() {
                        fail("the window is gone");
                    }
                    let since = Instant::now();
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await;
                        let framed = window.update(cx, |smoke, _, _| {
                            smoke.drain();
                            smoke.frames.contains(&0)
                        });
                        match framed {
                            Ok(true) => break,
                            Ok(false) => {}
                            Err(_) => fail("the window is gone"),
                        }
                        if since.elapsed() > Duration::from_secs(5) {
                            fail(format!("idle page, round {round}: no animation frame"));
                        }
                    }
                    println!("a frame after idling, {} ms", since.elapsed().as_millis());
                }
            }
            #[cfg(windows)]
            if std::env::args().any(|a| a == "--focus") {
                for (give, wanted, word) in [(true, "true", "in"), (false, "false", "out")] {
                    // Out: the window must say it has the keyboard back (`GetFocus`).
                    let asked = window.update(cx, |smoke, _, _| {
                        let island = &smoke.pages[smoke.shown].island;
                        if give {
                            island.focus();
                            true
                        } else {
                            island.unfocus()
                        }
                    });
                    match asked {
                        Err(_) => fail("the window is gone"),
                        Ok(false) => fail(format!(
                            "focus {word}: the window says it did not take the keyboard back; \
                             the window is the foreground one: {}",
                            foreground(&window, cx)
                        )),
                        Ok(true) => {}
                    }
                    let (tx, rx) = std::sync::mpsc::channel::<String>();
                    let since = Instant::now();
                    let mut last = None;
                    loop {
                        let tx = tx.clone();
                        let read = window.update(cx, |smoke, _, _| {
                            smoke.pages[smoke.shown]
                                .island
                                .read("document.hasFocus()", move |v| drop(tx.send(v)));
                        });
                        if read.is_err() {
                            fail("the window is gone");
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                        if let Some(v) = rx.try_iter().last() {
                            last = Some(v);
                        }
                        if last.as_deref().map(str::trim) == Some(wanted) {
                            break;
                        }
                        if since.elapsed() > Duration::from_secs(10) {
                            fail(format!(
                                "focus {word}: document.hasFocus() is {last:?}, wanted {wanted}; \
                                 the window is the foreground one: {}",
                                foreground(&window, cx)
                            ));
                        }
                    }
                    println!("focus {word}");
                }
            }
            if dropping {
                let file = std::env::temp_dir().join("fa island drop ç.txt");
                let took = window.update(cx, |smoke, _, _| {
                    let island = &smoke.pages[0].island;
                    (
                        island.drop_for_test(vec![], 5, 6),
                        island.drop_for_test(vec![file.clone()], 12, 34),
                    )
                });
                let Ok((no_files, files)) = took else {
                    fail("the window is gone");
                };
                let queued = drops.take();
                if no_files {
                    fail("a drop without files was taken from the page");
                }
                if cfg!(windows) {
                    if files || !queued.is_empty() {
                        fail(format!("file drops are bound on Windows: {queued:?}"));
                    }
                    println!("file drops are not bound on this system");
                } else {
                    let wanted = FileDrop {
                        paths: vec![file],
                        x: 12,
                        y: 34,
                    };
                    if !files || queued != [wanted] {
                        fail(format!(
                            "the file drop was not queued as dropped: {queued:?}"
                        ));
                    }
                    println!("dropped 1 file at 12,34; a drop without files is the page's");
                }
            }
            if std::env::args().any(|a| a == "--order") {
                let posted = window.update(cx, |smoke, _, _| {
                    let page = &mut smoke.pages[smoke.shown];
                    for k in 0..ORDER {
                        let ping = page.session.ping(Instant::now()).to_page_script();
                        // Every third one as a script that is no envelope's.
                        let script = if k % 3 == 2 {
                            format!("void 0;{ping}")
                        } else {
                            ping
                        };
                        page.island.post(&script);
                    }
                });
                if posted.is_err() {
                    fail("the window is gone");
                }
                let since = Instant::now();
                let pongs = loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    #[cfg(target_os = "macos")]
                    if let Some(pump) = &pump {
                        pump.draw();
                    }
                    match window.update(cx, |smoke, _, _| {
                        smoke.drain();
                        smoke.pongs.clone()
                    }) {
                        Ok(p) if p.len() >= ORDER as usize => break p,
                        Ok(p) if since.elapsed() > Duration::from_secs(10) => {
                            fail(format!("{} of {ORDER} pings answered in time", p.len()))
                        }
                        Ok(_) => {}
                        Err(_) => fail("the window is gone"),
                    }
                };
                if pongs != (1..=ORDER).collect::<Vec<_>>() {
                    fail(format!("the pings were answered out of order: {pongs:?}"));
                }
                println!("{ORDER} pings answered in their order");
            }
            #[cfg(any(target_os = "linux", windows))]
            if let Some(path) = memory_path() {
                let pid = std::process::id();
                let Some(before) = web_memory(pid) else {
                    fail(format!(
                        "no {PAGE_PROCESS} among this process's descendants"
                    ))
                };
                // WebView2: what the page's script heap holds once its garbage is collected;
                // the process's memory alone does not tell what is held from garbage not yet
                // collected.
                #[cfg(windows)]
                let heap_before = heap_kb(&window, cx).await;
                let mut answered = window
                    .update(cx, |smoke, _, _| smoke.pongs.len())
                    .unwrap_or_else(|_| fail("the window is gone"));
                // Windows: a second round on the same page, so that a growth that goes on is
                // told from one that stops.
                for round in 1..=MEMORY_ROUNDS {
                    let label = if round == 1 {
                        path.clone()
                    } else {
                        format!("{path}, round {round}")
                    };
                    for batch in 0..MEMORY_ENVELOPES / MEMORY_BATCH {
                        let posted = window.update(cx, |smoke, _, _| {
                            let page = &mut smoke.pages[smoke.shown];
                            for k in 0..MEMORY_BATCH {
                                let script = big_envelope(
                                    (round - 1) * MEMORY_ENVELOPES + batch * MEMORY_BATCH + k,
                                );
                                // The old path: a script that is no envelope's goes to wry as an
                                // envelope did before, one script text per envelope.
                                let script = if path == "old" {
                                    format!("void 0;{script}")
                                } else {
                                    script
                                };
                                page.island.post(&script);
                            }
                            // The page answers it after the batch: the batch was run.
                            page.island
                                .post(&page.session.ping(Instant::now()).to_page_script());
                        });
                        if posted.is_err() {
                            fail("the window is gone");
                        }
                        answered += 1;
                        let since = Instant::now();
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(16))
                                .await;
                            match window.update(cx, |smoke, _, _| {
                                smoke.drain();
                                smoke.pongs.len()
                            }) {
                                Ok(n) if n >= answered => break,
                                Ok(_) if since.elapsed() > Duration::from_secs(20) => {
                                    fail(format!(
                                        "batch {batch} of {MEMORY_BATCH} envelopes not run in time"
                                    ))
                                }
                                Ok(_) => {}
                                Err(_) => fail("the window is gone"),
                            }
                        }
                    }
                    // A moment for the page to give back what it no longer holds.
                    cx.background_executor().timer(Duration::from_secs(2)).await;
                    let Some(after) = web_memory(pid) else {
                        fail(format!("the {PAGE_PROCESS} is gone"))
                    };
                    let said: Vec<String> = before
                        .iter()
                        .zip(&after)
                        .map(|((name, b), (_, a))| {
                            format!(
                                "{name} {b} KB before, {a} KB after, {:+} KB",
                                *a as i64 - *b as i64
                            )
                        })
                        .collect();
                    println!(
                        "memory {label}: {MEMORY_ENVELOPES} envelopes of {} KB,{BEFORE_GC} \
                         {PAGE_PROCESS} {}",
                        MEMORY_PAD / 1000,
                        said.join("; ")
                    );
                    // WebView2: what the page and the renderer still hold once the page's
                    // garbage is collected; the line above has the garbage in it.
                    #[cfg(windows)]
                    {
                        let heap_after = heap_kb(&window, cx).await;
                        cx.background_executor().timer(Duration::from_secs(2)).await;
                        let Some(collected) = web_memory(pid) else {
                            fail(format!("the {PAGE_PROCESS} is gone"))
                        };
                        let said: Vec<String> = before
                            .iter()
                            .zip(&collected)
                            .map(|((name, b), (_, c))| {
                                format!("{name} {c} KB, {:+} KB", *c as i64 - *b as i64)
                            })
                            .collect();
                        println!(
                            "memory {label}: after a full collection, script heap {heap_before} \
                             KB before, {heap_after} KB after, {:+} KB; {PAGE_PROCESS} {}",
                            heap_after as i64 - heap_before as i64,
                            said.join("; ")
                        );
                    }
                }
            }
            if std::env::args().any(|a| a == "--picture") {
                let (tx, rx) = std::sync::mpsc::channel();
                let asked = window.update(cx, |smoke, _, _| {
                    smoke.pages[smoke.shown]
                        .island
                        .snapshot(move |picture| drop(tx.send(picture)));
                });
                if asked.is_err() {
                    fail("the window is gone");
                }
                let since = Instant::now();
                let png = loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(16))
                        .await;
                    #[cfg(target_os = "macos")]
                    if let Some(pump) = &pump {
                        pump.draw();
                    }
                    match rx.try_recv() {
                        Ok(Ok(png)) => break png,
                        Ok(Err(e)) => fail(format!("no picture: {e}")),
                        Err(_) if since.elapsed() > Duration::from_secs(10) => {
                            fail("no picture in time")
                        }
                        Err(_) => {}
                    }
                };
                // A PNG's size is in its first chunk: width at byte 16, height at 20.
                let side = |at: usize| {
                    png.get(at..at + 4)
                        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                };
                if !png.starts_with(b"\x89PNG\r\n\x1a\n") || side(16) < 480 || side(20) == 0 {
                    fail(format!(
                        "the picture is no PNG of the island: {} bytes, {} x {}",
                        png.len(),
                        side(16),
                        side(20)
                    ));
                }
                println!("picture {} x {}, {} bytes", side(16), side(20), png.len());
            }
            println!("done in {} ms", started.elapsed().as_millis());
            if std::env::args().any(|a| a == "--quit") {
                // The window and its islands are torn down by GPUI, in its order.
                cx.update(|cx| cx.quit());
                return;
            }
            std::process::exit(0);
        })
        .detach();
    });
}

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    use super::{MEMORY_PAD, big_envelope, descendants, used_kb};

    /// The processes under one are its children and theirs, not its parent, a sibling or a
    /// process that names itself as its parent.
    #[test]
    fn the_processes_under_one_are_its_descendants_only() {
        let procs: Vec<(u32, u32, String)> = [
            (1, 0, "init"),
            (10, 1, "smoke"),
            (11, 10, "browser"),
            (12, 11, "renderer"),
            (13, 11, "gpu"),
            (14, 10, "bwrap"),
            (15, 14, "WebKitWebProcess"),
            (20, 1, "sibling"),
            (21, 20, "renderer"),
            (0, 0, "idle"),
        ]
        .into_iter()
        .map(|(p, parent, name)| (p, parent, name.to_string()))
        .collect();
        let mut under = descendants(&procs, 10);
        under.sort_unstable();
        assert_eq!(under, [11, 12, 13, 14, 15]);
        assert!(descendants(&procs, 12).is_empty());
        assert!(!descendants(&procs, 0).contains(&0));
    }

    /// Each envelope of `--memory` is a script the host takes for an envelope's, with a body of
    /// at least [`MEMORY_PAD`] characters, and no two are alike.
    #[test]
    fn the_memory_envelopes_are_envelopes_each_unlike_the_others() {
        let all: Vec<String> = (0..50).map(big_envelope).collect();
        for script in &all {
            let json = s1_bridge::envelope::page_json(script).expect("an envelope's script");
            assert!(json.len() > MEMORY_PAD, "{}", json.len());
        }
        let mut seen = all.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), all.len());
        // Unlike all along the body, not only in the number at its head.
        assert_ne!(all[1][100..], all[2][100..]);
    }

    /// The heap in use is read from the DevTools protocol's answer, in KB; an answer without it
    /// is none.
    #[test]
    fn the_heap_in_use_is_read_from_the_devtools_answer() {
        assert_eq!(
            used_kb(r#"{"usedSize":612352,"totalSize":1048576}"#),
            Some(598)
        );
        assert_eq!(used_kb(r#"{"totalSize":1, "usedSize": 2048.0}"#), Some(2));
        assert_eq!(used_kb(r#"{"totalSize":1}"#), None);
        assert_eq!(used_kb(""), None);
    }
}
