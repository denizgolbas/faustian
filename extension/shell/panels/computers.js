// Bilgisayarlar, the page under the top bar's monitor (docs/plans/redesign/6-bilgisayarlar.html and
// 19-coklu-bilgisayar.html): one row per computer and phone, the path in use as a chip, a computer's
// chats, what is waiting to be sent, and what is paired with this computer and may do here.
// Data from machinesui.js (the hub's computers part) and remote/client.js (phones, phone access).
// Today's day of paths ("Bugünkü yolculuk"), the connection's numbers, the paths not in use, the
// Faustians on the tailnet and who is looking are not recorded anywhere yet: their places are drawn
// as empty, saying so. Errors are said in Turkish (errorText).
const vscode = require('vscode');
const c = require('./common');
const pair = require('./pair');

const LEVELS = { none: 'hiçbir şey', see: 'görebilirsin', steer: 'yönetebilirsin', start: 'başlatabilirsin' };
const LEVEL_TAGS = { none: 'ERİŞİM YOK', see: 'GÖRÜR', steer: 'YÖNETİR', start: 'BAŞLATIR' };
const SETTINGS = { discovery: 'faustian.machines.discovery', tailnet: 'faustian.machines.privateNetworks', remoteAwake: 'faustian.remote.keepAwake' };
const MACHINE_OPS = ['rename', 'unpair', 'grants', 'keep', 'reconnectLink', 'reconnect'];

/**
 * The path a computer is reached by, from its address (connectivity.md's chips): a Tailscale
 * address or name, the same network, or a tunnel. '' when it cannot be told.
 */
function viaOf(address) {
  let host = '';
  let proto = '';
  try { const u = new URL(String(address || '')); host = u.hostname.replace(/^\[|\]$/g, ''); proto = u.protocol; } catch { return ''; }
  if (!host) { return ''; }
  if (/\.ts\.net$/i.test(host)) { return 'tailscale'; }
  const m = /^(\d+)\.(\d+)\.\d+\.\d+$/.exec(host);
  if (m) {
    const [a, b] = [Number(m[1]), Number(m[2])];
    if (a === 100 && b >= 64 && b <= 127) { return 'tailscale'; }
    if (a === 10 || (a === 192 && b === 168) || (a === 172 && b >= 16 && b <= 31) || a === 127) { return 'lan'; }
    return proto === 'wss:' || proto === 'https:' ? 'tunnel' : '';
  }
  if (/\.local$/i.test(host) || /^fe80:/i.test(host) || /^f[cd]/i.test(host)) { return 'lan'; }
  return proto === 'wss:' || proto === 'https:' ? 'tunnel' : '';
}
const hostOf = (address) => { try { return new URL(String(address)).host; } catch { return ''; } };

/**
 * Why a computer could not be reached, in the page's words: the known errors of ws.js and Node's
 * sockets (computerstree.js whyKey, the Computers sidebar's own table), in Turkish.
 */
function errorText(error) {
  const key = require('../../computerstree').whyKey(error);
  return key ? require('../../i18n').tables().tr[key] : '';
}

/** Whether Tailscale is installed here (its app or its command in the usual places); read once a minute. */
let tailscaleSeen = { at: 0, on: false };
function tailscaleInstalled() {
  if (Date.now() - tailscaleSeen.at < 60000) { return tailscaleSeen.on; }
  const fs = require('fs');
  const places = process.platform === 'win32'
    ? [`${process.env.ProgramFiles || 'C:\\Program Files'}\\Tailscale\\tailscale.exe`]
    : ['/Applications/Tailscale.app', '/usr/bin/tailscale', '/usr/local/bin/tailscale', '/opt/homebrew/bin/tailscale', '/usr/sbin/tailscaled', '/snap/bin/tailscale'];
  tailscaleSeen = { at: Date.now(), on: places.some((p) => { try { return fs.existsSync(p); } catch { return false; } }) };
  return tailscaleSeen.on;
}

/** The ways a phone reaches this computer, in their order (hub.js METHOD_ORDER puts the named one second). */
const WAYS = ['lan', 'cloudflareQuick', 'cloudflareNamed'];
/**
 * The ways faustian.remote.methods turns on, as hub.js wantedMethods reads it: "auto" is Same
 * Wi-Fi, plus the quick tunnel when cloudflared is installed.
 */
function waysOn(list) {
  const methods = Array.isArray(list) ? list : ['auto'];
  if (methods.includes('auto')) {
    let quick = false;
    try { quick = !!require('../../remote/methods/cloudflare').find(); } catch { /* not installed */ }
    return { auto: true, on: { lan: true, cloudflareQuick: quick, cloudflareNamed: false } };
  }
  return { auto: false, on: Object.fromEntries(WAYS.map((w) => [w, methods.includes(w)])) };
}
/**
 * A named tunnel's hostname as typed: no scheme, no path; '' to clear. null when it is not a
 * hostname (letters, digits, dots and dashes, with a dot).
 */
