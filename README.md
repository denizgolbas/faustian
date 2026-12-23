<p align="center"><img src="assets/icon-512.png" width="160" alt="Faustian: a person kneeling before a horned robot agent"></p>

<h1 align="center">Faustian</h1>

<p align="center"><b>One editor for every coding agent.</b></p>

<p align="center"><a href="https://denizgolbas.github.io/faustian/">Website</a> · <a href="https://github.com/denizgolbas/faustian/releases">Download</a> · <a href="docs/features.md">All features</a></p>

Run Claude Code, Codex, Gemini, OpenCode, DeepSeek, Antigravity and Grok side by side, one agent per tab, each with the account you pick. Faustian is [VSCodium](https://vscodium.com) with an agent workspace built in, so the editor itself is the one you already know.

![Faustian: accounts on the left, a chat with a diff and a permission card in the middle, the chat's previews on the right](docs/images/overview.png)

## Features

- **A window built for agents.** Faustian opens in its new window: Pano shows what runs, what waits for you and how much each account has left, and Ajanlar, Projeler, İşler and Kod hold the chats, projects, jobs and editor. Its screens are in Turkish for now; turn off *Yeni Faustian penceresi* in Ayarlar (or `faustian.shell.enabled`) for the classic window.
- **Any agent, any tab.** One chat screen for every agent: the same diffs, permission cards and composer, whatever the tool.
- **Many accounts.** Several Claude, Codex or Gemini sign-ins side by side, with plan and usage on each card.
- **Previews beside the chat.** Images, PDFs, Markdown, spreadsheets and code the agent writes or points at.
- **Your phone.** Pair once with a QR code, over the same Wi-Fi or a Cloudflare tunnel (pick the way, or let Faustian use any that is up), then follow chats, answer permissions, see previews and start agents from anywhere. End-to-end encrypted, no app needed.
- **A `faustian` command.** List, read, follow and steer your chats from any terminal or script.
- **Agents that work together.** A built-in MCP server lets agents message and start each other, and create projects of their own (you are told, and can delete them). Agents on the same work (one folder or project, or started one by the other) do this without asking you, behind a guard against loops. Outside MCP clients connect with `faustian-mcp`.
- **Jobs.** Give an agent a task once, then run it when you like or on a schedule, even with Faustian closed. An allowlist and limits keep unattended runs in check, and each ended run reads as a page: its account, turns, tokens and permission decisions.
- **Across your computers.** Pair two computers, then follow, steer and start agents on one from the other, end-to-end encrypted.
- **Projects.** Break work into a tree of items. Start each in its own worktree with an agent, review it, and watch the progress roll up. An item's chat closes by itself once its agent has finished; *Open Chat* continues it.
- **Simulators.** Run iOS and Android apps from Xcode, Expo, React Native or Gradle, and watch and tap the screen in the preview.
- **Docker and memory.** Compose projects, logs and containers in one view, and a RAM gauge that shows which agent, container or simulator is using memory.
- **History and statistics.** Every earlier chat in one list, and token use per account with PDF and Excel reports.

Details for each are in [docs/features.md](docs/features.md).

## Install

Download the build for your machine from [Releases](../../releases).

**macOS:** unzip and move `Faustian.app` to Applications. The app is signed and notarized by Apple, so it opens with a double-click.

**Linux:** unpack the archive and run `./install.sh`. A snap for the Ubuntu App Center is coming (`sudo snap install faustian --classic`).

**Windows:** run `Faustian-<version>-win32-x64-setup.exe`. It installs for your user, with no administrator rights, and puts the `faustian` command on your PATH. A zip is published too. The builds are not code-signed yet, so the first launch shows "Windows protected your PC": click **More info**, then **Run anyway**. Everything works as on macOS and Linux except iOS simulators.

Faustian tells you when a new release is out. Settings, chats and accounts are kept when you update.

**Requirements:** macOS, Linux or Windows; Node.js 22 or newer, and the agent CLIs you want to use (`claude`, `codex`, `gemini`, `opencode`, `agy`, `grok`), installed and signed in. DeepSeek runs on `opencode` with a DeepSeek API key.

## Quick start

1. Click **Yeni ajan** in the new window (**New Agent** in the classic window's status bar), or press `Cmd+Shift+J` (`Ctrl+Shift+J` on Linux and Windows).
2. Pick an account and a folder, type, and send.
3. To use your phone: click the phone in the new window's top bar (or run **Faustian: Pair A Phone**) and scan the QR code.

From a terminal, after **Faustian: Install 'faustian' Command**:

```sh
faustian chats            # every open chat and its state
faustian follow Recep     # watch a chat live
faustian send Recep "run the tests"
faustian allow Recep      # answer its permission card
```

`faustian help` lists every command.

## Build from source

```sh
build/build.sh darwin-arm64      # or darwin-x64, linux-x64, linux-arm64, win32-x64, win32-arm64
```

The script downloads the pinned VSCodium release, rebrands it, bundles `extension/`, and writes the package to `dist/`. Windows packages need Windows (Git Bash) for the exe icon and the installer. Pushing a `v*` tag builds every target and publishes a release; tags with a suffix (`v2.0.0-beta.1`) are pre-releases.

## About the name

A Faustian bargain trades tomorrow for convenience today. Developers building tools for the agents that may replace them is that bargain; the icon is a person kneeling before an agent.

## License

MIT. Faustian builds on [VSCodium](https://github.com/VSCodium/vscodium) and [Code - OSS](https://github.com/microsoft/vscode) (MIT). It bundles [pdf.js](https://mozilla.github.io/pdf.js/) (Apache 2.0), [highlight.js](https://highlightjs.org) (BSD-3-Clause) and tool logos from [Lobe Icons](https://github.com/lobehub/lobe-icons) (MIT); the logos are trademarks of their owners. Faustian is not affiliated with Anthropic, OpenAI, Google or Microsoft.
