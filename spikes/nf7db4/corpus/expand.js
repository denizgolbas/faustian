// Expands cases.js into concrete runs: text and JSON of the valid call, then one run per error.
'use strict';
const { C, ERR } = require('./cases');

function expand() {
  const out = []; const skipped = [];
  const push = (spec, variant, args, extra = {}) => {
    out.push({ id: `${spec.id}.${variant}`, group: spec.id, variant, args, stdin: spec.stdin, cwd: extra.cwd || spec.cwd, scenario: extra.scenario || spec.scenario || {}, schema: extra.schema === undefined ? spec.schema : extra.schema });
  };
  const withJson = (spec, variant, args, extra) => {
    push(spec, `${variant}-text`, args, extra);
    if (!spec.textOnly) { push(spec, `${variant}-json`, [...args, '--json'], { ...extra, schema: extra && extra.schema !== undefined ? extra.schema : spec.schema, json: true }); }
  };
  for (const spec of C) {
    if (!spec.skipOk) { withJson(spec, 'ok', spec.args); }
    for (const e of spec.errors || []) {
      if (e === 'not-running') {
        if (spec.hubOnly) { skipped.push({ id: `${spec.id}.not-running`, why: 'v2 starts a real, detached hub process when none answers (hubReady / hubOnly); that is state, not output' }); continue; }
        withJson(spec, 'not-running', spec.args, { scenario: { down: true }, schema: spec.id === 'status' ? 'status' : 'error' });
        continue;
      }
      if (e === 'no-chat' || e === 'ambiguous') {
        const args = spec.args.slice(); args[spec.chat] = e === 'no-chat' ? 'Nobody' : 'Ayşe';
        withJson(spec, e, args, { schema: 'error' });
        continue;
      }
      const name = e.name || e.fail || (e.usage ? 'usage' : e.scenario ? 'scenario' : 'x');
      const args = e.usage || e.args || spec.args;
      const scenario = { ...(spec.scenario || {}), ...(e.scenario || {}) };
      if (e.fail && ERR[e.fail]) { scenario.fail = { ...ERR[e.fail], ...(e.ops ? { ops: e.ops } : {}) }; }
      withJson(spec, name, args, { scenario, cwd: e.cwd || spec.cwd, schema: 'error' });
    }
  }
  return { cases: out, skipped };
}

module.exports = { expand };
