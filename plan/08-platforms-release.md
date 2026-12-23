# 08 · Platforms, release and migration

> **Round 2:** the per-file migration spec (every `~/.faustian` file, slot, VS Code state and setting), the release pipeline with the three-pool Mac fallback, the MSIX outcomes, the resumable delta updater, crash reports, CLI distribution and the P0/P1 tasks are in [08-platforms-release-deep.md](08-platforms-release-deep.md). It corrects §4.2's reading of `BREAKAWAY_OVERRIDE` and §6.1's "preview browser profile" row.

## Summary (5 lines)

1. **Ship v3 beside v2 under a separate "Faustian Preview" identity** (own bundle id, own Store product, own data root, own hub socket, own CLI name). v2 stays the product until v3 passes the gates. Then v3.0 **takes over v2's identities in place** (same bundle id `dev.faustian.editor`, same Store product, same snap name), so it arrives as a normal update. The Preview identity stays on as v3's permanent beta channel.
2. **Packaging carries over from v2, with one possible big Windows gain.** macOS: Developer ID + notarized zip/DMG per arch. Linux: tarball + classic snap first, then deb, with AppImage later. Windows: MSIX through the Store, which signs for free, plus an unsigned zip/installer. A native app controls `CreateProcess` itself, so it may be able to **start terminals and agents outside the MSIX container** (the documented desktop-app breakaway policy). That would remove the need for `unvirtualizedResources`, a capability Microsoft says is "not intended" for apps like ours and already denied once. This is spike #1.
3. **Updates: our own small signed updater** for macOS, Windows outside the Store, and Linux tarballs. It ports what `macupdate.js`/`winupdate.js` do today, adds an Ed25519-signed manifest, and adds a hard rule that a major version is never offered without consent. The Store, snapd and apt update their own packages. **Crash reporting is new**: opt-in, Rust panic + minidump, PII stripped, Sentry free tier or self-hosted.
4. **Migration is mostly cheap, because v2 already keeps its data outside VS Code** in `~/.faustian` (accounts, chats index, usage, projects, jobs, hub keys and pairings). Agent sign-ins and transcripts live in the agents' own folders and are referenced, never copied. The hard parts are the things that point at one specific build: the jobs alarm, the MCP command, the `faustian` CLI, the `faustian://` handler and the hub socket. Two apps must never own these at once.
5. **Do this before any v3 build goes public: ship a v2 guard release.** It must stop v2's updater from offering a v3 build and stop v2's hub from killing a v3 hub. Without it, the first v3 prerelease would be pushed to every v2 beta user, because v2 picks "newest release by date" from the same repo (`extension/updates.js:45`). Roadmap: P0 spikes → P1 internal → P2 closed beta → P3 open beta → P4 cutover → P5 v2 sunset, with a written go/no-go gate between each.

---

## 0. What this assumes from the other topics

- **Language and UI:** Rust with GPUI, plus system web views for the preview and the chat/shell "islands" (03-ui-stack.md, 04-editor-core.md). WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux.
- **A JavaScript runtime may stay** for the ~25,000 lines of host-independent code: agents, hub, MCP, jobs, Docker, devices (01-inventory.md §3.3, open question 6). Packaging treats it as an option: a bundled Node binary adds about **39 MB compressed / 121 MB on disk per architecture** (measured below).
- If 02-language picks something other than Rust, the release plumbing below still holds. Only the build step and the crash-capture library change.

## 1. Today in v2 (read from the code)

| Area | What v2 does | Where |
|---|---|---|
| Build | Downloads a prebuilt VSCodium 1.143 release, rebrands it, bundles the extension. No compiling. | `build/build.sh`, `build/VSCODIUM_VERSION` (1.143.17232), `build/patch-product.js` |
| Targets | darwin-arm64, darwin-x64, linux-x64, linux-arm64, win32-x64, win32-arm64, all on hosted GitHub runners (incl. `ubuntu-24.04-arm`) | `.github/workflows/release.yml` matrix |
| Release | A pushed `v*` tag builds everything and publishes a GitHub release. A tag with a suffix becomes a prerelease. Then the site is rebuilt. | `release.yml` jobs `build`, `release`, `site` |
| macOS signing | Developer ID + hardened runtime + notarization when the secrets are set, ad hoc otherwise. Entitlements: allow-jit, allow-unsigned-executable-memory, disable-library-validation, allow-dyld-environment-variables, audio-input, camera, apple-events. | `build/macos/README.md`, `sign.sh`, `notarize.sh`, `entitlements.plist` |
| Windows | Zip + per-user Inno Setup installer. Authenticode only if a cert secret exists; there is none, because an individual in Turkey cannot get one cheaply (`STORE.md` intro). | `build/windows/faustian.iss`, `sign.ps1` |
| Microsoft Store | MSIX per arch, bundled into one `.msixbundle`. Uploaded by hand in Partner Center; the Store signs it. Version mapping `major.minor.(patch×1000+stage).0`. Requires Windows 11. | `build/windows/msix.ps1`, `msix-bundle.ps1`, `msix-version.js`, `STORE.md` |
| MSIX virtualization | Write virtualization stays on, with 4 excluded folders (`%APPDATA%\npm`, `%APPDATA%\Python`, `%LOCALAPPDATA%\Programs\Python`, `%APPDATA%\GitHub CLI`) and 1 excluded key (`HKCU\Environment`). These need the restricted capability `unvirtualizedResources`. The first submission (virtualization fully off) was denied. Plan B (`MSIX_VIRTUALIZATION=full`) drops the exclusions. | `build/windows/msix/AppxManifest.xml:42-56,103`, `STORE-justification.md`, `STORE-resubmit.md` |
| Store specifics | Own updater off. The `faustian` CLI is an app execution alias to a tiny C# console launcher. Files that outlive an update call the alias, not the versioned folder. | `extension/msstore.js`, `build/windows/launcher.cs` |
| Linux | Tarball, plus a classic-confinement core24 snap (amd64/arm64), smoke-tested on CI and published to beta/stable by tag. The snap name is registered and private until 2.0. | `snap/snapcraft.yaml`, `.github/workflows/snap.yml`, `build/linux/SNAP.md` |
| Update check | Reads the public GitHub releases list every 6 h with no account. Picks the **newest release by date** on the build's channel. Prereleases are offered to prerelease builds. | `extension/updates.js:29-55` |
| Self-update | macOS: download the zip, check that the codesign team matches the running app, stage it beside the app, swap with two renames after quit, put the old app back on failure (`macupdate.js`). Windows: run the new setup silently, or swap the zip folder after quit (`winupdate.js`). Snap and Store: stand down. | `extension/macupdate.js`, `winupdate.js`, `snap.js`, `msstore.js` |
| Crash reporting | **None.** No crash reporter or Sentry anywhere in `extension/` or `build/`. `product.updateUrl` is deleted, and VSCodium ships without telemetry. | grep over `extension/`, `build/`; `build/patch-product.js:33` |
| Mobile | Expo app. CI does lint, tests and simulator builds; store builds are not made yet (EAS, milestone M5). | `.github/workflows/mobile.yml` |

