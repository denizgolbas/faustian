# v2's chat page files

Copied from Faustian v2's `extension/media` (MIT, the same project) at `main` 50d37760,
for the chat island (item 6ywhky): `md.js`, `steps.js`, `chat.js`, `shell/chat-skin.js`,
`shell/chat-clip.js`, `shared/tokens.css`, `steps.css`, `chat.css`, `shell/chat-skin.css`, in the
order v2's shell gives them to a chat frame (`fa_chat_pane::page::CHAT_JS`, `CHAT_CSS`).

`strings.json` is v2's interface strings, `{en, tr}`, each a whole table as v2's `i18n.tables()`
gives it (`extension/i18n.js` with `i18n-machines.js` and `i18n-browser.js`), exported with node
at the same commit. The page reads it as `window.STR` (`src/chat.rs` `boot_js`).

They move to v3's own design later (6ywhky). Until then they change only as "Changed here"
below lists, so a diff against v2 shows nothing else.

## The shell page

Copied the same way, at the same commit, for the shell island: `shell/states.js`,
`shell/shell.js`, `shell/clip.js`, `shell/chat-order.js`, `shell/areas/ajanlar.js`,
`shell/shell.css`, `shell/states.css`, `shell/areas/ajanlar.css`, and `tools/claude.svg` (the
logo a chat row shows). Their order is v2's (`extension/shell/window.js` `html()`). The page
runs on bridge v1 through `assets/shell/compat.js` (this crate's own, not v2's); the state the
page draws is built by the `fa-shell-pane` crate.

`icon-512.png` is v2's app icon (`assets/icon-512.png`, the same file at `main` f99859e). With no
`.app` around the binary (`cargo run`), macOS shows it in the Dock (`src/mac/identity.rs`).
`icon.icns` is the same icon in macOS's format (v2's `assets/icon.icns`, unchanged, at the same
commit); `ci/mac_preview_app.sh` puts it in the preview app's `Contents/Resources`.

## Changed here (Burada değişenler)

The copies are v3's and may be changed, but only for what v3's own files (`assets/shell/compat.js`,
`app.css`, `a11y.js`, …) cannot do, and as little as it takes (plan/13, 26 December). Each change
is listed here: the file, what, the PR. If the files are copied from v2 again, apply this list
again. v2 itself (`main`) is not touched.

- `shell/areas/ajanlar.js`, `inboxItem`: a chat whose agent never started (the hub's outcome
  `not_started`) gets its own line, the red dot and `outcomeText` ("Başlamadı · giriş gerekli"),
  with no "Devam et"; before it, such a chat fell through to "Hata". #444
- `shell/shell.js`: `OUTCOME_TAG.not_started` (`['err', 'BAŞLAMADI']`), the card's tag for it;
  `isBusy` counts `not_started` like `limit`. #444
- `shell/areas/ajanlar.js`, `openNew` and the dialog's "Ekip" row: the switch is off when the
  dialog opens (`nw.team` false; v2 had it on), and its line says what it gives: "Açıkken bu ajan ekipteki bütün ajanlarla sormadan, aynı işteymiş gibi konuşur. Kapalıyken yalnız aynı klasördeki ajanlarla, kendi başlattıklarıyla ve onu başlatanla konuşur; ötekiler için Ayarlar'daki seçim geçer." Every
  agent chat has the tools (#760); the switch puts it on the team's work, so no word of helpers,
  nor v2's "· yalnız … grubu hesaplarıyla". #516
- `chat.js`, the queue above the composer: a message another agent of the team sent says who
  sent it after "Sırada" ("Sırada · Chat 2", `meta.queuedFrom[i].name`, in a `b.from`). #549
- `chat.js`, a notice: when it has a `detail` (an agent that did not start: the agent's own
  words), that goes under the line, closed, as the MCP line's reasons do (`.thought` with
  `toggle-thought`, its label `detailLabel`: "Ayrıntı"). #551
- `md.js`, `linkify` with no `hold` of the caller's (a message's own line, `chat.js`): it sets
  its links aside itself until the end, as `inline()` does for it, so an address in `<…>` is one
  link; v2 made the address in that link's `href` a link again (`<a href="<a href=…`). 9m2nc5
- `chat.js`, a web link's menu: no "Önizlemede aç". The app has no preview beside the chat, so it
  opened the browser as "Tarayıcıda aç" above it does. #556
