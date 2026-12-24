// The clipboard of the shell's sandboxed frames: the page's side (media/shell/clip.js) passes the
// editor's copy, cut, paste and select all on to the frame with the focus, pastes for a frame's ⌘V,
// and gives a frame the focus back when the window comes back; a chat frame's side
// (media/shell/chat-clip.js) does them, and does the clipboard keys pressed in it (which never reach
// the editor, nor on macOS its Edit menu); the review's document frame copies and selects all. All run
// here in small stand-ins for their documents.
// Run: node test/shell-clipboard.test.js
const fs = require('fs');
const path = require('path');
const vm = require('vm');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
// With Unix line ends, as a Windows checkout has CRLF.
const read = (...p) => fs.readFileSync(path.join(ROOT, ...p), 'utf8').replace(/\r\n/g, '\n');

/** Something events are sent to, as a node or a window is. */
function target(extra = {}) {
  const on = {};
  return Object.assign({
    addEventListener: (type, fn) => { (on[type] = on[type] || []).push(fn); },
    dispatchEvent(e) { e.target = e.target || this; for (const fn of on[e.type] || []) { fn(e); } return !e.defaultPrevented; },
  }, extra);
}
/** An event that can be prevented. */
const event = (type, init = {}) => ({ type, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, ...init });

// ------------------------------------------------------------ the page's side

function page() {
  const sent = [];
  const frame = (name) => { const f = target({ tagName: 'IFRAME', name, contentWindow: { postMessage: (m) => sent.push([name, m]) }, getBoundingClientRect: () => ({ left: 100, top: 50 }) }); return f; };
  const chat = frame('chat');
  const other = frame('other');
  const commands = [];
  const doc = target({ body: { tagName: 'BODY' }, documentElement: { tagName: 'HTML' }, activeElement: null, execCommand: (c) => { commands.push(c); return true; } });
  doc.activeElement = doc.body;
  const win = target();
  const copied = [];
  const timers = [];
  let now = 1e6;
  const focusedFrames = [];
  for (const f of [chat, other]) { Object.assign(f, { isConnected: true, getClientRects: () => [1], focus() { focusedFrames.push(f.name); doc.activeElement = f; } }); }
  class MouseEvent { constructor(type, init) { Object.assign(this, event(type), init); } }
  const userActivation = { isActive: true };
  // A stand-in parser: tags dropped, <br> and block ends as line breaks (what clip.js asks of the real one).
  class DOMParser { parseFromString(html) { const text = html.replace(/<script[\s\S]*?<\/script>/gi, '').replace(/<br\s*\/?>/gi, '\n').replace(/<\/(p|div|li)>/gi, '\n').replace(/<[^>]+>/g, '');
    return { querySelectorAll: () => [], body: { textContent: text } }; } }
  const ctx = { window: win, document: doc, navigator: { userActivation }, DOMParser, MouseEvent, Number, String, setTimeout: (fn) => timers.push(fn), Date: { now: () => now } };
  vm.runInNewContext(read('media', 'shell', 'clip.js'), ctx);
  win.FaustianClip(() => [chat], (t) => copied.push(t));
  const flush = () => { while (timers.length) { timers.shift()(); } };
  return { doc, win, chat, other, sent, copied, commands, focusedFrames, flush, userActivation, later: (ms) => { now += ms; } };
}

