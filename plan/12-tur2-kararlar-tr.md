# 12 · Tur 2 kararları: her çelişkiye tek yanıt

*Bu belge tur 2 belgelerini (plan/11-cli-deep.md, 04-editor-core-deep.md, 05-agents-terminal-hub-deep.md, 03-ui-stack-deep.md, 08-platforms-release-deep.md) tur 1 belgeleriyle (00, 01–10) karşılaştırıp birleştirir. Yalnız plan: burada hiçbir şey yapılmadı. Sahip G0'da "başla" demeden hiçbir iş başlamaz. Sahibe sorular §10'da, sade Türkçe.*

## Özet (5 madde)

1. **Tek çıkış kodu tablosu var; sahibi 11 §4.4.** Öteki belgeler artık bu tabloyu gösteriyor. 9 (`no-window`), 10 (`protocol`) ve 11 (`conflict`) kodları 11'deki anlamlarını korur. Hub'ın hesap limiti ve giriş kodları **12 `limit`** ve **13 `auth`** oldu. Süresi dolan inceleme beklemesi **124** döner; ayrıca bir "bekliyor" kodu yok. Arayüz belgesinin kendi numaraları (4 = arayüz yok) kalktı.
2. **Bütçeler:** B4 ve B5 **a/b/c** diye üçe bölündü (işlemci ≤ 2 ms; 120 Hz'de ekrana çıkış ≤ 10 ms; 60 Hz'de ≤ bir yenileme + 2 ms). **B19** CLI'nin. Editörün diff ve inceleme bütçeleri **B20–B24**, hub'ın sayfalama bütçeleri **B25–B29** oldu. 09 güncellendi. B19, B22, B23 ve B27 yeni G2 kapıları.
3. **Tur 1'den yedi karar değişti:**
   - görünen her sohbet bölmesine bir web görünümü (en çok 6);
   - terminaller hub'daki `faustian-term` içinde;
   - herkesin ortak kullandığı tek bir Rust `faustian-mcp`;
   - değişiklik kümeleri ve inceleme defteri `faustiand` içinde;
   - çok büyük dosyalarda mmap yerine `pread`;
   - her platform için ayrı yayın hattı ve üç Mac havuzu;
   - herhangi bir açık v3 derlemesinden önce V2G koruma sürümü.

   **Snap:** Preview P4'e kadar tarball ile kalır. İkinci bir snap adı yok.
4. **Protokolün tek kaynağı var:** `schema/hub/` (zarf, alan başına işlem dosyaları, olaylar) ve `schema/chat-items.json`. Hub, CLI, `faustian-mcp`, telefon ve adalar için kod buradan üretilir. Her işlemin bir `cli` bloğu var. Yeni işlemler §6'da. Ad çakışmaları çözüldü: `changes.*` (`review.*` değil), `ui.open`, `accounts.signin`, `mcp.clients.*`, `faustian-link`.
5. **CLI artık birinci sınıf bir iş akışı.** Kendi sahibi, kendi kapıları ve yaklaşık 6,5 PM'lik işi var. Tur 2'nin ayrıntısı planı büyüttü: **yaklaşık 65 PM; 3 mühendisle ≈ 21–22 ay, 4 mühendisle ≈ 17 ay.** P1'den itibaren CLI ve hub istemcisi için 4. bir mühendis öneriyoruz. Tur 2'deki 259 görev **56 yeni taslak madde** oldu, **28 mevcut maddeye de görev eklendi** (§9). Sahibe 45 soru var (§10).

---

## 1. Çıkış kodları: tek tablo, sahibi 11

**Karar:** `plan/11-cli-deep.md` §4.4, bütün `faustian` komutları için tek çıkış kodu tablosu. Buna `ui`, `changes`, `term`, `daemon`, `migrate`, `update` ve `crash` da dahil. Hub'ın `schema/hub/envelope.json` içindeki `ErrorCode` listesi her kodun CLI kelimesini (`x-cli-word`) ve çıkış kodunu (`x-exit`) taşır. CLI'nin `exit.rs` dosyası buradan **üretilir**. Böylece hub, CLI ve MCP birbirinden kopamaz.

### Tablo (11 §4.4'te şu an yazdığı gibi)

