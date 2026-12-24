//! The hub's Chromium: started headless with `--remote-debugging-pipe` and a throwaway profile
//! directory; each chat gets its own in-memory browser context (`Target.createBrowserContext`), so
//! the user's own browser session, cookies and sign-ins are never there (owner decision, plan/13).

use crate::cdp::{Cdp, CdpError, Event};
use crate::outline::{self, Outline};
use base64::Engine as _;
use serde_json::{Value, json};
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How long Chrome may take to answer its first command.
pub const LAUNCH_TIMEOUT: Duration = Duration::from_secs(120);

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Finds a Chromium to drive: `FAUSTIAN_CHROME`, then the usual Chrome, Edge and Chromium places.
pub fn find_chrome() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("FAUSTIAN_CHROME") {
        return Some(PathBuf::from(p));
    }
    let fixed = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
    ];
    if let Some(p) = fixed.iter().map(PathBuf::from).find(|p| p.exists()) {
        return Some(p);
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for name in [
            "google-chrome",
            "google-chrome-stable",
            "chromium",
            "chromium-browser",
            "microsoft-edge",
        ] {
            let p = dir.join(name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

pub struct Browser {
    child: Child,
    pub cdp: Arc<Cdp>,
    profile: PathBuf,
}

impl Browser {
    /// Starts `chrome` headless. Nothing is shown on screen and no port is opened: the only way in
    /// is the pipe this process holds.
    pub fn launch(chrome: &Path) -> Result<Browser> {
        let profile = std::env::temp_dir().join(format!(
            "faustian-s7-{}-{}",
            std::process::id(),
            rand_seed()
        ));
        fs::create_dir_all(&profile)?;
        // Our end writes to Chrome's fd 3; Chrome writes to fd 4, our end reads it.
        let (to_chrome_r, to_chrome_w) = std::io::pipe()?;
        let (from_chrome_r, from_chrome_w) = std::io::pipe()?;
        let (r3, w4) = (to_chrome_r.as_raw_fd(), from_chrome_w.as_raw_fd());
        let mut cmd = Command::new(chrome);
        cmd.args([
            "--headless",
            "--remote-debugging-pipe",
            "--no-first-run",
            "--no-default-browser-check",
            "--use-mock-keychain",
            "--password-store=basic",
            "--disable-sync",
            "--disable-extensions",
            "--mute-audio",
            "--hide-scrollbars",
            "--window-size=1280,800",
        ])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        // SAFETY: between fork and exec only async-signal-safe calls (dup2) are made.
        unsafe {
            cmd.pre_exec(move || {
                // The pipe ends may already be fd 3 or 4 (then a plain dup2 would overwrite one,
                // or be a no-op that keeps close-on-exec). Move both above 10 first, then onto 3
                // and 4; dup2 clears close-on-exec on the new descriptors, so Chrome keeps them.
                let a = libc::fcntl(r3, libc::F_DUPFD_CLOEXEC, 10);
                let b = libc::fcntl(w4, libc::F_DUPFD_CLOEXEC, 10);
                if a < 0 || b < 0 || libc::dup2(a, 3) < 0 || libc::dup2(b, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        drop(to_chrome_r);
        drop(from_chrome_w);
        let cdp = Cdp::new(from_chrome_r, to_chrome_w);
        let b = Browser {
            child,
            cdp,
            profile,
        };
        b.cdp
            .call_within(None, "Browser.getVersion", json!({}), LAUNCH_TIMEOUT)?;
        Ok(b)
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn version(&self) -> Result<String> {
        let v = self.cdp.call(None, "Browser.getVersion", json!({}))?;
        Ok(v["product"].as_str().unwrap_or("?").to_string())
    }

    /// A page in a browser context of its own (one per chat in the hub).
    pub fn new_page(&self) -> Result<Page> {
        let ctx = self.cdp.call(
            None,
            "Target.createBrowserContext",
            json!({ "disposeOnDetach": true }),
        )?;
        let ctx = ctx["browserContextId"]
            .as_str()
            .ok_or("no context")?
            .to_string();
        let t = self.cdp.call(
            None,
            "Target.createTarget",
            json!({ "url": "about:blank", "browserContextId": ctx }),
        )?;
        let target = t["targetId"].as_str().ok_or("no target")?.to_string();
        let a = self.cdp.call(
            None,
            "Target.attachToTarget",
            json!({ "targetId": target, "flatten": true }),
        )?;
        let session = a["sessionId"].as_str().ok_or("no session")?.to_string();
        let p = Page {
            cdp: Arc::clone(&self.cdp),
            session,
            target,
            context: ctx,
            read_in: Mutex::new(None),
        };
        for m in [
            "Page.enable",
            "DOM.enable",
            "Accessibility.enable",
            "Runtime.enable",
        ] {
            p.call(m, json!({}))?;
        }
        Ok(p)
    }

    /// Resident memory of Chrome and all its helper processes, in KiB (from `ps`).
    pub fn rss_kib(&self) -> u64 {
        tree_rss_kib(self.child.id())
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.cdp.call(None, "Browser.close", json!({}));
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.profile);
    }
}

fn rand_seed() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn tree_rss_kib(root: u32) -> u64 {
    let Ok(out) = Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,rss="])
        .output()
    else {
        return 0;
    };
    let rows: Vec<(u32, u32, u64)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace().map(|x| x.parse::<u64>().ok());
            Some((it.next()?? as u32, it.next()?? as u32, it.next()??))
        })
        .collect();
    let mut set = vec![root];
    let mut total = 0;
    let mut i = 0;
    while i < set.len() {
        let p = set[i];
        for &(pid, ppid, rss) in &rows {
            if pid == p {
                total += rss;
            }
            if ppid == p && !set.contains(&pid) {
                set.push(pid);
            }
        }
        i += 1;
    }
    total
}

pub struct Page {
    cdp: Arc<Cdp>,
    pub session: String,
    pub target: String,
    /// The page's own browser context (cookies, storage), disposed with the page.
    context: String,
    /// The main frame's loader (document) the last outline was read from. Refs are DOM node ids,
    /// which Chrome may hand out again in the next document, so a ref is only good in this one.
    read_in: Mutex<Option<String>>,
}

impl Drop for Page {
    /// Closes the tab and throws its browser context away, so a chat's pages and cookies don't
    /// outlive it inside a long-running browser.
    fn drop(&mut self) {
        let _ = self.cdp.call(
            None,
            "Target.closeTarget",
            json!({ "targetId": self.target }),
        );
        let _ = self.cdp.call(
            None,
            "Target.disposeBrowserContext",
            json!({ "browserContextId": self.context }),
        );
    }
}

/// Where a click landed, in CSS pixels of the page's viewport.
#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Page {
    pub fn call(&self, method: &str, params: Value) -> std::result::Result<Value, CdpError> {
        self.cdp.call(Some(&self.session), method, params)
    }

    pub fn events(&self, method: &str) -> Receiver<Event> {
        self.cdp.subscribe(method, Some(&self.session))
    }

    /// Goes to `url` and waits for its load event (or `timeout`).
    pub fn navigate(&self, url: &str, timeout: Duration) -> Result<()> {
        let load = self.events("Page.loadEventFired");
        let r = self.call("Page.navigate", json!({ "url": url }))?;
        if let Some(e) = r["errorText"].as_str() {
            return Err(format!("could not open {url}: {e}").into());
        }
        load.recv_timeout(timeout)
            .map_err(|_| format!("{url}: no load event in {timeout:?}"))?;
        Ok(())
    }

    /// `read_page`, mode outline.
    pub fn outline(&self) -> Result<Outline> {
        let loader = self.loader()?;
        let t = self.call("Accessibility.getFullAXTree", json!({}))?;
        *self.read_in.lock().unwrap() = Some(loader);
        let nodes = t["nodes"].as_array().ok_or("no nodes")?;
        Ok(outline::build(nodes))
    }

    /// `read_page`, mode text.
    pub fn text(&self) -> Result<String> {
        let r = self.call(
            "Runtime.evaluate",
            json!({ "expression": "document.body ? document.body.innerText : ''", "returnByValue": true }),
        )?;
        Ok(r["result"]["value"].as_str().unwrap_or("").to_string())
    }

    fn loader(&self) -> Result<String> {
        let t = self.call("Page.getFrameTree", json!({}))?;
        Ok(t["frameTree"]["frame"]["loaderId"]
            .as_str()
            .unwrap_or("")
            .to_string())
    }

    pub fn url(&self) -> Result<String> {
        let r = self.call(
            "Runtime.evaluate",
            json!({ "expression": "location.href", "returnByValue": true }),
        )?;
        Ok(r["result"]["value"].as_str().unwrap_or("").to_string())
    }

    /// `click_element` by ref: scrolls the node into view, then a real mouse press and release at
    /// the middle of its first box, as a user's click would be (events go through hit testing).
    pub fn click(&self, r: &str) -> Result<Point> {
        let id = outline::parse_ref(r).ok_or_else(|| format!("not a ref: {r}"))?;
        let stale = |e: CdpError| -> Box<dyn std::error::Error + Send + Sync> {
            format!("ref {r} is no longer on the page; read it again ({e})").into()
        };
        let gone = || -> Box<dyn std::error::Error + Send + Sync> {
            format!("ref {r} is no longer on the page; read it again").into()
        };
        if self.read_in.lock().unwrap().as_deref() != Some(self.loader()?.as_str()) {
            return Err(gone());
        }
        let obj = self
            .call("DOM.resolveNode", json!({ "backendNodeId": id }))
            .map_err(stale)?;
        let attached = self
            .call(
                "Runtime.callFunctionOn",
                json!({ "objectId": obj["object"]["objectId"], "returnByValue": true,
                        "functionDeclaration": "function(){return this.isConnected}" }),
            )
            .map_err(stale)?;
        if attached["result"]["value"] != json!(true) {
            return Err(gone());
        }
        self.call("DOM.scrollIntoViewIfNeeded", json!({ "backendNodeId": id }))
            .map_err(stale)?;
        let q = self
            .call("DOM.getContentQuads", json!({ "backendNodeId": id }))
            .map_err(stale)?;
        let quad = q["quads"][0]
            .as_array()
            .filter(|a| a.len() == 8)
            .ok_or_else(|| format!("ref {r} has no box on screen (hidden?)"))?;
        let c: Vec<f64> = quad.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect();
        let pt = Point {
            x: (c[0] + c[2] + c[4] + c[6]) / 4.0,
            y: (c[1] + c[3] + c[5] + c[7]) / 4.0,
        };
        self.call(
            "Input.dispatchMouseEvent",
            json!({ "type": "mouseMoved", "x": pt.x, "y": pt.y }),
        )?;
        for kind in ["mousePressed", "mouseReleased"] {
            self.call(
                "Input.dispatchMouseEvent",
                json!({ "type": kind, "x": pt.x, "y": pt.y, "button": "left", "clickCount": 1 }),
            )?;
        }
        Ok(pt)
    }

    /// `screenshot_page`: a JPEG of what the page shows now.
    pub fn screenshot(&self) -> Result<Vec<u8>> {
        let r = self.call(
            "Page.captureScreenshot",
            json!({ "format": "jpeg", "quality": 80 }),
        )?;
        let b = r["data"].as_str().ok_or("no data")?;
        Ok(base64::engine::general_purpose::STANDARD.decode(b)?)
    }

    /// Starts the frame stream for the preview: every frame Chrome paints arrives as a JPEG and is
    /// handed to `sink` (the hub would send it to the app). Stops when the returned handle drops.
    pub fn screencast(
        &self,
        max_w: u32,
        max_h: u32,
        mut sink: impl FnMut(Frame) + Send + 'static,
    ) -> Result<Screencast> {
        let frames = self.events("Page.screencastFrame");
        let stop = Arc::new(AtomicBool::new(false));
        let (cdp, session, stop2) = (
            Arc::clone(&self.cdp),
            self.session.clone(),
            Arc::clone(&stop),
        );
        // The stream's clock: every frame's `at` and `received` use this base, and so can callers.
        let start = Instant::now();
        let worker = thread::spawn(move || {
            while !stop2.load(Ordering::Relaxed) {
                let Ok(ev) = frames.recv_timeout(Duration::from_millis(100)) else {
                    continue;
                };
                let p = &ev.params;
                // Chrome sends the next frame only after the ack.
                let _ = cdp.call(
                    Some(&session),
                    "Page.screencastFrameAck",
                    json!({ "sessionId": p["sessionId"] }),
                );
                let Some(data) = p["data"].as_str() else {
                    continue;
                };
                let Ok(jpeg) = base64::engine::general_purpose::STANDARD.decode(data) else {
                    continue;
                };
                let received = Instant::now();
                sink(Frame {
                    jpeg,
                    at: received - start,
                    received,
                    chrome_ts: p["metadata"]["timestamp"].as_f64().unwrap_or(0.0),
                });
            }
        });
        self.call(
            "Page.startScreencast",
            json!({ "format": "jpeg", "quality": 70, "maxWidth": max_w, "maxHeight": max_h, "everyNthFrame": 1 }),
        )?;
        Ok(Screencast {
            start,
            page_cdp: Arc::clone(&self.cdp),
            session: self.session.clone(),
            stop,
            worker: Some(worker),
        })
    }
}

/// One painted frame of the preview stream.
pub struct Frame {
    pub jpeg: Vec<u8>,
    /// When it reached us, from [`Screencast::start`].
    pub at: Duration,
    /// When it reached us (compare with marks taken by the caller).
    pub received: Instant,
    /// Chrome's own paint time (seconds since the epoch).
    pub chrome_ts: f64,
}

pub struct Screencast {
    /// The base of every frame's `at`.
    pub start: Instant,
    page_cdp: Arc<Cdp>,
    session: String,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Screencast {
    fn drop(&mut self) {
        let _ = self
            .page_cdp
            .call(Some(&self.session), "Page.stopScreencast", json!({}));
        self.stop.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
