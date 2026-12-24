'use strict';
// Item runner (7yk7kf): the agent of a project item starts with the tool, model, effort, mode and
// account written on the item itself, so the assignments in plan 15 need no copying by hand.
// The values allowed, and the rules for odd input, come from one file, schema/hub/item-run.json,
// which the Rust crate (crates/faustian-item-run) reads too; schema/hub/item-run.cases.json is
// the golden file both must reproduce.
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
const has = (o, k) => o !== null && typeof o === 'object' && Object.prototype.hasOwnProperty.call(o, k);
const obj = (o) => (o !== null && typeof o === 'object' && !Array.isArray(o) ? o : {});

// ------------------------------------------------------------------ text rules (schema "rules")

const SPACE = '\\t-\\r \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff';
const TRIM = new RegExp(`^[${SPACE}]+|[${SPACE}]+$`, 'g');
const RUNS = new RegExp(`[${SPACE}]+`, 'g');
const trim = (s) => s.replace(TRIM, '');

// The fold table (schema foldTable): no runtime Unicode table, so Node and Rust upgrades do not move it.
const hex = (h) => parseInt(h, 16);
const FOLD_DROP = new Set(SCHEMA.foldTable.drop.map(hex));
const FOLD_MAP = new Map(Object.entries(SCHEMA.foldTable.map).map(([k, v]) => [hex(k), hex(v)]));
const FOLD_RANGES = SCHEMA.foldTable.ranges.map(([from, to, delta, step]) => [hex(from), hex(to), delta, step]);

function foldPoint(cp) {
  if (FOLD_MAP.has(cp)) { return FOLD_MAP.get(cp); }
  for (const [from, to, delta, step] of FOLD_RANGES) {
    if (cp >= from && cp <= to && (cp - from) % step === 0) { return cp + delta; }
  }
  return cp;
}

/** Group names and labels compare by this (schema rules.fold). */
function fold(s) {
  let out = '';
  for (const ch of trim(s).replace(RUNS, ' ')) {
    const cp = ch.codePointAt(0);
    if (!FOLD_DROP.has(cp)) { out += String.fromCodePoint(foldPoint(cp)); }
  }
  return out;
}

/** A value that is not the item's own: a string, trimmed; anything else counts as absent. */
const txt = (v) => (typeof v === 'string' ? trim(v) : '');

const kindOf = (v) => (Array.isArray(v) ? 'a list' : typeof v === 'number' ? 'a number' : typeof v === 'boolean' ? 'true/false' : 'an object');

/**
 * A field as written on the item, or (v2 keeps unknown front matter there) in `extra`.
 * @returns {{value: string, error?: object}}
 */
function itemField(item, name) {
  let raw = has(item, name) ? item[name] : undefined;
  if (raw === undefined || raw === null) { const extra = obj(has(item, 'extra') ? item.extra : null); raw = has(extra, name) ? extra[name] : undefined; }
  return given(raw, name);
}

function given(raw, name) {
  if (raw === undefined || raw === null) { return { value: '' }; }
  if (typeof raw === 'string') { return { value: trim(raw) }; }
  return { value: '', error: { field: name, value: '', allowed: [], message: `${name} must be text, not ${kindOf(raw)}` } };
}

/** For `run()`: just the value, for callers that only need what was written. */
function field(item, name) { return itemField(obj(item), name).value; }

// ------------------------------------------------------------------ accounts

const isFull = (a) => !(a.limitFull === undefined || a.limitFull === null || a.limitFull === false);
const list = (xs) => xs.join(', ');

/** @returns {{account?: object, ambiguous?: boolean}} */
function findAccount(accounts, wanted) {
  const w = trim(wanted);
  if (!w) { return {}; }
  const byId = accounts.find((a) => txt(a.id) === w);
  if (byId) { return { account: byId }; }
  const f = fold(w);
  const byLabel = accounts.filter((a) => txt(a.label) && fold(txt(a.label)) === f);
  if (byLabel.length > 1) { return { ambiguous: true }; }
  return byLabel.length ? { account: byLabel[0] } : {};
}

