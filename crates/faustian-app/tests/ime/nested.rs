//! Depth 0 against a nested frame (y78ybh, UI-S1.8; plan/03-ui-stack-deep.md §4.6), Linux X11:
//! the IME cells and the clipboard cells that need no host, typed into v2's chat page in
//! WebKitGTK twice, as the window's own document ("flat") and in a frame below another document
//! with an opaque origin ("nested", sandbox="allow-scripts" and srcdoc, as v2's shell held its
//! chats). The page is `ci/ime/webpage.py`, a test page only: the app's islands cannot hold a
//! frame (their CSP's frame-src 'none'), so the nested composer is measured here, in the app's
//! engine, against the same page flat. The cells and verdicts are the matrix's; the app's own
//! rows are the matrix's own tests.
//!
//! A measure, not a gate: a red cell here fails nothing. The test fails only when a page did not
//! run (a cell that did not finish is a row, not a failure) or the two documents are not what
//! they are said to be.

use super::driven;
use super::xkeys::Keyboard;
use super::{Cell, Input};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{BufRead as _, Write as _};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// The test page, flat or nested: its window, and the chat's document's answers.
pub struct WebPage {
    pub mode: &'static str,
    pub xid: u32,
    /// Whether the chat's document is below another, and its origin, as it says itself.
    pub structure: Value,
    child: RefCell<std::process::Child>,
    lines: Receiver<std::io::Result<String>>,
}

impl WebPage {
    pub fn start(mode: &'static str) -> Result<Self, String> {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ci/ime/webpage.py");
        let v2 = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/v2");
        let mut child = std::process::Command::new("python3")
            .args([script, mode, v2])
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
        let mut p = WebPage {
            mode,
            xid: 0,
            structure: Value::Null,
            child: RefCell::new(child),
            lines,
        };
        // Its window on the screen and the chat's document running, in either order.
        while p.xid == 0 || p.structure.is_null() {
            let l = p.line()?;
            if let Some(x) = l["xid"].as_u64() {
                p.xid = x as u32;
            } else if !l["structure"].is_null() {
                p.structure = l["structure"].clone();
            } else {
                return Err(format!("the {mode} page said {l} before it was up"));
            }
        }
        Ok(p)
    }

    fn line(&self) -> Result<Value, String> {
        let l = match self
            .lines
            .recv_timeout(Duration::from_millis(driven::WAIT_MS))
        {
            Ok(l) => l.map_err(|e| e.to_string())?,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!(
                    "the {} page said nothing in {} ms",
                    self.mode,
                    driven::WAIT_MS
                ));
            }
            Err(_) => return Err(format!("the {} page ended", self.mode)),
        };
        serde_json::from_str(&l).map_err(|e| format!("{l}: {e}"))
    }

    fn ask(&self, order: Value) -> Result<Value, String> {
        {
            let mut child = self.child.borrow_mut();
            let stdin = child.stdin.as_mut().ok_or("no stdin")?;
            writeln!(stdin, "{order}").map_err(|e| e.to_string())?;
            stdin.flush().map_err(|e| e.to_string())?;
        }
        let said = self.line()?;
        match said["error"].as_str() {
            Some(e) => Err(format!("the {} page: {e}", self.mode)),
            None => Ok(said),
        }
    }

    /// A function's body run in the chat's document, and its value.
    pub fn eval(&self, js: &str) -> Result<Value, String> {
        Ok(self.ask(json!({ "eval": js }))?["value"].clone())
    }

    /// `until` run in the chat's document until its value is truthy, for `ms` at most.
    pub fn wait(&self, until: &str, ms: u64) -> Result<Value, String> {
        let said = self.ask(json!({ "wait": until, "ms": ms }))?;
        if said["timeout"] == true {
            return Err(format!(
                "the {} page: not so in {ms} ms: {until}",
                self.mode
            ));
        }
        Ok(said["value"].clone())
    }

    /// The chat's box given the keyboard: the window's, then (nested) the frame's, then the box.
    pub fn focus(&self, kb: &Keyboard) -> Result<(), String> {
        kb.focus(self.xid)?;
        if self.ask(json!({ "focus": true }))?["focus"] != true {
            return Err(format!(
                "the {} page's box did not take the focus",
                self.mode
            ));
        }
        Ok(())
    }
}

impl Drop for WebPage {
    fn drop(&mut self) {
        let mut child = self.child.borrow_mut();
        drop(child.stdin.take());
        let _ = child.wait();
    }
}

/// What the page's box held after each of `cells` (the IME matrix's marks), typed in order.
fn typed_into(page: &WebPage, cells: &[Cell]) -> Vec<Value> {
    let mut marks = Vec::new();
    let done = (|| -> Result<(), String> {
        let kb = Keyboard::new()?;
        page.focus(&kb)?;
        let mut seen = page.eval(super::MARK)?.as_u64().unwrap_or(0);
        let mut last: Option<Input> = None;
        for c in cells {
            if last != Some(c.input) {
                super::switch(c.input)?;
                last = Some(c.input);
            }
            // The focus given again before each cell, as the reference's is.
            kb.focus(page.xid)?;
            Keyboard::new()?.type_keys(&c.keys)?;
            seen += 1;
            page.wait(
                &format!("return window.__ime.length >= {seen} || null;"),
                driven::WAIT_MS,
            )
            .map_err(|e| format!("{} {}: no mark: {e}", c.input.name(), c.what))?;
            marks.push(page.eval(&format!("return window.__ime[{}];", seen - 1))?);
        }
        Ok(())
    })();
    if let Err(e) = done {
        marks.push(json!({ "text": null, "error": e }));
    }
    marks
}

