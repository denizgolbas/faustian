// Docker and memory, without a real engine: the stream decoders, the ring buffer and merging, stats
// figures, engine discovery in fake home folders, compose grouping (worktrees with clashing names),
// target resolution, redaction, the tiers, memory and process figures from recorded output, and a
// fake engine on a Unix socket for the service, its event watch, logs and stats.
// Run: node test/docker.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const http = require('http');
const path = require('path');
const crypto = require('crypto');

const api = require('../docker/api');
const engines = require('../docker/engines');
const compose = require('../docker/compose');
const redact = require('../docker/redact');
const { resolve } = require('../docker/resolve');
const ops = require('../docker/ops');
const { Ring, mergeByTime, matcher } = require('../docker/logs');
const { cpuPercent, memoryOf } = require('../docker/stats');
const memory = require('../resources/memory');
const procs = require('../resources/procs');
const linkOps = require('../link/ops');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-docker-'));

/** A multiplexed frame: 8-byte header (stream, 0, 0, 0, length) and the payload. */
const frame = (stream, text) => { const body = Buffer.from(text); const h = Buffer.alloc(8); h[0] = stream; h.writeUInt32BE(body.length, 4); return Buffer.concat([h, body]); };

function decoders() {
  const got = [];
  const d = new api.Demuxer((s, b) => got.push([s, b.toString()]));
  const all = Buffer.concat([frame(1, 'one\n'), frame(2, 'two\n'), frame(1, 'three\n')]);
  d.push(all.subarray(0, 5));
  d.push(all.subarray(5, 15));
  d.push(all.subarray(15));
  check('demux: frames split across chunks and several in one', JSON.stringify(got) === JSON.stringify([['out', 'one\n'], ['err', 'two\n'], ['out', 'three\n']]), got);

  const lines = [];
  const sp = new api.LineSplitter((s, l) => lines.push([s, l]));
  const euro = Buffer.from('price €5\n');
  sp.push('out', Buffer.from('par'));
  sp.push('out', Buffer.concat([Buffer.from('tial\r\nsec'), euro.subarray(0, 7)]));
  sp.push('out', euro.subarray(7));
  sp.push('err', Buffer.from('no end'));
  sp.flush();
  check('lines: partial lines, CRLF, a character split across chunks', JSON.stringify(lines) === JSON.stringify([['out', 'partial'], ['out', 'secprice €5'], ['err', 'no end']]), lines);

  check('multiplexed by content type', api.isMultiplexed({ headers: { 'content-type': 'application/vnd.docker.multiplexed-stream' } }, true) === true);
  check('raw stream by content type', api.isMultiplexed({ headers: { 'content-type': 'application/vnd.docker.raw-stream' } }, false) === false);
  check('no content type: TTY means raw', api.isMultiplexed({ headers: {} }, true) === false && api.isMultiplexed({ headers: {} }, false) === true);

  const a = api.splitTimestamp('2026-12-19T16:45:41.1234Z hello world');
  const b = api.splitTimestamp('2026-12-19T16:45:41.12345Z later');
  check('timestamps: split and padded so they sort as text', a.text === 'hello world' && a.ts === '2026-12-19T16:45:41.123400000Z' && a.ts < b.ts && a.t === Date.parse('2026-12-19T16:45:41.1234Z'), [a, b]);
  check('timestamps: a line without one is kept whole', api.splitTimestamp('plain').text === 'plain');
  check('api version: lower of server and tested, refused below 1.41', api.pickVersion('1.54') === '1.54' && api.pickVersion('1.60') === `1.${api.MAX_MINOR}` && api.pickVersion('1.41') === '1.41' && api.pickVersion('1.40') === null, [api.pickVersion('1.60')]);
  check('query string: objects become JSON', api.queryString({ all: 1, filters: { id: ['x'] }, skip: undefined }) === '?all=1&filters=%7B%22id%22%3A%5B%22x%22%5D%7D');
}

function ringAndMerge() {
  const r = new Ring(5, 10 ** 6);
  for (let i = 0; i < 8; i++) { r.push({ t: i, ts: String(i), text: `l${i}` }); }
  check('ring: keeps the last N lines', r.lines.length === 5 && r.lines[0].text === 'l3');
  check('ring: lines after a position', r.after(6).map((l) => l.text).join() === 'l6,l7');
  const big = new Ring(1000, 500);
  for (let i = 0; i < 50; i++) { big.push({ t: i, ts: '', text: 'x'.repeat(40) }); }
  check('ring: kept within its byte size', big.bytes <= 500 && big.lines.length < 50, big.lines.length);
  const merged = mergeByTime([[{ t: 1, ts: 'a', src: 'api' }, { t: 4, ts: 'd', src: 'api' }], [{ t: 2, ts: 'b', src: 'db' }, { t: 3, ts: 'c', src: 'db' }, { t: 5, ts: 'e', src: 'db' }]]);
  check('project logs merged by time', merged.map((l) => l.ts).join('') === 'abcde');
  check('search: text ignores case, /regex/ works', matcher('ERROR')('an error here') && matcher('/^GET \\/api/')('GET /api/x') && !matcher('/^GET/')('POST /') && matcher('')('x'));
  // Search among 5,000 lines finds the one.
  const lines = Array.from({ length: 5000 }, (_, i) => `line ${i} ${i === 4321 ? 'needle' : 'hay'}`);
  const started = Date.now();
  const hits = lines.filter(matcher('needle'));
  check('search: a line among 5,000, quickly', hits.length === 1 && Date.now() - started < 50);
}

