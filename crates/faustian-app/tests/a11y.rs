//! What the chat page and the shell page say to a screen reader (h5mf9j), read through the test
//! driver from the app's hidden window, against the real hub and the stand-in agent.
//!
//! VoiceOver is not started and no other process reads the app: an outside reader needs the
//! Accessibility permission, and WebKit gives a page no way to ask for the role and name it
//! computed. So the tests read the tree the page declares: [`AX_JS`] walks the DOM and works
//! out each element's role and name by the rules a browser follows (an explicit `role`, else
//! the element's own; `aria-labelledby`, `aria-label`, a `<label>`, the content for the roles
//! named by it, `title`, `placeholder`), leaving out what is hidden. That is what WebKit hands
//! to VoiceOver if it follows those rules; what VoiceOver then speaks is not tested here.

#![cfg(all(target_os = "macos", feature = "automation", feature = "test-acp-stub"))]

mod common;
#[allow(dead_code)]
#[path = "keys/driven.rs"]
mod driven;

use driven::{Driven, WAIT_MS, driven, driven_in, driven_with, press};
use serde_json::{Value, json};

/// The page's declared accessibility tree: `nodes` in document order, each with its `depth`,
/// `role`, `name` (and where it is `from`), whether it is a Tab stop (`focusable`), its
/// `aria-live` (`live`), its states (`st`) and the names of what it `owns` (`aria-owns`); and `bad`, the Tab stops and widgets that have
/// no role or no name.
const AX_JS: &str = r#"
const hidden = (e) => e.getAttribute('aria-hidden') === 'true' || e.hidden || e.getClientRects().length === 0;
function roleOf(e) {
  const r = e.getAttribute('role'); if (r) return r.trim().split(/\s+/)[0];
  const t = e.tagName;
  if (t === 'BUTTON') return 'button';
  if (t === 'A') return e.hasAttribute('href') ? 'link' : null;
  if (t === 'TEXTAREA') return 'textbox';
  if (t === 'SELECT') return 'combobox';
  if (t === 'INPUT') { const y = (e.getAttribute('type') || 'text').toLowerCase(); return y === 'checkbox' ? 'checkbox' : y === 'radio' ? 'radio' : y === 'button' || y === 'submit' ? 'button' : y === 'search' ? 'searchbox' : 'textbox'; }
  if (/^H[1-6]$/.test(t)) return 'heading';
  if (t === 'MAIN') return 'main'; if (t === 'ASIDE') return 'complementary'; if (t === 'NAV') return 'navigation';
  if (t === 'SECTION') return (e.hasAttribute('aria-label') || e.hasAttribute('aria-labelledby')) ? 'region' : null;
  if (t === 'UL' || t === 'OL') return 'list'; if (t === 'LI') return 'listitem';
  if (t === 'IMG') return e.getAttribute('alt') === '' ? null : 'img';
  if (t === 'DIALOG') return 'dialog';
  return null;
}
function textOf(e) {
  let out = '';
  for (const n of e.childNodes) {
    if (n.nodeType === 3) out += n.nodeValue;
    else if (n.nodeType === 1) {
      if (n.getAttribute('aria-hidden') === 'true' || n.hidden) continue;
      if (n.hasAttribute('aria-label')) out += ' ' + n.getAttribute('aria-label') + ' ';
      else if (n.tagName === 'IMG') out += ' ' + (n.getAttribute('alt') || '') + ' ';
      else out += ' ' + textOf(n) + ' ';
    }
  }
  return out.replace(/\s+/g, ' ').trim();
}
const FROM_CONTENT = new Set(['button', 'link', 'option', 'radio', 'menuitem', 'menuitemradio', 'menuitemcheckbox', 'tab', 'switch', 'checkbox', 'heading']);
function nameOf(e, role) {
  const by = e.getAttribute('aria-labelledby');
  if (by) { const t = by.split(/\s+/).map((id) => document.getElementById(id)).filter(Boolean).map(textOf).join(' ').trim(); if (t) return [t, 'labelledby']; }
  const al = (e.getAttribute('aria-label') || '').trim(); if (al) return [al, 'aria-label'];
  if (['INPUT', 'TEXTAREA', 'SELECT'].includes(e.tagName)) {
    const l = e.labels && e.labels[0] ? textOf(e.labels[0]) : ''; if (l) return [l, 'label'];
  }
  if (e.tagName === 'IMG' && e.getAttribute('alt')) return [e.getAttribute('alt'), 'alt'];
  if (FROM_CONTENT.has(role)) { const t = textOf(e); if (t) return [t, 'content']; }
  const ti = (e.getAttribute('title') || '').trim(); if (ti) return [ti, 'title'];
  const ph = (e.getAttribute('placeholder') || '').trim(); if (ph) return [ph, 'placeholder'];
  return ['', ''];
}
const WIDGET = new Set(['button', 'link', 'option', 'radio', 'menuitem', 'menuitemradio', 'menuitemcheckbox', 'tab', 'switch', 'checkbox', 'textbox', 'searchbox', 'combobox']);
const nodes = [];
(function walk(e, depth) {
  if (e !== document.body && hidden(e)) return;
  const role = roleOf(e);
  const focusable = e.matches("a[href], button, input, select, textarea, [tabindex], [contenteditable]") && e.tabIndex >= 0 && !e.disabled && !e.hasAttribute('data-faustian-sentinel');
  const live = e.getAttribute('aria-live');
  let d = depth;
  if (role || focusable || live) {
    const [name, from] = nameOf(e, role);
    const st = {};
    for (const a of ['aria-checked', 'aria-selected', 'aria-expanded', 'aria-pressed', 'aria-modal', 'aria-haspopup', 'aria-keyshortcuts']) if (e.hasAttribute(a)) st[a.slice(5)] = e.getAttribute(a);
    const owns = (e.getAttribute('aria-owns') || '').split(/\s+/).filter(Boolean).map((id) => { const o = document.getElementById(id); return o ? nameOf(o, roleOf(o))[0] : null; });
    nodes.push({ depth, role, name, from, focusable, live, st, owns, el: e.tagName.toLowerCase() + (typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\s+/).join('.') : '') + (e.id ? '#' + e.id : '') });
    d = depth + 1;
  }
  for (const c of e.children) walk(c, d);
})(document.body, 0);
const bad = nodes.filter((n) => (n.focusable || WIDGET.has(n.role)) && (!n.name || !n.role));
return { nodes, bad };
"#;

/// The nodes of a tree with this role.
fn with_role<'a>(tree: &'a Value, role: &str) -> Vec<&'a Value> {
    tree["nodes"]
        .as_array()
        .map(|n| n.iter().filter(|n| n["role"] == role).collect())
        .unwrap_or_default()
}

/// The names of the nodes with this role.
fn names(tree: &Value, role: &str) -> Vec<String> {
    with_role(tree, role)
        .iter()
        .map(|n| n["name"].as_str().unwrap_or_default().to_string())
        .collect()
}

/// The node with this role whose name starts with `name`.
fn node<'a>(tree: &'a Value, role: &str, name: &str) -> &'a Value {
    with_role(tree, role)
        .into_iter()
        .find(|n| n["name"].as_str().is_some_and(|x| x.starts_with(name)))
        .unwrap_or_else(|| {
            panic!(
                "no {role} named {name:?}; the {role}s are {:?}",
                names(tree, role)
            )
        })
}

/// Every Tab stop and widget has a role and a name; the two regions that speak are there.
fn sound(tree: &Value, what: &str) {
    assert_eq!(tree["bad"], json!([]), "{what}: no role or no name");
    assert_eq!(with_role(tree, "status")[0]["live"], "polite", "{what}");
    assert_eq!(with_role(tree, "alert")[0]["live"], "assertive", "{what}");
}

/// Keeps every line a page's polite region says, from now on, in a hidden element of the
/// page: a line can be replaced by the next one before the test looks.
fn hear(d: &Driven, island: &str) -> Result<(), String> {
    d.call(
        "island.eval",
        json!({"island": island, "js": "if (document.getElementById('said')) return false; \
            const log = document.createElement('div'); log.id = 'said'; log.hidden = true; \
            document.body.appendChild(log); \
            const keep = (text) => { if (!text) return; const line = document.createElement('p'); \
              line.textContent = text; log.appendChild(line); }; \
            const live = document.getElementById('fa-live'); keep(live.textContent); \
            new MutationObserver((records) => { for (const r of records) \
              for (const n of r.addedNodes) keep(n.textContent); }) \
              .observe(live, { childList: true }); return true;"}),
    )?;
    Ok(())
}

/// The line with `want` in it that the page's polite region said since [`hear`], once there
/// is one.
fn said(d: &Driven, island: &str, want: &str) -> Result<String, String> {
    let waited = d.call(
        "island.wait_for",
        json!({"island": island, "selector": "#said", "text": want, "timeout_ms": WAIT_MS}),
    );
    let lines = d.call(
        "island.eval",
        json!({"island": island, "js": "return [...document.querySelectorAll('#said > p')].map((p) => p.textContent);"}),
    )?;
    // (A wait that ran out says what the page did say.)
    waited.map_err(|e| {
        format!("waiting for the {island} page to say {want:?}: {e}; it said {lines}")
    })?;
    lines
        .as_array()
        .and_then(|l| {
            l.iter()
                .rev()
                .filter_map(Value::as_str)
                .find(|l| l.contains(want))
        })
        .map(str::to_string)
        .ok_or(format!("{want:?} was said and is gone: {lines}"))
}

/// The chat page: the log, the messages and the composer have roles and names; a permission
/// request is a named group and is said in the polite region with its answers; the agent's
/// answer is said there when its turn is over.
#[test]
fn the_chat_page_says_what_a_screen_reader_needs() {
    driven(|d| {
        d.start_chat()?;
        hear(d, "chat")?;
        // The page speaks the system's language (Turkish or English).
        let tr = d.chat("return window.STR.lang;")? == "tr";
        let word = |tr_word: &'static str, en: &'static str| if tr { tr_word } else { en };

        let tree = d.chat(AX_JS)?;
        sound(&tree, "an empty chat");
        let log = node(&tree, "log", word("Sohbet", "Conversation"));
        // Not live itself: v2 draws a message anew with every piece the agent writes.
        assert_eq!(log["live"], "off", "{log}");
        let composer = node(&tree, "textbox", word("Mesaj", "Message"));
        assert_eq!(composer["focusable"], true, "{composer}");

        // A permission request.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "permission please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "button[data-act=\"decide\"]")?;
        // The card is named by what it wants (design/'s head: the stand-in asks to edit a file).
        let wants = word("Dosya düzenlemek istiyor", "Wants to edit a file");
        let line = said(d, "chat", wants)?;
        let tree = d.chat(AX_JS)?;
        sound(&tree, "a chat that asks for permission");
        let answers = names(&tree, "button");
        let card = with_role(&tree, "group")
            .into_iter()
            .find(|n| {
                n["name"]
                    .as_str()
                    .is_some_and(|x| x.ends_with(&format!(": {wants}")))
            })
            .unwrap_or_else(|| panic!("the card is no named group: {:?}", names(&tree, "group")));
        assert!(
            line.starts_with(card["name"].as_str().unwrap()),
            "the request was not said as it is named: {line:?}"
        );
        // Each answer's words (its key letter, `.fa-key`, is a shortcut, not a word to say).
        let options: Vec<String> = d
            .chat(
                "return [...document.querySelectorAll('button[data-act=\"decide\"]')].map((b) => \
                 [...b.childNodes].filter((n) => !(n.classList && n.classList.contains('fa-key'))) \
                   .map((n) => n.textContent).join(''));",
            )?
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|o| o.as_str().unwrap_or_default().to_string())
            .collect();
        for option in &options {
            assert!(
                answers.iter().any(|a| a == option),
                "{option} is no named button"
            );
        }
        assert!(
            line.ends_with(&format!(". {}", options.join(", "))),
            "the answers were not said as they are named: {line:?}"
        );
        // The user's message is an article named by who wrote it.
        node(&tree, "article", word("Sen", "You"));
        // The card's box of what is asked opens from the keyboard: its label is a button.
        let details = word("Adım ayrıntısı", "Step details");
        let toggle = node(&tree, "button", details);
        assert!(
            toggle["focusable"] == true && toggle["st"]["expanded"] == "false",
            "{toggle}"
        );
        d.chat(
            "document.querySelector('.io > .row > .lab[role=\"button\"]').focus(); return true;",
        )?;
        assert_eq!(d.chat(&press("Enter", "Enter", ""))?, true);
        let tree = d.chat(AX_JS)?;
        assert_eq!(node(&tree, "button", details)["st"]["expanded"], "true");
        assert_eq!(
            d.chat("return document.querySelector('.io').classList.contains('open');")?,
            true
        );
        // The box itself is no button: what it holds stays text a reader can read.
        assert_eq!(
            d.chat("return document.querySelector('.io').getAttribute('role');")?,
            Value::Null
        );

        // Answered: the agent's answer is said when its turn is over, and is an article.
        d.chat("document.querySelector('button[data-act=\"decide\"][data-option=\"allow\"]').click(); return true;")?;
        // (A line said just before it may come with it once more.)
        let line = said(d, "chat", "echo: permission please")?;
        assert!(
            line.contains(word("Ajan: echo: permission", "Agent: echo: permission")),
            "the answer was not said as the agent's: {line:?}"
        );
        d.there("chat", "#go[data-act=\"send\"]")?;
        let tree = d.chat(AX_JS)?;
        sound(&tree, "a chat with an answer");
        assert_eq!(
            names(&tree, "article").len(),
            2,
            "{:?}",
            names(&tree, "article")
        );
        node(&tree, "article", word("Ajan", "Agent"));
        Ok(())
    });
}

