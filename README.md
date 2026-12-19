<p align="center"><img src="assets/icon-512.png" width="160" alt="Faustian: a person kneeling before a horned robot agent"></p>

<h1 align="center">Faustian</h1>

<p align="center"><a href="https://denizgolbas.github.io/faustian/">Website</a> · <a href="https://github.com/denizgolbas/faustian/releases">Download</a></p>

An agent code editor for macOS, Linux and Windows. Claude Code, Codex, Antigravity, Grok, OpenCode and Gemini CLI share one chat screen, and every tab runs the agent you choose: Claude in one tab, Codex in the next, Gemini beside them, each with the account you pick. No terminal UI: agents run in the background and talk to the editor over the [Agent Client Protocol](https://agentclientprotocol.com).

Faustian is a rebranded build of [VSCodium](https://vscodium.com) with the Faustian extension built in, so the editor itself (files, tabs, search, git, language support) is the one you already know.

![Faustian: accounts with usage on the left, a chat with a running subagent, a diff and a permission card in the middle, the chat's preview panel on the right](docs/images/overview.png)

<sub>Faustian with sample data, in the Faustian Dark theme.</sub>

> **Status: beta.** Verified so far, on macOS (Apple Silicon): Claude Code with the default account and with a second account in its own directory; Codex (listing and reopening chats); Antigravity (a signed-in chat that writes a file). OpenCode on its free models, as a separate account (a chat that writes a file, listing and reopening it). Grok connects but has not been run signed in. Not yet verified: Gemini CLI chats and every Linux build.

## About the name

A Faustian bargain trades tomorrow for convenience today. Developers building tools for the agents that may replace them is that bargain; the icon is a person kneeling before an agent.

## What it does

- **Any agent in any tab.** Every chat tab runs the agent and account you pick for it, so Claude, Codex, Antigravity, Grok, OpenCode and Gemini can work side by side in one window, in the same project or in different ones.
- **One chat for every agent.** The same timeline, diff boxes, permission cards and composer whether the agent is Claude, Codex or Gemini.
- **Pick the account per chat.** Each account has its own directory, so several Claude, Codex or Gemini sign-ins can live side by side. Faustian never uses a tool's usual sign-in (`~/.claude`, `~/.codex`), which changes whenever you sign in to another account in the terminal; older cards that did are moved to a folder of their own and keep their earlier chats and settings through links. Only Antigravity, which has a single sign-in, uses its own.
- **Sign-in in the account's own browser window.** A sign-in page opens in a Chrome/Edge/Chromium profile kept for that account (`~/.faustian/browser/<account>`), never in your everyday browser, which would approve with whatever account is open there. Claude signs in through it directly; Codex uses its device code (copied for you). Each account's window remembers its own sign-in for next time.
- **Subagents.** Each subagent an agent launches gets its own box in the chat: its task, its tool calls while it runs, and its report.
- **Agents that talk to each other.** Set, per chat, which other open agents it may message; replies are brought back.
- **Agent names in your language.** Every agent gets a name, so you can tell them apart and they can address each other. Pick the style with *Choose Agent Names* (in the Accounts panel's `...` menu) or the `faustian.agentNames` setting: by the editor's language (the default), Turkish, English, German, Spanish, Italian, French, Japanese, mythology, or your own list (`faustian.agentNamesCustom`). Open chats keep their names; an agent can be addressed by the last word of its name.
- **Your chats on your phone, without an app.** *Faustian: Pair A Phone* shows a QR code; scan it with the phone's camera, check that both screens show the same six digits, and approve on the computer. The phone's browser then lists every chat of every Faustian window, waiting ones first, and opens each in the same chat screen as the editor, live: send messages, answer permission questions, pick the mode or model, attach a photo, stop the agent, or start a new agent with any account in any folder. On the same Wi-Fi the phone connects straight to the computer; from anywhere, through a Cloudflare tunnel (a quick one needs no account; Faustian can install `cloudflared` itself, checked against its release checksum). Everything between the phone and the computer is encrypted end to end, so the network or the tunnel sees only ciphertext. Phone access is off until you turn it on, turns itself off after 12 hours (`faustian.remote.expiryHours`), keeps the computer awake while a phone uses it, and lists paired phones under *Phone Devices*, where any can be removed. Turning on automatic approval or an automatic mode from the phone asks there first. Settings: `faustian.remote.methods` (Same Wi-Fi, quick tunnel, named tunnel at a fixed address), `faustian.remote.lanPort`, `faustian.remote.keepAwake`.
- **Accounts panel.** Plan, sign-in state and usage windows per account; add an account or start an agent with one.
- **Notes panel.** Agent instructions (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`), Claude memory, specs, skills and commands in one tree, with preview, edit and search.
- **Automatic approval per chat.** In the mode menu, *Approve Permissions Automatically* makes Faustian answer every permission request of that chat with "allow once" (never "always", which the agent would keep in its own settings). Useful where an agent's own modes still ask, such as Antigravity's Auto mode, which asks before anything it does not count as safe. A tag on the bar shows it is on; it is kept when Faustian restarts.
- **MCP servers panel.** Every agent gets its MCP servers, whatever the tool and the account: the ones set up in Claude's settings (for every project or one), in a project's `.mcp.json`, in Codex's config and in Gemini's settings are found, and more can be added in Faustian (a command or an address, with environment values or headers). Each server can be turned off or given to chosen accounts only; a tool's own servers go to that tool's accounts until others are picked, and a server a tool already reads by itself is not handed to it again. Faustian's choices are kept in `~/.faustian/mcp.json` (owner-only); keys and header values are never shown. Changes apply to chats opened afterwards. The panel can also be opened in an editor tab, with more room, from the button on its title bar (or *Open MCP Servers In A Tab* in the command palette); the two stay in step. A server that needs a sign-in is not asked for when a chat opens: the agent asks when it needs that server, and the sign-in card opens the page in that account's own browser window, so each account keeps its own sign-in. In the tab a server opens as a dialog: its accounts, and each Claude account's sign-in to it (signed in, not signed in, expired) with Sign In, Sign In Again and Sign Out. Signing in there runs in the background without a chat. Every MCP sign-in asks where its page opens: the account's own browser window, your usual browser, or nowhere, with the address copied; signing out forgets only that server's sign-in, never the account's own.
- **Previews panel.** Recent images and PDFs from the open folder, the agents' scratch directory, Downloads and Desktop.
- **Previews that follow the chat.** One preview tab sits beside the chats and shows the files produced by the agent of the chat in front: images, rendered Markdown, PDFs, spreadsheets (`.xlsx`, `.csv`), and code with colours and line numbers, the language chosen from the file's name or extension (guessed from the content when the name says nothing; Markdown code blocks are coloured too, using [highlight.js](https://highlightjs.org), bundled). Clicking a subagent in a chat shows it there too, live: its task, every tool call with its diff or output, and its report as it arrives. With several files a strip of small previews picks which one is shown; switching chats switches the previews. Only what a chat's own agent writes or points at in its reply appears. The `faustian.autoPreview` setting switches between off, documents only, and every file.
- **Links in chats.** Web addresses in a chat are links; clicking one asks whether to open it in the browser, in the preview beside the chat (where it joins that chat's list; some sites refuse to be shown inside another page) or to copy it.
- **Agents know about the preview.** Claude Code and Codex chats are told, when they open, that the user has a preview beside the chat and that a file is shown there when its full path is in the reply, so they no longer open images in another app to show them. Images and PDFs an agent reads, and documents it opens with `open`, are shown beside the chat as well.
- **Messages join the running turn.** In Claude Code and Codex chats, a message written while the agent works is added to the turn it is running, as typing during a turn does in their own apps, instead of waiting for the turn to end. A message already queued can be sent in the same way with its ↑ button. Claude Code may move a long command it is running to the background when a message arrives.
- **Refresh MCP tools.** The ↻ button in a Claude Code or Codex chat reconnects the chat's MCP servers, which makes the agent fetch their tools again: a tool added to a server after the chat started becomes usable without opening a new chat.
- **Files dropped or pasted into a chat.** Drag a file or picture onto a chat, or paste one, and its path goes into the message for the agent to read. A copy is kept in the chat's folder under `.faustian/attachments`, which git ignores, so a macOS screenshot dragged from its thumbnail before it is saved works too. The editor normally takes a dragged file over any page and opens it in a tab; Faustian's stylesheet keeps its own pages able to receive the drop. A HEIC picture (macOS saves HDR screenshots as HEIC even when they are named `.jpg`) is turned into a JPEG on macOS, since agents and the preview cannot read HEIC.
- **iOS simulators in the preview (macOS).** Booted simulators appear as cards in the preview beside the chat, or through *Show Simulator In Preview*; the picked one's screen streams live (a few frames a second, only while it is in sight). With [idb](https://fbidb.io) installed, a click on the screen is a tap, a drag a swipe, and typing goes to the simulator; without it the screen can be watched and saved as a screenshot.
- **Projects and earlier chats.** Starting an agent asks where it should work: the free area or a project folder. The folders the account already has chats in are offered, whichever program those chats were made in (the Codex app, Claude Code, Antigravity), and any earlier chat of a folder can be reopened and continued.
- **History and statistics.** The history button on the Chats panel opens a full tab. Chats: account and folder filters with counts, cards with each chat's first message, a preview with Continue. Statistics (also the chart button on Accounts): this and last week, this and last month and all time, each change compared with the same days of the period before; stacked weekly (8 weeks) and monthly (6 months) charts by account; a table per account; the chats that used the most this month. Switch between all tokens and output tokens. Get Report writes the statistics for chosen accounts and days as a PDF with charts (made with Chrome, Edge or Chromium when one is installed; otherwise the page opens in the browser to be printed) or as an Excel workbook (summary, periods, accounts, models, topics and every turn); the topic summary, the chats worked on with their first message, can be shown or left out. For Claude, token counts include subagents.
- **Back up and restore.** From the `...` menu of the Accounts or Chats panel: Back Up Faustian Data saves one zip with the token log, chat topics, account cards (names, colours), hidden accounts and your logos. Sign-ins are not included. Restore A Backup shows what it adds and merges it in: nothing present is removed or overwritten, duplicates are skipped, and the current data is saved first in `~/.faustian/backups`.
- **Earlier chats in one place.** The Chats panel under Accounts lists every account's earlier chats together, newest first and grouped by day, each in its account's colour with its folder. Search them, filter by account, open a row for its first message and what it used in Faustian, then Continue (or Continue With Another Account). `Cmd+Alt+J` (`Ctrl+Alt+J`) opens the same list as a quick search. Each agent is asked for its chats in the background and the list is kept in `~/.faustian/chats.json`.
- **Tabs come back.** Chats that were open when the editor was closed reopen with it: same account, same folder, same conversation.
- **Hand a chat to another account.** From the composer, a chat can be handed over to another account (any tool): a new chat starts in the same folder from a handover, written by the current agent or built from the transcript when that account is at its limit.
- **Faustian Dark.** A near-black theme with one ember accent, floating panels, pill tabs and frosted menus (the editor's modern layout, on by default), and SF Mono in the editor. Account cards and chats carry each tool's logo. The app also adds its own stylesheet over the editor's (`build/workbench.css`, applied by `build/patch-workbench.js`, which updates the editor's checksum of that file so it is not reported as corrupt): the icon rail joined to the side bar, a compact search box with a search icon in the title bar, a quiet title row with a hairline above each tree and panel, an ember edge on the selected file and the current line, editor tabs painted to the editor's edge, an underlined active panel tab, and rounded rows, menus and pickers. It keeps the editor's own layout and tab hit targets; colours still come from the theme.
- **What the agents changed, in the editor.** Lines an agent has just changed carry its account's colour and, after the last of them, its name and how long ago; the file gets its initials in the file tree and on its tab. A mark follows its lines as others move, disappears once someone rewrites them, and fades after an hour.
- **Reload button.** A ↻ button in the status bar reloads the window, which activates a newly installed Faustian; while agents are working it asks first, since reloading stops their turns.
- **New release notice.** Faustian tells you when a newer release is out and points you to the download for your machine; see [Updates](#install).
- **Agents at work in the status bar.** While agents work, the status bar counts them, and says when some are waiting for your permission; clicking it brings that chat forward, or lets you pick one.
- **A colour per account.** Each account's card, chats and chat tabs are shown in its own colour, so two accounts of one tool can be told apart. Change it with Colour on the card: pick, then Save.
- **Token log.** Every finished turn is written to `~/.faustian/usage/<year>-<month>.jsonl` with its account, tab, project, model and token counts (and cost, when the agent reports one). The files are only appended to; Faustian never deletes them. Each line also carries its week (ISO, `2026-W50`) and month. Each line also names the signed-in account behind the card (the provider's account id), so a card removed and added again, or two cards signed in to one account, count as one account; and each chat's title and first message are kept in `chats.jsonl`, so reports still have them after the tool's own chat files, the project folder or the account are deleted. A SQLite copy, `~/.faustian/usage/usage.db` (tables `turns`, `chats`, `cards`), is kept for queries and rebuilt from the files when it is missing. Each card also shows the tokens that account used in this Faustian over the last 5 hours and 7 days: the usage bars above it are the whole account's, including anyone else signed in to it elsewhere.
- **Editor integration.** File names in the chat open in the editor; changes open in the editor's own diff view.
- **Model, effort and mode** are chosen from the composer; messages typed while the agent works are queued.
- **English and Turkish** interface, following the editor language.

Planned: projects panel with worktrees and task lists, PDF preview inside the editor, agent-initiated messaging.

The usage shown for Claude comes from the endpoint behind Claude Code's own usage screen. It is not a documented API and may stop working.

## Screens

| Chat | Accounts | Previews |
| --- | --- | --- |
| ![A chat: a subagent box, an edit with its diff, a command with its output, a permission card and a queued message](docs/images/chat.png) | ![Account cards with plan, usage windows and actions](docs/images/accounts.png) | ![The preview panel showing a Markdown file, with the chat's other files and a simulator in a strip](docs/images/preview.png) |

![The editor after an agent's edit: the changed lines in the agent's colour with its name, and its initials on the file in the tree and on the tab](docs/images/editor.png)

## Requirements

- Node.js 22 or newer (`node` and `npm` on your PATH)
- The agent CLIs you want to use, installed and signed in: `claude`, `codex`, `agy` (Antigravity), `grok`, `opencode`, `gemini`

Google retired Gemini CLI's sign-in for individual accounts in favour of Antigravity. Antigravity keeps a single sign-in in the system keyring, so Faustian shows one Antigravity account.

OpenCode needs no sign-in to start: without one it offers its free models. It keeps one sign-in per model provider (DeepSeek, OpenRouter, Anthropic and so on), so a Faustian account for OpenCode is a set of provider sign-ins with its own chat history.

Claude and Codex need two small adapter packages; Faustian offers to install them into `~/.faustian/adapters` the first time you start one of those agents.

## Install

Download a build from [Releases](../../releases).

**macOS**

1. Unzip and move `Faustian.app` to `Applications`.
2. Builds are signed ad hoc, not with an Apple Developer ID, so macOS blocks the first launch. Clear the quarantine flag once:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Faustian.app
   ```

**Linux**

```sh
tar -xzf Faustian-<version>-linux-x64.tar.gz
cd Faustian-linux-x64
./install.sh    # installs under ~/.local/share/faustian and adds a menu entry
```

**Ubuntu App Center / Snap Store** (coming with 2.0)

```sh
sudo snap install faustian --classic
```

The snap updates itself through the Snap Store, so Faustian's own release notice is off there, and the `faustian` command is on your PATH already. It needs classic confinement because Faustian runs your own agent CLIs, shells and tools in any folder, like the `code` and `codium` snaps. See [build/linux/SNAP.md](build/linux/SNAP.md).

**Windows** (x64; an ARM build is published too, untested)

- **Installer:** run `Faustian-<version>-win32-x64-setup.exe`. It installs for your user only, with no administrator rights, into `%LOCALAPPDATA%\Programs\Faustian`, adds a Start menu entry, and puts the `faustian` command on your PATH (open a new terminal to use it). Uninstall it from *Settings → Apps*.
- **Zip:** unzip `Faustian-<version>-win32-x64.zip` anywhere and run `Faustian.exe` in the `Faustian-win32-x64` folder. *Faustian: Install 'faustian' Command* puts its `bin` folder on your PATH.
- The builds are not signed with a code-signing certificate yet, so SmartScreen shows "Windows protected your PC" the first time: click **More info**, then **Run anyway**. Windows remembers the choice for that file. If the downloaded zip is blocked, right-click it, choose *Properties* and tick **Unblock** before unzipping.
- Agents installed with npm (`codex`, `gemini`, `opencode`…) are found in `%APPDATA%\npm`, Claude's own installer in `%USERPROFILE%\.local\bin`. Faustian's data (`%USERPROFILE%\.faustian`) is made readable by you only.
- Everything works as on macOS and Linux except iOS simulators, which need a Mac; Android emulators work with the Android SDK, and Docker Desktop is found on its named pipe.

**Updates**

Faustian checks this repository's releases when it starts and every six hours. When a newer release is out, it says so once, and a download item stays in the status bar until you update. *Download* fetches the build for your machine and tells you how to put it in place: on macOS, quit Faustian, replace `Faustian.app` and clear the quarantine flag again (the dialog copies the command); on Linux, run `./install.sh` from the new archive. On Windows, *Install and Restart* downloads the new build, and once you quit puts it in place (the setup program for an installed Faustian, the new files for an unzipped one) and starts Faustian again. Settings, chats and accounts live outside the app and are kept.

The check reads GitHub's public release list and sends nothing about you. A beta or alpha hears of every newer release; a stable release hears only of stable ones. Turn it off with the `faustian.checkForUpdates` setting, or check by hand with *Faustian: Check For Updates*. Nothing is installed without your click.

## Use

Press `Cmd+Shift+J` (macOS) or `Ctrl+Shift+J` (Linux, Windows), or click **New Agent** in the status bar. Pick an account, type, send. `Enter` sends, `Shift+Enter` adds a line, `Esc` stops the agent.

Agents start in the mode the tool reports as its default. In an automatic mode the agent edits files and runs commands without asking; switch the mode in the composer to get permission cards.

## Build from source

```sh
build/build.sh darwin-arm64      # or darwin-x64, linux-x64, linux-arm64, win32-x64, win32-arm64
```

The script downloads the pinned VSCodium release (`build/VSCODIUM_VERSION`), rebrands it, bundles `extension/` and writes the package to `dist/`. macOS targets must be built on macOS (code signing). Windows targets build anywhere, but the icon inside `Faustian.exe` (rcedit), the installer (Inno Setup 6) and signing need Windows: run the script in Git Bash there. With `FAUSTIAN_WIN_CERT_PFX` (a base64 `.pfx`) and `FAUSTIAN_WIN_CERT_PASSWORD` set, the exe and the installer are Authenticode-signed; in the release workflow these come from the `WINDOWS_CERT_PFX_BASE64` and `WINDOWS_CERT_PASSWORD` secrets.

## Releases

Pushing a tag builds every target on GitHub Actions and publishes a release.

- `v0.1.0-beta.1`, `v1.0.0-rc.1`: tags with a suffix are published as pre-releases.
- `v1.0.0`: plain tags are published as stable releases.

Faustian does not update itself on macOS and Linux; install a newer release over the old one. On Windows it can put a newer release in place after you quit (see [Updates](#install)).

## Credits and license

Faustian is MIT licensed. The tool logos under `extension/media/tools` come from [Lobe Icons](https://github.com/lobehub/lobe-icons) (MIT); the logos themselves are trademarks of their owners and are used only to identify the tools. The PDF viewer uses [pdf.js](https://mozilla.github.io/pdf.js/) (Apache 2.0), bundled under `extension/media/pdfjs`. It builds on [VSCodium](https://github.com/VSCodium/vscodium) and [Code - OSS](https://github.com/microsoft/vscode) (MIT) and uses the Agent Client Protocol adapters for Claude and Codex. Faustian is not affiliated with Anthropic, OpenAI, Google or Microsoft. Extensions come from [Open VSX](https://open-vsx.org).
