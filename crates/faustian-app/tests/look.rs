//! What the window looks like, without showing it: the app opens hidden (test driver,
//! `t01-driver`, as in `tests/focus.rs`) against the real hub and faustiand's stand-in agent;
//! the driver's `window.render` draws the window's own frame offscreen (GPUI's scene: the native
//! top bar), and `island.snapshot` takes WKWebView's own picture of each island; neither is a
//! screen capture or needs a permission. Each look is put together from the frame with the shell
//! page and the chat island laid over it at the places the shell gave them:
//! - `0-first-run.png`: a new root, its account not signed in: the first screen says how;
//! - before that, on a computer without what an agent runs on (a scratch home, an empty
//!   adapters folder, `FAUSTIAN_TEST_PROGRAM_DIRS` standing for the whole program search, no
//!   stand-in agent), the first screen says what to install, in order, each with its command:
//!   `0-setup-node.png` (nothing installed), `0-setup-adapter.png` (Node.js installed),
//!   `0-setup-claude.png` (only `claude` missing); once that is installed too and the window is
//!   active again, it says how to sign in;
//! - with two signed-in accounts, the work folder a repository on `main`:
//!   - `1-empty.png`: the shell before any chat: design/'s one empty state;
//!   - `2-chat.png`: a chat opened with the defaults and answered, in the shell's middle column;
//!   - `2-changes.png`: the chat's edit of a file in its folder, in the right panel's
//!     "Değişen dosyalar" by its path within that folder;
//!   - `2-subagent.png`: a subagent the chat ran, in the right panel's "Alt ajanlar" and in the
//!     chat;
//!   - `3-new-agent.png`: the new agent dialog as design/ draws it, on the folder the chat works
//!     in (the hub's card of it in "Proje"): the task, the fields, the four worktree cards, what
//!     it will use;
//!   - `3-new-agent-accounts.png`: its "Hesap" list open: "Otomatik", then each account with
//!     its bars and what it says;
//!   - `4-handover.png`: the chat header's "Devret": the shell's account menu (handover.js),
//!     the other account to pick;
//!   - `5-limit.png`: the chat at its usage limit ("Limit doldu", "Başka hesapla");
//!   - `6-limit-handover.png`: the list's "Başka hesapla": the account menu by that button;
//!   - `7-team.png`: a team chat whose agent started a helper, its header's "Konuşabilir: N ajan"
//!     (the helper and the other chats in its folder);
//!   - `8-history.png`: the history after a turn that spent: the period's figures by account.
//!   - `9-projects-hub.png`: the rail's "Projeler" with the project the hub read from the app's
//!     folder (faustiand's fixture): its phase, its items, the two it could not read;
//!   - `9-projects.png`: the same view with the design's sample (`common::PROJECTS`): the
//!     phases and views, every status, the items' table, the picked one's details.
//! - every place of the rail in turn, each its own page with the chat island hidden but on
//!   Ajanlar, a chat having edited a file and asking a permission:
//!   - `10-pending.png`: Bekleyenler with the chat's question;
//!   - `11-review.png`: İnceleme with the chat's changed file;
//!   - `12-accounts.png`: Hesaplar with the two accounts;
//!   - `13-settings.png`: Ayarlar.
//!
//! The pictures go to `FAUSTIAN_LOOK_DIR` when it is set (to look at them); only then is each
//! look put together, which is most of a run's time in a debug build (PNGs read, laid over each
//! other and written, unoptimised). Without it the parts go to the scratch folder and are only
//! checked. The test checks that the top bar and each island drew something (not one flat
//! colour) and that the chat's place lies inside the shell page. The system's menu bar is
//! not the window's: what it holds is checked by `menu.items` (`tests/drive.rs`).

#![cfg(target_os = "macos")]

mod common;

use std::{
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread::JoinHandle,
    time::Duration,
};

use common::Scratch;
use image::{Rgba, RgbaImage, imageops};
use serde_json::{Value, json};
use t01_driver::client::{self, Client, Listener};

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

/// One run of the app under the driver, and the folder its pictures go to.
struct Look {
    app: Child,
    c: Client,
    lines: JoinHandle<Vec<String>>,
    dir: PathBuf,
    /// `FAUSTIAN_LOOK_DIR` is set: someone will look, so each look is put together.
    keep: bool,
    /// The shell page's width in CSS px.
    area_w: f64,
    area_h: f64,
}

impl Look {
    fn start(s: &Scratch, drv: &client::Scratch) -> Look {
        Look::start_with(s, drv, &[])
    }

    /// [`Look::start`] with more environment on top (the hub the app starts inherits it).
    fn start_with(s: &Scratch, drv: &client::Scratch, env: &[(&str, &std::ffi::OsStr)]) -> Look {
        drv.write_auth_file().unwrap();
        let listener = Listener::bind().unwrap();
        std::fs::create_dir_all(s.work()).unwrap();
        let kept = std::env::var_os("FAUSTIAN_LOOK_DIR").map(PathBuf::from);
        let keep = kept.is_some();
        let dir: PathBuf = kept.unwrap_or_else(|| s.dir.path().join("look"));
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
            // The test's own language, home and programs, whatever the machine has.
            .envs(s.own_env())
            .env("FAUSTIAN_TEST_ACP", ACP)
            .env_remove("FAUSTIAN_HUBD")
            .envs(env.iter().copied())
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
        let c = match listener.accept(drv, Duration::from_secs(30)) {
            Ok((c, _, _)) => c,
            Err(e) => {
                let _ = app.kill();
                let _ = app.wait();
                panic!("{e}; app said {:#?}", lines.join().unwrap());
            }
        };
        Look {
            app,
            c,
            lines,
            dir,
            keep,
            area_w: 0.0,
            area_h: 0.0,
        }
    }