{
  const p = page();
  const clip = (type, init) => { const e = event(type, init); p.doc.dispatchEvent(e); return e; };
  const data = (text, files = []) => ({ clipboardData: { getData: (t) => (t === 'text/plain' ? text : ''), files } });

  let e = clip('copy');
  check('the focus in the page itself: its copy is the editor\'s own, untouched', !e.defaultPrevented && p.sent.length === 0);

  p.doc.activeElement = p.chat;
  e = clip('copy');
  check('the focus in a chat frame: the copy goes to that frame, and nothing of the page is copied', e.defaultPrevented && p.sent.length === 1 && p.sent[0][0] === 'chat' && p.sent[0][1].faustianClip.op === 'copy', p.sent);
  clip('cut');
  check('… so does a cut', p.sent[1][1].faustianClip.op === 'cut');
  const picture = { name: 'image.png' };
  e = clip('paste', data('hello\nworld', [picture]));
  const pasted = p.sent[2][1].faustianClip;
  check('… and a paste, with its text and its files (a picture pasted)', e.defaultPrevented && pasted.op === 'paste' && pasted.text === 'hello\nworld' && pasted.files.length === 1 && pasted.files[0] === picture, pasted);

  e = clip('selectstart', { target: p.doc.body });
  check('select all (it starts on the page\'s body) selects in the chat, not the page', e.defaultPrevented && p.sent[3][1].faustianClip.op === 'selectAll');
  e = clip('selectstart', { target: { tagName: 'P' } });
  check('a selection started on some text is not taken for select all', !e.defaultPrevented && p.sent.length === 4);

  p.doc.activeElement = p.other;
  e = clip('paste', data('x'));
  check('a frame that is not served gets nothing', !e.defaultPrevented && p.sent.length === 4);

  // What the frames say back: a document's copied text, a right click.
  const said = (source, faustianClip) => p.win.dispatchEvent(event('message', { source, data: { faustianClip } }));
  said(p.chat.contentWindow, { op: 'copied', text: 'Satır toplamları' });
  said(p.other.contentWindow, { op: 'copied', text: 'from elsewhere' });
  said(p.chat.contentWindow, { op: 'copied', text: 7 });
  check('a served frame\'s copied text goes to the clipboard; another frame\'s does not', p.copied.length === 1 && p.copied[0] === 'Satır toplamları', p.copied);
  const menus = [];
  p.chat.addEventListener('contextmenu', (m) => menus.push(m));
  said(p.chat.contentWindow, { op: 'menu', x: 20, y: 30 });
  said(p.chat.contentWindow, { op: 'menu', x: 'a', y: 1 });
  said(p.other.contentWindow, { op: 'menu', x: 1, y: 1 });
  check('a right click in a chat opens the editor\'s menu over it, where it was in the page', menus.length === 1 && menus[0].clientX === 120 && menus[0].clientY === 80 && menus[0].bubbles, menus);
}

// ------------------------------------------------------------ a chat frame's side

function chatFrame({ commands = false, mac = true } = {}) {
  const toParent = [];
  const parent = { postMessage: (m) => toParent.push(m) };
  const inputEvents = [];
  const input = target({ id: 'input', value: '', selectionStart: 0, selectionEnd: 0, selected: false,
    setRangeText(text, a, b) { this.value = this.value.slice(0, a) + text + this.value.slice(b); this.selectionStart = this.selectionEnd = a + text.length; },
    select() { this.selectionStart = 0; this.selectionEnd = this.value.length; },
    focus() { doc.activeElement = this; this.dispatchEvent(event('focus')); },
    blur() { doc.activeElement = null; this.dispatchEvent(event('blur')); } });
  input.addEventListener('input', (e) => inputEvents.push(e));
  const pastes = [];
  input.addEventListener('paste', (e) => pastes.push(e));
  const log = { id: 'log' };
  let selection = '';
  const ranges = [];
  const doc = target({ activeElement: null, getElementById: (id) => ({ log, input })[id] || null,
    createRange: () => ({ selectNodeContents(n) { this.node = n; } }),
    // A stand-in without the browser's editing commands: the frame writes into the box itself.
    execCommand: (c) => { ran.push(c); return commands; }, hasFocus: () => hasFocus });
  const ran = [];
  let hasFocus = true;
  const timers = [];
  let now = 1e6;
  const win = target({ parent, getSelection: () => ({ toString: () => selection, removeAllRanges: () => { ranges.length = 0; }, addRange: (r) => ranges.push(r) }) });
  class File { constructor(name) { this.name = name; } }
  class DataTransfer { constructor() { const list = []; this.files = list; this.items = { add: (f) => list.push(f) }; } }
  class ClipboardEvent { constructor(type, init) { Object.assign(this, event(type), init); } }
  class Event { constructor(type, init) { Object.assign(this, event(type), init); } }
  vm.runInNewContext(read('media', 'shell', 'chat-clip.js'), { window: win, document: doc, navigator: { platform: mac ? 'MacIntel' : 'Win32' }, File, DataTransfer, ClipboardEvent, Event, String, Array, setTimeout: (fn) => timers.push(fn), Date: { now: () => now } });
  const flush = () => { while (timers.length) { timers.shift()(); } };
  /** A key pressed in the frame: [the event, whether it went on to chat.js's own listeners]. */
  const press = (init) => { const e = event('keydown', { key: '', code: '', metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, stopped: false, stopPropagation() { this.stopped = true; }, ...init }); win.dispatchEvent(e); return e; };
  const order = (faustianClip, source = parent) => win.dispatchEvent(event('message', { source, data: { faustianClip } }));
  const copies = () => toParent.filter((m) => m.faustianChat && m.msg.type === 'copy').map((m) => m.msg.text);
  return { win, doc, input, log, toParent, inputEvents, pastes, ranges, order, copies, File, setSelection: (s) => { selection = s; }, parent, press, ran, flush,
    clips: () => toParent.filter((m) => m.faustianClip).map((m) => m.faustianClip.op), setHasFocus: (v) => { hasFocus = v; }, later: (ms) => { now += ms; } };
}

