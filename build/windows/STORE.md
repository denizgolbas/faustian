# Faustian in the Microsoft Store

Faustian goes to the Microsoft Store as an MSIX package. The Store signs the packages it
publishes, for free, so no code-signing certificate is needed. That matters here: a CA certificate
for an individual in Turkey needs a cloud HSM, and Azure Artifact Signing is open to individuals
only in the US and Canada.

This guide covers what the package is, the one-time setup in Partner Center, the first submission,
and how updates work afterwards. To send the package again after the denial of
`unvirtualizedResources`, follow [`STORE-resubmit.md`](STORE-resubmit.md), step by step.

## The package

`build/windows/msix.ps1` makes `Faustian-<version>-win32-<arch>.msix` from the folder `build.sh
win32-<arch>` leaves. Every release builds it for x64 and arm64, and `msix-bundle.ps1` puts both
into `Faustian-<version>.msixbundle`. That bundle is the file you upload. It is a workflow artifact
of the release run, not a release download, because it is unsigned until the Store signs it and
would install nowhere else.

What the Store build does differently. The zip and the installer stay as they are.

- **Updates come from the Store.** Faustian's own updater is off. *Check for Updates* opens the
  Store's updates page.
- **The `faustian` command is an app execution alias** (`faustian.exe`), which Windows puts on
  PATH. An alias can only start an exe inside the package, and `Faustian.exe` is a windowed
  program, which a terminal neither waits for nor shows the output of. So the alias starts
  `bin\faustian.exe`, a small console launcher (`launcher.cs`), which runs `cli\launch.js` with
  Faustian's own Node and waits for it. `faustian <command>` runs the CLI, and `faustian <path>`
  opens the editor, as everywhere else. The launcher is compiled with the C# compiler of the .NET
  Framework that comes with Windows, so there is nothing to install. It is AnyCPU, so one file
  serves x64 and arm64. *Install 'faustian' Command* says the command is there already.
- **Files that outlive an update go through the alias.** Each version is installed in its own folder
  under `C:\Program Files\WindowsApps`, and the Store removes the old one after an update, often
  while Faustian is closed. The jobs' alarm clock (`~/.faustian/bin/faustian-jobs.cmd`, run by
  the "Faustian Jobs" task) and the MCP command for outside clients (`faustian-mcp.cmd`) therefore
  run `%LOCALAPPDATA%\Microsoft\WindowsApps\faustian.exe __jobs-tick` or `__mcp-server`. The alias
  always points at the installed version. If the alias is turned off, they fall back to the build
  that wrote them.
- **Write virtualization, with five exclusions.** Windows puts the new files a packaged app
  writes under `AppData`, and its writes under `HKCU`, into a private copy that only the package
  sees and that is deleted with it. The programs the app starts inherit this, so Faustian's
  terminals and agents (`npm`, `pip`, `gh`, the agent CLIs) would install tools and change PATH
  where no other terminal finds them. The manifest keeps virtualization on and excludes only
  (flexible virtualization, `virtualization:ExcludedDirectories` and `ExcludedKeys`):

  | Excluded | Why |
  |---|---|
  | `%APPDATA%\npm` | npm's global prefix: `npm install -g`, the agent CLIs and their self-updates |
  | `%APPDATA%\Python` | `pip install --user` |
  | `%LOCALAPPDATA%\Programs\Python` | python.org's per-user Python, where plain `pip install` writes |
  | `%APPDATA%\GitHub CLI` | `gh auth login` and gh's settings |
  | `HKCU\Environment` | the user's environment variables, PATH among them |

  Everything else stays virtualized, Faustian's own editor settings (`%APPDATA%\Faustian`) and
  npm's and pip's caches included. So the Store build's settings are its own, not shared with a
  zip or setup install, and removing the app removes them. Chats, accounts, jobs and statistics
  are in `%USERPROFILE%\.faustian`, which MSIX does not virtualize (only `AppData` is): those are
  shared and stay. The agents' sign-ins (`~\.claude`, `~\.codex`, `~\.gemini` and so on) are
  outside `AppData` too.

  The exclusions need the restricted capability `unvirtualizedResources`, justified in the
  submission (`STORE-justification.md`), and Windows 11: older versions ignore them, so the package
  requires Windows 11 (`MinVersion 10.0.22000.0`). The first submission turned virtualization off
  altogether (`desktop6:*WriteVirtualization`), and Microsoft denied the capability for that.
  `extension/test/msstore.test.js` checks that the list stays as it is and that the justification
  names every entry.