    /// A driver call; one to the chat's page (named, or the one in front) once the chat is
    /// drawn: the driver answers a call to a chat not drawn at once ("hidden"), and the window
    /// draws it a moment later (just started, or shown again after another place of the rail).
    fn call(&self, m: &str, p: Value) -> Result<Value, String> {
        let page = matches!(
            m,
            "island.wait_for" | "island.eval" | "island.click" | "island.type" | "island.query"
        );
        if !(page && matches!(p["island"].as_str(), None | Some("chat"))) {
            return self.c.call(m, p, CALL).map_err(|f| format!("{m}: {f:?}"));
        }
        // Answered "hidden" all the same (the shell's next layout took its place away for a
        // moment), it is asked again once the chat is drawn: the driver ran nothing then.
        loop {
            self.shown()?;
            match self.c.call(m, p.clone(), CALL) {
                Err(f) if f.code == "hidden" => {}
                done => return done.map_err(|f| format!("{m}: {f:?}")),
            }
        }
    }

    /// Once the chat island is drawn; an error when it stays hidden.
    fn shown(&self) -> Result<(), String> {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < until {
            let hidden = self
                .c
                .call("island.hidden", json!({"island": "chat"}), CALL)
                .map_err(|f| format!("island.hidden: {f:?}"))?;
            if hidden != true {
                return Ok(());
            }
        }
        Err("the chat island stays hidden (20 s)".into())
    }

    /// Waits for app event `event` after event seq `after`; its data.
    fn event(&self, event: &str, after: u64) -> Result<Value, String> {
        let done = self.call(
            "wait_for",
            json!({"cond": {"event": event, "after": after}, "timeout_ms": 20000}),
        )?;
        Ok(done["event"]["data"].clone())
    }

    fn seq(&self) -> Result<u64, String> {
        Ok(self
            .call("events", json!({}))?
            .as_array()
            .and_then(|e| e.last())
            .and_then(|e| e["seq"].as_u64())
            .unwrap_or(0))
    }

    fn shell(&self, js: &str) -> Result<Value, String> {
        self.call("island.eval", json!({"island": "shell", "js": js}))
    }

    fn in_shell(&self, selector: &str, text: &str) -> Result<Value, String> {
        self.call(
            "island.wait_for",
            json!({"island": "shell", "selector": selector, "text": text, "timeout_ms": 20000}),
        )
        .map_err(|e| format!("shell {selector} {text:?}: {e}"))
    }

    /// Waits until the hub and the window are ready; reads the shell page's size.
    fn ready(&mut self) -> Result<Value, String> {
        let hub = self.event("hub_ready", 0)?;
        self.event("ready", 0)?;
        let area = self.shell(AREA_JS)?;
        self.area_w = area[0].as_f64().ok_or(format!("area {area}"))?;
        self.area_h = area[1].as_f64().unwrap_or(0.0);
        Ok(hub)
    }

    /// An island's picture, and what the driver said of it (the chat's place).
    fn snap(&self, island: &str, name: &str) -> Result<(RgbaImage, Value), String> {
        let path = self.dir.join(name);
        let got = self.call(
            "island.snapshot",
            json!({"island": island, "path": path, "timeout_ms": 20000}),
        )?;
        let img = image::open(&path).map_err(|e| format!("{path:?}: {e}"))?;
        Ok((img.to_rgba8(), got))
    }

    /// The window's own frame: its top bar drew the app's name and the accounts' buttons.
    fn frame(&self, name: &str) -> Result<RgbaImage, String> {
        let path = self.dir.join(name);
        self.call("window.render", json!({"path": path}))?;
        let img = image::open(&path)
            .map_err(|e| format!("{path:?}: {e}"))?
            .to_rgba8();
        let bar = (f64::from(TOP_BAR) * f64::from(img.width()) / self.area_w).round() as u32;
        let strip = imageops::crop_imm(&img, 0, 0, img.width(), bar).to_image();
        assert!(colours(&strip, 30) >= 8, "the top bar drew nothing");
        Ok(img)
    }

    /// The window as it is now: its frame, the shell and the chat (when one is shown) checked,
    /// and, when someone will look, saved together as `name` with the chat where the shell
    /// placed it.
    fn look(&self, name: &str) -> Result<(), String> {
        let stem = name.trim_end_matches(".png");
        let (shell, _) = self.snap("shell", &format!("{stem}-shell.png"))?;
        assert!(colours(&shell, 50) >= 20, "the shell page drew nothing");
        // No chat island (none open), or one with no place (hidden): the shell alone.
        let chat = match self.snap("chat", &format!("{stem}-chat.png")) {
            Ok((pic, got)) => got["place"]
                .as_array()
                .and_then(|p| p.iter().map(Value::as_f64).collect::<Option<Vec<_>>>())
                .map(|p| {
                    assert!(colours(&pic, 50) >= 10, "the chat page drew nothing");
                    (pic, [p[0], p[1], p[2], p[3]])
                }),
            Err(_) => None,
        };
        if let Some((_, [x, y, w, h])) = &chat {
            let (x, y, w, h) = (*x, *y, *w, *h);
            assert!(
                x > 0.0
                    && y >= 0.0
                    && w > 100.0
                    && h > 100.0
                    && x + w <= self.area_w + 1.0
                    && y + h <= self.area_h + 1.0,
                "the chat's place {:?} is not inside the shell page ({} x {})",
                [x, y, w, h],
                self.area_w,
                self.area_h
            );
        }
        let frame = self.frame(&format!("{stem}-frame.png"))?;
        if !self.keep {
            return Ok(());
        }
        window_look(
            &frame,
            &shell,
            self.area_w,
            chat.as_ref().map(|(pic, place)| (pic, *place)),
        )
        .save(self.dir.join(name))
        .map_err(|e| e.to_string())
    }