function checkAccount(accounts, project, tool, wanted, f) {
  const pg = fold(txt(project.group));
  const inGroup = (a) => txt(a.tool) === tool && fold(txt(a.group)) === pg;
  const usable = accounts.filter(inGroup).map((a) => txt(a.id));
  const err = (value, message, allowed = usable, none = 'no account of this tool is in the project\'s group') => ({ error: { field: f, value, allowed, message: `${message}; ${allowed.length ? `accounts allowed: ${list(allowed)}` : none}` } });
  const seen = new Set();
  for (const a of accounts) {
    const id = txt(a.id);
    if (seen.has(id)) { return { error: { field: f, value: id, allowed: [], message: `the account list has more than one record with the id "${id}"; Faustian refuses to choose between them` } }; }
    seen.add(id);
  }
  if (!wanted) { return err('', `${f} is missing: which account? give ${f} on the item or account when starting`); }
  const found = findAccount(accounts, wanted);
  if (found.ambiguous) { return err(wanted, `${f} "${wanted}" is the label of more than one account; give its id`); }
  const a = found.account;
  if (!a) { return err(wanted, `${f} "${wanted}" is not an account set up in Faustian`); }
  const id = txt(a.id);
  const aTool = txt(a.tool);
  if (aTool !== tool) { return err(id, `${f} "${id}" is ${aTool ? `a ${aTool} account` : 'an account with no tool'}, the tool is ${tool}`); }
  if (fold(txt(a.group)) !== pg) {
    const said = (g) => (txt(g) ? `the group "${txt(g)}"` : 'no group');
    return err(id, `${f} "${id}" is in ${said(a.group)}, the project is in ${said(project.group)}`);
  }
  if (isFull(a)) {
    const others = accounts.filter((x) => txt(x.id) !== id && inGroup(x) && !isFull(x)).map((x) => txt(x.id));
    const resets = txt(a.resetsAt);
    return err(id, `${f} "${id}" has reached its usage limit${resets ? ` until ${resets}` : ''}; Faustian does not move to another account by itself, give another account to start now`, others, 'no other account of this tool in the project\'s group is free');
  }
  return { account: a };
}

// ------------------------------------------------------------------ resolve

const PATTERNS = Object.fromEntries(Object.entries(SCHEMA.tools).map(([k, t]) => [k, new RegExp(t.modelPattern)]));

/**
 * Resolve the options an item's agent starts with.
 * @param {'start'|'review'} kind
 * @param {{item: object, project?: {group?: string, defaults?: object}, accounts?: object[], args?: {account?: string}, lastAccount?: string}} input
 * @returns {{ok: true, options: object, warnings: object[]} | {ok: false, errors: object[], message: string}}
 */