| Kod | `error.code` kelimeleri | Anlamı | Çelişki neredeydi |
|---|---|---|---|
| 0 | — | tamam | — |
| 1 | `failed`, `not-available`, `gone`, `io`, `unknown-op`, `rate-limited`, `too-large`, `internal`, `stalled`, `bad-signature`, `no-space` | başarısız. `diff --exit-code` ve `changes list --exit-code` için "fark bulundu" anlamına da gelir (git'teki gibi) | — |
| 2 | `usage` | yanlış kullanım | 04, belirsiz parça hedefi için 2 kullanıyordu → artık 4 |
| 3 | `not-running`, `disconnected`, `draining` | hub'a ulaşılamıyor, gitti ya da güncelleniyor | — |
| 4 | `no-…` (chat, account, folder, job, run, device, container, machine, card, option, choice, file, item, hunk, term, pane, action), `ambiguous` | bulunamadı / birden çok eşleşme var | 03, "bulunamadı" için 5 kullanıyordu → artık 4 |
| 5 | `not-allowed`, `needs-confirmation`, `refused`, `unauthenticated`, `needs-terminal-there`, `managed`, `fs-denied`, `ledger-newer`, `no-before-blob` | izin yok / onaylanmadı | 03 "reddedildi" için 6, 04 salt okunur dosya için 6 kullanıyordu → artık 5 |
| 6 | `permission` | bekleyen bir izin kartı var | — |
| 7 | `skipped` | iş çalıştırması atlandı | 03 zaman aşımı için 7 kullanıyordu → artık 124 |
| 8 | `offline` | öbür bilgisayar çevrimdışı | 03 protokol için 8 kullanıyordu → artık 10 |
| **9** | `no-window` | uygulama gerekiyor; uygulama bağlı değilken `ui …` de bunu döner | 03 **4** kullanıyordu; 05 `limit` için 9; 04 `conflict` için 9 |
| **10** | `protocol` | CLI ve hub sürümleri anlaşamıyor | 05 `auth` için 10; 04 `pending` için 10 kullanıyordu |
| **11** | `conflict` | başkası önce davrandı; bir parçanın altındaki dosya değişti; bir çalıştırma sürüyor | 04 9 kullanıyordu |
| **12** | `limit` | hesap kullanım limiti ya da bakiye; `error.detail.resetsAt` | 05 9 kullanıyordu |
| **13** | `auth` | hesabın yeniden giriş yapması gerekiyor | 05 10 kullanıyordu |
| 124 | `timeout` | süre doldu; `changes wait` bunu `error.detail.pending` ile bildirir | 04'ün "pending = 10"u ve 03'ün 7'si |
| 130 | `interrupted` | bekleme sırasında Ctrl+C | — |
| alt sürecin kodu | — | `daemon run -- cmd`, `term wait`, `account login` alt sürecin kodunu aynen geçirir; `--json` ile son belge `"source":"child"` der | yeni kural |

**Bunlar da çözüldü:**
- **JSON biçimi:** her belge `{"v":1,"type":…,"ok":…}` şeklinde (11 §4.1). 03'ün `{"ok":true,"data":…}` biçimi ve 05'in yeni komutlar için `"v": 2`'si kalktı. Yalnız ekleme yapan değişikliklerde `v` 1 kalır (11 §4.2).
- **Kelimeler tire ile yazılır** (`no-window`, `no_ui` değil). Hub kendi mesajlarında büyük harf ve alt çizgi kullanmaya devam eder (`NO_WINDOW`, `LIMIT`, `AUTH`, `CONFLICT`, `PROTOCOL`, `MANAGED`). Üretilen tablo ikisini eşler.
- **Uygulama açık değilken `faustian open`:** hiç hub yoksa çıkış 3, hub var ama uygulama bağlı değilse 9. `--launch` uygulamayı açar (04 3 diyordu, 11 9 diyordu).

**Bu turda düzeltilen belgeler:**
- 03-deep §9 ve §7.4;
- 04-deep özet, §0, §3.6, §3.8, §6, §7, Q5 ve ED-M1-39/41/42/44 görevleri;
- 05-deep §3.2, §3.4, §8, §10 ve HUB-26/36 görevleri;
- 11-deep §4.4 (12 ve 13 satırları ve ek kelimeler);
- 08-deep zaten 11'i gösteriyordu.

## 2. Komut adları (komut ağacının sahibi 11)

Belgeler aynı komutlara farklı adlar vermişti. 11'in isim–fiil ağacı kazandı. Öteki adlar zarar vermedikleri yerde takma ad olarak kalır.

| Alan | Asıl ad (11) | Öteki adlar | Neden |
|---|---|---|---|
| Ajan kod değişiklikleri | `faustian changes list\|show\|diff\|watch\|accept\|reject\|ask\|wait\|record\|gc` | 04'ün `faustian review …`, `accept`, `reject`, `ask` komutları | v2'deki `faustian reject` zaten bir **izin kartını** reddediyor. v2'nin `review.*` işlemleri de **proje maddelerini** inceliyor. En üst düzeydeki `accept` / `reject` kart komutu olarak kalır. |
| Diff | `faustian diff` (en üst düzey, hub gerekmez) | — | 04 ve 11 aynı fikirde |
| Daemon | `faustian daemon start\|stop\|restart\|upgrade\|status\|logs\|run\|service install\|tick` | 05'in `faustian hub …` komutları (takma ad grubu); `hub autostart` → `daemon service install`; `hub doctor` → `doctor` | 11 §2 |
| Kartlar | `faustian perm list\|allow\|reject\|decide\|wait\|watch\|answer` | v2'nin `permissions`, `allow`, `reject`, `decide` komutları; 05'in `asks` → `perm watch`, `answer` → `perm answer` | |
| Hesaplar | `faustian account login` | 05'in `account signin` komutu (takma ad) | |
| Sohbetler | `faustian chat …`; 05'in `find`, `body`, `queue`, `sleep\|wake\|restart`, `handover` komutları dahil | v2 komutları (`chats`, `show`, `follow`, `send`, `stop`, `start`) kalıcı takma ad | 11 Q6 |
| Terminaller | `faustian term ls\|open\|attach\|send\|resize\|kill\|wait` (05) | — | 11'in özellik tablosunda yoktu; eklendi |
| MCP | `faustian mcp serve\|stdio\|status\|clients\|servers\|config`; argv0 `faustian-mcp` = `faustian mcp` | 05'in `faustian-mcp stdio` komutu | tek program (11 Q7) |
| Uygulama ve arayüz | `faustian open`, `faustian ui status\|tree\|focus\|close\|layout\|run\|actions\|keymap\|theme\|screenshot\|wait`, `faustian preview open\|back\|reload\|screenshot\|close` | 03'ün `faustian ui preview …` ve `ui open` komutları (takma ad); 11'in `chat reveal` komutu = `ui open chat` | |
| İç bilgi | `faustian schema [ops\|cli\|events\|items]`, `faustian call`, `faustian events` | 05'in `faustian ops` → `schema ops` | |

## 3. Bütçe numaraları

CLI belgesi B19'u önermişti. Editör belgesi de ayrıca B19–B23'ü önermişti. **CLI B19'u tutar, editörün bütçeleri B20–B24 olur, hub'ın H-B1…H-B5 bütçeleri B25–B29 olur.** B4 ve B5, 04-deep §5.1'in istediği gibi bölündü. Bunların hepsi `plan/09-performance-budgets.md` §3'e yazıldı. 04-deep'in numaraları yerinde değiştirildi. 11-deep ve 05-deep bu değişikliği not etti.

| # | Bütçe (R-mac) | Win / Linux | Kapı mı hedef mi |
|---|---|---|---|
| **B4a** | yazma, tuşa basma → GPU'ya gönderme, p95 ≤ 2 ms işlemci (tuşa basınca hemen çizilir) | aynı | **G2 kapısı**; her PR'da komut sayımı kontrolü |
| **B4b** | yazma, tuşa basma → ekranda görünme, p95 ≤ 10 ms **120 Hz'de**, en çok ≤ 25 ms | — (120 Hz ekran yok) | **G2 kapısı** |
| **B4c** | 60 Hz'de yazma: p95 ≤ bir yenileme + 2 ms = 18,7 ms | p95 ≤ 18,7 ms | **G2 kapısı** |
| B5a/b/c | aynı üçü, 100 bin satırlık dosyada | aynı | G2 kapısı |
| **B19** | CLI: program ≤ 6 MB; `--version` ≤ 5 ms; `chat list --json` p95 ≤ 30 ms (R-win 50 ms); 5 sohbet için `mcp serve` + aktarıcılar ≤ 25 MB | yazıldığı gibi | **G2 kapısı** (boyut, `chat list`); gerisi hedef |
| B20 | tuş başına parça hesabı ≤ 0,05 ms; kenar çubuğu ≤ 50 ms sonra | aynı | hedef |
| B21 | tam diff, 100 bin satır, 1.000 parça ≤ 100 ms | aynı | hedef |
| **B22** | hepsini incele, 500 dosya / 10.000 parça: ilk kare ≤ 200 ms, 120 Hz'de 0 kare kaybı, ≤ 150 MB | 60 Hz'de 0 kare kaybı | **G2 kapısı** |
| **B23** | ACP düzenleme olayı → parçanın ekranda görünmesi ≤ 100 ms | aynı | **G2 kapısı** |
| B24 | 10 bin parçada `changes list --json` ≤ 150 ms; 10 bin dosyada `diff --stat` ≤ 300 ms | aynı | hedef |
| B25 | 1.800 öğelik sohbet: ilk `chat.subscribe` sonucu sıkıştırılmış ≤ 64 KB | aynı | hedef |
| B26 | aynı sohbet: hub işlemci ≤ 20 ms | aynı | hedef |
| **B27** | aynı sohbet: **telefonda ilk kare yerel ağda ≤ 1,0 sn, tünel üzerinden ≤ 2,0 sn** (bugün 15–20 sn) | aynı | **G2 kapısı** (önerilen; sahibe soru 44) |
| B28 | akış: abone başına bayt ≤ metin hızının 2 katı | aynı | hedef |
| B29 | hub olay döngüsünün takılması ≤ 20 ms | aynı | hedef |

**B4 neden değişti:** Tuşa basınca hemen çizen ve `c` kadar işlemci süresi harcayan bir uygulamada p95, 120 Hz'de ≈ c + 7,9 ms, 60 Hz'de ≈ c + 15,8 ms olur (04-deep §5.1). Yani eski "p95 ≤ 10 ms" yalnız 120 Hz'de ve c ≤ 2 ms iken tutabilir. Eski Win/Linux değeri (60 Hz'de ≤ 16 ms) ve iddialı değer (≤ 6 ms) fiziksel alt sınırın altındaydı. Bu yüzden ikisi de değiştirildi.

## 4. Tur 1'de değişen kararlar (ana planlar artık bunu söylüyor)