    /// Quits once `steps` went well (else kills the app); checks that it exited 0.
    fn end(mut self, steps: Result<(), String>) {
        let steps = steps.and_then(|()| {
            self.call("quit", json!({}))?;
            self.c
                .wait_closed(Duration::from_secs(10))
                .then_some(())
                .ok_or_else(|| "the app did not close".to_string())
        });
        if steps.is_err() {
            let _ = self.app.kill();
        }
        let status = self.app.wait().unwrap();
        let lines = self.lines.join().unwrap();
        steps.unwrap_or_else(|e| panic!("{e}; app said {lines:#?}"));
        assert!(status.success(), "exit {status:?}; app said {lines:#?}");
        println!("look: {}", self.dir.display());
    }
}

#[test]
fn the_first_screen_of_a_new_root_says_how_to_sign_in() {
    not_on_the_desk!();
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut l = Look::start(&s, &drv);
    let steps = (|| {
        l.ready()?;
        l.in_shell(
            "#root section.panel.chat > .none.fa-signin",
            "Önce giriş yap",
        )?;
        l.look("0-first-run.png")
    })();
    l.end(steps);
}

/// A computer without what an agent runs on: its programs folder (the whole search for `node`
/// and `claude`), its adapters folder, both empty; no stand-in agent.
struct Bare {
    bin: PathBuf,
    adapters: PathBuf,
}

impl Bare {
    fn new(s: &Scratch) -> Bare {
        let bare = Bare {
            bin: s.dir.path().join("bin"),
            adapters: s.dir.path().join("adapters"),
        };
        std::fs::create_dir_all(&bare.bin).unwrap();
        std::fs::create_dir_all(&bare.adapters).unwrap();
        bare
    }

    fn start(&self, s: &Scratch, drv: &client::Scratch) -> Look {
        Look::start_with(
            s,
            drv,
            &[
                ("FAUSTIAN_TEST_ACP", "".as_ref()),
                ("FAUSTIAN_TEST_PROGRAM_DIRS", self.bin.as_os_str()),
                ("FAUSTIAN_ACP_ADAPTERS", self.adapters.as_os_str()),
            ],
        )
    }