function resolve(kind, input) {
  const inp = obj(input);
  const item = obj(inp.item);
  const project = obj(inp.project);
  const defaults = obj(project.defaults);
  const args = obj(inp.args);
  // An account record without a string id is not an account (schema rules.accountLookup).
  const accounts = (Array.isArray(inp.accounts) ? inp.accounts : []).map(obj).filter((a) => txt(a.id));
  const def = (k) => txt(defaults[k]);
  const review = kind === 'review';
  const errors = [];
  const warnings = [];
  const options = {};
  // Type errors are kept per field and listed in the fixed order tool, model, effort, mode, account.
  const typeErr = {};
  const read = (raw, name, key = name) => { const r = given(raw, name); if (r.error && !typeErr[key]) { typeErr[key] = r.error; } return r.value; };
  const fromItem = (name, key = name) => { const r = itemField(item, name); if (r.error && !typeErr[key]) { typeErr[key] = r.error; } return r.value; };
  const typed = (key) => { if (typeErr[key]) { errors.push(typeErr[key]); return true; } return false; };

  const accountField = review ? 'reviewAccount' : 'account';
  const argAccount = read(has(args, 'account') ? args.account : undefined, accountField);
  const itemAccount = fromItem(accountField);
  const toolField = fromItem('tool');
  if (typed('tool')) { return fail(errors); }

  // The tool: for a review, the reviewer's account decides it (a DeepSeek item may be reviewed by Claude).
  let tool = toolField || def('tool') || SCHEMA.projectDefaults.tool;
  if (review) {
    const ra = findAccount(accounts, argAccount || itemAccount || def('reviewAccount')).account;
    if (ra && has(SCHEMA.tools, txt(ra.tool))) { tool = txt(ra.tool); }
  }
  if (!has(SCHEMA.tools, tool)) {
    const allowed = Object.keys(SCHEMA.tools);
    errors.push({ field: 'tool', value: tool, allowed, message: `tool "${tool}" is not known: use ${list(allowed)}` });
    return fail(errors);
  }
  const t = SCHEMA.tools[tool];
  options.tool = tool;

  const modelField = review ? 'reviewModel' : 'model';
  const model = fromItem(modelField) || def(modelField);
  if (typed(modelField)) { /* listed */ } else if (model) {
    if (t.models.includes(model) || PATTERNS[tool].test(model)) { options.model = model; } else { errors.push({ field: modelField, value: model, allowed: [...t.models], message: `${modelField} "${model}" does not fit the tool ${tool}: use ${list(t.models)}, or ${t.modelPatternHint}` }); }
  }

  if (!review) {
    const effort = fromItem('effort') || def('effort');
    if (typed('effort')) { /* listed */ } else if (effort) {
      if (t.efforts.includes(effort)) { options.effort = effort; } else { errors.push({ field: 'effort', value: effort, allowed: [...t.efforts], message: `effort "${effort}" does not fit the tool ${tool}: use ${list(t.efforts)}` }); }
    }
  }

  const never = SCHEMA.neverFromItem.mode;
  const dmode = def('mode');
  const dmodeOk = dmode && t.modes.includes(dmode) && !never.includes(dmode);
  const fallbackMode = dmodeOk ? dmode : SCHEMA.projectDefaults.mode[tool];
  const useFallback = () => {
    if (dmode && !dmodeOk) { warnings.push({ field: 'mode', value: dmode, message: `the project's default mode "${dmode}" ${never.includes(dmode) ? 'is never used' : `does not fit the tool ${tool}`}; started in ${fallbackMode} mode` }); }
    return fallbackMode;
  };
  const mode = review ? '' : fromItem('mode');
  if (typed('mode')) {
    /* listed */
  } else if (mode && never.includes(mode)) {
    warnings.push({ field: 'mode', value: mode, message: `mode "${mode}" is never taken from an item; started in ${fallbackMode} mode` });
    options.mode = useFallback();
  } else if (mode && !t.modes.includes(mode)) {
    const allowed = t.modes.filter((m) => !never.includes(m));
    errors.push({ field: 'mode', value: mode, allowed, message: `mode "${mode}" does not fit the tool ${tool}: use ${list(allowed)}` });
  } else {
    options.mode = mode || useFallback();
  }

  if (!typed(accountField)) {
    const wanted = argAccount || itemAccount || (review ? '' : txt(inp.lastAccount)) || def(accountField);
    const acc = checkAccount(accounts, project, tool, wanted, accountField);
    if (acc.error) { errors.push(acc.error); } else { options.account = txt(acc.account.id); }
  }

  if (errors.length) { return fail(errors); }
  if (review) {
    const writer = findAccount(accounts, field(item, 'account')).account;
    if (writer && txt(writer.id) === options.account && field(item, 'model') === (options.model || '')) {
      warnings.push({ field: 'reviewAccount', value: options.account, message: 'the reviewer runs with the same model and account as the writer' });
    }
  }
  return { ok: true, options, warnings };
}

