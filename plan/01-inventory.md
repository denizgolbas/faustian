# 01 · Inventory: what Faustian takes from VS Code today

## Summary

1. Faustian v2 leans on VS Code far less than its size suggests: only 34 of the extension's 142 source files import `vscode` (13,560 of 38,615 lines), there are zero npm dependencies, and git is already driven through the `git` command line, not the editor's git extension.
2. About 1,000 `vscode.*` references exist, but 36% are message boxes, pickers and progress notices, and most of the rest is plumbing (commands, webview hosting, settings, URIs). The whole UI is already HTML in webviews with its own design tokens.
3. The hard things v3 must rebuild are few and known: a host for the web UI, a code editor with a diff view, a file tree, a terminal, an embedded browser view with an automation channel, and a JavaScript runtime for the 25,000 lines that do not touch `vscode` (agents, hub, MCP, jobs, Docker, devices).
4. Whole areas of VS Code are unused by Faustian's own code and can be dropped on day one: debug, notebooks, tasks, SCM view, testing, the extension marketplace, remote/tunnels, settings sync, the search view, Copilot/chat.
5. **Recommendation:** treat v3 as "the shell becomes the app". Day one is the shell, chats, accounts, preview with browser, a read-mostly code view with diff, a file tree and a login terminal. A full code editor (language servers, multi-cursor, extensions) is the one large item and should be scheduled after day one, not before it.

The counts below come from a script run over `extension/` (tests, `media/` and `node_modules` excluded). The raw output is in `/tmp/v3-bench/01-inventory/api-counts.txt` and `api-files.txt`. The pattern is `vscode.<a>.<b>`, so a use through a renamed variable is missed; treat the numbers as close, not exact.

## 1. How v2 is put together

| Layer | Where | Size | What it is |
|---|---|---|---|
| Base editor | prebuilt VSCodium 1.143.17232 (`build/VSCODIUM_VERSION`) | not ours | Electron, workbench, Monaco, terminal, extension host, built-in extensions |
| Build patches | `build/*.js`, `build/workbench.css`, `build/frame/` | 233 lines of patch scripts, 173 + 304 lines of CSS, 933 lines of injected JS | Rebrand, restyle, top bar, browser bridge |
| Extension, editor side | 34 files that `require('vscode')` | 13,560 lines | Glue between Faustian's logic and the workbench |
| Extension, no `vscode` | 108 files | about 25,000 lines | Agents, sessions, hub, MCP, jobs, Docker, devices, CLI, usage |
| Web UI | `extension/media/` | 15,472 lines of JS and CSS, plus pdf.js (1.7 MB) and highlight.js (160 KB) | Every Faustian screen |
| Tests | `extension/test/` | 66 files, 13,565 lines | Run with plain Node (`node test/run.js`); 12 files mention `vscode` |
| Packaging | `build/macos`, `build/windows`, `build/linux`, `snap/` | scripts | Sign, notarize, MSIX, snap, installer |

Build method (`build/build.sh`): download a VSCodium release, copy the extension into `extensions/faustian`, run five patch scripts, rename the app and its helpers, sign. Faustian does not compile VS Code.

## 2. The `vscode.*` APIs the extension calls

1,006 references in total: `window` 446, types and enums 261, `commands` 158, `workspace` 73, `env` 46, command ids 19, `languages` 1, `extensions` 1, `comments` 1.

Files with the most references: `extension.js` 204, `shell/kod.js` 71, `workitems/window.js` 70, `machinesui.js` 69, `jobs/window.js` 65, `devicesui.js` 48, `dockerui.js` 44, `shell/window.js` 41, `updates.js` 29. The other 25 files have 18 or fewer each.

### 2.1 Messages, pickers, progress (359 references)

