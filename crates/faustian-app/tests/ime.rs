//! The IME and clipboard matrix at depth 0 (y78ybh, UI-S1.8; plan/03-ui-stack-deep.md §4.6):
//! real input methods typing into the app's web islands, each island's document the web view's
//! main frame. Linux (X11 under Xvfb, IBus: Mozc, libpinyin, Hangul, and the Turkish Q and F
//! layouts) and Windows (TSF: Microsoft IME, Microsoft Pinyin, the Microsoft Korean IME, and the
//! Turkish Q and F layouts); the clipboard's cells are `ime/clip.rs`, and the same cells against
//! a composer nested in a frame (v2's way, in a test page) are `ime/nested.rs`.
//!
//! Each cell's keys go through the OS on the active layout's keys (XTest, `SendInput`), so the
//! input method composes them as a user's. The same keys go first to the input method's own kind
//! of client with many lines like the islands' boxes, the reference: a GTK text view on Linux
//! (`ci/ime/reference.py`), a RichEdit control on Windows (`ime/winkeys.rs`). On Linux the same
//! cells then go into GPUI's own text field alone in a window (`ime/field.rs`, y78ybh D). A cell passes
//! when the island's box holds what the reference held. A Pause key after them marks the end (no
//! input method takes it), and the box says what it holds then. Apart from matching the view:
//! a cancelled reading (Mozc, Pinyin) leaves nothing, and Return in an open reading commits it
//! without sending the message or closing the dialog. Hangul commits its syllable on Return
//! and Escape and lets the key go on, as in the view: Return in the composer sends the message
//! with the syllable in it once, and Escape in the dialog closes it after the syllable.
//!
//! Only on a CI runner that allows the window to come to the front and has the input methods
//! (`CI=true`, `FAUSTIAN_TEST_MAY_ACTIVATE=1`, `FAUSTIAN_TEST_IME=1`: s1-ime.yml); elsewhere
//! the matrix says so and does nothing. The key plans are checked everywhere.

#[cfg(any(target_os = "linux", windows))]
#[path = "ime/clip.rs"]
mod clip;
mod common;
#[allow(dead_code)]
#[path = "../../s11-ime/src/corpus.rs"]
mod corpus;
#[allow(dead_code)]
#[path = "keys/driven.rs"]
mod driven;
#[cfg(any(target_os = "linux", windows))]
#[path = "ime/field.rs"]
mod field;
#[cfg(target_os = "linux")]
#[path = "ime/nested.rs"]
mod nested;
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
#[path = "ime/plan.rs"]
mod plan;
#[cfg(windows)]
#[path = "ime/winclip.rs"]
mod winclip;
#[cfg(windows)]
#[path = "ime/winkeys.rs"]
mod winkeys;
#[cfg(target_os = "linux")]
#[path = "ime/xkeys.rs"]
mod xkeys;

use plan::{Input, Key, dubeolsik, romaji, sentence_keys};

/// What a user presses for a sentence: romaji with converted and committed segments, pinyin
/// with the first candidate, the 2-set keys of each Korean syllable, Turkish letter by letter.
#[test]
fn the_keys_of_a_sentence_are_what_a_user_presses() {
    assert_eq!(romaji("きょう"), "kyou");
    assert_eq!(romaji("ちゅう"), "tyuu");
    assert_eq!(romaji("いっぱい"), "ippai");
    assert_eq!(romaji("じゅっぷん"), "zyuppunn");
    assert_eq!(romaji("ソフトウェア"), "sohutouxea");
    assert_eq!(romaji("コーヒー"), "ko-hi-");
    assert_eq!(romaji("ですね。"), "desune.");
    assert_eq!(dubeolsik("안녕하세요."), "dkssudgktpdy.");
    assert_eq!(dubeolsik("꽃이 예쁘게"), "Rhcdl dPQmrp");
    assert_eq!(dubeolsik("몇 시예요?"), "auc tldPdy?");
    let chars = |keys: Vec<Key>| -> String {
        keys.iter()
            .map(|k| match k {
                Key::Char(c) => *c,
                Key::Tab => '⇥',
                Key::Ctrl(_) | Key::ShiftInsert | Key::ShiftF10 => '^',
                Key::Return => '⏎',
                Key::Escape => '⎋',
                Key::Pause | Key::ShiftPause => '‖',
            })
            .collect()
    };
    assert_eq!(
        chars(sentence_keys(Input::Japanese, &corpus::japanese()[0])),
        "kyou ⏎ha⏎ii⏎tennki ⏎desune.⏎"
    );
    assert_eq!(
        chars(sentence_keys(Input::Chinese, &corpus::chinese()[0])),
        "nihao ,shijie ."
    );
    assert_eq!(
        chars(sentence_keys(Input::TurkishQ, &corpus::turkish()[0])),
        "İstanbul'da hava çok güzel."
    );
}

/// Every sentence of the matrix has its keys, each one a key the layout it is typed on has:
/// ASCII for the CJK input methods, the Turkish letters for the Turkish layouts.
#[test]
fn every_cell_of_the_matrix_has_its_keys() {
    for input in Input::ALL {
        let sentences = input.sentences();
        assert_eq!(sentences.len(), 5, "{}", input.name());
        for s in &sentences {
            let keys = sentence_keys(input, s);
            assert!(!keys.is_empty(), "{}: {}", input.name(), s.text);
            for k in keys {
                if let Key::Char(c) = k
                    && input.composes()
                {
                    assert!(c.is_ascii(), "{}: {c:?} in {}", input.name(), s.text);
                }
            }
        }
        assert_eq!(input.open_reading().is_empty(), !input.composes());
    }
}

/// One cell of the matrix: what is typed, and what the box must say then.
#[cfg(any(target_os = "linux", windows))]
#[derive(Debug, Clone)]
struct Cell {
    input: Input,
    /// `sentence N`, `cancel` or `return`.
    what: String,
    keys: Vec<Key>,
    /// The corpus's text for a sentence: an input method that picks another candidate is no
    /// failure, only noted.
    corpus: Option<String>,
    /// A cell with no Pause: it ends when every key of it has come, no reading is open and the
    /// text ends so (see [`cells`]).
    ends: Option<String>,
    /// Typed into the page all at once, not a key at a time (see `typed_into`).
    at_once: bool,
    /// Keys typed a key at a time, each once the page has had the one before (see
    /// [`Paced`]), in order; the others go at once.
    paced: Vec<Paced>,
}

/// A cell's keys `from..to` typed a key at a time (`typed_into`).
#[cfg(any(target_os = "linux", windows))]
#[derive(Debug, Clone, Copy)]
struct Paced {
    from: usize,
    to: usize,
    /// Each key waits for the input method's own `input` of it, not for any event: the
    /// Japanese cells on Windows (969eq8). Microsoft IME gives each key of a reading one
    /// `compositionupdate` and one `input`, Return's commit too, where the page may get no
    /// key down of it (in run 52961259972 a Return after a conversion had none, the next
    /// key came as if in the reading; at 4 ms a key, the runs before lost keys there,
    /// "東京ｎ巣" in 52931877486). An Escape's is the cancel's, the host's (`fa-island-host`'s
    /// `cancel_reading`, jncu5t), WebView2 with Microsoft IME giving the page none of its own.
    /// Otherwise any event of the page's (a key down too): the send cells' Return that sends
    /// goes into no reading.
    ime: bool,
}

