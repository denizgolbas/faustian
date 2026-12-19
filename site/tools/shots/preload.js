// Loaded with `node --require preload.js` into the hub (and anything else a capture starts), so no
// screen shows this computer's real name, address or user: the computer is "MacBook Pro" at
// 192.168.1.20, and the user is "demo". The demo address cannot be listened on, so a server asked
// to listen there listens on 127.0.0.1 instead (the capture rewrites the phone's link to match).
const os = require('os');
const net = require('net');

const DEMO_ADDRESS = '192.168.1.20';
os.hostname = () => 'MacBook Pro';
os.userInfo = () => ({ uid: 501, gid: 20, username: 'demo', homedir: os.homedir(), shell: '/bin/zsh' });
os.networkInterfaces = () => ({
  lo0: [{ address: '127.0.0.1', netmask: '255.0.0.0', family: 'IPv4', mac: '00:00:00:00:00:00', internal: true, cidr: '127.0.0.1/8' }],
  en0: [{ address: DEMO_ADDRESS, netmask: '255.255.255.0', family: 'IPv4', mac: '02:00:00:00:00:01', internal: false, cidr: `${DEMO_ADDRESS}/24` }],
});

const listen = net.Server.prototype.listen;
net.Server.prototype.listen = function (...args) {
  if (args[1] === DEMO_ADDRESS) { args[1] = '127.0.0.1'; }
  if (args[0] && typeof args[0] === 'object' && args[0].host === DEMO_ADDRESS) { args[0] = { ...args[0], host: '127.0.0.1' }; }
  return listen.apply(this, args);
};