function hostnameOf(text) {
  const h = String(text || '').trim().replace(/^[a-z]+:\/\//i, '').replace(/[/?#].*$/, '').replace(/\.$/, '').toLowerCase();
  if (!h) { return ''; }
  return h.length <= 253 && /^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$/.test(h) ? h : null;
}

const get = (key) => { const at = key.lastIndexOf('.'); return vscode.workspace.getConfiguration(key.slice(0, at)).get(key.slice(at + 1)); };

function register(shell, deps) {
  const ui = deps.machinesui;
  const remote = deps.remote;
  const machineState = () => { try { return ui && ui.state ? ui.state() : null; } catch { return null; } };
  // The page is drawn again when computers or phones change (listened to from the first opening:
  // the hub's parts start after the shell).
  let listening = false;
  let phonesHeard = false;
  function listen() {
    // The phone list is read a moment after it is asked for: the page is drawn again when it changes.
    if (!phonesHeard && ui && ui.onPhones) { phonesHeard = true; ui.onPhones(() => { if (shell.layer === 'computers') { shell.refresh(); } }); }
    if (listening) { return; }
    try {
      const part = ui && ui.machinesPart && ui.machinesPart();
      if (!part) { return; }
      listening = true;
      if (part.onChange) { part.onChange(() => { if (shell.layer === 'computers') { shell.refresh(); } }); }
      if (remote && remote.onStatus) { remote.onStatus(() => { if (shell.layer === 'computers' && ui.refreshPhones) { ui.refreshPhones(); setTimeout(() => shell.refresh(), 600); } }); }
    } catch { /* the hub's parts are not up */ }
  }

  function data() {
    const st = machineState() || { name: '', access: { on: false }, list: [] };
    const status = remote && remote.statusNow ? remote.statusNow() || {} : {};
    const sessions = deps.sessions ? deps.sessions() : [];
    const phones = (ui && ui.phonesNow ? ui.phonesNow() : []) || [];
    const list = (st.list || []).slice(0, 40).map((m) => ({
      id: c.str(m.id, 80), name: c.str(m.name, 40), mine: !!m.mine, online: !!m.online, lastSeen: c.num(m.lastSeen), since: c.num(m.since),
      version: c.str(m.version, 20), via: viaOf(m.address), host: c.str(hostOf(m.address), 80), error: errorText(m.error), errorRaw: c.str(m.error, 160),
      // Every computer is paired by comparing six digits on both screens (remote/peers.js).
      verified: m.verified !== false,
      canHere: LEVEL_TAGS[m.canHere] ? m.canHere : 'none', canThere: LEVELS[m.canThere] ? m.canThere : 'none', keepAccepting: !!m.keepAccepting,
      chats: (m.chats || []).slice(0, 30).map((x) => ({ key: c.str(x.key, 200), nickname: c.str(x.nickname, 40), title: c.str(x.title, 100), state: c.str(x.state, 20), tool: c.toolOf(x.tool), toolName: c.str(x.toolName, 30), account: c.str(x.account, 40), project: c.str(x.project, 60) })),
      outbox: (m.outbox || []).slice(0, 20).map((o) => ({ id: c.str(o.id, 80), text: c.str(o.text, 160), created: c.num(o.created) })),
      startedHere: Number(m.startedHere) || 0,
    }));
    return {
      here: {
        name: c.str(st.name, 40),
        agents: sessions.length,
        running: sessions.filter((s) => s.state === 'running' || s.state === 'permission').length,
        // No end time (0 hours, or whenExpired 'pairing' after the time): expiresAt null, "süresiz".
        access: { on: !!(st.access && st.access.on), expiresAt: c.endOf(st.access && st.access.expiresAt), pairing: !!(st.access && st.access.pairing) },
        // A way that is not up says why in Turkish, with the pairing dialog's words (pair.js methodWhy).
        phone: { on: !!status.on, expiresAt: c.endOf(status.expiresAt), methods: (status.methods || []).slice(0, 6).map((x) => ({ name: c.str(x.name, 30), state: c.str(x.state, 20), url: c.str((x.urls || [])[0], 120), why: x.state === 'ready' ? '' : c.str(pair.methodWhy(x), 300), raw: c.str(pair.methodRaw(x), 300) })) },
        // Bağlantı yolları: which ways are used (faustian.remote.methods) and the named tunnel's hostname.
        // The named tunnel's token is never read here: it stays in the editor's secret storage.
        ways: { ...waysOn(get('faustian.remote.methods')), hostname: c.str(get('faustian.remote.namedTunnelHostname'), 253) },
      },
      machines: list,
      phones: phones.slice(0, 20).map((p) => ({ id: c.str(p.id, 80), name: c.str(p.name, 40), online: !!p.online, lastSeen: c.num(p.lastSeen), created: c.num(p.created) })),
      tailscale: tailscaleInstalled(),
      settings: Object.fromEntries(Object.entries(SETTINGS).map(([k, key]) => [k, get(key) !== false && (k !== 'tailnet' || !!get(key))])),
      levels: LEVELS, tags: LEVEL_TAGS,
    };
  }

  async function onMessage(m) {
    if (!m || typeof m !== 'object' || !ui) { return; }
    const st = machineState() || { list: [] };
    const machine = typeof m.id === 'string' ? (st.list || []).find((x) => x.id === m.id) : null;
    if (m.op === 'machine' && MACHINE_OPS.includes(m.type) && machine) { await ui.onAction({ type: m.type, id: machine.id }); shell.refresh(); return; }
    if (m.op === 'open' && typeof m.key === 'string' && (st.list || []).some((x) => (x.chats || []).some((ch) => ch.key === m.key))) { shell.closeLayer(); await ui.onAction({ type: 'open', key: m.key }); return; }
    if (m.op === 'withdraw' && typeof m.oid === 'string' && (st.list || []).some((x) => (x.outbox || []).some((o) => o.id === m.oid))) { await ui.onAction({ type: 'withdraw', oid: m.oid }); shell.refresh(); return; }
    if (m.op === 'access' && typeof m.on === 'boolean') {
      const part = ui.machinesPart && ui.machinesPart();
      if (part) { const r = await part.request('access', { on: m.on, hours: ui.settings().expiryHours }); if (!r.ok) { vscode.window.showWarningMessage(r.error || 'Bilgisayar erişimi değişmedi'); } }
      shell.refresh();
      return;
    }
    if (m.op === 'phoneAccess' && typeof m.on === 'boolean' && remote) { if (m.on) { await remote.turnOn(); } else { remote.turnOff(); } setTimeout(() => shell.refresh(), 500); return; }
    if (m.op === 'removePhone' && typeof m.id === 'string' && remote) {
      const phone = ((ui.phonesNow && ui.phonesNow()) || []).find((p) => p.id === m.id);
      // Confirmed: the phone leaves the page at once (its own view falls back to this computer's),
      // and the list is read again from the hub to confirm (onPhones draws the page again).
      if (phone && await remote.removePhone(phone.id, phone.name)) {
        if (ui.dropPhone) { ui.dropPhone(phone.id); } else if (ui.refreshPhones) { ui.refreshPhones(); }
        shell.refresh();
        setTimeout(() => shell.refresh(), 800);
      }
      return;
    }
    if (m.op === 'pair' && ['phone', 'computer', 'add'].includes(m.tab)) { shell.openLayer('pair', m.tab); return; }
    if (m.op === 'way' && typeof m.on === 'boolean' && (m.name === 'auto' || WAYS.includes(m.name))) {
      const cfg = vscode.workspace.getConfiguration('faustian.remote');
      let next;
      if (m.name === 'auto') {
        // Otomatik on: "auto" alone. Off: the ways auto uses now, written out, to change one by one.
        const now = waysOn(cfg.get('methods'));
        next = m.on ? ['auto'] : WAYS.filter((w) => now.on[w]);
      } else {
        const now = waysOn(cfg.get('methods')).on;
        next = WAYS.filter((w) => (w === m.name ? m.on : now[w]));
      }
      if (!next.length) { vscode.window.showWarningMessage('En az bir bağlantı yolu açık kalmalı; yoksa telefon bu bilgisayara ulaşamaz.'); shell.refresh(); return; }
      await cfg.update('methods', next, vscode.ConfigurationTarget.Global);
      shell.refresh();
      return;
    }
    if (m.op === 'hostname' && typeof m.value === 'string' && m.value.length < 600) {
      const h = hostnameOf(m.value);
      if (h === null) { vscode.window.showWarningMessage('Bu bir adres değil: tünel.ornek.com gibi, https:// olmadan yaz.'); shell.refresh(); return; }
      await vscode.workspace.getConfiguration('faustian.remote').update('namedTunnelHostname', h, vscode.ConfigurationTarget.Global);
      shell.refresh();
      return;
    }
    // The token is asked in the editor's own password box and kept in its secret storage (client.js).
    if (m.op === 'namedToken') {
      if (remote && remote.setNamedToken) { await remote.setNamedToken(); } else { await vscode.commands.executeCommand('faustian.remote.namedTunnelToken'); }
      setTimeout(() => shell.refresh(), 500);
      return;
    }
    if (m.op === 'getTailscale') { vscode.env.openExternal(vscode.Uri.parse('https://tailscale.com/download')); return; }
    if (m.op === 'set' && Object.prototype.hasOwnProperty.call(SETTINGS, m.name) && typeof m.value === 'boolean') {
      const key = SETTINGS[m.name];
      const at = key.lastIndexOf('.');
      await vscode.workspace.getConfiguration(key.slice(0, at)).update(key.slice(at + 1), m.value, vscode.ConfigurationTarget.Global);
      shell.refresh();
    }
  }

  shell.registerPanel('computers', {
    data,
    opened() { listen(); if (ui && ui.refreshPhones) { ui.refreshPhones(); setTimeout(() => shell.refresh(), 700); } },
    onMessage: (m) => { onMessage(m).catch((err) => deps.log('shell computers failed', { error: String(err && err.message || err) })); },
  });
}

module.exports = { errorText, tailscaleInstalled, register, viaOf, waysOn, hostnameOf };