{
  const f = chatFrame();
  f.setSelection('export const roundMoney = (n) => n;');
  f.order({ op: 'copy' });
  check('copy in the chat\'s text: the selection goes to the editor\'s clipboard (the `copy` message)', f.copies().length === 1 && f.copies()[0] === 'export const roundMoney = (n) => n;', f.toParent);
  f.order({ op: 'copy' }, { postMessage() {} });
  check('… only when the shell\'s page asks', f.copies().length === 1);
  f.setSelection('');
  f.order({ op: 'copy' });
  check('nothing selected: nothing copied (the clipboard keeps what it had)', f.copies().length === 1);

  // The message box.
  f.doc.activeElement = f.input;
  Object.assign(f.input, { value: 'alpha beta gamma', selectionStart: 6, selectionEnd: 10 });
  f.order({ op: 'copy' });
  check('copy in the message box: its selected text', f.copies()[1] === 'beta', f.copies());
  f.order({ op: 'cut' });
  check('cut in the message box: copied, and gone from the box, which hears of it', f.copies()[2] === 'beta' && f.input.value === 'alpha  gamma' && f.inputEvents.length === 1, f.input.value);
  Object.assign(f.input, { selectionStart: 6, selectionEnd: 6 });
  f.order({ op: 'paste', text: 'beta', files: [] });
  check('paste: the text goes in where the cursor is, once', f.input.value === 'alpha beta gamma' && f.input.selectionStart === 10 && f.inputEvents.length === 2, f.input.value);
  const shot = new f.File('image.png');
  f.order({ op: 'paste', text: '', files: [shot] });
  check('paste of a picture: the box gets it as a paste of a file, which chat.js keeps', f.pastes.length === 1 && f.pastes[0].clipboardData.files[0] === shot && f.input.value === 'alpha beta gamma', f.pastes.length);
  f.order({ op: 'paste', text: 'x', files: [{ name: 'not a file' }] });
  check('… what is not a file is not taken for one: the text goes in', f.pastes.length === 1 && f.input.value === 'alpha betax gamma', f.input.value);
  f.order({ op: 'selectAll' });
  check('select all in the message box: its whole text', f.input.selectionStart === 0 && f.input.selectionEnd === f.input.value.length);

  // Out of the box: a paste goes nowhere, select all takes the chat's text.
  f.doc.activeElement = null;
  const before = f.input.value;
  f.order({ op: 'paste', text: 'nowhere' });
  check('paste with the focus out of the box changes nothing', f.input.value === before);
  f.order({ op: 'selectAll' });
  check('select all out of the box selects the chat\'s text', f.ranges.length === 1 && f.ranges[0].node === f.log);

  // A right click: the editor's menu, asked of the page.
  const e = event('contextmenu', { clientX: 12, clientY: 34 });
  f.doc.dispatchEvent(e);
  const menu = f.toParent.find((m) => m.faustianClip && m.faustianClip.op === 'menu');
  check('a right click asks the page for the editor\'s menu, at the click', e.defaultPrevented && menu && menu.faustianClip.x === 12 && menu.faustianClip.y === 34, f.toParent);
}

