// The oracle's FAUSTIAN_LAUNCH_COMMAND. v2's CLI runs it instead of `open -b …` / the editor
// when a test asks to start Faustian without stubbing the launch itself. It never starts
// anything: it records the call in the file's preload log (its first argument) and fails loudly,
// so the file goes red with "tried to launch the app".
'use strict';
const fs = require('fs');
const [log, ...args] = process.argv.slice(2);
try { fs.appendFileSync(log, `launch - ${JSON.stringify(args)}\n`); } catch { /* the oracle sees no log line; the exit code still fails the caller */ }
process.stderr.write('oracle: tried to launch the app (FAUSTIAN_LAUNCH_COMMAND is the oracle stub; nothing was started)\n');
process.exit(97);