**Measured (2026-12-23, notes in `/tmp/v3-bench/08-platforms/NOTES.md`):**

- v2.0.0-beta.19 downloads: 209 MB (darwin-arm64 zip) to 232 MB (win32-x64 zip); Windows setup.exe 157–166 MB. Installed `Faustian.app` is 585 MB.
- Release run: build jobs take 0.5 min (Linux) to 4–6 min (macOS/Windows), because nothing is compiled. The release job takes 3 min.
- Cadence: **44 release runs in the last 30 days** (2026-11-23 → 2026-12-23), several betas a day.
- The repository is public, so its standard hosted runners cost nothing today.

## 2. Identity: side by side first, then in place

v2 installs claim a set of global "slots". Two apps fighting over a slot causes real damage: jobs running twice (and paying for tokens twice), hubs killing each other, or the wrong build answering `faustian://` links.

| Slot (v2 value) | Source | v3 Preview (P1–P3) | v3 stable (P4 on) |
|---|---|---|---|
| macOS bundle id `dev.faustian.editor` | `build/patch-product.js:13` | `dev.faustian.preview`, app "Faustian Preview" | `dev.faustian.editor` (replaces v2 in place) |
| Windows AppUserModelId `Faustian.Faustian`, Inno AppId | `patch-product.js:25`, `faustian.iss` | new ids, "Faustian Preview" | v2's ids |
| Store identity `…Faustian` (reserved name "Faustian") | `STORE.md` step 3 | **second Store product** "Faustian Preview" (own reserved name, own identity), like Windows Terminal Preview. Partner Center *package flights* [S3b] reach chosen users too, but with the same identity, so they would replace v2 instead of sitting beside it. Use flights for v3 RCs just before P4. | the existing product: version `3.x` > `2.x`, so it is an ordinary Store update |
| Snap `faustian` | `snapcraft.yaml` | none (tarball/AppImage only) | `faustian` on `beta`, then `stable` |
| Data root `~/.faustian` | `extension/extension.js:47`, `core/agents.js:13` | `~/.faustian-preview` + import (§6) | `~/.faustian` (schema-versioned) |
| Editor data `.faustian-editor`, `~/Library/Application Support/Faustian` | `patch-product.js:12` | read once by the importer | read once by the importer |
| Hub `~/.faustian/remote/hub.sock`, `key.json`, `clients.json`, `machines.json` | `remote/hub.js:33,105`, `remote/agents.js:52` | own socket and key. The phone pairs once more and sees a second computer. | takes v2's key, so phones keep their pairing |
| Jobs alarm: launchd `dev.faustian.jobs`, systemd `faustian-jobs.timer`, Task Scheduler "Faustian Jobs" | `jobs/alarm.js:1-8,22-23` | **none**: jobs stay in v2 during beta, and Preview shows them read-only | v3 rewrites the alarm |
| MCP command `~/.faustian/bin/faustian-mcp(.cmd)` | `mcp-server/clients.js:15` | `faustian-preview-mcp` | v3 rewrites the same path |
| CLI `faustian` (`~/.local/bin` link, Store alias, `/snap/bin`) | `cli/install.js`, `msstore.js` | `faustian-preview` | `faustian` |
| URL scheme `faustian://` | `patch-product.js:14` | `faustian-preview://` | `faustian://` |

**Why not share `~/.faustian` live during beta?** v2's windows replace any hub whose code is older than theirs (`remote/client.js:176`: protocol, features, or the hub file's mtime `built`). A v2 window and a v3 hub on the same socket would keep replacing each other. Jobs would fire from both, and two writers on `accounts.json`/`projects/` with no shared locking would lose edits. A separate root costs one import step and removes all of these.

