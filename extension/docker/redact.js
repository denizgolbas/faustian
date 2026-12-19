// What is removed before anything about a container leaves the Docker service: environment values
// (names are kept), label values whose name looks secret, and the same in compose's `config` output.
// The inspect view on the computer can ask for the values with Show Values; nothing else can.

const HIDDEN = '•••';
/** Names that look like they hold a secret. */
const SECRET_NAME = /pass(word|wd)?|secret|token|key|auth|credential|cookie|session|private|signature|salt|dsn/i;

const looksSecret = (name) => SECRET_NAME.test(String(name || ''));

/** "NAME=value" → "NAME=•••"; a bare "NAME" stays as it is. */
function envEntry(entry) {
  const text = String(entry);
  const at = text.indexOf('=');
  return at < 0 ? text : `${text.slice(0, at)}=${HIDDEN}`;
}

/** Labels with secret-looking names get their values hidden. */
function labels(map) {
  if (!map || typeof map !== 'object') { return map; }
  return Object.fromEntries(Object.entries(map).map(([k, v]) => [k, looksSecret(k.replace(/^com\.docker\.compose\./, '')) ? HIDDEN : v]));
}

/**
 * A copy of a container's (or image's) inspect answer with every environment value and every
 * secret-looking label value hidden.
 * @returns {{data: object, hidden: number}}
 */
function inspect(raw) {
  const data = JSON.parse(JSON.stringify(raw || {}));
  let hidden = 0;
  for (const holder of [data.Config, data.ContainerConfig]) {
    if (!holder) { continue; }
    if (Array.isArray(holder.Env)) { hidden += holder.Env.filter((e) => String(e).includes('=')).length; holder.Env = holder.Env.map(envEntry); }
    if (holder.Labels) {
      hidden += Object.keys(holder.Labels).filter((k) => looksSecret(k.replace(/^com\.docker\.compose\./, ''))).length;
      holder.Labels = labels(holder.Labels);
    }
  }
  if (data.Labels && !data.Config) { hidden += Object.keys(data.Labels).filter(looksSecret).length; data.Labels = labels(data.Labels); }
  // A compose project keeps its environment file's path in a label; the path is fine, its content never comes here.
  return { data, hidden };
}

/** Compose's `config --format json` output with environment, build args and secret labels hidden. */
function composeConfig(raw) {
  const data = JSON.parse(JSON.stringify(raw || {}));
  const hideMap = (m) => (Array.isArray(m) ? m.map(envEntry) : m && typeof m === 'object' ? Object.fromEntries(Object.keys(m).map((k) => [k, HIDDEN])) : m);
  for (const svc of Object.values(data.services || {})) {
    if (svc.environment) { svc.environment = hideMap(svc.environment); }
    if (svc.build && svc.build.args) { svc.build.args = hideMap(svc.build.args); }
    if (svc.labels) { svc.labels = Array.isArray(svc.labels) ? svc.labels.map((l) => (looksSecret(String(l).split('=')[0]) ? envEntry(l) : l)) : labels(svc.labels); }
  }
  for (const s of Object.values(data.secrets || {})) { if (s && s.environment) { s.environment = HIDDEN; } if (s && s.content) { s.content = HIDDEN; } }
  for (const c of Object.values(data.configs || {})) { if (c && c.content) { c.content = HIDDEN; } }
  return data;
}

/**
 * The values of a container's secret-looking environment variables, long enough to be worth
 * masking in its log lines before they go to a phone or an agent.
 */
function secretValues(env) {
  const out = [];
  for (const e of Array.isArray(env) ? env : []) {
    const text = String(e);
    const at = text.indexOf('=');
    if (at < 0) { continue; }
    const value = text.slice(at + 1);
    if (looksSecret(text.slice(0, at)) && value.length >= 6) { out.push(value); }
  }
  return out.sort((a, b) => b.length - a.length);
}

/** A log line with every given secret value replaced. */
function maskLine(line, values) {
  let text = String(line);
  for (const v of values || []) { if (text.includes(v)) { text = text.split(v).join(HIDDEN); } }
  return text;
}

/**
 * The short summary shown above an inspect view: image, command, restart policy, mounts, ports,
 * networks, health check and memory limit. Holds no environment values.
 */
function summary(raw) {
  const c = raw || {};
  const cfg = c.Config || {};
  const host = c.HostConfig || {};
  const state = c.State || {};
  const health = state.Health || null;
  const ports = Object.entries((c.NetworkSettings && c.NetworkSettings.Ports) || {}).flatMap(([inside, binds]) => (binds || []).map((b) => `${b.HostIp && b.HostIp !== '0.0.0.0' && b.HostIp !== '::' ? b.HostIp + ':' : ''}${b.HostPort} → ${inside}`));
  const lastCheck = health && Array.isArray(health.Log) && health.Log.length ? health.Log[health.Log.length - 1] : null;
  return {
    name: String(c.Name || '').replace(/^\//, ''),
    image: cfg.Image || c.Image || '',
    command: [...(Array.isArray(cfg.Entrypoint) ? cfg.Entrypoint : cfg.Entrypoint ? [cfg.Entrypoint] : []), ...(Array.isArray(cfg.Cmd) ? cfg.Cmd : cfg.Cmd ? [cfg.Cmd] : [])].join(' '),
    restart: host.RestartPolicy ? `${host.RestartPolicy.Name || 'no'}${host.RestartPolicy.MaximumRetryCount ? ` (${host.RestartPolicy.MaximumRetryCount})` : ''}` : '',
    restarts: Number(c.RestartCount) || 0,
    state: state.Status || '',
    exitCode: state.ExitCode,
    oomKilled: !!state.OOMKilled,
    startedAt: state.StartedAt || '',
    mounts: (c.Mounts || []).map((m) => `${m.Type === 'volume' ? m.Name : m.Source} → ${m.Destination}${m.RW === false ? ' (ro)' : ''}`),
    ports,
    networks: Object.keys((c.NetworkSettings && c.NetworkSettings.Networks) || {}),
    healthcheck: cfg.Healthcheck && Array.isArray(cfg.Healthcheck.Test) ? cfg.Healthcheck.Test.filter((x) => x !== 'CMD' && x !== 'CMD-SHELL').join(' ') : '',
    health: health ? health.Status : '',
    lastCheck: lastCheck ? { exitCode: lastCheck.ExitCode, output: String(lastCheck.Output || '').slice(0, 500) } : null,
    memoryLimit: Number(host.Memory) || 0,
    tty: !!cfg.Tty,
  };
}

module.exports = { inspect, composeConfig, secretValues, maskLine, summary, looksSecret, envEntry, HIDDEN };
