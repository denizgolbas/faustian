# v2 pages stand-alone: what they read, post and need

Appendix to `RAPOR.md` (psd1cs). Notes from reading v2's page code (`extension/`, called `ext/` below, at commit
824d0c7 of `main`) and running its scripts under jsdom with made-up data. Everything in the fixtures is invented;
their "now" is `1767225600000`. The fixtures are in `crates/s3-chats/assets/fixtures/` (`shell-state.json`,
`shell-states.json` (called `shell-states-extra.json` below), `chat-meta.json`, `chat-items.json`). The jsdom
harness and the fixture generator were throw-away scripts and are not in the repository.

Checked without a browser: in jsdom 26 the real scripts drew every fixture with no exception, no `console.error`,
and no `undefined`/`NaN`/`[object` in the drawn text (126 checks). Not checked there: real layout, CSS, a real
CSP, sandboxed `srcdoc` frames (jsdom runs no script inside them). What a real engine does is in `RAPOR.md`.

---

## 1. Shell page

### Tags, in the order of `ext/shell/window.js` `html()` (lines 479-510)

In a normal run `this.areas.keys()` is `isler, ajanlar, projeler`, `this.panels.keys()` is
`command, bell, accounts, computers, pair, settings`, `this.pages.keys()` is `notlar, ilk-acilis` (the order of the
`register…` calls in `ext/extension.js` `activate`, lines 3110-3139, and `ext/shell/panels/index.js`). So
`drawn` is `['pano','isler','ajanlar','projeler']`. Paths under `ext/media/`:

```
<html lang="tr">
<link> shared/tokens.css, shell/shell.css, shell/states.css,
       shell/areas/isler.css, shell/areas/ajanlar.css, shell/areas/projeler.css,
       shell/panels/command.css, bell.css, accounts.css, computers.css, pair.css, settings.css,
       shell/pages/notlar.css, shell/pages/ilk-acilis.css
<body><main id="root" aria-live="polite"></main>
<script> shell/states.js, shell/shell.js, shell/clip.js,
         shell/areas/isler.js, shell/areas/ajanlar.js, shell/areas/projeler.js,
         shell/panels/command.js, bell.js, accounts.js, computers.js, pair.js, settings.js,
         shell/pages/notlar.js, shell/pages/ilk-acilis.js
```

The real CSP is `default-src 'none'; img-src <webview> data:; style-src <webview> 'unsafe-inline'; script-src 'nonce-…' <webview>`.
`media/shell/kod/*` and `chat-skin.*`/`chat-clip.js` are not tags of this page.

### What must exist before each script runs

| script | needs | gives |
|---|---|---|
| `states.js` | `navigator.platform` | `window.FaustianStates` |
| `shell.js` | global `acquireVsCodeApi()` (called once, line 7), `#root` in the document (scripts are at the end of `body`), `window.FaustianStates` | `window.FaustianShell`; appends `<div class="layer">` to `body` |
| `clip.js` | nothing | `window.FaustianClip` |
| `areas/*.js`, `panels/*.js`, `pages/*.js` | `window.FaustianShell` (each returns silently without it), `window.FaustianStates` | register themselves |
| `areas/ajanlar.js` also | `document.currentScript.nonce` (kept as `NONCE` for the frames it writes), `MutationObserver`, `ResizeObserver`, `#root`; appends `.a-chatbox` and `.a-pvbox` to `body` | |

No `window.STR`, no `data-` attributes on `body`: the shell's words are Turkish literals in the scripts.
`body.vscode-dark` is used once (see section 4). `ajanlar.js` reads `<html style="…">` (where the editor puts
its theme variables) to copy into chat frames; without it the copy is empty, which is harmless.

### On load

- Draws grey loading blocks at once (`S.loading()`), posts `{type:'ready'}`, and waits. It draws nothing real
  until the first `{type:'state'}`; there is no other handshake. After its first draw it posts `{type:'timing', painted}`.
- It also posts `{faustianShell:'hello'}` to `window.top` every 250 ms, 21 times at most (shell.js:674-676).

### `window.top`, and a top-level document

