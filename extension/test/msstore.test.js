// The Microsoft Store build, without Windows: msstore.js (whether this is the Store build, and the
// batch lines that go through the app execution alias), cli/launch.js (what the alias's command
// line is for), the jobs' alarm script and the MCP command in the Store build, the package
// version (build/windows/msix-version.js), and the manifest's write virtualization, which must stay
// as narrow as build/windows/STORE-justification.md tells the Store it is.
// Run: node test/msstore.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

const msstore = require('../msstore');
const { route, ENTRIES } = require('../cli/launch');
const { msixVersion } = require('../../build/windows/msix-version');

// ---------------------------------------------------------------- msstore.js

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-msstore-'));
const ext = path.join(root, 'app', 'extensions', 'faustian');
fs.mkdirSync(ext, { recursive: true });
check('no product.json: not the Store build', msstore.inStore(ext) === false);
fs.writeFileSync(path.join(root, 'app', 'product.json'), JSON.stringify({ nameShort: 'Faustian' }));
check('a product.json without the flag: not the Store build', msstore.inStore(ext) === false);
fs.writeFileSync(path.join(root, 'app', 'product.json'), JSON.stringify({ nameShort: 'Faustian', faustianStore: 'microsoft' }));
check('faustianStore: microsoft: the Store build', msstore.inStore(ext) === true);
check('this checkout is not the Store build', msstore.inStore() === false);

const lines = msstore.cmdLines('__jobs-tick', 'C:\\Program Files\\WindowsApps\\F_1\\Faustian.exe', 'C:\\x\\tick.js', ['echo gone', 'exit /b 0']);
const text = lines.join('\r\n');
check('the alias is tried first, with the entry and the arguments', lines[0] === `if not exist "${msstore.ALIAS}" goto direct` && lines[1] === `"${msstore.ALIAS}" __jobs-tick %*`, lines);
check('the alias is the per-user WindowsApps one, expanded when the file runs', msstore.ALIAS === '%LOCALAPPDATA%\\Microsoft\\WindowsApps\\faustian.exe');
check('without the alias: this build directly, as Node', /:direct\r\nif exist "C:\\Program Files\\WindowsApps\\F_1\\Faustian.exe" goto run\r\necho gone\r\nexit \/b 0\r\n:run\r\nset ELECTRON_RUN_AS_NODE=1\r\n"C:\\Program Files\\WindowsApps\\F_1\\Faustian.exe" "C:\\x\\tick.js" %\*$/.test(text), text);

// ---------------------------------------------------------------- the jobs' alarm, the MCP command

const alarm = require('../jobs/alarm');
const plain = alarm.scriptText('win32', 'C:\\F\\Faustian.exe', 'C:\\F\\tick.js', false).cmd;
check('the zip and setup builds: the alarm runs the build by its path', plain.includes('"C:\\F\\Faustian.exe" "C:\\F\\tick.js" %*') && !plain.includes('WindowsApps'), plain);
const store = alarm.scriptText('win32', 'C:\\F\\Faustian.exe', 'C:\\F\\tick.js', true).cmd;
check('the Store build: the alarm goes through the alias', store.includes(`"${msstore.ALIAS}" __jobs-tick %*`), store);
check('the Store build: this build is the fallback, and a missing app is logged', store.includes('"C:\\F\\Faustian.exe" "C:\\F\\tick.js" %*') && /Faustian is not at C:\\F\\Faustian\.exe any more>> ".*tick\.log"\r\nexit \/b 0/.test(store), store);
check('the Store build: a fallback that cannot run is logged, and the alarm still ends quietly', /tick\.js" %\*\r\nif not errorlevel 1 exit \/b 0\r\necho .*did not run the tick \(exit %ERRORLEVEL%\)>> ".*tick\.log"\r\nexit \/b 0\r\n$/.test(store), store);
check('the alarm script uses CRLF', !/[^\r]\n/.test(store));
check('macOS and Linux are untouched by the flag', alarm.scriptText('linux', '/opt/f', '/opt/tick.js', true).bin === alarm.scriptText('linux', '/opt/f', '/opt/tick.js', false).bin);

// ---------------------------------------------------------------- cli/launch.js

const commands = () => ['status', 'chats', 'open', 'help', 'jobs'];
check('a CLI command runs the CLI', route(['chats', '--json'], commands).cli === true);
check('a CLI command in other case runs the CLI (as faustian.cmd)', route(['Status'], commands).cli === true);
check('--version and the help words run the CLI', ['--version', '-v', '--help', '-h', '__complete'].every((w) => route([w], commands).cli === true));
check('open is the CLI\'s', route(['open', 'C:\\p'], commands).cli === true);
check('a path opens the editor', route(['.'], commands).editor === true && route(['C:\\p\\file.txt'], commands).editor === true);
check('a folder named like a command opens with .\\ in front', route(['.\\chats'], commands).editor === true);
check('no arguments opens the editor', route([], commands).editor === true);
check('editor flags open the editor', route(['--new-window', '.'], commands).editor === true);
const tick = route(['__jobs-tick', 'x'], () => { throw new Error('the CLI is not loaded for an entry'); });
check('__jobs-tick runs jobs/tick.js, without loading the CLI', tick.entry === path.join(__dirname, '..', 'jobs', 'tick.js') && tick.args[0] === 'x', tick);
check('__mcp-server runs the MCP server', route(['__mcp-server'], commands).entry === path.join(__dirname, '..', 'mcp-server', 'server.js'));
check('the entries exist', Object.values(ENTRIES).every((f) => fs.existsSync(f)));
check('an entry name is exact', route(['__JOBS-TICK'], commands).editor === true);
check('the real command list is read when needed', route(['chats']).cli === true && route(['README.md']).editor === true);
// The words faustian.cmd sends to the CLI are the CLI's commands and the help words.
const cmdWords = /for %%c in \(([^)]*)\)/.exec(fs.readFileSync(path.join(__dirname, '..', 'cli', 'faustian.cmd'), 'utf8'))[1].split(/\s+/).filter(Boolean);
const differ = cmdWords.filter((w) => !route([w]).cli);
check('every word faustian.cmd sends to the CLI, launch.js does too', !differ.length, differ);