#[cfg(any(target_os = "linux", windows))]
fn cells(input: Input) -> Vec<Cell> {
    let mut cells: Vec<Cell> = input
        .sentences()
        .iter()
        .enumerate()
        .map(|(n, s)| Cell {
            input,
            what: format!("sentence {}", n + 1),
            keys: sentence_keys(input, s),
            corpus: Some(s.text.clone()),
            ends: None,
            at_once: false,
            paced: Vec::new(),
        })
        .collect();
    if input.composes() {
        let open = input.open_reading();
        for (what, last) in [("return", Key::Return), ("cancel", Key::Escape)] {
            let mut keys = open.clone();
            keys.push(last);
            cells.push(Cell {
                input,
                what: what.into(),
                keys,
                corpus: None,
                ends: None,
                at_once: false,
                paced: Vec::new(),
            });
        }
    }
    // Microsoft Pinyin puts a key's text in after later keys have come, and takes a Pause typed
    // in a reading into it: the Pause marks no cell's end for it. Its cells end on their text:
    // a sentence on its last character (its full stop), Return on the reading committed as it
    // was typed, Escape on nothing.
    let on_text = cfg!(windows) && input == Input::Chinese;
    let reading: String = input
        .open_reading()
        .iter()
        .filter_map(|k| match k {
            Key::Char(c) => Some(*c),
            _ => None,
        })
        .collect();
    for c in &mut cells {
        if on_text {
            c.ends = Some(match (&c.corpus, c.what.as_str()) {
                (Some(t), _) => t.chars().last().map(String::from).unwrap_or_default(),
                (None, "return") => reading.clone(),
                _ => String::new(),
            });
        } else {
            c.keys.push(Key::Pause);
        }
    }
    // Japanese on Windows typed a key at a time, as a person types (969eq8): WebView2 with
    // Microsoft IME lost keys that came at once at 4 ms a key ([`Paced::ime`]). Typing at once
    // stays the "at once" cell's, Pinyin's (its platform red, `EXPECTED_RED`). The cancel's
    // Escape too, waiting for the cancel's input (`Paced::ime`).
    if cfg!(windows) && input == Input::Japanese {
        for c in &mut cells {
            c.paced = vec![Paced {
                from: 0,
                to: c.keys.len() - 1,
                ime: true,
            }];
        }
    }
    // The five sentences typed at once, last: WebView2 with Microsoft Pinyin drops keys that
    // come at once through SendInput, where the RichEdit control drops none (run 52734369159).
    // A known platform red (`EXPECTED_RED`), kept to see the day it turns green.
    if on_text {
        let all = input.sentences();
        cells.push(Cell {
            input,
            what: "at once".into(),
            keys: all.iter().flat_map(|s| sentence_keys(input, s)).collect(),
            corpus: Some(all.iter().map(|s| s.text.as_str()).collect()),
            ends: all.last().map(|s| s.text.clone()),
            at_once: true,
            paced: Vec::new(),
        });
    }
    cells
}

/// The engine and the layout of `input`, set for everyone on the X server.
#[cfg(target_os = "linux")]
fn switch(input: Input) -> Result<(), String> {
    let (engine, layout): (&str, &[&str]) = match input {
        Input::TurkishQ => ("xkb:tr::tur", &["tr"]),
        Input::TurkishF => ("xkb:tr:f:tur", &["tr", "-variant", "f"]),
        Input::Japanese => ("mozc-jp", &["us"]),
        Input::Chinese => ("libpinyin", &["us"]),
        Input::Korean => ("hangul", &["us"]),
    };
    let run = |program: &str, args: &[&str]| -> Result<(), String> {
        let out = std::process::Command::new(program)
            .args(args)
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "{program} {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            ))
        }
    };
    // The layout after the engine: IBus keeps the system's (use-system-keyboard-layout).
    run("ibus", &["engine", engine])?;
    run("setxkbmap", layout)
}

/// The OS's keyboard as the matrix uses it: an input method switched to, and keys typed on it.
#[cfg(target_os = "linux")]
struct Os;

#[cfg(target_os = "linux")]
impl Os {
    fn new() -> Result<Self, String> {
        Ok(Os)
    }

    fn switch(&self, input: Input) -> Result<(), String> {
        switch(input)
    }

    /// IBus's engine is set before `ibus engine` returns: nothing to wait for.
    fn settle(
        &self,
        _input: Input,
        _mark: &mut dyn FnMut() -> Result<(), String>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// IBus has no on key here: nothing to do again.
    fn on_again(
        &self,
        _input: Input,
        _mark: &mut dyn FnMut() -> Result<(), String>,
    ) -> Result<bool, String> {
        Ok(false)
    }

    fn type_keys(&self, keys: &[Key]) -> Result<(), String> {
        xkeys::Keyboard::new()?.type_keys(keys)
    }
}

#[cfg(windows)]
struct Os {
    layouts: winkeys::Layouts,
    input: std::cell::Cell<Input>,
}

#[cfg(windows)]
impl Os {
    fn new() -> Result<Self, String> {
        Ok(Os {
            layouts: winkeys::Layouts::load()?,
            input: std::cell::Cell::new(Input::TurkishQ),
        })
    }

    fn switch(&self, input: Input) -> Result<(), String> {
        winkeys::Keyboard::switch(&self.layouts, input)?;
        self.input.set(input);
        Ok(())
    }

    /// The switch done before any key of a cell: a Pause and its `mark` (every key before it
    /// taken), then the input method's on key and another Pause. The new input method starts
    /// behind the posted request, and a key typed before it is up was seen lost or taken by it.
    fn settle(
        &self,
        input: Input,
        mark: &mut dyn FnMut() -> Result<(), String>,
    ) -> Result<(), String> {
        self.type_keys(&[Key::Pause])?;
        mark()?;
        if input.composes() {
            winkeys::Keyboard::on(&self.layouts, input).ime_on()?;
            self.type_keys(&[Key::Pause])?;
            mark()?;
        }
        Ok(())
    }

    /// The input method put in its mode again (`ime_again`), then a Pause and its `mark`.
    fn on_again(
        &self,
        input: Input,
        mark: &mut dyn FnMut() -> Result<(), String>,
    ) -> Result<bool, String> {
        winkeys::Keyboard::on(&self.layouts, input).ime_again()?;
        self.type_keys(&[Key::Pause])?;
        mark()?;
        Ok(true)
    }

    fn type_keys(&self, keys: &[Key]) -> Result<(), String> {
        winkeys::Keyboard::on(&self.layouts, self.input.get()).type_keys(keys)
    }
}

/// What the GTK text view holds after each cell's keys, in order; a cell whose input method could
/// not be switched to, why.
#[cfg(target_os = "linux")]
fn reference(cells: &[Cell]) -> Result<Vec<Result<String, String>>, String> {
    use std::io::BufRead as _;
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ci/ime/reference.py");
    let mut child = std::process::Command::new("python3")
        .arg(script)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("python3 {script}: {e}"))?;
    let mut lines = std::io::BufReader::new(child.stdout.take().ok_or("no stdout")?).lines();
    let mut line = || -> Result<serde_json::Value, String> {
        let l = lines
            .next()
            .ok_or("the reference view ended")?
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&l).map_err(|e| format!("{l}: {e}"))
    };
    let xid = line()?["xid"]
        .as_u64()
        .ok_or("the reference view gave no window")? as u32;
    let mut held = Vec::new();
    let mut last = None;
    let mut switched = Ok(());
    for c in cells {
        if last != Some(c.input) {
            switched = switch(c.input);
            last = Some(c.input);
        }
        if let Err(e) = &switched {
            held.push(Err(e.clone()));
            continue;
        }
        let kb = xkeys::Keyboard::new()?;
        kb.focus(xid)?;
        kb.type_keys(&c.keys)?;
        let text = line()?["text"]
            .as_str()
            .ok_or("the reference view said no text")?
            .to_string();
        println!("the GTK text view, {} {}: {text:?}", c.input.name(), c.what);
        held.push(Ok(text));
    }
    drop(child.stdin.take());
    let _ = child.wait();
    Ok(held)
}

/// What the RichEdit control holds after each cell's keys, in order; a cell whose input method
/// could not be switched to, why.
#[cfg(windows)]
fn reference(cells: &[Cell]) -> Result<Vec<Result<String, String>>, String> {
    let os = Os::new()?;
    println!("the user's input methods: {}", winkeys::Layouts::listed());
    let view = winkeys::RichEdit::start()?;
    view.to_the_front()?;
    let mut held = Vec::new();
    let mut last = None;
    let mut switched = Ok(());
    for c in cells {
        let first = last != Some(c.input);
        if first {
            switched = view.to_the_front().and_then(|()| {
                os.switch(c.input)
                    .and_then(|()| os.settle(c.input, &mut || view.held().map(drop)))
            });
            last = Some(c.input);
        }
        if let Err(e) = &switched {
            held.push(Err(e.clone()));
            continue;
        }
        let mut tries = 0;
        let h = loop {
            view.to_the_front()?;
            os.type_keys(&c.keys)?;
            let h = match &c.ends {
                None => view.held(),
                Some(ends) => view.settled(c.keys.len(), ends),
            }
            .map_err(|e| format!("{} {}: {e}", c.input.name(), c.what))?;
            // As in the page: the first cell after the switch with no key taken by an input
            // method that composes, its on key again (seen with Microsoft's Korean IME).
            if first
                && c.input.composes()
                && h.ime_took == 0
                && tries < 2
                && os.on_again(c.input, &mut || view.held().map(drop))?
            {
                tries += 1;
                AGAIN_REFERENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                println!(
                    "the RichEdit control, {} {}: no key taken by the input method, its on key again ({:?} emptied)",
                    c.input.name(),
                    c.what,
                    h.text
                );
                continue;
            }
            break h;
        };
        println!(
            "the RichEdit control, {} {} (layout {}, input method {}, it took {} keys{}): {:?}",
            c.input.name(),
            c.what,
            winkeys::Keyboard::active(),
            if h.open { "on" } else { "off" },
            h.ime_took,
            if h.eaten { " and the Pause" } else { "" },
            h.text
        );
        held.push(Ok(h.text));
    }
    Ok(held)
}

