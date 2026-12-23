// Run by the shims (devices/shims.js), on Faustian's own Node: tells the hub that a command wanted a
// device on screen, so the hub shows it in the preview of the chat that ran the command (the chat
// comes from FAUSTIAN_CHAT and the chat's token, which Faustian sets for its agents).
//
//   surface.js --platform ios|android [--device <UDID or AVD>] [--why open|activate|boot|emulator]
//
// Quiet and short: it never prints, and gives up after a few seconds when the hub does not answer.
const link = require('../link/client');

/** `--name value` pairs, as an object. */
function parse(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    const m = /^--([a-z]+)$/.exec(argv[i]);
    if (m && i + 1 < argv.length) { out[m[1]] = argv[++i]; }
  }
  return out;
}

async function main() {
  const a = parse(process.argv.slice(2));
  const args = { platform: a.platform === 'android' ? 'android' : 'ios', ...(a.device ? { device: a.device } : {}), ...(a.why ? { why: a.why } : {}) };
  const c = link.connect({ name: 'faustian-shim', reconnect: false, timeout: 5000, token: process.env.FAUSTIAN_CHAT_TOKEN || '', chat: process.env.FAUSTIAN_CHAT || '' });
  try { await c.call('device.surface', args, { timeout: 5000 }); } catch { /* Faustian is not running, or too old */ }
  c.close();
}

if (require.main === module) {
  const stop = setTimeout(() => process.exit(0), 8000);
  stop.unref();
  main().then(() => process.exit(0), () => process.exit(0));
}

module.exports = { parse };
