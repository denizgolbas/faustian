# 03 (deep) · UI stack, round 2: the GPUI app, the web-island bridge, embedding, accessibility, CLI

*Round 2 of [03-ui-stack.md](03-ui-stack.md). Planning only: no product code. Throwaway measurements are in `/tmp/v3-bench/03-ui-stack/`.*

## Summary (5 lines)

1. **App shape:** one Rust process with GPUI, one `Workspace` per window (top bar, rail, canvas, drawer, overlays). The canvas holds up to 6 **panes** (chat, editor, diff, review, preview, terminal) in the design's Grid, Stack and Focus layouts. The hub owns the domain data; the app holds replicas and view state only.
2. **Actions:** one action registry feeds the key map, the command palette (⌘K), the web islands and the CLI. The key map uses VS Code's defaults (MIT) as its base, translated to our action ids, with the design's keys on top and a user `keymap.json` in VS Code syntax. One `tokens.json` file generates `theme.rs` and `tokens.css`.
3. **Web islands:** every island is a **top-level document in its own system web view, with no nested frames**. That is what fixes v2's broken copy/paste. They talk over one versioned bridge (`schema/island-bridge.json`, typed messages, per-kind allow-lists), with a strict CSP, a custom scheme, no network and no navigation. Native popups that would cover an island swap it for a cached snapshot ("freeze").
4. **Measured here (WKWebView, M5):** a sixth chat in its own web view costs about **28 MB**, against about **15 MB** for a sixth iframe in one shared view. So the plan is **one web view per visible chat pane, capped at 6 live**, plus warm and frozen states under a memory budget. This changes the master plan's "one shared web view". S3 confirms it with the real chat page on all three OSes.
5. **CLI and tests:** the app joins the hub as the `ui` client and exposes a safe `ui.*` op set, so `faustian ui …` (JSON output, exit codes, `--machine`) can open, focus, run actions, read the semantic tree and take screenshots. The test driver (`automation` builds only) is a superset on the same `UiControl` trait. Linux on Wayland is the biggest embedding risk: the plan is XWayland for islands in v3.0, with a WPE-to-texture probe in S1.

**Recommendation:** start S1–S3 as written in §11. Do not start P1 UI work before gate D-G (00 §10). Accept the per-pane chat islands (owner question 1) unless S3 shows more than 35 MB per real chat island on R-mac.

---

## 0. What changed since round 1

| Topic | Round 1 / master plan | Round 2 | Why |
|---|---|---|---|
| Chat hosting | One shared web view for all chats, as iframes (00 §4, 09 R2) | **One web view per visible chat pane**, top-level documents, live islands capped by the user-settable `ui.liveIslands` (default 6), with warm and frozen states and a budget (§4.8) | The design (`design/README.md` §2) puts up to 6 chat panes in a grid between native panes. One web view is one rectangle and cannot span them. Nested frames are also what broke copy/paste in v2 (§4.6). Measured cost: +13 MB per chat on macOS (§4.8). |
| Composer | Part of the chat island | **Stays in the island for v3.0** (reuses `media/chat.js`). A native composer is an option if S1/S3's IME and clipboard matrix fails | Reuse. Without nested frames, the engine handles IME and paste correctly. |
| Native popups over islands | "Hide the web view" | **Freeze:** show a cached snapshot as a GPUI image, hide the web view, draw the popup, then restore (§4.7). OS menus are separate windows and need no freeze | This is the design's rule (`design/README.md` §2, "Web adaları kuralı"). |
| Linux | WebKitGTK child view, "not confirmed" | **X11 child (wry `build_as_child`), and XWayland when islands are open on Wayland, for v3.0.** S1 also probes WPE WebKit rendering into a texture (dmabuf) as the Wayland-native path | wry's child web views are X11-only; Wayland needs a GTK container, which GPUI does not have [W1]. |
| CLI | CLI reaches the hub's ops | Plus a **`ui` op group** served by the app through the hub (§9) | Owner override: "put great weight on the CLI". |

---

## 1. Crate and folder layout (UI part of the v3 repo)

Names use the `fa-` prefix. This is a proposal; rename to match 04's crates if they differ.

```
crates/
  fa-app/            binary "faustian": main(), arg parsing, App setup, single-instance, URL scheme
  fa-ui/             our widget layer over GPUI: Button, List, TextField, Popover, Badge…
                     every interactive element *requires* a11y + test_id (compile-time builder)
  fa-theme/          tokens.rs (GENERATED), ThemeRegistry, syntax theme, OS appearance follow
  fa-actions/        ActionMeta registry (inventory), when-expression parser, Surfaces flags
  fa-keymap/         base maps, VS Code translation table, user keymap.json loader, conflict check
  fa-workspace/      Workspace, TopBar, Rail, Canvas, Pane, Drawer, OverlayStack, state.json
  fa-palette/        command palette + providers
  fa-notice/         notices, confirm, pick, prompt, progress (replaces 359 vscode.window calls)
  fa-islands/        IslandManager, IslandHost trait + mac/win/linux impls (wry + platform ext),
                     freeze service, budget, crash recovery
  fa-island-proto/   bridge envelope + message enums (GENERATED from schema/island-bridge.json)
  fa-chat/           ChatPane (native head, island body), chat replica store
  fa-preview/        PreviewPane, UserBrowser (system web view, no bridge), FrameSurface
  fa-a11y/           AccessKit tree builder from fa-ui metadata, adapters glue, live regions
  fa-uictl/          UiControl trait: the one place UI state is read/changed from outside
  fa-automation/     test driver socket (cargo feature `automation`, never shipped)
  fa-hub-client/     hub.sock client, role "ui" (05 owns the wire), replicas
  fa-editor/ fa-terminal/ …  owned by 04 and 05
islands/                     web pages served from faustian-island://<kind>/
  shared/  bridge.js, compat-vscode.js, tokens.css (GENERATED), legacy-aliases.css, hljs-theme.css (GENERATED)
  chat/    index.html, chat.js, chat.css, chat-skin.js, md.js, hljs/   (from v2 media/)
  shell/   index.html, pages/*.js|css                                 (from v2 media/shell/)
  viewer/  md, pdf (pdf.js), table, image viewers                     (from v2 viewers.js + media/)
  test/    probe.js  (injected only in automation builds)
design/tokens/tokens.json    THE token source (design stream owns it)
schema/island-bridge.json    THE bridge schema (JSON Schema 2020-12)
xtask/                       `cargo xtask tokens|bridge|keymap [--check]` generators
```

Rules:
- `fa-workspace` never calls platform web view APIs. It goes through `fa-islands`.
- Only `fa-uictl` mutates workspace state on behalf of an outside caller (CLI, driver, MCP).
- Generated files are committed. `xtask … --check` runs in PR CI and fails on drift.
- Island pages are embedded in the binary (`include_dir`/`rust-embed`). At run time there are no disk reads for them and no version skew between page and host.

---

## 2. Process, threads and the UI-thread rule

```
main thread (GPUI)          background executor             other processes
─────────────────           ───────────────────             ───────────────
layout/paint, input,        hub.sock read/write + JSON,     faustiand (hub)
actions, focus,             state.json write, snapshot      web content procs (per island)
island bounds sync,         encode/decode, JPEG decode,     WebKit/WebView2 GPU + network
apply batched hub events    fuzzy matching, file index      agent CLIs (via hub only)
```

- **B17 applies to islands too.** Every web view call is async: `evaluateJavaScript`/`callAsyncJavaScript`, `PostWebMessageAsJson` and `webkit_web_view_evaluate_javascript` are all non-blocking. Creating a web view is synchronous on the main thread. Budget: **≤ 8 ms per creation, at most one creation per frame** (S1 measures this). Island work that would push a frame over 16 ms moves to the next frame.
- Hub events are parsed on the background executor, then applied on the main thread in batches of at most 2 ms per frame. Chat items going to an island are passed through as raw JSON (`serde_json::value::RawValue`): the host never deserializes item bodies.
- Debug builds run the 50 ms UI-thread watchdog (09 §4). It counts native web view calls too.

---

## 3. GPUI app architecture

### 3.1 Window, workspace, pane

The layout follows the design draft (`design/README.md` §2): a 40 px top bar, a 248 px rail ("Filo") and a canvas of panes with 36 px heads. A terminal drawer opens from the bottom with ⌃\`. The rail collapses to a 56 px icon strip below a 960 px window width.

```
Window (one per project)
└─ Workspace ─────────────────────────────────────────────────────────────────
   ├─ TopBar        project picker · branch · palette field (⌘K) · phone · bell · settings
   ├─ Rail          new agent · Bekleyenler (pending) · area links · agent rows (⌘1…9) · accounts/machines
   ├─ Canvas
   │   ├─ title bar  name · counters · layout switch (⌥⌘1/2/3)
   │   ├─ panes[]    ≤ 6 in Grid (1, 2, 2×2, 3×2; min width 360 px else Stack)
   │   │    Pane = head (native, 36 px) + content
   │   │    content ∈ Chat(island) | Editor | Diff | Review | Preview | Terminal
   │   └─ page?      full-canvas page (Projeler, İşler, Hesaplar, Ayarlar, Notlar…) = shell island
   ├─ Drawer        terminal (05), ⌃`
   └─ OverlayStack  palette · pending queue · notices · dialogs · hint badges (freeze-aware)
```

Types (GPUI-shaped and approximate, written against the GPUI version pinned at P0):

```rust
// fa-workspace
pub struct Workspace {
    pub project: ProjectRef,                 // root path + display name
    pub top_bar: Entity<TopBar>,
    pub rail: Entity<Rail>,
    pub canvas: Entity<Canvas>,
    pub drawer: Entity<Drawer>,
    pub overlays: Entity<OverlayStack>,
    focus: FocusTracker,                     // §3.2: native handle or island id
}

pub struct Canvas {
    pub layout: Layout,
    panes: SlotMap<PaneId, Entity<Pane>>,
    order: Vec<PaneId>,                      // reading order = Grid order = focus order
    focused: Option<PaneId>,
    page: Option<Entity<PagePane>>,          // when set, covers the panes (rail stays)
}

pub enum Layout {
    Grid,                                    // auto-tile ≤ 6
    Stack { main: PaneId },                  // one large + live strips (native summaries)
    Focus { pane: PaneId, shelf: ShelfTab }, // ≤ 760 px reading width + context shelf
}

pub struct Pane { pub id: PaneId, head: PaneHead, pub content: PaneContent, focus: FocusHandle }

pub enum PaneContent {
    Chat(Entity<fa_chat::ChatPane>),         // island body, native head
    Editor(Entity<fa_editor::EditorPane>),   // has its own file tabs (04)
    Diff(Entity<fa_editor::DiffPane>),
    Review(Entity<fa_editor::ReviewPane>),
    Preview(Entity<fa_preview::PreviewPane>),
    Terminal(Entity<fa_terminal::TerminalPane>),
}

impl Canvas {
    pub fn open(&mut self, what: PaneSpec, place: Place, window: &mut Window, cx: &mut Context<Self>) -> PaneId;
    pub fn close(&mut self, id: PaneId, cx: &mut Context<Self>);
    pub fn focus(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>);
    pub fn move_pane(&mut self, id: PaneId, dir: Direction, cx: &mut Context<Self>);
    pub fn set_layout(&mut self, layout: LayoutKind, cx: &mut Context<Self>);
}
pub enum PaneSpec { Chat { chat: ChatId }, File { path: PathBuf, at: Option<Pos> },
                    Diff { path: PathBuf, base: DiffBase }, Review { set: ChangeSetId },
                    Preview { target: PreviewTarget }, Terminal { cwd: Option<PathBuf> } }
pub enum Place { AfterFocused, Replace(PaneId), Index(usize) }
```

Rules:
- **A chat is shown in at most one pane per window.** Opening a chat that is already shown focuses it.
- **Grid never scrolls.** A 7th pane switches the canvas to Stack, and the user is told why.
- The pane head is native (agent name, state, account, ⌘. stop, ⌘⇧↵ focus). The design says agent name and state are never hidden, so the head never sits under an island.
- **Corner radius on islands:** a web view is a square native view. The pane chrome draws the 12 px rounded frame, and the island rectangle is inset so its corners lie inside the chrome. No clipping of web views is needed.

### 3.2 Entity and state ownership

| State | Owner | Lifetime | Source of truth | Persisted where |
|---|---|---|---|---|
| Chats, items, permission cards, accounts, usage, jobs, devices | `faustiand` | daemon | hub | hub's files in the data root (05) |
| Replicas of the above for display | `Entity<ChatStore>`, `Entity<AgentList>`, `Entity<PendingQueue>` (global, one each) | app | hub events | not persisted |
| Buffers, op log, anchors | `fa-editor` entities (04) | app | app + disk | disk |
| Layout, panes, focus, drawer, rail width | `Entity<Workspace>` per window | window | app | `ui/state.json` |
| Island web views (native handles) | `IslandManager` (GPUI global) | app | native | snapshot cache only |
| Settings | `SettingsStore` global | app | `settings.json` + watcher | file |
| Actions, keymap | `ActionRegistry`, `Keymap` globals | app | code + files | `keymap.json` |
| Theme | `ThemeRegistry` global | app | generated tokens + overrides | `settings.json` (`theme`) |
| Palette history (frecency) | `Entity<Palette>` | app | app | `ui/state.json` |
| Focus owner | `FocusTracker` in Workspace | window | app | `ui/state.json` (pane id) |

```rust
pub enum FocusOwner { Native(FocusHandle), Island { island: IslandId, inner: Option<String> /*label*/ } }
```

