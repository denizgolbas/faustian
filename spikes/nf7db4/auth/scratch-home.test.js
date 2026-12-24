#!/usr/bin/env node
// Tests for the scratch-HOME guard. Temp dirs only: the "real home" is a stand-in made here, never the
// caller's. If the guard stops refusing, these fail.
'use strict';
const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { assertScratchHome, makeScratchHome } = require('./scratch-home');

const base = fs.mkdtempSync(path.join(fs.realpathSync.native(os.tmpdir()), 'nf7guard-'));
const standIn = path.join(base, 'realhome');
fs.mkdirSync(path.join(standIn, '.faustian', 'remote'), { recursive: true });
const opts = { realHomes: [standIn] };
const refuses = (name, dir, o = opts) => {
  assert.throws(() => assertScratchHome(dir, o), /refusing/, `${name} must be refused`);
  console.log('PASS refuses', name);
};
const accepts = (name, dir, o = opts) => { assertScratchHome(dir, o); console.log('PASS accepts', name); };

refuses('the real home itself', standIn);
refuses('the real .faustian', path.join(standIn, '.faustian'));
refuses('a folder inside the real .faustian', path.join(standIn, '.faustian', 'remote'));
refuses('one that does not exist yet, inside the real .faustian', path.join(standIn, '.faustian', 'new', 'deeper'));
refuses('a folder that contains the real home', base);
refuses('the parent of the real home, written with ..', path.join(standIn, '..'));
refuses('empty', '');
refuses('a folder outside the temp dirs', standIn, { realHomes: [path.join(base, 'elsewhere')], tempRoots: [path.join(base, 'only-here')] });
refuses('the temp root itself', base, { realHomes: [], tempRoots: [base] });

// symlinks are resolved before the checks
const link = path.join(base, 'link-to-home');
const parentLink = path.join(base, 'link-to-base');
try {
  fs.symlinkSync(standIn, link, 'dir');
  fs.symlinkSync(base, parentLink, 'dir');
  refuses('a symlink to the real home', link);
  refuses('a path through a symlink into the real .faustian', path.join(link, '.faustian', 'remote'));
  refuses('a symlink to a folder that contains the real home', parentLink);
} catch (e) {
  if (e.code !== 'EPERM') { throw e; }
  console.log('SKIP symlink cases (not allowed here)');
}

accepts('a new folder under the temp dir', path.join(base, 'scratch', 'h'), { realHomes: [standIn] });
const mine = makeScratchHome('nf7guard-made-');
assert.ok(fs.statSync(mine).isDirectory());
console.log('PASS makeScratchHome makes a folder under the temp dir');
fs.rmSync(mine, { recursive: true, force: true });

fs.rmSync(base, { recursive: true, force: true });
console.log('RESULT guard ok');