function statsFigures() {
  const prev = { cpu_stats: { cpu_usage: { total_usage: 1000 }, system_cpu_usage: 10000, online_cpus: 4 } };
  const cur = { cpu_stats: { cpu_usage: { total_usage: 1500 }, system_cpu_usage: 12000, online_cpus: 4 } };
  check('cpu: from two samples, times the cpus', Math.abs(cpuPercent(prev, cur) - 100) < 1e-9, cpuPercent(prev, cur));
  check('cpu: no previous sample gives nothing', cpuPercent(null, cur) === null);
  check('memory: cgroup v2 subtracts inactive_file', memoryOf({ memory_stats: { usage: 1000, limit: 4000, stats: { inactive_file: 300 } } }).used === 700);
  check('memory: cgroup v1 subtracts total_inactive_file', memoryOf({ memory_stats: { usage: 1000, limit: 4000, stats: { total_inactive_file: 100, cache: 400 } } }).used === 900);
  check('memory: older engines subtract cache', memoryOf({ memory_stats: { usage: 1000, limit: 4000, stats: { cache: 400 } } }).used === 600);
  check('memory: a stopped container has none', memoryOf({ memory_stats: {} }) === null);
}

function discovery() {
  const home = path.join(TMP, 'home1');
  const meta = (name, host, desc) => {
    const dir = path.join(home, '.docker', 'contexts', 'meta', crypto.createHash('sha256').update(name).digest('hex'));
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'meta.json'), JSON.stringify({ Name: name, Metadata: { Description: desc }, Endpoints: { docker: { Host: host, SkipTLSVerify: false } } }));
    return dir;
  };
  fs.mkdirSync(path.join(home, '.docker', 'run'), { recursive: true });
  fs.mkdirSync(path.join(home, '.orbstack', 'run'), { recursive: true });
  fs.mkdirSync(path.join(home, '.colima', 'work'), { recursive: true });
  const desktopSock = path.join(home, '.docker', 'run', 'docker.sock');
  fs.writeFileSync(desktopSock, '');
  fs.writeFileSync(path.join(home, '.orbstack', 'run', 'docker.sock'), '');
  fs.writeFileSync(path.join(home, '.colima', 'work', 'docker.sock'), '');
  fs.symlinkSync(desktopSock, path.join(home, 'link.sock'));
  meta('desktop-linux', `unix://${desktopSock}`, 'Docker Desktop');
  meta('linked', `unix://${path.join(home, 'link.sock')}`, 'same socket');
  meta('server', 'ssh://deploy@build.example:2222', '');
  const tlsDir = path.join(home, '.docker', 'contexts', 'tls', crypto.createHash('sha256').update('secure').digest('hex'), 'docker');
  meta('secure', 'tcp://10.0.0.5:2376', '');
  fs.mkdirSync(tlsDir, { recursive: true });
  fs.writeFileSync(path.join(tlsDir, 'ca.pem'), 'CA');
  fs.writeFileSync(path.join(home, '.docker', 'config.json'), JSON.stringify({ currentContext: 'desktop-linux', auths: { 'x': { auth: 'c2VjcmV0' } } }));
  check('context folder is the sha256 of its name', engines.contextHash('desktop-linux') === crypto.createHash('sha256').update('desktop-linux').digest('hex'));
  // The macOS and Linux sockets (Windows has named pipes instead, checked below).
  const posix = { platformName: 'linux' };
  const list = engines.candidates({ home, env: {}, ...posix });
  const ids = list.map((c) => c.id);
  check('contexts found; current one first', ids[0] === 'context:desktop-linux' && list[0].current, ids);
  check('one socket listed once (a link to it is the same)', list.filter((c) => c.endpoint.path && !c.endpoint.path.startsWith('\\\\.\\pipe\\') && fs.realpathSync(c.endpoint.path) === fs.realpathSync(desktopSock)).length === 1, ids);
  check('ssh and tls contexts parsed', list.some((c) => c.endpoint.kind === 'ssh' && c.endpoint.target === 'deploy@build.example' && c.endpoint.port === 2222) && list.some((c) => c.endpoint.kind === 'tcp' && c.endpoint.tls && String(c.endpoint.tls.ca) === 'CA'), list.map((c) => c.endpoint));
  check('known sockets: OrbStack and a colima profile', list.some((c) => c.endpoint.path && c.endpoint.path.includes('.orbstack')) && list.some((c) => c.endpoint.path && c.endpoint.path.includes(path.join('.colima', 'work'))));
  const withHost = engines.candidates({ home, env: { DOCKER_HOST: 'tcp://127.0.0.1:2375' }, ...posix });
  check('DOCKER_HOST comes first and is the current one', withHost[0].source === 'env' && withHost[0].current && !withHost.find((c) => c.id === 'context:desktop-linux').current);
  const viaShell = engines.candidates({ home, env: {}, shellEnv: { DOCKER_CONTEXT: 'server' }, ...posix });
  // A socket outside the home (as /var/run/docker.sock is): left out with system: false.
  const runDir = path.join(TMP, 'run1');
  fs.mkdirSync(runDir, { recursive: true });
  fs.writeFileSync(path.join(runDir, 'docker.sock'), '');
  const everywhere = engines.candidates({ home, env: { XDG_RUNTIME_DIR: runDir }, ...posix });
  const homeOnly = engines.candidates({ home, env: { XDG_RUNTIME_DIR: runDir }, ...posix, system: false });
  const outside = (l) => l.some((c) => c.endpoint.path === path.join(runDir, 'docker.sock'));
  check('system: false: no socket outside the home, the home\'s still', outside(everywhere) && !outside(homeOnly) && homeOnly.some((c) => c.id === 'context:desktop-linux'), homeOnly.map((c) => c.id));
  check('Windows: the Docker Desktop and Podman named pipes are known', engines.knownSockets(home, {}, 'win32').includes('\\\\.\\pipe\\docker_engine') && engines.knownSockets(home, {}, 'win32').every((p) => p.startsWith('\\\\.\\pipe\\')));
  check('DOCKER_CONTEXT from the login shell picks the context', viaShell[0].id === 'context:server');
  check('parseHost', engines.parseHost('unix:///var/run/docker.sock').path === '/var/run/docker.sock' && engines.parseHost('tcp://h:1').port === 1 && engines.parseHost('ssh://u@h').target === 'u@h' && engines.parseHost('npipe:////./pipe/x').path === '\\\\.\\pipe\\x');
  check('kind from a socket path', engines.kindFromPath('/u/.orbstack/run/docker.sock') === 'orbstack' && engines.kindFromPath('/u/.colima/default/docker.sock') === 'colima' && engines.kindFromPath('/run/user/1/podman/podman.sock') === 'podman' && engines.kindFromPath('/u/.docker/run/docker.sock') === 'desktop');
  check('describe: Docker Desktop', engines.describe({ OperatingSystem: 'Docker Desktop', NCPU: 8, MemTotal: 16 * 1024 ** 3 }, { Version: '29.5' }, { kind: 'unix', path: '/x' }).kind === 'desktop');
  check('describe: OrbStack', engines.describe({ OperatingSystem: 'OrbStack' }, {}, null).kind === 'orbstack');
  check('describe: Podman by its component', engines.describe({ OperatingSystem: 'fedora' }, { Components: [{ Name: 'Podman Engine' }] }, { kind: 'unix', path: '/run/podman/podman.sock' }).kind === 'podman');
  check('describe: colima by its path', engines.describe({ OperatingSystem: 'Ubuntu 24.04' }, {}, { kind: 'unix', path: '/u/.colima/default/docker.sock' }).kind === 'colima');
  check('label', engines.label({ about: { product: 'OrbStack', cpus: 8, memory: 16 * 1024 ** 3 } }) === 'OrbStack · 8 CPUs · 16.0 GB');
  if (process.platform === 'win32') {
    check('start hints (Windows): Docker Desktop.exe, podman machine start', /Docker Desktop\.exe"$/.test(engines.startHint('desktop').text) && engines.startHint('podman').text === 'podman machine start');
  } else {
    check('start hints', engines.startHint('colima', { path: '/u/.colima/work/docker.sock' }).text === 'colima start --profile work' && engines.startHint('desktop').text === 'open -a Docker');
  }
  const es = [{ id: 'a', name: 'a', state: 'stopped', current: true }, { id: 'b', name: 'b', state: 'running' }, { id: 'c', name: 'orb', context: 'orb', state: 'running' }];
  check('choose: setting, then saved, then current running, then first running', engines.choose(es, { setting: 'orb' }).id === 'c' && engines.choose(es, { saved: 'b' }).id === 'b' && engines.choose(es, {}).id === 'b');
}

