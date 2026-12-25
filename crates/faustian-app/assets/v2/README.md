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