- **Full trust** (`runFullTrust`): Faustian is a desktop app, VSCodium with the extension built in.
- **Logos** are drawn from `assets/icon-1024.png` when the package is made, in every size the
  manifest needs: the Store logo, the Start menu and taskbar icon (with unplated target sizes) and
  the tiles. A `resources.pri` file is built for them.

**The version.** A package version is four numbers, and the Store keeps the fourth for itself (it
must be 0). It must grow with every update. `msix-version.js` maps Faustian's version as
`major.minor.(patch × 1000 + stage).0`:

| Faustian | Package |
|---|---|
| 2.0.0-alpha.N | 2.0.N.0 |
| 2.0.0-beta.N | 2.0.(300 + N).0, so 2.0.0-beta.4 is 2.0.304.0 |
| 2.0.0-rc.N | 2.0.(600 + N).0 |
| 2.0.0 | 2.0.999.0 |
| 2.0.1-beta.1 | 2.0.1301.0 |

It grows in semver order. A stable 2.0.0 also comes after every 2.0.0 beta, which mapping
`beta.4` to `2.0.4.0` would not allow. Pre-release numbers go up to 299, and the patch up to 64.
A version lower than one already in the Store cannot go there, because Partner Center refuses a
package that is not newer. So once 2.x is in the Store, do not send it a 0.x build.

**CI.** The `msix` job in `.github/workflows/windows.yml` builds the package and signs a copy with
a throwaway certificate made on the runner and trusted only there. It then installs the package
with `Add-AppxPackage` and runs `smoke.js --command` through the alias. That checks that the editor
starts from the package, the extension activates, the hub answers on its pipe and
`faustian --version` answers. It also runs a command inside the package that writes to
`%APPDATA%\npm` and `HKCU\Environment`, which must reach the real ones, and to another `AppData`
folder and `HKCU\Software`, which should stay in the package's copy. Next it makes a job's alarm, updates to a second version and runs the alarm, which
must start the hub from the new version. Finally it removes the package and runs the Windows App
Certification Kit when the runner has it.

## One-time setup

Steps 1 to 3 are done: the account exists, "Faustian" is reserved, and the identity values are
set as repository variables. They are described here for reference, and for when a value has to
change.

### 1. A Partner Center account (free for individuals) (done)

1. Go to <https://storedeveloper.microsoft.com> and choose **Get started** for an individual
   developer. Sign in with the Microsoft account you want to own the app. Use a personal account,
   not a work one.
2. Fill in your name, address and contact details. Choose **Turkey** as the country. The country
   cannot be changed later.
3. Verify your identity when asked (a government ID and a selfie, through Microsoft's verification
   partner). There is no fee for individual accounts.
4. When the account is approved, you land in Partner Center: <https://partner.microsoft.com/dashboard>.

### 2. Reserve the name "Faustian" (done)

1. Partner Center → **Apps and games** → **New product** → **MSIX or PWA app**.
2. Type `Faustian`, check that it is available and choose **Reserve product name**.

### 3. The three identity values in the repository (done)

They come from the product's **Product management** → **Product identity** page, and are set as
repository **variables** (GitHub → **Settings** → **Secrets and variables** → **Actions** →
**Variables**). They are not secret: every package carries them.

| Partner Center shows | Repository variable | Value |
|---|---|---|
| Package/Identity/Name | `MSIX_IDENTITY_NAME` | `denizgolbas.Faustian` |
| Package/Identity/Publisher | `MSIX_PUBLISHER` | `CN=F0B441D1-D69E-4B96-8A78-2966F2347BA7` |
| Package/Properties/PublisherDisplayName | `MSIX_PUBLISHER_DISPLAY_NAME` | `denizgolbas` |

The workflows read them as `vars.MSIX_IDENTITY_NAME` and so on. A secret of the same name is used
when there is no variable. To change one:

```sh
gh variable set MSIX_PUBLISHER_DISPLAY_NAME --body 'denizgolbas'
```

CI's test certificate is made with `MSIX_PUBLISHER` as its subject, since a package installs only
when the two match. Without the variables (in a fork, or locally), packages are built with
placeholders (`Faustian.Local`, `CN=Faustian Local Build`). Those install in CI, but the Store
refuses them.

### 4. Build the package

