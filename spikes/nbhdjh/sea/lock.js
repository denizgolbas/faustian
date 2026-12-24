// The single-instance lock of faustiand (plan/05-agents-terminal-hub-deep.md §2.3), in plain Node,
// with no native addon. Each kind of lock is one the OS lets go of when the process dies, so a
// lock that is held always means a live hub and there is no pid guessing:
//   - macOS: open(2) with O_EXLOCK | O_NONBLOCK (a BSD flock taken atomically at open). Node does
//     not name O_EXLOCK in fs.constants, but libuv passes the flags to open(2) unchanged.
//   - Linux: a listening socket in the abstract namespace ("\0name"). Binding is atomic, it has no
//     file to go stale, and the kernel frees the name when the process dies.
//   - Windows: a listening named pipe (\\.\pipe\name). The same: atomic, gone with the process.
// The lock file on macOS stays on disk; it is the open file description that is locked.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const crypto = require('crypto');

const O_EXLOCK = 0x20; // <sys/fcntl.h> on macOS and the BSDs

/** A short name for the lock of a data root (one hub per root, as one hub per socket in v2). */
function lockName(root) {
  const user = (() => { try { return os.userInfo().username; } catch { return process.env.USER || process.env.USERNAME || 'user'; } })().replace(/[^\w.-]/g, '_');
  const hash = crypto.createHash('sha256').update(path.resolve(root).toLowerCase()).digest('hex').slice(0, 12);
  return `faustiand-${user}-${hash}`;
}

/**
 * Tries to take the lock of `root` (the data root, ~/.faustian). Resolves with a handle that holds
 * it for the life of the process, or with null when another live process holds it.
 */
function tryLock(root, platform = process.platform) {
  if (platform === 'darwin' || platform === 'freebsd' || platform === 'openbsd') {
    const dir = path.join(root, 'run');
    fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
    const file = path.join(dir, 'faustiand.lock');
    try {
      const fd = fs.openSync(file, fs.constants.O_RDWR | fs.constants.O_CREAT | O_EXLOCK | fs.constants.O_NONBLOCK, 0o600);
      return Promise.resolve({ kind: 'flock', file, fd });
    } catch (err) {
      if (err.code === 'EAGAIN' || err.code === 'EWOULDBLOCK') { return Promise.resolve(null); }
      return Promise.reject(err);
    }
  }
  const address = platform === 'win32' ? `\\\\.\\pipe\\${lockName(root)}-lock` : `\0${lockName(root)}-lock`;
  return new Promise((resolve, reject) => {
    const server = net.createServer((c) => c.destroy());
    server.once('error', (err) => (err.code === 'EADDRINUSE' || err.code === 'EACCES' ? resolve(null) : reject(err)));
    // unref: the lock alone never keeps the hub alive; the hub's own idle rule decides.
    server.listen(address, () => { server.unref(); resolve({ kind: platform === 'win32' ? 'pipe' : 'abstract', address, server }); });
  });
}

module.exports = { tryLock, lockName };
