//! The clipboard cells of the matrix at depth 0 (y78ybh, UI-S1.8; plan/03-ui-stack-deep.md
//! §4.6): copy, cut, paste, select all and undo with the keyboard, the context menu from the
//! keyboard (Shift+F10), Shift+Insert, and a paste of rich text, a picture and a file, in the new
//! agent dialog's box and a chat's composer; and text copied from the chat's log. A sentence of
//! each corpus (Turkish, Japanese, Chinese, Korean) goes through.
//!
//! Each cell is done first in a reference box of the OS's own, the measure an island's box is
//! held to, then in each island's box. What is the OS's ([`End`]):
//! - Linux X11 under Xvfb: the GTK program of `ci/ime/reference.py` owns the CLIPBOARD selection
//!   with what a cell pastes and reads what a cell copied, and its text view is the reference;
//!   keys through XTest (`ime/xkeys.rs`).
//! - Windows: the test owns the clipboard and reads it through Win32 (`ime/winclip.rs`), and a
//!   RichEdit control is the reference (`ime/winkeys.rs`); keys through `SendInput`.
//!
//! The boxes are [`Place`]s: the reference's, each island's page box, and GPUI's own text field
//! alone in a window (`super::field`, y78ybh D), with what it has of the cells: copy,
//! cut and paste in the four languages, Shift+Insert, rich text, a picture and a file (it has no
//! undo and no menu).
//!
//! Each wait is for an event: a box's mark at the Pause key, the clipboard's owner changing, a
//! menu window shown or gone. Only on a CI runner, under the same guards as the input method
//! cells.

use super::Red;
use super::driven::{self, Driven};
use super::field::Field;
#[cfg(target_os = "linux")]
use super::nested::WebPage;
use super::plan::Key;
#[cfg(windows)]
use super::winclip::{self, Popup};
#[cfg(target_os = "linux")]
use super::xkeys::{self, Keyboard, Popup};
use serde_json::{Value, json};
#[cfg(target_os = "linux")]
use std::io::{BufRead as _, Write as _};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// How long a context menu is waited for once the key was pressed (one that does not open is
/// the cell's answer), and one that opened for its closing.
const MENU_WAIT: Duration = Duration::from_secs(10);

/// What the clipboard holds before a copy or a cut: the copy shows as its owner changing away
/// from the test's end and the text read then.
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
#[cfg(target_os = "linux")]
const EXPECTED_RED: &[Red] = &[];

/// The red cells of the clipboard matrix on Windows (WebView2), as [`Red`]. GPUI's field takes a
/// pasted file as its path: GPUI's own `ClipboardItem::text()`, where Linux leaves it empty; one
/// behaviour is to be chosen (cd5cck).
#[cfg(windows)]
const EXPECTED_RED: &[Red] = &[Red {
    place: "gpui",
    cell: "uris",
    lang: "*",
    kind: "app",
    why: "GPUI 0.3.0 ClipboardItem::text() falls back to file paths (platform.rs:3427); Windows \
          reads CF_HDROP as ExternalPaths; Linux leaves it empty; behaviour to be chosen, \
          cd5cck; run 52796071144",
    by: "cd5cck",
}];

/// The reference box, as the verdicts name it.
#[cfg(target_os = "linux")]
const REFERENCE: &str = "the GTK view";
#[cfg(windows)]
const REFERENCE: &str = "the RichEdit control";

/// Whether the reference has an undo of its own (GTK 3's text view has none: the cut sentence
/// back is the measure there).
#[cfg(target_os = "linux")]
const REFERENCE_UNDOES: bool = false;
#[cfg(windows)]
const REFERENCE_UNDOES: bool = true;

/// Whether the reference opens a context menu at Shift+F10 (a RichEdit control has none of its
/// own: the island's menu has its own rule only).
#[cfg(target_os = "linux")]
const REFERENCE_MENU: bool = true;
#[cfg(windows)]
const REFERENCE_MENU: bool = false;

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

/// The keys of the cells, typed through the OS into the window with the keyboard; and the menus
/// that open, as the OS knows them.
trait Keys {
    fn press(&self, k: Key) -> Result<(), String>;
    fn type_keys(&self, keys: &[Key]) -> Result<(), String> {
        keys.iter().try_for_each(|&k| self.press(k))
    }
    /// A menu window as words: its class, kind or program.
    fn describe(&self, w: u32) -> String;
    /// A picture of menu `w` as PNG at `to`, off the runner's own screen; where the menu was.
    fn picture(&self, _w: u32, _to: &std::path::Path) -> Result<String, String> {
        Err("no picture taken here".into())
    }
}

#[cfg(target_os = "linux")]
impl Keys for Keyboard {
    fn press(&self, k: Key) -> Result<(), String> {
        Keyboard::press(self, k)
    }
    fn describe(&self, w: u32) -> String {
        Keyboard::describe(self, w)
    }
    fn picture(&self, w: u32, to: &std::path::Path) -> Result<String, String> {
        Keyboard::picture(self, w, to)
    }
}