// ---------------------------------------------------------------- the package version

const cases = [
  ['2.0.0-beta.4', '2.0.304.0'], ['v2.0.0-beta.4', '2.0.304.0'], ['2.0.0-alpha.1', '2.0.1.0'], ['2.0.0-rc.2', '2.0.602.0'],
  ['2.0.0', '2.0.999.0'], ['2.0.1-beta.1', '2.0.1301.0'], ['2.1.0', '2.1.999.0'], ['10.3.64', '10.3.64999.0'],
];
for (const [v, want] of cases) { const got = (() => { try { return msixVersion(v); } catch (e) { return e.message; } })(); check(`${v} → ${want}`, got === want, got); }
const order = ['2.0.0-alpha.3', '2.0.0-beta.1', '2.0.0-beta.4', '2.0.0-beta.12', '2.0.0-rc.1', '2.0.0', '2.0.1-alpha.1', '2.0.1', '2.1.0-beta.1', '3.0.0-beta.1'];
const num = (v) => msixVersion(v).split('.').map(Number).reduce((a, n) => a * 65536 + n, 0);
check('the package version grows in semver order', order.every((v, i) => !i || num(v) > num(order[i - 1])), order.map(msixVersion));
for (const bad of ['2.0.0-ci.5', '2.0.0-beta', '2.0.0-beta.0', '2.0.0-beta.300', '2.0.65', 'x', '', '0.0.0-alpha.0']) {
  let threw = false;
  try { msixVersion(bad); } catch { threw = true; }
  check(`${JSON.stringify(bad)} is refused`, threw);
}

// ---------------------------------------------------------------- the manifest's virtualization

const WIN = path.join(__dirname, '..', '..', 'build', 'windows');
const manifest = fs.readFileSync(path.join(WIN, 'msix', 'AppxManifest.xml'), 'utf8');
const justification = fs.readFileSync(path.join(WIN, 'STORE-justification.md'), 'utf8');
const values = (tag, xml = manifest) => [...xml.matchAll(new RegExp(`<${tag}>([^<]*)</${tag}>`, 'g'))].map((m) => m[1]);
const dirs = values('virtualization:ExcludedDirectory');
const keys = values('virtualization:ExcludedKey');
check('no comment holds "--" (not allowed in XML)', [...manifest.matchAll(/<!--([\s\S]*?)-->/g)].every((m) => !m[1].includes('--')));
check('the virtualization namespace is declared and ignorable',
  manifest.includes('xmlns:virtualization="http://schemas.microsoft.com/appx/manifest/virtualization/windows10"') && /IgnorableNamespaces="[^"]*\bvirtualization\b[^"]*"/.test(manifest));
check('virtualization is not turned off altogether (no desktop6 switches)', !/desktop6:(FileSystem|Registry)WriteVirtualization/.test(manifest));
check('the excluded folders are exactly the reviewed ones', JSON.stringify(dirs) === JSON.stringify([
  '$(KnownFolder:RoamingAppData)\\npm', '$(KnownFolder:RoamingAppData)\\Python', '$(KnownFolder:LocalAppData)\\Programs\\Python', '$(KnownFolder:RoamingAppData)\\GitHub CLI',
]), dirs);
check('the excluded registry keys are exactly HKCU\\Environment', JSON.stringify(keys) === JSON.stringify(['HKEY_CURRENT_USER\\Environment']), keys);
const minVersion = (/MinVersion="([\d.]+)"/.exec(manifest) || [])[1] || '';
const build = Number(minVersion.split('.')[2]);
check('the package needs Windows 11 (22000), where the exclusions are honoured', build >= 22000, minVersion);
check('the exclusions need unvirtualizedResources, and runFullTrust stays', /Name="unvirtualizedResources"/.test(manifest) && /Name="runFullTrust"/.test(manifest));
// Plan B (MSIX_VIRTUALIZATION=full): msix.ps1 drops the marked parts with this same pattern.
const MARKED = '<!--@unvirtualized-->[\\s\\S]*?<!--@/unvirtualized-->';
const planB = manifest.replace(new RegExp(MARKED, 'g'), '');
check('msix.ps1 drops the marked parts with the same pattern', fs.readFileSync(path.join(WIN, 'msix.ps1'), 'utf8').includes(`'${MARKED}'`));
check('plan B: no exclusions and no unvirtualizedResources, runFullTrust stays', !/<virtualization:|Name="unvirtualizedResources"/.test(planB) && /Name="runFullTrust"/.test(planB));
check('plan B: still balanced Properties and Capabilities', /<Properties>[\s\S]*<\/Properties>/.test(planB) && /<Capabilities>\s*<rescap:Capability Name="runFullTrust" \/>\s*<\/Capabilities>/.test(planB), planB.slice(planB.indexOf('<Capabilities>')));
// What the Store is told: every excluded place by the name a person knows it by.
const known = (d) => d.replace('$(KnownFolder:RoamingAppData)', '%APPDATA%').replace('$(KnownFolder:LocalAppData)', '%LOCALAPPDATA%');
const unnamed = [...dirs.map(known), 'HKCU\\Environment'].filter((x) => !justification.includes(x));
check('the justification names every excluded folder and key', !unnamed.length, unnamed);

fs.rmSync(root, { recursive: true, force: true });
console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
