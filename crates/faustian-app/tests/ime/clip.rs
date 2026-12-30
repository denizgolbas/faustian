//! The clipboard cells of the matrix at depth 0 (y78ybh, UI-S1.8; plan/03-ui-stack-deep.md
//! §4.6), Linux X11 under Xvfb: copy, cut, paste, select all and undo with the keyboard, the
//! context menu from the keyboard (Shift+F10), Shift+Insert, and a paste of rich text, a picture
//! and a file, in the new agent dialog's box and a chat's composer; and text copied from the
//! chat's log. A sentence of each corpus (Turkish, Japanese, Chinese, Korean) goes through.
//!
//! The clipboard's other end is the GTK program of `ci/ime/reference.py`: it owns the CLIPBOARD
//! selection with what a cell pastes and reads what a cell copied, and its text view does each
//! cell's keys first, the measure an island's box is held to. Each wait is for an event: a box's
//! mark at the Pause key, the selection's owner changing, a menu window shown or gone.
//!
//! Only on the runner's own X server, under the same guards as the input method cells.

use super::Red;
use super::driven::{self, Driven};
use super::nested::WebPage;
use super::plan::Key;
use super::xkeys::{self, Keyboard, Popup};
use serde_json::{Value, json};
use std::io::{BufRead as _, Write as _};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// How long a context menu is waited for once the key was pressed (one that does not open is
/// the cell's answer), and one that opened for its closing.
const MENU_WAIT: Duration = Duration::from_secs(10);

/// What the clipboard holds before a copy or a cut: the copy shows as its owner changing away
/// from the GTK program and the text read then.
const BEFORE: &str = "-";

/// One cell: what is done (`paste`, `copy`, `cut`, `undo`, `shift-insert`, `menu`, `rich`,
/// `image`, `uris`, `log-copy`), in which corpus, with its sentence.
#[derive(Debug, Clone)]
struct Cell {
    what: &'static str,
    lang: &'static str,
    text: String,
}

/// The red cells of the clipboard matrix on Linux (WebKitGTK under Xvfb, IBus), as [`Red`].
const EXPECTED_RED: &[Red] = &[];

/// A sentence of each corpus: the first, which each set opens with.
fn sentences() -> Vec<(&'static str, String)> {
    use super::corpus::{chinese, japanese, korean, turkish};
    vec![
        ("tr", turkish()[0].text.clone()),
        ("ja", japanese()[0].text.clone()),
        ("zh", chinese()[0].text.clone()),
        ("ko", korean()[0].text.clone()),
    ]
}

/// The cells of a box, in order: for each sentence, pasted in, copied out, cut, the cut undone;
/// then Shift+Insert and the context menu; the composer then takes rich text, a picture and a
/// file, and copies each sentence back out of the chat's log.
fn cells(composer: bool) -> Vec<Cell> {
    let mut cells = Vec::new();
    let cell = |what, lang, text: &str| Cell {
        what,
        lang,
        text: text.to_string(),
    };
    let all = sentences();
    for (lang, text) in &all {
        for what in ["paste", "copy", "cut", "undo"] {
            cells.push(cell(what, lang, text));
        }
    }
    cells.push(cell("shift-insert", "tr", &all[0].1));
    cells.push(cell("menu", "tr", &all[0].1));
    if composer {
        cells.push(cell("rich", "tr", "kalın metin"));
        cells.push(cell("image", "", ""));
        cells.push(cell("uris", "", ""));
        for (lang, text) in &all {
            cells.push(cell("log-copy", lang, text));
        }
    }
    cells
}

/// The GTK program: its text view, and the clipboard's other end.
struct Gtk {
    child: std::process::Child,
    /// Its lines, read by a thread of their own: an answer that does not come is an error
    /// after the driver's wait, not a run that hangs.
    lines: Receiver<std::io::Result<String>>,
    xid: u32,
}

