//! The terminal drawer (fpbz85): ⌃` opens it under the window's pages, with one of the hub's
//! terminals in it (xterm.js in a web island), and the keyboard goes there. The app opens
//! hidden under the test driver (`t01-driver`, as in `tests/focus.rs`) against the real hub.
//!
//! The terminal's program is `/bin/sh` (`SHELL`), in the test's scratch home, with no start
//! file of the machine's own: `HOME`, `ZDOTDIR` are the scratch folder's, `ENV` and `BASH_ENV`
//! are empty. On Windows it is the system's `ComSpec` (cmd.exe), as it is for the user: the
//! lines typed into it are cmd's ([`shell`]), the same steps in one body. Keys are dispatched in the page, on xterm.js's text area, in the order a browser
//! sends them (keydown, then keypress unless the keydown was taken, then input).
//!
//! With `FAUSTIAN_LOOK_DIR` set, the window before and after ⌃` is saved there
//! (`term-0-before.png`, `term-1-after.png`), and before the app closes and after it opens
//! again (`term-2-before-restart.png`, `term-3-after-restart.png`), and before and after
//! "Giriş yap" (`term-4-before-sign-in.png`, `term-5-after-sign-in.png`), the first screen and
//! a signed-out account's card (`term-6-first-screen.png`, `term-7-accounts-card.png`), with one
//! tab and with three (`term-8-one-tab.png`, `term-9-three-tabs.png`), and asking before a tab
//! where a program runs is closed (`term-10-close-asks.png`), and "Giriş yap" without Claude
//! Code (`term-11-no-claude.png`), a tab whose program ended with an error
//! (`term-12-tab-failed.png`), and its lines in a chat's message box (`term-13-to-agent.png`),
//! and a web link's menu over the terminal (`term-14-link-menu.png`), and the search over it
//! (`term-15-find.png`), and the pages at 1.25 times their size (`term-18-zoom.png`), in a
//! window narrow enough for the narrow rail then (`term-19-zoom-narrow.png`), and an agent's
//! read-only tab (`term-20-agent.png`).
//!
//! macOS, Linux (dash is Linux's `/bin/sh`) and Windows. Where Windows differs for the user,
//! the test says so on that line: the sign-in stand-ins are `.cmd` files, run through cmd.exe
//! as npm's are.

mod common;
// The helpers this file does not use are other tests'.
#[allow(dead_code)]
#[path = "keys/driven.rs"]
mod driven;

use std::path::PathBuf;

use common::Scratch;
use driven::{Driven, WAIT_MS, driven_on_machine, press};
use image::{Rgba, RgbaImage, imageops};
use serde_json::{Value, json};
use t01_driver::client;

/// The page's text so far (the whole buffer, scrollback too), one line per row.
const TEXT_JS: &str = "const b = window.faustianTerm.term.buffer.active; const out = []; \
     for (let i = 0; i < b.length; i++) out.push(b.getLine(i).translateToString(true)); \
     return out.join('\\n');";

/// What the test watches in the page: every `onData` (what goes to the hub as term.input) but
/// the focus reports the program asked for (`ESC[I`, `ESC[O`: ConPTY asks for them on Windows,
/// and a test's window loses the keyboard), which are neither typing nor an answer; and an
/// attribute that changes each time xterm.js parsed a write, so that a wait on the page looks
/// again (a hidden page may not draw).
const WATCH_JS: &str = "window.__sent = []; \
     window.faustianTerm.term.onData((d) => { \
       if (d !== '\\x1b[I' && d !== '\\x1b[O') window.__sent.push(d); }); \
     let n = 0; window.faustianTerm.term.onWriteParsed(() => \
       document.documentElement.setAttribute('data-parsed', String(++n))); \
     return true;";

/// Typing in the page as a browser delivers it, on xterm.js's text area: `text(s)` as the text
/// a keyboard layout gives (input events), `key(k, code, keyCode, shift)` as one key (keydown,
/// keypress unless taken, input unless taken), `dead(mark, letter, result)` as a dead key and
/// the letter after it (a composition), `enter()`.
const TYPE_JS: &str = "const ta = document.querySelector('.xterm-helper-textarea'); ta.focus(); \
     const legacy = (e, keyCode, charCode) => { \
       for (const [k, v] of [['keyCode', keyCode], ['which', keyCode || charCode], ['charCode', charCode]]) \
         Object.defineProperty(e, k, { get: () => v }); return e; }; \
     const fire = (type, init, keyCode, charCode) => { \
       const e = legacy(new KeyboardEvent(type, Object.assign({ bubbles: true, cancelable: true }, init)), keyCode, charCode); \
       ta.dispatchEvent(e); return e.defaultPrevented; }; \
     const input = (data, inputType) => { ta.value += data; \
       ta.dispatchEvent(new InputEvent('input', { data, inputType, bubbles: true })); }; \
     const text = (s) => { for (const ch of s) input(ch, 'insertText'); }; \
     const key = (k, code, keyCode, shift) => { \
       const init = { key: k, code, shiftKey: !!shift }; \
       if (fire('keydown', init, keyCode, 0)) return; \
       if (fire('keypress', init, 0, k.codePointAt(0))) return; \
       input(k, 'insertText'); }; \
     const enter = () => { if (!fire('keydown', { key: 'Enter', code: 'Enter' }, 13, 0)) \
       fire('keypress', { key: 'Enter', code: 'Enter' }, 0, 13); }; \
     const dead = (mark, letter, result) => { \
       fire('keydown', { key: 'Dead', code: 'Quote' }, 229, 0); \
       ta.dispatchEvent(new CompositionEvent('compositionstart', { data: '' })); \
       ta.value += mark; \
       ta.dispatchEvent(new CompositionEvent('compositionupdate', { data: mark })); \
       fire('keydown', { key: letter, code: 'KeyE' }, 229, 0); \
       ta.value = ta.value.slice(0, -mark.length) + result; \
       ta.dispatchEvent(new CompositionEvent('compositionend', { data: result })); };";

/// The environment of a terminal whose program reads no start file of the machine's.
///
/// The hub gives a terminal the program folders it searches as its `PATH`, and a test makes
/// those one empty folder of its own (no agent of the machine's is found). On macOS the login
/// shell's `/etc/profile` adds the system's folders (`path_helper`); Linux's does not, so there
/// the test's own home has a `.profile` that adds them, as a login shell reads it.
fn quiet_shell(s: &Scratch) -> Vec<(&'static str, String)> {
    let zdot = s.dir.path().join("zdot");
    std::fs::create_dir_all(&zdot).unwrap();
    if cfg!(target_os = "linux") {
        std::fs::create_dir_all(s.user()).unwrap();
        std::fs::write(
            s.user().join(".profile"),
            "PATH=\"$PATH:/usr/local/bin:/usr/bin:/bin\"; export PATH\n",
        )
        .unwrap();
    }
    vec![
        ("SHELL", "/bin/sh".into()),
        ("ZDOTDIR", zdot.display().to_string()),
        ("ENV", String::new()),
        ("BASH_ENV", String::new()),
        ("TERM_PROGRAM", String::new()),
    ]
}

/// [`quiet_shell`] for a test that opens the app again while its hub runs on. Only the window
/// that started the hub reaches its terminals (plan/19-pencere-kaniti-tr.md §3, 3d); the app
/// opened again gets there as a signed install's does, by the hub's verifier giving it a fresh
/// key (`ui.key`). This test build is not signed: its hub (faustiand's TEST ONLY `test-verifier`,
/// on with `automation`) takes every process of the app's own file as the app
/// (`FAUSTIAN_TEST_GENUINE=hub-exe`).
fn opened_again(s: &Scratch) -> Vec<(&'static str, String)> {
    let mut env = quiet_shell(s);
    env.push(("FAUSTIAN_TEST_GENUINE", "hub-exe".into()));
    env
}

/// The app's chord from the terminal: `mac`'s ⌘ on macOS, `other` on Windows and Linux, where
/// a Ctrl+letter the program reads is the app's with Shift (KLAVYE.md, "Terminal odaktayken").
fn on_os<'a>(mac: &'a str, other: &'a str) -> &'a str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

/// A line for the terminal's program: `posix` for sh (macOS, Linux), `cmd` for cmd.exe
/// (Windows). cmd's lines need no program of the machine's but its own (the terminal's `PATH`
/// is the test's empty folder of programs), or name it by its full path (`%SystemRoot%`).
fn shell<'a>(posix: &'a str, cmd: &'a str) -> &'a str {
    if cfg!(windows) { cmd } else { posix }
}

/// The name the hub gives a terminal of the user's: its shell's (sh, cmd.exe's "cmd").
const SHELL_NAME: &str = if cfg!(windows) { "cmd" } else { "sh" };

/// What the shell's first prompt ends with: sh's `$`, cmd's `>` (after its folder).
const PROMPT: &str = if cfg!(windows) { ">" } else { "$" };

/// A program that runs until it is stopped and prints back each line typed: `cat`; on Windows
/// PowerShell reading lines (`-NoProfile`: no start file of the machine's).
const CAT: &str = if cfg!(windows) {
    r#"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe -NoProfile -Command "while (($l = [Console]::ReadLine()) -ne $null) { $l }""#
} else {
    "cat"
};

/// [`CAT`]'s name as the hub says it (`program`).
const CAT_NAME: &str = if cfg!(windows) { "powershell" } else { "cat" };

/// Waits for the shell's first prompt ([`PROMPT`]); the terminal's text.
fn first_prompt(d: &Driven) -> Result<String, String> {
    shows(d, PROMPT)
}

/// The question before a terminal whose program runs is closed, naming the program as the hub
/// says it (`program`).
fn closing_asks(program: &str) -> String {
    format!("{SHELL_NAME} terminalinde {program} çalışıyor. Kapatılsın mı?")
}

/// The test's own program `name` (`claude`, `codex`, `opencode`) in the folder of programs of
/// [`Scratch::tools`]: `posix` as a `#!/bin/sh` script, or on Windows `cmd` as `name.cmd`, which
/// the hub runs through cmd.exe as npm's are (the search takes a `name.exe` first: there is
/// none). Its path, to take it away again.
fn stand_in(s: &Scratch, name: &str, posix: &str, cmd: &str) -> PathBuf {
    let bin = s.dir.path().join("bin");
    let path = if cfg!(windows) {
        let _ = std::fs::remove_file(bin.join(format!("{name}.exe")));
        bin.join(format!("{name}.cmd"))
    } else {
        bin.join(name)
    };
    std::fs::write(&path, shell(posix, cmd)).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

/// Runs a function body in the terminal's page.
fn in_term(d: &Driven, js: &str) -> Result<Value, String> {
    d.call("island.eval", json!({"island": "term", "js": js}))
}

/// Waits until the terminal's text has `want`; the text.
fn shows(d: &Driven, want: &str) -> Result<String, String> {
    let until = format!(
        "const s = (() => {{ {TEXT_JS} }})(); return s.includes({}) ? s : null;",
        json!(want)
    );
    let got = d
        .call(
            "island.wait_for",
            json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| {
            let so_far = in_term(d, TEXT_JS).unwrap_or_default();
            format!("waiting for {want:?} in the terminal: {e}; it shows {so_far}")
        })?;
    Ok(got["text"].as_str().unwrap_or_default().to_string())
}

/// Waits until a line of the terminal's text matches the JavaScript regular expression `re`
/// (not the typed command, whose line starts with the prompt); the text.
fn line(d: &Driven, re: &str) -> Result<String, String> {
    let until = format!(
        "const s = (() => {{ {TEXT_JS} }})(); const re = new RegExp({}); \
         return s.split('\\n').some((l) => re.test(l)) ? s : null;",
        json!(re)
    );
    let got = d
        .call(
            "island.wait_for",
            json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| {
            let so_far = in_term(d, TEXT_JS).unwrap_or_default();
            let so_far = so_far.as_str().unwrap_or_default();
            let tail: Vec<&str> = so_far.lines().filter(|l| !l.trim().is_empty()).collect();
            let tail = &tail[tail.len().saturating_sub(12)..];
            format!("waiting for a line {re:?} in the terminal: {e}; it ends {tail:?}")
        })?;
    Ok(got["text"].as_str().unwrap_or_default().to_string())
}

/// Waits until one of the terminal's last rows (the screen's and as many again) matches the
/// JavaScript regular expression `re`; that row. Each look reads those rows only, not the
/// whole buffer as [`line`] does: on a full scrollback (thousands of rows) reading it all on
/// each look kept a slow machine's page busy past the wait while the program was still writing.
fn last_line(d: &Driven, re: &str) -> Result<String, String> {
    let until = format!(
        "const t = window.faustianTerm.term; const b = t.buffer.active; const re = new RegExp({}); \
         for (let i = b.length - 1; i >= Math.max(0, b.length - 2 * t.rows); i--) {{ \
           const l = b.getLine(i).translateToString(true); if (re.test(l)) return l; }} \
         return null;",
        json!(re)
    );
    let got = d
        .call(
            "island.wait_for",
            json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| {
            let tail = in_term(
                d,
                "const t = window.faustianTerm.term; const b = t.buffer.active; const out = []; \
                 for (let i = Math.max(0, b.length - 12); i < b.length; i++) \
                   out.push(b.getLine(i).translateToString(true)); \
                 return [b.length, out];",
            )
            .unwrap_or_default();
            format!("waiting for a last line {re:?} in the terminal: {e}; [rows, its end]: {tail}")
        })?;
    Ok(got["text"].as_str().unwrap_or_default().to_string())
}

/// Types `text` and Enter in the terminal (text as input events).
fn run(d: &Driven, line: &str) -> Result<(), String> {
    in_term(
        d,
        &format!("{TYPE_JS} text({}); enter(); return true;", json!(line)),
    )?;
    Ok(())
}

/// The shown terminal's name: its tab's (the selected one).
const SHOWN_JS: &str =
    "(document.querySelector('[role=tab][aria-selected=true] .ell') || {}).textContent";

/// The drawer's tabs: each one's name and whether it is the shown one.
const TABS_JS: &str = "return [...document.querySelectorAll('#tabs [role=tab][data-term]')].map((b) => \
     [b.querySelector('.ell').textContent, b.getAttribute('aria-selected') === 'true']);";

/// Waits until the drawer has `n` tabs with the `at`-th (from 0) shown; the tabs.
fn tabs(d: &Driven, n: usize, at: usize) -> Result<Value, String> {
    let until = format!(
        "const t = (() => {{ {TABS_JS} }})(); \
         return t.length === {n} && t[{at}][1] ? JSON.stringify(t) : null;"
    );
    let got = d
        .call(
            "island.wait_for",
            json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| {
            let seen = in_term(d, TABS_JS).unwrap_or_default();
            format!("waiting for {n} tabs, the {at}th shown: {e}; it has {seen}")
        })?;
    serde_json::from_str(got["text"].as_str().unwrap_or("null")).map_err(|e| e.to_string())
}

/// Gives the program a plain prompt (`$ `, none of the machine's or the user's names) on a
/// cleared screen, and waits until the screen is just that prompt, so that what is typed next
/// is not echoed before the screen is cleared.
fn plain_prompt(d: &Driven) -> Result<(), String> {
    run(d, shell("PS1='$ '; clear", "prompt $$$S & cls"))?;
    let until = format!(
        "const s = (() => {{ {TEXT_JS} }})(); \
         return s.split('\\n').map((l) => l.trim()).filter((l) => l).join('\\n') === '$' ? s : null;"
    );
    d.call(
        "island.wait_for",
        json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
    )
    .map_err(|e| {
        let so_far = in_term(d, TEXT_JS).unwrap_or_default();
        format!("waiting for a cleared screen with a plain prompt: {e}; it shows {so_far}")
    })?;
    Ok(())
}

/// The window as the user sees it, put together from the top bar's frame, the shell page under
/// it and the drawer (when open) at the bottom; saved as `name` when `FAUSTIAN_LOOK_DIR` is set.
/// Checks that the drawer drew something.
fn look(d: &Driven, dir: &std::path::Path, name: &str, drawer: bool) -> Result<(), String> {
    look_in(d, dir, name, drawer, false, 1.0)
}

/// [`look`] with the shown chat's island laid over the shell page, where the window put it.
fn look_with_chat(d: &Driven, dir: &std::path::Path, name: &str) -> Result<(), String> {
    look_in(d, dir, name, true, true, 1.0)
}

/// [`look_with_chat`] with the pages drawn `zoom` times their size (`window.zoom`).
fn look_with_chat_at(
    d: &Driven,
    dir: &std::path::Path,
    name: &str,
    zoom: f64,
) -> Result<(), String> {
    look_in(d, dir, name, true, true, zoom)
}

fn look_in(
    d: &Driven,
    dir: &std::path::Path,
    name: &str,
    drawer: bool,
    chat: bool,
    zoom: f64,
) -> Result<(), String> {
    let stem = name.trim_end_matches(".png");
    let pic = |island: Option<&str>, file: String| -> Result<RgbaImage, String> {
        let path = dir.join(file);
        match island {
            Some(island) => d.call(
                "island.snapshot",
                json!({"island": island, "path": path, "timeout_ms": WAIT_MS}),
            )?,
            None => d.call("window.render", json!({"path": path}))?,
        };
        Ok(image::open(&path)
            .map_err(|e| format!("{path:?}: {e}"))?
            .to_rgba8())
    };
    let mut shell = pic(Some("shell"), format!("{stem}-shell.png"))?;
    if chat {
        let path = dir.join(format!("{stem}-chat.png"));
        let got = d.call(
            "island.snapshot",
            json!({"island": "chat", "path": path, "timeout_ms": WAIT_MS}),
        )?;
        let place: Vec<f64> = got["place"]
            .as_array()
            .and_then(|p| p.iter().map(Value::as_f64).collect())
            .ok_or_else(|| format!("the chat has no place: {got}"))?;
        let css = d.call(
            "island.eval",
            json!({"island": "shell", "js": "return window.innerWidth;"}),
        )?;
        // The chat's place is in the window's px: the shell page's times its zoom.
        let scale =
            f64::from(shell.width()) / (css.as_f64().ok_or("the shell has no width")? * zoom);
        let c = image::open(&path)
            .map_err(|e| format!("{path:?}: {e}"))?
            .to_rgba8();
        imageops::overlay(
            &mut shell,
            &c,
            (place[0] * scale) as i64,
            (place[1] * scale) as i64,
        );
    }
    let term = if drawer {
        // A hidden page gets no animation frames, and xterm.js draws in one (the frame it
        // asked for first never comes): for its picture the test runs xterm.js's drawing step
        // itself, through its renderer's own (unminified) fields.
        in_term(
            d,
            "const t = window.faustianTerm.term; const rs = t._core._renderService; \
             rs._isPaused = false; t.refresh(0, t.rows - 1); \
             rs._renderDebouncer._innerRefresh(); return true;",
        )?;
        d.call(
            "island.wait_for",
            json!({"island": "term", "timeout_ms": WAIT_MS,
                   "until": "const r = document.querySelector('.xterm-rows'); \
                             return r && r.textContent.trim().length > 0 ? r.textContent : null;"}),
        )?;
        let t = pic(Some("term"), format!("{stem}-term.png"))?;
        let mut seen = std::collections::HashSet::new();
        for p in t.pixels().step_by(5) {
            seen.insert(p.0);
        }
        assert!(
            seen.len() >= 6,
            "the drawer drew nothing ({} colours)",
            seen.len()
        );
        Some(t)
    } else {
        None
    };
    // The window's own frame: GPUI draws it offscreen on macOS only (`render_to_image`);
    // elsewhere the picture is the pages without the top bar.
    let frame = if cfg!(target_os = "macos") {
        Some(pic(None, format!("{stem}-frame.png"))?)
    } else {
        None
    };
    if std::env::var_os("FAUSTIAN_LOOK_DIR").is_none() {
        return Ok(());
    }
    let w = shell.width();
    let bar = frame.as_ref().map_or(0, |f| {
        f.height()
            .saturating_sub(shell.height() + term.as_ref().map_or(0, |t| t.height()))
    });
    let height = bar + shell.height() + term.as_ref().map_or(0, |t| t.height());
    let mut out = RgbaImage::from_pixel(w, height, Rgba([0, 0, 0, 255]));
    if let Some(frame) = &frame {
        imageops::overlay(&mut out, frame, 0, 0);
    }
    imageops::overlay(&mut out, &shell, 0, i64::from(bar));
    if let Some(t) = &term {
        imageops::overlay(&mut out, t, 0, i64::from(bar + shell.height()));
    }
    out.save(dir.join(name)).map_err(|e| e.to_string())
}

/// Opens the drawer with ⌃` from the top bar; once its page is ready and has the keyboard, the
/// test's watch is set in it.
fn open_drawer(d: &Driven) -> Result<(), String> {
    let t = d.last_seq()?;
    d.key("ctrl-`")?;
    d.event("drawer", t)?;
    d.event("term_ready", t)?;
    d.owner(t, "term")?;
    in_term(d, WATCH_JS)?;
    Ok(())
}

#[test]
fn the_drawer_opens_a_terminal_that_runs_what_is_typed() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        look(d, &dir, "term-0-before.png", false)?;
        // Pencere > Terminal carries the chord.
        let menus = d.call("menu.items", json!({}))?;
        let item = menus
            .as_array()
            .and_then(|m| m.iter().find(|m| m["name"] == "Pencere"))
            .and_then(|m| m["items"].as_array())
            .and_then(|i| i.iter().find(|i| i["name"] == "Terminal"))
            .cloned()
            .ok_or(format!("no Pencere > Terminal: {menus}"))?;
        assert_eq!(item["chord"], "ctrl-`", "{item}");

        open_drawer(d)?;
        let words = in_term(
            d,
            "return [document.querySelector('#close').getAttribute('aria-label'), \
              document.querySelector('#drawer').getAttribute('aria-label'), document.documentElement.lang];",
        )?;
        assert_eq!(
            words,
            json!([
                on_os("Terminali kapat (⌃`)", "Terminali kapat (Ctrl+`)"),
                "Terminal çekmecesi",
                "tr"
            ])
        );
        // v2's terminal: a line cursor (VS Code's "line", xterm.js's "bar"), lines 1.25 high.
        assert_eq!(
            in_term(
                d,
                "const o = window.faustianTerm.term.options; return [o.cursorStyle, o.lineHeight];",
            )?,
            json!(["bar", 1.25])
        );
        // The program's prompt, then what is typed runs. (The system's start file puts the
        // machine's and the user's names in the prompt: the picture gets a plain one, and the
        // screen is cleared of the first.)
        first_prompt(d)?;
        plain_prompt(d)?;
        run(
            d,
            shell(
                "echo \"merhaba $((6*7))\"",
                "for /l %i in (42,1,42) do @echo merhaba %i",
            ),
        )?;
        let text = shows(d, "merhaba 42")?;
        let user = std::env::var(shell("USER", "USERNAME")).unwrap_or_default();
        assert!(
            user.is_empty() || !text.contains(&user),
            "the picture would show the machine's user name"
        );
        look(d, &dir, "term-1-after.png", true)?;
        Ok(())
    });
}

