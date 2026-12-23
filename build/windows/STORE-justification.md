# Faustian: request to reconsider the unvirtualizedResources capability

Faustian is a free, open-source code editor for Windows, macOS and Linux (MIT License). It is
VSCodium, the open-source build of Visual Studio Code, with a workspace for AI coding agents built
in: Claude Code, Codex, Gemini CLI, OpenCode, Antigravity and Grok, which the user installs and
signs in to. This text answers each point of the certification report of the denied submission
(10.6.3, Capabilities).

**What changed.** The denied package turned file system and registry write virtualization off
altogether (`desktop6:FileSystemWriteVirtualization` and `desktop6:RegistryWriteVirtualization`
set to `disabled`). This package no longer does that. Write virtualization stays on everywhere
except four folders in the user's AppData and one HKCU key, declared with flexible virtualization.
The package now requires Windows 11 (`MinVersion="10.0.22000.0"`), where Windows honours these
exclusions. `unvirtualizedResources` is still declared only because the schema reference says
`virtualization:ExcludedDirectories` and `virtualization:ExcludedKeys` require it.

```xml
<virtualization:FileSystemWriteVirtualization>
  <virtualization:ExcludedDirectories>
    <virtualization:ExcludedDirectory>$(KnownFolder:RoamingAppData)\npm</virtualization:ExcludedDirectory>
    <virtualization:ExcludedDirectory>$(KnownFolder:RoamingAppData)\Python</virtualization:ExcludedDirectory>
    <virtualization:ExcludedDirectory>$(KnownFolder:LocalAppData)\Programs\Python</virtualization:ExcludedDirectory>
    <virtualization:ExcludedDirectory>$(KnownFolder:RoamingAppData)\GitHub CLI</virtualization:ExcludedDirectory>
  </virtualization:ExcludedDirectories>
</virtualization:FileSystemWriteVirtualization>
<virtualization:RegistryWriteVirtualization>
  <virtualization:ExcludedKeys>
    <virtualization:ExcludedKey>HKEY_CURRENT_USER\Environment</virtualization:ExcludedKey>
  </virtualization:ExcludedKeys>
</virtualization:RegistryWriteVirtualization>
```

## 1. The complete business justification

A developer opens a project in Faustian, works in its terminals, and gives tasks to AI coding
agents. The terminals and the agents run the user's own developer tools: npm, pip, git, the GitHub
CLI. All of them are child processes of Faustian, so they run in its package context and inherit
its write virtualization.

From those terminals, developers set up their machine as they would in any editor. They install
tools with `npm install -g` or `pip install`, including the agent CLIs themselves, which are
published on npm. They sign in to the GitHub CLI. They add a folder to their PATH. This is the
user's toolchain, not app data. It must be visible to every other terminal (Windows Terminal,
PowerShell, other editors), and it must stay when Faustian is updated or removed.

Under virtualization, new files that these tools create in AppData, and their writes to HKCU, go to
a private copy that only Faustian's package sees and that Windows deletes when the package is
removed. A tool installed in Faustian then works only inside Faustian, and disappears when
Faustian is uninstalled. A PATH change made there never reaches any other program.

Only the five locations listed in point 2 need to be shared. Everything else stays virtualized:

- Faustian's own editor settings (`%APPDATA%\Faustian`);
- npm's and pip's caches;
- every other folder in AppData, and every other key in HKCU.

Faustian's own data that must survive an update is in `%USERPROFILE%\.faustian`, outside AppData,
where MSIX does not virtualize writes.

## 2. The AppData folders and HKCU keys

| Location | Written by | Without the exclusion |
|---|---|---|
| `%APPDATA%\npm` | npm's global prefix: `npm install -g` puts packages in `node_modules` and the command files (`.cmd`, `.ps1`) next to them. Node.js's installer puts this folder on the user's PATH. Claude Code (`@anthropic-ai/claude-code`), Codex (`@openai/codex`) and Gemini CLI (`@google/gemini-cli`) are installed this way, and can update themselves through npm. | A tool installed or updated in Faustian is missing in every other terminal, and is deleted with Faustian. When an agent updates itself while it runs in Faustian, the new files go to the private copy, so other terminals keep a stale or incomplete installation. |
| `%APPDATA%\Python` | pip's per-user installs (`pip install --user`): the user's site-packages and Scripts folders. | Same as for npm. |
| `%LOCALAPPDATA%\Programs\Python` | Python from python.org installed for the current user, which is the installer's default. A plain `pip install` writes into its `Lib\site-packages` and `Scripts` folders. | Same as for npm. |
| `%APPDATA%\GitHub CLI` | The GitHub CLI's settings and its list of signed-in accounts (`gh auth login`). gh keeps the token itself in Windows Credential Manager when it can. | gh is signed in only inside Faustian, and signed out everywhere else. |
| `HKCU\Environment` | The user's environment variables, PATH among them. Written by `setx`, by `[Environment]::SetEnvironmentVariable(..., 'User')`, and by tool installers such as rustup and `pipx ensurepath`. | The change is invisible to every other program, and to System Properties > Environment Variables. It is lost when Faustian is removed. |