- `chat.js`, an update that is not the whole chat draws the composer's bar again only when what
  it shows changed (the meta, whether the box holds text, the subagents and their states): each
  piece of a streamed answer drew it anew, and the web view's memory grew with every drawing.
- `chat.js`, a notice: when it has a `command` (one to run in a terminal: to install, to sign in,
  to reinstall the adapter), that goes under the line on its own (`pre.cmd`), with v2's code
  block "Kopyala" (`copyCode`); and its hub `code` is its `data-code` (`chat-pane.css` shows only
  the last of the steps to install or sign in).
- `chat.js`, a notice the hub says is past (`resolved: true`: a set-up step done, the agent
  started or a later step said) has `data-resolved`; `chat-pane.css` hides it.
- `areas/ajanlar.js`, the new agent dialog's foot: an account whose `setup` says what this
  computer lacks first (the shell pane's, in the hub's order: `claude` while signed out,
  Node.js, the adapter) gets that step on the foot (`.fa-setup-step`, its command on its own,
  `.fa-cmd`) and "Yeniden denetle" (`newSetupCheck`) in place of "Giriş yap" or "Başlat"; ⌘⏎
  starts nothing then. v2's dialog only knew a signed-out account. The command has a
  "Kopyala" beside it (`.fa-cmd-box > button.copy`, "Komutu kopyala" to a reader; shell/dialog.js
  copies), and the account's card says "Kurulum gerekli · <the step>" in place of "Oturum kapalı".