The top bar (area tabs, account rings, bell, ⌘K button) is not in this page: it is `build/frame/faustian-frame.js`
in the editor's workbench page. The page only tells it (`{faustianShell:'hello'|'state', area, drawn, badges, accounts, panel, bell}`)
and takes `{faustianFrame:'hello'|'area'|'commandBar'|'open'|'toast'}` back, only from `window.top`.
The bar is optional for drawing: nothing waits for it. Stand-alone you get the areas with no navigation of
their own; the host has to switch areas by sending states.

```js
const TOP_ORIGIN = 'vscode-file://vscode-app';                                           // shell.js:9
const toTop = (msg) => { try { window.top.postMessage(msg, TOP_ORIGIN); } catch {} };   // shell.js:16
if (e.source !== window.top) { return; }                                                 // :650, faustianFrame messages
if (e.source === window.top || e.origin !== location.origin) { return; }                 // :664, the extension's messages
```

When `window.top === window`:

- `toTop` posts to the page itself with a target origin that does not match, so the browser drops it silently.
  No error, no bar.
- **Line 664 refuses every message whose source is the window itself.** `window.postMessage(state, '*')` from the
  page, or from a script the host evaluates in it, is ignored. So is a `MessageEvent` with no `origin`.
  What works (checked): `window.dispatchEvent(new MessageEvent('message', { data: state, origin: location.origin }))`
  (source `null`).
