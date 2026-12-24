// CLI-0.3: the matrix of v2 CLI invocations that make the golden corpus. Every command is listed with
// a valid call; each is expanded into text and --json runs, and into one run per error the command can
// end with (exit 2 usage, 3 not running, 4 not found / ambiguous, 5 not allowed, 6 permission, 124 timeout,
// 1 failed, 8 offline). Not listed, on purpose: `open` and `--launch` (they start the app), `machine accept`
// (waits on a pairing peer), `--machine/-m` (needs a second hub), `follow` without --until (runs until Ctrl+C).
'use strict';

const ERR = {
  denied: { error: 'not allowed: this needs the control grant' },
  failed: { error: 'the thing broke in the hub' },
  offline: { error: 'Desktop is offline', code: 'OFFLINE' },
  unavailable: { error: 'unknown operation: x.y' },
  nojob: { error: 'no job named zz' },
  norun: { error: 'no such run zz' },
};

// kinds: how a command may be asked to fail. `op` is the Link operation its refusal is injected on.
// chat: the chat argument sits at args[chatAt] and is replaced to make no-chat / ambiguous variants.
const C = [];
const add = (id, args, o = {}) => C.push({ id, args, ...o });

// ---- reading
add('status', ['status'], { schema: 'status.running', errors: ['not-running'], notRunningSchema: 'status', json: 'both' });
add('chats', ['chats'], { schema: 'chats', errors: ['not-running', { fail: 'failed', ops: ['chats.list'] }, { fail: 'denied', ops: ['chats.list'] }] });
add('chats-waiting', ['chats', '--waiting'], { schema: 'chats' });
add('chats-tool', ['chats', '--tool', 'codex'], { schema: 'chats' });
add('chats-empty', ['chats'], { schema: 'chats', scenario: { emptyChats: true } });
add('show', ['show', 'Recep'], { schema: 'show', chat: 1, errors: ['not-running', 'no-chat', 'ambiguous', { usage: ['show'] }, { fail: 'denied', ops: ['chat.read'] }, { fail: 'failed', ops: ['chat.read'] }] });
add('show-last', ['show', 'Recep', '--last', '1'], { schema: 'show' });
add('permissions', ['permissions'], { schema: 'permissions', errors: ['not-running'] });
add('permissions-chat', ['permissions', 'Can'], { schema: 'permissions', chat: 1, errors: ['no-chat'] });
add('accounts', ['accounts'], { schema: 'accounts', errors: ['not-running', { fail: 'denied', ops: ['accounts.list'] }] });
add('usage', ['usage'], { schema: 'usage', hubOnly: true, errors: [{ fail: 'failed', ops: ['usage.history'] }] });
add('usage-30-account', ['usage', '--days', '30', '--account', 'claude/work'], { schema: 'usage', hubOnly: true });
add('usage-bad-days', ['usage', '--days', '5'], { skipOk: true, errors: [{ usage: ['usage', '--days', '5'] }] });
add('projects', ['projects'], { schema: 'projects', errors: ['not-running'] });
add('follow-until-idle', ['follow', 'Recep', '--until', 'idle'], { schema: null, scenario: { states: { 'w:c1': 'running' }, followScript: true }, chat: 1, errors: ['not-running', 'no-chat', { usage: ['follow'] }, { usage: ['follow', 'Recep', '--until', 'never'], name: 'usage-until' }] });