/// The island's page notes what the focused box holds at each Pause key (or when the test takes
/// it, `__take`, for a cell that ends on its text, with the key downs since and whether a reading
/// is open), then empties it (as the reference view does): how many items the chat's log has then, whether the dialog is
/// open, and what the box held when a Return no input method took last reached the page (the
/// message a Return there sends), before the page's own handlers; and the events the page got
/// for the cell's keys (key downs, composition, input), as the report's account of them.
///
/// A commit still owed is waited for, by its event, not a time (lc6y6p): Microsoft IME in
/// WebView2 at times ends a reading at its Return with no text (`compositionend ""`) and puts the
/// text in after, as an `insertText` of its own. A Pause typed right after that Return (2 ms in
/// run 52802828512) came before the text; the box emptied then had the text put back in the next
/// cell ("きます。" in 52776273157), or lost. So a mark taken while a commit is owed is noted
/// (`owed`) and the box kept; the text's `input` puts it in the mark (`text`, `late_ms`: how
/// long after the reading ended) and empties the box then. Its limit is the next key: one that
/// comes first finds the commit never came (`never`, `waited_ms`), and the box is emptied for
/// the next cell. A late text within a cell is noted in its mark as well (`late_ms`).
///
/// The input method's events are counted for the paced keys (`__inputs`, `__imeSeen`, see
/// `Paced::ime`), and Escape's key ups (`__escUps`). A reading ends at its `compositionend`, or
/// at an input of text that is not the reading's: a Japanese reading left open is committed at
/// the switch as `insertText` with no `compositionend` (runs 52983182246, 52983186296,
/// 52983190486; the cancel left it open before jncu5t).
#[cfg(any(target_os = "linux", windows))]
const MARK: &str = "if (!window.__ime) { window.__ime = []; window.__enter = null; window.__got = []; window.__took = 0; \
    const pause = (e) => e.key === 'Pause' || e.code === 'Pause'; \
    window.__downs = 0; window.__composing = false; window.__ended = 0; window.__changes = 0; \
    window.__enterIn = false; window.__owed = null; window.__deferred = null; window.__late = null; \
    window.__inputs = 0; window.__imeSeen = []; window.__escUps = 0; \
    document.addEventListener('keyup', (e) => { if (e.code === 'Escape') { window.__escUps++; window.__imeSeen.push('escape-up'); } }, true); \
    const empty = (box) => { if (box && 'value' in box) { box.value = ''; box.dispatchEvent(new Event('input', { bubbles: true })); } }; \
    for (const t of ['keydown', 'compositionstart', 'compositionupdate', 'compositionend', 'input']) \
      document.addEventListener(t, (e) => { if (!(t === 'keydown' && pause(e))) window.__changes++; }, true); \
    const got = (s) => { if (window.__got.length < 200) window.__got.push(s); }; \
    document.addEventListener('keydown', (e) => { if (pause(e)) return; if (e.keyCode === 229) window.__took++; \
      if (!/^(Shift|Control|Alt|Meta)/.test(e.code)) window.__downs++; \
      got(`down ${e.key} ${e.code} ${e.keyCode}${e.isComposing ? ' composing' : ''}`); \
      if (e.key === 'Enter' && (e.isComposing || e.keyCode === 229)) window.__enterIn = true; \
      const m = window.__deferred; \
      if (m) { window.__deferred = null; window.__owed = null; m.never = true; m.waited_ms = Math.round(performance.now() - m.owed_at); empty(document.activeElement); } }, true); \
    document.addEventListener('compositionstart', () => { window.__composing = true; window.__enterIn = false; }, true); \
    document.addEventListener('compositionend', (e) => { window.__composing = false; window.__ended++; \
      if (e.data === '' && window.__enterIn) window.__owed = { at: performance.now() }; window.__enterIn = false; }, true); \
    document.addEventListener('input', (e) => { \
      if (!window.__owed || !e.isTrusted || e.inputType === 'insertCompositionText') return; \
      const late = Math.round(performance.now() - window.__owed.at); window.__owed = null; \
      const m = window.__deferred; \
      if (!m) { window.__late = late; return; } \
      window.__deferred = null; const box = document.activeElement; \
      m.text = box && 'value' in box ? box.value : null; m.owed = false; m.late_ms = late; empty(box); \
    }, true); \
    for (const t of ['compositionstart', 'compositionupdate', 'compositionend']) \
      document.addEventListener(t, (e) => { window.__imeSeen.push(t.slice(11)); got(`${t.slice(11)} ${JSON.stringify(e.data)}`); }, true); \
    document.addEventListener('input', (e) => { if (!e.isTrusted) return; window.__inputs++; window.__imeSeen.push('input'); \
      if (window.__composing && e.inputType !== 'insertCompositionText') { window.__composing = false; got('reading ended by this input, no compositionend'); } \
      got(`input ${e.inputType} ${JSON.stringify(e.data)}`); }, true); \
    document.addEventListener('keydown', (e) => { \
      if (e.key !== 'Enter' || e.isComposing || e.keyCode === 229) return; \
      const box = document.activeElement; window.__enter = box && 'value' in box ? box.value : ''; \
    }, true); \
    window.__take = (eaten) => { \
      const box = document.activeElement; const log = document.querySelector('#log'); \
      const m = { text: box && 'value' in box ? box.value : null, \
        log: log ? log.children.length : null, enter: window.__enter, got: window.__got, \
        dialog: !!document.querySelector('.na-modal'), eaten, took: window.__took, late_ms: window.__late }; \
      window.__ime.push(m); \
      window.__enter = null; window.__got = []; window.__took = 0; window.__downs = 0; window.__ended = 0; window.__late = null; \
      window.__imeSeen = []; \
      if (window.__owed) { m.owed = true; m.owed_at = window.__owed.at; window.__deferred = m; } else empty(box); \
    }; \
    document.addEventListener('keydown', (e) => { if (pause(e)) window.__take(e.key !== 'Pause'); }, true); \
    } return window.__ime.length;";