Push a release tag as usual (`v2.0.0-beta.5`). When the **Release** run finishes, its **store** job
has an artifact named **microsoft-store**. The job's summary says which package version and identity
it used. Download the artifact from the run page, or with:

```sh
gh run download <run id> -n microsoft-store
```

It holds `Faustian-<version>.msixbundle` (upload this one) and the two `.msix` files inside it.

## The first submission (by hand)

Partner Center → **Apps and games** → **Faustian** → **Start your submission**. Fill in each
section:

### Pricing and availability

- **Markets:** all.
- **Visibility:** public.
- **Pricing:** free.

### Properties

- **Category:** Developer tools. No subcategory.
- **Privacy policy URL:** `https://denizgolbas.github.io/faustian/privacy/` (`site/privacy.html`).
- **Website:** `https://denizgolbas.github.io/faustian/`.
- **Support contact info:** `https://denizgolbas.github.io/faustian/support/` (`site/support.html`,
  which sends people to the issues).
- **Terms of use** (Store listings → Additional license terms, if you want them shown):
  `https://denizgolbas.github.io/faustian/terms/` (`site/terms.html`).
- **Product declarations:** leave the defaults. The package says it runs on Windows 11 or newer.
- **System requirements:** recommended memory 8 GB. Agent CLIs (Node.js 22 and the agents you use)
  are installed separately.

### Age ratings

Answer the IARC questionnaire truthfully:

- **Category:** "Productivity, utility, or developer tool". It is a code editor.
- **Violence, fear, sexual content, gambling, language, controlled substances:** no.
- **Users interact or exchange content:** yes. Users chat with AI agents and can open any web page
  in the editor's browser preview.
- **Shares location:** no.
- **Digital purchases:** no.

The expected outcome is the lowest age rating (3+ / Everyone), with notes such as "Users
Interact" and "Unrestricted Internet".

### Packages

Upload `Faustian-<version>.msixbundle`. Partner Center reads the identity, version, architectures
(x64, arm64) and capabilities from it. Under **Device family availability**, keep **Windows 10/11
Desktop** only.

### Store listings

Add **English (United States)** and **Turkish (Turkey)**. The package declares both languages.

- **Description** (English):

  > One editor for every coding agent. Run Claude Code, Codex, Gemini, OpenCode, DeepSeek,
  > Antigravity and Grok side by side, each with the account you pick. Faustian is VSCodium with
  > an agent workspace built in, so the editor itself is the one you already know.
  >
  > Faustian opens in a window built for agents: a dashboard of what runs, what waits for you
  > and how much each account has left, with your agents, projects, jobs and code one click
  > away. Its screens are in Turkish for now; the classic window is one setting away.
  >
  > The same chat screen for every agent, with diffs, permission cards and a composer. Several
  > Claude, Codex or Gemini sign-ins side by side, with plan and usage on each. Previews of the
  > images, PDFs, Markdown, spreadsheets and code the agent writes, and a browser beside the
  > chat. Follow chats and answer permissions from your phone, on the same Wi-Fi or through a
  > tunnel, end-to-end encrypted. Jobs that run on a schedule, within an allowlist and limits.
  > Projects split into work items, each in its own worktree; a finished item's chat closes by
  > itself. Agents that message and start each other through a built-in MCP server. A
  > `faustian` command for your terminal and scripts. Docker, Android emulators, history and
  > token statistics.
  >
  > Faustian runs the agent CLIs you install and sign in to yourself. It is not affiliated with
  > Anthropic, OpenAI, Google or Microsoft.

