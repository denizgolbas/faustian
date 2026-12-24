#!/usr/bin/env node
// CLI-0.3: converts v2's cli/schema.json (its own small notation) into a JSON Schema document, draft
// 2020-12: one `$defs` entry per document name, so a checker can `$ref` one of them.
//   node convert-schema.js <v2 cli/schema.json> > cli-output.v1.schema.json
// v2's rules, kept: the listed fields are required and typed; new fields may be added (no
// additionalProperties: false); `list` names the array field whose elements are checked against `items`;
// "v" must be 1. The `$comment` of the source is carried over.
'use strict';
const fs = require('fs');

const src = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const typeOf = (t) => ({ type: t });
const objectOf = (fields) => ({ type: 'object', required: Object.keys(fields), properties: Object.fromEntries(Object.entries(fields).map(([k, t]) => [k, typeof t === 'string' ? typeOf(t) : objectOf(t)])) });

const defs = {};
for (const [name, entry] of Object.entries(src)) {
  if (name === '$comment') { continue; }
  const def = objectOf(entry.fields);
  if (entry.fields.v) { def.properties.v = { type: 'number', const: 1 }; }
  if (entry.list && entry.items) {
    def.properties[entry.list] = { type: 'array', items: objectOf(entry.items) };
  } else if (name === 'status.running') {
    // v2's test checks `windows` of a running status against this entry's items.
    def.properties.windows = { type: 'array', items: objectOf(entry.items || {}) };
  }
  // A nested object described by name (the error document): `error: {code, message, exit}`.
  if (entry.error) { def.properties.error = objectOf(entry.error); }
  defs[name] = def;
}
// status.running carries `items` for windows (see test/cli.test.js matches()).
const schema = {
  $schema: 'https://json-schema.org/draft/2020-12/schema',
  $id: 'https://faustian.dev/schema/cli-output.v1.json',
  title: 'faustian --json documents, v1 (converted from v2 cli/schema.json)',
  $comment: src.$comment,
  $defs: defs,
};
process.stdout.write(JSON.stringify(schema, null, 2) + '\n');