/// What one island's box held after each of `cells`, typed in order.
#[cfg(any(target_os = "linux", windows))]
fn typed_into(
    d: &driven::Driven,
    island: &str,
    cells: &[Cell],
) -> Result<Vec<serde_json::Value>, String> {
    use serde_json::json;
    let eval = |js: &str| match island {
        "shell" => d.shell(js),
        _ => d.chat(js),
    };
    let os = Os::new()?;
    let mut seen = eval(MARK)?.as_u64().unwrap_or(0);
    let wait = |n: u64| {
        d.call(
            "island.wait_for",
            json!({"island": island, "selector": "body", "timeout_ms": driven::WAIT_MS,
                "until": format!("return (window.__ime || []).length >= {n} || null;")}),
        )
        .map(drop)
    };
    // A cell that ends on its text (`Cell::ends`): its mark taken once no reading is open and
    // the box's text ends so; an empty end (a cancelled reading), once a reading has closed. The
    // page's key downs are not counted: WebView2 was seen to give one key of Pinyin's no
    // keydown, its text all there.
    let on_text = |keys: usize, ends: &str, timeout_ms: u64| -> Result<(), String> {
        let until = format!(
            "const b = document.activeElement, end = {}; return (!window.__composing && b && \
             'value' in b && b.value.endsWith(end) && (end !== '' || window.__ended > 0)) || null;",
            serde_json::to_string(ends).map_err(|e| e.to_string())?
        );
        d.call(
            "island.wait_for",
            json!({"island": island, "selector": "body", "timeout_ms": timeout_ms,
                "until": until}),
        )
        .map_err(|e| {
            let now = eval(
                "const b = document.activeElement; return [window.__downs, window.__composing, \
                 b && 'value' in b ? b.value : null, window.__got];",
            );
            // A reading left open is cancelled and the box emptied, for the cells after it.
            let _ = (|| -> Result<(), String> {
                if eval("return window.__composing;")? == true {
                    os.type_keys(&[Key::Escape])?;
                    d.call(
                        "island.wait_for",
                        json!({"island": island, "selector": "body",
                            "timeout_ms": driven::WAIT_MS,
                            "until": "return !window.__composing || null;"}),
                    )?;
                }
                eval("window.__take(false); return 0;").map(drop)
            })();
            format!(
                "{e} (key downs, a reading open, the box, the events: {now:?}; it typed {keys} \
                 keys, to end with {ends:?})"
            )
        })?;
        eval("window.__take(false); return window.__ime.length;").map(drop)
    };
    // A cell that ends on its text is typed a key at a time, each after the page has had an
    // event of the one before. No timing trick: WebView2 with Microsoft Pinyin drops keys that
    // come at once through SendInput ("niao" for "nihao", in both islands), where the RichEdit
    // control drops none (run 52734369159); a person does not type so fast. The "at once" cell
    // keeps that platform red in the matrix.
    // With `ime` (`Paced::ime`) each key waits for the input method's `input` of it, and what
    // the input method gave each is noted: its events since the key (start, update, input,
    // end; an end after a commit's input is noted with the next key).
    let paced = |keys: &[Key], ime: bool| -> Result<Vec<String>, String> {
        let count = if ime {
            "window.__inputs"
        } else {
            "window.__changes"
        };
        let mut seen_by = Vec::new();
        for k in keys {
            let before = eval(&format!("return {count};"))?.as_u64().unwrap_or(0);
            let from = if ime {
                eval("return window.__imeSeen.length;")?
                    .as_u64()
                    .unwrap_or(0)
            } else {
                0
            };
            os.type_keys(std::slice::from_ref(k))?;
            d.call(
                "island.wait_for",
                json!({"island": island, "selector": "body", "timeout_ms": driven::WAIT_MS,
                "until": format!("return {count} > {before} || null;")}),
            )
            .map_err(|e| {
                if ime {
                    format!(
                        "no input of the input method's for {k:?} (each key of a Japanese \
                         reading has one, its commit too; keys before: {seen_by:?}): {e}"
                    )
                } else {
                    format!("no event in the page for {k:?}: {e}")
                }
            })?;
            if ime {
                let got = eval(&format!("return window.__imeSeen.slice({from}).join(' ');"))?;
                seen_by.push(format!("{k:?}: {}", got.as_str().unwrap_or_default()));
            }
        }
        Ok(seen_by)
    };
    let mut marks = Vec::new();
    // Which mark of the page each of `marks` is (the switch's marks are between them).
    let mut taken: Vec<(usize, u64)> = Vec::new();
    // What the input method gave each paced key of a cell, by the cell's place in `marks`.
    let mut paced_by: Vec<(usize, Vec<String>)> = Vec::new();
    // The page as each input method was switched to, by its first cell's place in `marks`.
    let mut switches: Vec<(usize, serde_json::Value)> = Vec::new();
    #[cfg(windows)]
    let mut imes: Vec<(usize, serde_json::Value)> = Vec::new();
    let mut last = None;
    let mut switched = Ok(());
    // An input method's cell with no mark: its later cells are not typed (its reading may be
    // anywhere); the next input method's switch starts clean.
    let mut broken: Option<(Input, String)> = None;
    for c in cells {
        if let Some((input, why)) = &broken
            && *input == c.input
        {
            marks.push(json!({"text": null, "error": format!("not typed after {why}")}));
            continue;
        }
        let first = last != Some(c.input);
        let mut switch = None;
        if first {
            // What the page holds as the input method changes, and the switch's own marks: a
            // reading the last cell left open is to be closed by then, nothing of it in the box
            // the next cell is typed into (969eq8).
            let state = "const b = document.activeElement; return { composing: window.__composing, \
                         box: b && 'value' in b ? b.value : null, events: window.__got.slice() };";
            let before = eval(state).unwrap_or_default();
            let from = seen;
            switched = os.switch(c.input).and_then(|()| {
                os.settle(c.input, &mut || {
                    seen += 1;
                    wait(seen).map_err(|e| format!("no mark from the page after the switch: {e}"))
                })
            });
            let marks = eval(&format!(
                "return (window.__ime || []).slice({from}, {seen}).map((m) => ({{ text: m.text, events: m.got }}));"
            ))
            .unwrap_or_default();
            let after = eval(state).unwrap_or_default();
            let s = json!({"before": before, "marks": marks, "after": after});
            println!("{island}: the switch to {}: {s}", c.input.name());
            switch = Some(s);
            last = Some(c.input);
        }
        if let Err(e) = &switched {
            marks.push(json!({"text": null, "error": e}));
            continue;
        }
        // The input method as the cancel found it, to be left so (jncu5t).
        #[cfg(windows)]
        let ime_before =
            (c.input == Input::Japanese && c.what == "cancel").then(winkeys::ime_state);
        let mut tries = 0;
        let mut seen_by = Vec::new();
        let mark = loop {
            seen += 1;
            let marked = match &c.ends {
                None => {
                    // A paced key the page never had is the cell's own red, as a lost mark is.
                    let mut typed = Ok(());
                    let mut at = 0;
                    seen_by.clear();
                    for p in &c.paced {
                        typed = typed
                            .and_then(|()| match &c.keys[at..p.from] {
                                [] => Ok(()),
                                keys => os.type_keys(keys),
                            })
                            .and_then(|()| paced(&c.keys[p.from..p.to], p.ime))
                            .map(|by| seen_by.extend(by));
                        at = p.to;
                    }
                    let typed = typed.and_then(|()| os.type_keys(&c.keys[at..]));
                    typed.and_then(|()| wait(seen).map_err(|e| e.to_string()))
                }
                // Lost keys leave its end unreached: no full wait for it.
                Some(ends) if c.at_once => {
                    os.type_keys(&c.keys)?;
                    on_text(c.keys.len(), ends, AT_ONCE_MS)
                }
                Some(ends) => {
                    paced(&c.keys, false).and_then(|_| on_text(c.keys.len(), ends, driven::WAIT_MS))
                }
            };
            // A cell with no mark is a red cell; the count goes on from the marks the page has.
            if let Err(e) = marked {
                seen = eval("return window.__ime.length;")?
                    .as_u64()
                    .unwrap_or(seen);
                break Err(format!("no mark from the page: {e}"));
            }
            let mark = eval(&format!("return window.__ime[{}];", seen - 1))?;
            // The first cell after the switch with no key taken by an input method that
            // composes: its on key came before it was up. The keys went in as plain letters
            // and were emptied with the mark.
            if first
                && c.input.composes()
                && mark["took"] == 0
                && tries < 2
                && os.on_again(c.input, &mut || {
                    seen += 1;
                    wait(seen).map_err(|e| format!("no mark from the page after the on key: {e}"))
                })?
            {
                tries += 1;
                AGAIN_APP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                println!(
                    "{island}: {} {}: no key taken by the input method, its on key again",
                    c.input.name(),
                    c.what
                );
                continue;
            }
            break Ok((seen - 1, mark));
        };
        let mark = match mark {
            Ok((at, m)) => {
                taken.push((marks.len(), at));
                if !seen_by.is_empty() {
                    paced_by.push((marks.len(), seen_by));
                }
                if let Some(s) = switch {
                    switches.push((marks.len(), s));
                }
                m
            }
            Err(e) => {
                marks.push(json!({"text": null, "error": e}));
                broken = Some((
                    c.input,
                    format!("{} {} had no mark", c.input.name(), c.what),
                ));
                continue;
            }
        };
        // The input method after the cancel; in the composer, Escape again with no reading: the
        // page's own key (a card closed by it sees it), nothing of the host's (jncu5t). Not in
        // the dialog, which Escape closes.
        #[cfg(windows)]
        if let Some(before) = ime_before {
            let mut ime = json!({"before": before, "after": winkeys::ime_state()});
            if island != "shell" {
                let ups = eval("return window.__escUps;")?.as_u64().unwrap_or(0);
                let inputs = eval("return window.__inputs;")?.as_u64().unwrap_or(0);
                os.type_keys(&[Key::Escape])?;
                d.call(
                    "island.wait_for",
                    json!({"island": island, "selector": "body", "timeout_ms": driven::WAIT_MS,
                        "until": format!("return window.__escUps > {ups} || null;")}),
                )
                .map_err(|e| format!("no key up of Escape with no reading: {e}"))?;
                let page = eval(&format!(
                    "const b = document.activeElement; return {{ got: window.__got.splice(0), \
                     inputs: window.__inputs - {inputs}, composing: window.__composing, \
                     box: b && 'value' in b ? b.value : null }};"
                ))?;
                ime["plain_escape"] = json!({"page": page, "ime": winkeys::ime_state()});
                // The input method off, as its user may have it, and Escape: the page's own key,
                // the input method left off (the host sends it nothing then); on again after.
                winkeys::ime_set_open(false)?;
                let off = winkeys::ime_state();
                let ups = eval("return window.__escUps;")?.as_u64().unwrap_or(0);
                let inputs = eval("return window.__inputs;")?.as_u64().unwrap_or(0);
                os.type_keys(&[Key::Escape])?;
                d.call(
                    "island.wait_for",
                    json!({"island": island, "selector": "body", "timeout_ms": driven::WAIT_MS,
                        "until": format!("return window.__escUps > {ups} || null;")}),
                )
                .map_err(|e| format!("no key up of Escape with the input method off: {e}"))?;
                let page = eval(&format!(
                    "const b = document.activeElement; return {{ got: window.__got.splice(0), \
                     inputs: window.__inputs - {inputs}, composing: window.__composing, \
                     box: b && 'value' in b ? b.value : null }};"
                ))?;
                let after = winkeys::ime_state();
                winkeys::ime_set_open(true)?;
                ime["off_escape"] = json!({"before": off, "page": page, "after": after,
                    "on_again": winkeys::ime_state()});
            }
            println!("{island}: ja cancel, the input method: {ime}");
            imes.push((marks.len(), ime));
        }
        let closed = island == "shell" && mark["dialog"] == false;
        marks.push(mark);
        if closed && marks.len() < cells.len() {
            return Err(format!(
                "{} {} closed the dialog before the last cell",
                c.input.name(),
                c.what
            ));
        }
    }
    // A mark taken while a commit was owed is filled in by the page later: by the text, or by
    // the next key finding it never came (`MARK`). Each is read again once every cell is typed.
    let all = eval("return window.__ime;")?;
    for (i, at) in taken {
        if let Some(m) = all.get(at as usize) {
            marks[i] = m.clone();
        }
    }
    for (i, by) in paced_by {
        marks[i]["paced"] = json!(by);
    }
    for (i, s) in switches {
        marks[i]["switch"] = s;
    }
    #[cfg(windows)]
    for (i, ime) in imes {
        marks[i]["ime"] = ime;
    }
    Ok(marks)
}