/// The shell page: v2's whole-page live region is off; the columns, the list, its rows, the
/// search box, a row's menu and the new agent dialog have roles and names; a chat that is not
/// the shown one is announced when it asks for permission and when it stops working.
#[test]
fn the_shell_page_says_what_a_screen_reader_needs() {
    driven(|d| {
        d.start_chat()?;
        let tree = d.shell(AX_JS)?;
        sound(&tree, "the shell with a chat");
        // v2 marks the whole page as a live region and draws it anew on every state.
        assert_eq!(with_role(&tree, "main")[0]["live"], "off");
        node(&tree, "complementary", "Sohbetler");
        node(&tree, "region", "Sohbet");
        // The context panel, while the page shows it (the app may hide it): a named landmark
        // with design/'s sections under their headings, no tabs.
        let panel = d.shell(
            "const p = document.querySelector('#root aside.panel.ctxp'); \
             return !!p && p.getClientRects().length > 0;",
        )? == true;
        if panel {
            node(&tree, "complementary", "Bağlam");
            node(&tree, "heading", "Değişen dosyalar");
        }
        assert_eq!(
            with_role(&tree, "tab").len(),
            0,
            "{:?}",
            names(&tree, "tab")
        );
        node(&tree, "listbox", "Açık sohbetler");
        // The list's heading ("Bugün", or "Çalışıyor · 1" while the new chat starts) is a
        // group that owns the rows under it.
        let owns_chat = |g: &&&Value| {
            g["owns"].as_array().is_some_and(|o| {
                o.iter()
                    .any(|n| n.as_str().is_some_and(|n| n.starts_with("S1, Sohbet 1, ")))
            })
        };
        let groups = with_role(&tree, "group");
        let group = groups
            .iter()
            .find(owns_chat)
            .unwrap_or_else(|| panic!("no group owns the chat's row: {groups:?}"));
        assert!(
            group["name"]
                .as_str()
                .is_some_and(|n| n.chars().count() >= 5),
            "the group has no name: {group}"
        );
        // Named by what it searches, not by its key hint ("⌘⌥J").
        let search = node(&tree, "textbox", "Sohbetlerde ara");
        assert_eq!(search["st"]["keyshortcuts"], "Meta+Alt+J", "{search}");
        // A row: what it shows, in its order, its avatar's letters first (WCAG 2.5.3, label in
        // name; mciqm9); it is the shown one.
        let row = node(&tree, "option", "S1, Sohbet 1, ");
        assert_eq!(row["st"]["selected"], "true", "{row}");
        assert_eq!(row["st"]["haspopup"], "menu", "{row}");
        // A key hint is not part of a button's name.
        let new = with_role(&tree, "button")
            .into_iter()
            .find(|n| n["name"] == "+ Yeni ajan")
            .unwrap_or_else(|| panic!("{:?}", names(&tree, "button")));
        assert_eq!(new["st"]["keyshortcuts"], "Meta+N", "{new}");

        // A row's menu.
        d.shell("document.querySelector('#root .inbox .list > .it').focus(); return true;")?;
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        let tree = d.shell(AX_JS)?;
        sound(&tree, "a row's menu");
        node(&tree, "menu", "Sohbet menüsü");
        assert!(!names(&tree, "menuitem").is_empty());
        d.shell(&press("Escape", "Escape", ""))?;

        // The new agent dialog.
        d.new_agent()?;
        d.there("shell", "textarea.txt")?;
        let tree = d.shell(AX_JS)?;
        sound(&tree, "the new agent dialog");
        let dialog = node(&tree, "dialog", "Yeni ajan");
        assert_eq!(dialog["st"]["modal"], "true", "{dialog}");
        node(&tree, "textbox", "Görev");
        // The project and the fields that open a list: each named by its label and what it
        // uses (and "otomatik" where Faustian picked it), and saying it opens a list.
        for name in [
            "Proje Ev klasörü",
            "Araç Claude Code otomatik",
            "Hesap claude otomatik",
            "Kip Her şeyi sor",
        ] {
            let b = node(&tree, "button", name);
            assert!(
                b["st"]["haspopup"] == "listbox" && b["st"]["expanded"] == "false",
                "{b}"
            );
        }
        node(&tree, "radiogroup", "Çalıştığı yer");
        node(&tree, "radio", "Bu bilgisayarda");
        // The folder is no git repository's, so no new worktree can be made in it: its cards
        // ("Worktree") are not drawn, so a screen reader does not offer them either.
        assert!(
            !names(&tree, "radiogroup").contains(&"Worktree".to_string()),
            "{:?}",
            names(&tree, "radiogroup")
        );
        // A list open: a listbox named by its field, its choices options.
        d.shell("document.querySelector('.na-modal .fld-mode button.sel').click(); return true;")?;
        let open = d.shell(AX_JS)?;
        node(&open, "listbox", "Kip");
        // (The modes are two: the hub starts in "Her şeyi sor" and "Önce plan" only. The rail's
        // row is an option too, named first with its avatar's letters.)
        let modes: Vec<String> = names(&open, "option")
            .into_iter()
            .filter(|n| !n.starts_with("S1, Sohbet "))
            .collect();
        assert_eq!(modes, ["Her şeyi sor", "Önce plan"]);
        let picked = with_role(&open, "option")
            .into_iter()
            .find(|n| n["name"] == "Her şeyi sor")
            .unwrap();
        assert_eq!(picked["st"]["selected"], "true", "{picked}");
        d.shell("document.querySelector('.na-modal .fld-mode button.sel').click(); return true;")?;
        // The "Ekip" switch: named by its label, off at first; the sentence beside it says what
        // it does.
        let team = node(&tree, "switch", "Ekip");
        assert_eq!(team["name"], "Ekip", "{team}");
        assert_eq!(team["st"]["checked"], "false", "{team}");
        let hint = d.shell(
            "const s = document.querySelector('.na-modal .team [role=switch]'); \
             const d = document.getElementById(s.getAttribute('aria-describedby')); \
             return d ? d.textContent : null;",
        )?;
        assert!(
            hint.as_str()
                .is_some_and(|t| t.starts_with("Açıkken bu ajan ekipteki bütün ajanlarla")),
            "{hint}"
        );
        let start = node(&tree, "button", "Başlat");
        assert_eq!(start["name"], "Başlat", "{start}");
        assert_eq!(start["st"]["keyshortcuts"], "Meta+Enter", "{start}");

        // A second chat, started from the dialog: it is the one shown now.
        let t = d.last_seq()?;
        d.shell(
            "const ta = document.querySelector('textarea.txt'); ta.value = 'ikinci'; \
             ta.dispatchEvent(new Event('input', { bubbles: true })); \
             ta.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', \
               metaKey: true, bubbles: true, cancelable: true })); return true;",
        )?;
        d.event("chat_ready", t)?;
        d.call(
            "island.wait_for",
            json!({"island": "chat", "selector": "#log", "text": "echo: ikinci", "timeout_ms": WAIT_MS}),
        )?;
        d.there("shell", "#root .inbox .list > .it ~ .it")?;
        // Its turn is over in its page and in the list: v2 has nothing more to draw.
        d.there("chat", "#go[data-act=\"send\"]")?;
        d.there("shell", "#root .inbox .list > .it.on .l3:not(:has(.dot))")?;
        // What the first chat does meanwhile. The stand-in agent cannot be made to act in a
        // chat that is not shown, so the test draws that chat's row as v2 draws it for each
        // state; the page reads each one right after it is drawn.
        hear(d, "shell")?;
        const ROW: &str = "const row = [...document.querySelectorAll('#root .inbox .list > .it')]\
             .find((r) => r.querySelector('.nm').textContent === 'Sohbet 1'); \
             if (row.classList.contains('on')) throw new Error('Sohbet 1 is the shown chat'); \
             const l3 = row.querySelector('.l3'); \
             const run = '<span class=\"dot run\"></span>Düşünüyor';";
        // The row says `then` after it said "run". v2 may draw the list anew at any moment (a
        // late state from the hub) and take "run" away before the next state is drawn: then
        // "run" is drawn again, until the page has read the two in a row.
        let after_run = |then: &str| -> Result<(), String> {
            d.shell(&format!("{ROW} l3.innerHTML = run; return true;"))?;
            for _ in 0..100 {
                let drawn = d.shell(&format!(
                    "{ROW} if (!l3.querySelector('.dot.run')) {{ l3.innerHTML = run; return false; }} \
                     l3.innerHTML = {}; return true;",
                    json!(then)
                ))?;
                if drawn == true {
                    return Ok(());
                }
            }
            Err("v2 kept drawing the list anew".into())
        };
        after_run("<span class=\"dot wait\"></span>İzin: dosya yaz")?;
        let line = said(d, "shell", "izin istiyor")?;
        assert_eq!(line, "Sohbet 1 izin istiyor: dosya yaz");
        after_run("✓ Bitti")?;
        // (Lines of chats that stop are held back to one in five seconds, the names together.)
        let line = said(d, "shell", "Sohbet 1: Bitti")?;
        assert!(line.ends_with("Sohbet 1: Bitti"), "{line:?}");
        Ok(())
    });
}

