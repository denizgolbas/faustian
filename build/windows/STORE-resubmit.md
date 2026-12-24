# Sending Faustian to the Microsoft Store again

## Özet (Türkçe)

Microsoft ilk paketi `unvirtualizedResources` yetkisi yüzünden reddetti, çünkü paket AppData ve
HKCU için sanallaştırmayı tamamen kapatıyordu. Yeni paket sanallaştırmayı açık bırakıyor. Yalnızca
npm, pip, gh klasörlerini ve `HKCU\Environment` anahtarını dışarıda tutuyor, ve Windows 11
istiyor. Yapman gerekenler sırasıyla:

1. PR #66'yı main'e birleştir. Destek, kullanım şartları ve gerekçe sayfalarının adresleri ancak o
   zaman açılır.
2. Bir sürüm etiketi bas ve Release çalışmasından **microsoft-store** dosyasını indir.
3. Partner Center'da yeni bir gönderim aç. Paketi yükle, adresleri gir. Aşağıdaki metinleri
   kopyala: yetki gerekçesi ve sertifika notu. Açıklamaya "Windows 11 gerekir" satırını ekle.
4. `store-screenshots/` klasöründeki 7 ekran görüntüsünü sırasıyla yükle, altyazıları
   aşağıdaki tablodan al. Yeni pencere 2.0.0-beta.20'den beri varsayılan olarak açık, yani o
   sürümden ya da daha yenisinden yapılan pakette Faustian bu pencereyle açılıyor.
5. Gönder. Yine sorarlarsa `STORE-justification.md` dosyasındaki ilgili maddeyi gösterirsin. Yine
   reddederlerse B planı var: `MSIX_VIRTUALIZATION=full` ile yetki istemeyen paketi yaparsın.

The rest of this guide is the same in English, step by step. `STORE.md` explains the package
itself.

## Before you start

1. **Merge PR #66 into main.** The submission links three pages that only exist after the merge.
   Until then they answer 404:
   - <https://denizgolbas.github.io/faustian/support/>
   - <https://denizgolbas.github.io/faustian/terms/>
   - <https://github.com/denizgolbas/faustian/blob/main/build/windows/STORE-justification.md>

   Open each one in a browser once the site has been deployed.
2. **Build the package.** Push a release tag (for example `v2.0.0-beta.6`). Leave the repository
   variable `MSIX_VIRTUALIZATION` unset (or set it to `targeted`). When the **Release** run ends,
   open its **store** job. Its summary must say *targeted exclusions, with unvirtualizedResources*.
   Then
   download the **microsoft-store** artifact:

   ```sh
   gh run download <run id> -n microsoft-store
   ```

   Upload `Faustian-<version>.msixbundle` from it. Its version must be higher than the version of
   the denied package.

## In Partner Center, in this order

Go to <https://partner.microsoft.com/dashboard> → **Apps and games** → **Faustian**. Open the
submission that failed, or choose **Update** or **Start your submission** to make a new one. A new
submission copies the last one, so most pages only need a check.

### 1. Packages

- Remove the old bundle and upload the new `.msixbundle`.
- Partner Center should list x64 and arm64. Under capabilities it should show `runFullTrust` and
  `unvirtualizedResources`.
- **Device family availability:** keep **Windows 10/11 Desktop** only. The package itself sets
  the minimum to Windows 11 (`MinVersion 10.0.22000.0`), so Windows 10 PCs will not be offered it.
- Save.

### 2. Properties

| Field | Value |
|---|---|
| Category | Developer tools |
| Privacy policy URL | `https://denizgolbas.github.io/faustian/privacy/` |
| Website | `https://denizgolbas.github.io/faustian/` |
| Support contact info | `https://denizgolbas.github.io/faustian/support/` |
| System requirements, minimum | Note "Windows 11" if the form has a free-text field. Recommended memory: 8 GB |

Save.

### 3. Store listings (English, then Turkish)

Open each language one at a time. Each language needs its own screenshots and captions.