function composeGrouping() {
  // Two worktrees of one repository, each running a project with the same service names.
  const repo = path.join(TMP, 'shop');
  const wt = path.join(TMP, 'shop-feature');
  fs.mkdirSync(path.join(repo, '.git', 'worktrees', 'shop-feature'), { recursive: true });
  fs.mkdirSync(wt, { recursive: true });
  fs.writeFileSync(path.join(wt, '.git'), `gitdir: ${path.join(repo, '.git', 'worktrees', 'shop-feature')}\n`);
  const c = (id, project, dir, service, state, status, extra = {}) => compose.normalize({
    Id: id, Names: [`/${project}-${service}-1`], Image: `${service}:latest`, State: state, Status: status,
    Labels: { 'com.docker.compose.project': project, 'com.docker.compose.service': service, 'com.docker.compose.project.working_dir': dir, 'com.docker.compose.project.config_files': path.join(dir, 'compose.yaml'), 'com.docker.compose.container-number': '1', 'com.docker.compose.oneoff': 'False' },
    Ports: [{ IP: '0.0.0.0', PrivatePort: 80, PublicPort: 8080, Type: 'tcp' }, { IP: '::', PrivatePort: 80, PublicPort: 8080, Type: 'tcp' }], ...extra,
  });
  const list = [
    c('a1', 'shop', repo, 'api', 'running', 'Up 2 hours (healthy)'),
    c('a2', 'shop', repo, 'db', 'running', 'Up 2 hours (unhealthy)'),
    c('b1', 'shop-feature', wt, 'api', 'exited', 'Exited (1) 5 minutes ago', { Health: { Status: 'unhealthy' } }),
    c('b2', 'shop-feature', wt, 'db', 'running', 'Up 1 minute (health: starting)'),
    compose.normalize({ Id: 'z1', Names: ['/lonely'], Image: 'redis', State: 'running', Status: 'Up', Labels: {} }),
  ];
  check('normalize: health from the status text, ports once for IPv4 and IPv6', list[0].health === 'healthy' && list[1].health === 'unhealthy' && list[3].health === 'starting' && list[0].ports.length === 1);
  check('normalize: exit code; a stopped container has no health', list[2].exitCode === 1 && list[2].health === 'none');
  const g = compose.group(list, [wt]);
  check('projects of open folders first', g.projects[0].name === 'shop-feature' && g.projects[0].folder === wt, g.projects.map((p) => p.name));
  check('worktrees: same repository, each with its worktree', g.projects[0].repo === 'shop' && g.projects[0].worktree === 'shop-feature' && g.projects[1].repo === 'shop' && g.projects[1].worktree === null);
  check('counts and worst health', g.projects[1].running === 2 && g.projects[1].total === 2 && g.projects[1].health === 'unhealthy' && g.projects[0].running === 1 && g.projects[0].problems === 1);
  check('containers without a project apart', g.other.length === 1 && g.other[0].name === 'lonely');
  // Compose files in a folder that nothing runs from yet.
  const fresh = path.join(TMP, 'fresh');
  fs.mkdirSync(path.join(fresh, 'docker'), { recursive: true });
  fs.writeFileSync(path.join(fresh, 'compose.yaml'), 'name: My_App\nservices:\n  web:\n    image: nginx\n');
  fs.writeFileSync(path.join(fresh, 'compose.override.yaml'), 'services: {}\n');
  fs.writeFileSync(path.join(fresh, 'docker', 'docker-compose.yml'), 'services: {}\n');
  fs.writeFileSync(path.join(fresh, 'docker', '.env'), 'COMPOSE_PROJECT_NAME=tools\n');
  const found = compose.composeProjectsIn(fresh);
  check('compose files: name: in the file (normalized), override added, docker/ with .env name', found.length === 2 && found[0].name === 'my_app' && found[0].files.length === 2 && found[1].name === 'tools', found);
  const g2 = compose.group([], [fresh], found);
  check('a folder\'s project shows before it runs', g2.projects.length === 2 && g2.projects[0].notStarted && g2.projects[0].filesExist);
  const cmd = compose.composeCommand({ bin: '/usr/local/bin/docker', engine: { context: 'orbstack' }, project: { name: 'shop', workingDir: repo, configFiles: ['/x/compose.yaml', '/x/compose.override.yaml'], envFiles: [] }, action: 'rebuild', services: ['api'] });
  check('compose command: project, files, rebuild waits', cmd.args.join(' ') === `compose -p shop --project-directory ${repo} -f /x/compose.yaml -f /x/compose.override.yaml up -d --build --wait api` && cmd.env.DOCKER_CONTEXT === 'orbstack');
  check('compose command: down with volumes', compose.composeCommand({ bin: 'docker', engine: { host: 'unix:///s' }, project: { name: 'p', configFiles: [] }, action: 'downVolumes' }).args.slice(-2).join(' ') === 'down -v');
  check('engine env: a socket without a context', compose.engineEnv({ host: 'unix:///s' }).DOCKER_HOST === 'unix:///s');
  return list;
}