/// A row v2 keeps as it is while it draws the list anew (ajanlar.js `railRows`; the page reads
/// again only the rows a change touched) is named anew when what it shows changes in place: its
/// text as it is (`characterData`) and a part put in anew. Moved under another heading, that
/// heading's group owns it, and its name is still its own (nothing of the heading is in it).
#[test]
fn a_kept_rows_name_follows_what_it_shows() {
    driven(|d| {
        d.start_chat()?;
        d.there("shell", "#root .inbox .list > .it.on .l3:not(:has(.dot))")?;
        const ROW: &str = "const list = document.querySelector('#root .inbox .list'); \
             const rows = [...list.querySelectorAll(':scope > .it')];";
        // Makes the row of Sohbet 1 (named "Yeni ad" once changed) as `edit` (script on `row`)
        // says, and reads it once the page did. v2 may draw the list anew meanwhile (a late
        // state from the hub) and put the row back as it was: then it is changed again, so each
        // edit holds the ones before it.
        let changed = |edit: &str| -> Result<Value, String> {
            let find = "rows.find((r) => ['Sohbet 1', 'Yeni ad'].includes(r.querySelector('.nm').textContent))";
            for _ in 0..100 {
                let done = d.shell(&format!(
                    "{ROW} const row = {find}; if (!row) return false; {edit} return true;"
                ))?;
                if done != true {
                    continue;
                }
                let read = d.shell(&format!(
                    "{ROW} const row = {find}; \
                     if (!row || row.querySelector('.nm').textContent !== 'Yeni ad') return null; \
                     const owner = [...list.querySelectorAll(':scope > .grp')].find((g) => (g.getAttribute('aria-owns') || '').split(' ').includes(row.id)); \
                     return {{ name: row.getAttribute('aria-label'), group: owner ? owner.getAttribute('aria-label') : null }};"
                ))?;
                if !read.is_null() {
                    return Ok(read);
                }
            }
            Err(format!("v2 kept drawing the list anew ({edit})"))
        };
        // Its name's text changed as it is, in the same text node.
        const NAME: &str = "row.querySelector('.nm').firstChild.data = 'Yeni ad';";
        let read = changed(NAME)?;
        assert!(
            read["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("S1, Yeni ad, ")),
            "{read}"
        );
        // A part of it put in anew: its state line.
        const LINE: &str = "row.querySelector('.l3').textContent = 'Başka bir satır';";
        let read = changed(&format!("{NAME} {LINE}"))?;
        assert!(
            read["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("S1, Yeni ad, ") && n.contains("Başka bir satır")),
            "{read}"
        );
        // Under another heading: that heading's group owns it; its name stays its own.
        let read = changed(&format!(
            "{NAME} {LINE} const g = document.createElement('div'); g.className = 'grp'; \
             g.textContent = 'Başka grup'; list.append(g, row);"
        ))?;
        assert_eq!(read["group"], "Başka grup", "{read}");
        assert!(
            read["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("S1, Yeni ad, ")
                    && n.contains("Başka bir satır")
                    && !n.contains("Başka grup")),
            "{read}"
        );
        Ok(())
    });
}

/// The history view: its columns, its list and a chat's card, the day as a group, the period
/// and the account filter as groups of choices and the search box have roles and names.
#[test]
fn the_history_view_says_what_a_screen_reader_needs() {
    driven(|d| {
        d.open_history()?;
        let tree = d.shell(AX_JS)?;
        sound(&tree, "the history");
        node(&tree, "complementary", "Geçmiş sohbetler");
        node(&tree, "region", "Geçmiş ve istatistik");
        node(&tree, "complementary", "Seçili sohbet");
        let search = node(&tree, "textbox", "Eski sohbetlerde ara");
        assert_eq!(search["name"], "Eski sohbetlerde ara", "{search}");
        node(&tree, "listbox", "Eski sohbetler");
        // The card: the chat's first words, its name, the time; under the day it was closed.
        let card = node(&tree, "option", "merhaba gecmis, Sohbet 1");
        assert_eq!(card["focusable"], true, "{card}");
        let day = with_role(&tree, "group")
            .into_iter()
            .find(|g| {
                g["owns"]
                    .as_array()
                    .is_some_and(|o| o.contains(&card["name"]))
            })
            .unwrap_or_else(|| panic!("no day owns the card: {:?}", names(&tree, "group")));
        assert_eq!(day["name"], "Bugün", "{day}");
        // The period and the account filter.
        node(&tree, "radiogroup", "Dönem");
        node(&tree, "radiogroup", "Hesap");
        let radios = with_role(&tree, "radio");
        assert!(radios.len() >= 5, "{:?}", names(&tree, "radio"));
        assert!(radios.iter().all(|r| r["focusable"] == true), "{radios:?}");
        node(&tree, "button", "Sohbetlere dön");

        // Picked: the way to open it again is a named button.
        d.shell("document.querySelector('#root .hs-list .items > .hc').click(); return true;")?;
        d.there("shell", "#root .hs-rp .acts button.primary")?;
        let tree = d.shell(AX_JS)?;
        sound(&tree, "the history with a chat picked");
        node(&tree, "button", "Kaldığı yerden devam et");
        assert_eq!(
            node(&tree, "option", "merhaba gecmis, Sohbet 1")["st"]["selected"],
            "true"
        );
        Ok(())
    });
}

/// The chat page's newer parts: a plan and the queue are lists, a sub-agent's head is the
/// button that opens its box, the buttons that open a menu say so,
/// the menu and its rows have roles, names and their state, and "Kopyalandı" is said.
#[test]
fn the_chat_pages_newer_parts_say_what_a_screen_reader_needs() {
    driven(|d| {
        d.start_chat()?;
        hear(d, "chat")?;
        let tr = d.chat("return window.STR.lang;")? == "tr";
        let word = |tr_word: &'static str, en: &'static str| if tr { tr_word } else { en };
        let ask = |text: &str| -> Result<(), String> {
            d.call("island.type", json!({"selector": "#input", "text": text}))?;
            d.call("island.click", json!({"selector": "#go"}))?;
            d.call(
                "island.wait_for",
                json!({"selector": "#log", "text": format!("echo: {text}"), "timeout_ms": WAIT_MS}),
            )?;
            d.there("chat", "#go[data-act=\"send\"]")?;
            Ok(())
        };
        ask("commands? usage?")?;
        ask("make-plan")?;
        ask("run-tools")?;
        ask("run-subagent")?;
        let tree = d.chat(AX_JS)?;
        sound(&tree, "a chat with a plan, tools and a sub-agent");
        // The plan: a list whose steps say whether they are done.
        node(&tree, "list", "Plan");
        let steps = names(&tree, "listitem");
        assert!(
            steps.contains(&format!("Read the code, {}", word("tamamlandı", "done")))
                && steps.contains(&format!("Change it, {}", word("bekliyor", "to do"))),
            "{steps:?}"
        );
        // A sub-agent's head line is the button that opens its box.
        let sub = node(
            &tree,
            "button",
            word("Alt ajan, Find the start", "Subagent, Find the start"),
        );
        assert!(
            sub["focusable"] == true && sub["st"]["expanded"] == "false",
            "{sub}"
        );
        // A change's lines: a sign in the line number column (generated content, so the line's
        // text stays as v2 wrote it, its number first: line 2, where the agent said the edit
        // is), with a word for a reader where the engine has alternative text for generated
        // content; added and removed no longer differ by colour only.
        let lines = d.chat(
            "return [...document.querySelectorAll('#log .diff .l.a, #log .diff .l.d')].map((l) => \
               [l.classList.contains('a') ? 'a' : 'd', \
                getComputedStyle(l.querySelector(':scope > .ln'), '::before').content, \
                l.textContent]).concat([[CSS.supports('content', '\"a\" / \"b\"')]]);",
        )?;
        let alt = lines[2][0] == true;
        let sign = |mark: &str, tr_word: &'static str, en: &'static str| {
            if alt {
                format!("\"{mark}\" / \"{}\"", word(tr_word, en))
            } else {
                format!("\"{mark}\"")
            }
        };
        assert_eq!(
            lines,
            json!([
                ["d", sign("−", "silindi", "removed"), "2old"],
                ["a", sign("+", "eklendi", "added"), "2new"],
                [alt],
            ]),
            "a change's lines are not marked"
        );
        // The buttons that open a menu say so; the model's says what it is.
        // (The work mode's words are the skin's, Turkish in both languages.)
        for name in [
            word("Komutlar", "Commands"),
            "Kip",
            word("Ayarlar: ", "Settings: "),
        ] {
            let b = node(&tree, "button", name);
            assert!(
                b["st"]["haspopup"] == "menu" && b["st"]["expanded"] == "false",
                "{b}"
            );
        }

        // The model's menu: a named menu of choices, the one that is set says so.
        d.chat("const b = document.querySelector('button[data-act=\"settings\"]'); b.focus(); b.click(); return true;")?;
        let tree = d.chat(AX_JS)?;
        sound(&tree, "the chat with a menu open");
        node(&tree, "menu", word("Ayarlar: ", "Settings: "));
        let choices = with_role(&tree, "menuitemradio");
        assert!(choices.len() >= 2, "{:?}", names(&tree, "menuitemradio"));
        assert_eq!(
            choices
                .iter()
                .filter(|c| c["st"]["checked"] == "true")
                .count(),
            1,
            "{choices:?}"
        );
        assert_eq!(
            node(&tree, "button", word("Ayarlar: ", "Settings: "))["st"]["expanded"],
            "true"
        );
        d.chat(&press("Escape", "Escape", ""))?;
        // The commands' menu: plain menu items, each with what it does.
        d.chat("const b = document.querySelector('button[data-act=\"commands\"]'); b.focus(); b.click(); return true;")?;
        let tree = d.chat(AX_JS)?;
        sound(&tree, "the chat with the commands open");
        node(&tree, "menuitem", "/review, Review the changes");
        d.chat(&press("Escape", "Escape", ""))?;

        // A copy button is seen when it has focus, not only under the pointer (read without
        // v2's fade, which a hidden page does not play); pressed (a click is the browser's Enter
        // on a focused button), "Kopyalandı" is said.
        let seen = d.chat(
            "const b = document.querySelector('#log .user button.copy'); \
             b.style.transition = 'none'; const rest = getComputedStyle(b).opacity; b.focus(); \
             const focused = getComputedStyle(b).opacity; b.blur(); b.style.transition = ''; \
             return [rest, focused];",
        )?;
        assert_eq!(seen, json!(["0", "1"]), "a focused copy button is not seen");
        d.chat("const b = document.querySelector('#log .user button.copy'); b.focus(); b.click(); return true;")?;
        said(d, "chat", word("Kopyalandı", "Copied"))?;

        // A message sent while the agent works waits in the queue, a list.
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "slow please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "slow line 3", "timeout_ms": WAIT_MS}),
        )?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "sirada bekle"}),
        )?;
        d.chat("document.getElementById('input').focus(); return true;")?;
        assert_eq!(d.chat(&press("Enter", "Enter", ""))?, true);
        d.call(
            "island.wait_for",
            json!({"selector": "#queue", "text": "sirada bekle", "timeout_ms": WAIT_MS}),
        )?;
        let tree = d.chat(AX_JS)?;
        sound(&tree, "a chat with a queued message");
        node(&tree, "list", word("Sıradaki mesajlar", "Queued messages"));
        // The turn is stopped so the app can close.
        d.call("island.click", json!({"selector": "#go"}))?;
        Ok(())
    });
}