- **Description** (Turkish):

  > Her kodlama ajanı için tek editör. Claude Code, Codex, Gemini, OpenCode, DeepSeek,
  > Antigravity ve Grok'u yan yana, her birini seçtiğin hesapla çalıştır. Faustian, içinde bir
  > ajan çalışma alanı olan VSCodium'dur; editörün kendisi zaten bildiğin editör.
  >
  > Faustian ajanlar için yapılmış bir pencereyle açılır: neyin çalıştığını, seni neyin
  > beklediğini ve her hesapta ne kadar kaldığını gösteren bir pano; ajanların, projelerin,
  > işlerin ve kodun bir tık uzağında. Klasik pencereye tek bir ayarla dönebilirsin.
  >
  > Her ajan için aynı sohbet ekranı: farklar, izin kartları ve mesaj kutusu. Birden çok Claude,
  > Codex ya da Gemini hesabı yan yana, her birinde plan ve kullanım. Ajanın yazdığı resimler,
  > PDF'ler, Markdown, tablolar ve kod için önizleme, sohbetin yanında bir tarayıcı. Sohbetleri
  > telefonundan izle ve izin sorularını yanıtla; aynı Wi-Fi'da ya da bir tünel üzerinden, uçtan
  > uca şifreli. İzin listesi ve sınırlarla zamanında çalışan görevler. İşlere bölünmüş
  > projeler, her iş kendi çalışma ağacında; biten bir işin sohbeti kendiliğinden kapanır.
  > Yerleşik bir MCP sunucusuyla birbirine mesaj atan ve birbirini başlatan ajanlar. Terminalin
  > ve betiklerin için `faustian` komutu. Docker, Android emülatörleri, geçmiş ve token
  > istatistikleri.
  >
  > Faustian, senin kurup giriş yaptığın ajan CLI'larını çalıştırır. Anthropic, OpenAI, Google
  > ya da Microsoft ile bağlantılı değildir.

- **What's new in this version:** the release notes of the tag.
- **Product features:** the bold lead-ins of the README's feature list, one per line.
- **Screenshots** (desktop, PNG, 1366 × 768 to 3840 × 2160, up to 10): Microsoft's rules, the new
  window's screenshots in `store-screenshots/` with their order and captions, and when to use the
  site's pictures instead are in [`STORE-resubmit.md`](STORE-resubmit.md#screenshots).
- **Store logos:** optional. The Store uses the package's own logo.
- **Search terms:** coding agent, Claude Code, Codex, Gemini CLI, AI editor, VSCodium, MCP.
- **Copyright:** © Faustian contributors, MIT License.

### Submission options → restricted capabilities

Partner Center asks why the package needs its restricted capabilities. Paste these. The full
answers to Microsoft's questions are in `STORE-justification.md`; its short version is what goes in
the field (the first, longer text was cut off).

- **runFullTrust:**

  > Faustian is a desktop code editor (VSCodium, an Electron app) packaged as MSIX. It runs as a
  > full-trust desktop process: it opens and edits the user's files and folders anywhere on disk,
  > runs terminals, and starts the developer tools and AI coding agent command-line programs the
  > user installed (Claude Code, Codex, Gemini CLI, Node.js, git), as any code editor does.

- **unvirtualizedResources:** the short version at the end of `STORE-justification.md`. It links
  the full text, which is on GitHub once this file is on main.

### Notes for certification

> No account is needed to start Faustian: it opens as a code editor. Its agent features need an
> AI agent CLI such as Claude Code (npm install -g @anthropic-ai/claude-code) and the tester's own
> sign-in; everything else (the editor, terminals, previews) works without one. The "faustian" command
> is an app execution alias: run "faustian --help" in a new terminal. To see the write
> virtualization exclusions at work (unvirtualizedResources), follow point 4 of
> https://github.com/denizgolbas/faustian/blob/main/build/windows/STORE-justification.md

Then choose **Submit to the Store**. Certification usually takes one to three business days. When
the app is live, **Product identity** shows the Store link
(`https://apps.microsoft.com/detail/<Store ID>`). Then change the Windows line in the README and the
site's download section to point to it. That is not done yet on purpose.

## If the capability is refused again (plan B)

Set the repository variable `MSIX_VIRTUALIZATION` to `full` and tag a release (or run the release
again): `msix.ps1` then drops the exclusions and `unvirtualizedResources`, and the package declares
only `runFullTrust`, which needs no special approval for a desktop app. The store job's summary
says which kind it built. Upload that bundle, and remove the unvirtualizedResources text from
Submission options.

Faustian still works then, with these differences, all from writes that stay inside the package:

- **What keeps working:** the editor, terminals, chats, the agents and their sign-ins
  (`~\.claude`, `~\.codex`, `~\.gemini` and so on are outside `AppData`), accounts, jobs, the
  phone, and every tool installed outside Faustian (the package reads the real `AppData`).
- **`npm install -g` and `pip install` in Faustian's terminal or by an agent** land in the package's
  private copy (`%LOCALAPPDATA%\Packages\<family name>\LocalCache`): they work in Faustian only,
  and go when it is removed. An agent CLI that updates itself while running in Faustian leaves
  other terminals with the old or a partly removed version. The way round: install and update
  tools in a terminal outside Faustian.