The following locations are not excluded and need no exclusion. They are not in AppData, and MSIX
does not virtualize writes there ("Apart from AppData, the app can write to any location where the
user has write access, including other parts of %userprofile%", from *Flexible virtualization*):

- the agents' sign-in folders: `%USERPROFILE%\.claude`, `.codex`, `.gemini`, `.grok` and
  `.local\share\opencode`;
- Faustian's own data, in `%USERPROFILE%\.faustian`;
- git's configuration (`%USERPROFILE%\.gitconfig`) and SSH keys (`%USERPROFILE%\.ssh`);
- the user's projects.

## 3. Must both kinds of virtualization be disabled?

No. Neither is disabled any more. Targeted exclusions are enough, and this package uses them:

- **File system:** four folders. Global installs and sign-ins are files.
- **Registry:** one key. Persistent environment variables, PATH among them, live in the registry.

Both kinds of exclusion are needed because the two failures are separate. Neither one covers the
other.

The only limitation is that Windows honours the exclusions only from Windows 11 on, and older
versions ignore them. So the package requires Windows 11 instead of turning virtualization off.

## 4. A practical example

The reviewer can reproduce both failures with this package, because it keeps virtualization on
outside the excluded locations. Node.js must be installed (<https://nodejs.org>). Open Faustian,
then **Terminal > New Terminal** (PowerShell).

**A global npm install.**

1. In Faustian's terminal, run `npm install -g cowsay`. npm writes `cowsay.cmd` and
   `node_modules\cowsay` to `%APPDATA%\npm`, which is excluded.
2. Open Windows Terminal, outside Faustian, and run `cowsay hello`. It works, because the files
   are in the real `%APPDATA%\npm`.
3. Back in Faustian's terminal, install the same package into another AppData folder, which is
   not excluded: `npm install -g --prefix "$env:APPDATA\npm-virtualized" cowsay`. Then run
   `Test-Path "$env:APPDATA\npm-virtualized\cowsay.cmd"`. It prints `True`.
4. In Windows Terminal, run the same `Test-Path` command. It prints `False`. The files are in
   `%LOCALAPPDATA%\Packages\<Faustian's package family name>\LocalCache\Roaming\npm-virtualized`,
   seen only by Faustian, and removed with it.

Without the exclusion, step 3 is what happens to `%APPDATA%\npm` itself. `npm install -g
@anthropic-ai/claude-code` in Faustian would leave `claude` working in Faustian's terminal and
"not recognized" in every other terminal, and uninstalling Faustian would delete it.

**A persistent PATH change.**

1. In Faustian's terminal, run
   `[Environment]::SetEnvironmentVariable('FAUSTIAN_TEST', 'shared', 'User')`. This is the call
   that PATH changes use. It writes `HKCU\Environment`, which is excluded.
2. In a new Windows Terminal, run `[Environment]::GetEnvironmentVariable('FAUSTIAN_TEST', 'User')`.
   It prints `shared`.
3. In Faustian's terminal, write to a key that is not excluded:
   `New-Item -Path HKCU:\Software\FaustianTest -Force`. Then `Test-Path HKCU:\Software\FaustianTest`
   prints `True` there, and `False` in Windows Terminal.

Without the exclusion, step 3 is what happens to `HKCU\Environment`. A folder added to PATH in
Faustian, by the user or by an installer the user runs there (rustup, `pipx ensurepath`), would
be on PATH for Faustian only.

To clean up, run `npm uninstall -g cowsay` and
`[Environment]::SetEnvironmentVariable('FAUSTIAN_TEST', $null, 'User')`.

## 5. Do AI agents run commands or change shared resources on their own?

Agents can run commands and edit files, as coding agents do, but by default only after the user
says yes.

- **Permission cards.** When an agent wants to run a command, edit or delete a file, or fetch a web
  page, Faustian shows a permission card with the exact command or file. The agent waits until the
  user answers *Allow once*, *Allow always* (the agent keeps that rule in its own settings) or
  *Reject*.
- **Automatic approval and automatic modes are off by default.** Automatic approval, and agent
  modes that skip permissions (such as Claude Code's "bypass permissions" or Codex's "full access"),
  run commands without a card. The user turns them on for one chat at a time, from that chat's mode
  menu, and the chat then shows a visible tag.
  - Turned on from the `faustian` command line, they need a confirmation dialog in the editor.
  - Agents and outside programs cannot turn them on. Faustian refuses with "only the user can
    change this".
  - Outside MCP clients cannot choose *Allow always*.
- **Agents talking to agents.** Through Faustian's built-in MCP server, an agent can message or
  start another agent.
  - Messages between agents are capped. Past the limit, the user has to write in the chat before
    agents message each other again.
  - Outside MCP clients get only reading and messaging by default. Starting agents, answering
    permission cards, and messaging a chat in an automatic mode each need a grant from the user.
- **Scheduled jobs**, which are agent runs on a timer:
  - **Who creates them.** Only the user creates jobs, in the editor or from the command line.
    Agents can never create, change or delete a job. An outside MCP client can do so only with a
    grant the user gives, and the jobs it makes start turned off.
  - **What a run may do.** Each job has an allowlist, such as "read" or "edit files inside the
    job's folder". Anything else either waits for the user, with a notification, or is rejected.
  - **Automatic approval for a job** needs a confirmation dialog in the editor that names the
    folder and the account. It is reset when the folder, account, prompt or mode changes.
  - **Limits.** Every run is limited in time, turns and tokens.
- **The phone link.**
  - The user turns phone access on, and it turns itself off after a set time (12 hours by default).
  - Pairing is by QR code. Traffic is end-to-end encrypted between the computer and the phone, with
    X25519 key agreement and ChaCha20-Poly1305, so the tunnel in between cannot read it.
  - From the phone, the user can follow chats and answer permission cards. The phone's file
    browser never serves sign-in files (see point 6).

The exclusions do not widen what an agent can do. They only decide whether something the user
allowed is also visible outside Faustian.

## 6. Credentials, API keys and sign-in tokens

- **No Faustian account.** Faustian has no account of its own. It never asks for, receives or
  stores the passwords of AI providers.
- **The agents sign themselves in.** Each agent CLI signs in itself, in its own process, with its
  own browser sign-in or API key prompt. It keeps the result where it always does:
  - Claude Code in `%USERPROFILE%\.claude`;
  - Codex in `%USERPROFILE%\.codex`;
  - Gemini CLI in `%USERPROFILE%\.gemini`;
  - Antigravity in the system keyring;
  - the GitHub CLI in Windows Credential Manager.

  None of these is in AppData, and none moves because of the exclusions. The only one of them that
  touches an excluded folder is the GitHub CLI's settings file, which lists the signed-in accounts.
- **Several accounts.** For a second account of the same agent, Faustian makes a folder in
  `%USERPROFILE%\.faustian\accounts`. It starts the CLI with the CLI's own setting for its
  configuration folder (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GEMINI_CLI_HOME`, `GROK_HOME`), so the
  CLI keeps that sign-in there.
- **Owner-only folder.** On Windows, Faustian gives `%USERPROFILE%\.faustian` an explicit access
  list: inheritance off, and full control for the user and SYSTEM only. No other user account on
  the computer can read it.
- **How tokens are used.** To show an account's plan and usage, Faustian reads the agent's sign-in
  file. It sends the token only to that provider's own API, over HTTPS (for example
  `api.anthropic.com`). It does not send tokens anywhere else.
- **Faustian's own secrets.** These are the optional Cloudflare tunnel token, kept in the editor's
  secret storage, which Windows encrypts for the user with DPAPI, and the phone's pairing keys,
  kept in `%USERPROFILE%\.faustian`.
- **The phone never gets sign-in files.** The phone's file browser refuses:
  - `.env` files, private keys and `.credentials.json`;
  - the `.ssh` and `.aws` folders;
  - the agents' sign-in folders, `.faustian` and AppData.
- **No telemetry.** Faustian has no telemetry, no analytics and no server of its own. Nothing is
  sent to its developer. See the privacy policy below.

## 7. Elevation

Faustian requests no elevated privileges:

- The manifest asks for no elevation.
- Faustian never starts a process "as administrator".
- Its one scheduled task, which starts scheduled agent runs, is registered for the user with the
  least-privilege run level.

All five exclusions are per-user locations, the user's own AppData and HKCU, which need no
elevation. Faustian writes nothing machine-wide (HKLM, Program Files). If the user runs an installer
in Faustian's terminal that needs administrator rights, Windows shows its own UAC prompt to the
user, as in any terminal.

## 8. Website, support, privacy policy and terms

- Website: <https://denizgolbas.github.io/faustian/>
- Support: <https://denizgolbas.github.io/faustian/support/> (questions and problem reports go to
  <https://github.com/denizgolbas/faustian/issues>)
- Privacy policy: <https://denizgolbas.github.io/faustian/privacy/>
- Terms of use: <https://denizgolbas.github.io/faustian/terms/>
- Source code and license (MIT): <https://github.com/denizgolbas/faustian>

---

## Short version for the Partner Center field

Partner Center does not document a length limit for this field. The first text, about 900
characters, was cut off, so this version stays under 500 characters and points to the full text
above.

> Faustian is a code editor whose terminals and AI agents run the user's dev tools. Write
> virtualization stays on; targeted exclusions (Windows 11) cover only %APPDATA%\npm,
> %APPDATA%\Python, %LOCALAPPDATA%\Programs\Python, %APPDATA%\GitHub CLI and HKCU\Environment,
> so global npm/pip installs, gh sign-in and PATH changes reach other terminals. No elevation.
> Full answers to all 8 points:
> https://github.com/denizgolbas/faustian/blob/main/build/windows/STORE-justification.md

If the field still cuts that off, use this one (under 300 characters):

> Targeted exclusions only (npm, pip, gh folders, HKCU\Environment); write virtualization stays on.
> Full justification:
> https://github.com/denizgolbas/faustian/blob/main/build/windows/STORE-justification.md