/// The drawer's size, as the page and its program see it: the terminal's rows and columns,
/// its page's height, and its Maximise/Restore button's label.
const SIZE_JS: &str = "const t = window.faustianTerm.term; \
     return [t.rows, t.cols, window.innerHeight, document.querySelector('#max').getAttribute('aria-label')];";

/// ⇧Esc in the terminal (Shift+Esc on Windows and Linux), as a browser delivers it.
const SHIFT_ESC_JS: &str = "document.querySelector('.xterm-helper-textarea').dispatchEvent(new KeyboardEvent('keydown', \
     { key: 'Escape', code: 'Escape', shiftKey: true, bubbles: true, cancelable: true })); return true;";

/// Waits for the window's `drawer_max` event after `t`; whether it says maximised.
fn drawer_max(d: &Driven, t: u64) -> Result<bool, String> {
    let got = d.call(
        "wait_for",
        json!({"cond": {"event": "drawer_max", "after": t}, "timeout_ms": WAIT_MS}),
    )?;
    got["event"]["data"]["max"]
        .as_bool()
        .ok_or_else(|| format!("drawer_max says nothing: {got}"))
}

/// Waits until the terminal has `rows` rows (`more`: more than), and the program's terminal
/// says so too (`stty size`, typed; on Windows `mode con`'s lines and columns); its rows and
/// columns.
fn sized(d: &Driven, rows: u64, more: bool) -> Result<(u64, u64), String> {
    let cmp = if more { ">" } else { "===" };
    let until = format!(
        "const t = window.faustianTerm.term; return t.rows {cmp} {rows} ? JSON.stringify([t.rows, t.cols]) : null;"
    );
    let got = d
        .call(
            "island.wait_for",
            json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| {
            let now = in_term(d, SIZE_JS).unwrap_or_default();
            format!("waiting for rows {cmp} {rows}: {e}; it has {now}")
        })?;
    let (r, c): (u64, u64) =
        serde_json::from_str(got["text"].as_str().unwrap_or("null")).map_err(|e| e.to_string())?;
    run(
        d,
        shell(
            "clear; stty size",
            r"cls & %SystemRoot%\System32\mode.com con",
        ),
    )?;
    if cfg!(windows) {
        line(d, &format!(r"^\s+Lines:\s+{r}$"))?;
        line(d, &format!(r"^\s+Columns:\s+{c}$"))?;
    } else {
        line(d, &format!("^{r} {c}$"))?;
    }
    Ok((r, c))
}

/// ⇧Esc maximises the drawer (KLAVYE.md, screen 16: "çekmeceyi büyüt"; Shift+Esc on Windows
/// and Linux): it fills the window's page area, and the terminal fits it, its program's
/// terminal too (more rows, as `stty size` says); the key does not reach the program, and the
/// drawer's button says "Çekmeceyi küçült". Pressed again, the drawer and the terminal are as
/// they were; the button does the same. Closed while maximised, it opens again at its height;
/// and once the keyboard goes to a page (⌘I), the drawer gives the pages their room back.
#[test]
fn shift_escape_maximises_the_drawer_and_gives_it_its_height_back() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        let before = in_term(d, SIZE_JS)?;
        assert_eq!(
            before[3],
            on_os("Çekmeceyi büyüt (⇧Esc)", "Çekmeceyi büyüt (Shift+Esc)"),
            "{before}"
        );
        let rows = before[0].as_u64().ok_or("no rows")?;
        let (rows, cols) = sized(d, rows, false)?;

        // ⇧Esc: maximised, the terminal fits it; the program got no Escape.
        let t = d.last_seq()?;
        in_term(d, "window.__sent = []; return true;")?;
        in_term(d, SHIFT_ESC_JS)?;
        assert!(drawer_max(d, t)?, "maximised");
        assert_eq!(in_term(d, "return window.__sent;")?, json!([]), "no Escape");
        let (big, _) = sized(d, rows, true)?;
        let max = in_term(d, SIZE_JS)?;
        assert_eq!(
            max[3],
            on_os("Çekmeceyi küçült (⇧Esc)", "Çekmeceyi küçült (Shift+Esc)"),
            "{max}"
        );
        // The picture: the terminal page alone, as tall as the area under the top bar (a
        // composed `look` would put the hidden shell page above it).
        d.call(
            "island.snapshot",
            json!({"island": "term", "path": dir.join("term-16-max.png"), "timeout_ms": WAIT_MS}),
        )?;
        assert!(
            max[2].as_f64() > before[2].as_f64(),
            "the page is taller: {before} {max}"
        );

        // Pressed again: as it was.
        let t = d.last_seq()?;
        in_term(d, SHIFT_ESC_JS)?;
        assert!(!drawer_max(d, t)?, "at its height again");
        assert_eq!(sized(d, rows, false)?, (rows, cols));
        assert_eq!(in_term(d, SIZE_JS)?, before, "as before");

        // The button does the same.
        let t = d.last_seq()?;
        in_term(d, "document.querySelector('#max').click(); return true;")?;
        assert!(drawer_max(d, t)?, "the button maximises it");
        sized(d, big - 1, true)?;

        // Closed while maximised: it opens again at its height.
        let t = d.last_seq()?;
        d.key("ctrl-`")?;
        assert!(!drawer_max(d, t)?, "closed, at its height");
        d.event("drawer", t)?;
        let t = d.last_seq()?;
        d.key("ctrl-`")?;
        d.event("drawer", t)?;
        d.owner(t, "term")?;
        assert_eq!(sized(d, rows, false)?, (rows, cols), "opened at its height");

        // Maximised, the keyboard to a page (⌘I, Bekleyenler): the pages have their room back.
        let t = d.last_seq()?;
        in_term(d, SHIFT_ESC_JS)?;
        assert!(drawer_max(d, t)?);
        let t = d.last_seq()?;
        d.key(on_os("cmd-i", "ctrl-shift-i"))?;
        assert!(!drawer_max(d, t)?, "a page has the keyboard");
        d.there("shell", "#root .fa-wq")?;
        Ok(())
    });
}

/// The text of the shown terminal `i` (0 the first, 1 the one beside it), as [`TEXT_JS`].
fn side_text_js(i: usize) -> String {
    format!(
        "const t = window.faustianTerm.terms()[{i}]; if (!t) return null; const b = t.buffer.active; \
         const out = []; for (let i = 0; i < b.length; i++) out.push(b.getLine(i).translateToString(true)); \
         return out.join('\\n');"
    )
}

/// Waits until a line of the shown terminal `i` matches `re`; its text.
fn on_side(d: &Driven, i: usize, re: &str) -> Result<String, String> {
    let until = format!(
        "const s = (() => {{ {} }})(); if (s === null) return null; const re = new RegExp({}); \
         return s.split('\\n').some((l) => re.test(l)) ? s : null;",
        side_text_js(i),
        json!(re)
    );
    let got = d
        .call(
            "island.wait_for",
            json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| {
            let so_far = in_term(d, &side_text_js(i)).unwrap_or_default();
            format!("waiting for a line {re:?} in terminal {i}: {e}; it shows {so_far}")
        })?;
    Ok(got["text"].as_str().unwrap_or_default().to_string())
}

/// Types `line` and Enter where the keyboard is in the page (not a chosen terminal's text area).
fn type_here(d: &Driven, line: &str) -> Result<(), String> {
    let here = TYPE_JS.replacen(
        "document.querySelector('.xterm-helper-textarea')",
        "document.activeElement",
        1,
    );
    in_term(
        d,
        &format!("{here} text({}); enter(); return true;", json!(line)),
    )?;
    Ok(())
}

/// Waits until the page says `js` (an expression) is true.
fn page_says(d: &Driven, js: &str) -> Result<(), String> {
    d.call(
        "island.wait_for",
        json!({"island": "term", "until": format!("return ({js}) ? 'yes' : null;"), "timeout_ms": WAIT_MS}),
    )
    .map_err(|e| {
        let now = in_term(d, DRAWER_JS).unwrap_or_default();
        format!("waiting for {js}: {e}; the drawer is {now}")
    })?;
    Ok(())
}

/// What the drawer shows, for a failure's message: its terminals (each one's id and last lines),
/// which has the keyboard, its question if one is open, its error and its tabs.
const DRAWER_JS: &str = "const f = window.faustianTerm; const ask = document.getElementById('ask'); \
     const err = document.getElementById('err'); \
     const last = (t) => { const b = t.buffer.active; const out = []; \
       for (let i = 0; i < b.length; i++) out.push(b.getLine(i).translateToString(true)); \
       return out.filter((l) => l.trim()).slice(-6); }; \
     return { ids: f.ids(), active: f.active(), lines: f.terms().map(last), \
       ask: ask.hidden ? null : document.getElementById('ask-text').textContent, \
       err: err.hidden ? null : err.textContent, \
       tabs: [...document.querySelectorAll('#tabs [role=tab][data-term]')].map((b) => \
         [b.dataset.term, b.querySelector('.ell').textContent, b.getAttribute('aria-selected')]) };";

/// A line that prints which terminal it runs in, on a line of its own that starts with `/dev/`:
/// sh's `tty`, its PTY. cmd.exe has no such command: there it is the test's `name` for the
/// terminal (`echo /dev/<name>`), which only the program typed into prints.
fn tty_line(name: &str) -> String {
    if cfg!(windows) {
        format!("echo /dev/{name}")
    } else {
        "tty".into()
    }
}

/// [`tty_line`] on a cleared screen with a plain prompt, as [`plain_prompt`] gives it.
fn plain_tty_line(name: &str) -> String {
    if cfg!(windows) {
        format!("prompt $$$S & cls & {}", tty_line(name))
    } else {
        format!("PS1='$ '; clear; {}", tty_line(name))
    }
}

/// The `tty` line a shown terminal printed.
fn tty_of(text: &str) -> Option<String> {
    text.lines()
        .find(|l| l.starts_with("/dev/"))
        .map(|l| l.trim().to_string())
}

/// ⌘\ in the terminal splits it (KLAVYE.md screen 16, VS Code's split; Ctrl+Shift+\ on Windows
/// and Linux): a second terminal beside the first in the same tab, each with its own program on
/// its own PTY (`tty` differs), each narrower than the one was, the keyboard in the new one, and
/// one tab with both names. ⌥⌘← and ⌥⌘→ move the keyboard between them (KLAVYE.md's next and
/// previous pane); ⌘\ on a split tab does nothing (two at most). The app closes and opens
/// again: the tab comes back split, with what each printed. The × on the second's head asks
/// first while a program runs in it, as a tab's × does, then closes it alone, and the first has
/// the drawer's whole width again. Split again, the tab's × closes both.
#[test]
fn cmd_backslash_splits_the_terminal_and_the_split_comes_back() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = opened_again(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    let mut ttys = (String::new(), String::new());
    let mut whole = 0;
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        whole = in_term(d, "return window.faustianTerm.term.cols;")?
            .as_u64()
            .ok_or("no columns")?;

        // ⌘\: two, the keyboard in the second, its own program.
        d.key(on_os("cmd-\\", "ctrl-shift-\\"))?;
        page_says(d, "window.faustianTerm.terms().length === 2")?;
        page_says(d, "window.faustianTerm.active() === 1")?;
        on_side(d, 1, &regex_escape(PROMPT))?;
        type_here(d, &plain_tty_line("right"))?;
        let right = tty_of(&on_side(d, 1, "^/dev/")?).ok_or("no tty on the right")?;

        // ⌥⌘←: the keyboard to the first.
        d.key(on_os("alt-cmd-left", "alt-shift-left"))?;
        page_says(d, "window.faustianTerm.active() === 0")?;
        type_here(d, &tty_line("left"))?;
        let left = tty_of(&on_side(d, 0, "^/dev/")?).ok_or("no tty on the left")?;
        assert_ne!(left, right, "each its own PTY");
        assert!(
            !in_term(d, &side_text_js(1))?
                .as_str()
                .unwrap_or_default()
                .contains(&left),
            "the left's typing stayed on the left"
        );
        // ⌥⌘→: back to the second.
        d.key(on_os("alt-cmd-right", "alt-shift-right"))?;
        page_says(d, "window.faustianTerm.active() === 1")?;
        // ⌘\ on a split tab: nothing, no error (⌥⌘← after it is answered after it); the second
        // keeps its terminal and its lines.
        let ids = in_term(d, "return window.faustianTerm.ids();")?;
        d.key(on_os("cmd-\\", "ctrl-shift-\\"))?;
        d.key(on_os("alt-cmd-left", "alt-shift-left"))?;
        page_says(d, "window.faustianTerm.active() === 0")?;
        assert_eq!(
            in_term(
                d,
                "return [window.faustianTerm.terms().length, document.getElementById('err').hidden];"
            )?,
            json!([2, true]),
            "two at most"
        );
        assert_eq!(in_term(d, "return window.faustianTerm.ids();")?, ids);
        on_side(d, 1, &format!("^{}$", regex_escape(&right)))?;
        let both = format!("{SHELL_NAME} | {SHELL_NAME}");
        assert_eq!(in_term(d, TABS_JS)?, json!([[both, true]]));
        d.key(on_os("alt-cmd-right", "alt-shift-right"))?;
        page_says(d, "window.faustianTerm.active() === 1")?;

        let cols = in_term(d, "return window.faustianTerm.terms().map((t) => t.cols);")?;
        let (a, b) = (cols[0].as_u64().unwrap_or(0), cols[1].as_u64().unwrap_or(0));
        assert!(
            a < whole && b < whole && a + b <= whole,
            "side by side: {cols} of {whole}"
        );
        assert_eq!(
            in_term(d, TABS_JS)?,
            json!([[both, true]]),
            "one tab for both"
        );
        d.call(
            "island.snapshot",
            json!({"island": "term", "path": dir.join("term-17-split.png"), "timeout_ms": WAIT_MS}),
        )?;
        ttys = (left, right);
        Ok(())
    });

    // The app again: the tab comes back split, each with what it printed.
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        page_says(d, "window.faustianTerm.terms().length === 2")?;
        on_side(d, 0, &format!("^{}$", regex_escape(&ttys.0)))?;
        on_side(d, 1, &format!("^{}$", regex_escape(&ttys.1)))?;
        let both = format!("{SHELL_NAME} | {SHELL_NAME}");
        assert_eq!(in_term(d, TABS_JS)?, json!([[both, true]]));

        // `cat` in the second (⌥⌘→ to it): its × asks first, naming it; "Vazgeç" keeps it.
        d.key(on_os("alt-cmd-right", "alt-shift-right"))?;
        page_says(d, "window.faustianTerm.active() === 1")?;
        type_here(d, CAT)?;
        type_here(d, "merhaba")?;
        page_says(
            d,
            &format!(
                "(() => {{ {} }})().split('\\n').filter((l) => l.trim() === 'merhaba').length >= 2",
                side_text_js(1)
            ),
        )?;
        let side_x =
            "document.querySelectorAll('.side')[1].querySelector('.side-x').click(); return true;";
        let asked = "return [document.getElementById('ask').hidden, \
             document.getElementById('ask-text').textContent];";
        in_term(d, side_x)?;
        page_says(d, "!document.getElementById('ask').hidden")?;
        assert_eq!(in_term(d, asked)?, json!([false, closing_asks(CAT_NAME)]));
        in_term(d, "document.getElementById('ask-no').click(); return true;")?;
        assert_eq!(in_term(d, asked)?[0], json!(true));
        assert_eq!(
            in_term(d, "return window.faustianTerm.terms().length;")?,
            json!(2)
        );

        // Again, "Kapat": it alone closes, and the first has the whole width.
        in_term(d, side_x)?;
        page_says(d, "!document.getElementById('ask').hidden")?;
        in_term(
            d,
            "document.getElementById('ask-yes').click(); return true;",
        )?;
        page_says(d, "window.faustianTerm.terms().length === 1")?;
        page_says(d, &format!("window.faustianTerm.term.cols === {whole}"))?;
        tabs(d, 1, 0)?;
        assert_eq!(in_term(d, TABS_JS)?, json!([[SHELL_NAME, true]]));
        on_side(d, 0, &format!("^{}$", regex_escape(&ttys.0)))?;

        // Split again, then the tab's ×: both close (at their prompts, no question), and a new
        // terminal is shown in their place, neither of the two: it printed no `tty` line (a PTY's
        // number is given again once free, so not the number itself).
        // The second side again starts empty (not with the closed one's lines), and what is
        // typed into it at once, before the window says which terminal it is, is kept for it:
        // its own program runs it, not the first's.
        d.key(on_os("cmd-\\", "ctrl-shift-\\"))?;
        page_says(d, "window.faustianTerm.terms().length === 2")?;
        page_says(d, "window.faustianTerm.active() === 1")?;
        assert!(
            !in_term(d, &side_text_js(1))?
                .as_str()
                .unwrap_or_default()
                .contains("/dev/"),
            "the closed one's lines are gone"
        );
        type_here(d, &plain_tty_line("again"))?;
        page_says(d, "!!window.faustianTerm.ids()[1]")?;
        on_side(d, 1, "^/dev/")?;
        // Its prompt again after the `tty` line: `tty` has ended and the shell has its terminal
        // back, so the tab's × asks nothing (before, on a loaded machine, `tty` may still be in
        // its foreground, and the window rightly asks).
        page_says(
            d,
            &format!(
                "(() => {{ const l = (() => {{ {} }})().split('\\n').map((x) => x.trim()).filter((x) => x); \
                 return l.length >= 2 && l[l.length - 2].startsWith('/dev/') && l[l.length - 1] === '$'; }})()",
                side_text_js(1)
            ),
        )?;
        assert!(
            !in_term(d, TEXT_JS)?
                .as_str()
                .unwrap_or_default()
                .contains(shell("clear; tty", "cls & echo")),
            "not typed into the first"
        );
        in_term(
            d,
            "document.querySelectorAll('#tabs [data-close]')[0].click(); return true;",
        )?;
        page_says(
            d,
            &format!(
                "window.faustianTerm.terms().length === 1 && (() => {{ const s = (() => {{ {TEXT_JS} }})(); \
                 return s.includes({}) && !s.split('\\n').some((l) => l.startsWith('/dev/')); }})()",
                json!(PROMPT)
            ),
        )?;
        assert_eq!(
            in_term(d, "return window.faustianTerm.terms().length;")?,
            json!(1)
        );
        tabs(d, 1, 0)?;
        assert_eq!(in_term(d, TABS_JS)?, json!([[SHELL_NAME, true]]));

        // The window's `term.reset` (a terminal shown in a side's place) clears what was written
        // before it, also what the emulator has not drawn yet: on a slow machine the closed one's
        // last output, which is not drawn after it over the new one. (Its lines, then the reset
        // and a line after it, at once: the emulator draws them later, in order.)
        in_term(
            d,
            "const f = window.faustianTerm; const t = f.term; t.write('eski\\r\\n'.repeat(300)); \
             window.__faustian.receive({ v: 1, t: 'term.reset', b: { term: f.ids()[0], \
               data: btoa('yeni\\r\\n'), cols: t.cols, rows: t.rows } }); \
             t.write('son\\r\\n'); return true;",
        )?;
        shows(d, "son")?;
        let now = in_term(d, TEXT_JS)?;
        let now = now.as_str().unwrap_or_default();
        assert!(
            now.contains("yeni") && !now.contains("eski"),
            "the reset cleared what was written before it: {now}"
        );
        Ok(())
    });
}