{
  // In the real page the browser's own editing command writes into the box (and keeps undo).
  const f = chatFrame({ commands: true });
  f.doc.activeElement = f.input;
  Object.assign(f.input, { value: 'ab', selectionStart: 2, selectionEnd: 2 });
  f.order({ op: 'paste', text: 'cd' });
  check('with the browser\'s editing commands the frame does not write the text a second time', f.input.value === 'ab' && f.inputEvents.length === 0);
}

// ------------------------------------------------------------ the keys pressed in a chat's frame
// They never reach the editor (nor, on macOS, its Edit menu): the frame does them on the key.

{
  const key = vm.runInNewContext(`${read('media', 'shell', 'chat-clip.js')}; window.FaustianClipKey`, { window: {}, document: { getElementById: () => null }, navigator: { platform: 'MacIntel' } });
  const k = (spec, extra = {}) => {
    const parts = spec.split('+');
    const last = parts.pop();
    return { key: last, code: /^[a-z]$/.test(last) ? `Key${last.toUpperCase()}` : last, metaKey: parts.includes('meta'), ctrlKey: parts.includes('ctrl'), shiftKey: parts.includes('shift'), altKey: parts.includes('alt'), ...extra };
  };
  const table = [
    // [keys, on macOS, on Windows and Linux]
    ['meta+v', 'paste', null], ['ctrl+v', null, 'paste'], ['meta+shift+v', 'paste', null], ['ctrl+shift+v', null, 'paste'],
    ['meta+c', 'copy', null], ['ctrl+c', null, 'copy'], ['meta+x', 'cut', null], ['ctrl+x', null, 'cut'],
    ['meta+a', 'selectAll', null], ['ctrl+a', null, 'selectAll'], ['meta+shift+a', null, null],
    ['meta+z', 'undo', null], ['ctrl+z', null, 'undo'], ['meta+shift+z', 'redo', null], ['ctrl+shift+z', null, 'redo'],
    ['ctrl+y', null, 'redo'], ['meta+y', null, null],
    ['shift+Insert', null, 'paste'], ['ctrl+Insert', null, 'copy'], ['shift+Delete', null, 'cut'],
    ['meta+alt+v', null, null], ['ctrl+alt+v', null, null], ['meta+ctrl+v', null, null], ['v', null, null], ['meta+j', null, null],
  ];
  const wrong = [];
  for (const [spec, mac, other] of table) {
    if (key(k(spec), true) !== mac) { wrong.push([spec, 'mac', key(k(spec), true)]); }
    if (key(k(spec), false) !== other) { wrong.push([spec, 'other', key(k(spec), false)]); }
  }
  check('which key is which command: ⌘ on macOS, Ctrl (and Shift+Insert, Ctrl+Insert, Shift+Delete) on Windows and Linux', wrong.length === 0, wrong);
  check('a key in the middle of typing a composed letter is left alone', key(k('meta+v', { isComposing: true }), true) === null);
  check('a keyboard without Latin letters: the key\'s place counts (⌘V on a Russian layout)', key({ key: 'м', code: 'KeyV', metaKey: true }, true) === 'paste');
  check('the letter as typed counts (a Turkish F keyboard puts V elsewhere)', key({ key: 'v', code: 'KeyB', metaKey: true }, true) === 'paste');
  check('… and a Latin letter that is no command is none, wherever it is (⌘Ö on Turkish F, in X\'s place)', key({ key: 'ö', code: 'KeyX', metaKey: true }, true) === null && key({ key: 'ş', code: 'KeyV', ctrlKey: true }, false) === null);
}

