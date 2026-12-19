// The Docker operations, in three tiers: read (see), operate (start, stop, restart, compose up),
// and destroy (remove, compose down, kill, prune). The same table serves the view, Faustian Link
// (link/ops.js takes its rows from here) and, later, the MCP tools and the phone. The tier rules are
// decided here, by the service, never by a client: destroy always needs a person, and an automatic
// approval never answers it.

const target = { type: 'string', required: true, description: 'A service of the caller\'s project (api), project/service, a container name or the start of its id.' };

const OPS = [
  { name: 'docker.engines', tier: 'read', description: 'The container engines found on this computer, and the one in use.', args: {} },
  { name: 'docker.projects', tier: 'read', description: 'Compose projects with their services: state, health, ports, CPU and memory.', args: { folder: { type: 'string', description: 'Only the projects of this folder.' } } },
  { name: 'docker.containers', tier: 'read', description: 'Containers with their state, health, exit code and ports.', args: { project: { type: 'string', description: 'Only this compose project\'s.' }, all: { type: 'boolean', description: 'Stopped ones too (true by default).' } } },
  { name: 'docker.inspect', tier: 'read', description: 'A container\'s summary: image, command, mounts, ports, health check, restart policy, limits. Environment values are never included.', args: { target } },
  { name: 'docker.logs', tier: 'read', description: 'Log lines of a container, newest last.', args: { target, tail: { type: 'integer', min: 1, max: 2000, description: 'How many lines (200 by default).' }, grep: { type: 'string', description: 'Only lines containing this text, or matching /a regular expression/.' }, stderrOnly: { type: 'boolean', description: 'Only lines written to stderr.' } } },
  { name: 'docker.stats', tier: 'read', description: 'CPU and memory of running containers, with their limits.', args: { project: { type: 'string', description: 'Only this compose project\'s.' } } },
  { name: 'docker.images', tier: 'read', description: 'Images with their size and the containers using them.', args: {} },
  { name: 'docker.volumes', tier: 'read', description: 'Volumes with their size and the containers using them.', args: {} },
  { name: 'docker.networks', tier: 'read', description: 'Networks with the containers on them.', args: {} },
  { name: 'docker.start', tier: 'operate', description: 'Starts a container.', args: { target } },
  { name: 'docker.stop', tier: 'operate', description: 'Stops a container.', args: { target } },
  { name: 'docker.restart', tier: 'operate', description: 'Restarts a container.', args: { target } },
  { name: 'docker.pause', tier: 'operate', description: 'Pauses a container (frees CPU, not memory).', args: { target } },
  { name: 'docker.unpause', tier: 'operate', description: 'Resumes a paused container.', args: { target } },
  { name: 'docker.composeUp', tier: 'operate', description: 'Starts a compose project and waits until its services are healthy.', args: { project: { type: 'string', required: true, description: 'The compose project.' }, build: { type: 'boolean', description: 'Build the images first.' } } },
  { name: 'docker.composeDown', tier: 'destroy', description: 'Removes a compose project\'s containers and networks (volumes only when asked).', args: { project: { type: 'string', required: true, description: 'The compose project.' }, volumes: { type: 'boolean', description: 'Remove its volumes too.' } } },
  { name: 'docker.remove', tier: 'destroy', description: 'Removes a container, image, volume or network.', args: { target, kind: { type: 'string', description: 'container (default), image, volume or network.' } } },
  { name: 'docker.kill', tier: 'destroy', description: 'Kills a container.', args: { target } },
  { name: 'docker.prune', tier: 'destroy', people: true, description: 'Removes unused containers, images, networks, build cache and, when ticked, volumes.', args: {} },
];

const byName = Object.fromEntries(OPS.map((op) => [op.name, op]));

/**
 * Whether a caller may run an operation: 'allow', 'confirm' (a person must say yes first, every
 * time) or 'deny'.
 * @param {{tier: string, people?: boolean}} op
 * @param {{kind: 'user'|'agent'|'link'|'phone', grants?: Set<string>, ownProject?: boolean, reach?: 'own'|'ask'|'all', autoApprove?: boolean}} caller
 */
function decide(op, caller) {
  const kind = caller && caller.kind;
  if (!op || !kind) { return 'deny'; }
  if (op.tier === 'read') { return 'allow'; }
  if (op.tier === 'operate') {
    if (kind === 'user' || kind === 'phone') { return 'allow'; }
    if (kind === 'link') { return caller.grants && caller.grants.has('docker') ? 'allow' : 'deny'; }
    if (kind === 'agent') {
      const reach = caller.reach || 'own';
      if (reach === 'all') { return 'allow'; }
      return reach === 'own' && caller.ownProject ? 'allow' : 'confirm';
    }
    return 'deny';
  }
  if (op.tier === 'destroy') {
    // Prune is for people only; the phone gets no destroy tier at all. An automatic approval is
    // not a person, so it changes nothing here.
    if (op.people && kind !== 'user') { return 'deny'; }
    if (kind === 'phone') { return 'deny'; }
    return 'confirm';
  }
  return 'deny';
}

/** The rows Faustian Link offers: read and operate. Destroy waits for the confirmation flow of the MCP phase. */
function linkRows() {
  return OPS.filter((op) => op.tier !== 'destroy').map((op) => ({ name: op.name, grant: op.tier === 'read' ? 'read' : 'docker', description: op.description, args: op.args }));
}

module.exports = { OPS, byName, decide, linkRows };