#[cfg(windows)]
impl Keys for winclip::Keys {
    fn press(&self, k: Key) -> Result<(), String> {
        winclip::Keys::press(self, k)
    }
    fn describe(&self, w: u32) -> String {
        winclip::describe(w)
    }
    fn picture(&self, w: u32, to: &std::path::Path) -> Result<String, String> {
        winclip::picture(w, to)
    }
}

/// The OS's end of the cells: the clipboard's other end (it writes what a cell pastes and reads
/// what a cell copied) and the reference box.
trait End {
    /// The clipboard holding what `own` says: `text`, `html` (with `text`), `image`, `uris`.
    fn own(&mut self, own: Value) -> Result<(), String>;
    /// Ready to see the clipboard's owner change (a copy), after [`End::own`].
    fn await_owner(&mut self) -> Result<(), String>;
    /// Whether the owner changed since [`End::await_owner`], waited for.
    fn owner_changed(&mut self) -> Result<Value, String>;
    /// What the clipboard holds: `text`, and the `targets` it offers.
    fn read(&mut self) -> Result<Value, String>;
    /// Shift+Insert's other source (X's PRIMARY selection) holding `text`; false where there
    /// is none.
    fn primary(&mut self, text: &str) -> Result<bool, String>;
    /// The reference box given the keyboard.
    fn view_focus(&mut self) -> Result<(), String>;
    fn view_clear(&mut self) -> Result<(), String>;
    /// What the reference box held at the Pause key just pressed.
    fn view_held(&mut self) -> Result<Value, String>;
    /// What the reference box cut, as the islands' boxes are held to it.
    fn view_cut(&self, clip: Value) -> Value {
        clip
    }
    /// The keyboard for the islands, set up for them (Linux: the US layout, its map read).
    fn island_keys(&mut self) -> Result<Box<dyn Keys>, String>;
    /// The keyboard for the reference.
    fn view_keys(&mut self) -> Result<Box<dyn Keys>, String>;
    /// The test's own windows, none of them the app's.
    fn own_windows(&self) -> Vec<u32>;
}

/// How long a Pause key is waited for in the GTK view while IBus may not have the window yet.
#[cfg(target_os = "linux")]
const PAUSE_WAIT_MS: u64 = 10_000;

/// The GTK program: its text view, and the clipboard's other end.
#[cfg(target_os = "linux")]
struct Gtk {
    child: std::process::Child,
    /// Its lines, read by a thread of their own: an answer that does not come is an error
    /// after the driver's wait, not a run that hangs.
    lines: Receiver<std::io::Result<String>>,
    xid: u32,
}

#[cfg(target_os = "linux")]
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
        self.line_within(driven::WAIT_MS)?
            .ok_or_else(|| format!("the GTK program said nothing in {} ms", driven::WAIT_MS))
    }

    /// Its next line within `ms`, or none.
    fn line_within(&mut self, ms: u64) -> Result<Option<Value>, String> {
        let l = match self.lines.recv_timeout(Duration::from_millis(ms)) {
            Ok(l) => l.map_err(|e| e.to_string())?,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return Ok(None),
            Err(_) => return Err("the GTK program ended".into()),
        };
        serde_json::from_str(&l)
            .map(Some)
            .map_err(|e| format!("{l}: {e}"))
    }

    /// The view given the keyboard, and Pause keys until IBus has its keys (its answer says the
    /// Pause came through IBus), five at most: before, a key comes to the view without IBus, and
    /// a paste raced the Pause after it (run 52748646674: the first paste left the view empty).
    /// A Pause in that window can be lost with no answer (run 52753559022), so each one is
    /// waited for a while only; a late answer is read off before the cells, up to the answer of
    /// an order sent after the last one.
    fn through_ibus(&mut self) -> Result<(), String> {
        let kb = Keyboard::new()?;
        kb.focus(self.xid)?;
        let mut took = false;
        for _ in 0..5 {
            kb.press(Key::Pause)?;
            if let Some(said) = self.line_within(PAUSE_WAIT_MS)?
                && said["ibus"] == true
            {
                took = true;
                break;
            }
        }
        if !took {
            return Err(
                "IBus never took the GTK view's window: no Pause of five came through it".into(),
            );
        }
        let stdin = self.child.stdin.as_mut().ok_or("no stdin")?;
        writeln!(stdin, "{}", json!({"keep": true})).map_err(|e| e.to_string())?;
        stdin.flush().map_err(|e| e.to_string())?;
        while self.line()?.get("keep").is_none() {}
        Ok(())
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
}