{
  const f = chatFrame({ commands: true });
  f.input.focus();
  Object.assign(f.input, { value: 'merhaba', selectionStart: 7, selectionEnd: 7 });
  let e = f.press({ key: 'v', code: 'KeyV', metaKey: true });
  check('⌘V in the message box: the frame asks the page to paste (it may not read the clipboard), and the key goes no further',
    e.defaultPrevented && e.stopped && f.clips().filter((c) => c === 'pasteKey').length === 1 && f.input.value === 'merhaba', f.toParent);
  f.order({ op: 'paste', text: ' dünya\nikinci satır', files: [] });
  check('… the page\'s paste comes back and goes in, once, as typing (undo keeps it)', f.ran.filter((c) => c === 'insertText').length === 1, f.ran);
  const big = 'ş'.repeat(100 * 1024);
  f.order({ op: 'paste', text: big, files: [] });
  check('… a large paste (100 KB) as well', f.ran.filter((c) => c === 'insertText').length === 2);

  Object.assign(f.input, { value: 'alpha beta', selectionStart: 6, selectionEnd: 10 });
  e = f.press({ key: 'c', code: 'KeyC', metaKey: true });
  check('⌘C in the message box copies its selection through the editor', e.defaultPrevented && e.stopped && f.copies().slice(-1)[0] === 'beta', f.copies());
  e = f.press({ key: 'x', code: 'KeyX', metaKey: true });
  check('⌘X copies it and deletes it as typing would', e.defaultPrevented && f.copies().slice(-1)[0] === 'beta' && f.ran.includes('delete'), f.ran);
  Object.assign(f.input, { selectionStart: 3, selectionEnd: 3 });
  const copiesBefore = f.copies().length;
  e = f.press({ key: 'c', code: 'KeyC', metaKey: true });
  check('⌘C with nothing selected copies nothing (the clipboard keeps what it had)', !e.defaultPrevented && f.copies().length === copiesBefore);
  e = f.press({ key: 'a', code: 'KeyA', metaKey: true });
  check('⌘A selects the whole message box', e.defaultPrevented && f.input.selectionStart === 0 && f.input.selectionEnd === f.input.value.length);
  e = f.press({ key: 'z', code: 'KeyZ', metaKey: true });
  check('⌘Z undoes in the message box', e.defaultPrevented && f.ran.slice(-1)[0] === 'undo', f.ran);
  e = f.press({ key: 'z', code: 'KeyZ', metaKey: true, shiftKey: true });
  check('⇧⌘Z redoes', e.defaultPrevented && f.ran.slice(-1)[0] === 'redo', f.ran);
  e = f.press({ key: 'Enter' });
  check('other keys are the chat\'s own (Enter sends)', !e.defaultPrevented && !e.stopped);

  // Out of the message box: the chat's text.
  f.input.blur();
  f.setSelection('const şey = 1;\nconsole.log(şey);');
  e = f.press({ key: 'c', code: 'KeyC', metaKey: true });
  check('⌘C on the chat\'s text (a message, a code block, several messages) copies the selection, once', e.defaultPrevented && e.stopped && f.copies().slice(-1)[0] === 'const şey = 1;\nconsole.log(şey);');
  e = f.press({ key: 'a', code: 'KeyA', metaKey: true });
  check('⌘A out of the box selects the chat\'s text', e.defaultPrevented && f.ranges.length === 1 && f.ranges[0].node === f.log);
  const asked = f.clips().filter((c) => c === 'pasteKey').length;
  e = f.press({ key: 'v', code: 'KeyV', metaKey: true });
  check('⌘V out of the box pastes nowhere', !e.defaultPrevented && f.clips().filter((c) => c === 'pasteKey').length === asked);
  e = f.press({ key: 'z', code: 'KeyZ', metaKey: true });
  check('⌘Z out of the box is left alone', !e.defaultPrevented);
}

{
  const f = chatFrame({ commands: true, mac: false });
  f.input.focus();
  const keys = [{ key: 'v', code: 'KeyV', ctrlKey: true }, { key: 'Insert', code: 'Insert', shiftKey: true }, { key: 'c', code: 'KeyC', ctrlKey: true }, { key: 'x', code: 'KeyX', ctrlKey: true }, { key: 'a', code: 'KeyA', ctrlKey: true }, { key: 'z', code: 'KeyZ', ctrlKey: true }, { key: 'y', code: 'KeyY', ctrlKey: true }];
  Object.assign(f.input, { value: 'abc', selectionStart: 0, selectionEnd: 3 });
  const taken = keys.map((k) => f.press(k)).filter((e) => e.defaultPrevented || e.stopped);
  check('Windows and Linux: the Ctrl keys are left to the browser, which does them in the frame itself', taken.length === 0 && !f.clips().includes('pasteKey') && f.ran.length === 0 && f.copies().length === 0, f.toParent);
}