/// A commit the input method owed at the cell's end (see `MARK`) that never came, or had not
/// come when the cells ended: the text is lost, whatever the box held.
#[cfg(any(target_os = "linux", windows))]
fn owed(held: &serde_json::Value) -> Vec<String> {
    if held["never"] == true {
        vec![format!(
            "the input method's commit never came: its Return ended the reading with no text, \
             and none came in the {} ms before the next key",
            held["waited_ms"]
        )]
    } else if held["owed"] == true {
        vec![
            "the input method's commit had not come when the cells ended: its Return ended \
              the reading with no text"
                .into(),
        ]
    } else {
        Vec::new()
    }
}

/// Japanese sent from the composer (lc6y6p): a sentence committed, Return sends it, then a
/// reading committed. The message is the whole sentence (none sent with its end missing), and
/// the box holds the reading alone: nothing of the message comes back into it, and the box was
/// emptied, as only a send empties it. The log's length is no measure: a message sent while
/// the agent still answers waits outside it (the log stayed at 3 in runs 52813306132 to
/// 52813347573, each message sent whole).
#[cfg(any(target_os = "linux", windows))]
fn sent_verdict(
    held: &serde_json::Value,
    sentence: &Result<String, String>,
    reading: &Result<String, String>,
) -> Vec<String> {
    let (sentence, reading) = match (sentence, reading) {
        (Ok(s), Ok(r)) => (s.as_str(), r.as_str()),
        (Err(e), _) | (_, Err(e)) => return vec![format!("not typed: {e}")],
    };
    if let Some(e) = held["error"].as_str() {
        return vec![format!("not typed: {e}")];
    }
    let mut wrong = owed(held);
    let enter = held["enter"].as_str();
    if enter != Some(sentence) {
        wrong.push(format!(
            "Return sent {enter:?}, the sentence committed is {sentence:?}"
        ));
    }
    let text = held["text"].as_str();
    if text != Some(reading) {
        wrong.push(format!(
            "after the message was sent the box held {text:?}, the reading typed then {reading:?}"
        ));
    }
    wrong
}

/// The composer's Japanese send cells, one for each sentence: the sentence a key at a time,
/// each after the input method's input of the one before ([`Paced::ime`]; at once, a key of
/// it was lost: "きょうあいい天気ですね。" sent in run 52956175389, 969eq8), its commit's
/// Return and the Return that sends right after, as a person sends what they have just
/// committed (the commit is not waited for: a send before it is the app's to get right,
/// lc6y6p); from that Return on a key at a time, each once the page has had the one before
/// (the open reading and its Return), and Pause.
/// WebView2 dropped a key of that reading typed at once while the page took in the message
/// ("にほご", runs 52802828512 and 52813361519), where a person does not type so fast; the
/// "at once" cell keeps WebView2's dropped keys in the matrix. On Windows only: IBus in
/// WebKitGTK gives the page no event for a key of a reading (the Return cell's are one key down
/// at the commit and the commit, run 52835709709), so a key there has none to wait for; its keys
/// go at once, as they did green (52813456571).
#[cfg(any(target_os = "linux", windows))]
fn send_cells() -> Vec<Cell> {
    let ja = Input::Japanese;
    ja.sentences()
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let mut keys = sentence_keys(ja, s);
            let send = keys.len();
            keys.push(Key::Return);
            keys.extend(ja.open_reading());
            keys.extend([Key::Return, Key::Pause]);
            let pause = keys.len() - 1;
            Cell {
                input: ja,
                what: format!("send {}", n + 1),
                keys,
                corpus: None,
                ends: None,
                at_once: false,
                paced: if cfg!(windows) {
                    vec![
                        Paced {
                            from: 0,
                            to: send - 1,
                            ime: true,
                        },
                        Paced {
                            from: send,
                            to: pause,
                            ime: false,
                        },
                    ]
                } else {
                    Vec::new()
                },
            }
        })
        .collect()
}

/// A cell's verdict: what the box held against the entry, and the cell's own rules.
#[cfg(any(target_os = "linux", windows))]
fn verdict(
    place: &str,
    c: &Cell,
    held: &serde_json::Value,
    entry: &Result<String, String>,
    log_before: &serde_json::Value,
) -> Vec<String> {
    let entry = match entry {
        Ok(e) => e.as_str(),
        Err(e) => return vec![format!("not typed: {e}")],
    };
    if let Some(e) = held["error"].as_str() {
        return vec![format!("not typed: {e}")];
    }
    let mut wrong = owed(held);
    if held["switch"]["after"]["composing"] == true {
        wrong.push(format!(
            "a reading was still open after the switch to it: {}",
            held["switch"]["after"]
        ));
    }
    let text = held["text"].as_str();
    let enter = held["enter"].as_str();
    let goes_on = c.input.keys_go_on_after_commit();
    match (place, c.what.as_str()) {
        // Hangul: the syllable, then Return sends it (the box empties), once; GPUI's field
        // submits as the composer sends.
        ("composer" | "gpui", "return") if goes_on => {
            if text != Some("") {
                wrong.push(format!("Return did not send: the box held {text:?}"));
            }
            if enter != Some(entry.trim_end_matches('\n')) {
                wrong.push(format!(
                    "Return sent {enter:?}, the syllable committed is {:?}",
                    entry.trim_end_matches('\n')
                ));
            }
        }
        // Hangul: the syllable, then Escape closes the dialog (the view keeps the syllable).
        ("dialog", "cancel") if goes_on => {
            if held["dialog"] != false {
                wrong.push(format!(
                    "Escape after the syllable left the dialog open ({text:?})"
                ));
            }
        }
        _ => {
            if text != Some(entry) {
                wrong.push(format!("held {text:?}, the reference {entry:?}"));
            }
            if held["dialog"] == false && held["log"].is_null() {
                wrong.push("the dialog closed".into());
            }
        }
    }
    match c.what.as_str() {
        "cancel" if !goes_on => {
            if text != Some("") {
                wrong.push(format!("a cancelled reading left {text:?}"));
            }
            // The input method left as the cancel found it; Escape with no reading the page's
            // own key down (not the input method's), with no input, the box as it was (jncu5t).
            let ime = &held["ime"];
            if !ime.is_null() && ime["after"] != ime["before"] {
                wrong.push(format!("the cancel left the input method otherwise: {ime}"));
            }
            let off = &ime["off_escape"];
            if !off.is_null() {
                let own = off["page"]["got"]
                    .as_array()
                    .is_some_and(|g| g.iter().any(|e| e == "down Escape Escape 27"));
                if off["before"]["open"] != 0
                    || off["after"] != off["before"]
                    || !own
                    || off["page"]["inputs"] != 0
                    || off["page"]["box"] != ""
                    || off["on_again"] != ime["before"]
                {
                    wrong.push(format!(
                        "Escape with the input method off changed something, or it did not \
                         come back as it was: {off}"
                    ));
                }
            }
            let plain = &ime["plain_escape"];
            if !plain.is_null() {
                let own = plain["page"]["got"]
                    .as_array()
                    .is_some_and(|g| g.iter().any(|e| e == "down Escape Escape 27"));
                if !own
                    || plain["page"]["inputs"] != 0
                    || plain["page"]["box"] != ""
                    || plain["ime"] != ime["before"]
                {
                    wrong.push(format!(
                        "Escape with no reading was not the page's own key, or changed something: \
                         {plain}"
                    ));
                }
            }
        }
        "return" if !goes_on => {
            if text.is_none_or(str::is_empty) {
                wrong.push("Return in the reading committed nothing (or sent it)".into());
            }
            if let Some(sent) = enter {
                wrong.push(format!(
                    "Return in the reading reached the page as a Return ({sent:?})"
                ));
            }
            if &held["log"] != log_before {
                wrong.push(format!(
                    "Return in the reading sent a message (log {log_before} → {})",
                    held["log"]
                ));
            }
        }
        _ => {}
    }
    wrong
}

