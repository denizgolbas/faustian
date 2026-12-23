# Plan: Faustian on Windows

Faustian ships for macOS and Linux. This plan adds Windows: a build in every release, and the
extension, the hub, the CLI and the MCP server working there.

## What changes

**Packaging.** `build/build.sh win32-x64` (and `win32-arm64`: VSCodium ships both) rebrands
`VSCodium-win32-<arch>-<version>.zip`, as the other targets do:

- `VSCodium.exe` becomes `Faustian.exe`, its visual-elements manifest follows it, and the tile
  pictures and `code.ico` are ours (`assets/icon.ico`, `assets/tile-*.png`, made from
  `icon-1024.png`).
- The icon inside the exe and its version strings are replaced with `rcedit`, which runs on
  Windows only. A build made on macOS or Linux keeps VSCodium's icon in the exe and says so; the
  release builds on a Windows runner.
- `patch-product.js` also sets the Windows keys of `product.json`: the mutex, the folder and
  registry names, the AppUserModelID (taskbar grouping and notifications) and new app ids.
- `patch-workbench.js`, `patch-strings.js`, the letterpress and code-icon swaps and the bundled
  extension are shared with the other targets.
- `bin\faustian.cmd`: the `faustian` command. Its commands run `cli\faustian.js` on the editor's own
  Node (`ELECTRON_RUN_AS_NODE=1 Faustian.exe`); anything else opens the editor through VSCodium's
  `out\cli.js`, as `codium.cmd` does.

**Packaging choice.** The zip (`Faustian-<version>-win32-x64.zip`) ships first: unzip anywhere and
run `Faustian.exe`. Next to it, a per-user installer made with Inno Setup on the Windows runner
(`Faustian-<version>-win32-x64-setup.exe`): installs to `%LOCALAPPDATA%\Programs\Faustian`, no
administrator rights, a Start menu entry, `bin` on the user's PATH, an uninstaller. VSCodium's own
installer scripts are not reused: they carry its file associations, context menus and update
service, which Faustian does not need.

**Signing.** There is no Windows certificate yet. `build/windows/sign.ps1` signs every exe and the
installer with `signtool` when `FAUSTIAN_WIN_CERT_PFX` (a base64 `.pfx`) and
`FAUSTIAN_WIN_CERT_PASSWORD` are set, and does nothing otherwise. Unsigned builds show
SmartScreen's "Windows protected your PC" once; the README says how to get past it.

**The `faustian` command.** The installer puts `bin` on the user's PATH. From a zip, *Faustian:
Install 'faustian' Command* does the same (the user part of PATH in the registry, through
PowerShell, never `setx`, which cuts long values). Uninstall removes it.

**Updates.** On macOS and Linux nothing changes. On Windows, *Download* fetches the release's zip
(or setup, when Faustian was installed with it) and offers *Install after quit*: a small script waits
for this Faustian to exit, then replaces the install folder (or runs the setup silently) and starts
the new one. Settings, chats and accounts are in the user's profile and are kept.

**The Microsoft Store.** Without a certificate, the Store is the signed way onto Windows: it signs
the MSIX packages it publishes. `build/windows/msix.ps1` packs the built folder as MSIX (x64 and
arm64, bundled by the release into a `.msixbundle` workflow artifact, not a release download).
A flag in its `product.json` (`faustianStore`, `extension/msstore.js`) makes the Store build:

- the updater stands down, since the Store updates the app;
- `faustian` is an app execution alias, started through a console launcher in the package;
- the jobs' alarm and the MCP command run through that alias, which outlives the per-version
  install folder.

Write virtualization stays on except for npm's global prefix, pip's install folders, gh's settings
and `HKCU\Environment` (flexible virtualization, Windows 11 and newer), so what agents and terminals
install there, and PATH changes, reach every other terminal. Plan B, if the Store refuses the
`unvirtualizedResources` capability those need: `MSIX_VIRTUALIZATION=full`, no exclusions.
The `msix` job in `windows.yml` installs the package, smoke-tests it through the alias, updates
it, removes it and runs the App Certification Kit. `build/windows/STORE.md` is the owner's guide:
Partner Center, the identity variables, the first submission and updates. The README keeps
pointing at the setup until the Store listing is live.

## The extension and the hub

One module, `extension/platform.js`, holds every platform difference, so shared files change by a
line or two:

- **The hub socket.** A named pipe on Windows: `\\.\pipe\faustian-hub-<user>-<hash of the data
  folder>`. The hash keeps a test or a second data folder apart, as the socket file in that folder
  does elsewhere. A named pipe made by Node gets Windows' default security: full access for the
  user, SYSTEM and administrators, read-only for others. Every exchange on the hub starts with the
  client writing, so another user cannot join. Stale pipes do not exist (a pipe ends with its
  server), so nothing is deleted.
- **Owner-only files.** `0600`/`0700` do nothing on Windows. `~/.faustian` gets an explicit ACL once
  (`icacls`: inheritance off, full control for the user and SYSTEM, nobody else), and everything in
  it inherits that. This is stricter than the profile's default (which also lets administrators in)
  and holds when the profile is somewhere unusual.
- **Finding programs.** `PATH` is split with `;`, programs are looked up with `PATHEXT`
  (`.exe`, `.cmd`, `.bat`, `.ps1` last), and the usual install folders are searched: `%APPDATA%\npm`,
  `%LOCALAPPDATA%\Programs`, `~\.local\bin` (Claude's own installer), Scoop, WinGet links, nodejs.
- **Starting agents.** Node refuses to run `.cmd` files without a shell. An npm shim (`codex.cmd`) is
  read and run as `node <script>` directly, which needs no quoting; any other `.cmd`/`.bat` runs
  through `cmd.exe /d /s /c` with every argument escaped; `.ps1` through PowerShell. The environment
  has one `Path` key, not `Path` and `PATH`.
- **Stopping agents.** `taskkill /pid <pid> /T /F` ends the agent and everything it started (a kill
  only ends the shim).
- **Line endings.** Every line reader already trims `\r` or parses JSON, which ignores it; checked
  in tests.
- **Paths.** Compared with one helper (`samePath`, `isInside`) that ignores case and slash style on
  Windows; display helpers split on both slashes; `~` expansion accepts `~\`.
- **Links.** Shared settings folders are linked as junctions (no administrator rights needed);
  files are linked when Windows allows it and copied otherwise.
- **Opening things.** `start ""` (through `cmd`) in place of `open`/`xdg-open`; the per-account
  browser opener is a `.cmd`; Chrome, Edge and Brave are found in Program Files and LocalAppData.
- **Sign-in terminals** run PowerShell, so the account's folder is set with `$env:`.
- **Keep-awake.** PowerShell calls `SetThreadExecutionState` while phone access is on.
- **cloudflared.** `cloudflared-windows-<arch>.exe`, checked against GitHub's digest and the
  checksum in its release notes. Its Authenticode signature is checked with PowerShell's
  `Get-AuthenticodeSignature` (valid, signed by Cloudflare).
- **Docker.** The Docker Desktop engine is reached on `//./pipe/docker_engine`.
- **Resources and the RAM gauge.** Memory from `os.totalmem/freemem`; processes from PowerShell
  (`Get-CimInstance Win32_Process`). Where a reading is not available it is hidden, not wrong.
- **Simulators.** Android emulators only; iOS is macOS-only and stays hidden.

## Left out on Windows

- iOS simulators (macOS only).
- Docker Desktop with the WSL engine is supported through its pipe; a Docker engine inside WSL
  without Docker Desktop is not.
- The sh launcher in Git Bash or WSL: use `faustian.cmd` (Git Bash runs it as `faustian.cmd`).
- Authenticode signing until there is a certificate.
- Windows on ARM is built (VSCodium ships it) but not tested: there is no ARM runner in CI.

## CI

`.github/workflows/windows.yml` on `windows-latest`, by hand and on pull requests that touch
`build/` or `extension/`:

1. Every unit test in `extension/test/` that runs there.
2. The Windows build (zip and installer), uploaded as a workflow artifact.
3. A smoke launch: `Faustian.exe` with a scratch user-data folder, profile and remote debugging.
   Over CDP it checks that the workbench loads and the Faustian extension activates, then that the
   hub answers on its named pipe and `faustian status` answers. Then it closes the app.

## Phases

1. This plan, `platform.js` and the fixes in the extension, hub, CLI and MCP server, with tests.
2. The build: target, launcher, icon, installer, signing hook.
3. CI on Windows until green; the release workflow builds Windows.
4. README: installing on Windows, SmartScreen.