- With the page in one frame under a host page, the host is `window.top`, so its `postMessage` is refused as well;
  the editor has two levels (workbench, webview host of the page's own origin, page).
- A `faustianFrame` message would be accepted from the page itself (source === top), which is the only way to
  drive `area`/`open`/`commandBar` intents without patching; they only make the page post `area`/`openPart`/`commandBar`.

### Top-level fields of `state`

`ext/shell/window.js` `refresh()` (line 476) plus `shellSummary()` (`ext/extension.js` 2686-2796). "needed" = the page
throws without it (measured by taking each field out in turn under jsdom).

| field | type | |
|---|---|---|
| `type` | `'state'` | needed to be taken |
| `area` | `'pano'\|'ajanlar'\|'projeler'\|'isler'\|'kod'` | an area not in `drawn` (so `kod`) draws Pano |
| `drawn` | string[] | optional (`[]`): the areas the page may draw with their own script |
| `logoBase` | string, URL ending in `tools/` | optional; logos are `<img src=logoBase + tool + '.svg'>`; `ilk-acilis` derives `…/shell/faustian.svg` from it |
| `areaData` | object\|null | the shown area's `data()`; `{}` when null |
| `panel` / `panelData` | name\|null / object | panel over the area |
| `panelBadges` | `{bell?: int}` | only sent on to the top bar |
| `page` / `pageData` | `'notlar'\|'ilk-acilis'\|null` / object | page over the area; wins over the area |
| `chats` | object[] | **needed** |
| `accounts` | object[] | **needed** (≤ 8) |
| `stats` | `{turns, tokens, accountsUsed, hours[8], tokenHours[8]?, busyHours[8]?, waitHours[8]?}` | **needed**, and `stats.hours` needed |
| `machines` | `{here: string, others: object[]}` | **needed**, and `others` needed |
| `memory` | `{total, free, parts: {agents, docker, simulators, other, used, total}\|null}` (bytes) | **needed** |
| `jobs` | `{name, account, folder, schedule, next: ms\|null, needsYou, running: int}[]` | **needed** |
| `questions` | `{project, item, title, text, at, projectTitle, chat\|null, name, tool, account, toolName, color}[]` | optional, ≤ 6 |
| `badges` | `{ajanlar: int}` | only sent on to the top bar |
| `later` | `{id, account, label, group, text, at}[]` | optional |
| `phones` | boolean | optional |

A chat (`chats[]`): `id, name, title, state` (`starting|running|permission|idle|sleeping|ended|failed`), `accountId, resumable,
failure` (string|null), `tool, logo, account, toolName, color, model, project, branch, summary, since, last` (ms|null),
`ctx` (0-100|null), `links, live` (`{verb, what}`|null), **`trail`** (needed; ≤ 14 of `'r'|'e'|'x'|'q'`), `subagents, ask`
(`{item, title, detail}`|null), `outcome` (`ready|working|waiting|children|interrupted|limit|error|done`, `ext/chatoutcome.js` `outcomeOf`), `childrenRunning,
resetsAt, outcomeText, agent, starter, under, orphan, kids, kidsWaiting, kidsRunning`, and `asking: true` when a question
of `questions[]` is its own. Only `trail` is needed; the rest draw as empty.

An account (`accounts[]`): `id, tool, label` ("Claude Code · Kişisel"), `plan, used, color, h5, week` (0-100|null),
`opens` (ms|null: full until then), `signedIn, expired, noCredit, balance, group, groupKey`.
`machines.others[]`: `id, name, online, chats` (a count), `can, lastSeen, error, outbox` (a count), `address, last: {name, title}|null`.

Only Ajanlar (`s.chats`, `s.logoBase`, `s.area`) and `ilk-acilis` (`s.logoBase`) read the state beside their own data.

### Time

Pano compares with the real clock: a chat is "BİTTİ" only while `Date.now() - last < 30 min`, and "42 dk", the
heading's date and the İşler week come from `Date.now()`. With the fixtures' fixed times and today's clock, chat 4
falls into "Boşta" and ages read as thousands of hours. the jsdom harness pinned `Date.now()` to `1767225600000`;
with that, `shell-state.json` draws 4 agent cards (ÇALIŞIYOR, ÇALIŞIYOR, BEKLİYOR, BİTTİ), 2 waiting cards (İZİN, SORU),
1 trouble tile (the failed chat, with "Kaldığı yerden yeniden başlat"), 3 accounts, 3 jobs, 2 computers, 2 idle rows.

### What the page posts (`vscode.postMessage`)

`ready`, `timing`, `area {area, t?}`, `openPart {what}`, `openPanel {panel, arg?}`, `closePanel` (also Escape),
`openPage {page}`, `closePage`, `commandBar {mode?}`, `newChat`, `openChat {chat}`, `decide {chat, item, kind}`,
`answer {project, item, text}`, `fix {fix: {op, …}}`, `toast {text, source, level}`, `areaMsg {area, msg}`,
`panelMsg {panel, msg}`, `pageMsg {page, msg}`.
None has a reply of its own: every answer is a new `state` (the page keeps no state between two of them, except
its own UI: filters, open rows, typed text). To make a click do something, send the state it asks for
(`area` → `area`; `openPart`/`openPanel` → `panel` + `panelData`; `closePanel` → `panel: null`; `openPage`/`closePage` → `page`).

### Follow-up messages (not states)

| to | message | when |
|---|---|---|
| `command` panel | `{type:'panelMsg', panel:'command', msg:{op:'ready'}}` | after its data loaded |
| | `{…msg:{op:'results', seq, groups:[{key, title, count, items:[{kind, title, sub, right, tag?, av?, mono?, kbd?, ref}]}], marks:[], scope}}` | answer to `panelMsg {op:'search', q, seq}`, which the page posts 60 ms after it is drawn and on every key; taken only when `seq` equals the last one sent |
| | `{…msg:{op:'folder', folder:{name, shown}, chosen, remembered}}` | a folder row was opened |
| Ajanlar | `{type:'areaMsg', area:'ajanlar', msg:{op:'chatOpen', id, strings, agent:{name,color,logo}, css:[…], js:[…]}}` | answer to `areaMsg {op:'frame', chat}`; the page writes a sandboxed `srcdoc` frame from these texts (section 3). Until it comes the middle column says "Sohbet açılıyor…" |
| | `{op:'chatMsg', id, msg}` | every message for that chat's page (`update`, `insert`, `draft`), passed into its frame |
| | `{op:'chatGone', id}`, `{op:'askClose', id, name}`, `{op:'rightTab', tab:'preview'\|'changes'\|'subs'\|'term'}` | |
| | `{op:'preview', chat, path, kind:'image'\|'md'\|'csv'\|'tsv'\|'text'\|'gone'\|'big'\|'other', data?\|html?\|text?\|ext?, raw?}` | answer to `areaMsg {op:'preview', chat, path, raw}` |
| | `{op:'newAgent', data:{accounts, best, places, nickname, machines, here, team}, text}` | opens the new agent dialog (answer to `areaMsg {op:'newAgent'}`); then `newAccounts`, `newEarlier {account, cwd, list:[{id,title,at}]}`, `newFiles {files:[{path,name}]}`, `newPlace {place}`, `newDone {ok}\|{error}` |
| | `{op:'pvMount', css, scripts, module, strings, globals}`, `{op:'pv', msg}` | the editor's preview in the right column; taken only when every script URL matches `https://….vscode-(cdn\|resource).` (ajanlar.js:185), so it never mounts stand-alone |

The jsdom harness sent each of these with example payloads.
Projeler, İşler, the pages and the other panels have no follow-ups: their clicks are `areaMsg`/`panelMsg`/`pageMsg`
ops answered with a new state (`areaData.sel` for Projeler's views, `areaData.selected` for İşler, `areaData.route`
for Ajanlar's `chat|review|history`, `pageData.step` and `panelData.tab`).

### `shell-states-extra.json`, by index

0 Ajanlar chat (chat-1 shown) · 1 Ajanlar with no chat · 2 Ajanlar review · 3 Ajanlar history ·
4-11 Projeler `agac, pano, harita, akis, kadro, planla, sohbet, inceleme` · 12 Projeler with no project ·
13 İşler · 14 İşler still loading (`{ready:false}`) · 15 page `notlar` · 16-18 page `ilk-acilis` steps 1-3 ·
19 panel `accounts` · 20 `bell` · 21 `command` · 22 `command` opened on its commands · 23 `computers` ·
24-28 `pair` (phone code, six digits asked, computer, add by link, paired) · 29 `settings` · 30 `settings`
with nothing loaded yet, opened at `notify` · 31 Pano with nobody at work · 32 Pano's trouble tiles (expired
account, computer not seen, a full group with a queued job) · 33 Pano with no chats and no accounts.

Data needed by each (the page throws without): Projeler `sel, chats, accounts` (+ `tools` in `sohbet`, `queue` in
`inceleme`); İşler `days, rows` (once it is past `{ready:false}`, which draws on its own); `notlar` `groups`;
`ilk-acilis` `found, accounts, folders, groups`; `accounts` `counts, groups, loose, lines, add, palette`; `command`
`accounts`; `computers` `here, machines, phones, settings, levels`; `pair` `phone`; `settings` `controls, keys`;
`bell` and Ajanlar: none.

---

## 2. Chat page

Real page: `ext/extension.js` `html()` (lines 2655-2683): `steps.css`, `chat.css`; body
`#log`, `#dock > (#queue, #composer > (textarea#input[rows=1], #bar))`, `#menu[hidden]`; an inline
`<script>window.STR = …</script>`; then `md.js`, `steps.js`, `chat.js`. Its CSP has no `img-src`.
Inside the shell (`ext/shell/areas/ajanlar.js` `frameOf`, line 316) the frame gets CSS `shared/tokens.css, steps.css,
chat.css, shell/chat-skin.css` and scripts `md.js, steps.js, chat.js, shell/chat-skin.js, shell/chat-clip.js`, after a shim
that sets `window.STR`, `window.AGENT` and `acquireVsCodeApi` (media/shell/areas/ajanlar.js:65-68).

### Globals before the scripts

| global | by | |
|---|---|---|
| `acquireVsCodeApi()` | `chat.js:3` | needed |
| `#log, #input, #bar, #queue, #menu, #dock` | `chat.js` | needed (script after the markup) |
| `window.STR` | `chat.js:11` | optional object; a missing key shows the key itself. `STR.lang === 'tr'` picks `tr-TR` times |
| `window.FaustianMarkdown`, `window.FaustianSteps` | `md.js`, `steps.js` | must load before `chat.js` |
| `window.CHAT_PAGE` | `chat.js:29` | optional number, items drawn at once (200). Nothing in the extension sets it |
| `window.FAUSTIAN_PHONE` | `chat.js:55`, `:764` | optional; set by `media/remote/frame.js:9`. Steps fold to one line, waiting questions are pinned above the composer, the box is not focused |
| `window.AGENT` | `chat-skin.js:15` | `{name, color: '#hex', logo: '<svg…>' text}`; optional (not `FAUSTIAN_AGENT`) |

The strings: `ext/i18n.js`, `module.exports = { setLanguage, pickLanguage, t, all, tables, language }`. The page gets
`{ lang: i18n.language(), ...i18n.all() }`; `all()` is `{ ...STRINGS.en, ...STRINGS[lang] }`. The file needs no editor
API: `require('<ext>/i18n.js').tables().tr` gives the whole Turkish table with `lang: 'tr'` in it (1444 keys). Inside the
shell two keys are replaced for Turkish: `subTool1: '1 adım'`, `subTools: '{0} adım'`.

Keys used (all are in the table):

- `chat.js` literal: `vSubagent subTool1 subTools subStopped subShow subMore permission decision copy copied thought
  mcpLine1 mcpLine mcpNeedsSignIn mcpNoStart mcpSignInWaiting mcpSignInDone mcpSignInSkipped mcpSignInTitle mcpSignInText
  mcpSignInDo mcpSignInSkip balanceDoneFree balanceDoneOther balanceContinueFree balancePickOther balanceTitle
  balanceOtherAsk balanceOtherEmpty compacting compacted compactFailed compactCancelled plan handedFromOpen
  earlierLoading earlierItems ready subRunning1 subRunning outcomeContinue outcomeOtherAccount subPill1 subPill
  subPillRunning subPillDone subList subListRunning subListDone subNone context aAttach aCommands aMcpRefresh lTalksWith
  freeArea moveChat sleepingTip sleepingMark startAgainTip startAgain modeMenu autoApproveTag autoApproveItem
  autoApproveHint placeholder queued aSteerQueued aUnqueue mcOnline mcOffline noOptions linkBrowser linkPreview linkCopy`
- `chat.js` computed: `subTask subResult` · `waking starting waiting working` · `aStop aSend` ·
  `placeholderSteer placeholderBusy` · `noPeers` · and whatever the items name in `option.key` / `decisionKey`:
  `allowOnce allowAlways rejectOnce rejectAlways autoApproved`
- `steps.js`: `vRead vEdit vDelete vMove vSearch vExecute vThink vFetch vOther diffTooLong openDiff failed`
- `chat-skin.js`, `chat-clip.js`, `md.js`: none (the skin's words are Turkish literals)

### `meta`

`ext/session.js` `snapshot()` (1210-1240), plus `machine` and `outcome` added in `ext/extension.js` 2496-2498 and
`remote` by `ext/machinesui.js:361`. "needed" = throws without it.

| field | type | |
|---|---|---|
| `account` | `{id, tool, label, color: '#hex'\|null, logo, logoSvg: svg text\|null}` | **needed** (the object). `logoSvg` is written into the bar as markup; the real one is the text of `media/tools/<tool>.svg` |
| `options` | `{id, name, category: 'model'\|'thought_level'\|'mode'\|'', current, currentName, choices: {value, name}[]}[]` | **needed**; `choices` needed when its menu opens. The model pill is the `model` option, else the first that is not `mode` |
| `commands` | `{name, description}[]` | **needed**. A command named `mcp` shows ↻ for `claude` and `codex` |
| `queued` | string[] | **needed** |
| `peers` | `{id, nickname, title, label, linked}[]` | **needed**; `title` needed |
| `nickname` | string | |
| `state` | `starting\|running\|permission\|idle\|failed\|ended` | |
| `sessionId`, `cwd` | string\|null, string | with `sessionId` the page calls `setState`; `chat-skin.js` shortens paths under `cwd` |
| `project` | string | `''` shows `freeArea` |
| `canSteer`, `steerable` | boolean, boolean[] (per `queued`) | optional |
| `accounts` | `{id, name, color, noCredit?}[]` | optional; none disables the account pill |
| `usage` | `{used, size}\|null` | |
| `autoApprove`, `sleeping`, `waking`, `restartable` | boolean | optional |
| `machine` | `{name, online, here}\|null` | optional |
| `outcome` | `{key, children, resetsAt, text}` | optional; `children\|interrupted\|limit` draw the tail row |
| `remote` | `{banner, readOnly}` | optional; a chat of another computer |

The message: `{type:'update', full, meta, order: id[], items: item[], view?, earlier?}`. `order` names every item;
`items` holds the changed ones (all of them when `full`). `view` (first full update only): `{draft, scrollTop,
atBottom, anchor, offset, opened: id[], first, sub?}`. Other messages taken: `{type:'insert', text}`,
`{type:'draft', text, prepend?}`, `{type:'earlier', ok, items}`.
`chat.js` checks neither source nor origin, so `window.postMessage(msg, '*')` works here. A message event whose
`data` is `null` throws in its listener (`m.type`, chat.js:720).

### Items (`chat-items.json`)

Every item has `id`, `time` (ms), `kind`. Fields that `paint()` cannot do without, measured:
`agent`: `text` · `tool`: `locations` (array) and, unless `toolKind` is `execute`, `diffs` (array) · `subagent`: `tools` ·
`mcp`: `failed`, `auth` · `plan`: `entries` · a `permission` without `decision`: `options`. Any other `kind` is drawn as
a notice from `text` (with `handedFrom` it gets an "open" button).
`toolKind`: `read|edit|delete|move` (file kinds: path from `input`, else `locations[0].path`, else `title`),
`execute` (`input`/`output` box, `note` as its line), `search|think|fetch|other`. `status`: `completed` (ok), `failed`,
anything else is "running". A `diffs` entry is `{path, oldText, newText}`. A subagent's `tools` are tool items.

### What the page posts

`ready` → wants `{type:'update', full:true, …}`; until then it shows "… başlıyor" with an empty chat.
`attach`, `dropFile {name, mime, data: base64}` → want `{type:'insert', text}`.
`earlier {before, n}` → wants `{type:'earlier', ok, items}` (only when `order` names items that were not sent).
No reply, but an `update` normally follows: `send {text}`, `cancel`, `restart`, `decide {item, option}`,
`option {id, value}`, `unqueue {index}`, `steerQueued {index}`, `autoApprove`, `signin {item, accept}`,
`balanceFree {item}`, `balanceOther {item, account}`, `handover {account, transcript?}`, `continueTurn`,
`link {peer}`, `mcpRefresh`.
Nothing expected: `view {…}` (on every scroll and keystroke), `rendered {items, drawn, ms}`, `copy {text}`,
`openFile {path, line}`, `openDiff {item, index}`, `showSubagent {item}`, `openLink {url, how}`, `openHandedFrom`,
`dropFailed {name, why}`.

### `chat-skin.js` and `chat-clip.js` without the shell

They load and run in a top-level document: checked in jsdom, nothing throws, and with `{faustianSkin}` delivered
the diffs got their line numbers and the "telefonda da açık" mark. They never touch the parent's document; all
they do with it is post to it and compare `e.source` with it. At top level `window.parent === window`, so:

```js
const send = (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*');    // chat-skin.js:43, chat-clip.js:53
const toPage = (clip) => window.parent.postMessage({ faustianClip: clip }, '*');       // chat-clip.js:54
if (e.source !== window.parent) { return; }                                            // chat-skin.js:247 (faustianSkin)
if (!c || typeof c !== 'object' || e.source !== window.parent) { return; }             // chat-clip.js:120 (faustianClip)
if (!c) { toPage({ op: 'pasteKey' }); return true; }                                   // chat-clip.js:80
```

- What they send goes to the page itself, not to `acquireVsCodeApi()`. `chat.js` ignores these objects. So without
  a bridge these are lost: the skin's `revert {item, index}`, `openAt {path, line}` and the answer by key
  (`decide`, ↵ / ⌘↵ / esc on a waiting question), and the clip's `copy {text}`. A bridge is one listener:
  on `message` with `e.source === window` and `e.data.faustianChat === true`, pass `e.data.msg` to the host.
- From the host they take `{faustianSkin:{op:'info', lines:{'<item>|<index>': line}, phones}}` and
  `{op:'links', x}`, and `{faustianClip:{op:'copy'|'cut'|'paste'|'selectAll', text?, files?}}`, only when the source
  is `window.parent`. At top level that means posted with `window.postMessage` from the page itself; a synthetic
  `MessageEvent` needs `source: window`. (The opposite of the shell page's rule.)
- On macOS `chat-clip.js` takes ⌘C ⌘X ⌘V ⌘A ⌘Z ⇧⌘Z itself, in the capture phase, before `chat.js`. ⌘V in the
  message box posts `{faustianClip:{op:'pasteKey'}}` and is cancelled: **nothing is pasted** unless the host
  answers with `{faustianClip:{op:'paste', text, files}}`. ⌘C / ⌘X go out as `faustianChat` `copy`. A right click is
  cancelled and posted as `{faustianClip:{op:'menu', x, y}}`. Elsewhere (not macOS) only the right click and the
  messages apply.
- `chat-skin.js` reads `--a-violet`, `--bg2`, `--bg1` once when it loads (`getComputedStyle`, lines 13-19): `shared/tokens.css`
  must be applied before it runs. It needs `#log`, `#bar` and `window.FaustianSteps`, else it stops after setting
  `--agent-name`, `--agent-av`, `--agent-color` on `<html>`.

---

## 3. What `default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data: blob:; font-src 'self'; connect-src 'none'` blocks

Counts: 3 `style="…"` in markup strings · 6 `style` attributes set through `setAttribute` · 3 `<style>` elements ·
3 inline `<script>` sites · 1 script loaded by URL · 0 inline handlers · 0 `eval`/`new Function` · 0 `fetch`/XHR/WebSocket ·
0 `javascript:` · 0 `@import`/`@font-face`/`url()` in the 17 CSS files (fonts are system stacks).
Lines are in `ext/media/` unless said. Sites marked ✓ were also seen at run time (the jsdom harness logged every inline-style site it passed).

Inline `style="…"` in markup strings

- `chat.js:463` ✓ `<span class="dot" style="background:…">` in the composer's bar, when the account has no `logoSvg`
- `chat.js:524` ✓ `<span class="chk" style="color:…">` in every menu row with a colour (accounts, subagents)
- `shell/areas/ajanlar.js:71` `<html lang="tr" style="${vars}">` of the chat frame's `srcdoc`
- data, not code: `meta.account.logoSvg` is put into the bar as markup (`chat.js:463`), and each real
  `media/tools/*.svg` has `style="flex:none;line-height:1"` on its `<svg>`: refused as well (no visible loss)

`style` set with `setAttribute` (`FaustianShell.svg`, `shell/shell.js:30`, sets every attribute that way; blocked like markup)

- `shell/shell.js:66` ✓ `polyline` `stroke:var(…)`, `:73` ✓ `rect` `fill:var(…)`: Pano's four small charts lose their colours
- `shell/panels/accounts.js:64` ✓ `circle` `fill:…`, `:76` ✓ `rect` `stroke:…`: the forecast chart
- `shell/areas/projeler.js:1264`, `:1265` ✓ `g` `stroke:var(--mode-seq|--mode-par)`: the two mode drawings in Akış
- Not blocked, although they look alike: `projeler.js`'s `h(tag, {style})` (line 20) and its `.style.cssText =` lines use the CSSOM

`<style>` elements

- `shell/areas/ajanlar.js:71` all of the chat's CSS inside the `srcdoc` frame
- `shell/areas/ajanlar.js:189` `document.createElement('style')` for the preview's CSS (`pvMount`)
- `shell/areas/ajanlar.js:481` the document frame's CSS (a Markdown preview in the review page)

Inline `<script>` and scripts by URL

- `ext/extension.js:2677` `<script nonce>window.STR = …;</script>` in the chat page's HTML
- `shell/areas/ajanlar.js:73` the chat frame: the shim and each of the five scripts inline in `srcdoc`
  (`<script nonce="${NONCE}">`), where `NONCE` is `document.currentScript.nonce` (line 11)
- `shell/areas/ajanlar.js:481` `DOC_CLIP` inline in the document frame, after `p.html` (HTML made from a file an agent wrote)
- `shell/areas/ajanlar.js:173-178` `loadScript(src)`: `<script src>` for the preview's scripts and one module,
  only for `https://….vscode-(cdn|resource).` URLs, so not `'self'`

So under this policy Ajanlar's chat does not work as written: the frame is an `srcdoc` document that inherits the
page's policy, and all its CSS and JS are inline. The same holds for `shell/kod/dock.js:57-65` (Kod's dock, not part
of the shell page). The chat has to be a real document with `<link>`/`<script src>` files; if it stays a frame,
`default-src 'none'` also has no `frame-src`. I did not test how a sandboxed frame (opaque origin) matches `'self'`
in the target web view.

Images and URLs

- `shell/shell.js:37` `img.src = logoBase + tool + '.svg'`; `shell/pages/ilk-acilis.js:248` `…/shell/faustian.svg`: fine when `logoBase` is same-origin
- `shell/areas/ajanlar.js:473`, `:504` `img.src = p.data` (`data:image/…`): allowed by `data:`
- `shell/chat-skin.js:30` sets `--agent-av` to `url("data:image/svg+xml;base64,…")` through the CSSOM, used as a
  background by `chat-skin.css`; that SVG holds an `<image href="data:image/svg+xml;base64,…">` (line 22): allowed by `data:`
- `md.js:9,18,29` writes `<a href="https://…">` from the agent's text; `chat.js:552` catches the click and posts `openLink`
- `shell/clip.js:93` `document.execCommand('paste')` and the missing `window.confirm` in the editor's webviews (the
  shell asks with its own `FaustianStates.confirm`) are not CSP matters

---

## 4. Editor API and editor-only things

`acquireVsCodeApi()`: called once per page (`shell/shell.js:7`, `chat.js:3`; the editor's own throws on a second call).

| | `postMessage(msg)` | `getState()` | `setState(obj)` |
|---|---|---|---|
| `shell.js` | yes | `:212`, `:216` → `{archived: {chatId: lastMs}}` or null | `:216` |
| `chat.js` | yes | never | `:360` `{accountId, sessionId, cwd, nickname, draft}` |
| areas, panels, pages | through `FaustianShell.post / postPanel / postPage` | no | no |
| `chat-skin.js`, `chat-clip.js` | no: `window.parent.postMessage` | no | no |

Messages arrive as `window` `message` events. Nothing else of the editor's API is used.

`--vscode-*` CSS variables: 65 distinct, in `chat.css` (15), `steps.css` (5), `shared/tokens.css` (50),
`shell/chat-skin.css` (3, which it defines). `shell/shell.css`, `states.css` and every `areas/`, `panels/`, `pages/`
file use none: the shell page needs no editor variable.

- 50 are Faustian's own colours, `--vscode-faustian-<name>`, each read once in `tokens.css` with a dark fallback
  (`--bg0: var(--vscode-faustian-bg0, #08080a)`), so they may all be absent:
  `bg0 bg1 bg2 bg3 bg4 line line2 tx tx2 tx3 ember ember2 emberSoft emberInk emberOn ok wait err info aViolet aTeal aBlue
  aPink aLime aAmber top1 top2 dotIdle lineNumber synKeyword synFunction synString synComment synNumber tagWait tagRun
  chartTrack trailRead trailRun bubbleText inlineCode shadow themeDark1 themeDark2 themeDark3 themeLight1 themeLight2
  themeLight3 modeSeq modePar`
- 15 are the editor's, used by `chat.css` / `steps.css` (uses): `foreground` (13), `editor-background` (11),
  `textLink-foreground` (4), `font-family` (3), `editor-font-family` (2), and once each `descriptionForeground`,
  `menu-background`, `menu-foreground`, `menu-selectionBackground`, `menu-selectionForeground`,
  `inputValidation-warningBackground`, `inputValidation-warningBorder`, `errorForeground`, `editorWidget-background`,
  `editorWarning-foreground`.
  **No fallback**: `foreground`, `editor-background`, `textLink-foreground`, `font-family`, `descriptionForeground`.
  A plain chat page (`steps.css` + `chat.css` only) must define these five. With `tokens.css` + `chat-skin.css` on top,
  the first three are defined from the tokens and the other two are overridden (`--muted`, the body font).

Classes and other editor-only things

- `body.vscode-dark`, `body.vscode-high-contrast:not(.vscode-high-contrast-light)`: `shell/shell.css:16` only, to turn the
  one-colour logos (`grok`, `opencode`, `img.mono`) white. Without the class they stay black.
- Own classes on `body`: `dropping` (chat, a file dragged over), `na-open` (Ajanlar's new agent dialog).
- `vscode-file://vscode-app` (`shell.js:9`) and the `vscode-(cdn|resource)` URL check (`ajanlar.js:185`), as above.
- `navigator.platform` decides the key hints and the macOS clipboard keys (`shell.js:31`, `states.js:46`,
  `chat-skin.js:48`, `chat-clip.js:52`).
- CSS and DOM used widely: `color-mix()`, `:scope` in selectors, `replaceChildren`, `toggleAttribute`,
  `ResizeObserver`, `navigator.userActivation` (`clip.js:92`).
