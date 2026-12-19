// The terminal block on the website: real output of the `faustian` command, run against the real
// hub with the demo chats (demo/window.js) in a scratch HOME. Prints the block's HTML; paste it
// into the <pre class="term"> of site/index.html (the part after "---- HTML ----").
//
//   node site/tools/shots/terminal.js
const path = require('path');
const { spawn } = require('child_process');
const { scratchHome, startDemo, EXT } = require('./demo/window');
const { assertClean } = require('./check');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

/** Runs `faustian …` in the scratch HOME; `during` may act while it runs; `stopAfter` ends it. */
function faustian(home, args, { during, stopAfter } = {}) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, ['--require', path.join(__dirname, 'preload.js'), path.join(EXT, 'cli', 'faustian.js'), ...args], {
      env: { ...process.env, HOME: home, NO_COLOR: '1', COLUMNS: '72' },
    });
    let out = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { out += d; });
    child.on('close', () => resolve(out.replace(/\s+$/, '')));
    if (during) { setTimeout(during, 700); }
    if (stopAfter) { setTimeout(() => child.kill('SIGINT'), stopAfter); }
  });
}

async function main() {
  const home = scratchHome('terminal');
  const demo = await startDemo({ home, lang: 'en' });
  const [recep] = demo.sessions;
  const runs = [];
  try {
    runs.push({ cmd: 'faustian chats', out: await faustian(home, ['chats']) });
    runs.push({
      cmd: 'faustian follow Recep',
      out: await faustian(home, ['follow', 'Recep', '--last', '2'], {
        during: () => demo.append(recep, { kind: 'agent', text: 'All 14 auth tests pass. The link now opens the reset page.' }, 'idle'),
        stopAfter: 2500,
      }),
    });
    runs.push({ cmd: 'faustian allow Temel', steer: true, out: await faustian(home, ['allow', 'Temel']) });
    runs.push({ cmd: 'faustian send Nazlı "add a FAQ to the README" --wait', steer: true, out: await faustian(home, ['send', 'Nazlı', 'add a FAQ to the README', '--wait', '--timeout', '10']) });
  } finally {
    demo.stop();
  }
  const text = runs.map((r) => `$ ${r.cmd}\n${r.out}`).join('\n\n');
  assertClean(text, 'the terminal block');
  console.log(text);
  console.log('\n---- HTML ----\n');
  // The commands that steer a chat show only when the release has them (cli-steer).
  console.log(runs.map((r) => {
    const block = `<span class="p">$</span> ${esc(r.cmd)}\n${esc(r.out)}`;
    return r.steer ? `<span data-feature="cli-steer">\n${block}</span>` : block;
  }).join('\n\n').replace(/\n\n<span data-feature/g, '<span data-feature'));
  await sleep(100);
}

main().then(() => process.exit(0), (e) => { console.error(e.message || e); process.exit(1); });
