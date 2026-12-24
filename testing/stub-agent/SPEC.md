# The stub agent and its script language

Spec version 2. Plan item T-0.5 (plan/10-testing.md §8, §3.1; conflict C14 in plan/00-master-plan.md).

The stub agent is a stand-in for an agent CLI. It has no account and no model. It speaks the Agent Client Protocol (ACP) on stdin and stdout, and what it does in a turn is written in the message it gets, one instruction per line. Tests of the hub, the app and the command line start it in place of a real agent.

This file is the one written description of that language. Every implementation must pass it:

- the Node stub, `stub-agent.js` in this folder, taken unchanged from v2 (`extension/test/stub-agent.js`);
- a Rust build, if the performance harness ever needs one (plan/09 §4).

`conformance.test.js` checks every numbered rule below. A rule is a line that starts with an id in square brackets, such as `[REPLY-1]`. The test fails if a rule has no check, or a check names a rule that is not here.

Words used: the **client** is whatever started the agent (the hub, or a test). A **turn** is one `session/prompt` request and everything up to its answer. To **say** a text is to send it as an `agent_message_chunk` update (§2).

## 1. Transport and session methods

- **[T-1]** Messages are JSON-RPC 2.0, one JSON object per line, on stdin (client to agent) and stdout (agent to client). Every message the agent writes has `"jsonrpc": "2.0"`.
- **[T-2]** The agent skips an empty line and a line that is not JSON, and keeps working.
- **[T-3]** A request with a method the agent does not know gets the error `-32601`. A notification with an unknown method is ignored.
- **[T-4]** When stdin closes, the agent exits with code 0.
- **[T-5]** `initialize` is answered with `{ "protocolVersion": 1, "agentCapabilities": { "loadSession": false, "sessionCapabilities": { "systemPrompt": {} } } }` (see §6 for how `STUB_AGENT_RESUME` changes it).
- **[T-6]** `session/new` is answered with `{ "sessionId": <a non-empty string>, "configOptions": [mode, model] }`. The Node stub's id is `stub-<pid>`.
  - Each option is `{ "id", "name", "category", "currentValue", "options" }`, and each entry of `options` is `{ "value", "name" }`.
  - `mode`: `{ "id": "mode", "name": "Mode", "category": "mode", "currentValue": "default", "options": [{ "value": "default", "name": "Default" }, { "value": "plan", "name": "Plan" }, { "value": "bypassPermissions", "name": "Bypass Permissions" }] }`
  - `model`: `{ "id": "model", "name": "Model", "category": "model", "currentValue": "sonnet", "options": [{ "value": "sonnet", "name": "Sonnet" }, { "value": "opus", "name": "Opus" }] }`
- **[T-7]** `session/set_config_option` with `{ "configId", "value" }`: when the option has that value, it becomes the current value and the answer is `{ "configOptions": […] }` with the change. Otherwise the answer is the error `-32602`.
- **[T-8]** `STUB_AGENT_TOOL` changes the models offered (value, name; the first is the current one):

  | `STUB_AGENT_TOOL` | Models (`value` "name") |
  |---|---|
  | `codex` | `gpt-5-codex` "GPT-5 Codex" |
  | `gemini` | `gemini-2.5-pro` "Gemini 2.5 Pro" |
  | `grok` | `grok-4` "Grok 4" |
  | `antigravity` | `gemini-3-pro` "Gemini 3 Pro" |
  | `opencode` | `default` "OpenCode" |
  | `deepseek` | `deepseek/deepseek-flash` "DeepSeek/DeepSeek Flash", `opencode/big-pickle` "OpenCode Zen/Big Pickle", `opencode/flint-40b-free` "OpenCode Zen/Flint 40B Free" |

## 2. How a message is read

- **[S-1]** The message text is the `text` of the blocks in `params.prompt`, joined with a newline. The script is that text split into lines, followed by the lines of the scenario that matches it (§5).
- **[S-2]** Space around a line is dropped. A line is an instruction when it is `NAME` or `NAME: argument`, and `NAME` is one of the names in §3, in capitals. The space after the colon may be left out. Every other line is ordinary text and does nothing; this is how a message can read as a person wrote it.
- **[S-3]** Instructions run in the order written, one at a time: the next one starts when the one before has finished.
- **[S-4]** Every update of a turn carries the `sessionId` of its `session/prompt`. An update is a notification `session/update` with `{ "sessionId", "update" }`. Saying a text sends the update `{ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": <text> } }`.
- **[S-5]** When the script runs to its end, the turn is answered with `{ "stopReason": "end_turn", "usage": { "inputTokens": n, "outputTokens": 0, "totalTokens": n } }`, where n is 10 unless `USAGE` set it. A message with no instruction says nothing and ends this way.

