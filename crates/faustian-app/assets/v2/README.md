# v2's chat page files

Copied unchanged from Faustian v2's `extension/media` (MIT, the same project) at `main` 50d37760,
for the chat island (item 6ywhky): `md.js`, `steps.js`, `chat.js`, `shell/chat-skin.js`,
`shell/chat-clip.js`, `shared/tokens.css`, `steps.css`, `chat.css`, `shell/chat-skin.css`, in the
order v2's shell gives them to a chat frame (`fa_chat_pane::page::CHAT_JS`, `CHAT_CSS`).

`strings.json` is v2's interface strings, `{en, tr}`, each a whole table as v2's `i18n.tables()`
gives it (`extension/i18n.js` with `i18n-machines.js` and `i18n-browser.js`), exported with node
at the same commit. The page reads it as `window.STR` (`src/chat.rs` `boot_js`).

They move to v3's own design later (6ywhky); until then they are kept as they are, so a diff
against v2 shows every change.

## The shell page

Copied the same way, unchanged, at the same commit, for the shell island: `shell/states.js`,
`shell/shell.js`, `shell/clip.js`, `shell/chat-order.js`, `shell/areas/ajanlar.js`,
`shell/shell.css`, `shell/states.css`, `shell/areas/ajanlar.css`, and `tools/claude.svg` (the
logo a chat row shows). Their order is v2's (`extension/shell/window.js` `html()`). The page
runs on bridge v1 through `assets/shell/compat.js` (this crate's own, not v2's); the state the
page draws is built by the `fa-shell-pane` crate.

`icon-512.png` is v2's app icon (`assets/icon-512.png`, the same file at `main` f99859e). With no
`.app` around the binary (`cargo run`), macOS shows it in the Dock (`src/mac/identity.rs`).
`icon.icns` is the same icon in macOS's format (v2's `assets/icon.icns`, unchanged, at the same
commit); `ci/mac_preview_app.sh` puts it in the preview app's `Contents/Resources`.