**The Preview identity stays after GA** as v3's Insiders-style channel. Its CI path is then already proven, and users who want early builds keep a separate install.

## 3. The v2 guard release (do first, before any v3 build is public)

One small v2 release (2.x) that ships **before P2**:

1. **The updater never crosses a major version on its own.** `newerRelease` (`updates.js:45`) today picks the newest release by date on the channel. v2 is a prerelease (`2.0.0-beta.*`), so it would offer a `3.0.0-beta.1` from the same repo. `macupdate.js` would even install it, because the team id matches. Add: skip releases whose major ≠ the running major, unless the release is marked as the cutover (§8, P4). Also publish v3 Preview builds from a **separate repository** (or with asset names v2 does not match). Then a guard missed by an old v2 still sees nothing.
2. **The hub respects a v3 owner.** If `~/.faustian/owner.json` says v3 owns this root, a v2 window does not start or replace the hub. It shows "This data is now managed by Faustian 3".
3. **Export hook:** "Try Faustian Preview" writes a consistent snapshot of Faustian's own files for the importer, and disables v2's jobs only when the user moves them (§6.4).

## 4. Packaging and signing per platform

### 4.1 macOS (arm64, x64)

- **Artifacts:** one `.app` per arch, shipped as a `.dmg` (first install) and a `.zip` (updater; `ditto` keeps signatures, as `macupdate.js:104` already notes). Not universal: two arch builds double the Rust compile anyway, and per-arch halves the download.
- **Signing:** Developer ID Application, hardened runtime, secure timestamp, `notarytool submit --wait`, then `stapler staple` on the app and the DMG. `altool` is no longer accepted. Apple says 98% of submissions finish within 15 minutes, so notarization adds little to a release [S1]. The v2 secrets and the App Store Connect API key carry over unchanged (`build/macos/README.md`). The program fee stays at 99 USD/year [S1].
- **Entitlements, per executable.** Entitlements apply to executables only; libraries and in-process plug-ins inherit the host's [S2].
  - Keep `allow-jit` / `allow-unsigned-executable-memory` **only if** the executable runs a JIT: a bundled Node/V8 (sign it as its own helper with its own entitlements) or a Wasm plug-in runtime (06). Zed keeps both [S2].
  - Keep `audio-input`, `camera` and `apple-events`.
  - Consider Zed's privacy set (address book, calendars, location, photos). macOS attributes TCC prompts from tools run in the editor's terminal to the editor [S2] (inference from Zed's choice).
  - Drop `disable-library-validation` unless plug-ins load third-party dylibs, which Zed also leaves off [S2]. Drop `allow-dyld-environment-variables`.
- **Every nested binary is signed** (Node, cloudflared if bundled, helper processes). Notarization rejects unsigned Mach-O inside the bundle.
- **Self-update** keeps v2's design: staged beside the app, codesign team check, two-rename swap after quit, rollback. Add an Ed25519 manifest signature (§5).
- **Mac App Store: no.** The sandbox forbids running arbitrary user CLIs, which is the product.

### 4.2 Windows (x64, arm64)

Two channels, as today:

**a) Microsoft Store (MSIX), the main channel.** The Store re-signs MSIX for free. It does **not** re-sign EXE/MSI submissions, which need a certificate chaining to a trusted CA [S3]. Azure Artifact Signing ($9.99/month) takes individuals only from the US and Canada [S3]. So MSIX remains the only free signing path for this publisher, as `STORE.md` already found.

- **Keep the v2 identity and version map** (`msix-version.js`), so 3.x installs over 2.x for Store users at P4. Before that, the separate Preview product (§2).
- **New option for v3: break away from the container.** In v2, terminals and agents are Node child processes of an Electron app inside the package, so they inherit write virtualization. Their `npm -g`, `pip --user`, `gh auth` and PATH changes would vanish into the package's private copy, which is why v2 needs the exclusions and `unvirtualizedResources`. Microsoft documents that capability as meant for certain games and external-location packages, "not intended to be used for other scenarios" [S4]. That explains the first denial.
  - A native v3 calls `CreateProcess` itself and can pass `PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` (Windows 10 1703+) [S4]:
    - `…_BREAKAWAY_ENABLE_PROCESS_TREE`: the new process's own children run outside the package.
    - `…_BREAKAWAY_OVERRIDE`: the new process itself breaks away.
  - Microsoft code uses it: WSL, and the Windows App SDK's RestartAgent with OVERRIDE [S4].
  - Electron's `child_process` cannot set this attribute, which is why v2 never had the option.
  - **If it works** for shells under ConPTY, agents and the hub's children, v3 ships MSIX **with full virtualization and only `runFullTrust`**, with no restricted capability. That is today's plan B without plan B's breakage. Faustian's own files already live in `%USERPROFILE%\.faustian`, which MSIX does not virtualize (`STORE.md`).
  - **Unknowns:** whether any manifest capability is needed (the API page names none), and whether certification objects.
  - **Precedent:** Windows Terminal does **not** use breakaway. Its Store package declares `unvirtualizedResources` with one excluded key [S4], so the exclusion route has a Microsoft precedent too. Cite it in the justification if we must stay on exclusions.
  - **P0 spike:** install a packaged hello-world, start `cmd /c npm i -g …` and `setx` with breakaway (both flags, also through ConPTY), and check that the real `%APPDATA%\npm` and `HKCU\Environment` changed. Reuse v2's existing CI check in `windows.yml` (`STORE.md` "CI").