/// Starts a chat with the hub's first account and waits until its page is ready and shown in
/// the list. Not for a focus event, as [`Driven::start_chat`] does: the keyboard's owner is
/// reported only when it changes, and with a chat already shown it may stay "chat" all the
/// way (on a loaded machine no other owner is seen between), so that no event comes.
fn new_chat(d: &Driven) -> Result<(), String> {
    let ready = d.call(
        "wait_for",
        json!({"cond": {"event": "hub_ready"}, "timeout_ms": WAIT_MS}),
    )?;
    let account = ready["event"]["data"]["accounts"][0]
        .as_str()
        .unwrap_or("claude")
        .to_string();
    let t = d.last_seq()?;
    d.call("chat.start", json!({"account": account}))?;
    let started = d.call(
        "wait_for",
        json!({"cond": {"event": "chat_started", "after": t}, "timeout_ms": WAIT_MS}),
    )?;
    let chat = started["event"]["data"]["chat"]
        .as_str()
        .ok_or(format!("a chat_started with no chat: {started}"))?
        .to_string();
    let mut at = t;
    loop {
        let ready = d.call(
            "wait_for",
            json!({"cond": {"event": "chat_ready", "after": at}, "timeout_ms": WAIT_MS}),
        )?;
        if ready["event"]["data"]["chat"] == chat.as_str() {
            break;
        }
        at = ready["event"]["seq"]
            .as_u64()
            .ok_or("a chat_ready with no seq")?;
    }
    d.there("shell", "#root .inbox .list > .it.on")?;
    Ok(())
}

/// The drawer and two chats side by side (⌘\, `Pane`) share the window and cover nothing of
/// each other. The shell page fills the area the chats are laid in (their places are in its
/// coordinates); the drawer is under that area. Opened, the area is shorter by just the
/// drawer's height, and both chats are in it, still side by side and as tall as each other;
/// the terminal is as wide as both. Closed, the chats are where they were.
#[test]
fn the_drawer_lies_under_two_chats_side_by_side() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = s.dir.path().join("look");
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        new_chat(d)?;
        new_chat(d)?;
        // Where the window laid a chat's island, in the shell page's coordinates.
        let place = |island: &str| -> Result<[f64; 4], String> {
            let got = d.call(
                "island.snapshot",
                json!({"island": island, "path": dir.join(format!("{island}.png")),
                       "timeout_ms": WAIT_MS}),
            )?;
            got["place"]
                .as_array()
                .and_then(|p| p.iter().map(Value::as_f64).collect::<Option<Vec<_>>>())
                .map(|p| [p[0], p[1], p[2], p[3]])
                .ok_or_else(|| format!("{island} has no place: {got}"))
        };
        // A page's own size: its web view's.
        let size = |island: &str| -> Result<[f64; 2], String> {
            let got = d.call(
                "island.eval",
                json!({"island": island, "js": "return [window.innerWidth, window.innerHeight];"}),
            )?;
            match (got[0].as_f64(), got[1].as_f64()) {
                (Some(w), Some(h)) => Ok([w, h]),
                _ => Err(format!("{island} has no size: {got}")),
            }
        };
        let t = d.last_seq()?;
        d.call("menu.run", json!({"name": "Yan yana böl"}))?;
        d.event("chat_slots", t)?;
        d.event("chat_ready", t)?;
        let (left, right, area) = (place("chat")?, place("side")?, size("shell")?);
        assert!(
            left[0] + left[2] <= right[0],
            "side by side: {left:?} {right:?}"
        );

        let t = d.last_seq()?;
        open_drawer(d)?;
        // The page's report once it is laid out for its new height. On macOS 15 a report for
        // the old height can come first: its WebKit lays a page out again only in a frame (in a
        // window that is never shown, when the driver runs the page's resize steps, drive.rs
        // `resized`).
        let mut at = t;
        loop {
            let got = d.call(
                "wait_for",
                json!({"cond": {"event": "chat_slots", "after": at}, "timeout_ms": WAIT_MS}),
            )?;
            let h = got["event"]["data"]["slots"][0]["h"].as_f64();
            if h.is_some_and(|h| h < left[3]) {
                break;
            }
            at = got["event"]["seq"]
                .as_u64()
                .ok_or("a chat_slots with no seq")?;
        }
        let (l, r, shorter, term) = (
            place("chat")?,
            place("side")?,
            size("shell")?,
            size("term")?,
        );
        assert_eq!(
            (l[0], l[2], r[0], r[2]),
            (left[0], left[2], right[0], right[2]),
            "side by side as before: {l:?} {r:?}"
        );
        assert_eq!((l[1], l[3]), (r[1], r[3]), "as tall as each other");
        assert_eq!(
            (shorter[0], area[1] - shorter[1]),
            (area[0], term[1]),
            "the area is shorter by the drawer: {area:?} {shorter:?} {term:?}"
        );
        assert!(
            l[3] < left[3] && l[1] + l[3] <= shorter[1],
            "the chats are in the shorter area, above the drawer: {l:?} {shorter:?}"
        );
        assert!(
            term[0] >= l[2] + r[2],
            "the terminal is under both: {term:?}"
        );

        let t = d.last_seq()?;
        d.call("menu.run", json!({"name": "Terminal"}))?;
        d.event("drawer", t)?;
        d.event("chat_slots", t)?;
        assert_eq!(
            (place("chat")?, place("side")?, size("shell")?),
            (left, right, area),
            "closed, the chats are where they were"
        );
        Ok(())
    });
}

/// The shell page's column for the chat, `[x, y, w, h]` in its CSS px, once the chat page is
/// laid out in it: the shell says a new column (`chat_slot`), the window moves the chat island
/// on a later frame, and the chat page lays out at its new size after that; a change can bring
/// more than one column on the way. So the column is read, the chat page waited for until it is
/// that size (its CSS px are the shell's at every zoom), and the column read again: the same,
/// the chat is on it. A loaded machine took longer than one read for these steps (#1106's test
/// failed once in a full local run).
fn chat_on_its_column(d: &Driven) -> Result<Vec<f64>, String> {
    let column = || -> Result<Vec<f64>, String> {
        let got = d.call(
            "island.eval",
            json!({"island": "shell", "js": "const r = document.querySelector('#root .ajan .slot') \
                .getBoundingClientRect(); return [r.x, r.y, r.width, r.height];"}),
        )?;
        got.as_array()
            .and_then(|c| c.iter().map(Value::as_f64).collect())
            .ok_or(format!("no column: {got}"))
    };
    let until = std::time::Instant::now() + std::time::Duration::from_millis(WAIT_MS);
    loop {
        let at = column()?;
        let laid = d.call(
            "island.wait_for",
            json!({"island": "chat", "timeout_ms": 5_000, "until": format!(
                "return Math.abs(innerWidth - {}) < 2 && Math.abs(innerHeight - {}) < 2 || null;",
                at[2], at[3])}),
        );
        let now = column()?;
        let same = now.iter().zip(&at).all(|(a, b)| (a - b).abs() < 0.5);
        if laid.is_ok() && same {
            return Ok(now);
        }
        if std::time::Instant::now() > until {
            let chat = d.call(
                "island.eval",
                json!({"island": "chat", "js": "return [innerWidth, innerHeight];"}),
            );
            return Err(format!(
                "the chat page is not laid out on the shell's column {now:?} (it is {chat:?}): \
                 {laid:?}"
            ));
        }
    }
}

/// The pages drawn 1.25 times their size (the text size at 16 pt; `window.zoom`) in a window
/// 760 px tall line up as at 1: each page lays out in a viewport 1.25 times smaller than its
/// island (the web view's own zoom, so its vh and vw follow), the chat is drawn where the shell
/// page has its column (the page's px times 1.25), and the drawer's terminal, made after the
/// zoom was set, is drawn at it too, under that area and as wide. In a 1100 px window (880 of
/// the shell's px) the narrow rail is on, and the chat is on the column it leaves. Nothing
/// overflows: no page is wider than its island, the chat's and the terminal's are not taller
/// either, and the shell's column for the chat is in its view. (A 1280 px window is 1024 px of the shell's
/// CSS at 1.25: v2's rule for 1120 px and less gives the right panel a row of its own under
/// the chat's, which the shell page scrolls to, as in a window 1024 px wide at 1.)
#[test]
fn at_a_larger_text_size_the_chat_the_drawer_and_the_shell_line_up() {
    const Z: f64 = 1.25;
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        d.call("window.resize", json!({"w": 1280.0, "h": 760.0}))?;
        new_chat(d)?;
        // A page's own size, and how far its content reaches (its document's scroll size). At
        // 1.25 a viewport may be a fraction of a px: its size is rounded down, the scroll size
        // up, so they may differ by one.
        let size = |island: &str| -> Result<[f64; 4], String> {
            let got = d.call(
                "island.eval",
                json!({"island": island, "js": "const e = document.documentElement; \
                    return [innerWidth, innerHeight, e.scrollWidth, e.scrollHeight];"}),
            )?;
            let n = |i: usize| {
                got[i]
                    .as_f64()
                    .ok_or(format!("{island} has no size: {got}"))
            };
            Ok([n(0)?, n(1)?, n(2)?, n(3)?])
        };
        // Nothing in it is wider than its box where it would show a scroll bar for that (WebKit
        // laid the composer's placeholder out wider than its box at a zoom: a bar under it).
        let fits = |island: &str, at: [f64; 4], tall: bool| -> Result<(), String> {
            assert!(
                at[2] <= at[0] + 1.0 && (tall || at[3] <= at[1] + 1.0),
                "the {island} page overflows its island at {Z}: [w, h, scroll w, scroll h] {at:?}"
            );
            let sideways = d.call(
                "island.eval",
                json!({"island": island, "js": "const out = []; \
                    for (const e of document.querySelectorAll('body *')) { \
                      const x = getComputedStyle(e).overflowX; \
                      if ((x === 'auto' || x === 'scroll') && e.clientWidth > 0 \
                          && e.scrollWidth > e.clientWidth + 1) \
                        out.push([e.tagName, e.id, e.className.toString(), e.clientWidth, \
                          e.scrollWidth]); } \
                    return out;"}),
            )?;
            assert_eq!(
                sideways,
                json!([]),
                "in the {island} page, wider than their box at {Z}"
            );
            Ok(())
        };
        let near = |a: f64, b: f64| (a - b).abs() <= 1.5;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "timeout_ms": WAIT_MS,
                   "until": "return Math.abs(innerWidth - 1280) < 1 ? innerWidth : null;"}),
        )
        .map_err(|e| format!("the shell page is not 1280 wide: {e}"))?;
        let before = size("shell")?;
        assert!(near(before[0], 1280.0), "the shell at 1: {before:?}");

        let t = d.last_seq()?;
        d.call("window.zoom", json!({"zoom": Z}))?;
        let wide = d.call(
            "island.wait_for",
            json!({"island": "shell", "timeout_ms": WAIT_MS,
                   "until": "return Math.abs(innerWidth - 1024) < 1 ? innerWidth : null;"}),
        );
        let shell = size("shell")?;
        wide.map_err(|e| format!("the shell page is not 1280 / {Z} wide: {e}; {shell:?}"))?;
        assert!(
            near(shell[1] * Z, before[1]),
            "the shell is as tall as its island: {shell:?} at {Z}, {before:?} at 1"
        );
        fits("shell", shell, true)?;
        // The shell's column for the chat (its CSS px), and where the window drew the chat (its
        // px): the column's times the zoom.
        let on_column = |picture: &str| -> Result<(Vec<f64>, Vec<f64>), String> {
            let column = chat_on_its_column(d)?;
            let got = d.call(
                "island.snapshot",
                json!({"island": "chat", "path": dir.join(picture), "timeout_ms": WAIT_MS}),
            )?;
            let place: Vec<f64> = got["place"]
                .as_array()
                .and_then(|p| p.iter().map(Value::as_f64).collect())
                .ok_or(format!("the chat has no place: {got}"))?;
            assert!(
                place.iter().zip(&column).all(|(p, c)| near(*p, c * Z)),
                "the chat is drawn on the shell's column: {place:?}, the column {column:?} at {Z}"
            );
            Ok((column, place))
        };
        // The shell page said the chat's new column (its viewport is smaller); the window draws
        // the chat there, in its px.
        d.event("chat_slot", t)?;
        let (column, place) = on_column("zoom-chat.png")?;
        assert!(
            column[0] >= 0.0
                && column[1] >= 0.0
                && column[0] + column[2] <= shell[0] + 0.5
                && column[1] + column[3] <= shell[1] + 0.5,
            "the chat's column is in the shell's view: {column:?} in {shell:?}"
        );
        let chat = size("chat")?;
        assert!(
            near(chat[0] * Z, place[2]) && near(chat[1] * Z, place[3]),
            "the chat page is its island's size over {Z}: {chat:?} in {place:?}"
        );
        fits("chat", chat, false)?;

        let t = d.last_seq()?;
        open_drawer(d)?;
        d.event("chat_slot", t)?;
        // The shell page shorter by the drawer, the terminal 280 px tall, and the chat on its
        // new column: each laid out a moment after the window moved it.
        d.call(
            "island.wait_for",
            json!({"island": "shell", "timeout_ms": WAIT_MS, "until": format!(
                "return Math.abs((innerHeight - {}) * {Z} + 280) < 2 || null;", shell[1])}),
        )
        .map_err(|e| {
            format!(
                "the shell is not shorter by the drawer: {e}; {:?}",
                size("shell")
            )
        })?;
        d.call(
            "island.wait_for",
            json!({"island": "term", "timeout_ms": WAIT_MS, "until": format!(
                "return Math.abs(innerHeight * {Z} - 280) < 2 || null;")}),
        )
        .map_err(|e| format!("the terminal is not 280 px tall: {e}; {:?}", size("term")))?;
        chat_on_its_column(d)?;
        let (shorter, term) = (size("shell")?, size("term")?);
        assert!(
            near(term[0], 1024.0) && near(shorter[0], 1024.0),
            "the terminal, made at {Z}, is as wide as the shell: {term:?} {shorter:?}"
        );
        assert!(
            near((shell[1] - shorter[1]) * Z, term[1] * Z) && near(term[1] * Z, 280.0),
            "the area is shorter by the drawer, 280 px: {shell:?} {shorter:?} {term:?}"
        );
        fits("shell", shorter, true)?;
        fits("term", term, false)?;
        let got = d.call(
            "island.snapshot",
            json!({"island": "chat", "path": dir.join("zoom-chat-drawer.png"),
                   "timeout_ms": WAIT_MS}),
        )?;
        let place: Vec<f64> = got["place"]
            .as_array()
            .and_then(|p| p.iter().map(Value::as_f64).collect())
            .ok_or(format!("the chat has no place: {got}"))?;
        assert!(
            place[1] + place[3] <= shorter[1] * Z + 1.5,
            "the chat is above the drawer: {place:?}, the area {shorter:?} at {Z}"
        );
        look_with_chat_at(d, &dir, "term-18-zoom.png", Z)?;

        // 1100 px is 880 of the shell's CSS px at 1.25: under 960, the narrow rail (read from
        // the page's width, #1035), and the chat still on the column it leaves.
        let t = d.last_seq()?;
        d.call("window.resize", json!({"w": 1100.0, "h": 760.0}))?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "timeout_ms": WAIT_MS,
                   "until": "return Math.abs(innerWidth - 880) < 1 \
                       && document.body.classList.contains('fa-narrowrail') ? innerWidth : null;"}),
        )
        .map_err(|e| {
            format!(
                "no narrow rail at 1100 px and {Z}: {e}; {:?}",
                size("shell")
            )
        })?;
        d.event("chat_slot", t)?;
        let (column, place) = on_column("zoom-chat-narrow.png")?;
        assert!(
            column[0] < 100.0 && near(place[0], column[0] * Z),
            "the chat is right of the narrow rail: {place:?}, the column {column:?}"
        );
        fits("shell", size("shell")?, true)?;
        fits("chat", size("chat")?, false)?;
        look_with_chat_at(d, &dir, "term-19-zoom-narrow.png", Z)?;
        Ok(())
    });
}