| # | Değişiklik | Kaynak | Neyin yerine geçiyor | Nereye işlendi |
|---|---|---|---|---|
| R2-1 | **Görünen her sohbet bölmesine bir web görünümü, en çok 6 canlı** (en çok 2 ılık, gerisi dondurulmuş görüntü). Her biri iç çerçevesi olmayan ayrı bir belge. Ada bütçesi B14 içinde 195 MB | 03-deep §4.8 (ölçüm: 6. sohbet kendi görünümünde ≈ 28 MB, iframe olarak ≈ 15 MB) | "Bütün sohbetler için tek ortak web görünümü" (00 §2, §4, S3; 09 R2) | S3 bölme başına modeli 3 işletim sisteminde ölçer. G0 için R-mac'te gerçek sohbet adası başına ≤ 35 MB gerekir; olmazsa yedek plan yerel sohbet görünümü. Bu, v2'deki kopyala/yapıştır sorununu da çözer. |
| R2-2 | **Terminaller hub'daki `faustian-term`'e taşınır** (`faustiand`'ın çalıştırdığı bir Rust yan programı). Uygulama yalnız çizer. CLI'de `faustian term …`; telefon ve öbür bilgisayarlar P3'te salt okunur; terminaller uygulama çökünce ve hub güncellenince de yaşar | 05-deep D1 | "v3.0'da terminaller uygulamada kalır" (05 r1 §2.4; 00 Q39 "3.0'da telefonda terminal yok") | P1 maddesi "faustian-term: terminaller hub'da…"; P0 S6, bir PTY'nin sahibi yeniden başlayınca yaşadığını kanıtlar |
| R2-3 | **Bütün sohbetler için tek ortak Rust `faustian-mcp`** (`faustian mcp serve`). MCP-over-ACP, yerel Streamable HTTP ya da ince bir `stdio` aktarıcısıyla ulaşılır. CLI ile aynı program | 05-deep D2, 11 §5.1 | "Her sohbete bir küçük yardımcı" (00 §2 şeması) | S5 denemesi; P1 maddesi "Ortak faustian-mcp (Rust) ve tek ikili" |
| R2-4 | **Ajan değişiklik kümeleri ve inceleme defteri `faustiand`'da durur.** Defter yalnız eklenen, sürümlü bir kayıttır ve tek yazarı hub'dır. Tamponlar defteri ve diskteki farkı yeniden oynatır (uygulama, pencere olmadan çalışan CLI ve yeniden başlatma için tek kod yolu). Defter v1 ve `changes.*` işlemleri **P1**'de gelir | 04-deep §3–4, 11 §9, 11 Q1 | "Değişiklik kümeleri M2'de kalıcı olur" (00 P5 maddesi); inceleme yalnız uygulamada | P1 maddesi "İnceleme defteri v1…"; P2'de CLI `faustian changes …` |
| R2-5 | **50 MB'tan büyük dosyalarda mmap değil, blok önbellekli `pread`** (hız aynı; 1 GB'lık bellekte duran sayfa yok, dosya kısalınca SIGBUS yok, Windows'ta günlük dosyası döndürmede kilit yok) | 04-deep §5.2 (prototip rakamları) | "mmap ile salt okunur görüntüleyici" (09 B11; 00 P5 "büyük dosyalar için mmap") | S4-c denemesi; P2 "Büyük dosya görüntüleyici (pread)" |
| R2-6 | **Her platform için ayrı yayın hattı.** Her hedef akışa kendi başına yayınlanır (Preview'da: duman testi yeşil olunca). macOS **üç havuzda aynı anda** derlenir (barındırılan arm64, 2027'ye kadar barındırılan Intel, kendi Mac'imiz). İlk biten yükler. İmzalama ve noter onayı için yedek yol Linux'ta `rcodesign`. **Kaldığı yerden devam eden, parça parça indiren, ilerleme gösteren ve dosya başına delta kullanan güncelleyici**; iki katmanlı güncelleme anahtarları | 08-deep §3 (D3–D6) | Bütün makineleri bekleyen tek yayın işi; "3.0'da delta yok" | S8 denemesi (REL-0.1/0.2/0.7), P0 güncelleyici denemesi, P1 hat, değiştirme ve delta maddeleri; sahibe sorular 37–40 |
| R2-7 | **V2G, v2 koruma sürümü** (v2 işi, G0'ı beklemez): asla büyük sürüm atlamaz, `owner.json`'a uyar, dışa aktarma kancası, iş sahipliği, daha geniş hesap kökleri, **v2'nin kendi güncelleyicisinde ilerleme ve devam**. İlk açık v3 derlemesinden önce yayında olmalı. G1 için planlıyoruz | 08-deep §2.9 (V2G-1…5) | "Koruma sürümü, P1 teslimi 9" (güncelleyici düzeltmesi yok, iş sahipliği yok) | "v2 koruma sürümü V2G" maddesi P0 altına taşındı; G1 yine onu bekler |

**Ana planlara da işlenen küçük tur 2 kararları:**
- **Hub ilk günden sayfalamalı bir transkript deposuna sahip** (05-deep D3). İstemci son 50 öğeyi hafif biçimde alır, sonra yalnız farkları alır. Bu, telefonun büyük bir sohbeti 15–20 saniyede açmasını düzeltir (B25–B29).
- **Yerinde güncelleme** şu sırayla olur: işleri boşalt → uyut → günlüğe yaz → devret. v3.0'da ajan süreçleri hub yeniden başlayınca yaşamaz; terminaller yaşar (05-deep D7).
- **Taşıma P5'e kadar yalnız ekleme yapar.** v3, v2'nin de okuduğu dosyaları yalnız ekleme yaparak değiştirir. Yalnız v3'e ait veriler yeni dosyalara gider. **Hesap klasörleri kopyalanmaz, yalnız gösterilir**, çünkü Claude'un anahtar zinciri kaydının adı klasör yolunun özetinden (hash) çıkar (08-deep D1, D2).
- **MSIX bayrağının anlamı düzeltildi:** `ENABLE_PROCESS_TREE`, alt süreçlerin paket dışında çalışmasına izin verir (08-deep D8).
- **Wayland'deki Linux**, v3.0'da adalar açıkken XWayland ile çalışır. S1'deki WPE-to-texture denemesi yerel yola karar verir (03-deep §5.4).

## 5. Preview için snap mi tarball mı

**Öneri: P4'e kadar yalnız tarball. `faustian-preview` snap'i olmasın.** 08-deep, 11-deep'in CLI-1.22'sine karşı kazandı.

- **Snap olmadan da PATH sorunu çözülür:**
  - `install.sh`, `~/.local/bin/faustian-preview` bağlantısını kurar (P1);
  - deb paketi `faustian-preview`'ı `/usr/bin`'e koyar (P3);
  - `faustian-server`'ın kendi tarball'ı, deb paketi ve konteyneri var (11 §14).
- **Snap bizim güncelleyicimizi devre dışı bırakır** (`$SNAP`). Preview'ın hızlı sürüm temposu, platform başına yayını ve deltaları (R2-6) snap kullanıcılarına ulaşmaz. Onlar yalnız Snap Store'un bütün snap'i yenilemesini alır.
- **İkinci bir classic snap adı** için kayıt ve Snap Store'un classic-confinement incelemesi gerekir ([snapcraft: classic confinement](https://snapcraft.io/docs/classic-confinement)). Bu, tarball'ın zaten hizmet ettiği bir beta kitlesi için zaman ve risk demek.
- **P4 için risk kontrolü:**
  - `snap` CI işi, P3'ten itibaren her Preview etiketinde classic snap'i tarball'dan derler ve `--dangerous` ile kurar. Böylece paketleme hataları geçişten önce görünür;
  - P4'te v3, v2'nin mevcut `faustian` snap adını ve kullanıcılarını devralır (00 P4).
- **Değişenler:**
  - 11-deep §14 (snap satırı → P4);
  - CLI-1.22'nin başlığı;
  - 08-deep Q6 (işaretlendi);
  - "Deneme S8" maddesi (snap yalnız CI'da derlenir);
  - "Test T-2.7" (not);
  - ana plan Q28.

## 6. Protokol: hub, CLI ve MCP için tek şema kaynağı

**Karar:** tek kaynak, depoda durur, kod ondan üretilir. Elle yazılmış kopyalara izin yok.

```
schema/
  hub/envelope.json      Hello, Welcome, Call, Result, Event, Ack, Bye, Chunk, ErrorCode (+ x-cli-word, x-exit)
  hub/ops/<area>.json    alan başına bir dosya; her işlem: name, grant, agents, agentsIf, tool (MCP adı),
                         cli (komut yolu | {"none": neden} | {"local": true}), args, data, events, errors, since, feature
  hub/events.json        chat.delta, chat.list, ask, askDone, term.output, term.exit, changes.updated, update.progress, …
  chat-items.json        öğe türleri, hafif/tam biçimler, items-ui sürümü
  cli-output.v1.json     CLI'nin Rust çıktı türlerinden (schemars) üretilir, depoya konur
  review-ledger.json     defter kayıtları (04-deep §4)
  island-bridge.json     uygulama ↔ ada mesajları (03-deep §4; hub protokolü değil, aynı üretici)
  update-feed.v1.json    imzalı akış (08-deep §3.8)
```

- **Üretim (`cargo xtask schema`)** şunları çıkarır:
  - `faustian-proto` (Rust: uygulama, CLI, `faustian-mcp`, `faustian-term`);
  - hub'ın JS doğrulayıcıları;
  - telefonun TypeScript kodu;
  - adaların `.d.ts` dosyaları;
  - MCP araç listesi (`tool` alanından);
  - CLI'nin üretilen komutları (`cli` alanından);
  - `exit.rs` (`ErrorCode`'dan);
  - `docs/protocol.md`.
- **CI kontrolleri:**
  - `xtask schema --check` (kopma yok);
  - `ops_coverage` (her işlemin bir `cli` bloğu var, 11 §1);
  - `schema-compat` (`v` / `protocol` aynı kaldıkça hiçbir işlem ya da alan silinmez, türü değişmez; işlemler ancak 2 küçük sürüm boyunca "kullanımdan kalkacak" denildikten sonra silinir; telefonun ya da v2 eşinin gönderdiği işlemler hiç silinmez);
  - JS/Rust/TS altın çözme testi (T-1.3);
  - P1 boyunca `link/ops.js` ile JSON'un karşılaştırılması.
- **Sürümleme:** `protocol` = 4. Yalnız mevcut bir mesajın anlamı değişirse artar. İsteğe bağlı alanları `features` açar. CLI çıktısında `v` = 1.
- **Burada kesinleşen adlar:**
  - Ajan değişiklik kümeleri için **`changes.*`**: `changes.list`, `changes.get`, `changes.diff`, `changes.watch`, `changes.decide`, `changes.lease`, `changes.release`, `changes.observe`, `changes.record.begin`, `changes.record.end`. 04-deep bunlara `review.*` demişti, ama v2'de proje maddeleri için `review.start` ve `review.submit` zaten var.
  - Yetkiler: **`changes`** (okuma; ajanlarda var) ve **`changesDecide`** (ajanlarda varsayılan olarak yok).
  - **`ui.open`**, 04'ün `editor.open` ve 11'in `chat.reveal` işlemlerinin yerine geçer.
  - **`accounts.signin`** (bir `faustian-term` terminali döner), 11'in `account.loginCommand` işleminin yerine geçer.
  - **`usage.get`** ve **`usage.history`**, 11'in `usage.query` işleminin yerine geçer.
  - **`agent.sessions`**, 11'in `chats.history` işleminin yerine geçer.
  - **`mcp.clients.*`**, 11'in `mcpClients.*` işlemlerinin yerine geçer.
  - **`hub.config.*`**, `settings.*` içine `hub.*` anahtarları olarak girer.
  - **`docker.execCommand`** kalktı; `docker shell` = `term.open{purpose:"docker"}`.
  - **`ask` / `askDone`** olayları izin kartlarını ve soruları taşır. CLI'nin `permission.opened` / `.closed` adları bunlar için filtre takma adıdır.
  - **Crate'ler:** tek istemci kütüphanesi `faustian-link` (05'in `faustian-hub-client`'ı).
  - **Sıra numaraları:** `seq` abonelik başınadır ve hub'ın bir `epoch` değeri vardır (05 §3.7). CLI bu `seq`'i yazar ve `--since EPOCH:SEQ` ile kaldığı yerden devam eder.
- **Yerel komutlar** (`diff`, `migrate *`, `version`, `completion` ve hub çalışmıyorken `update check`) `cli.local: true` satırlarıdır. Böylece kapsam testi onları da görür.

### Tur 2 belgelerinin istediği yeni işlemler

| Alan | Yeni işlemler (yetki) | İsteyen | CLI |
|---|---|---|---|
| Hub | `hub.ops` (read), `hub.upgrade`, `hub.stop`, `hub.restart`, `hub.logs`, `hub.metrics` (hub); `hub.status` genişletildi; `events.subscribe` (read) | 05 §3.5, 11 §7.3 | `daemon …`, `schema ops`, `events` |
| Sohbetler | `chats.subscribe`, `chat.subscribe`, `chat.unsubscribe`, `chat.page`, `chat.body`, `chat.find` (read); `chat.queue.list/remove/steer`, `chat.upload` (message); `chat.sleep/wake/restart`, `chat.close`, `chat.rename` (control); `chat.handover` (start); `chat.export`, `chat.link` (read/control); `agent.sessions` (read); `permissions.list` (read); `ask.answer` (permissions) | 05, 11 | `chat …`, `perm …` |
| Hesaplar ve ajanlar | `accounts.signin` (control); `account.add/remove/update/logout` (control); `usage.get`, `usage.history` (read); `agents.tools`, `agents.install`, `agents.doctor` | 05, 11 | `account …`, `usage`, `agent …` |
| Terminaller | `term.open`, `term.list`, `term.attach`, `term.input`, `term.resize`, `term.signal`, `term.close`, `term.wait` (terminal; salt okunur bağlanma: read) | 05 §6 | `term …` |
| MCP | `mcp.status` (read); `mcp.clients.list/add/change/remove` (hub); `mcp.servers.list/set` (control) | 05 §5, 11 | `mcp …` |
| Telefonlar | `phone.pair`, `phone.list`, `phone.revoke`, `phone.rename`, `phone.access`, `phone.addresses`, `phone.config` | 05, 11 §11 | `phone …` |
| Ayarlar | `settings.list/get/set/unset/schema/import/export` | 11 | `settings …` |
| Değişiklik kümeleri | `changes.*` (yukarıda), `editor.apply` (`edit`), `editor.claim/release` (ui rolü) | 04 §4.4 | `changes …`, `diff` |
| Arayüz | `ui.status`, `ui.actions`, `ui.wait` (read); `ui.tree` (`ui.read`); `ui.open`, `ui.focus`, `ui.close`, `ui.layout`, `ui.run`, `ui.keymap`, `ui.preview.open/back/reload` (`ui`); `ui.screenshot`, `ui.preview.shot` (`ui.screen`) | 03 §9 | `open`, `ui …`, `preview …` |
| Taşıma, güncelleme, çökmeler | `migrate.plan/import/status/adopt/rollback` (yerel + hub); `jobs.move`; `update.status/check/apply/pause/resume/cancel/channel` (+ `update.progress` olayları); `crash.list/show/send/delete` | 08 §4.4 | `migrate …`, `job move`, `update …`, `crash …` |
| Tarayıcı | mevcut `browser.*` işlemleri, terminalden çağıranlar için `--chat` ile bir `browser` yetkisi alır | 11 Q8 | `browser …` |
| v2 tarafı | `v2.export` (V2G sürümünde) | 08 §2.9 | — |

Yeni yetkiler: `ui`, `ui.read`, `ui.screen` (03); `terminal`, `hub` (05); `edit`, `changes`, `changesDecide` (04, adları değişti); terminalden çağıranlar için `browser` (11). Yeni `ErrorCode`'lar: `NO_WINDOW`, `PROTOCOL`, `CONFLICT`, `LIMIT`, `AUTH`, `MANAGED` ve `DRAINING`. Her birinin CLI kelimesi ve çıkış kodu var (§1).

## 7. CLI birinci sınıf bir iş akışı

Sahip CLI'ye çok önem vermemizi istedi ("cliye çok önem ver"). Ana planlarda ve projede CLI artık D (tasarım) ve fazların yanında kendi başına bir iş akışı:

- **Kurallar (11 §1):**
  - her işlemin bir CLI karşılığı ya da yazılı bir gerekçesi olur; CI bunu kontrol eder;
  - CLI hiçbir zaman hub'ın işini yapmaz;
  - yeni bir işlem tek bir PR'da gelir: şema satırı, hub kodu, CLI komutu, altın test ve eşlik satırı birlikte;
  - pencere yalnız `open`, `preview`, `ui`, `driver` ve `bench` için gerekir.
- **Sahibi:** adı belli bir mühendis; sahip kabul ederse 4. mühendis (sahibe soru 44). `faustian-link` ve `faustian-mcp` da onun.
- **Faz faz:**
  - **P0:** Rust istemci denemesi, v2 altın derlemi, Windows borusu ve çerez, şema dışa aktarımı (hub ile birlikte).
  - **P1:** v2'nin bütün komutları, pencere olmadan çalışan `faustiand` (`daemon run --ephemeral`), servis kurulumu, `term`/`mcp`/`call`/`events`, hesaplar, ayarlar, güncellemeler, kabuk tamamlama, PATH kurulumu, v2 sözleşme takımı ve 3 işletim sisteminde pencere olmadan çalışan E2E hattı.
  - **P2:** `changes`, `diff`, projeler, cihazlar, Docker, tarayıcı, önizleme, QR ile telefon eşleme, sürücü, B19 ve konteynerli `faustian-server`.
  - **P3:** Homebrew, winget ve apt, Türkçe mesajlar ve yayın hattında schema-compat.
  - **P4:** `faustian` adının devralınması.
- **Kapılarda artık CLI satırları da var:**
  - G0: Rust CLI, 3 işletim sisteminde SEA hub ile konuşur;
  - G1: v2 CLI testleri Rust programına karşı geçer, pencere olmadan çalışan hat yeşil, `ops_coverage` yeşil;
  - G2: P2'nin her özelliği CLI'den pencere olmadan çalışır ve B19 tutar;
  - G3: paket yöneticisiyle kurulum çalışır, schema-compat da;
  - G4: ad devralma test edilmiştir.
- **İş miktarı:** CLI görev tabloları yaklaşık 28 kişi-hafta tutuyor (11-deep). Birleştirme işiyle birlikte yaklaşık **6,5 PM**. Tur 1, CLI'yi P1'deki küçük bir maddenin parçası olarak hesaplamıştı.

## 8. İş miktarı ve takvim

Yalnız tur 2 görev tabloları bu beş alan için yaklaşık 186 kişi-hafta (≈ 43 PM) ediyor. Buna birleştirme, telefon uygulaması, işler, Docker ve cihaz ekranları, ajan tarayıcısı, Store işi ve eşlik testleri dahil değil. İki karşılaştırma planın büyüdüğünü gösteriyor:
- **P0 tabloları yaklaşık 38 kişi-hafta (≈ 9 PM)**; tur 1'de bütün P0 için 6 PM vardı;
- **P1 tabloları yaklaşık 85 kişi-hafta (≈ 20 PM)**; tur 1'de bütün P1 için 18 PM vardı.

| Faz | Tur 1 | Tur 2 | Neden |
|---|---|---|---|
| P0 | 2,5–3 ay, ~6 PM | **3–3,5 ay, ~9 PM** | S1–S3, 23 arayüz görevine; S4, 14 göreve bölündü. CLI, hub ve yayın denemeleri eklendi. WPE denemesi ve delta denemesi G0'ı engellemez, P1'in başına kayabilir |
| D | 6–8 hafta, ~2 PM | aynı | — |
| P1 | ~6 ay, ~18 PM | **~7,5 ay, ~22 PM** | CLI akışı (P1'de ~4 PM), sayfalama ve transkript deposu, `faustian-term`, ortak MCP, defter v1, taşıma tanımı, yayın hattı |
| P2 | ~5 ay, ~16 PM | **~5,5 ay, ~17,5 PM** | CLI P2 komutları ve `faustian-server` |
| P3 | ~3,5 ay, ~10 PM | ~3,5 ay, ~10,5 PM | CLI dağıtımı |
| P4 | ~1,5 ay, ~3,5 PM | aynı | — |
| **3.0'a kadar** | ≈ 18–20 ay (3 mühendis), ~60 PM | **3 mühendisle ≈ 21–22 ay; 4 mühendisle ≈ 17 ay; ~65 PM (aralık 50–80)** | |

En hızlı dürüst kaldıraç hâlâ kapsam (00 C9). Sahip kabul ederse şunların her biri zaman kazandırır:
- WPE denemesini ertelemek;
- deltaları GA'dan sonra çıkarmak (sahibe soru 38);
- Homebrew ve winget'i 3.0'dan sonraya bırakmak;
- yerel mesaj yazma kutusunu (composer) dışarıda tutmak.

## 9. 259 görev projeye nasıl girdi

Faustian'ın iş maddesi kodunda **proje başına madde sınırı yok** (`extension/workitems/service.js`). Bir ajanın madde oluşturma çağrısını yalnız kullanıcıya soran yumuşak sınırlar kısıtlar: **çağrı başına 50, sohbet başına 200 madde** (`MAX_PER_CALL`, `MAX_PER_CHAT`). Projeler ekranı madde başına en çok 30 kabul ölçütü ve 50 `blockedBy` girdisi gösterir (`shell/areas/projeler.js`). Projede artık 132 madde var (önceden 76, yeni 56). Hiçbir maddede 30'dan fazla ölçüt, hiçbir kapıda 50'den fazla engelleyici yok.

- **Büyük maddeler (epic):** her yeni madde yaklaşık 1–3 kişi-haftalık bir taslak. Gövdesinde tur 2 alt görevleri yazılı (id, Türkçe başlık, boyut, faz, bağımlılıklar). `## Acceptance` listesinde her alt görevin kabul ölçütleri var; belgedeki tablodan kopyalandı. Bu ölçütlerin çoğu, belgelerde öyle yazıldığı için İngilizce.
- **Etiketler:** her maddenin `flags` alanı fazını (`p0`…`p5`) ve iş akışını (`cli`, `hub`, `editor`, `ui`, `release`, `test`) taşır.
- **Bağımlılıklar:** `blockedBy`, aynı fazdaki bağımlılıkları tutar; görev tablolarından alındı. Fazlar arası sırayı kapılar belirler: her yeni madde kendi fazının kapısını engeller, CLI akışındaki maddeler bir önceki kapıyı bekler.
- **Durum:** her madde `draft: true` ve `todo`; hiçbir şey başlamıyor.

**Yeni maddeler (56):**

| Madde | Başlık | Faz | Boyut | Tur 2 görevleri |
|---|---|---|---|---|
| `gwwwkc` | CLI · `faustian` komutu: her özellik komut satırından (birinci sınıf akış) | akış | L | — (akış maddesi) |
| `nf7db4` | CLI denemeleri: Rust istemci, v2 altın derlemi, Windows borusu ve yerel kimlik çerezi | P0 | S | CLI-0.1, CLI-0.3, CLI-0.4, CLI-0.5 |
| `egt6g1` | CLI çekirdeği: komut ağacı, çıktı katmanı, çıkış kodları ve altın test düzeneği | P1 | M | CLI-1.2, CLI-1.3, CLI-1.19 |
| `b5s5ej` | CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri | P1 | L | CLI-1.4, CLI-1.5, CLI-1.6, CLI-1.8, HUB-35 |
| `zzn1p8` | CLI v2 eşliği II: izin kartları, işler ve bilgisayarlar (-m, ssh://) | P1 | M | CLI-1.7, CLI-1.9, CLI-1.10 |
| `460n92` | CLI daemon ve hub komutları: başsız kip, servis kurulumu, term/mcp/call/events | P1 | M | CLI-1.11, HUB-36 |
| `gw19d6` | CLI yönetim komutları: hesaplar ve kullanım, ayarlar, güncelleme, doctor/whoami/schema | P1 | L | CLI-1.12, CLI-1.16, CLI-1.17, CLI-1.18 |
| `3j15ct` | CLI uygulamayı açma, kabuk tamamlama, man sayfaları ve PATH kurulumu | P1 | M | CLI-1.14, CLI-1.15, CLI-1.22 |
| `ap8j9e` | CLI güvencesi: v2 sözleşme takımı, başsız işlevsel hat, yerel soket sertleştirme | P1 | M | CLI-1.20, CLI-1.21, CLI-1.23 |
| `e5c8ag` | faustian changes: ajan değişikliklerini CLI'den listele, kabul et, reddet, sor, bekle | P2 | L | CLI-2.1, ED-M1-41, ED-M1-42, ED-M1-44 |
| `hsshy9` | faustian diff, open --wait, proje maddesi komutları ve editör CLI sözleşme testleri | P2 | L | ED-M1-40, ED-M1-43, ED-M1-45, CLI-2.2 |
| `rc0bns` | CLI cihaz, Docker, ajan tarayıcısı ve önizleme komutları | P2 | M | CLI-2.3, CLI-2.4, CLI-2.5 |
| `t76b31` | CLI telefon eşleme (QR), sürücü, ajan rehberi ve B19 bütçesi | P2 | M | CLI-2.6, CLI-2.7, CLI-2.8, CLI-2.9 |
| `5xfp0y` | faustian-server paketi, imzalı kurulum betikleri ve konteyner imajı | P2 | M | REL-1.13, CLI-2.10 |
| `5h9ca0` | CLI dağıtımı ve olgunluk: Homebrew, winget, Türkçe mesajlar, şema uyumluluk kontrolü | P3 | S | CLI-3.1, CLI-3.2, CLI-3.4, CLI-3.5 |
| `vs799w` | Deneme: sohbet sayfalama prototipi ve tek protokol şeması hattı | P0 | M | HUB-04, HUB-06, CLI-0.2 |
| `vbcdsh` | Protokol crate'leri ve faustiand yaşam döngüsü: faustian-proto, faustian-link, tek kopya | P1 | L | HUB-10, HUB-11, HUB-12, CLI-1.1 |
| `zzweap` | faustiand tel katmanı ve gözlem: çerçeveler, şeritler, parçalama, hub doctor | P1 | M | HUB-13, HUB-39 |
| `srhsf7` | Transkript deposu ve sayfalama: chat.subscribe/page/body/find, deltalar, devam | P1 | L | HUB-16, HUB-17, HUB-18, HUB-19 |
| `vax89e` | Sayfalama istemcilerde: telefon, sohbet adası, eski telefon yolu, geri basınç | P1 | L | HUB-20, HUB-21, HUB-22, HUB-37, HUB-40 |
| `ptvskp` | Oturum durum makinesi, izin kartları v3, kalıcı kuyruk ve limit/bakiye | P1 | L | HUB-23, HUB-24, HUB-25, HUB-26 |
| `nn6yff` | Hesap devri, çökme kurtarma ve yerinde güncelleme | P1 | M | HUB-27, HUB-28, HUB-29 |
| `mnn733` | Deneme S4-b: seçmeli geri alma, apply_at, defter yeniden oynatma ve fuzz | P0 | L | ED-S4-05, ED-S4-06, ED-S4-10, ED-S4-12 |
| `8s4v35` | Deneme S4-c: tree-sitter, 1 GB görüntüleyici (pread), yazma gecikmesi sondası ve S4 raporu | P0 | L | ED-S4-08, ED-S4-09, ED-S4-11, ED-S4-13, ED-S4-14 |
| `kzejng` | İnceleme defteri v1 (hub yazar) ve changes.* işlemleri şemada | P1 | M | ED-M1-29, ED-M1-39 |
| `bs7gmf` | Tampon dayanıklılığı: geçmiş sıkıştırma, kodlama, atomik kayıt, kurtarma, IME | P2 | L | ED-M1-05, ED-M1-06, ED-M1-07, ED-M1-08, ED-M1-09 |
| `43wc51` | Seçimler ve çoklu imleç komutları | P2 | M | ED-M1-10, ED-M1-11, ED-M1-12 |
| `xk8jwj` | Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve yapı servisleri | P2 | L | ED-M1-15, ED-M1-16, ED-M1-17, ED-M1-19 |
| `dcsbn3` | Paketli 20 dilin gramerleri ve lisans manifesti | P2 | M | ED-M1-18, ED-M1-20 |
| `3j3yhc` | Büyük dosya görüntüleyici (pread) ve boyut kademeleri | P2 | M | ED-M1-21, ED-M1-22, ED-M1-23 |
| `kyppq9` | Dosya izleyici ve DiskSync: diskten yeniden yükleme, çakışma | P2 | M | ED-M1-24, ED-M1-25 |
| `wvqdbr` | kod_diff: belirlenimli diff, artımlı diff ve git tabanları | P2 | M | ED-M1-26, ED-M1-27, ED-M1-28 |
| `z8sqwq` | Hub tarafı inceleme: blob deposu, ACP gözlem kaydı, yol talebi ve kiralama | P2 | L | ED-M1-30, ED-M1-31, ED-M1-35 |
| `avj5r5` | Yeniden oynatma, ReviewStore, atıf ve red bildirimi | P2 | L | ED-M1-32, ED-M1-33, ED-M1-34, ED-M1-36 |
| `p7tnh0` | Yan yana diff, ajan işaretleri ve satır içi çakışma bloğu | P2 | M | ED-M1-51, ED-M1-52, ED-M1-53 |
| `epykpd` | Görüntü haritası ve editör görünümü (GPUI) | P2 | L | ED-M1-46, ED-M1-47, ED-M1-48 |
| `p82967` | Editör ölçüm senaryoları ve PR komut sayımı (B4a–B4c, B20–B24) | P2 | S | ED-M1-55, ED-M1-56 |
| `k848at` | LSP özellikleri I: tanılar, hover, tanıma git, başvurular, tamamlama | P3 | L | ED-M1-63, ED-M1-64, ED-M1-65 |
| `8h49b6` | LSP özellikleri II: yeniden adlandırma, ipuçları, faustian check, gerçek sunucu testleri | P3 | L | ED-M1-66, ED-M1-67, ED-M1-68, ED-M1-69 |
| `p62aa8` | Deneme S1-b: odak devri, IME ve pano matrisi, dondurma, Wayland için WPE ve S1 raporu | P0 | L | UI-S1.5, UI-S1.7, UI-S1.8, UI-S1.9, UI-S1.11 |
| `v57vpn` | Belirteç hattı, zorunlu a11y/test_id'li bileşenler, tema ve i18n | P1 | M | UI-1.1, UI-1.2, UI-1.3, UI-1.29 |
| `9k7wqw` | Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölme kuralı | P1 | M | UI-1.7, UI-1.8 |
| `00fyzh` | Eylem kaydı, VS Code tabanlı kısayol motoru ve keymap.json | P1 | L | UI-1.9, UI-1.10, UI-1.11 |
| `gymy0f` | Komut paleti ve bildirim/onay/seçici bileşenleri | P1 | M | UI-1.12, UI-1.13 |
| `3d71k6` | Ada yöneticisi (canlı/ılık/donuk, bütçe) ve köprü v1 şeması | P1 | M | UI-1.14, UI-1.16, UI-1.31 |
| `3n1by1` | Ada çökme kurtarma ve dondurma hizmeti | P1 | M | UI-1.15, UI-1.20 |
| `n0da5z` | Bekleyenler (⌘I), kullanıcı önizleme bölmesi ve FrameSurface | P1 | M | UI-1.21, UI-1.22, UI-1.23 |
| `p6ps4v` | UiControl, hub'da ui.* işlemleri ve faustian ui komutları | P1 | M | UI-1.24, UI-1.25 |
| `vzc23z` | Erişilebilirlik iskeleti: AccessKit ağacı ve canlı bölgeler | P1 | S | UI-1.28 |
| `wbs1te` | Deneme: sürdürülebilir güncelleyici, dosya başına delta ve çökme yakalama | P0 | M | REL-0.4, REL-0.5, REL-0.6 |
| `gehhva` | Üretim sürüm hattı: hedef başına yayın, üç Mac havuzu, imzalama ve noter | P1 | L | REL-1.1, REL-1.2, REL-1.3 |
| `3r3s9w` | Hazırla-değiştir kurulumu ve delta güncellemeleri | P1 | M | REL-1.7, REL-1.8 |
| `xq2je7` | Çökme raporlama (onaylı, temizlenmiş) ve sembol yükleme | P1 | S | REL-1.9, REL-1.10 |
| `z3gr7n` | Preview paketleri ve sürüm duman testleri: Linux tar, MSIX, altı hedef | P1 | M | REL-1.11, REL-1.12, REL-1.14 |
| `nxx60h` | Taşıma: VS Code durumu ve ayarları, Store ayarları, gizli değerler | P1 | M | MIG-1.4, MIG-1.5, MIG-1.6 |
| `f49pby` | Taşıma güvencesi: iş taşıma, ek-yalnız kural denetimi, migrate komutları, devir provası iskeleti | P1 | L | MIG-1.7, MIG-1.8, MIG-1.9, MIG-1.10 |

**Görev eklenen mevcut maddeler (birleştirildi):**

| Madde | Başlık (düzenlemeden sonra) | Tur 2 görevleri |
|---|---|---|
| `nbhdjh` | Deneme S5: uygulama paketinde Node hub ve Rust faustian-mcp | HUB-01, HUB-02, HUB-05 |
| `cdm56e` | Deneme S6: faustian-term ile PTY ve giriş kartı | HUB-03 |
| `b353bx` | faustiand: oturumlar hub'a taşınır, UI protokolü v4 | HUB-14, HUB-15, HUB-30 |
| `g19yb1` | Ortak faustian-mcp (Rust) ve tek ikili: `faustian mcp` | HUB-31, HUB-32, CLI-1.13 |
| `b02v7z` | faustian-term: terminaller hub'da, giriş kartı ve terminal paneli | HUB-33, HUB-34, UI-1.32 |
| `j66e58` | Test T-1.3: v2 hub ve oturum testleri faustiand'a; şema altın testi | HUB-38 |
| `nyy0ch` | Deneme S4: editör çekirdeği (rope, çapalar, çoklu imleç) | ED-S4-01, ED-S4-02, ED-S4-03, ED-S4-04, ED-S4-07 |
| `3j7e6v` | Editör çekirdeği M1: tampon API'si, kullanıcı geri alma ve seçmeli geri alma | ED-M1-01, ED-M1-02, ED-M1-03, ED-M1-04 |
| `kf6mbg` | Ajan incelemesi: parça parça kabul · ret · sor | ED-M1-13, ED-M1-14, ED-M1-49, ED-M1-50 |
| `npw0wm` | Dosya ağacı, dosya bulucu ve proje araması | ED-M1-37, ED-M1-38, ED-M1-54 |
| `tk0f9a` | Test T-2.3: tampon için özellik testleri ve fuzzing | ED-M1-57, ED-M1-58 |
| `kr8nm0` | LSP istemcisi ve dil sunucusu kaydı | ED-M1-59, ED-M1-60, ED-M1-61, ED-M1-62 |
| `63sd4d` | Deneme S1: GPUI penceresinde web görünümü adası | UI-S1.1, UI-S1.2, UI-S1.3, UI-S1.4, UI-S1.6 |
| `yf99c9` | Test T-0.1: sürücü (driver) denemesi | UI-S1.10 |
| `zna5th` | Deneme S2: GPUI ile ekran okuyucu | UI-S2.1, UI-S2.2, UI-S2.3, UI-S2.4, UI-S2.5, UI-S2.6 |
| `psd1cs` | Deneme S3: bugünkü kabuk ve altı sohbet, bölme başına ayrı web görünümünde | UI-S3.1, UI-S3.2, UI-S3.3, UI-S3.4, UI-S3.5, UI-S3.6 |
| `pwfs1v` | Pencere, üst çubuk, komut çubuğu, ayarlar, tuşlar | UI-1.4, UI-1.5, UI-1.6, UI-1.30 |
| `wzrxzy` | Bugünkü kabuk ve sohbetler web adasında | UI-1.17, UI-1.18, UI-1.19 |
| `amv2br` | Test T-1.4: E2E Harness, sahneler ve ilk işlevsel senaryolar | UI-1.26, UI-1.27 |
| `y92dkr` | Deneme S8: imzalı yayın hattı | REL-0.1, REL-0.2, REL-0.7 |
| `2n1p85` | Deneme S9: MSIX breakaway | REL-0.3, REL-0.8 |
| `xbk5ff` | v2 koruma sürümü V2G (ilk açık v3 derlemesinden önce yayında) | V2G-1, V2G-2, V2G-3, V2G-4, V2G-5, MIG-0.1 |
| `057pss` | Faustian Preview kimliği ve içe aktarıcı | MIG-1.1, MIG-1.2, MIG-1.3 |
| `6z0rqg` | Güncelleyici: imzalı akış, kanallar, sürdürülebilir indirme ve ilerleme | REL-1.4, REL-1.5, REL-1.6 |
| `4htd99` | deb deposu, Store başvurusu ve v2 yuvaları listesi | CLI-3.3 |
| `11vxf7` | İçe aktarma sihirbazı ve kapsam raporu | CLI-3.6 |
| `tcyt4n` | v2 kimliklerini devral | CLI-4.1 |
| `638v8a` | Hub'ı modül modül Rust'a taşı | CLI-5.1 |

## 10. Sahibin kararları (sade Türkçe)

Tur 2'den kalan bütün açık sorular aşağıda tek bir listede. Her sorunun yanında önerdiğimiz yanıt var. ★ işaretli soruların G0'dan önce yanıtlanması gerekiyor. Önerilen yanıtı kabul etmek için "kabul" demeniz yeterli. Bu belgede verilen kararlar da (çıkış kodları, adlar, bütçe numaraları, snap) önerilen yanıtlar olarak bu listede yer alıyor.

**CLI (`faustian` komutu)**
1. ★ **Ajanların kod değişiklikleri (inceleme defteri) uygulamada değil, hub'da (`faustiand`) tutulsun mu?** → **Evet.** Böylece inceleme ve kabul uygulama kapalıyken de yapılabilir: CLI'den, telefondan ya da sunucudan. Hub'da tutulmazsa pencere olmadan inceleme yapılamaz. (11 S1, 04)
2. **Pencere olmadan çalışan sürüm (`faustian-server`) ne zaman herkese açılsın?** → **Tarball ve konteyner P2'de, Homebrew, apt ve winget P3'te.** (11 S2)
3. **Terminalden gelen ve kimsenin onaylayamadığı komutlar için ek bir onay ayarı (`faustian.cli.confirmControl`) olsun mu?** → **Evet. Varsayılanı "hiç sorma" olsun (v2 gibi); ortak makineler için belgelerde "her zaman sor" önerilsin.** (11 S3)
4. **CI için `--on-permission reject` olsun mu? Bilerek "hepsine izin ver" seçeneği olmasın mı?** → **Evet**, "hepsine izin ver" seçeneği olmasın. (11 S4)
5. **Başka bir bilgisayardaki Faustian'a doğrudan bağlanmanın tek yolu SSH mi olsun (CLI için yeni bir ağ kapısı açılmasın)?** → **Evet.** Eşleştirilmiş bilgisayarlarda `-m` bugünkü gibi çalışmaya devam eder. (11 S5)
6. **Komutlar isim–fiil düzeninde olsun mu (`faustian chat send`), v2'deki komutlar da kalıcı takma ad olarak kalsın mı?** → **Evet.** (11 S6)
7. **CLI ile MCP yardımcısı aynı program olsun mu (`faustian mcp` / `faustian-mcp`)?** → **Evet.** Bir derleme, bir imza ve disk alanı kazanılır. (11 S7)
8. **Terminalden bir ajanın tarayıcı sayfası sürülebilsin mi (`browser … --chat`)?** → **Evet**, demo ve testler için. Kartta "terminalden sürülüyor" yazar. (11 S8)
9. **CLI mesajları P3'ten itibaren Türkçe de olsun mu?** → **Evet.** JSON, hata kodları ve çıkış kodları çevrilmez. (11 S9)
10. **Kullanıcılar kendi CI senaryolarını yazabilsin diye sahte ajan dağıtılan sürümde de olsun mu?** → **3.0'da hayır**, yalnız test derlemelerinde olsun. (11 S10)
11. **Bütün komutlar için tek çıkış kodu tablosu (11 §4.4) kabul mü?** → **Evet**: 9 pencere yok, 10 sürüm uyuşmazlığı, 11 çakışma, 12 hesap limiti, 13 yeniden giriş gerekli, 124 zaman aşımı. (bu belge §1)
12. **Ajan değişikliklerinin komutları `faustian changes …` adıyla mı olsun?** v2'deki `faustian reject` komutu izin kartını reddediyor; o yüzden en üst düzeyde `accept` ve `reject` kullanılmaz. → **Evet.** (bu belge §2)

**Editör ve inceleme**
13. ★ **Yazma bütçesi (B4) üçe bölünsün mü?** İşlemci süresi ≤ 2 ms; 120 Hz ekranda ≤ 10 ms; 60 Hz ekranda ≤ 18,7 ms. → **Evet.** Bugünkü "≤ 10 ms" tanımını 60 Hz ekranda hiçbir uygulama tutturamaz. (04 S1)
14. **Yeni bütçelerden B22 (hepsini incele) ve B23 (ajanın yazdığı parçanın ekranda görünmesi) G2'de kesin kapı, B20, B21 ve B24 hedef olsun mu?** → **Evet.** (04 S2)
15. **Ajanlar inceleme kararı veremesin mi (yetki varsayılan olarak kapalı, istenirse sohbet başına açılsın)?** → **Evet.** (04 S3)
16. **Kimin yaptığı bilinmeyen dış değişiklikler (biçimlendirici, git, başka bir editör) kendiliğinden kabul edilip yalnız kaydedilsin mi?** → **Evet**; bunları incelemek isteyen için bir ayar olsun. (04 S4)
17. **Kararı verilmiş değişiklik kümeleri 14 gün saklansın, defter en çok 1 GB olsun, bekleyenler hiç kendiliğinden silinmesin mi?** → **Evet.** (04 S6)
18. **Bir parça reddedilince ajana varsayılan olarak haber verilsin mi (turu bitince kuyruğa giren bir mesajla)?** → **Evet**, kapatmak isteyen için bir ayar olsun. (04 S7)
19. **8–50 MB arası dosyalarda yalnız ekrandaki kısım renklendirilsin mi (bütün dosyanın ana hattı ve katlaması olmadan)?** → **Evet**; sınırı S4'ün ölçtüğü bellek rakamları belirler. (04 S8)
20. **`faustian changes record` (CI'daki ya da Faustian dışındaki araçların değişiklikleri de incelemeye düşsün) ilk sürümde mi gelsin?** → **Evet, M1'de.** Yaklaşık 4 gün sürer. (04 S9)

**Hub, oturumlar ve terminaller**
21. **Çalışan bir tur varken güncelleme gelirse ne olsun?** → **Tur bitene kadar beklensin**, kullanıcıya bir de "Şimdi güncelle" düğmesi sunulsun. (05 S1)
22. **`faustiand` bilgisayar açılınca başlasın mı (telefon ve bildirimler uygulama kapalıyken de çalışsın diye)?** → **Evet, ama isteğe bağlı olsun**: Telefon ayarlarında bir düğme, varsayılanı kapalı. CLI'de karşılığı `faustian daemon service install`. (05 S2)
23. **Telefonlar için barındırılan bir aktarma sunucusu 3.0'da olsun mu?** → **Hayır, 3.0'dan sonra.** Şimdilik yerel ağ ve Cloudflare yeterli. (05 S3)
24. **MCP-over-ACP henüz bir taslak; ajan destekliyorsa kullanılsın, desteklemiyorsa HTTP'ye mi düşülsün?** → **Evet**, bir özellik bayrağının arkasında. (05 S4)
25. **Aynı araçta hesap değiştirmek için oturum dosyası hesaplar arasında kopyalansın mı, yoksa yalnız devir (özet ya da transkript) mi kullanılsın?** → **Yalnız devir.** Dosya kopyalamak belgelenmemiş bir yol ve kolay bozulur. (05 S5)
26. **Telefonda ve diğer bilgisayarlarda terminal olsun mu?** → **P3'te yetkiyle salt okunur görüntüleme olsun, yazma 3.0'dan sonra gelsin.** Bu, tur 1'deki "3.0'da yok" yanıtını değiştiriyor; terminaller artık hub'da. (05 S6)
27. **Hesap limiti sıfırlanınca kuyrukta mesajı olan sohbetler kendiliğinden yeniden denensin mi?** → **Evet**; yeniden deneme olunca bir bildirim gösterilsin. (05 S7)
28. **Sohbetlerin bir kopyası (araç çıktıları dahil) diskte, `~/.faustian` altında tutulsun mu?** → **Evet.** Dosyaları yalnız siz okuyabilirsiniz; sohbet silinince onlar da silinir. Kapalı sohbetler varsayılan olarak 30 gün tutulur, bu süre ayardan değişir. (05 S8)

**Arayüz**
29. ★ **Görünen her sohbet bölmesi kendi web görünümünde açılsın mı (en çok 6), tek ortak görünüm yerine?** Ölçüm: macOS'ta sohbet başına yaklaşık 13 MB daha fazla bellek. → **Evet.** Tasarımdaki ızgara bunu gerektiriyor ve kopyala/yapıştır sorununu çözüyor. Gerçek sohbet R-mac'te 35 MB'ı aşarsa yedek plan yerel sohbet görünümü. (03 S1)
30. **Linux'ta Wayland'de, adalar açıkken uygulama XWayland ile mi çalışsın (v3.0 için)?** → **Evet.** Wayland'e özgü yol (WPE) G0'da S1'in sonucuna göre kararlaştırılır. (03 S2)
31. **En düşük macOS sürümü ne olsun?** → **macOS 13.** macOS 13'te önizleme için ayrı tek bir varsayılan depo kullanılır. (03 S3)
32. **⌘K komut paleti olsun, VS Code'un ⌘K ile başlayan kısayolları da boş paletten tamamlansın mı?** → **Evet.** (03 S4)
33. **Ajanlar (MCP üzerinden) arayüzün ekran görüntüsünü alabilsin ya da arayüz ağacını okuyabilsin mi?** → **Varsayılan olarak hayır**; sohbet başına yetki verilerek açılabilsin. (03 S5)
34. **Diğer bilgisayarlara arayüz yetkisi (`ui`) varsayılan olarak kapalı olsun, her eş için ayrıca açılsın mı?** → **Evet.** (03 S6)
35. **Sohbet yazma kutusu v3.0'da yerel mi olsun?** → **Hayır.** Yalnız S1/S3'teki IME ve pano testleri başarısız olursa yerel yapılsın. (03 S7)
36. **MPL-2.0 lisanslı crate'ler (örneğin palet için `nucleo-matcher`) izin listesine girsin mi?** → **Evet.** MPL yalnız dosya düzeyinde etkili ve MIT ürüne uyuyor; `cargo-deny` listesine yazılsın. (03 S8)

**Yayın, güncelleme ve taşıma**
37. ★ **Sürüm derlemeleri için ayrı bir Apple silikon Mac mini alınsın mı (ölçüm makinesi R-mac'ten ayrı)?** → **Evet, P0'da alınsın.** GitHub'ın Intel Mac makineleri 2027'de kalkıyor ve arm64 kuyruğu saatlerce bekletebiliyor. Kiralık bulut Mac de fiyatlanabilir. (08 S1)
38. **Delta güncellemeler (yalnız değişen parçaları indirmek) P1'de mi gelsin?** → **Evet, P1'de.** İndirmeyi tam boyutun %12–40'ına düşürüyor; yavaş bağlantıda 11 dakika beklemiştiniz. Takvim sıkışırsa 3.0 sonrasına bırakılabilir. (08 S2)
39. **Güncelleme dosyaları yalnız GitHub'da mı dursun?** → **Evet.** Ama dosya biçiminde ikinci bir sunucu (ayna) için yer hazır olsun. (08 S3)
40. **Çevrimdışı kök anahtar nasıl saklansın?** → **Sizde duran bir donanım anahtarında, ayrıca güvenli bir yerde kâğıt yedekle.** (08 S4)
41. **Çökme raporları Sentry'ye gitsin mi (yığın izlerini üçüncü bir taraf görür)?** → **Evet.** Bellek dökümü (minidump) yalnız her rapor için ayrıca onay verilince gider. Raporlar temizlenir: ev klasörü, jetonlar ve sohbet metni çıkarılır. (08 S5)
42. **Linux'ta beta boyunca ayrı bir `faustian-preview` snap'i olsun mu, yoksa P4'e kadar yalnız tarball mı?** → **P4'e kadar yalnız tarball** (P3'ten itibaren deb de var). Snap CI'da derlenip denenir, P4'te v2'nin `faustian` snap adıyla yayımlanır. (08 S6; bu belge §5)
43. **Sunucular ve CI için `install.sh | sh` resmi kurulum yolu olsun mu?** → **Evet**, imza denetimiyle. (08 S7)
44. ★ **Takvim ve ekip:** tur 2'deki ayrıntıyla emek yaklaşık 65 kişi-aya çıkıyor. Bu, 3 mühendisle yaklaşık 21–22 ay, 4 mühendisle yaklaşık 17 ay demek. Ne yapalım? → **P1'den itibaren 4. bir mühendis alalım; CLI ve hub istemcisi akışının sahibi olsun.** Ayrıca **B19 (CLI) ve B27 (telefonda büyük sohbetin ilk ekranı ≤ 1 sn)** G2'de kesin kapı olsun. Daha hızlı bitirmek istersek yol kapsamı küçültmek (bu belge §8). (bu belge §7–8)
45. **Windows zip sürümü "ileri düzey" diye işaretlensin ve kullanıcılar Store'a yönlendirilsin mi? S9 iyi sonuç verirse (A) Store'da Windows 10 geri gelsin mi?** → **İkisine de evet.** Bir de, v2 güncelleyicisine ilerleme çubuğu ve kaldığı yerden sürme (V2G-5) **v3'ü beklemeden, şimdi** yapılsın mı? → **Evet.** Bu, v2'ye yapılacak küçük bir düzeltme. (08 S8, S9; bu belge R2-7)

---

## Kaynaklar

Bu belge yalnız plan dosyalarına dayanır. Her plan dosyası kendi birincil kaynaklarını (URL'ler) ve okuduğu v2 dosyalarını listeler.
- Tur 2: `plan/11-cli-deep.md`, `plan/04-editor-core-deep.md`, `plan/05-agents-terminal-hub-deep.md`, `plan/03-ui-stack-deep.md`, `plan/08-platforms-release-deep.md`.
- Tur 1: `plan/00-master-plan.md`, `plan/01`–`plan/10`.
- Madde biçimi ve ajanların madde oluşturma sınırları v2'nin `extension/workitems/{frontmatter.js, model.js, service.js}` ve `extension/shell/areas/projeler.js` dosyalarından okundu (yalnız okundu).
- Snap classic confinement incelemesi: https://snapcraft.io/docs/classic-confinement