    /// Installs `node` or `claude` (a file the search takes for it; never run here).
    fn program(&self, name: &str) {
        use std::os::unix::fs::PermissionsExt;
        let p = self.bin.join(name);
        std::fs::write(&p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Installs the adapter (its entry point, as npm puts it).
    fn adapter(&self) {
        let dist = self
            .adapters
            .join("node_modules/@agentclientprotocol/claude-agent-acp/dist");
        std::fs::create_dir_all(&dist).unwrap();
        std::fs::write(dist.join("index.js"), "").unwrap();
    }
}

/// What the first screen asks to install, as drawn: `[what, command, more]` for each, and the
/// screen's text.
fn needs(l: &Look) -> Result<(Vec<[String; 3]>, String), String> {
    let got = l.shell(
        "const n = document.querySelector('#root section.panel.chat > .none.fa-setup'); \
         if (!n) return null; \
         const t = (e, s) => { const x = e.querySelector(s); return x ? x.textContent : ''; }; \
         return JSON.stringify({ text: n.textContent, buttons: n.querySelectorAll('button').length, \
           needs: [...n.querySelectorAll('.fa-need')].map((e) => [e.dataset.what, t(e, '.fa-cmd'), t(e, '.fa-more')]) });",
    )?;
    let got: Value = serde_json::from_str(got.as_str().ok_or(format!("no setup screen: {got}"))?)
        .map_err(|e| e.to_string())?;
    assert_eq!(got["buttons"], 0, "no \"+ Yeni ajan\": {got}");
    let needs = serde_json::from_value(got["needs"].clone()).map_err(|e| e.to_string())?;
    Ok((needs, got["text"].as_str().unwrap_or("").to_string()))
}

/// Nothing installed: the `claude` command, Node.js, then the adapter, each with its command
/// and in the order the chat's notices ask for them; the sign-in waits for them.
#[test]
fn with_nothing_installed_the_first_screen_says_what_to_install_in_order() {
    not_on_the_desk!();
    let s = Scratch::new();
    let bare = Bare::new(&s);
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut l = bare.start(&s, &drv);
    let steps = (|| {
        l.ready()?;
        l.in_shell(
            ".none.fa-setup .fa-need[data-what=node]",
            "brew install node",
        )?;
        let (needs, text) = needs(&l)?;
        let what: Vec<&str> = needs.iter().map(|n| n[0].as_str()).collect();
        assert_eq!(what, ["claude", "node", "adapter"], "{needs:?}");
        assert_eq!(needs[1][1], "brew install node");
        assert!(needs[1][2].contains("https://nodejs.org"), "{needs:?}");
        assert!(text.contains("Önce kurulum"), "{text}");
        assert!(
            !text.contains("Önce giriş yap"),
            "not before the setup: {text}"
        );
        assert!(
            text.contains("giriş komutu burada çıkacak"),
            "the account is signed out, its turn comes: {text}"
        );
        l.look("0-setup-node.png")
    })();
    l.end(steps);
}

/// Node.js installed: the `claude` command, then the adapter's npm command (into this root's
/// `adapters` folder).
#[test]
fn with_node_installed_the_first_screen_says_to_install_the_adapter() {
    not_on_the_desk!();
    let s = Scratch::new();
    let bare = Bare::new(&s);
    bare.program("node");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut l = bare.start(&s, &drv);
    let steps = (|| {
        l.ready()?;
        l.in_shell(".none.fa-setup .fa-need[data-what=adapter]", "npm install")?;
        let (needs, _) = needs(&l)?;
        let what: Vec<&str> = needs.iter().map(|n| n[0].as_str()).collect();
        assert_eq!(what, ["claude", "adapter"], "{needs:?}");
        let install = &needs[1][1];
        assert!(
            install.starts_with("npm install --prefix")
                && install.contains(&*s.home().join("adapters").to_string_lossy())
                && install.contains("@agentclientprotocol/claude-agent-acp@"),
            "{install}"
        );
        l.look("0-setup-adapter.png")
    })();
    l.end(steps);
}

/// Only `claude` missing: its install command; once it is installed and the window is active
/// again (the accounts, and with them `setup`, are read again), the screen says how to sign in.
#[test]
fn with_only_claude_missing_the_first_screen_says_so_then_how_to_sign_in() {
    not_on_the_desk!();
    let s = Scratch::new();
    let bare = Bare::new(&s);
    bare.program("node");
    bare.adapter();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut l = bare.start(&s, &drv);
    let steps = (|| {
        l.ready()?;
        l.in_shell(
            ".none.fa-setup .fa-need[data-what=claude]",
            "claude.ai/install",
        )?;
        let (needs, _) = needs(&l)?;
        assert_eq!(needs.len(), 1, "{needs:?}");
        assert_eq!(
            needs[0][1],
            "curl -fsSL https://claude.ai/install.sh | bash"
        );
        l.look("0-setup-claude.png")?;

        bare.program("claude");
        let after = l.seq()?;
        l.call("window.activated", json!({}))?;
        l.event("accounts_read", after)?;
        l.in_shell(
            "#root section.panel.chat > .none.fa-signin:not(.fa-setup) .fa-cmd",
            "CLAUDE_CONFIG_DIR=",
        )?;
        let left = l.shell("return document.querySelectorAll('.fa-need').length;")?;
        assert_eq!(left, 0, "nothing left to install");
        Ok(())
    })();
    l.end(steps);
}

#[test]
fn the_shell_and_the_chat_draw_something_where_they_belong() {
    not_on_the_desk!();
    let s = Scratch::new();
    s.sign_in("claude");
    s.sign_in("claude-2");
    // A repository's top folder on `main` (what the hub's card of it reads), not the home: the
    // home has v2's own card, "Ev klasörü", with no branch.
    std::fs::create_dir_all(s.work().join(".git")).unwrap();
    std::fs::write(s.work().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    // A work-item project in the app's folder (the home), the one the hub's tests read.
    common::copy_tree(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../faustiand/tests/fixtures/projects/repo/.faustian"),
        &s.user().join(".faustian"),
    );
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut l = Look::start(&s, &drv);
    let steps = (|| {
        let hub = l.ready()?;
        // 1. The shell alone.
        l.in_shell("#root section.panel.chat > .none", "")?;
        // One empty state, the design's: "Henüz ajan yok" in the middle, "Ajana iş ver", and the
        // list's plain line, not "Açık sohbet yok" twice.
        l.in_shell("#root section.panel.chat > .none h1", "Henüz ajan yok")?;
        l.in_shell("#root section.panel.chat > .none button", "Ajana iş ver")?;
        l.in_shell("#root .list > .fa-nochat", "Henüz sohbet yok.")?;
        let twice = l.shell(
            "return document.querySelector('#root').textContent.includes('Açık sohbet yok');",
        )?;
        assert_eq!(twice, false, "\"Açık sohbet yok\" is still said");
        l.look("1-empty.png")?;

        // A chat that works in the repository, started on the hub: the dialog of step 3 has
        // its folder's card (read again once step 2's chat is listed).
        let account = hub["accounts"][0].as_str().unwrap_or("claude").to_string();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let hub_client = s.client(&rt);
        rt.block_on(hub_client.call_raw(
            "agent.start",
            json!({"account": account, "folder": s.work().display().to_string()}),
        ))
        .map_err(|e| e.to_string())?;
        rt.block_on(hub_client.close());
        // Listed, but none in front: not "Henüz ajan yok" with an agent in the list.
        l.in_shell("#root .list .it", "")?;
        l.in_shell(
            "#root section.panel.chat > .none h1",
            "Önde açık bir sohbet yok",
        )?;
        let said = l.shell(
            "return document.querySelector('#root section.panel.chat > .none').textContent;",
        )?;
        let said = said.as_str().unwrap_or_default();
        assert!(!said.contains("Henüz ajan yok"), "{said}");
        l.in_shell("#root section.panel.chat > .none button", "Ajana iş ver")?;
        l.look("1-none-in-front.png")?;

        // 2. A chat with the defaults, answered, in the shell's middle column.
        let before = l.seq()?;
        l.call("chat.start", json!({"account": account}))?;
        l.event("chat_ready", before)?;
        l.call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        l.call("island.click", json!({"selector": "#go"}))?;
        l.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": 20000}),
        )?;
        l.event("chat_slot", before)?;
        // The shell's list has the chat's turn over too (its row says so).
        l.in_shell("#root .list", "Bitti")?;
        l.look("2-chat.png")?;
        // Each agent its own colour: the list's two avatars differ, and the chat's mark on its
        // page is drawn in its row's.
        let colours = l.shell(
            "return [...document.querySelectorAll('#root .list .it .av')]\
               .map(a => a.style.getPropertyValue('--c'));",
        )?;
        let colours: Vec<&str> = colours
            .as_array()
            .map(|c| c.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        assert!(
            colours.len() == 2 && colours[0] != colours[1],
            "the list's avatars: {colours:?}"
        );
        let mark = l.call(
            "island.eval",
            json!({"js": "const v = getComputedStyle(document.documentElement).getPropertyValue('--agent-av'); \
                const m = v.match(/base64,([^\"')]+)/); return m ? atob(m[1]) : v;"}),
        )?;
        assert!(
            mark.as_str().is_some_and(|m| m.contains(colours[0])),
            "the chat's mark is not in {}: {mark}",
            colours[0]
        );

        // The chat edits a file in its folder, which its agent says by the real path it works
        // in: the right panel says it within the chat's folder ("src/"), not that whole path.
        l.call(
            "island.type",
            json!({"selector": "#input", "text": "edit-here"}),
        )?;
        l.call("island.click", json!({"selector": "#go"}))?;
        l.in_shell("#root .ctxp .file", "topla.py")?;
        l.look("2-changes.png")?;
        let dir = l.shell("return document.querySelector('#root .ctxp .file .p').textContent;")?;
        assert_eq!(
            dir, "src/",
            "the file's folder is not said within the chat's"
        );

        // The chat runs a subagent: the right panel's "Alt ajanlar" names it as the chat's box
        // does, its tool calls counted in the same word.
        l.call(
            "island.type",
            json!({"selector": "#input", "text": "run-subagent"}),
        )?;
        l.call("island.click", json!({"selector": "#go"}))?;
        l.call(
            "island.wait_for",
            json!({"selector": "#log .sub-head", "text": "Find the start", "timeout_ms": 20000}),
        )?;
        l.in_shell("#root .ctxp .fa-subs .fa-sec", "Alt ajanlar")?;
        l.in_shell("#root .ctxp .fa-sub", "Find the start")?;
        l.look("2-subagent.png")?;
        // The chat's box: "A", "Explore", "1 araç"; the panel's row says the same.
        l.in_shell("#root .ctxp .fa-sub", "Find the startExplore1 araç")?;

        // 3. The new agent dialog: it opens on "Ev klasörü"; "Proje" lists the folder the chat
        // works in, with its branch and agents. Picked, it offers the four worktree cards: with
        // a chat open there, "Otomatik" makes a new worktree.
        // (Its button is waited for: the list's column draws it in its own time.)
        l.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root",
                "until": "return [...document.querySelectorAll('#root button')]\
                    .some(b => b.textContent.includes('Yeni ajan')) || null;",
                "timeout_ms": 20000}),
        )?;
        let after = l.seq()?;
        let pressed = l.shell(
            "const b = [...document.querySelectorAll('#root button')]\
               .find(b => b.textContent.includes('Yeni ajan')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        l.event("new_agent_dialog", after)?;
        l.in_shell(".na-modal .na-proj > button .nm", "Ev klasörü")?;
        l.shell("document.querySelector('.na-modal .na-proj > button').click(); return 'ok';")?;
        l.in_shell(".na-modal .where .proj .s", "main · 1 ajan")?;
        l.shell(
            "const c = [...document.querySelectorAll('.na-modal .where .proj')]\
               .find(c => c.textContent.includes('main · 1 ajan')); c.click(); \
             const ta = document.querySelector('.na-modal textarea.txt'); \
             ta.value = 'Ödeme sayfasına bir test ekle; önce planı göster.'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); return 'ok';",
        )?;
        l.in_shell(".na-modal .na-wt .opt.on", "→ yeni worktree")?;
        l.in_shell(".na-modal .foot .na-sum", "yeni worktree")?;
        // design/'s words: the fields, "Bu bilgisayarda", "İptal Esc", "Başlat ⌘↵".
        let words = l.shell(
            "const m = document.querySelector('.na-modal'); \
             return JSON.stringify({ h: m.querySelector('#na-h').textContent, \
               labels: [...m.querySelectorAll('.na-grid .lbl')].map(x => x.textContent), \
               wt: [...m.querySelectorAll('.na-wt .opt > b')].map(x => x.textContent), \
               here: m.querySelector('.fld-where .seg a.on').textContent, \
               foot: [...m.querySelectorAll('.foot > button')].map(x => x.textContent) });",
        )?;
        let words: Value =
            serde_json::from_str(words.as_str().unwrap_or("")).map_err(|e| e.to_string())?;
        assert_eq!(words["h"], "Yeni ajan", "{words}");
        assert_eq!(
            words["labels"],
            json!(["Araç", "Hesap", "Model", "Efor", "Kip", "Çalıştığı yer"]),
            "{words}"
        );
        assert_eq!(
            words["wt"],
            json!(["Otomatikvarsayılan", "Aynı klasör", "Yeni worktree"]),
            "{words}"
        );
        assert_eq!(words["here"], "Bu bilgisayarda", "{words}");
        assert_eq!(words["foot"], json!(["İptal Esc", "Başlat ⌘↵"]), "{words}");
        l.look("3-new-agent.png")?;
        l.shell(
            "document.querySelector('.na-modal .fld-account button.sel').click(); return 'ok';",
        )?;
        l.in_shell(".na-modal .fld-account .menu", "claude-2")?;
        l.look("3-new-agent-accounts.png")?;
        // Escape closes the list first, then the dialog.
        l.shell(
            "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); \
             return document.querySelector('.na-modal .menu') ? 'open' : 'closed';",
        )?;
        assert_eq!(
            l.shell("return !!document.querySelector('.na-modal');")?,
            true
        );
        l.shell(
            "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); \
             return 'ok';",
        )?;
        l.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead", "timeout_ms": 10000}),
        )?;

        // 4. "Devret": the shell's account menu, the other account to pick.
        let clicked = l.shell(
            "const b = [...document.querySelectorAll('#root .ajan .chead button')]\
               .find((b) => b.textContent.trim() === 'Devret'); if (b) b.click(); return !!b;",
        )?;
        assert_eq!(clicked, true, "no \"Devret\" in the chat header");
        // The other signed-in account is what it offers (the chat's own is not).
        l.in_shell(".fa-handover button.o", "claude-2")?;
        l.look("4-handover.png")?;
        l.shell(
            "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); return 'ok';",
        )?;

        // 5. The usage limit.
        l.call(
            "island.type",
            json!({"selector": "#input", "text": "hit-limit"}),
        )?;
        l.call("island.click", json!({"selector": "#go"}))?;
        l.call(
            "island.wait_for",
            json!({"selector": "#log > .tail.outcome.limit", "text": "Limit doldu", "timeout_ms": 20000}),
        )?;
        l.in_shell("#root .ajan .list .it .onward", "Başka hesapla")?;
        // The list's line says when it opens, whole: "Başka hesapla" goes under it if need be.
        let line = l.shell(
            "const t = document.querySelector('#root .ajan .list .it .l3 .txt'); \
             return { text: t.textContent, cut: t.scrollWidth > t.clientWidth };",
        )?;
        assert_eq!(line["cut"], false, "the limit's line is cut: {line}");
        assert!(
            line["text"].as_str().is_some_and(|t| t.contains("açılır")),
            "{line}"
        );
        l.look("5-limit.png")?;

        // 6. The list's "Başka hesapla": the account menu by that button, in the list's column
        // (the chat's island covers the middle one), not over across the chat.
        let clicked = l.shell(
            "const b = document.querySelector('#root .ajan .list .it .onward'); \
             if (b) b.click(); return !!b;",
        )?;
        assert_eq!(clicked, true, "no \"Başka hesapla\" in the list");
        l.in_shell(".fa-handover button.o", "claude-2")?;
        let place = l.shell(
            "const m = document.querySelector('.fa-handover').getBoundingClientRect(); \
             const s = document.querySelector('#root .ajan .slot').getBoundingClientRect(); \
             return { right: m.right, slot: s.left };",
        )?;
        assert!(
            place["right"].as_f64() <= place["slot"].as_f64(),
            "the menu lies over the chat, away from its button: {place}"
        );
        l.look("6-limit-handover.png")?;

        // 7. A team chat from the dialog (on the other account: the first is at its limit) whose
        // agent starts a helper: its header's team chip says whom it may write to.
        l.shell(
            "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); \
             return 'ok';",
        )?;
        let after = l.seq()?;
        let pressed = l.shell(
            "const b = [...document.querySelectorAll('#root button')]\
               .find(b => b.textContent.includes('Yeni ajan')); \
             if (!b) return 'none'; b.click(); return 'pressed';",
        )?;
        assert_eq!(pressed, "pressed");
        l.event("new_agent_dialog", after)?;
        l.in_shell(".na-modal .team [role=switch]", "")?;
        let started = l.shell(
            "document.querySelector('.na-modal .fld-account button.sel').click(); \
             const acc = [...document.querySelectorAll('.na-modal .nacc')]\
               .find(a => a.textContent.includes('claude-2')); \
             if (!acc) return 'no account'; acc.click(); \
             document.querySelector('.na-modal .team [role=switch]').click(); \
             const ta = document.querySelector('.na-modal textarea.txt'); \
             const go = [...document.querySelectorAll('.na-modal .foot button')]\
               .find(b => b.textContent.trim().startsWith('Başlat')); \
             if (!ta || !go) return 'none'; \
             ta.value = 'team-call start_agent {\"account\": \"claude\", \"folder\": \".\", \"prompt\": \"yardım\"}'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); go.click(); return 'started';",
        )?;
        assert_eq!(started, "started");
        l.event("chat_ready", after)?;
        l.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "[team start_agent: ", "timeout_ms": 20000}),
        )?;
        // Whom it may write to: the helper, and the chats before it in its folder.
        l.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .ajan .chead .fa-team",
                "until": "const c = document.querySelector('#root .ajan .chead .fa-team'); \
                    return /^Konuşabilir: [2-9] ajan$/.test(c.textContent) ? c.textContent : null;",
                "timeout_ms": 20000}),
        )?;
        l.look("7-team.png")?;

        // 8. A turn that spent (the stand-in's "spend": its tokens and cost), then the history:
        // the period's figures from the hub's token log, tiles and a chart by account.
        l.call(
            "island.type",
            json!({"selector": "#input", "text": "spend"}),
        )?;
        l.call("island.click", json!({"selector": "#go"}))?;
        l.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: spend", "timeout_ms": 20000}),
        )?;
        let opened = l.shell(
            "const b = document.querySelector('#root .ajan button.fa-place[data-route=\"history\"]'); \
             if (!b) return 'none'; b.click(); return 'opened';",
        )?;
        assert_eq!(opened, "opened", "no history button");
        l.in_shell("#root .hs-cen .tiles", "harcama")?;
        l.in_shell("#root .hs-cen .chart .bc", "")?;
        l.in_shell("#root .hs-cen .row .chip", "Bu bilgisayar")?;
        l.look("8-history.png")?;
        // The rail's "Projeler" (back to the chats first: the history has no rail), with a
        // project's items as the shell pane gives them.
        l.shell("document.querySelector('#root .hs-cen .aj-ph .iconbtn').click(); return true;")?;
        l.in_shell(
            "#root .ajan .fa-places .fa-place[data-route=\"projects\"]",
            "",
        )?;
        let opened = l.shell(
            "const b = document.querySelector('#root .ajan button.fa-place[data-route=\"projects\"]'); \
             if (!b) return 'none'; b.click(); return 'opened';",
        )?;
        assert_eq!(opened, "opened", "no projects button");
        // The project the hub read, then the design's sample with every status.
        l.in_shell(
            "#root .ajan.fa-pjpage .fa-pj .fa-pj-det h2",
            "Tasarım sistemi",
        )?;
        l.look("9-projects-hub.png")?;
        l.shell(&format!(
            "const el = window.FaustianProjects.screen({}, () => {{}}); \
             document.querySelector('#root .ajan.fa-pjpage .fa-pj').replaceWith(el); return true;",
            common::PROJECTS
        ))?;
        l.in_shell("#root .fa-pj .fa-pj-det h2", "Sepet toplamı tek yuvarlama")?;
        l.look("9-projects.png")
    })();
    l.end(steps);
}