## 3. Instructions

| Instruction | In short |
|---|---|
| `REPLY: text` | says the text |
| `PERMIT: {tool call}` | asks permission for the tool call; says how it was answered |
| `SLEEP: ms` | waits |
| `AWAIT: file` | waits until the file exists, or the turn is cancelled |
| `HANG` | never ends the turn, and ignores cancel |
| `USAGE: n` | reports n tokens for the turn |
| `FAIL: reason` | ends its reply with `OUTCOME: failed: reason` |
| `UPDATE: {update}` | sends that session update as it is |
| `SPAWN` | starts a long-running child process |
| `TOOL: status` | reports a tool call left in that status |
| `SCHEDULE: {name, input, output}` | reports a completed Claude Code tool call |
| `CRASH` | exits in the middle of the turn |
| `LATER: ms` | after the turn, sends updates on its own |
| `SHELL: command` | runs the command with `sh`; says its output |
| `ERROR: message` | ends the turn with that error |
| `BALANCE` | a provider out of balance: ends the turn with a 402 error, unless a free model is in use |
| `STDERR_EXIT: message` | writes the message to stderr and exits |

### REPLY

- **[REPLY-1]** `REPLY: text` says the text followed by a newline.

### PERMIT

- **[PERMIT-1]** `PERMIT: {json}` sends the request `session/request_permission` with `{ "sessionId", "toolCall", "options" }`. `toolCall` is the given object, with a `toolCallId` added when it has none. `options` is exactly: `{ "optionId": "allow", "name": "Allow", "kind": "allow_once" }`, `{ "optionId": "always", "name": "Always", "kind": "allow_always" }`, `{ "optionId": "reject", "name": "Reject", "kind": "reject_once" }`.
- **[PERMIT-2]** The script waits for the answer. For an answer `{ "outcome": { "outcome": "selected", "optionId": X } }` the agent says `permission <title>: X` and a newline, where `<title>` is the tool call's `title`, or nothing.
- **[PERMIT-3]** For an answer with any other outcome it says `permission <title>: cancelled`. For an answer with no outcome (an error answer too) it says `permission <title>: none`. In both cases the script goes on.

### SLEEP and AWAIT

- **[SLEEP-1]** `SLEEP: ms` waits at least that many milliseconds before the next instruction.
- **[AWAIT-1]** `AWAIT: file` waits until a file exists at that path. If it is there already, it does not wait.
- **[AWAIT-2]** A cancel ends the wait (§4).

### HANG

- **[HANG-1]** `HANG` stops the script. The turn is never answered. What was sent before it stays sent.
- **[HANG-2]** `session/cancel` does nothing to a hanging turn. The agent still answers other requests.

### USAGE and FAIL

- **[USAGE-1]** `USAGE: n` sets the n of [S-5]. The last one wins.
- **[FAIL-1]** With `FAIL: reason` in the script, the agent says `OUTCOME: failed: reason` (no newline after it) as the last thing before the `end_turn` answer, wherever the line stood. The instructions after it still run.
- **[FAIL-2]** `FAIL` alone gives the reason `stub failure`. The last `FAIL` wins.

### UPDATE, TOOL and SCHEDULE

- **[UPDATE-1]** `UPDATE: {json}` sends the object as the `update` of a `session/update`, unchanged.
- **[TOOL-1]** `TOOL: status` sends the update `{ "sessionUpdate": "tool_call", "toolCallId": <new id>, "title": "stub tool", "kind": "execute", "status": <status> }`. `TOOL` alone uses `in_progress`. No update follows it: the tool call stays in that status.
- **[SCHEDULE-1]** `SCHEDULE: { "name", "input", "output" }` sends two updates with one new `toolCallId`, as the Claude Code adapter does: first `{ "sessionUpdate": "tool_call", "title": <name>, "kind": "other", "status": "pending", "rawInput": <input, or {}>, "_meta": { "claudeCode": { "toolName": <name> } } }`, then `{ "sessionUpdate": "tool_call_update", "status": "completed", "rawOutput": <output>, "_meta": { "claudeCode": { "toolName": <name> } } }`.
- **[SCHEDULE-2]** With no `output`, the second update has no `rawOutput`.

### SPAWN

- **[SPAWN-1]** `SPAWN` starts a child process that keeps running, and says `spawned <pid>` and a newline.
- **[SPAWN-2]** When the agent exits because its stdin closed ([T-4]), it ends the children it started. Other ways of ending are not covered (§9).

### CRASH and STDERR_EXIT

- **[CRASH-1]** `CRASH` exits at once with code 3. The turn is not answered.
- **[STDERR_EXIT-1]** `STDERR_EXIT: message` writes the message and a newline to stderr, then exits with code 1. The turn is not answered. Without a message it writes `stub exit`.