#[cfg(target_os = "linux")]
impl Drop for Gtk {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

#[cfg(target_os = "linux")]
impl End for Gtk {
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
    fn await_owner(&mut self) -> Result<(), String> {
        self.ask(json!({"await_owner": true})).map(drop)
    }
    fn owner_changed(&mut self) -> Result<Value, String> {
        Ok(self.line()?["owner_changed"].clone())
    }
    fn read(&mut self) -> Result<Value, String> {
        self.ask(json!({"read": true}))
    }
    fn primary(&mut self, text: &str) -> Result<bool, String> {
        self.ask(json!({ "primary": text })).map(|_| true)
    }
    fn view_focus(&mut self) -> Result<(), String> {
        Keyboard::new()?.focus(self.xid)
    }
    fn view_clear(&mut self) -> Result<(), String> {
        self.ask(json!({"clear": true})).map(drop)
    }
    fn view_held(&mut self) -> Result<Value, String> {
        self.line()
    }
    fn island_keys(&mut self) -> Result<Box<dyn Keys>, String> {
        // The map read after the layout is set.
        us_layout()?;
        Ok(Box::new(Keyboard::new()?))
    }
    fn view_keys(&mut self) -> Result<Box<dyn Keys>, String> {
        Ok(Box::new(Keyboard::new()?))
    }
    fn own_windows(&self) -> Vec<u32> {
        vec![self.xid]
    }
}

/// The test's own end on Windows: the clipboard through Win32, and a RichEdit control that keeps
/// its text at a Pause key.
#[cfg(windows)]
struct Win {
    clip: winclip::Clipboard,
    view: super::winkeys::RichEdit,
}

#[cfg(windows)]
impl Win {
    fn start() -> Result<Self, String> {
        let clip = winclip::Clipboard::start()?;
        let view = super::winkeys::RichEdit::start()?;
        view.keep();
        Ok(Win { clip, view })
    }
}

#[cfg(windows)]
impl End for Win {
    fn own(&mut self, own: Value) -> Result<(), String> {
        self.clip.own(own)
    }
    /// The change is any after the test's own last write ([`winclip::Clipboard::own`]).
    fn await_owner(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn owner_changed(&mut self) -> Result<Value, String> {
        Ok(json!(self.clip.owner_changed()))
    }
    fn read(&mut self) -> Result<Value, String> {
        self.clip.read()
    }
    /// Windows has no other selection: Shift+Insert pastes the clipboard.
    fn primary(&mut self, _text: &str) -> Result<bool, String> {
        Ok(false)
    }
    fn view_focus(&mut self) -> Result<(), String> {
        self.view.to_the_front()
    }
    fn view_clear(&mut self) -> Result<(), String> {
        self.view.clear()
    }
    fn view_held(&mut self) -> Result<Value, String> {
        let h = self.view.held()?;
        Ok(json!({"text": h.text}))
    }
    /// One "\r\n" off the end only: RichEdit always ends in a paragraph mark of its own, which a
    /// cut of all of it takes along (a copy does not) and a page's box does not have.
    fn view_cut(&self, clip: Value) -> Value {
        match clip.as_str().and_then(|t| t.strip_suffix("\r\n")) {
            Some(t) => json!(t),
            None => clip,
        }
    }
    fn island_keys(&mut self) -> Result<Box<dyn Keys>, String> {
        Ok(Box::new(winclip::Keys))
    }
    fn view_keys(&mut self) -> Result<Box<dyn Keys>, String> {
        Ok(Box::new(winclip::Keys))
    }
    fn own_windows(&self) -> Vec<u32> {
        Vec::new()
    }
}

/// A box a cell is done in: the reference's, an island's page box, GPUI's own text field.
trait Place {
    /// `view`, `dialog`, `composer`, `gpui`: as the table and [`Red`] name it.
    fn name(&self) -> &'static str;
    /// Whether its cells go on past the menu: rich text, a picture, a file, the log's copy.
    fn composer(&self) -> bool;
    /// The box emptied, as a cell's start (not one of the cells' keys).
    fn clear(&mut self, end: &mut dyn End) -> Result<(), String>;
    /// What the box holds now (its mark at a Pause key): `text`, and what reached its page.
    fn held(&mut self, end: &mut dyn End, kb: &dyn Keys) -> Result<Value, String>;
    /// Its island, where it has one, for what the cells read off the app.
    fn page(&self) -> Option<(&Driven<'_>, &'static str)> {
        None
    }
    /// Whether its box is a web page's: an island's, or the test page's (`nested.rs`).
    fn web(&self) -> bool {
        self.page().is_some()
    }
    /// A script run in its page.
    fn eval(&self, js: &str) -> Result<Value, String> {
        match self.page() {
            Some((d, "shell")) => d.shell(js),
            Some((d, _)) => d.chat(js),
            None => Err("no page".into()),
        }
    }
    /// `until` run in its page until its value is truthy, for `ms` at most.
    fn wait(&self, until: &str, ms: u64) -> Result<(), String> {
        let (d, island) = self.page().ok_or("no page")?;
        d.call(
            "island.wait_for",
            json!({"island": island, "selector": "body", "timeout_ms": ms, "until": until}),
        )
        .map(drop)
    }
}

/// The reference box ([`End`]'s).
struct View;

impl Place for View {
    fn name(&self) -> &'static str {
        "view"
    }
    fn composer(&self) -> bool {
        true
    }
    fn clear(&mut self, end: &mut dyn End) -> Result<(), String> {
        end.view_clear()
    }
    fn held(&mut self, end: &mut dyn End, kb: &dyn Keys) -> Result<Value, String> {
        kb.press(Key::Pause)?;
        end.view_held()
    }
}

/// An island's focused box.
struct Island<'a> {
    d: &'a Driven<'a>,
    island: &'static str,
    /// The page's marks so far.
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

/// A chip over the chat's box for a file ready for the next message: its name.
const CHIP: &str = ".fa-attach .fa-chip.ready .fa-chip-nm";

/// The focused box emptied, as a cell's start (not one of the cells' keys).
const CLEAR: &str = "const box = document.activeElement; \
    if (!box || !('value' in box)) return false; \
    box.value = ''; box.dispatchEvent(new Event('input', { bubbles: true })); return true;";

impl<'a> Island<'a> {
    fn new(d: &'a Driven<'a>, island: &'static str) -> Result<Self, String> {
        let mut p = Island { d, island, seen: 0 };
        p.seen = p.eval(MARK)?.as_u64().unwrap_or(0);
        Ok(p)
    }
}

impl Place for Island<'_> {
    fn name(&self) -> &'static str {
        match self.island {
            "shell" => "dialog",
            _ => "composer",
        }
    }
    fn composer(&self) -> bool {
        self.island != "shell"
    }
    fn clear(&mut self, _end: &mut dyn End) -> Result<(), String> {
        match self.eval(CLEAR)? {
            Value::Bool(true) => Ok(()),
            other => Err(format!("no box has the focus to empty ({other})")),
        }
    }
    fn held(&mut self, _end: &mut dyn End, kb: &dyn Keys) -> Result<Value, String> {
        kb.press(Key::Pause)?;
        self.seen += 1;
        marked(self, self.seen)
    }
    fn page(&self) -> Option<(&Driven<'_>, &'static str)> {
        Some((self.d, self.island))
    }
}

