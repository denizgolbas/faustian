'use strict';
// Item runner (7yk7kf): the agent of a project item starts with the tool, model, effort, mode and
// account written on the item itself, so the assignments in plan 15 need no copying by hand.
// The values allowed come from one file, schema/hub/item-run.json, which the Rust crate
// (crates/faustian-item-run) reads too; schema/hub/item-run.cases.json is the golden file both
// must reproduce.
//
// Rules:
// - An explicit `account` from the caller wins, then the item's field, then the account the item
//   last used, then the project's default. Other fields: the item's, then the project's default.
// - A value that does not fit the tool, or an account outside the project's group, is refused
//   with a message naming the field and the values that are allowed. Every problem is listed.
// - `mode: bypassPermissions` is never taken from an item: the item starts in the tool's default
//   mode and a warning goes to the item's log.
// - An account whose limit is full is refused with its reset time; the runner never moves to
//   another account by itself.

const fs = require('fs');
const path = require('path');

const SCHEMA = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'schema', 'hub', 'item-run.json'), 'utf8'));

/** A field as written: on the item itself, or (v2 keeps unknown front matter there) in `extra`. */
function field(item, name) {
  const raw = item && item[name] !== undefined ? item[name] : item && item.extra ? item.extra[name] : undefined;
  if (raw === undefined || raw === null) { return ''; }
  return String(raw).trim();
}

const groupKey = (g) => String(g || '').replace(/\s+/g, ' ').trim().toLocaleLowerCase('tr-TR');
const list = (xs) => xs.join(', ');

function findAccount(accounts, wanted) {
  const w = String(wanted).trim();
  return (accounts || []).find((a) => a.id === w) || (accounts || []).find((a) => a.label && a.label.toLocaleLowerCase('tr-TR') === w.toLocaleLowerCase('tr-TR'));
}

function checkModel(tool, value, field_) {
  const t = SCHEMA.tools[tool];
  if (t.models.includes(value) || new RegExp(t.modelPattern).test(value)) { return null; }
  return { field: field_, value, allowed: [...t.models], message: `${field_} "${value}" does not fit the tool ${tool}: use ${list(t.models)}, or ${t.modelPatternHint}` };
}

/**
 * The account to run on, checked against the tool, the project's group and its limit.
 * @returns {{account?: object, error?: object}}
 */
function checkAccount(input, tool, wanted, field_) {
  const { accounts = [], project = {} } = input;
  const usable = accounts.filter((a) => a.tool === tool && groupKey(a.group) === groupKey(project.group)).map((a) => a.id);
  const err = (value, message, allowed = usable) => ({ error: { field: field_, value, allowed, message: `${message}${allowed.length ? `; accounts allowed: ${list(allowed)}` : '; no account of this tool is in the project\'s group'}` } });
  if (!wanted) { return err('', `${field_} is missing: which account? give ${field_} on the item or account when starting`); }
  const a = findAccount(accounts, wanted);
  if (!a) { return err(wanted, `${field_} "${wanted}" is not an account set up in Faustian`); }
  if (a.tool !== tool) { return err(a.id, `${field_} "${a.id}" is a ${a.tool} account, the tool is ${tool}`); }
  if (groupKey(a.group) !== groupKey(project.group)) {
    const said = (g) => (String(g || '').trim() ? `the group "${String(g).trim()}"` : 'no group');
    return err(a.id, `${field_} "${a.id}" is in ${said(a.group)}, the project is in ${said(project.group)}`);
  }
  if (a.limitFull) {
    const others = accounts.filter((x) => x.id !== a.id && x.tool === tool && groupKey(x.group) === groupKey(project.group) && !x.limitFull).map((x) => x.id);
    return err(a.id, `${field_} "${a.id}" has reached its usage limit${a.resetsAt ? ` until ${a.resetsAt}` : ''}; Faustian does not move to another account by itself, give another account to start now`, others);
  }
  return { account: a };
}

/**
 * Resolve the options an item's agent starts with.
 * @param {'start'|'review'} kind
 * @param {{item: object, project?: {group?: string, defaults?: object}, accounts?: object[], args?: {account?: string}, lastAccount?: string}} input
 * @returns {{ok: true, options: object, warnings: object[]} | {ok: false, errors: object[], message: string}}
 */