impl Gtk {
    fn start() -> Result<Self, String> {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ci/ime/reference.py");
        let mut child = std::process::Command::new("python3")
            .arg(script)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("python3 {script}: {e}"))?;
        let out = std::io::BufReader::new(child.stdout.take().ok_or("no stdout")?);
        let (tell, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for l in out.lines() {
                if tell.send(l).is_err() {
                    return;
                }
            }
        });
        let mut g = Gtk {
            child,
            lines,
            xid: 0,
        };
        g.xid = g.line()?["xid"]
            .as_u64()
            .ok_or("the GTK program gave no window")? as u32;
        g.ask(json!({"keep": true}))?;
        Ok(g)
    }

    /// Its next line.
    fn line(&mut self) -> Result<Value, String> {
        let l = match self
            .lines
            .recv_timeout(Duration::from_millis(driven::WAIT_MS))
        {
            Ok(l) => l.map_err(|e| e.to_string())?,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!(
                    "the GTK program said nothing in {} ms",
                    driven::WAIT_MS
                ));
            }
            Err(_) => return Err("the GTK program ended".into()),
        };
        serde_json::from_str(&l).map_err(|e| format!("{l}: {e}"))
    }

    /// Pause keys until IBus has the view's keys (its answer says the Pause came through IBus),
    /// a few at most: before, a key comes to the view without IBus, and a paste raced the Pause
    /// after it (run 52748646674: the first paste left the view empty).
    fn through_ibus(&mut self, kb: &Keyboard) -> Result<(), String> {
        for _ in 0..5 {
            kb.press(Key::Pause)?;
            if self.line()?["ibus"] == true {
                return Ok(());
            }
        }
        Err("IBus did not take the GTK view's keys after five Pause keys".into())
    }

    /// An order, and its answer.
    fn ask(&mut self, order: Value) -> Result<Value, String> {
        let stdin = self.child.stdin.as_mut().ok_or("no stdin")?;
        writeln!(stdin, "{order}").map_err(|e| e.to_string())?;
        stdin.flush().map_err(|e| e.to_string())?;
        let said = self.line()?;
        match said["error"].as_str() {
            Some(e) => Err(format!("the GTK program, at {order}: {e}")),
            None => Ok(said),
        }
    }

    /// The CLIPBOARD this program's, holding `text`.
    fn own(&mut self, own: Value) -> Result<(), String> {
        let said = self.ask(json!({ "own": own }))?;
        if said["owned"].is_array() {
            Ok(())
        } else {
            Err(format!(
                "the GTK program did not take the clipboard: {said}"
            ))
        }
    }
}

impl Drop for Gtk {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

/// A box a cell is done in: the GTK program's text view, an island's focused box, or the test
/// page's (`nested.rs`).
struct Place<'a> {
    island: Option<(&'a Driven<'a>, &'static str)>,
    page: Option<&'a WebPage>,
    /// The island's marks so far.
    seen: u64,
}

/// The island's page notes at each Pause key what its focused box holds (and leaves it), whether
/// the dialog is open, and what reached the window since the last one, after the page's own
/// handlers: the last context menu event (whether a handler kept the web view's menu from
/// opening, and whether v2's chat-clip.js asked for its editor's menu), the last key (whether a
/// handler took it), the last paste (its types and files). The context menu event is seen as it
/// starts, at the window: the chat's page stops it there (chat-compat.js, g3y7t7), so a listener
/// after it would never hear of it; whether a handler kept the menu back is read once it is done.
/// v2's menu is asked for with a `faustianClip` message of `op: "menu"` to the page's parent,
/// which is the page itself in an island.
const MARK: &str = "if (!window.__clip) { window.__clip = []; window.__menuEv = null; \
    window.__v2menu = false; window.__key = null; window.__paste = null; \
    window.addEventListener('contextmenu', (e) => { window.__menuEv = e; }, true); \
    window.addEventListener('message', (e) => { const c = e.data && e.data.faustianClip; \
      if (c && c.op === 'menu') window.__v2menu = true; }); \
    window.__menuNow = () => { const e = window.__menuEv; return e ? { \
      prevented: e.defaultPrevented, on: e.target && e.target.tagName, \
      v2menu: window.__v2menu } : null; }; \
    window.addEventListener('keydown', (e) => { if (e.key === 'Pause') return; \
      window.__key = { key: e.key, ctrl: e.ctrlKey, prevented: e.defaultPrevented }; }); \
    window.addEventListener('paste', (e) => { const d = e.clipboardData; \
      window.__paste = { types: d ? [...d.types] : null, files: d ? d.files.length : null, \
        prevented: e.defaultPrevented }; }); \
    document.addEventListener('keydown', (e) => { if (e.key !== 'Pause') return; \
      const box = document.activeElement; \
      window.__clip.push({ text: box && 'value' in box ? box.value : null, \
        menu: window.__menuNow(), key: window.__key, paste: window.__paste, \
        dialog: !!document.querySelector('.na-modal') }); \
      window.__menuEv = null; window.__v2menu = false; window.__key = null; \
      window.__paste = null; }, true); } \
    return window.__clip.length;";

/// The focused box emptied, as a cell's start (not one of the cells' keys).
/// A chip over the chat's box for a file ready for the next message: its name.
const CHIP: &str = ".fa-attach .fa-chip.ready .fa-chip-nm";

const CLEAR: &str = "const box = document.activeElement; \
    if (!box || !('value' in box)) return false; \
    box.value = ''; box.dispatchEvent(new Event('input', { bubbles: true })); return true;";

impl<'a> Place<'a> {
    fn eval(&self, js: &str) -> Result<Value, String> {
        if let Some(page) = self.page {
            return page.eval(js);
        }
        match self.island {
            Some((d, "shell")) => d.shell(js),
            Some((d, _)) => d.chat(js),
            None => Err("no island".into()),
        }
    }

