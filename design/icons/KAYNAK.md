# İkonların kaynağı

*k4asqg. `design/icons.css`'teki her ikon **Lucide** `lucide-static` **1.96.0** paketinden alındı (https://lucide.dev, ISC). Lucide, Feather'ın (MIT, Cole Bemis) çatalıdır; Feather'dan türeyen ikonlar için MIT bildirimi de geçerlidir. İki lisans metni olduğu gibi: [`LICENSE-lucide.txt`](LICENSE-lucide.txt). Kendi çizimimiz ya da kaynağı belirsiz ikon yok.*

**Değişiklik:** yalnız çizgi kalınlığı 2 → 1.8 ve maske için `stroke="black"`; çizimler aynen. Sınıf adları (`.ic-<ad>`) eski taslaktakiyle aynı, ekranlar değişmedi.

**Yeniden üretme:** `mkdir /tmp/k4icons && cd /tmp/k4icons && npm pack lucide-static@1.96.0 && tar -xzf lucide-static-1.96.0.tgz`, sonra depoda `node design/tools/icons.mjs /tmp/k4icons/package/icons`. Eşleme: [`kaynak.json`](kaynak.json). `icons.css` elle düzenlenmez.

Toplam 109 ikon; 32 tanesi Feather türevi (ISC + MIT), kalanı yalnız ISC.