function resolution(list) {
  check('resolve: a service in the caller\'s own project', resolve('api', list, { project: 'shop-feature' }).container.id === 'b1');
  check('resolve: project/service', resolve('shop/api', list).container.id === 'a1');
  check('resolve: two projects with the service is an error naming both', /shop\/api.*shop-feature\/api|shop-feature\/api.*shop\/api/.test(resolve('api', list).error || ''), resolve('api', list));
  check('resolve: container name and id prefix', resolve('lonely', list).container.id === 'z1' && resolve('/lonely', list).container.id === 'z1');
  const ids = [{ id: 'abc123', name: 'x' }, { id: 'abd456', name: 'y' }];
  check('resolve: a unique id prefix of three or more', resolve('abd', ids).container.name === 'y' && /no container/.test(resolve('ab', ids).error));
  check('resolve: an ambiguous id prefix is an error naming both', /abc starts the ids of 2 containers: x, z/.test(resolve('abc', [...ids, { id: 'abc999', name: 'z' }]).error || ''));
  check('resolve: nothing found', /no container named/.test(resolve('nope', list).error));
}

function redaction() {
  const raw = {
    Name: '/shop-api-1',
    Config: { Image: 'api', Env: ['DATABASE_URL=postgres://u:p@db/x', 'API_TOKEN=abcdef123456', 'DEBUG'], Labels: { 'com.docker.compose.project': 'shop', 'traefik.http.middlewares.auth.basicauth.users': 'admin:$apr1$x', 'version': '3' }, Cmd: ['node', 'server.js'], Healthcheck: { Test: ['CMD-SHELL', 'curl -f localhost'] } },
    HostConfig: { RestartPolicy: { Name: 'unless-stopped' }, Memory: 512 * 1024 ** 2 },
    State: { Status: 'running', ExitCode: 0, Health: { Status: 'healthy', Log: [{ ExitCode: 0, Output: 'ok' }] } },
    Mounts: [{ Type: 'volume', Name: 'shop_db', Destination: '/data', RW: true }],
    NetworkSettings: { Ports: { '80/tcp': [{ HostIp: '0.0.0.0', HostPort: '8080' }] }, Networks: { shop_default: {} } },
  };
  const { data, hidden } = redact.inspect(raw);
  const text = JSON.stringify(data);
  check('inspect: every environment value hidden, names kept', data.Config.Env[0] === 'DATABASE_URL=•••' && data.Config.Env[1] === 'API_TOKEN=•••' && data.Config.Env[2] === 'DEBUG' && !text.includes('abcdef123456') && !text.includes('postgres://'));
  check('inspect: secret-looking label values hidden, others kept', data.Config.Labels['traefik.http.middlewares.auth.basicauth.users'] === '•••' && data.Config.Labels.version === '3' && data.Config.Labels['com.docker.compose.project'] === 'shop');
  check('inspect: the hidden count', hidden === 3, hidden);
  check('inspect: the original is untouched', raw.Config.Env[1] === 'API_TOKEN=abcdef123456');
  const s = redact.summary(raw);
  check('summary: what it says, and no environment', s.command === 'node server.js' && s.restart === 'unless-stopped' && s.ports[0] === '8080 → 80/tcp' && s.mounts[0] === 'shop_db → /data' && s.healthcheck === 'curl -f localhost' && !JSON.stringify(s).includes('abcdef'));
  const cfg = redact.composeConfig({ services: { api: { environment: { SECRET: 'x', PLAIN: 'y' }, build: { args: { NPM_TOKEN: 'z' } }, labels: ['a=b', 'my.password=hunter2'] } }, secrets: { s: { content: 'top' } } });
  const cfgText = JSON.stringify(cfg);
  check('compose config: environment, build args, secret labels and secret contents hidden', cfg.services.api.environment.PLAIN === '•••' && !cfgText.includes('hunter2') && !cfgText.includes('"z"') && !cfgText.includes('top') && cfg.services.api.labels[0] === 'a=b');
  const secrets = redact.secretValues(raw.Config.Env);
  check('log masking: secret-looking values only', secrets.length === 1 && redact.maskLine('token is abcdef123456 ok', secrets) === 'token is ••• ok' && redact.maskLine('postgres://u:p@db/x', secrets) === 'postgres://u:p@db/x');
}

