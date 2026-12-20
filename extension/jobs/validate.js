// Checks a job file against jobs/schema.json, and adds what a schema cannot say: one prompt, a
// schedule that parses, a folder that exists. Reads only the JSON Schema keywords the schema uses.
const fs = require('fs');
const path = require('path');
const cron = require('./cron');

const SCHEMA = JSON.parse(fs.readFileSync(path.join(__dirname, 'schema.json'), 'utf8'));
/** Fields of later phases of the plan: refused with a word on why, so nothing runs without them. */
const LATER = { then: 'chains', triggers: 'triggers', worktree: 'worktree jobs', continue: 'standing chats (continue)', command: 'shell jobs', env: 'shell jobs', tool: 'jobs proposed by a project' };

function typeOk(value, type) {
  if (Array.isArray(type)) { return type.some((t) => typeOk(value, t)); }
  switch (type) {
    case 'null': return value === null;
    case 'array': return Array.isArray(value);
    case 'object': return value !== null && typeof value === 'object' && !Array.isArray(value);
    case 'integer': return Number.isInteger(value);
    case 'number': return typeof value === 'number' && Number.isFinite(value);
    default: return typeof value === type;
  }
}

/** The problems of `value` against a schema node, each as "where: what". */
function check(value, schema, where, out) {
  if (schema.type && !typeOk(value, schema.type)) { out.push(`${where}: must be ${[].concat(schema.type).join(' or ')}`); return out; }
  if (schema.enum && !schema.enum.includes(value)) { out.push(`${where}: must be one of ${schema.enum.join(', ')}`); }
  if (typeof value === 'number') {
    if (schema.minimum !== undefined && value < schema.minimum) { out.push(`${where}: must be at least ${schema.minimum}`); }
    if (schema.maximum !== undefined && value > schema.maximum) { out.push(`${where}: must be at most ${schema.maximum}`); }
  }
  if (typeof value === 'string') {
    if (schema.minLength !== undefined && value.length < schema.minLength) { out.push(`${where}: must not be empty`); }
    if (schema.maxLength !== undefined && value.length > schema.maxLength) { out.push(`${where}: is too long (at most ${schema.maxLength})`); }
    if (schema.pattern && !new RegExp(schema.pattern).test(value)) { out.push(`${where}: has the wrong form`); }
  }
  if (Array.isArray(value)) {
    if (schema.maxItems !== undefined && value.length > schema.maxItems) { out.push(`${where}: has more than ${schema.maxItems} entries`); }
    if (schema.items) { value.forEach((v, i) => check(v, schema.items, `${where}[${i}]`, out)); }
  }
  if (value && typeof value === 'object' && !Array.isArray(value) && schema.properties) {
    for (const key of schema.required || []) { if (value[key] === undefined || value[key] === null) { out.push(`${where === '' ? '' : where + '.'}${key}: is required`); } }
    for (const [key, v] of Object.entries(value)) {
      if (v === undefined) { continue; }
      const name = where === '' ? key : `${where}.${key}`;
      if (schema.properties[key]) { check(v, schema.properties[key], name, out); continue; }
      if (schema.additionalProperties === false) { out.push(where === '' && LATER[key] ? `${key}: ${LATER[key]} are not built yet` : `${name}: unknown field`); }
    }
  }
  return out;
}

/**
 * The problems of a job definition, empty when it may run.
 * @param {object} job
 * @param {{accounts?: object[], checkFolder?: boolean}} [opts] `accounts`: the known cards, to check `account`.
 * @returns {string[]}
 */
function validate(job, opts = {}) {
  if (!job || typeof job !== 'object' || Array.isArray(job)) { return ['the job must be a JSON object']; }
  const out = check(job, SCHEMA, '', []);
  if (out.length) { return out; }
  if (!job.prompt && !job.promptFile) { out.push('prompt: a job needs prompt or promptFile'); }
  if (job.prompt && job.promptFile) { out.push('prompt: give prompt or promptFile, not both'); }
  if (job.schedule) {
    if (!job.schedule.cron === !job.schedule.at) { out.push('schedule: give cron or at, one of them'); }
    else { try { cron.parse(job.schedule); } catch (err) { out.push(`schedule: ${err.message}`); } }
  }
  if (opts.accounts) {
    const ids = new Set(opts.accounts.map((a) => a.id));
    if (!ids.has(job.account)) { out.push(`account: no account ${job.account}`); }
    for (const a of job.fallbackAccounts || []) { if (!ids.has(a)) { out.push(`fallbackAccounts: no account ${a}`); } }
  }
  if (opts.checkFolder) {
    const folder = require('../platform').expandHome(job.folder);
    if (!path.isAbsolute(folder)) { out.push('folder: must be a full path (or start with ~)'); }
    else { try { if (!fs.statSync(folder).isDirectory()) { out.push('folder: is not a folder'); } } catch { out.push('folder: does not exist'); } }
  }
  return out;
}

module.exports = { validate, SCHEMA, LATER };
