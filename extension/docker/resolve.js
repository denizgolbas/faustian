// Naming a container the same way for every caller: a service within the caller's own compose
// project (`api`), `project/service`, a container's name, or a unique beginning of its id. Two
// worktrees' projects often share service names, so `api` alone only means the caller's own `api`;
// a name that fits two containers is an error naming both.

/**
 * @param {string} handle What the caller wrote.
 * @param {{id: string, name: string, project?: string, service?: string}[]} containers
 * @param {{project?: string}} [from] The caller's own project, when it has one.
 * @returns {{container?: object, error?: string}}
 */
function resolve(handle, containers, from = {}) {
  const text = String(handle || '').trim();
  if (!text) { return { error: 'no container named' }; }
  const one = (hits, how) => {
    if (hits.length === 1) { return { container: hits[0] }; }
    if (hits.length > 1) { return { error: `${text} ${how} ${hits.length} containers: ${hits.map((c) => c.name).join(', ')}` }; }
    return null;
  };
  const exact = containers.filter((c) => c.id === text || c.name === text || c.name === text.replace(/^\//, ''));
  let found = one(exact, 'names');
  if (found) { return found; }
  const slash = text.indexOf('/');
  if (slash > 0) {
    const project = text.slice(0, slash);
    const service = text.slice(slash + 1);
    found = one(containers.filter((c) => c.project === project && c.service === service && !c.oneoff), 'names');
    if (found) { return found; }
  }
  if (from.project) {
    found = one(containers.filter((c) => c.project === from.project && c.service === text && !c.oneoff), 'names');
    if (found) { return found; }
  }
  if (/^[0-9a-f]{3,64}$/i.test(text)) {
    found = one(containers.filter((c) => c.id.startsWith(text.toLowerCase())), 'starts the ids of');
    if (found) { return found; }
  }
  // A service name outside the caller's project is only accepted when one project has it.
  const services = containers.filter((c) => c.service === text && !c.oneoff);
  if (services.length > 1) { return { error: `${text} is a service in ${services.length} projects: ${services.map((c) => `${c.project}/${c.service}`).join(', ')}; name the project as project/service` }; }
  if (services.length === 1) { return { container: services[0] }; }
  return { error: `no container named ${text}` };
}

/** A compose project by its name, or the caller's own when none is named. */
function resolveProject(name, projects, from = {}) {
  const text = String(name || from.project || '').trim();
  if (!text) { return { error: 'no project named' }; }
  const hit = projects.find((p) => p.name === text);
  return hit ? { project: hit } : { error: `no compose project named ${text}` };
}

module.exports = { resolve, resolveProject };