| API | Count | Main files |
|---|---|---|
| `window.showWarningMessage` | 110 | `extension.js`, `machinesui.js`, `jobs/window.js`, `dockerui.js` |
| `window.showInformationMessage` | 80 | same |
| `window.showErrorMessage` | 36 | same |
| `window.showQuickPick` | 53 | `extension.js`, `machinesui.js`, `devicesui.js` |
| `window.showInputBox` | 29 | `extension.js`, `workitems/window.js` |
| `window.createQuickPick` | 2 | `extension.js` |
| `window.setStatusBarMessage` | 25 | several |
| `window.withProgress` | 14 | `extension.js` 5, `devicesui.js` 3, `dockerui.js` 3, `machinesui.js` 2, `updates.js` 1 |
| `window.showOpenDialog` / `showSaveDialog` | 7 / 3 | `extension.js`, `shell/areas/ajanlar.js`, `jobs/window.js`, `dockerui.js` |

Replace with: one notice/confirm/pick/prompt component in the shell, and the operating system's file dialogs. The shell already has its own notices (`shell/notices.js`) and command bar (`shell/panels/command.js`). **Must-have. Small (1–2 weeks) but touches about 360 call sites.**

### 2.2 Commands and menus (158 references, 123 contributed commands)

| API | Count |
|---|---|
| `commands.registerCommand` | 96 |
| `commands.executeCommand` | 62 |

The manifest (`extension/package.json`) contributes 123 commands, 4 keybindings, and 160 menu entries (`view/title` 41, `view/item/context` 54, `commandPalette` 52, `editor/title` 6, `editor/context` 1, comment menus 6). Five context keys drive `when` clauses: `faustian.shellOn`, `faustian.area`, `faustian.kodBranch`, `faustian.kodFilter`, `faustian.workFilter`.

Built-in commands the extension runs: `setContext` 11, `vscode.open` 6, `vscode.diff` 4, `revealFileInOS` 4, `vscode.openWith` 2, and once each: `vscode.openFolder`, `revealInExplorer`, `workbench.view.explorer`, `workbench.extensions.installExtension`, `workbench.action.reloadWindow`, `workbench.action.quit`, `workbench.action.pinEditor`, `workbench.action.openSettings`, `workbench.action.openEditorAtIndex`, `workbench.action.focusCommentOnCurrentLine`, `workbench.action.focusActiveEditorGroup`, `notifications.showList`, `markdown.showPreview`, `git.openChange`, `files.openTimeline`.

Replace with: a small command registry with ids, titles, a key map and a palette. **Must-have. Small (1 week).** Menus contributed to tree views go away with the tree views.

### 2.3 Webviews (the UI host)

| API | Count | Files |
|---|---|---|
| `window.createWebviewPanel` | 11 | `extension.js`, `history.js`, `jobs/window.js`, `machinesui.js` 2, `mcp-server/clients.js`, `preview.js`, `remote/client.js`, `shell/window.js`, `sidebar.js`, `workitems/page.js` |
| `window.registerWebviewViewProvider` | 9 | `extension.js` 4, `shell/kod.js` 3, `dockerui.js`, `resourcesui.js` |
| `window.registerWebviewPanelSerializer` | 2 | `extension.js`, `shell/window.js` |
| `window.registerCustomEditorProvider` | 2 | `viewers.js` (PDF, tables) |
| helpers: `postMessage` 44, `cspSource` 29, `asWebviewUri` 16, `onDidReceiveMessage` 16, `enableScripts` 16, `localResourceRoots` 11, `retainContextWhenHidden` 6 | | |

17 files under `media/` call `acquireVsCodeApi`. The pages use 82 different `--vscode-*` CSS variables, 275 times; the shell has its own tokens in `media/shared/tokens.css`.

What it is used for: every Faustian screen. Chats run in sandboxed iframes inside the shell page (`shell/window.js`, `shell/areas/ajanlar.js`).

Replace with: the v3 window itself. The message passing (`postMessage` in both directions, checked against a schema) can stay as the contract between UI and core. **Must-have. Size depends on topic 03 (UI stack): if the UI stays web, 2–3 weeks to rehost; if it is rewritten natively, all 15,000 lines of UI are redone.**

### 2.4 Tree views, status bar, decorations

