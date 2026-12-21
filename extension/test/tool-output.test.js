// A tool's output as the chat shows it: agents hand it over wrapped in a Markdown code fence
// (Claude Code's adapter: "```console" … "```"), and the fence is taken off (session.js), as the
// output box shows plain text. Fence lines that belong to the output itself stay.
// Run: node test/tool-output.test.js
const { AgentSession, unfenced } = require('../session');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const F = '```';

check('a console fence is taken off', unfenced(`${F}console\n [OK] No errors\nline two\n${F}`) === ' [OK] No errors\nline two');
check('a fence without a language too', unfenced(`${F}\nout\n${F}\n`) === 'out');
check('a tilde fence too', unfenced('~~~\nout\n~~~') === 'out');
check('a longer fence keeps the fence lines inside it', unfenced(`${F}\`\n${F}js\nx\n${F}\n${F}\``) === `${F}js\nx\n${F}`);
check('an empty fenced output is empty', unfenced(`${F}console\n${F}`) === '');
check('plain output is left alone', unfenced('total 3\nfile.txt') === 'total 3\nfile.txt' && unfenced('') === '');
check('a fence that never closes is left alone', unfenced(`${F}console\ncut off`) === `${F}console\ncut off`);
check('a fence around only a part is left alone', unfenced(`${F}js\nx\n${F}\nand more`) === `${F}js\nx\n${F}\nand more` && unfenced(`before\n${F}\nx\n${F}`) === `before\n${F}\nx\n${F}`);
check('a shorter closing fence does not close', unfenced(`${F}\`\nx\n${F}`) === `${F}\`\nx\n${F}`);
check('a line of text that starts like a fence does not open one', unfenced(`${F}not a fence\`\nx\n${F}`) === `${F}not a fence\`\nx\n${F}`);

// Through the session, as an agent's update arrives: each content block loses its own fence.
const session = new AgentSession({ account: { id: 'a', tool: 'claude', label: 'Work' }, nickname: 'Test', cwd: process.cwd(), command: {} });
session.onChange = () => {};
const text = (t) => ({ type: 'content', content: { type: 'text', text: t } });
session.mergeTool({ toolCallId: 't1', title: 'ls', kind: 'execute', status: 'completed', rawInput: { command: 'ls' }, content: [text(`${F}console\na.txt\nb.txt\n${F}`)] });
const tool = session.items.find((i) => i.kind === 'tool' && i.toolId === 't1');
check('a step keeps its output without the fence', tool && tool.output === 'a.txt\nb.txt', tool && tool.output);
session.mergeTool({ toolCallId: 't1', content: [text(`${F}console\none\n${F}`), text('two'), text(`${F}\nthree\n${F}`)] });
check('several blocks are each unwrapped, then joined', tool.output === 'one\ntwo\nthree', tool.output);

console.log(`tool output: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
