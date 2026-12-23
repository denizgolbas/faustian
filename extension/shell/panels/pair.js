// Eşleştir, the dialog under the top bar's phone (docs/plans/redesign/18-eslesme.html): a phone or
// another computer is paired with this one. Telefon: the hub's pairing link as a QR code (renewed
// before it runs out), then the six digits to compare. Bilgisayar: this computer's pairing link
// (QR code and copy), the six digits when the other one uses it, and what it may do here, set on
// the new link once both said yes. "Link ile ekle": a link from the other computer.
// Tailscale peers found without a link are not listed: nothing finds them yet.
const vscode = require('vscode');
const c = require('./common');
const qr = require('../../remote/qr');

const TABS = ['phone', 'computer', 'add'];
const LEVELS = ['see', 'steer', 'start'];
const METHOD = { lan: 'Aynı Wi-Fi', cloudflareQuick: 'Hızlı tünel', cloudflareNamed: 'Adlı tünel' };
const METHOD_STATE = { ready: 'hazır', starting: 'başlıyor', installing: 'kuruluyor', failed: 'başarısız', off: 'kapalı' };
/** Why a way cannot be chosen yet, when it gave no error of its own. */
const METHOD_WAIT = {
  starting: 'Açılıyor; hazır olunca seçilebilir.',
  installing: 'cloudflared kuruluyor; bitince seçilebilir.',
  failed: 'Açılamadı; Faustian yeniden deniyor.',
  off: 'Kapalı.',
};

/**
 * A way's error in plain Turkish: Cloudflare's known ones with the words the classic pairing page
 * uses (i18n.js remoteNotYet, remoteRefused, remoteNotPublished); any other as it came.
 */
function methodWhy(x) {
  const error = String((x && x.error) || '');
  if (error) {
    try {
      const cf = require('../../remote/methods/cloudflare');
      const key = error === cf.NOT_YET ? 'remoteNotYet' : error === cf.REFUSED ? 'remoteRefused' : error === cf.NOT_PUBLISHED ? 'remoteNotPublished' : '';
      if (key) { return require('../../i18n').tables().tr[key]; }
    } catch { /* the error as it came */ }
    return error;
  }
  return x && x.state !== 'ready' ? METHOD_WAIT[x.state] || '' : '';
}

/**
 * Why there is no code to scan: the way chosen is not up, or none is. '' when the code leads
 * somewhere (or the ways are not known yet).
 */
function noWayOf(list, method) {
  if (!list.length) { return ''; }
  if (method) {
    const x = list.find((m) => m.name === method);
    if (x && x.state === 'ready') { return ''; }
    const name = METHOD[method] || method;
    return `${name} hazır değil, o yüzden okutulacak kod yok. ${x ? methodWhy(x) : 'Bu yol açık değil.'} Başka bir yol seç ya da hazır olmasını bekle.`.replace(/\s+/g, ' ').trim();
  }
  return list.some((m) => m.state === 'ready') ? '' : 'Hazır bir yol yok, o yüzden okutulacak kod yok. Yollar hazır olunca kod kendiliğinden çıkar.';
}

/** A link's QR code for the page: one string of 0 and 1 per row. */
function qrRows(text) {
  try { return qr.encode(String(text)).map((row) => row.map((v) => (v ? '1' : '0')).join('')); } catch { return []; }
}
/** The six digits to compare, as the drawing shows them ("482 913"); '' when it is not six digits. */
function digitsOf(compare) {
  const d = String(compare || '').replace(/\D/g, '');
  return d.length >= 6 ? d.slice(0, 6) : '';
}
/**
 * What the page shows of a link: a short code to read out and compare ("K7QM-4XRT"), made from the
 * whole link, so it gives away nothing of its secret. The link itself is only copied.
 */