/// Only a sentence that lost its tail asks for the field's trace (6oc9ly): one that came whole,
/// or with another candidate, or longer, or a cell with no sentence (Return, Escape), asks for
/// none, so a clean run's output is as it was.
#[cfg(any(target_os = "linux", windows))]
#[test]
fn only_a_sentence_that_lost_its_tail_asks_for_the_trace() {
    use serde_json::json;
    let cells = cells(Input::Japanese);
    let sentence = cells.iter().find(|c| c.what == "sentence 1").unwrap();
    let cancel = cells.iter().find(|c| c.what == "cancel").unwrap();
    let whole: Result<String, String> = Ok("今日はいい天気ですね。".into());
    assert!(lost_tail(sentence, &json!("今日はいい天気"), &whole));
    assert!(lost_tail(sentence, &json!(""), &whole), "nothing came");
    assert!(!lost_tail(
        sentence,
        &json!("今日はいい天気ですね。"),
        &whole
    ));
    assert!(
        !lost_tail(sentence, &json!("今日はいい天気です音。"), &whole),
        "a candidate"
    );
    assert!(
        !lost_tail(sentence, &json!("今日はいい天気ですね。あ"), &whole),
        "longer"
    );
    assert!(!lost_tail(sentence, &json!(null), &whole), "no mark");
    assert!(!lost_tail(
        sentence,
        &json!("今日は"),
        &Err("no reference".into())
    ));
    assert!(
        !lost_tail(cancel, &json!(""), &Ok("にほんご".into())),
        "no sentence"
    );
}

/// Whether a sentence's text is a strict start of the reference's (`entry`): its tail lost, as
/// 6oc9ly saw GPUI's field hold "今日はいい天気" of "今日はいい天気ですね。" (52969040483).
#[cfg(any(target_os = "linux", windows))]
fn lost_tail(c: &Cell, text: &serde_json::Value, entry: &Result<String, String>) -> bool {
    match (&c.corpus, text.as_str(), entry) {
        (Some(_), Some(t), Ok(e)) => t.len() < e.len() && e.starts_with(t),
        _ => false,
    }
}

/// A cell of GPUI's field that lost its tail ([`lost_tail`]): the field's trace of it, written
/// to stderr and kept in its mark (`trace`, into `FAUSTIAN_IME_OUT`), so the run that sees it
/// can say why (6oc9ly). A clean cell asks for none.
#[cfg(any(target_os = "linux", windows))]
fn with_trace(
    f: &mut field::Field,
    c: &Cell,
    entry: &Result<String, String>,
    mark: &mut serde_json::Value,
) {
    if !lost_tail(c, &mark["text"], entry) {
        return;
    }
    let trace = f
        .trace()
        .unwrap_or_else(|e| serde_json::json!({ "error": e }));
    let lines = |at: &str| -> String {
        trace[at]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|l| l.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default()
    };
    eprintln!(
        "GPUI's field, {} {}: its tail lost ({} of {entry:?}); the field's trace of the cell, {} \
         older lines let go:\n{}\n-- after its mark:\n{}\n-- the trace's end",
        c.input.name(),
        c.what,
        mark["text"],
        trace["dropped"],
        lines("before"),
        lines("after"),
    );
    mark["trace"] = trace;
}

/// What GPUI's own text field ([`field`]) held after each of `cells`, typed in order, as the
/// islands' boxes are ([`typed_into`]): its window given the focus before each cell, the keys
/// through the OS. A cell with no mark ends the field's cells (its reading may be anywhere).
#[cfg(target_os = "linux")]
fn typed_into_field(
    cells: &[Cell],
    entry: &[Result<String, String>],
) -> Result<Vec<serde_json::Value>, String> {
    use serde_json::json;
    let mut f = field::Field::start(&[])?;
    let mut marks = Vec::new();
    let mut last = None;
    let mut switched = Ok(());
    for (c, e) in cells.iter().zip(entry) {
        if last != Some(c.input) {
            switched = switch(c.input);
            last = Some(c.input);
        }
        if let Err(e) = &switched {
            marks.push(json!({"text": null, "error": e}));
            continue;
        }
        // The keyboard map read after the layout is set, as for the reference.
        let kb = xkeys::Keyboard::new()?;
        kb.focus(f.window as u32)?;
        kb.type_keys(&c.keys)?;
        match f.line() {
            Ok(mut mark) => {
                println!("GPUI's field, {} {}: {mark}", c.input.name(), c.what);
                with_trace(&mut f, c, e, &mut mark);
                marks.push(mark);
            }
            Err(e) => {
                marks.push(json!({"text": null, "error": format!("no mark from the field: {e}")}));
                break;
            }
        }
    }
    Ok(marks)
}

/// What GPUI's own text field ([`field`]) held after each of `cells`, typed in order, as the
/// islands' boxes are ([`typed_into`]): its window brought to the front before each cell, the
/// keys through the OS; the input method switched, settled and put on again as for them. A cell
/// that ends on its text (Microsoft Pinyin) is typed a key at a time, each after the field has
/// had the one before, and waited for in the field; the "at once" cell all at once, as in the
/// pages, to see whether GPUI's field loses keys where WebView2 does.
#[cfg(windows)]
fn typed_into_field(
    cells: &[Cell],
    entry: &[Result<String, String>],
) -> Result<Vec<serde_json::Value>, String> {
    use serde_json::json;
    let mut f = field::Field::start(&[])?;
    let os = Os::new()?;
    let mut marks = Vec::new();
    let mut last = None;
    let mut switched = Ok(());
    let mut broken: Option<(Input, String)> = None;
    for (c, e) in cells.iter().zip(entry) {
        if let Some((input, why)) = &broken
            && *input == c.input
        {
            marks.push(json!({"text": null, "error": format!("not typed after {why}")}));
            continue;
        }
        winkeys::to_the_front(f.window).map_err(|e| format!("GPUI's field {e}"))?;
        let first = last != Some(c.input);
        if first {
            switched = os
                .switch(c.input)
                .and_then(|()| os.settle(c.input, &mut || f.line().map(drop)));
            last = Some(c.input);
        }
        if let Err(e) = &switched {
            marks.push(json!({"text": null, "error": e}));
            continue;
        }
        let mut tries = 0;
        let mark = loop {
            let marked = match &c.ends {
                None => os.type_keys(&c.keys).and_then(|()| f.line()),
                Some(ends) if c.at_once => os
                    .type_keys(&c.keys)
                    .and_then(|()| f.settled(c.keys.len(), ends, AT_ONCE_MS)),
                Some(ends) => c
                    .keys
                    .iter()
                    .try_for_each(|k| {
                        let before = f.downs();
                        os.type_keys(std::slice::from_ref(k))?;
                        f.down_after(before).map_err(|e| format!("{k:?}: {e}"))
                    })
                    .and_then(|()| f.settled(c.keys.len(), ends, driven::WAIT_MS)),
            };
            let mark = match marked {
                Ok(m) => m,
                Err(e) => break Err(format!("no mark from the field: {e}")),
            };
            // As in the pages: the first cell after the switch with no key taken by an input
            // method that composes, its on key again.
            if first
                && c.input.composes()
                && mark["took"] == 0
                && tries < 2
                && os.on_again(c.input, &mut || f.line().map(drop))?
            {
                tries += 1;
                AGAIN_FIELD.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                println!(
                    "GPUI's field: {} {}: no key taken by the input method, its on key again",
                    c.input.name(),
                    c.what
                );
                continue;
            }
            break Ok(mark);
        };
        match mark {
            Ok(mut m) => {
                println!("GPUI's field, {} {}: {m}", c.input.name(), c.what);
                with_trace(&mut f, c, e, &mut m);
                marks.push(m);
            }
            Err(e) => {
                marks.push(json!({"text": null, "error": e}));
                broken = Some((
                    c.input,
                    format!("{} {} had no mark", c.input.name(), c.what),
                ));
            }
        }
    }
    Ok(marks)
}