The app never holds the truth for anything the phone or CLI can also change. When the hub says a chat closed, the pane's content becomes an "ended" state; the pane is not silently removed.

### 3.3 `ui/state.json` (versioned)

Path: `<data root>/ui/state.json`. The data root is `~/.faustian-preview` until cutover (00 C5).

```json
{
  "v": 1,
  "windows": [{
    "project": "/abs/path",
    "bounds": { "x": 80, "y": 60, "w": 1440, "h": 900, "display": "uuid-or-index", "maximized": false },
    "layout": { "kind": "grid" },
    "panes": [
      { "id": "p1", "kind": "chat", "chat": "c_9f2a" },
      { "id": "p2", "kind": "editor", "tabs": [{ "path": "src/cart.ts", "cursor": [41, 3] }], "active": 0 },
      { "id": "p3", "kind": "preview", "target": { "browser": "http://localhost:5173" } }
    ],
    "focused": "p1",
    "page": null,
    "rail": { "width": 248, "collapsed": false },
    "drawer": { "open": false, "height": 260 }
  }],
  "palette": { "frecency": [["action:pane.splitRight", 12, 1766500000]] }
}
```

- Written debounced (1 s) and on quit, on the background executor, as a temp file plus atomic rename. The previous good copy is kept as `state.json.bak`.
- On read: a parse error → `.bak` → defaults, with a notice. A higher `v` than the build knows (after a downgrade) → keep the file, start with defaults, never overwrite it.
- **Snapshot cache:** `<data root>/ui/snap/<pane-id>.png`, the last frame of each island pane (at most 6 files, each ≤ 2 MB), written on quit and on freeze. At start it is drawn in place of the island until the island has painted, so B1's "first full frame with the restored layout" does not wait for a web engine. The pane shows a small "loading" mark while it shows a snapshot.

### 3.4 Actions

One registry. Every user-visible operation is an action, whatever triggers it: a key, the palette, a button, an island, the CLI or MCP.

```rust
// fa-actions
pub struct ActionMeta {
    pub id: &'static str,                 // "pane.splitRight": lowercase namespace + lowerCamel verb
    pub title: I18nKey,                   // TR/EN string ids
    pub category: Category,               // Agent, Pane, Layout, Editor, View, App, …
    pub args_schema: Option<&'static str>,// JSON Schema (draft 2020-12) for args
    pub when: Option<&'static str>,       // VS Code-style when-expression (§3.5)
    pub surfaces: Surfaces,               // PALETTE | KEYMAP | ISLAND | CLI | MCP (bitflags)
    pub confirm: Confirm,                 // None | Ask (destructive) | Never from CLI/MCP
}
inventory::collect!(ActionMeta);

// a GPUI action type per id (derive macros as in the pinned GPUI)
#[derive(Clone, PartialEq, serde::Deserialize, schemars::JsonSchema, gpui::Action)]
#[action(namespace = pane)]
pub struct SplitRight;

pub trait ActionRegistryExt {
    fn dispatch_by_id(&self, id: &str, args: serde_json::Value, window: &mut Window, cx: &mut App) -> Result<(), ActionError>;
    fn list(&self, filter: Surfaces) -> Vec<&'static ActionMeta>;
}
pub enum ActionError { Unknown, BadArgs(String), NotAvailable /* when false */, Denied, Failed(String) }
```

The first action set (P1). Keys come from the design (`design/README.md` §6, screen 23):

| Id | Default key (mac / win-linux) | Surfaces |
|---|---|---|
| `palette.open` {prefix?} | ⌘K / Ctrl+K; ⌘⇧P / Ctrl+Shift+P (VS Code) | all |
| `agent.new` {task?, count?} | ⌘N / Ctrl+N | all |
| `pending.open` | ⌘I / Ctrl+I | all |
| `agent.goto` {index} | ⌘1…9 / Ctrl+1…9 | all |
| `area.agents` | ⌘0 | all |
| `layout.set` {mode: grid·stack·focus} | ⌥⌘1/2/3 / Ctrl+Alt+1/2/3 | all |
| `pane.toggleFocusMode` | ⌘⇧↵ | all |
| `pane.split` | ⌘\\ | all |
| `pane.close` | ⌘W | all |
| `pane.move` {dir} | ⌃⌘←→↑↓ / Ctrl+Alt+Shift+arrows | all |
| `pane.focusNext` / `pane.focusPrev` | ⌘⌥→ / ⌘⌥← (VS Code group nav) | all |
| `region.next` / `region.prev` | F6 / ⇧F6 | keymap, palette |
| `review.open` | ⌘⇧R | all |
| `editor.sendSelectionToAgent` | ⌘L | keymap, palette |
| `agent.stop` | ⌘. | all, Confirm::Never from MCP |
| `chat.focusComposer` | ⌘J | keymap, palette, island |
| `drawer.toggle` | ⌃\` | all |
| `file.quickOpen` | ⌘P | keymap, palette |
| `preview.open` | ⌘⇧V | all |
| `settings.open` | ⌘, | all |
| `window.new`, `project.open` | ⌘⇧N, ⌘O | all |
| `edit.copy/cut/paste/selectAll/undo/redo` | ⌘C… (routed to the focus owner, §4.6) | keymap only |
| `hints.show` | hold ⌘ for 400 ms | keymap |
| `pending.allowOnce/allowAlways/reject/next/prev/ask` | Y / A / N / J / K / S, **only when a card or list has focus, never in a text field** | keymap |
| `theme.set` {name} | — | palette, CLI |
| `app.quit` | ⌘Q | keymap, palette |

### 3.5 Keymap: VS Code base, design keys, user file

**Layers, with the later ones winning:**
1. `vscode-base-{mac,win,linux}.json`: generated by `xtask keymap` from VS Code's default keybindings. VS Code is MIT, so its defaults are free to reuse. **Do not take Zed's keymap files: Zed's assets are GPL.** Each VS Code command id goes through `keymaps/vscode-map.toml` (`"workbench.action.splitEditor" = "pane.split"`). Unmapped commands are dropped and listed in a coverage report.
2. `faustian-{os}.json`: the design's keys (table above).
3. The user's `keymap.json` in the data root, in **VS Code `keybindings.json` syntax**: `{ "key": "cmd+k cmd+s", "command": "…", "when": "…", "args": {} }`. `"command"` may be a VS Code id (translated) or one of ours. `"-command"` removes a binding, as in VS Code. The import wizard (06) copies a user's VS Code file in as it is.

**`when` expressions:** a subset of VS Code's grammar (`&&`, `||`, `!`, `==`, `!=`, parentheses, `in`, no regex), compiled to GPUI key-context predicates. Context keys set by our elements:

| Key | Set by |
|---|---|
| `editorTextFocus`, `editorReadonly`, `terminalFocus`, `inputFocus`, `textInputFocus`, `listFocus` | fa-editor, fa-terminal, fa-ui |
| `islandFocus`, `islandKind == 'chat'·'shell'·'viewer'·'web'` | FocusTracker |
| `paneKind == 'chat'…`, `layout == 'grid'…`, `paletteOpen`, `pendingOpen`, `cardFocus` | workspace, overlays |

**⌘K conflict.** The design wants ⌘K for the palette; VS Code uses ⌘K as the prefix of about 40 chords (⌘K ⌘S, ⌘K Z, ⌘K ⌘0…). Resolution: ⌘K opens the palette **at once**. While the palette's field is empty, a second keystroke that completes a VS Code ⌘K chord closes the palette and runs that chord. No timeout, no lag for either group. Test: every `cmd+k *` chord in the base map still fires (a unit test over the generated map).

**After ⌘K, a key that completes no chord** ends the wait, and if it has a binding of its own, that binding runs. VS Code drops such a key. Here a page may give a key to its own program before it is told of the wait, so the wait can outlast the person's next keys; a terminal test showed ⌃\` being swallowed (00fyzh, #1321).

**Reserved chords** are the chords the app owns even while an island has focus (§4.6): palette, ⌘N, ⌘I, ⌘1…9, ⌘0, ⌥⌘1–3, ⌘W, ⌘\\, ⌘⇧↵, ⌘., ⌃\`, F6, ⌘Q, ⌘,. The list is generated from bindings whose `when` holds in `islandFocus`.

**Hint mode:** holding ⌘ (Ctrl on Windows/Linux) for 400 ms shows each target's key on native elements. Islands draw their own badges (`key.hints`). Releasing the key hides them all.

**Conflict check:** `faustian ui keymap check [file] --json` lists shadowed and duplicate bindings. The same check runs in CI on the shipped maps.

### 3.6 Command palette

The palette is a native overlay, 640 px wide, at the top center. It freezes islands it overlaps (§4.7).

```rust
pub trait PaletteProvider: 'static {
    fn id(&self) -> &'static str;
    fn prefix(&self) -> Option<char>;                     // '>' actions · '@' agents/chats · '#' files · '!' jobs
    fn query(&self, q: &str, cx: &App) -> Task<Vec<PaletteItem>>;   // runs on background executor
    fn confirm(&self, item: &PaletteItem, mods: Modifiers, window: &mut Window, cx: &mut App);
}
pub struct PaletteItem { pub key: SharedString /* "action:pane.split" */, pub title: SharedString,
                         pub detail: Option<SharedString>, pub keys: Option<KeyBindingText>,
                         pub group: Group, pub score: i32, pub icon: Icon }