/// A web page's mark number `n` (at the Pause key just pressed), waited for.
fn marked(p: &dyn Place, n: u64) -> Result<Value, String> {
    p.wait(
        &format!("return (window.__clip || []).length >= {n} || null;"),
        driven::WAIT_MS,
    )
    .map_err(|e| format!("no mark from the page: {e}"))?;
    p.eval(&format!("return window.__clip[{}];", n - 1))
}

/// The test page's box (`nested.rs`), flat or in a frame: as an island's, with no app behind it.
#[cfg(target_os = "linux")]
struct TestPage<'a> {
    page: &'a WebPage,
    /// The page's marks so far.
    seen: u64,
}

#[cfg(target_os = "linux")]
impl Place for TestPage<'_> {
    fn name(&self) -> &'static str {
        self.page.mode
    }
    fn composer(&self) -> bool {
        false
    }
    fn clear(&mut self, _end: &mut dyn End) -> Result<(), String> {
        match self.eval(CLEAR)? {
            Value::Bool(true) => Ok(()),
            other => Err(format!("no box has the focus to empty ({other})")),
        }
    }
    fn held(&mut self, _end: &mut dyn End, kb: &dyn Keys) -> Result<Value, String> {
        kb.press(Key::Pause)?;
        self.seen += 1;
        marked(self, self.seen)
    }
    fn web(&self) -> bool {
        true
    }
    fn eval(&self, js: &str) -> Result<Value, String> {
        self.page.eval(js)
    }
    fn wait(&self, until: &str, ms: u64) -> Result<(), String> {
        self.page.wait(until, ms).map(drop)
    }
}

/// GPUI's own text field alone in a window ([`Field`]): it says what it holds at Shift+Pause and
/// keeps it (a copy and a cut take what the paste before them left); at a Pause it empties
/// itself too, so a Pause and its line are its clearing. On Windows, where GPUI gives Pause no
/// key, the field's own thread makes it F24 for GPUI, the IME matrix's path.
#[cfg(any(target_os = "linux", windows))]
struct Gpui<'a> {
    field: &'a mut Field,
    /// The keys of its clearing, as the cells'.
    kb: Box<dyn Keys>,
}

#[cfg(any(target_os = "linux", windows))]
impl Place for Gpui<'_> {
    fn name(&self) -> &'static str {
        "gpui"
    }
    fn composer(&self) -> bool {
        false
    }
    fn clear(&mut self, _end: &mut dyn End) -> Result<(), String> {
        self.kb.press(Key::Pause)?;
        self.field.line().map(drop)
    }
    fn held(&mut self, _end: &mut dyn End, kb: &dyn Keys) -> Result<Value, String> {
        kb.press(Key::ShiftPause)?;
        self.field.line()
    }
}

/// The cells of GPUI's field, in order: for each sentence, pasted in, copied out, cut; then
/// Shift+Insert, rich text, a picture and a file pasted.
fn field_cells() -> Vec<Cell> {
    let mut list: Vec<Cell> = Vec::new();
    for (lang, text) in sentences() {
        for what in ["paste", "copy", "cut"] {
            list.push(Cell {
                what,
                lang,
                text: text.clone(),
            });
        }
    }
    list.extend(
        cells(true)
            .into_iter()
            .filter(|c| matches!(c.what, "shift-insert" | "rich" | "image" | "uris")),
    );
    list
}

/// The field's window given the keyboard: the X input focus (Linux), the foreground (Windows).
#[cfg(target_os = "linux")]
fn field_front(window: isize) -> Result<(), String> {
    Keyboard::new()?.focus(window as u32)
}
#[cfg(windows)]
fn field_front(window: isize) -> Result<(), String> {
    super::winkeys::to_the_front(window).map_err(|e| format!("GPUI's field {e}"))
}