- **Windows 11 only** as long as the exclusions are needed (`MinVersion 10.0.22000.0`, `STORE.md`). With breakaway alone (Windows 10 1703+ [S4]), Windows 10 could come back.
- **WebView2:** present on Windows 11. Declare the Evergreen runtime as a dependency anyway, and handle "missing" with a clear error.
- **Startup tasks:** the jobs alarm keeps going through the app execution alias (`msstore.js:13`), because the versioned install folder disappears on update.

**b) Outside the Store: zip + per-user installer**, unsigned as today (SmartScreen warns), for Windows 10, locked-down machines and users who avoid the Store. Revisit Authenticode only if an individual-eligible cloud-HSM option appears for Turkey (open question 3). An unsigned build cannot be checked by signature, so the updater relies on the Ed25519 manifest signature (§5).

- **arm64:** native Rust `aarch64-pc-windows-msvc` build on a hosted Windows arm64 runner [S5]. Cross-compiling from x64 works for the build, but tests must run on arm64.

### 4.3 Linux (x64, arm64)

| Format | Phase | Why |
|---|---|---|
| **tar.gz** | P1 on | Simplest, self-updating, same as v2. Main Preview channel. |
| **Snap (classic)** | P4 (name `faustian`, already registered, classic like `code`/`codium`) | Re-uses the v2 workflow (`snap.yml`, `SNAP.md`). "IDEs" is a listed category for classic, and the grant is per snap ID, so v3 under the same name keeps it [S6b]. The Store signs the revision, so no key of ours is needed [S6b]. A Rust binary needs far fewer stage packages than Electron. WebKitGTK comes from stage packages (to verify with classic). |
| **deb (+ apt repo)** | P3–P4 | Most-asked format on Ubuntu/Debian. A signed apt repo on GitHub Pages or a CDN. Key rules: an Ed25519 or RSA ≥ 2048 key (Ubuntu 24.04), SHA-256 self-signatures (Debian 13's `sqv` rejects SHA-1 bindings since 2026-02-01), and a key shipped in `/usr/share/keyrings` with `Signed-By:`, never `apt-key` [S6]. |
| **rpm** | after P4 | Same build as deb via `cargo-generate-rpm`, `rpmsign --addsign`, `gpgcheck=1` [S6]. Only if users ask. |
| **AppImage** | optional | One file. Classic AppImages need FUSE 2 (`libfuse2`/`libfuse2t64`, not installed by default on Ubuntu 22.04+), but the static type2-runtime removes that need [S7]. Bundling WebKitGTK is still hard. Skip unless asked. |
| **Flatpak / Flathub** | not planned | Flathub accepts broad IDEs only when upstream submits and supports them. Host access (`--talk-name=org.freedesktop.Flatpak` for `flatpak-spawn --host`) is an exception granted to "development apps" on explanation [S8]. Possible as upstream, but every agent and terminal would run through `flatpak-spawn`. Same reason v2 chose classic snap. |

- **Dependencies:** WebKitGTK 4.1 + GTK (web views), Vulkan/GL (GPUI), xkbcommon, Wayland/X11. Day-one support matrix (X11 + Wayland, NVIDIA?) is open question 6 in 03-ui-stack.md.
- **Chromium sandbox note goes away.** v2 runs `--no-sandbox` in the snap (`SNAP.md`). v3 has no Chromium unless CEF is bundled for the preview (03 open question 2).

### 4.4 Download size (estimate, not measured)

A Faustian v3 binary with GPUI, tree-sitter grammars and the web-view glue should be in the same class as Zed's downloads [S9]. I did not measure Zed's sizes; check them in P0. A bundled Node runtime adds ~39 MB compressed per arch (measured). Expect **~80–130 MB** against 210–230 MB today. If CEF is bundled for the preview, add ≥100 MB (03).

## 5. Auto-update

**One updater, written in Rust, ~1–2k lines.** It ports v2's tested logic and adds a signed manifest.

1. **Feed:** a static `releases.json` per channel (`stable`, `preview`), hosted on GitHub Pages and generated by the release job. Today v2 polls the GitHub REST API without auth (`updates.js:30`, 60 requests/h per IP). A static file has no rate limit and lets us stage rollouts.
2. **Signature:** the manifest and every asset hash are signed with an **Ed25519 key**, the scheme of Sparkle, WinSparkle and Tauri's updater (minisign) [S10]. Zed's updater, by contrast, relies on HTTPS plus OS code signing only [S9]; we cannot, because Windows/Linux builds outside the stores are unsigned. On macOS this is on top of the codesign-team check. On unsigned Windows/Linux builds it is the only check. The key lives in a GitHub environment secret with required reviewers.
3. **Rules:** never cross a major version without an explicit dialog. Channel = what the build came from, or the user's choice (as `faustian.updateChannel`). **Staged rollout:** the manifest has `rollout: 0.1 → 0.5 → 1.0`, and a client compares a stable random bucket from `~/.faustian/install-id`, which is never sent anywhere. **Kill switch:** the release job can mark a version `pulled`. Clients on it are offered the previous good one.
4. **Install:** macOS swap after quit (`macupdate.js`). Windows zip: folder swap after quit, or a silent installer run (`winupdate.js`). Linux tarball: same as macOS (rename-swap of the install folder). Store, snap and apt: stand down, as v2 does.
5. **Delta updates:** not in v3.0. Consider Velopack-style deltas later if update traffic matters [S11]. Ready-made frameworks were considered:
   - Tauri's updater is tied to Tauri.
   - Sparkle and WinSparkle each cover one OS.
   - Velopack (Rust crate, deltas) owns the install layout. I found no payload signature of its own [S11].
   - Zed shows the "own updater" route is normal for a GPUI app: DMG + rsync on macOS, tarball into `~/.local` on Linux, Inno Setup silent run plus a swap helper on Windows [S9].

   None of the frameworks handle "stand down inside Store/snap/apt" or the codesign-team check. Our own updater is small, and v2 already proves the logic.
6. **Release frequency:** v2 ships several betas a day. Keep that for Preview, but gate `stable` on the rollout steps and on crash-free rate (§7).

## 6. Migration from v2

### 6.1 What v2 keeps and where (from the code)

| Data | Location | Owner | v3 action |
|---|---|---|---|
| Account cards | `~/.faustian/accounts.json`, `hidden.json`, `defaults.json`, `logos/` | Faustian | **Copy** (P1–P3), then adopt in place (P4) |
| Agent sign-ins **and chat transcripts** | per-account folders (`account.directory`, e.g. under `~/.faustian/accounts/…`) passed as `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GEMINI_CLI_HOME`, `GROK_HOME`, `XDG_DATA_HOME` (`core/agents.js:23-37,66-75`); default accounts use `~/.claude` etc.; Antigravity uses the system keyring | **the agent CLI** | **Reference in place, never copy.** Copying would duplicate OAuth refresh tokens. When one copy rotates, the other breaks. Agents already handle being used by a terminal and by Faustian at once. |
| Chat list | `~/.faustian/chats.json`: a cache of the agents' `session/list` (`chats.js:1-3`); `open-chats.json` (open tabs) | Faustian (cache) | Copy `open-chats.json`. Rebuild `chats.json`. History itself comes from the agents, so it moves "for free". |
| Usage / token log | `~/.faustian/usage/YYYY-MM.jsonl`, `usage/chats.jsonl`, `usage-cache.json` (`tokenlog.js:8`) | Faustian | Copy (append-only JSONL, easy). The v2 backup zip format (`backup.js`, `format: 1`) is also accepted as an import source. |
| Projects / work items | `~/.faustian/projects.json`, `~/.faustian/projects/<id>/`, and in repos `<repo>/.faustian/project/` (`workitems/service.js:54,85`) | Faustian | Copy the personal ones. **In-repo `.faustian/project/` files are shared with teammates on v2**, so v3 must read and write the same format, or keep a version field and refuse to downgrade it. |
| Worktrees | `~/.faustian/worktrees/` (`workitems/git.js:52`) | git | Reference in place. |
| Jobs | `~/.faustian/jobs/` (settings, `runs.jsonl`, `tick.log`), the alarm (`jobs/alarm.js`) | Faustian | **Moved, not copied** (§6.4). |
| Hub identity and pairings | `~/.faustian/remote/key.json`, `clients.json` (phones), `machines.json` (computers) (`remote/hub.js:105`, `remote/agents.js:52`) | Faustian | Preview: new key, pair again. P4: adopt in place, so phones and linked computers keep working with no re-pair, **if v3's hub speaks hub protocol 3 / wire 1** (`remote/hub.js:46`, `remote/peers.js:32`) and the phone app's `api` level. |
| MCP | `~/.faustian/mcp.json`, `~/.faustian/bin/faustian-mcp*`, entries written into outside clients' MCP configs (`mcp-server/clients.js`) | Faustian | P4: rewrite the launcher script at the same path, so outside clients need no change. |
| Devices / Docker | `~/.faustian/devices/`, `docker/state.json` | Faustian | Copy state, regenerate shims. |
| Adapters | `~/.faustian/adapters/` (npm-installed ACP adapters) | Faustian | Re-install on demand. Do not copy. |
| Preview browser profile | `~/.faustian/browser/` (Chromium profile) | Chromium | **Cannot migrate** to WKWebView/WebKitGTK cookies. Tell the user that sites in the preview need a new sign-in. |
| Editor settings | `~/Library/Application Support/Faustian/User/settings.json`, `%APPDATA%\Faustian\…`, `~/.config/Faustian/…` (VS Code layout); Store build: inside the package's virtualized AppData (`STORE.md`) | VS Code | Import `faustian.*` keys (the extension contributes them, `extension/package.json`) through a mapping table. Import a known subset of `editor.*`/`workbench.*` (font, theme, tab size, word wrap). Import keybindings only where a command maps. Show a report of what was skipped. |
| VS Code extensions | `~/.faustian-editor/extensions` (`dataFolderName`) | VS Code | Not migrated (06-extensions-plugins.md). Show the list and the v3 equivalent where one exists. |

### 6.2 How the import runs

- **First start of Preview:** "Bring over from Faustian 2?" It asks v2 (if running) to flush, through the guard release's export hook, or reads files directly. It copies into `~/.faustian-preview/` and writes `import.json` with the source version, time and per-file hashes. **v2's files are never written.** "Import again" in Settings repeats it (merge, as `backup.js` does: nothing present is overwritten).
- **At cutover (P4):** v3 stable starts on `~/.faustian` itself:
  1. It makes a **full snapshot** of Faustian-owned files to `~/.faustian/backups/pre-v3-<date>.zip`, excluding agent account folders, which Faustian does not change.
  2. It writes `~/.faustian/schema.json` (`{ "version": 3 }`) and `owner.json`.
  3. It migrates formats lazily per file, keeping the old file as `*.v2`.
  4. It replaces the alarm, the MCP launcher, the CLI link and the URL handler.
  5. It shows a one-page "What moved" report.
- **Rollback (P4 → v2):** reinstall v2 (the GitHub release stays), then run "Restore pre-v3 backup". v2's guard release must honour `owner.json` by offering this restore instead of silently running on v3-format files.
- **Preview users at cutover:** Preview keeps its own root. Offer "use my Preview data instead" if its import is newer than v2's last write.

### 6.3 Windows Store specifics

- Store v2 → Store v3 is an update of the same package family, so the virtualized `%APPDATA%\Faustian` (editor settings) survives and v3 can read it in place. This is how MSIX keeps app data across updates; verify with a 2.x → 3.x test package in CI.
- The Preview product is a different package family and **cannot see v2's virtualized AppData** through normal paths. The importer reads `%LOCALAPPDATA%\Packages\<v2 PFN>\LocalCache\Roaming\Faustian` directly (verify that the ACLs allow it). Otherwise it imports settings only from zip/installer builds.

### 6.4 Jobs, the one thing that must not run twice

During P1–P3 the jobs alarm stays with v2. Preview lists jobs read-only, with **"Move this job to Faustian Preview"**. That one action disables it in v2's store (through the guard release's hook, or by editing `~/.faustian/jobs/` with a lock) and enables it in Preview's own alarm (`dev.faustian.preview.jobs`). "Move back" does the reverse. Gate: CI test that runs both apps' tick on the same minute and asserts each job ran once.

