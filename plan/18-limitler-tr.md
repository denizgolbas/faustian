# 18 · Limitler: her limit her yerden ayarlanır

Sahibin kararı (24 Aralık 2026): "Her limit kullanıcı tarafından her yerde ayarlanabilir ve MCP'den Faustian'a yapması da söylenebilir."

Bu belge v2'nin ve v3 planının bütün limitlerini, eşiklerini ve bütçelerini tek tabloda toplar. Bunların hepsi faustiand'daki **limit kaydında** durur. Kaydı kuran madde `0zx3k0`'dır: "Limit kaydı: tek tablo, Ayarlar/CLI/MCP/telefon, geçmiş ve geri alma" (P1). İlke metni plan/00 §1'de ve plan/13'te, seçici ilkesinin yanında.

## 1. Her limit için ortak kurallar

- **Nereden değişir:**
  - Ayarlar (Limitler sayfası);
  - CLI: `faustian limit get [ad]`, `faustian limit set <ad> <değer>`, `faustian limit reset <ad>`, `faustian limit history [ad]`;
  - telefonun ayarları (ilgili limitler için);
  - MCP araçları `get_limits` ve `set_limit`.
- **Ne görünür:** her yüzeyde şu anki değer, varsayılan, güvenli aralık ve birim.
- **Aralık dışı değer:** izin verilen aralık söylenerek reddedilir. Sessiz kırpma yoktur.
- **Ne zaman uygulanır:** değişiklik yeniden başlatmadan uygulanır.
- **Kayıt:** her değişiklik limit geçmişine yazılır: kim, nereden, eski ve yeni değer, onay yolu. Her satır tek komutla geri alınır.

## 2. Sınıflar

| Sınıf | Anlamı | Sahip | Ajan (MCP `set_limit`) |
|---|---|---|---|
| **N** · nötr | Hız, görünüm, rahatlık | Her yerden, hemen | Hemen değiştirir |
| **K** · koruyucu | Harcama ve kota, hız sınırı, onay eşiği, hassas veri saklama | Her yerden, hemen | Sıkılaştırma hemen. Gevşetme için sahibin kartta onayı ya da §4'teki "sahip yazdı" yolu gerekir. |
| **G** · güvenlik | Eşleme, süre dolması, otomatik onay, dosya erişimi, çökme raporu gönderimi | Her yerden, hemen | Sıkılaştırma hemen. Gevşetme **her zaman** kart ister; "sahip yazdı" yolu yetmez. |

Bu kural plan/13'teki "ajan kendine fazlasını veremez" kuralıyla aynıdır. Hakem kuralı da budur.

## 3. Tablo

