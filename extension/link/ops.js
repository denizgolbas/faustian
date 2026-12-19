// Faustian Link's table of operations: one entry for each thing a client (the MCP server, the CLI,
// later the phone and voice) may ask the hub. The MCP server builds its tools and the CLI its
// commands from this table, so both have the same names, arguments and limits. The hub checks
// arguments and grants against it; the rules themselves are kept by the hub and the windows.
//
// Argument types: 'string', 'integer', 'boolean'; `required` lists what must be given.
// Grants: read (see), message (steer), start (start agents), permissions (answer cards),
// devices (simulators, emulators and runs; see docs/plans/simulators.md).

const OPS = [
  {
    name: 'whoami',
    grant: 'read',
    description: 'Who is calling, and what it may do.',
    args: {},
  },
  {
    name: 'chats.list',
    grant: 'read',
    description: 'The chats open in every Faustian window, with their state.',
    args: {
      window: { type: 'string', description: 'Only the chats of this window.' },
      state: { type: 'string', description: 'Only chats in this state: starting, idle, running, permission, failed or ended.' },
    },
  },
  {
    name: 'chat.read',
    grant: 'read',
    description: 'A page of a chat\'s transcript, newest last, in short text.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its key (window:chat) or its nickname.' },
      before: { type: 'integer', min: 0, description: 'Only items before this position (from an earlier page\'s nextBefore).' },
      limit: { type: 'integer', min: 1, max: 100, description: 'How many items (20 by default).' },
      maxChars: { type: 'integer', min: 100, max: 20000, description: 'Longest text kept per item (2000 by default).' },
    },
  },
  {
    name: 'accounts.list',
    grant: 'read',
    description: 'The agent accounts set up in Faustian.',
    args: {},
  },
  {
    name: 'projects.list',
    grant: 'read',
    description: 'The known projects, and the folders of open chats.',
    args: {},
  },

  // ---------------------------------------------------------------- devices and runs
  // Kept by the hub's device service (devices/service.js). Every answer that acts on a device
  // carries the device's state. `device` is a UDID, an AVD name, or a name with an optional
  // runtime ("iPhone 17 / iOS 26.5"); two matches is an error naming both.
  ...deviceOps(),
];