### 6.5 Phones and linked computers

- Preview: a new computer for the phone. Pair it once by QR. The phone app already lists several computers (multi-machine.md).
- P4: v3 adopts `key.json`/`clients.json`/`machines.json`. **Gate:** the current store/TestFlight phone build talks to the v3 hub with no app update (protocol 3, wire 1, same handshake crypto, `remote/handshake.js`, `remote/crypto.js`). A phone app update that understands v3-only features may follow, but must not be required.

## 7. Crash reporting and health

v2 has none (§1). v3 needs it from P1, because a native app crashes harder than a webview.

- **Capture:**
  - A Rust panic hook writes a structured report: version, OS, arch, backtrace, and the last 200 log lines with paths scrubbed.
  - Native crashes (GPU driver, web view, FFI) go through an **out-of-process minidump writer**, the `crash-handler` + `minidumper` + `minidump-writer` crates (Embark / rust-minidump). **Zed uses exactly these** and sends the dump on next launch [S12].
  - Gap: those crates do not list Windows arm64 [S12]. The fallback there is the Sentry Rust SDK's `minidump` feature, which re-runs the binary as its own crash reporter [S13]. Verify in P0.
  - The Node sidecar (if kept) reports uncaught exceptions through the same pipe.
- **Upload:** **opt-in**, asked once on first run, off by default for stable and on by default only for Preview and internal builds. Reports are shown before sending. Strip home-directory names, prompts, file contents and tokens. Never include chat text.
- **Backend:**
  - **Sentry SaaS, Developer tier, to start:** free, 1 user, 5K errors/month, 30-day retention; Team is $29/month [S13].
  - **Self-hosted Sentry:** needs a 4-CPU / 16 GB RAM server [S13].
  - **GlitchTip:** tiny (512 MB), but today shows native crashes with one frame per thread, so it is not enough for minidumps [S14].
  - Upload debug symbols (dSYM/PDB/DWARF) from the release job.
  - Zed sends crash reports by default, opt-out [S12]. We choose opt-in because of our privacy page.