| Ad (kayıt anahtarı) | Varsayılan | Güvenli aralık | Birim | Nerede uygulanır | Sınıf | Kaynak · madde |
|---|---|---|---|---|---|---|
| **Ajanlar ve MCP** | | | | | | |
| `agents.autoRelay` (ajanlar arası art arda otomatik mesaj) | 8 | 1–50 | mesaj | hub, MCP | K | v2 extension.js · ptvskp |
| `agents.messagesPerHour` | 30 | 1–500 | mesaj/sa | MCP | K | v2 mcp-server/window.js · ptvskp |
| `agents.waitingReplies` | 4 | 1–20 | mesaj | MCP | K | v2 · ptvskp |
| `agents.startsPerAgent` | 3 | 0–20 | ajan | MCP start_agent | K | v2 · ptvskp |
| `agents.nestedStart` (ajanın açtığı ajan ajan açabilir mi) | sor | sor / hayır | seçim | MCP | G | v2 2.0-b12 · ptvskp |
| `agents.treeCheck` (hub soketine bağlanan süreç ajan ağacındaysa ya da belirlenemezse ajan kuralı) | açık | açık / kapalı | seçim | hub | G | plan/13 karar 3 · o29j8t |
| `agents.sameWorkHourly` | 200 | 10–2000 | mesaj/sa | aynı iş | K | v2 · g19yb1 |
| `agents.sameWorkStarts` | 20 | 0–100 | ajan | aynı iş | K | v2 · g19yb1 |
| `agents.groupStarts` | 30 | 0–200 | ajan/sa | hesap grubu | K | v2 · ptvskp |
| `agents.groupRunning` | 12 | 1–64 | ajan | hesap grubu | K | v2 · ptvskp |
| `agents.askTimeout` (İzin verilsin mi? cevapsız red) | 120 | 30–3600 | sn | kart | K | v2 REACH_ASK · ptvskp |
| `agents.denyCooldown` | 10 | 0–120 | dk | red sonrası | K | v2 DENY_FOR · ptvskp |
| `mcp.agentsMayStart` | açık | açık / kapalı | seçim | MCP | G | v2 ayar · g19yb1 |
| `mcp.sameWorkFree` | açık | açık / kapalı | seçim | MCP | K | v2 ayar · g19yb1 |
| `mcp.callTimeout` | 150 | 10–900 | sn | MCP araç çağrısı | N | v2 CALL_TIMEOUT · g19yb1 |
| `mcp.waitMax` (wait_reply en uzun) | 60 | 5–600 | sn | MCP | N | v2 MAX_WAIT · g19yb1 |
| `mcp.callsAtOnce` (stdio sunucusunun aynı anda cevapladığı mesaj, yani açık hub bağlantısı) | 32 | 1–256 | mesaj | `faustiand mcp` | K | v3, v2'de sınır yok · g19yb1 |
| `accounts.parallelPerAccount` | sınırsız | 1–32 | ajan | hesap | K | plan/15 · j7br22 |
| `accounts.quotaWarn` | %80, %95 | %50–%99 | yüzde | kota uyarısı | K | plan · j7br22 |
| `accounts.usageInterval` | 5 | 1–60 | dk | kullanım okuma | N | v2 usage.js · j7br22 |
| **Projeler ve işler** | | | | | | |
| `projects.maxPerCall` | 50 | 1–500 | madde | MCP madde araçları | K | v2 MAX_PER_CALL · dvvkc0 |
| `projects.maxPerChat` | 200 | 10–2000 | madde | sohbet | K | v2 MAX_PER_CHAT · dvvkc0 |
| `projects.versionsKept` | 30 | 5–500 | sürüm | madde geçmişi | N | v2 · dvvkc0 |
| `projects.contextChars` | v2 değeri | 1.000–200.000 | karakter | madde istemi | N | v2 ayar · dvvkc0 |
| `projects.closeFinishedChats` | açık | açık / kapalı | seçim | bitmiş maddenin sohbeti | N | v2 ayar · dvvkc0 |
| `projects.agentsMayCreate` / `agentsMayClaim` | açık | açık / kapalı | seçim | ajan | G | v2 ayar · dvvkc0 |
| `jobs.maxConcurrent` / `jobs.perAccount` | v2 değeri | 1–32 | iş | işler | K | v2 ayar · ffpya0 |
| `jobs.maxTimeoutMinutes` | v2 değeri | 1–1440 | dk | çalıştırma | K | v2 ayar · ffpya0 |
| `jobs.dailyTokens` / `jobs.dailyCost` | v2 değeri | 0–sınırsız | token / USD | günlük | K | v2 ayar · ffpya0 |
| `jobs.minQuotaLeft` | v2 değeri | %0–%90 | yüzde | kota | K | v2 ayar · ffpya0 |
| `jobs.quietHours` | yok | saat aralığı | saat | zamanlayıcı | N | v2 ayar · ffpya0 |
| `jobs.keepTranscriptsDays` | v2 değeri | 1–365 | gün | iş transkripti | K | v2 ayar · ffpya0 |
| `jobs.lookBack` (kaçırılan çalıştırma) | 31 | 0–90 | gün | zamanlayıcı | N | v2 · ffpya0 |
| **Sohbet, adalar, pencere** | | | | | | |
| `chats.sleepAfterMinutes` | 15 | 0 (kapalı)–1440 | dk | oturum | N | v2 ayar · srgfc4 |
| `chats.sleepCpuLimit` | 2 | 0–100 | % CPU | uyuma kararı | N | v2 sleep.js · srgfc4 |
| `chats.transcriptRetentionDays` | 30 | 1–3650 | gün | transkript deposu | K | plan/05 · drtzqw |
| `ui.liveIslands` | 4 | 1–16 | ada | sohbet adaları | N | plan/03 §4.8 · 3d71k6 · plan/13 (27 Ara: 6 → 4) |
| `ui.islandMemoryBudget` | plan/03 bütçesi | 128–4096 | MB | ada yöneticisi | N | plan/03 · 3d71k6 |
| `ui.maxPanes` (sabit 6 sınırı kalktı) | 6 | 1–64 | bölme | pencere başına tuval | N | plan/13 esnek arayüz · 9k7wqw, ccnvz3 |
| `ui.windows` | 8 | 1–32 | pencere | koparılan paneller dahil | N | plan/13 esnek arayüz |
| `ui.fontSize` | 13 | 9–32 | pt | arayüz | N | plan/13 |
| `ui.popupCards` | 24 | 4–100 | kart | açılır kartlar | N | plan/03 · 8vqsp0 |
| `chat.dropMax` | 50 | 1–500 | MB | dosya bırakma | N | v2 MAX_DROP · 9m2nc5 |
| `chat.draftMax` | 100.000 | 10.000–1.000.000 | karakter | taslak | N | v2 · 9m2nc5 |
| `chat.mediaMax` | 20 | 1–200 | MB | telefona medya | N | v2 MEDIA_MAX · 9m2nc5 |
| `preview.keepDays` | 14 | 1–365 | gün | önizleme listesi | N | v2 previews.js · n0da5z |
| **Telefon ve bağlantı** | | | | | | |
| `phone.rateLimit` | 30 / 10 | 5–300 / 10 | istek/sn | hub telefon kapısı | K | plan/14 · c436nc |
| `phone.cidMemory` | 30 | 5–240 | dk | tekrar eden istek | N | plan/14, #108 · c436nc |
| `phone.outbox` | 512 KB, 7 gün | 64 KB–16 MB, 1–30 gün | KB, gün | telefon giden kutusu | N | #108 · c436nc |
| `phone.resumeBuffer` | 4 MB, 10 dk | 1–64 MB, 1–120 dk | MB, dk | resume | N | #108 · c436nc |
| `phone.pairingWindow` | 5 | 1–30 | dk | eşleme kodu | G | plan/14 · bykmte |
| `phone.pairingExpiryDays` (bağlanmayan eşleşme düşer) | 90 | 7–365 | gün | eşleşmeler | G | plan/13 · bykmte |
| `remote.expiryHours` / `whenExpired` | 12 sa / kapat | 1–720 sa | sa | telefon erişimi | G | v2 ayar · c436nc |
| `remote.keepAwake` | v2 değeri | açık / kapalı | seçim | bilgisayar | N | v2 ayar · c436nc |
| `machines.expiryHours` | 12 | 1–720 | sa | bilgisayar erişimi | G | v2 ayar · 2fv6gv |
| `machines.outboxHours` | v2 değeri | 1–720 | sa | Link giden kutusu | N | v2 ayar · 2fv6gv |
| `machines.pairWindow` | 5 | 1–30 | dk | bilgisayar eşleme | G | v2 peers.js · 2fv6gv |
| `machines.readsPerMinute` | 60 | 5–600 | okuma/dk | öbür bilgisayar | K | v2 · 2fv6gv |
| `machines.agentMessagesHour` | 60 | 1–1000 | mesaj/sa | bilgisayarlar arası ajan | K | v2 · 2fv6gv |
| `machines.agentStartsHour` | 6 | 0–100 | ajan/sa | bilgisayarlar arası | K | v2 · 2fv6gv |
| `machines.chainMax` | 4 | 1–10 | adım | ajan zinciri | K | v2 CHAIN_MAX · 2fv6gv |
| `machines.fileMax` / `uploadMax` | 2 MB / 20 MB | 0–200 MB | MB | dosya | G | v2 · 2fv6gv |
| `machines.unseenDropDays` | 90 | 7–365 | gün | görülmeyen bilgisayar | G | v2 UNSEEN_DROP · 2fv6gv |
| `tunnel.quickGiveUp` | 2 | 1–10 | dk | hızlı tünel adresi | N | v2 #80 · c436nc |
| **Ses** | | | | | | |
| `voice.answerWindow` | 8 | 3–30 | sn | cevap penceresi | N | plan/14 K5 · knsxff |
| `voice.retries` (anlaşılmayınca yeniden sorma) | 2 | 0–5 | kez | ses durum makinesi | N | #107 · knsxff |
| `voice.maxWords` | 12 | 5–40 | kelime | okunan soru | N | #107 · c5jpnq |
| **Cihazlar ve kaynaklar** | | | | | | |
| `devices.memoryBudgetGB` / `maxBooted` / `idleMinutes` / `fps` | v2 değerleri | ayar aralığı | GB / adet / dk / fps | simülatörler | N | v2 ayar · va2qqd |
| `devices.recordMax` | 10 | 1–60 | dk | ekran kaydı | N | v2 · va2qqd |
| **Docker · Git · Worktree** | | | | | | |
| `worktree.maxPerProject` | 8 | 1–64 | worktree | proje başına | K | plan/13 · frab1w |
| `worktree.onClose` (seçici değil, varsayılan) | Sor | Sor / Tut / Temizle | seçim | sohbet kapanışı | N | plan/13 · frab1w |
| `worktree.portRange` | 3000–3999 | 1024–65535 | port | worktree başına önizleme | N | plan/13 · frab1w |
| `docker.logTail` | 1.000 | 100–100.000 | satır | canlı log | N | plan/13 · zzkypd |
| `docker.statsInterval` | 2 | 1–60 | sn | istatistik | N | plan/13 · zzkypd |
| `docker.destroyNeedsApproval` | açık | açık (ajan için kapatılamaz) | seçim | yıkıcı Docker işi | G | plan/13 · e6tthf |
| `git.logLimit` | 500 | 50–100.000 | commit | log ve grafik | N | plan/13 · c2yqgm |
| `git.pushNeedsApproval` | açık | açık (ajan için kapatılamaz) | seçim | push, force push, dal silme, geçmiş yazma | G | plan/13 · 5szx1c |
| **Güncelleme, çökme, hub** | | | | | | |
| `updates.check` / `updates.channel` | açık / beta | açık·kapalı / kararlı·beta | seçim | güncelleyici | N | v2 ayar · 6z0rqg |
| `updates.interval` | 6 | 1–168 | sa | denetim | N | v2 · 6z0rqg |
| `updates.downloadStall` | 60 | 10–600 | sn | indirme | N | v2 download.js · 6z0rqg |
| `crash.send` | sor | sor / her zaman / asla | seçim | çökme raporu | G | plan/08 · xq2je7 |
| `hub.idleShutdown` | plan/05 | 0–1440 | dk | faustiand | N | plan/05 HUB-12 · vymb19 |
| `hub.logRotate` | 10 MB × 3 | 1–100 MB × 1–20 | MB | günlük | N | plan/05 · vymb19 |
| `cli.unattendedAutoApprove` | kapalı | açık / kapalı | seçim | CLI | G | v2 ayar · 79sv81 |

