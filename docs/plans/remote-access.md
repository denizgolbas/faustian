# Plan: Faustian chats from a phone, without an app

Status: proposal. Nothing here is built yet.

## Goal

From a phone's browser, see and steer the chats running in Faustian on your computer:

- the list of chats and what each is doing;
- a chat's timeline, live;
- sending messages, with a photo when needed;
- answering permission cards;
- stopping a turn;
- starting an agent with a chosen account in a known project.

Nothing is installed on the phone. At most, the page is added to the home screen.

Not in scope:
- a native app;
- editing files from the phone;
- several people sharing one Faustian;
- Windows.

## What exists to build on

- **The chat screen is already a web page.** `media/chat.js` talks to the extension only through messages:
  - from the page: `send`, `cancel`, `decide`, `option`, `unqueue`, `steerQueued`, `autoApprove`, `attach`, `dropFile`, `openFile`, `openDiff`, `showSubagent`, `handover`, `link` and others;
  - to the page: `update`, carrying `session.snapshot()`, and `insert`.

  If those messages travel over a WebSocket instead of `postMessage`, the same screen can run on a phone with a small shim in place of `acquireVsCodeApi`.
- **Attachments already exist.** `saveDropped` stores dropped files under `.faustian/attachments`, so a photo from the phone can take the same path.
- **Chats can be reopened.** Open chats are saved (`saveOpenChats`), so a phone can also show chats that are closed but can be continued.

## The one change the session needs

`session.snapshot(full)` clears `session.dirty` on every call. A second viewer asking for updates the same way would take changes away from the editor's tab.

1. Split the snapshot from the clearing:
   - `snapshot(full)` builds the snapshot;
   - `takeChanges()` clears `dirty`. It is called once per `flush`, by the chat's own code, not by each viewer.
2. In `flush`, build the update once and send it to the tab and to every phone that follows that chat.
3. A phone that starts following a chat gets a full snapshot that does not touch `dirty`.

This also prepares for any other second view, such as the preview panel showing a chat.

## Architecture

```
phone browser ──HTTPS/WSS──▶ [phase 1: Faustian directly, same Wi-Fi]
phone browser ──HTTPS/WSS──▶ relay ◀──WSS── Faustian   [phase 2: anywhere, end-to-end encrypted]
```

### In the extension: `remote.js`

- **Server.** An HTTP and WebSocket server on Node's own `http` module, plus a small WebSocket implementation (or the `ws` package, bundled). It serves the phone page and these calls:

  | Call | Use |
  | --- | --- |
  | `chats` | open chats: nickname, account, tool, folder, title, state, waiting-for-permission flag, last activity |
  | `follow` / `unfollow` | stream a chat's `update` messages |
  | `post` | one of the allowed chat messages, below |
  | `start` | a new chat with an account and a project from the known list |
  | `upload` | a photo or file, size-limited, saved like a dropped file |

- **The page.** Built from `chat.js` and `chat.css`, with a shim for `acquireVsCodeApi` and a chat list in front. A mobile stylesheet adds full-width bubbles, larger touch targets and the composer pinned above the keyboard.
- **Allowed from the phone:** `send`, `cancel`, `decide`, `option`, `unqueue`, `steerQueued`, `upload`, and `autoApprove` *off* only. Turning automatic approval on stays on the computer.
- **Not offered on the phone:** `openFile`, `openDiff`, `attach` (a desktop file dialog), `dropFile` (replaced by `upload`), `openLink` and `copy`. Diffs are shown read-only from the snapshot, which already carries them.
- **One server per window.** Each Faustian window has its own extension host and its own chats, so each window runs its own server on its own port and pairs separately in phase 1. In phase 2 each window registers with the relay under the same device pairing, and the phone lists the windows. Open question: whether a single hub should own this later.

### Phase 2: the relay

- **What it does.** It only passes ciphertext between a paired phone and a computer. It never holds keys, chats or code.
- **Where it runs.** A Cloudflare Worker with Durable Objects keeps WebSocket pairs cheaply, likely within the free tier. A small Node server elsewhere would work too.
- **Where the phone page comes from.** The static page can be served from the project's GitHub Pages site (`/faustian/remote/`), so the relay serves no code.

## Security

The threat is remote code execution: anyone who controls a chat can make an agent run commands on the computer. The design must hold even if the relay or the network is hostile.

- **Off by default.** It is turned on per window with *Faustian: Pair A Phone*, and turns itself off after a set time (`faustian.remote.expiryHours`, default 12). The status bar shows it while it is on.
- **Pairing by QR code.**
  - Faustian shows a QR code with the address, a one-time pairing code (expires in 2 minutes) and, in phase 2, the computer's public key.
  - The phone generates its own key pair and sends its public key with the pairing code.
  - Faustian asks on the computer, "Allow this phone?", showing the phone's browser and a short code to compare.
  - Each device gets an id and a long random token.