/// What shows that an element has focus, for every Tab stop of the page and the rows that take
/// focus by script: `outline (…)`, `default ring` (the engine's, no rule took it away),
/// `box-shadow`, `colour change only`, `its container only` (a `:focus-within` look of an
/// ancestor) or `NONE`. Read from the style rules, with their specificity and order: a page in
/// a window without the keyboard matches no `:focus` rule, so the computed style cannot say.
const RING_JS: &str = r#"
// For every Tab stop (and the menu's rows): what shows that it has focus, read from the style
// rules (a page in a window without the keyboard matches no :focus rule, so it cannot be
// read from the computed style).
const STOPS = 'a[href], button, input, select, textarea, [tabindex], [contenteditable]';
const stops = [...document.querySelectorAll(STOPS)].filter((e) => !e.disabled && (e.tabIndex >= 0 || e.matches('#menu .it, [role="option"], [role="tab"], [role="menuitem"]')) && e.getClientRects().length && !e.hasAttribute('data-faustian-sentinel'));
const rules = [];
let order = 0;
const walk = (list) => { for (const r of list) { if (r.selectorText !== undefined) rules.push([r, order++]); else if (r.cssRules) { if (r.conditionText && /prefers-reduced-motion|max-width|print/.test(r.conditionText) && !matchMedia(r.conditionText).matches) continue; walk(r.cssRules); } } };
for (const sheet of [...document.styleSheets, ...(document.adoptedStyleSheets || [])]) { try { walk(sheet.cssRules); } catch (e) {} }
const FOCUS = /:focus(-visible|-within)?/g;
const parts = (text) => { const out = []; let depth = 0, cur = ''; for (const ch of text) { if (ch === '(') depth++; if (ch === ')') depth--; if (ch === ',' && depth === 0) { out.push(cur.trim()); cur = ''; } else cur += ch; } if (cur.trim()) out.push(cur.trim()); return out; };
const spec = (sel) => { const s = sel.replace(/:(is|where|not|has)\(/g, '('); const a = (s.match(/#[\w-]+/g) || []).length; const b = (s.match(/\.[\w-]+|\[[^\]]+\]|:(?!:)[\w-]+/g) || []).length; const c = (s.replace(/#[\w-]+|\.[\w-]+|\[[^\]]+\]|::?[\w-]+(\([^)]*\))?/g, ' ').match(/[a-zA-Z][\w-]*/g) || []).length; return a * 10000 + b * 100 + c; };
const name = (e) => e.tagName.toLowerCase() + (e.id && !/^fa-row/.test(e.id) ? '#' + e.id : '') + (typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\s+/).filter((c) => c !== 'on').join('.') : '') + (e.getAttribute('role') ? '[' + e.getAttribute('role') + ']' : '');
const DEAD = new Set(['none', 'unset', 'initial', 'revert', 'hidden']);
const out = new Map();
for (const el of stops) {
  // the declarations that hold while `el` has focus: [specificity, order, value, selector]
  let outline = null, shadow = null, container = null, change = null;
  const better = (cur, s, o) => !cur || s > cur[0] || (s === cur[0] && o > cur[1]);
  for (const [r, o] of rules) {
    const st = r.style;
    for (const sel of parts(r.selectorText)) {
      if (/::/.test(sel)) continue;
      const focus = FOCUS.test(sel); FOCUS.lastIndex = 0;
      const base = focus ? (sel.replace(FOCUS, '').trim() || '*') : sel;
      let self = false, anc = false;
      try { self = el.matches(base); anc = !self && /:focus-within/.test(sel) && !!el.closest(base); } catch (e) { continue; }
      if (!self && !anc) continue;
      const s = spec(sel);
      if (self) {
        // (A shorthand with a var() in it has no longhands to read: its text is read. An
        // outline with no line style in it is none: WebKit writes `outline: none` as "medium".)
        const said = /(?:^|;)\s*(all|outline(?:-style)?)\s*:\s*([^;]+)/.exec(st.cssText);
        if (said && better(outline, s, o)) outline = [s, o, said[1] === 'all' || !/\b(solid|dashed|dotted|double|auto|groove|ridge|inset|outset)\b/.test(said[2]) ? null : said[2].trim(), sel];
        if (focus && st.boxShadow && !DEAD.has(st.boxShadow)) shadow = sel;
        if (focus && /(?:^|;)\s*(background|background-color|border-color|border)\s*:\s*(?!none|unset|initial)/.test(st.cssText)) change = sel;
      } else if (anc && ((st.boxShadow && !DEAD.has(st.boxShadow)) || st.borderColor || (st.outlineStyle && !DEAD.has(st.outlineStyle)))) container = sel;
    }
  }
  const verdict = outline && outline[2] ? 'outline (' + outline[2] + ')' : !outline ? 'default ring' : shadow ? 'box-shadow' : change ? 'colour change only' : container ? 'its container only' : 'NONE';
  const key = name(el) + '|' + verdict;
  if (!out.has(key)) out.set(key, { el: name(el), verdict, by: (outline && outline[3]) || shadow || change || container || '', stop: el.tabIndex >= 0 });
}
return [...out.values()];
"#;

/// How the page fits its window: whether it scrolls sideways (`hscroll`), text and controls
/// that are `cut` (their own content, or by an ancestor that hides what goes past it) or `off`
/// the window's sides, and text shortened with an ellipsis (`ellipsis`, meant to be).
const FIT_JS: &str = r#"
const name = (e) => e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + (typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\s+/).join('.') : '');
const path = (e) => { const p = e.parentElement; return (p && p !== document.body ? name(p) + ' > ' : '') + name(e); };
const doc = document.documentElement;
const out = { inner: [innerWidth, innerHeight], scroll: [doc.scrollWidth, doc.scrollHeight], client: [doc.clientWidth, doc.clientHeight], hscroll: doc.scrollWidth > doc.clientWidth + 1, cut: [], ellipsis: [], off: [], squeezed: [] };
const seen = new Set();
const STOPS = 'a[href], button, input, select, textarea, [tabindex]';
for (const el of document.querySelectorAll('body *')) {
  if (!el.getClientRects().length || el.closest('#fa-live, #fa-alert, #said, [data-faustian-sentinel], [data-fa-said]')) continue;
  const cs = getComputedStyle(el);
  const r = el.getBoundingClientRect();
  const text = Array.from(el.childNodes).some((n) => n.nodeType === 3 && n.nodeValue.trim());
  const ctl = el.matches(STOPS);
  if (!text && !ctl) continue;
  const key = path(el);
  // its own content does not fit and is cut
  if (text && (cs.overflowX === 'hidden' || cs.overflowX === 'clip') && el.scrollWidth > el.clientWidth + 1) {
    const k = 'own|' + key; if (!seen.has(k)) { seen.add(k); (cs.textOverflow === 'ellipsis' ? out.ellipsis : out.cut).push({ el: key, text: el.textContent.trim().slice(0, 30), need: el.scrollWidth, has: el.clientWidth }); }
  }
  // cut by an ancestor that hides what goes past it
  for (let a = el.parentElement; a && a !== document.body; a = a.parentElement) {
    const as = getComputedStyle(a);
    if (as.overflowX === 'visible') continue;
    const ar = a.getBoundingClientRect();
    const over = Math.max(r.right - ar.right, ar.left - r.left);
    if (over > 2 && (as.overflowX === 'hidden' || as.overflowX === 'clip')) { const k = 'anc|' + key; if (!seen.has(k)) { seen.add(k); out.cut.push({ el: key, text: el.textContent.trim().slice(0, 30), by: name(a), over: Math.round(over) }); } }
    break;
  }
  if (r.right > innerWidth + 2 || r.left < -2) { const k = 'off|' + key; if (!seen.has(k)) { seen.add(k); out.off.push({ el: key, text: el.textContent.trim().slice(0, 30), left: Math.round(r.left), right: Math.round(r.right) }); } }
  if (ctl && (r.width < 16 || r.height < 12)) { const k = 'sq|' + key; if (!seen.has(k)) { seen.add(k); out.squeezed.push({ el: key, w: Math.round(r.width), h: Math.round(r.height) }); } }
}
return out;
"#;

/// The stops of a page that do not show focus on themselves.
fn unseen(d: &Driven, island: &str) -> Result<Vec<String>, String> {
    let all = d.call("island.eval", json!({"island": island, "js": RING_JS}))?;
    let stops = all.as_array().cloned().unwrap_or_default();
    assert!(stops.len() >= 4, "{island}: too few stops looked at: {all}");
    Ok(stops
        .iter()
        .filter(|s| s["verdict"] == "NONE" || s["verdict"] == "its container only")
        .map(|s| {
            format!(
                "{} ({})",
                s["el"].as_str().unwrap_or(""),
                s["by"].as_str().unwrap_or("")
            )
        })
        .collect())
}

/// Whether the page's own style sheets end animations and transitions when the system asks
/// for less motion. (The setting itself cannot be turned on from a test.)
const STILL_JS: &str = "const found = []; \
     const walk = (list, media) => { for (const r of list) { \
       if (r.selectorText !== undefined) { if (media) found.push(r.style.cssText); } \
       else if (r.cssRules) walk(r.cssRules, media || /prefers-reduced-motion:\\s*reduce/.test(r.conditionText || '')); } }; \
     for (const sheet of [...document.styleSheets, ...document.adoptedStyleSheets]) { try { walk(sheet.cssRules, false); } catch (e) {} } \
     const all = found.join(' '); \
     return [/animation-duration:[^;]*!important/.test(all), /transition-duration:[^;]*!important/.test(all)];";

/// Every Tab stop shows that it has focus, in the chat (with a permission card and a menu
/// open), the shell's list with a row's menu, and the new agent dialog; and both pages end
/// their animations when the system asks for less motion.
#[test]
fn every_stop_shows_focus_and_motion_can_be_reduced() {
    driven(|d| {
        d.start_chat()?;
        for text in ["commands? usage?", "run-subagent"] {
            d.call("island.type", json!({"selector": "#input", "text": text}))?;
            d.call("island.click", json!({"selector": "#go"}))?;
            d.call(
                "island.wait_for",
                json!({"selector": "#log", "text": format!("echo: {text}"), "timeout_ms": WAIT_MS}),
            )?;
            d.there("chat", "#go[data-act=\"send\"]")?;
        }
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "permission please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "button[data-act=\"decide\"]")?;
        d.chat("const b = document.querySelector('button[data-act=\"settings\"]'); b.focus(); b.click(); return true;")?;
        // The composer's text box is the one stop whose look is its container's (v2's `#input`
        // has no outline; `#composer:focus-within` glows): the box around it is its own box.
        assert_eq!(
            unseen(d, "chat")?,
            ["textarea#input (#input)"],
            "chat stops that do not show focus"
        );
        d.chat(&press("Escape", "Escape", ""))?;

        d.shell("document.querySelector('#root .inbox .list > .it').focus(); return true;")?;
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        assert_eq!(unseen(d, "shell")?, Vec::<String>::new(), "shell stops");
        d.shell(&press("Escape", "Escape", ""))?;
        d.new_agent()?;
        d.there("shell", "textarea.txt")?;
        assert_eq!(unseen(d, "shell")?, Vec::<String>::new(), "dialog stops");
        d.shell(&press("Escape", "Escape", ""))?;

        assert_eq!(d.chat(STILL_JS)?, json!([true, true]), "the chat page");
        assert_eq!(d.shell(STILL_JS)?, json!([true, true]), "the shell page");
        // The permission is answered so the app can close.
        d.chat("document.querySelector('button[data-act=\"decide\"]').click(); return true;")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        Ok(())
    });
}

/// What does not fit in a page: sideways scrolling, and text or controls cut or off the side.
fn misfits(d: &Driven, island: &str) -> Result<Vec<String>, String> {
    let fit = d.call("island.eval", json!({"island": island, "js": FIT_JS}))?;
    let mut out = Vec::new();
    if fit["hscroll"] == true {
        out.push(format!(
            "scrolls sideways: {} > {}",
            fit["scroll"][0], fit["client"][0]
        ));
    }
    for kind in ["cut", "off"] {
        for e in fit[kind].as_array().cloned().unwrap_or_default() {
            out.push(format!("{kind}: {e}"));
        }
    }
    Ok(out)
}

/// The window made narrow (the driver resizes it as it is, hidden): its pages lay out anew.
fn narrow(d: &Driven, width: f64) -> Result<(), String> {
    d.call("window.resize", json!({"w": width, "h": 800.0}))?;
    for _ in 0..500 {
        if d.shell("return innerWidth;")?
            .as_f64()
            .is_some_and(|w| w <= width + 1.0)
        {
            return Ok(());
        }
    }
    Err(format!("the shell page did not get {width} px wide"))
}

/// The rows of the rail's list whose name does not hold the words they show, in their order, as
/// axe's `label-content-name-mismatch` reads it (WCAG 2.5.3, label in name): the words drawn on
/// the screen, `aria-hidden` or not (a voice control user says what they see), lower case, with
/// no punctuation or symbols, must come in the name one after another. Each as `{shown, name,
/// fits}`; a JSON string.
const LABEL_IN_NAME_JS: &str = r#"
const words = (s) => s.normalize('NFKD').toLowerCase().replace(/[\p{P}\p{S}\p{M}]/gu, ' ').split(/\s+/).filter(Boolean);
const drawn = (e) => e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden' && getComputedStyle(e).opacity !== '0';
function shown(e) {
  let out = '';
  for (const n of e.childNodes) {
    if (n.nodeType === 3) out += n.nodeValue;
    else if (n.nodeType === 1 && drawn(n)) out += ' ' + shown(n) + ' ';
  }
  return out;
}
const within = (hay, needle) => { for (let i = 0; i + needle.length <= hay.length; i++) if (needle.every((w, j) => hay[i + j] === w)) return true; return false; };
return JSON.stringify([...document.querySelectorAll('#root .inbox .list > .it')].map((row) => {
  const name = row.getAttribute('aria-label') || '';
  const s = shown(row).replace(/\s+/g, ' ').trim();
  return { shown: s, name, fits: within(words(name), words(s)) };
}));
"#;

/// A chat's row in the rail is named with what it shows, in its order and with nothing between
/// (WCAG 2.5.3, label in name; axe's `label-content-name-mismatch`; mciqm9): wide, its avatar's
/// letters, its name, the time, its title and its state; at 640 points, where the rail shows the
/// avatar alone, the name starts with its letters. A voice control user says "S1" and finds it.
#[test]
fn a_rails_row_is_named_with_what_it_shows() {
    driven(|d| {
        d.start_chat()?;
        d.there("shell", "#root .inbox .list > .it.on")?;
        let read = |d: &Driven| -> Result<Value, String> {
            let got = d.shell(LABEL_IN_NAME_JS)?;
            serde_json::from_str(got.as_str().unwrap_or("[]")).map_err(|e| format!("{e}: {got}"))
        };
        let wide = read(d)?;
        narrow(d, 640.0)?;
        d.there("shell", "body.fa-narrowrail #root .inbox .list > .it.on")?;
        let thin = read(d)?;
        let mut wrong = Vec::new();
        for (width, rows) in [("wide", &wide), ("640", &thin)] {
            let rows = rows.as_array().cloned().unwrap_or_default();
            if rows.is_empty() {
                wrong.push(format!("{width}: no row in the rail"));
            }
            for row in &rows {
                let shown = row["shown"].as_str().unwrap_or_default();
                let av = shown.split(' ').next().unwrap_or_default();
                if row["fits"] != true {
                    wrong.push(format!(
                        "{width}: the name does not hold what the row shows: {row}"
                    ));
                } else if !row["name"]
                    .as_str()
                    .is_some_and(|n| n.starts_with(&format!("{av}, ")))
                {
                    wrong.push(format!(
                        "{width}: the name does not start with the avatar's letters: {row}"
                    ));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
        // Narrow, the avatar is all it shows.
        assert_eq!(thin[0]["shown"], "S1", "{thin}");
        Ok(())
    });
}

/// In a window 800 and 640 points wide (as wide as a 1280 one at 160 % and 200 %) nothing is
/// cut and no page scrolls sideways: the history with a chat picked, the agents view, the new
/// agent dialog, and a chat with tool cards, a change and a permission request.
#[test]
fn the_pages_fit_a_narrow_window() {
    driven(|d| {
        d.open_history()?;
        d.shell("document.querySelector('#root .hs-list .items > .hc').click(); return true;")?;
        d.there("shell", "#root .hs-rp .acts button.primary")?;
        for width in [800.0, 640.0] {
            narrow(d, width)?;
            assert_eq!(
                misfits(d, "shell")?,
                Vec::<String>::new(),
                "the history at {width}"
            );
        }
        // The chat again, with things in it.
        let t = d.last_seq()?;
        d.shell(
            "document.querySelector('#root .hs-rp .acts button.primary').click(); return true;",
        )?;
        d.event("chat_ready", t)?;
        d.there("shell", "#root > .ajan")?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "run-tools"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: run-tools", "timeout_ms": WAIT_MS}),
        )?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "permission please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "button[data-act=\"decide\"]")?;
        for width in [800.0, 640.0] {
            narrow(d, width)?;
            assert_eq!(
                misfits(d, "shell")?,
                Vec::<String>::new(),
                "the agents view at {width}"
            );
            assert_eq!(
                misfits(d, "chat")?,
                Vec::<String>::new(),
                "the chat at {width}"
            );
        }
        d.new_agent()?;
        d.there("shell", "textarea.txt")?;
        assert_eq!(
            misfits(d, "shell")?,
            Vec::<String>::new(),
            "the dialog at 640"
        );
        d.shell(&press("Escape", "Escape", ""))?;
        d.chat("document.querySelector('button[data-act=\"decide\"]').click(); return true;")?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        Ok(())
    });
}

/// The shown chat's head and its chips (s928ih): whether each is shown, the "+N" they fold into,
/// what the name's description says, and where focus is; a JSON string.
const HEAD_CHIPS_JS: &str = "const h = document.querySelector('#root .ajan .chead'); \
    const row = h.querySelector(':scope > .row:first-child'); const n = row.querySelector('h1'); \
    const d = n.getAttribute('aria-describedby'); const said = d && document.getElementById(d); \
    const more = row.querySelector('.fa-hc-more'); const a = document.activeElement; \
    const stops = [...row.querySelectorAll('button')].filter((b) => b.offsetHeight > 0 && b.tabIndex >= 0); \
    return JSON.stringify({ height: h.offsetHeight, \
      shown: [...row.querySelectorAll('.fa-hchips > .chip:not(.fa-hc-more)')].filter((c) => c.offsetHeight > 0) \
        .map((c) => c.textContent.trim()), \
      more: more && more.offsetHeight > 0 ? more.textContent.replace(/\\s+/g, ' ').trim() : null, \
      said: said ? said.textContent : null, \
      stops: stops.map((b) => b.classList.contains('fa-hc-more') ? '+N' : b.textContent.replace(/\\s+/g, ' ').trim()), \
      on: a && a.closest('.fa-hc-menu') ? 'menu: ' + a.textContent.replace(/\\s+/g, ' ').trim() \
        : a && a.classList.contains('fa-hc-more') ? '+N' : null, \
      menu: [...document.querySelectorAll('.fa-hc-menu [role=menuitem]')].map((o) => o.textContent.replace(/\\s+/g, ' ').trim()) });";

/// The chips of a chat's head (s928ih: "Bağlam N%", "MCP N" (98k3ly), "Konuşabilir: N ajan",
/// "↳ X başlattı") are said with its name, as its description, whether they are shown or not. Out of room they
/// first get shorter, then fold into one "+N" button: a Tab stop before the head's buttons, named with what they say,
/// whose menu lists them; Escape closes it and focus goes back to "+N". The head keeps its
/// height and nothing is cut, wide and narrow.
#[test]
fn a_heads_chips_are_said_with_its_name_and_folded_are_reached_from_the_keyboard() {
    driven(|d| {
        d.start_chat()?;
        let head = || -> Result<Value, String> {
            let v = d.shell(HEAD_CHIPS_JS)?;
            serde_json::from_str(v.as_str().unwrap_or("null")).map_err(|e| format!("{e}: {v}"))
        };
        // Its own chip: "MCP 1" (Faustian's own server, mcp.js), once the chat's servers are read.
        d.there("shell", "#root .ajan .chead .fa-hchips > .fa-mcp")?;
        let before = head()?;
        assert_eq!(before["said"], "MCP 1", "{before}");
        // Two chips put where v2 draws them, under the name (drive.rs's
        // `a_chip_that_comes_to_a_chats_head_does_not_move_the_chat` has the real ones): team.js
        // puts them in the head's first row, "MCP 1" after "Bağlam N%".
        d.shell(
            "const r = document.querySelector('#root .ajan .chead > .row.chips'); \
             for (const t of ['Bağlam 26%', 'Konuşabilir: 2 ajan']) { \
               const c = document.createElement('span'); c.className = t.startsWith('Bağlam') ? 'chip fa-ctx fa-hc-whole' : 'chip'; \
               c.textContent = t; r.append(c); } \
             return true;",
        )?;
        let said = "Bağlam 26%, MCP 1, Konuşabilir: 2 ajan";
        d.there("shell", "#root .ajan .chead .fa-hchips > .fa-ctx + .fa-mcp")?;
        let wide = head()?;
        assert_eq!(wide["said"], said, "{wide}");
        assert_eq!(
            wide["height"], before["height"],
            "the head grew: {before}, then {wide}"
        );
        assert!(
            wide["shown"].as_array().is_some_and(|s| s.len() == 3) && wide["more"].is_null(),
            "{wide}"
        );
        assert_eq!(
            misfits(d, "shell")?,
            Vec::<String>::new(),
            "wide, with the chips"
        );
        // Narrower: first they get shorter (…), all three still shown, nothing cut. (At 640 the
        // working chat's head, with its "Durdur", has 183 px for them: "Bağlam" and "MCP" whole
        // and a third at its shortest need 206, so they fold, as below.)
        narrow(d, 720.0)?;
        let short = head()?;
        assert!(
            short["shown"].as_array().is_some_and(|s| s.len() == 3) && short["more"].is_null(),
            "{short}"
        );
        assert_eq!(
            misfits(d, "shell")?,
            Vec::<String>::new(),
            "at 720, shorter"
        );
        // Then, at 640 with more than fit even when short, folded into "+7", said the same: the
        // three above (Bağlam, MCP, Konuşabilir) and the four put now (↳ and three more).
        narrow(d, 640.0)?;
        d.shell(
            "const r = document.querySelector('#root .ajan .chead > .row.chips'); \
             for (const t of ['↳ Yardımcı sohbet başlattı', 'Dördüncü çip', 'Beşinci çip', 'Altıncı çip']) { \
               const c = document.createElement('span'); c.className = 'chip'; c.textContent = t; r.append(c); } \
             return true;",
        )?;
        let said =
            format!("{said}, Yardımcı sohbet başlattı, Dördüncü çip, Beşinci çip, Altıncı çip");
        d.there("shell", "#root .ajan .chead .fa-hc-more:not([hidden])")?;
        let folded = head()?;
        assert_eq!(
            folded["more"],
            format!("+7 Sohbet bilgisi: {said}"),
            "{folded}"
        );
        assert_eq!(folded["said"], said, "{folded}");
        assert_eq!(folded["shown"], json!([]), "{folded}");
        assert_eq!(
            folded["height"], before["height"],
            "the head grew: {before}, then {folded}"
        );
        assert_eq!(misfits(d, "shell")?, Vec::<String>::new(), "at 640, folded");
        // A Tab stop, before the head's buttons, named and with its menu, for a reader too.
        let stops = folded["stops"].as_array().cloned().unwrap_or_default();
        let at = stops.iter().position(|s| s == "+N");
        assert!(
            at.is_some_and(|i| i + 1 < stops.len()),
            "+N is not a stop before the buttons: {folded}"
        );
        let tree = d.shell(AX_JS)?;
        sound(&tree, "the head with its chips folded");
        let more = node(&tree, "button", &format!("+7 Sohbet bilgisi: {said}"));
        assert_eq!(more["focusable"], true, "{more}");
        assert_eq!(more["st"]["haspopup"], "menu", "{more}");
        assert_eq!(more["st"]["expanded"], "false", "{more}");
        // Enter on it (a button's click): its menu, the first line focused; Escape: back.
        d.shell("const b = document.querySelector('#root .ajan .chead .fa-hc-more'); b.focus(); b.click(); return true;")?;
        d.there("shell", ".fa-hc-menu [role=menuitem]")?;
        let open = head()?;
        assert_eq!(
            open["menu"],
            json!([
                "Bağlam 26%",
                // Its title under it (team.js: a chip's tip is its line's hint).
                "MCP 1Bu sohbetin MCP sunucuları",
                "Konuşabilir: 2 ajan",
                "↳ Yardımcı sohbet başlattı",
                "Dördüncü çip",
                "Beşinci çip",
                "Altıncı çip"
            ]),
            "{open}"
        );
        assert_eq!(open["on"], "menu: Bağlam 26%", "{open}");
        let tree = d.shell(AX_JS)?;
        node(&tree, "menu", "Sohbet bilgisi");
        assert_eq!(
            node(&tree, "button", &format!("+7 Sohbet bilgisi: {said}"))["st"]["expanded"],
            "true"
        );
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        d.there("shell", "body:not(:has(.fa-hc-menu))")?;
        let closed = head()?;
        assert_eq!(closed["on"], "+N", "focus did not go back to +N: {closed}");
        Ok(())
    });
}

/// The shown chat's MCP chip and its panel (98k3ly, mcp.js) from the keyboard: the chip is a
/// button named with what it says ("MCP 1": Faustian's own server), saying it opens a dialog;
/// Enter opens the panel, a dialog named "MCP sunucuları", the keyboard on its first switch,
/// named with its server; nothing in it is unnamed, and Tab goes round inside it. Escape closes it and the keyboard is back on
/// the chip. Folded into the head's "+N", its line there opens the panel, and Escape goes back
/// to "+N".
#[test]
fn the_chats_mcp_panel_is_reached_and_left_from_the_keyboard() {
    driven(|d| {
        d.start_chat()?;
        d.there("shell", "#root .ajan .chead .fa-hchips > .fa-mcp")?;
        let tree = d.shell(AX_JS)?;
        let chip = node(&tree, "button", "MCP 1");
        assert_eq!(chip["focusable"], true, "{chip}");
        assert_eq!(chip["st"]["haspopup"], "dialog", "{chip}");
        assert_eq!(chip["st"]["expanded"], "false", "{chip}");
        let on = "const a = document.activeElement; \
            return [a.getAttribute('role'), a.getAttribute('aria-label') || a.textContent.replace(/\\s+/g, ' ').trim()];";
        d.shell("const b = document.querySelector('#root .ajan .chead .fa-mcp'); b.focus(); b.click(); return true;")?;
        d.there("shell", ".fa-mcp-panel[role=dialog] .fa-mcp-row")?;
        assert_eq!(d.shell(on)?, json!(["switch", "faustian: bu sohbete ver"]));
        let tree = d.shell(AX_JS)?;
        sound(&tree, "the MCP panel");
        node(&tree, "dialog", "MCP sunucuları");
        assert_eq!(node(&tree, "button", "MCP 1")["st"]["expanded"], "true");
        assert_eq!(misfits(d, "shell")?, Vec::<String>::new(), "the panel open");
        // Tab goes round inside it: Shift+Tab from the switch is on its ✕, then on its last
        // button; Tab from there is on the ✕ again.
        let back = press("Tab", "Tab", "shiftKey: true,");
        assert_eq!(d.shell(&back)?, true);
        assert_eq!(d.shell(on)?, json!([Value::Null, "Kapat"]));
        assert_eq!(d.shell(&back)?, true);
        assert_eq!(
            d.shell(on)?,
            json!([Value::Null, "Ayarlar › MCP sunucuları"]),
            "Shift+Tab went out of the panel"
        );
        assert_eq!(d.shell(&press("Tab", "Tab", ""))?, true);
        assert_eq!(
            d.shell(on)?,
            json!([Value::Null, "Kapat"]),
            "Tab went out of the panel"
        );
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        d.there("shell", "body:not(:has(.fa-mcp-panel))")?;
        assert_eq!(
            d.shell("return document.activeElement.classList.contains('fa-mcp');")?,
            true,
            "the keyboard is not back on the chip"
        );

        // Folded into "+N" (more chips than a 640 px head holds): from its menu.
        narrow(d, 640.0)?;
        d.shell(
            "const r = document.querySelector('#root .ajan .chead > .row.chips'); \
             for (const t of ['Konuşabilir: 2 ajan', '↳ Yardımcı sohbet başlattı', 'Dördüncü çip', 'Beşinci çip']) { \
               const c = document.createElement('span'); c.className = 'chip'; c.textContent = t; r.append(c); } \
             return true;",
        )?;
        d.there("shell", "#root .ajan .chead .fa-hc-more:not([hidden])")?;
        d.shell("const b = document.querySelector('#root .ajan .chead .fa-hc-more'); b.focus(); b.click(); return true;")?;
        d.there("shell", ".fa-hc-menu [role=menuitem]")?;
        d.shell(
            "const o = [...document.querySelectorAll('.fa-hc-menu [role=menuitem]')] \
               .find((x) => x.textContent.trim().startsWith('MCP 1')); o.focus(); o.click(); return true;",
        )?;
        d.there("shell", ".fa-mcp-panel[role=dialog] .fa-mcp-row")?;
        assert_eq!(d.shell(on)?, json!(["switch", "faustian: bu sohbete ver"]));
        assert_eq!(
            misfits(d, "shell")?,
            Vec::<String>::new(),
            "at 640, the panel open"
        );
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        d.there("shell", "body:not(:has(.fa-mcp-panel))")?;
        assert_eq!(
            d.shell("return document.activeElement.classList.contains('fa-hc-more');")?,
            true,
            "the keyboard is not back on +N"
        );
        Ok(())
    });
}

/// The app's own words follow the user's language (`LC_ALL` here; the system's otherwise), as
/// v2's chat page does: the chat pane's lines for a usage limit and an interrupted turn and
/// the names this app gives for a screen reader, in Turkish and in English. The shell page is
/// v2's and Turkish in both; a row's name there holds only what the row shows.
#[test]
fn the_apps_own_words_follow_the_users_language() {
    for (language, lang, limit, interrupted, log, row_limit, chats, other) in [
        (
            "tr_TR.UTF-8",
            "tr",
            "Limit doldu · ",
            "Yarım kaldı",
            "Sohbet",
            "Limit doldu",
            "Sohbetler",
            "Başka hesapla",
        ),
        (
            "en_US.UTF-8",
            "en",
            "Limit reached · opens ",
            "Interrupted",
            "Conversation",
            "Limit reached",
            "Chats",
            "With another account",
        ),
    ] {
        driven_in(Some(language), true, |d| {
            d.start_chat()?;
            assert_eq!(d.chat("return window.STR.lang;")?, lang);
            assert_eq!(
                d.chat("return document.getElementById('log').getAttribute('aria-label');")?,
                log
            );
            // A usage limit: the chat's last line, in the user's language.
            d.call(
                "island.type",
                json!({"selector": "#input", "text": "hit-limit"}),
            )?;
            d.call("island.click", json!({"selector": "#go"}))?;
            let line = d.call(
                "island.wait_for",
                json!({"selector": "#log > .tail.outcome.limit", "text": limit, "timeout_ms": WAIT_MS}),
            )?;
            assert!(
                line["text"].as_str().is_some_and(|t| t.contains(limit)),
                "{language}: {line}"
            );
            // The shell's row says it too, in the user's language; its name for a reader holds
            // what the row shows, not the button the app hides in it.
            d.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "#root .inbox .list > .it .l3", "text": row_limit, "timeout_ms": WAIT_MS}),
            )?;
            let row = d.shell(
                "const r = document.querySelector('#root .inbox .list > .it'); \
                 return [r.getAttribute('aria-label'), document.documentElement.lang, \
                   document.querySelector('#root aside.panel.inbox').getAttribute('aria-label')];",
            )?;
            let name = row[0].as_str().unwrap_or_default();
            assert!(
                name.contains(&format!("{row_limit} · ")) && !name.contains(other),
                "{language}: {row}"
            );
            assert_eq!((&row[1], &row[2]), (&json!(lang), &json!(chats)), "{row}");

            // A turn that is stopped: "interrupted", in the user's language.
            d.call(
                "island.type",
                json!({"selector": "#input", "text": "slow please"}),
            )?;
            d.call("island.click", json!({"selector": "#go"}))?;
            d.call(
                "island.wait_for",
                json!({"selector": "#log", "text": "slow line 3", "timeout_ms": WAIT_MS}),
            )?;
            d.call("island.click", json!({"selector": "#go"}))?;
            let line = d.call(
                "island.wait_for",
                json!({"selector": "#log > .tail.outcome.interrupted", "text": interrupted, "timeout_ms": WAIT_MS}),
            )?;
            assert!(
                line["text"]
                    .as_str()
                    .is_some_and(|t| t.contains(interrupted)),
                "{language}: {line}"
            );
            Ok(())
        });
    }
}

/// The first screen on a computer that lacks what an agent runs on (Node.js, the adapter,
/// `claude`; the app's `firstrun.js`), for a reader and a keyboard: a heading, then what to
/// install in order, each a step with its place among them and its command, then that the
/// sign-in comes after. The commands are stops of the chat column: F6 reaches the first, and
/// one that has focus is selected, to be copied (the clipboard itself is not touched here).
/// When something was installed and the window comes back, the next step is said. The shell
/// page speaks the user's language; both are run.
#[test]
fn the_first_screen_says_what_to_install_in_order_and_its_commands_can_be_reached() {
    for language in ["tr_TR.UTF-8", "en_US.UTF-8"] {
        let s = common::Scratch::new();
        // An account the hub lists, not signed in; nothing an agent runs on is found.
        std::fs::create_dir_all(s.home().join("accounts").join("claude")).unwrap();
        let bin = s.dir.path().join("bin");
        let adapters = s.dir.path().join("adapters");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&adapters).unwrap();
        let drv = t01_driver::client::Scratch::new(s.dir.path()).unwrap();
        let env = [
            ("FAUSTIAN_TEST_ACP", ""),
            ("FAUSTIAN_TEST_PROGRAM_DIRS", bin.to_str().unwrap()),
            ("FAUSTIAN_ACP_ADAPTERS", adapters.to_str().unwrap()),
        ];
        let en = language.starts_with("en");
        let say = |tr: &'static str, en_: &'static str| if en { en_ } else { tr };
        let (title, step, command) = (
            say("Önce kurulum", "Install first"),
            say("Adım", "Step"),
            say("Terminal komutu", "Terminal command"),
        );
        driven_with(&s, &drv, Some(language), &env, "quit", |d| {
            d.there(
                "shell",
                ".none.fa-setup .fa-need[data-what=claude] .fa-cmd[tabindex=\"0\"]",
            )?;
            hear(d, "shell")?;
            let tree = d.shell(AX_JS)?;
            sound(&tree, "the first screen");
            node(&tree, "heading", title);
            let steps: Vec<String> = names(&tree, "group")
                .into_iter()
                .filter(|n| n.starts_with(step))
                .collect();
            assert_eq!(steps, [1, 2, 3].map(|i| format!("{step} {i}/3")));
            let commands = names(&tree, "textbox")
                .into_iter()
                .filter(|n| n == command)
                .count();
            assert_eq!(commands, 3, "{:?}", names(&tree, "textbox"));

            // What a reader goes through, in order: install (claude, Node.js, the adapter: the
            // order the chat's notices ask for them in), then the sign-in.
            let read = d.shell(&format!(
                "const t = document.querySelector('.none.fa-setup').textContent; \
                 return ['{title}', 'Claude Code (claude)', 'Node.js (node)', \
                   '{adapter}', '{then}'].map((w) => t.indexOf(w));",
                adapter = say("ACP bağdaştırıcısı", "ACP adapter"),
                then = say(
                    "giriş komutu burada çıkacak",
                    "the sign-in command shows here"
                ),
            ))?;
            let at: Vec<i64> = read
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_i64).collect())
                .unwrap_or_default();
            assert!(
                at.len() == 5 && at[0] >= 0 && at.windows(2).all(|w| w[0] < w[1]),
                "the screen's order: {read}"
            );

            // F6 from the list column: the chat column's part is this screen, and focus is on
            // its first command, selected whole.
            // (The keyboard is the shell page's once the new agent dialog was opened from the
            // menu bar and left with Escape: focus is in the list column then.)
            let t = d.last_seq()?;
            let new_agent = say("Yeni ajan", "New Agent");
            d.call("menu.run", json!({"name": new_agent}))?;
            d.there("shell", ".na-modal")?;
            let t = d.owner(t, "shell:inbox")?;
            d.shell(&press("Escape", "Escape", ""))?;
            d.there("shell", "body:not(:has(.na-modal:not([hidden])))")?;
            assert_eq!(d.shell(&press("F6", "F6", ""))?, true);
            d.owner(t, "shell:head")?;
            let on = d.shell(
                "const a = document.activeElement; const all = [...document.querySelectorAll('.none.fa-setup .fa-cmd')]; \
                 return [all.indexOf(a), a.textContent, String(window.getSelection()), all.length];",
            )?;
            assert_eq!(on[0], 0, "focus is on the first command: {on}");
            assert_eq!(on[1], on[2], "the command is selected: {on}");
            assert!(
                on[1]
                    .as_str()
                    .is_some_and(|c| c.contains("claude.ai/install")),
                "{on}"
            );
            assert_eq!(on[3], 3, "{on}");
            // Another command: it is the one selected.
            let next = d.shell(
                "const all = [...document.querySelectorAll('.none.fa-setup .fa-cmd')]; all[1].focus(); \
                 return [document.activeElement === all[1], String(window.getSelection()) === all[1].textContent];",
            )?;
            assert_eq!(next, json!([true, true]));

            // The first of them, `claude`, is installed (a file the search takes for it; never
            // run) and the window comes back: two steps are left, and a reader is told the
            // next one.
            {
                use std::os::unix::fs::PermissionsExt;
                let claude = bin.join("claude");
                std::fs::write(&claude, "#!/bin/sh\n").unwrap();
                std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            d.call("window.activated", json!({}))?;
            d.there(
                "shell",
                ".none.fa-setup:not(:has(.fa-need[data-what=claude]))",
            )?;
            let line = said(d, "shell", "Node.js (node)")?;
            assert!(line.starts_with(&format!("{title}. ")), "{line}");
            let tree = d.shell(AX_JS)?;
            let steps: Vec<String> = names(&tree, "group")
                .into_iter()
                .filter(|n| n.starts_with(step))
                .collect();
            assert_eq!(steps, [1, 2].map(|i| format!("{step} {i}/2")));
            Ok(())
        });
    }
}

