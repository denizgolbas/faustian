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

The core is the same whatever the connection: a server in the extension that speaks the chat screen's messages, with every message encrypted end to end. How the phone reaches that server is a **connection method** the user picks, and can change while Faustian runs. A method only carries ciphertext, so changing it never weakens security.

```
                                   ┌─ LAN: phone ──Wi-Fi──▶ Faustian (port on the LAN interface)
phone page ── E2E-encrypted ──▶    ├─ Cloudflare quick tunnel: phone ──HTTPS──▶ trycloudflare.com ──▶ cloudflared ──▶ Faustian
                                   ├─ Cloudflare named tunnel: phone ──HTTPS──▶ your hostname ──▶ cloudflared ──▶ Faustian
                                   └─ Relay (later, optional): phone ──WSS──▶ relay ◀──WSS── Faustian
```

### Connection methods

| Method | What the user needs | Address | Works away from home | Notes |
| --- | --- | --- | --- | --- |
| **Same Wi-Fi** (`lan`) | nothing | `http://<computer>.local:<port>` or the LAN IP | no | fastest; nothing leaves the network |
| **Cloudflare quick tunnel** (`cloudflareQuick`) | `cloudflared` on the computer (Faustian offers to install it) | a random `https://….trycloudflare.com`, new on each start | yes | no account; Cloudflare sees only ciphertext |
| **Cloudflare named tunnel** (`cloudflareNamed`) | a Cloudflare account, a domain on it and a tunnel token | a fixed hostname of yours | yes | stable address; the token is kept in the editor's secret storage |
| **Relay** (`relay`, later) | an address of a relay | fixed | yes | only if we or someone else run one; not needed to start |