### LATER

- **[LATER-1]** `LATER: ms` does not hold up the script. That many milliseconds later, also when the turn has ended, the agent says `a scheduled wakeup fired; checking` and a newline, and sends `{ "sessionUpdate": "tool_call", "toolCallId": <new id>, "title": "check CI", "kind": "execute", "status": "completed" }`, both for the turn's session.

### SHELL

- **[SHELL-1]** `SHELL: command` runs `/bin/sh -c command` with the agent's environment and with `$HOME` as the working directory. When it has ended, the agent says, as one text: a line of three backticks, the command's stdout and stderr, `(exit <code>)`, a newline, three backticks and a newline. When the output together with its `(exit <code>)` is longer than 4000 characters, only the last 4000 of that are said: the tail keeps the exit code and drops the start of the output.
- `SHELL` needs `/bin/sh`. It is not part of the language on Windows.

### ERROR and BALANCE

- **[ERROR-1]** `ERROR: message` answers the turn with the JSON-RPC error `{ "code": -32603, "message": <message> }` and stops the script. Without a message it is `stub error`.
- **[BALANCE-1]** `BALANCE` answers the turn with the error `{ "code": -32603, "message": "Insufficient Balance", "data": { "status": 402, "provider": "deepseek" } }` and stops the script.
- **[BALANCE-2]** When a free model is in use, `BALANCE` does nothing and the script goes on. A model is free when its value has the word `free` after a space, `/` or `-` (or at the start), or contains `big-pickle`; upper and lower case are the same.

## 4. Cancel

`session/cancel` is a notification.

- **[C-1]** When a turn is cancelled, no further instruction starts, and the turn is answered with `{ "stopReason": "cancelled" }`. No `OUTCOME: failed` line is said.
- **[C-2]** A permission request that is open when the cancel arrives counts as answered with the outcome `cancelled`: the agent says `permission <title>: cancelled`, then ends the turn as in [C-1].
- **[C-3]** A cancel with no turn open does nothing.

A cancel does not cut a `SLEEP` short in the Node stub; the turn ends when the sleep is over. A test that needs a turn it can end at will uses `AWAIT`.

## 5. Scenario files

A scenario file keeps the script out of the message, so the chats of a scene read as a person wrote them.

- **[F-1]** `STUB_AGENT_SCENARIOS` names a JSON file. It is read again at every prompt.
- **[F-2]** The file is a map `{ "<text in the message>": [<line>, …], … }`, or
- **[F-3]** a list `[{ "match": "<text>", "script": [<line>, …] }, …]`.
- **[F-4]** An entry matches when the message contains its text; space around the text is dropped first, and case counts. Of several that match, the longest text wins. An entry with an empty text never matches. Write match texts with no space around them and of different lengths: which entry wins is not defined when the lengths differ only by that space, or are equal (§9).
- **[F-5]** A line is a string, read as a line of §2, or an object with one instruction: `{ "NAME": value }`. A string value gives `NAME: value`. `true` or `null` gives `NAME` alone. Any other value is written as JSON: `{ "PERMIT": { "title": "git push" } }` is `PERMIT: {"title":"git push"}`.
- **[F-6]** The scenario's lines run after the lines of the message itself.
- **[F-7]** A file that is missing or is not JSON means no scenario. The agent does not fail.
- **[F-8]** A message that no entry matches plays only its own lines.
- **[F-9]** A script may be one line instead of a list. A string line of a scenario may hold newlines in its argument (`"REPLY: one\ntwo"` says both lines as one text); a line in a message cannot.

## 6. Continuing a chat

`STUB_AGENT_RESUME` turns on `session/resume` and `session/load`, as Claude Code offers them when a sleeping chat wakes.

- **[R-1]** Unset: both methods get the error `-32601`, and `initialize` is as in [T-5].
- **[R-2]** `1`: `initialize` has `"loadSession": true` and `"resume": {}` in `sessionCapabilities`. Both methods are answered with `{ "configOptions": […] }`. After that, prompts for the given `sessionId` work as after `session/new`.
- **[R-3]** `load`: `initialize` has `"loadSession": true` and no `resume`. `session/load` works; `session/resume` gets `-32601`.
- **[R-4]** `session/load` plays the chat back before it answers: a `user_message_chunk` with `earlier question`, then an `agent_message_chunk` with `earlier answer`. `session/resume` plays nothing back.
- **[R-5]** `session/load` of a chat with the id `stub-long-N` plays back N items instead, in a cycle of four: a user message, an agent message with Markdown, a completed `read` tool call, a completed `edit` tool call with a `diff`.
- **[R-6]** `STUB_AGENT_RESUME_FAIL=1`: `session/resume` gets the error `-32002` "Resource not found", as Claude Code refuses a chat it cannot find. `session/load` is not changed.
- **[R-7]** `STUB_AGENT_FAIL_FILE`: while a file exists at that path, both methods get the error `-32603` "stub cannot continue". When the file is gone, they work again.
- **[R-8]** `STUB_AGENT_RESUME_DELAY=ms` holds back the answer of both methods by that long.