/// A message among the user's that is not the user's own (another agent's in a team, the hub's
/// request for a summary at a handover) carries whose it is before its time: a reader gets it
/// by that name, not as the user's. The stand-in makes no such message, so the test draws one
/// as v2 draws it, beside a real one of the user's.
/// An account's card in the new agent dialog, once its agents said how much of its rate limit
/// is used (the stand-in's "rate-warning": the 5-hour window, 80%): a reader hears its bars with
/// what they are of, not bare numbers, and none for what was not said (the week).
#[test]
fn an_account_cards_bars_are_said_with_what_they_are_of() {
    driven(|d| {
        d.start_chat()?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "rate-warning"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: rate-warning", "timeout_ms": WAIT_MS}),
        )?;
        d.new_agent()?;
        d.there("shell", ".na-modal .fld-account button.sel")?;
        d.shell(
            "document.querySelector('.na-modal .fld-account button.sel').click(); return true;",
        )?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal .nacc .b", "text": "%80",
                "timeout_ms": WAIT_MS}),
        )?;
        let name = d.shell(
            "return document.querySelector('.na-modal .nacc').getAttribute('aria-label');",
        )?;
        let name = name.as_str().unwrap_or_default();
        assert!(
            name.contains("5 saat %80") && !name.contains("hafta") && name.contains("Boşta"),
            "{name}"
        );
        // Escape closes the list, then the dialog.
        d.shell(&press("Escape", "Escape", ""))?;
        d.shell(&press("Escape", "Escape", ""))?;
        Ok(())
    });
}

