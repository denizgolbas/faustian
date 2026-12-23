# 06 · Extensions and plugins

## Summary and recommendation

1. Leaving VS Code also means leaving its extension marketplace. That costs less than it sounds. Faustian v2 uses almost no third-party extensions, and the extensions that matter most (C/C++, Pylance, Remote-SSH, C# Dev Kit) are licensed for Microsoft products only, so v2 users already cannot use them.
2. **v3.0 ships no third-party plugin system.** Language support is built in: an LSP client, a DAP client, tree-sitter grammars, and a managed registry of language servers. Agents get their extension point through MCP, as they do today.
3. **v3.0 ships migration tools.** It imports VS Code, Cursor, VSCodium and Windsurf settings and keybindings, and has VS Code and Cursor base keymaps. It imports VS Code color themes, either from a JSON file or by pulling only the theme and grammar *data* out of an Open VSX `.vsix`, with no code run. It reads the list of installed extensions and reports which of them v3 covers natively.
4. **v3.1 or later adds a WASM plugin system**, close to Zed's design: Wasmtime, the WIT component model, and capabilities the user grants. The first plugins are languages, themes, commands and MCP servers. Sandboxed web panels come later, reusing the v2 iframe model.
5. **No VS Code extension compatibility layer, now or later.** It would take a Node extension host plus a reimplementation of about 1.146 API versions' worth of surface. Theia needs a whole foundation-backed team for that. The most valuable Microsoft extensions are legally barred anyway, and Open VSX has had repeated malware incidents.

---

## 1. What v2 actually depends on (from the code)

- **Packaging.** `build/build.sh` (lines 36–41) copies `extension/` into VSCodium's built-in extensions folder. `build/patch-product.js` rebrands `product.json` and leaves `extensionsGallery` as VSCodium ships it, so users install from **Open VSX**. `docs/plans/docker.md:44` confirms this.
- **What the extension contributes.** `extension/package.json` contributes 123 commands, 4 keybindings and two themes. Each theme (`extension/themes/faustian-dark.json`) has 331 `colors`, 28 `tokenColors` rules and a `semanticTokenColors` block. The extension also adds custom editors for PDF and for xlsx/xlsm/csv/tsv (`faustian.pdf`, `faustian.table`), plus views, walkthroughs and `configurationDefaults` (fonts, smooth scrolling, the pill tab style). Its `engines.vscode` is `^1.90.0`, and there are no `extensionDependencies`.
- **Use of other extensions.**
  - `extension/shell/kod.js:628` uses the built-in `vscode.git` extension API (`toGitUri`) to show diffs against the branch base.
  - `extension/dockerui.js:537` offers Container Tools and Docker DX from Open VSX on request. It installs nothing on its own.
- **Use of workbench commands.** Only built-in ones: `vscode.open`, `vscode.diff`, `vscode.openWith`, `revealFileInOS`, `markdown.showPreview`, `git.openChange`, `files.openTimeline` and `workbench.*`.
- **What v3 must keep.** Faustian's own features are not plugins and will be native in v3: git, Docker, PDF/table viewers, preview and simulators. The third-party ecosystem that v2 users lose is whatever *they* installed themselves from Open VSX. In practice that is mostly language support, themes, keymaps (Vim) and a few tools such as GitLens, Prettier/ESLint and Docker DX.

## 2. How others handle it

| Project | Model | VS Code extensions? | Notes |
|---|---|---|---|
| **Zed** | Rust → Wasm components (`wasm32-wasip2`) in Wasmtime with versioned WIT interfaces. The extension *returns a command* to launch an LSP server; Zed spawns it. | No: "doesn't directly support VS Code extensions" | About 1,600 extensions (count of `extensions.toml`, 2026-12-23). Surfaces: languages, grammars, themes, icon themes, snippets, debuggers, MCP servers. Slash-command extensions were removed and agent-server extensions deprecated for the ACP Registry. No custom UI yet. Capabilities (`process:exec`, `download_file`, `npm:install`) can be narrowed by the user. |
| **Lapce** | WASI "volts" | No | The editor is active (v0.4.6, Jan 2026), but `lapce-volts` was last pushed in Oct 2024. The plugin ecosystem stalled. |
| **Helix** | None in a release; a Steel (Scheme) PR is still open after years | No | Shows how long a plugin system takes when the core team is small. |
| **Eclipse Theia** | Reimplements the VS Code API in a Node plugin host (`@theia/plugin-ext-vscode`) | Yes, targets API 1.146.0 (master) | Some APIs are stubs, so "installs" does not mean "works". Tracked by a daily interface comparator. Needs a multi-company Eclipse working group. |
| **Eclipse Che** | Dropped Theia for **che-code**, a Code-OSS fork | Yes, via VS Code itself | Telling: even Eclipse chose to embed real VS Code rather than keep chasing the API. |
| **JetBrains Fleet** | Own plugin API | No | Discontinued in Dec 2025. A new editor can't count on growing its own ecosystem. |
| **Cursor / Windsurf** | They *are* VS Code forks | Yes, through Open VSX | Both offer one-click import of VS Code settings, keybindings and extensions. Cursor's import overwrites settings with no undo. |

Sources:
- https://zed.dev/blog/zed-decoded-extensions
- https://zed.dev/docs/extensions/developing-extensions.html
- https://github.com/zed-industries/zed/blob/main/docs/src/extensions/capabilities.md
- https://github.com/zed-industries/zed/blob/main/docs/src/extensions/agent-servers.md
- https://zed.dev/compare/vscode
- https://github.com/zed-industries/extensions/blob/main/extensions.toml
- https://github.com/lapce/lapce/releases
- https://github.com/lapce/lapce-volts
- https://github.com/helix-editor/helix/pull/8675
- https://github.com/eclipse-theia/theia/blob/master/dev-packages/application-package/src/api.ts
- https://theia-ide.org/docs/user_install_vscode_extensions/
- https://eclipse-theia.github.io/vscode-theia-comparator/status.html
- https://github.com/che-incubator/che-code
- https://blog.jetbrains.com/fleet/2025/12/the-future-of-fleet/
- https://cursor.com/docs/configuration/migrations/vscode
- https://forum.cursor.com/t/how-to-undo-import-vs-code-extensions-and-settings/175066
- https://docs.windsurf.com/windsurf/getting-started

## 3. Legal and supply-chain facts

- **Microsoft Marketplace Terms.** Offerings "are intended for use only with In-Scope Products and Services". You may not "install, reverse-engineer, import or use Marketplace Offerings in products and services except for the In-Scope Products" (Visual Studio, VS Code, Codespaces, Azure DevOps and successors). → **v3 must never download from marketplace.visualstudio.com.** v2 already doesn't. Source: https://www.nuget.org/policies/Terms. The wording was assembled from fragments, so check it against the live page before quoting it outside this plan.
- **Per-extension licenses.**
  - **cpptools:** the binaries may be used "only with Microsoft Visual Studio, … Visual Studio Code … and successor Microsoft products". A runtime check has blocked Cursor and VSCodium since April 2025.
    - https://github.com/microsoft/vscode-cpptools/blob/main/RuntimeLicenses/cpptools-LICENSE.txt
    - https://www.theregister.com/2025/04/24/microsoft_vs_code_subtracts_cc_extension/
  - **Pylance:** "can only be used on official Microsoft builds of Visual Studio Code". https://github.com/microsoft/pylance-release/blob/main/FAQ.md
  - **C# Dev Kit:** same restriction. https://marketplace.visualstudio.com/items/ms-dotnettools.csdevkit/license
  - Remote-SSH and Live Share follow the same proprietary pattern (license text not fetched).
  - **Consequence:** even a perfect compatibility layer would not give users these extensions. Their open replacements are plain LSP/DAP servers that v3 can run directly: clangd, Pyright/basedpyright, Roslyn LSP or csharp-ls, and netcoredbg.
- **Open VSX.**
  - Scale: more than 10,000 extensions from 6,500+ publishers and 300M+ downloads a month as of March 2026, with support from AWS and Cursor. https://newsroom.eclipse.org/node/43620
  - Not available there (API returned 404 on 2026-12-23): cpptools, Pylance, Remote-SSH, Live Share, C# Dev Kit. `ms-python.python` is there.
  - Security: in 2025, publishing tokens leaked and "GlassWorm" pushed malicious extensions. Eclipse revoked tokens, shortened their lifetimes and added scanning at publish time, then closed the incident on 2025-10-21. A new trojanized batch appeared on 2026-01-30. Rate limiting is being rolled out.
    - https://blogs.eclipse.org/post/mikaël-barbero/open-vsx-security-update-october-2025
    - https://socket.dev/blog/glassworm-loader-hits-open-vsx-via-suspected-developer-account-compromise
    - https://blogs.eclipse.org/node/8762
  - **Consequence:** running arbitrary Open VSX JavaScript inside an editor that holds agent credentials, tunnels and handshake keys (v2 `extension/remote/`) is a real risk. Pulling *data* (theme JSON, grammar JSON) out of a `.vsix` without running any code is low-risk. Doing so is allowed by Open VSX's terms; each extension's own license applies, and most themes are MIT.

## 4. What v3 offers instead

### 4.1 Language support (v3.0, built in)
- **Syntax.**
  - Tree-sitter grammars and highlight/indent/fold queries. About 30 popular languages ship in the app.
  - Other grammars download on demand as Wasm-compiled grammars (Zed's approach, so no native compiler is needed on the user's machine).
  - The pool is large: nvim-treesitter lists about 340 languages (https://github.com/nvim-treesitter/nvim-treesitter).
- **TextMate fallback** for languages that have no tree-sitter grammar. syntect (Rust) is "mostly complete", but it is in maintenance mode and its loading of VS Code's JSON grammars is unverified (https://github.com/trishume/syntect). Decide in 04-editor-core.md. I recommend tree-sitter first, with TextMate only as a fallback.
- **Semantics.**
  - **LSP client:** diagnostics, completion, hover, go-to, rename, code actions, formatting, inlay hints and semantic tokens.
  - **DAP client** for debugging.
- **Server registry.** A curated manifest (a TOML in the repo) says, for each language, which server to use, how to fetch it (GitHub release, npm, pip, `go install` or system PATH) and its default settings. This is what Zed, Neovim's Mason and Helix's `languages.toml` do. Users can override any entry in settings.
- **Formatters and linters** go through LSP (e.g. Biome, Ruff, eslint-lsp) or a plain "run this command on save" setting.
- **Agents as the escape hatch.** For anything niche, an agent in a tab can install and configure a language server. Faustian's users already have agents, and that makes up for a lot of missing ecosystem.

### 4.2 Themes (v3.0)
- **Native theme format:** UI color tokens plus syntax colors keyed by tree-sitter capture names. Faustian Dark and Light are ported from `extension/themes/*.json`.
- **VS Code theme import:**
  - `colors` maps to v3 UI tokens through a table covering roughly the 100 keys that matter (editor.*, sideBar.*, tab.*, terminal.ansi*, and so on).
  - `tokenColors` TextMate scopes map to tree-sitter captures, much as Zed's `theme_importer` does (`crates/theme_importer/src/vscode/syntax.rs`). The mapping is lossy, so the import shows a preview and lets the user adjust it.
  - `semanticTokenColors` maps to LSP semantic token types.
- **Sources for import:** a local JSON file, an installed VS Code or Cursor extension folder, or an Open VSX `.vsix`. For the `.vsix`, unzip it, read `package.json → contributes.themes`, and run no code.
- **Icon themes:** ship one. Import of VS Code file-icon themes (Seti/Material, which are font or SVG maps) can come later.

### 4.3 Keymaps and settings (v3.0: the switching path)
- **Base keymaps:** VS Code (the default, which v2 users already know), Cursor, JetBrains and Sublime. Vim mode is a separate question for 04-editor-core.md, and v2 users will ask for it.
- **Import wizard on first launch**, also available from the command palette. It finds these on disk:
  - VS Code, VS Code Insiders, VSCodium, Cursor and Windsurf user dirs: `settings.json`, `keybindings.json`, profiles and snippets.
  - **Faustian v2's own** data folder (`.faustian-editor`, from `build/patch-product.js`). This is the most important source, because v2 users also have accounts, chats and projects; 05-agents-terminal-hub.md covers that part.
- **The wizard does four things:**
  1. Maps known settings keys such as `editor.fontSize`, `files.exclude`, `editor.formatOnSave`, `[lang]` overrides and `terminal.*`.
  2. Translates `keybindings.json` command IDs to v3 actions through a mapping table, including `when` clauses it can understand.
  3. Imports snippets, since the VS Code snippet JSON format is simple and should be supported natively.
  4. Reads the extension list and prints a **report**: "covered natively", "replaced by language server X (install?)", "theme imported", "not available, here is why".
- **Non-destructive by default.** It writes a new v3 settings file, keeps a backup, and can be run again. This fixes Cursor's no-undo complaint.

### 4.4 Agents and MCP (v3.0)
- Agents are extended through MCP servers and the agents' own skill and plugin systems. Faustian already runs its own MCP server (`extension/mcp-server/`, `extension/link/`).
- v3 should let users add MCP servers once and share them across agents. That is the plugin surface Faustian users care about most, and it needs no new API from us.

### 4.5 Plugin system (v3.1+)
Recommended design:

- **Runtime:** WebAssembly components on Wasmtime, with WIT-defined, versioned host APIs. This fits a Rust core; if 02-language.md picks something else, Extism (https://github.com/extism/extism, v1.42 Dec 2026) is a cross-language alternative.
  - Why WASM rather than Lua or JS: plugins can be written in any language, they are sandboxed by default, one binary serves every OS and arch (which matters for macOS, Windows MSIX and Linux snap), and APIs can be versioned.
  - Lua is easy to script but has no real sandbox once FFI or io is exposed.
  - A JS sandbox (QuickJS or V8 isolates) is attractive to web developers but adds a second runtime and a large attack surface.
- **Manifest first:** a TOML manifest declares commands, languages, grammars, themes, snippets, keymaps, LSP/DAP adapters and MCP servers. Code runs only where it is needed, as in Zed.
- **Capabilities:** process exec, network (by host), file read/write (workspace only), access to agent sessions, and UI panels. Each is shown at install and can be revoked. **Plugins never get account tokens or hub keys.**
- **UI panels (v3.2+):** sandboxed HTML panels that talk over a message API, like v2 webviews and iframes (`extension/shell/`, `media/shell/`). This is the one place where v3 can do more than Zed today.
- **Distribution:** a Git-repo registry (like `zed-industries/extensions`). CI builds plugins from source, and releases are signed and reviewed. No direct uploads, which is the main lesson from GlassWorm.
- **Dogfooding:** move Faustian's own optional parts (Docker, simulators, jobs) onto the plugin API where it fits, so the API is proven before outsiders depend on it.

### 4.6 VS Code extension compatibility layer: rejected
- **Cost.** It needs a bundled Node runtime and a reimplementation of the `vscode` API (workspace, languages, webviews, SCM, tasks, debug, tests, notebooks, auth). Theia, after years of a funded multi-company team, still has stubbed APIs, and Che moved back to real Code-OSS.
- **Value.** The extensions people miss most can't be used legally. Most of the value of the rest comes from LSP, DAP, TextMate and theme data, which v3 consumes directly.
- **Risk.** It brings in unsandboxed Node code from a registry that has had malware twice in about 15 months.
- **Narrow exception worth keeping:** consume extension *data* from `.vsix` packages (themes, TextMate grammars, snippets, language-configuration.json). Never run extension *code*.

## 5. Scope by release

| Release | In scope |
|---|---|
| **v3.0** | LSP + DAP clients; tree-sitter with about 30 bundled grammars plus a download registry; language-server registry; Faustian Dark/Light; VS Code theme import (JSON / folder / `.vsix` data); base keymaps (VS Code, Cursor, JetBrains); settings, keybindings and snippets import from VS Code, Cursor, VSCodium, Windsurf and Faustian v2, with an extension coverage report; shared MCP server config for agents. |
| **v3.1** | WASM plugin API v0: manifest contributions, commands, LSP/DAP adapters, MCP servers, capabilities; Git-based registry with CI builds. TextMate grammar fallback. |
| **v3.2** | Sandboxed web panels for plugins; icon-theme import; Faustian's optional modules moved onto the plugin API. |
| **Later / never** | VS Code extension host: never. Lua or JS scripting: only if users ask for it, and then as a WASM guest (e.g. QuickJS compiled to WASM) so there is still one sandbox. |

## 6. Risks
- **Language-quality gap on day one** for people who relied on the Microsoft Python, C++ or C# extensions. Mitigation: well-tuned defaults for basedpyright, clangd and Roslyn LSP, tested in CI against sample repos.
- **Lossy theme mapping** may make imported themes look "off". Mitigation: a preview and manual overrides; build the scope→capture table from Zed's (Apache/GPL; check its license before copying, otherwise re-derive it).
- **Cost of keeping the plugin API stable.** Versioned WIT worlds, as Zed does, keep old plugins loading.
- **Expectations.** Users coming from Cursor expect "my extensions". Show the coverage report from the first launch.

## 7. Open questions for the owner
1. Is a v3.0 without third-party plugins acceptable, with agents plus MCP as the extension story at launch?
2. Vim mode in v3.0? (Coordinate with 04-editor-core.md.)
3. Should the `.vsix` data import fetch from Open VSX inside the app, or only accept files and folders the user already has? Fetching is convenient but adds a network dependency and a supply-chain surface.
4. Plugin registry: run our own Git-based registry, or wait until there is demand?
5. Should Faustian v2 users get an automatic one-time migration (settings, keybindings, themes, accounts) on first launch of v3?
6. Which languages count as "tier 1" with bundled grammars and tested server defaults? Proposed: TS/JS, Python, Rust, Go, Swift, Kotlin, Java, C/C++, C#, Ruby, PHP, HTML/CSS, JSON/YAML/TOML, Markdown, Shell, SQL, Dockerfile.
7. Should plugin UI panels reuse the v2 webview message protocol so the existing `media/shell` pages can be ported as-is?