| API | Count | Files |
|---|---|---|
| `window.createTreeView` / `registerTreeDataProvider` | 6 / 2 | `shell/kod.js` 3, `workitems/window.js` 2, `machinesui.js`, `jobs/window.js`, `extension.js` |
| `TreeItem` + collapsible states | 14 + 19 | `shell/kod.js`, `workitems/window.js`, `jobs/window.js`, `notes.js`, `computerstree.js` |
| `ThemeIcon` / `ThemeColor` | 21 / 11 | several (codicons and theme colours) |
| `window.createStatusBarItem` | 8 | `extension.js` 3, `devicesui.js` 2, `remote/client.js`, `resourcesui.js`, `updates.js` |
| `window.registerFileDecorationProvider` | 1 | `agentmarks.js` |
| `DataTransferItem` (drag and drop in a tree) | 1 | `workitems/window.js` |

Native trees today: jobs, notes, work items, review, computers, and Kod's files, branch and simulators. The shell already draws Projeler, İşler and computers itself (`media/shell/areas/`, `media/shell/panels/computers.js`), so most of these are the old interface.

Replace with: the shell's own lists. **File tree for Kod: must-have, medium (2–3 weeks with virtual scrolling, watcher, rename/delete, agent badges). Other trees: drop (already redrawn in the shell). Status bar items: move into the top bar.**

### 2.5 Text editor and documents

| API | Count | Files | Used for |
|---|---|---|---|
| `window.showTextDocument` | 13 | `devicesui.js` 4, `workitems/page.js` 3, `extension.js` 2, others | Open a file at a line |
| `vscode.open` / `vscode.openWith` | 9 / 2 | `extension.js`, `jobs/window.js`, `shell/kod.js` | Open a file or a viewer |
| `vscode.diff` | 4 | `extension.js`, `machinesui.js`, `shell/kod.js`, `workitems/page.js` | Show what an agent or a branch changed |
| `workspace.registerTextDocumentContentProvider` | 3 | `extension.js`, `machinesui.js`, `workitems/page.js` | Read-only "before" side of a diff, remote files |
| `workspace.openTextDocument` | 4 | several | Load text |
| `window.createTextEditorDecorationType` + `Range`, `OverviewRulerLane` | 2 + 8 | `agentmarks.js` | Colour the lines an agent changed, with its name |
| `comments.createCommentController` | 1 | `shell/kod.js:203` | "Ask the agent" inline box on selected lines |
| `languages.registerCodeActionsProvider` | 1 | `shell/kod.js:210` | Ask / Fix / Write test / Explain on a selection |
| `window.activeTextEditor`, `visibleTextEditors`, change events | 7 | `shell/kod.js`, `agentmarks.js` | Know the file and selection in front |
| `workspace.onDidChangeTextDocument` | 1 | `agentmarks.js` | Drop a mark when lines are rewritten |

So Faustian asks six things of the editor: open file at line, show a two-sided diff, give the selection, decorate lines, show an inline box at a line, offer actions on a selection. Everything else Monaco does (typing, syntax colours, find, multi-cursor, folding, minimap, language features) is used by the person, not by Faustian's code.

**Must-have. See §3.1 for size.**

### 2.6 Tabs and layout

| API | Count | Files |
|---|---|---|
| `window.tabGroups.*` | 14 | `extension.js`, `shell/window.js`, `shell/kod.js` |
| `TabInputWebview` / `TabInputText` / `TabInputTextDiff` | 3 / 2 / 1 | same |
| `ViewColumn.*` | 24 | many (Active 11, Beside 9, One 4) |

Used to keep the shell tab first and pinned, find the chat in front, open the preview beside a chat, and close stray tabs. In v3 Faustian owns the layout, so this code disappears. **Drop the API; the behaviour (chat beside preview, tabs in Kod) is must-have and part of the UI work.**

### 2.7 Workspace, settings, storage