"v2 değeri": varsayılan v2'nin `package.json` ayarından olduğu gibi alınır. Ayrıntısı `0zx3k0`'ın tablo testindedir. Bu tablo planlama aşamasındaki listedir. Kayıt kurulurken kaynak koddan otomatik çıkarılan listeyle karşılaştırılır ve fark kalmaz (`0zx3k0`'ın ilk ölçütü).

## 4. "Sahip bu sohbette tam olarak bunu yazdı" denetimi

Koruyucu (K) bir limitin MCP'den gevşetilmesi, kart yerine bu yolla da uygulanabilir. Şartların hepsi gerekir:

1. **Kaynak:** hub her kullanıcı mesajının kaynağını bilir: pencere, CLI, telefon, sahibin sesi, ajan, iş, Link, `send_message`. Bu yol yalnız ilk dördünde geçerlidir.
2. **Yer ve zaman:** mesaj, `set_limit`'i çağıran ajanın kendi sohbetindedir ve son 10 dakikadadır.
3. **İçerik:** mesajda limitin adı (ya da Türkçe/İngilizce takma adı) ve çağrıdaki değerin aynısı geçer. Ayrıştırma sabit bir gramerle yapılır; dil modeli karar vermez.
4. **Tek kullanım:** her mesaj tek bir değişikliğe izin verir.

- Şartlardan biri eksikse kart çıkar. Kart 2 dakika cevapsız kalırsa istek reddedilir.
- G sınıfı limitler bu yolla asla gevşemez; her zaman kart ister.
- Her iki yolda da limit geçmişine onay yolu yazılır ("kart" ya da "sahip yazdı: <mesaj kimliği>").

## 5. Eşitlik ve testler

- v2'de zaten ayarlanabilen limitler `acceptance/v2-parity.yaml` dosyasında LIM-01…10 satırlarıdır.
- Limitleri kullanan maddelere "limit kaydından okunuyor" ölçütü eklendi:
  - ptvskp, g19yb1, dvvkc0;
  - 3d71k6, 8vqsp0;
  - c436nc, bykmte;
  - drtzqw, knsxff;
  - ffpya0, j7br22, 2fv6gv;
  - srgfc4, va2qqd, 9m2nc5;
  - 6z0rqg, xq2je7, 79sv81.

## 6. Bilerek farklı

v2'den bilerek ayrılan yerler ve gerekçeleri:

- **Aynı işte ajan açma (`agents.sameWorkStarts`, xfvwz4):**
  - v2 gibi, aynı işteki açış yalnız saatlik korumaya sayılır; art arda mesaj, bekleyen cevap ve hız sınırına sayılmaz.
  - v3 çocuk (3), derinlik (2) ve meşgul (8) sınırlarını aynı işte de uygular. Bunlar ağacın büyüklüğünü tutar, işin kimin olduğuna bağlı değildir. Sınırlar gevşetilmez.
- **Aynı işte koruma reddi (xfvwz4):** ret ajana kodla döner (`team_same_work_hourly {max}`, `team_same_work_starts {max}`), metin v2'ninkiyle aynıdır. v2'nin pencerede çaldığı zil notu v3'te henüz yoktur; bildirim yüzeyi gelince eklenir.
- **Bekleyen cevaplar (`agents.waitingReplies`, xfvwz4):** sınır v2'deki gibi 4'tür ve kayıttan okunur. v2 sınırda kullanıcıya "yenilerini atsın mı?" diye sorardı; v3 `team_pending {max}` ile reddeder. Ajan `wait_reply` ile bekler ya da kullanıcı sınırı yükseltir. Soru kartı sonraya kaldı.
- **İç içe başlatma (`agents.nestedStart`, xfvwz4):** v2, ajanın açtığı her ajan ajan açmak istediğinde bir kez sorardı. v3'te zincir 2 basamağa kadar sorusuz açılır (`team_depth`); soru bu derinliği aşan başlatmada çıkar, sohbet başına bir kez sorulur. "Hayır" seçilirse eskisi gibi reddedilir.
- **İşte çalışan ajanlar (`agents.groupRunning`, xfvwz4):** v2 başlatmayı bekletir ve "Devam etsin" notu gösterirdi. v3 `team_group_running {max}` ile reddeder; bazı ajanlar bitince başlatma yeniden denenebilir. v2'nin saatlik `agents.groupStarts` sınırı henüz okunmuyor.
- **Başlatılamayan sohbete mesaj (xfvwz4):** v2 mesajı hiç iletmezdi ("kapalı ya da başlatılamadı"). v3 sohbeti yeniden başlatmayı dener; başaramazsa bekleyen çağrı hemen `status: "not_started"` alır. Mesaj sohbette kalır ve ajan başlayınca gider.
- **Stdio sunucusunda aynı anda çağrı (`mcp.callsAtOnce`, g19yb1):** v2'nin sunucusu hub'a tek bağlantıyla gider, üzerinde sınırsız çağrı açardı. v3'te her çağrı boşta bir bağlantı kullanır ya da yenisini açar. Sınır olmasa hatalı bir istemci hub'da binlerce bağlantı açtırabilirdi. En çok 32 mesaj aynı anda cevaplanır. Fazlası reddedilmez, v2'deki gibi sırada bekler: sunucu biri bitene kadar sonraki satırı okumaz. Sunucu ayrı bir süreçtir ve değeri şimdilik kayıttan okumaz, 32'si sabittir (`faustiand::mcp::CALLS_AT_ONCE`, kaydın varsayılanıyla eşitliği test edilir). Kayıttan okunması ayrı iştir.
- **`read_chat` ve izin sorusu (xfvwz4):** açık soru v2'deki gibi sayfanın `permission` alanındadır. Bu alanı yalnız `permissions` yetkisi olan dış istemci ve kullanıcının kendi `chat.read`'i alır. v2 bunu ajanlara da verirdi; v3 vermez, çünkü ajan soruyu cevaplayamaz ve sorunun neyle ilgili olduğu kullanıcıya aittir. v3 soruları öğe listesinde de vermez.