    /// Whether it is a web page's box (an island's or the test page's), not the GTK view.
    fn web(&self) -> bool {
        self.island.is_some() || self.page.is_some()
    }

    fn name(&self) -> &'static str {
        if let Some(page) = self.page {
            return page.mode;
        }
        match self.island {
            None => "view",
            Some((_, "shell")) => "dialog",
            Some(_) => "composer",
        }
    }

    fn clear(&mut self, g: &mut Gtk) -> Result<(), String> {
        match self.web() {
            false => g.ask(json!({"clear": true})).map(drop),
            true => match self.eval(CLEAR)? {
                Value::Bool(true) => Ok(()),
                other => Err(format!("no box has the focus to empty ({other})")),
            },
        }
    }

    /// What the box holds now (its mark at a Pause key).
    fn held(&mut self, g: &mut Gtk, kb: &Keyboard) -> Result<Value, String> {
        kb.press(Key::Pause)?;
        if let Some(page) = self.page {
            self.seen += 1;
            page.wait(
                &format!("return window.__clip.length >= {} || null;", self.seen),
                driven::WAIT_MS,
            )
            .map_err(|e| format!("no mark from the page: {e}"))?;
            return page.eval(&format!("return window.__clip[{}];", self.seen - 1));
        }
        let Some((d, island)) = self.island else {
            return g.line();
        };
        self.seen += 1;
        d.call(
            "island.wait_for",
            json!({"island": island, "selector": "body", "timeout_ms": driven::WAIT_MS,
                "until": format!("return (window.__clip || []).length >= {} || null;", self.seen)}),
        )
        .map_err(|e| format!("no mark from the page: {e}"))?;
        self.eval(&format!("return window.__clip[{}];", self.seen - 1))
    }
}

/// What the host says to a clipboard read no paste key of the user's allowed.
const NO_PASTE_KEY: &str = "clip_no_paste_key";

/// The chat page's own `clip.readFiles` before any key is pressed in it (a page asking by
/// itself, or after a menu's paste): what the host answered, its refusal's code, or `read`.
fn read_without_key(d: &Driven) -> Result<Value, String> {
    d.chat(
        "window.__noKey = null; \
         window.faustianBridge.request('clip.readFiles', {}, 20000).then( \
           (r) => { window.__noKey = r.ok ? 'read' : (r.err && r.err.msg) || 'refused'; }, \
           (e) => { window.__noKey = String(e); }); \
         return true;",
    )?;
    d.call(
        "island.wait_for",
        json!({"island": "chat", "selector": "body", "timeout_ms": 30_000,
            "until": "return window.__noKey;"}),
    )?;
    d.chat("return window.__noKey;")
}