/// Every place of the rail in turn, as a user goes through them (UI-1.18: each page opens with
/// its own scene, [`common::scene`]): Bekleyenler, Ajanlar, İnceleme, Projeler, Geçmiş, then
/// the rail's foot (Hesaplar) and Faustian > "Ayarlar…". Each is the shell page's one page,
/// drawn as its own (its root) with the scene's data in it, the rail saying where the user is;
/// the chat island is hidden on every page but Ajanlar, and shown there again in its place. A
/// chat of the test's own edited a file (İnceleme has it) and asks a permission (Bekleyenler
/// has it):
/// - `10-pending.png`: Bekleyenler with the chat's question;
/// - `11-review.png`: İnceleme with the chat's changed file;
/// - `12-accounts.png`: Hesaplar with the scene's two accounts;
/// - `13-settings.png`: Ayarlar with the scene's reach and its pair of chats;
/// - `14-history.png`: Geçmiş with the scene's closed chats and what their turns cost;
/// - `15-projects.png`: Projeler with the scene's project and its items.
#[test]
fn every_place_of_the_rail_opens_its_own_page_and_hides_the_chat() {
    not_on_the_desk!();
    let s = Scratch::new();
    common::scene(&s);
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut l = Look::start(&s, &drv);
    let steps = (|| {
        let hub = l.ready()?;
        let account = hub["accounts"][0].as_str().unwrap_or("claude").to_string();
        let before = l.seq()?;
        l.call("chat.start", json!({"account": account}))?;
        l.event("chat_ready", before)?;
        let send = |text: &str| -> Result<(), String> {
            l.call("island.type", json!({"selector": "#input", "text": text}))?;
            l.call("island.click", json!({"selector": "#go"}))?;
            Ok(())
        };
        send("edit-here")?;
        l.in_shell("#root .ctxp .file", "topla.py")?;
        l.in_shell("#root .list", "Bitti")?;
        send("permission one")?;
        l.call(
            "island.wait_for",
            json!({"selector": "button[data-act=\"decide\"].pri", "timeout_ms": 20000}),
        )?;
        l.in_shell(
            "#root .ajan .fa-place[data-route=\"pending\"] .fa-count",
            "1",
        )?;

        // The chat island's place as the driver has it: none while it is hidden (the driver
        // says so, `island.hidden`, and draws no picture of it then).
        let chat_place = || -> Result<Option<Value>, String> {
            if l.call("island.hidden", json!({"island": "chat"}))? == true {
                return Ok(None);
            }
            // Hidden between the two calls (the window took its place away a moment after
            // drawing it: seen on a macos-15 runner, the slot back for 31 ms on the way to
            // another page): not shown.
            let got = match l.c.call(
                "island.snapshot",
                json!({"island": "chat", "path": l.dir.join("rail-chat.png"), "timeout_ms": 20000}),
                CALL,
            ) {
                Err(f) if f.code == "hidden" => return Ok(None),
                got => got.map_err(|f| format!("island.snapshot: {f:?}"))?,
            };
            Ok(Some(got["place"].clone()).filter(|p| p.is_array()))
        };
        // The shell page now: its one page's classes, the rail's place said current (the
        // foot's use for Hesaplar), and whether the chat's panel is there.
        let page = || -> Result<Value, String> {
            l.shell(
                "const r = document.querySelector('#root'); \
                 const on = document.querySelector('#root .fa-place[aria-current=page]'); \
                 const use = document.querySelector('#root .fa-use[aria-current=page]'); \
                 return [r.children.length, r.firstElementChild.className, \
                   on ? on.dataset.route : (use ? 'accounts' : null), \
                   !!document.querySelector('#root section.panel.chat')];",
            )
        };
        // A place of the rail clicked; the event seq before it.
        let go = |route: &str| -> Result<u64, String> {
            let after = l.seq()?;
            l.call(
                "island.click",
                json!({"island": "shell", "selector": format!("#root .ajan .fa-place[data-route=\"{route}\"]")}),
            )?;
            Ok(after)
        };
        // The page `root` drawn with `what` in it, the rail at `on`, the chat hidden (once the
        // app has taken its place away, when it had one: its `chat_slot` after `after`).
        let hidden = |after: u64,
                      root: &str,
                      what: &str,
                      text: &str,
                      on: Option<&str>|
         -> Result<(), String> {
            l.in_shell(&format!("#root > {root} {what}"), text)?;
            let now = page()?;
            assert_eq!(
                (&now[0], &now[2], &now[3]),
                (&json!(1), &json!(on), &json!(false)),
                "{root}: {now}"
            );
            if chat_place()?.is_some() {
                l.event("chat_slot", after)?;
            }
            assert_eq!(chat_place()?, None, "the chat is shown over {root}");
            Ok(())
        };

        // Bekleyenler: the chat's question.
        let after = go("pending")?;
        hidden(
            after,
            ".ajan.fa-wqpage",
            ".fa-wq .fa-wq-lb .fa-wq-it",
            "Dosya yazmak istiyor",
            Some("pending"),
        )?;
        l.look("10-pending.png")?;

        // Ajanlar: the chat again, in its place.
        let after = go("chat")?;
        l.event("chat_slot", after)?;
        l.in_shell("#root > .ajan section.panel.chat", "")?;
        let now = page()?;
        assert_eq!((&now[0], &now[2]), (&json!(1), &json!("chat")), "{now}");
        l.shown()?;
        assert!(chat_place()?.is_some(), "the chat is not shown on Ajanlar");

        // İnceleme: the chat's changed file.
        let after = go("review")?;
        hidden(after, ".ajan.fa-rvpage", ".rv-list .qi", "", Some("review"))?;
        l.in_shell("#root > .ajan.fa-rvpage", "topla.py")?;
        l.look("11-review.png")?;

        // Projeler: the scene's project, read by the hub from the app's folder, and its items.
        let after = go("projects")?;
        hidden(
            after,
            ".ajan.fa-pjpage",
            ".fa-pj .fa-pj-det h2",
            "Tasarım sistemi",
            Some("projects"),
        )?;
        l.in_shell(
            "#root > .ajan.fa-pjpage .fa-pj",
            "Read only: list, overview, item",
        )?;
        l.look("15-projects.png")?;

        // Geçmiş: no rail; the scene's closed chats, newest first, and what their turns cost
        // today; its back button to the chats.
        let after = go("history")?;
        hidden(after, ".hs", ".hs-cen", "", None)?;
        l.in_shell("#root > .hs .hs-list .items", common::SCENE_CHATS[1].2)?;
        let listed = l.shell(
            "return [...document.querySelectorAll('#root .hs-list .items .hc .n')].map((n) => n.textContent);",
        )?;
        assert_eq!(
            listed,
            json!([common::SCENE_CHATS[0].2, common::SCENE_CHATS[1].2]),
            "the history's chats"
        );
        let cost = format!("{:.2}", common::SCENE_COST).replace('.', ",");
        l.in_shell("#root > .hs .hs-cen .tiles", &cost)?;
        l.look("14-history.png")?;
        l.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .hs-cen .aj-ph .iconbtn"}),
        )?;
        l.in_shell("#root > .ajan section.panel.chat", "")?;

        // Hesaplar: the rail's foot.
        let after = l.seq()?;
        l.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .fa-use"}),
        )?;
        hidden(
            after,
            ".ajan.fa-acpage",
            ".fa-ac .fa-ac-card",
            "",
            Some("accounts"),
        )?;
        l.in_shell("#root > .ajan.fa-acpage .fa-ac", "claude-2")?;
        let cards =
            l.shell("return document.querySelectorAll('#root .fa-ac .fa-ac-card').length;")?;
        assert_eq!(cards, 2, "the scene's two accounts");
        l.look("12-accounts.png")?;

        // Ayarlar: Faustian > "Ayarlar…"; no place of the rail is it. The scene's reach, its
        // pair of closed chats and agents not starting agents.
        let after = l.seq()?;
        l.call("menu.run", json!({"name": "Ayarlar…"}))?;
        hidden(after, ".ajan.fa-sxpage", ".fa-sx h1", "Ayarlar", None)?;
        let pair = format!(
            "{} (kapalı) ↔ {} (kapalı)",
            common::SCENE_CHATS[0].0,
            common::SCENE_CHATS[1].0
        );
        l.in_shell("#root > .ajan.fa-sxpage .fa-sx .fa-sx-pair", &pair)?;
        let reach = l.shell(
            "const c = document.querySelector('#root .fa-sx input[name=\"fa-sx-reach\"]:checked'); \
             return c ? c.value : null;",
        )?;
        assert_eq!(reach, "linked", "the scene's reach");
        let may_start = l.shell(
            "const s = document.querySelector('#root .fa-sx .fa-sx-start [role=switch]'); \
             return s ? s.getAttribute('aria-checked') : null;",
        )?;
        assert_eq!(may_start, "false", "the scene's agents do not start agents");
        l.look("13-settings.png")?;

        // Back to Ajanlar: the chat in its place again.
        let after = go("chat")?;
        l.event("chat_slot", after)?;
        l.shown()?;
        assert!(chat_place()?.is_some(), "the chat is not shown again");
        Ok(())
    })();
    l.end(steps);
}