- **Without a backend:** reports stay in `~/.faustian/crashes/`, and "Report a problem" attaches them to a prefilled GitHub issue.
- **Health numbers for gates:** crash-free sessions per release and channel, and hang reports (main thread blocked > 2 s). No usage analytics: today's privacy page (`site/privacy.html`) promises none. Update it before P2.

## 8. CI and its cost

**Today:** six build jobs of 0.5–6 min, because v2 repackages a prebuilt VSCodium. The repo is public, so standard hosted runners are free and do not use the included allowance [S15].

**v3 compiles a large Rust workspace.** Estimates (not measured; Zed-class workspaces take tens of minutes for a cold release build with LTO on 4-vCPU runners):

| | Cold | With cache (`sccache`/`rust-cache`) |
|---|---|---|
| Release build per target | 25–45 min | 10–20 min |
| PR check (one Linux target, debug + tests) | 15 min | 5–8 min |

At today's cadence (44 releases × 6 targets × ~20 min ≈ **5,300 min/month**, plus PR checks):

- **Public repo:** $0 on standard runners [S15]. Cost is wall-clock: a release goes from ~10 min to 30–60 min. Splitting the work keeps the beta cadence: Preview tags build all 6 targets, while every commit builds one Linux target.
- **If the v3 repo is private** (likely during P0–P1), at 2026 rates [S15] (macOS $0.062/min, Windows x64/arm64 $0.010, Linux x64 $0.006, Linux arm64 $0.005), the same 44 releases × 20 min cost:
  - macOS: 1,760 min ≈ **$109**
  - Windows: 1,760 min ≈ $18
  - Linux: 1,760 min ≈ $10

  That is **≈ $140/month**, about $280 with cold builds, plus PR checks. The plan's included allowance ($12–18) barely matters.
  - Arm64 runners in private repos have 2 vCPU instead of 4, so they are slower [S15].
  - Mitigations: build macOS only on tags; cross-compile darwin-x64 on the arm64 runner (one macOS job instead of two); or one self-hosted Apple-silicon Mac. Self-hosted runners are free today, and GitHub postponed its announced $0.002/min platform fee with no new date [S15].