```

- **No prefix:** a mixed list (agents, actions, files, jobs, settings). The last row is always **"Ajana iş ver: ‹text›"**: ↵ starts `agent.new {task}`, ⌘↵ opens the new-agent dialog. This is the design's "Ara, komut, ajana iş ver…".
- **Ranking:** fuzzy score plus frecency (`ui/state.json`). The matcher must be on the cargo-deny allow-list: `nucleo-matcher` is MPL-2.0 and needs an owner OK (owner question 8); `fuzzy-matcher` (MIT) is the fallback.
- **Budgets:** first frame of an open palette ≤ 16 ms. Results for 50,000 files ≤ 30 ms on R-mac, off the main thread. Stale results are dropped by query generation.
- Actions show only if their `when` holds in the context the palette was opened from. CLI-only actions never show.

### 3.7 Themes from one token source

The source is `design/tokens/tokens.json`, in the W3C Design Tokens Community Group format [W8]. Modes are stored under `$extensions.faustian.modes`. The design stream owns this file. Today's `design/tokens.css` is its first content, and `media/shared/tokens.css` is mapped onto it by aliases.

```json
{
  "color": {
    "bg-0":  { "$type": "color", "$value": "#0a0a0c",
               "$extensions": { "faustian.modes": { "light": "#f7f7f8", "hc-dark": "#000000", "hc-light": "#ffffff" } } },
    "focus": { "$type": "color", "$value": "#7fb0ff", "$extensions": { "faustian.modes": { "light": "#2962c7" } } }
  },
  "space":  { "s1": { "$type": "dimension", "$value": "4px" } },
  "motion": { "d-panel": { "$type": "duration", "$value": "200ms" } },
  "syntax": { "keyword": { "$type": "color", "$value": "#c792ea" } },
  "contrast-pairs": [["tx-1", "bg-2", 4.5], ["focus", "bg-1", 3.0]]
}
```

`cargo xtask tokens` generates:
- `crates/fa-theme/src/tokens.rs`: `pub struct Tokens { pub bg_0: Hsla, …, pub s1: Pixels, …, pub d_panel: Duration }` and `pub const DARK, LIGHT, HC_DARK, HC_LIGHT: Tokens`.
- `crates/fa-theme/src/syntax.rs`: a map from tree-sitter capture names to token colors (04 uses it).
- `islands/shared/tokens.css`: `:root,[data-theme=dark]{--bg-0:#0a0a0c;…} [data-theme=light]{…}`, plus `hljs-theme.css`, which maps highlight.js classes to the same syntax tokens. Chat code blocks and the editor then show the same colors.
- `islands/shared/legacy-aliases.css`: v2's `--bg*`, `--tx*`, `--ember`, `--line` and the `body.vscode-dark` / `vscode-high-contrast` classes mapped onto the new tokens, so reused pages work before they are restyled.

Checks (`--check` in PR CI): generated files are up to date; every `contrast-pairs` entry meets its ratio in every mode (WCAG 2.2 AA: 4.5:1 for text, 3:1 for focus rings).

At run time: `ThemeRegistry` (global) follows the OS appearance and its high-contrast setting by default, and the `theme` setting can override it. A change calls `cx.refresh()` and sends `theme.set` to every island, which flips `data-theme` without a reload. User overrides are partial token files in `<data root>/themes/*.json` in the same schema. VS Code theme import (06) writes such a file, mostly syntax tokens.

### 3.8 Notices, pickers, prompts, file dialogs

`fa-notice` replaces about 360 `vscode.window.show*` and `withProgress` call sites (01 §2.1).

```rust
pub fn notify(cx: &mut App, n: Notice) -> NoticeId;                        // info/warn/error, actions, source
pub async fn confirm(cx: &mut AsyncApp, c: Confirm) -> bool;
pub async fn pick<T>(cx: &mut AsyncApp, p: Pick<T>) -> Option<T>;         // palette-style list
pub async fn prompt(cx: &mut AsyncApp, p: Prompt) -> Option<String>;
pub fn progress(cx: &mut App, title: I18nKey) -> ProgressHandle;            // drop = done
```

Notices are native toasts at the bottom right, and they freeze an island they overlap. File dialogs use the OS dialogs (`rfd`) on a background thread. Every notice is also mirrored into the bell list and reported to AccessKit as a polite live region (errors as assertive).

---

## 4. The web-island bridge

### 4.1 Island kinds

| Kind | Content (v3.0) | Count | Bridge | Data store |
|---|---|---|---|---|
| `chat` | `islands/chat/` (v2 `media/chat.js`, `chat.css`, `shell/chat-skin.js`, `md.js`, hljs) | ≤ 6 live per app, plus warm (§4.8) | yes, `chat.*` for **its own chat only** | non-persistent |
| `shell` | `islands/shell/` pages: Projeler, İşler, Hesaplar, Ayarlar, Notlar, Eşleştirme, İlk açılış | 1 per window, created lazily | yes, `shell.*` | non-persistent |
| `viewer` | md, pdf (pdf.js), table, image, local HTML file viewers in the preview | ≤ 4 per window | yes, `viewer.*` | non-persistent |
| `web` | **the user's preview browser**: arbitrary sites | ≤ 24 per app (v2 `MAX_VIEWS`) | **none**, never | persistent, separate (§5.1) |

The test probe (`islands/test/probe.js`) is injected into `chat`, `shell` and `viewer` only in `automation` builds, and never into `web`.

### 4.2 Hosting

```rust
// fa-islands
pub trait IslandHost {                                   // one impl per OS
    fn create(&mut self, spec: IslandSpec, parent: RawWindowHandle) -> Result<IslandId, IslandError>;
    fn set_bounds(&mut self, id: IslandId, rect: Bounds<Pixels>, scale: f32);   // window coords
    fn set_visible(&mut self, id: IslandId, visible: bool);
    fn post(&mut self, id: IslandId, json: Arc<str>);    // host → page, async
    fn focus(&mut self, id: IslandId);
    fn edit(&mut self, id: IslandId, cmd: EditCommand);  // copy/cut/paste/selectAll/undo/redo
    fn snapshot(&mut self, id: IslandId, done: Box<dyn FnOnce(Result<RgbaImage, IslandError>)>);
    fn set_memory_level(&mut self, id: IslandId, level: MemLevel); // Normal | Low (WebView2 only)
    fn destroy(&mut self, id: IslandId);
}
pub struct IslandSpec { pub kind: IslandKind, pub entry: String /* path under the kind's origin */,
                        pub related_to: Option<IslandId> /* share process where the engine allows */ }
pub enum IslandEvent { Message { id: IslandId, raw: Box<RawValue> }, FocusIn(IslandId), FocusOut(IslandId),
                       Crashed { id: IslandId, reason: String }, Unresponsive(IslandId),
                       Navigated { id: IslandId, url: String } /* web kind only */, Title { id: IslandId, title: String } }
```

Implementation: **wry** (MIT/Apache) as the base for creation, the custom protocol and IPC, plus per-OS extension modules that reach the native handle for the rest [W1]:

| Need | macOS (WKWebView) | Windows (WebView2) | Linux (WebKitGTK) |
|---|---|---|---|
| Child view | NSView subview of the GPUI window | child HWND controller | X11 child (`build_as_child`); on Wayland the app runs on XWayland while islands exist (§5.4) |
| Custom scheme | `WKURLSchemeHandler` | `CoreWebView2CustomSchemeRegistration` (TreatAsSecure, has authority) | `webkit_web_context_register_uri_scheme` |
| Page → host | `WKScriptMessageHandler` (check `frameInfo.isMainFrame`) | `WebMessageReceived` (check source URL) | `UserContentManager` script message (main-frame user script only) |
| Host → page | `callAsyncJavaScript` with arguments (no string building) | `PostWebMessageAsJson` | `webkit_web_view_call_async_javascript_function` |
| Snapshot | `takeSnapshot(with:)` | `CapturePreview` | `webkit_web_view_get_snapshot` |
| Crash | `webViewWebContentProcessDidTerminate` | `ProcessFailed` | `web-process-terminated` |
| Non-persistent store | `WKWebsiteDataStore.nonPersistent()` | InPrivate profile | ephemeral `WebKitNetworkSession` |
| Process sharing | none public (`WKProcessPool` is a no-op since macOS 12; checked in the SDK header) | same environment; renderer sharing to measure | `related-view` shares one web process [W3] |
| Memory hint | — | `MemoryUsageTargetLevel = Low` [W4] | — |
| Dev tools | `isInspectable` (macOS 13.3+), dev builds only | `AreDevToolsEnabled` dev only | `enable-developer-extras` dev only |

The GPUI side has `IslandElement`. It reserves a rectangle in layout and, after paint, sends `set_bounds` only when the rectangle or the scale changed. On macOS the frame change goes into the same `CATransaction` as the GPUI frame; on Windows it is one `put_Bounds` per frame. S1 measures the lag during a live resize. **Gate: ≤ 1 frame behind on R-mac, ≤ 2 on R-win and R-linux.**

### 4.3 Envelope and versioning

Each island has its own handler, so the host always knows which island sent a message. **The island id is never in the message**, which makes spoofing another island impossible.

`schema/island-bridge.json` (excerpt):

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "faustian:island-bridge:1",
  "type": "object",
  "required": ["v", "t"],
  "additionalProperties": false,
  "properties": {
    "v":   { "const": 1 },
    "t":   { "type": "string", "pattern": "^[a-z]+\\.[a-zA-Z]+$", "maxLength": 48 },
    "id":  { "type": "integer", "minimum": 1, "maximum": 4294967295 },
    "re":  { "type": "integer", "minimum": 1 },
    "ok":  { "type": "boolean" },
    "err": { "type": "object", "required": ["code"], "properties": {
               "code": { "enum": ["unknown_type", "bad_body", "denied", "not_found", "too_large", "rate", "failed"] },
               "msg":  { "type": "string", "maxLength": 500 } } },
    "b":   { "description": "body; schema chosen by t, see $defs" }
  }
}
```

```rust
// fa-island-proto (generated)
#[derive(Serialize, Deserialize)]
pub struct Envelope<B> { pub v: u8, #[serde(flatten)] pub body: B,
    #[serde(skip_serializing_if = "Option::is_none")] pub id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub re: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub ok: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub err: Option<BridgeError> }

#[derive(Serialize, Deserialize)] #[serde(tag = "t", content = "b")]
pub enum PageToHost {
    #[serde(rename = "sys.hello")] Hello(Hello),
    #[serde(rename = "chat.send")] ChatSend(ChatSend),
    /* … one variant per p2h row of §4.4 … */
}
```

- **Requests** carry `id`, and the reply carries `re` plus `ok`/`err`. Fire-and-forget messages have no `id`. Request ids are scoped to the sender.
- **Versioning:** `v` is the major version. Pages ship inside the binary, so page and host always match in release builds. Inside a major version, changes are additive only: new types and new optional fields. A receiver drops an unknown `t`, counts it and replies `unknown_type` if the message was a request. A new major version means a new `v` and a page reload. `xtask bridge --check` regenerates the Rust enums and `islands/shared/bridge.d.ts` and fails on drift. A golden test round-trips one sample per type through Rust and JS.
- **Limits:** 1 MiB per message (`chat.update` up to 4 MiB; the host splits larger updates into 256-item chunks). At most 500 page→host messages per second per island; beyond that, messages are dropped with a `rate` error and a log line. String fields have `maxLength` in the schema.

### 4.4 Message catalogue (v1)

h2p = host to page, p2h = page to host. "Req" = request with a reply. Kinds: all = chat, shell, viewer (never `web`).

**sys (all kinds)**

| t | Dir | Body | Notes |
|---|---|---|---|
| `sys.hello` | p2h, req | `{proto:1, kind, page:"semver", caps:[string]}` | first message; the reply is `sys.init` |
| `sys.init` | h2p (reply) | `{theme:{name,mode,hc,scale}, locale, strings:{…}, platform:"mac"\|"win"\|"linux", reserved:[chord], state?:any, test:bool, bind:{chat?:id, page?:name}}` | `bind` fixes what the island may address |
| `sys.ready` | p2h | `{paintedMs}` | first paint done; ends the snapshot placeholder |
| `sys.painted` | p2h | `{seq}` | debounced 250 ms after a visual change; refreshes the freeze cache |
| `sys.ping` / `sys.pong` | h2p / p2h | `{n}` | every 5 s while visible; no pong in 3 s → `Unresponsive` |
| `sys.visibility` | h2p | `{state:"live"\|"warm"\|"freezing"}` | page pauses timers and animations when not live |
| `sys.stateSave` | p2h | `{data}` (≤ 64 KB) | replaces `vscode.setState`; returned in `sys.init.state` |
| `sys.log` | p2h | `{level:"debug"\|"info"\|"warn"\|"error", msg, data?}` | rate-limited to 20/s; written to the app log |
| `sys.error` | p2h | `{message, stack?, source?}` | uncaught page errors |

**focus and keys (all kinds)**

| t | Dir | Body | Notes |
|---|---|---|---|
| `focus.enter` | h2p | `{entry:"first"\|"last"\|"restore"\|"composer"}` | sent after the native web view becomes first responder |
| `focus.leave` | p2h | `{dir:"next"\|"prev"\|"escape"}` | Tab past the last focusable element, Shift+Tab before the first, Esc at the top level |
| `focus.changed` | p2h | `{has:bool, editable:bool, role?, label?}` | tells the host whether single-letter keys are safe and feeds AccessKit's focus mirror |
| `key.chord` | p2h | `{chord:"cmd-k", repeat:bool}` | only chords in `reserved`, and never while `isComposing` or keyCode 229 |
| `key.mod` | p2h | `{meta:bool, ctrl:bool}` | drives hint mode while an island has focus |
| `key.hints` | h2p | `{on:bool}` | the page shows its own key badges |
| `key.reserved` | h2p | `{chords:[…]}` | when the keymap changes |

**clipboard, links, files, UI (all kinds)**

| t | Dir | Body | Notes |
|---|---|---|---|
| `clip.write` | p2h | `{text, html?, gesture:true}` | copy buttons; ≤ 1 MiB; the host drops it unless a user click or key in that island happened in the last 1 s |
| `clip.readFiles` | p2h, req | `{}` → `{files:[{name,mime,size,token}]}` | "paste as attachment" when the engine gave no `File`s; needs a gesture |
| `attach.begin` / `attach.chunk` / `attach.end` | p2h, req | `{name,mime,size}` → `{token}`; `{token,seq,data(base64 ≤ 512 KB)}`; `{token}` → `{path}` | dropped or pasted files; total ≤ 50 MB (v2's `MAX_DROP`); the hub stores them under `.faustian/attachments` |
| `link.open` | p2h | `{url, where:"ask"\|"browser"\|"preview"}` | http, https and mailto only |
| `file.open` | p2h | `{path, line?, col?}` | the host canonicalizes the path; it must be inside the project root or the attachments folder |
| `diff.open` | p2h | `{path, base?:"head"\|"agent"\|ref}` | |
| `ui.action` | p2h | `{id, args?}` | only actions with the `ISLAND` surface |
| `ui.toast` | p2h | `{level, text ≤ 300}` | |
| `ui.menu` | p2h, req | `{x, y, items:[{id,label,enabled,sep?}]}` → `{chosen:id\|null}` | a native OS context menu; it is its own window, so no freeze |
| `theme.set` | h2p | `{name, mode, hc, scale}` | |
| `locale.set` | h2p | `{locale, strings}` | |

**chat (kind `chat`; maps v2 `KINDS` in `media/shell/areas/ajanlar.js` and the types in `media/chat.js`)**

| t | Dir | Body | v2 |
|---|---|---|---|
| `chat.update` | h2p | `{meta, order?, items:[raw], full:bool, earlier?:int, view?}` | `update` |
| `chat.insert` | h2p | `{text}` | `insert` (⌘L selection to agent) |
| `chat.draft` | h2p / p2h | `{text, prepend?}` | `draft`; **new: the page also sends it** (debounced 1 s and on blur), so a crash loses no typing |
| `chat.skin` | h2p | `{lines, phones}` | `faustianSkin` |
| `chat.send` | p2h | `{text, attachments:[token], mode:"queue"\|"steer"}` | `send` |
| `chat.cancel` | p2h | `{}` | `cancel` |
| `chat.decide` | p2h | `{item, option}` | `decide` |
| `chat.option` | p2h | `{key, value}` | `option` |
| `chat.unqueue` / `chat.steerQueued` | p2h | `{index}` | same |
| `chat.autoApprove` | p2h | `{on}` | same |
| `chat.signin` / `chat.mcpRefresh` / `chat.restart` | p2h | `{}` | same |
| `chat.handover` | p2h | `{account?}` | same |
| `chat.showSubagent` / `chat.revert` / `chat.openAt` | p2h | `{item}` | same |
| `chat.link` | p2h | `{…}` | `link` (kept as in v2) |
| `chat.view` | p2h | `{anchor, offset}` | `view` (scroll position, to restore) |
| `chat.rendered` | p2h | `{items, drawn, ms}` | `rendered` (timing, feeds B2) |
| `chat.fetchEarlier` | p2h, req | `{before, count ≤ 200}` → `{items, earlier}` | **new**: windowed long chats |

`openFile`, `openDiff`, `openLink`, `copy`, `dropFile` and `dropFailed` from v2 become `file.open`, `diff.open`, `link.open`, `clip.write` and `attach.*`.

**shell (kind `shell`; maps v2 `media/shell/shell.js` types)**

| t | Dir | Body | v2 |
|---|---|---|---|
| `shell.state` | h2p | `{page, data, badges}` | `state` (no top-bar parts: the top bar is native) |
| `shell.pageMsg` | both | `{page, msg}` | `pageMsg`, `areaMsg`, `panelMsg` merged; `msg` is per-page and listed in the schema per page |
| `shell.openChat` | p2h | `{chat}` | `openChat` |
| `shell.newChat` | p2h | `{task?}` | `newChat` |
| `shell.answer` | p2h | `{project, item, text}` | `answer` |
| `shell.decide` | p2h | `{chat, item, kind}` | `decide` |
| `shell.fix` | p2h | `{fix}` | `fix` (Pano states, `shell/fixes.js`) |
| `shell.openPage` / `shell.closePage` | p2h | `{page}` / `{}` | same |

v2's `faustianFrame` and `faustianShell` top-bar messages, `openPart`, `commandBar`, `timing.mounted` and `toast` relaying are gone: the native top bar talks to the core directly.

**viewer** (`viewer.load {token, kind}`, `viewer.find {q, dir}`, `viewer.page {n}`) and **test** (`test.query {selector}` → nodes, `test.click`, `test.type`, `test.eval {js}`, `test.event`): the test types exist only when `sys.init.test` is true, and the host rejects them in non-automation builds.

**Per-kind allow-list** (enforced in the host before deserializing the body): sys, focus, key, clip, attach, link, file, diff, ui, theme for all bridged kinds; `chat.*` only for `chat` islands, and only for the chat in `bind`; `shell.*` only for `shell`; `viewer.*` only for `viewer`; `test.*` only in automation builds. The `web` kind has no handler at all.

### 4.5 Sandbox and CSP

Islands are top-level documents, so iframe `sandbox` no longer applies. The same guarantees come from the host:

- **Origin:** `faustian-island://<kind>/`. Each kind is its own origin. Pages are served from the binary's embedded assets with `Content-Type` and the CSP header set by the scheme handler. There is no `file:` access.
- **CSP** (response header; also as a `<meta>` for engines that ignore headers on custom schemes; S1 checks which):