/// Where the keyboard was when a cell of GPUI's field did not finish (Windows: the foreground
/// window and the layout), for the run's account of it.
#[cfg(windows)]
fn keyboard_now() -> String {
    format!(
        " (the foreground window {}, the layout {})",
        super::winkeys::foreground(),
        super::winkeys::Keyboard::active()
    )
}
#[cfg(target_os = "linux")]
fn keyboard_now() -> String {
    String::new()
}

/// Every cell of GPUI's field done, once the app is closed: its window given the keyboard
/// before each cell, as the reference's. A cell that cannot finish ends them, as in an island.
fn field_done(end: &mut dyn End, pops: &Receiver<Popup>) -> Vec<Value> {
    let mut held = Vec::new();
    let done = (|| -> Result<(), String> {
        // Linux: the US layout set, as for the islands, before the field's window maps.
        let kb = end.island_keys()?;
        let mut field = Field::start(&end.own_windows())?;
        let window = field.window;
        let mut p = Gpui {
            field: &mut field,
            kb: end.island_keys()?,
        };
        for c in field_cells() {
            match field_front(window).and_then(|()| run(&c, &mut p, end, kb.as_ref(), pops)) {
                Ok(v) => held.push(v),
                Err(e) => {
                    held.push(json!({ "error": format!("{e}{}", keyboard_now()) }));
                    break;
                }
            }
        }
        Ok(())
    })();
    if let Err(e) = done {
        held.push(json!({ "error": e }));
    }
    held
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

/// Whether `answer` to a read with no paste key is a refusal: on Linux the host's own code; on
/// Windows, where the host reads no clipboard for the page, anything but a read.
fn refused(answer: &Value) -> bool {
    if cfg!(target_os = "linux") {
        answer == &json!(NO_PASTE_KEY)
    } else {
        answer != &json!("read") && !answer.is_null()
    }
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

/// Whether `path` is in `events` (as JSON, where a Windows path's backslashes are doubled).
fn path_in(events: &Value, path: &str) -> bool {
    let all = events.to_string();
    let escaped = json!(path).to_string();
    all.contains(path) || all.contains(escaped.trim_matches('"'))
}

/// One cell done in `p`: what it left, as the verdict reads it.
fn run(
    c: &Cell,
    p: &mut dyn Place,
    end: &mut dyn End,
    kb: &dyn Keys,
    pops: &Receiver<Popup>,
) -> Result<Value, String> {
    let copied = |p: &mut dyn Place, end: &mut dyn End, last: char| -> Result<Value, String> {
        end.own(json!({ "text": BEFORE }))?;
        end.await_owner()?;
        if last != ' ' {
            kb.type_keys(&[Key::Ctrl('a'), Key::Ctrl(last)])?;
        } else {
            kb.press(Key::Ctrl('c'))?;
        }
        let changed = end.owner_changed()?;
        let mut clip = end.read()?["text"].clone();
        // RichEdit's paragraph mark (Windows): the reference's own, not GPUI's field's.
        if last == 'x' && p.name() == "view" {
            clip = end.view_cut(clip);
        }
        let held = p.held(end, kb)?;
        Ok(json!({"text": held["text"], "clip": clip, "owner_changed": changed}))
    };
    let island = p.web();
    Ok(match c.what {
        "paste" | "rich" => {
            p.clear(end)?;
            end.own(if c.what == "rich" {
                json!({"html": "<b>kalın</b> metin", "text": c.text})
            } else {
                json!({ "text": c.text })
            })?;
            kb.press(Key::Ctrl('v'))?;
            let held = p.held(end, kb)?;
            json!({"text": held["text"], "paste": held["paste"]})
        }
        "copy" => copied(p, end, 'c')?,
        "cut" => copied(p, end, 'x')?,
        "undo" => {
            // Whether the page's editor had the cut to undo, and whether its own undo command
            // brings it back where the key did not: the engine's binding or its stack.
            let can_undo = match island {
                true => p.eval("return document.queryCommandEnabled('undo');")?,
                false => Value::Null,
            };
            kb.press(Key::Ctrl('z'))?;
            let held = p.held(end, kb)?;
            let by_command = match island {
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
            p.clear(end)?;
            end.own(json!({ "text": c.text }))?;
            let primary = end.primary("PRIMARY")?;
            kb.press(Key::ShiftInsert)?;
            let text = p.held(end, kb)?["text"].clone();
            let from = match text.as_str() {
                Some(t) if t == c.text => "CLIPBOARD",
                Some("PRIMARY") if primary => "PRIMARY",
                _ => "neither",
            };
            json!({"text": text, "from": from})
        }
        "menu" => {
            p.clear(end)?;
            end.own(json!({ "text": c.text }))?;
            kb.press(Key::Ctrl('v'))?;
            while pops.try_recv().is_ok() {}
            let before = match p.page() {
                Some((d, _)) => d.last_seq()?,
                None => 0,
            };
            kb.press(Key::ShiftF10)?;
            // The event at the page, then the menu window; what the page did with the event is
            // read after both, so a message v2's chat-clip.js posted has been delivered.
            if p.web() {
                // No event within MENU_WAIT is the cell's answer (the page reads null below).
                let _ = p.wait(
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
            let said: Vec<Value> = match p.page() {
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
            let picture = menu.and_then(|w| menu_picture(kb, w, p.name()));
            if let Some(w) = menu {
                kb.press(Key::Escape)?;
                gone(pops, w)?;
            }
            let held = p.held(end, kb)?;
            json!({"text": held["text"], "menu_shown": menu.is_some(), "page": page,
                "window": window, "picture": picture, "app_said": said, "dialog": held["dialog"]})
        }
        "image" => {
            p.clear(end)?;
            end.own(json!({"image": true}))?;
            // What the clipboard offers for the picture, as the test's end reads it back.
            let offered = end.read()?["targets"].clone();
            kb.press(Key::Ctrl('v'))?;
            // A pasted picture is a chip over the box once the app has it, ready for the next
            // message (WebKitGTK gives the page none: the host reads it off the clipboard).
            if p.web() {
                let _ = p.wait(&format!("return document.querySelector({CHIP:?});"), 30_000);
            }
            let chips = match island {
                true => p.eval(&format!(
                    "return Array.from(document.querySelectorAll({CHIP:?}), c => c.textContent);"
                ))?,
                false => Value::Null,
            };
            let held = p.held(end, kb)?;
            // Taken off again (its ✕): the next cells' message goes without it.
            if island {
                p.eval(
                    "document.querySelectorAll('.fa-attach .fa-chip-x').forEach(x => x.click()); return true;",
                )?;
            }
            json!({"text": held["text"], "paste": held["paste"], "offered": offered,
                "chips": chips})
        }
        "uris" => {
            p.clear(end)?;
            let dir = std::env::var_os("RUNNER_TEMP")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join(format!("ime-clip-{}", std::process::id()));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let file = dir.join("yapıştırılan.txt");
            std::fs::write(&file, "bir dosya\n").map_err(|e| e.to_string())?;
            let path = file.to_string_lossy().to_string();
            end.own(json!({"uris": [format!("file://{path}")]}))?;
            kb.press(Key::Ctrl('v'))?;
            let held = p.held(end, kb)?;
            let in_events = match p.page() {
                Some((d, _)) => path_in(&d.call("events", json!({}))?, &path),
                None => false,
            };
            let _ = std::fs::remove_dir_all(&dir);
            let text = held["text"].as_str().unwrap_or_default();
            json!({"text": held["text"], "paste": held["paste"],
                "path_in_box": text.contains(&path), "path_in_events": in_events})
        }
        "log-copy" => {
            let Some((_, island)) = p.page() else {
                return Ok(json!({"no_log": true}));
            };
            p.clear(end)?;
            end.own(json!({ "text": c.text }))?;
            kb.type_keys(&[Key::Ctrl('v'), Key::Return])?;
            let s = json!(c.text);
            let (d, _) = p.page().ok_or("no page")?;
            d.call(
                "island.wait_for",
                json!({"island": island, "selector": "#log", "timeout_ms": driven::WAIT_MS,
                    "until": format!("return [...document.querySelectorAll('#log .user .box')].some((b) => b.textContent === {s}) || null;")}),
            )
            .map_err(|e| format!("the sent message is not in the log: {e}"))?;
            let picked = p.eval(&format!(
                    "const b = [...document.querySelectorAll('#log .user .box')].reverse().find((x) => x.textContent === {s}); \
                     if (!b) return null; const r = document.createRange(); r.selectNodeContents(b); \
                     const sel = getSelection(); sel.removeAllRanges(); sel.addRange(r); return String(sel);"
                ),
            )?;
            let mut got = copied(p, end, ' ')?;
            got["picked"] = picked;
            got
        }
        other => return Err(format!("no such cell {other}")),
    })
}

/// A picture of menu `w` next to the run's clip.json (`FAUSTIAN_CLIP_OUT`): where it went, or
/// why not.
fn menu_picture(kb: &dyn Keys, w: u32, place: &str) -> Option<String> {
    let out = std::env::var("FAUSTIAN_CLIP_OUT").ok()?;
    let to = std::path::Path::new(&out).with_file_name(format!("clip-menu-{place}.png"));
    Some(kb.picture(w, &to).map_or_else(
        |e| format!("no picture: {e}"),
        |at| format!("{}, menu at {at}", to.display()),
    ))
}

/// A cell's verdict: what it left in the island against what the reference left, and the cell's
/// own rules where the reference has no part.
fn verdict(place: &str, c: &Cell, app: &Value, view: &Value) -> Vec<String> {
    let mut wrong = Vec::new();
    if let Some(e) = app["error"].as_str() {
        wrong.push(format!("the cell did not finish: {e}"));
        return wrong;
    }
    // GPUI's field takes text only: a picture pasted leaves it as it was.
    if place == "gpui" && c.what == "image" {
        if app["text"] != json!("") {
            wrong.push(format!(
                "a pasted picture left {} in the field",
                app["text"]
            ));
        }
        return wrong;
    }
    let mut same = |key: &str| {
        if app[key] != view[key] {
            wrong.push(format!("{key} {}, {REFERENCE}'s {}", app[key], view[key]));
        }
    };
    match c.what {
        "paste" | "rich" | "shift-insert" => same("text"),
        "copy" | "cut" => {
            same("text");
            same("clip");
        }
        "undo" if REFERENCE_UNDOES => {
            same("text");
            if view["text"] != json!(c.text) {
                wrong.push(format!(
                    "{REFERENCE}'s undo left {}, not the cut {:?} (the reference failed)",
                    view["text"], c.text
                ));
            }
        }
        // No undo in the reference: the cut sentence back is the measure.
        "undo" if app["text"] != json!(c.text) => {
            wrong.push(format!(
                "undo left {}, not the cut {:?}",
                app["text"], c.text
            ));
        }
        "menu" => {
            if REFERENCE_MENU && view["menu_shown"] != true {
                wrong.push(format!("{REFERENCE} showed no menu (the reference failed)"));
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
        // No picture in the reference's text: the chat's chip for it is the measure.
        "image" if app["chips"] != json!(["image.png"]) => {
            wrong.push(format!(
                "the pasted picture was not taken (chips: {})",
                app["chips"]
            ));
        }
        // GPUI's field and a file: as the reference (no events to look in).
        "uris" if place == "gpui" => same("text"),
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
#[cfg(target_os = "linux")]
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

/// The OS's end and its menus, started.
#[cfg(target_os = "linux")]
fn start() -> Result<(Box<dyn End>, Receiver<Popup>), String> {
    us_layout()?;
    let pops = xkeys::popups_watched()?;
    let mut g = Gtk::start().map_err(|e| format!("the GTK program: {e}"))?;
    g.through_ibus()?;
    Ok((Box::new(g), pops))
}

#[cfg(windows)]
fn start() -> Result<(Box<dyn End>, Receiver<Popup>), String> {
    let pops = winclip::popups_watched()?;
    let w = Win::start().map_err(|e| format!("the test's end: {e}"))?;
    Ok((Box::new(w), pops))
}

/// The cells of the dialog's box (the ones no host takes part in) in the test page of
/// `nested.rs`, in each of `modes` (flat, nested), against the GTK view: rows as the matrix's, a
/// cell that did not finish a row of its own.
#[cfg(target_os = "linux")]
pub(super) fn in_pages(modes: &[&'static str]) -> Result<Vec<Value>, String> {
    let (mut end, pops) = start()?;
    let end: &mut dyn End = end.as_mut();
    let all = cells(false);
    let kb = end.view_keys()?;
    let mut view = Vec::new();
    for c in &all {
        view.push(
            end.view_focus()
                .and_then(|()| run(c, &mut View, end, kb.as_ref(), &pops))
                .map_err(|e| format!("{REFERENCE}, {} {}: {e}", c.what, c.lang))?,
        );
    }
    let kb = Keyboard::new()?;
    let mut rows = Vec::new();
    for &mode in modes {
        let page = WebPage::start(mode)?;
        page.focus(&kb)?;
        let mut p = TestPage {
            page: &page,
            seen: 0,
        };
        p.seen = p.eval(MARK)?.as_u64().unwrap_or(0);
        let mut stopped = None;
        for (c, v) in all.iter().zip(&view) {
            let app = match &stopped {
                Some(why) => json!({ "error": format!("not run after {why}") }),
                None => match kb
                    .focus(page.xid)
                    .and_then(|()| run(c, &mut p, end, &kb, &pops))
                {
                    Ok(a) => a,
                    Err(e) => {
                        stopped = Some(format!("{} {}", c.what, c.lang));
                        json!({ "error": e })
                    }
                },
            };
            let wrong = verdict(p.name(), c, &app, v);
            rows.push(
                json!({"table": "clip", "place": format!("page {mode}"), "cell": c.what,
                "lang": c.lang, "app": app, "view": v, "pass": wrong.is_empty(), "wrong": wrong}),
            );
        }
    }
    Ok(rows)
}

/// Whether the cells run here: only on a CI runner that lets the window come to the front and
/// has the input methods.
fn runs_here() -> bool {
    let ci = std::env::var("CI").is_ok_and(|v| v == "true");
    let allowed = std::env::var("FAUSTIAN_TEST_MAY_ACTIVATE").is_ok_and(|v| v == "1");
    let ime = std::env::var("FAUSTIAN_TEST_IME").is_ok_and(|v| v == "1");
    if !(ci && allowed && ime) {
        eprintln!(
            "not run: only on a CI runner that lets the window come to the front and has the \
             input methods (CI=true, FAUSTIAN_TEST_MAY_ACTIVATE=1, FAUSTIAN_TEST_IME=1)"
        );
    }
    ci && allowed && ime
}

/// Every cell done in the reference, then in the dialog's box and a chat's composer, before any
/// verdict (the table written to `FAUSTIAN_CLIP_OUT` when set).
fn clipboard_cells() {
    let (mut end, pops) = start().unwrap_or_else(|e| panic!("{e}"));
    let end: &mut dyn End = end.as_mut();
    let all = cells(true);
    let view: Vec<Value> = (|| -> Result<Vec<Value>, String> {
        let kb = end.view_keys()?;
        end.view_focus()?;
        let mut p = View;
        all.iter()
            .map(|c| {
                // The focus given again before each cell, as the IME matrix does.
                end.view_focus()
                    .and_then(|()| run(c, &mut p, end, kb.as_ref(), &pops))
                    .map_err(|e| format!("{} {}: {e}", c.what, c.lang))
            })
            .collect()
    })()
    .unwrap_or_else(|e| panic!("{REFERENCE}: {e}"));
    for (c, v) in all.iter().zip(&view) {
        println!("{REFERENCE}, {} {}: {v}", c.what, c.lang);
    }
    let mut done: Vec<(&'static str, bool, Vec<Value>)> = Vec::new();
    let mut no_key = Value::Null;
    let mine = end.own_windows();
    driven::driven(|d| {
        super::to_the_dialog(d, &mine)?;
        for island in ["shell", "chat"] {
            if island == "chat" {
                super::to_the_composer(d)?;
            }
            let kb = end.island_keys()?;
            let mut p = Island::new(d, island)?;
            if p.composer() {
                no_key = read_without_key(d)?;
            }
            // A cell that cannot finish is a red cell; the box's later cells are not run, as
            // its page may be anywhere, and the cells done so far are kept.
            let mut held = Vec::new();
            for c in cells(p.composer()) {
                match run(&c, &mut p, end, kb.as_ref(), &pops) {
                    Ok(v) => held.push(v),
                    Err(e) => {
                        held.push(json!({ "error": e }));
                        break;
                    }
                }
            }
            done.push((p.name(), p.composer(), held));
        }
        Ok(())
    });
    done.push(("gpui", false, field_done(end, &pops)));

    let mut table = Vec::new();
    let mut failed = Vec::new();
    let (mut green, mut app_red, mut platform_red, mut test_red) = (0, 0, 0, 0);
    for (place, composer, held) in &done {
        let theirs = match *place {
            "gpui" => field_cells(),
            _ => cells(*composer),
        };
        for (c, app) in theirs.iter().zip(held) {
            let at = all
                .iter()
                .position(|a| a.what == c.what && a.lang == c.lang && a.text == c.text)
                .expect("every cell of a box is a cell of the view");
            let wrong = verdict(place, c, app, &view[at]);
            let known = EXPECTED_RED.iter().find(|r| {
                (r.place == "*" || r.place == *place)
                    && (r.cell == "*" || r.cell == c.what)
                    && (r.lang == "*" || r.lang == c.lang)
            });
            let row = json!({"place": place, "cell": c.what, "lang": c.lang, "app": app,
                "view": view[at], "pass": wrong.is_empty(), "wrong": wrong,
                "expected_red": known.map(|r| json!({"kind": r.kind, "why": r.why, "by": r.by}))});
            println!("{row}");
            match (wrong.is_empty(), known) {
                (true, None) => green += 1,
                (false, Some(r)) if r.kind == "platform" => platform_red += 1,
                (false, Some(r)) if r.kind == "test" => test_red += 1,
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
    if !refused(&no_key) {
        failed.push(format!(
            "composer: a clipboard read with no paste key was answered {no_key}, not refused"
        ));
    }
    let out = std::env::var("FAUSTIAN_CLIP_OUT").ok();
    if let Some(out) = &out {
        std::fs::write(out, serde_json::to_string_pretty(&table).unwrap())
            .unwrap_or_else(|e| panic!("{out}: {e}"));
    }
    super::summary(&table, out.as_deref());
    println!(
        "{} cells: {green} green, {app_red} red by the app's known faults, {platform_red} red by \
         the platform, {test_red} red by the test's setup",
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

/// Text moves between the clipboard and both islands' boxes as in a GTK text view (y78ybh,
/// UI-S1.8, Linux X11): pasted, copied, cut and the cut undone, in Turkish, Japanese, Chinese and
/// Korean; Shift+Insert; the context menu from the keyboard is the web view's own, as on macOS
/// and Windows, not v2's editor menu; the composer takes rich text as plain text, a picture as an
/// attachment, a file without its path reaching the app's events, and text copied from the
/// chat's log comes out as it was sent; the chat page cannot have the clipboard read with no
/// paste key of the user's. GPUI's own text field then does what it has of these (y78ybh D):
/// copy, cut and paste in the four languages, Shift+Insert, rich text as plain text, a picture
/// and a file as the GTK view takes them. Every cell is done before any verdict (written to
/// `FAUSTIAN_CLIP_OUT` when set).
#[cfg(target_os = "linux")]
#[test]
fn the_clipboard_moves_text_in_and_out_of_both_islands_as_of_a_gtk_text_view() {
    if runs_here() {
        clipboard_cells();
    }
}

/// Text moves between the clipboard and both islands' boxes as in a RichEdit control (y78ybh,
/// UI-S1.8, Windows, WebView2): the same cells as on Linux, the clipboard written and read
/// through Win32 by the test; the cut undone is held to the control's own undo; Shift+Insert
/// pastes the clipboard (Windows has no other selection); the context menu is the web view's
/// own (the control has none), its picture next to the run's clip.json. GPUI's own text field
/// then does what it has of these, as on Linux (y78ybh D3), its mark the same Pause the IME
/// matrix's field gets.
#[cfg(windows)]
#[test]
fn the_clipboard_moves_text_in_and_out_of_both_islands_as_of_a_rich_edit() {
    if runs_here() {
        clipboard_cells();
    }
}