| API | Count | Notes |
|---|---|---|
| `workspace.getConfiguration` | 32 | 52 settings under `faustian.*` in the manifest |
| `workspace.onDidChangeConfiguration` | 9 | |
| `ConfigurationTarget.Global` | 6 | writes from the shell's settings panel |
| `workspace.workspaceFolders` / `onDidChangeWorkspaceFolders` / `name` | 13 / 4 / 1 | the project folder |
| `workspace.findFiles` | 2 | `shell/panels/command.js:94`: file names for the command bar, capped at 4,000 |
| `workspace.createFileSystemWatcher` | 1 | `shell/kod.js:226` |
| `workspace.fs.delete` | 1 | `extension.js` |
| `context.globalState` / `workspaceState` / `secrets` / `globalStorageUri` | 12 / 2 / 3 / 4 | chats, cards, lists; the Cloudflare tunnel token is the only secret (`remote/client.js:161`) |

Replace with: one settings file with a schema and change events, a key-value store, the OS keychain for the one secret, a file watcher. Much state already lives in `~/.faustian/` outside the editor. **Must-have. Small (1–2 weeks).**

### 2.8 Environment and the rest

| API | Count | Replace with |
|---|---|---|
| `Uri.file` / `joinPath` / `parse` / `from` | 43 / 27 / 11 / 4 | plain paths and URLs |
| `env.clipboard.writeText` | 21 | OS clipboard |
| `env.openExternal` | 13 | OS open |
| `env.language` | 5 | OS locale + a setting |
| `env.appRoot` | 6 | the app's own install path (`updates.js`, `cli/install.js`) |
| `EventEmitter` | 10 | any event class |
| `window.createTerminal` | 4 | see §3.2 |
| `window.state.focused` / `onDidChangeWindowState` | 4 / 1 | window focus event |
| `extensions.getExtension('vscode.git')` | 1 | `shell/kod.js:628`, only to open a change; drop |
| `MarkdownString` | 2 | tooltips; drop |

Not used at all: `vscode.debug`, `notebooks`, `tasks`, `scm`, `tests`, `authentication`, `l10n`, `lm`, `chat`, `registerUriHandler`, language server client, any proposed API.

## 3. VS Code features, one by one

Sizes are rough, for one experienced engineer, and assume the UI stays HTML. "Rebuild" means reach what Faustian uses today, not match VS Code.

### 3.1 The editor (Monaco)

