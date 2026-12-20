// Finding linked computers on the local network (docs/plans/multi-machine.md, "mDNS"): a computer
// that accepts computers advertises `_faustian._tcp` under a name that changes every day and that
// only computers paired with it can work out (the first 8 bytes of HMAC-SHA256 keyed with its
// public key, over the date); a stranger's mDNS browser sees 16 hex digits and nothing else. The
// system's own tools do the work: dns-sd on macOS (and Windows with Bonjour), avahi on Linux; with
// neither, nothing is advertised and computers are found by their known addresses only.
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');

const SERVICE = '_faustian._tcp';

/** Today's name of the computer whose public key is `pub` (a Buffer or base64). */
function tag(pub, date = new Date()) {
  const key = Buffer.isBuffer(pub) ? pub : Buffer.from(String(pub || ''), 'base64');
  return crypto.createHmac('sha256', key).update(`faustian-mdns:${date.toISOString().slice(0, 10)}`).digest().subarray(0, 8).toString('hex');
}

function which(bin) {
  const dirs = String(process.env.PATH || '').split(path.delimiter).filter(Boolean);
  const names = process.platform === 'win32' ? [`${bin}.exe`] : [bin];
  for (const d of dirs) { for (const n of names) { try { fs.accessSync(path.join(d, n), fs.constants.X_OK); return path.join(d, n); } catch { /* not here */ } } }
  return null;
}

/** Which tools this system has: 'dns-sd', 'avahi' or null. */
function tool() {
  if (which('dns-sd')) { return 'dns-sd'; }
  if (which('avahi-publish') && which('avahi-browse')) { return 'avahi'; }
  return null;
}

function run(bin, args, onLine) {
  let child;
  try { child = spawn(bin, args, { stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true }); } catch { return { stop() {} }; }
  child.on('error', () => {});
  let buf = '';
  if (onLine) {
    child.stdout.on('data', (d) => {
      buf += d.toString('utf8');
      let at;
      while ((at = buf.indexOf('\n')) >= 0) { const line = buf.slice(0, at); buf = buf.slice(at + 1); try { onLine(line); } catch { /* a line we do not read */ } }
      if (buf.length > 100000) { buf = ''; }
    });
  } else { child.stdout.resume(); }
  return { stop() { try { child.kill(); } catch { /* gone */ } } };
}

/** Advertises `name` on `port`; `{ stop }`. */
function advertise(name, port) {
  const t = tool();
  if (t === 'dns-sd') { return run('dns-sd', ['-R', name, SERVICE, 'local', String(port)]); }
  if (t === 'avahi') { return run('avahi-publish', ['-s', name, SERVICE, String(port)]); }
  return { stop() {} };
}

/** An instance name in a line of `dns-sd -B`: "… Add … local. _faustian._tcp. <name>". */
function parseBrowse(line) {
  const m = /\sAdd\s.*\s_faustian\._tcp\.\s+([0-9a-f]{16})\s*$/.exec(line);
  return m ? m[1] : null;
}

/** Host and port in a line of `dns-sd -L`: "… can be reached at host.local.:47321 (interface 4)". */
function parseResolve(line) {
  const m = /can be reached at\s+(\S+?)\.?:(\d+)/.exec(line);
  return m ? { host: m[1], port: Number(m[2]) } : null;
}

/** A resolved line of `avahi-browse -rpt`: "=;eth0;IPv4;<name>;_faustian._tcp;local;<host>;<address>;<port>;…". */
function parseAvahi(line) {
  const f = line.split(';');
  if (f[0] !== '=' || f[4] !== SERVICE || !/^[0-9a-f]{16}$/.test(f[3] || '')) { return null; }
  const address = f[2] === 'IPv6' ? `[${f[7]}]` : f[7];
  return { name: f[3], host: address || f[6], port: Number(f[8]) };
}

/** Browses until stopped; `found(name, host, port)` for each computer seen. `{ stop }`. */
function browse(found) {
  const t = tool();
  if (t === 'avahi') {
    // -r resolves, -p parsable, -k keeps names as they are; it runs until stopped.
    return run('avahi-browse', ['-rpk', SERVICE], (line) => { const r = parseAvahi(line); if (r && r.port) { found(r.name, r.host, r.port); } });
  }
  if (t !== 'dns-sd') { return { stop() {} }; }
  const resolving = new Map();
  const b = run('dns-sd', ['-B', SERVICE, 'local'], (line) => {
    const name = parseBrowse(line);
    if (!name || resolving.has(name)) { return; }
    const r = run('dns-sd', ['-L', name, SERVICE, 'local'], (l2) => {
      const got = parseResolve(l2);
      if (!got) { return; }
      r.stop();
      clearTimeout(timer);
      resolving.delete(name);
      found(name, got.host, got.port);
    });
    const timer = setTimeout(() => { r.stop(); resolving.delete(name); }, 5000);
    resolving.set(name, r);
  });
  return { stop() { b.stop(); for (const r of resolving.values()) { r.stop(); } resolving.clear(); } };
}

module.exports = { tag, tool, advertise, browse, parseBrowse, parseResolve, parseAvahi, SERVICE };