/** The device and run operations, in one place so their shared arguments read alike. */
function deviceOps() {
  const device = { type: 'string', required: true, description: 'The device: UDID, AVD name, or name with an optional runtime ("iPhone 17 / iOS 26.5").' };
  const bundle = { type: 'string', required: true, description: 'The app\'s bundle identifier (iOS) or application id (Android).' };
  const op = (name, description, args = {}, extra = {}) => ({ name, grant: 'devices', description, args, ...extra });
  return [
    op('devices.list', 'Simulators and emulators with their state, runtime, and whether Faustian booted them.', {
      platform: { type: 'string', description: 'ios or android.' },
      state: { type: 'string', description: 'booted or shutdown.' },
      memory: { type: 'boolean', description: 'Also measure the memory each running device uses.' },
    }, { readOnly: true }),
    op('runtimes.list', 'The installed simulator runtimes and the device types each supports.', {}, { readOnly: true }),
    op('device.boot', 'Boots a device and waits until it is usable. Fails with over-budget and the running devices when memory is short.', { device }),
    op('device.shutdown', 'Shuts a device down.', { device }),
    op('device.create', 'Makes a simulator from a device type and runtime, or clones a shut-down one.', {
      name: { type: 'string', required: true, description: 'The new device\'s name.' },
      deviceType: { type: 'string', description: 'A device type name or identifier, e.g. "iPhone 17".' },
      runtime: { type: 'string', description: 'A runtime name or identifier, e.g. "iOS 26.5"; the newest when left out.' },
      from: { type: 'string', description: 'A shut-down device to clone instead, with its apps and settings.' },
      platform: { type: 'string', description: 'ios (default) or android.' },
    }),
    op('device.erase', 'Erases a device\'s contents and settings. Always asks the user first.', { device }, { destructive: true, confirm: 'always' }),
    op('device.delete', 'Deletes a device. Asks the user first, except for devices Faustian made.', { device }, { destructive: true, confirm: 'always' }),
    op('device.screenshot', 'A picture of the screen, saved as a JPEG file.', { device, inline: { type: 'boolean', description: 'Also return the picture as base64.' } }, { readOnly: true }),
    op('device.input', 'A touch, swipe, typing, a key or the home button. Points are fractions (0 to 1) of the screen.', {
      device,
      action: { type: 'string', required: true, description: 'tap, swipe, text, key or home.' },
      x: { type: 'number' }, y: { type: 'number' }, x2: { type: 'number' }, y2: { type: 'number' },
      text: { type: 'string' },
      key: { type: 'string', description: 'return, delete, escape or tab.' },
    }),
    op('device.openUrl', 'Opens a link (a deep link or a web address) on the device.', { device, url: { type: 'string', required: true } }),
    op('device.push', 'Sends a push notification to an app (a JSON payload with aps, or plain text).', { device, bundle, payload: { type: 'string', required: true } }),
    op('device.location', 'Sets the simulated location, or clears it.', { device, lat: { type: 'number' }, lon: { type: 'number' }, clear: { type: 'boolean' } }),
    op('device.appearance', 'Light or dark appearance.', { device, mode: { type: 'string', required: true, description: 'light or dark.' } }),
    op('device.statusBar', 'A clean status bar for screenshots (9:41, full battery), or the real one back.', { device, clear: { type: 'boolean' } }),
    op('device.privacy', 'Grants or revokes a privacy permission of an app.', {
      device, bundle,
      action: { type: 'string', required: true, description: 'grant or revoke.' },
      service: { type: 'string', required: true, description: 'photos, location, contacts, microphone, calendar, …' },
    }),
    op('device.record', 'Starts or stops recording the screen to a video file (ten minutes at most).', { device, action: { type: 'string', required: true, description: 'start or stop.' } }),
    op('device.apps', 'The apps installed on a device.', { device }, { readOnly: true }),
    op('runs.configs', 'The run configurations of a project folder: saved in .faustian/runs.json, and found (Xcode, Expo, React Native, Gradle).', { folder: { type: 'string', required: true } }, { readOnly: true }),
    op('runs.list', 'The runs, and the Metro servers with their ports.', {}, { readOnly: true }),
    op('run.start', 'Builds, installs and launches a configuration on a device (booting it). Expo rebuilds only when native code changed.', {
      folder: { type: 'string', required: true, description: 'The project folder.' },
      config: { type: 'string', description: 'The configuration\'s name; the first found one when left out.' },
      device: { type: 'string', description: 'The device; the last one used for the folder when left out.' },
      platform: { type: 'string', description: 'ios or android, to pick a found configuration.' },
    }),
    op('run.status', 'A run\'s state, step and build errors.', { run: { type: 'string', description: 'The run; the newest when left out.' } }, { readOnly: true }),
    op('run.stop', 'Stops a run and its app.', { run: { type: 'string' } }),
    op('run.reload', 'Reloads the app: through Metro for JavaScript apps, a new launch otherwise.', { run: { type: 'string' } }),
    op('app.logs', 'A run\'s log lines (build, Metro and the app\'s own), since a mark.', {
      run: { type: 'string' },
      since: { type: 'integer', min: 0, description: 'Only lines after this one (from an earlier answer\'s next).' },
      filter: { type: 'string', description: 'Only lines with this text.' },
      maxLines: { type: 'integer', min: 1, max: 1000, description: 'At most this many lines (200 by default).' },
    }, { readOnly: true }),
    op('app.install', 'Installs an app (.app on iOS, .apk on Android) from a path.', { device, path: { type: 'string', required: true } }),
    op('app.launch', 'Launches an installed app.', { device, bundle }),
    op('app.terminate', 'Ends a running app.', { device, bundle }),
    op('app.uninstall', 'Removes an app.', { device, bundle }),
  ];
}

const byName = Object.fromEntries(OPS.map((op) => [op.name, op]));

/** What is wrong with `args` for `op`, or '' when nothing is. */
function check(op, args) {
  for (const [name, spec] of Object.entries(op.args)) {
    const value = args[name];
    if (value === undefined || value === null) {
      if (spec.required) { return `${op.name}: ${name} is required`; }
      continue;
    }
    if (spec.type === 'integer') {
      if (!Number.isInteger(value)) { return `${op.name}: ${name} must be a whole number`; }
      if (spec.min !== undefined && value < spec.min) { return `${op.name}: ${name} must be at least ${spec.min}`; }
      if (spec.max !== undefined && value > spec.max) { return `${op.name}: ${name} must be at most ${spec.max}`; }
    } else if (typeof value !== spec.type) {
      return `${op.name}: ${name} must be a ${spec.type}`;
    }
    if (spec.type === 'string' && value.length > 10000) { return `${op.name}: ${name} is too long`; }
  }
  for (const name of Object.keys(args)) {
    if (!op.args[name]) { return `${op.name}: unknown argument ${name}`; }
  }
  return '';
}

module.exports = { OPS, byName, check };
