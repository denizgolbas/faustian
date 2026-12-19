// Same Wi-Fi: the hub's page and socket on this computer's local network addresses, never on every
// interface. Addresses are checked again every half minute, since a laptop changes networks.
const os = require('os');
const http = require('http');

/** This computer's private IPv4 addresses (home and office networks). */
function lanAddresses() {
  const found = [];
  for (const list of Object.values(os.networkInterfaces())) {
    for (const a of list || []) {
      if (a.family !== 'IPv4' || a.internal) { continue; }
      if (/^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(a.address)) { found.push(a.address); }
    }
  }
  return found;
}

/** The name phones on the network can use (Bonjour on macOS and most Linux desktops). */
function localName() {
  const name = os.hostname();
  return name.includes('.') ? name : `${name}.local`;
}

/**
 * Serves `handle` (an HTTP handler, with `upgrade` for the socket) on every LAN address at `port`.
 * Calls `update({ state, urls, error })`; returns `{ stop }`.
 */
function serve({ port, handle, upgrade, update, log }) {
  const servers = new Map();
  let stopped = false;

  const sync = () => {
    if (stopped) { return; }
    const want = new Set(lanAddresses());
    for (const [address, server] of servers) {
      if (!want.has(address)) { server.close(); servers.delete(address); }
    }
    for (const address of want) {
      if (servers.has(address)) { continue; }
      const server = http.createServer(handle);
      server.on('upgrade', upgrade);
      server.on('error', (err) => { log('lan listen failed', { address, error: err.code || err.message }); servers.delete(address); report(err.code === 'EADDRINUSE' ? `port ${port} is in use` : err.message); });
      server.listen(port, address, () => report());
      servers.set(address, server);
    }
    report();
  };
  const report = (error) => {
    const addresses = [...servers.keys()];
    if (!addresses.length) { update({ state: 'failed', urls: [], error: error || 'not connected to a local network' }); return; }
    // Addresses first: not every phone resolves .local names (Android often does not). The name
    // comes after them, for when the computer gets a new address later.
    update({ state: 'ready', urls: [...addresses.map((a) => `http://${a}:${port}`), `http://${localName()}:${port}`], error });
  };
  sync();
  const timer = setInterval(sync, 30000);
  return {
    stop() {
      stopped = true;
      clearInterval(timer);
      for (const server of servers.values()) { server.close(); }
      servers.clear();
      update({ state: 'off', urls: [] });
    },
  };
}

module.exports = { serve, lanAddresses, localName };
