// Faustian as a snap, without snapd: snap.js (whether this Faustian runs from a snap, and paths
// through the snap's `current` link) and the `faustian` launcher in a fake snap layout (the editor
// gets --no-sandbox only there, never runs as Node, and the CLI starts it through the launcher).
// Run: node test/snap.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };

const SNAP_JS = require.resolve('../snap');
const fresh = () => { delete require.cache[SNAP_JS]; return require('../snap'); };
const saved = process.env.SNAP;

// ---------------------------------------------------------------- snap.js

const ext = fs.realpathSync(path.join(__dirname, '..'));
const top = path.dirname(ext);

delete process.env.SNAP;
check('no SNAP: not a snap', fresh().inSnap() === false);
check('no SNAP: paths unchanged', fresh().lasting(SNAP_JS) === SNAP_JS);

process.env.SNAP = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-other-snap-'));
check('SNAP of another snap: not a snap', fresh().inSnap() === false);

process.env.SNAP = path.join(top, 'missing-folder');
check('SNAP that does not exist: not a snap', fresh().inSnap() === false);

// The folder holding extension/ plays the revision folder (/snap/faustian/12).
process.env.SNAP = top;
const snap = fresh();
check('SNAP holding this file: a snap', snap.inSnap() === true);
const through = snap.lasting(path.join(ext, 'snap.js'));
check('a path inside goes through current', through === path.join(path.dirname(top), 'current', path.basename(ext), 'snap.js'), through);
check('a path outside is unchanged', snap.lasting('/usr/bin/env') === '/usr/bin/env');
check('a missing path is unchanged', snap.lasting(path.join(ext, 'no-such-file')) === path.join(ext, 'no-such-file'));

process.env.SNAP_USER_COMMON = '/home/u/snap/faustian/common';
const env = {
  GTK_PATH: `${top}/usr/lib/x86_64-linux-gnu/gtk-3.0`, GTK_PATH_VSCODE_SNAP_ORIG: '/usr/lib/gtk',
  GIO_MODULE_DIR: '/home/u/snap/faustian/common/.cache/gio-modules', GIO_MODULE_DIR_VSCODE_SNAP_ORIG: '',
  GDK_PIXBUF_MODULEDIR: `${top}/usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders`,
  XDG_DATA_DIRS: `${top}/usr/share:/usr/local/share:/usr/share`,
  LOCPATH: '/opt/locale', PATH: `${top}/usr/bin:/usr/bin`,
};
snap.restoreEnv(env);
check('restoreEnv: a saved value comes back', env.GTK_PATH === '/usr/lib/gtk' && !('GTK_PATH_VSCODE_SNAP_ORIG' in env), JSON.stringify(env));
check('restoreEnv: a value saved as empty is removed', !('GIO_MODULE_DIR' in env) && !('GIO_MODULE_DIR_VSCODE_SNAP_ORIG' in env));
check('restoreEnv: a snap path with nothing saved is removed', !('GDK_PIXBUF_MODULEDIR' in env));
check('restoreEnv: only the snap parts of a list go', env.XDG_DATA_DIRS === '/usr/local/share:/usr/share', env.XDG_DATA_DIRS);
check('restoreEnv: the user\'s own values stay', env.LOCPATH === '/opt/locale');
check('restoreEnv: other variables are not touched', env.PATH === `${top}/usr/bin:/usr/bin`);
delete process.env.SNAP_USER_COMMON;
delete process.env.SNAP;
const outside = { GDK_PIXBUF_MODULEDIR: `${top}/x` };
fresh().restoreEnv(outside);
check('restoreEnv: nothing changes outside a snap', outside.GDK_PIXBUF_MODULEDIR === `${top}/x`);

if (saved === undefined) { delete process.env.SNAP; } else { process.env.SNAP = saved; }

// ---------------------------------------------------------------- the launcher in a fake snap

const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-snap-')));
const rev = path.join(root, 'snap', 'faustian', 'x1');
const app = path.join(rev, 'usr', 'share', 'faustian');
fs.mkdirSync(path.join(app, 'resources', 'app', 'extensions', 'faustian', 'cli'), { recursive: true });
fs.copyFileSync(path.join(__dirname, '..', 'cli', 'faustian'), path.join(app, 'faustian'));
fs.writeFileSync(path.join(app, 'resources', 'app', 'extensions', 'faustian', 'cli', 'faustian.js'), '');
// The editor's executable, which reports how it was run.
fs.writeFileSync(path.join(app, 'codium'), '#!/bin/sh\necho "args=$*"\necho "node=${ELECTRON_RUN_AS_NODE:-}"\necho "launch=${FAUSTIAN_LAUNCH_COMMAND:-}"\n');
fs.chmodSync(path.join(app, 'faustian'), 0o755);
fs.chmodSync(path.join(app, 'codium'), 0o755);

function launcher(args, env) {
  const clean = { ...process.env };
  for (const k of ['SNAP', 'ELECTRON_RUN_AS_NODE', 'FAUSTIAN_LAUNCH_COMMAND']) { delete clean[k]; }
  const r = spawnSync(path.join(app, 'faustian'), args, { env: { ...clean, ...env }, encoding: 'utf8' });
  const out = Object.fromEntries(r.stdout.trim().split('\n').map((l) => [l.slice(0, l.indexOf('=')), l.slice(l.indexOf('=') + 1)]));
  return out;
}

let r = launcher(['.'], { SNAP: rev });
check('in the snap the editor gets --no-sandbox', r.args === '--no-sandbox .', r.args);
r = launcher(['--open-url', 'faustian://x'], { SNAP: rev, ELECTRON_RUN_AS_NODE: '1' });
check('the URL handler opens the editor with --no-sandbox', r.args === '--no-sandbox --open-url faustian://x', r.args);
check('the editor never runs as Node', r.node === '', r.node);
r = launcher(['status'], { SNAP: rev });
check('a CLI command runs the CLI as Node', r.node === '1' && /cli\/faustian\.js status$/.test(r.args), JSON.stringify(r));
check('in the snap the CLI starts the editor through the launcher', r.launch === `'${path.join(app, 'faustian')}' open`, r.launch);
r = launcher(['.'], {});
check('outside a snap: no --no-sandbox', r.args === '.', r.args);
r = launcher(['status'], {});
check('outside a snap: no launch command', r.launch === '', r.launch);
r = launcher(['.'], { SNAP: path.join(root, 'elsewhere') });
check('SNAP that does not exist: no --no-sandbox', r.args === '.', r.args);
r = launcher(['status'], { SNAP: rev, FAUSTIAN_LAUNCH_COMMAND: 'mine' });
check('a launch command of the user wins', r.launch === 'mine', r.launch);

fs.rmSync(root, { recursive: true, force: true });
console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