{
  // The page's side of a key's paste: it pastes in its own document, whose paste goes to the frame.
  const p = page();
  const said = (source, faustianClip) => p.win.dispatchEvent(event('message', { source, data: { faustianClip } }));
  said(p.chat.contentWindow, { op: 'pasteKey' });
  check('a paste asked by a frame without the focus is not done', p.commands.length === 0);
  p.doc.activeElement = p.chat;
  said(p.other.contentWindow, { op: 'pasteKey' });
  check('… nor one asked by a frame that is not served', p.commands.length === 0);
  p.userActivation.isActive = false;
  said(p.chat.contentWindow, { op: 'pasteKey' });
  check('… nor one with no key really pressed (a script in the frame cannot read the clipboard by asking)', p.commands.length === 0);
  p.userActivation.isActive = true;
  said(p.chat.contentWindow, { op: 'pasteKey' });
  check('the focused chat\'s ⌘V: the page pastes in its own document', p.commands.length === 1 && p.commands[0] === 'paste', p.commands);
  const e = event('paste', { clipboardData: { getData: (t) => (t === 'text/plain' ? 'düz metin' : '<b>kalın</b>'), files: [] } });
  p.doc.dispatchEvent(e);
  const last = p.sent.slice(-1)[0];
  check('… and that paste goes to the chat as plain text (a browser\'s rich text loses its formatting)', e.defaultPrevented && last[0] === 'chat' && last[1].faustianClip.op === 'paste' && last[1].faustianClip.text === 'düz metin', last);
  const h = event('paste', { clipboardData: { getData: (t) => (t === 'text/html' ? '<p>bir <b>iki</b></p><p>üç<br>dört</p><script>alert(1)</script>' : ''), files: [] } });
  p.doc.dispatchEvent(h);
  const html = p.sent.slice(-1)[0][1].faustianClip;
  check('… copied HTML with no plain text goes in as its text, with its lines', html.text === 'bir iki\nüç\ndört', html);
}

// ------------------------------------------------------------ the focus, when the window comes back

{
  const p = page();
  const said = (source, faustianClip) => p.win.dispatchEvent(event('message', { source, data: { faustianClip } }));
  // The focus goes into the chat (the page's window loses it to the frame), then the app is left.
  p.doc.activeElement = p.chat;
  p.win.dispatchEvent(event('blur', { target: p.win }));
  // Back: the editor focuses the page, whose body has the focus.
  p.doc.activeElement = p.doc.body;
  p.win.dispatchEvent(event('focus', { target: p.win }));
  p.flush();
  check('the window back: the chat frame that had the focus gets it again', p.focusedFrames.join() === 'chat', p.focusedFrames);
  p.doc.activeElement = p.doc.body;
  p.win.dispatchEvent(event('focus', { target: p.win }));
  p.flush();
  check('… every time it comes back', p.focusedFrames.join() === 'chat,chat', p.focusedFrames);
  p.doc.activeElement = p.doc.body;
  p.doc.dispatchEvent(event('pointerdown'));
  p.win.dispatchEvent(event('focus', { target: p.win }));
  p.flush();
  check('… but not when it came back by a click (the click says where the focus goes)', p.focusedFrames.length === 2);
  p.later(1000);
  p.doc.activeElement = p.doc.body;
  p.win.dispatchEvent(event('focus', { target: p.win }));
  p.flush();
  check('… nor later, once a click in the page (a row, empty space) has left the chat', p.focusedFrames.length === 2);
  said(p.chat.contentWindow, { op: 'focus' });
  p.later(1000);
  const search = { tagName: 'INPUT' };
  p.doc.dispatchEvent(event('focusin', { target: search }));
  p.doc.activeElement = p.doc.body;
  p.win.dispatchEvent(event('focus', { target: p.win }));
  p.flush();
  check('… nor after something of the page itself had the focus', p.focusedFrames.length === 2);
  said(p.chat.contentWindow, { op: 'focus' });
  p.win.dispatchEvent(event('focus', { target: p.win }));
  p.flush();
  check('a frame that says it took the focus is the one to get it back', p.focusedFrames.length === 3);
  p.doc.activeElement = search;
  p.win.dispatchEvent(event('focus', { target: p.win }));
  p.flush();
  check('the page\'s own focus is never taken away', p.focusedFrames.length === 3 && p.doc.activeElement === search);
}