## 7. MCP servers

- **[M-1]** With `STUB_AGENT_MCP=1`, the agent starts every stdio server in `mcpServers` of `session/new`, `session/resume` and `session/load` as a child process: `command`, `args`, and `env` (a list of `{ "name", "value" }`) added to its own environment. It only keeps them running; it does not talk to them. They end as the children of `SPAWN` do ([SPAWN-2]).
- **[M-2]** Without it, no server is started.

## 8. The log

- **[L-1]** With `STUB_AGENT_LOG` set, the agent appends one JSON object per line to that file: `{ "pid", "event", … }`. Without it, it writes no log.
- **[L-2]** The events a test may rely on:

  | Event | When | Fields |
  |---|---|---|
  | `started` | at start | `cwd`, `env.FAUSTIAN_CHAT` |
  | `session` | `session/new` | `cwd`, `note` (the text of `params.systemPrompt.content`, joined with newlines), `mcp` (server names) |
  | `resume`, `load` | those methods, when not refused | `sessionId`, `cwd`, `mcp`, `note` (true or false) |
  | `continue refused` | [R-7] | `method` |
  | `prompt` | every prompt | `text` |
  | `permission` | a permission answer | `title`, `outcome` |
  | `option` | [T-7] | `id`, `value` |
  | `cancel` | `session/cancel` | `hang` (true when the open turn hangs) |
  | `hanging`, `crash`, `stderr exit` | those instructions | |
  | `error` | `ERROR`, `BALANCE` | `message`, `model` |
  | `spawned` | `SPAWN` | `child` (pid) |
  | `mcp started` | [M-1] | `name`, `child` (pid) |
  | `shell` | `SHELL` | `command`, `out` |
  | `own turn` | `LATER` fires | |
  | `scenarios unreadable` | [F-7], when the file is not JSON or cannot be read | `error` |

## 9. Not defined

A script must not rely on these. The Node stub's behaviour today is given so nobody is surprised; a second implementation need not copy it, and is free to report a clear error instead.

| Case | Node stub today |
|---|---|
| `REPLY` with no colon | says `undefined` |
| JSON that does not parse in `PERMIT`, `UPDATE` or `SCHEDULE` | the process dies with exit code 1 and a stack trace on stderr; the turn is not answered |
| A number that does not parse (`SLEEP: soon`, `USAGE: many`, `LATER: x`) | read as 0 |
| A second `session/prompt` while a turn is open | both scripts run; the first turn is never answered |
| A second `session/new` | the same id again, `stub-<pid>`: one agent process has one session id |
| A `session/prompt` for a `sessionId` the agent never gave out | played as any other; its updates carry that id |
| A line that is JSON but not an object (`null`, `3`) | `null` kills the process (exit code 1); other values are skipped |
| `session/new` or `session/set_config_option` with no `params` | the process dies with exit code 1 |
| Scenario entries whose match texts tie in length | the length is counted before the space around the text is dropped, so `"ab  "` beats `"abc"`. Of equal lengths the first in the file wins; in the map form, keys that look like whole numbers (`"10"`) come before all others, whatever the file's order |
| Children and MCP servers when the agent ends another way than [SPAWN-2] | ended too after `CRASH`, `STDERR_EXIT` and a death by bad JSON; **left running** when the agent is killed by a signal (SIGTERM, SIGKILL, or a kill on Windows). A test that kills the agent must end those children itself |
| The form of new ids (`toolCallId`, request ids) | `t<n>`, `tool<n>`, `sched<n>`, `own<n>`; requests count up from 1000 |
| How often `AWAIT` looks for the file | every 50 ms |
| `AWAIT` with no path | waits until the turn is cancelled |
| `USAGE` with no number | 0 tokens |
| A cancel while `SHELL` runs | the command runs to its end; then the turn ends as cancelled |
| Whether text sent just before `CRASH` arrives | it does on macOS and Linux |
| `SHELL` on Windows | says the spawn error |
| An instruction name used as an ordinary word at the start of a line (`ERROR: see the log` in a person's message) | it runs |

## 10. Changing this file

The language is frozen at what v2's tests use. A new instruction needs, in one change: its rule here, its check in `conformance.test.js`, and the code in every implementation that exists. When the list of instructions or a rule's meaning changes, raise the spec version at the top.