  ```
  default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data: blob: faustian-file:;
  font-src 'self'; media-src 'self' blob:; connect-src 'none'; frame-src 'none'; child-src 'none';
  worker-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'
  ```

  No inline scripts, so no nonces: v2's `srcdoc` and nonce build in `ajanlar.js` (lines 61–90) goes away. Inline `style=""` attributes are not allowed; CSSOM (`el.style.setProperty`) still works. If S3 finds reused code that needs `'unsafe-inline'` for styles, it is allowed for `shell` only and listed as debt. `require-trusted-types-for 'script'` is added where the engine supports it.
- **`faustian-file:`** serves images an agent produced (screenshots in chat). It accepts only tokens the host issued for that island (`faustian-file://<token>`), never raw paths.
- **Navigation:** any navigation away from the island's own origin is cancelled (`decidePolicyFor…` / `NavigationStarting` / `decide-policy`). `window.open` is cancelled and turned into `link.open`. Downloads are denied.
- **Permissions:** camera, microphone, location, notifications, clipboard-read and MIDI are all denied by the native permission handlers.
- **No network:** `connect-src 'none'`, so all data comes over the bridge. Remote images in agent Markdown are blocked and shown as a link chip (v2 behavior kept).
- **Agent content:** Markdown is rendered with `textContent` and an allow-list sanitizer, as `chat.js` does today. Even if script were injected, the CSP blocks it, and the island can only send `chat.*` for its own chat.
- **Context menu:** the engine's default is replaced by `ui.menu` (Copy, Select All, Copy link, plus the page's own items). Dev tools exist only in dev builds (`FAUSTIAN_DEV=1`).

### 4.6 Focus, IME and clipboard handoff

**Why copy/paste broke in v2.** A chat was a sandboxed `srcdoc` iframe with an opaque origin (`ajanlar.js` lines 61–90), inside the shell page, which is itself a VS Code webview, which is an iframe inside the workbench page. That makes two frame levels below the window. The workbench catches ⌘C and ⌘V and replays them on the webview's own document, which most likely never reaches the nested chat frame. `navigator.clipboard` is also blocked in a sandboxed opaque-origin frame without a clipboard permission policy. v2's workaround was in `media/chat.js` lines 196–206: catch ⌘C in the page and send `{type:'copy'}` to the extension. Paste was handled only for files (`input.addEventListener('paste')`, line 597). Selection and copy worked only through that detour.

**v3 design: no nesting, native edit routing.**

1. **Every island is depth 0:** the island's document is the web view's main frame. The engine's own editing commands (copy, cut, paste, select all, undo) act on the focused element of that document, with no forwarding.
2. **Edit actions follow the focus owner.** `edit.copy` and the others look at `FocusTracker`:
   - `Native(handle)` → the GPUI element's handler (editor, text field).
   - `Island(id)` → `IslandHost::edit(id, cmd)`. On macOS that sends `copy:`, `paste:` and the like to the WKWebView, which is first responder. On Windows and Linux the key never reaches the app: WebView2 and WebKitGTK handle Ctrl+C/V natively when focused, and the app's accelerator hook (`AcceleratorKeyPressed`) lets the six edit chords through untouched. Menu-triggered edits on Windows and Linux (rare, since there is no menu bar) use `edit()` with the engine's editing command.
   - **The app never synthesizes clipboard events into a page** and never reads the clipboard on a page's behalf without a gesture.
3. **Copy buttons** (code block copy, "copy link") use `clip.write`. The host writes text and HTML with `arboard` on a background thread. Pages never use `navigator.clipboard`.
4. **Paste of files and images:** the engine's `paste` event with `clipboardData.files` (v2 code kept) streams through `attach.*`. If the engine gives no `File` (WebKitGTK gives a paste no picture: Linux only), the page sends `clip.readFiles` and the host reads the OS clipboard (image → PNG), kept in memory for the next message like a pasted file. It answers only within 5 s of a user Ctrl+V or Shift+Insert in that island, once for each key (a menu's Paste gives no leave); without one it refuses (`clip_no_paste_key`).
5. **Drag and drop:** dropping onto the chat log uses the page's `drop` event (data copy, ≤ 50 MB). Dropping onto the native pane head or composer area gives the host real paths, so nothing is copied for files inside the project.

**Focus rules:**

```
                   click / focus.enter                       Tab past last / focus.leave{next}
 Native element ───────────────────────────► Island(id) ───────────────────────────────────► next native element
       ▲                                         │                                         (FocusTracker order)
       │        Esc at page top / focus.leave{escape}: back to the pane head
       └─────────────────────────────────────────┘
```

- An island receiving native focus (a click, or `IslandHost::focus`) fires `FocusIn`. `FocusTracker` sets `Island(id)` and blurs GPUI's focused element, so no second caret shows.
- **Into an island by keyboard:** the host makes the web view first responder, then sends `focus.enter {entry}`. The page focuses its first element, its last element, the restored element or the composer.
- **Out of an island:** the page catches Tab and Shift+Tab at its boundary (sentinel elements at both ends) and sends `focus.leave`. Esc with nothing to close sends `focus.leave {escape}`, and focus goes to the pane head. **F6 always works** (it is reserved): it moves to the next region.
- **App chords while an island has focus:** the page's capture-phase `keydown` listener (in `bridge.js`) checks the `reserved` list and sends `key.chord` with `preventDefault()`. On Windows the accelerator hook sees the chord first, which is more reliable, and the JS path is then skipped. This replaces v2's `faustianFrame` relaying.
- **IME:** composition stays entirely inside the engine. Hard rules: (a) `bridge.js` never forwards a key while `e.isComposing` or `keyCode === 229`; (b) "Enter sends" in the composer checks `isComposing` (chat-skin.js already does at line 273; chat.js's composer gets the same check); (c) the host installs no global key monitor that could see keys meant for a focused web view (S1 checks GPUI's macOS event path for local monitors); (d) candidate windows are positioned by the engine, and S1 checks them at mixed DPI.
- **Window focus:** on window activation, the last `FocusOwner` is restored. A new permission card never steals focus (design rule); it is announced instead (§6).

**Test matrix (S1.8, then the P2 OS-input suite):** {Turkish Q and F, Japanese (Kotoeri / MS-IME / Mozc on IBus), Chinese Pinyin, Korean 2-set} × {GPUI text field, chat composer island, shell form island} × {macOS, Windows, Linux X11, Linux XWayland}: compose, commit, cancel, Enter during composition. Plus copy/cut/paste/select-all/undo with keyboard and context menu; paste of an image, a file and rich text; drag of a file. The same matrix runs once against a **nested** iframe to show the difference. Pass: every cell works with no nesting; any failure on depth 0 blocks G0 for islands.

### 4.7 Overlays: freeze

A native web view always draws above GPUI content [03 round 1, §Known costs]. Freeze lets native overlays appear over islands anyway.

```rust
pub struct FreezeService;   // global
impl FreezeService {
    pub fn freeze(&mut self, rect: Bounds<Pixels>, reason: FreezeReason, cx: &mut App) -> FreezeGuard; // islands ∩ rect
}
// FreezeGuard drop → thaw: set_visible(true), refocus if the island held focus before.
```

1. Each island keeps a **cached snapshot**, refreshed in the background ≤ 250 ms after `sys.painted` (at most 2 per second per island, never while typing).
2. `freeze` draws the cached image in the island's rectangle as a GPUI image in the same frame, then calls `set_visible(false)`. The overlay renders over it at once, with no snapshot wait. A fresh snapshot is taken afterwards if the cached one is older than 2 s.
3. Used by: the palette, pending queue, notices, dialogs, pane drag and drop indicators, hint badges over islands, and layout transitions (`--d-layout` 240 ms animations run on snapshots).
4. Not used by OS menus (`ui.menu`, native context menus, the app menu), file dialogs or IME candidate windows: they are separate OS windows.
5. A frozen island receives no input. If it holds focus, focus moves to the overlay and comes back on thaw.

### 4.8 Memory and lifecycle for 6 chat islands

**Measured** (`/tmp/v3-bench/03-ui-stack/islands.swift`, `measure.sh`, `results.txt`; Apple M5, macOS 26.5.1; synthetic chat page with 300 messages and code blocks plus about 60 KB of script; `phys_footprint` after 15 s, every page confirmed loaded):

| Layout | Web content processes | GPU + network | WebKit total |
|---|---|---|---|
| 1 WKWebView | 1 × 28 MB | 14 + 6 MB | ~48 MB |
| 3 WKWebViews | 3 × 28 MB | 15 + 6 MB | ~105 MB |
| 6 WKWebViews (one shared configuration) | **6 × 27–28 MB** | 17 + 6 MB | **~189 MB** |
| 1 WKWebView, 6 sandboxed `srcdoc` iframes (v2 model) | 1 × 104 MB | 14 + 6 MB | **~124 MB** |

Reading:
- WebKit on macOS starts one web content process per WKWebView, even with a shared configuration. The marginal cost is about **28 MB per chat island**, against about **15 MB per iframe** in one view. Six separate islands cost about 65 MB more than the v2 model.
- The real chat page (hljs, md.js, long logs) will be heavier. S3 measures it on all three engines. WebView2 and WebKitGTK were not measured here.

**Budget (R-mac, the B14 scenario: 5 awake chats ≤ 400 MB editor-owned):** app ≤ 110 MB, hub ≤ 70 MB, `faustian-mcp` 5 × 5 MB, **islands ≤ 195 MB**. That leaves 5 chat islands at ≤ 32 MB each plus GPU and network (~23 MB), with the shell island not live. The setting `islands.chat.budgetMb` defaults to 195 on R-mac and is scaled per platform after S3.

**Life cycle:**

```
            open/show                hidden > 0 s                 hidden > 120 s or over budget
  (none) ─────────────► LIVE ─────────────────────► WARM ─────────────────────────────► FROZEN ──► (gone on pane close)
                         ▲   visible, full speed      sys.visibility{warm}             snapshot only, web view destroyed;
                         │                            WebView2: MemLevel::Low          re-created on show, draws the snapshot
                         └──────────────────── show ───────────┘ (instant)              until sys.ready (B2 ≤ 500 ms)
```

