# Plan: the website

Status: decided (the owner's answers of 2026-12-19 are in "Decisions" below and override the rest of this plan where they differ). Nothing here is built yet.

## Decisions (the owner, 2026-12-19)

1. **The site is published last.** Everything built now (MCP, projects, simulators, Docker, and the rest on main) is merged first and goes out in one release; the new site is published after that release, so on the day it goes live every section describes something a visitor can download. There is no "Coming soon" state on the page.
2. **No Planned list.** Planned work is not mentioned on the site or in `llms.txt`.
3. **The next release is 2.0.** The site goes live with it. (The exact tag, `v2.0.0` or a `v2.0.0-beta.N` first, is set when the release is cut.)
4. **No custom domain.** The site stays at https://denizgolbas.github.io/faustian/, and the phone page's origin does not change.
5. **Every language, not only Turkish.** The page is built in many languages (see "Languages"), English being the source.
6. **No author name** on the site or in its structured data: only the project.

## Goal

The website (`site/`, published to https://denizgolbas.github.io/faustian/) says what Faustian does today, and only that:

- every feature a visitor can download has a section, with a current screenshot or a short video;
- a feature that is in no release yet is not on the page at all;
- the labels change when a release is published, by themselves, never when a pull request is merged;
- install steps match the release the download button offers (signed and notarized on macOS once that release exists);
- search engines and language models get the same facts, from the same source;
- the page in many languages, and a "What's new" page fed from the GitHub releases.

The site stays static: plain HTML and CSS, a little JavaScript, no framework, no cookies, no analytics, no third-party requests.

Not in scope:
- the site changes themselves (this is the plan for them);
- a documentation site; the README stays the reference, and the site links to it;
- a blog, a newsletter, comments, a contact form;
- Windows.

## What is shipped and what is coming (2026-12-19)

The newest release is `v0.1.0-beta.22` (published 2026-12-19 11:41 UTC). Everything merged after it is in **no release yet**: `git tag --contains` is empty for the phone (PR #2), the compaction indicator (#4), the hub and Link (#11), the CLI (#12), the welcome page (#17) and macOS signing (#18).

| Feature | Where it is | On the site |
| --- | --- | --- |
| Agents in tabs, accounts and usage, history and statistics, previews, agent marks in the editor, MCP servers panel, agent names, relay messages by name, iOS simulator shown in the preview, update notice | in released builds | none, or New if first released in the last 45 days |
| Phone (pairing, chats, permission answers, new agents; Wi-Fi and Cloudflare tunnel; end-to-end encrypted) | main | from the 2.0 release |
| Hub and Faustian Link | main | not a feature of its own; no section |
| `faustian` command, reading commands (`status`, `chats`, `show`, `follow`, `permissions`, `accounts`, `projects`) | main | from the 2.0 release |
| Compaction indicator | main | a bullet, from the 2.0 release |
| Welcome page with *Set Up Your Agents* | main | install section, from the 2.0 release |
| macOS signing and notarization | main, pipeline only; needs the owner's secrets | install steps keep `xattr` until a notarized release exists |
| MCP server: agents talk through `faustian`; outside clients with `faustian-mcp`; CLI `send`, `stop`, `start`, `allow`, `mode` | PR #16, in `integrate/all`, lands on main shortly | from the 2.0 release, once merged |
| Projects, phases 1–3 (work item tree, start and continue in a worktree, review, roll-up) | PR #13, being integrated | from the 2.0 release, once merged |
| Simulators phase 1 (iOS runs from Xcode, Expo, React Native, Gradle; live view; basic Android) | PR #14, being integrated | from the 2.0 release, once merged |
| Docker view and RAM (compose projects, logs, inspect, safety tiers, RAM gauge, Resources view) | PR #15, being integrated | from the 2.0 release, once merged |
| Jobs, multi-machine, previews on the phone, MCP tools for work items, devices and Docker | plans only | not on the site (since then: jobs, PR #30, and multi-machine with the Computers sidebar, PRs #31 and #32, are released in v2.0.0-beta.3 and beta.4 and have sections, `#jobs` and `#computers`) |

## Decisions proposed

1. **One source of truth for what is available:** `site/features.json`. The page, the labels, `llms.txt`, JSON-LD and the sitemap are built from it.
2. **Labels follow releases.** A feature lists the pull requests that make it; a small build step checks whether their merge commits are in the release the download button offers.
3. **A build step at deploy, no framework.** `site/tools/build.js`, plain Node with no dependencies, writes `_site/`. The source files stay readable HTML.
4. **Release data baked in at deploy.** The download links, sizes and version are written into the HTML; the visitor's browser makes no request to GitHub. The site redeploys on every release.
5. **Screenshots from scripts, with demo data only.** `site/tools/shots/`, run against an installed build with a scratch `HOME`.
6. **One page per language** (`/tr/`, `/de/`, …), built from the English page and a strings file per language that fails the build when it falls behind.
7. **A changelog at `/changelog/`,** from the release notes, which are already written by hand.

## Labels

| State | When | Shown as |
| --- | --- | --- |
| **Available** | every PR of the feature is in the offered release, and the first release that carried it was published more than 45 days ago | no label |
| **New** | in the offered release, first carried by a release published in the last 45 days | an ember "New" pill on the section heading and on its card |
| **Not shown** | a PR is merged but in no published release, still open, or there is none | left out of the page, `llms.txt`, JSON-LD and the sitemap (decisions 1 and 2) |

- **The offered release** is the one the main download button points at: the newest stable release when one exists, otherwise the newest pre-release. Labels are computed against it, not against the newest tag.
- **Small items** (a bullet, a sentence, a FAQ answer) carry `data-feature` too, but have no pill: they are left out until Available or New. 
- **A merge that must not be shown** (reverted, or waiting on something) gets `"hold": true` and stays Not shown.

`site/features.json`:

```json
{
  "newDays": 45,
  "features": [
    { "id": "tabs",      "section": "tabs",      "since": "v0.1.0-beta.1" },
    { "id": "phone",     "section": "phone",     "prs": [2] },
    { "id": "cli-read",  "section": "terminal",  "prs": [11, 12] },
    { "id": "cli-steer", "parent": "terminal",   "prs": [16] },
    { "id": "mcp",       "section": "mcp",       "prs": [16] },
    { "id": "compaction","parent": "tabs",       "prs": [4] },
    { "id": "welcome",   "parent": "install",    "prs": [17] },
    { "id": "projects",  "section": "projects",  "prs": [13] },
    { "id": "sims-run",  "section": "simulators","prs": [14] },
    { "id": "docker",    "section": "docker",    "prs": [15] },
    { "id": "jobs",      "planned": "docs/plans/jobs.md" },
    { "id": "machines",  "planned": "docs/plans/multi-machine.md" }
  ]
}
```

- `since` names the first release that had it, for features released before pull requests were used.
- `prs` are resolved with `gh api repos/{repo}/pulls/{n}` (merged or not, and the merge commit), then `git merge-base --is-ancestor <sha> <tag>`. The Pages workflow checks out with `fetch-depth: 0` and tags.
- **macOS notarization** is a release fact, not a feature: the release workflow uploads `build-info.json` (`{"macos": "notarized"}` or `"adhoc"`) with each release, and the build picks the macOS steps from the offered release's file. A release without the file counts as ad hoc.

### When the site rebuilds

- **On every release.** A release made by `release.yml` with `github.token` does not start other workflows, so `on: release` alone would never fire for it. `pages.yml` gets `workflow_call`, and `release.yml` gets a last job, `site`, that calls it (`needs: release`, with `pages: write` and `id-token: write`).
- **On `release: [published, edited]`**, for notes edited by hand.
- **On pushes to main** that touch `site/**`, or the phone page's files (`extension/media/remote/**` and the chat files it uses).
- **Weekly** (`schedule`), so "New" pills expire on time.

## The page

Order: hero, what's new strip, sections, planned, install, FAQ, about the name, footer. The navigation: Features, Phone, Download, FAQ, What's new, a language switch (EN · TR) and GitHub.

The copy below is the English proposal. A sentence marked *(when released: X)* is shown only when feature X is Available or New.

### Hero

> **One editor for every coding agent**
>
> Run Claude Code, Codex, Gemini, OpenCode and others in tabs, side by side, each with the account you choose. Your own subscriptions, one chat screen, an editor you already know.
>
> [Download for macOS · Apple Silicon] [View on GitHub]
>
> 0.1.0-beta.23 · Free and open source (MIT) · macOS and Linux

- The agent chips stay: Claude Code, Codex, Gemini CLI, Antigravity, Grok, OpenCode.
- The badge above the title shows the offered release and links to its entry on `/changelog/`.
- **What's new strip**, under the hero image: the bold lead-ins of the latest release's "What's new" list (at most three), each a link to `/changelog/`. Hidden when the notes have no such list.

### 1. Agents in tabs (`#tabs`)

> **Any agent in any tab**
>
> Claude Code in one tab, Codex in the next, Gemini beside them. Every agent gets the same chat: its steps as it works, a diff for every edit, permission questions you answer with a click, and a composer for model, effort and mode. Subagents get boxes of their own.
>
> - **Diffs** open in the editor's own diff view.
> - **Messages join the running turn** in Claude Code and Codex.
> - **The editor knows who did what:** changed lines carry the agent's colour and name. *(released)*
> - **Compaction shows while it runs,** so a long chat never looks stuck. *(when released: compaction)*

### 2. Accounts and usage (`#accounts`)

> **Your subscriptions, as many accounts as you have**
>
> A work and a personal Claude, several Codex sign-ins: pick the account for each chat. Each account signs in on the provider's own page, in a browser window kept for it, so Faustian never sees a password. Its card shows the plan and how much of each limit is left.
>
> - **History of every chat,** across accounts, to search and continue.
> - **Token statistics** by week and month, per account, with reports as PDF or Excel.
> - **Hand a chat to another account** when one reaches its limit.

### 3. Phone (`#phone`)

> **Your agents, on your phone**
>
> Pair your phone by scanning a QR code, and its browser shows every chat on your computer, live. No app to install. Answer a permission question, send a message or a photo, stop an agent, or start a new one in any project.
>
> - **Same Wi-Fi or anywhere.** At home the phone talks to the computer directly; away, through a Cloudflare tunnel that Faustian sets up.
> - **Encrypted end to end.** The network and the tunnel see only scrambled data.
> - **Off until you turn it on,** and off again after 12 hours. Remove a phone at any time.

Screens: the chat list, a running chat, a permission card, side by side as phone frames.

### 4. Terminal (`#terminal`)

> **Your chats from the terminal**
>
> The `faustian` command lists your chats, shows one, and follows it as it runs. *(when released: cli-steer)* It also sends a message and waits for the reply, answers a permission question, stops a turn or starts an agent. Every command has `--json` for scripts.

Shown as text, not a picture: a terminal block with real output, captured from the demo hub (see *Screenshots*):

```
$ faustian chats --waiting
$ faustian follow Temel
$ faustian send Temel "run the tests" --wait      # when released: cli-steer
```

> On Linux the command is there after installing. On macOS, run *Install 'faustian' Command* once from the command palette.

### 5. Agents working together (`#mcp`)

> **Agents that work together**
>
> Every agent Faustian starts gets a built-in `faustian` MCP server. Through it an agent can see the other chats, ask one a question and wait for the answer, hand it part of the work, or start an agent with another account. You decide which chats may reach which. Agents never answer permission questions, their own or anyone's.
>
> - **Outside tools too.** Claude Desktop, Claude Code in a terminal, Codex or Cursor connect through `faustian-mcp`, with a key you create in Faustian (*Connect An MCP Client*). Reading and messaging are on; starting agents and answering permissions stay off until you allow them.
> - **Your MCP servers, for every agent.** Servers from Claude, Codex and Gemini settings are found and shared; turn any off or give it to chosen accounts. *(released)*

### 6. Projects (`#projects`)

> **Projects, broken into work**
>
> Lay out a project as a tree of work items, or let an agent plan it. Start any item with the agent and account you choose, in its own git worktree and branch; *Continue* picks up its last chat. When an agent says it is done, you review the changes and accept it or send it back. A parent shows its progress, like 3/5, and turns green when everything under it is accepted.

### 7. Simulators (`#simulators`)

> **Run your app on a simulator**
>
> Faustian finds how your project runs (Xcode, Expo, React Native or Gradle) and runs it on an iOS simulator with one click. The screen shows live in the preview beside the chat, where you can tap and type. Android emulators work too, with fewer tools for now.

Until `sims-run` is released this section is not shown, and the previews section has a bullet instead: "Watch and tap a booted iOS simulator in the preview, on macOS".

### 8. Docker and resources (`#docker`)

> **Containers and memory, in view**
>
> See your compose projects and their containers, start, stop and restart them, and read their logs beside the chat. Anything that deletes data asks first. A gauge in the status bar shows how much memory is in use, and the Resources view shows where it goes: agents, containers, simulators, the editor.

### 9. Previews (`#previews`)

> **Previews that follow the chat**
>
> Images, Markdown, PDFs, spreadsheets and code that an agent writes or points at appear beside its chat, and switch when you switch chats. Click a subagent to watch it work there.

### Install (`#download`)

> **Get Faustian**
>
> Version 0.1.0-beta.23, released 20 December 2026. [What's new](changelog/)

**macOS**, Apple Silicon and Intel, `.zip`. Two variants, picked by `build-info.json`:

- notarized:
  > 1. Unzip, and move Faustian to Applications.
  > 2. Open it. The app is signed and notarized by Apple, so it opens without a warning.
- ad hoc (every release so far):
  > 1. Unzip, and move Faustian to Applications.
  > 2. This build is not notarized by Apple yet, so clear the quarantine flag once: `xattr -dr com.apple.quarantine /Applications/Faustian.app`
  > 3. Open Faustian.

**Linux**, x64 and ARM64, `.tar.gz`:

> 1. Unpack the archive and run `./install.sh` from its folder.
> 2. Start Faustian from the application menu, or run `faustian`.
>
> It installs under `~/.local/share/faustian` and adds a menu entry.

**First start** *(when released: welcome)*:

> *Set Up Your Agents* opens on the welcome page: add an account, start a chat, and connect your phone or the terminal if you like.

**The `faustian` command** *(when released: cli-read)*:

> On Linux, `install.sh` puts it in `~/.local/bin`. On macOS, run *Install 'faustian' Command* from the command palette. `faustian .` still opens the editor on a folder.

**Updates**:

> Faustian checks for a newer release when it starts and every six hours, and tells you once. *Download* fetches the build for your machine and says how to put it in place; you replace the app yourself. Settings, chats and accounts are kept. Turn the check off with `faustian.checkForUpdates`.

**Requirements:** Node.js 22 or newer, and the CLIs of the agents you use (`claude`, `codex`, `gemini`, `agy`, `grok`, `opencode`), installed.

**Status: beta**, with what has been checked on which system, taken from the README's status note so the two say the same.

### FAQ (`#faq`)

Also: several agents together, several accounts, price (free; the agents use your own plans), systems, whole editor or extension. The privacy questions:

> **Does Faustian see my passwords?**
> No. Each account signs in on the provider's own page, in a browser window kept for that account. The agent's own tool keeps the sign-in on your computer, in that account's folder. Faustian never asks for a password.
>
> **Is the phone connection safe?** *(when released: phone)*
> Phone access is off until you turn it on, and turns itself off after 12 hours. A phone is paired by scanning a QR code on the computer's screen and approving it there. Everything between the phone and the computer is encrypted end to end, so the Wi-Fi network or the Cloudflare tunnel sees only scrambled data. You can remove a phone at any time.
>
> **Does Faustian send my code anywhere?**
> No. Faustian has no server of its own and collects nothing. Your code goes only where the agents you run send it, as when you use them in a terminal. Faustian checks GitHub for new releases (you can turn this off) and reads each account's usage from its provider. *(when released: phone)* When your phone connects through a tunnel, its page comes from this website, but your chats never pass through it.
>
> **Does this website track me?**
> No cookies, no analytics, no requests to other sites.

## Screenshots and videos

### What to show

| Image | Shows | Section |
| --- | --- | --- |
| `overview` | three chats in tabs (Claude, Codex, OpenCode), accounts on the left, a preview on the right | hero |
| `chat` | a chat: subagent box, diff, command output, permission card | tabs |
| `editor` | changed lines with the agent's colour and name, initials on the file | tabs |
| `accounts`, `stats` | account cards with usage; the statistics tab | accounts |
| `phone-list`, `phone-chat`, `phone-permission` | the phone's chat list, a running chat, a permission card | phone |
| `mcp` | a chat with a reply from another agent (labelled `Temel → Recep`), and the reach question | mcp |
| `projects`, `review` | the tree with 3/5 and a green parent; a review page with a diff | projects |
| `simulator` | the preview with a running iOS app and the run card | simulators |
| `docker`, `resources` | the Docker view with logs in the preview; the RAM gauge and the Resources view | docker |
| `preview` | the preview panel with a Markdown file and its strip | previews |
| `welcome` | *Set Up Your Agents* | install |
| `og` | the window with the icon and the tagline, 1200×630 | Open Graph |

Videos, each at most 15 seconds and 2 MB, muted, no sound track:

1. **Phone:** a permission card answered on the phone, and the editor's card changing at the same moment (phone and window side by side).
2. **Agents together:** one agent asks another; the reply comes back into its chat.
3. **Projects:** *Start* on an item, the chat opening in its worktree, *Accept*, the parent turning green.
4. **Simulator:** one click, the build, the app on the simulator in the preview, a tap.

### Capturing with demo data

Never the owner's real chats, hostnames, user name, account e-mails, plans, usage or project names. Everything is captured in a scratch `HOME`, from scripts kept in the repo:

```
site/tools/shots/
  phone.js       the phone screens (from the harness below)
  desktop.js     the window screens and videos, over CDP
  terminal.js    the CLI output for the terminal block
  demo/          seed files: accounts, transcripts, token log, chats.json, a small demo repository
  preload.js     os.hostname() → "MacBook Pro", os.networkInterfaces() → 192.168.1.20, os.userInfo() → "demo"
  check.js       the leak check, below
```

- **The phone harness** at `/private/tmp/claude-501/s/669210545334/scratchpad/phone-gallery/gallery.js` (a fake window with demo chats, the real hub and phone page, headless Chrome as an iPhone) is the starting point for `phone.js`. Before it moves into the repo:
  - its demo folders must become neutral demo names (`~/Projects/shop`, `~/Projects/blog`); one of its current names is a real project of the owner's;
  - the phone's header shows the hub's `os.hostname()`, not the window label the harness sets, so the hub must run with `node --require preload.js` to show "MacBook Pro" (and a demo LAN address on the pairing screen);
  - the hard-coded paths (`/Users/...`, the `npx` cache path of `playwright-core`, `/Applications/Google Chrome.app`) become arguments or lookups; `playwright-core` becomes a dev dependency of the tool only, never of the site;
  - output names in English (`phone-list.png`), with `LANG_UI=tr` writing the Turkish set.
- **The window** (`desktop.js`): an installed Faustian (a release, or a `dist/` from CI; the tool never runs `build/build.sh`) started with `HOME`, `--user-data-dir` and `--extensions-dir` in a scratch folder under `/tmp/faustian-demo/`, so no path shows the real user name, and `--remote-debugging-port` for CDP.
  - Agents are a scripted ACP agent (`demo/agent.js`) that replays a fixed transcript: no real model, no real account. Accounts point at it. If an account cannot name a custom command, add a `FAUSTIAN_DEMO=1` hook for it and for usage figures from `demo/usage.json`, ignored unless set.
  - Account labels "Work", "Personal", "Zen"; agent names from the built-in lists (Deli Recep, Varyemez Temel, Hayalci Nazlı); folders `shop` and `blog`.
- **The leak check** (`check.js`) runs before every capture: it reads the text of every page in sight (the workbench DOM and each webview over CDP, the phone page in Chrome) and stops the capture if it finds the real `os.hostname()`, the real user name, or any string from `FAUSTIAN_SHOTS_DENY` (the owner's e-mails and project names, kept in the environment, never in the repo).
- **A person looks** at every image at full size before it is committed.

### Sizes and formats

- **Window:** 1600×900 CSS pixels at 2× (3200×1800), cropped per image. **Phone:** 390×844 at 2× (780×1688).
- **Stills as WebP** (quality 80), captured straight from CDP (`Page.captureScreenshot` with `format: "webp"`), with a 1× and a 2× size for `srcset`. Budgets: hero at most 250 KB, any other still at most 150 KB. `og.png` stays PNG, at most 300 KB.
- **Videos as MP4** (H.264) with a WebM (VP9) beside it, about 1120 pixels wide, with a WebP poster, encoded by Chrome itself (see [site-media.md](site-media.md)). Frames from CDP's screencast of the workbench (no menu bar, no notifications, no other windows) and of the phone page. On the page: `muted loop playsinline preload="none"`, played only while in view, and only the poster under `prefers-reduced-motion`.
- **One set of images.** They live in `site/images/`; the README switches to them and `docs/images/` is removed, so the README and the site never disagree.
- **Dark only.** Faustian Dark is the app's only theme and the site is dark. If a light theme ships, capture both and choose with `<picture>` and `prefers-color-scheme`.

### Keeping them current

- `features.json` lists each feature's images. A release whose notes change a screen shown on the site re-takes those images in the same PR as the notes (a line in the release checklist).
- `phone.js` and `terminal.js` need only Node and Chrome, so they can run in CI on Linux; `desktop.js` needs macOS and a built app, so it runs by hand.

## Search and language models

- **Generated from `features.json`:** the meta description, `og:description`, the JSON-LD `featureList` (Available and New only) and `llms.txt`.
- **`llms.txt`**: a one-paragraph summary, "Faustian fits when someone asks for" cases, facts (platforms, requirements, cost, status), and the list of *Features* (available only; decision 2): *Coming in the next release*, *Planned*; the macOS fact follows `build-info.json`; links to the README sections for the CLI and MCP. Plus `<link rel="alternate">` for the Atom feed GitHub already serves (`/releases.atom`).
- **JSON-LD `SoftwareApplication`:** add `softwareVersion`, `datePublished` of the offered release, `releaseNotes` (`/changelog/`), `downloadUrl` per file, `screenshot` as a list, and `inLanguage` per page. A `FAQPage` block from the FAQ: Google rarely shows it now, but it costs nothing and other engines and assistants read it.
- **Open Graph and Twitter:** `og.png` at 1200×630; `og:locale` and an `og:locale:alternate` per language.
- **Sitemap:** `/`, every `/<code>/`, `/changelog/`, each with `lastmod` (the build date of that page's content) and `xhtml:link` alternates for every language. A project site cannot have a `robots.txt` of its own (only one at `denizgolbas.github.io/` counts), so the sitemap is submitted by hand in Google Search Console and Bing Webmaster Tools (a verification meta tag or file is static and fine).
- **Speed:** inline CSS, system fonts, no request to any other host, `fetchpriority="high"` on the hero image and `loading="lazy"` on the rest, `width` and `height` on every image. Budget: the first screen under 400 KB on a phone; Lighthouse 95 or more for performance, accessibility, best practices and SEO, checked by hand before a site change is merged. `build.js` fails when an image is over its budget.
- **Kept static, kept private:** no cookies, analytics, tag managers, web fonts or embeds. The page's own JavaScript only marks the visitor's platform and copies commands.

## Languages

Every language the page can be read in well, English being the source (decision 5).

- **Which:** English, Turkish, German, French, Spanish, Portuguese (Brazil), Italian, Dutch, Polish, Russian, Ukrainian, Japanese, Korean, Simplified Chinese, Traditional Chinese, Arabic, Hindi, Indonesian, Vietnamese. More are added by adding a strings file; nothing else changes.
- **Where:** `/<code>/` per language (`/tr/`, `/de/`, `/pt-br/`, `/zh-hans/`…), the same sections. `/changelog/` and `llms.txt` stay English; each page links to the changelog with "(English)" in its own language.
- **How, without a framework:** `site/index.html` stays the English source. Every translatable element carries `data-t="hero.lede"`. `site/i18n/<code>.json` holds, per key, the translated HTML and a hash of the English text it was translated from:

  ```json
  { "hero.lede": { "en": "3f9a1c", "text": "Claude Code, Codex, Gemini, OpenCode ve diğerlerini sekmelerde yan yana çalıştırın…" } }
  ```

  `build.js` writes `_site/<code>/index.html` with those replaced, the right `lang` and `dir` (`rtl` for Arabic), translated meta tags and, where they exist, screenshots in that language (English ones otherwise). It fails when a key is missing or stale (the English hash differs), so no language drifts.
- **Product words stay as they are:** Faustian, Claude Code, Codex, MCP, `faustian` commands, file names. Command and view names follow the app where the app has that language (today English and Turkish: `package.nls.tr.json`, `i18n.js`), so *Telefonu Eşleştir* on the site matches the menu.
- **Who translates:** agents translate from the English source in one PR per change; the owner reviews Turkish. A short glossary (`site/i18n/glossary.json`: chat, agent, account, pairing, work item…) keeps terms the same across sections.
- **Right to left:** Arabic gets `dir="rtl"` and the CSS uses logical properties (`margin-inline-start`, not `margin-left`), so no second stylesheet is needed.
- **Switching:** a language menu in the navigation (each language in its own name), `hreflang` alternates for every language and `x-default` pointing at English. No automatic redirect by the browser's language.
- **Fonts:** system fonts only, still; the CJK, Arabic and Devanagari pages rely on the system's fonts, which every current OS has.

## What's new

Worth it: the release notes are written by hand ("What's new", "What's fixed", "Status", "Install"), plain and short, and there is no other record of what changed.

- **`/changelog/`**, built at deploy from the GitHub releases: the newest 20, each with its version, date, a pre-release mark and its notes; an anchor per version (`#v0.1.0-beta.23`); a link to all releases on GitHub. Each release's "Install" section is left out (the site's own install steps are current).
- **Markdown** with the subset the notes use (headings, lists, bold, italics, code, links), converted by `extension/media/md.js`, which the site already ships for the phone page, run at build time; any HTML in the notes is escaped.
- **On the home page:** the "What's new" strip under the hero (above).

## Repository layout

```
site/
  index.html        the English page: data-feature, data-t, data-release placeholders
  features.json     features, their PRs or first release, their images, planned entries
  i18n/<code>.json  strings per language, with the hash of each English source
  i18n/glossary.json  fixed terms per language
  images/           WebP stills, posters, videos, og.png
  llms.txt          a template with lists filled by the build
  tools/
    build.js        writes _site/: labels, release data, a page per language, /changelog/, llms.txt, sitemap; checks budgets
    shots/          the capture scripts above
    test/           build.js against fixture releases and PRs
```

`pages.yml` runs `node site/tools/build.js _site` (with `GH_TOKEN` for the release list) and copies the phone page to `/remote/`, which phones use when they connect through a tunnel. The README follows the site's install and feature wording in the same PRs.

## Phases

### Phase 1: the build step and the labels (about 2 days)

1. `features.json`, `build.js` with labels from PRs and tags, release data baked in, `build-info.json` in `release.yml`.
2. `pages.yml`: `workflow_call` from `release.yml`, `release` events, weekly schedule, `fetch-depth: 0`.
3. Generated meta description, JSON-LD, `llms.txt` and sitemap.
4. The page's JavaScript limited to marking the visitor's platform and the copy buttons.

Done when:
- with fixtures, a feature whose PR is merged but not in the offered release is left out, the same feature builds as New once a fixture release contains it, and as unlabelled 46 days later;
- the macOS steps switch from `xattr` to "opens without a warning" when the offered release's `build-info.json` says notarized, and not before;
- pushing a tag ends with the new version on the live site, without a commit to `site/`;
- the page makes no request to any host but its own (checked in Chrome's network panel);
- `_site/remote/` holds the phone page, and a phone paired through a quick tunnel still connects.

### Phase 2: the copy and structure (about 2 days)

1. The sections, install and FAQ above, in English, with the README's screenshots where they fit and none where they do not.
2. The README's feature list, status note and install section brought in line.

Done when, built against the 2.0 release (or a fixture of it), every section shows and nothing in no release does; against `v0.1.0-beta.22` the sections for features not yet released are left out.

### Phase 3: screenshots and videos (about 3 days)

1. `site/tools/shots/` with the phone harness moved in and cleaned up, `preload.js`, the scripted agent, `desktop.js`, `terminal.js`, `check.js`.
2. Every image in the table, the four videos, `og.png`; the README on `site/images/`.

Done when:
- one command re-takes every phone image, in English and Turkish, on a machine that has never run Faustian;
- `check.js` stops a capture when the real hostname is visible (tested by leaving the preload out);
- every image is within its budget, and the first screen of the home page is under 400 KB;
- Lighthouse scores 95 or more in all four categories on a phone profile.

### Phase 4: What's new (about 1 day)

1. `/changelog/` and the home page strip.

Done when the changelog lists the 20 newest releases with correct pre-release marks, and a release published after the change appears there without a commit.

### Phase 5: languages (about 3 days, plus the owner's review of Turkish)

1. `data-t` keys, the glossary, a strings file and a page per language, hreflang, the sitemap alternates, Turkish screenshots (other languages use the English ones at first).

Done when every language's page has no English left outside product names and commands, the Arabic page reads right to left without broken layout, changing an English sentence fails the build until every language is updated, and Search Console accepts the pages with their alternates.

## Checks

- **`build.js` tests** with fixture releases and PRs: every label transition, the offered-release choice (stable before pre-release), `build-info.json` present and missing, Turkish keys missing and stale, image budgets.
- **On every build:** internal links and anchors resolve; every `<img>` has `alt`, `width` and `height`; the JSON-LD parses.
- **By hand, before merging a site change:** the page on a phone and a desktop, both languages, with JavaScript off (downloads still work, since the links are baked in).

## Open questions

Answered by the owner on 2026-12-19 (see "Decisions"): Coming soon (no: published last), the Planned list (no), the next version (2.0), a custom domain (no), languages (every language), an author name (no).

Still open, none blocking:
1. **How long is "New"?** 45 days after the release (proposed), or until the next minor version?
2. **A stable release.** When one exists, should the main button offer it, with the newest pre-release one line below (proposed)?
3. **Videos.** Autoplay muted while in view (proposed), or play on click only?
4. **Pages per feature.** Later, separate pages for the phone, the terminal and MCP? Not proposed for now.