/// The app's window made the active one and given the input focus, then the new agent dialog
/// opened as a user does: Tab through the OS to the list's first stop (the new agent button),
/// Return; its box has the keyboard. `except`: a window of the test's own that is not the app's
/// (Linux: no window manager says which one is the active one).
#[cfg(any(target_os = "linux", windows))]
fn to_the_dialog(d: &driven::Driven, except: &[u32]) -> Result<(), String> {
    use serde_json::json;
    let os = Os::new()?;
    #[cfg(windows)]
    let _ = except;
    d.event("ready", 0)?;
    // The shell page has named its parts, the list among them (Tab before that enters the
    // page as a whole), as in `tests/focus_other.rs`.
    let mut seen = 0;
    loop {
        let e = d.call(
            "wait_for",
            json!({"cond": {"event": "page_focus", "after": seen}, "timeout_ms": driven::WAIT_MS}),
        )?;
        seen = e["event"]["seq"]
            .as_u64()
            .ok_or("a page_focus event with no seq")?;
        if e["event"]["data"]["said"]["parts"]
            .as_array()
            .is_some_and(|p| p.iter().any(|x| x == "inbox"))
        {
            break;
        }
    }
    let t = d.last_seq()?;
    d.call("window.activate", json!({}))?;
    // No window manager under Xvfb: the test gives the window the input focus.
    #[cfg(target_os = "linux")]
    {
        let kb = xkeys::Keyboard::new()?;
        kb.focus(kb.child_window(except)?)?;
    }
    d.event("accounts_read", t)?;
    // The new agent dialog, reached as a user does: Tab through the OS to the list's first
    // stop (the new agent button), Return.
    os.switch(Input::TurkishQ)?;
    // The keyboard is the title's where the window starts (no focus event says so), or a
    // click gives it.
    let now = d
        .call("events", json!({}))?
        .as_array()
        .into_iter()
        .flatten()
        .rfind(|e| e["name"] == "focus")
        .map_or(Some("title".to_string()), |e| {
            e["data"]["owner"].as_str().map(String::from)
        });
    let mut t = if now.as_deref() == Some("title") {
        d.last_seq()?
    } else {
        let t = d.last_seq()?;
        d.call("click", json!({"test_id": "app.label.title"}))?;
        d.owner(t, "title")?
    };
    let mut bar = Vec::new();
    loop {
        if bar.len() > 8 {
            return Err(format!("Tab did not reach the shell's list: {bar:?}"));
        }
        os.type_keys(&[Key::Tab])?;
        let (owner, seq) = driven::next_owner(d, t)?;
        t = seq;
        if owner == "shell:inbox" {
            break;
        }
        bar.push(owner);
    }
    // The keyboard's owner moves before the page has focused its stop: Return waits for
    // the button focused in a document with the focus (as in `tests/focus_other.rs`).
    d.call(
        "island.wait_for",
        json!({"island": "shell", "selector": "body", "timeout_ms": driven::WAIT_MS,
            "until": "return document.hasFocus() && document.activeElement.matches('.fa-new') || null;"}),
    )
    .map_err(|e| format!("the list's first stop without the OS focus: {e}"))?;
    os.type_keys(&[Key::Return])?;
    d.event("new_agent_dialog", t)?;
    d.call(
        "island.wait_for",
        json!({"island": "shell", "selector": ".na-modal textarea.txt", "timeout_ms": driven::WAIT_MS,
            "until": "return document.hasFocus() && document.activeElement === document.querySelector('.na-modal textarea.txt') || null;"}),
    )
    .map_err(|e| format!("the dialog's box without the OS focus: {e}"))?;
    Ok(())
}

/// Out of the dialog (no input method takes Escape on a layout), into a new chat: its composer
/// has the keyboard.
#[cfg(any(target_os = "linux", windows))]
fn to_the_composer(d: &driven::Driven) -> Result<(), String> {
    use serde_json::json;
    let os = Os::new()?;
    os.switch(Input::TurkishQ)?;
    os.type_keys(&[Key::Escape])?;
    d.start_chat()?;
    d.call(
        "island.wait_for",
        json!({"selector": "#input", "timeout_ms": driven::WAIT_MS,
            "until": "return document.hasFocus() && document.activeElement === document.querySelector('#input') || null;"}),
    )
    .map_err(|e| format!("the composer without the OS focus: {e}"))?;
    Ok(())
}

/// A cell known to be red, and why. A test fails on a red cell that is not in its list, and on
/// a listed cell that turned green, so a fixed fault leaves the list with its fix.
#[cfg(any(target_os = "linux", windows))]
pub struct Red {
    /// `dialog`, `composer` or `gpui` (GPUI's own field), or `*` for every one.
    pub place: &'static str,
    /// The cell, or `*` for every one.
    pub cell: &'static str,
    /// The sentence's language (clipboard) or the input method (IME), or `*` for every one.
    pub lang: &'static str,
    /// `app`: the app's own fault, to be fixed; `platform`: the engine or the OS allows no
    /// other; `test`: the test's own setup cannot do it on this runner.
    pub kind: &'static str,
    pub why: &'static str,
    /// Who fixes it: an item's id, or a later PR of y78ybh.
    pub by: &'static str,
}

/// The IME matrix's red cells on Linux (WebKitGTK under Xvfb, IBus).
#[cfg(target_os = "linux")]
const EXPECTED_RED: &[Red] = &[
    Red {
        place: "gpui",
        cell: "cancel",
        lang: "ja",
        kind: "platform",
        why: IBUS_XIM_CANCEL,
        by: "8ibi5f",
    },
    Red {
        place: "gpui",
        cell: "cancel",
        lang: "zh",
        kind: "platform",
        why: IBUS_XIM_CANCEL,
        by: "8ibi5f",
    },
];

/// Escape cancels the reading in IBus: the GTK view and both islands, on IBus's GTK module,
/// end empty. GPUI's field is on IBus's XIM server (`ibus-daemon --xim`), and IBus 1.5.29's XIM
/// server never tells an XIM client that Escape cancelled the reading: after the Escape it sends
/// nothing (no empty preedit draw, no preedit done) until something else ends the reading, such
/// as the next `ibus engine` (run 52949832171, 8ibi5f). GPUI passes on what XIM sends (the field
/// empties at an empty preedit, its own test), so the reading stays marked. Hangul commits its
/// syllable at Escape, so ko is green.
#[cfg(target_os = "linux")]
const IBUS_XIM_CANCEL: &str = "IBus 1.5.29's XIM server never tells an XIM client that Escape \
     cancelled the reading (no empty preedit draw, no preedit done), so GPUI's field keeps it \
     marked; on IBus's GTK module the GTK view and both islands end empty; run 52949832171";

/// The IME matrix's red cells on Windows (WebView2, TSF).
#[cfg(windows)]
const EXPECTED_RED: &[Red] = &[
    Red {
        place: "dialog",
        cell: "at once",
        lang: "zh",
        kind: "platform",
        why: AT_ONCE_WEBVIEW2,
        by: AT_ONCE_BY,
    },
    Red {
        place: "composer",
        cell: "at once",
        lang: "zh",
        kind: "platform",
        why: AT_ONCE_WEBVIEW2,
        by: AT_ONCE_BY,
    },
];

/// The islands' "at once" cell; GPUI's field types it too, with no listing, to show whether
/// the keys are lost in WebView2 or before any window gets them.
#[cfg(windows)]
const AT_ONCE_WEBVIEW2: &str = "WebView2 with Microsoft Pinyin drops keys that come at once \
     through SendInput; the RichEdit control drops none; run 52734369159. A person does not type \
     so fast";
#[cfg(windows)]
const AT_ONCE_BY: &str = "the platform (WebView2); a green cell here means it changed";

/// Each place's counts for the S1 report's table (y78ybh E), from the matrix's rows in order:
/// its cells, green, red as listed by the app's known faults or the test's setup
/// (`expected_red`), red by the platform, and red as not listed (`unexpected`). Printed, and
/// written beside `out` (`matrix.json` → `matrix.summary.json`) when there is one.
#[cfg(any(target_os = "linux", windows))]
fn summary(table: &[serde_json::Value], out: Option<&str>) -> Vec<serde_json::Value> {
    use serde_json::json;
    let mut places: Vec<(String, [u64; 5])> = Vec::new();
    for row in table {
        let place = row["place"].as_str().unwrap_or_default().to_string();
        if places.last().is_none_or(|(p, _)| *p != place) {
            places.push((place, [0; 5]));
        }
        let n = &mut places.last_mut().expect("pushed").1;
        n[0] += 1;
        let kind = row["expected_red"]["kind"].as_str();
        match (row["pass"] == true, kind) {
            (true, None) => n[1] += 1,
            (false, Some("platform")) => n[3] += 1,
            (false, Some(_)) => n[2] += 1,
            _ => n[4] += 1,
        }
    }
    let rows: Vec<_> = places
        .into_iter()
        .map(|(place, n)| {
            json!({"place": place, "cells": n[0], "green": n[1], "expected_red": n[2],
                "platform": n[3], "unexpected": n[4]})
        })
        .collect();
    for r in &rows {
        println!("{}", json!({ "summary": r }));
    }
    if let Some(out) = out {
        let at = format!("{}.summary.json", out.strip_suffix(".json").unwrap_or(out));
        std::fs::write(&at, serde_json::to_string_pretty(&rows).unwrap())
            .unwrap_or_else(|e| panic!("{at}: {e}"));
    }
    rows
}

