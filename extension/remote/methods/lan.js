// Same Wi-Fi: the hub's page and socket on this computer's local network addresses, never on every
// interface. Addresses are checked again every half minute, since a laptop changes networks.
const os = require('os');
const http = require('http');

/**
 * This computer's private IPv4 addresses (home and office networks). With `overlay`, also those of
 * a private network laid over the internet (Tailscale's 100.64.0.0/10; ZeroTier and WireGuard use
 * the private ranges already taken), for another computer on the same one (docs/plans/multi-machine.md).
 */
function lanAddresses(overlay = false) {
  const found = [];
  for (const list of Object.values(os.networkInterfaces())) {
    for (const a of list || []) {
      if (a.family !== 'IPv4' || a.internal) { continue; }
      if (/^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(a.address)) { found.push(a.address); }
      else if (overlay && /^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(a.address)) { found.push(a.address); }
    }
  }
  return found;
}

/** The name phones on the network can use (Bonjour on macOS and most Linux desktops). */
function localName() {
  const name = os.hostname();
  return name.includes('.') ? name : `${name}.local`;
}

/** How many ports after the one set are tried when it is taken (another Faustian, another app). */
const PORT_TRIES = 10;

/**
 * Serves `handle` (an HTTP handler, with `upgrade` for the socket) on every LAN address at `port`.
 * When `port` is taken on an address (another Faustian with its own home, another app), every
 * address moves to the next port together, up to PORT_TRIES ports on: the phones are told the new
 * addresses (`update`), instead of the same failure every half minute.
 * Calls `update({ state, urls, error })`; returns `{ stop }`.
 */
function serve({ port, handle, upgrade, update, log, overlay = false }) {
  const servers = new Map();
  let stopped = false;
  /** The port served now: `port`, or one after it when that one is taken. */
  let current = port;
  /** Why the last listen failed, until one works again. */
  let lastError = '';

  const close = () => { for (const server of servers.values()) { server.close(); } servers.clear(); };
  const listenFailed = (address, server, err) => {
    // A server already dropped (the port moved, the address went) says nothing more.
    if (stopped || servers.get(address) !== server) { return; }
    log('lan listen failed', { address, port: current, error: err.code || err.message });
    // EACCES: Windows keeps some ports for itself (WinRM on 47001, Hyper-V's excluded ranges); such
    // a port is as good as taken, so it moves on the same way.
    if (err.code === 'EADDRINUSE' || err.code === 'EACCES') {
      const from = current;
      close();
      current = current + 1 < port + PORT_TRIES ? current + 1 : port;
      if (current !== port) { log('lan port in use, trying the next', { from, to: current }); lastError = ''; sync(); return; }
      // Every port tried is taken: said once, and tried again from the first at the next check.
      lastError = `ports ${port}-${port + PORT_TRIES - 1} are in use`;
      report(lastError);
      return;
    }
    servers.delete(address);
    lastError = err.message;
    report(lastError);
  };
  const sync = () => {
    if (stopped) { return; }
    const want = new Set(lanAddresses(overlay));
    for (const [address, server] of servers) {
      if (!want.has(address)) { server.close(); servers.delete(address); }
    }
    for (const address of want) {
      if (servers.has(address)) { continue; }
      const server = http.createServer(handle);
      server.on('upgrade', upgrade);
      server.on('error', (err) => listenFailed(address, server, err));
      server.listen(current, address, () => { if (servers.get(address) === server) { lastError = ''; report(); } });
      servers.set(address, server);
    }
    report(lastError || undefined);
  };
  const report = (error) => {
    // Only addresses that listen: a link made while a port is still being tried leads nowhere.
    const addresses = [...servers].filter(([, s]) => s.listening).map(([a]) => a);
    if (!addresses.length && servers.size) { update({ state: 'starting', urls: [], error }); return; }
    if (!addresses.length) { update({ state: 'failed', urls: [], error: error || 'not connected to a local network' }); return; }
    // Addresses first: not every phone resolves .local names (Android often does not). The name
    // comes after them, for when the computer gets a new address later.
    update({ state: 'ready', urls: [...addresses.map((a) => `http://${a}:${current}`), `http://${localName()}:${current}`], error });
  };
  sync();
  const timer = setInterval(sync, 30000);
  return {
    stop() {
      stopped = true;
      clearInterval(timer);
      close();
      update({ state: 'off', urls: [] });
    },
    /** The port served now (tests). */
    port: () => current,
    /** Checks the addresses now (the network changed, the computer woke): serves on new ones, says so. */
    sync() { if (!stopped) { sync(); } },
  };
}

module.exports = { serve, lanAddresses, localName };