function tiers() {
  const read = ops.byName['docker.logs'];
  const operate = ops.byName['docker.restart'];
  const destroy = ops.byName['docker.composeDown'];
  const prune = ops.byName['docker.prune'];
  check('tier: read is for everyone', ops.decide(read, { kind: 'link' }) === 'allow' && ops.decide(read, { kind: 'agent' }) === 'allow' && ops.decide(read, { kind: 'phone' }) === 'allow');
  check('tier: operate over Link needs the docker grant', ops.decide(operate, { kind: 'link', grants: new Set(['read']) }) === 'deny' && ops.decide(operate, { kind: 'link', grants: new Set(['read', 'docker']) }) === 'allow');
  check('tier: an agent operates in its own project, asks elsewhere', ops.decide(operate, { kind: 'agent', ownProject: true }) === 'allow' && ops.decide(operate, { kind: 'agent', ownProject: false }) === 'confirm' && ops.decide(operate, { kind: 'agent', reach: 'ask', ownProject: true }) === 'confirm' && ops.decide(operate, { kind: 'agent', reach: 'all' }) === 'allow');
  check('tier: destroy always asks a person, whoever calls', ops.decide(destroy, { kind: 'user' }) === 'confirm' && ops.decide(destroy, { kind: 'agent', ownProject: true }) === 'confirm' && ops.decide(destroy, { kind: 'link', grants: new Set(['read', 'docker']) }) === 'confirm');
  check('tier: automatic approval does not answer destroy', ops.decide(destroy, { kind: 'agent', ownProject: true, autoApprove: true, reach: 'all' }) === 'confirm');
  check('tier: prune is for people only, destroy never from the phone', ops.decide(prune, { kind: 'agent' }) === 'deny' && ops.decide(prune, { kind: 'link' }) === 'deny' && ops.decide(prune, { kind: 'user' }) === 'confirm' && ops.decide(destroy, { kind: 'phone' }) === 'deny');
  check('tier: unknown callers get nothing', ops.decide(operate, {}) === 'deny');
  const rows = ops.linkRows();
  check('Link: read rows need read, operate rows the docker grant, no destroy rows', rows.every((r) => !['docker.remove', 'docker.composeDown', 'docker.kill', 'docker.prune'].includes(r.name)) && rows.find((r) => r.name === 'docker.logs').grant === 'read' && rows.find((r) => r.name === 'docker.restart').grant === 'docker');
  check('Link: the rows are in link/ops.js and check their arguments', !!linkOps.byName['docker.logs'] && linkOps.check(linkOps.byName['docker.logs'], { target: 'api', tail: 5000 }).includes('at most') && linkOps.check(linkOps.byName['docker.logs'], {}).includes('required') && linkOps.check(linkOps.byName['docker.logs'], { target: 'api', stderrOnly: true }) === '');
}

function memoryFigures() {
  const vmStat = `Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                                     3695.
Pages active:                                 441830.
Pages inactive:                               438290.
Pages speculative:                              2687.
Pages throttled:                                   0.
Pages wired down:                             288678.
Pages purgeable:                                1000.
"Translation faults":                   108302006322.
File-backed pages:                            263587.
Anonymous pages:                              619220.
Pages stored in compressor:                  4175645.
Pages occupied by compressor:                 865271.
`;
  const vm = memory.parseVmStat(vmStat);
  check('vm_stat parsed', vm.pageSize === 16384 && vm.wired === 288678 && vm.anonymous === 619220 && vm.compressor === 865271 && vm.purgeable === 1000);
  const swap = memory.parseSwap('total = 11264.00M  used = 9934.00M  free = 1330.00M  (encrypted)');
  check('swap parsed', swap.total === 11264 * 1024 ** 2 && swap.used === 9934 * 1024 ** 2);
  const f = memory.macFigures({ vm, total: 32 * 1024 ** 3, swap, level: 2 });
  const expectUsed = ((619220 - 1000) + 288678 + 865271) * 16384;
  check('macOS: used = app + wired + compressed, as Activity Monitor', f.used === expectUsed && f.app === (619220 - 1000) * 16384 && f.pressure === 'warning', f);
  check('macOS: pressure levels', memory.macFigures({ vm, total: 32 * 1024 ** 3, swap, level: 4 }).pressure === 'critical' && memory.macFigures({ vm, total: 32 * 1024 ** 3, swap, level: 1 }).pressure === 'normal');
  const mi = memory.parseMeminfo('MemTotal:       16000000 kB\nMemFree:         1000000 kB\nMemAvailable:    6000000 kB\nBuffers:          100000 kB\nCached:          3000000 kB\nSwapTotal:       2000000 kB\nSwapFree:        1500000 kB\n');
  const psi = memory.parsePsi('some avg10=12.50 avg60=3.00 avg300=1.00 total=1\nfull avg10=0.50 avg60=0.10 avg300=0.00 total=1\n');
  const lf = memory.linuxFigures({ meminfo: mi, psi });
  check('Linux: used = total - available; swap; PSI pressure', lf.used === 10000000 * 1024 && lf.swapUsed === 500000 * 1024 && lf.pressure === 'warning', lf);
  check('Linux: PSI levels', memory.psiPressure({ some: 1, full: 0 }) === 'normal' && memory.psiPressure({ some: 50, full: 0 }) === 'critical' && memory.psiPressure({ some: 20, full: 15 }) === 'critical');
}