const CODE_LETTERS = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
function shortLink(link) {
  const s = String(link || '');
  if (!s) { return ''; }
  const h = require('crypto').createHash('sha256').update(s).digest();
  const code = Array.from(h.subarray(0, 8), (b) => CODE_LETTERS[b % 32]).join('');
  return `${code.slice(0, 4)}-${code.slice(4)}`;
}

function register(shell, deps) {
  const remote = deps.remote;
  const ui = deps.machinesui;
  const part = () => { try { return ui && ui.machinesPart ? ui.machinesPart() : null; } catch { return null; } };
  const hooks = () => { const p = part(); return p && p.hooks ? p.hooks : null; };

  const st = {
    tab: 'phone',
    phone: null, // { link, expires, method }
    method: '', // the way the phone's code is for ('' for every way that is up)
    computer: null, // { link, expires, name }
    ask: null, // { who: 'phone'|'computer', name, digits, side, answer }
    paired: null, // { who, name }
    busy: false,
    error: '',
    added: '',
    choice: { level: 'steer', accounts: ['*'], phones: 'ask', agents: false, askImportant: true },
  };
  const isOpen = () => shell.layer === 'pair';
  const statusOf = () => (remote && remote.statusNow ? remote.statusNow() || {} : {});
  /** Why the phone's code would lead nowhere now ('' when it leads somewhere). */
  const noWayNow = () => { const s = statusOf(); return s.on ? noWayOf((s.methods || []).slice(0, 6), st.method) : ''; };
  const redraw = () => { if (isOpen()) { shell.refresh(); } };

  function onPhone(e) {
    if (!isOpen() || !e) { return false; }
    if (e.link) {
      st.phone = { link: String(e.link), expires: Number(e.expires) || 0, method: typeof e.method === 'string' ? e.method : st.method };
      // The hub says which way the code is for (a way it does not know counts as every way).
      st.method = st.phone.method;
      redraw();
      return true;
    }
    if (e.approve) { st.ask = { who: 'phone', name: c.str(e.approve.name, 40) || 'Telefon', digits: digitsOf(e.approve.compare), side: 'target', answer: e.answer }; st.tab = 'phone'; redraw(); return true; }
    if (e.paired !== undefined) { st.ask = null; st.phone = null; st.paired = { who: 'phone', name: c.str(e.paired, 40) || 'Telefon' }; redraw(); return true; }
    return false;
  }
  function onComputerAsk(q, answer) {
    if (!isOpen()) { return false; }
    st.ask = { who: 'computer', name: c.str(q.name, 40) || 'Bilgisayar', digits: digitsOf(q.compare), side: q.side, answer };
    if (st.tab === 'phone') { st.tab = 'computer'; }
    redraw();
    return true;
  }
  async function onComputerPaired(name, id) {
    if (!isOpen()) { return; }
    st.ask = null;
    st.computer = null;
    st.paired = { who: 'computer', name: c.str(name, 40) || 'Bilgisayar' };
    // What it may do here, as chosen in the dialog: set on the new link (only for the side that let it in).
    const p = part();
    if (p && id && st.tab === 'computer') {
      const g = st.choice;
      const r = await p.request('grants', { machine: id, grants: { level: g.level, accounts: g.level === 'start' ? g.accounts : [], phones: g.phones, agents: g.agents, askImportant: g.askImportant, ...(g.level === 'start' ? { folders: 'projects' } : {}) } });
      if (!r.ok) { st.error = r.error || 'İzinler kaydedilmedi; Bilgisayarlar’dan değiştirebilirsin.'; }
    }
    redraw();
  }
  // A way came up or went down while the dialog shows the phone's ways: they are drawn again.
  if (remote && remote.onStatus) { remote.onStatus(() => { if (isOpen() && st.tab === 'phone') { redraw(); } }); }
  /** A new code from the hub, for the way chosen. */
  const askCode = () => (remote.pairWith ? remote.pairWith(st.method) : remote.pair());
  function listen() {
    if (remote && remote.onPairing) { remote.onPairing(onPhone); }
    const h = hooks();
    if (h) { h.pair = onComputerAsk; h.paired = (name, id) => { onComputerPaired(name, id).catch(() => {}); }; h.pairDone = () => { if (st.ask && st.ask.who === 'computer') { st.ask = null; redraw(); } }; }
  }
  function unlisten() {
    if (remote && remote.stopPairing) { remote.stopPairing(); }
    const h = hooks();
    if (h) { h.pair = null; h.paired = null; h.pairDone = null; }
  }

  async function start(tab) {
    st.tab = TABS.includes(tab) ? tab : 'phone';
    st.error = '';
    listen();
    if (st.tab === 'phone' && !st.phone && remote && remote.pair) {
      st.busy = true; redraw();
      try { await askCode(); } catch (err) { st.error = String(err && err.message || err); }
      st.busy = false; redraw();
    }
    if (st.tab === 'computer' && (!st.computer || st.computer.expires < Date.now())) {
      const p = part();
      if (!p) { st.error = 'Bilgisayarlar daha hazır değil; biraz sonra yeniden dene.'; redraw(); return; }
      st.busy = true; redraw();
      const r = await p.request('accept', { owner: 'self' });
      st.busy = false;
      if (r && r.ok && r.data && /^faustian-pair:[^#]+#/.test(r.data.link)) { st.computer = { link: String(r.data.link), expires: Number(r.data.expires) || 0, name: c.str(r.data.name, 40) }; } else { st.error = (r && r.error) || 'Bu bilgisayarın adresi yok: ağa bağlı mı?'; }
      redraw();
    }
  }

  function data() {
    const status = statusOf();
    const access = (() => { try { return ui.state().access || {}; } catch { return {}; } })();
    const accounts = c.accountRows(deps).map((a) => ({ id: a.id, name: a.name, color: a.color, signedIn: a.signedIn }));
    const ways = (status.methods || []).slice(0, 6);
    const noWay = noWayNow();
    // No QR code that leads nowhere: the reason is shown instead.
    const link = st.tab === 'phone' ? (noWay ? null : st.phone) : st.tab === 'computer' ? st.computer : null;
    let hours = 12;
    try { hours = ui.settings().expiryHours; } catch { /* the default */ }
    return {
      tab: st.tab,
      here: c.str((() => { try { return ui.state().name; } catch { return ''; } })(), 40),
      busy: st.busy, error: c.str(st.error, 200), added: c.str(st.added, 80),
      link: link ? { text: shortLink(link.link), qr: qrRows(link.link), expires: c.num(link.expires) } : null,
      ask: st.ask ? { who: st.ask.who, name: st.ask.name, digits: st.ask.digits, side: st.ask.side } : null,
      paired: st.paired,
      choice: { ...st.choice, phones: st.choice.phones === true ? 'on' : st.choice.phones === false ? 'off' : 'ask' },
      accounts,
      phone: {
        on: !!status.on, expiresAt: c.num(status.expiresAt), phones: Number(status.phones) || 0,
        method: st.method, noWay: c.str(noWay, 400),
        methods: ways.map((x) => ({ id: c.str(x.name, 30), name: METHOD[x.name] || c.str(x.name, 30), state: METHOD_STATE[x.state] || c.str(x.state, 20), ready: x.state === 'ready', url: c.str((x.urls || [])[0], 120).replace(/^\w+:\/\//, ''), why: c.str(methodWhy(x), 300) })),
      },
      access: { on: !!access.on, expiresAt: c.num(access.expiresAt), hours: Number(hours) || 12 },
    };
  }

  async function onMessage(m) {
    if (!m || typeof m !== 'object') { return; }
    if (m.op === 'tab' && TABS.includes(m.tab)) { st.tab = m.tab; st.paired = null; st.error = ''; st.added = ''; redraw(); await start(m.tab); return; }
    if (m.op === 'copy') {
      const link = st.tab === 'phone' ? st.phone : st.tab === 'computer' ? st.computer : null;
      if (link && !(st.tab === 'phone' && noWayNow())) { await vscode.env.clipboard.writeText(link.link); vscode.window.setStatusBarMessage('Eşleştirme linki kopyalandı', 3000); }
      return;
    }
    // A way chosen for the phone's code: every way that is up (''), or one that is ready now.
    if (m.op === 'method' && typeof m.method === 'string' && st.tab === 'phone') {
      const x = (statusOf().methods || []).find((w) => w.name === m.method);
      if (m.method && !(x && x.state === 'ready')) { return; }
      st.method = m.method;
      st.phone = null;
      st.error = '';
      await start('phone');
      return;
    }
    if (m.op === 'renew' && (st.tab === 'phone' || st.tab === 'computer')) { if (st.tab === 'phone') { st.phone = null; } else { st.computer = null; } await start(st.tab); return; }
    if (m.op === 'answer' && typeof m.ok === 'boolean' && st.ask) {
      const ask = st.ask;
      st.ask = m.ok ? { ...ask, sent: true } : null;
      try { await ask.answer(m.ok); } catch { /* the hub answers with pairDone */ }
      if (!m.ok) { st.error = ''; }
      redraw();
      return;
    }
    if (m.op === 'choice' && m.choice && typeof m.choice === 'object') {
      const g = m.choice;
      if (LEVELS.includes(g.level)) { st.choice.level = g.level; }
      if (['off', 'ask', 'on'].includes(g.phones)) { st.choice.phones = g.phones === 'off' ? false : g.phones === 'on' ? true : 'ask'; }
      if (typeof g.agents === 'boolean') { st.choice.agents = g.agents; }
      if (typeof g.askImportant === 'boolean') { st.choice.askImportant = g.askImportant; }
      if (Array.isArray(g.accounts)) {
        const ids = new Set(c.accountRows(deps).map((a) => a.id));
        const list = g.accounts.filter((x) => typeof x === 'string' && (x === '*' || ids.has(x))).slice(0, 50);
        st.choice.accounts = list.includes('*') ? ['*'] : list;
      }
      redraw();
      return;
    }
    if (m.op === 'add' && typeof m.link === 'string' && m.link.length < 4000) {
      const text = m.link.trim();
      if (!/^faustian-pair:/.test(text)) { st.error = 'Bu bir eşleştirme linki değil: faustian-pair: ile başlar.'; redraw(); return; }
      const p = part();
      if (!p) { st.error = 'Bilgisayarlar daha hazır değil.'; redraw(); return; }
      st.busy = true; st.error = ''; st.added = ''; redraw();
      const reconnect = /[#&]l=/.test(text);
      const r = await p.request(reconnect ? 'reconnect' : 'add', { link: text }, reconnect ? 30000 : 200000);
      st.busy = false;
      if (r && r.ok) { st.added = c.str((r.data && r.data.name) || 'Bilgisayar', 40); } else { st.error = (r && r.error) || 'Eşleşmedi.'; }
      redraw();
      return;
    }
    if (m.op === 'computers') { shell.openLayer('computers'); return; }
    if (m.op === 'close') { shell.closeLayer(); }
  }

  shell.registerPanel('pair', {
    data,
    opened(arg) { st.paired = null; st.added = ''; start(arg).catch((err) => deps.log('shell pair failed', { error: String(err && err.message || err) })); },
    closed() {
      unlisten();
      // A question still open is answered no: the dialog that showed it is gone.
      if (st.ask && !st.ask.sent && st.ask.answer) { try { st.ask.answer(false); } catch { /* answered */ } }
      st.ask = null; st.phone = null; st.busy = false; st.method = '';
    },
    onMessage: (m) => { onMessage(m).catch((err) => deps.log('shell pair failed', { error: String(err && err.message || err) })); },
  });
}

module.exports = { register, qrRows, digitsOf, shortLink, methodWhy, noWayOf, TABS };