function fail(errors) {
  return { ok: false, errors, message: errors.map((e) => e.message).join('. ') };
}

// ------------------------------------------------------------------ run (a sketch until tyoqxi)

/**
 * Start an item's agent with the resolved options, through a tool driver.
 * The driver interface (until tyoqxi gives start_agent these options):
 *   start({tool, account, cwd}) → session; nothing is sent yet.
 *   session.setOption(id, value) for model, effort, mode.
 *   session.go(prompt) sends the first turn.  session.stop() ends a session that must not run.
 * A full limit at start is an error, never another account.
 * @param {'start'|'review'} kind
 * @param {object} input as for resolve
 * @param {{driver: {start: Function}, log?: Function, cwd?: string, prompt?: string}} ctx
 */
async function run(kind, input, ctx = {}) {
  ctx = ctx || {};
  // A log that throws must not hide what happened to the agent.
  const log = (e) => { try { if (typeof ctx.log === 'function') { ctx.log(e); } } catch { /* the log is the caller's */ } };
  const op = kind === 'review' ? 'review.start' : 'item.start';
  const accountField = kind === 'review' ? 'reviewAccount' : 'account';
  const refuse = (errors, message) => {
    log({ kind: 'refused', op, errors: errors.map(({ field: f, value, allowed }) => ({ field: f, value, allowed })), message });
    return { ok: false, errors, message };
  };
  const r = resolve(kind, input);
  if (!r.ok) { return refuse(r.errors, r.message); }
  if (!ctx.driver || typeof ctx.driver.start !== 'function') { return refuse([{ field: 'tool', value: r.options.tool, allowed: [], message: 'no driver' }], 'no driver to start the agent with'); }
  for (const w of r.warnings) { log({ kind: 'warning', field: w.field, value: w.value, message: w.message }); }
  let session;
  try {
    session = await ctx.driver.start({ tool: r.options.tool, account: r.options.account, cwd: ctx.cwd });
  } catch (e) {
    const message = `the agent did not start on ${r.options.account}: ${e && e.message ? e.message : e}; Faustian does not move to another account by itself`;
    return refuse([{ field: accountField, value: r.options.account, allowed: [], message }], message);
  }
  const stop = async () => { try { if (session && typeof session.stop === 'function') { await session.stop(); } } catch { /* already gone */ } };
  if (!session || typeof session.setOption !== 'function' || typeof session.go !== 'function') {
    await stop();
    const message = 'the driver cannot hold the first turn until model, effort and mode are set (it needs setOption and go)';
    return refuse([{ field: 'tool', value: r.options.tool, allowed: [], message }], message);
  }
  // The first turn must already run with these: they are set before go() sends the prompt.
  for (const id of ['model', 'effort', 'mode']) {
    if (r.options[id] === undefined) { continue; }
    let why = '';
    try {
      // false means the tool said no.
      if (await session.setOption(id, r.options[id]) === false) { why = 'it said no'; }
    } catch (e) {
      why = e && e.message ? e.message : String(e);
    }
    if (why) {
      await stop();
      const f = id === 'model' && kind === 'review' ? 'reviewModel' : id;
      const message = `the tool did not take ${f} "${r.options[id]}": ${why}; the agent was stopped`;
      return refuse([{ field: f, value: r.options[id], allowed: [], message }], message);
    }
  }
  try {
    await session.go(ctx.prompt);
  } catch (e) {
    await stop();
    const message = `the first turn did not go: ${e && e.message ? e.message : e}; the agent was stopped`;
    return refuse([{ field: 'tool', value: r.options.tool, allowed: [], message }], message);
  }
  log({ kind: 'status', start: true, role: kind === 'review' ? 'reviewer' : 'worker', ...r.options });
  return { ...r, session };
}

module.exports = { SCHEMA, resolve, run, field, fold };