/// The next menu shown within [`MENU_WAIT`], if any.
fn shown(pops: &Receiver<Popup>) -> Option<u32> {
    let until = std::time::Instant::now() + MENU_WAIT;
    while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
        match pops.recv_timeout(left) {
            Ok(Popup::Shown(w)) => return Some(w),
            Ok(Popup::Gone(_)) => continue,
            Err(_) => return None,
        }
    }
    None
}

/// Menu `w` gone (Escape pressed in it).
fn gone(pops: &Receiver<Popup>, w: u32) -> Result<(), String> {
    loop {
        match pops.recv_timeout(Duration::from_millis(driven::WAIT_MS)) {
            Ok(Popup::Gone(g)) if g == w => return Ok(()),
            Ok(_) => continue,
            Err(_) => return Err(format!("the menu {w} stayed open after Escape")),
        }
    }
}

/// One cell done in `p`: what it left, as the verdict reads it.
fn run(
    c: &Cell,
    p: &mut Place,
    g: &mut Gtk,
    kb: &Keyboard,
    pops: &Receiver<Popup>,
) -> Result<Value, String> {
    let copied = |p: &mut Place, g: &mut Gtk, last: char| -> Result<Value, String> {
        g.own(json!({ "text": BEFORE }))?;
        g.ask(json!({"await_owner": true}))?;
        if last != ' ' {
            kb.type_keys(&[Key::Ctrl('a'), Key::Ctrl(last)])?;
        } else {
            kb.press(Key::Ctrl('c'))?;
        }
        let changed = g.line()?["owner_changed"].clone();
        let clip = g.ask(json!({"read": true}))?;
        let held = p.held(g, kb)?;
        Ok(json!({"text": held["text"], "clip": clip["text"], "owner_changed": changed}))
    };
    Ok(match c.what {
        "paste" | "rich" => {
            p.clear(g)?;
            g.own(if c.what == "rich" {
                json!({"html": "<b>kalın</b> metin", "text": c.text})
            } else {
                json!({ "text": c.text })
            })?;
            kb.press(Key::Ctrl('v'))?;
            let held = p.held(g, kb)?;
            json!({"text": held["text"], "paste": held["paste"]})
        }
        "copy" => copied(p, g, 'c')?,
        "cut" => copied(p, g, 'x')?,
        "undo" => {
            // Whether the page's editor had the cut to undo, and whether its own undo command
            // brings it back where the key did not: the engine's binding or its stack.
            let can_undo = match p.web() {
                true => p.eval("return document.queryCommandEnabled('undo');")?,
                false => Value::Null,
            };
            kb.press(Key::Ctrl('z'))?;
            let held = p.held(g, kb)?;
            let by_command = match p.web() {
                true if held["text"] != json!(c.text) => p.eval(
                    "const box = document.activeElement; \
                     return [document.execCommand('undo'), box && 'value' in box ? box.value : null];",
                )?,
                _ => Value::Null,
            };
            json!({"text": held["text"], "key": held["key"], "can_undo": can_undo,
                "undo_by_command": by_command})
        }
        "shift-insert" => {
            p.clear(g)?;
            g.own(json!({ "text": c.text }))?;
            g.ask(json!({"primary": "PRIMARY"}))?;
            kb.press(Key::ShiftInsert)?;
            let text = p.held(g, kb)?["text"].clone();
            let from = match text.as_str() {
                Some(t) if t == c.text => "CLIPBOARD",
                Some("PRIMARY") => "PRIMARY",
                _ => "neither",
            };
            json!({"text": text, "from": from})
        }
        "menu" => {
            p.clear(g)?;
            g.own(json!({ "text": c.text }))?;
            kb.press(Key::Ctrl('v'))?;
            while pops.try_recv().is_ok() {}
            let before = match p.island {
                Some((d, _)) => d.last_seq()?,
                None => 0,
            };
            kb.press(Key::ShiftF10)?;
            // The event at the page, then the menu window; what the page did with the event is
            // read after both, so a message v2's chat-clip.js posted has been delivered.
            if let Some((d, island)) = p.island {
                // No event within MENU_WAIT is the cell's answer (the page reads null below).
                let _ = d.call(
                    "island.wait_for",
                    json!({"island": island, "selector": "body",
                        "timeout_ms": MENU_WAIT.as_millis() as u64,
                        "until": "return window.__menuEv ? true : null;"}),
                );
            } else if let Some(page) = p.page {
                let _ = page.wait(
                    "return window.__menuEv ? true : null;",
                    MENU_WAIT.as_millis() as u64,
                );
            }
            let menu = shown(pops);
            let page = match p.web() {
                true => p.eval("return window.__menuNow();")?,
                false => Value::Null,
            };
            // Which menu: its window's class and type, what it offers (a picture of the screen
            // next to the run's clip.json, below), and what the app said meanwhile.
            let window = menu.map(|w| kb.describe(w));
            let said: Vec<Value> = match p.island {
                Some((d, _)) => d
                    .call("events", json!({}))?
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|e| e["seq"].as_u64().unwrap_or(0) > before)
                    .map(|e| json!([e["name"], e["data"]]))
                    .collect(),
                None => Vec::new(),
            };
            // After the app's events were read: the menu has been drawn by then.
            let picture = match (menu, std::env::var("FAUSTIAN_CLIP_OUT")) {
                (Some(w), Ok(out)) => {
                    let to = std::path::Path::new(&out)
                        .with_file_name(format!("clip-menu-{}.png", p.name()));
                    Some(kb.picture(w, &to).map_or_else(
                        |e| format!("no picture: {e}"),
                        |at| format!("{}, menu at {at}", to.display()),
                    ))
                }
                _ => None,
            };
            if let Some(w) = menu {
                kb.press(Key::Escape)?;
                gone(pops, w)?;
            }
            let held = p.held(g, kb)?;
            json!({"text": held["text"], "menu_shown": menu.is_some(), "page": page,
                "window": window, "picture": picture, "app_said": said,
                "dialog": held["dialog"]})
        }
        "image" => {
            p.clear(g)?;
            g.own(json!({"image": true}))?;
            // What the clipboard offers for the picture, as GTK reads it back.
            let offered = g.ask(json!({"read": true}))?["targets"].clone();
            kb.press(Key::Ctrl('v'))?;
            // A pasted picture is a chip over the box once the app has it, ready for the next
            // message (WebKitGTK gives the page none: the host reads it off the clipboard).
            if let Some((d, island)) = p.island {
                let _ = d.call(
                    "island.wait_for",
                    json!({"island": island, "selector": "body", "timeout_ms": 30_000,
                        "until": format!("return document.querySelector({CHIP:?});")}),
                );
            }
            let chips = match p.island {
                Some(_) => p.eval(&format!(
                    "return Array.from(document.querySelectorAll({CHIP:?}), c => c.textContent);"
                ))?,
                None => Value::Null,
            };
            let held = p.held(g, kb)?;
            // Taken off again (its ✕): the next cells' message goes without it.
            if p.island.is_some() {
                p.eval("document.querySelectorAll('.fa-attach .fa-chip-x').forEach(x => x.click()); return true;")?;
            }
            json!({"text": held["text"], "paste": held["paste"], "offered": offered,
                "chips": chips})
        }
        "uris" => {
            p.clear(g)?;
            let dir = std::env::var_os("RUNNER_TEMP")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join(format!("ime-clip-{}", std::process::id()));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join("yapıştırılan.txt");
            std::fs::write(&file, "bir dosya\n").map_err(|e| e.to_string())?;
            let path = file.to_string_lossy().to_string();
            g.own(json!({"uris": [format!("file://{path}")]}))?;
            kb.press(Key::Ctrl('v'))?;
            let held = p.held(g, kb)?;
            let in_events = match p.island {
                Some((d, _)) => d.call("events", json!({}))?.to_string().contains(&path),
                None => false,
            };
            let _ = std::fs::remove_dir_all(&dir);
            let text = held["text"].as_str().unwrap_or_default();
            json!({"text": held["text"], "path_in_box": text.contains(&path),
                "path_in_events": in_events})
        }
        "log-copy" => {
            if p.island.is_none() {
                return Ok(json!({"no_log": true}));
            }
            p.clear(g)?;
            g.own(json!({ "text": c.text }))?;
            kb.type_keys(&[Key::Ctrl('v'), Key::Return])?;
            let s = json!(c.text);
            if let Some((d, island)) = p.island {
                d.call(
                    "island.wait_for",
                    json!({"island": island, "selector": "#log", "timeout_ms": driven::WAIT_MS,
                        "until": format!("return [...document.querySelectorAll('#log .user .box')].some((b) => b.textContent === {s}) || null;")}),
                )
                .map_err(|e| format!("the sent message is not in the log: {e}"))?;
            }
            let picked = p.eval(&format!(
                "const b = [...document.querySelectorAll('#log .user .box')].reverse().find((x) => x.textContent === {s}); \
                 if (!b) return null; const r = document.createRange(); r.selectNodeContents(b); \
                 const sel = getSelection(); sel.removeAllRanges(); sel.addRange(r); return String(sel);"
            ))?;
            let mut got = copied(p, g, ' ')?;
            got["picked"] = picked;
            got
        }
        other => return Err(format!("no such cell {other}")),
    })
}