function resolve(kind, input) {
  const { item = {}, project = {}, args = {} } = input;
  const defaults = project.defaults || {};
  const errors = [];
  const warnings = [];
  const options = {};

  // The tool: for a review, the reviewer's account decides it (a DeepSeek item may be reviewed by Claude).
  let tool = field(item, 'tool') || defaults.tool || SCHEMA.projectDefaults.tool;
  if (kind === 'review') {
    const ra = findAccount(input.accounts, String(args.account || field(item, 'reviewAccount') || defaults.reviewAccount || ''));
    if (ra && SCHEMA.tools[ra.tool]) { tool = ra.tool; }
  }
  if (!SCHEMA.tools[tool]) {
    const allowed = Object.keys(SCHEMA.tools);
    errors.push({ field: 'tool', value: tool, allowed, message: `tool "${tool}" is not known: use ${list(allowed)}` });
    return fail(errors);
  }
  const t = SCHEMA.tools[tool];
  options.tool = tool;

  const modelField = kind === 'review' ? 'reviewModel' : 'model';
  const model = field(item, modelField) || (kind === 'review' ? defaults.reviewModel : defaults.model) || '';
  if (model) {
    const e = checkModel(tool, model, modelField);
    if (e) { errors.push(e); } else { options.model = model; }
  }

  if (kind === 'start') {
    const effort = field(item, 'effort') || defaults.effort || '';
    if (effort) {
      if (t.efforts.includes(effort)) { options.effort = effort; } else { errors.push({ field: 'effort', value: effort, allowed: [...t.efforts], message: `effort "${effort}" does not fit the tool ${tool}: use ${list(t.efforts)}` }); }
    }
  }

  const fallbackMode = defaults.mode && t.modes.includes(defaults.mode) && !SCHEMA.neverFromItem.mode.includes(defaults.mode) ? defaults.mode : SCHEMA.projectDefaults.mode[tool];
  const mode = kind === 'start' ? field(item, 'mode') : '';
  if (mode && SCHEMA.neverFromItem.mode.includes(mode)) {
    options.mode = fallbackMode;
    warnings.push({ field: 'mode', value: mode, message: `mode "${mode}" is never taken from an item; started in ${fallbackMode} mode` });
  } else if (mode && !t.modes.includes(mode)) {
    const allowed = t.modes.filter((m) => !SCHEMA.neverFromItem.mode.includes(m));
    errors.push({ field: 'mode', value: mode, allowed, message: `mode "${mode}" does not fit the tool ${tool}: use ${list(allowed)}` });
  } else {
    options.mode = mode || fallbackMode;
  }

  const accountField = kind === 'review' ? 'reviewAccount' : 'account';
  const wanted = String(args.account || field(item, accountField) || (kind === 'start' ? input.lastAccount : '') || (kind === 'review' ? defaults.reviewAccount : defaults.account) || '').trim();
  const acc = checkAccount(input, tool, wanted, accountField);
  if (acc.error) { errors.push(acc.error); } else { options.account = acc.account.id; }

  if (errors.length) { return fail(errors); }
  if (kind === 'review') {
    const writer = { model: field(item, 'model'), account: field(item, 'account') };
    if (writer.account && writer.account === options.account && (writer.model || '') === (options.model || '')) {
      warnings.push({ field: 'reviewAccount', value: options.account, message: 'the reviewer runs with the same model and account as the writer' });
    }
  }
  return { ok: true, options, warnings };
}

function fail(errors) {
  return { ok: false, errors, message: errors.map((e) => e.message).join('. ') };
}

/**
 * Start an item's agent with the resolved options, through a tool driver.
 * The driver is the hub's start_agent path (a fake one in tests): start({account, tool, cwd, prompt})
 * returns a session with setOption(id, value); a full limit there is an error, never another account.
 * @param {'start'|'review'} kind
 * @param {object} input as for resolve
 * @param {{driver: {start: Function}, log: Function, cwd?: string, prompt?: string}} ctx
 */
async function run(kind, input, ctx) {
  const r = resolve(kind, input);
  if (!r.ok) {
    ctx.log({ kind: 'refused', op: kind === 'review' ? 'review.start' : 'item.start', errors: r.errors.map(({ field: f, value, allowed }) => ({ field: f, value, allowed })), message: r.message });
    return r;
  }
  for (const w of r.warnings) { ctx.log({ kind: 'warning', field: w.field, value: w.value, message: w.message }); }
  let session;
  try {
    session = await ctx.driver.start({ tool: r.options.tool, account: r.options.account, cwd: ctx.cwd, prompt: ctx.prompt });
  } catch (e) {
    const message = `the agent did not start on ${r.options.account}: ${e && e.message ? e.message : e}; Faustian does not move to another account by itself`;
    ctx.log({ kind: 'refused', op: kind === 'review' ? 'review.start' : 'item.start', errors: [{ field: kind === 'review' ? 'reviewAccount' : 'account', value: r.options.account }], message });
    return { ok: false, errors: [{ field: kind === 'review' ? 'reviewAccount' : 'account', value: r.options.account, allowed: [], message }], message };
  }
  // The first turn must already run with these: set before the prompt is sent (the driver sends it on go()).
  for (const id of ['model', 'effort', 'mode']) {
    if (r.options[id] !== undefined) { await session.setOption(id, r.options[id]); }
  }
  if (typeof session.go === 'function') { await session.go(); }
  ctx.log({ kind: 'status', start: true, role: kind === 'review' ? 'reviewer' : 'worker', ...r.options });
  return { ...r, session };
}

module.exports = { SCHEMA, resolve, run, field };