- **Caps:** LIVE ≤ 6 (the most chat panes a grid shows), WARM ≤ 2, live plus warm ≤ the budget. The focused island is never frozen. Visible islands are frozen only under OS memory pressure (macOS `DISPATCH_SOURCE_TYPE_MEMORYPRESSURE`, Windows `CreateMemoryResourceNotification`, Linux PSI), oldest first, and the pane then shows its snapshot with a "paused to save memory" note.
- **Measurement:** the island manager samples per-island memory every 10 s on the background executor. WebView2 gives processes per frame through `GetProcessExtendedInfos`. macOS and WebKitGTK have no public "pid of this web view" API, so S3 must find a sanctioned way (for example, diffing WebContent processes at creation, as the benchmark does) or fall back to a fixed per-island estimate.
- **Process sharing:** on Linux, all chat islands are created with `related-view` set to the first chat island, giving one web process [W3]. On Windows, all islands share one `CoreWebView2Environment`, and S3 measures whether renderers are shared. On macOS there is no public lever.
- **Long chats:** the island holds a window of at most 200 items (v2's `PAGE` logic) and fetches earlier items with `chat.fetchEarlier`. DOM size is capped at about 2,000 item nodes, with `content-visibility: auto` on items. The 5,000-item scroll budget (B8) is S3.5.
- **Fallback if S3 fails** (real chat island > 35 MB each on R-mac, or B14 broken): bring the native chat log forward (09 R2's M2 option). It renders from the same `chat-items` schema in GPUI, and the island is kept only for rich blocks.

### 4.9 Island failure modes

| Failure | Detection | What the user sees | Recovery |
|---|---|---|---|
| Web content process crash | `Crashed` event | the last snapshot, plus a "Yeniden yükleniyor" bar | reload once at once; on a second crash within 60 s, a manual "Yeniden yükle" button. Chat state is in the hub; the draft comes back from the last `chat.draft` |
| Page hang (JS loop) | no `sys.pong` for 3 s | the snapshot, plus "yanıt vermiyor" with Reload | destroy and re-create; never block the UI thread |
| Page exception | `sys.error` | nothing (logged); three in 10 s → a dev notice in dev builds | — |
| Message flood or oversize | host counters | nothing | drop, `rate`/`too_large` reply, log once per minute |
| Hub disconnected | hub client | native banner; composer read-only ("Bağlantı yok") | auto-reconnect; replay from the hub's sequence numbers (05) |
| Engine missing (WebView2 runtime, WebKitGTK) | create fails | pane says what is missing, with a link | Store MSIX declares the WebView2 dependency (08); Linux packages depend on WebKitGTK |
| GPU device lost | GPUI | redraw | islands are independent; re-sync bounds |
| Display or DPI change | window scale event | — | `set_bounds` with the new scale; refresh snapshots |
| App crash | — | on restart: the layout from `state.json`, snapshots, chats still running in the hub | crash report (08) |
| Slow disk | — | — | state and snapshot writes are background and best-effort; no reads during frames |

---

## 5. Embedding: preview browser, agent browser, simulator frames

### 5.1 The user's preview browser (kind `web`)

The master plan decides this (00 C4): the user's preview is a system web view that **agents never drive**. The agent browser is a separate, hub-owned Chromium (05).

- **Separate persistent store,** never shared with islands or the agent browser. macOS uses `WKWebsiteDataStore.dataStoreForIdentifier:` (macOS 14+, from the SDK header; on macOS 13, a single separate default store, owner question 3). Windows uses a WebView2 profile named `preview` in the app's user-data folder. Linux uses a `WebKitNetworkSession` with its own data and cache directories.
- **No bridge, no injected scripts, no message handler.** Native controls only: address bar, back, forward, reload, zoom, open in system browser, "Ajana ver" (hands the URL, never the cookies, to the chat's agent browser through the hub) and "Ekran görüntüsü" (snapshot API → `attach` to the chat).
- **Navigation:** http, https and localhost. Popups open as new cards (≤ 24, as v2's `MAX_VIEWS` in `build/frame/faustian-browser.js`). Downloads go to a native save dialog. Permission requests (camera, location) go to a native confirm. Dev tools are available on request per card (`isInspectable` / `OpenDevToolsWindow` / developer extras); this is the user's own browser.
- **Overlay:** freeze applies as for other islands (snapshot APIs work on arbitrary pages; the cached snapshot refreshes on `Navigated` and every 2 s while visible, never faster).
- **CLI (owner automation, not agents):** `faustian ui preview open <url>`, `back`, `reload` and `shot --out x.png`, through `UiControl` with the `ui` grant (§9).

### 5.2 The agent's browser in the preview: `FrameSurface`

The agent browser is a hub-owned Chromium over CDP (05 §5). The app shows its pages as a native `FrameSurface` (not a web view), fed by CDP `Page.startScreencast` frames that the hub relays [W5]. This removes one engine from the app and means agent pages look the same on all OSes.

```rust
// fa-preview
pub struct FrameSurface { stream: StreamId, last: Option<Arc<RenderImage>>, size: Size<u32>,
                          rotation: Rotation, input: InputPolicy /* View | Control */ }
pub enum StreamId { Device(DeviceId), AgentPage { chat: ChatId, page: PageId } }
// Inbound (hub → app, binary, 05 owns the wire): Frame { stream, seq, w, h, jpeg: Bytes }
// Outbound (app → hub): FrameAck { stream, seq }  // after the frame is presented
//                       Input { stream, ev: PointerEv { kind, fx, fy, button } | Text { s } | Key { key, mods } }
```

- **Backpressure = v2's `frameShown` handshake.** The hub sends the next frame only after `FrameAck`, so a slow viewer gets fewer frames, never a backlog (`docs/plans/simulators.md`, "The screen, faster"). For CDP the hub turns our ack into `Page.screencastFrameAck`.
- **Decode** (JPEG → RGBA) runs on the background executor, then uploads as a GPUI image. On macOS, ImageIO hardware decode is an option if S10 shows CPU over budget.
- **Input mapping:** pointer position → fractions `fx = (x - left)/width`, `fy = (y - top)/height` in the device's orientation (as v2: "Touches are given as fractions", `simulators.md`). The hub turns fractions into device points (`idb describe`) or CSS pixels (CDP `Input.dispatchMouseEvent`). Typing on an agent page uses a hidden native GPUI text input, so IME composes natively, and committed text goes as `Input.insertText`.
- **Control policy:** agent pages are view-only by default. "Kontrolü al" switches to `Control` and tells the agent through the hub (v2's "Stop agent" audience rule in `agentbrowser.js`).
- **Budget (S10):** 15 fps at 1170×2532 JPEG: decode plus draw ≤ 3% of one core on R-mac and ≤ 6% on R-win. A hidden pane unsubscribes (`screen.unwatch`) within 1 s.

### 5.3 Simulator and emulator frames

The same `FrameSurface`, with `StreamId::Device`. The device frame (bezel) is drawn natively around it. Taps, swipes, text, keys and the home button go out as `device.input` Link ops through the hub (simulators.md "Link operations"). The device list and run configurations are native lists in the preview strip. The hub owns `screens.js`'s job (idb MJPEG, `screencap`, adb), as 05 plans. The UI only subscribes. Accessibility: the surface has role `image` and the label "‹device› ekranı, canlı" (§6). An agent's `ui_tree` stays a hub tool.

### 5.4 Linux: X11, Wayland, and the WPE probe

- **v3.0 plan:** islands use wry's X11 child web views [W1]. When the session is Wayland and an island would open, GPUI runs on its X11 backend through XWayland (decided at launch from a setting and session type; default: XWayland if islands are enabled). This costs fractional-scaling sharpness and some input niceties, and is accepted for v3.0 if S1 passes on GNOME and KDE.
- **S1.5 probe:** WPE WebKit's platform API renders into DMA-BUF buffers that a toolkit can import as textures [W6][W7]. That would make islands GPUI textures on Wayland, which would also remove the overlay rule on Linux. Input, IME and accessibility would then be ours to forward. That is the risk, and the reason this is a probe only.
- **If both fail:** fall back to a GTK-hosted island window per pane (positioning is impossible on Wayland, so only the docked Focus layout), or to CEF off-screen rendering for Linux at a size cost (08 risk 2).

---

## 6. Accessibility

**Status:** AccessKit [W2] gives the tree and the OS adapters: AX on macOS, UI Automation on Windows, AT-SPI on Linux. GPUI's own AccessKit support appears in forks and in a 2026 gpui-component branch tested with VoiceOver, but **no Zed release note confirms it in GPUI proper** [W9][W10]. So we design our tree to not depend on GPUI internals.

**Plan: our semantic tree, from `fa-ui` metadata.**

```rust
// fa-ui: every interactive builder requires this (it does not compile without it)
pub struct A11y { pub role: Role, pub name: I18nOrText, pub description: Option<SharedString>,
                  pub test_id: &'static str, pub value: Option<SharedString>, pub state: A11yState }
// fa-a11y
pub struct SemanticTree { nodes: SlotMap<NodeKey, SemNode>, focus: Option<NodeKey> }  // rebuilt incrementally per frame
impl SemanticTree {
    pub fn to_accesskit(&self) -> accesskit::TreeUpdate;
    pub fn to_json(&self, filter: TreeFilter) -> serde_json::Value;   // for `faustian ui tree` and the driver
}
```

- **One tree, three users:** screen readers (through AccessKit), `faustian ui tree --json` (§9) and the test driver's `query` (10 §4). `test_id` is the stable key everywhere (10's rule: the same id is the AccessKit name source).
- **Adapter:** if the pinned GPUI exposes AccessKit hooks, we feed them `to_accesskit()`. If not, `fa-a11y` drives `accesskit_macos` / `accesskit_windows` / `accesskit_unix` directly with the window's raw handle, and maps AccessKit actions (Focus, Click, SetValue, ScrollIntoView) back to our elements. **S2 decides which.**
- **Islands** are native child views, so the OS joins their trees: WKWebView's AX subtree under our window node, the WebView2 HWND as a UIA fragment. For Linux X11 children, S2 checks Orca. The island node in our tree has role `group` with the pane's name, so the reader announces "Sohbet: Ödeme akışı" before entering it.
- **Editor and terminal:** the editor exposes a text node with the visible lines as text runs, plus caret and selection (AccessKit text support), and announces the current line on caret moves. The terminal exposes the last 200 lines as a read-only document and announces new output politely, throttled to one announcement per 2 s. Depth beyond that is post-3.0 (00 C12, owner Q17).

**Focus order** (design, screen 25): top bar → rail → canvas title bar → panes in reading order (each: head → card actions → content → composer) → drawer. Overlays trap focus while open (palette, pending queue, dialogs) and return it on close.
- **F6 / ⇧F6** cycle the regions: top bar, rail, panes, drawer, notices.
- **⌘1…9** jump to an agent, **⌘I** opens pending decisions.
- **Single-letter keys** (Y/A/N/J/K/S) act only when `cardFocus` or `listFocus` holds, never in a text field or in an island text input (`focus.changed.editable`).

**Announcements:**
- A new permission card is a polite live region ("Test onarımı izin istiyor: pnpm test …") and never steals focus.
- Errors and failed sends are assertive.
- An agent finishing is polite and grouped (at most one announcement every 5 s across agents).

**Settings honored:** OS reduced motion (no layout or pulse animations; `--d-*` set to 0), OS high contrast (HC themes), OS text size (UI scale multiplies `--t-*` tokens; native and islands get the same `scale`), increase contrast (macOS), and focus rings always visible when navigating by keyboard (`--focus`, ≥ 3:1).

**Tests:**
- CI: an `fa-ui` lint (no interactive element without `A11y`); a semantic-tree snapshot test per view; the OS tree probe (10 §4 suite B) when S2 passes.
- Gates: the manual screen-reader script (30 min per OS) at G2 and G4.

---

## 7. Sequence diagrams

### 7.1 Cold start with restored layout (B1, B2)

```mermaid
sequenceDiagram
  participant M as main (GPUI)
  participant B as background
  participant H as faustiand
  participant I as IslandHost
  M->>B: read ui/state.json + snap/*.png (bounded 50 ms)
  M->>M: GPUI init, open window
  B-->>M: state (or defaults)
  M->>M: first frame: top bar, rail, panes; chat panes draw snapshots  [B1 ≤ 300 ms]
  M->>B: connect hub.sock (role ui)
  B->>H: hello(ui, v4) + subscribe(chats, pending, agents)
  H-->>B: replicas
  B-->>M: apply batch (≤ 2 ms/frame)
  loop each visible chat pane, one per frame
    M->>I: create(chat, faustian-island://chat/index.html)
    I-->>M: Message sys.hello
    M->>I: post sys.init{bind:{chat}}
    M->>I: post chat.update{full, last 200 items}
    I-->>M: sys.ready{paintedMs}  → drop snapshot  [B2 ≤ 500 ms]
  end
```

### 7.2 Copy in a chat and paste in the editor

```mermaid
sequenceDiagram
  participant U as user
  participant W as WKWebView (chat island, depth 0)
  participant M as app (FocusTracker)
  participant E as editor (GPUI)
  U->>W: select text, ⌘C
  Note over W: engine handles copy: on the focused frame (no app involvement)
  W-->>U: OS clipboard has text + HTML
  U->>E: click editor
  E->>M: focus Native(editor)
  U->>M: ⌘V → edit.paste
  M->>E: paste (GPUI reads OS clipboard)
  U->>W: click "copy" on a code block
  W->>M: clip.write{text, gesture:true}
  M->>M: gesture seen in last 1 s? yes → arboard.set_text (background)
```

### 7.3 Palette over a chat island (freeze)

```mermaid
sequenceDiagram
  participant U as user
  participant M as app
  participant F as FreezeService
  participant I as IslandHost
  U->>M: ⌘K (from island: key.chord via bridge.js; on Windows via accelerator hook)
  M->>F: freeze(palette rect)
  F->>M: draw cached snapshot of island(s) under rect (same frame)
  F->>I: set_visible(false)
  M->>M: draw palette, focus palette input
  U->>M: Esc
  M->>F: drop guard
  F->>I: set_visible(true), focus(island), post focus.enter{restore}
```

### 7.4 CLI opens a file in the running app

```mermaid
sequenceDiagram
  participant C as faustian CLI
  participant H as faustiand
  participant A as app (ui client)
  C->>H: op ui.open {target:{file:"src/a.rs", line:41}, window:{project:cwd}} (grant ui)
  alt no ui client attached
    H-->>C: error no-window → exit 9 (or with --start: launch app, wait ui.attached ≤ 10 s, retry)
  else attached
    H->>A: ui.open (routed to the window whose project contains cwd, else focused window)
    A->>A: UiControl::open → Canvas::open(File) on main thread
    A-->>H: {pane:"p4", window:"w1"}
    H-->>C: {"v":1,"type":"ui.open","ok":true,"pane":"p4","window":"w1"} → exit 0
  end
```

### 7.5 Chat island crash

```mermaid
sequenceDiagram
  participant I as IslandHost
  participant M as app
  participant H as faustiand
  I-->>M: Crashed{id, reason}
  M->>M: show cached snapshot + "Yeniden yükleniyor"
  M->>I: destroy + create(chat)
  I-->>M: sys.hello
  M->>I: sys.init{state, bind}
  M->>H: fetch last 200 items (replica may already have them)
  M->>I: chat.update{full} + chat.draft{text from last p2h chat.draft}
  I-->>M: sys.ready → snapshot dropped
```

---

## 8. Edge cases (UI side)

| Case | Behavior |
|---|---|
| More panes than `ui.maxPanes` requested | the pane opens as a tab in the focused group; notice names the limit and its setting. CLI gets `{limit:"ui.maxPanes"}` in the reply |
| Window narrower than 6 × 360 px | Grid goes 3×2 → 2×2 → Stack automatically; below 960 px the rail collapses |
| Same chat opened twice | focus the existing pane |
| Chat ended or deleted by the phone | pane shows "Bitti" with Archive and Restart actions; never silently removed |
| Hub restarts | replicas re-sync from sequence numbers; islands keep the DOM; composer briefly read-only |
| Huge chat (≥ 5,000 items) | windowed 200 at a time, `chat.fetchEarlier` on scroll-up, DOM ≤ 2,000 nodes |
| Huge paste into the composer (≥ 1 MB) | engine handles it; `chat.send` ≤ 1 MiB, beyond that it is sent as an attachment (`attach.*`) automatically |
| Token file broken in dev | `xtask tokens --check` fails CI; at run time the generated consts are compiled in, so nothing can break |
| User `keymap.json` invalid | the file is ignored with a notice listing line and column; defaults stay; `faustian ui keymap check` gives the same report in JSON |
| `state.json` from a newer build | not overwritten; defaults used (§3.3) |
| Mixed-DPI move between displays | `set_bounds` with the new scale; snapshot cache invalidated |
| Screen reader turns on at run time | AccessKit activates lazily; the tree is built on first request (no cost when off) |
| Islands on Wayland without XWayland | islands disabled with an explanation; chat panes show the native fallback log (P2 option) or "XWayland gerekli" |
| Driver socket requested in a release build | flag unknown → exit 2; the CI grep proves the code is absent (10 §4) |

---

## 9. CLI: how `faustian` reaches UI state

**Principle:** every feature works through the hub without a UI. UI state (windows, panes, focus, layout, theme, the semantic tree, screenshots) is reachable through a small **`ui` op group** in the Link ops table (05 §4: one schema → hub JS, Rust MCP, Rust CLI). The app serves these ops as the hub's `ui` client. The test driver is a superset of the same trait, only in `automation` builds.

```rust
// fa-uictl: the only way in from outside (CLI via hub, MCP via hub, driver)
pub trait UiControl {
    fn status(&self, cx: &App) -> UiStatus;                                   // windows, focused window/pane, version
    fn tree(&self, q: TreeQuery, cx: &App) -> serde_json::Value;              // semantic tree (§6), filterable
    fn open(&mut self, spec: PaneSpec, target: WindowTarget, cx: &mut App) -> Result<PaneRef, UiError>;
    fn focus(&mut self, pane: PaneRef, cx: &mut App) -> Result<(), UiError>;
    fn close(&mut self, pane: PaneRef, cx: &mut App) -> Result<(), UiError>;
    fn layout(&mut self, set: Option<LayoutKind>, target: WindowTarget, cx: &mut App) -> Result<LayoutInfo, UiError>;
    fn run(&mut self, action: &str, args: serde_json::Value, target: WindowTarget, cx: &mut App) -> Result<(), UiError>;
    fn screenshot(&mut self, of: ShotTarget, cx: &mut App) -> Task<Result<PngBytes, UiError>>;
    fn wait(&mut self, ev: UiEventFilter, timeout: Duration, cx: &mut App) -> Task<Result<UiEvent, UiError>>;
}
pub enum WindowTarget { Focused, Project(PathBuf), Id(WindowId) }
pub enum UiError { NoWindow, NotFound, BadArgs(String), Denied, NotAvailable, Timeout, Failed(String) }
```

**Commands** (all accept `--json`, `--machine <name>`, `--window <id|project path>`, `--timeout`):

| Command | Op | Grant | Notes |
|---|---|---|---|
| `faustian ui status` | `ui.status` | `read` | is the app attached; windows; focused pane |
| `faustian ui tree [--pane P] [--role R] [--test-id T]` | `ui.tree` | `ui.read` | semantic tree; no chat text unless `--content` (needs the `read` grant on that chat) |
| `faustian ui open chat <id>` · `file <path[:line[:col]]>` · `diff <path> [--base REF]` · `preview <url\|path>` · `device <id>` · `terminal [--cwd]` | `ui.open` | `ui` | `--start` launches the app if none is attached |
| `faustian ui focus <pane>` / `close <pane>` | `ui.focus` / `ui.close` | `ui` | |
| `faustian ui layout [grid\|stack\|focus]` | `ui.layout` | `ui` | without an argument: get |
| `faustian ui run <action> [--args JSON]` | `ui.run` | `ui` | only actions with the `CLI` surface; `Confirm::Ask` actions need `--yes`; `Confirm::Never` refused |
| `faustian ui actions` | `ui.actions` | `read` | registry dump with ids, titles, args schemas and current bindings |
| `faustian ui keymap [check <file>]` | local + `ui.keymap` | `read` | effective bindings; conflicts |
| `faustian ui theme [list\|set <name>]` | `ui.run theme.set` | `ui` | |
| `faustian ui preview open\|back\|reload\|shot` | `ui.preview.*` | `ui` (+ `ui.screen` for shot) | the user's preview, never an agent's |
| `faustian ui screenshot [--window\|--pane] --out f.png` | `ui.screenshot` | `ui.screen` | off for MCP and peers by default |
| `faustian ui wait <event> [--match JSON]` | `ui.wait` | `read` | `pane.opened`, `chat.idle`, `island.ready`, `layout.changed`… |
| `faustian open <path>[:line]` | `ui.open` | `ui` | shortcut; also what the `faustian-preview://open?path=` URL does |

**Output and exit codes:** the one table is **11 §4.4**, which owns it (plan/12 §1). This section first had its own numbering (4 = no UI attached, 5 = not found, …); that is replaced.
- `--json` → `{"v":1,"type":"ui.open","ok":true,…}` or `{"v":1,"type":"error","ok":false,"error":{"code":"no-window","message":"…","exit":9}}` (11 §4.1).
- UI cases use the shared words and codes: `no-window` → **9** (no app attached), `no-pane` / `no-action` (not found) → **4**, `not-allowed` (missing `ui` or `ui.screen` grant) → **5**, `timeout` → **124**, `protocol` → **10**, `usage` → **2**, `not-running` → **3**.

**Headless and CI:**
- Every non-UI feature runs with only `faustiand`.
- For UI ops in CI, the app runs under a headless compositor (Linux) or on a runner desktop, and the same commands work.
- `faustian ui wait` replaces sleeps in scripts (10's no-sleep rule).

**Agents (MCP):** `faustian-mcp` exposes `ui_open`, `ui_focus` and `ui_status` from the same table (so an agent can show the user a file or diff). `ui.run`, `ui.tree --content` and `ui.screenshot` are not given to agents unless the user grants them per chat.

**Other computers:** `--machine` routes through the hub's peer link (05). The `ui` and `ui.screen` grants are off by default for peers and need a per-peer opt-in.

**Test driver** (`faustian --automation <sock>`, cargo feature `automation`, 10 §4): implements `UiControl` plus input synthesis (`click`, `type`, `key`, `scroll`, `drag` through GPUI's dispatch), island probes (`island.query`, `island.click`, `island.type`, `island.eval` through the bridge's `test.*` types) and `clock.advance`. `query` reads the same semantic tree as `ui tree`. One implementation, so a passing driver test also proves the CLI's view of the UI.

---

## 10. Mapping from v2

| v2 file / feature | v3 home |
|---|---|
| `build/frame/faustian-frame.js`, `.css`, `build/patch-frame.js` (top bar in the title bar) | `fa-workspace::TopBar` (native). Badges and accounts come from hub replicas |
| `build/frame/faustian-browser.js`, `build/patch-browser.js` (WebContentsView over cards) | `fa-preview::UserBrowser` (kind `web`, §5.1); the overlay-hiding list becomes `FreezeService` |
| `extension/previewbrowser.js` | `fa-preview` (cards, limits) + hub ops for agent pages |
| `extension/agentbrowser.js`, `extension/link/browser.js` | hub agent browser over CDP (05); display through `FrameSurface` (§5.2) |
| `extension/preview.js`, `extension/shell/preview.js`, `media/previewview.js`, `media/browsercard.js` | `PreviewPane` native strip; file viewers in `viewer` islands |
| `extension/devices/screens.js` + `simTap`/`frameShown` messages | hub frame source (05); `FrameSurface` + `device.input` (§5.3) |
| `extension/viewers.js` (PDF, table custom editors) + pdf.js | `islands/viewer/` |
| `extension/shell/window.js` (webview host, CSP, state push) | `fa-islands` host + `shell` island; CSP §4.5; `shell.state` |
| `media/shell/shell.js` (Pano, frame relay, `acquireVsCodeApi`) | Pano content → `shell` page (the design's opening screen is the agents canvas); relay deleted; `compat-vscode.js` shim |
| `media/shell/areas/ajanlar.js` (frames, `MAX_FRAMES=6`, `KINDS`, placement) | `fa-chat::ChatPane` + `IslandManager` (§4.8); `KINDS` → `chat.*` (§4.4); placement code deleted |
| `media/chat.js`, `media/chat.css`, `media/shell/chat-skin.js`, `.css`, `media/md.js`, `media/hljs` | `islands/chat/` (reused; bridge adapter; copy detour replaced by native edit, §4.6) |
| `media/shell/areas/projeler.js`, `isler.js` + `extension/shell/areas/*` | `shell` pages; host side rewritten against the hub (05) |
| `media/shell/kod/dock.js`, `head.js`, `kod.css`, `extension/shell/kod.js` | deleted / native Kod (04); actions in `fa-actions` |
| `media/shell/panels/command.js`, `extension/shell/panels/command.js` | `fa-palette` (native, §3.6) |
| `media/shell/panels/bell.js` | native notice center (`fa-notice`) |
| `media/shell/panels/settings.js`, `accounts.js`, `computers.js`, `pair.js` | `shell` pages in v3.0 (Ayarlar, Hesaplar, Bilgisayarlar, Eşleştirme) |
| `media/shell/pages/ilk-acilis.js`, `notlar.js` | `shell` pages |
| `media/shell/states.js`, `.css` | stays in `islands/shared/`; native equivalents in `fa-ui` (empty, loading, failed) |
| `extension/shell/notices.js`, `vscode.window.show*` (359 calls) | `fa-notice` (§3.8) |
| `extension/shell/vscode-import.js` | import wizard (06) + `fa-keymap` VS Code translation |
| `extension/package.json` commands (123), keybindings (4), menus (160), context keys (`faustian.area`…) | `fa-actions` registry; menus → palette and `ui.menu`; context keys → `when` keys (§3.5) |
| `media/shared/tokens.css`, `extension/themes/faustian-*.json`, `build/workbench.css` | `design/tokens/tokens.json` → generated Rust and CSS; `legacy-aliases.css`; workbench CSS deleted |
| `extension/i18n.js`, `i18n-browser.js`, `i18n-machines.js`, `package.nls*.json` | `fa-i18n` tables (Rust) + `locale.set` to islands |
| `vscode.env.clipboard` (21 calls) | `fa-clipboard` (`arboard`) + `clip.write` |
| `vscode.env.openExternal` (13) | `link.open` / `open` crate |
| `createWebviewPanel` pages: `history.js`, `sidebar.js`, `workitems/page.js`, `jobs/window.js`, `machinesui.js`, `dockerui.js`, `resourcesui.js` | `shell` pages (P2, as features land) |
| status bar items (8) | top bar badges |
| `media/remote/` (phone web page) | unchanged, served by the hub (05) |

---

## 11. Work breakdown (P0 spikes S1–S3 and the P1 UI skeleton)

Sizes: **S** = 1–2 days, **M** = 3–4 days, **L** = 5 days. Each task names its test. The full table with Turkish titles is in "New project tasks" at the end. P1 UI tasks start only after gate D-G (00 §10). Non-UI plumbing (UI-1.x marked †) may start earlier.

### S1 · GPUI window with a web-view island (P0)

| Id | Task | Acceptance | Test |
|---|---|---|---|
| UI-S1.1 | Pin GPUI; hello window built for 6 targets | binaries run on macOS arm64/x64, Windows x64/arm64, Linux x64/arm64 | CI matrix artifact launch, screenshot |
| UI-S1.2 | `IslandHost` macOS (wry + objc2 ext): create, bounds, custom scheme, bridge v0 | island below native top bar; resize lag ≤ 1 frame on R-mac | driver resize script + frame timestamps |
| UI-S1.3 | `IslandHost` Windows (WebView2) | same; lag ≤ 2 frames on R-win; works at 100/150/200% | same, 3 DPI settings |
| UI-S1.4 | `IslandHost` Linux X11 + XWayland mode | works on GNOME and KDE, X11 and Wayland (via XWayland) | headless Xvfb + manual Wayland run |
| UI-S1.5 | WPE WebKit dmabuf → GPUI texture probe (Wayland) | a page draws as a texture; click and text input reach it; written go/no-go | manual + recorded numbers |
| UI-S1.6 | Bridge v0: envelope, `sys.hello/init/ready/ping`, CSP header vs meta, navigation block | all four checks pass on 3 OSes; a navigation attempt is cancelled | JS + Rust round-trip test |
| UI-S1.7 | Focus handoff: `focus.enter/leave`, reserved chords, F6, `FocusTracker` | Tab cycles native → island → native on 3 OSes; ⌘K works from inside an island | driver focus script |
| UI-S1.8 | IME and clipboard matrix (§4.6), depth 0 vs nested | every depth-0 cell passes; nested results recorded | manual script + results table |
| UI-S1.9 | Freeze: snapshot cache, native popup over island | popup appears in the same frame; no flash; focus returns | driver + screenshot diff |
| UI-S1.10 | Driver spike joined (T-0.1): `query`, `click`, `type`, `wait_for`, `island.eval` | runs on 3 OSes | the spike's own tests |
| UI-S1.11 | S1 report in the plan folder | numbers, go/no-go per OS | review by the owner |

### S2 · Screen readers (P0)

| Id | Task | Acceptance | Test |
|---|---|---|---|
| UI-S2.1 | `fa-ui` `A11y` metadata + semantic tree; AccessKit macOS (GPUI hooks or direct adapter) | VoiceOver reads list, button and text field with role and name; field echoes typed text | manual VO script + AX tree dump |
| UI-S2.2 | Windows UIA | Narrator and NVDA, same checks | manual + FlaUI tree dump |
| UI-S2.3 | Linux AT-SPI | Orca, same checks (X11; Wayland via XWayland) | manual + Accerciser dump |
| UI-S2.4 | Island subtree join + focus order | reader enters the island after the pane-name group; Tab order as §6 | manual + tree dump |
| UI-S2.5 | Editor-line text node probe | reader reads the current line and the caret move on 3 OSes | manual |
| UI-S2.6 | Written answer + CI tree probe script | owner accepts the bar (Q17); probe runs in CI | CI job |

### S3 · Shell and six chats in islands (P0)

| Id | Task | Acceptance | Test |
|---|---|---|---|
| UI-S3.1 | Bundle v2 chat page and shell pages into `faustian-island://`, `compat-vscode.js` shim | pages render with no console errors | Playwright run of the pages + island load |
| UI-S3.2 | Stub hub feeding recorded chat transcripts | 6 chats stream at realistic rates | scene file |
| UI-S3.3 | Memory: 1/3/6 chat islands, per-view vs shared (related-view on Linux, shared environment on Windows), process attribution | numbers for R-mac/R-win/R-linux; per-island attribution method chosen | `chats-5` scenario (09) |
| UI-S3.4 | First paint and switch latency incl. frozen → live | B2 ≤ 500 ms on R-mac from frozen | bench scenario |
| UI-S3.5 | 5,000-item chat scroll in an island | B8: 0 dropped frames at 120 Hz on R-mac, or a written gap | `scroll-chat-5000` |
| UI-S3.6 | Report: per-pane islands vs early native chat | decision recorded for G0 | owner review |

### P1 · UI skeleton

| Id | Task | Acceptance | Test |
|---|---|---|---|
| UI-1.1† | Crates (§1), `fa-ui` base widgets with required `A11y`/`test_id` | lint fails on a widget without them | lint test |
| UI-1.2† | Token pipeline: `tokens.json` → `tokens.rs`, `tokens.css`, `hljs-theme.css`, aliases; contrast check | `xtask tokens --check` in CI; all pairs pass | CI |
| UI-1.3 | Theme runtime: light, dark, HC; OS follow; live push to islands | switching updates native and islands within 1 frame / 1 message | view test + driver |
| UI-1.4 | App, window, `Workspace` entities; `state.json` write and restore; snapshot cache | layout restored after restart; corrupt file → `.bak` | unit + E2E restart test |
| UI-1.5 | Native window chrome per OS (traffic lights, caption buttons, snap layouts, Linux CSD) | native look and behavior on 3 OSes | manual checklist + screenshots |
| UI-1.6 | Top bar (project picker, palette field, phone, bell, settings badges) | badges follow hub replicas | view tests |
| UI-1.7 | Rail (Filo): agent rows live from hub, ⌘1…9, collapse at 960 px | 50 agents scroll smoothly; state changes ≤ 1 frame after event | view test + bench |
| UI-1.8 | Canvas: Grid/Stack/Focus presets, open/close/focus/move/split (no fixed 6-pane cap; free docking is a separate task) | all pane ops; `ui.maxPanes` from the limit registry | view tests |
| UI-1.9† | Action registry + metadata + `ui actions` dump | every action has title (TR/EN), surfaces, schema | unit + golden dump |
| UI-1.10 | Keymap engine: VS Code base generation + map table, `when` → GPUI contexts, chords | all `cmd+k *` chords fire; coverage report produced | unit over generated maps |
| UI-1.11 | User `keymap.json` (VS Code syntax), removal `-cmd`, conflict check, hint mode, F6 regions | imported VS Code file works; `keymap check` JSON | unit + driver |
| UI-1.12 | Command palette with providers, prefixes, "Ajana iş ver", frecency | open ≤ 16 ms; 50k files ≤ 30 ms | view test + bench |
| UI-1.13 | Notices, confirm, pick, prompt, progress; OS file dialogs | used by all P1 features; mirrored to bell and AccessKit | view tests |
| UI-1.14 | `IslandManager`: states live/warm/frozen, caps, budget, memory sampling, pressure | caps and budget respected under the `chats-5` scene | E2E + bench |
| UI-1.15 | Island crash, hang and reload recovery | §4.9 rows pass with a crash-injection page | E2E |
| UI-1.16† | Bridge v1 schema + codegen (Rust, TS) + golden round-trip + allow-lists | `xtask bridge --check`; a denied type is rejected | unit + JS tests |
| UI-1.17 | Chat pane: native head + chat island, `chat.*` adapter, draft save, permission keys | v2 chat scenarios (10 F-CHAT) pass | E2E scenarios |
| UI-1.18 | Shell island: pages rehosted (Projeler, İşler, Hesaplar, Ayarlar, Notlar, Eşleştirme, İlk açılış), restyled to the design | each page opens with its scene | Playwright + E2E |
| UI-1.19 | Clipboard service: native edit routing, `clip.write`, `clip.readFiles`, `attach.*` | §4.6 matrix rows for P1 pass on 3 OSes | OS-input suite (subset) |
| UI-1.20 | Freeze service in production (palette, notices, dialogs, drag, transitions) | no web view ever covers a native overlay | driver screenshot checks |
| UI-1.21 | Pending queue (⌘I) with Y/A/N/J/K/S, synced with in-chat cards | answering in one place closes the other | E2E (F-PERM) |
| UI-1.22 | User preview pane: system web view, separate store, controls, no bridge | cookies separate from islands and agent browser (checked) | E2E |
| UI-1.23 | `FrameSurface` element: decode, ack, input mapping, rotation | 15 fps stub stream, ack backpressure, taps map to fractions ±1 px | unit + E2E with fake stream |
| UI-1.24† | `UiControl` trait + hub `ui.*` ops in the ops schema | ops generated into hub, CLI, MCP | schema golden test |
| UI-1.25 | CLI `faustian ui …` (§9), JSON, exit codes, `--start`, `--machine` | every command scripted in a CI test with exit-code checks | CLI contract tests |
| UI-1.26 | Automation driver on `UiControl` + input synthesis (feature `automation`) | 10's driver API on 3 OSes; absent from release builds (grep) | driver self-tests + CI grep |
| UI-1.27 | Island test probe (`test.*`) + `island.*` driver calls | query/click/type/eval in chat and shell islands | E2E |
| UI-1.28 | AccessKit for the skeleton (top bar, rail, panes, palette, pending), live regions | tree snapshot per view; manual VO/NVDA/Orca smoke | tree tests + manual |
| UI-1.29† | i18n: TR/EN tables in Rust, `locale.set` to islands, 40% pseudo-locale | no clipped strings in pseudo-locale screenshots | screenshot test |
| UI-1.30 | Multi-window, project picker, `faustian-preview://` URL open, single instance | second launch focuses the existing app and opens the target | E2E |
| UI-1.31† | UI-thread watchdog covering island calls; one web view creation per frame | no frame > 16 ms from island work in `chats-5` | debug watchdog in E2E |
| UI-1.32 | Terminal drawer container (content from 05) | ⌃\` toggles; focus order correct | view test |

---

## 12. Open questions for the owner

1. **Accept one web view per visible chat pane** (about +13 MB per chat on macOS against the v2 iframe model, measured), replacing the master plan's "one shared web view"? → Recommended: **yes**, because the design's grid needs it and it fixes copy/paste. S3 confirms on all OSes, with the native chat log as the fallback.
2. **Linux on Wayland: is XWayland for the whole app acceptable in v3.0** while islands exist? → Recommended: **yes for v3.0**; a native Wayland path (WPE) is decided at G0 from S1.5.
3. **Minimum macOS version?** The separate preview store needs macOS 14 (`dataStoreForIdentifier:`); `isInspectable` needs 13.3. → Recommended: **macOS 13 minimum, with a single separate default store for the preview on 13.** 08 decides.
4. **⌘K = palette, with VS Code's ⌘K chords completed from the empty palette** (§3.5)? → Recommended: **yes.**
5. **May agents (MCP) take UI screenshots or read the UI tree?** → Recommended: **no by default**; per-chat grant.
6. **`ui` grants for other computers** (`--machine`): off by default, per-peer opt-in? → Recommended: **yes.**
7. **Native chat composer in v3.0?** → Recommended: **no**, unless the S1.8 or S3 matrix fails at depth 0.
8. **MPL-2.0 crates (for example `nucleo-matcher` for the palette) on the licence allow-list?** MPL is file-level copyleft and fits an MIT product. → Recommended: **yes**, file-level only and listed in `cargo-deny`.

## Sources

Today's Faustian (read only, commit `08c8b84`): `extension/media/shell/areas/ajanlar.js` (lines 1–140: frames, `KINDS`, `MAX_FRAMES`, placement), `extension/media/chat.js` (lines 185–220 copy detour, 590–666 paste/drop and host messages), `extension/media/shell/chat-skin.js` (lines 260–289), `extension/media/shell/shell.js` (lines 1–30, 575–631), `extension/shell/window.js` (lines 370–441: CSP and page build), `extension/shell/fixes.js`, `build/frame/faustian-browser.js` (header), `extension/agentbrowser.js` (header), `docs/plans/simulators.md`, git history (`82aa39b` chat copy, `e4e8dc9` paste of files). Plan files: `plan/00-master-plan.md`, `plan/01-inventory.md`, `plan/03-ui-stack.md`, `plan/05-agents-terminal-hub.md`, `plan/09-performance-budgets.md`, `plan/10-testing.md`, `design/README.md`, `design/tokens.css`, `design/screens/16-komut-paleti.html`, `23-klavye.html`.

Measurements: `/tmp/v3-bench/03-ui-stack/islands.swift`, `measure.sh`, `results.txt` (§4.8). The macOS SDK header `WKWebViewConfiguration.h` marks `processPool` as having no effect since macOS 12; `WKWebsiteDataStore.h` gives `dataStoreForIdentifier:` macOS 14.0; `WKWebView.h` gives `isInspectable` macOS 13.3.

- [W1] wry child web views (`build_as_child`: macOS, Windows, Linux X11 only; GTK path for Wayland): https://docs.rs/wry/0.57.1 · https://docs.rs/crate/wry/0.56.0/source/examples/multiwebview.rs
- [W2] AccessKit: https://github.com/AccessKit/accesskit · https://accesskit.dev
- [W3] WebKitGTK `related-view` ("to share the same web process and network session"): https://webkitgtk.org/reference/webkitgtk/stable/property.WebView.related-view.html
- [W4] WebView2 `MemoryUsageTargetLevel`: https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19
- [W5] Chrome DevTools Protocol, `Page.startScreencast` / `screencastFrameAck`, `Input.dispatchMouseEvent`, `Input.insertText`: https://chromedevtools.github.io/devtools-protocol/tot/Page/ · https://chromedevtools.github.io/devtools-protocol/tot/Input/
- [W6] WPE platform API upstreamed (Nov 2023): https://lists.webkit.org/pipermail/webkit-changes/2023-November/294337.html
- [W7] WPE DMA-BUF buffers (2.50 source) and backend direction: https://sources.debian.org/src/wpewebkit/2.50.5-1/Source/WebKit/WPEPlatform/wpe/WPEBufferDMABuf.cpp · https://www.wpewebkit.org/blog/07-creating-wpe-backends.html
- [W8] Design Tokens Community Group format: https://www.designtokens.org/tr/drafts/format/
- [W9] GPUI accessibility in forks (secondary): https://docs.rs/crate/open-gpui/0.1.0/source/src/window/a11y.rs · https://docs.rs/crate/rgpui/0.3.0/source/src/window/a11y.rs
- [W10] gpui-component accessibility branch (2026, secondary): https://upd.dev/longbridge/gpui-component/compare/main...accessbility
- WKWebView snapshot API: https://developer.apple.com/documentation/webkit/wksnapshotconfiguration
- VS Code default keybindings (MIT source of the base keymap): https://code.visualstudio.com/docs/getstarted/keybindings · https://github.com/microsoft/vscode/blob/main/LICENSE.txt
- WCAG 2.2 contrast: https://www.w3.org/TR/WCAG22/#contrast-minimum

Not verified here and marked as spike items: WebView2 and WebKitGTK island memory; whether custom-scheme response CSP headers are honored on each engine; GPUI's macOS key path with a WKWebView first responder; WebView2 renderer sharing across controllers; Orca inside X11 child web views.

## New project tasks

| id | title (TR) | size | phase | depends on | acceptance criteria |
|---|---|---|---|---|---|
| UI-S1.1 | GPUI sürümünü sabitle; 6 hedefte merhaba penceresi | S | P0 | — | macOS arm64/x64, Windows x64/arm64, Linux x64/arm64 ikilileri CI'da açılıp ekran görüntüsü veriyor |
| UI-S1.2 | macOS ada barındırıcısı (WKWebView, özel şema, köprü v0) | M | P0 | UI-S1.1 | yerel üst çubuğun altında ada; R-mac'te canlı boyutlandırmada gecikme ≤ 1 kare |
| UI-S1.3 | Windows ada barındırıcısı (WebView2) | M | P0 | UI-S1.1 | %100/%150/%200 DPI'da çalışır; R-win'de gecikme ≤ 2 kare |
| UI-S1.4 | Linux ada barındırıcısı (X11 çocuk + XWayland kipi) | M | P0 | UI-S1.1 | GNOME ve KDE'de X11 ve Wayland (XWayland) oturumlarında ada çalışıyor |
| UI-S1.5 | WPE WebKit dmabuf → GPUI dokusu denemesi (Wayland) | L | P0 | UI-S1.4 | sayfa doku olarak çiziliyor, tık ve yazı ulaşıyor; yazılı devam/dur kararı |
| UI-S1.6 | Köprü v0: zarf, hello/init/ready/ping, CSP, gezinme engeli | M | P0 | UI-S1.2, UI-S1.3, UI-S1.4 | üç işletim sisteminde gidiş-dönüş testi geçiyor; dışarı gezinme iptal ediliyor |
| UI-S1.7 | Odak devri: focus.enter/leave, ayrılmış kısayollar, F6 | M | P0 | UI-S1.6 | Tab yerel → ada → yerel dönüyor; ada içindeyken ⌘K çalışıyor (3 işletim sistemi) |
| UI-S1.8 | IME ve pano matrisi (iç içe çerçeveye karşı derinlik 0) | M | P0 | UI-S1.7 | derinlik 0'da TR/JA/ZH/KO ve kopyala/yapıştır hücrelerinin hepsi geçiyor; sonuç tablosu yazıldı |
| UI-S1.9 | Dondurma: anlık görüntü önbelleği, ada üstünde yerel açılır pencere | S | P0 | UI-S1.6 | açılır pencere aynı karede çıkıyor, titreme yok, odak geri dönüyor |
| UI-S1.10 | Sürücü denemesi: query/click/type/wait_for/island.eval | M | P0 | UI-S1.6 | üç işletim sisteminde denemenin kendi testleri geçiyor |
| UI-S1.11 | S1 raporu ve işletim sistemi başına karar | S | P0 | UI-S1.2…UI-S1.10 | rakamlar ve devam/dur kararı plan klasöründe; sahip okudu |
| UI-S2.1 | Anlamsal ağaç + AccessKit macOS (VoiceOver) | M | P0 | UI-S1.1 | VoiceOver liste, düğme ve metin alanını rol ve adıyla okuyor |
| UI-S2.2 | Windows UIA (Narrator, NVDA) | M | P0 | UI-S2.1 | aynı denetimler Narrator ve NVDA'da geçiyor |
| UI-S2.3 | Linux AT-SPI (Orca) | M | P0 | UI-S2.1 | aynı denetimler Orca'da geçiyor |
| UI-S2.4 | Ada alt ağacının birleşmesi ve odak sırası | S | P0 | UI-S2.1, UI-S1.7 | okuyucu bölme adından sonra adaya giriyor; Tab sırası planla aynı |
| UI-S2.5 | Editör satır metni düğümü denemesi | M | P0 | UI-S2.1 | üç işletim sisteminde geçerli satır ve imleç hareketi okunuyor |
| UI-S2.6 | Ekran okuyucu için yazılı cevap + CI ağaç yoklama betiği | S | P0 | UI-S2.2…UI-S2.5 | sahip çıtayı kabul etti (Q17); yoklama CI'da koşuyor |
| UI-S3.1 | v2 sohbet ve kabuk sayfalarını faustian-island:// altında paketle | M | P0 | UI-S1.6 | sayfalar konsol hatası olmadan çiziliyor |
| UI-S3.2 | Kayıtlı sohbetleri besleyen sahte hub | S | P0 | UI-S3.1 | 6 sohbet gerçekçi hızda akıyor |
| UI-S3.3 | Bellek: 1/3/6 sohbet adası, ayrı görünüm ve ortak süreç, süreç atama | L | P0 | UI-S3.2 | R-mac/R-win/R-linux rakamları; ada başına bellek ölçme yöntemi seçildi |
| UI-S3.4 | İlk boyama ve geçiş süresi (donuktan canlıya) | M | P0 | UI-S3.2 | R-mac'te donuktan B2 ≤ 500 ms |
| UI-S3.5 | Adada 5.000 öğelik sohbet kaydırma | M | P0 | UI-S3.2 | B8: R-mac'te 120 Hz'de düşen kare yok, ya da yazılı açık |
| UI-S3.6 | S3 raporu: bölme başına ada mı, erken yerel sohbet mi | S | P0 | UI-S3.3…UI-S3.5 | G0 için karar yazıldı; sahip okudu |
| UI-1.1 | Crate düzeni ve zorunlu a11y/test_id'li fa-ui bileşenleri | M | P1 | G0 | a11y/test_id'siz bileşende lint kırılıyor |
| UI-1.2 | Belirteç hattı: tokens.json → tokens.rs + tokens.css + karşıtlık denetimi | M | P1 | G0 | `xtask tokens --check` CI'da; bütün çiftler WCAG AA'yı geçiyor |
| UI-1.3 | Tema çalışma zamanı: açık/koyu/yüksek karşıtlık, sistemi izleme, adalara canlı geçiş | S | P1 | UI-1.2, UI-1.14 | geçiş yerelde 1 karede, adalarda 1 mesajda |
| UI-1.4 | Uygulama, pencere, Workspace varlıkları; state.json ve geri yükleme | L | P1 | UI-1.1, D-G | yeniden başlatınca düzen geri geliyor; bozuk dosyada .bak'a dönülüyor |
| UI-1.5 | İşletim sistemine göre pencere çerçevesi (trafik ışıkları, başlık düğmeleri, snap, CSD) | M | P1 | UI-1.4 | üç işletim sisteminde doğal görünüm ve davranış listesi geçiyor |
| UI-1.6 | Üst çubuk: proje seçici, palet alanı, telefon/zil/ayar rozetleri | M | P1 | UI-1.4 | rozetler hub kopyalarını izliyor |
| UI-1.7 | Ray (Filo): canlı ajan satırları, ⌘1…9, 960 px'te daralma | M | P1 | UI-1.4 | 50 ajan akıcı kayıyor; durum olaydan ≤ 1 kare sonra değişiyor |
| UI-1.8 | Tuval: Izgara/Yığın/Odak şablonları, bölme işlemleri | L | P1 | UI-1.4 | bütün bölme işlemleri çalışıyor; bölme sınırı `ui.maxPanes` limit kaydından |
| UI-1.9 | Eylem kaydı, üst veri ve `ui actions` dökümü | M | P1 | UI-1.1 | her eylemin TR/EN başlığı, yüzeyleri ve şeması var; altın döküm testi |
| UI-1.10 | Kısayol motoru: VS Code tabanı, when → GPUI bağlamı, akorlar | L | P1 | UI-1.9 | bütün `cmd+k *` akorları çalışıyor; kapsam raporu üretiliyor |
| UI-1.11 | Kullanıcı keymap.json, çakışma denetimi, ipucu kipi, F6 bölgeleri | M | P1 | UI-1.10 | içe aktarılan VS Code dosyası çalışıyor; `keymap check` JSON veriyor |
| UI-1.12 | Komut paleti: sağlayıcılar, önekler, "Ajana iş ver", sıklık | L | P1 | UI-1.9, UI-1.20 | açılış ≤ 16 ms; 50 bin dosyada sonuç ≤ 30 ms |
| UI-1.13 | Bildirim, onay, seçim, istem, ilerleme; işletim sistemi dosya pencereleri | M | P1 | UI-1.1 | P1 özellikleri kullanıyor; zile ve AccessKit'e yansıyor |
| UI-1.14 | Ada yöneticisi: canlı/ılık/donuk, sınırlar, bütçe, bellek ölçümü | L | P1 | UI-S3.6, UI-1.16 | `chats-5` sahnesinde sınır ve bütçe aşılmıyor |
| UI-1.15 | Ada çökmesi, donması ve yeniden yükleme kurtarması | M | P1 | UI-1.14 | çökme enjekte eden sayfayla bütün durumlar geçiyor; taslak kaybolmuyor |
| UI-1.16 | Köprü v1 şeması, Rust/TS üretimi, altın testi, izin listeleri | M | P1 | UI-S1.6 | `xtask bridge --check` geçiyor; izinsiz tür reddediliyor |
| UI-1.17 | Sohbet bölmesi: yerel başlık + sohbet adası, chat.* bağdaştırıcısı | L | P1 | UI-1.14, UI-1.8 | 10'daki F-CHAT senaryoları geçiyor |
| UI-1.18 | Kabuk adası: sayfaların taşınması ve yeni tasarıma uyarlanması | L | P1 | UI-1.14, D-G | her sayfa kendi sahnesiyle açılıyor |
| UI-1.19 | Pano hizmeti: yerel düzen komutları, clip.write, dosya yapıştırma | M | P1 | UI-1.17 | P1 için IME/pano matrisi satırları üç işletim sisteminde geçiyor |
| UI-1.20 | Dondurma hizmeti (palet, bildirim, diyalog, sürükleme, geçişler) | M | P1 | UI-1.14 | yerel katmanın üstünde hiç web görünümü kalmıyor (ekran görüntüsü denetimi) |
| UI-1.21 | Bekleyenler (⌘I) ve Y/A/N/J/K/S, sohbetteki kartlarla eşli | M | P1 | UI-1.8, UI-1.17 | bir yerde verilen karar öbürünü kapatıyor (F-PERM) |
| UI-1.22 | Kullanıcı önizleme bölmesi: sistem web görünümü, ayrı depo, köprüsüz | M | P1 | UI-1.14 | çerezlerin adalardan ve ajan tarayıcısından ayrı olduğu denetlendi |
| UI-1.23 | FrameSurface öğesi: çözme, onay, dokunma eşleme, döndürme | M | P1 | UI-1.8 | 15 fps sahte akış; onaylı geri basınç; dokunma ±1 px kesire eşleniyor |
| UI-1.24 | UiControl arayüzü ve hub `ui.*` işlemleri şemada | M | P1 | UI-1.9 | işlemler hub, CLI ve MCP'ye üretiliyor; şema altın testi |
| UI-1.25 | CLI `faustian ui …`: JSON, çıkış kodları, --start, --machine | M | P1 | UI-1.24 | her komut CI'da betikle çıkış kodu denetimiyle sınanıyor |
| UI-1.26 | UiControl üstünde otomasyon sürücüsü (yalnız automation özelliği) | L | P1 | UI-1.24, UI-S1.10 | 10'daki sürücü API'si üç işletim sisteminde; yayın ikilisinde yok (grep) |
| UI-1.27 | Ada test yoklayıcısı (test.*) ve island.* sürücü çağrıları | M | P1 | UI-1.26, UI-1.16 | sohbet ve kabuk adasında query/click/type/eval çalışıyor |
| UI-1.28 | İskelet için AccessKit ve canlı bölgeler | L | P1 | UI-S2.6, UI-1.8 | görünüm başına ağaç anlık görüntüsü; VO/NVDA/Orca duman denetimi |
| UI-1.29 | i18n: Rust'ta TR/EN tabloları, adalara locale.set, sözde dil | S | P1 | UI-1.1 | sözde dil ekran görüntülerinde kesilen metin yok |
| UI-1.30 | Çoklu pencere, proje seçici, faustian-preview:// açma, tek örnek | M | P1 | UI-1.4 | ikinci açılış var olan uygulamayı öne getirip hedefi açıyor |
| UI-1.31 | Ada çağrılarını da kapsayan arayüz iş parçacığı bekçisi | S | P1 | UI-1.14 | `chats-5`'te ada işinden 16 ms'yi aşan kare yok |
| UI-1.32 | Terminal çekmecesi kabı (içerik 05'ten) | S | P1 | UI-1.8 | ⌃` açıp kapatıyor; odak sırası doğru |

## Owner decision: flexible UI (24 Dec 2026)

The owner finds the plan too rigid: the "at most 6 panes" cap, Grid/Stack/Focus only, and fixed sizes all go. This section overrides the earlier limits in this file (plan/13 "Karar: esnek arayüz").

- **Free docking.** Any panel (chat, editor, terminal, preview, Docker, Git, jobs, Pano, Computers…) can be dragged anywhere, with horizontal and vertical splits and tab groups. A panel can be torn off into a new window or onto a second monitor. The rail can sit left or right, or be hidden. The bottom drawer is movable. Grid/Stack/Focus remain as ready-made presets of this layout.
- **No fixed 6-pane cap.** The pane count is a user-settable limit in the limit registry (`ui.maxPanes`, plan/18). Live islands (`ui.liveIslands`) stay a separate limit. Hidden chats sleep, so memory stays bounded: extra islands go warm or frozen.
- **Saved layouts.** Named layouts, a per-project default layout, and one-key switching.
- **Scriptable layouts.** `faustian ui layout save/load/list/apply` and MCP tools (`list_layouts`, `apply_layout`, `save_layout`). An agent can rearrange the UI; deleting the owner's layout needs a card.
- **Customisation.** Every keybinding can be remapped. Density is compact or comfortable, font size is adjustable, and user themes load from a single tokens file.
- **Swappable surfaces.** Layouts store a stable panel id and kind (`chat`, `editor`, `docker`…), never the drawing path (web island or GPUI). A surface can later move from island to GPUI, or back, without breaking saved layouts.