- **Used for:** the Kod area: read and edit project files, see an agent's changes as coloured lines (`agentmarks.js`), two-sided diff (`vscode.diff`), ask the agent about a selection (`shell/kod.js`). Chats do not use Monaco; they colour code with highlight.js (`media/hljs`).
- **Faustian also sets** 12 `editor.*` defaults (font, line height, minimap, guides) in `configurationDefaults`.
- **Verdict:** must-have as a code view with diff, selection and line decorations. Full editing parity with VS Code (language servers, completions, refactoring, multi-cursor, extensions' language support) is nice-to-have on day one: the product's users direct agents and review their work more than they type code.
- **Size:** embedding an existing editor component: 3–6 weeks for view, edit, diff, decorations, inline box. Writing an editor core from scratch: many months; this is topic 04's decision.

### 3.2 Terminal

- **Used for:** only four calls. Two run an agent's login flow in a visible terminal with the account's environment (`extension.js:1571`, `1590`); two belong to Docker (`dockerui.js:355` for `docker context`, `dockerui.js:489` for a shell inside a container). Agents themselves do **not** run in a terminal: they are child processes speaking ACP over stdio (`acp.js`, `session.js`).
- **Faustian also sets** 3 `terminal.integrated.*` defaults, and people use the panel terminal in Kod.
- **Verdict:** must-have, but small in scope: a pty plus a terminal widget that can run a login command and a container shell. A general terminal panel with tabs, splits, shell integration and links is nice-to-have.
- **Size:** 2–4 weeks with an existing terminal emulator and pty library; shell integration and polish are extra.

### 3.3 Extension host and extension APIs

- **Used for:** running Faustian itself. The base editor's extension host gives the extension Node, the `vscode` API and activation. The usage database uses the runtime's built-in `node:sqlite` when it is there (`usagedb.js:40`, with a fallback when it is not).
- **Hidden dependency:** the editor's binary doubles as Faustian's Node runtime. With `ELECTRON_RUN_AS_NODE=1` it runs the MCP server (`mcp-server/server.js`, `mcp-server/window.js:96`), the hub (`cli/machines.js:30`), the CLI (`cli/faustian.js`, `cli/launch.js`) and device shims (`devicesui.js:75`). v3 needs its own answer: ship a runtime, or port these 25,000 lines to the chosen language.
- **Other extensions:** the Docker view offers to install two container extensions from Open VSX (`dockerui.js:537–543`, the only `workbench.extensions.installExtension` call), and the shell imports a person's VS Code settings and keybindings (`shell/vscode-import.js`), but not extensions. Third-party VS Code extensions (language packs, themes, linters) work today because the base is VS Code.
- **Verdict:** the host for Faustian's own code is must-have. Running third-party VS Code extensions is the biggest single thing lost by leaving; apart from that Docker offer, this inventory finds no Faustian code that depends on it. Topic 06 decides.
- **Size:** none if dropped; very large if VS Code API compatibility is wanted.

### 3.4 Webviews

Covered in §2.3. All screens: the shell (`media/shell/`, Pano, Ajanlar, Projeler, İşler, panels), chat (`media/chat.js`), preview (`media/previewview.js`), history, work items, Docker, machines, resources, PDF and table viewers. **Must-have; this is the product.** The phone page in `media/remote/` is served by the hub and does not depend on VS Code.

### 3.5 SCM and git

- **Used for:** the built-in git extension is touched once (`git.openChange`, `shell/kod.js:628–634`) and the timeline once (`files.openTimeline`). All real git work goes through the `git` command: `workitems/git.js` (branches, worktrees, diff, log, status), `shell/kod.js:134` (merge base, numstat), `shell/notes.js:72`, `shell/areas/projeler.js:464`.
- **Verdict:** VS Code's Source Control view (stage, commit, push, merge editor, blame): nice-to-have, since agents commit and Projeler shows review. File history: nice-to-have (a `git log` list). The git extension: drop.
- **Size:** nothing for day one; a basic changes/commit panel is 2–3 weeks later.

### 3.6 Search

- **Used for:** `workspace.findFiles` for file names in the command bar (`shell/panels/command.js:92–94`). Faustian's code never calls text search; people use the built-in search view by hand in Kod.
- **Verdict:** file-name search: must-have (a walk that respects ignore rules). Find in the open file: must-have, comes with the editor component. Project-wide text search: nice-to-have, and cheap by running ripgrep.
- **Size:** file names 2–3 days; project search panel 1–2 weeks.

### 3.7 Settings

- **Used for:** 52 `faustian.*` settings read through `getConfiguration` (32 calls), 23 defaults forced on the base editor, the shell's own settings panel (`shell/panels/settings.js`), and import from VS Code (`shell/vscode-import.js`).
- **Verdict:** a settings store with schema: must-have. VS Code's settings editor UI and settings sync: drop (the shell has its own panel).
- **Size:** 1 week.

### 3.8 Keybindings

- **Used for:** 4 bindings in the manifest (new chat, search chats, command bar, with `when` clauses on `faustian.area` and editor/terminal focus). The rest is VS Code's default key map, which people use in Kod and which `vscode-import.js` can import.
- **Verdict:** a key map with contexts: must-have. A keybindings editor and chords: nice-to-have. VS Code keybindings import: nice-to-have, only meaningful if editor commands keep VS Code's names.
- **Size:** 1 week for the map; editor shortcuts come with the editor component.

### 3.9 Themes

- **Used for:** two colour themes (`extension/themes/faustian-dark.json`, `faustian-light.json`), 55 contributed colours, 82 `--vscode-*` variables in the web UI, codicons through `ThemeIcon` (21), and CSS over the workbench (`build/workbench.css`, `build/frame/faustian-frame.css`, which restyle the title bar, editor part, panel, side bar and lists).
- **Verdict:** light and dark with Faustian's tokens: must-have. Third-party VS Code themes and icon themes: drop. Syntax colours need one token theme per mode for the editor and for chat code blocks.
- **Size:** 1 week to move the `--vscode-*` variables onto `tokens.css`; the workbench CSS is deleted, not ported.

### 3.10 i18n

- **Used for:** two places. Manifest strings through `package.nls.json` and `package.nls.tr.json` (239 keys), and Faustian's own tables in `i18n.js` (415 lines, English and Turkish), `i18n-browser.js`, `i18n-machines.js`, chosen by `vscode.env.language` (5 reads). `build/patch-strings.js` replaces the base editor's name in its string files. VS Code's own interface language comes from language packs.
- **Verdict:** Faustian's own string tables: must-have and already independent. Language packs for the workbench: drop (there is no workbench).
- **Size:** days: read the OS locale, fold the 239 manifest strings into the tables.

### 3.11 File explorer

- **Used for:** Kod has its own tree (`faustian.kodFiles` in `shell/kod.js`: all files, or only files the agents changed, with per-agent branch changes) backed by one watcher. The built-in Explorer is reached through `workbench.view.explorer`, `revealInExplorer` (once each) and `revealFileInOS` (4). `agentmarks.js` puts agent initials on files through a file decoration provider.
- **Verdict:** must-have for Kod. Day one: tree, open, reveal in OS, agent badges, changed-only filter. Create/rename/delete/drag: soon after.
- **Size:** 2–3 weeks.

### 3.12 Diff view

- **Used for:** `vscode.diff` in four places: an agent's change to a file from the chat (`extension.js`), a file on another computer (`machinesui.js`), a branch against its base (`workitems/page.js`, `shell/kod.js`). The "before" side comes from text content providers (3).
- **Verdict:** must-have. Reviewing what agents did is the core job of the product.
- **Size:** part of the editor component if it has a diff mode; otherwise 2–4 weeks for side-by-side and inline with a line-diff library.

### 3.13 Notebooks

Not used anywhere in the extension. **Drop.** A read-only `.ipynb` viewer could join the PDF and table viewers later (1 week).

### 3.14 Debug

Not used anywhere in the extension. **Drop.**

### 3.15 The integrated browser patches

- **What they are:** `build/patch-browser.js` (75 lines) finds VS Code's browser service in the minified workbench script and puts it on a private global; `build/frame/faustian-browser.js` (458 lines) runs in the workbench page and lays one Electron `WebContentsView` per preview card over the preview webview.
- **Used for:** the preview's browser cards (`previewbrowser.js`, `preview.js`): real pages with sign-ins, localhost, sites that refuse frames. Agents get their own pages in an in-memory session and drive them (read, click, type, screenshot) through VS Code's Playwright service (`agentbrowser.js`, `link/browser.js`). The overlay hides itself under menus and dialogs.
- **Verdict:** must-have, and one of the costliest items, because v3 loses both the embedded Chromium view and the ready automation service.
- **Size:** 4–8 weeks: native web views positioned inside the UI, separate sessions for user and agent, an automation channel (DevTools protocol or the platform's own), screenshots, popups, zoom, permission rules. The choice of UI stack (topic 03) changes this number more than any other.

### 3.16 The other build patches

| Patch | What it does | In v3 |
|---|---|---|
| `patch-product.js` (36 lines) | Name, data folder, bundle id, URL protocol, Windows ids; removes the update feed | Becomes plain app metadata. Keep the same ids so installs upgrade in place |
| `patch-workbench.js` (50) + `workbench.css` (173) | Appends CSS to the workbench, fixes checksums, hides VS Code's "install command in PATH" | Deleted |
| `patch-frame.js` (53) + `frame/faustian-frame.js` (475) + `.css` (304) | Draws the top bar in the title bar, sets its height to 52 px by rewriting a minified constant, talks to the shell webview | Deleted; the top bar is ordinary UI |
| `patch-strings.js` (19) | Replaces "VSCodium" in interface strings | Deleted |
| `build.sh` (138) | Rebrand, helper renames, icons, CLI launcher | Replaced by a real build |
| `build/macos`, `build/windows`, `build/linux`, `snap/` | Sign, notarize, MSIX, installer, snap | Still needed in another form (topic 08) |

All of these exist to bend an app Faustian does not build. Leaving VS Code removes the fragile regex patches on minified code, which stop the build whenever upstream changes.

### 3.17 Things that come for free today and are easy to forget

| Feature | Where it shows | Verdict |
|---|---|---|
| Window, native menus, title bar controls, multi-window, window state restore | Electron via VS Code; `vscode.openFolder`, `reloadWindow`, `quit` | Must-have |
| Bundled Node runtime | §3.3 | Must-have (or port) |
| Auto-update plumbing | Faustian already has its own (`updates.js`, `macupdate.js`, `winupdate.js`, stores) | Must-have, mostly ours already |
| Crash-safe hot exit, file encoding detection, large-file handling, autosave | Workbench | Must-have for editing, nice-to-have for view-only |
| Markdown preview | `markdown.showPreview`, once | Nice-to-have; the shell has its own Markdown (`media/md.js`) |
| PDF and table viewers | `viewers.js` as custom editors, pdf.js | Must-have; already ours, only the host changes |
| Image preview | Built-in | Must-have (trivial in a web UI) |
| Walkthrough (first run) | 1 walkthrough, 5 steps in the manifest; the shell has `ilk-acilis` | Drop the VS Code one |
| Accessibility (screen reader support in editor and lists) | Workbench | Must-have over time; large and easy to underestimate |
| Input methods, right-to-left, font fallback, ligatures | Chromium + Monaco | Free if the UI stays web; a major cost if not |
| Workspace trust, remote SSH/containers/tunnels, settings sync, telemetry, marketplace, tasks, testing, timeline, outline, problems, output panel | Workbench | Drop |
| `faustian://` URL protocol, `faustian` command | `patch-product.js`, `cli/` | Must-have, small |

## 4. What does not depend on VS Code

These parts need a runtime and a few host services, nothing else:

- Agents and sessions: `core/agents.js`, `acp.js`, `session.js` (1,117 lines), `accountgroups.js`, `usage.js`, `usagedb.js`, `tokenlog.js`, `sleep.js`, `backup.js`.
- Hub and phone link: `remote/` (16 files, 5,561 lines). Only `remote/client.js` and `machines-window.js` touch `vscode`.
- MCP: `mcp-server/` and `link/` (10 files, about 1,900 lines).
- Jobs: `jobs/` (12 files, 3,171 lines); only `jobs/window.js` touches `vscode`.
- Docker: `docker/` (10 files, 1,863 lines); the UI glue is `dockerui.js`.
- Devices: `devices/` (13 files, 2,780 lines); the UI glue is `devicesui.js`.
- Work items: `workitems/` (8 files, 2,841 lines); `window.js` and `page.js` touch `vscode`.
- CLI: `cli/` (1,372 lines).
- The phone app in `mobile/` talks to the hub and is not affected.

Their tests already run without an editor (`node test/run.js` with `test/fakes.js`).

## 5. Rough size, added up

Assuming the UI stays HTML and an existing editor component and terminal emulator are embedded:

| Piece | Weeks |
|---|---|
| App window, menus, layout, tabs, state restore | 3–4 |
| Rehost the web UI and message bridge | 2–3 |
| Notices, pickers, prompts, progress, file dialogs | 1–2 |
| Commands, key map, palette | 1–2 |
| Settings, storage, secret, watcher | 1–2 |
| Code view with edit, diff, decorations, inline ask box | 3–6 |
| File tree | 2–3 |
| Terminal (login, container shell) | 2–4 |
| Embedded browser with agent automation | 4–8 |
| Rewire the 34 `vscode` files (13,560 lines) to the new host | 4–6 |
| Themes and token cleanup, i18n | 1–2 |
| **Total to day-one level** | **24–42 weeks for one person** |

Not in this total: porting the 25,000 host-independent lines to another language (if topic 02 chooses that), packaging and stores (topic 08), a from-scratch editor core, language servers, VS Code extension compatibility, accessibility work.

## 6. Minimum feature set for day one

Day one means a v2 user can switch without losing what they do every day.

1. **Window and shell:** one window per project, top bar with the five areas (Pano, Ajanlar, Projeler, İşler, Kod), command bar, bell, light and dark.
2. **Agents:** every agent v2 runs, one per tab, with accounts, account groups, usage, permission prompts, history, sleep and wake. Same data in `~/.faustian/`, so chats and accounts carry over.
3. **Login terminal:** a terminal good enough to run an agent's sign-in and a container shell.
4. **Preview:** files an agent produced (HTML, Markdown, images, PDF, tables) and browser cards, including an agent's own pages with read/click/type.
5. **Kod, reduced:** file tree with changed-only filter, open and edit a file with syntax colours and find, two-sided diff, agent line marks, "ask the agent" on a selection, file-name search.
6. **Projects and jobs:** Projeler with work items, branches, worktrees and review; İşler with scheduled jobs.
7. **Hub:** phone pairing and access, other computers, MCP tools for agents, the `faustian` command.
8. **Docker and simulators:** as today, if they are in v2's daily use (see open question 4).
9. **Settings and languages:** the 52 `faustian.*` settings, English and Turkish.
10. **Install and update:** macOS (arm64, x64), Windows (Store MSIX, x64, arm64), Linux, updating in place over v2 with the same app ids.

Left for after day one: language servers and completions, project-wide text search panel, source control panel, general terminal panel with splits, keybindings editor, third-party extensions and themes, notebooks, debug.

## 7. Open questions for the owner

1. **How much code editing must day one have?** View, light editing and diff (weeks), or parity with what people do in VS Code today, including language servers and completions (months)?
2. **Do third-party VS Code extensions matter to users?** Nothing in Faustian's code needs them, but users may rely on language packs, themes or linters in Kod. Is there usage data?
3. **Keep the old interface or only the shell?** In v2 the shell is still off by default (`faustian.shell.enabled` is `false` in `extension/package.json`), so the interface most users see is the older one: activity bar containers, native trees, status bar items. This plan assumes the shell is finished and becomes the only interface. Can v3 carry only the shell? That removes most tree, menu and status bar work.
4. **Are Docker and the simulators day-one features**, or can they follow in a later release?
5. **Is the embedded browser with agent control a day-one must?** It is the costliest single item after the editor.
6. **May v3 keep a JavaScript runtime for the existing 25,000 host-independent lines**, or must everything move to the new language? This changes the total more than any UI choice.
7. **Should v3 keep VS Code's keybinding and settings names in Kod**, so that the existing import (`shell/vscode-import.js`) still makes sense?
8. **Can v3 install over v2** (same bundle id, Store identity, `~/.faustian/` data), or does it ship beside it for a while?

## Sources

Today's Faustian (read in the v2 repository, commit `08c8b84`): `extension/package.json`, `extension/extension.js`, `extension/shell/kod.js`, `extension/shell/window.js`, `extension/shell/panels/command.js`, `extension/shell/vscode-import.js`, `extension/agentmarks.js`, `extension/viewers.js`, `extension/sidebar.js`, `extension/preview.js`, `extension/previewbrowser.js`, `extension/agentbrowser.js`, `extension/acp.js`, `extension/session.js`, `extension/i18n.js`, `extension/updates.js`, `extension/macupdate.js`, `extension/dockerui.js`, `extension/devicesui.js`, `extension/usagedb.js`, `extension/workitems/git.js`, `extension/mcp-server/window.js`, `extension/cli/`, `build/build.sh`, `build/patch-*.js`, `build/workbench.css`, `build/frame/`.

External references:

- VS Code extension API reference: https://code.visualstudio.com/api/references/vscode-api
- VS Code built-in commands (`vscode.open`, `vscode.diff`, `setContext`): https://code.visualstudio.com/api/references/commands
- VS Code contribution points (commands, menus, views, custom editors): https://code.visualstudio.com/api/references/contribution-points
- VSCodium releases, the base that `build/build.sh` downloads: https://github.com/VSCodium/vscodium/releases
- Electron `WebContentsView`, which the browser cards are built on: https://www.electronjs.org/docs/latest/api/web-contents-view
- Node `node:sqlite`, used by `usagedb.js`: https://nodejs.org/api/sqlite.html