/// "Hatayı ajana ver" in the band of a program that ended with an error: its last lines go, as
/// a fenced block under a heading, into the message box of the chat in front, and nothing is
/// sent: the user reads it and sends it. The home folder is said as `~`, and a secret-looking
/// environment variable's value as its name. Its key is the app's "give to an agent" (⌘L;
/// Ctrl+Shift+L in the terminal elsewhere).
#[test]
fn giving_the_error_to_an_agent_fills_the_chats_message_box_and_sends_nothing() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let mut env = quiet_shell(&s);
    let token = "zz-not-a-real-token-4711";
    env.push(("DEMO_API_TOKEN", token.into()));
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        new_chat(d)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        run(
            d,
            shell(
                "echo \"at $HOME/proj with $DEMO_API_TOKEN\"; printf 'make: *** Error 2\\n'; exit 3",
                r"echo at %USERPROFILE%\proj with %DEMO_API_TOKEN% & echo make: *** Error 2 & exit 3",
            ),
        )?;
        d.call(
            "island.wait_for",
            json!({"island": "term", "timeout_ms": WAIT_MS,
                   "until": "return document.getElementById('err').hidden ? null : true;"}),
        )?;
        assert_eq!(
            in_term(d, "return document.getElementById('toagent').textContent;")?,
            json!("Hatayı ajana ver")
        );
        let chat = |js: &str| d.call("island.eval", json!({"island": "chat", "js": js}));
        let sent = "return document.querySelectorAll('.user').length;";
        assert_eq!(chat(sent)?, json!(0));
        // By its key, the app's (⌘L; Ctrl+Shift+L in the terminal elsewhere): the window asks
        // the page, and the page gives what its button gives.
        let l = if cfg!(target_os = "macos") {
            "metaKey: true,"
        } else {
            "ctrlKey: true, shiftKey: true,"
        };
        let t = d.last_seq()?;
        in_term(d, &press("l", "KeyL", l))?;
        let to = d.call(
            "wait_for",
            json!({"cond": {"event": "term_to_chat", "after": t}, "timeout_ms": WAIT_MS}),
        )?;
        assert!(
            to["event"]["data"]["chat"].is_string(),
            "to the chat in front: {to}"
        );
        let got = d.call(
            "island.wait_for",
            json!({"island": "chat", "timeout_ms": WAIT_MS,
                   "until": "const v = document.getElementById('input').value; \
                             return v.includes('make: *** Error 2') ? v : null;"}),
        )?;
        let text = got["text"].as_str().unwrap_or_default().to_string();
        assert!(
            text.contains(&format!("{SHELL_NAME} terminalinin son satırları:\n```\n")),
            "{text}"
        );
        assert!(
            text.contains(shell(
                "at ~/proj with $DEMO_API_TOKEN",
                r"at ~\proj with $DEMO_API_TOKEN"
            )),
            "{text}"
        );
        assert!(text.trim_end().ends_with("```"), "{text}");
        assert!(
            !text.contains("Enter'a bas"),
            "the page's own line is not given: {text}"
        );
        let real_home = s.dir.path().to_string_lossy().to_string();
        assert!(
            !text.contains(token) && !text.contains(&real_home),
            "{text}"
        );
        look_with_chat(d, &dir, "term-13-to-agent.png")?;
        // In the message box, not sent: the user sends it.
        assert_eq!(chat(sent)?, json!(0), "nothing is sent by itself");
        assert_eq!(
            chat("return document.getElementById('input').value.includes('Error 2');")?,
            json!(true)
        );
        Ok(())
    });
}

/// Only the hub answers what the program asks the terminal. The program asks where the cursor
/// is, reads one answer, and then finds no second one; the page's xterm.js, given the queries
/// itself, sends nothing. (A fresh xterm.js of the same file answers them: the check can fail.)
/// On Windows cmd.exe asks in its prompt (`$E[6n`), and the answer is typed on its line, where
/// it shows (`^[[<row>;<column>R`): one, and still one after the page was given the queries.
#[test]
fn only_the_hub_answers_the_programs_queries() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        // The program reads up to the R that ends a cursor report, then waits a second for
        // another one (`read -t 1`: time inside the program, not the test's). Echo is off
        // before it asks, as a program that asks the terminal does: else an answer that comes
        // before `read` turns echo off is echoed on the screen, before the line it prints.
        // bash's `read` (dash, Linux's sh, has no -s, -t or -d), from a file of the test's.
        // cmd.exe's line, once the answer is on it: the answer, and how many came.
        let on_cmds_line = |text: &str| -> Option<(String, usize)> {
            let l = text.lines().find(|l| l.starts_with("qq$ "))?;
            let one = l.strip_prefix("qq$ ^[[")?.trim_end().strip_suffix('R')?;
            Some((one.to_string(), l.matches("^[[").count()))
        };
        if cfg!(windows) {
            plain_prompt(d)?;
            run(d, "prompt q$E[6nq$$$S")?;
            let text = line(d, r"^qq\$ \^\[\[\d+;\d+R$")?;
            let (one, n) = on_cmds_line(&text).ok_or(format!("no answer line in {text}"))?;
            assert_eq!(
                (one.split(';').count(), n),
                (2, 1),
                "the hub's answer is a row and a column, once: {text}"
            );
        } else {
            let ask = s.dir.path().join("ask.sh");
            std::fs::write(
                &ask,
                "stty -echo; printf '\\033[6n'; IFS= read -rs -t 5 -d R a\n\
                 printf 'one:%s:\\n' \"${a#*[}\"\n\
                 IFS= read -rs -t 1 -d R b; stty echo; printf 'two:%s:\\n' \"${#b}\"\n",
            )
            .map_err(|e| e.to_string())?;
            run(d, &format!("bash '{}'", ask.display()))?;
            let text = line(d, "^two:\\d+:$")?;
            let one = text
                .lines()
                .find_map(|l| l.strip_prefix("one:"))
                .ok_or(format!("no answer line in {text}"))?;
            assert!(
                one.trim_end_matches(':').split(';').count() == 2,
                "the hub's answer is a row and a column: {one}"
            );
            assert!(
                text.lines().any(|l| l == "two:0:"),
                "a second answer reached the program: {text}"
            );
        }
        let sent = in_term(d, "return window.__sent;")?;
        let answers: Vec<&Value> = sent
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s.as_str().is_some_and(|s| s.starts_with('\u{1b}')))
            .collect();
        assert!(answers.is_empty(), "the page answered: {answers:?}");

        // The queries xterm.js answers by itself, given to the page's terminal and to a fresh
        // one: the page's sends nothing, the fresh one answers.
        let queries = json!(
            "\u{1b}[c\u{1b}[>c\u{1b}[5n\u{1b}[6n\u{1b}[?6n\u{1b}[?2004$p\u{1b}[14t\u{1b}[18t\u{1b}]11;?\u{7}\u{1b}]4;1;?\u{7}\u{1b}P$qm\u{1b}\\"
        );
        in_term(
            d,
            &format!(
                "window.__sent = []; window.__fresh = []; \
                 const fresh = new window.Terminal({{ allowProposedApi: false }}); \
                 fresh.onData((d) => window.__fresh.push(d)); \
                 let left = 2; const done = () => {{ if (--left === 0) \
                   document.documentElement.setAttribute('data-queried', JSON.stringify([window.__sent, window.__fresh])); }}; \
                 window.faustianTerm.term.write({queries}, done); fresh.write({queries}, done); \
                 return true;"
            ),
        )?;
        let got = d.call(
            "island.wait_for",
            json!({"island": "term", "timeout_ms": WAIT_MS,
                   "until": "return document.documentElement.getAttribute('data-queried');"}),
        )?;
        let got: Value = serde_json::from_str(got["text"].as_str().unwrap_or("null"))
            .map_err(|e| e.to_string())?;
        assert_eq!(got[0], json!([]), "the page's terminal answered");
        assert!(
            got[1].as_array().is_some_and(|a| a.len() >= 4),
            "a fresh xterm.js answers these: {}",
            got[1]
        );
        if cfg!(windows) {
            let text = in_term(d, TEXT_JS)?;
            let text = text.as_str().unwrap_or_default();
            assert_eq!(
                on_cmds_line(text).map(|(_, n)| n),
                Some(1),
                "a second answer reached the program: {text}"
            );
        }
        Ok(())
    });
}

/// "Giriş yap" in the new agent dialog, for an account that is not signed in, opens the drawer
/// with the keyboard on the terminal the hub opens for the sign-in (`accounts.signIn`: Claude
/// Code in the account's folder), titled with the account's name. Here `claude` is the test's
/// own file, which says the folder it is given (`CLAUDE_CONFIG_DIR`) and ends; the drawer says
/// it ended, and Enter gives the user's terminal back. Without `claude` the hub refuses
/// (`sign_in_no_claude`): the drawer says Claude Code is not installed and the command that
/// installs it, and Enter gives the user's terminal, where to run it.
/// With `FAUSTIAN_LOOK_DIR` set, the window before "Giriş yap" and after it is saved there
/// (`term-4-before-sign-in.png`, `term-5-after-sign-in.png`).
#[test]
fn sign_in_opens_the_drawer_on_a_terminal_that_runs_the_command() {
    let s = Scratch::new();
    let account = s.home().join("accounts").join("claude");
    std::fs::create_dir_all(&account).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    // No stand-in agent: what an agent runs on stands installed in the test's own folders, so
    // that only the sign-in is missing; `claude` says its folder.
    let mut env = quiet_shell(&s);
    env.push(("FAUSTIAN_TEST_ACP", String::new()));
    for (k, v) in s.tools() {
        env.push((k, v.to_string_lossy().into_owned()));
    }
    let says_its_folder = (
        "#!/bin/sh\necho \"giris: $CLAUDE_CONFIG_DIR\"\n",
        "@echo giris: %CLAUDE_CONFIG_DIR%\r\n",
    );
    let claude = stand_in(&s, "claude", says_its_folder.0, says_its_folder.1);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        d.new_agent()?;
        d.there("shell", ".na-modal textarea.txt")?;
        let find = "[...document.querySelectorAll('.na-modal .foot button')]\
             .find((b) => b.textContent.trim() === 'Giriş yap')";
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": WAIT_MS,
                   "until": format!("return ({find}) ? true : null;")}),
        )
        .map_err(|e| format!("the dialog has no \"Giriş yap\": {e}"))?;
        let press = |d: &Driven| -> Result<u64, String> {
            let t = d.last_seq()?;
            d.shell(&format!(
                "const b = {find}; b.focus(); b.click(); return true;"
            ))?;
            d.event("sign_in", t)?;
            Ok(t)
        };
        let state = |d: &Driven, title: &str, state: &str| -> Result<(), String> {
            d.call(
                "island.wait_for",
                json!({"island": "term", "selector": "#drawer", "timeout_ms": WAIT_MS,
                       "until": format!(
                           "return {SHOWN_JS} === {} && \
                              document.getElementById('state').textContent === {} ? true : null;",
                           json!(title), json!(state))}),
            )
            .map(drop)
            .map_err(|e| {
                let seen = in_term(
                    d,
                    &format!("return [{SHOWN_JS}, document.getElementById('state').textContent];"),
                )
                .unwrap_or_default();
                format!("waiting for the drawer's {title:?}, {state:?}: {e}; it says {seen}")
            })
        };

        look(d, &dir, "term-4-before-sign-in.png", false)?;
        // Without Claude Code the hub refuses: nothing to type into, Enter gives the user's.
        std::fs::remove_file(&claude).unwrap();
        let t = press(d)?;
        d.event("drawer", t)?;
        d.event("term_ready", t)?;
        d.owner(t, "term")?;
        in_term(d, WATCH_JS)?;
        // The hub says why, and what installs Claude Code: the drawer words it.
        shows(
            d,
            "Claude Code bu bilgisayarda kurulu değil; giriş onunla yapılıyor.",
        )?;
        let text = shows(
            d,
            shell(
                "curl -fsSL https://claude.ai/install.sh | bash",
                "irm https://claude.ai/install.ps1 | iex",
            ),
        )?;
        assert!(
            !text.contains("Terminal açılamadı"),
            "the plain line instead of the reason: {text}"
        );
        look(d, &dir, "term-11-no-claude.png", true)?;
        in_term(d, &format!("{TYPE_JS} enter(); return true;"))?;
        state(d, SHELL_NAME, "")?;
        first_prompt(d)?;

        // With it: its own terminal, in the account's folder; it ends, Enter gives the user's.
        stand_in(&s, "claude", says_its_folder.0, says_its_folder.1);
        // (The keyboard stays the terminal's: its owner does not change, so no event says it.)
        press(d)?;
        state(d, "claude", "bitti, çıkış kodu 0")?;
        // The line the drawer writes once the program has ended comes after the program's own
        // (on a busy machine, later than the state line's word): the wait is for it.
        let text = shows(d, "İşlem bitti. Yeni terminal için Enter'a bas.")?;
        let giris = format!("giris: {}", account.display());
        assert!(text.contains(&giris), "{text}");
        // Its tab beside the user's, said to have ended.
        let both = tabs(d, 2, 1)?;
        assert_eq!(both, json!([[SHELL_NAME, false], ["claude", true]]));
        let ended = in_term(
            d,
            "return document.querySelector('#tabs [aria-selected=true] .sr-only').textContent;",
        )?;
        assert_eq!(ended, ", bitti");
        look(d, &dir, "term-5-after-sign-in.png", true)?;
        in_term(d, &format!("{TYPE_JS} enter(); return true;"))?;
        state(d, SHELL_NAME, "")?;
        // Closed: the user's tab alone.
        tabs(d, 1, 0)?;
        Ok(())
    });
}

/// A sign-in whose program ends with an error (a code other than 0) says so on its band: the
/// sign-in did not finish, and the band's button is "Tekrar dene" (⌘R; Ctrl+R), which starts the
/// same sign-in again in the same tab (the hub's `term.rerun`). Here `claude` is the test's own
/// file: first one that ends with 1, then one that ends with 0, after which no band shows.
#[test]
fn a_sign_in_that_ends_with_an_error_offers_to_try_again_in_its_tab() {
    let s = Scratch::new();
    let account = s.home().join("accounts").join("claude");
    std::fs::create_dir_all(&account).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut env = quiet_shell(&s);
    env.push(("FAUSTIAN_TEST_ACP", String::new()));
    for (k, v) in s.tools() {
        env.push((k, v.to_string_lossy().into_owned()));
    }
    stand_in(
        &s,
        "claude",
        "#!/bin/sh\necho giris olmadi\nexit 1\n",
        "@echo giris olmadi\r\n@exit /b 1\r\n",
    );
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        d.new_agent()?;
        let find = "[...document.querySelectorAll('.na-modal .foot button')]\
             .find((b) => b.textContent.trim() === 'Giriş yap')";
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": WAIT_MS,
                   "until": format!("return ({find}) ? true : null;")}),
        )
        .map_err(|e| format!("the dialog has no \"Giriş yap\": {e}"))?;
        let t = d.last_seq()?;
        d.shell(&format!(
            "const b = {find}; b.focus(); b.click(); return true;"
        ))?;
        d.event("sign_in", t)?;
        d.event("drawer", t)?;
        d.event("term_ready", t)?;
        let band = "return [document.getElementById('err').hidden, \
             document.getElementById('err-text').textContent, \
             document.getElementById('rerun').textContent];";
        let said = |d: &Driven, hidden: bool, state: &str| -> Result<Value, String> {
            d.call(
                "island.wait_for",
                json!({"island": "term", "selector": "#drawer", "timeout_ms": WAIT_MS,
                       "until": format!(
                           "return document.getElementById('err').hidden === {hidden} && \
                              document.getElementById('state').textContent === {} ? true : null;",
                           json!(state))}),
            )
            .map_err(|e| {
                let seen = in_term(
                    d,
                    &format!("return [{SHOWN_JS}, document.getElementById('state').textContent];"),
                )
                .unwrap_or_default();
                let band = in_term(d, band).unwrap_or_default();
                format!(
                    "waiting for {state:?}, band hidden {hidden}: {e}; it says {seen}, band {band}"
                )
            })?;
            in_term(d, band)
        };
        // It ended with 1: its band says the sign-in did not finish, and offers to try again.
        assert_eq!(
            said(d, false, "bitti, çıkış kodu 1")?,
            json!([
                false,
                "Giriş tamamlanmadı: süreç 1 koduyla çıktı.",
                "Tekrar dene"
            ])
        );
        shows(d, "giris olmadi")?;
        let (keys, said_keys) = if cfg!(target_os = "macos") {
            ("Meta+R", "⌘R")
        } else {
            ("Control+R", "Ctrl+R")
        };
        assert_eq!(
            in_term(
                d,
                "const r = document.getElementById('rerun'); \
                 return [r.getAttribute('aria-keyshortcuts'), r.title];"
            )?,
            json!([keys, format!("Tekrar dene ({said_keys})")])
        );
        let id = "return document.querySelector('#tabs [aria-selected=true]').dataset.term;";
        let before = in_term(d, id)?;
        assert_eq!(in_term(d, &format!("return {SHOWN_JS};"))?, json!("claude"));
        // Tried again, it ends well: the same tab, and no band.
        stand_in(
            &s,
            "claude",
            "#!/bin/sh\necho giris tamam\n",
            "@echo giris tamam\r\n",
        );
        in_term(d, "document.getElementById('rerun').click(); return true;")?;
        said(d, true, "bitti, çıkış kodu 0")?;
        shows(d, "giris tamam")?;
        assert_eq!(in_term(d, id)?, before, "the same tab");
        assert_eq!(in_term(d, &format!("return {SHOWN_JS};"))?, json!("claude"));
        Ok(())
    });
}