async function samplerSpeeds() {
  let n = 0;
  const s = new memory.MemorySampler({ slow: 200, fast: 40, sampleFn: async () => ({ n: ++n, used: 1, total: 2 }) });
  s.start();
  await sleep(450);
  const slow = n;
  s.setFast('view', true);
  await sleep(450);
  const fast = n - slow;
  s.setFast('view', false);
  await sleep(50);
  const before = n;
  await sleep(300);
  s.stop();
  check('sampler: slow while nothing looks, fast while a view is in sight', slow >= 2 && slow <= 4 && fast >= 7, { slow, fast });
  check('sampler: back to slow when the view goes', n - before <= 2, n - before);
  check('sampler: its own cost is counted', s.cost.samples === n);
}

function processGroups() {
  const ps = `    1     0   1000  0.0 /sbin/launchd
  100     1 400000  1.0 /Applications/Faustian.app/Contents/MacOS/Faustian
  110   100 300000  2.0 /Applications/Faustian.app/Contents/Frameworks/Faustian Helper (Renderer).app/Contents/MacOS/Faustian Helper (Renderer)
  120   100 200000  3.0 /Applications/Faustian.app/Contents/Frameworks/Faustian Helper (Plugin).app/Contents/MacOS/Faustian Helper (Plugin)
  200   120 100000  0.5 /usr/local/bin/node
  210   200 900000 25.0 /Users/u/.local/bin/claude
  220   210  50000  0.1 /usr/local/bin/node
  230   210 300000 10.0 /usr/local/bin/node
  300   120  80000  0.0 /usr/local/bin/node
  310   300 120000  1.0 /opt/homebrew/bin/codex
  400     1 5000000 50.0 /System/Library/Frameworks/Virtualization.framework/Versions/A/XPCServices/com.apple.Virtualization.VirtualMachine.xpc/Contents/MacOS/com.apple.Virtualization.VirtualMachine
  500     1  20000  0.0 /Library/Developer/PrivateFrameworks/CoreSimulator.framework/Resources/bin/launchd_sim
  510   500 600000  5.0 /Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/SpringBoard
  600     1 700000  4.0 /Applications/Other.app/Contents/MacOS/Other
`;
  const list = procs.parsePs(ps);
  check('ps parsed, names with spaces kept', list.length === 14 && list[2].comm.endsWith('Faustian Helper (Renderer)') && list[5].rss === 900000 * 1024);
  const t = procs.tree(list);
  check('subtree', procs.subtree(t, 200).map((p) => p.pid).sort().join() === '200,210,220,230');
  check('app root found from the extension host', procs.appRoot(t, 120, '/Applications/Faustian.app/Contents/Frameworks/Faustian Helper (Plugin).app/Contents/MacOS/Faustian Helper (Plugin)') === 100);
  const used = 12 * 1024 ** 3;
  const r = procs.groups({
    procs: list, used, selfPid: 120, execPath: '/Applications/Faustian.app/Contents/Frameworks/Faustian Helper (Plugin).app/Contents/MacOS/Faustian Helper (Plugin)',
    agents: [{ id: 'c1', name: 'Deli Recep', color: '#d97757', pid: 200 }, { id: 'c2', name: 'Lucky Jack', pid: 300 }, { id: 'gone', name: 'Gone', pid: 999 }],
    sims: [{ udid: 'U1', name: 'iPhone 17', pid: 500 }],
    docker: { name: 'Docker Desktop', vmPids: [400], limit: 8 * 1024 ** 3, projects: [{ name: 'shop', mem: 3 * 1024 ** 3, cpu: 20, count: 4 }], inVm: true },
  });
  const by = Object.fromEntries(r.groups.map((g) => [g.id, g]));
  const kb = 1024;
  check('agents: each chat\'s whole tree, the biggest program named', by['agent:c1'].mem === (100000 + 900000 + 50000 + 300000) * kb && by['agent:c1'].top === 'claude' && by['agent:c2'].mem === 200000 * kb && !by['agent:gone']);
  check('editor: its processes, without the agents\' trees', by.editor.mem === (400000 + 300000 + 200000) * kb, by.editor.mem / kb);
  check('docker: the VM\'s size on the Mac, containers inside it per project', by.docker.mem === 5000000 * kb && by.docker.containers === 3 * 1024 ** 3 && by.docker.children[0].name === 'shop');
  check('simulator: its launchd_sim tree', by['sim:U1'].mem === 620000 * kb);
  check('groups add up to the used memory with the rest', Math.abs(r.groups.reduce((s, g) => s + g.mem, 0) + r.rest - used) < 1 && r.rest >= 0);
  check('groups sorted by memory', r.groups.every((g, i) => !i || r.groups[i - 1].mem >= g.mem));
  check('no command lines kept', !JSON.stringify(r).includes('/Applications/Other.app'));

  // Footprints from top: units, the "*" and "+/-" marks, header lines ignored.
  const fp = procs.parseTopMem('Processes: 812 total\nPhysMem: 31G used\n\nPID    MEM\n18033  166M\n19476* 17M+\n1      2048K-\n7      1.5G\n9      512B\n');
  check('footprints: parsed with their units, headers skipped', fp.size === 5 && fp.get(18033) === 166 * 1024 ** 2 && fp.get(19476) === 17 * 1024 ** 2 && fp.get(1) === 2048 * 1024 && fp.get(7) === Math.round(1.5 * 1024 ** 3) && fp.get(9) === 512, [...fp]);
}