- **Description.** Keep the text from `STORE.md` → *Store listings*, and add these lines at the
  end:

  English:

  > Requires Windows 11.
  >
  > Faustian opens in its new window: a dashboard with your agents, projects, jobs and
  > accounts. Its screens are in Turkish for now. To go back to the classic window, open
  > Ayarlar (the settings button at the top right) and turn off "Yeni Faustian penceresi".

  Turkish:

  > Windows 11 gerekir.
  >
  > Faustian yeni penceresiyle açılır: ajanların, projelerin, işlerin ve hesapların bir arada
  > olduğu bir pano. Klasik pencereye dönmek için Ayarlar'ı aç (sağ üstteki ayarlar düğmesi) ve "Yeni
  > Faustian penceresi"ni kapat.

  The new window is on by default since 2.0.0-beta.20 (PR #79). For an older package, leave
  these lines out. Write the Windows 11 line in every case.
- **What's new in this version:** the release notes of the tag. You can add one line: "Now
  requires Windows 11."
- **Screenshots:** see the next section.
- **Additional license terms** (optional): `https://denizgolbas.github.io/faustian/terms/`.
- Everything else (search terms, copyright, product features) stays as in `STORE.md`.

Save each language.

### 4. Submission options

**Restricted capabilities.** Paste one text per capability.

- **runFullTrust:**

  > Faustian is a desktop code editor (VSCodium, an Electron app) packaged as MSIX. It runs as a
  > full-trust desktop process: it opens and edits the user's files and folders anywhere on disk,
  > runs terminals, and starts the developer tools and AI coding agent command-line programs the
  > user installed (Claude Code, Codex, Gemini CLI, Node.js, git), as any code editor does.

- **unvirtualizedResources** (under 500 characters):

  > Faustian is a code editor whose terminals and AI agents run the user's dev tools. Write
  > virtualization stays on; targeted exclusions (Windows 11) cover only %APPDATA%\npm,
  > %APPDATA%\Python, %LOCALAPPDATA%\Programs\Python, %APPDATA%\GitHub CLI and HKCU\Environment,
  > so global npm/pip installs, gh sign-in and PATH changes reach other terminals. No elevation.
  > Full answers to all 8 points:
  > https://github.com/denizgolbas/faustian/blob/main/build/windows/STORE-justification.md

  If the field cuts it off, use the shorter one:

  > Targeted exclusions only (npm, pip, gh folders, HKCU\Environment); write virtualization stays on.
  > Full justification:
  > https://github.com/denizgolbas/faustian/blob/main/build/windows/STORE-justification.md

  Paste each quote as one paragraph, without the `>` signs. The line breaks here are only for
  reading.

**Notes for certification.** This tells the reviewer what changed since the denial:

> Resubmission after the 10.6.3 (unvirtualizedResources) denial. This package no longer disables
> write virtualization: it keeps it on and excludes only four AppData folders (npm, pip, GitHub
> CLI) and HKCU\Environment, with flexible virtualization, and requires Windows 11. Answers to the
> 8 points of the report, with a step-by-step test (point 4):
> https://github.com/denizgolbas/faustian/blob/main/build/windows/STORE-justification.md
>
> No account is needed to start Faustian: it opens as a code editor. Its agent features need an AI
> agent CLI such as Claude Code (npm install -g @anthropic-ai/claude-code) and the tester's own
> sign-in; everything else (the editor, terminals, previews) works without one. The "faustian"
> command is an app execution alias: run "faustian --help" in a new terminal.

Save.

### 5. Pricing and availability, and Age ratings

Nothing changes. Open each page once to check it still has a green tick.

### 6. Submit

Choose **Submit to the Store**. Certification usually takes one to three business days, and a
capability review can take longer. Partner Center emails you when it ends.

## Screenshots

### Microsoft's rules

From *Screenshots and images for your MSIX app*
(<https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/screenshots-and-images>,
checked in December 2026):

- **Format:** PNG, at most 50 MB each.
- **Desktop size:** at least 1366 × 768, at most 3840 × 2160 (4K). Landscape or portrait.
- **Count:** at least 1 and at most 10 desktop screenshots. Microsoft suggests 4 or more.
- **Captions:** optional, 200 characters or less, one per screenshot.
- **Order:** the Store shows them in the order you upload them. You can drag to reorder.
- **Per language:** each Store listing language has its own screenshots and captions.
- **Content:** show the app itself. Keep the important part in the top two thirds. Do not add
  logos or marketing text on top. Avoid images that are almost all white or all black.
- The Store may refuse screenshots that do not show the app the package installs.

### What is in `store-screenshots/`

Seven screenshots of the new Faustian window, 3200 × 1800 PNG. They were taken on a Mac from a
build of main (with PR #71, #72 and #74), at 1600 × 900 points and 2× scale, which is inside the
desktop limits. They come from a demo setup: sample project, scripted agent, no real names, email
addresses or computer names (the computer is called "MacBook Pro"), and a demo memory reading
(12.8 of 32 GB) instead of the Mac's own. The macOS window frame is not in them, only the app's
content, which looks the same on Windows. In shot 3 the page inside the browser card is the demo
shop as the agent's browser drew it, added to the picture afterwards: the screen capture cannot
record the browser's own view.

Faustian opens in the new window by default since 2.0.0-beta.20 (`faustian.shell.enabled`, PR
#79). The window is in Turkish only for now, so the screenshots show Turkish UI.

**Use them with a package that opens in the new window**: one built from 2.0.0-beta.20 or a
later tag (PR #79). An older package does not open in it, and the Store may refuse screenshots of
something the app does not show. For an older package, use the pictures from the site instead:

```sh
mkdir -p store-shots
for n in overview chat docker mcp stats preview; do sips -s format png "site/images/$n.webp" --out "store-shots/$n.png"; done
```

Their captions are the alt texts on the site. With the new screenshots, add the description
lines about the new window above. For the English listing, use the same files (the
window is not translated yet) or the site pictures.

### Order and captions

Upload them in this order. Each caption is under 200 characters.

| # | File | Caption (English) | Caption (Turkish) |
|---|---|---|---|
| 1 | `01-dashboard-agents-and-account-usage.png` | Every agent at a glance: what each one is doing, what is waiting for you, and how much of each account is used. | Bütün ajanlar tek bakışta: her biri ne yapıyor, seni ne bekliyor ve her hesabın ne kadarı kullanıldı. |
| 2 | `02-approve-agent-commands-in-one-click.png` | Approve or refuse an agent's command in one click, before it runs. | Bir ajanın komutuna, çalışmadan önce tek tıkla izin ver ya da reddet. |
| 3 | `03-agent-tests-your-app-in-its-own-browser.png` | An agent opens your dev server in its own browser, right beside the chat. You see what it sees and can stop it at any time. | Ajan, geliştirme sunucunu sohbetin hemen yanında kendi tarayıcısında açar. Onun gördüğünü görürsün, istediğin an durdurabilirsin. |
| 4 | `04-one-bar-for-tasks-chats-and-files.png` | One bar for everything: give a new agent a task, or find a chat, a file or a project. | Her şey için tek çubuk: yeni bir ajana iş ver ya da bir sohbet, dosya veya proje bul. |
| 5 | `05-project-plan-and-review-queue.png` | Split a project into tasks, let agents work on them, and review what they did. | Bir projeyi işlere böl, ajanlara yaptır ve yaptıklarını gözden geçir. |
| 6 | `06-scheduled-jobs.png` | Scheduled jobs: an agent runs a task every weekday morning, even while Faustian is closed. | Zamanlanmış işler: bir ajan her hafta içi sabah bir işi yapar, Faustian kapalıyken bile. |
| 7 | `07-accounts-and-usage-forecast.png` | Several accounts side by side, with their usage and when each one will run out at this pace. | Birden çok hesap yan yana; kullanımları ve bu hızla ne zaman dolacakları. |

The first one matters most: it is the one people see first on the product page.

## If they ask again

A question from certification comes in the certification report: by email, and on the
submission's page in Partner Center. If the report has a way to reply, reply there. Otherwise
answer in **Notes for certification** of the next submission. To reach a person, open a support
request from Partner Center's help menu (the **?** at the top right) and give the submission ID.

Each likely question has an answer in `STORE-justification.md`. Copy the part they ask about and
add the link:

| They ask | Point | In short |
|---|---|---|
| Why is the capability needed at all? | 1 | Global installs, sign-ins and PATH changes made in Faustian's terminals must reach other terminals. |
| Which folders and keys exactly? | 2 | Four AppData folders and `HKCU\Environment`, nothing else. |
| Can you do without it, or with only one of them? | 3 | Neither kind of virtualization is turned off any more. The exclusions are the smallest set, and each covers a separate failure. |
| Show us. | 4 | A step-by-step test with `npm install -g cowsay` and a user variable. |
| Do agents change things on their own? | 5 | By default only after the user says yes on a permission card. Automatic modes are off until the user turns them on, per chat. |
| Credentials and tokens? | 6 | Each agent CLI signs itself in and keeps the sign-in outside AppData. Faustian has no account and never asks for passwords. |
| Does it elevate? | 7 | No. Nothing asks for administrator rights. |
| Website, support, privacy, terms? | 8 | The four URLs above. |

If they want a smaller list, you can drop `%APPDATA%\Python` and
`%LOCALAPPDATA%\Programs\Python` (pip). Then pip installs made in Faustian stay inside the
package. Edit `build/windows/msix/AppxManifest.xml`, `STORE-justification.md` and
`extension/test/msstore.test.js` together, since the test checks that they match.

## If they refuse again (plan B)

Ship without the capability. `STORE.md` → *If the capability is refused again (plan B)* has the
details. In short:

1. Set the repository variable: `gh variable set MSIX_VIRTUALIZATION --body full`.
2. Tag a new release (the package version must be higher again). The store job's summary must
   now say *full write virtualization, no unvirtualizedResources (plan B)*.
3. In a new submission, upload that bundle. In **Submission options**, delete the
   unvirtualizedResources text. Partner Center should now list only `runFullTrust`.
4. Add a line to the description:

   > Install agent CLIs and other command-line tools from a terminal outside Faustian. Tools
   > installed from Faustian's own terminal are seen by Faustian only.

   Turkish:

   > Ajan CLI'larını ve diğer komut satırı araçlarını Faustian dışındaki bir terminalden kur.
   > Faustian'ın kendi terminalinden kurulan araçları yalnız Faustian görür.

5. Change the Notes for certification to say that the package no longer declares
   unvirtualizedResources, and submit.

To go back to the exclusions later, delete the variable (`gh variable delete
MSIX_VIRTUALIZATION`).
