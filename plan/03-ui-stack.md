# 03 — UI stack: how v3 draws its window

> **Round 2:** [03-ui-stack-deep.md](03-ui-stack-deep.md) has the GPUI app architecture, the web-island bridge spec, embedding, accessibility, the `faustian ui` CLI and the S1–S3 / P1 task breakdown. It changes chat hosting from one shared web view to one web view per visible chat pane (measured).

## Summary

1. **Recommendation: GPUI** (Zed's Rust UI framework, Apache-2.0) draws the window, the top bar, the code editor, the terminal and the lists. It is the only GPU-native toolkit here that already ships a full code editor on macOS, Windows (x64 and arm64) and Linux.
2. **Web content stays, but only as islands.** The preview browser must be a real web engine in any stack. In the first version, chats and the shell areas also run as embedded web views, so today's HTML/CSS is reused.
3. **Runner-up: Tauri v2** (Rust core, system web views, all UI in HTML). It reuses today's shell almost as it is, but the editor surface would be web code again, and Linux (WebKitGTK) is its weak point.
4. **Reuse of today's shell UI is realistic.** `extension/media/shell/` is about 9,700 lines of plain JS and CSS with no framework and its own colour tokens. Hosting it outside VS Code is weeks of work. The host side (`extension/shell/`, about 6,100 lines on the VS Code API) must be rewritten in any case.
5. **Biggest risks of the recommendation:** screen-reader support in GPUI is not proven in practice, web views sit on top of GPUI content as native child views, and GPUI has no stability promise. Each has a check in "What to verify first".

No benchmark was run for this document. Speed statements below come from the cited sources or from how each stack works, and are marked where they are not verified.

## What the window has to draw

From today's code (read only, `/Users/denizgolbas/Projects/faustian`):

| Surface | Today | What it needs from the UI stack |
|---|---|---|
| Shell areas (Pano, Ajanlar, Projeler, İşler) and panels | One webview page, `extension/media/shell/` (`shell.js`, `areas/`, `panels/`, `pages/`), driven by `extension/shell/window.js` | Lists, cards, forms, charts in SVG. Not performance critical. |
| Top bar | Script and CSS injected into the workbench page, `build/frame/faustian-frame.js` and `.css` | A custom title bar with buttons and badges. |
| Chats | Sandboxed iframes with `srcdoc` and an opaque origin (`media/shell/areas/ajanlar.js`, lines 61–90), running `media/chat.js` and `chat.css` | Streaming Markdown, code blocks, a composer with IME, up to 6 kept alive at once. |
| Code editor and terminal (Kod) | The VS Code workbench | The hot path: text at 60–120 fps, IME, large files. See 04. |
| Preview browser | Electron `WebContentsView` laid over a card, in its own session (`build/patch-browser.js`, `build/frame/faustian-browser.js`, `extension/previewbrowser.js`). Agents read and drive pages through the editor's Playwright service (`extension/agentbrowser.js`). | A real browser engine with its own cookie store, plus a way to automate it. |
| Simulator frames | JPEG screenshots or an MJPEG stream cut into frames, shown in the preview page with a `frameShown` handshake (`docs/plans/simulators.md`, "The preview panel" and the streaming section; `extension/devices/screens.js`) | Draw about 15 images a second, map clicks back to device points. |

Two facts shape the choice:

- **A web engine is needed whatever is picked**, because the preview browser shows arbitrary sites. The question is only whether the rest of the UI also lives in it.
- **The preview browser is already an overlay.** Today the page is a native view placed over a card by coordinates. Every stack below embeds web views the same way, so that limit is not new.

## The candidates

### GPU-native frameworks

| | GPUI | Iced | Slint | egui | Xilem / Masonry / Vello | Makepad |
|---|---|---|---|---|---|---|
| Language | Rust | Rust | Own markup + Rust/C++/JS | Rust | Rust | Rust + own DSL |
| License | Apache-2.0 [1] | MIT | GPLv3, or royalty-free with attribution, or paid [6] | MIT / Apache-2.0 | Apache-2.0 | MIT / Apache-2.0 (not verified) |
| Maturity | Ships Zed on three systems. Moved to its own repo with crates.io releases on 2026-12-09 [1]. No stability promise stated. | 0.14 (Dec 2025), still pre-1.0 [7] | 1.17 (June 2026), stable API, "desktop ready" work ongoing [8] | Mature for tools and debug UIs | 0.4 (Oct 2025), layout system still changing in 2026 Q1 [10] | 1.0 in May 2025 [11] |
| Text | CoreText on macOS, DirectWrite on Windows [3] | cosmic-text | Skia or own renderer | Own simple layout | Parley | Own; 1.0 shipped with a minimal font set [11] |
| IME | Works in Zed on all three systems (Zed is used daily for CJK input; not tested here) | Partial; small fixes in 0.14, no full widget API [7] | Supported on desktop (not verified for 1.17) | Open IME bugs [9] | Not confirmed [10] | Desktop only, with known gaps [11] |
| Screen readers | AccessKit is described in GPUI docs seen through forks; one fork's source says Zed sets no accessibility data on its elements. **Unproven.** [4] | Not built in upstream [7] | AccessKit through the winit backend [8] | AccessKit, on by default in eframe [9] | AccessKit, tested in CI [10] | Not done at 1.0 [11] |
| Web view | `gpui-wry` / gpui-component: experimental, native child view on top of the window, macOS and Windows confirmed, Linux not confirmed [5] | None built in | Servo integration, experimental [8] | None | None | None |
| Windows arm64 | Yes, Zed ships it [2] | Builds (wgpu) | Yes | Yes | Builds | Not verified |
| Proven on a code editor | **Yes (Zed)** | No | No | No | No | Makepad Studio only |

Reading of the table:

- **GPUI** is the only one where the hardest part of this product, a fast code editor with IME on three systems, is known to work. Windows uses DirectX 11 and DirectWrite [3]; arm64 Windows builds exist since Zed 0.211.4 [2].
- **Slint** has the best accessibility and stability story of the group, but its free license for closed apps requires showing a Slint attribution, and its text editing widgets are far from a code editor.
- **Iced, Xilem and Makepad** each miss at least one of: screen readers, IME, a stable API. Choosing one means building the missing part ourselves.
- **egui** redraws everything each frame and has basic text layout. Good for a debug overlay, wrong for a product UI in Turkish and CJK.

### Platform-native (AppKit/SwiftUI + WinUI 3 + GTK 4)

- Best text, IME, accessibility and system look on each system, and the system web view embeds as a normal child view.
- It is **three user interfaces** in three languages (Swift, C#/C++, C/Rust), each with its own editor component. For a small team this triples the UI cost and the three will drift apart.
- Not recommended. It stays useful in small doses: GPUI and Tauri both let us call native APIs for menus, file dialogs and notifications.

### Web view hybrids

| | Tauri v2 | Electron (baseline, what v2 runs on) |
|---|---|---|
| Engine | System: WKWebView, WebView2, WebKitGTK | Bundled Chromium, the same on all systems |
| Core language | Rust | Node.js (native modules possible) |
| Text, IME, accessibility | The browser engine's: complete on all three systems | The same, and identical everywhere |
| Several web views in one window | Works, but still behind the `unstable` feature flag [12] | `WebContentsView`, stable since Electron 30 [14] |
| Linux | WebKitGTK has repeated rendering failures with NVIDIA and, in 2.52, with some AMD setups; Tauri documents workarounds [13] | No such issue |
| Browser automation for agents | No shared protocol: WebView2 has DevTools Protocol, WKWebView and WebKitGTK do not | DevTools Protocol and Playwright everywhere (used today) |
| Size and memory | Small download; memory is still one web process per view | About 100 MB or more per app; highest memory |
| License | MIT / Apache-2.0 | MIT |
| Store and arm64 | arm64 builds exist; MSIX is not produced by Tauri's own bundler (not verified, see open questions) | Proven: today's MSIX for x64 and arm64 is built in `build/windows` |

Leaving VS Code does not by itself mean leaving Electron. An Electron window with our own UI and a Rust core is the lowest-risk path and the slowest result. It does not meet the goal of "the fastest", because the editor would again be a web editor (Monaco or CodeMirror) and every keystroke crosses a process boundary to reach the core.

### Flutter and Compose Multiplatform

- **Flutter desktop:** good rendering and accessibility. There is no first-party desktop web view; community plugins exist, and on Windows and Linux Flutter widgets cannot draw above the web view [15]. Stewardship of Flutter desktop moved to Canonical in May 2026 [15]. The UI would be in Dart and the core in another language, joined by FFI. No known code editor of this class is built on it.
- **Compose Multiplatform desktop:** runs on the JVM, so slower start and more memory than Rust. Screen readers work on macOS, need the Java Access Bridge on Windows, and are not supported on Linux [16]. Web view means bundling Chromium through JCEF.
- Neither is recommended: both add a second runtime and neither helps with the editor.

## How the candidates score on the required points

Scale: ● good, ◐ partial or with work, ○ weak or missing. "?" means not verified.

| | GPUI + web islands | Tauri v2 | Electron | Slint | Flutter | Native ×3 |
|---|---|---|---|---|---|---|
| Text quality | ● | ● | ● | ◐ | ● | ● |
| Text speed in a large editor | ● | ◐ | ◐ | ? | ? | ● |
| IME | ● | ● | ● | ◐ | ● | ● |
| Screen readers | ? | ● | ● | ● | ● | ● |
| HiDPI and mixed-DPI screens | ● | ● | ● | ● | ● | ● |
| Theming | ● (our tokens in Rust) | ● (CSS tokens as today) | ● | ● | ● | ◐ (three systems) |
| Web view embedding | ◐ (overlay, experimental crate) | ◐ (unstable flag) | ● | ○ | ◐ | ● |
| Simulator frames | ● (GPU texture) | ◐ (as today) | ◐ (as today) | ● | ● | ● |
| License for a closed or open product | ● | ● | ● | ◐ | ● | ● |
| Maturity | ◐ | ● | ● | ● | ● | ● |
| Windows Store and arm64 | ◐ (arm64 yes, Store to prove) | ◐ | ● | ◐ | ● | ● |
| Reuse of today's shell HTML | ◐ (inside islands) | ● | ● | ○ | ○ | ○ |
| Fits "the fastest" goal | ● | ◐ | ○ | ◐ | ◐ | ● |

## Recommendation: GPUI, with web views as islands

**What is native (GPUI) from the first version:**

- The window, the top bar (today `build/frame/`, about 1,200 lines), tabs and splits.
- The code editor and terminal (see 04 and 05).
- The frame around a simulator: frames are decoded to a texture and drawn directly, which removes today's encode, message and `<img>` decode steps. Clicks map to device fractions as today.

**What is a web view in the first version:**

- The preview browser. This stays a web view for good.
- The shell areas and panels (`media/shell/`), reused, as one web view that fills the area below the top bar.
- Chats (`media/chat.js`), either inside that same page in their sandboxed iframes as today, or one web view each.

**What moves to native later, one piece at a time:** chats first (they are open all day and stream text), then Pano, Ajanlar, Projeler, İşler. Each move is optional; the product works without it.

**Why this and not all-web:** the editor and terminal are where speed is felt, and with GPUI they are drawn by the same process that holds the text buffer, with no web engine and no message passing between them. The parts kept in web views are forms and lists, where a web view is fast enough.

**Why this and not all-native on day one:** rewriting 9,700 lines of shell UI plus the chat view in Rust before anything ships would add months with no visible gain.

### Known costs and limits

- **Overlay rule.** A web view is a native child view drawn above GPUI content [5]. Nothing native can be drawn over it. So menus and panels that must appear over a web area are drawn inside that web page (as the shell's panels are today), or the web view is hidden while a native popup is open.
- **Accessibility is the main unknown.** Web islands get the engine's full screen-reader support. The native parts depend on GPUI's AccessKit work, which is described in documentation but not confirmed in a shipped Zed [4].
- **No stability promise.** GPUI's move to its own repository came with governance ("Zed maintains GPUI's core and keeps merge rights") but no versioning promise [1]. Plan to pin a version and update on our schedule.
- **Preview browser engine.** With system web views, pages render with WebKit on macOS and Linux and with Chromium on Windows, and there is no common automation protocol. The agent tools (`extension/agentbrowser.js`: read page, click, type, screenshot) would be rebuilt on script injection and native snapshot calls. The alternative is bundling Chromium (CEF) for the preview only, which keeps Playwright-style automation and identical rendering and adds roughly 100 MB or more to the download (size not measured). See open question 2.
- **Linux web views.** A system web view on Linux is WebKitGTK, with the failures listed for Tauri [13]. In this design that affects only the islands, not the editor.

## Runner-up: Tauri v2

Pick this if the checks below fail for GPUI, or if the owner decides that a native editor is not worth its cost.

- The whole UI is HTML. Today's shell moves over with the least change, and the Rust core is the same as in the recommendation.
- The editor is a web editor in a web view. This is faster to build and slower to run, and it is the same class of editor that v2 has now.
- Risks: several web views per window is still an unstable API [12]; Linux rendering depends on WebKitGTK [13]; the three engines differ, so every screen is tested three times.
- If the engine differences prove too costly, Electron with a Rust core is the fallback behind this one. It gives up the size and speed goals and keeps everything else.

## Can today's shell UI be reused for a first version?

**Yes, in the recommendation and in the runner-up.** What makes it cheap:

- No framework and no build step: plain DOM code (`el(...)`, `svg(...)` helpers in `media/shell/shell.js`).
- Colours come from the product's own tokens (`--bg*`, `--tx*`, `--ember`, `--line`; `media/shared/tokens.css`), not from `--vscode-*` variables. A search of `media/shell/` finds none.
- The page reaches the host only through `acquireVsCodeApi().postMessage`, in three files (`shell.js`, `kod/head.js`, `kod/dock.js`), with about 27 message types. The code already replaces this function with a small shim for chat iframes (`areas/ajanlar.js`, line 67), so the same trick works for a new host.

What has to change:

| Item | Where today | Work |
|---|---|---|
| Message bridge | `acquireVsCodeApi()` | Shim over the web view's own message channel. Small. |
| Asset addresses and content security policy | `asWebviewUri`, `cspSource` in `extension/shell/window.js` (lines 393–421) | Serve files from a custom scheme; rewrite the policy. Small. |
| Theme classes | `body.vscode-dark`, `vscode-high-contrast` in `shell.css` | Set the same classes from the new host, or rename. Small. |
| Top bar link | `window.top.postMessage` to `vscode-file://vscode-app` (`shell.js`) | Removed: the top bar becomes native and talks to the core directly. Small. |
| Kod area parts | `media/shell/kod/` (dock, head) | Dropped or redrawn natively, since Kod is the native editor. |
| Chat iframes | `srcdoc` iframes with an opaque origin | Work unchanged in any web engine. Check `srcdoc` plus nonce behaviour in WKWebView and WebKitGTK. |
| Host side | `extension/shell/*.js`, about 6,100 lines on the VS Code API | **Rewritten in the core language.** This is the real cost and it is the same for every stack. |

Estimates (not measured, to be corrected by a spike):

- Hosting the existing shell pages in a web view under a new host: **2–4 weeks** for one person, without the host-side rewrite.
- Rewriting the host side that feeds those pages: belongs to the core plan (01, 05), on the order of **1–2 months**.
- A later native rewrite of the shell areas and chat in GPUI: roughly **3–5 person-months**, spread out, optional.

In Slint, Flutter, Compose or the three native toolkits, none of the HTML is reusable except inside a web view, which brings back the same island design.

## What to verify first (spikes, before any commitment)

1. **Screen readers in GPUI.** Build a window with a list, a button and a text field; test with VoiceOver, Narrator and NVDA, and Orca. If the native parts are silent, decide whether shipping the editor without screen-reader support for a first version is acceptable.
2. **Web view island on all three systems.** One GPUI window with a web view below a native top bar: resize, focus moving in and out with the keyboard, IME in the web view, mixed-DPI screens, Linux on X11 and Wayland.
3. **Six chat frames.** Load today's chat page in the island with six kept frames; measure memory and first paint against v2.
4. **Simulator frames.** Draw a 15 fps JPEG stream as a GPUI image; measure CPU against today's preview page.
5. **Windows Store.** Package a GPUI hello-world as MSIX for x64 and arm64 and pass Store validation. Include the web view (WebView2) dependency.
6. **Turkish and CJK input** in a GPUI text field and in the web island on all three systems.

Keep spike code in `/tmp/v3-bench/03-ui-stack/` and add the numbers to this file.

## Open questions for the owner

1. Is screen-reader support in the native parts (editor, terminal, top bar) required for the first v3 release, or can it follow? This is the one point that could move the choice to the runner-up.
2. Preview browser: system web views (small, three different engines, automation rebuilt) or bundled Chromium (about 100 MB more, the same everywhere, automation as today)?
3. Is a larger download acceptable at all? Today's Electron build is already large; the recommendation can be much smaller only if Chromium is not bundled.
4. Should chats be native in the first version (more work, best feel) or stay as web views first (the plan above)?
5. Does v3 stay source-available under the same license as v2? All recommended parts are MIT or Apache-2.0, so either answer works; Slint would not fit a closed build without attribution.
6. Which Linux setups must work on day one (X11, Wayland, NVIDIA)? This decides how much the WebKitGTK risk matters.
7. Is the Windows Store a requirement for the first v3 release, or can Windows start with a direct download?

## Sources

1. GPUI in its own repository, Apache-2.0, governance (2026-12-09): https://zed.dev/blog/gpui-own-repository · https://github.com/zed-industries/gpui · https://phoronix.com/news/Zed-Splits-Out-GPUI
2. Zed Windows arm64 builds (0.211.4 release notes): https://zed.dev/releases/stable/0.211.4
3. Zed on Windows, DirectX 11 and DirectWrite (2025-10-15, 2025-08-19): https://zed.dev/blog/zed-for-windows-is-here · https://zed.dev/blog/windows-progress-report · https://www.theregister.com/2025/08/22/everything_is_different_on_windows/
4. GPUI accessibility as described in fork sources and docs (secondary, conflicting): https://docs.rs/crate/open-gpui/0.1.0/source/src/window/a11y.rs · https://docs.rs/crate/rgpui/0.2.2/source/src/_accessibility.rs · AccessKit: https://github.com/AccessKit/accesskit
5. Web view in GPUI: https://docs.rs/crate/gpui-wry/0.5.0/source/README.md · https://longbridge.github.io/gpui-component/docs/components/webview
6. Slint licenses: https://raw.githubusercontent.com/slint-ui/slint/HEAD/LICENSE.md · https://slint.dev/agreements/slint-royalty-free-license.pdf
7. Iced 0.14: https://github.com/iced-rs/iced/releases · https://docs.rs/crate/iced/0.14.0
8. Slint 1.17, desktop readiness, Servo web view: https://slint.dev/blog/slint-1.17-released · https://www.slint.dev/blog/making-slint-desktop-ready · https://slint.dev/blog/servo-with-slint-update
9. egui accessibility and IME issues: https://raw.githubusercontent.com/emilk/egui/main/docs/accessibility.md · https://github.com/emilk/egui/issues
10. Xilem, Masonry, Vello status: https://linebender.org/blog/tmil-22/ · https://linebender.org/blog/tmil-25/
11. Makepad 1.0 discussion (secondary): https://github.com/makepad/makepad/ · https://axebps-redlib.hf.space/r/rust/comments/1kllldg/makepad_10_rust_ui_framework
12. Tauri v2 multi-webview behind `unstable`: https://v2.tauri.app/reference/javascript/api/namespacewebview/ · https://v2.tauri.app/blog/tauri-2-0-0-beta/
13. Tauri Linux graphics issues and WebKitGTK bugs: https://v2.tauri.app/develop/debug/linux-graphics/ · https://bugs.webkit.org/show_bug.cgi?id=261874 · https://bugs.webkit.org/show_bug.cgi?id=280210
14. Electron `WebContentsView`: https://electronjs.org/blog/migrate-to-webcontentsview
15. Flutter desktop: https://docs.flutter.dev/desktop.html · https://pub.dev/documentation/webview_win_floating/latest/ · https://www.omgubuntu.co.uk/2026/05/flutter-desktop-canonical-maintained
16. Compose Multiplatform desktop accessibility: https://kotlinlang.org/docs/multiplatform/compose-desktop-accessibility.html

Licenses given without a source number (Iced, egui, Xilem, Tauri, Electron) are from the projects' repositories as generally known and were not re-read for this document; check each `LICENSE` file before a final decision.

## Owner decision: flexible UI (24 Dec 2026)

The owner finds the plan too rigid: the "at most 6 panes" cap, Grid/Stack/Focus only, and fixed sizes all go. This section overrides the earlier limits in this file (plan/13 "Karar: esnek arayüz").

- **Free docking.** Any panel (chat, editor, terminal, preview, Docker, Git, jobs, Pano, Computers…) can be dragged anywhere, with horizontal and vertical splits and tab groups. A panel can be torn off into a new window or onto a second monitor. The rail can sit left or right, or be hidden. The bottom drawer is movable. Grid/Stack/Focus remain as ready-made presets of this layout.
- **No fixed 6-pane cap.** The pane count is a user-settable limit in the limit registry (`ui.maxPanes`, plan/18). Live islands (`ui.liveIslands`) stay a separate limit. Hidden chats sleep, so memory stays bounded: extra islands go warm or frozen.
- **Saved layouts.** Named layouts, a per-project default layout, and one-key switching.
- **Scriptable layouts.** `faustian ui layout save/load/list/apply` and MCP tools (`list_layouts`, `apply_layout`, `save_layout`). An agent can rearrange the UI; deleting the owner's layout needs a card.
- **Customisation.** Every keybinding can be remapped. Density is compact or comfortable, font size is adjustable, and user themes load from a single tokens file.
- **Swappable surfaces.** Layouts store a stable panel id and kind (`chat`, `editor`, `docker`…), never the drawing path (web island or GPUI). A surface can later move from island to GPUI, or back, without breaking saved layouts.

