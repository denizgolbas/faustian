// The `faustian` command of the Microsoft Store build. Windows' app execution alias (faustian.exe)
// can only start an exe inside the package, so the package carries a tiny console launcher,
// bin\faustian.exe (build/windows/launcher.cs), which runs this file with Faustian.exe as Node and
// waits for it. From here on it does what faustian.cmd does elsewhere: the CLI's commands run
// cli/faustian.js, anything else opens the editor through the editor's own out/cli.js
// (`faustian .`, `faustian file.txt`). Two more entries are for files that outlive an update
// (see msstore.js): `__jobs-tick` (the jobs' alarm clock) and `__mcp-server` (outside MCP clients).
//   ELECTRON_RUN_AS_NODE=1 Faustian.exe cli/launch.js <args>
'use strict';
const path = require('path');

const HERE = __dirname;
// The editor's resources (app/extensions/faustian/cli → app).
const APP = path.join(HERE, '..', '..', '..');

// The same words faustian.cmd sends to the CLI. `open` is one of the CLI's commands; `-m` and
// `--machine` name another computer before the command (faustian -m desktop chats).
const CLI_WORDS = ['__complete', '--help', '-h', '--version', '-v', '-m', '--machine'];
const ENTRIES = { '__jobs-tick': path.join(HERE, '..', 'jobs', 'tick.js'), '__mcp-server': path.join(HERE, '..', 'mcp-server', 'server.js') };

/**
 * What a command line is for: `{entry}` (a script that outlives updates), `{cli}` or `{editor}`.
 * @param {string[]} argv The arguments after the command.
 * @param {() => string[]} [commands] The CLI's command names (asked only when needed: the entries
 *   start without loading the CLI).
 */
function route(argv, commands = () => Object.keys(require('./faustian.js').COMMANDS)) {
  const first = argv[0];
  if (first !== undefined && Object.prototype.hasOwnProperty.call(ENTRIES, first)) { return { entry: ENTRIES[first], args: argv.slice(1) }; }
  if (first !== undefined && (commands().includes(first.toLowerCase()) || CLI_WORDS.includes(first.toLowerCase()) || first.startsWith('--machine='))) { return { cli: true, args: argv }; }
  return { editor: true, args: argv };
}

function main() {
  delete process.env.VSCODE_DEV;
  const argv = process.argv.slice(2);
  const r = route(argv);
  if (r.entry) {
    // The script reads its own arguments and runs as it loads, as if started by itself.
    process.argv = [process.argv[0], r.entry, ...r.args];
    require(r.entry);
    return;
  }
  if (r.cli) {
    // Faustian.exe is the editor too: `faustian open` (or --launch) starts it.
    process.env.FAUSTIAN_EDITOR = process.execPath;
    require('./faustian.js').main(r.args).then((code) => { process.stdout.write('', () => process.exit(code)); }, (err) => { process.stderr.write(`faustian: ${err.stack || err}\n`); process.exit(1); });
    return;
  }
  // The editor, as VSCodium's codium.cmd opens it: its out/cli.js with this same Node.
  const { spawn } = require('child_process');
  const child = spawn(process.execPath, [path.join(APP, 'out', 'cli.js'), ...r.args], { stdio: 'inherit', env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, windowsHide: false });
  child.on('error', (err) => { process.stderr.write(`faustian: ${err.message}\n`); process.exit(1); });
  child.on('exit', (code) => process.exit(code === null ? 1 : code));
}

if (require.main === module) { main(); }

module.exports = { route, ENTRIES };