/// A container's shell opens in the drawer when the shell page asks for it (`dockerShell`, the
/// way the Docker page will): the hub's `docker.shell` runs docker, here the test's own file,
/// which writes what it was given and ends; its tab is the container's name with the
/// container's mark, and says it is a container. A chat's page cannot open one: the same message
/// from it is refused, and the window's log says why (its `postMessage`), or its bridge refuses
/// the shell's message (`shell.pageMsg`); docker never runs for either.
#[test]
fn a_containers_shell_opens_in_the_drawer_from_the_shell_page_only() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    // docker, where the hub looks for programs (the test's own folder, [`Scratch`]'s env).
    let bin = s.dir.path().join("none").join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let seen = bin.join("docker-seen.txt");
    let docker = bin.join(if cfg!(windows) {
        "docker.cmd"
    } else {
        "docker"
    });
    std::fs::write(
        &docker,
        shell(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"${0%/*}/docker-seen.txt\"\necho konteyner kabugu hazir\n",
            "@echo %* > \"%~dp0docker-seen.txt\"\r\n@echo konteyner kabugu hazir\r\n",
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        new_chat(d)?;
        let ask = json!({"type": "areaMsg", "area": "ajanlar",
                         "msg": {"op": "dockerShell", "container": "shop-db-1"}});
        let in_chat = |js: String| d.call("island.eval", json!({"island": "chat", "js": js}));
        // From the chat's page, as its v2 page posts: refused, and the log says why.
        let t = d.last_seq()?;
        in_chat(format!(
            "window.postMessage({{ faustianChat: true, msg: {ask} }}, '*'); return true;"
        ))?;
        let log = d.call(
            "wait_for",
            json!({"cond": {"event": "page_log", "after": t}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(log["event"]["data"]["island"], "chat", "{log}");
        assert_eq!(log["event"]["data"]["level"], "warn", "{log}");
        let said = log["event"]["data"]["msg"].as_str().unwrap_or_default();
        assert!(said.contains("dockerShell refused"), "{log}");
        // Through its bridge, as the shell's message: the bridge refuses it.
        let t2 = d.last_seq()?;
        in_chat(format!(
            "window.faustianBridge.send('shell.pageMsg', {{ page: 'v2', msg: {ask} }}); return true;"
        ))?;
        let dropped = d.call(
            "wait_for",
            json!({"cond": {"event": "dropped", "after": t2}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(dropped["event"]["data"]["why"], "Denied", "{dropped}");
        // From the shell page: the drawer opens on the container's shell.
        let t3 = d.last_seq()?;
        d.shell(&format!("window.faustianShell.post({ask}); return true;"))?;
        let asked = d.call(
            "wait_for",
            json!({"cond": {"event": "docker_shell", "after": t3}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(asked["event"]["data"]["container"], "shop-db-1", "{asked}");
        d.event("drawer", t3)?;
        d.event("term_ready", t3)?;
        shows(d, "konteyner kabugu hazir")?;
        let tab = d.call(
            "island.wait_for",
            json!({"island": "term", "timeout_ms": WAIT_MS, "until":
                "const b = document.querySelector('#tabs [role=tab][data-container]'); \
                 return b && b.getAttribute('aria-selected') === 'true' ? JSON.stringify([ \
                   b.dataset.container, b.querySelector('.ell').textContent, \
                   !!b.querySelector('svg.box'), b.querySelector('.sr-only').textContent]) : null;"}),
        )
        .map_err(|e| {
            let seen = in_term(d, TABS_JS).unwrap_or_default();
            format!("waiting for the container's tab: {e}; tabs {seen}")
        })?;
        assert_eq!(
            serde_json::from_str::<Value>(tab["text"].as_str().unwrap_or("null")).unwrap(),
            json!(["shop-db-1", "shop-db-1", true, ", konteyner"])
        );
        // docker was run once, by the shell page's ask: docker exec in the container.
        let args = std::fs::read_to_string(&seen).map_err(|e| format!("docker never ran: {e}"))?;
        assert!(
            args.contains("exec") && args.contains("shop-db-1"),
            "docker was given {args:?}"
        );
        let asks: Vec<Value> = d
            .call("events", json!({}))?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["seq"].as_u64().unwrap_or(0) > t && e["name"] == "docker_shell")
            .cloned()
            .collect();
        assert_eq!(asks.len(), 1, "only the shell page's: {asks:?}");
        Ok(())
    });
}

/// The drawer has a tab for each of the hub's terminals it can show, the shown one selected.
/// "+" opens a new terminal and shows it, as Ctrl+Shift+` pressed in the terminal does; a click
/// on a tab shows that terminal again, as it was. A tab's × closes its terminal in the hub,
/// asking first while a program runs in it (the hub's `busy`), naming it; at a prompt, or once
/// its program ended, it asks nothing. The shown one closed, the tab left is shown. A tab whose
/// program ended with an error says so, on its tab and in a band over it (the code, or the
/// signal) whose Run again (⌘R; Ctrl+R, the band's while it shows) starts the same program in
/// the same tab; its error given to an agent with no chat open goes to none, and the window
/// says so.
#[test]
fn the_drawers_tabs_open_terminals_and_switch_between_them() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        open_drawer(d)?;
        assert_eq!(tabs(d, 1, 0)?, json!([[SHELL_NAME, true]]));
        let words = in_term(
            d,
            "return [document.querySelector('#new').getAttribute('aria-label'), \
              document.querySelector('#tabs').getAttribute('aria-label')];",
        )?;
        assert_eq!(
            words,
            json!([
                on_os("Yeni terminal (⌃⇧`)", "Yeni terminal (Ctrl+Shift+`)"),
                "Terminaller"
            ])
        );
        first_prompt(d)?;
        plain_prompt(d)?;
        run(d, "echo bir")?;
        line(d, "^bir$")?;
        look(d, &dir, "term-8-one-tab.png", true)?;

        // "+": a second terminal, shown.
        in_term(d, "document.getElementById('new').click(); return true;")?;
        tabs(d, 2, 1)?;
        plain_prompt(d)?;
        run(d, "echo iki")?;
        line(d, "^iki$")?;
        let text = in_term(d, TEXT_JS)?;
        assert!(
            !text.as_str().unwrap_or_default().contains("bir"),
            "the new terminal shows the first's: {text}"
        );

        // Ctrl+Shift+` in the terminal: a third; xterm.js does not get the key.
        let taken = in_term(
            d,
            &press("~", "Backquote", "ctrlKey: true, shiftKey: true,"),
        )?;
        assert_eq!(taken, json!(true), "the drawer takes Ctrl+Shift+`");
        tabs(d, 3, 2)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        look(d, &dir, "term-9-three-tabs.png", true)?;

        // A click on the first tab: the first terminal again, as it was.
        in_term(
            d,
            "document.querySelectorAll('#tabs [role=tab]')[0].click(); return true;",
        )?;
        tabs(d, 3, 0)?;
        line(d, "^bir$")?;

        // The third tab's ×: at its prompt only the shell is in it, so it closes, no question.
        let close = |i: usize| {
            format!("document.querySelectorAll('#tabs [data-close]')[{i}].click(); return true;")
        };
        let asked = "return [document.getElementById('ask').hidden, \
             document.getElementById('ask-text').textContent, document.activeElement.id];";
        let wait = |what: &str, until: &str| {
            d.call(
                "island.wait_for",
                json!({"island": "term", "timeout_ms": WAIT_MS, "until": until}),
            )
            .map_err(|e| format!("waiting for {what}: {e}"))
        };
        in_term(d, &close(2))?;
        tabs(d, 2, 0)?;
        assert_eq!(
            in_term(d, asked)?[0],
            json!(true),
            "no question at a prompt"
        );
        // `cat` in the shown one: it runs once it prints back what is typed (the terminal's
        // echo is the first line). Its × asks first, naming it; "Vazgeç" keeps it.
        run(d, CAT)?;
        run(d, "merhaba")?;
        wait(
            "cat to print it back",
            &format!(
                "const s = (() => {{ {TEXT_JS} }})(); \
                 return s.split('\\n').filter((l) => l.trim() === 'merhaba').length >= 2 ? true : null;"
            ),
        )?;
        let question = "return document.getElementById('ask').hidden ? null : true;";
        in_term(d, &close(0))?;
        wait("the question", question)?;
        assert_eq!(
            in_term(d, asked)?,
            json!([false, closing_asks(CAT_NAME), "ask-no"])
        );
        look(d, &dir, "term-10-close-asks.png", true)?;
        in_term(d, "document.getElementById('ask-no').click(); return true;")?;
        assert_eq!(in_term(d, asked)?[0], json!(true));
        tabs(d, 2, 0)?;
        // Again, "Kapat": the hub closes it; the tab left is shown, as it was.
        in_term(d, &close(0))?;
        wait("the question again", question)?;
        in_term(
            d,
            "document.getElementById('ask-yes').click(); return true;",
        )?;
        tabs(d, 1, 0)?;
        line(d, "^iki$")?;
        // The shown terminal's program ends with an error: its tab says so (a red dot, and in
        // words), and its × closes it without a question; with no tab left, a new terminal is
        // shown.
        run(d, "exit 3")?;
        wait(
            "its tab to say it ended",
            "return document.querySelector('#tabs [aria-selected=true] .sr-only') ? true : null;",
        )?;
        let said = in_term(
            d,
            "const t = document.querySelector('#tabs [aria-selected=true]'); \
             return [t.querySelector('.sr-only').textContent, t.querySelector('.dot').className];",
        )?;
        assert_eq!(said, json!([", hata ile çıktı", "dot err"]));
        // Over it, a band says how it ended, with Run again.
        let band = "return [document.getElementById('err').hidden, \
             document.getElementById('err-text').textContent, \
             document.getElementById('rerun').textContent];";
        assert_eq!(
            in_term(d, band)?,
            json!([false, "Süreç 3 koduyla çıktı.", "Yeniden çalıştır"])
        );
        // Ended by a signal, the band names it, as the hub does; with no name, "a signal". (The
        // window's word, given to the page as the window gives it; then the real one again.)
        let ended = |b: Value| {
            let env = json!({"v": 1, "t": "term.state", "b": b});
            format!("window.__faustian.receive({env}); return true;")
        };
        let text = "return document.getElementById('err-text').textContent;";
        in_term(
            d,
            &ended(json!({"state": "exited", "title": "sh", "signal": "Terminated"})),
        )?;
        assert_eq!(
            in_term(d, text)?,
            json!("Süreç Terminated sinyaliyle durdu.")
        );
        in_term(
            d,
            &ended(json!({"state": "exited", "title": "sh", "signal": ""})),
        )?;
        assert_eq!(in_term(d, text)?, json!("Süreç bir sinyalle durdu."));
        in_term(
            d,
            &ended(json!({"state": "exited", "title": "sh", "code": 3})),
        )?;
        assert_eq!(in_term(d, text)?, json!("Süreç 3 koduyla çıktı."));
        // Its error to an agent (⌘L), with no chat open: none gets it, and the window says so.
        let l = if cfg!(target_os = "macos") {
            "metaKey: true,"
        } else {
            "ctrlKey: true, shiftKey: true,"
        };
        let t = d.last_seq()?;
        in_term(d, &press("l", "KeyL", l))?;
        let to = d.call(
            "wait_for",
            json!({"cond": {"event": "term_to_chat", "after": t}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(to["event"]["data"]["chat"], Value::Null, "{to}");
        assert_eq!(to["event"]["data"]["said"], "Önde açık bir sohbet yok");
        look(d, &dir, "term-12-tab-failed.png", true)?;
        // Run again, by its key (⌘R; Ctrl+R): the same program in the same tab (its id),
        // running; the band goes.
        let (r, keys) = if cfg!(target_os = "macos") {
            ("metaKey: true,", "Meta+R")
        } else {
            ("ctrlKey: true,", "Control+R")
        };
        assert_eq!(
            in_term(
                d,
                "return document.getElementById('rerun').getAttribute('aria-keyshortcuts');"
            )?,
            json!(keys)
        );
        let id = "return document.querySelector('#tabs [aria-selected=true]').dataset.term;";
        let before = in_term(d, id)?;
        assert_eq!(
            in_term(d, &press("r", "KeyR", r))?,
            json!(true),
            "the band takes it"
        );
        wait(
            "the tab running again",
            "const t = document.querySelector('#tabs [aria-selected=true]'); \
             return t && !t.querySelector('.sr-only') ? true : null;",
        )?;
        assert_eq!(in_term(d, id)?, before, "the same tab");
        assert_eq!(in_term(d, band)?[0], json!(true), "no band while it runs");
        tabs(d, 1, 0)?;
        plain_prompt(d)?;
        // It ends well this time: no band; its × closes it without a question.
        run(d, "exit")?;
        wait(
            "its tab to say it ended",
            "return document.querySelector('#tabs [aria-selected=true] .sr-only') ? true : null;",
        )?;
        assert_eq!(
            in_term(d, band)?[0],
            json!(true),
            "no band for an exit code 0"
        );
        in_term(d, &close(0))?;
        wait(
            "a new terminal in its place",
            "const t = document.querySelectorAll('#tabs [role=tab][data-term]'); \
             return t.length === 1 && !t[0].querySelector('.sr-only') ? true : null;",
        )?;
        assert_eq!(
            in_term(d, asked)?[0],
            json!(true),
            "no question for an ended one"
        );
        first_prompt(d)?;
        Ok(())
    });
}

/// Turkish as a Turkish keyboard types it reaches the program: ı, ş, ğ, ü, ö, ç as keys, İ with
/// Shift, é as a dead key and its letter. What the page sends is the text, once each; the program
/// prints it back (sh's `printf`, cmd's `echo`).
#[test]
fn turkish_letters_and_dead_keys_reach_the_program() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        let (before, after) = (shell("printf 'tr:%s:\\n' '", "echo tr:"), shell("'", ":"));
        in_term(
            d,
            &format!(
                "{TYPE_JS} window.__sent = []; text({}); \
                 key('ı', 'KeyI', 73); key('ş', 'Semicolon', 186); key('ğ', 'BracketLeft', 219); \
                 key('ü', 'BracketRight', 221); key('ö', 'Comma', 188); key('ç', 'Period', 190); \
                 key('İ', 'Quote', 222, true); dead('´', 'e', 'é'); \
                 return true;",
                json!(before)
            ),
        )?;
        // The composition's text goes after the event loop turns (xterm.js reads the text area
        // then): wait until it was sent before the closing quote.
        let typed = d.call(
            "island.wait_for",
            json!({"island": "term", "timeout_ms": WAIT_MS,
                   "until": "return window.__sent.join('').endsWith('é') ? window.__sent.join('') : null;"}),
        )?;
        assert_eq!(typed["text"], format!("{before}ışğüöçİé"));
        run(d, after)?;
        let text = line(d, "^tr:ışğüöçİé:$")?;
        assert!(
            text.lines().any(|l| l == "tr:ışğüöçİé:"),
            "the program printed: {text}"
        );
        let sent = in_term(d, "return window.__sent.join('');")?;
        assert_eq!(
            sent.as_str().map(|s| s.matches('é').count()),
            Some(1),
            "the dead key's letter went once: {sent}"
        );
        Ok(())
    });
}

/// In the terminal the app's reserved chords stay the app's: ⌃` pressed in the page closes the
/// drawer and the keyboard leaves it, ⌘K (the palette's) does not reach the program. Any other
/// chord is the terminal's: Ctrl+C goes to the program as ETX and ⌃L as FF, not to the window.
#[test]
fn in_the_terminal_reserved_chords_are_the_apps_and_the_rest_the_terminals() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        let taken = in_term(
            d,
            &format!(
                "{TYPE_JS} return fire('keydown', {{ key: 'c', code: 'KeyC', ctrlKey: true }}, 67, 0);"
            ),
        )?;
        assert_eq!(taken, json!(true), "xterm.js takes Ctrl+C");
        assert_eq!(in_term(d, "return window.__sent;")?, json!(["\u{3}"]));
        // ⌘K (Ctrl+Shift+K on Windows/Linux) is the palette's here too, so the program does not
        // get it; there is no clear key (design/KLAVYE.md): ⌃L goes to the program, the shell's
        // clear. That ⌘K opens the palette from the terminal is gymy0f's to check, with the
        // palette.
        let palette = if cfg!(target_os = "macos") {
            "key: 'k', code: 'KeyK', metaKey: true"
        } else {
            "key: 'K', code: 'KeyK', ctrlKey: true, shiftKey: true"
        };
        let taken = in_term(
            d,
            &format!(
                "{TYPE_JS} const app = fire('keydown', {{ {palette} }}, 75, 0); \
                 fire('keydown', {{ key: 'l', code: 'KeyL', ctrlKey: true }}, 76, 0); return app;"
            ),
        )?;
        assert_eq!(taken, json!(true), "the page gives ⌘K to the app");
        assert_eq!(
            in_term(d, "return window.__sent;")?,
            json!(["\u{3}", "\u{c}"]),
            "⌘K is not the program's, ⌃L is"
        );
        let t = d.last_seq()?;
        in_term(d, &press("`", "Backquote", "ctrlKey: true,"))?;
        let closed = d.call(
            "wait_for",
            json!({"cond": {"event": "drawer", "after": t}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(closed["event"]["data"]["open"], false);
        let mut after = t;
        loop {
            let e = d.call(
                "wait_for",
                json!({"cond": {"event": "focus", "after": after}, "timeout_ms": WAIT_MS}),
            )?;
            after = e["event"]["seq"]
                .as_u64()
                .ok_or("a focus event with no seq")?;
            if e["event"]["data"]["owner"] != "term" {
                break;
            }
        }
        assert_eq!(
            in_term(d, "return 1;")
                .err()
                .map(|e| e.contains("no island")),
            Some(true),
            "a closed drawer is not drawn"
        );
        Ok(())
    });
}

/// A window whose hub another program started (with a key of its own) is not the hub's proven
/// window, and only that one reaches the hub's terminals (plan/19-pencere-kaniti-tr.md §3, 3d):
/// its drawer opens, the hub refuses it the terminal (`proven_window_only`), and the drawer says
/// why and the way out, the band's restart: "Bu pencere hub'ı başlatmadı; terminaller yalnız onu
/// başlatan pencerede. Banttan yeniden başlatabilirsin."
#[test]
fn an_unproven_windows_drawer_says_why_it_has_no_terminal() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    // Another program (this test) starts the hub with a key of its own.
    let key = faustian_link::auth::UiKey::new().unwrap();
    // The hub is this test's child: ended and reaped as the test ends, failed or not, before
    // the scratch root looks for a hub still running.
    struct Reaped(std::process::Child);
    impl Drop for Reaped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut hub = Reaped(
        s.program(
            env!("CARGO_BIN_EXE_faustian-app").as_ref(),
            &["--hubd", "--ui-key-stdin"],
            &env,
        )
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap(),
    );
    {
        use std::io::Write;
        let mut stdin = hub.0.stdin.take().expect("the hub's stdin");
        stdin.write_all(key.to_line().as_bytes()).unwrap();
    }
    s.hub_ready(std::time::Duration::from_secs(30));
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        shows(
            d,
            "Bu pencere hub'ı başlatmadı; terminaller yalnız onu başlatan pencerede.",
        )?;
        shows(d, "Banttan yeniden başlatabilirsin.")?;
        let state = in_term(d, "return document.getElementById('state').textContent;")?;
        assert_eq!(state, json!("açılamadı"));
        Ok(())
    });
    drop(hub);
}

/// The terminal lives in the hub: the app closes as ⌘Q closes it (the window's own close; the
/// hub stays, a terminal runs in it), and the next app's drawer shows the same terminal, with
/// what it printed before and the same program (its process number, `$$`, is the one before; on
/// Windows a number cmd.exe was given, `%KABUK%`, which only that one has), and a tab for each of
/// the hub's terminals, as before.
/// With `FAUSTIAN_LOOK_DIR` set, the window before the app closes and after it opens again is
/// saved there (`term-2-before-restart.png`, `term-3-after-restart.png`).
#[test]
fn the_terminal_outlives_the_window() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = opened_again(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    // The number on the line `name-<digits>` the program printed.
    let number = |text: &str, name: &str| -> Option<String> {
        text.lines().find_map(|l| {
            let n = l.strip_prefix(name)?.strip_prefix('-')?;
            (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.to_string())
        })
    };
    let mut before = None;
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        let lines: &[&str] = if cfg!(windows) {
            &[
                "(for /l %i in (42,1,42) do @echo kaldı-%i) & set KABUK=%RANDOM%%RANDOM%",
                "echo kabuk-%KABUK%",
            ]
        } else {
            &["echo \"kaldı-$((40+2))\"; echo \"kabuk-$$\""]
        };
        for l in lines {
            run(d, l)?;
        }
        let text = line(d, "^kabuk-\\d+$")?;
        before = number(&text, "kabuk");
        look(d, &dir, "term-2-before-restart.png", true)?;
        // A second terminal, shown: the next window has both tabs.
        in_term(d, "document.getElementById('new').click(); return true;")?;
        tabs(d, 2, 1)?;
        Ok(())
    });
    let before = before.expect("the program's number");
    let hub = s.hub_pid().expect("the hub runs on with its terminal");
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        // Both tabs are back, the first terminal of the user's shown.
        assert_eq!(
            tabs(d, 2, 0)?,
            json!([[SHELL_NAME, true], [SHELL_NAME, false]])
        );
        let text = shows(d, "kaldı-42")?;
        assert_eq!(
            number(&text, "kabuk").as_deref(),
            Some(before.as_str()),
            "what it printed before: {text}"
        );
        look(d, &dir, "term-3-after-restart.png", true)?;
        run(d, shell("echo \"yine-$$\"", "echo yine-%KABUK%"))?;
        let text = line(d, "^yine-\\d+$")?;
        assert_eq!(
            number(&text, "yine").as_deref(),
            Some(before.as_str()),
            "the same program: {text}"
        );
        Ok(())
    });
    assert_eq!(s.hub_pid(), Some(hub), "the same hub, the same terminal");
}