{
  const f = chatFrame();
  f.input.focus();
  // The app is left: the box loses the focus with the frame.
  f.setHasFocus(false);
  f.input.blur();
  f.setHasFocus(true);
  f.win.dispatchEvent(event('focus', { target: f.win }));
  f.flush();
  check('the frame given the focus back puts it back in the message box, and tells the page it has it', f.doc.activeElement === f.input && f.clips().includes('focus'));
  // A click on a message, in the frame: the box is left for good.
  f.input.blur();
  f.win.dispatchEvent(event('focus', { target: f.win }));
  f.flush();
  check('… not when the box was left for the chat\'s text', f.doc.activeElement !== f.input);
}

// ------------------------------------------------------------ the review's document frame
{
  const src = read('media', 'shell', 'areas', 'ajanlar.js');
  const body = src.match(/const DOC_CLIP = `([\s\S]*?)`;\n/)[1];
  for (const MAC of [true, false]) {
    const script = new Function('MAC', `return \`${body}\`;`)(MAC);
    const toParent = [];
    const parent = { postMessage: (m) => toParent.push(m) };
    const win = target({ parent });
    let selection = 'Satır toplamları';
    let all = 0;
    vm.runInNewContext(script.replace(/\baddEventListener\(/g, 'window.addEventListener('), { window: win, parent, document: { body: {} }, getSelection: () => ({ toString: () => selection, selectAllChildren: () => { all++; } }), String });
    const key = (init) => { const e = event('keydown', { key: '', metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, ...init }); win.dispatchEvent(e); return e; };
    const mod = MAC ? { metaKey: true } : { ctrlKey: true };
    if (!MAC) {
      const e = key({ key: 'c', ...mod });
      check('the review\'s document on Windows and Linux: Ctrl+C is the browser\'s own', !e.defaultPrevented && toParent.length === 0);
      continue;
    }
    let e = key({ key: 'c', ...mod });
    check('the review\'s document: ⌘C copies the selection through the page', e.defaultPrevented && toParent.length === 1 && toParent[0].faustianClip.op === 'copied' && toParent[0].faustianClip.text === 'Satır toplamları', toParent);
    e = key({ key: 'a', ...mod });
    check('… ⌘A selects the document', e.defaultPrevented && all === 1);
    selection = '';
    e = key({ key: 'c', ...mod });
    check('… nothing selected, nothing copied', !e.defaultPrevented && toParent.length === 1);
    e = key({ key: 'c', ctrlKey: true });
    check('… Ctrl+C on macOS is not a copy', !e.defaultPrevented);
  }
}

// ------------------------------------------------------------ where the parts are put
{
  const shell = read('shell', 'window.js');
  check('the shell page loads the relay after its own script', /'shell\.js'\)\}"><\/script>\s*\n\s*<script nonce="\$\{nonce\}" src="\$\{asset\(root, 'clip\.js'\)\}">/.test(shell));
  check('Kod\'s pages load it too (the dock\'s chat)', /asset\('shell', 'clip\.js'\)/.test(read('shell', 'kod.js')));
  const aj = read('media', 'shell', 'areas', 'ajanlar.js');
  check('Ajanlar serves its chat frames and the review\'s document frames', /window\.FaustianClip\(\(\) => \[\.\.\.\[\.\.\.frames\.values\(\)\]\.map\(\(f\) => f\.frame\), \.\.\.document\.querySelectorAll\('iframe\.a-docframe'\)\]/.test(aj));
  check('the review\'s document frame runs only the page\'s own script (its nonce)', /className = 'a-docframe'/.test(aj) && /<script nonce="\$\{NONCE\}">\$\{DOC_CLIP\}/.test(aj) && !/'[^'\n]*allow-same-origin/.test(aj));
  check('the dock serves its chat frames', /window\.FaustianClip\(\(\) => \[\.\.\.frames\.values\(\)\]\.map\(\(f\) => f\.frame\)\)/.test(read('media', 'shell', 'kod', 'dock.js')));
  check('the classic chat tab does not get the frame\'s part (the editor does its clipboard there)', !/chat-clip/.test(read('chatview.js')) && !/chat-clip/.test(read('extension.js')));
}

console.log(`\nshell-clipboard: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