// ---- steering
add('send', ['send', 'Recep', 'hello', 'there'], { schema: 'send', chat: 1, errors: ['not-running', 'no-chat', 'ambiguous', { usage: ['send', 'Recep'], name: 'usage-no-text' }, { fail: 'denied', ops: ['chat.send'] }, { fail: 'failed', ops: ['chat.send'] }, { fail: 'offline', ops: ['chat.send'] }] });
add('send-wait', ['send', 'Recep', 'hello', '--wait', '--timeout', '10'], { schema: null, chat: 1 });
add('send-wait-permission', ['send', 'w:c2', 'edit', 'a.js', '--wait', '--on-permission', 'fail', '--timeout', '10'], { schema: null });
add('send-wait-timeout', ['send', 'Recep', 'hello', '--wait', '--timeout', '1'], { schema: null, skipOk: true, errors: [{ scenario: { silent: ['reply.wait'] }, name: 'timeout' }] });
add('send-stdin', ['send', 'Recep', '-'], { schema: 'send', stdin: 'text from standard input\n' });
add('stop', ['stop', 'Recep'], { schema: 'stop', chat: 1, errors: ['not-running', 'no-chat', { fail: 'denied', ops: ['chat.stop'] }, { fail: 'failed', ops: ['chat.stop'] }] });
add('start', ['start', '--account', 'claude/work', '--folder', '$TMP/shop'], { schema: 'start', errors: ['not-running', { usage: ['start'], name: 'usage-no-account' }, { fail: 'denied', ops: ['agent.start'] }, { fail: 'failed', ops: ['agent.start'] }] });
add('start-wait', ['start', '--account', 'claude/work', '--prompt', 'hi', '--wait', '--timeout', '10'], { schema: null, errors: [{ usage: ['start', '--account', 'claude/work', '--wait'], name: 'usage-wait-no-prompt' }] });
add('close', ['close', 'Recep'], { schema: 'close', chat: 1, errors: ['not-running', 'no-chat', { fail: 'denied', ops: ['chat.close'] }] });
add('reveal', ['reveal', 'Recep'], { schema: 'reveal', chat: 1, errors: ['not-running', 'no-chat', { fail: 'denied', ops: ['chat.reveal'] }] });
add('allow', ['allow', 'Can'], { schema: 'answer', chat: 1, errors: ['not-running', 'no-chat', { fail: 'denied', ops: ['permission.answer'] }, { usage: ['allow'] }, { args: ['allow', 'Recep'], name: 'no-card' }] });
add('allow-always', ['allow', 'Can', '--always'], { schema: 'answer' });
add('reject', ['reject', 'Can'], { schema: 'answer', chat: 1, errors: ['no-chat', { args: ['reject', 'Recep'], name: 'no-card' }] });
add('decide', ['decide', 'Can', '--card', 'p1', '--option', 'o-once'], { schema: 'answer', chat: 1, errors: ['no-chat', { usage: ['decide', 'Can'], name: 'usage-no-flags' }, { args: ['decide', 'Can', '--card', 'p1', '--option', 'nope'], name: 'no-option' }, { args: ['decide', 'Can', '--card', 'zz', '--option', 'o-once'], name: 'no-card' }] });
add('mode-show', ['mode', 'Can'], { schema: 'option.show', chat: 1, errors: ['not-running', 'no-chat'] });
add('mode-set', ['mode', 'Can', 'plan'], { schema: 'option.set', errors: [{ fail: 'denied', ops: ['chat.option'] }, { args: ['mode', 'Can', 'turbo'], name: 'no-choice' }] });
add('mode-automatic', ['mode', 'Can', 'bypassPermissions'], { schema: null, errors: [] , skipOk: false });
add('mode-automatic-yes', ['mode', 'Can', 'bypassPermissions', '--yes'], { schema: 'option.set' });
add('model-show', ['model', 'Can'], { schema: 'option.show' });
add('model-set', ['model', 'Can', 'sonnet'], { schema: 'option.set' });
add('effort-show', ['effort', 'Can'], { schema: 'option.show' });
add('auto-approve-on', ['auto-approve', 'Can', 'on'], { schema: null });
add('auto-approve-on-yes', ['auto-approve', 'Can', 'on', '--yes'], { schema: 'auto-approve' });
add('auto-approve-off', ['auto-approve', 'Can', 'off'], { schema: 'auto-approve', chat: 1, errors: ['not-running', 'no-chat', { usage: ['auto-approve', 'Can', 'maybe'] }, { fail: 'denied', ops: ['chat.autoApprove'] }] });