/// How long the page is given for the "at once" cell's text: lost keys leave it unreached.
#[cfg(any(target_os = "linux", windows))]
const AT_ONCE_MS: u64 = 15_000;

/// How often an input method's on key was pressed again (`Os::on_again`), in the reference and
/// in the islands' pages.
#[cfg(any(target_os = "linux", windows))]
static AGAIN_REFERENCE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(any(target_os = "linux", windows))]
static AGAIN_APP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The same in GPUI's field (Windows).
#[cfg(windows)]
static AGAIN_FIELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether the matrix runs here: only on a CI runner that lets the window come to the front and
/// has the input methods.
#[cfg(any(target_os = "linux", windows))]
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

/// The matrix: every cell typed into the reference, then into the new agent dialog's box in the
/// shell island (Tab reaches it through the OS, as in `tests/focus_other.rs`), then into a chat's
/// composer, then (Linux) into GPUI's own text field once the app is closed; every cell is typed
/// before any verdict, so one run gives the whole matrix (written to `FAUSTIAN_IME_OUT` when
/// set).
#[cfg(any(target_os = "linux", windows))]
fn matrix() {
    use serde_json::{Value, json};
    let cells: Vec<Cell> = Input::ALL.iter().flat_map(|&i| cells(i)).collect();
    let entry = reference(&cells).unwrap_or_else(|e| panic!("the reference: {e}"));
    let sends = send_cells();
    let mut dialog = Vec::new();
    let mut composer = Vec::new();
    let mut sent = Vec::new();
    driven::driven(|d| {
        to_the_dialog(d, &[])?;
        dialog = typed_into(d, "shell", &cells)?;
        to_the_composer(d)?;
        composer = typed_into(d, "chat", &cells)?;
        sent = typed_into(d, "chat", &sends)?;
        Ok(())
    });
    // GPUI's own field, after the app is closed (y78ybh D).
    let field = typed_into_field(&cells, &entry).unwrap_or_else(|e| panic!("GPUI's field: {e}"));
    let places = [
        ("dialog", &dialog),
        ("composer", &composer),
        ("gpui", &field),
    ];

    let mut table = Vec::new();
    let mut failed = Vec::new();
    let (mut green, mut app_red, mut platform_red, mut test_red) = (0, 0, 0, 0);
    for (place, held) in places {
        let mut log_before = held.first().map_or(Value::Null, |h| h["log"].clone());
        for ((c, h), e) in cells.iter().zip(held.iter()).zip(entry.iter()) {
            let wrong = verdict(place, c, h, e, &log_before);
            log_before = h["log"].clone();
            let known = EXPECTED_RED.iter().find(|r| {
                (r.place == "*" || r.place == place)
                    && (r.cell == "*" || r.cell == c.what)
                    && (r.lang == "*" || r.lang == c.input.name())
            });
            let mut row = json!({"place": place, "input": c.input.name(), "cell": c.what,
                "held": h["text"], "marked": h["marked"], "sent": h["enter"], "dialog_open": h["dialog"],
                "got": if c.corpus.is_none() || c.ends.is_some() { h["got"].clone() } else { Value::Null }, "entry": e.as_ref().ok(), "corpus": c.corpus,
                "candidate_differs": c.corpus.as_deref().zip(e.as_ref().ok()).is_some_and(|(t, e)| t != e),
                "pause_taken_by_the_input_method": h["eaten"], "error": h["error"],
                "late_ms": h["late_ms"], "waited_ms": h["waited_ms"],
                "paced": h["paced"], "switch": h["switch"],
                "pass": wrong.is_empty(), "wrong": wrong,
                "expected_red": known.map(|r| json!({"kind": r.kind, "why": r.why, "by": r.by}))});
            if !h["trace"].is_null() {
                row["trace"] = h["trace"].clone();
            }
            println!("{row}");
            match (wrong.is_empty(), known) {
                (true, None) => green += 1,
                (false, Some(r)) if r.kind == "platform" => platform_red += 1,
                (false, Some(r)) if r.kind == "test" => test_red += 1,
                (false, Some(_)) => app_red += 1,
                (false, None) => failed.push(format!(
                    "{place} {} {}: {}",
                    c.input.name(),
                    c.what,
                    wrong.join("; ")
                )),
                (true, Some(r)) => failed.push(format!(
                    "{place} {} {}: green, but listed as red ({}); take it out of EXPECTED_RED",
                    c.input.name(),
                    c.what,
                    r.why
                )),
            }
            table.push(row);
        }
        if held.len() < cells.len() {
            failed.push(format!(
                "{place}: {} cells not typed after the one with no mark",
                cells.len() - held.len()
            ));
        }
    }
    // The composer's send cells: each sentence's entry is its own cell's, the reading's the
    // Japanese Return cell's.
    let entry_of = |what: &str| {
        cells
            .iter()
            .zip(entry.iter())
            .find(|(c, _)| c.input == Input::Japanese && c.what == what)
            .map_or_else(
                || Err(format!("no Japanese {what} cell")),
                |(_, e)| e.clone(),
            )
    };
    let reading = entry_of("return");
    for (n, (c, h)) in sends.iter().zip(sent.iter()).enumerate() {
        let sentence = entry_of(&format!("sentence {}", n + 1));
        let wrong = sent_verdict(h, &sentence, &reading);
        let row = json!({"place": "composer send", "input": c.input.name(), "cell": c.what,
            "held": h["text"], "sent": h["enter"], "entry": sentence.as_ref().ok(),
            "error": h["error"], "late_ms": h["late_ms"], "waited_ms": h["waited_ms"],
            "got": if wrong.is_empty() { Value::Null } else { h["got"].clone() },
            "pass": wrong.is_empty(), "wrong": wrong});
        println!("{row}");
        if wrong.is_empty() {
            green += 1;
        } else {
            failed.push(format!("composer send ja {}: {}", c.what, wrong.join("; ")));
        }
        table.push(row);
    }
    if sent.len() < sends.len() {
        failed.push(format!(
            "composer: {} send cells not typed after the one with no mark",
            sends.len() - sent.len()
        ));
    }
    let out = std::env::var("FAUSTIAN_IME_OUT").ok();
    if let Some(out) = &out {
        std::fs::write(out, serde_json::to_string_pretty(&table).unwrap())
            .unwrap_or_else(|e| panic!("{out}: {e}"));
    }
    summary(&table, out.as_deref());
    println!(
        "{} cells: {green} green, {app_red} red by the app's known faults, {platform_red} red by \
         the platform, {test_red} red by the test's setup",
        table.len()
    );
    println!(
        "the input method's on key again: {} in the reference, {} in the app",
        AGAIN_REFERENCE.load(std::sync::atomic::Ordering::Relaxed),
        AGAIN_APP.load(std::sync::atomic::Ordering::Relaxed)
    );
    #[cfg(windows)]
    println!(
        "the input method's on key again in GPUI's field: {}",
        AGAIN_FIELD.load(std::sync::atomic::Ordering::Relaxed)
    );
    assert!(
        failed.is_empty(),
        "{} of {} cells not as expected:\n{}",
        failed.len(),
        table.len(),
        failed.join("\n")
    );
}

/// Real input methods type into both islands as into a GTK text view (y78ybh, UI-S1.8, Linux X11):
/// the Turkish Q and F layouts, Japanese (Mozc), Chinese (libpinyin) and Korean (Hangul), five
/// sentences each, and for the three that compose, Return and Escape in an open reading (Mozc and
/// Pinyin: committed and not sent, cancelled and nothing left; Hangul: the syllable committed,
/// then the key's own work), in the dialog's box and then a chat's composer, and the same in
/// GPUI's own text field (y78ybh D: the depth-0 measure's GPUI side) ([`matrix`]).
#[cfg(target_os = "linux")]
#[test]
fn real_input_methods_type_into_both_islands_as_into_a_gtk_text_view() {
    if runs_here() {
        matrix();
    }
}

/// Real input methods type into both islands as into a RichEdit control (y78ybh, UI-S1.8,
/// Windows TSF): the Turkish Q and F layouts, Microsoft IME (Japanese), Microsoft Pinyin and the
/// Microsoft Korean IME, five sentences each, and for the three that compose, Return and Escape
/// in an open reading, in the dialog's box and then a chat's composer ([`matrix`]). Here the page
/// gets the composition's events, so Return and Escape in a reading also show the page's guard:
/// a Return that is the input method's must not send, a cancelled reading must leave nothing.
#[cfg(windows)]
#[test]
fn real_input_methods_type_into_both_islands_as_into_a_rich_edit() {
    if runs_here() {
        matrix();
    }
}