// ---------------------------------------------------------------- a fake engine

function fakeEngine(sock) {
  const state = {
    containers: [
      { Id: 'c0ffee000001', Names: ['/demo-web-1'], Image: 'alpine', ImageID: 'sha256:img1', State: 'running', Status: 'Up 1 minute', Ports: [], Labels: { 'com.docker.compose.project': 'demo', 'com.docker.compose.service': 'web', 'com.docker.compose.project.working_dir': '/tmp/demo', 'com.docker.compose.project.config_files': '/tmp/demo/compose.yaml' }, Mounts: [], NetworkSettings: { Networks: { demo_default: {} } } },
    ],
    requests: [],
    eventStreams: [],
    cpu: 1000,
  };
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://x');
    const p = url.pathname.replace(/^\/v1\.\d+/, '');
    state.requests.push(`${req.method} ${p}${url.searchParams.get('filters') ? '?filtered' : ''}`);
    const json = (code, body) => { res.writeHead(code, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(body)); };
    if (p === '/_ping') { res.writeHead(200, { 'Api-Version': '1.47' }); res.end('OK'); return; }
    if (p === '/info') { json(200, { OperatingSystem: 'OrbStack', NCPU: 4, MemTotal: 8 * 1024 ** 3, Name: 'orb' }); return; }
    if (p === '/version') { json(200, { Version: '27.0', ApiVersion: '1.47' }); return; }
    if (p === '/containers/json') {
      const f = url.searchParams.get('filters');
      const ids = f ? JSON.parse(f).id || [] : null;
      json(200, state.containers.filter((c) => !ids || ids.includes(c.Id)));
      return;
    }
    if (p === '/events') {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.flushHeaders();
      state.eventStreams.push(res);
      return;
    }
    let m;
    if ((m = /^\/containers\/([^/]+)\/json$/.exec(p))) { json(200, { Id: m[1], Config: { Tty: false, Env: ['SECRET_TOKEN=hunter2hunter2', 'MODE=dev'] }, HostConfig: {}, State: { Status: 'running' } }); return; }
    if ((m = /^\/containers\/([^/]+)\/logs$/.exec(p))) {
      res.writeHead(200, { 'Content-Type': 'application/vnd.docker.multiplexed-stream' });
      const ts = (i) => `2026-12-19T10:00:0${i}.000000000Z`;
      res.write(Buffer.concat([frame(1, `${ts(1)} hello from web\n${ts(2)} token=hunter2hunter2\n`), frame(2, `${ts(3)} warn: something\n`)]));
      if (url.searchParams.get('follow') === '1') { state.logRes = res; } else { res.end(); }
      return;
    }
    if ((m = /^\/containers\/([^/]+)\/stats$/.exec(p))) {
      state.cpu += 500;
      json(200, { cpu_stats: { cpu_usage: { total_usage: state.cpu }, system_cpu_usage: state.cpu * 4, online_cpus: 2 }, memory_stats: { usage: 5000, limit: 10000, stats: { inactive_file: 1000 } } });
      return;
    }
    if ((m = /^\/containers\/([^/]+)\/(stop|start|restart)$/.exec(p)) && req.method === 'POST') {
      const c = state.containers.find((x) => x.Id === m[1]);
      if (c) {
        c.State = m[2] === 'stop' ? 'exited' : 'running';
        c.Status = m[2] === 'stop' ? 'Exited (0) 1 second ago' : 'Up 1 second';
        const ev = JSON.stringify({ Type: 'container', Action: m[2] === 'stop' ? 'die' : 'start', Actor: { ID: c.Id, Attributes: { exitCode: '0' } }, time: Math.floor(Date.now() / 1000), timeNano: Date.now() * 1e6 });
        for (const s of state.eventStreams) { s.write(ev + '\n'); }
      }
      res.writeHead(204);
      res.end();
      return;
    }
    if (req.method === 'DELETE') { res.writeHead(204); res.end(); return; }
    json(404, { message: `no such path ${p}` });
  });
  return new Promise((r) => server.listen(sock, () => r({ server, state })));
}