- **Signing secrets** move to GitHub *environments* (`release`, `preview`) with required reviewers, not repo-wide secrets.
- **Smoke tests per artifact** as v2 does (`build/windows/smoke.js`, `build/linux/snap-smoke.sh`): install, start, hub answers, CLI answers, update to the next version, uninstall.

## 9. Phased roadmap with go/no-go gates

| Phase | What ships, to whom | Exit gate (all must hold; the owner signs off) |
|---|---|---|
| **P0 · Spikes** (no users) | Signed + notarized hello-world (GPUI + web view) for 6 targets from CI in a separate repo. MSIX through Store validation (WACK). Breakaway test (§4.2). Classic snap of the hello-world. Updater prototype: swap + Ed25519 check. | G0: all six artifacts install and start on clean VMs. MSIX passes WACK. Breakaway answer known (yes → plan "full virtualization", no → keep exclusions). Release build time measured. |
| **v2 guard release** | 2.x with §3 changes, to all v2 users | Shipped and adopted by most active v2 installs (watch release download counts) **before P2**. |
| **P1 · Internal** | Faustian Preview builds (tarball/zip/DMG), owner only, separate repo releases | G1: owner uses Preview daily for 2 weeks for real chats. Import from a real `~/.faustian` succeeds with zero changes to v2's files (hash check). Crash reporting works end to end. Auto-update proven over 3 consecutive releases on macOS, Windows zip and Linux. |
| **P2 · Closed beta** | Invite list: GitHub prereleases in the Preview repo + Store "Faustian Preview" as a private/hidden listing | G2: day-one parity list from 01-inventory.md done. Crash-free sessions ≥ 99.5% over 2 weeks. Performance budgets (09) met on the reference machines. Jobs "move" flow passes the run-once test. No data-loss report open. |
| **P3 · Open beta** | Public Preview on all channels. v2 shows a dismissible "Try Faustian 3 Preview" notice. deb repo. | G3: 4 consecutive weeks with no data-loss or sign-in-loss reports. The current phone app works against the v3 hub unchanged. MCP, CLI and `faustian://` work under Preview names. Store submission accepted (incl. capabilities). Cutover rehearsal on VMs with real v2 data passes (update + rollback). |
| **P4 · Cutover (3.0)** | v3 takes v2's identities: GitHub release in the main repo marked as cutover. The Store updates the Faustian product to 3.x. Snap `beta` → `stable`. v2's updater shows a consent dialog with backup, then installs. Staged rollout of 10% → 50% → 100% over ≥ 1 week. | G4: crash-free ≥ 99.5% at each rollout step. Rollback rate < 2% (users restoring v2). No P0 bug open. Kill switch tested. |
| **P5 · v2 sunset** | v2 gets security fixes only, for 3 months after P4, then the branch is archived and its updater points to v3. | Fewer than ~5% of active installs still on v2 (from update-feed fetches, counted without identifiers). |

**Rule for every gate:** a "no-go" sends the phase back with a dated list of blockers. Nothing moves to the next phase on a date alone.

## 10. Risks

1. **The breakaway policy does not cover a needed case** (e.g. ConPTY-hosted shells, or the Store rejects the use). Fallback: today's exclusions + `unvirtualizedResources`, or plan B's full virtualization with its known breakage (`STORE.md` "plan B").
2. **WebKitGTK on Linux** breaks the web-view islands on some GPUs (03 [13]). This is a release blocker for Linux in G2. CEF for the preview is the fallback, at a size cost.
3. **Store review time** (1–3 business days today, `STORE.md`) delays Store users behind GitHub users. Accept it. The Preview product absorbs most of the churn.
4. **A missed v2 slot** (something v2 writes outside `~/.faustian` that this list lacks) causes double-running or a dead link after cutover. Mitigation: before P3, grep v2 for every `writeFileSync`/`spawn` outside `~/.faustian` and make that list a G3 checklist.
5. **In-repo `.faustian/project/` files shared with v2 teammates.** A v3 format change breaks their v2. Keep the format readable by v2 until P5.

## 11. Open questions for the owner