- **Keys never reach a server.** The QR's secrets are in the URL fragment (`#...`), which browsers never send to any server.
- **Encryption.**
  - Phase 1: TLS with a self-signed certificate whose fingerprint is in the QR code. Alternatively, a plain HTTP page on the LAN with application-level encryption as in phase 2, to avoid certificate warnings.
  - Phase 2: end-to-end with WebCrypto. ECDH P-256 key agreement, AES-GCM messages, per-direction counters against replay. P-256 rather than X25519, because every phone browser supports it.
- **Devices.** *Faustian: Phone Devices* lists the paired phones with when each was last seen, and revokes any of them. Revoking closes its connections at once.
- **Limits.**
  - Rate limits on `post` and `upload`; an upload size cap (20 MB).
  - Projects for `start` come only from the known list, never an arbitrary path.
  - The server listens on the LAN interface only, never on every interface.
- **Audit.** Every remote action goes to `faustian.log`: device, chat and kind, never message text.
- **Warnings.** A chat in automatic approval or in an automatic mode carries a warning on the phone. Phone access turns off when the editor closes.

## Phone experience

- **Chat list:** nickname, tool logo and account colour, state (working, waiting for you, done), last line. Chats waiting for permission come first.
- **Chat view:**
  - the same timeline, diffs read-only;
  - permission cards with large Allow and Reject buttons;
  - a Stop button;
  - a composer with a camera or photo button.
- **New agent:** pick an account, then a project from the known list.
- **Install:** a manifest and icon make it a home screen app (PWA).
- **Connection:** a banner says when the computer is not reachable, then the page reconnects by itself.
- **Notifications** (phase 2): Web Push through the relay, with VAPID. Each notification carries as little as possible, for example "Deli Recep is waiting for your permission". On iPhone this works only once the page is added to the home screen (iOS 16.4 or later).

## The computer stays awake

- While phone access is on and a phone has been seen in the last hour:
  - macOS: Faustian holds `caffeinate -i`;
  - Linux: `systemd-inhibit`.
- The setting is `faustian.remote.keepAwake`, default on while phone access is on.
- A closed laptop lid still sleeps unless the computer is on power with an external display. The pairing screen says so.

## Settings and commands

- `faustian.remote.expiryHours` (12)
- `faustian.remote.keepAwake` (true)
- `faustian.remote.relay` (phase 2; the relay address)
- Commands:
  - *Faustian: Pair A Phone*
  - *Faustian: Phone Devices*
  - *Faustian: Turn Off Phone Access*
- A status bar item shows the number of phones connected.

## Phases

### Phase 1: same Wi-Fi (about 3–5 days)

1. Split the session snapshot and fan out `flush`, as above; the existing chat tabs must behave exactly as before.
2. `remote.js`:
   - the server, pairing, device tokens and the `chats`, `follow`, `post`, `start` and `upload` calls;
   - the allowlist and the limits.
3. The phone page: the `chat.js` shim, the chat list, the mobile stylesheet and the manifest.
4. Commands, settings, the status bar item, logging and keep-awake.
5. README and website sections.

Done when a phone on the same Wi-Fi can:
- pair by QR;
- see every chat of the window;
- follow one live;
- send a message with a photo;
- answer a permission card;
- stop a turn;
- start an agent in a known project.

Revoking a phone must cut it off within a second, and nothing must work before pairing or after expiry.

### Phase 2: anywhere (about 1–2 weeks)

1. The relay (Worker and Durable Objects), and end-to-end encryption on both ends.
2. The phone page served from GitHub Pages, with several windows per pairing.
3. Web Push for "waiting for permission" and "turn finished".

Done when phase 1's checks pass over mobile data. A dump of the relay's traffic must show only ciphertext, and a notification must arrive with the page closed (iPhone home screen app and Android Chrome).

## Tests

- **Unit tests:**
  - snapshot and fan-out: two viewers, the editor tab never misses an item;
  - the allowlist;
  - pairing expiry;
  - token checks;
  - rate limits;
  - the encryption round trip, and rejection of a replayed message.
- **In a test window over CDP**, as for other features: a headless phone browser pairs, follows a chat with a stub agent, answers a permission card and uploads a picture.
- **By hand:** an iPhone (Safari, home screen app) and an Android phone (Chrome), on Wi-Fi and, for phase 2, on mobile data.

## Open questions

1. Who hosts the relay, under which domain, and who pays if it outgrows the free tier?
2. One server per window, or a hub shared by all windows?
3. Should *Allow this phone?* also need the computer's login password?
4. What can a phone start: only known projects, or any folder under the projects root?
5. Should turning on automatic approval ever be allowed from the phone?