| Bizim ad | Lucide adı | Lisans | Not |
|---|---|---|---|
| `search` | `search` | ISC + MIT (Feather) |  |
| `plus` | `plus` | ISC + MIT (Feather) |  |
| `minus` | `minus` | ISC + MIT (Feather) |  |
| `x` | `x` | ISC + MIT (Feather) |  |
| `check` | `check` | ISC + MIT (Feather) |  |
| `chev-d` | `chevron-down` | ISC + MIT (Feather) |  |
| `chev-r` | `chevron-right` | ISC + MIT (Feather) |  |
| `chev-l` | `chevron-left` | ISC + MIT (Feather) |  |
| `chev-u` | `chevron-up` | ISC + MIT (Feather) |  |
| `grid` | `layout-grid` | ISC |  |
| `stack` | `layout-panel-left` | ISC | Yığın şablonu: büyük bölme + yan liste |
| `focus` | `scan` | ISC | Odak: köşe çerçevesi |
| `code` | `code` | ISC + MIT (Feather) |  |
| `diff` | `file-diff` | ISC |  |
| `folder` | `folder` | ISC |  |
| `file` | `file` | ISC |  |
| `terminal` | `terminal` | ISC + MIT (Feather) |  |
| `globe` | `globe` | ISC |  |
| `phone` | `smartphone` | ISC + MIT (Feather) |  |
| `clock` | `clock` | ISC + MIT (Feather) |  |
| `calendar` | `calendar` | ISC + MIT (Feather) |  |
| `bell` | `bell` | ISC |  |
| `gear` | `settings` | ISC |  |
| `user` | `user` | ISC |  |
| `key` | `key` | ISC + MIT (Feather) |  |
| `shield` | `shield` | ISC |  |
| `play` | `play` | ISC |  |
| `pause` | `pause` | ISC |  |
| `stop` | `square` | ISC + MIT (Feather) |  |
| `refresh` | `refresh-cw` | ISC |  |
| `branch` | `git-branch` | ISC |  |
| `merge` | `git-merge` | ISC |  |
| `pr` | `git-pull-request` | ISC |  |
| `send` | `send` | ISC |  |
| `clip` | `paperclip` | ISC |  |
| `at` | `at-sign` | ISC + MIT (Feather) |  |
| `more` | `ellipsis` | ISC |  |
| `sidebar` | `panel-left` | ISC |  |
| `split` | `columns-2` | ISC |  |
| `split-h` | `rows-2` | ISC |  |
| `link` | `link` | ISC + MIT (Feather) |  |
| `laptop` | `laptop` | ISC |  |
| `monitor` | `monitor` | ISC + MIT (Feather) |  |
| `wifi` | `wifi` | ISC |  |
| `cloud` | `cloud` | ISC |  |
| `zap` | `zap` | ISC |  |
| `alert` | `triangle-alert` | ISC |  |
| `info` | `info` | ISC + MIT (Feather) |  |
| `question` | `circle-question-mark` | ISC |  |
| `eye` | `eye` | ISC |  |
| `lock` | `lock` | ISC + MIT (Feather) |  |
| `undo` | `undo-2` | ISC |  |
| `inbox` | `inbox` | ISC |  |
| `checks` | `check-check` | ISC |  |
| `board` | `square-kanban` | ISC | pano görünümü |
| `spark` | `sparkles` | ISC |  |
| `cpu` | `cpu` | ISC |  |
| `box` | `box` | ISC |  |
| `arrow-l` | `arrow-left` | ISC + MIT (Feather) |  |
| `arrow-r` | `arrow-right` | ISC + MIT (Feather) |  |
| `external` | `external-link` | ISC + MIT (Feather) |  |
| `copy` | `copy` | ISC |  |
| `filter` | `list-filter` | ISC |  |
| `download` | `download` | ISC + MIT (Feather) |  |
| `sun` | `sun` | ISC |  |
| `moon` | `moon` | ISC + MIT (Feather) |  |
| `keyboard` | `keyboard` | ISC |  |
| `qr` | `qr-code` | ISC |  |
| `message` | `message-square` | ISC |  |
| `swap` | `arrow-left-right` | ISC |  |
| `pencil` | `pencil` | ISC |  |
| `trash` | `trash-2` | ISC + MIT (Feather) |  |
| `pin` | `pin` | ISC |  |
| `layers` | `layers` | ISC |  |
| `gauge` | `gauge` | ISC |  |
| `rotate` | `rotate-cw` | ISC |  |
| `home` | `house` | ISC |  |
| `target` | `target` | ISC + MIT (Feather) |  |
| `pointer` | `mouse-pointer-2` | ISC |  |
| `camera` | `camera` | ISC |  |
| `flag` | `flag` | ISC |  |
| `sliders` | `sliders-horizontal` | ISC |  |
| `cmd` | `command` | ISC + MIT (Feather) |  |
| `list` | `list` | ISC |  |
| `tree` | `list-tree` | ISC |  |
| `brain` | `brain` | ISC |  |
| `tool` | `wrench` | ISC |  |
| `stopwatch` | `timer` | ISC |  |
| `repeat` | `repeat` | ISC |  |
| `battery` | `battery-medium` | ISC |  |
| `signal` | `signal` | ISC |  |
| `mic` | `mic` | ISC |  |
| `image` | `image` | ISC |  |
| `hash` | `hash` | ISC + MIT (Feather) |  |
| `dock-b` | `panel-bottom` | ISC |  |
| `dock-r` | `panel-right` | ISC |  |
| `expand` | `maximize-2` | ISC |  |
| `collapse` | `minimize-2` | ISC + MIT (Feather) |  |
| `sort` | `arrow-up-down` | ISC |  |
| `lang` | `languages` | ISC |  |
| `a11y` | `accessibility` | ISC |  |
| `contrast` | `contrast` | ISC |  |
| `dot` | `circle-small` | ISC | eskisi dolu noktaydı; Lucide'da dolu nokta yok, "circle-small" (çizgi) |
| `star` | `star` | ISC |  |
| `upload` | `upload` | ISC + MIT (Feather) |  |
| `docker` | `container` | ISC | Docker logosu değil (marka); genel "container" ikonu |
| `route` | `route` | ISC |  |
| `wand` | `wand-sparkles` | ISC |  |
| `resume` | `circle-play` | ISC | eskisi dairesel ok + oynat; en yakın "circle-play" |