- **`gh auth login` in Faustian** signs gh in for Faustian only.
- **PATH and other user variables set in Faustian** (`setx`, installers) are seen by Faustian only.

Say so in the Store description if you ship it ("install agent CLIs and other tools from a
terminal outside Faustian").

Not possible either way: a Win32 installer (MSI or EXE) in the Store must be signed with a CA
certificate, which is why the Store build is an MSIX. Letting the terminals break out of the
package (`PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY`) would need a native launcher around the
terminal and agent processes, and is not documented as a way out of virtualization.

## Updates afterwards

1. Tag a release as usual. The **Release** run builds the zip, the installer and the
   **microsoft-store** artifact.
2. Partner Center → Faustian → **Update** (a new submission copies the last one).
3. **Packages:** remove the old bundle, upload the new `.msixbundle`, and save.
4. **Store listings → What's new:** the new release notes.
5. **Submit.**

Updates are usually certified within a day. The Store installs them on users' computers by itself,
usually while Faustian is closed. Nothing in the app needs to change: the updater is off, and the
alarm and MCP command follow the alias. Users who also have the zip or setup install keep getting
GitHub's releases there. Both share chats, accounts and jobs (`~\.faustian`); editor settings are separate.

Which releases go to the Store is up to you. Each one must have a higher package version, so every
beta works, and so does only the stable releases. Partner Center's **package flights** can also
give pre-releases to a group of testers while everyone else gets the stable ones.

**After removing the app**, `~\.faustian` stays, as with the setup's uninstaller, and so do the
tools installed in the excluded folders. The Store build's editor settings go with the app. If jobs were scheduled, the "Faustian Jobs" task stays too. It finds no Faustian,
writes one line to `~\.faustian\jobs\tick.log` and ends. An MSIX package cannot run anything when
it is removed, so delete the task in Task Scheduler if you like.

## Later: automatic submissions (not built)

Once the first submission is through, later ones can be sent from the release workflow with the
Microsoft Store Developer CLI (`msstore`, set up in Actions by `microsoft/setup-msstore-cli`). It
uses the Partner Center submission API and needs:

1. A Microsoft Entra ID tenant linked to the Partner Center account. Partner Center → **Account
   settings** → **Tenants** → associate one. A free one comes with an Azure account.
2. An Entra ID application added in Partner Center → **User management** → **Microsoft Entra
   applications**, with the **Manager** role, and a client secret made for it.
3. Repository secrets: `PARTNER_CENTER_TENANT_ID`, `PARTNER_CENTER_CLIENT_ID`,
   `PARTNER_CENTER_CLIENT_SECRET` and `PARTNER_CENTER_SELLER_ID` (Account settings → Legal info
   → Developer). Also a variable `MSSTORE_PRODUCT_ID`: the Store ID from Product identity.
4. A step after the store job:
   `msstore reconfigure --tenantId … --clientId … --clientSecret … --sellerId …`, then
   `msstore publish store/Faustian-<version>.msixbundle --appId $MSSTORE_PRODUCT_ID`. This makes a
   submission from the previous one with the new package and commits it.

## Privacy policy

The text of `/privacy/` on the site (`site/privacy.html` is the one to change):

> **Faustian privacy policy**
>
> Faustian does not collect, store or send any personal information to its developer. There are no
> accounts with Faustian, no analytics and no telemetry. The editor is VSCodium, which has
> telemetry turned off.
>
> Your settings, chats, accounts and usage statistics stay on your computer
> (`%APPDATA%\Faustian` and `%USERPROFILE%\.faustian` on Windows).
>
> Faustian runs the AI agent programs you install and sign in to yourself, such as Claude Code,
> Codex or Gemini CLI. What you send to an agent goes to that agent's provider under the
> provider's own terms and privacy policy, not to Faustian.
>
> Other network connections Faustian makes:
>
> - When you turn on phone access, a tunnel through Cloudflare (cloudflared, downloaded from its
>   GitHub releases). What passes through it is end-to-end encrypted between your computer and
>   your phone.
> - Builds outside the app stores ask GitHub's public release list whether a newer version is
>   out. Nothing about you is sent. The Microsoft Store and Snap Store builds leave updates to the
>   store.
> - Extensions you install yourself follow their own policies.
>
> Questions: https://github.com/denizgolbas/faustian/issues