- **More than one at once.** Several methods can run at the same time: for example Same Wi-Fi and a quick tunnel together. The pairing QR code carries every active address, and the phone tries them in order (fastest first) and switches when one stops answering. With Faustian's *Automatic* choice (`auto`), the LAN and the quick tunnel both run when `cloudflared` is installed; otherwise the LAN alone.
- **Changing methods while running.** The settings and the *Phone Access* menu turn methods on and off without a restart. Paired phones are kept: the pairing belongs to the device keys, not to an address. When an address changes (a quick tunnel restarts with a new one), Faustian sends the new address to every paired phone over the method that still works, or as a push notification (phase 2), so the phone follows by itself. Re-scanning the QR code always works too.
- **Code shape.** `remote/hub.js` (the hub process: core server, protocol, devices), `remote/client.js` (each window's link to the hub), `remote/crypto.js`, and one file per method in `remote/methods/` (`lan.js`, `cloudflare-quick.js`, `cloudflare-named.js`, later `relay.js`). Each method has `start() → { url }`, `stop()` and status events (`starting`, `ready`, `failed`, `address changed`). The tunnels only forward to the core server's local port; the relay method would dial out instead.

### In the extension: the core server

- **Server.** An HTTP and WebSocket server on Node's own `http` module, plus a small WebSocket implementation (or the `ws` package, bundled), on `127.0.0.1` for the tunnels and, with Same Wi-Fi on, on the LAN interface. It serves the phone page and these calls, all inside the encrypted channel:

  | Call | Use |
  | --- | --- |
  | `chats` | open chats: nickname, account, tool, folder, title, state, waiting-for-permission flag, last activity |
  | `follow` / `unfollow` | stream a chat's `update` messages |
  | `post` | one of the allowed chat messages, below |
  | `start` | a new chat with an account in any folder |
  | `folders` | the known projects, and the subfolders of a folder, for the folder browser |
  | `upload` | a photo or file, size-limited, saved like a dropped file |

- **The page.** Built from `chat.js` and `chat.css`, with a shim for `acquireVsCodeApi` and a chat list in front. A mobile stylesheet adds full-width bubbles, larger touch targets and the composer pinned above the keyboard.
  - With Same Wi-Fi, Faustian serves the page itself. A page from an HTTPS site cannot open an unencrypted connection to a LAN address.
  - With a tunnel, the page comes through the tunnel, or from the project's GitHub Pages site (`/faustian/remote/`), whose fixed HTTPS address keeps a home screen app and its notifications working while tunnel addresses change.
- **Allowed from the phone:** `send`, `cancel`, `decide`, `option`, `unqueue`, `steerQueued`, `upload` and `autoApprove`. Turning on automatic approval, or choosing an automatic mode through `option`, first asks on the phone (decided).
- **Not offered on the phone:** `openFile`, `openDiff`, `attach` (a desktop file dialog), `dropFile` (replaced by `upload`), `openLink` and `copy`. Diffs are shown read-only from the snapshot, which already carries them.
- **One hub for every window (decided).** Each Faustian window has its own extension host and its own chats, so phone access lives in a small hub process (`remote/hub.js`, run with the editor's Node) instead of in any one window:
  - The hub owns the ports, the connection methods, the single `cloudflared`, the device list and the pairing.
  - Each window connects to it over a local socket (`~/.faustian/remote.sock`, owner-only), registers its chats and relays their updates and the phone's messages.
  - The first window that turns phone access on starts the hub. It keeps running across window reloads, and stops a few minutes after the last window disconnects.
  - The phone sees one list of chats from every window, each marked with its window's folder.

### `cloudflared`

- **Finding it.** Faustian looks for `cloudflared` on the PATH and in Homebrew's folders.
- **Installing it (decided: Faustian installs it itself).** When it is missing and a Cloudflare method is on, Faustian installs it without a prompt and says so in a notice:
  - the official release binary from Cloudflare's GitHub for this system and processor;
  - checked against its published checksum before it is run;
  - kept in `~/.faustian/bin`, so neither Homebrew nor administrator rights are needed.

  A `cloudflared` already on the PATH or in Homebrew's folders is used instead. A failed download or checksum leaves the method in `failed`, with the reason shown in *Phone Access*.
- **Quick tunnel.** Faustian runs `cloudflared tunnel --url http://127.0.0.1:<port>` and reads the `trycloudflare.com` address from its output. If `cloudflared` exits, Faustian restarts it with backoff and reports the new address.
- **Named tunnel.** Faustian runs `cloudflared tunnel run --token <token>`. The token is asked for once, kept in the editor's secret storage, and never shown or logged. The hostname is entered by the user.
- **Stopping.** `cloudflared` stops when phone access turns off, the method is switched off, or the window closes.

## Security

The threat is remote code execution: anyone who controls a chat can make an agent run commands on the computer. The design must hold even if the network, the tunnel provider or a relay is hostile.

- **Off by default.** It is turned on per window with *Faustian: Pair A Phone* or *Faustian: Phone Access*, and turns itself off after a set time (`faustian.remote.expiryHours`, default 12). The status bar shows it while it is on.
- **Pairing by QR code.**
  - Faustian shows a QR code with the active addresses, a one-time pairing code (expires in 2 minutes) and the computer's public key.
  - The phone generates its own key pair and sends its public key with the pairing code.
  - Faustian asks on the computer, "Allow this phone?", showing the phone's browser and a short code to compare. No password is asked (decided): the QR code, which is shown only on the computer's screen, and this approval are enough.
  - Each device gets an id; its public key is what lets it in afterwards.
- **Keys never reach a server.** The QR's secrets are in the URL fragment (`#...`), which browsers never send to any server.
- **Encryption, the same for every method.** End to end:
  - X25519 key agreement between the computer's key (made once, in `~/.faustian/remote/key.json`, owner-only) and the phone's key made at pairing;
  - per connection, two keys (one per direction) from HKDF-SHA256 over that secret, salted with a fresh nonce from each side;
  - ChaCha20-Poly1305 messages with a counter as nonce; a frame out of order or seen before closes the connection.

  Browsers turn WebCrypto off on plain `http://` pages, and the Same Wi-Fi page is plain HTTP; so the phone does all of this in plain JavaScript (`media/remote/crypto.js`, checked against RFC 7748 and RFC 8439 vectors and against Node in `test/remote-crypto.test.js`). The hub uses Node's crypto, and the same JavaScript for ChaCha20-Poly1305 when it runs on the editor's own Node, whose BoringSSL lacks that cipher. A tunnel provider or relay sees only ciphertext and message sizes.
- **Which page the phone runs.** On Same Wi-Fi the hub serves the page itself. Through a tunnel the phone opens the fixed page on GitHub Pages (`faustian.remote.pageUrl`), so the phone's saved keys stay with one origin even though a quick tunnel's address changes; that page asks the hub only for its public key (`/k`, checked against the fingerprint in the QR code) and opens the socket. The page allows scripts only from itself, and a chat's text is shown by the editor's own chat screen in a frame with the same rule.
- **Devices.** *Faustian: Phone Devices* lists the paired phones with when each was last seen, and revokes any of them. Revoking closes its connections at once.
- **Limits.**
  - Rate limits on `post` and `upload`; an upload size cap (20 MB).
  - `start` may use any folder on the computer (decided). The phone offers the known projects first and a folder browser beside them. Every start is logged with its folder.
  - The server listens on `127.0.0.1` for tunnels, and on the LAN interface only while Same Wi-Fi is on; never on every interface.
  - A tunnel exposes only the core server's port. Nothing else on the computer is reachable through it.
- **Audit.** Every remote action goes to `faustian.log`: device, chat and kind, never message text.
- **Warnings.** A chat in automatic approval or in an automatic mode carries a warning on the phone. Phone access turns off when the last editor window closes.

## Phone experience

- **Chat list:** nickname, tool logo and account colour, state (working, waiting for you, done), last line. Chats waiting for permission come first.
- **Chat view:**
  - the same timeline, diffs read-only;
  - permission cards with large Allow and Reject buttons;
  - a Stop button;
  - a composer with a camera or photo button.
- **New agent:** pick an account, then a project: the known ones first, or any folder through a folder browser.
- **Install:** a manifest and icon make it a home screen app (PWA).
- **Connection:** a banner says when the computer is not reachable, then the page reconnects by itself.
- **Notifications** (phase 2): Web Push, sent by Faustian itself to the phone's push service (Apple's or Google's) with a VAPID key; no server of ours is involved.
  - Each notification carries as little as possible, for example "Deli Recep is waiting for your permission".
  - Notifications are also how a phone learns a tunnel's new address.
  - On iPhone they work only once the page is added to the home screen (iOS 16.4 or later) from a fixed HTTPS address: the GitHub Pages page or a named tunnel, not a changing quick tunnel.

## The computer stays awake

- While phone access is on and a phone has been seen in the last hour:
  - macOS: Faustian holds `caffeinate -i`;
  - Linux: `systemd-inhibit`.
- The setting is `faustian.remote.keepAwake`, default on while phone access is on.
- A closed laptop lid still sleeps unless the computer is on power with an external display. The pairing screen says so.

## Settings and commands

- **`faustian.remote.methods`:** the connection methods to run.
  - `auto` (default): Same Wi-Fi, plus a quick tunnel when `cloudflared` is installed;
  - or any combination of `lan`, `cloudflareQuick`, `cloudflareNamed` and, later, `relay`.

  Changes apply at once, without a restart.
- **`faustian.remote.namedTunnelHostname`:** the hostname of a named tunnel. Its token is entered with a command and kept in secret storage.
- **`faustian.remote.lanPort`** (0: any free port).
- **`faustian.remote.expiryHours`** (12).
- **`faustian.remote.keepAwake`** (true).
- **`faustian.remote.relay`** (later): the relay address.
- **Commands:**
  - *Faustian: Pair A Phone*: the QR code carries every active address.
  - *Faustian: Phone Access*: one menu to turn access on and off, pick methods with their status (ready, starting, failed, and why), copy an address, and enter a named tunnel's token.
  - *Faustian: Phone Devices*.
  - *Faustian: Turn Off Phone Access*.
- **Status bar:** an item shows the methods running and the number of phones connected, for example "📱 Wi-Fi + Tunnel · 1". Clicking it opens *Phone Access*.

## Phases

### Phase 1: Same Wi-Fi and the quick tunnel (about 1 week)

1. Split the session snapshot and fan out `flush`, as above. The existing chat tabs must behave exactly as before.
2. The core server, pairing, device tokens and end-to-end encryption, with:
   - the `chats`, `follow`, `post`, `start` and `upload` calls;
   - the allowlist and the limits.
3. Connection methods with live switching: `lan` and `cloudflareQuick`, including finding, installing and restarting `cloudflared`, and several addresses in the QR code with fallback on the phone.
4. The phone page: the `chat.js` shim, the chat list, the mobile stylesheet and the manifest.
5. *Phone Access*, the other commands, settings, the status bar item, logging and keep-awake.
6. README and website sections.

Done when a phone can do all of the following, both on the same Wi-Fi and over mobile data through a quick tunnel:
- pair by QR;
- see every chat of the window;
- follow one live;
- send a message with a photo;
- answer a permission card;
- stop a turn;
- start an agent in a known project and in another folder.

Also:
- switching methods while a phone is connected keeps it paired, and it reconnects by itself;
- revoking a phone cuts it off within a second;
- nothing works before pairing or after expiry;
- a capture of the tunnel's traffic shows only ciphertext.

### Phase 2: a fixed address and notifications (about 1 week)

1. The `cloudflareNamed` method, with its token in secret storage.
2. The phone page on GitHub Pages, with several windows per pairing.
3. Web Push sent by Faustian:
   - "waiting for your permission" and "turn finished";
   - a quick tunnel's new address.

Done when:
- a notification arrives with the page closed, on an iPhone home screen app and on Android Chrome;
- after Faustian restarts with a new quick tunnel address, a paired phone reconnects without re-scanning.

### Later, if wanted: a relay

A `relay` method, for people who do not want `cloudflared` or Cloudflare. It would be a small service that passes ciphertext between a phone and a computer, for example a Cloudflare Worker with Durable Objects. It needs someone to host it, so it waits until there is a reason.

## Tests

- **Unit tests:**
  - snapshot and fan-out: two viewers, the editor tab never misses an item;
  - each connection method's start, stop and restart, with a fake `cloudflared` that prints an address and exits;
  - switching methods while connected;
  - the phone's fallback across several addresses;
  - the allowlist;
  - pairing expiry;
  - token checks;
  - rate limits;
  - the encryption round trip, and rejection of a replayed message.
- **In a test window over CDP**, as for other features: a headless phone browser pairs, follows a chat with a stub agent, answers a permission card and uploads a picture.
- **By hand:** an iPhone (Safari, home screen app) and an Android phone (Chrome), on Wi-Fi and, for phase 2, on mobile data.

## Decisions

1. **`cloudflared`:** Faustian installs it itself (checksum-verified, in `~/.faustian/bin`) and says so.
2. **Windows:** one hub for every window, with a single `cloudflared`.
3. **Approving a phone:** no password; the QR code on the computer's screen and the approval on the computer.
4. **Starting agents:** in any folder; known projects first, a folder browser for others.
5. **Automatic approval and automatic modes:** both can be turned on from the phone, after a confirmation on the phone that says what it means ("this agent will run commands without asking"). Turning them on from the phone is logged.

