# Plan: Faustian across computers

Status: phases 1, 2 and 3 built for **my computers** (branch `feature/multi-machine`); phases 4 and 5 and the relay are not. See *Built* below for what was built, the decisions taken while building, and what is left of those phases.

## Goal

One Faustian talks to the Faustian on another computer, and runs agents and chats there with that computer's accounts.

From a laptop, for example:

- see the chats of the desktop's Faustian (and of a colleague's computer or a build server, if they allow it), grouped by computer in the sidebar;
- open one of those chats in a tab, follow it live and steer it: send messages, stop a turn, answer its permission cards;
- start an agent on the desktop, with one of *the desktop's* accounts, in one of *the desktop's* folders, and get its results back;
- let an agent on the laptop hand work to an agent on the desktop, or ask it a question and wait for the answer;
- later, run the desktop's jobs, look at its Docker containers and drive its simulators, through the same connection and the same rules.

Not in scope:
- syncing repositories, files or settings between computers. A remote chat's files are shown read-only and fetched on demand; code moves through git, as today;
- moving an account (its sign-in, keys or folder) to another computer. Accounts stay where they are; only operations travel;
- running an agent from one computer inside another computer's folder (a remote shell or a mounted folder). An agent always runs on the computer that holds both its account and its folder;
- several people sharing one Faustian at the same time as equals. Another person's computer can lend chats and accounts, under that person's rules (see *Someone else's computer*);
- Windows.

This plan builds on:
- phone access (`docs/plans/remote-access.md`, merged): the hub, its socket `~/.faustian/remote/hub.sock`, its connection methods, pairing, devices and end-to-end encryption;
- the Faustian MCP server (`docs/plans/faustian-mcp.md`, branch `plan/faustian-mcp`, PR #5): the hub core, **Faustian Link**, and the rules for agents messaging agents;
- the Faustian CLI (`docs/plans/faustian-cli.md`, branch `plan/faustian-cli`, PR #3);
- jobs (`docs/plans/jobs.md`, PR #7), Docker (`docs/plans/docker.md`, PR #8) and simulators (`docs/plans/simulators.md`, PR #6), whose operations become reachable on another computer by the routing below, with no design of their own for it.

A plan for project management (hierarchical work items that start agents, `plan/project-management`) was not on the remote when this was written. The design leaves room for it: a work item that starts an agent calls `agent.start`, and that operation takes a `machine` like every other (see *Faustian Link across computers*).

## What exists to build on

- **The hub is already a server for remote devices.** `remote/hub.js` listens on `127.0.0.1` (for tunnels) and, with Same Wi-Fi on, on the LAN addresses. A device connects over a WebSocket at `/ws`, says `hello` (or `pair`), and from then on every frame is encrypted (`remote/crypto.js`: X25519, HKDF-SHA256, ChaCha20-Poly1305 with a counter nonce, replays and reordering refused).
- **Pairing already exists**, with what a computer needs: a one-time code (2 minutes), the hub's fingerprint in the link, the device's own key pair, a 6-digit compare code (`compareCode`), an approval on the computer, `devices.json` (owner-only) with `lastSeen`, *Phone Devices* with revoke, and expiry (`faustian.remote.expiryHours`).
- **The phone already does what a remote computer needs to do.** It lists chats (`chats`), follows one (`follow` / `unfollow`, then `update`s), posts allowed chat messages (`post`, through the `POSTABLE` allowlist), uploads, and starts agents (`accounts`, `folders`, `start`). The hub routes each request to the right window (`<window id>:<chat id>` keys) and the window answers it in `client.js`.
- **The chat screen runs anywhere.** `media/chat.js` talks only through messages. The phone runs it in a frame fed by the hub; the jobs plan runs it in an editor tab fed by the hub (a run's viewer tab). A remote chat's tab is the same thing, fed from another computer.
- **Several addresses, fallback and address changes.** The hub announces every working address; the phone tries them in order, keeps up to eight, and follows a quick tunnel's new address (`addresses` message).
- **Agents already message agents** inside one window ("Talks With" links, `@Name:` relays, `AUTO_RELAY_LIMIT` of 8 shared through `autoRelays`), and the MCP plan turns that into tools with reach rules, a hop counter, a wait-for check and caps.
- **Handover** (`handOver`, `transcriptOf`, `startChat(context, account, cwd, prompt)`) already starts a chat with another account from a summary or the transcript.
- **What is missing:**
  - `remote/ws.js` is a WebSocket *server* only; a hub cannot dial another hub;
  - the handshake knows only phones;
  - the chat list, the sidebar and Link know only one computer.

## Decisions proposed

1. **A computer is a paired device of a second kind.** It pairs through the same hub, code, compare code and approval as a phone, and is kept, listed and revoked beside phones. No second pairing system.
2. **Hubs talk to hubs; windows never talk to another computer.** A window asks its own hub; the hub forwards to the other computer's hub over one encrypted connection; that hub applies its own rules and routes to its own window, as it does for a phone.
3. **The target computer decides, always.** What another computer may do is a set of grants kept on the computer that is acted on, enforced by its hub and its windows. The other side only learns them, to hide what it may not do.
4. **One connection per pair, used both ways.** Whichever computer can reach the other dials. Once up, each side can act on the other within the grants the other gave. Only one of the two has to be reachable.
5. **Accounts never leave their computer.** Requests name an account by id; nothing about an account's folder, sign-in, keys, environment or MCP headers is ever sent. Usage counts on the account's own computer, and the interface always says whose account pays.
6. **My computers and someone else's are different cases.** The same person's computers trust each other at the level the target sets; another person's computer starts at "see shared chats only", and every start, job or device action there needs consent on that computer.
7. **Faustian Link gains one field, `machine`.** Every operation can be sent to another computer; the MCP tools, the CLI, jobs, Docker, simulators and work items get it without their own design.

## The owner's requirement: always see which computer

Added by the owner when phases 1 to 3 were built. The user must always see, and manage, which computer every agent and chat is on:

- the Chats panel is grouped by computer, **This Computer** first;
- every chat carries a small computer chip with the computer's name and an online/offline dot: on the chat's tab (the header's bar, and the title of another computer's chat: "Varyemez Temel · Desktop"), on the Chats panel's rows, and on the phone's list;
- the Chats panel has a filter by computer;
- a **Computers** view lists the paired computers: name, online or offline, last seen, its chats and running agents, and the actions pair, rename, unpair and grants (*What It May Do Here*);
- starting an agent asks on which computer when more than one is paired, this one by default;
- every new string is in English and Turkish.

The chip and the grouping show only once another computer is paired, so a Faustian on one computer looks as before.

## Built (phases 1 to 3)

What was built, by file:

- `remote/ws.js`: the WebSocket client (`connect`, masked frames, fragmentation) beside the server.
- `remote/handshake.js`: handshake version 2, Noise-KK-like: static and ephemeral X25519 keys on both sides, `ikm = ss || ee || es || se`, HKDF salted with the transcript hash, a confirmation HMAC from each side; the frames reuse the phone's counter channel. Fixed vectors in `test/remote-crypto.test.js`.
- `remote/peers.js`, in the hub: `machines.json` (owner-only), pairing links, both sides' approval with the compare code, one connection per pair with either side dialling, keepalive, reconnect with backoff (1 s to 60 s) and at once on a new network or after sleep, `resume` with kept events, the routing of Link operations by `machine` or a chat's computer prefix, the grant checks on the target, the outbox, reach rules, hop counter and wait chains across computers, per-link caps, `file.read` and `file.list` with the deny list, starting agents, revoke both ways, the audit log on both sides.
- `remote/mdns.js`: discovery with the daily tag.
- `link/machines.js`: the grant table, `machine` for the MCP tools, `list_machines`, and the terminal's management operations.
- `remote/machines-window.js` and `machinesui.js`: the window's part and the screens (commands, the Computers page `media/machines.js`, the remote chat tab on `chat.js`, read-only files and diffs, New Agent's *Where?* step); the Chats panel (`media/side.js`), the chat tab's chip (`media/chat.js`), the phone page's switcher and chips (`media/remote/app.js`).
- `cli/machines.js` and `cli/faustian.js`: `--machine`, `faustian machines`, `faustian machine accept|add|grants|revoke|rename|access`, exit code 8.
- Strings in `i18n-machines.js` (merged into `i18n.js`) and `package.nls*.json`, English and Turkish.

Tests (each runs with `node`, two or three real hubs in scratch homes linked over 127.0.0.1): `machines.test.js` (WebSocket client, grants for every operation and level, the management rows, the mDNS tag), `machines-hub.test.js` (phase 1's "Done when" at hub level), `machines-agents.test.js` (phase 2 and 3's, with the real window code and stub agents), `machines-cli.test.js` (the CLI, a build server paired from its terminal), `machines-ui.test.js` (the screens over a stand-in for the editor), and the handshake vectors in `remote-crypto.test.js`.

### Decisions taken while building

Where the plan left a choice open, its own proposal was taken; the owner then decided the four questions left after building (in 5, 6 and 10):

1. **Pairing** is by a pasted link (`faustian-pair:<addresses>#c=<code>&h=<fingerprint>`), valid once for five minutes, and both screens confirm the same six digits; there is no QR code for computers and no word code. A *reconnect link* (`#h=…&l=<link id>`) re-teaches a paired computer this one's addresses.
2. **Only my computers** pair (`owner: 'self'`); `--other` and someone else's computer are phase 5. The `owner` choice made on the target is enough (open question 3).
3. **Pairing is per pair** (open question 2): no shared "my computers" key.
4. **Who answers B's questions** (open question 1): B's own screen, as proposed; A's `faustian.mcp.agentReach` is checked on A only when it is `linked`, and B's `faustian.machines.agentReach` (`ask`, `linked`, `none`) decides on B.
5. **Grants on a new link** (the owner's decision): Steer (with all accounts and known projects for a later Start) on the target, nothing the other way until that computer's user says so; Start is turned on by hand. **The accounts list with usage** (never folders) needs **Start**, not See (the owner's decision): with See or Steer, `accounts.list` is refused, and the *Where?* step and the Computers page show no accounts and no usage. `canStart` says which may be used.
6. **Agents starting agents on another computer** (open question 8, the owner's decision): **off by default for every link**, existing links included, and turned on per link by the owner of the computer reached: *What It May Do Here* (from the Computers page or Computer Access) has a switch *Its Agents May Start Agents And Message Chats Here* apart from the level, and `faustian machine grants <computer> --agents on|off`. It is the grant's `agents` field. Off: an agent's start there and an agent's message to a chat there are both refused, with the reason and where to turn it on (the user's own messages and starts follow the level as before). Checked by the computer reached; while it is offline, the caller refuses with what it last said rather than keep the message in the outbox. On: the caps still apply (6 starts and 60 messages an hour per link), `faustian.machines.agentReach` still decides per chat (`ask` by default), and an agent started that way starts none anywhere.
7. **Remote history** (open question 4): open chats only.
8. **Caching B's content on A** (open question 7): nothing on disk; an offline tab keeps what was in memory, read only, with a banner.
9. **Waking B** (open question 5): no Wake-on-LAN; the target keeps itself awake while another computer works with it (the hub's existing keep-awake).
10. **mDNS** (the owner's decision): discovery on by default (`faustian.machines.discovery`), advertising only while this computer accepts computers; browsing finds paired computers on the local network by the daily tag. Without dns-sd or Avahi (open question 6): no discovery; known addresses only. A test hub (loopback only) never advertises.
11. **One chat steered from two computers** (open question 9): no holding; both labels show.
12. **Version skew** (open question 10): handshake version 2 is required; an operation the other side does not know is refused as `unknown operation`, which the screens show.
13. **Phones** keep handshake version 1 (open question 11).
14. **The outbox** is used by the screens and by agents; the CLI only with `--queue` (offline without it: exit code 8). A queued message is withdrawn from the tab's notice or the Computers page, and dropped with a notice after `faustian.machines.outboxHours`.
15. **Link ids** are `m` and ten lower-case letters or digits, never eight hex digits like a window id; a computer's name never contains `:`.
16. **Managing computers over Link** (`machine.accept`, `.answer`, `.add`, `.setGrants`, `.revoke`, `.rename`, `.access`) needs the terminal's `control` grant, is never an agent's and never an MCP tool, and names the computer `computer`, not `machine` (which would send the call there). A pairing question for a terminal comes as a `machine.pairAsk` event.
17. **A computer without a screen**: `faustian machine accept` starts the hub when none runs, and the hub stays up while it accepts computers (`faustian machine accept --name "Build Server"` names it). Its connection methods are the hub's defaults.
18. **The remote chat tab** runs `chat.js` with the other computer's updates; the bar's *Hand Over* and *Talks With* menus are empty there (not across computers yet), and actions with no meaning across computers (attach from this disk, `/mcp`) say so.
19. **No relay.**
20. **Windows** (named pipe hub) works as before: the tests run there in CI; discovery needs Bonjour's `dns-sd`.

### Left of phases 1 to 3

- *Hand Over To* a remote account, matching folders by git remote, the "not pushed" warning (phase 2, item 2). *Report back here* is built for New Agent's *Where?*.
- The accounts panel under each linked computer (phase 1's sidebar section); accounts show in the *Where?* step only.
- A folder browser on B beyond its known projects (`folders` with `any` is answered by the hub, the screen offers known projects).
- *Faustian: Computer Activity* (the target's side of the audit, for 7 days) and *Share This Chat With…*.
- The Chats panel lists another computer's open chats as one list, not by its windows' folders, and shows no count of waiting cards on the heading.
- In test windows over CDP and by hand (two Macs, a tunnel, a Linux server over SSH): not done here; the automated tests stand in for them.

## Pairing computers

### Two computers, one flow

Pairing is started on the computer that will be acted on (the **target**, B) and finished on the one that will act (the **caller**, A). A link is one record on both sides; grants are set per direction, on the side they protect.

1. On B: *Faustian: Let Another Computer In* (or `faustian machine accept` in a terminal, for a computer without a screen, see *The CLI*). It turns on the hub's server if needed and shows:
   - a QR code and the same thing as a **pairing link** to copy: `faustian-pair:<addresses>#c=<one-time code>&h=<B's fingerprint>`. The secret part is in the fragment, as for phones;
   - a short **pairing word code** for the same LAN, read aloud and typed (for example `amber-tiger-42`), valid with mDNS discovery only (see *Finding each other*);
   - a choice: **"One of my computers"** or **"Someone else's computer"** (see *Trust levels*);
   - the code lasts 5 minutes (phones: 2), since it is copied between two computers rather than scanned.
2. On A: *Faustian: Add A Computer*. It offers:
   - computers found on the local network that are waiting for pairing (by mDNS), with their names; picking one asks for the word code B shows;
   - pasting a pairing link (from a message, a password manager, a shared note);
   - scanning the QR code with A's camera is not offered; a phone can open the link instead and send it over (later, if wanted).
3. A dials one of B's addresses and sends a `pair` frame: A's hub public key (A's existing `~/.faustian/remote/key.json`, which becomes the computer's identity), A's name, A's app version, and the one-time code, sealed to B's key as the phone's `pair` is.
4. **Both screens show the compare code** (`compareCode(B, A)`, the same 6 digits) and ask. B: "Allow Deniz's MacBook Air to connect? Check that it shows 482 913." A: "Desktop shows 482 913?". Pairing completes only when both say yes; a phone pairing needs only the computer's yes, but a computer pairing protects both sides, since each may later act on the other.
5. B shows the grant page for A at once (defaults in the next section). A gets B's grants for it in the `ready` message and shows B in its sidebar.
6. Both write the link: `~/.faustian/remote/machines.json` (owner-only, beside `devices.json`), per link:
   - `id`, `name` (editable), the other side's public key and fingerprint, `owner` (`self` or `other`), `created`, `lastSeen`, `expires`;
   - the grants this side gives the other (`grants`), and those the other gave it as last told (`theirGrants`, for display only);
   - the other's addresses, newest first, at most eight.

The other direction needs no second pairing: on A, *Faustian: Computers → Desktop → What Desktop May Do Here* sets A's grants for B, which start at nothing for a link made from B's side. Most people only ever act in one direction.

### Trust levels

Per link, on the target. The levels are cumulative; each includes the ones above it.

| Level | Link grant | What the other computer may do here |
| --- | --- | --- |
| **See** | `see` | the chat list; follow a chat live; read its transcript; read its files and diffs, read-only; the list of accounts (label, tool, colour, signed in, usage left) and known projects |
| **Steer** | `steer` | send messages, stop a turn, answer permission cards, unqueue and steer queued messages, pick model and effort, link chats ("Talks With"); every `post` kind the phone may send, except the automatic ones (see *Security*) |
| **Start** | `start` | start agents with the accounts it lists (`accounts: ['*']` or chosen ids), in the folders it lists (`folders: 'any'`, `'projects'` or chosen paths); hand a chat over to one of these accounts |
| **Jobs** | `jobs` | list jobs and their history, run an existing job, cancel a run; never create, change or delete a job (the jobs plan's rule for anything not at the editor) |
| **Devices** | `devices` | Docker's read and operate tiers, and simulators: list, boot, run, screenshot, input, watch the screen. Never Docker's destroy tier, prune, device erase or delete (see *Security*) |

Two separate switches, also on the target and off by default:

| Switch | Meaning |
| --- | --- |
| `auto` | the other computer may turn on automatic approval or an automatic mode in a chat here *without* a dialog on this screen. For a build server nobody sits at. Only settable in this computer's editor, never over the connection. Not offered for someone else's computer |
| `phones` | the other computer may show this computer's chats to its own paired phones (see *The phone*). On by default for my computers, off for someone else's |

Defaults when pairing:

| | My computer | Someone else's computer |
| --- | --- | --- |
| Level | **Steer** (the page offers Start, Jobs and Devices as one tick each) | **See**, of shared chats only |
| Accounts for Start | all | none until chosen |
| Folders for Start | known projects (any folder with one more tick) | none until chosen |
| Pairing lasts | until revoked; dropped after 90 days unseen | 7 days (`faustian.machines.guestDays`, at most 30), renewed only on the target |
| `auto` | off | not offered |
| `phones` | on | off |

### My computer, or someone else's

The target cannot prove who sits at the other computer; `owner` is the target user's statement at pairing, and it changes what is allowed, not who is trusted to tell the truth.

- **My computers** (`owner: self`). The same person on both ends. Grants are as the table says; consent is the grant itself, given once.
- **Someone else's computer** (`owner: other`). A colleague, a pair-programming partner, a shared build server run by someone else. Stricter in five ways:
  1. **Per-chat sharing.** The other computer sees only chats shared with it (*Share This Chat With…* in a chat's `...` menu, or "share every chat in this folder"), plus the chats it started here. Not the whole chat list, not other windows.
  2. **Consent on the target for every start, job and device action.** A dialog on B: "Ayşe's MacBook wants to start Claude · Work in `~/Projects/shop` with: *write the release notes*. Allow once / Allow for 1 hour / Deny". No answer in 2 minutes is a refusal. "Allow for 1 hour" is kept in the hub's memory only.
  3. **Permission cards** can be answered with allow once or reject only, never "allow always", and only in chats the other computer started or that were shared with Steer.
  4. **Files**: only under the chat's own folder, with the deny list below, and never from a folder no shared chat uses.
  5. **No automatic approval, no automatic modes, no `phones`, no agent of theirs starting agents here.**
- The owner can be changed later only from `other` to `self` on the target, with the compare code shown again.

### Devices list and revoke

- *Faustian: Phone Devices* becomes *Faustian: Paired Devices*, with two groups: **Phones** and **Computers**. For a computer: name, mine or someone else's, online, last seen, the address in use, what it may do here, what it lets this computer do, when the link expires.
- **Revoke** on either side:
  - deletes the other side's key from `machines.json` and closes the connection within a second;
  - tells the other side, best effort, so it shows "Desktop removed this link" instead of "offline";
  - drops everything queued for or from that computer;
  - asks, when the revoked computer started agents here: "Stop the 2 agents Laptop started here?" Agents that keep running are this computer's chats from then on, marked "started by Laptop (removed)".
- A link that expires is revoked the same way, with a notice on both sides a day before for someone else's computer.

## Transport

### The connection

- **One WebSocket per pair, dialled by whichever side can.** The caller dials `ws://<lan>/ws` or `wss://<tunnel>/ws`, exactly like a phone. The hub's existing servers carry it; a computer needs no extra port.
- **A WebSocket client** is added to `remote/ws.js` (`connect(url)`, on `http`/`https`, masked frames as the client side must send them), with no dependency, like the server.
- **The handshake, version 2.** The phone's handshake derives its keys from the two long-term keys only, which is enough for a phone that pairs for hours. A computer link lasts months, so it adds forward secrecy and mutual proof:
  - each side sends, besides its nonce, a fresh X25519 key made for this connection;
  - the session keys come from HKDF over both the static-static and the ephemeral-ephemeral secrets, salted with both nonces (the Noise `KK` pattern, written in the same ~100 lines as `remote/crypto.js`);
  - each side then sends a short confirmation (an HMAC of the handshake transcript) before anything else; a wrong key on either side closes the connection;
  - the frames after it are the same `channel` as today, so the hub's code and the JavaScript ChaCha20-Poly1305 it uses on the editor's Node do not change.

  Phones may move to version 2 later; nothing here needs them to.
- **Versions.** `hello` carries the protocol version and the app version. A request the other side does not know returns `unknown-op`, shown as "Desktop's Faustian is older; update it for this".
- **Keepalive.** Ping every 20 seconds; three missed pings mark the other computer offline. The WebSocket's own ping (`remote/ws.js`, 25 seconds) stays for proxies and tunnels.

### Finding each other

Each hub keeps the other's addresses, newest first, and tries them in this order, as the phone does: LAN address found by mDNS, last known LAN address, private-network address, named tunnel, quick tunnel, relay.

| Method | When it works | What it needs | Notes |
| --- | --- | --- | --- |
| **Same network, found by mDNS** (`lan`) | both on one LAN | nothing | the fastest; nothing leaves the network |
| **Private network** (`lan` on an overlay) | both on one Tailscale, ZeroTier or WireGuard network | the overlay, set up by the user | the `lan` method also serves on the overlay's addresses (Tailscale's `100.64.0.0/10`, which `lanAddresses` skips today) when `faustian.machines.privateNetworks` is on |
| **Cloudflare named tunnel** (`cloudflareNamed`) | anywhere | a Cloudflare account and a hostname | a stable address; the right choice for an always-on desktop or build server |
| **Cloudflare quick tunnel** (`cloudflareQuick`) | anywhere | `cloudflared` (Faustian installs it) | the address changes on every start; see below |
| **Relay** (`relay`, later) | anywhere, both behind NAT | an address of a relay | see *Relay, later* |

- **mDNS (Bonjour).** While machine access is on, the hub advertises `_faustian._tcp` on the LAN:
  - during pairing, with the computer's name, so *Add A Computer* lists it;
  - otherwise with no name, only a `tag`: the first 8 bytes of an HMAC of the day's date keyed with the hub's public key. A paired computer, which knows that key, recognises it; a stranger on a café network sees an anonymous Faustian that changes tag every day.
  - On macOS the hub runs `dns-sd -R` and `dns-sd -B` (always installed, and it does not fight `mDNSResponder` for port 5353). On Linux it uses `avahi-publish` and `avahi-browse` when present, and otherwise skips discovery (the last known LAN address and tunnels still work).
- **Both behind NAT.** Only one side needs to be reachable. The usual cases:
  - laptop and desktop at home: LAN;
  - laptop out, desktop at home: the desktop runs a tunnel (named is best); the laptop dials it;
  - both away from each other, neither with a tunnel: no connection until the relay exists. The *Computers* page says so and suggests a named tunnel on the computer that is on most.
- **A quick tunnel's new address.** On restart, the hub sends its new addresses to every connected computer and phone (as it does for phones today). A computer that was offline at that moment cannot learn it by itself; it tries the others' addresses in turn, and when none answers, the *Computers* page offers *Reconnect With A Link*: B shows a reconnect link (addresses and fingerprint, no one-time code), and pasting it on A reconnects without a new approval, since the keys are already known.

### Sleep, reconnects and queued messages

- **Reconnecting.** On a drop, the caller retries with backoff (1 s, doubling, at most 60 s), and at once when the system wakes or a network appears (`os.networkInterfaces()` checked every 10 seconds, as `lan.js` does every 30). Either side may dial; the one connection left standing wins, the other is closed.
- **On reconnect**, the caller sends `resume` with the last event number it saw. The other side:
  - sends the chat list and, for every followed chat, a full snapshot (state is re-sent, never replayed);
  - replays the events it kept for that computer after that number: replies to its messages (`done`), finished runs, consent answers. Events are kept for 24 hours, at most 500 per computer.
- **The outbox.** While B is offline, A keeps in an outbox, per chat:
  - messages to B's chats (typed by the user or sent by an agent), each with an id; the composer shows "will be sent when Desktop is back", and the message can be withdrawn there;
  - nothing else. Answering a permission card, stopping a turn, starting an agent and changing a mode fail at once with "Desktop is offline": a stale decision or a start an hour late is worse than none.
  - An outbox message older than `faustian.machines.outboxHours` (1) is dropped with a notice in the chat it was for.
  - B keeps the ids it has seen for 24 hours, so a message sent twice across a reconnect is delivered once.
- **While offline**, B's chats stay in A's sidebar greyed, with "offline since 10:42"; an open remote tab keeps the last snapshot, read-only, with a banner. Nothing of B's is written to A's disk.
- **Staying awake.** B holds `caffeinate -i` / `systemd-inhibit` (phone access's `keepAwake`) while another computer follows one of its chats, or while an agent started from another computer is running, and for an hour after the last of either. A closed laptop lid still sleeps; the *Computers* page says so for a laptop used as a target.
- **Waking a sleeping computer** (Wake-on-LAN, or the `pmset` schedule the jobs plan describes) is left for later; see *Open questions*.

### Relay, later

For two computers both behind NAT with no tunnel. The same relay phone access leaves for later: a small service that passes ciphertext between two connections that meet at a mailbox. For computers, the mailbox id is derived from the link's shared secret (an HKDF output both can compute, nobody else can), so a relay learns neither who is talking nor what. It needs someone to host it (a Cloudflare Worker with a Durable Object is enough), so it waits for a reason, as in the phone plan.

## Model: remote chats in this Faustian

### Where the work happens

```
 Laptop (A)                                                    Desktop (B)
 ┌───────────────────────────┐                                ┌───────────────────────────┐
 │ window ─┐                 │                                │                 ┌─ window │
 │ window ─┤                 │      one WebSocket, E2E        │                 ├─ window │
 │ CLI ────┼── hub ── peers ─┼─── LAN / tunnel / relay ───────┼─ peers ── hub ──┼─ runner │
 │ MCP ────┘   (Link ops)    │   (either side dials)          │   (Link ops,    └─ phone  │
 │ phone ──────┘             │                                │    grants for A)          │
 └───────────────────────────┘                                └───────────────────────────┘
```

- **`remote/peers.js`**, in the hub: the computer links, their connections, the outbox, the kept events, and the forwarding of requests.
- **Routing.** A request carrying `machine: <id>` for another computer goes from the local hub to that computer's hub as `{ t: 'call', id, op, args, from }`. B's hub checks the grant for the op, then routes it as it routes a phone's request: to the chat's window, to a window for `accounts`, `folders` and `start`, to a runner (jobs plan) or to its Docker or device service.
- **`from`** (the MCP plan's field) gains a computer: `{ kind: 'machine', machine: <A's id>, name: 'Laptop', via: { kind: 'chat' | 'window' | 'client' | 'phone', ... } }`. B's window uses it for the label, the log and its rules.
- **Keys.** Remote chats are keyed `<machine>:<window>:<chat>` on A; local ones keep `<window>:<chat>`.

### The sidebar

- The Chats panel groups open chats by computer: **This Computer** first, then each linked computer with its name, a dot for online, "mine" or the owner's name, and its chats grouped by its windows' folders, as on the phone.
- An offline computer is collapsed and greyed; a computer with a chat waiting for permission shows the count on its heading, as local chats do.
- Earlier chats (the history list, `~/.faustian/chats.json`) stay local in phase 1. A remote computer's history is a later addition (`chats.history` over the link), see *Open questions*.
- The accounts panel shows, under each linked computer with Start, its accounts with their usage left, read from B's own readings (`usage.js`), and nothing else about them.

### A remote chat in a tab

- **The same chat screen.** A remote chat opens as an editor tab running `chat.js`, fed by following the chat through the hub: the path of the phone's frame and of the jobs plan's run tab. One viewer implementation serves all three.
- **What it can do is what B allows.** The `ready` message carries B's grants for A; the tab hides what is not allowed (the composer with See only; the auto-approve switch unless `auto`), and B refuses it anyway if it is sent.
- **Who and whose.** The tab's title has the computer: "Varyemez Temel · Desktop". Its header shows "Runs on Desktop, with Desktop's Claude · Work account", in that account's colour, with its usage left.
- **Actions that are local by nature** change meaning:
  - `openFile` and `openDiff` open the file or diff read-only from B (below);
  - `attach` and `dropFile` send the file to B as an `upload` (20 MB cap, as for the phone), saved in B's `.faustian/attachments`;
  - `openLink` opens the link on A;
  - *Continue In A Tab*, *Hand Over* and *Talks With* work across computers (below).

### Files and diffs of a remote chat

No syncing. What the user looks at is fetched when looked at.

- **Diffs** are already in the snapshot (`diffs` of edit items), so they are shown at once, read-only, in a diff editor between two read-only documents.
- **Files** open through a read-only file system provider, `faustian-remote://<machine>/<path>` (`isReadonly: true`), which asks B with `file.read`:
  - only files under the chat's own folder, or named by one of its items;
  - at most 2 MB per file, text and images only;
  - never: account folders, `~/.faustian/`, `~/.ssh/`, `~/.aws/`, `~/.config/gcloud/`, `~/.docker/config.json`, `.env*`, `*.pem`, `*.key`, `id_*`, `*.p12`, keychains. The deny list is B's, and B's user can extend it (`faustian.machines.denyFiles`);
  - each read is logged on B (path, size), and counted against a limit (60 reads a minute per computer).
- **A folder listing** (`file.list`) for the same tree, so the explorer-like quick open (*Open File On Desktop…*) works inside the chat's folder.
- **A whole repository** is not offered: that is git's job. *Open On Desktop In A Terminal* is not offered either (it would be a remote shell).

### Starting an agent on another computer

- **New Agent** gains a first step when a computer with Start is linked: **Where?** This Computer, or one of the others (offline ones greyed). Then, as on the phone:
  1. **Account**: B's accounts allowed for A, each with tool, label, colour and usage left. Under the list: "Usage counts against Desktop's account."
  2. **Folder**: B's known projects first, then a folder browser on B (`folders`), limited to what the grant allows.
  3. **First message** (optional), as the CLI plan's `start` takes it.
- B starts the chat in one of its windows (the window whose folder contains the target, then the last focused, then any; with no window open, as a runner when the jobs plan has made runners possible). A opens the remote tab.
- **Same project on both computers.** When the user starts "on Desktop" from a chat or folder on the laptop, A sends the folder's git remote URL and branch; B proposes its own folder with the same remote (from `projects.js`, which already finds repositories). A warns, before starting, when the laptop's work is not where B can see it: "This branch has 3 commits and 5 changed files that are not pushed. Desktop will not see them." with *Push First* and *Start Anyway*.
- **Hand Over To** lists the accounts of linked computers with Start. The handover text (summary or transcript, as today) travels to B, which starts the chat in the matching folder found as above. The local chat says "Handed over to Varyemez Temel on Desktop".

### Getting results back

- A remote agent's reply is the remote chat itself: followed in the tab, with notifications on A when it finishes or waits for permission, as for local chats.
- Started with a first message and *Report back here* (a tick in New Agent when started from a chat), the finished turn's reply comes back to the starting chat as a labelled message, the way relays bring replies back today.
- Files the agent changed stay on B; the chat's diffs show what changed, and git carries it home.

## Accounts never leave their computer

- **What crosses the link about an account:** id, tool, label, colour, signed in or not, plan name, usage left per window and when it resets. Never its folder path, sign-in files, keychain items, API keys, environment (`accountEnv`), MCP servers' headers or tokens.
- **Requests name an account by id.** B looks it up in its own `accounts.json`; an id it does not have, or that the grant does not include, is refused.
- **The agent runs on B with B's everything:** B's account folder, B's MCP servers and their sign-ins, B's tools and their versions. A's MCP servers are not given to a chat on B.
- **Who pays is always visible:**
  - in New Agent, under the account list, and on the remote tab's header (above);
  - B's token log (`tokenlog.record`) records turns of chats started or steered from another computer with `by: { machine, name }`, so B's statistics and usage reports can show "from Laptop: 1.2 M tokens this week";
  - A's statistics count only A's accounts; remote turns appear in a separate line, "on other computers", read from B on demand;
  - a chat that hits its account's limit on B says so in the remote tab, with B's account named.
- **Signing in** an account on B (`signin`) can be started from A only on my computers; the browser opens on B, so it only makes sense when someone is at B. On someone else's computer it is not offered.

## Faustian Link across computers

### Addressing a computer

- **Every Link operation takes an optional `machine`.** Absent: this computer. Present: the link's id or name (`desktop`, `Desktop`, a unique prefix), resolved by Link's `resolve.js` like chats and accounts; two matches is an error that lists both.
- **String handles take a computer prefix**, for people and agents who type names:
  - `desktop:Temel`, `desktop:Varyemez Temel`: a nickname on that computer;
  - `<machine>:<window>:<chat>`: a full key;
  - `Temel` alone: this computer first; if no chat matches here and exactly one linked computer has one, that one, with the computer named in the answer.

  Computer names are kept distinct from window ids (eight hex digits) and from each other.
- **New operations:**

| Operation | Arguments | Notes |
| --- | --- | --- |
| `machines.list` | | linked computers: id, name, mine or not, online, last seen, the grants this side has there |
| `machine.grants` | `machine` | the grants this computer gives that one, and those it has there |
| `file.read` | `chat`, `path` | read-only, limits above; for the remote tab, not for agents (see below) |
| `file.list` | `chat`, `path?` | the same tree |
| `chats.history` | `machine`, `account?` | later |

- **Existing operations** (from the MCP, CLI, jobs, Docker and simulator plans) are unchanged apart from `machine`, and each maps to one grant:

| Grant | Operations |
| --- | --- |
| `see` | `chats.list`, `chat.read`, `chat.follow`, `projects.list`, `file.read`, `file.list`, `reply.wait` |
| `steer` | `chat.send`, `chat.stop`, `permission.answer` (with the limits of *Security*), `post` kinds `option` (non-automatic values), `unqueue`, `steerQueued`, `link` |
| `start` | `accounts.list` (with usage; the owner's decision), `agent.start`, `folders` |
| `agents` (a switch, off by default) | an agent's `agent.start` and `chat.send` from the other computer; the user's own follow the level |
| `jobs` | `jobs.list`, `jobs.get`, `jobs.history`, `jobs.run`, `runs.get`, `runs.wait`, `runs.cancel` |
| `devices` | Docker's read and operate rows; simulator operations except `device.erase`, `device.delete` and privacy `reset` |

The table lives in `link/ops.js`, as the MCP plan's open question 7 suggests for the phone's `POSTABLE`: phones, computers, outside clients and agents become columns of one table, and the hub checks the column of the caller.

### Agents talking across computers

The MCP plan's rules hold as they are; a computer boundary adds a caller kind, not new rules.

- **Tools.** The `faustian` MCP server's tools take `machine` where they take `chat`, and `list_chats` returns chats of every linked computer where this computer has See, each with `machine` and `canMessage`. One new tool, `list_machines` (name, online, what this computer may do there). Agents see a computer only if this computer has a grant there.
- **Reach.** On B, a message from an agent on A is checked twice:
  - by A's own rules for its agent (links, `faustian.mcp.agentReach`), before it leaves;
  - by B's rules for incoming agents: B's chats linked to that remote chat ("Talks With" across computers, held by both hubs while both chats are open) are reachable; any other chat follows `faustian.machines.agentReach` on B: `ask` (default for my computers: a non-blocking question on B, or on A when B has nobody at it and the link is mine, see open questions), `linked`, or `none` (always for someone else's computer, except chats shared with Steer).
- **One hop counter across computers.** The message carries `hops` (the sender's `autoRelays` plus one); B's target takes it over; `@Name:` relays, `send_message` and cross-computer messages all count against the same `AUTO_RELAY_LIMIT` of 8. The user writing to a chat, on either computer, sets it back to 0.
- **Waiting in a circle across computers.** No hub sees the whole wait-for graph, so a message sent with `wait` carries its **wait chain**: the list of `(machine, chat)` already waiting along this path. A chat on B that sends on with `wait` adds itself. A message whose target is already in its chain is refused at once, with the MCP plan's wording. A chain longer than 4 is refused too.
- **Caps.** The MCP plan's caps per chat stay. On top, per link and per direction:
  - at most 60 agent messages an hour;
  - at most 6 agents started an hour by agents, only with Start, only in B's known projects (never the folder browser), and an agent started by a remote agent may start none;
  - waits are bounded by the MCP plan's `timeoutSeconds` (45 by default, then `pending` and `wait_reply`); a reply that comes while A is offline is kept on B for 24 hours.
- **Agents read remote files only through chats.** No MCP tool reads another computer's files; an agent asks the remote agent, which reads them under its own permission cards. `file.read` is for the user's tab.
- **Agents never answer permission cards** anywhere, and never turn on automatic approval or automatic modes, on any computer (MCP plan decision 3).
- **Showing the sender's computer.** Labels name the computer when the two sides are on different ones:
  - `Deli Recep (Laptop) → Varyemez Temel`, and the reply `Varyemez Temel → Deli Recep (Laptop)`;
  - a chat started by a remote agent begins with a notice: "Started by Deli Recep on Laptop, with this computer's Claude · Work account";
  - the note an agent gets (`introduce`, `systemNote`) says which of its peers are on another computer, so it knows files are not shared.

### Jobs, Docker and simulators on another computer

Nothing is designed for them here beyond the routing, which is the point:

- **Jobs.** `jobs.run` with `machine` runs B's job on B, as B's scheduled runs do, with B's account, limits and allowlist. The run appears under B in A's sidebar and opens as a remote tab. The jobs plan's "not in scope: running jobs on another computer" is answered by this. Defining a job *for* another computer is done on that computer (or by its CLI over SSH); a job on A may launch a job on B as a chain step only when A has Jobs on B, and the step is shown as "on Desktop" in the job page.
- **Docker.** The Docker view gains B's engines as engines of their own ("Desktop · OrbStack"), with read and operate as the grant allows. Destroy and prune are not offered from another computer at all; they are done at B.
- **Simulators.** B's devices appear in A's device list under B; the screen is watched through the same frame stream the phone uses (one frame in flight, acknowledged), over the link. Running an app builds on B from B's folder. Erase and delete are not offered from another computer.
- **Work items** (project management, when planned): a work item that says "run on Desktop" calls `agent.start` with `machine`, under the same Start grant and consent.

## Security

The threat is the phone plan's, made larger: whoever steers a chat can make an agent run commands, and now the one steering can be another computer, possibly another person's, possibly compromised, possibly an agent there that was talked into it. The design must hold if the network, a tunnel, a relay or the other computer is hostile.

- **The target decides.** Grants are kept in B's `machines.json` and checked by B's hub for every request, and again by B's window for anything that reaches a chat. A's knowledge of B's grants is only for display. Nothing A sends can change B's grants, `auto` or `phones`; those are set in B's editor or B's CLI on B's terminal.
- **A compromised computer of mine** can do on B everything B granted it. That is what "my computer" means, and the grant page says it plainly: "Laptop will be able to run agents here with your accounts." Start, Jobs and Devices are separate ticks for that reason.
- **Automatic approval and automatic modes from another computer:**
  - someone else's computer: not offered;
  - my computer without `auto`: allowed only after a dialog on B ("Laptop wants Deli Recep to change files and run commands without asking. Allow?"); no answer in 2 minutes is a refusal. With nobody at B, it cannot happen;
  - my computer with `auto` (set on B, for a build server): no dialog; logged on both sides, and the remote tab carries the warning the phone shows;
  - "allow always" on a permission card counts as automatic and follows the same rule.
- **Destructive operations** (Docker destroy and prune, device erase and delete) are not offered across computers. They are done at the computer.
- **Pairing** needs both screens: the compare code is confirmed on A and on B. The one-time code lasts 5 minutes and pairs one computer. A pairing link used twice is refused.
- **Machine access is off by default**, and separate from phone access:
  - *Faustian: Computer Access* turns accepting computers on; it turns itself off after `faustian.machines.expiryHours` (12), like phone access;
  - per link, on B, *Keep accepting Laptop while Faustian runs* lifts that expiry for one of my computers (a desktop, a build server); never for someone else's;
  - dialling out needs nothing turned on: A acts on B only if B accepts.
  - The status bar's remote item shows computers too: "📱 1 · 🖥 2".
- **Rate limits per link:** 120 actions in 10 seconds for my computers (as the CLI's), 30 for someone else's (as a phone's); uploads 20 MB; file reads as above.
- **Audit on both sides.** Every request across a link is logged by the caller (`faustian.log`: computer, operation, chat, result) and by the target (the hub's log and `faustian.log`: computer, who on it (window, CLI, agent nickname, phone), operation, chat, account, folder, result). Never message text, file contents or prompts. *Faustian: Computer Activity* shows the target's side for the last 7 days, per computer, so the user sees what was done here from elsewhere.
- **Nothing secret travels.** No token, key or account file is sent over a link or written to a log; the named tunnel's token stays in secret storage as now. Pairing links are shown once and not logged.
- **What the hub cannot stop**, as the MCP plan says: an agent on B allowed to run any shell command can do anything B's user can. Its permission cards are the boundary, and from another computer they are answered under the rules above.

## The CLI and the phone

### The CLI

- **`--machine <name>`** (`-m`) on every command of the CLI plan, and `FAUSTIAN_MACHINE` as the default; handles take the computer prefix (`faustian send desktop:Temel "run the tests" --wait`).
- `faustian machines`: linked computers, online, what this computer may do there.
- `faustian chats --all-machines`: one list with a computer column.
- **Pairing from a terminal**, for a computer without a screen (a build server reached over SSH, with Faustian installed and its hub started by the jobs plan's `tick.js` or by the CLI):
  - `faustian machine accept [--mine|--other]` on B prints the pairing link and, when A answers, the compare code with "Allow Laptop? [y/N]";
  - `faustian machine add <link>` on A;
  - `faustian machine grants <name> [--see|--steer|--start ...]`, `faustian machine revoke <name>`, `faustian machine access on|off`.
- Exit codes are the CLI plan's, plus `8` for "the other computer is offline" (the outbox is not used by the CLI unless `--queue` is given).

### The phone

Two ways for a phone to reach a second computer:

| | Through A (the phone talks to A, A forwards to B) | Paired with each (the phone talks to B itself) |
| --- | --- | --- |
| Pairings | one | one per computer |
| B must be reachable from the phone | no, only from A | yes (a tunnel or the same Wi-Fi) |
| Works when A sleeps | no | yes |
| Who sees B's content in plain text | A's hub (decrypts and re-encrypts) | nobody in between |
| Rules | the phone's allowlist on A *and* B's grants for A | B's own phone rules |
| On someone else's computer | no (`phones` off) | only if that person pairs your phone, as a phone of theirs |

- **Both, at different times.** The phone page already keeps one key per computer (`store.computers` by fingerprint); phase 2 adds a computer switcher to it, so pairing with each is supported first, and is the answer for a desktop that must be reachable while the laptop is shut.
- **Through A** comes in phase 4, for my computers with `phones` on: A's phone list shows B's chats under B, and every request is forwarded with `from: { kind: 'machine', via: { kind: 'phone', device } }`, so B's log names the phone. A phone through A can never do more on B than A may.

## Settings and commands

- `faustian.machines.expiryHours` (12): how long accepting computers stays on.
- `faustian.machines.guestDays` (7, at most 30): how long a link with someone else's computer lasts.
- `faustian.machines.agentReach` (`ask`): `ask`, `linked` or `none`, for agents of other computers reaching chats here.
- `faustian.machines.outboxHours` (1).
- `faustian.machines.privateNetworks` (false): also serve on Tailscale, ZeroTier and WireGuard addresses.
- `faustian.machines.discovery` (true): advertise and browse on the local network with mDNS.
- `faustian.machines.denyFiles`: extra patterns never served to another computer.
- Commands:
  - *Faustian: Let Another Computer In*, *Faustian: Add A Computer*;
  - *Faustian: Computers*: each link with its state, addresses, grants both ways, *What It May Do Here*, *Reconnect With A Link*, *Revoke*;
  - *Faustian: Computer Access* (on, off, methods, as *Phone Access*);
  - *Faustian: Paired Devices* (phones and computers);
  - *Faustian: Computer Activity*;
  - *Share This Chat With…* in a chat's `...` menu.

## Phases

Every phase lets only **my computers** pair until phase 5, so the stricter case is built on a tested base.

### Phase 0: prerequisites

The hub core and Faustian Link (phase 0 of the MCP and CLI plans): an always-on hub core, roles in `hello`, `link/ops.js`, the `call` / `result` protocol. Nothing in this plan starts before it.

### Phase 1: pairing and seeing (about 1½ weeks)

1. `remote/ws.js` client; handshake version 2 with ephemeral keys and confirmation; `remote/peers.js` with one connection per pair, either side dialling, keepalive and reconnect with backoff.
2. Pairing: *Let Another Computer In*, *Add A Computer* with a pasted link, the compare code on both screens, `machines.json`, the grant page (See and Steer only), *Paired Devices* with computers, revoke both ways.
3. Routing of `chats.list`, `chat.follow`, `chat.read`, `chat.send`, `chat.stop`, `permission.answer` and the allowed `post` kinds by `machine`; grants checked on the target.
4. The Chats panel grouped by computer; the remote chat tab on the phone's viewer path; who-and-whose header; offline state.
5. *Computer Access* with expiry, the status bar, audit on both sides.

Done when, between two Macs on the same Wi-Fi and again through a named tunnel:
- pairing works only when both screens confirm the same code, and a reused or expired link is refused;
- the laptop's sidebar shows the desktop's chats under "Desktop", and a chat opened from it streams live in a tab with no missed or doubled item while the desktop's own tab is open;
- a message sent and a permission card answered from the laptop show on the desktop with the laptop's name in the log;
- with See only, the composer is hidden and a `chat.send` sent by hand is refused by the desktop;
- revoking on either side cuts the connection within a second; expiry turns accepting off;
- a capture of the traffic shows only ciphertext, and a recorded session replayed later is refused.

### Phase 2: starting agents, files, staying connected (about 1½ weeks)

1. The Start grant with accounts and folders; New Agent's *Where?* step; accounts with usage left; the folder browser on B; "usage counts against Desktop's account"; `by` in B's token log.
2. *Hand Over To* a remote account; matching folders by git remote; the "not pushed" warning; *Report back here*.
3. `faustian-remote://` read-only files, `file.read` and `file.list` with the deny list and limits; remote diffs.
4. mDNS discovery and the daily tag; private-network addresses; *Reconnect With A Link*.
5. The outbox, `resume` with kept events, deduplication by message id, keep-awake on the target.
6. The phone page's computer switcher (pairing with each).

Done when:
- from the laptop, an agent starts on the desktop with a chosen account in a chosen project, and its first reply comes back to the starting chat;
- no request or log on either side contains an account's folder, a token or a file outside the chat's folder; `.env` and `~/.ssh/id_ed25519` are refused by `file.read` even when named by the chat;
- a message typed while the desktop sleeps is delivered once when it wakes; a permission answer typed then is refused with "Desktop is offline";
- the laptop finds the desktop on a new Wi-Fi network by mDNS without a link, and a stranger's mDNS browser sees no name.

### Phase 3: agents across computers, and the CLI (about 1 week)

1. `machine` in every Link operation and the MCP tools; `list_machines`; handles with a computer prefix.
2. B's reach rules for incoming agents; links across computers; the shared hop counter; wait chains; per-link caps; labels with computers; the note to agents.
3. The CLI's `--machine`, `faustian machines`, `faustian machine ...` with pairing over SSH.

Done when, with a stub agent and by hand with Claude Code and Codex:
- an agent on the laptop asks an agent on the desktop a question with `send_message` and `wait: true` and gets the answer in the same tool call;
- two agents on two computers told to keep messaging stop at 8 in total, and writing to either chat lets them go on;
- A waiting for B while B, in that turn, asks A with `wait` is refused at once;
- no agent on either computer can answer a card or turn on automatic approval on the other;
- `faustian send desktop:Temel "…" --wait` prints the reply; a build server paired over SSH with `faustian machine accept` shows in the laptop's sidebar.

### Phase 4: jobs, Docker, simulators, and the phone through a computer (about 1 week, after those plans' Link phases)

1. The Jobs and Devices grants mapped to those plans' operations; B's jobs, engines and devices under B in A's views; frames over the link.
2. Automatic approval from another computer: the dialog on B, and the `auto` switch for a computer nobody sits at.
3. The phone through A for my computers with `phones` on.

Done when:
- a job on the desktop runs from the laptop and its run opens as a remote tab;
- a container on the desktop restarts from the laptop's Docker view, and remove is not offered;
- the desktop's simulator streams to the laptop at the phone's frame limits;
- turning on automatic approval from the laptop asks on the desktop, and is refused after 2 minutes unanswered; with `auto` set on the desktop it is not asked and is logged;
- a phone paired only with the laptop sees and steers the desktop's chats, and is refused what the laptop may not do there.

### Phase 5: someone else's computer (about 1 week)

1. `owner: other`: per-chat sharing, consent dialogs for start, jobs and devices, allow-once-or-reject cards, guest file limits, the 7-day link with renewal on the target, `agentReach: none`, no `auto`, no `phones`.
2. *Computer Activity* per computer; the expiry notice a day before.

Done when, between two people's Macs:
- the guest sees only chats shared with it and the ones it started;
- every start asks on the owner's screen; "Allow for 1 hour" lasts an hour and does not survive a restart of the hub;
- nothing the guest sends can widen its grants;
- the link expires on its day on both sides.

### Later: the relay

The `relay` method, shared with phone access, for two computers both behind NAT. Built when someone needs it and someone runs one.

## Tests

- **Unit tests:**
  - the handshake version 2: both keys right; a wrong static key on either side; a replayed handshake; transcript confirmation; against fixed vectors in `test/remote-crypto.test.js`;
  - `ws.js` client against the server, with masking and fragmentation;
  - grants: every operation against every level and both owners, on the target; that nothing over the link changes grants;
  - the outbox: queued, withdrawn, expired, delivered once across a reconnect; refused kinds;
  - `resume` with kept events, and their limits;
  - handles with computer prefixes; computer names against window ids;
  - the hop counter and the wait chain across three hubs;
  - the deny list and path checks of `file.read` (symlinks out of the folder, `..`, case on macOS);
  - the mDNS tag: recognised by a paired key, not by another.
- **Two hubs in one test**, on two temporary home folders and two sockets, linked over `127.0.0.1`: pairing, following, starting with a stub agent, a drop and a reconnect, revoke.
- **In test windows over CDP**, as for other features: two Faustian instances with separate homes, the sidebar group, the remote tab, a card answered from the other window.
- **By hand:** two Macs on Wi-Fi; a laptop on mobile data and a desktop with a named tunnel; a Linux build server paired over SSH; two people's Macs for phase 5.

## Open questions

1. **Who answers B's questions when nobody is at B?** On my computers, a remote agent reaching an unlinked chat on B asks on B (proposed). Should the question go to A's screen instead when B has had no input for a while, since it is the same person? It would make a desktop at home usable from a laptop away, at the cost of letting A's screen approve B's reach.
2. **Trust among my computers.** Pairing is per pair: three computers need three pairings. Should a "my computers" key, made on the first and carried to the others at pairing, let a new computer of mine be trusted by all at once? That makes one stolen laptop a key to all of them.
3. **Is the `owner` choice enough** to tell my computer from someone else's, or should "mine" require something only the same person has (the same Faustian account on a sync service we do not have, the same SSH key, the same Apple ID)? Proposed: the choice, made on the target, is enough.
4. **Remote history.** Should A list and continue B's earlier chats (`chats.history` with `machine`) in phase 2, or only open ones?
5. **Waking B.** Is Wake-on-LAN worth a button (only on the same network, only on wired or supported Macs), or is "keep the desktop awake" with `pmset` (as the jobs plan shows) enough?
6. **mDNS on Linux without Avahi.** Skip discovery (proposed), or write a small mDNS responder on `dgram`?
7. **Caching B's content on A.** Proposed: nothing of B's on A's disk, so an offline tab has only what was in memory. Should my computers keep the last snapshot of followed chats on disk, for reading on a plane?
8. **Agents starting agents on another computer.** On with the caps above, or off until turned on per link, since it spends another computer's accounts?
9. **One computer's chats on two computers at once.** If both A and C follow and steer B's chat, the chat shows both labels; should a chat be "held" by one steering computer at a time, as the simulators plan holds devices?
10. **Version skew.** How old a Faustian on the other side should still be accepted, given that the handshake and the operation table will change?
11. **Handshake version 2 for phones.** Move phones to ephemeral keys at the same time, or leave phone pairing as it is?
