// `faustian devices` and `faustian device ...`: simulators and emulators from a terminal
// (docs/plans/simulators.md, "The command line and voice"). Every command is one Link operation of
// the hub's device service (devices/service.js), which needs no window. Erasing and deleting a
// device are left to the editor, where they are confirmed.
const fs = require('fs');
const path = require('path');

const SUBCOMMANDS = {
  boot: '<device>                 boots it and waits until it is usable',
  shutdown: '<device>             shuts it down',
  apps: '<device>                 the apps installed on it',
  screenshot: '<device> [--output FILE]   a picture of its screen, as a JPEG file',
  'open-url': '<device> <url>       opens a link (a deep link or a web address) on it',
};

/** A device's name with its runtime, as people tell devices apart ("iPhone 17 · iOS 26.5"). */
const label = (d) => `${d.name}${d.runtime ? ` · ${d.runtime}` : ''}`;

async function cmdDevices(ctx, h) {
  const platform = ctx.flags.platform && ctx.flags.platform.toLowerCase();
  if (platform && !['ios', 'android'].includes(platform)) { throw h.usageError('--platform takes ios or android'); }
  await h.hubOnly(ctx);
  const list = await h.call(ctx, 'devices.list', { ...(platform ? { platform } : {}), ...(ctx.flags.booted ? { state: 'booted' } : {}), ...(ctx.flags.memory ? { memory: true } : {}) }, { timeout: 60000 });
  if (ctx.json) { ctx.emit({ devices: list }); return h.EXIT.ok; }
  if (!list.length) { ctx.note(ctx.flags.booted ? 'No device is booted.' : 'No simulator or emulator found (Xcode or the Android SDK makes them).'); return h.EXIT.ok; }
  const { c } = ctx;
  const mb = (b) => (b ? `${Math.round(b / 1048576)} MB` : '');
  ctx.out(h.table([['DEVICE', 'PLATFORM', 'RUNTIME', 'STATE', ...(ctx.flags.memory ? ['MEMORY'] : []), 'ID'].map((x) => c.dim(x)), ...list.map((d) => [
    c.bold(d.name), d.platform, d.runtime || '', (d.state === 'booted' ? c.green('booted') : d.state) + (d.bootedByUs ? c.dim(' (by Faustian)') : ''), ...(ctx.flags.memory ? [mb(d.memory)] : []), c.dim(d.id || d.udid || ''),
  ])]));
  return h.EXIT.ok;
}

async function cmdDevice(ctx, h) {
  const [sub, device, extra] = ctx.rest;
  if (!SUBCOMMANDS[sub]) { throw h.usageError(`device takes ${Object.keys(SUBCOMMANDS).join(', ')}; see faustian help device`); }
  if (!device) { throw h.usageError(`faustian device ${sub} ${SUBCOMMANDS[sub].trim().split(/\s{2,}/)[0]}`); }
  if (sub === 'open-url' && !extra) { throw h.usageError('faustian device open-url <device> <url>'); }
  if (ctx.rest.length > (sub === 'open-url' ? 3 : 2)) { throw h.usageError(`device ${sub} takes ${sub === 'open-url' ? 'a device and a link' : 'one device'}; quote a name with spaces ("iPhone 17")`); }
  if (ctx.flags.output && sub !== 'screenshot') { throw h.usageError('--output is for device screenshot'); }
  await h.hubOnly(ctx);
  const { c } = ctx;
  switch (sub) {
    case 'boot': case 'shutdown': {
      const d = await h.call(ctx, `device.${sub}`, { device }, { timeout: 300000 });
      if (ctx.json) { ctx.emit({ device: d }); return h.EXIT.ok; }
      ctx.line(`${label(d)}: ${d.state}`);
      return h.EXIT.ok;
    }
    case 'apps': {
      const apps = await h.call(ctx, 'device.apps', { device }, { timeout: 60000 });
      const list = Array.isArray(apps) ? apps : (apps && apps.apps) || [];
      if (ctx.json) { ctx.emit({ device, apps: list }); return h.EXIT.ok; }
      ctx.out(h.table(list.map((a) => [c.bold(a.name || a.bundle || a.id || ''), c.dim(a.bundle || a.id || '')])));
      return h.EXIT.ok;
    }
    case 'screenshot': {
      const r = await h.call(ctx, 'device.screenshot', { device }, { timeout: 60000 });
      let file = r.file;
      if (ctx.flags.output) {
        file = path.resolve(ctx.flags.output);
        try { fs.copyFileSync(r.file, file); } catch (err) { throw new h.CliError(h.EXIT.failed, 'failed', `could not write ${ctx.flags.output}: ${err.message}`); }
      }
      if (ctx.json) { ctx.emit({ file, bytes: r.bytes || 0, device: r.device || null }); return h.EXIT.ok; }
      ctx.line(file);
      return h.EXIT.ok;
    }
    case 'open-url': {
      const d = await h.call(ctx, 'device.openUrl', { device, url: extra }, { timeout: 60000 });
      if (ctx.json) { ctx.emit({ device: d, url: extra }); return h.EXIT.ok; }
      ctx.line(`Opened ${extra} on ${label(d)}.`);
      return h.EXIT.ok;
    }
    default: return h.EXIT.usage;
  }
}

module.exports = { cmdDevices, cmdDevice, SUBCOMMANDS };