/// A question of the page's (v2's own box for "are you sure": deleting a chat, closing one
/// whose agent is at work) for a keyboard and a reader: it is an alert dialog named by its
/// title and described by the text under it, so both are said when it opens; focus goes into
/// it and Tab stays among its buttons; Escape answers no and focus is in the list again.
#[test]
fn a_question_of_the_page_is_named_described_and_left_with_escape() {
    const ASK_JS: &str = "const q = document.querySelector('.st-dialog'); \
         if (!q) return { open: false, inList: !!document.activeElement.closest('#root .inbox') }; \
         const by = q.getAttribute('aria-describedby'); const text = by && document.getElementById(by); \
         const a = document.activeElement; \
         return { open: true, role: q.getAttribute('role'), modal: q.getAttribute('aria-modal'), \
           name: q.getAttribute('aria-label'), says: text ? text.textContent : null, \
           inside: q.contains(a), on: a.textContent, \
           buttons: [...q.querySelectorAll('button')].map((b) => b.textContent) };";
    driven(|d| {
        d.start_chat()?;
        // The row's menu, then "Sil": the page asks before it deletes the chat.
        d.shell("document.querySelector('#root .inbox .list > .it').focus(); return true;")?;
        assert_eq!(d.shell(&press("F10", "F10", "shiftKey: true,"))?, true);
        d.there("shell", "#root .rowmenu .fa-o")?;
        d.shell(
            "[...document.querySelectorAll('#root .rowmenu .o')]\
               .find((o) => o.textContent.trim() === 'Sil').click(); return true;",
        )?;
        d.there("shell", ".st-dialog")?;
        let q = d.shell(ASK_JS)?;
        assert_eq!(
            (&q["role"], &q["modal"]),
            (&json!("alertdialog"), &json!("true")),
            "{q}"
        );
        assert!(
            q["name"].as_str().is_some_and(|n| !n.is_empty())
                && q["says"].as_str().is_some_and(|t| t.contains("Sohbet 1")),
            "the question is not named and described: {q}"
        );
        assert_eq!(q["inside"], true, "focus is not in the question: {q}");
        let buttons = q["buttons"].as_array().cloned().unwrap_or_default();
        assert_eq!(buttons.len(), 2, "{q}");
        // Tab goes round its buttons and no further.
        let mut seen = vec![q["on"].clone()];
        for _ in 0..2 {
            assert_eq!(d.shell(&press("Tab", "Tab", ""))?, true);
            let at = d.shell(ASK_JS)?;
            assert_eq!(at["inside"], true, "Tab left the question: {at}");
            seen.push(at["on"].clone());
        }
        assert_eq!(seen[0], seen[2], "Tab did not come round: {seen:?}");
        assert_ne!(seen[0], seen[1], "{seen:?}");
        // Escape: no; the chat is still there and focus is in the list.
        d.shell(&press("Escape", "Escape", ""))?;
        d.there("shell", "body:not(:has(.st-dialog))")?;
        let after = d.shell(ASK_JS)?;
        assert_eq!(after, json!({"open": false, "inList": true}));
        d.there("shell", "#root .inbox .list > .it")?;
        Ok(())
    });
}