async function withFakeEngine() {
  const { DockerService } = require('../docker/service');
  const home = path.join(TMP, 'home2');
  fs.mkdirSync(home, { recursive: true });
  // A named pipe on Windows, as Docker Desktop's; a Unix socket elsewhere.
  const sock = process.platform === 'win32' ? `\\\\.\\pipe\\faustian-docker-test-${process.pid}` : path.join(TMP, 'fake.sock');
  const host = process.platform === 'win32' ? `npipe://${sock.replace(/\\/g, '/')}` : `unix://${sock}`;
  const { server, state } = await fakeEngine(sock);
  // Only the fake engine: this computer's own (Docker Desktop's socket or the default context's, the
  // named pipe on a Windows runner) would be asked too and waited for, and a busy one is slow.
  const svc = new DockerService({ home, env: { DOCKER_HOST: host, PATH: '' }, log: () => {}, system: false });
  svc.shellEnv = {};
  const t0 = Date.now();
  await svc.refreshEngines();
  check('fake engine found from DOCKER_HOST and named', svc.engine && svc.engine.state === 'running' && svc.engine.kind === 'orbstack' && svc.engineList()[0].label === 'OrbStack · 4 CPUs · 8.0 GB', svc.engineList());
  check('the view\'s list is there within 300 ms', svc.containers().length === 1 && Date.now() - t0 < 300, Date.now() - t0);
  check('engine list holds no certificates or connections', !JSON.stringify(svc.engineList()).includes('api'));

  // Stats: none while nothing is looked at.
  await sleep(200);
  const statsBefore = state.requests.filter((r) => r.includes('/stats')).length;
  check('no stats requests while nothing is shown', statsBefore === 0, statsBefore);
  svc.want('view', ['c0ffee000001']);
  await sleep(300);
  svc.stats.round();
  await sleep(200);
  const st = svc.statsOf('c0ffee000001');
  check('stats once shown: memory without cache, CPU from two samples', st && st.mem === 4000 && st.limit === 10000 && st.cpu !== null && Math.abs(st.cpu - 50) < 1e-6, st);
  svc.want('view', []);
  const after = state.requests.filter((r) => r.includes('/stats')).length;
  await sleep(3300);
  check('stats stop when nothing is shown again', state.requests.filter((r) => r.includes('/stats')).length === after);

  // The event stream: a stop shows as exited without polling.
  let changed = 0;
  svc.on('change', () => { changed++; });
  const listsBefore = state.requests.filter((r) => r === 'GET /containers/json').length;
  const stopAt = Date.now();
  const r = await svc.call('docker.stop', { target: 'web' }, { kind: 'user', project: 'demo' });
  for (let i = 0; i < 20 && svc.containers()[0].state !== 'exited'; i++) { await sleep(50); }
  check('stop through the tier rules; the event shows it exited within a second', r.ok && svc.containers()[0].state === 'exited' && Date.now() - stopAt < 1000 && changed > 0, r);
  check('no polling: only the one container is read again, never the whole list', state.requests.filter((x) => x === 'GET /containers/json').length === listsBefore && state.requests.includes('GET /containers/json?filtered'), state.requests.slice(-6));

  // Logs: followed, decoded from frames, shared.
  const got = [];
  const f = svc.logs.follow([{ id: 'c0ffee000001', label: 'web' }], (lines) => got.push(...lines));
  await sleep(400);
  check('logs followed: stdout and stderr lines, in batches', got.length === 3 && got[2].s === 'err' && got[0].text === 'hello from web', got);
  state.logRes.write(frame(1, '2026-12-19T10:00:05.000000000Z later line\n'));
  await sleep(250);
  check('logs: a new line arrives in the next batch', got.length === 4 && got[3].text === 'later line');
  const g2 = [];
  const f2 = svc.logs.follow([{ id: 'c0ffee000001', label: 'web' }], (lines) => g2.push(...lines));
  const logOpens = state.requests.filter((x) => x.endsWith('/logs')).length;
  check('logs: a second viewer shares the stream and gets the buffer', logOpens === 1 && f2.snapshot().length === 4, logOpens);
  f.close();
  f2.close();

  // Link's view of logs masks secret values; its inspect never carries environment values.
  const viaLink = await svc.call('docker.logs', { target: 'demo/web', tail: 10 }, { kind: 'link', grants: new Set(['read']) });
  check('Link logs: lines with secret values masked', viaLink.ok && viaLink.data.lines.length === 4 && viaLink.data.lines.some((l) => l.includes('token=•••')) && !JSON.stringify(viaLink).includes('hunter2'), viaLink);
  const stderr = await svc.call('docker.logs', { target: 'demo/web', stderrOnly: true }, { kind: 'link', grants: new Set(['read']) });
  check('Link logs: stderr only', stderr.ok && stderr.data.lines.length === 1 && stderr.data.lines[0].includes('[stderr]'));
  const ins = await svc.call('docker.inspect', { target: 'demo/web' }, { kind: 'link', grants: new Set(['read']) });
  check('Link inspect: names of variables, never values', ins.ok && ins.data.environment.join() === 'SECRET_TOKEN,MODE' && !JSON.stringify(ins).includes('hunter2'), ins);
  const op = await svc.call('docker.restart', { target: 'demo/web' }, { kind: 'link', grants: new Set(['read']) });
  check('Link restart without the docker grant is refused', !op.ok && /not allowed/.test(op.error));

  // Destroy never runs without a yes.
  const deletesBefore = state.requests.filter((x) => x.startsWith('DELETE')).length;
  const none = await svc.call('docker.remove', { target: 'demo/web' }, { kind: 'user' });
  const no = await svc.call('docker.remove', { target: 'demo/web' }, { kind: 'agent', project: 'demo', autoApprove: true, confirm: async () => false });
  let asked = null;
  const prune = await svc.call('docker.prune', {}, { kind: 'agent', confirm: async (q) => { asked = q; return true; } });
  check('destroy without a confirmation, or with a no, removes nothing', !none.ok && !no.ok && state.requests.filter((x) => x.startsWith('DELETE')).length === deletesBefore);
  check('prune is refused to an agent without even asking', !prune.ok && asked === null);
  const yes = await svc.call('docker.remove', { target: 'demo/web' }, { kind: 'user', confirm: async (q) => { asked = q; return true; } });
  check('destroy with the user\'s yes runs', yes.ok && asked && asked.op === 'docker.remove' && state.requests.filter((x) => x.startsWith('DELETE')).length === deletesBefore + 1);

  // The engine going away is noticed and reported.
  let down = false;
  svc.on('change', (e) => { if (e.engine && svc.engine.state === 'stopped') { down = true; } });
  for (const s of state.eventStreams) { s.destroy(); }
  await sleep(300);
  check('the event stream dropping is noticed', down || svc.watch.errors > 0);
  svc.dispose();
  server.close();
}

(async () => {
  decoders();
  ringAndMerge();
  statsFigures();
  discovery();
  const list = composeGrouping();
  resolution(list);
  redaction();
  tiers();
  memoryFigures();
  await samplerSpeeds();
  processGroups();
  await withFakeEngine();
  fs.rmSync(TMP, { recursive: true, force: true });
  console.log(`\n${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