/// A cell's verdict: what it left in the island against what the GTK view left, and the
/// cell's own rules where the view has no part.
fn verdict(c: &Cell, app: &Value, view: &Value) -> Vec<String> {
    let mut wrong = Vec::new();
    if let Some(e) = app["error"].as_str() {
        wrong.push(format!("the cell did not finish: {e}"));
        return wrong;
    }
    let mut same = |key: &str| {
        if app[key] != view[key] {
            wrong.push(format!("{key} {}, the GTK view's {}", app[key], view[key]));
        }
    };
    match c.what {
        "paste" | "rich" | "shift-insert" => same("text"),
        "copy" | "cut" => {
            same("text");
            same("clip");
        }
        // GTK 3's text view has no undo: the cut sentence back is the measure.
        "undo" if app["text"] != json!(c.text) => {
            wrong.push(format!(
                "undo left {}, not the cut {:?}",
                app["text"], c.text
            ));
        }
        "menu" => {
            if view["menu_shown"] != true {
                wrong.push("the GTK view showed no menu (the reference failed)".into());
            }
            // The web view's own menu, as on macOS and Windows (k5twq1): the event reaches the
            // page, no handler keeps the menu back, v2's editor menu (which nothing in v3
            // draws) is not asked for, and a menu window opens.
            let page = &app["page"];
            if page.is_null() {
                wrong.push("no context menu event reached the page".into());
            }
            if page["v2menu"] == true {
                wrong.push("v2's chat-clip.js asked for its editor's menu (op: menu)".into());
            }
            if page["prevented"] == true {
                wrong.push("a handler kept the web view's own menu back".into());
            }
            if app["menu_shown"] != true {
                wrong.push("no menu opened".into());
            }
            if app["text"] != json!(c.text) {
                wrong.push(format!("the box held {} after the menu", app["text"]));
            }
        }
        // No picture in GTK 3's text view: the chat's chip for it is the measure.
        "image" if app["chips"] != json!(["image.png"]) => {
            wrong.push(format!(
                "the pasted picture was not taken (chips: {})",
                app["chips"]
            ));
        }
        "uris" if app["path_in_events"] == true => {
            wrong.push("the pasted file's path is in the app's events".into());
        }
        "log-copy" if app["clip"] != json!(c.text) => {
            wrong.push(format!(
                "copied {} from the log, not {:?}",
                app["clip"], c.text
            ));
        }
        _ => {}
    }
    wrong
}