1. Is a separate **"Faustian Preview" Store product** acceptable (a second reserved name and listing), or should v3 betas reach Store users only after cutover?
2. Should the v3 code and its Preview releases live in a **separate repository** until cutover (recommended: it keeps v2's update feed clean), and is that repo public (free CI) or private (paid macOS minutes)?
3. Any chance of a **Windows code-signing certificate** later (cloud HSM, or an eligible entity in another country)? Without one, Windows outside the Store stays unsigned (SmartScreen warnings).
4. **Crash reporting backend:** Sentry SaaS (free tier, a third party sees stack traces) or self-hosted (an always-on server to run)? Opt-in by default on Preview?
5. Is **Windows 10** worth supporting in v3 (possible only if breakaway replaces the exclusions)?
6. Which Linux formats matter most to you: snap + tarball only, or also deb/rpm repos (a GPG key and a repo to maintain)?
7. How long should **v2 get security fixes** after cutover: 3 months as proposed, or longer?
8. Is it acceptable that **phones pair again** for Preview (P1–P3), with pairings carried over only at cutover?
9. Should cutover **move users automatically** (staged, with a consent dialog), or only when they choose "Upgrade to Faustian 3"?

## Sources

All checked on 2026-12-23.

[S1] Apple, Notarizing macOS software; Customizing the notarization workflow (turnaround); membership fee: https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution · https://developer.apple.com/documentation/security/customizing-the-notarization-workflow · https://developer.apple.com/support/compare-memberships
[S2] Apple, Hardened Runtime; peer entitlement files (VS Code, Zed): https://developer.apple.com/documentation/security/hardened-runtime · https://github.com/microsoft/vscode/blob/main/build/azure-pipelines/darwin/app-entitlements.plist · https://github.com/zed-industries/zed/blob/main/crates/zed/resources/zed.entitlements
[S3] Microsoft, MSI/EXE Store requirements; code signing options; Azure Artifact Signing quickstart, FAQ and pricing: https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msi/app-package-requirements · https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options · https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart · https://learn.microsoft.com/en-us/azure/artifact-signing/faq · https://azure.microsoft.com/pricing/details/artifact-signing/
[S3b] Microsoft, Package flights: https://learn.microsoft.com/en-us/windows/apps/publish/package-flights
[S4] Microsoft, flexible virtualization; capability declarations (unvirtualizedResources "not intended…"); UpdateProcThreadAttribute (DESKTOP_APP_POLICY); users of the policy (WSL, Windows App SDK); Windows Terminal manifest and ConPTY launch: https://learn.microsoft.com/en-us/windows/msix/desktop/flexible-virtualization · https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations · https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute · https://github.com/microsoft/WSL/blob/master/src/windows/common/SubProcess.cpp · https://github.com/microsoft/WindowsAppSDK/blob/main/dev/RestartAgent/main.cpp · https://github.com/microsoft/terminal/blob/main/src/cascadia/CascadiaPackage/Package.appxmanifest · https://github.com/microsoft/terminal/blob/main/src/cascadia/TerminalConnection/ConptyConnection.cpp
[S5] GitHub, arm64 standard runners in private repos (incl. windows-11-arm): https://github.blog/changelog/2026-01-29-arm64-standard-runners-are-now-available-in-private-repositories/
[S6] Debian third-party repos (Signed-By); Ubuntu 24.04 APT key requirements; Debian 13 sqv SHA-1 cut-off (secondary source, a vendor forum); RPM signatures: https://wiki.debian.org/DebianRepository/UseThirdParty · https://discourse.ubuntu.com/t/new-requirements-for-apt-repository-signing-in-24-04/42854 · https://forums.developer.nvidia.com/t/nvhpc-apt-repository-is-no-longer-usable-on-debian-13-sha1-is-not-considered-secure-since-2026-02-01t0000z/384684 · https://rpm-software-management.github.io/rpm/manual/signatures_digests.html
[S6b] Snapcraft, classic confinement review; snap-revision assertion: https://snapcraft.io/docs/reference/administration/reviewing-classic-confinement-snaps/ · https://documentation.ubuntu.com/core/reference/assertions/snap-revision/
[S7] AppImage FUSE; static type2-runtime: https://docs.appimage.org/user-guide/troubleshooting/fuse.html · https://github.com/AppImage/type2-runtime
[S8] Flathub requirements and linter (host access exceptions): https://docs.flathub.org/docs/for-app-authors/requirements · https://docs.flathub.org/docs/for-app-authors/linter
[S9] Zed auto-update source; Linux and Windows install docs; releases: https://github.com/zed-industries/zed/blob/main/crates/auto_update/src/auto_update.rs · https://zed.dev/docs/linux · https://zed.dev/docs/windows · https://github.com/zed-industries/zed/releases
[S10] Sparkle (EdDSA); WinSparkle; Tauri updater v2: https://sparkle-project.org/documentation/ · https://github.com/vslavik/winsparkle · https://v2.tauri.app/plugin/updater/
[S11] Velopack (Rust, deltas, signing): https://github.com/velopack/velopack · https://docs.velopack.io/getting-started/rust · https://docs.velopack.io/packaging/deltas
[S12] Embark crash-handling; rust-minidump/minidump-writer; Zed telemetry and crash reports: https://github.com/EmbarkStudios/crash-handling · https://github.com/rust-minidump/minidump-writer · https://zed.dev/docs/telemetry · https://github.com/zed-industries/zed/blob/main/Cargo.toml
[S13] Sentry Rust native crash reporting; pricing; self-hosted requirements: https://docs.sentry.io/platforms/rust/native-crash-reporting/ · https://sentry.io/pricing/ · https://develop.sentry.dev/self-hosted/
[S14] GlitchTip install; native-crash limitation issue: https://glitchtip.com/documentation/install · https://gitlab.com/glitchtip/glitchtip-backend/-/work_items/511
[S15] GitHub Actions runner pricing; Actions billing; 2026 pricing changes: https://docs.github.com/en/billing/reference/actions-runner-pricing · https://docs.github.com/en/billing/concepts/product-billing/github-actions · https://github.blog/changelog/2025-12-16-coming-soon-simpler-pricing-and-a-better-experience-for-github-actions/