/// "Giriş yap" on the card of another tool's account (Codex, from its Faustian 2 card) opens the
/// drawer on the hub's sign-in terminal running that tool's own sign-in (`codex login
/// --device-auth`) with its variable set to the account's own folder (`CODEX_HOME`). Without the
/// program the drawer says the tool is not installed, in its name, and Enter gives the user's
/// terminal. `codex` here is the test's own file in the test's own folder of programs: it fails
/// on any other folder, says what it got, and leaves a sign-in file as Codex would (empty), so
/// the hub says the account signed in and the card has no button left.
#[test]
fn another_tools_card_signs_in_with_its_own_command_in_the_drawer() {
    let s = Scratch::new();
    let account = s.home().join("accounts").join("codex-work");
    std::fs::create_dir_all(&account).unwrap();
    s.sign_in("claude");
    std::fs::write(
        s.home().join("accounts.json"),
        json!([{"id": "codex-work", "tool": "codex", "label": "İş · Codex"}]).to_string(),
    )
    .unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut env = quiet_shell(&s);
    for (k, v) in s.tools() {
        env.push((k, v.to_string_lossy().into_owned()));
    }
    let shell_quote = |t: &str| format!("'{}'", t.replace('\'', r"'\''"));
    let codex = (
        format!(
            "#!/bin/sh\n\
             case \"$CODEX_HOME\" in {}) ;; *) echo \"not its folder: $CODEX_HOME\"; exit 3 ;; esac\n\
             : > \"$CODEX_HOME/auth.json\"\n\
             echo \"giris: $CODEX_HOME $*\"\n",
            shell_quote(&account.display().to_string())
        ),
        format!(
            "@echo off\r\n\
             if /i not \"%CODEX_HOME%\"==\"{}\" (echo not its folder: %CODEX_HOME% & exit /b 3)\r\n\
             type nul > \"%CODEX_HOME%\\auth.json\"\r\n\
             echo giris: %CODEX_HOME% %*\r\n",
            account.display()
        ),
    );
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        let card = "#root .fa-ac .fa-ac-card[data-account=\"codex-work\"]";
        let sign = format!("{card} button.fa-ac-sign");
        // The rail's use once the hub's accounts came (a click does not wait for its element).
        d.there("shell", "#root .ajan .fa-rail-foot .fa-use")?;
        d.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .fa-rail-foot .fa-use"}),
        )?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": sign, "text": "Giriş yap",
                   "timeout_ms": WAIT_MS}),
        )?;
        let shown = d.shell(&format!(
            "return document.querySelector('{card} .cmd code').textContent;"
        ))?;
        // (Its folder is not in the test's home: no `$HOME` to say; the pane's test says it.)
        // On Windows as PowerShell sets a variable.
        let (set, then) = shell(
            "CODEX_HOME=| codex login --device-auth",
            "$env:CODEX_HOME=|; codex login --device-auth",
        )
        .split_once('|')
        .unwrap_or_default();
        assert!(
            shown.as_str().is_some_and(|c| c.starts_with(set)
                && c.contains("codex-work")
                && c.ends_with(then)),
            "its tool's own command: {shown}"
        );
        // No codex: the hub refuses, and the drawer says so in the tool's name.
        let t = d.last_seq()?;
        d.call("island.click", json!({"island": "shell", "selector": sign}))?;
        d.event("drawer", t)?;
        d.event("term_ready", t)?;
        d.owner(t, "term")?;
        in_term(d, WATCH_JS)?;
        let text = shows(d, "Codex kurulu değil.")?;
        assert!(!text.contains("Claude Code"), "{text}");
        in_term(d, &format!("{TYPE_JS} enter(); return true;"))?;
        first_prompt(d)?;
        // With it: its own sign-in, in the account's folder.
        stand_in(&s, "codex", &codex.0, &codex.1);
        let t = d.last_seq()?;
        d.call("island.click", json!({"island": "shell", "selector": sign}))?;
        let text = shows(
            d,
            &format!("giris: {} login --device-auth", account.display()),
        )?;
        assert!(!text.contains("not its folder"), "{text}");
        // Its sign-in file is there: the hub says it, and the card has no button left.
        d.event("accounts_changed", t)?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "#root .fa-ac",
                   "until": format!("return document.querySelector('{sign}') ? null : true;"),
                   "timeout_ms": WAIT_MS}),
        )?;
        Ok(())
    });
}

/// The accounts view's card of each tool, as the hub lists it (`tool`, `toolName`; no `signedIn`
/// where its folder does not say it): v2's mark and the tool's own name; Codex with no sign-in
/// file "Oturum kapalı"; OpenCode, DeepSeek and Antigravity "Giriş bilinmiyor" (not signed out),
/// each with "Giriş yap" and the tool's own command; Antigravity, one sign-in for the computer
/// with no folder, with no "Kaldır". DeepSeek's "Giriş yap" runs its sign-in, OpenCode's
/// (`opencode auth login --provider deepseek`), in the drawer: without the program the drawer
/// says it is not installed; with it (the test's own file, which fails on any other folder) it
/// runs in the account's folder. Then the same cards in English (`LC_ALL`, words.js). Pictures
/// go to `FAUSTIAN_LOOK_DIR` when it is set (`accounts-tools.png`, `accounts-tools-en.png`).
#[test]
fn each_tools_card_says_its_name_and_signs_in_with_its_own_command() {
    for english in [false, true] {
        each_tools_card(english);
    }
}

fn each_tools_card(english: bool) {
    let s = Scratch::new();
    s.sign_in("claude");
    for id in ["codex-work", "oc-free", "ds-key"] {
        std::fs::create_dir_all(s.home().join("accounts").join(id)).unwrap();
    }
    std::fs::write(
        s.home().join("accounts.json"),
        json!([
            {"id": "codex-work", "tool": "codex", "label": "İş · Codex"},
            {"id": "oc-free", "tool": "opencode", "label": "Ücretsiz"},
            {"id": "ds-key", "tool": "deepseek", "label": "Anahtar"},
            {"id": "agy", "tool": "antigravity", "label": "Google"},
        ])
        .to_string(),
    )
    .unwrap();
    let account = s.home().join("accounts").join("ds-key");
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let mut env = quiet_shell(&s);
    for (k, v) in s.tools() {
        env.push((k, v.to_string_lossy().into_owned()));
    }
    let shell_quote = |t: &str| format!("'{}'", t.replace('\'', r"'\''"));
    let opencode = (
        format!(
            "#!/bin/sh\n\
             case \"$XDG_DATA_HOME\" in {}) ;; *) echo \"not its folder: $XDG_DATA_HOME\"; exit 3 ;; esac\n\
             echo \"giris: $XDG_DATA_HOME $*\"\n",
            shell_quote(&account.display().to_string())
        ),
        format!(
            "@echo off\r\n\
             if /i not \"%XDG_DATA_HOME%\"==\"{}\" (echo not its folder: %XDG_DATA_HOME% & exit /b 3)\r\n\
             echo giris: %XDG_DATA_HOME% %*\r\n",
            account.display()
        ),
    );
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let language = english.then_some("en_US.UTF-8");
    driven_on_machine(&[], &s, &drv, language, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        let say = |tr: &'static str, en: &'static str| if english { en } else { tr };
        // The rail's use once the hub's accounts came (a click does not wait for its element).
        d.there("shell", "#root .ajan .fa-rail-foot .fa-use")?;
        d.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .fa-rail-foot .fa-use"}),
        )?;
        let agy = "#root .fa-ac .fa-ac-card[data-account=\"agy\"]";
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": format!("{agy} .fa-tag"),
                   "text": say("Giriş bilinmiyor", "Sign-in unknown"), "timeout_ms": WAIT_MS}),
        )?;
        // Each card: [mark, tool, tag, "Kaldır", "Giriş yap", what it says].
        let cards = d.shell(
            "const o = {}; for (const c of document.querySelectorAll('#root .fa-ac .fa-ac-card')) { \
               const t = (q) => { const e = c.querySelector(q); return e ? e.textContent : null; }; \
               o[c.dataset.account] = [t('.mk'), t('.tool'), t('.fa-tag'), t('.fa-ac-rm'), t('button.fa-ac-sign'), \
                 [...c.querySelectorAll('.how, .quiet')].map((p) => p.textContent).join(' | ')]; } \
             return [o, document.querySelector('#root .fa-ac .fa-ac-bar .meta').textContent];",
        )?;
        let card = |id: &str| cards[0][id].clone();
        let remove = Some(say("Kaldır", "Remove"));
        let sign = Some(say("Giriş yap", "Sign in"));
        let unknown = say("Giriş bilinmiyor", "Sign-in unknown");
        for (id, mark, tool, tag, rm) in [
            (
                "claude",
                "CC",
                "Claude Code",
                say("Giriş yapılmış", "Signed in"),
                remove,
            ),
            (
                "codex-work",
                "CX",
                "Codex",
                say("Oturum kapalı", "Signed out"),
                remove,
            ),
            ("oc-free", "OC", "OpenCode", unknown, remove),
            ("ds-key", "DS", "DeepSeek", unknown, remove),
            ("agy", "AG", "Antigravity", unknown, None),
        ] {
            let c = card(id);
            assert_eq!(
                (c[0].as_str(), c[1].as_str(), c[2].as_str(), c[3].as_str()),
                (Some(mark), Some(tool), Some(tag), rm),
                "{id}: {c}"
            );
            assert_eq!(
                c[4].as_str(),
                (id != "claude").then_some(sign).flatten(),
                "{id}: {c}"
            );
        }
        let says = |id: &str| card(id)[5].as_str().unwrap_or_default().to_string();
        assert!(
            says("codex-work").starts_with(say(
                "\"Giriş yap\" altta bir terminal açar ve Codex giriş komutunu orada çalıştırır.",
                "\"Sign in\" opens a terminal below and runs the Codex sign-in command there."
            )),
            "{}",
            says("codex-work")
        );
        assert!(
            says("ds-key").starts_with(say(
                "Girişi DeepSeek kendi tutar; Faustian göremez. Giriş yapmadıysan: | \"Giriş yap\" altta bir terminal açar ve DeepSeek giriş komutunu orada çalıştırır.",
                "DeepSeek keeps its sign-in itself; Faustian cannot see it. If you have not signed in: | \"Sign in\" opens a terminal below and runs the DeepSeek sign-in command there."
            )),
            "{}",
            says("ds-key")
        );
        assert!(!says("ds-key").contains("Claude"), "{}", says("ds-key"));
        assert_eq!(
            cards[1].as_str(),
            Some(say(
                "5 hesap · 1 oturumu kapalı",
                "5 accounts · 1 signed out"
            )),
            "{cards}"
        );
        let shown = d.shell(&format!(
            "return document.querySelector('{agy} .cmd code').textContent;"
        ))?;
        assert_eq!(
            shown.as_str(),
            Some("agy acp --login"),
            "Antigravity's own: {shown}"
        );
        look(
            d,
            &dir,
            if english {
                "accounts-tools-en.png"
            } else {
                "accounts-tools.png"
            },
            false,
        )?;
        if english {
            return Ok(());
        }
        // DeepSeek's: OpenCode's sign-in. With no OpenCode the drawer says so.
        let ds = "#root .fa-ac .fa-ac-card[data-account=\"ds-key\"] button.fa-ac-sign";
        let t = d.last_seq()?;
        d.call("island.click", json!({"island": "shell", "selector": ds}))?;
        d.event("drawer", t)?;
        d.event("term_ready", t)?;
        d.owner(t, "term")?;
        in_term(d, WATCH_JS)?;
        let text = shows(d, "kurulu değil")?;
        assert!(text.contains("DeepSeek"), "{text}");
        in_term(d, &format!("{TYPE_JS} enter(); return true;"))?;
        first_prompt(d)?;
        // With it: its own sign-in, in the account's folder.
        stand_in(&s, "opencode", &opencode.0, &opencode.1);
        d.call("island.click", json!({"island": "shell", "selector": ds}))?;
        let text = shows(
            d,
            &format!(
                "giris: {} auth login --provider deepseek",
                account.display()
            ),
        )?;
        assert!(!text.contains("not its folder"), "{text}");
        Ok(())
    });
}

/// "Claude ile giriş yap" on the first screen and "Giriş yap" on the accounts view's card of an
/// account that is not signed in: each asks the window for the account's sign-in (`sign_in`, as
/// the new agent dialog's "Giriş yap"), and the drawer opens with the keyboard on the hub's
/// sign-in terminal, where `claude` runs in the account's folder (as
/// `sign_in_opens_the_drawer_on_a_terminal_that_runs_the_command` checks). The
/// command stays on its line, for a terminal of the owner's. Once the account signs in, the hub
/// says so (`accounts.changed`) and the card says "Giriş yapılmış" with no button, the window
/// never left. With `FAUSTIAN_LOOK_DIR` set, the first screen and the card
/// are saved there (`term-6-first-screen.png`, `term-7-accounts-card.png`).
#[test]
fn the_first_screen_and_a_signed_out_card_sign_in_in_the_drawer() {
    let s = Scratch::new();
    std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    let rc = s.dir.path().join("shrc");
    std::fs::write(&rc, "PS1='$ '\n").unwrap();
    let mut env: Vec<(&str, String)> = quiet_shell(&s)
        .into_iter()
        .filter(|(k, _)| *k != "ENV")
        .collect();
    env.push(("ENV", rc.display().to_string()));
    // No stand-in agent: what an agent runs on stands installed in the test's own folders, so
    // that only the sign-in is missing.
    env.push(("FAUSTIAN_TEST_ACP", String::new()));
    for (k, v) in s.tools() {
        env.push((k, v.to_string_lossy().into_owned()));
    }
    // `claude` says the folder it is given and ends, as in
    // `sign_in_opens_the_drawer_on_a_terminal_that_runs_the_command`.
    stand_in(
        &s,
        "claude",
        "#!/bin/sh\necho \"giris: $CLAUDE_CONFIG_DIR\"\n",
        "@echo giris: %CLAUDE_CONFIG_DIR%\r\n",
    );
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        let signed_in = |t: u64| -> Result<Value, String> {
            let e = d.call(
                "wait_for",
                json!({"cond": {"event": "sign_in", "after": t}, "timeout_ms": WAIT_MS}),
            )?;
            Ok(e["event"]["data"]["account"].clone())
        };

        // The first screen.
        d.call(
            "island.wait_for",
            json!({"island": "shell",
                   "selector": "#root section.panel.chat > .none.fa-signin button.fa-signin-go",
                   "text": "Claude ile giriş yap", "timeout_ms": WAIT_MS}),
        )?;
        let first = d.shell(
            "const n = document.querySelector('#root section.panel.chat > .none'); \
             return [n.querySelectorAll('button').length, n.querySelector('.fa-cmd').textContent];",
        )?;
        assert_eq!(first[0], 1, "only the sign-in's button: {first}");
        assert!(
            first[1]
                .as_str()
                .is_some_and(|c| c.contains("CLAUDE_CONFIG_DIR=")),
            "the command stays, to copy: {first}"
        );
        look(d, &dir, "term-6-first-screen.png", false)?;
        let t = d.last_seq()?;
        d.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .none.fa-signin button.fa-signin-go"}),
        )?;
        assert_eq!(signed_in(t)?, "claude");
        d.event("drawer", t)?;
        d.event("term_ready", t)?;
        d.owner(t, "term")?;
        // The hub's sign-in terminal ran it in the account's folder.
        let account = s.home().join("accounts").join("claude");
        shows(d, &format!("giris: {}", account.display()))?;
        shows(d, "İşlem bitti. Yeni terminal için Enter'a bas.")?;

        // The accounts view's card.
        // The rail's use once the hub's accounts came (a click does not wait for its element).
        d.there("shell", "#root .ajan .fa-rail-foot .fa-use")?;
        d.call(
            "island.click",
            json!({"island": "shell", "selector": "#root .ajan .fa-rail-foot .fa-use"}),
        )?;
        d.call(
            "island.wait_for",
            json!({"island": "shell",
                   "selector": "#root .fa-ac .fa-ac-card[data-account=\"claude\"] button.fa-ac-sign",
                   "text": "Giriş yap", "timeout_ms": WAIT_MS}),
        )?;
        let card = d.shell(
            "const c = document.querySelector('#root .fa-ac .fa-ac-card[data-account=\"claude\"]'); \
             return [c.querySelector('.fa-tag').textContent, !!c.querySelector('.cmd code')];",
        )?;
        assert_eq!(card, json!(["Oturum kapalı", true]), "{card}");
        look(d, &dir, "term-7-accounts-card.png", true)?;
        let t = d.last_seq()?;
        d.call(
            "island.click",
            json!({"island": "shell",
                   "selector": "#root .fa-ac .fa-ac-card[data-account=\"claude\"] button.fa-ac-sign"}),
        )?;
        // (The drawer is open with the keyboard already: the driver's click does not take it.)
        assert_eq!(signed_in(t)?, "claude");

        // Signed in (as `/login` leaves it): the card follows, with no window activation.
        let t = d.last_seq()?;
        s.sign_in("claude");
        d.event("accounts_changed", t)?;
        d.call(
            "island.wait_for",
            json!({"island": "shell",
                   "selector": "#root .fa-ac .fa-ac-card[data-account=\"claude\"] .fa-tag",
                   "text": "Giriş yapılmış", "timeout_ms": WAIT_MS}),
        )?;
        let left =
            d.shell("return document.querySelectorAll('#root .fa-ac button.fa-ac-sign').length;")?;
        assert_eq!(left, 0, "no sign-in button once signed in");
        Ok(())
    });
}