/// The composer of v2's chat page, flat and nested in a frame, against the GTK text view: every
/// IME cell of the matrix and the clipboard cells that need no host, the differences between
/// the two shown cell by cell ([`super`] and `clip.rs` say what each cell is).
#[test]
fn the_composer_flat_and_nested_in_a_frame_as_v2_held_it() {
    if !super::runs_here() {
        return;
    }
    let cells: Vec<Cell> = Input::ALL.iter().flat_map(|&i| super::cells(i)).collect();
    let entry = super::reference(&cells).unwrap_or_else(|e| panic!("the reference: {e}"));
    let mut table = Vec::new();
    let mut failed = Vec::new();
    let mut ime: Vec<(&str, Vec<Value>)> = Vec::new();
    for mode in ["flat", "nested"] {
        // A page of its own for each input method: in this page WebKitGTK shows the reading in
        // the box (composition events, unlike the app's islands), and Escape in Mozc's reading
        // left the page's input method taking keys and giving no text until it was loaded again
        // (run 52745331944, the same flat and nested); one input method's cell is not to decide
        // the next one's.
        let mut held = Vec::new();
        for input in Input::ALL {
            let page = WebPage::start(mode).unwrap_or_else(|e| panic!("the {mode} page: {e}"));
            println!(
                "{}",
                json!({"page": mode, "input": input.name(), "structure": page.structure})
            );
            let nested = mode == "nested";
            if page.structure["below_another"] != nested
                || (page.structure["origin"] == "null") != nested
            {
                failed.push(format!(
                    "the {mode} page's document is not what it is said to be: {}",
                    page.structure
                ));
            }
            let theirs: Vec<Cell> = cells.iter().filter(|c| c.input == input).cloned().collect();
            let mut marks = typed_into(&page, &theirs);
            marks.resize(
                theirs.len(),
                json!({"text": null, "error": "not typed after a cell that did not finish"}),
            );
            held.extend(marks);
        }
        ime.push((mode, held));
    }
    for (mode, held) in &ime {
        let place = format!("page {mode}");
        let mut log_before = held.first().map_or(Value::Null, |h| h["log"].clone());
        for (i, (c, e)) in cells.iter().zip(entry.iter()).enumerate() {
            let h = held.get(i).cloned().unwrap_or_else(
                || json!({"text": null, "error": "not typed after a cell that did not finish"}),
            );
            let wrong = super::verdict("composer", c, &h, e, &log_before);
            log_before = h["log"].clone();
            let row = json!({"table": "ime", "place": place, "input": c.input.name(),
                "cell": c.what, "held": h["text"], "sent": h["enter"], "entry": e.as_ref().ok(),
                "error": h["error"], "got": h["got"], "pass": wrong.is_empty(), "wrong": wrong});
            println!("{row}");
            table.push(row);
        }
    }
    match super::clip::in_pages(&["flat", "nested"]) {
        Ok(rows) => {
            for r in rows {
                println!("{r}");
                table.push(r);
            }
        }
        Err(e) => failed.push(format!("the clipboard cells: {e}")),
    }
    // The differences, cell by cell: a cell green in one page and red in the other.
    let key = |r: &Value| {
        (
            r["table"].clone(),
            r["input"].clone(),
            r["lang"].clone(),
            r["cell"].clone(),
        )
    };
    let mut differ = Vec::new();
    for flat in table.iter().filter(|r| r["place"] == "page flat") {
        if let Some(nested) = table
            .iter()
            .find(|r| r["place"] == "page nested" && key(r) == key(flat))
            && flat["pass"] != nested["pass"]
        {
            differ.push(
                json!({"cell": [flat["table"], flat["input"], flat["lang"], flat["cell"]],
                "flat": flat["wrong"], "nested": nested["wrong"]}),
            );
        }
    }
    let count = |place: &str, table_: &str| {
        let rows: Vec<&Value> = table
            .iter()
            .filter(|r| r["place"] == place && r["table"] == table_)
            .collect();
        let green = rows.iter().filter(|r| r["pass"] == true).count();
        format!("{green}/{}", rows.len())
    };
    println!(
        "the page flat: IME {}, clipboard {}; nested: IME {}, clipboard {}; {} cells differ",
        count("page flat", "ime"),
        count("page flat", "clip"),
        count("page nested", "ime"),
        count("page nested", "clip"),
        differ.len()
    );
    for d in &differ {
        println!("differs: {d}");
    }
    if let Ok(out) = std::env::var("FAUSTIAN_NESTED_OUT") {
        let all = json!({"rows": table, "differ": differ});
        std::fs::write(&out, serde_json::to_string_pretty(&all).unwrap())
            .unwrap_or_else(|e| panic!("{out}: {e}"));
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