/// "MCP sunucuları"'s "Kaldır" (98k3ly) for a keyboard and a reader: the row's button opens it
/// and says it is open; "Kaldır" is a Tab stop named with the server; it asks on the app's own
/// card (not `confirm()`): an alert dialog named by its question and described by what goes,
/// focus on "Vazgeç" and Tab kept among its buttons; Escape answers no, the server stays and the
/// keyboard is back on "Kaldır".
#[test]
fn removing_an_mcp_server_asks_on_the_apps_card_reachable_from_the_keyboard() {
    const ROW: &str = "#root li[data-server=\"faustian::takvim\"]";
    const ASK_JS: &str = "const q = document.querySelector('.st-dialog'); \
         const a = document.activeElement; \
         if (!q) return { open: false, on: a.dataset.k || null }; \
         const by = q.getAttribute('aria-describedby'); const text = by && document.getElementById(by); \
         return { open: true, role: q.getAttribute('role'), modal: q.getAttribute('aria-modal'), \
           name: q.getAttribute('aria-label'), says: text ? text.textContent : null, \
           inside: q.contains(a), on: a.textContent };";
    let s = common::Scratch::new();
    let drv = t01_driver::client::Scratch::new(s.dir.path()).unwrap();
    s.sign_in("claude");
    // A server added in Faustian before, as the hub keeps it: a header named, its value not.
    std::fs::create_dir_all(s.home()).unwrap();
    std::fs::write(
        s.home().join("mcp.json"),
        r#"{"servers": [{"name": "takvim", "type": "http", "url": "https://takvim.example/mcp",
            "headers": {"Authorization": "not-shown"}}], "choices": {}}"#,
    )
    .unwrap();
    driven::driven_on(&s, &drv, None, "quit", |d| {
        d.call("menu.run", json!({"name": "Ayarlar…"}))?;
        d.there("shell", "#root .fa-sx [data-k=\"section:servers\"]")?;
        d.shell("document.querySelector('#root .fa-sx [data-k=\"section:servers\"]').click(); return true;")?;
        d.there("shell", ROW)?;
        let open = format!("{ROW} [data-k=\"srv-open:faustian::takvim\"]");
        let was = d.shell(&format!(
            "const b = document.querySelector({}); b.focus(); b.click(); \
             return {{ expanded: b.getAttribute('aria-expanded'), stop: b.tabIndex }};",
            json!(open)
        ))?;
        assert_eq!(was, json!({"expanded": "false", "stop": 0}));
        let remove = format!("{ROW} [data-k=\"srv-remove:faustian::takvim\"]");
        d.there("shell", &remove)?;
        let button = d.shell(&format!(
            "const b = document.querySelector({}); \
             const o = document.querySelector({}); \
             return {{ expanded: o.getAttribute('aria-expanded'), stop: b.tabIndex >= 0 && !b.disabled, \
               name: b.getAttribute('aria-label'), popup: b.getAttribute('aria-haspopup') }};",
            json!(remove),
            json!(open)
        ))?;
        assert_eq!(
            button,
            json!({"expanded": "true", "stop": true, "name": "Kaldır: takvim", "popup": "dialog"})
        );
        // From the keyboard: on "Kaldır", Enter (a button's click).
        d.shell(&format!(
            "const b = document.querySelector({}); b.focus(); b.click(); return true;",
            json!(remove)
        ))?;
        d.there("shell", "body > .st-scrim .st-dialog")?;
        let q = d.shell(ASK_JS)?;
        assert_eq!(
            (&q["role"], &q["modal"], &q["name"]),
            (
                &json!("alertdialog"),
                &json!("true"),
                &json!("takvim kaldırılsın mı?")
            ),
            "{q}"
        );
        assert!(
            q["says"]
                .as_str()
                .is_some_and(|t| t.contains("seçimleriyle birlikte silinir")),
            "the card is not described: {q}"
        );
        assert_eq!(
            (&q["inside"], &q["on"]),
            (&json!(true), &json!("Vazgeç")),
            "{q}"
        );
        // Tab goes round its two buttons and no further.
        let mut seen = vec![q["on"].clone()];
        for _ in 0..2 {
            assert_eq!(d.shell(&press("Tab", "Tab", ""))?, true);
            let at = d.shell(ASK_JS)?;
            assert_eq!(at["inside"], true, "Tab left the card: {at}");
            seen.push(at["on"].clone());
        }
        assert_eq!(seen, [json!("Vazgeç"), json!("Kaldır"), json!("Vazgeç")]);
        // Escape: no; the server stays and the keyboard is on "Kaldır" again.
        d.shell(&press("Escape", "Escape", ""))?;
        d.there("shell", "body:not(:has(.st-dialog))")?;
        assert_eq!(
            d.shell(ASK_JS)?,
            json!({"open": false, "on": "srv-remove:faustian::takvim"})
        );
        d.there("shell", ROW)?;
        Ok(())
    });
}