// ---- projects, items
add('project-list', ['project', 'list'], { schema: 'project.list', hubOnly: true, errors: [{ fail: 'failed', ops: ['project.list'] }] });
add('project-new', ['project', 'new', '--title', 'New one', '--folder', '$TMP/shop', '--goal', 'Ship it'], { schema: 'project.new', hubOnly: true, errors: [{ usage: ['project', 'new'], name: 'usage-no-title' }, { fail: 'denied', ops: ['project.create'] }] });
add('project-show', ['project', 'show', 'shop'], { schema: 'items', hubOnly: true, errors: [{ args: ['project', 'show', 'nowhere'], name: 'no-project'}] });
add('items', ['items'], { schema: 'items', hubOnly: true, cwd: '$TMP/shop/src', errors: [{ cwd: '$TMP/elsewhere', name: 'which-project', args: ['items'] }, { args: ['items', 'nowhere'], name: 'no-project'}] });
add('items-status', ['items', 'shop', '--status', 'running'], { schema: 'items', hubOnly: true });
add('item-show', ['item', 'show', '2'], { schema: 'item', hubOnly: true, cwd: '$TMP/shop/src', errors: [{ args: ['item', 'show', '9'], name: 'no-item' }, { usage: ['item', 'show'] }, { usage: ['item', 'frob', '2'], name: 'usage-sub' }] });
add('item-add', ['item', 'add', 'Empty', 'cart', '--parent', '2', '--criteria', 'says so', '--size', 'm'], { schema: 'item.add', hubOnly: true, cwd: '$TMP/shop/src', errors: [{ usage: ['item', 'add'], name: 'usage-no-title' }] });
add('item-add-stdin', ['item', 'add', '-', '--draft'], { schema: 'item.add', hubOnly: true, cwd: '$TMP/shop/src', stdin: '[{"title":"A","children":[{"title":"B"}]},{"title":"C"}]' });
add('item-accept', ['item', 'accept', '2'], { schema: 'item.status', hubOnly: true, cwd: '$TMP/shop/src', errors: [{ fail: 'denied', ops: ['item.accept'] }] });
add('item-reopen', ['item', 'reopen', '2', '--comment', 'totals are wrong'], { schema: 'item.status', hubOnly: true, cwd: '$TMP/shop/src', errors: [{ usage: ['item', 'reopen', '2'], name: 'usage-no-comment' }] });
add('item-start', ['item', 'start', '2', '--account', 'claude/work'], { schema: null, hubOnly: true, cwd: '$TMP/shop/src' });
add('item-drop', ['item', 'drop', '2'], { schema: 'item.status', hubOnly: true, cwd: '$TMP/shop/src' });
add('item-answer', ['item', 'answer', '2', 'yes', 'please'], { schema: null, hubOnly: true, cwd: '$TMP/shop/src' });

// ---- devices
add('devices', ['devices'], { schema: 'devices', hubOnly: true, errors: [{ fail: 'failed', ops: ['devices.list'] }, { usage: ['devices', '--platform', 'palm'], name: 'usage-platform' }] });
add('devices-booted', ['devices', '--booted', '--platform', 'ios'], { schema: 'devices', hubOnly: true });
add('device-boot', ['device', 'boot', 'iPhone 17'], { schema: 'device', hubOnly: true, errors: [{ usage: ['device', 'boot'] }, { fail: 'failed', ops: ['device.boot'] }, { fail: 'denied', ops: ['device.boot'] }] });
add('device-shutdown', ['device', 'shutdown', 'iPhone 17'], { schema: 'device', hubOnly: true });
add('device-apps', ['device', 'apps', 'iPhone 17'], { schema: null, hubOnly: true });
add('device-screenshot', ['device', 'screenshot', 'iPhone 17', '-o', '$TMP/copy.jpg'], { schema: 'device.screenshot', hubOnly: true });
add('device-open-url', ['device', 'open-url', 'iPhone 17', 'myapp://orders'], { schema: null, hubOnly: true, errors: [{ usage: ['device', 'open-url', 'iPhone 17'], name: 'usage-no-url' }] });