/// The keyboard on the US layout with no input method composing (IBus's own US engine): the
/// clipboard's keys as they are.
fn us_layout() -> Result<(), String> {
    for (program, args) in [
        ("ibus", &["engine", "xkb:us::eng"][..]),
        ("setxkbmap", &["us"][..]),
    ] {
        let out = std::process::Command::new(program)
            .args(args)
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    Ok(())
}

/// Text moves between the clipboard and both islands' boxes as in a GTK text view (y78ybh,
/// UI-S1.8, Linux X11): pasted, copied, cut and the cut undone, in Turkish, Japanese, Chinese and
/// Korean; Shift+Insert; the context menu from the keyboard is the web view's own, as on macOS
/// and Windows, not v2's editor menu; the composer takes rich text as plain text, a picture as an
/// attachment, a file without its path reaching the app's events, and text copied from the
/// chat's log comes out as it was sent; the chat page cannot have the clipboard read with no
/// paste key of the user's. Every cell is done before any verdict (written to
/// `FAUSTIAN_CLIP_OUT` when set).
#[test]
fn the_clipboard_moves_text_in_and_out_of_both_islands_as_of_a_gtk_text_view() {
    let ci = std::env::var("CI").is_ok_and(|v| v == "true");
    let allowed = std::env::var("FAUSTIAN_TEST_MAY_ACTIVATE").is_ok_and(|v| v == "1");
    let ime = std::env::var("FAUSTIAN_TEST_IME").is_ok_and(|v| v == "1");
    if !(ci && allowed && ime) {
        eprintln!(
            "not run: only on a CI runner that lets the window come to the front and has the \
             input methods (CI=true, FAUSTIAN_TEST_MAY_ACTIVATE=1, FAUSTIAN_TEST_IME=1)"
        );
        return;
    }
    us_layout().unwrap_or_else(|e| panic!("{e}"));
    let pops = xkeys::popups_watched().unwrap_or_else(|e| panic!("{e}"));
    let mut g = Gtk::start().unwrap_or_else(|e| panic!("the GTK program: {e}"));
    let all = cells(true);
    let view: Vec<Value> = (|| -> Result<Vec<Value>, String> {
        let kb = Keyboard::new()?;
        kb.focus(g.xid)?;
        g.through_ibus(&kb)?;
        let mut p = Place {
            island: None,
            page: None,
            seen: 0,
        };
        all.iter()
            .map(|c| {
                // The focus given again before each cell, as the IME matrix does.
                kb.focus(g.xid)
                    .and_then(|()| run(c, &mut p, &mut g, &kb, &pops))
                    .map_err(|e| format!("{} {}: {e}", c.what, c.lang))
            })
            .collect()
    })()
    .unwrap_or_else(|e| panic!("the GTK view: {e}"));
    let mut done: Vec<(&'static str, Vec<Value>)> = Vec::new();
    let mut no_key = Value::Null;
    driven::driven(|d| {
        super::to_the_dialog(d, &[g.xid])?;
        for (island, composer) in [("shell", false), ("chat", true)] {
            if composer {
                super::to_the_composer(d)?;
            }
            // The map read after the layout is set.
            us_layout()?;
            let kb = Keyboard::new()?;
            let mut p = Place {
                island: Some((d, island)),
                page: None,
                seen: 0,
            };
            p.seen = p.eval(MARK)?.as_u64().unwrap_or(0);
            if composer {
                no_key = read_without_key(d)?;
            }
            // A cell that cannot finish is a red cell; the box's later cells are not run, as
            // its page may be anywhere, and the cells done so far are kept.
            let mut held = Vec::new();
            for c in cells(composer) {
                match run(&c, &mut p, &mut g, &kb, &pops) {
                    Ok(v) => held.push(v),
                    Err(e) => {
                        held.push(json!({ "error": e }));
                        break;
                    }
                }
            }
            done.push((p.name(), held));
        }
        Ok(())
    });

    let mut table = Vec::new();
    let mut failed = Vec::new();
    let (mut green, mut app_red, mut platform_red) = (0, 0, 0);
    for (place, held) in &done {
        let theirs = cells(*place == "composer");
        for (c, app) in theirs.iter().zip(held) {
            let at = all
                .iter()
                .position(|a| a.what == c.what && a.lang == c.lang && a.text == c.text)
                .expect("every cell of a box is a cell of the view");
            let wrong = verdict(c, app, &view[at]);
            let known = EXPECTED_RED.iter().find(|r| {
                r.place == *place && r.cell == c.what && (r.lang == "*" || r.lang == c.lang)
            });
            let row = json!({"place": place, "cell": c.what, "lang": c.lang, "app": app,
                "view": view[at], "pass": wrong.is_empty(), "wrong": wrong,
                "expected_red": known.map(|r| json!({"kind": r.kind, "why": r.why, "by": r.by}))});
            println!("{row}");
            match (wrong.is_empty(), known) {
                (true, None) => green += 1,
                (false, Some(r)) if r.kind == "platform" => platform_red += 1,
                (false, Some(_)) => app_red += 1,
                (false, None) => failed.push(format!(
                    "{place} {} {}: {}",
                    c.what,
                    c.lang,
                    wrong.join("; ")
                )),
                (true, Some(r)) => failed.push(format!(
                    "{place} {} {}: green, but listed as red ({}); take it out of EXPECTED_RED",
                    c.what, c.lang, r.why
                )),
            }
            table.push(row);
        }
        if held.len() < theirs.len() {
            failed.push(format!(
                "{place}: {} cells not run after the one that did not finish",
                theirs.len() - held.len()
            ));
        }
    }
    // The page's own clip.readFiles, no paste key pressed in its island: refused, nothing read.
    println!("{}", json!({"read_without_key": no_key}));
    if no_key != json!(NO_PASTE_KEY) {
        failed.push(format!(
            "composer: a clipboard read with no paste key was answered {no_key}, not refused"
        ));
    }
    if let Ok(out) = std::env::var("FAUSTIAN_CLIP_OUT") {
        std::fs::write(&out, serde_json::to_string_pretty(&table).unwrap())
            .unwrap_or_else(|e| panic!("{out}: {e}"));
    }
    println!(
        "{} cells: {green} green, {app_red} red by the app's known faults, {platform_red} red by \
         the platform",
        table.len()
    );
    assert!(
        failed.is_empty(),
        "{} of {} cells not as expected:\n{}",
        failed.len(),
        table.len(),
        failed.join("\n")
    );
}

/// The cells of the dialog's box (the ones no host takes part in) in the test page of
/// `nested.rs`, flat and nested, against the GTK view: rows as the matrix's, a cell that did not
/// finish a row of its own.
pub(super) fn in_pages(modes: &[&'static str]) -> Result<Vec<Value>, String> {
    us_layout()?;
    let pops = xkeys::popups_watched()?;
    let mut g = Gtk::start()?;
    let all = cells(false);
    let kb = Keyboard::new()?;
    kb.focus(g.xid)?;
    g.through_ibus(&kb)?;
    let mut view = Vec::new();
    let mut p = Place {
        island: None,
        page: None,
        seen: 0,
    };
    for c in &all {
        view.push(
            kb.focus(g.xid)
                .and_then(|()| run(c, &mut p, &mut g, &kb, &pops))
                .map_err(|e| format!("the GTK view, {} {}: {e}", c.what, c.lang))?,
        );
    }
    let mut rows = Vec::new();
    for &mode in modes {
        let page = WebPage::start(mode)?;
        page.focus(&kb)?;
        let mut p = Place {
            island: None,
            page: Some(&page),
            seen: 0,
        };
        p.seen = p.eval(MARK)?.as_u64().unwrap_or(0);
        let mut stopped = None;
        for (c, v) in all.iter().zip(&view) {
            let app = match &stopped {
                Some(why) => json!({ "error": format!("not run after {why}") }),
                None => match kb
                    .focus(page.xid)
                    .and_then(|()| run(c, &mut p, &mut g, &kb, &pops))
                {
                    Ok(a) => a,
                    Err(e) => {
                        stopped = Some(format!("{} {}", c.what, c.lang));
                        json!({ "error": e })
                    }
                },
            };
            let wrong = verdict(c, &app, v);
            rows.push(
                json!({"table": "clip", "place": format!("page {mode}"), "cell": c.what,
                "lang": c.lang, "app": app, "view": v, "pass": wrong.is_empty(), "wrong": wrong}),
            );
        }
    }
    Ok(rows)
}