/// Bekleyenler's answer keys (Y allow once, A always, N reject; UI-1.21) answer a permission only
/// while Bekleyenler's queue or card has the keyboard. A question open, they are pressed in the
/// chat's composer, in the terminal, and in the shell page's search box with Bekleyenler open:
/// none answers it (the composer and the terminal get the letters as text), and back in the
/// chat its card is still open. Then Y on Bekleyenler's queue (⌘I) allows it once: the agent
/// says it was allowed,
/// so nothing before answered it (an N would have rejected it, and Bekleyenler would have had
/// no question left).
#[test]
fn the_answer_keys_answer_no_permission_from_the_composer_the_terminal_or_a_text_box() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        new_chat(d)?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "permission one"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "button[data-act=\"decide\"].pri")?;
        d.there(
            "shell",
            "#root .ajan .fa-place[data-route=\"pending\"] .fa-count",
        )?;
        let start = d.last_seq()?;
        let keys = [("y", "KeyY", 89), ("a", "KeyA", 65), ("n", "KeyN", 78)];

        // The composer: the letters are its text.
        d.chat(
            "const i = document.querySelector('#input'); i.value = ''; i.focus(); return true;",
        )?;
        for (k, code, _) in keys {
            d.chat(&press(k, code, ""))?;
        }
        // The terminal: the letters go to its program.
        open_drawer(d)?;
        first_prompt(d)?;
        let typed: Vec<String> = keys
            .iter()
            .map(|(k, code, n)| format!("key('{k}', '{code}', {n});"))
            .collect();
        in_term(d, &format!("{TYPE_JS} {} return true;", typed.join(" ")))?;
        assert_eq!(in_term(d, "return window.__sent.join('');")?, json!("yan"));

        // ⌘I from the terminal: Bekleyenler with the question; the shell's search box first.
        d.key(on_os("cmd-i", "ctrl-shift-i"))?;
        d.there("shell", "#root .fa-wq .fa-wq-lb [role=option]")?;
        d.shell(
            "const i = document.querySelector('#root .ajan .search input'); i.focus(); return true;",
        )?;
        for (k, code, _) in keys {
            d.shell(&press(k, code, ""))?;
        }
        // None of it answered: no answer was sent, the card is still open, the row is there.
        let events = d.call("events", json!({}))?;
        let since = |name: &str| -> Vec<Value> {
            events
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["seq"].as_u64().is_some_and(|n| n > start) && e["name"] == name)
                .cloned()
                .collect()
        };
        // (The events are read: the drawer's opening is among them.)
        assert!(!since("drawer").is_empty(), "{events}");
        let answered: Vec<Value> = since("chat_call")
            .into_iter()
            .filter(|e| e["data"]["method"] == "permission.answer")
            .collect();
        assert!(answered.is_empty(), "{answered:?}");
        assert_eq!(
            d.shell(
                "return document.querySelectorAll('#root .fa-wq .fa-wq-lb [role=option]').length;"
            )?,
            json!(1)
        );
        // Back in the chat (Escape, hidden under Bekleyenler): its card is still open.
        let back = "document.querySelector('#root .fa-wq').dispatchEvent(new KeyboardEvent('keydown', \
               { key: 'Escape', bubbles: true, cancelable: true })); return true;";
        d.shell(back)?;
        let open =
            d.chat("return document.querySelectorAll('button[data-act=\"decide\"].pri').length;")?;
        assert_eq!(open, json!(1), "the card is still open");

        // Y on the queue (⌘I again, from the chat: Ctrl+I there on Windows and Linux,
        // outside the terminal): allowed once.
        d.key(on_os("cmd-i", "ctrl-i"))?;
        d.there("shell", "#root .fa-wq .fa-wq-lb [role=option]")?;
        d.shell(
            "document.querySelector('#root .fa-wq .fa-wq-lb').dispatchEvent(new KeyboardEvent('keydown', \
               { key: 'y', bubbles: true, cancelable: true })); return true;",
        )?;
        d.there("shell", "#root .fa-wq .fa-wq-none")?;
        d.shell(back)?;
        d.call(
            "island.wait_for",
            json!({"island": "chat", "selector": "#log", "text": "echo: permission one (allowed)",
                "timeout_ms": WAIT_MS}),
        )?;
        Ok(())
    });
}

/// Points at the cell (`col`, from 0) of the first buffer row whose text starts with `start`, as
/// a mouse does (xterm.js looks for a link there), waits until xterm.js takes it for a link, and
/// clicks it: with ⌘ held on macOS, Ctrl elsewhere, when `held`.
fn click_link(d: &Driven, start: &str, col: usize, held: bool) -> Result<(), String> {
    let at = format!(
        "const t = window.faustianTerm.term; const b = t.buffer.active; let row = -1; \
         for (let i = 0; i < b.length; i++) if (b.getLine(i).translateToString(true).startsWith({start})) {{ row = i; break; }} \
         if (row < 0) return null; \
         const screen = t.element.querySelector('.xterm-screen'); const r = screen.getBoundingClientRect(); \
         const x = r.left + ({col} + 0.5) * r.width / t.cols; \
         const y = r.top + (row - b.viewportY + 0.5) * r.height / t.rows; \
         const target = document.elementFromPoint(x, y) || screen; \
         const mac = /Mac/.test(navigator.userAgent); \
         const fire = (type) => target.dispatchEvent(new MouseEvent(type, \
           {{ bubbles: true, cancelable: true, clientX: x, clientY: y, button: 0, buttons: type === 'mouseup' ? 0 : 1, \
              metaKey: {held} && mac, ctrlKey: {held} && !mac }})); \
         window.__fire = fire;",
        start = json!(start),
        held = held,
    );
    in_term(
        d,
        &format!(
            "{at} target.dispatchEvent(new MouseEvent('mousemove', {{ bubbles: true, clientX: x, clientY: y }})); return true;"
        ),
    )?;
    d.call(
        "island.wait_for",
        json!({"island": "term", "selector": ".xterm-screen.xterm-cursor-pointer, .xterm.xterm-cursor-pointer, .xterm-cursor-pointer", "timeout_ms": WAIT_MS}),
    )
    .map_err(|e| format!("xterm.js took no link at {start:?}, {col}: {e}"))?;
    in_term(
        d,
        "window.__fire('mousedown'); window.__fire('mouseup'); window.__fire('click'); return true;",
    )?;
    Ok(())
}

/// The link menu's address and its items, once it shows.
fn link_menu(d: &Driven) -> Result<Value, String> {
    d.call(
        "island.wait_for",
        json!({"island": "term", "selector": "#menu:not([hidden]) .it", "timeout_ms": WAIT_MS}),
    )?;
    in_term(
        d,
        "const m = document.querySelector('#menu'); \
         return [m.querySelector('h6').title, [...m.querySelectorAll('.it')].map((e) => e.textContent), \
           document.activeElement === m.querySelector('.it')];",
    )
}

/// A web address the program prints, or an OSC 8 link to one, is a link that follows as in v2's
/// terminal (VS Code's): pointed at, it says "Bağlantıyı aç (⌘ + tıkla)" (Ctrl on Windows and
/// Linux); a plain click opens nothing; a ⌘-click asks where it goes with v2's link menu
/// ("Tarayıcıda aç", "Adresi kopyala"; no "Önizlemede aç", the app has no preview), and nothing
/// opens by itself. Escape closes the menu; "Tarayıcıda aç" asks the
/// window, which opens the browser (under the driver it only says so). A sentence's full stop
/// and a bracket the address did not open are not the address's; an OSC 8 link to a file opens
/// no menu. ("Adresi kopyala" is not pressed: the test does not touch the clipboard.)
#[test]
fn a_web_address_in_the_terminal_asks_where_it_opens() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        let printed = d.last_seq()?;
        // cmd.exe prints no escape with `echo`: the OSC 8 link is in its prompt (`$E`), over a
        // plain `$ ` on the line below (`$_`).
        let lines: &[&str] = if cfg!(windows) {
            &[
                "echo bak: (bkz. https://example.com/yol?a=1).",
                r"prompt $E]8;;https://example.com/osc$E\burada$E]8;;$E\ yaz$_$$$S",
            ]
        } else {
            &["printf 'bak: (bkz. https://example.com/yol?a=1).\\n'; \
               printf '\\033]8;;https://example.com/osc\\033\\\\burada\\033]8;;\\033\\\\ yaz\\n'"]
        };
        for l in lines {
            run(d, l)?;
        }
        line(d, "^burada yaz")?;
        // Printed: nothing opened.
        let opened = d.call("events", json!({}))?;
        assert!(
            !opened.as_array().is_some_and(|e| e
                .iter()
                .any(|e| e["seq"].as_u64() > Some(printed) && e["name"] == "open_link")),
            "a link opened by itself"
        );

        // A plain click on it: nothing (xterm.js calls the link at once, in the mouseup), with
        // the hint on how it follows.
        click_link(d, "bak:", "bak: (bkz. https://".len() + 3, false)?;
        let plain = in_term(
            d,
            "return [document.querySelector('#menu').hidden, window.faustianTerm.term.element.title, \
               /Mac/.test(navigator.userAgent)];",
        )?;
        let key = if plain[2] == true { "⌘" } else { "Ctrl" };
        assert_eq!(
            json!([plain[0], plain[1]]),
            json!([true, format!("Bağlantıyı aç ({key} + tıkla)")]),
            "a plain click opens no menu: {plain}"
        );

        // ⌘-click: the address, without the full stop and the bracket after it.
        click_link(d, "bak:", "bak: (bkz. https://".len() + 3, true)?;
        let menu = link_menu(d)?;
        assert_eq!(
            menu,
            json!([
                "https://example.com/yol?a=1",
                ["Tarayıcıda aç", "Adresi kopyala"],
                true
            ])
        );
        look(d, &dir, "term-14-link-menu.png", true)?;
        in_term(
            d,
            "document.querySelector('#menu .it').dispatchEvent(new KeyboardEvent('keydown', \
               { key: 'Escape', bubbles: true, cancelable: true })); return true;",
        )?;
        let closed = in_term(
            d,
            "return [document.querySelector('#menu').hidden, \
               document.activeElement === document.querySelector('.xterm-helper-textarea')];",
        )?;
        assert_eq!(
            closed,
            json!([true, true]),
            "Escape closes it, back to the terminal"
        );

        // An OSC 8 link: its address, from the words it is on; "Tarayıcıda aç" asks the window.
        click_link(d, "burada", 2, true)?;
        let menu = link_menu(d)?;
        assert_eq!(menu[0], "https://example.com/osc", "{menu}");
        let after = d.last_seq()?;
        in_term(
            d,
            "[...document.querySelectorAll('#menu .it')].find((e) => e.textContent === 'Tarayıcıda aç').click(); return true;",
        )?;
        let open = d.call(
            "wait_for",
            json!({"cond": {"event": "open_link", "after": after}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(
            open["event"]["data"],
            json!({"url": "https://example.com/osc", "opened": false, "from": "term"}),
            "the window opens it (not under the driver)"
        );
        assert_eq!(
            in_term(d, "return document.querySelector('#menu').hidden;")?,
            true
        );

        // An OSC 8 link to anything but a web address: no menu.
        let none = in_term(
            d,
            "const h = window.faustianTerm.term.options.linkHandler; \
             const held = { clientX: 20, clientY: 20, metaKey: true, ctrlKey: true }; \
             h.activate(new MouseEvent('click', held), 'file:///etc/passwd'); \
             h.activate(new MouseEvent('click', held), 'javascript:alert(1)'); \
             return document.querySelector('#menu').hidden;",
        )?;
        assert_eq!(none, true, "a file link opens no menu");
        Ok(())
    });
}

/// The search's count, once it says `want`.
fn found(d: &Driven, want: &str) -> Result<(), String> {
    let until = format!(
        "const n = document.querySelector('#find-n').textContent; return n === {} ? n : null;",
        json!(want)
    );
    d.call(
        "island.wait_for",
        json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
    )
    .map_err(|e| {
        let n =
            in_term(d, "return document.querySelector('#find-n').textContent;").unwrap_or_default();
        format!("waiting for the search to say {want:?}: {e}; it says {n}")
    })?;
    Ok(())
}

/// A key in the search box (keydown, as a browser sends it).
fn find_key(d: &Driven, key: &str, shift: bool) -> Result<(), String> {
    in_term(
        d,
        &format!(
            "document.querySelector('#find-q').dispatchEvent(new KeyboardEvent('keydown', \
               {{ key: {}, shiftKey: {shift}, bubbles: true, cancelable: true }})); return true;",
            json!(key)
        ),
    )?;
    Ok(())
}

/// The text of the row where the selection (the match shown) starts.
const PICKED_JS: &str = "const t = window.faustianTerm.term; const p = t.getSelectionPosition(); \
     return p ? [t.getSelection(), t.buffer.active.getLine(p.start.y).translateToString(true)] : null;";

/// ⌘F searches the terminal and its scrollback as v2's log view searches (plain text with case
/// ignored, or /a regular expression/, in its words): the newest match first, Enter to the one
/// above, Shift+Enter to the one below, round; "Eşleşen satır yok." when none; Escape gives the
/// keyboard back. A full scrollback of long lines is searched in well under a frame's worth of
/// time per thousand lines, so searching does not hold up the terminal.
#[test]
fn the_terminal_and_its_scrollback_are_searched_with_cmd_f() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        // 6000 long lines (more than the 5000 rows the scrollback keeps); every 500th from 2000
        // on has a needle, so 8 stay in the buffer. Each is as long as the terminal is wide but
        // a little (`satir 05500 IGNE-5500 ` and the pad), so none wraps onto a second row at
        // whatever width the screen gives the window: a wrapped line takes two of the 5000.
        let cols = in_term(d, "return window.faustianTerm.term.cols;")?
            .as_u64()
            .ok_or("no columns")?;
        let pad = cols.saturating_sub(30).max(1);
        // On Windows the same lines from PowerShell, at once (cmd.exe's `echo`, one line after
        // another, is too slow for them), from a file of the test's.
        let fill = if cfg!(windows) {
            let ps = s.dir.path().join("fill.ps1");
            std::fs::write(
                &ps,
                format!(
                    "$p = '0' * {pad}\r\n\
                     $out = foreach ($i in 0..5999) {{ \
                       $n = if ($i -ge 2000 -and $i % 500 -eq 0) {{ \"IGNE-$i\" }} else {{ 'saman' }}; \
                       'satir {{0:d5}} {{1}} {{2}}' -f $i, $n, $p }}\r\n\
                     [Console]::Out.Write(($out -join \"`r`n\") + \"`r`n\")\r\n\
                     'dolu-bitti'\r\n"
                ),
            )
            .map_err(|e| e.to_string())?;
            format!(
                r#"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe -NoProfile -ExecutionPolicy Bypass -File "{}""#,
                ps.display()
            )
        } else {
            format!(
                "pad=$(printf '%0{pad}d' 0); i=0; while [ $i -lt 6000 ]; do \
                   if [ $i -ge 2000 ] && [ $((i % 500)) -eq 0 ]; then n=IGNE-$i; else n=saman; fi; \
                   printf 'satir %05d %s %s\\n' $i $n $pad; i=$((i+1)); done; echo dolu-bitti"
            )
        };
        let t0 = std::time::Instant::now();
        run(d, &fill)?;
        last_line(d, "^dolu-bitti")?;
        eprintln!("the 6000 lines were read in {:?}", t0.elapsed());
        let rows = in_term(d, "return window.faustianTerm.term.buffer.active.length;")?;
        assert!(rows.as_u64() > Some(5000), "a full scrollback: {rows}");

        // The whole buffer, a match on every line, in a set time (the page's own clock): the
        // fastest of three, since a busy machine (other tests' apps beside this one, as in CI's
        // stress) only adds to the time the page measures.
        let timed = in_term(
            d,
            "let n = 0; const ms = []; for (let k = 0; k < 3; k++) { const t0 = performance.now(); \
               n = window.faustianTerm.search('satir'); ms.push(performance.now() - t0); } \
             return [n, ms];",
        )?;
        let n = timed[0].as_u64().unwrap_or(0);
        let ms = timed[1]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .fold(f64::MAX, f64::min);
        assert!(n >= 5000, "a match on each line: {timed}");
        assert!(
            ms < 300.0,
            "searching {n} lines took {ms} ms at best: {timed}"
        );

        // ⌘F (Ctrl+Shift+F on Windows and Linux) opens the search, its box has the keyboard.
        in_term(
            d,
            &format!(
                "document.querySelector('.xterm-helper-textarea').dispatchEvent(new KeyboardEvent('keydown', \
                   {{ {}, code: 'KeyF', bubbles: true, cancelable: true }})); return true;",
                on_os(
                    "key: 'f', metaKey: true",
                    "key: 'F', ctrlKey: true, shiftKey: true"
                )
            ),
        )?;
        let opened = in_term(
            d,
            "const q = document.querySelector('#find-q'); \
             return [document.querySelector('#find').hidden, document.activeElement === q, q.placeholder, \
                     document.querySelector('#find-down').title];",
        )?;
        assert_eq!(
            opened,
            json!([
                false,
                true,
                "Ara: metin ya da /düzenli ifade/",
                on_os("Sonraki eşleşme (⇧Enter)", "Sonraki eşleşme (Shift+Enter)")
            ])
        );
        in_term(
            d,
            "const q = document.querySelector('#find-q'); q.value = 'igne-'; \
             q.dispatchEvent(new InputEvent('input', { bubbles: true })); return true;",
        )?;
        // Case ignored; the newest first.
        found(d, "8/8 eşleşme")?;
        let picked = in_term(d, PICKED_JS)?;
        assert_eq!(picked[0], "IGNE-", "{picked}");
        assert!(
            picked[1].as_str().unwrap_or("").contains("IGNE-5500"),
            "{picked}"
        );
        // A test window stays hidden, where the page gets no animation frames, and xterm.js
        // draws its selection on one: the frame it asked for is run here (the vendored 6.0.0's
        // own selection service), so the picture shows the match as the user sees it.
        let drawn = in_term(
            d,
            "const s = window.faustianTerm.term._core._selectionService; \
             if (s._refreshAnimationFrame) { cancelAnimationFrame(s._refreshAnimationFrame); s._refresh(); } \
             return document.querySelector('.xterm-selection').children.length;",
        )?;
        assert!(drawn.as_u64() > Some(0), "the match is drawn: {drawn}");
        look(d, &dir, "term-15-find.png", true)?;
        // Enter: the one above; Shift+Enter: back; round from the newest to the oldest.
        find_key(d, "Enter", false)?;
        found(d, "7/8 eşleşme")?;
        assert!(
            in_term(d, PICKED_JS)?[1]
                .as_str()
                .unwrap_or("")
                .contains("IGNE-5000")
        );
        find_key(d, "Enter", true)?;
        found(d, "8/8 eşleşme")?;
        find_key(d, "Enter", true)?;
        found(d, "1/8 eşleşme")?;
        assert!(
            in_term(d, PICKED_JS)?[1]
                .as_str()
                .unwrap_or("")
                .contains("IGNE-2000")
        );

        // A regular expression; then nothing.
        for (q, want) in [
            ("/IGNE-[0-9]500/", "4/4 eşleşme"),
            ("yok-boyle-bir-sey", "Eşleşen satır yok."),
        ] {
            in_term(
                d,
                &format!(
                    "const q = document.querySelector('#find-q'); q.value = {}; \
                     q.dispatchEvent(new InputEvent('input', {{ bubbles: true }})); return true;",
                    json!(q)
                ),
            )?;
            found(d, want)?;
        }

        // Escape: closed, the keyboard back in the terminal.
        find_key(d, "Escape", false)?;
        let closed = in_term(
            d,
            "return [document.querySelector('#find').hidden, \
               document.activeElement === document.querySelector('.xterm-helper-textarea')];",
        )?;
        assert_eq!(closed, json!([true, true]));
        Ok(())
    });
}