- `areas/ajanlar.js`, the right panel's "Alt ajanlar": a subagent's row (`.fa-sub`) shows its box
  in the chat on a click (`openSub {chat, item}`, its item's id from the shell pane), as a
  changed file's row shows its last change; v2's row took no click.
- `areas/ajanlar.js`, the rail's places: "Projeler" between "Ajanlar" and "Geçmiş" (`route
  projects`), and the projects view beside the rail (`projectsPage`, the page `fa-pjpage`): the
  app's own `assets/shell/projects.js` draws it from the shell pane's `areaData.projects`
  (`project.list`, `project.snapshot`); Escape goes back to the chats as from the history. The
  rail's redraw key is `railKey`, the chats' page and the projects' alike. v2's projects were an
  area of their own (`areas/projeler.js`), not copied.
- `areas/ajanlar.js`, the rail's use at its foot is design/'s button to the accounts (`route
  accounts`; "Hesaplar · giriş yok" when no account is signed in), and the accounts view beside
  the rail (`accountsPage`, the page `fa-acpage`): the app's own `assets/shell/accounts.js` draws
  a card for each account and "Hesap ekle" (`accountAdd {label}`, the hub's `accounts.add`) from
  the page's `accounts` and the shell pane's `areaData.accountsView`; Escape goes back to the
  chats. v2's accounts were a panel of their own (`panels/`), not copied.
- `areas/ajanlar.js`, the right panel (`contextColumn`) is design/'s sections, not v2's tabs:
  "Alt ajanlar · N" (only when the chat started any), then "Değişen dosyalar · N" with
  "Hepsini incele", or "Bu sohbette değişen dosya yok." as a quiet line (`app.css`). v2's
  "Önizleme" and "Terminal" tabs had nothing behind them in the app and are not drawn.
- `areas/ajanlar.js`, chats in panes (the window's ⌘\, the shell pane's `areaData.panes {chats,
  focused, layout}`): a page of their own (`panesColumn`, the page `fa-panes`), as design/'s grid
  has no right panel: design/'s layout bar (how many, at work, waiting; "Izgara / Yığın / Odak"
  `paneLayout {mode}`; "Böl" `paneSplit`), then the panes. "Izgara": each under design/'s pane head
  (`paneCell`: its mark, name, "tool · account · model", state, "Durdur" while it works, "Odakta
  aç" `paneExpand`, "Yan sohbeti kapat" / "Bölmeyi kapat" `paneClose`; a click on another's head
  `paneFocus`), the one at work with its edge marked (`fa-focus`). "Yığın": the one at work, the
  others as strips ("Öteki ajanlar · canlı"). "Odak": the one at work under the chat's own head.
  `compat.js` says each pane's place (`layout`'s `slots`, in the panes' order, null for one not
  shown), where the window lays each chat island. `expand` and `split` icons are added. v2 had
  one chat at a time.
  Seven or more in "Izgara" (`ui.maxPanes` raised): the grid gets `fa-many` and its counts as CSS
  variables (`--cols`: three up to nine, four up to twelve, then ⌈√n⌉; `--rows`; `--rows2` for
  the two columns of a window under 1120 px), laid out by `app.css`.
- `areas/ajanlar.js`, the history's search box: what it holds goes to the shell pane as well
  (`historySearch {text}`; the hub's `chats.search`, in the closed chats' names and messages).
  Once the pane has the hub's answer for that text (`history.found {text, rows}`), the list keeps
  the chats it found in place of v2's own match on the words shown, and one found by a message
  has its quote under its name (`.fa-found`, "Sen: …" or "Ajan: …"); the list is drawn again
  when `found` changes (its key).
- `areas/ajanlar.js`, the history's period ("Bugün", "7 gün", "30 gün"): the list holds the
  chats last at work in it (from today's midnight, 1, 7 or 30 days counting today), "Hepsi"
  counts them, and it is drawn again when the period changes (its key). The figures are the
  hub's token log's (`usage.history`): with no turn logged in the period (`figures: false`) the
  centre draws no tiles, chart or tables of zeros but an empty state (`.fa-hs-empty`); what the
  log does not keep (null: the agents' time, the period before, the projects, the chats that used
  most) is left out. A day's bar says its day. v2's period changed the figures only.
- `areas/ajanlar.js`, the history is this computer's: "Bu bilgisayar", its name only in the
  chip's title; no filters while no chat is closed, and "Bir sohbet seç" only while there is
  one to pick.
- `areas/ajanlar.js`, the new agent dialog's account card: after "Boşta" (or how many agents
  work), "son okuma HH:MM" when the use its bars show (`usageSeen`, what the account's agents
  last said of its rate limit) was said more than 10 minutes ago. The bars cannot say how old
  they are.
- `areas/ajanlar.js` and `.css`, the new agent dialog is design/'s (`design/app/screens/
  yeni-ajan.js`): its head ("Yeni ajan ⌘N", "Proje" with the folders, "Ev klasörü" and "Klasör
  seç… ⌘O" in its list, "Kapat"), "Görev", then the fields "Araç", "Hesap", "Model", "Efor", "Kip"
  (each a button whose list picks; "otomatik" where Faustian picked: the tool of the account
  picked, the account the hub names `best` else the first signed in and not at its limit) and
  "Çalıştığı yer" ("Bu bilgisayarda", this computer's name in its title), v2's "Ekip", and for a
  git folder the four worktree cards ("Otomatik": a new worktree when the folder has open
  chats, else the folder; "Aynı klasör"; "Yeni worktree", the hub naming its branch; "Var olan
  worktree", the hub's worktrees of the repository, one picked to work in, drawn only when one
  stands). The foot says what
  will be used ("Kullanılacak: …") or what stands in the way; "İptal Esc", "Başlat ⌘↵". v2's
  account cards are the "Hesap" list's choices, with their bars. Not drawn, as nothing does them:
  design's container, "@"/"#" in the task, naming the new branch; "Düzenlemeleri onayla" and
  "Otomatik" as modes (the hub starts in neither); "İş olarak kaydet". `newStart` says
  `worktree: true` (v2 sent a branch name); the folders read again as the dialog opens come as
  `newPlaces`. A pick in a list, or Escape, puts focus back on its button.
- `shell/chat-skin.js`, the mode button's name when the agent names no mode, its title and the
  menu's heading: design/'s word "Kip" (v2: "Çalışma şekli").
- `shell/chat-skin.js`, `MODE_NAMES`: a real agent's "manual" mode is named "Her şeyi sor", as
  its "default" (v2 left it "Manual" on the chip).
- `areas/ajanlar.js`, the new agent dialog's account card when its use was never said (no
  `rateLimit` from its agents; a real agent does not say it in short turns): its bars say "—"
  and its line "Boşta" or "N ajan çalışıyor", not "kullanımı okunamıyor"; `shell/shell.js`'s
  "Hesaplar" list says its plan alone there.
- `areas/ajanlar.js` and `.css`, the chat list as design/'s rail (`app/shell.js` `rail()`): "+ Yeni
  ajan ⌘N" on top (v2: at the foot), the search, the places "Ajanlar" and "Geçmiş" (v2: a clock
  button beside the search), the chats under their project (the hub's `projectPath`, its
  `project` or "Ev klasörü" with the count; v2: "Çalışıyor", "Bugün", "Daha önce"; "Seni
  bekliyor" stays on top), and at the foot each signed-in account's use (its 5 hours, else its
  week) and the hub's line once the window says where the hub is (`shell.pageMsg {page:
  "hub"}`). Not drawn, as nothing does them yet: design's other places, a project's "+", the
  computers' count.
- `areas/ajanlar.js`, the new agent dialog's `newPlace` for the folder already picked (the hub's
  answer after the pick) keeps the worktree card and the worktree the owner chose; v2 put
  "Otomatik" back on every one.
- `areas/ajanlar.js`, a row stopped at its limit: its line ("Limit doldu · yarın 18:00'de
  açılır") goes on a second line rather than end in "…".
- `chat.js`, a permission question's card says its tool's kind (`data-kind`, the hub's
  `toolKind`), and `shell/chat-skin.css` puts the "$" before its input only for a command
  (`execute`), a "›" before any other (the box's label, the button that opens it, keeps a size
  to be focused and pressed): v2 put the "$" before a file's path too.
- `areas/ajanlar.js` and `areas/ajanlar.css`, the chat's head as design/ draws a pane's: one line,
  the agent's mark and name (its first message only as the name's title), "tool · account ·
  model", where it works (`.fa-wt`), its state as a badge (`.st`, the list's words), and
  "Durdur ⌘." while it works (`.fa-stop`, `act: "stop"`, the hub's `chat.stop`), then its marks
  and buttons. The chips row holds only what is added there (the team, who started it, the
  context) and is not drawn empty. v2's head was the first message as a title over chips.
- `chat.js`, a permission question's card as design/ draws it: its head says what the agent
  wants by its tool's kind ("Komut çalıştırmak istiyor", "Dosya düzenlemek istiyor", …; "İzin
  istiyor" for a kind it does not know), the hub's title under it unless it only repeats the
  input; each answer's button holds its key letter (`kbd.fa-key`, Y allow once, A always, N
  reject; hidden from its name), its kind as `data-kind`; a command's "always" is "Bu komuta
  hep". `chat-pane.css` draws it (icon, borders, buttons) and hides the skin's row of key hints;
  ↵/⌘↵/esc still answer. v2's head was the hub's title. No risk badge: the hub says no risk.
- `steps.js` and `strings.json`, the agent's tool call that starts a subagent (Claude Code's
  "Task" or "Agent", by its name or, with no name, a `think` call titled so) has its own verb,
  "Alt ajan başlattı" / "Started a subagent" (`vSubagentStart`), and its description, not the
  tool's name: v2 drew it as "Düşündü Task".
- `steps.js` and `strings.json`, a tool's step says how long it took at its end (`.t`, the hub's
  `endedAt` less the item's `time`): "0,3 sn", "12 sn", "2 dk 5 sn", "<0,1 sn" for less
  (`tookSec`, `tookMin`; "0.3 s" in English); nothing while it runs or for an item from before
  the hub said `endedAt`. `chat-pane.css` puts it at the line's right end, as design/ does.
- The composer as design/ draws it: `strings.json`'s placeholder is "Ajana yaz…" ("Ajana yaz…
  (çalışırken yazdığın sıraya girer)" while the agent works; v2: "{0} ajanına yaz…", "Sıraya
  mesaj ekle…"); `chat.js`'s settings button holds the model (`.fa-model`) and "efor <level>"
  (`.fa-effort`, `effortWord`), still one button for its one menu; `shell/chat-skin.js` puts the
  mode after it (v2's skin: before). `chat-pane.css` draws the clip, the picks with their marks
  and the square send button. Not drawn: "@" (nothing mentions a file yet).
- `md.js`: a line break inside a paragraph stays a line break (`<br>`); v2 joined the lines
  with a space, so an answer of "1", "2", "3" on lines of their own was drawn as "1 2 3".
  Markdown's hard breaks (two spaces or a backslash at a line's end) give the same, the backslash
  not shown.
- `shell/chat-skin.js`, a permission question waiting: the letters in its buttons answer too (Y,
  A, N, without a modifier), pressed anywhere but where text is typed (the message box, a field):
  a "y" typed there stays a letter of the message. The card takes no focus when it comes; ↵/⌘↵/esc
  from the empty message box answer as before. `chat/a11y.js` gives each answer its letter as
  `aria-keyshortcuts`.
- An answer that grows is drawn again only from its first block that changed: `md.js` gives its
  blocks (`blocks(src)`, one element each; `markdown` is their join, as before) and `chat.js`'s
  `paintMd` keeps the elements of the blocks before the first that changed (a streaming answer
  changes only its last). v2 drew the whole answer at every update, and the web view's memory grew
  with every drawing.
- `chat.js`'s `paintMd`: a block that only grew at its end (a paragraph's next line, a list's next
  item, a code block's next line) gets what it grew by added to its element (`grewAtEnd`), the
  rest of it kept; the log's tail is built again only when it says something else. v2 built a
  streaming paragraph again whole at every update (tens of thousands of nodes a turn of numbered
  lines) and the tail at every update too.
- `chat.js`'s permission card takes its head from `item.ask` when the pane gives one: b3's reach
  question ("Sohbet 1 bu sohbete mesaj göndermek istiyor."), given by `fa_chat_pane::reach` with
  `fa_chat_pane::notice`'s words, as its answers ("1 saat izin ver", "Her zaman izin ver",
  "Reddet") and why a question closed with no answer.
- `areas/ajanlar.js`, the settings beside the rail (`route settings`, the window's ⌘, and
  "Ayarlar…"; `settingsPage`, the page `fa-sxpage`): the app's own `assets/shell/settings.js`
  draws them from the shell pane's `areaData.settings` (the reach setting, `reachSet {reach}`,
  and the pairs always allowed, `reachUnlink {chats}`); Escape goes back to the chats, and the
  rail's "Ajanlar" is not marked while they show. v2 had no settings page in the agents area.
- `areas/ajanlar.js`, the review beside the rail: the rail's place "İnceleme" (`route review`)
  between "Ajanlar" and "Projeler", and "Ajanlar" not marked while it shows; `reviewPage(s)` lays
  out the rail, the queue and the picked chat's changes (the page `ajan rv fa-rvpage`, its
  columns in the app's own `assets/shell/review.css`), as design/'s "İnceleme": v2's right
  column (`reviewRight`, its preview, tests and files again) is not drawn. The shell pane fills
  `areaData.queue` and `areaData.review` from the open chats' `chat.page` diffs and commands, and
  `reviewSend` goes to the agent as `chat.send`. A chat a work item's agent works in (its
  project's `project.snapshot`, `runtime.chats[].chat`) has its `review.item`.
- `areas/ajanlar.js`, the review's decision: "Yeniden aç" is disabled with no comment, and the
  hint under the item says to leave one ("Yeniden açmak için bir satıra yorum bırak."; the hub's
  `item.reopen` needs one, and v2's sent an empty one); the comments go with it (as
  "Ajana gönder"'s), and R reopens only with them. While the decision is written
  (`review.deciding`) both buttons are disabled and "Kabul et" says "Yazılıyor…"; why it was not
  written (`review.note`) is a line above them ("Yazılamadı: …"). The shell pane sends
  `reviewDecide` as `item.accept` or `item.reopen` at the item's revision, and a reopened item's
  notes to its chat (`chat.send`, "İş yeniden açıldı. İnceleme notlarım:"): v3's hub only logs
  the comment. The item's status is said in Turkish for each of the seven (as the projects
  view's words: "YENİDEN AÇILDI", "ÇALIŞIYOR", "BIRAKILDI", "YAPILACAK"), where v2 said the
  status's own name in capitals for the ones past review.
- `areas/ajanlar.js`, the rail's "İnceleme": design/'s icon (`diff`, Lucide 1.96.0's `file-diff`, ISC,
  `assets/icons/LICENSE-lucide.txt`) in place of `file`, and design/'s count beside it, the files in the
  review's queue as last read (`areaData.reviewFiles`; the app's `assets/shell/review.css`).
- `areas/ajanlar.js`, the narrow rail (the app's own `assets/shell/rail.css`, under 960 px): each
  chat row also has a dot for its state (`.fa-rdot`, shown only in the narrow rail beside the
  avatar), and the rail gets `fa-wide` (the body `fa-railwide`) while its search has focus (or
  was pressed: a window without the system's focus gives no focus event) or a query, or a row's
  menu is open, so the rail is wide again then; under 960 px the body has `fa-narrowrail` (from
  `innerWidth`, on `resize` and on the query's `change`: a page not on screen has the query's
  answer only with a rendering update), which rail.css's rules hang on. v2's rail went to a row above the chat under
  900 px. Where either body class changes, the agents' grid (`.ajanlar.ajan`) is taken out of the
  layout and put back in the same task (`regrid`): macOS 15's WebKit restyled the grid's children
  but kept its columns as they were (the rail stayed 56 px in a window widened past 960 px, and
  with its search in use, a shown window too); the element with the keyboard in it keeps it and
  every list in it keeps its scroll, read before the class changes (macOS 15 laid the page out
  with the new class first, the list at its top): the row at its top stays there, not its pixels
  (the narrow rail's rows are 38 px, the wide one's 72; WebKit kept the pixels, so other chats
  were at the top, and WebView2's own scroll anchoring kept the row). The rail's own `fa-wide`
  changes in the same change, so the row is read before the rows are wide.
- `areas/ajanlar.js`, `columns`: the rail drawn anew (any chat's state changes its key) keeps its
  list where it was scrolled to; v2's new list started at its top, so with many agents the list
  jumped back up whenever one of them started or finished. Where only its list changed, the rail
  stays (`railRows`): each row and line drawn as before (a row's `faRow`, a line's `faHtml`, what
  it was drawn as before a11y.js added to it) stays as it is, and the others go in their places;
  one row's change is one row put in, not the fifty drawn and laid out again (which, under load,
  took longer than a frame after the hub's word came). A kept row keeps focus; the app's
  focus-start.js moves it on to the shown chat's row when another one is shown meanwhile. The
  list's scroll is read only when the rail goes in anew (the read lays the page out first). The
  rail's search with the keyboard keeps it in the rail drawn anew, with its selection (the window
  crossing 960 px draws the rail anew; focus-start.js would put the caret at its end).
  A chat's row the same as one in the page is not even built (`inboxItem`, `drawnRows`): only a
  stand-in with its key, which `railRows` matches to the row drawn, and which is built where it
  would go in itself (`builtRows`). Building the fifty anew for one row's state took 10–37 ms on
  Linux' CI, the page's own work. The narrow rail's words on a row (its title and label) are
  made with the row now, not added to the rail after it.
- `areas/ajanlar.js`, `chatPage`: the chat's column (and a pane in focus) is drawn again when what
  it draws changes, its time as said (`ago`), not the hub's `lastActivity`, which is new with each
  part of a streamed answer: v2 drew the column again every 150 ms then (726 nodes for 60 lines).
- `areas/ajanlar.js`, the rail's use at its foot: an account whose agents said no use says
  "bilinmiyor" (its title "Kullanımı bilinmiyor: ajanları henüz söylemedi") where v2 said "—",
  as the accounts' own page (the app's `assets/shell/accounts.js`) says it. The use is the hub's
  `accounts.list` `usage` list (#822), read by the shell pane; none is guessed from `rateLimit`.
- `chat.js`, a permission card: when it has `openFrom` (fa-chat-pane sets it on a reach card, b3:
  another chat asks to reach this one), a "Sohbeti aç" (`T('handedFromOpen')`) after its line,
  `data-act="openFrom"`, which posts `{type: "openFrom", item}`: the chat that asks is shown.
  Its `aria-label` names that chat ("Sohbeti aç: Sohbet 2", from `args.fromName`).
- `areas/ajanlar.js`, the chats' middle column with no chat in front: "Henüz ajan yok" and its
  line only when the list has no chat; with chats in the list, v2's own `flagNoChat` ("Önde açık
  bir sohbet yok", without its full stop as a heading) and "Ajana iş ver". The column's key has
  which of the two it is.
- `areas/ajanlar.js`, Bekleyenler (⌘I, n0da5z): the rail's first place is "Bekleyenler" (`route:
  "pending"`, its count `areaData.pendingCount` as İnceleme's is, in `railKey`), with Lucide's
  `inbox` icon; the route draws `pendingPage` (the app's `assets/shell/pending.js`) beside the rail,
  its list given the keyboard when it opens, and Escape leaves it as the other places.
- `chat.js` and `shell/shell.js`, no style attribute (the island CSP stops them: no
  `'unsafe-inline'` for styles, psd1cs S3.1): the bar's account dot (`data-fa-bg`) and a menu
  mark's colour (`data-fa-color`) are set through the CSSOM once the bar or the menu is drawn,
  and `shell.js`'s `svg()` sets a `style` it is given as `el.style.cssText`, not as an attribute
  (the overview's small charts). v2 wrote them as `style="…"`. `fa-chat-pane`'s
  `assets/tools/claude.svg`, the logo put in the bar's markup, has no `style` either (its
  `.pill .tool` holds it as before); `tools/claude.svg` here is an `<img>`, which the page's
  CSP does not govern, and stays as v2's.