// ---- computers
add('machines', ['machines'], { schema: null, hubOnly: true, errors: [{ fail: 'failed', ops: ['machines.list'] }] });
add('machine-grants', ['machine', 'grants', 'Desktop'], { schema: null, hubOnly: true, errors: [{ usage: ['machine', 'grants'] }, { fail: 'failed', ops: ['machine.grants'] }] });
add('machine-grants-set', ['machine', 'grants', 'Desktop', '--steer', '--agents', 'on'], { schema: null, hubOnly: true, errors: [{ usage: ['machine', 'grants', 'Desktop', '--see', '--steer'], name: 'usage-two-levels' }] });
add('machine-access', ['machine', 'access', 'on', '--hours', '2'], { schema: null, hubOnly: true, errors: [{ usage: ['machine', 'access', 'maybe'] }] });
add('machine-revoke-yes', ['machine', 'revoke', 'Desktop', '--yes'], { schema: null, hubOnly: true });
add('machine-revoke', ['machine', 'revoke', 'Desktop'], { schema: null, hubOnly: true, skipOk: false });
add('machine-rename', ['machine', 'rename', 'Desktop', 'Pc'], { schema: null, hubOnly: true, errors: [{ usage: ['machine', 'rename', 'Desktop'] }] });
add('machine-add', ['machine', 'add', 'faustian-pair:abc#def', '--yes'], { schema: null, hubOnly: true, errors: [{ usage: ['machine', 'add'] }] });

// ---- jobs
add('jobs', ['jobs'], { schema: 'jobs', hubOnly: true, errors: [{ fail: 'failed', ops: ['jobs.list'] }] });
add('jobs-paused', ['jobs', '--paused'], { schema: 'jobs', hubOnly: true });
add('job-show', ['job', 'show', 'j1'], { schema: 'job', hubOnly: true, errors: [{ usage: ['job', 'show'] }, { usage: ['job', 'frob', 'j1'], name: 'usage-sub' }, { fail: 'nojob', ops: ['jobs.get'] }] });
add('job-run', ['job', 'run', 'j1'], { schema: 'job.run', hubOnly: true, errors: [{ fail: 'denied', ops: ['jobs.run'] }] });
add('job-run-wait', ['job', 'run', 'j1', '--wait'], { schema: null, hubOnly: true });
add('job-pause', ['job', 'pause', 'j1'], { schema: null, hubOnly: true });
add('job-resume', ['job', 'resume', 'j1'], { schema: null, hubOnly: true });
add('job-new', ['job', 'new', '--name', 'Nightly', '--account', 'claude/work', '--folder', '$TMP/shop', '--prompt', 'npm test', '--cron', '0 3 * * *'], { schema: null, hubOnly: true });
add('job-rm-yes', ['job', 'rm', 'j1', '--yes'], { schema: null, hubOnly: true });
add('job-rm', ['job', 'rm', 'j1'], { schema: null, hubOnly: true });
add('runs', ['runs'], { schema: 'runs', hubOnly: true, errors: [{ fail: 'failed', ops: ['jobs.history'] }] });
add('runs-job', ['runs', 'j1', '--outcome', 'done', '--limit', '5'], { schema: 'runs', hubOnly: true });
add('run-show', ['run', 'show', 'r1'], { schema: 'run', hubOnly: true, errors: [{ usage: ['run', 'show'] }, { fail: 'norun', ops: ['runs.get'] }] });
add('run-cancel', ['run', 'cancel', 'r1'], { schema: null, hubOnly: true });
add('run-wait', ['run', 'wait', 'r1'], { schema: 'run.ended', hubOnly: true });

// ---- local
add('help', ['help'], { schema: 'help', local: true });
add('help-status', ['help', 'status'], { schema: 'help', local: true, errors: [{ args: ['help', 'frob'], name: 'unknown' }] });
add('help-flag', ['status', '--help'], { schema: 'help', local: true });
add('no-args', [], { schema: 'help', local: true, jsonArgs: ['--json'] });
add('version', ['--version'], { schema: 'version', local: true });
add('completion-zsh', ['completion', 'zsh'], { schema: null, local: true, textOnly: true, errors: [{ usage: ['completion'], name: 'usage' }, { args: ['completion', 'powershell'], name: 'unknown-shell' }] });
add('completion-bash', ['completion', 'bash'], { schema: null, local: true, textOnly: true });
add('completion-fish', ['completion', 'fish'], { schema: null, local: true, textOnly: true });
add('complete-chats', ['__complete', 'chats'], { schema: null, textOnly: true, errors: [] });
add('complete-accounts', ['__complete', 'accounts'], { schema: null, textOnly: true, errors: [] });
add('unknown-command', ['frobnicate'], { schema: 'error', local: true, skipOkSchema: true });
add('unknown-option', ['chats', '--frob'], { schema: 'error', local: true });
add('uppercase-command', ['STATUS'], { schema: 'status.running' });

module.exports = { C, ERR };
