// Where an update being put in place stands, for everything that shows it: the editor's progress
// notification and status bar item (updates.js), and the shell's bell and Ayarlar (shell/panels).
// updates.js sets it; the others read it and are told when it changes. Kept apart from updates.js
// so the shell's pages need nothing of the editor's to read it.
//
// The phases: idle (nothing), downloading, retrying (the link dropped or stalled; it goes on after
// a wait), verifying (size and checksum), installing (unpacked and checked, the script written),
// restarting (Faustian quits now), cancelled, failed.

const ACTIVE = ['downloading', 'retrying', 'verifying', 'installing', 'restarting'];

const WORDS = {
  tr: {
    downloading: 'Faustian {v} indiriliyor', retrying: 'Faustian {v} indiriliyor', verifying: 'Faustian {v} denetleniyor', installing: 'Faustian {v} kuruluyor',
    restarting: 'Faustian {v} kuruldu, yeniden başlıyor', cancelled: 'Faustian {v} indirmesi durduruldu', failed: 'Faustian {v} kurulamadı',
    perSec: '/sn', sec: 'sn', min: 'dk', hour: 'sa', retry: 'bağlantı koptu, {s} sn sonra kaldığı yerden sürüyor', starting: 'başlıyor…',
    resumeLater: 'yeniden “Kur ve yeniden başlat” denince kaldığı yerden sürer', checking: 'boyut ve SHA-256 denetleniyor', staging: 'açılıyor ve imzası denetleniyor',
  },
  en: {
    downloading: 'Downloading Faustian {v}', retrying: 'Downloading Faustian {v}', verifying: 'Checking Faustian {v}', installing: 'Installing Faustian {v}',
    restarting: 'Faustian {v} is installed, restarting', cancelled: 'The download of Faustian {v} was stopped', failed: 'Faustian {v} could not be installed',
    perSec: '/s', sec: 's', min: 'min', hour: 'h', retry: 'the connection dropped, going on in {s} s', starting: 'starting…',
    resumeLater: 'it goes on from there when you install again', checking: 'checking the size and SHA-256', staging: 'unpacking and checking its signature',
  },
};

let state = { phase: 'idle', version: '', received: 0, total: 0, speed: 0, eta: null, error: '', retry: 0, wait: 0, startedAt: 0, at: 0 };
const listeners = new Set();
let focusers = [];
let canceller = null;

/** The state now (a copy). */
const get = () => ({ ...state });
const active = (s = state) => ACTIVE.includes(s.phase);

/** Changes the state and tells the listeners; a new phase from idle starts the clock. */
function set(next) {
  const before = state.phase;
  state = { ...state, ...next, at: Date.now() };
  if (next.phase && !active({ phase: before }) && active(state)) { state.startedAt = Date.now(); }
  for (const fn of [...listeners]) { try { fn(get(), before); } catch { /* a listener's own trouble */ } }
}

/** Calls `fn(state, phaseBefore)` on every change; returns a disposable. */
function onChange(fn) { listeners.add(fn); return { dispose: () => listeners.delete(fn) }; }

/** What stops the running download (updates.js sets it while one runs). */
function setCanceller(fn) { canceller = typeof fn === 'function' ? fn : null; }
function cancel() { if (canceller && active()) { canceller(); return true; } return false; }

/**
 * Ways to bring the progress before the user's eyes, tried in turn until one says it did: the
 * shell opens its bell while it draws an area; `last`, the editor shows its notifications.
 */
function addFocuser(fn, last = false) {
  if (last) { focusers.push(fn); } else { focusers.unshift(fn); }
  return { dispose: () => { focusers = focusers.filter((f) => f !== fn); } };
}
async function focus() {
  for (const fn of [...focusers]) { try { if (await fn(get())) { return true; } } catch { /* the next one */ } }
  return false;
}

/** 209715200 → "200"; under 10 MB with one decimal. */
function mb(bytes) {
  const v = bytes / (1024 * 1024);
  return v < 10 ? (Math.round(v * 10) / 10).toString() : String(Math.round(v));
}
/** A speed: "350 KB/sn", "1.2 MB/sn". */
function rate(bps, lang = 'tr') {
  const w = WORDS[lang] || WORDS.en;
  if (!(bps > 0)) { return ''; }
  if (bps < 1024 * 1024) { return `${Math.max(1, Math.round(bps / 1024))} KB${w.perSec}`; }
  return `${(Math.round(bps / (1024 * 1024) * 10) / 10)} MB${w.perSec}`;
}
/** A time left: "~40 sn", "~4 dk", "~1 sa 20 dk". */
function eta(seconds, lang = 'tr') {
  const w = WORDS[lang] || WORDS.en;
  if (seconds == null || !Number.isFinite(seconds)) { return ''; }
  const s = Math.max(1, Math.round(seconds));
  if (s < 60) { return `~${s} ${w.sec}`; }
  const m = Math.round(s / 60);
  if (m < 60) { return `~${m} ${w.min}`; }
  return `~${Math.floor(m / 60)} ${w.hour}${m % 60 ? ` ${m % 60} ${w.min}` : ''}`;
}

/** The figures alone: "130 / 209 MB · 350 KB/sn · ~4 dk" (what is known of them). */
function detail(s = state, lang = 'tr') {
  const w = WORDS[lang] || WORDS.en;
  if (s.phase === 'retrying') { return [s.total ? `${mb(s.received)} / ${mb(s.total)} MB` : `${mb(s.received)} MB`, w.retry.replace('{s}', Math.round((s.wait || 0) / 1000))].join(' · '); }
  if (s.phase === 'verifying') { return w.checking; }
  if (s.phase === 'installing') { return w.staging; }
  if (s.phase === 'cancelled') { return w.resumeLater; }
  if (s.phase === 'failed') { return s.error || ''; }
  if (s.phase !== 'downloading') { return ''; }
  if (!s.received && !s.total) { return w.starting; }
  return [s.total ? `${mb(s.received)} / ${mb(s.total)} MB` : `${mb(s.received)} MB`, rate(s.speed, lang), eta(s.eta, lang)].filter(Boolean).join(' · ');
}

/** The heading: "Faustian 2.0.0-beta.20 indiriliyor". */
function title(s = state, lang = 'tr') {
  const w = WORDS[lang] || WORDS.en;
  return (w[s.phase] || w.downloading).replace('{v}', s.version || '');
}

/** The whole line: "Faustian 2.0.0-beta.20 indiriliyor — 130 / 209 MB · 350 KB/sn · ~4 dk". */
function text(s = state, lang = 'tr') {
  const d = detail(s, lang);
  return d ? `${title(s, lang)} — ${d}` : title(s, lang);
}

/** How much is done, 0..100 (null while the size is not known). */
function percent(s = state) {
  if (['verifying', 'installing', 'restarting'].includes(s.phase)) { return 100; }
  return s.total > 0 ? Math.max(0, Math.min(100, Math.floor((s.received / s.total) * 100))) : null;
}

/** Whether a toast's text is the editor's progress notification of this update (the bell shows its own row). */
function isProgressText(textOf) {
  return active() && !!state.version && String(textOf || '').includes(`Faustian ${state.version}`);
}

/** For tests: back to nothing. */
function reset() { state = { phase: 'idle', version: '', received: 0, total: 0, speed: 0, eta: null, error: '', retry: 0, wait: 0, startedAt: 0, at: 0 }; canceller = null; focusers = []; listeners.clear(); }

module.exports = { get, set, onChange, active, cancel, setCanceller, addFocuser, focus, mb, rate, eta, detail, title, text, percent, isProgressText, reset, ACTIVE };