/// Copy and paste as in v2's terminal: ⌘C and ⌘V reach the page through the app's Edit menu as
/// its copy and paste events; the copy event takes the terminal's selection, the paste event's
/// text is typed into the program. On Windows/Linux Ctrl+Shift+C copies and Ctrl+Shift+V
/// pastes, never sent to the program as ^C or ^V; Ctrl+C stays the program's. The events carry
/// their own data here, so the system clipboard is not touched.
#[test]
fn the_selection_is_copied_and_a_paste_is_typed_into_the_program() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        run(
            d,
            shell(
                "echo kopya-$((20+3))",
                "for /l %i in (23,1,23) do @echo kopya-%i",
            ),
        )?;
        line(d, "^kopya-23$")?;

        // The printed line selected, then the copy event ⌘C's menu item sends the page.
        let copied = in_term(
            d,
            "const t = window.faustianTerm.term; const b = t.buffer.active; let row = -1; \
             for (let y = 0; y < b.length; y++) \
               if (b.getLine(y).translateToString(true) === 'kopya-23') row = y; \
             t.select(0, row, 8); \
             const dt = new DataTransfer(); \
             const ev = new ClipboardEvent('copy', { clipboardData: dt, bubbles: true, cancelable: true }); \
             document.querySelector('.xterm-helper-textarea').dispatchEvent(ev); \
             return [dt.getData('text/plain'), ev.defaultPrevented];",
        )?;
        assert_eq!(copied, json!(["kopya-23", true]));

        // A paste is typed into the program as it is.
        let paste = shell(
            "echo yapis-$((40+2))",
            "for /l %i in (42,1,42) do @echo yapis-%i",
        );
        in_term(
            d,
            &format!(
                "const dt = new DataTransfer(); dt.setData('text/plain', {}); \
                 document.querySelector('.xterm-helper-textarea').dispatchEvent( \
                   new ClipboardEvent('paste', {{ clipboardData: dt, bubbles: true, cancelable: true }})); \
                 return true;",
                json!(paste)
            ),
        )?;
        in_term(d, &format!("{TYPE_JS} enter(); return true;"))?;
        line(d, "^yapis-42$")?;

        // The keys on Windows/Linux and on macOS.
        let keys = in_term(
            d,
            "const k = (code, shift, ctrl, mac) => window.faustianTerm.clipKey( \
               { type: 'keydown', code, shiftKey: shift, ctrlKey: ctrl, altKey: false, metaKey: false }, mac); \
             return [k('KeyC', true, true, false), k('KeyV', true, true, false), \
                     k('KeyC', false, true, false), k('KeyV', false, true, false), \
                     k('KeyC', true, true, true)];",
        )?;
        assert_eq!(keys, json!(["copy", "paste", null, null, null]));
        Ok(())
    });
}

/// Files dropped on the drawer are typed into the terminal by their paths, quoted as its shell
/// reads them (as v2's terminal does: a name with a space or a `'` in single quotes; by what it
/// runs, not by its tab's name, here renamed "pwsh"), and not run: the user presses Enter. A name with a line break is not typed at all (it would press
/// Enter). On Windows the host gives no paths, the page reads a drop itself.
#[test]
fn a_dropped_files_path_is_typed_quoted_and_not_run() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = s.dir.path().join("bırak");
    std::fs::create_dir_all(&dir).unwrap();
    let plain = dir.join("duz.txt");
    let odd = dir.join("bir dosya's.txt");
    for f in [&plain, &odd] {
        std::fs::write(f, "x").unwrap();
    }
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        plain_prompt(d)?;
        // The tab named "pwsh": the quoting is still for what it runs, sh.
        in_term(
            d,
            &format!(
                "{FIRST_TAB}.dispatchEvent(new MouseEvent('dblclick', {{ bubbles: true }})); return true;"
            ),
        )?;
        name_tab(d, "pwsh", "Enter")?;
        tab_names(d, json!([["pwsh", true]]))?;

        // A line break in the name: nothing is typed.
        let after = d.last_seq()?;
        let taken = d.call(
            "island.drop",
            json!({"island": "term", "x": 60, "y": 80,
                "paths": [format!("{}/satir\nsonu", dir.display())]}),
        )?;
        assert_eq!(taken["taken"], !cfg!(windows), "{taken}");
        if cfg!(windows) {
            return Ok(());
        }
        d.event("files_dropped", after)?;

        // Two files on a half typed line: their paths go on it, quoted, and nothing runs.
        in_term(
            d,
            &format!(
                "{TYPE_JS} text({}); return true;",
                json!("printf '<%s>\\n' ")
            ),
        )?;
        let after = d.last_seq()?;
        d.call(
            "island.drop",
            json!({"island": "term", "x": 60, "y": 80,
                "paths": [plain.display().to_string(), odd.display().to_string()]}),
        )?;
        let dropped = d.call(
            "wait_for",
            json!({"cond": {"event": "files_dropped", "after": after}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(dropped["event"]["data"]["island"], "term", "{dropped}");
        assert_eq!(dropped["event"]["data"]["count"], 2, "{dropped}");
        let typed = shows(d, "s.txt'")?;
        assert!(typed.contains("dosya'\\''s.txt'"), "quoted for sh: {typed}");
        assert!(
            !typed.lines().any(|l| l.starts_with('<')),
            "nothing ran before Enter: {typed}"
        );
        // Enter: the shell reads each path as one word, as it is.
        in_term(d, &format!("{TYPE_JS} enter(); return true;"))?;
        line(
            d,
            &format!("^<{}>$", regex_escape(&plain.display().to_string())),
        )?;
        line(
            d,
            &format!("^<{}>$", regex_escape(&odd.display().to_string())),
        )?;
        Ok(())
    });
}

/// `s` matched as it is in a regular expression.
fn regex_escape(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            let special = "\\^$.|?*+()[]{}/".contains(c);
            special.then_some('\\').into_iter().chain([c])
        })
        .collect()
}

/// Waits until the drawer's tabs are `want` ([name, shown] each).
fn tab_names(d: &Driven, want: Value) -> Result<(), String> {
    let until = format!(
        "const t = (() => {{ {TABS_JS} }})(); return JSON.stringify(t) === {} ? 1 : null;",
        json!(want.to_string())
    );
    d.call(
        "island.wait_for",
        json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
    )
    .map_err(|e| {
        let seen = in_term(d, TABS_JS).unwrap_or_default();
        format!("waiting for the tabs {want}: {e}; they are {seen}")
    })?;
    Ok(())
}

/// The rename field's name set to `name`, and `key` pressed in it.
fn name_tab(d: &Driven, name: &str, key: &str) -> Result<(), String> {
    in_term(
        d,
        &format!(
            "const f = document.querySelector('.dr-name'); f.value = {}; \
             f.dispatchEvent(new KeyboardEvent('keydown', {{ key: {}, bubbles: true, cancelable: true }})); \
             return true;",
            json!(name),
            json!(key)
        ),
    )?;
    Ok(())
}

/// The first tab: a double click, F2 or its menu's "Yeniden adlandır" opens the rename field.
const FIRST_TAB: &str = "document.querySelector('#tabs [role=tab][data-term]')";
/// The rename field: its name, whether it has the keyboard, what is selected, its label.
const FIELD_JS: &str = "const f = document.querySelector('.dr-name'); \
     return f ? [f.value, document.activeElement === f, f.selectionStart, f.selectionEnd, \
       f.getAttribute('aria-label')] : null;";

/// A tab is renamed as in v2's terminal (VS Code's): a double click, F2, or "Yeniden adlandır"
/// in its menu (a right click) puts a field with its name in its place; Enter names it (without
/// the spaces around), Escape leaves it as it was, an empty name gives back its first one. The
/// name is the hub's: the app opened again shows it. Another window, one that did not start the
/// hub, may neither read nor rename it (`proven_window_only`, plan/19 3d).
#[test]
fn a_tab_is_renamed_and_keeps_its_name_when_the_app_opens_again() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = opened_again(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        first_prompt(d)?;
        tab_names(d, json!([[SHELL_NAME, true]]))?;

        // A double click: the field, its name selected.
        in_term(
            d,
            &format!(
                "{FIRST_TAB}.dispatchEvent(new MouseEvent('dblclick', {{ bubbles: true }})); return true;"
            ),
        )?;
        assert_eq!(
            in_term(d, FIELD_JS)?,
            json!([
                SHELL_NAME,
                true,
                0,
                SHELL_NAME.len(),
                format!("{SHELL_NAME} terminalinin yeni adı")
            ])
        );
        name_tab(d, "  derleme  ", "Enter")?;
        tab_names(d, json!([["derleme", true]]))?;

        // F2, then Escape: as it was, the keyboard back on the tab.
        in_term(
            d,
            &format!(
                "{FIRST_TAB}.focus(); {FIRST_TAB}.dispatchEvent(new KeyboardEvent('keydown', \
                   {{ key: 'F2', bubbles: true, cancelable: true }})); return true;"
            ),
        )?;
        assert_eq!(in_term(d, FIELD_JS)?[0], "derleme");
        name_tab(d, "başka", "Escape")?;
        let back = in_term(
            d,
            "return [document.querySelector('.dr-name') === null, \
               document.activeElement.getAttribute('role'), document.activeElement.textContent];",
        )?;
        assert_eq!(back, json!([true, "tab", "derleme"]));
        tab_names(d, json!([["derleme", true]]))?;

        // Its menu: one item; an empty name gives back its first one.
        let menu = in_term(
            d,
            &format!(
                "{FIRST_TAB}.dispatchEvent(new MouseEvent('contextmenu', \
                   {{ bubbles: true, cancelable: true, clientX: 40, clientY: 20 }})); \
                 const m = document.getElementById('menu'); \
                 return [m.hidden, m.querySelector('h6').textContent, \
                   [...m.querySelectorAll('.it')].map((i) => i.textContent)];"
            ),
        )?;
        assert_eq!(menu, json!([false, "derleme", ["Yeniden adlandır"]]));
        in_term(
            d,
            "document.querySelector('#menu .it').click(); return true;",
        )?;
        assert_eq!(in_term(d, FIELD_JS)?[1], true, "the field has the keyboard");
        name_tab(d, "", "Enter")?;
        tab_names(d, json!([[SHELL_NAME, true]]))?;

        // Another window of the app (a `ui` connection that did not start the hub) may neither
        // read the tabs nor rename one: only the window that started the hub reaches its
        // terminals (plan/19-pencere-kaniti-tr.md §3, 3d). It is refused `proven_window_only`,
        // and this drawer's tab keeps its name.
        let t = in_term(d, "return window.faustianTerm.ids()[0];")?;
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut o = faustian_hub_client::HubOpts::new(
            faustian_hub_life::Root::new(s.home()),
            "faustian-app",
        );
        o.link.role = faustian_proto::Role::Ui;
        let other = rt
            .block_on(faustian_hub_client::HubClient::connect(o))
            .map_err(|e| e.to_string())?;
        for (op, args) in [
            ("term.list", json!({})),
            ("term.rename", json!({"term": t, "title": "öteki pencere"})),
        ] {
            match rt.block_on(other.call_raw(op, args)) {
                Err(faustian_link::LinkError::Hub {
                    detail: Some(d), ..
                }) if d.get("code") == Some(&json!("proven_window_only")) => {}
                said => return Err(format!("{op} by another window: {said:?}")),
            }
        }
        rt.block_on(other.close());
        tab_names(d, json!([[SHELL_NAME, true]]))?;

        // Named again, for the next app.
        in_term(
            d,
            &format!(
                "{FIRST_TAB}.dispatchEvent(new MouseEvent('dblclick', {{ bubbles: true }})); return true;"
            ),
        )?;
        name_tab(d, "derleme 2", "Enter")?;
        tab_names(d, json!([["derleme 2", true]]))?;
        Ok(())
    });
    driven_on_machine(&[], &s, &drv, None, &env, "quit", |d| {
        d.event("hub_ready", 0)?;
        open_drawer(d)?;
        tab_names(d, json!([["derleme 2", true]]))?;
        Ok(())
    });
}

/// m8yolw: a chat's agent runs commands itself (the stand-in's "run-term": `pnpm test`, then
/// `false`, then `sleep 30`, which does not end). The drawer has a tab for them, read-only and
/// busy while one runs; shown, it has each command under a `$` line and a failed one's exit,
/// its text area says it is read-only, and a band says why and what to do instead. What is
/// typed there goes nowhere: xterm.js gives nothing to send (the page and the app would drop
/// it besides, and the hub refuses it), and the screen stays as the agent left it.
#[test]
fn an_agents_commands_show_in_its_read_only_tab_and_keys_go_nowhere() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = quiet_shell(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let dir = std::env::var_os("FAUSTIAN_LOOK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| s.dir.path().join("look"));
    std::fs::create_dir_all(&dir).unwrap();
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        d.event("hub_ready", 0)?;
        d.event("ready", 0)?;
        new_chat(d)?;
        d.call(
            "island.wait_for",
            json!({"island": "chat", "until": "const i = document.getElementById('input'); \
                return i && i.getBoundingClientRect().height > 0 ? true : null;",
                "timeout_ms": WAIT_MS}),
        )?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "run-term"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        open_drawer(d)?;

        // Its tab: read-only, busy with its last command, which has not ended.
        let until = "const b = document.querySelector('#tabs [role=tab][data-read-only=true]'); \
             return b && b.querySelector('.dot.run') && b.textContent.includes('sleep 30') \
               ? b.textContent : null;";
        let tab = d
            .call(
                "island.wait_for",
                json!({"island": "term", "until": until, "timeout_ms": WAIT_MS}),
            )
            .map_err(|e| {
                let seen = in_term(d, TABS_JS).unwrap_or_default();
                format!("waiting for the agent's read-only tab: {e}; the tabs: {seen}")
            })?;
        let said = tab["text"].as_str().unwrap_or_default();
        assert!(
            said.ends_with(" · sleep 30, salt okunur, çalışıyor"),
            "{said:?}"
        );
        // Its chat's avatar, as the rail's: the initials of the chat's name, beside the lock.
        assert_eq!(
            in_term(
                d,
                "const b = document.querySelector('#tabs [role=tab][data-read-only=true]'); \
                 return [b.querySelector('.av').textContent, b.querySelector('.av').getAttribute('aria-hidden'), \
                   !!b.querySelector('svg.lock')];",
            )?,
            json!(["S1", "true", true])
        );
        in_term(
            d,
            "document.querySelector('#tabs [role=tab][data-read-only=true]').click(); return true;",
        )?;
        shows(d, "$ pnpm test")?;
        let text = shows(d, "[exit 1]")?;
        let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
        for want in ["$ pnpm test", "3 passed", "$ false", "boom", "[exit 1]"] {
            assert!(lines.contains(&want), "{want:?} in {lines:?}");
        }
        let ro = in_term(
            d,
            "const t = window.faustianTerm.term; return [t.textarea.getAttribute('aria-readonly'), \
               t.options.disableStdin, document.getElementById('ro').hidden, \
               document.getElementById('ro').getAttribute('role'), \
               document.getElementById('ro-text').textContent, \
               t._core.coreService.isCursorHidden];",
        )?;
        let band = format!(
            "Ajanın terminali · salt okunur. Komutları ajan kendisi çalıştırıyor; kendi işin için \
             yeni terminal aç ({}).",
            on_os("⌃⇧`", "Ctrl+Shift+`")
        );
        assert_eq!(ro, json!(["true", true, false, "note", band, true]));
        look(d, &dir, "term-20-agent.png", true)?;

        // Typed there: nothing goes out, nothing shows.
        in_term(
            d,
            &format!(
                "window.__sent = []; {TYPE_JS} text('echo yok'); key('x', 'KeyX', 88); enter(); return true;"
            ),
        )?;
        assert_eq!(in_term(d, "return window.__sent;")?, json!([]));
        let after = in_term(d, TEXT_JS)?;
        assert!(
            !after.as_str().unwrap_or_default().contains("yok"),
            "{after}"
        );
        Ok(())
    });
}

/// ehv13x: the app opened while another window still holds the hub's proven place (a restart
/// that starts the new app before the old one has gone) is let in unproven, and its drawer says
/// so. The moment that window goes, the hub says the place is free (`ui.free`); the app dials
/// again, once, and is the proven window: the window's band goes, and the drawer opens a
/// terminal, saying meanwhile neither that this window did not start the hub nor that the hub
/// was lost. The other window here is this test's connection with the hub's key; the app is
/// taken as the app by the hub's verifier (this build is not signed: `FAUSTIAN_TEST_GENUINE`).
#[test]
fn a_window_let_in_unproven_is_the_proven_one_once_the_place_is_free() {
    let s = Scratch::new();
    let drv = client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    let env = opened_again(&s);
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let key = faustian_link::auth::UiKey::new().unwrap();
    struct Reaped(std::process::Child);
    impl Drop for Reaped {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut hub = Reaped(
        s.program(
            env!("CARGO_BIN_EXE_faustian-app").as_ref(),
            &["--hubd", "--ui-key-stdin"],
            &env,
        )
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap(),
    );
    {
        use std::io::Write;
        let mut stdin = hub.0.stdin.take().expect("the hub's stdin");
        stdin.write_all(key.to_line().as_bytes()).unwrap();
    }
    s.hub_ready(std::time::Duration::from_secs(30));
    // The window that holds the place: proven by the hub's key.
    let rt = tokio::runtime::Runtime::new().unwrap();
    let mut o =
        faustian_hub_client::HubOpts::new(faustian_hub_life::Root::new(s.home()), "faustian-app");
    o.link.role = faustian_proto::Role::Ui;
    o.link.ui_key = Some(key);
    let holder = rt
        .block_on(faustian_hub_client::HubClient::connect(o))
        .unwrap();
    rt.block_on(holder.call_raw("term.list", json!({})))
        .expect("the key's window is the proven one");
    let mut holder = Some(holder);
    driven_on_machine(&[], &s, &drv, None, &env, "close", |d| {
        let ready = d.call(
            "wait_for",
            json!({"cond": {"event": "hub_ready"}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(ready["event"]["data"]["provenUi"], false, "{ready}");
        open_drawer(d)?;
        shows(
            d,
            "Bu pencere hub'ı başlatmadı; terminaller yalnız onu başlatan pencerede.",
        )?;

        // The window that held it goes.
        let t = d.last_seq()?;
        if let Some(h) = holder.take() {
            rt.block_on(h.close());
        }
        d.event("hub_rejoining", t)?;
        let back = d.call(
            "wait_for",
            json!({"cond": {"event": "hub_back", "after": t}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(back["event"]["data"]["provenUi"], true, "{back}");
        // Neither lost nor refused meanwhile.
        let said = d.call(
            "wait_for",
            json!({"cond": {"event": "hub_lost", "after": t}, "timeout_ms": 1}),
        );
        assert!(said.is_err(), "the hub was said lost: {said:?}");
        d.call(
            "wait_for",
            json!({"cond": {"test_id": "app.label.unproven", "exists": false},
                "timeout_ms": WAIT_MS}),
        )?;
        // The drawer has a terminal now, and its screen no longer says it was refused one.
        first_prompt(d)?;
        let text = in_term(d, TEXT_JS)?;
        assert!(
            !text.as_str().unwrap_or_default().contains("başlatmadı"),
            "{text}"
        );
        let state = in_term(d, "return document.getElementById('state').textContent;")?;
        assert_eq!(state, json!(""));
        Ok(())
    });
    drop(hub);
}