/// What v2 keeps closed under a label until it is clicked (a notice's detail, "Ayrıntı": the
/// words of an agent that did not start; the same box holds a thought, the MCP line's reasons
/// and a summary), without a mouse and for a reader: it is a Tab stop and a button named by
/// its label alone, which says whether it is open; Enter and Space open and close it with
/// focus staying on it, and what it shows is said when it opens.
#[test]
fn a_notices_detail_opens_from_the_keyboard_and_is_said() {
    const MORE: &str = "#log .notice .thought[data-act=\"toggle-thought\"]";
    let state = format!(
        "const m = document.querySelector({}); const b = m.querySelector('.body'); \
         return {{ role: m.getAttribute('role'), stop: m.tabIndex, name: m.getAttribute('aria-label'), \
           open: m.getAttribute('aria-expanded'), shown: getComputedStyle(b).display !== 'none', \
           focused: document.activeElement === m }};",
        json!(MORE)
    );
    let s = common::Scratch::new();
    s.sign_in("claude");
    // The stand-in agent exits at its start, with a line of its own, in a folder that holds a
    // file of this name: the test's home, where a chat started with no folder picked works.
    std::fs::write(s.user().join("exit-at-start"), "").unwrap();
    let drv = t01_driver::client::Scratch::new(s.dir.path()).unwrap();
    driven_with(&s, &drv, None, &[], "quit", |d| {
        d.start_chat()?;
        d.there("chat", MORE)?;
        hear(d, "chat")?;
        assert_eq!(
            d.chat(&state)?,
            json!({"role": "button", "stop": 0, "name": "Ayrıntı", "open": "false",
                "shown": false, "focused": false})
        );
        d.chat(&format!(
            "document.querySelector({}).focus(); return true;",
            json!(MORE)
        ))?;
        assert_eq!(d.chat(&press("Enter", "Enter", ""))?, true);
        let open = d.chat(&state)?;
        assert_eq!(
            (&open["open"], &open["shown"], &open["focused"]),
            (&json!("true"), &json!(true), &json!(true)),
            "{open}"
        );
        // The agent's own words, which the line above them does not have.
        said(d, "chat", "Cannot find module")?;
        assert_eq!(d.chat(&press(" ", "Space", ""))?, true);
        let closed = d.chat(&state)?;
        assert_eq!(
            (&closed["open"], &closed["shown"], &closed["focused"]),
            (&json!("false"), &json!(false), &json!(true)),
            "{closed}"
        );
        Ok(())
    });
}

#[test]
fn a_message_that_is_not_the_users_own_is_named_by_whose_it_is() {
    driven(|d| {
        d.start_chat()?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "merhaba"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.call(
            "island.wait_for",
            json!({"selector": "#log", "text": "echo: merhaba", "timeout_ms": WAIT_MS}),
        )?;
        d.there("chat", "#go[data-act=\"send\"]")?;
        // v2 may draw the log anew at any moment and take the drawn message away: it is drawn
        // again until the page has named it.
        let mut named = Value::Null;
        for _ in 0..100 {
            d.chat(
                "if (!document.getElementById('fa-other')) { \
                   const u = document.createElement('div'); u.className = 'user'; u.id = 'fa-other'; \
                   const t = document.createElement('time'); const b = document.createElement('b'); \
                   b.textContent = 'Chat 9'; t.append(b, ' · 10:00'); \
                   u.append(t, 'selam'); document.getElementById('log').append(u); } return true;",
            )?;
            named = d.chat(
                "const o = document.getElementById('fa-other'); \
                 const mine = document.querySelector('#log > .user:not(#fa-other)'); \
                 return o && o.getAttribute('aria-label') ? \
                   [o.getAttribute('role'), o.getAttribute('aria-label'), \
                    mine.getAttribute('aria-label').split(',')[0]] : null;",
            )?;
            if !named.is_null() {
                break;
            }
        }
        assert_eq!(
            named,
            json!(["article", "Chat 9 · 10:00", "Sen"]),
            "the other's message by its name, the user's own as the user's"
        );
        Ok(())
    });
}

/// Bekleyenler (⌘I, UI-1.21): the queue is a named listbox with the keyboard when it opens, the
/// question in it an option that is selected (the listbox's active descendant); the picked one
/// is a named region with its card a group named by the question, and its answers are buttons
/// named by their words (the key letter beside each is hidden from a reader). The two the hub
/// does not take yet are off and say why in their title. The rail's place says how many wait.
#[test]
fn bekleyenler_says_what_a_screen_reader_needs() {
    driven(|d| {
        d.start_chat()?;
        d.call(
            "island.type",
            json!({"selector": "#input", "text": "permission please"}),
        )?;
        d.call("island.click", json!({"selector": "#go"}))?;
        d.there("chat", "button[data-act=\"decide\"].pri")?;
        d.there(
            "shell",
            "#root .ajan .fa-place[data-route=\"pending\"] .fa-count",
        )?;
        d.key(if cfg!(target_os = "macos") {
            "cmd-i"
        } else {
            "ctrl-i"
        })?;
        d.there("shell", "#root .fa-wq .fa-wq-lb [role=option]")?;
        let mut focus = Value::Null;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < until {
            focus = d.shell(
                "return document.activeElement === document.querySelector('#root .fa-wq .fa-wq-lb');",
            )?;
            if focus == true {
                break;
            }
        }
        assert_eq!(focus, true, "the list has not the keyboard");
        let tree = d.shell(AX_JS)?;
        sound(&tree, "Bekleyenler");
        node(&tree, "heading", "Bekleyenler");
        // (The tree's names join an element's parts with spaces: "Bekleyenler , 1".)
        let place = node(&tree, "button", "Bekleyenler")["name"].clone();
        assert!(
            place.as_str().is_some_and(|n| n.ends_with(", 1")),
            "{place}"
        );
        let list = node(&tree, "listbox", "Bekleyen kararlar");
        assert_eq!(list["focusable"], true, "{list}");
        let option = node(&tree, "option", "Dosya yazmak istiyor");
        assert_eq!(option["st"]["selected"], "true", "{option}");
        node(&tree, "region", "Kuyruk");
        node(&tree, "region", "Seçili istek");
        node(&tree, "group", "İzin ve soru · 1");
        node(&tree, "group", "Dosya yazmak istiyor");
        node(&tree, "note", "Kuyruk kısayolları");
        for name in ["Bir kez izin ver", "Reddet", "Sohbeti aç"] {
            let b = node(&tree, "button", name);
            assert_eq!(
                (&b["name"], &b["focusable"]),
                (&json!(name), &json!(true)),
                "{b}"
            );
        }
        let off = d.shell(
            "return JSON.stringify(['a', 's'].map((k) => { const b = document.querySelector(`#root .fa-wq [data-k=\"${k}\"]`); return [b.textContent, b.disabled, b.title]; }));",
        )?;
        let off: Value = serde_json::from_str(off.as_str().unwrap_or("[]")).unwrap_or_default();
        assert_eq!(
            off,
            json!([
                ["Hep izin verA", true, "Hub bunu şimdilik desteklemiyor"],
                ["SorS", true, "Hub bunu şimdilik desteklemiyor"]
            ])
        );
        Ok(())
    });
}

/// The owner card (98k3ly) for a keyboard and a reader: the user's terminal asks to add an MCP
/// server and the card comes in the app's own layer (not `confirm()`): an alert dialog, modal,
/// named by its title and described by what is asked; the card a group named by who asks and
/// what. The focus starts on "Reddet" (Escape its key, said by `aria-keyshortcuts`); "Onayla" is
/// a Tab stop with no key, off until the card is armed; Tab goes round the card's two buttons and
/// stays in the layer. Escape rejects the card: the terminal is refused, the layer goes and the
/// keyboard is back where it was.
#[test]
fn an_owner_card_is_answered_from_the_keyboard_and_said_to_a_reader() {
    const ASK_JS: &str = "const q = document.querySelector('body > .fa-owner .fa-owner-d'); \
         const a = document.activeElement; \
         if (!q) return { open: false, inLayer: !!(a && a.closest('.fa-owner')) }; \
         const name = document.getElementById(q.getAttribute('aria-labelledby')); \
         const says = document.getElementById(q.getAttribute('aria-describedby')); \
         const c = q.querySelector('.fa-oc'); \
         const yes = c.querySelector('.fa-oc-yes'); const no = c.querySelector('.fa-oc-no'); \
         return { open: true, role: q.getAttribute('role'), modal: q.getAttribute('aria-modal'), \
           name: name && name.textContent, says: says && says.textContent, \
           card: [c.getAttribute('role'), c.getAttribute('aria-label')], \
           no: [no.firstChild.textContent, no.getAttribute('aria-keyshortcuts'), no.tabIndex], \
           yes: [yes.firstChild.textContent, yes.getAttribute('aria-keyshortcuts'), yes.tabIndex, yes.getAttribute('aria-disabled')], \
           on: a && q.contains(a) ? a.dataset.k : null };";
    let s = common::Scratch::new();
    let drv = t01_driver::client::Scratch::new(s.dir.path()).unwrap();
    driven::driven_on(&s, &drv, None, "quit", |d| {
        d.there("shell", "#root .inbox")?;
        let got = s.terminal_asks(
            "mcpServers.add",
            json!({"name": "notlar", "command": "notlar-mcp"}),
        );
        d.there("shell", "body > .fa-owner .fa-oc[data-state=\"armed\"]")?;
        let q = d.shell(ASK_JS)?;
        let card = q["on"].as_str().unwrap_or_default().to_string();
        let id = card.strip_prefix("owner-reject:").unwrap_or_default();
        assert!(!id.is_empty(), "the focus is not on Reddet: {q}");
        assert_eq!(
            (&q["role"], &q["modal"], &q["name"]),
            (
                &json!("alertdialog"),
                &json!("true"),
                &json!("Onayın gerekiyor")
            ),
            "{q}"
        );
        assert!(
            q["says"]
                .as_str()
                .is_some_and(|t| t.contains("MCP sunucularını değiştirmek istiyor")),
            "the layer is not described: {q}"
        );
        assert_eq!(
            q["card"],
            json!(["group", "Terminal: MCP sunucusu eklemek istiyor"])
        );
        assert_eq!(q["no"], json!(["Reddet", "Escape", 0]), "{q}");
        assert_eq!(q["yes"], json!(["Onayla", null, 0, null]), "{q}");
        // Tab goes round the card's two buttons and stays in the layer.
        let mut seen = vec![q["on"].clone()];
        for _ in 0..2 {
            assert_eq!(d.shell(&press("Tab", "Tab", ""))?, true);
            seen.push(d.shell(ASK_JS)?["on"].clone());
        }
        assert_eq!(
            seen,
            [
                json!(format!("owner-reject:{id}")),
                json!(format!("owner-approve:{id}")),
                json!(format!("owner-reject:{id}"))
            ]
        );
        // Escape: rejected; the layer goes and the keyboard is not left in it.
        assert_eq!(d.shell(&press("Escape", "Escape", ""))?, true);
        assert_eq!(
            common::terminal_got(&got)?,
            Err("owner_card_rejected".to_string())
        );
        d.there("shell", "body:not(:has(.fa-owner))")?;
        assert_eq!(d.shell(ASK_JS)?, json!({"open": false, "inLayer": false}));
        Ok(())
    });
}
