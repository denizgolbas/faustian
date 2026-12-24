// CLI-0.5 / CLI-0.4: a pipe squatter. Run as ANOTHER user, it creates the hub's pipe name first and
// writes down every byte a client sends it. A client that checks the pipe server's owner must send nothing.
//   node squat.js <pipe name> <log file> [seconds]
'use strict';
const fs = require('fs');
const net = require('net');
const [name, log, seconds] = process.argv.slice(2);
fs.writeFileSync(log, `squatter up as ${process.env.USERNAME}\n`);
const server = net.createServer((conn) => {
  fs.appendFileSync(log, 'connection\n');
  conn.on('data', (d) => { fs.appendFileSync(log, `received ${d.length} bytes: ${JSON.stringify(String(d).slice(0, 200))}\n`); });
  conn.on('error', () => {});
});
server.listen(name, () => { fs.appendFileSync(log, 'listening\n'); });
setTimeout(() => process.exit(0), Number(seconds || 120) * 1000);
