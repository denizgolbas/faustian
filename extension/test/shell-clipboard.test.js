// The clipboard of the shell's sandboxed frames: the page's side (media/shell/clip.js) passes the
// editor's copy, cut, paste and select all on to the frame with the focus, and a chat frame's side
// (media/shell/chat-clip.js) does them, both run here in small stand-ins for their documents. The
// editor runs these on the webview's own page (⌘C ⌘X ⌘V ⌘A on macOS, its right-click menu), so
// in a chat's frame they did nothing.
// Run: node test/shell-clipboard.test.js
const fs = require('fs');
const path = require('path');
const vm = require('vm');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const read = (...p) => fs.readFileSync(path.join(ROOT, ...p), 'utf8');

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
  const doc = target({ body: { tagName: 'BODY' }, documentElement: { tagName: 'HTML' }, activeElement: null });
  doc.activeElement = doc.body;
  const win = target();
  const copied = [];
  class MouseEvent { constructor(type, init) { Object.assign(this, event(type), init); } }
  const ctx = { window: win, document: doc, MouseEvent, Number };
  vm.runInNewContext(read('media', 'shell', 'clip.js'), ctx);
  win.FaustianClip(() => [chat], (t) => copied.push(t));
  return { doc, win, chat, other, sent, copied };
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

function chatFrame({ commands = false } = {}) {
  const toParent = [];
  const parent = { postMessage: (m) => toParent.push(m) };
  const inputEvents = [];
  const input = target({ id: 'input', value: '', selectionStart: 0, selectionEnd: 0, selected: false,
    setRangeText(text, a, b) { this.value = this.value.slice(0, a) + text + this.value.slice(b); this.selectionStart = this.selectionEnd = a + text.length; },
    select() { this.selectionStart = 0; this.selectionEnd = this.value.length; } });
  input.addEventListener('input', (e) => inputEvents.push(e));
  const pastes = [];
  input.addEventListener('paste', (e) => pastes.push(e));
  const log = { id: 'log' };
  let selection = '';
  const ranges = [];
  const doc = target({ activeElement: null, getElementById: (id) => ({ log, input })[id] || null,
    createRange: () => ({ selectNodeContents(n) { this.node = n; } }),
    // A stand-in without the browser's editing commands: the frame writes into the box itself.
    execCommand: () => commands });
  const win = target({ parent, getSelection: () => ({ toString: () => selection, removeAllRanges: () => { ranges.length = 0; }, addRange: (r) => ranges.push(r) }) });
  class File { constructor(name) { this.name = name; } }
  class DataTransfer { constructor() { const list = []; this.files = list; this.items = { add: (f) => list.push(f) }; } }
  class ClipboardEvent { constructor(type, init) { Object.assign(this, event(type), init); } }
  class Event { constructor(type, init) { Object.assign(this, event(type), init); } }
  vm.runInNewContext(read('media', 'shell', 'chat-clip.js'), { window: win, document: doc, File, DataTransfer, ClipboardEvent, Event, String, Array });
  const order = (faustianClip, source = parent) => win.dispatchEvent(event('message', { source, data: { faustianClip } }));
  const copies = () => toParent.filter((m) => m.faustianChat && m.msg.type === 'copy').map((m) => m.msg.text);
  return { win, doc, input, log, toParent, inputEvents, pastes, ranges, order, copies, File, setSelection: (s) => { selection = s; }, parent };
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
