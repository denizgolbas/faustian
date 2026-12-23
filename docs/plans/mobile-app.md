# Plan: a Faustian app for iPhone and Android

Status: milestones M1 and the first part of M2 are built (see *Built*); the rest of M2 and M3 to M6 are not. The store accounts and keys (*Left for the owner*) are not made yet.

**About the toolkit.** The owner asked for this by voice, in Turkish. "Expo" (React Native with Expo's tools) is how the request was read. The plan is written for Expo. Where plain React Native or fully native Swift and Kotlin apps would change something, it says so (see *If not Expo*).

## Built

**M1** (December 2026):

- `mobile/`: an Expo SDK 58 app with Expo Router. Pairing by QR code (`expo-camera`) or a pasted link, also `faustian:///pair?link=<pairing link>` from another app or a simulator. The six-digit compare code while the computer asks. Keys and computers in the Keychain / Keystore (`WHEN_UNLOCKED_THIS_DEVICE_ONLY`). The computers list, a computer's chats (by window, waiting first, pull to refresh, *Forget*), and a plain read-only view of a followed chat (M2 replaces it with the native timeline). Reconnecting on return to the foreground. English and Turkish, including the permission texts.
- `mobile/src/link/`: the connection, the handshake and the channel in TypeScript, without any screen, so the same code runs in Node for the tests. `mobile/modules/faustian-crypto/`: CryptoKit on iOS; `@noble` elsewhere. At start the app checks CryptoKit against the vectors and falls back to `@noble` if it ever disagreed (it does not).
- The hub (*Changes to the hub*, items 1 and 2): `client` in `pair` and `hello`, kept only after the phone proves its key; `api: 2` and `features` in `ready`; *Phone Devices* says "iPhone app" or "Android app".
- `extension/test/remote-vectors.json` (made by `remote-vectors.make.js`), checked by `remote-crypto.test.js` against the hub and the page, and by the app's tests.
- Tests: `npm test` in `mobile/` runs the crypto vectors, the pairing-link parser, and the link against a real hub process with a fake window (pairing with the compare code, a wrong key, a refusal, chats, follow and updates, post and the allowlist, a fresh handshake, revoking).
- `mobile/scripts/fake-computer.js`: a real hub with a fake window and three chats, approving pairing by itself, for trying the app without the editor.
- CI: `.github/workflows/mobile.yml` (types, lint, tests; an iOS simulator build that checks the privacy manifest and the export answer; an Android debug build).
- Tried by hand in the iPhone 17 Pro simulator (iOS 26.5): pairing, the chats, a chat, a restart that reconnects from the Keychain, CryptoKit in use.

**Limits** (after M1, asked for by the owner): the accounts' usage limits on the phone, as the editor's accounts panel shows them.
- The window's answer to `accounts` (`remote/client.js`) carries each account's plan, limits (5-hour, weekly, a model's own) with their reset times, and why a reading is missing, through `usage.js` `shownStatus`, which `remote/machines-window.js` uses too. Never the email, the sign-in or a folder. The hub tells phones `usage` in `features`; MCP clients get the same through `list_accounts`.
- The phone page and the app show a *Limits* section under a computer's chats, read when connected and once a minute after (the editor reads the services every few minutes). The page's *New agent* list shows each account's limits on one line.
- Tests: `mcp-server.test.js` (what the window sends, and what it never sends), the app's `usage.test.ts` and its hub test.

**M2, first part** (December 2026):
- The native timeline (`mobile/src/chat/`): every item kind of the snapshot (user, agent, thought, tool with its input and output or its diff, subagent, MCP, sign-in, compaction, plan, permission, notice), drawn as `extension/media/chat.js` and `media/steps.js` draw them. Markdown is read by `marked`'s lexer only and drawn as native text (code blocks, lists, tasks, quotes, tables, links to web pages only); no web view, no HTML.
- The composer: Send, Stop while the agent works (also in the header), a photo from the library or the camera (`upload`, then the path goes in the message), the model and effort, the mode, Faustian's auto-approve, the context used, and the queued messages with *remove* and *send now*. Choosing a mode or auto-approve that lets the agent act without asking asks first, as the page does.
- The waiting permission question as a sheet over the chat, with *Later*; the card in the timeline answers it too.
- The sign-in card never signs in: it says to sign in on the computer (3.1).
- The words of the timeline come from the editor (`mobile/scripts/words.js` writes `src/chat/words.json`; a test fails when they part ways), in the phone's language.
- Tests: the model and the Markdown reader in Node, the timeline drawn from `src/chat/fixtures/all-kinds.json` (every kind, the shapes `session.js` makes), and photo upload and every chat action through a real hub. `scripts/fake-computer.js` serves the fixture and acts out what the phone sends.
- Seen working in the iOS simulator against the fake computer: every kind drawn, the permission sheet with *Later*, *Allow* answering and the reply streaming in, sending a message, the mode sheet, and the "act without asking?" question after *Bypass permissions*. Not seen yet: the keyboard pushing the composer up (the simulator shows no keyboard), a photo upload by hand, and the Android build with the image picker.
- Not yet in M2: new agent, previews, `ui` in updates, Maestro flows, TestFlight and Play internal testing (they need the owner's accounts).
- Found on the way: the page took a model option for a mode (`model` contains `mode`) and could ask "act without asking?" for a model named *auto*; fixed in both.

**M2, second part** (December 2026):
- Seen by hand since the first part, in an iOS 26.5 simulator against the fake computer: the keyboard pushes the composer up and sits right under it; a photo picked from the library reaches the computer and its path goes in the message. Two faults showed and are fixed: the photo picker did not open on iOS (a sheet's choice is now acted on once the sheet is gone), and an iPhone's HEIC photo is now asked for as a JPEG.
- Long chats open as on the page: the app says `z` and `tail` in `auth`, unpacks compressed messages (`fflate`, pure JavaScript) and takes a chat's end first and the rest after it. A test follows a 200-item chat through a real hub.
- `ui` in updates: the hub adds the version of the item kinds (`PHONE_UI` in `remote/hub.js`) to every `update` for a phone. The app knows the newest it draws (`KNOWN_UI`); when the computer is ahead, the chat says to update the app, and a kind it does not know shows as plain text.
- New agent (`mobile/src/app/new.tsx`), from the top of a computer's chats: the account (with its limits on one line), then a known project or any folder under the home folder, then the chat opens. The same `accounts`, `folders` and `start` calls as the page.
- Previews (`mobile/src/app/previews/`, `file.tsx`, `src/files/`): *Files* in a chat's header lists what the agent touched or pointed at, then recent pictures and documents of its folders; a file a step read or changed opens from the step. Drawn natively and read only: text in numbered lines, Markdown through the chat's reader, pictures, tables. No web view was added, so an HTML file shows as its source, an SVG is not drawn, and a PDF says it cannot be shown yet. The simulator's live screen stays out, as the plan says. The computer's path rules decide what may be read; a test checks that the hub refuses a `.env` before the window is asked, and that a picture sent in chunks arrives whole.
- Seen in the iOS 26.5 simulator against the fake computer (which now answers `folders`, `start`, `previews` and `file`): a new agent started in a folder and its chat opened; the file list; a Markdown file, an 80-line source file, a table and a picture.
- Maestro flows (`mobile/.maestro/`, run by `node scripts/e2e.js`): first run and pairing from a link, a message typed with the keyboard up and its reply, the permission sheet with *Later* and the card's *Allow*, a new agent, a chat's files, and the camera refused. They run against the fake computer, which hands out a fresh pairing link on request; the built-in demo of M4 can take its place later. They find things by test id, so they pass in English and Turkish. The Mobile workflow's `ios` job now makes a release build and runs them on a simulator.

Decided while building:
- **Expo Router decodes a deep link before reading it**, so the pairing link's fragment arrives as a parameter named `#`; the pair screen puts it back.
- **The Android build allows clear-text traffic** (`usesCleartextTraffic`), since Same Wi-Fi connections are `ws://` to a LAN address. Their content is end-to-end encrypted; Android's network security config cannot name IP ranges.
- **The link's tests run in plain Node** (a Jest project without the React Native preset), because the preset replaces `fetch` with a stub.

## Goal

A free app for iPhone and Android that does what the phone page does today, and what a web page cannot:

- pair with a computer by scanning its QR code inside the app;
- keep each computer's key in the Keychain (iOS) or the Keystore (Android), not in a browser's storage;
- a notification when a chat waits for permission or finishes a turn, even when the app is closed;
- reconnect by itself, and find the computer again on the local network when its address changes;
- send a photo, a screenshot, a link or text to a chat from any app's share sheet;
- the chat list and the chats in native screens, with native permission cards;
- later: a widget and a Live Activity for a running turn.

The app is accepted in Apple's App Store and in Google Play. Getting it through App Review is a requirement of the design, not a step at the end. Most decisions below are taken with review in mind, and *App Store review* explains each.

Not in scope (first release):
- editing files from the phone;
- the live screen of a simulator or emulator (`simWatch`, see *What stays out*);
- iPad-specific layouts (the app runs on iPad as an iPhone app at first);
- watchOS, Wear OS, CarPlay;
- anything that runs an agent on the phone itself.

## What exists to build on

- **The protocol is already a client protocol.** The hub (`extension/remote/hub.js`) speaks to phones over a WebSocket. After a short handshake, every frame is encrypted end to end. The calls are `list`, `follow` / `unfollow`, `post` (with the `POSTABLE` allowlist), `upload`, `previews` / `file` (read-only files, sent in chunks), `accounts`, `folders` and `start`. The hub pushes `ready`, `chats`, `update`, `addresses`, `chunk` and `reply`. The app speaks the same protocol. The hub needs only small additions (see *Changes to the hub*).
- **The encryption is plain, documented JavaScript.** `extension/media/remote/crypto.js` implements X25519 (RFC 7748), HKDF-SHA256 (RFC 5869) and ChaCha20-Poly1305 (RFC 8439) without WebCrypto. `extension/test/remote-crypto.test.js` checks it against Node and RFC vectors. The handshake is: `hello`/`pair` with a 16-byte nonce from each side, session keys from HKDF over the X25519 secret, salted with both nonces (`faustian-remote-1 phone->hub` and `hub->phone`), and a frame counter as the nonce. A frame out of order closes the connection.
- **Pairing data is in the QR code's fragment:** `<page>#a=<addresses>&c=<one-time code>&h=<fingerprint of the computer's key>`. The app reads the same link. It asks the computer for its public key (`GET /k`) and checks it against the fingerprint, as the page does.
- **The computer already has mDNS** (`extension/remote/mdns.js`): `_faustian._tcp`, under a name that changes every day and that only a holder of the computer's public key can work out. Today it is advertised for linked computers only.
- **The chat's data is a snapshot.** The editor's chat screen (`extension/media/chat.js`, `steps.js`, `md.js`) draws a chat from `update` messages that carry `session.snapshot()`. The phone page runs that screen in a frame. The app draws the same snapshot natively.
- **Accounts and stores.** macOS builds are signed and notarized (`build/macos/`), so there is an Apple Developer Program membership. The Microsoft Store submission (`build/windows/STORE.md`) is the model for the store write-ups here. The privacy policy (`site/privacy.html`) says nothing is collected, and the app must keep that true.

## Native, and what is not

Apple refuses apps that are a website in a wrapper (guideline 4.2, *Minimum functionality*). It also has rules for "remote desktop clients" that mirror specific software from a computer (4.2.7). Both are answered by the same decision: **the app is a native client of the computer's protocol, not a view of the phone page.**

| Part | Native or web | Why |
| --- | --- | --- |
| Computers, pairing, QR scanner, settings | native | camera, Keychain, local network; nothing to share with the page |
| Chat list | native | the core screen; badges and states from `chats` |
| Chat timeline | **native**, drawn from the snapshot | the main reason a reviewer could call it a wrapped website, or a mirror of the editor's screen (4.2.7). Drawing the data natively makes it a client, like a mail or SSH app |
| Permission cards, plans, questions | native sheets with large buttons | the most used action; needs haptics and Face ID for risky answers |
| Composer | native | photo picker, camera, dictation, share-sheet input |
| Code blocks and diffs | native views; syntax colours from a JS highlighter's tokens | read-only |
| File previews | native for text, images and PDF; a **local** web view only for Markdown and HTML files of the project | the web view loads only content the app put there; it never loads a remote page or script |
| Live Activity, widget | native (SwiftUI and Kotlin) | system surfaces |

So no screen of the app is a remote web page. The one web view shows a file's contents, as a mail app shows an HTML mail. The app ships every line of code it runs, which also answers 2.5.2 (see below).

Drawing the timeline natively is the largest single piece of work here. It is what makes the review case solid, so it is not cut. To keep it in step with the editor, the snapshot's item kinds get a version (see *Changes to the hub*), and an item kind the app does not know is shown as a plain row ("A step this app cannot show yet. Open it on the computer.") rather than breaking the chat.

## What the app adds over the page

Each of these is something the page cannot do, or does badly. Together they are the answer to 4.2.

1. **Pairing in the app.** A QR scanner on the first screen. Pasting a pairing link works too, for accessibility and for review.
2. **Keys in the Keychain / Keystore.** One X25519 key per computer, `WHEN_UNLOCKED_THIS_DEVICE_ONLY` / hardware-backed where possible, never in backups. Optional Face ID or fingerprint to open the app or to answer risky permission cards.
3. **Notifications** (the main reason to install it):
   - "Deli Recep is waiting for your permission" (with *Allow* and *Deny* actions, later);
   - "Deli Recep finished" with the turn's last line;
   - a quick tunnel's new address, so the app follows it.

   The text is encrypted end to end; see *Notifications without a server that reads them*.
4. **Finding the computer again.** On the local network the app browses `_faustian._tcp` and recognises its computer by the day's name (`mdns.js`'s `tag`), so a new IP address after a router restart costs nothing.
5. **Reconnecting.** On return to the foreground, on a network change and on a notification tap. iOS does not let an app hold a socket in the background, and the app does not try to; notifications do that job.
6. **Share sheet.** Share a photo, a screenshot, a file, a link or text from any app; pick the computer and the chat (or *New agent*); it arrives as an `upload` or a message draft.
7. **Several computers**, with a switcher, as the page has.
8. **Haptics, Dynamic Type, VoiceOver and TalkBack**, dark and light themes, Turkish and English (the page's two languages).
9. **Later:** a Home Screen widget ("2 chats wait for you"), a Live Activity for a running turn, Siri / App Shortcuts ("Ask Deli Recep …"), and notification actions that answer a permission card from the lock screen after Face ID.

## Notifications without a server that reads them

The computer is the only server Faustian has. Sending a notification to an iPhone needs Apple's push service (APNs), signed with a key (`.p8`) that belongs to the developer's team. An Android phone needs Firebase Cloud Messaging (FCM), with a service account of the developer's Firebase project. Neither secret can ship inside an open-source desktop app: anyone could take it, and Apple's terms do not allow handing it out.

So a **push relay** is needed: a very small service that holds the APNs key and the FCM credentials and forwards pushes. The plan makes it unable to read or keep anything.

- **What the computer sends the relay:** the phone's push token, the platform, a collapse id, an expiry and a ciphertext. Nothing else.
- **The ciphertext.** At pairing, the phone and the computer already share an X25519 secret. Both derive a push key from it: `HKDF(shared, salt = device id, info = "faustian-push-1")`. The computer seals the notification with ChaCha20-Poly1305 and a random 12-byte nonce. The relay sees bytes.
- **What the phone shows.**
  - iOS: the push is an alert with `mutable-content: 1` and a neutral text ("A chat on your computer needs you"). A **Notification Service Extension** in the app opens the ciphertext with the push key, kept in the Keychain under the app's access group, and replaces the text: "Deli Recep is waiting for your permission". If anything fails, the neutral text stays.
  - Android: a high-priority FCM data message. The app's messaging service opens it and posts the notification itself.
- **What the relay keeps:** nothing. No database, no request logs, the token used only to send. It counts requests per token and per IP in memory for rate limits.
- **Abuse.** A push token is known only to the phone and the computers it paired with (it is sent over the encrypted channel). To make a leaked token useless, the phone registers with the relay once and gets back a random relay id and secret, and the computer must sign each request with that secret (HMAC). The relay then keeps only `relay id → token`, which is still not about the person. It is done from the start (decision 4).
- **Where it runs.** A Cloudflare Worker, about 150 lines, in this repository (`relay/push/`), deployed from CI. The free plan allows 100,000 requests a day and 10 ms of CPU per request ([Workers limits](https://developers.cloudflare.com/workers/platform/limits/)), far above what notifications need. The APNs token (a JWT signed with ES256) and the FCM access token are made once and reused for their lifetime, so a request does little work. APNs speaks only HTTP/2; whether a Worker's `fetch` reaches it is the first thing M3 checks (a Workers port of `apns2` exists: [`@fivesheepco/cloudflare-apns2`](https://npmjs.com/package/@fivesheepco/cloudflare-apns2)). If it does not, the same code runs on any small Node host. The source being public is part of the privacy case.
- **Turning it off.** `faustian.remote.pushRelay` on the computer, default our relay; empty means no notifications. Someone can run their own Worker and point both sides at it.

The alternative considered was **Expo's push service**, which needs no server of ours: the APNs key and FCM credentials are uploaded to Expo, and the computer sends to Expo's API with an Expo push token ([sending](https://docs.expo.dev/push-notifications/sending-notifications/)). It was not chosen for three reasons. A third party would hold the tokens and handle every push (Expo says content is kept "only in memory and in message queues", [FAQ](https://docs.expo.dev/push-notifications/faq/)), which is harder to square with "nothing about you is collected" and with a "Data Not Collected" label. Without Expo's "enhanced security" access token anyone holding a push token can send to it, and that access token could not be kept secret on every user's computer. And the app would depend on an outside service's rules. It stays the fallback if running a Worker is not wanted; the payload would be encrypted the same way.

**What is sent, and when.** The hub decides, since it sees every chat:

| Event | Sent when | Content (encrypted) |
| --- | --- | --- |
| waiting for permission | a chat enters `permission` | computer, chat nickname, tool name, the action in one line ("run `npm test`") |
| turn finished | a turn ends after running more than 30 seconds | nickname, first line of the last reply |
| error | a chat enters `error` | nickname, short reason |
| new address | a quick tunnel's address changes | the addresses (iOS: the extension saves them to the app group, so the app reconnects without a scan) |

No notification is sent for a chat the app has open in the foreground (the app tells the hub with `presence`). Each kind can be turned off per computer in the app. Permission notifications use the *time-sensitive* level on iOS (it needs the Time Sensitive Notifications capability, not an approval from Apple), and the user can turn that off.

## App Store review

Checked on 20 December 2026 against the [App Review Guidelines](https://developer.apple.com/app-store/review/guidelines/) (last updated 16 October 2026) and Apple's related pages, linked below. Guidelines change several times a year (November 2025: third-party AI in 5.1.2(i), other developers' brands in 4.1(c); October 2026: 2.3.14 and 2.5.19), so this section is read again before each submission.

### What the app is, in Apple's terms

A **companion and remote control for the user's own computer**, like an SSH client or a home server's app. Everything that runs, runs on the user's computer, under accounts the user made there. The app shows structured data from that computer and sends it the user's answers. It does not stream a screen, run code, sell anything, or have accounts.

The listing, the review notes and the app's first screen all use these words. Never "remote desktop", never "AI chatbot".

### 4.2: Minimum functionality

> "Your app should include features, content, and UI that elevate it beyond a repackaged website."

The app has no web content of its own. Its screens are native (see *Native, and what is not*), and it does what a site cannot: camera pairing, Keychain keys, encrypted notifications, Bonjour discovery, the share sheet, Face ID. 4.2.2 (not "web clippings, content aggregators, or a collection of links") does not touch it.

> 4.2.3(i): "Your app should work on its own without requiring installation of another app to function."

This is a real risk, since the app needs Faustian on a computer. Precedents pass it because the other program is on another device, which is what a companion app is (every remote-desktop, SSH, NAS and smart-home app). The **built-in demo** makes the app usable on its own, and the review notes say why the computer is needed.

### 4.2.7: Remote desktop clients

> "If your remote desktop app acts as a mirror of specific software or services rather than a generic mirror of the host device, it must comply with the following: (a) The app must only connect to a user-owned host device that is a personal computer or dedicated game console owned by the user, and both the host device and client must be connected on a local and LAN-based network. (b) Any software or services appearing in the client are fully executed on the host device, rendered on the screen of the host device, and may not use APIs or platform features beyond what is required to stream the Remote Desktop. (c) All account creation and management must be initiated from the host device. (d) The UI appearing on the client does not resemble an iOS or App Store view, does not provide a store-like interface, … (e) Thin clients for cloud-based apps are not appropriate for the App Store."

This is the guideline most likely to be read against the app, because (a) asks for the same local network and the app also works through a Cloudflare tunnel. The plan's answer:

- **The app is not a mirror.** It streams no pixels and draws no screen of the computer's. It draws data with its own native UI, as a mail app draws mail from a server. That is why the timeline is native and why the simulator's live screen stays out (it *would* be a mirror, and of an iOS screen, against (d)).
- **The rest of 4.2.7 is met anyway:** the host is the user's own personal computer; agents run fully there; accounts are made and managed only there (c) (the app has no sign-in button for agents); nothing is browsed or sold (d); there is no cloud service behind the app (e).
- **The tunnel is optional.** Same Wi-Fi is the default; the tunnel is a setting on the computer.
- **Precedents that work over the internet**, on the Store today: *Happy: Codex & Claude Code App* ([id6748571505](https://apps.apple.com/app/id6748571505)), a companion for coding agents with QR pairing, end-to-end encryption and push notifications for permissions; *Omnara* ([id6748426727](https://apps.apple.com/app/id6748426727)); *CC Pocket* ([id6759188790](https://apps.apple.com/au/app/id6759188790)); *Moshi* ([id6757859949](https://apps.apple.com/app/id6757859949)); SSH clients *Termius* ([id549039908](https://apps.apple.com/app/id549039908)), *Blink Shell* ([id1594898306](https://apps.apple.com/app/id1594898306)) and *Prompt 3* ([id1594420480](https://apps.apple.com/app/id1594420480)); remote desktops *Windows App* ([id714464092](https://apps.apple.com/app/id714464092)), *Jump Desktop* ([id364876095](https://apps.apple.com/app/id364876095)) and *Screens 5* ([id1663047912](https://apps.apple.com/app/id1663047912)). The makers of the agents do the same in their own apps: [Remote Control in the Claude app](https://code.claude.com/docs/en/remote-control) and [Codex in the ChatGPT app](https://openai.com/index/work-with-codex-from-anywhere/).

### 2.5.2 and 4.7: Code that runs elsewhere

> 2.5.2: apps "may not … download, install, or execute code which introduces or changes features or functionality of the app."

The agents run code on the user's computer, not in the app. The app receives text, diffs, images and file contents and shows them as data. It never evaluates what it receives: no `eval`, no remote JavaScript, no remote web page in a web view, and the one local web view (Markdown and HTML previews) runs with JavaScript off. This is the position of every SSH client: commands run on the server the user owns.

**No over-the-air JavaScript updates (EAS Update) in store builds.** Apple allows interpreted code that does not change the app's purpose, but leaving it out removes the question, and 2.5.19 (October 2026: "Don't include any hidden, dormant, or undocumented features") makes anything that could switch behaviour after review a needless risk. Every change goes through review.

4.7 (mini apps, chatbots, plug-ins: software "not embedded in the binary") does not apply: nothing runs in the app. 4.7.1 still shows what a reviewer may expect of anything that looks like a chatbot (filtering, reporting), so the app has the same **Report** action as on Android.

### 2.1: Completeness, and how a reviewer tests an app that needs a computer

> 2.1(a): "If you are unable to provide a demo account due to legal or security obligations, you may include a built-in demo mode in lieu of a demo account with prior approval by Apple. Ensure the demo mode exhibits your app's full features and functionality."

> [App Review help](https://developer.apple.com/help/app-review/before-submitting-for-review/complete-review): "Apps with required hardware must provide a video (not a screen recording) that shows your app running on a physical Apple device as it pairs and interacts with the hardware." … "you can implement a demonstration mode instead of providing a demo account."

The guidelines' *Before You Submit* asks for "any other hardware or resources that might be needed to review your app (such as login credentials or a sample QR code)". The reviewer gets three ways in, so no single one has to work:

1. **The built-in demo** (*Try the demo* on the first screen, and in Settings). It runs a demo computer **inside the app**: the same protocol code talking to an in-process fake hub with scripted chats in two tools. It shows the full app: the chat list, a running turn, a permission card to allow, a plan to approve, a diff, a file preview, a new agent, sending a photo, a share-sheet item, and a real local notification ("Demo: Deli Recep is waiting for your permission") a few seconds after the app goes to the background. Clearly marked "Demo" on every screen. It is a documented feature for everyone, not a review switch (2.5.19).
2. **A demo computer on the internet**, only if a reviewer asks for one (decision 5): a small cloud machine running the demo hub (*Changes to the hub*, item 8) behind a named Cloudflare tunnel. Its pairing link and QR code go into the review notes and as an attachment. It runs only stub agents in a scratch folder, so nothing real can be done with it. This lets the reviewer test pairing, the real connection and real push notifications.
3. **A video** on a real iPhone (filmed, not a screen recording, as Apple asks): the editor on a Mac, *Pair A Phone*, scanning the code, the compare code on both screens, approving, a chat, a permission notification on the lock screen, answering it.

The review notes list the external services as Apple asks ("List the external services… (for example… AI services)"): Faustian on the user's computer; whichever agent programs the user installed there and their providers; Cloudflare (optional tunnel, sees ciphertext); the push relay (sees a push token and ciphertext).

### 5.1.1 and 5.1.2: Privacy

- **Privacy policy:** required, linked in App Store Connect and inside the app (5.1.1(i)). `site/privacy.html` gains a *Phone app* section: what the app keeps on the phone (keys, computers, settings), what goes to the user's computer (end to end encrypted), what the push relay sees and does not keep, and that crash reports come only through Apple and Google if the user allows them.
- **No account** (5.1.1(v): "If your app doesn't include significant account-based features, let people use it without a login"). The app has no account and says so in the review notes. Account deletion (5.1.1(v)) has nothing to delete; *Forget this computer* removes the keys and asks the computer to drop the device.
- **Permissions only in context, with a way around a refusal** (5.1.1(iii), (iv)). Camera: asked when the scanner opens; refusing it leaves *Paste a pairing link*. Notifications: asked after the first pairing; the app works without them (4.5.4: notifications "must not be required for the app to function"). Local network: explained on a screen before the system prompt; refusing it leaves the tunnel.
- **Third-party AI** (5.1.2(i), November 2025: "You must clearly disclose where personal data will be shared with third parties, including with third-party AI, and obtain explicit permission before doing so"). The app itself sends nothing to an AI provider; the user's computer does, under the user's own accounts. Still, a message typed in the app does end up with Anthropic, OpenAI or Google. So before the first message to an agent, the app shows once per tool: "Messages and photos you send here go to your computer. There, *Claude Code* sends them to *Anthropic* under your account, under Anthropic's terms." with *Continue* and *Cancel*, and the same in the privacy policy. Cheap, and it closes the question.
- **Privacy nutrition label: "Data Not Collected".** Apple: "'Collect' refers to transmitting data off the device in a way that allows you and/or your third-party partners to access it for a period longer than what is necessary to service the transmitted request in real time", and "if data is sent to your servers then immediately discarded after servicing the request, you do not need to disclose this" ([App Privacy details](https://developer.apple.com/app-store/app-privacy-details/)). Chats are end to end encrypted to the user's own computer; neither we nor a partner can read them. The relay uses a push token only to send, and keeps nothing. No analytics, no third-party SDK that collects. Had Expo's push service been chosen (it was not, decision 3), the label would have become "Identifiers: Device ID, App Functionality, not linked to the user".
- **Privacy manifest** (`PrivacyInfo.xcprivacy`). "Starting May 1, 2024, apps that don't describe their use of required reason API in their privacy manifest file aren't accepted by App Store Connect" ([required reason APIs](https://developer.apple.com/documentation/bundleresources/app-privacy-configuration/nsprivacyaccessedapitypes/nsprivacyaccessedapitype)). Expo writes it from `ios.privacyManifests` in the app config. Expected entries, checked against the manifests merged from every pod at M1:

  | API category | Reason | Why |
  | --- | --- | --- |
  | UserDefaults | `CA92.1` (only the app) and `1C8F.1` (app group) | settings; the app group shared with the extensions |
  | File timestamp | `C617.1` | files in the app's and app group's containers |
  | System boot time | `35F9.1` | elapsed time (React Native) |
  | Disk space | `E174.1` | checking space before saving a preview |

  `NSPrivacyTracking` false, no tracking domains, `NSPrivacyCollectedDataTypes` empty.

### Local network and camera

- **`NSLocalNetworkUsageDescription`**, required for "direct unicast or multicast connections to local hosts" and Bonjour ([key](https://developer.apple.com/documentation/bundleresources/information-property-list/nslocalnetworkusagedescription)): "Faustian connects to your computer over your Wi-Fi when you are at home. Nothing else on your network is contacted."
- **`NSBonjourServices`:** `_faustian._tcp`. No multicast entitlement: it is needed only for raw multicast or browsing any service type, and "requires permission from Apple" ([entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.networking.multicast)).
- From [TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy): the system "may deny the operation immediately, before the user has responded", so the first connection retries after the prompt; in the background with no answer yet it is denied silently; the simulator does not show the prompt, so it is tested on a phone.
- **App Transport Security.** LAN connections are `ws://` to an IP address or a `.local` name; their content is encrypted end to end. ATS does not apply to connections made to IP addresses, and `NSAllowsLocalNetworking` exempts `.local` names ([ATS and local IPs](https://developer.apple.com/forums/thread/66417), [`NSAppTransportSecurity`](https://developer.apple.com/documentation/bundleresources/information-property-list/nsapptransportsecurity)). No `NSAllowsArbitraryLoads`, which review asks to justify. Private-network addresses outside the LAN (for example Tailscale's `100.x`) are checked in M1.
- **`NSCameraUsageDescription`:** "Scan the pairing QR code shown on your computer." ([key](https://developer.apple.com/documentation/bundleresources/information-property-list/nscamerausagedescription)). With *Attach photo*: `NSPhotoLibraryUsageDescription` is not needed when the system photo picker is used (it runs out of process); the camera text gains "and take photos to send to a chat".
- **Face ID:** `NSFaceIDUsageDescription`: "Lock the app, and confirm answers that let an agent act without asking."

### Encryption export compliance

The app encrypts with X25519, HKDF-SHA256 and ChaCha20-Poly1305, standard algorithms, for the user's own data: "mass market" (ECCN 5D992.c). What Apple needs depends on *where the encryption code comes from* ([documentation per case](https://developer.apple.com/help/app-store-connect/reference/app-information/export-compliance-documentation-for-encryption)):

- "encryption limited to that within the Apple operating system": no documents;
- "an industry standard algorithm, not provided within the Apple operating system": upload a **French encryption declaration**, "only required if you're distributing your app on the App Store in France";
- proprietary algorithms: also a CCATS. Not this case.

**Decision: on iOS the app uses Apple's CryptoKit** (which has X25519, HKDF and ChaCha20-Poly1305) through a small native module, not a JavaScript or bundled OpenSSL implementation. Then all encryption is the operating system's, which Apple calls "typically … exempt" ([encryption export regulations](https://developer.apple.com/documentation/security/complying-with-encryption-export-regulations)). It also gives constant-time code, speed for large files, and the same code in the Notification Service Extension, which is Swift anyway.

- `ITSAppUsesNonExemptEncryption` is set in `Info.plist` so the question is not asked for every build. Its value comes from App Store Connect's questionnaire, answered once at M0 for the CryptoKit design; the expected answer is "exempt, operating system encryption" (`NO`). If the answers lead to "standard algorithm not in the OS" (`YES`), the French declaration is filed, or France is left out of the first release while it is.
- **No yearly self-classification report.** Since BIS's rule of 29 March 2021 (86 FR 16487), [15 CFR 740.17(e)(3)](https://www.ecfr.gov/current/title-15/subtitle-B/chapter-VII/subchapter-C/part-740/section-740.17) limits that report to mass-market *components* and non-mass-market items; a mass-market end-user app does not file one. Apple's page still says one "might" be required, and some BIS pages still carry the older wording. Decision 9: no report.
- Android: Google Play asks nothing about encryption. The same US rules apply, with the same answer (mass market, no report).

### 4.5.4: Push notifications

> "must not be required for the app to function, and should not be used to send sensitive personal or confidential information."

Notifications are optional (the app works with them off), and their content is end-to-end encrypted, with a neutral text if decryption fails. No marketing pushes, ever. The *Time Sensitive* level is used only for "waiting for your permission", which is what it is for, and can be turned off.

### 3.1: Payments

The app is free, sells nothing, and unlocks nothing. The agents' plans are bought from their makers, outside the app and outside Faustian. 3.1.3(f) ("Free stand-alone apps") is the closest rule; its condition, "there is no purchasing inside the app, or calls to action for purchase outside of the app", is followed everywhere:

- No "Subscribe", "Upgrade", pricing or plan names, no links to any provider's pricing or sign-up pages, in the app or in the listing. In the US storefront such links would be allowed (3.1.1(a)), but there is no reason to have them.
- Where an agent is not signed in, the app says "Sign in to this account on your computer". It does not show the editor's sign-in button.
- When an agent says it hit a usage limit, the app shows that text as it is: it is the agent's output, not a call to action of ours.

### Trademarks: Claude, Codex, Gemini

- **4.1(c)** (November 2025): "You cannot use another developer's icon, brand, or product name in your app's icon or name, without approval from the developer." **2.3.7:** no "trademarked terms, popular app names" packed into metadata; subtitles must not "reference other apps". **5.2.1:** no "protected third-party material such as trademarks… without permission".
- So: the name is "Faustian", the subtitle is "Your coding agents, on your phone" (or similar), keywords carry no other company's marks, and the icon is Faustian's.
- The description says once, factually: "Faustian runs the agent programs you install on your computer, such as Claude Code, Codex and Gemini CLI. Faustian is not affiliated with Anthropic, OpenAI or Google." That is the form Happy uses on the Store today.
- **In the app and its screenshots,** a chat shows its tool by name in plain text with a neutral icon, not the makers' logos. (The editor shows the logos; the app does not, unless a maker's brand terms allow it.)
- 5.2.2 ("ensure that you are specifically permitted" to display "content from a third-party service"): the app shows output of programs the user runs under the user's own accounts; it calls no provider's API itself. The review notes say so.

### Age rating

Apple's ratings are now 4+, 9+, 13+, 16+ and 18+ ([values and definitions](https://developer.apple.com/help/app-store-connect/reference/app-information/age-ratings-values-and-definitions)); the new questions had to be answered by 31 January 2026. "Unrestricted web access" (navigating to any page inside the app) means 16+, so links open in Safari, outside the app, never in an in-app browser. The questionnaire has no item for AI output; agents can write anything a user asks for, so the honest answers about mature themes are "infrequent". The expected rating is **13+ or 16+**. This is not worth arguing: the users are developers. On Play: 18+ target audience (see *Google Play*).

### 1.2: User-generated content

1.2 covers apps where users "create, generate… content", including "AI content creation apps", and since February 2026 "random or anonymous chat", and asks for filtering, reporting and blocking. The app has no other users: each person sees only their own computer's chats. The review notes say so, and the *Report* action covers what a reviewer may still expect.

### TestFlight

- Internal testers: "up to 100 members of your development team", no review. External: "up to 10,000 external testers", after the first build passes Beta App Review, which uses the same review notes ([TestFlight](https://developer.apple.com/testflight/)). Builds expire after 90 days.
- The first external TestFlight build (M4) is the rehearsal: Beta App Review is a lighter review, but a 4.2 or 4.2.7 problem would show there first.
- **Requirements of the build:** Apple asks for builds made with a recent Xcode and iOS SDK (see *Architecture*). EAS Build's images follow that.

### The likeliest rejections, and how the plan avoids each

| # | Rejection | How the plan avoids it |
| --- | --- | --- |
| 1 | **2.1: the reviewer cannot test it** ("app requires a computer we do not have") | built-in demo on the first screen; a reachable demo computer with a pairing link and a QR image; a filmed video; detailed notes |
| 2 | **4.2.7: "remote desktop client" that is not LAN-only** | native client of data, no screen mirroring; tunnel optional; simulator screens left out; the words "remote desktop" never used; precedents named in the notes |
| 3 | **4.2 / 4.2.3: a wrapped website, or not useful alone** | no remote web content; native screens; demo makes it usable alone; the native-only features listed in the notes |
| 4 | **5.1.2(i): third-party AI not disclosed** | per-tool disclosure and consent before the first message; the privacy policy says it |
| 5 | **2.3 / 4.1(c) / 5.2.1: other companies' names or logos** | no third-party marks in name, subtitle, keywords, icon or screenshots; one factual line and a disclaimer in the description |
| 6 | **5.1.1: purpose strings vague, or permissions asked at launch** | concrete texts; asked in context; every refusal has another path |
| 7 | **Privacy label does not match** (for example a Firebase or Expo SDK that collects) | no Firebase SDK on iOS (APNs directly); no analytics; the merged privacy manifests checked in CI; the label written from what the build actually contains |
| 8 | **2.5.2: downloads code** | no OTA updates; no remote web views; nothing received is executed; JavaScript off in the preview web view |
| 9 | **2.1: crashes or a broken first run** (camera denied, no network, local network prompt denied) | Maestro flows for each refusal path; external TestFlight first |
| 10 | **3.1: links to buy agent plans** | none; sign-in happens on the computer |
| 11 | **Export compliance questions** | CryptoKit; the questionnaire answered at M0; the key set in `Info.plist` |
| 12 | **2.5.19: hidden features** | the demo is a visible, documented feature; no server-controlled switches |

### Draft App Review notes

Kept under the 4,000-byte limit of the Notes field ([field reference](https://developer.apple.com/help/app-store-connect/reference/app-review-information)).

```text
Faustian is a free, open-source companion app for Faustian, a code editor
that runs on the user's own Mac, Windows or Linux computer
(github.com/denizgolbas/faustian, MIT licence). In the editor, AI coding
agents that the user installed and signed in to on that computer (for
example Claude Code, Codex, Gemini CLI) work in chats. This app pairs with
that computer by QR code and lets the user follow those chats, answer an
agent's permission requests, send messages and photos, and get a
notification when an agent needs them.

Everything runs on the user's computer. The app runs no code it receives:
it shows text, diffs and files as data, drawn with native screens. It does
not mirror or stream a screen. It talks only to the user's own paired
computer, end-to-end encrypted (X25519 + ChaCha20-Poly1305, Apple
CryptoKit), on the local network or, if the user turns it on, through a
Cloudflare tunnel that sees only ciphertext.

No account, no login, no purchases, no ads, no analytics.

HOW TO REVIEW
1. Built-in demo: on the first screen tap "Try the demo". A demo computer
   runs inside the app with sample chats. Try: open "Deli Recep", tap
   Allow on the permission card, open a diff, send a photo, start a new
   agent, share a photo to Faustian from Photos. Put the app in the
   background: a demo notification arrives after 5 seconds.
2. A real demo computer: tap "Paste a pairing link" and paste
   <link>
   or scan the attached QR code. It is a test machine running only
   simulated agents; pairing is approved automatically. Turn on
   notifications when asked, then tap "Send test notification".
3. Video of pairing with a real computer: <link>

WHY A COMPUTER IS NEEDED
The app is a companion for software on the user's computer, like an SSH
client or a remote-control app; the demo covers every screen without one.

THIRD-PARTY SERVICES
- AI agents: run on the user's computer under the user's own accounts.
  The app shows a disclosure and asks for consent before the first
  message to each agent's provider.
- Cloudflare: optional tunnel, carries only encrypted data.
- Push relay (our open-source Cloudflare Worker): forwards encrypted
  notifications to APNs; stores nothing.
Faustian is not affiliated with Anthropic, OpenAI or Google.

Privacy policy: https://denizgolbas.github.io/faustian/privacy/
Contact: <email>
```

## Google Play

Play's review is lighter than Apple's, but it has fixed rules that take calendar time. Checked on 20 December 2026.

### The account

- **Personal or organization.** An organization account needs a D-U-N-S number (free, up to about 30 days to get) and shows the organization's address and phone publicly. A personal account is allowed for this kind of app; an organization account is required only for finance, health, VPN and government apps ([account types](https://support.google.com/googleplay/android-developer/answer/13634885)). The fee is 25 USD once.
- **The 12 testers rule.** A personal account made after 13 November 2023 must run a **closed test with at least 12 testers, opted in for at least 14 days in a row**, then apply for production access with answers about the test, the app and its readiness ([testing requirements](https://support.google.com/googleplay/android-developer/answer/14151465)). Google's page names only personal accounts. The plan therefore starts the closed test early (M2), with friends and users of the editor recruited from the README and the site. Testers stay opted in until the application is accepted.
- **Device check.** New personal accounts must show they have a real Android device, through the Play Console app ([answer/14316361](https://support.google.com/googleplay/android-developer/answer/14316361)).
- **Developer verification.** Apps on Play are registered automatically when Play App Signing is used ([developer verification](https://developer.android.com/developer-verification/guides/google-play-console)). Enforcement for apps from outside Play starts in four countries on 30 September 2026 and everywhere in 2027. If an APK is ever offered from GitHub Releases, its package name and key must be registered through Play Console first.

### Technical requirements

- **Target API level 36** (Android 16) for new apps and updates, since 31 August 2026 ([target API](https://support.google.com/googleplay/android-developer/answer/11926878)). The next step (37) is expected around August 2027.
- **Android App Bundle** and **Play App Signing**, set up on the first release ([answer/9859348](https://support.google.com/googleplay/android-developer/answer/9859348)). EAS Build makes an `.aab`.
- **16 KB memory pages**: apps targeting 35 and above must support them; from 1 February 2027 updates that do not are refused ([page sizes](https://developer.android.com/guide/practices/page-sizes)). A current Expo SDK does; CI checks the bundle with `zipalign -c -P 16`.

### Permissions

| Permission | Why | Notes |
| --- | --- | --- |
| `INTERNET`, `ACCESS_NETWORK_STATE` | the connection | normal permissions |
| `CAMERA` | the QR scanner | asked only when the scanner opens |
| `POST_NOTIFICATIONS` | notifications | Android 13+; asked after the first pairing, in context ([notification permission](https://developer.android.com/develop/ui/views/notifications/notification-permission)) |
| `ACCESS_LOCAL_NETWORK` | Same Wi-Fi connections | **not** at target 36 ("implicitly granted using the INTERNET permission… don't add" it). Required at target 37 on Android 17 and later, as a runtime permission in the Nearby devices group ([local network permission](https://developer.android.com/privacy-and-security/local-network-permission)). Plan it into the 2027 target bump |
| `CHANGE_WIFI_MULTICAST_STATE` | not needed | mDNS goes through Android's `NsdManager` |

**No foreground service.** Play reviews every foreground-service type and asks for a video of it ([foreground services](https://support.google.com/googleplay/android-developer/answer/13392821)). The app needs none: it connects while open and relies on FCM otherwise. (`remoteMessaging` would be the fitting type, should a "stay connected" option ever be wanted.) No `USE_FULL_SCREEN_INTENT` either; it is for alarms and calls.

### Data safety form

Play's definitions: "'Collect' means transmitting data from your app off a user's device", whether to the developer or a third party. Exempt: data "sent off device, but that is unreadable by you or anyone other than the sender and recipient" (end-to-end encryption), data processed ephemerally in memory, and data that stays on the device ([data safety](https://support.google.com/googleplay/android-developer/answer/10787469)).

- **Chats, photos, files:** end-to-end encrypted between the phone and the user's computer; not declared.
- **Keys and settings:** stay on the phone; not declared.
- **FCM:** the Firebase SDK sends a per-installation id (FID), the app version and a user agent ([Firebase's disclosure guide](https://firebase.google.com/docs/android/play-data-disclosure)). Declared as **Device or other IDs: collected, for app functionality, not shared, encrypted in transit, cannot be deleted on request (not tied to a person)**. This is the honest answer; arguing it away is not worth a rejection.
- **The push token at the relay:** used in memory to send a push and not kept: ephemeral, but already covered by the line above.
- **Privacy policy:** required even with no data; the site's page, with an app section.

### Content and policies

- **Content rating:** the IARC questionnaire ([answer/9898843](https://support.google.com/googleplay/android-developer/answer/9898843)). Answers: no violence, no gambling; users can talk to a chatbot whose output the app shows; no sharing between users.
- **Target audience:** 18 and over, which keeps the app out of the Families policy ([answer/9859455](https://support.google.com/googleplay/android-developer/answer/9859455)).
- **AI-generated content policy.** "Text-to-text AI chatbot apps, in which the AI generated chatbot interaction is a central feature" must let users report offensive output in the app ([AI-generated content](https://support.google.com/googleplay/android-developer/answer/13985936)). The agents are not ours, but a reviewer may see a chatbot. So both apps get a **Report** action on an agent's reply (long press): it opens a short form that emails the report to the project's address, and links to the provider's own reporting page. Cheap, and it removes the question.
- **Device and Network Abuse:** no executable code downloaded from outside Play ([answer/9888379](https://support.google.com/googleplay/android-developer/answer/9888379)). The app downloads none. EAS Update (OTA JavaScript) is not used in store builds, see *Architecture*.
- **Trademarks and impersonation:** "Don't use another party's trademarks, such as logos or brand names without permission" and "Don't imply that your app is related to or authorized by someone that it isn't" ([IP](https://support.google.com/googleplay/android-developer/answer/9888072), [impersonation](https://support.google.com/googleplay/android-developer/answer/9888374)). Same rule as for Apple: no other company's name in the title, icon or short description; the full description says once, plainly, which agent programs Faustian runs on the computer, and that Faustian is not affiliated with their makers.
- **App access:** the reviewer gets the same as Apple's: the built-in demo, the demo computer's pairing link, and the video. Play asks for "all required details" when access depends on "login credentials, sign in details, memberships, location, or other forms of authentication"; it has no specific guidance for apps that need the user's own computer, so the instructions say so in their first line.

## Changes to the hub

The app speaks protocol version 1, as the page does, so an app can pair with today's Faustian. These additions are backward compatible: a field the old side does not know is ignored.

1. **Who connects.** `pair` and `hello` carry `client: { kind: 'app', os: 'ios' | 'android', version }`. *Paired Devices* shows "iPhone app" or "Android app" next to the name. The browser page sends nothing and stays "browser".
2. **What the hub can do.** `ready` carries `api` (a number, starting at 2; a hub without it is 1) and `features` (`push`, `presence`, `mdnsPhone`, …). The app hides what the hub lacks and says "Update Faustian on this computer to use …".
3. **The snapshot's version.** Each `update` carries `ui` (the version of the snapshot's item kinds). It is raised when `chat.js` learns a new kind or a kind's fields change. The app knows which versions it draws in full.
4. **Push.** New calls, allowed from an app only:
   - `pushRegister { platform, token, relay, relayId?, kinds }`: kept with the device in `devices.json` (owner-only, as now). A new token replaces the old one.
   - `pushTest`: sends "Notifications work" right away; used by the app's setup screen and by App Review.
   - `pushForget`: on sign-out from a computer or when the app is removed from it.

   The hub sends the events in the table above, encrypted per device, to the relay in `faustian.remote.pushRelay`. Revoking a device drops its token at once. A push failure is logged without content.
5. **Presence.** `presence { active, chat }` from the app on foreground and background, so the hub does not notify about what the user is looking at.
6. **mDNS for phones.** While phone access is on, the hub also advertises `_faustian._tcp` (the same daily name), so the app finds a computer whose LAN address changed.
7. **Address book in pushes.** The `addresses` message is also sent as a push to devices that are not connected.
8. **A demo computer for App Review** (see *How a reviewer tests the app*): a hub started with `FAUSTIAN_DEMO=1` that runs one fake window with scripted chats and a stub agent, accepts a fixed pairing code that does not expire and approves pairing by itself, refuses `start` outside a scratch folder, and never runs a real agent. It reuses the jobs runner's "window without a window" (`role: 'runner'`).
9. **The chat's strings in the phone's language** (December 2026, for the page). `auth` may carry `lang` (`'tr'`, `'en'`; a region as in `tr-TR` is dropped), and `ready` then carries `strings` in that language (English for a language Faustian does not have) instead of the computer's: each window gives the hub every language's table in its `hello` (`languages`). The hub says `lang` in `features`. A client that sends no `lang` gets the computer's strings, as before; so does every client while the windows are of a build without the tables. The app has its own words (`mobile/src/i18n.ts`) and does not read `strings`, so it sends nothing; if it ever shows the hub's strings it should send `lang`. A permission card's options carry `key` (and a decided card `decisionKey`) beside `label` / `decision` when the text is one of Faustian's own (`allowOnce`, `allowAlways`, `rejectOnce`, `rejectAlways`, `autoApproved`): a client in another language shows its own word for the key. Notices in a chat (`kind: 'notice'`) are still written by the window in the computer's language.
9. **The privacy page** (`site/privacy.html`) gains a section for the app and the relay.

Nothing in the encryption changes. Moving phones to the handshake of version 2 (forward secrecy, `remote/handshake.js`) is worth doing later for the app and the page together; it is not needed for the stores.

## Architecture

Checked on 20 December 2026.

### Expo version and workflow

- **Expo SDK 58** (stable since 15 October 2026; React Native 0.88, React 19.3; [SDK 58](https://expo.dev/changelog/sdk-58)). Minimums: iOS 16.4, Android 7, Xcode 26.4; target SDK 36 on Android, which is what Play requires. SDK 59 is in beta (stable expected in early January 2027, with Expo Modules 2.0 and Swift 6.3; [SDK 59 beta](https://expo.dev/changelog/sdk-59-beta)). M1 starts on SDK 58 (decision 10) and moves to 59 once it is stable. Expo ships three SDKs a year; the app moves to each within a couple of months.
- **New Architecture only** (mandatory since SDK 55).
- **Apple's build requirement:** since 28 April 2026, uploads must be built with Xcode 26 and the iOS 26 SDK ([upcoming requirements](https://developer.apple.com/news/upcoming-requirements/)). EAS's images and SDK 58 meet it.
- **Continuous Native Generation:** `app.config.ts` plus config plugins; `ios/` and `android/` are generated by `expo prebuild` and not kept in git. Native pieces live as local Expo modules and targets in `mobile/modules/` and `mobile/targets/`.
- **Development builds** with `expo-dev-client`. Expo Go cannot run the native modules below.
- **EAS Build and EAS Submit** for store builds. The free plan gives 15 iOS and 15 Android builds a month at low priority ([pricing](https://expo.dev/pricing)), which is enough for releases. Pull-request builds for tests run on GitHub's own runners instead, with `eas build --local` or plain `xcodebuild` and Gradle after `prebuild` ([local builds](https://docs.expo.dev/build-reference/local-builds/)); macOS runners are free for public repositories.
- **No EAS Update** in store builds (see 2.5.2 under *App Store review*). It may be used for internal development builds only.

### Libraries

Each is the version `expo install` picks for the SDK.

| Need | Library | Notes |
| --- | --- | --- |
| QR scanner | `expo-camera` (`CameraView` with `barcodeTypes: ['qr']`) | `launchScanner()` (Apple's DataScanner, Google's code scanner) is an alternative; `recordAudioAndroid: false`, no microphone ([camera](https://docs.expo.dev/versions/latest/sdk/camera/)) |
| Keys | `expo-secure-store` | Keychain with `WHEN_UNLOCKED_THIS_DEVICE_ONLY` for the app; the push key copied under a **keychain access group** with `AFTER_FIRST_UNLOCK` so the Notification Service Extension can read it on a locked phone; Android: Keystore-encrypted, excluded from backups ([secure store](https://docs.expo.dev/versions/latest/sdk/securestore/)) |
| Crypto, iOS | **a local Expo module over CryptoKit** (`mobile/modules/faustian-crypto`) | X25519, HKDF-SHA256, ChaCha20-Poly1305; the export-compliance decision above; also used by the extension |
| Crypto, Android | `@noble/curves` (x25519), `@noble/hashes` (hkdf, sha256), `@noble/ciphers` (chacha20poly1305), with `expo-crypto`'s `getRandomValues` | audited, pure JavaScript; ESM-only from v2. If uploads or previews are slow on a low-end phone, `react-native-quick-crypto` (native, OpenSSL) goes behind the same interface |
| WebSocket | React Native's own | text frames carry the JSON `{ c, d }` frames, as today |
| Bonjour | `react-native-zeroconf` | `NSBonjourServices` and `NSLocalNetworkUsageDescription` through `ios.infoPlist`; Android uses `NsdManager` underneath |
| Notifications | `expo-notifications` with **device tokens** (`getDevicePushTokenAsync`), not Expo push tokens | categories for later actions (`isAuthenticationRequired: true`); the time-sensitive entitlement added in `ios.entitlements`; on Android a channel is made before asking ([custom sending](https://docs.expo.dev/push-notifications/sending-notifications-custom/)) |
| Notification Service Extension | `@bacons/apple-targets` (`targets/notification-service/`, Swift) | opens the encrypted payload with CryptoKit; reads the key from the access group and writes new addresses to the app group |
| Share sheet | `expo-share-intent` | opens the app with the shared items; `expo-sharing`'s new receiving support is experimental in SDK 58 and can replace it later |
| Face ID / fingerprint | `expo-local-authentication` | app lock; confirming automatic modes |
| Photos | `expo-image-picker` (system picker) | no photo-library permission needed |
| Markdown | `react-native-markdown-display` or `@expo/ui` text, checked at M2 | the timeline's text |
| Code colours | `highlight.js` tokens (already in `extension/media/hljs`) drawn as native text | no web view |
| Local previews | `react-native-webview`, JavaScript off, `originWhitelist` limited to the local content | Markdown and HTML files only |
| Widgets and Live Activities (M6) | `expo-widgets` (official; widgets on both systems, Live Activities with push tokens) | [widgets](https://docs.expo.dev/versions/latest/sdk/widgets/) |
| Tests | `jest-expo`, Maestro | [E2E on EAS Workflows](https://docs.expo.dev/eas/workflows/reference/e2e-tests/), or Maestro on GitHub's runners |

**Not used:** Firebase SDKs on iOS (APNs directly), any analytics or crash SDK, Expo's push service (see *Notifications*), `react-native-vision-camera` (more than a QR scan needs), a foreground service on Android.

### Crypto compatibility

The app must make the same bytes as `extension/remote/crypto.js`. Points to keep:

- HKDF with an empty salt uses 32 zero bytes, as RFC 5869 says; CryptoKit and noble do the same, and the hub passes `Buffer.alloc(32)` explicitly.
- Nonces are 12 bytes: four zero bytes, then the counter as 64-bit little-endian (`nonceOf`).
- Public keys are 32 raw bytes in base64url without padding; the fingerprint is the first 16 bytes of SHA-256 of the key; the compare code is three bytes of SHA-256(hub key ‖ device key) modulo a million.
- **One set of test vectors** (`extension/test/remote-vectors.json`, new): made by Node from `remote/crypto.js`, checked by the existing Node test, by the app's Jest tests for the noble backend, and by an XCTest of the CryptoKit module in CI's iOS job. A change on either side that breaks compatibility fails CI on the other.

### Code shared with the phone page

- `extension/media/remote/crypto.js` is not reused at run time (the app uses CryptoKit and noble), but stays the reference for the vectors.
- The connection logic in `app.js` (`reach`, the handshake, `channel`, `again`, `mergeAddresses`, the chunked replies) is written again in TypeScript in `mobile/src/link/`, without the DOM. It is short, and the rewrite is checked against a real hub (below).
- The timeline is new code. `chat.js` is the reference for what each snapshot item kind means; the snapshot fixtures used in the app's tests are recorded from the editor, so a change to the snapshot shows up as a failing fixture.
- Strings: the page's Turkish and English words (`W` in `app.js`) are the start of the app's.

### Where the code lives

```
mobile/                    the app (its own package.json; not part of the extension's build)
  app.config.ts
  src/link/                connection, handshake, channel, demo hub
  src/screens/             computers, chats, chat, previews, new agent, settings, pairing
  src/timeline/            one component per snapshot item kind
  modules/faustian-crypto/ CryptoKit module (Swift) with the JS interface for both systems
  targets/notification-service/
  .maestro/                end-to-end flows
relay/push/                the push relay (Cloudflare Worker) and its tests
extension/remote/          hub additions (see Changes to the hub)
docs/plans/mobile-app.md   this plan
```

### CI

A new workflow, `.github/workflows/mobile.yml`, on changes under `mobile/`, `relay/` or `extension/remote/`:

1. **Checks** (Linux): TypeScript, lint, Jest (link, timeline fixtures, crypto vectors).
2. **Against a real hub** (Linux): start `extension/remote/hub.js` with a fake window (as `extension/test/*-hub.test.js` do), then run the app's `src/link` in Node against it: pair, follow, post, upload, push registration with a fake relay, address change, revoke.
3. **iOS** (macOS runner): `expo prebuild`, build for the simulator, XCTest of the crypto module, Maestro flows on the built-in demo (first run, camera refused, demo chat, permission card, share), the merged privacy manifest checked against the expected list.
4. **Android** (Linux, emulator): the same Maestro flows; `zipalign -c -P 16` on the bundle.
5. **Relay:** unit tests with fake APNs and FCM endpoints; deploy on a tag `relay-v*`.
6. **Release:** on a tag `mobile-v*`, EAS Build for both stores, then EAS Submit to TestFlight and to Play's internal track. Promotion to review is done by hand.

The app has its own version (`1.0.0`), separate from the editor's. What an app needs from a computer is told by `api` and `features`, not by version numbers.

## Screens and flows

1. **First start.** One screen: what the app is ("Your Faustian chats, from your phone. Faustian runs on your computer; this app pairs with it."), *Scan the QR code*, *Paste a pairing link*, and *Try the demo*. No account, no sign-up.
2. **Pairing.** The camera opens with a frame. The permission is asked only now, with the text in *Permissions*. A QR code that is not a Faustian pairing link is ignored with a short note. The app checks the computer's key against the fingerprint, shows the six-digit compare code ("Check that your computer shows 482 913, and approve it there") and waits. On iOS, the first LAN connection brings up the system's local network prompt; a screen before it says why.
3. **Notifications.** After the first pairing, not before: "Get a notification when an agent needs you?" with *Turn on* and *Not now*. Then `pushTest`.
4. **Computers.** The paired computers with a dot (connected, reachable, away), the method in use (Wi-Fi, tunnel), *Pair another*, and per computer: rename, notification kinds, forget.
5. **Chats.** Grouped by window (folder). Waiting-for-you first, then working, then the rest. Each row: nickname, tool name, account colour, state, last line, time. Pull to refresh; swipe for *Stop*. *+ New agent* at the top.
6. **A chat.** The native timeline; the composer with photo, camera and file; the permission card as a sheet over the timeline with *Allow*, *Allow always* (if offered) and *Deny*. *Stop* in the header. The options (model, mode, effort) in a menu; choosing an automatic mode or automatic approval asks first, as the page does ("This agent will change files and run commands without asking. Are you sure?"), with Face ID if turned on.
   Before the first message to each tool, the third-party AI disclosure (see 5.1.2 under *App Store review*). A long press on an agent's reply offers *Copy* and *Report*.
7. **Previews.** Files the agent touched, diffs, images and PDFs, read only, from the chat's header.
8. **New agent.** Account, then project (known ones first) or a folder browser, then the first message.
9. **Share sheet.** "Send to Faustian": computer, chat (or New agent), an optional line of text, *Send*.
10. **Settings.** Face ID lock, notification kinds, time-sensitive on or off, the demo, the privacy policy, the source code, the licence, "How Faustian works" (a page that says what runs where).

What the app does not show, on purpose: a sign-in button for an agent's account (the `signin` post); signing in happens on the computer. The app says "Sign in on your computer" where the editor would show the button. See 3.1 under *App Store review*.

## Milestones

Each milestone ends with a build in testers' hands. Dates are not set; sizes are rough, for one person working with agents.

| # | Ships | Size | Tested by |
| --- | --- | --- | --- |
| M0 | Accounts and names: bundle id, App Store Connect record, Play Console app, name reserved on both, push key and Firebase project, relay account (*Left for the owner*) | days, mostly waiting | owner |
| M1 | The app's skeleton in `mobile/`: dev client on both platforms, pairing by QR and by link, Keychain / Keystore, the connection (reach, handshake, channel, reconnect), the computers and chats lists | 1 week | unit tests (crypto vectors against Node and the page's `crypto.js`), protocol tests against a real hub in CI, by hand on an iPhone and an Android phone, Wi-Fi and tunnel |
| M2 | The native timeline for every item kind of the current `ui` version, the composer, uploads, permission sheets, options, stop, new agent, previews | 2–3 weeks | snapshot fixtures recorded from real chats of each tool, rendered in Jest; Maestro flows against the demo computer; TestFlight internal and Play internal testing |
| M3 | Notifications: hub additions (1–7 of *Changes to the hub*), the relay, the iOS Notification Service Extension, Android's messaging service, presence, mDNS for phones | 1–2 weeks | relay unit tests; an end-to-end test that pairs, closes the app and gets a permission notification on a real device on mobile data; a check that the relay's logs and storage are empty |
| M4 | Share sheet, Face ID lock, the built-in demo, accessibility pass, Turkish and English, the store listing, screenshots, the demo video, the privacy page, the demo computer | 1–2 weeks | VoiceOver and TalkBack by hand; external TestFlight (this passes Beta App Review, a useful rehearsal); Play closed test with at least 12 testers for 14 days if the account is personal |
| M5 | Submission to the App Store and Google Play | review time | — |
| M6 (later) | Notification actions (Allow / Deny from the lock screen), a widget, a Live Activity for a running turn, iPad layout, handshake version 2 | as wanted | — |

M4's closed test on Play should start as early as M2, because its 14 days run in parallel with the rest.

## What stays out

- **The live screen of a simulator or emulator** (`simWatch`, `simInput`). It streams another device's screen, an iOS screen at that, and lets the phone tap it. That is the "remote desktop client that mirrors software" case of 4.2.7, whose rules include a local-network-only condition and a ban on views that look like iOS. It can come later, as a separate, carefully argued update, not in the first submission.
- **Running anything on the phone.** No agent, no script, no downloaded code.
- **Payments of any kind**, and links to buy agent plans.
- **An account with Faustian.**
- **Analytics, crash reporting by a third party, ads.** Crashes are read from App Store Connect's and Play Console's own reports, which the user consents to in the system settings.

## If not Expo

- **Plain React Native (without Expo's tools).** The app's code is the same. What changes: the native projects are kept in the repository and edited by hand instead of generated (`expo prebuild`), the Notification Service Extension and the share extension are added in Xcode directly, and builds run with Xcode and Gradle (or fastlane) instead of EAS. Slightly more native work, no Expo service in the loop. Review is unchanged.
- **Swift (SwiftUI) and Kotlin (Compose).** Two apps instead of one. The crypto comes from the systems (CryptoKit has X25519, HKDF and ChaCha20-Poly1305; Android has X25519 from API 33 and ChaCha20-Poly1305 from API 28, or Tink). Extensions, widgets and Live Activities are first-class. Roughly twice the work for the screens. Review is the same, if anything a little easier on 4.2. Worth it only if the app grows into a main product; for a companion app, Expo is the better trade.

## Decisions

Taken on 20 December 2026, when the owner asked for every open question to be decided.

1. **Bundle id and package name:** `dev.faustian.mobile` on both systems, next to the editor's `dev.faustian.editor`. The app group is `group.dev.faustian.mobile`.
2. **The name:** "Faustian". If App Store Connect or Play Console refuses it when the app record is made, "Faustian Remote". The subtitle names no other company: "Your coding agents, on your phone".
3. **Notifications:** our own push relay (a Cloudflare Worker, `relay/push/`) on the owner's Cloudflare account, free plan. Not Expo's push service.
4. **Relay registration with HMAC from the start**, so a leaked push token is useless on its own.
5. **App Review gets the built-in demo and a filmed video** with the first submission. The demo hub (*Changes to the hub*, item 8) is built anyway, since tests use it; it is put on a cloud machine only if a reviewer asks for a real computer.
6. **Firebase** is used on Android for FCM, and declared in Play's data safety form (Device or other IDs). iOS uses APNs directly, with no Firebase.
7. **Store listings in English and Turkish**, as the app.
8. **Simulator screens stay out of the first release.** They are looked at again only after the app has been accepted, as a separate update with its own review notes.
9. **No yearly export report** is filed: under the current 15 CFR 740.17(e)(3) a mass-market end-user app files none. If an export adviser is ever asked and says otherwise, filing it is a short form.
10. **Expo SDK 58**, the stable SDK when M1 starts. The app moves to SDK 59 within a couple of months of its stable release.

### Left for the owner

These need the owner's own accounts, signatures or money, so nobody else can do them:

1. **Apple:** create the app record in App Store Connect with `dev.faustian.mobile` (this reserves the name), make an APNs key (`.p8`) and add the Time Sensitive and Push capabilities to the identifier. Tell us whether the membership is personal or an organization: it is the seller name shown in the Store.
2. **Google Play:** a developer account if there is none (personal is enough; 25 USD), the app record, and from M2 the closed test with 12 testers for 14 days in a row.
3. **Firebase:** a project with an Android app `dev.faustian.mobile`; its `google-services.json` goes to CI as a secret, and a service account key for FCM to the relay.
4. **Cloudflare:** the account for the relay, and an API token for CI to deploy it.
5. **Expo:** an account for EAS Build and Submit (free plan), and its token as a CI secret.

## Risks

| Risk | Effect | What reduces it |
| --- | --- | --- |
| A reviewer reads the app as a 4.2.7 remote desktop client and asks for LAN only | rejection, or an app without the tunnel | native client design, no screen mirroring, precedents in the notes; if it still happens, appeal with the precedents, and as a last resort ship with Same Wi-Fi only and the tunnel in an update |
| The native timeline lags behind the editor's chat screen | items shown as "cannot show yet" | the `ui` version, recorded fixtures in CI, a fallback row; the timeline is the first thing tested when `chat.js` changes |
| APNs cannot be reached from a Cloudflare Worker (HTTP/2) | no Worker relay | checked first in M3; the relay code also runs on a small Node host |
| The relay's keys leak | someone can send pushes to app users who are known to them by token | tokens are only on the paired computers; registration with HMAC (decision 4); keys rotated; content is encrypted anyway |
| Play's 12 testers for 14 days | weeks of delay | start the closed test in M2; or an organization account |
| iOS local network prompt refused, or confusing | Same Wi-Fi does not work | a screen before the prompt, retry after it, the tunnel as fallback, a Settings link |
| Pure-JavaScript crypto is slow on cheap Android phones | slow previews and uploads | measured in M1; `react-native-quick-crypto` behind the same interface |
| Expo SDK churn (three a year) | upgrade work | few native modules of our own; upgrade within two months of each release |
| Apple rules change again (they changed three times in 2026) | a new rejection reason | this plan's review section is re-read before each submission |
| Agents' makers object to their names in the listing | a takedown request | names only in the description, factually, with the disclaimer; removed on request |
| The demo computer is down when the reviewer tries | rejection under 2.1 | the built-in demo and the video do not depend on it; monitored during review |

