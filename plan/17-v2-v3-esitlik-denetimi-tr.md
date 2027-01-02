# 17 · v2 → v3 eşitlik denetimi (Tur 4)

Sahibin isteği: "22'deki her şey v3'te de olmalı." Bu belge v2'nin bütün kullanıcıya görünen özelliklerini v3 planındaki maddelerle tek tek karşılaştırır. Eksik ve yarım kalanları kapatır. Bütün maddeler hâlâ taslak; kimse başlatılmadı.

## 1. Kaynaklar (v2 deposu, yalnız okundu)

- **Sürüm notları:** v0.1.0-beta.5…22, v0.2.0-alpha.1, v2.0.0-beta.1…21 (bütün "What's new" maddeleri).
- **Açık PR'ler:** #103 (ince MCP), #108 (kopmayan telefon bağlantısı), #109 (start_agent model/efor/kip, set_chat_option, hesap başına varsayılan model, DeepSeek, OpenCode anahtar denetimi, logolar, limit satırları), #110 (sohbette pano tuşları), #111 (alt ajan katlama, devirde kapanma, dürüst durumlar, ⌘⇧P).
- **Birleşmiş PR'ler:** #107 (ses denemesi) ve #77 (Live Activity, widget, yerel bildirim).
- **`extension/package.json`:** 124 komut, 54 ayar, 17 görünüm, 4 kısayol.
- **Kaynak kod:** 24 MCP aracı, CLI şeması (`cli/schema.json`), `extension/` modülleri, `mobile/src/app` ekranları, `docs/plans/*.md`.
- **v2 testleri:** 76 dosya (`extension/test/*.test.js`), telefonun jest testleri ve 6 Maestro akışı. Bu testler eşitlik satırlarının denetimi olarak kullanılır.

## 2. Yöntem

- Özellikler **kullanıcının gördüğü davranış** düzeyinde toplandı: 142 satır, 13 alan.
  - Plan/10'daki 250–350 satır tahmini, v2 test PASS adlarının satır altına açılmasıyla tutar. Bu açma işini T-0.9 (`73tcpn`) betiği yapar.
- Her satır için v3'teki maddeler arandı. Üç sonuç var:
  - **var:** adı geçen bir madde ve test edilebilir bir ölçütü var.
  - **kısmi:** özellik yalnız "kabuk web adasında taşınır" ya da "hub Node'da kalır" yoluyla örtük olarak geliyor; adı geçen bir ölçüt yok.
  - **eksik:** hiçbir madde kapsamıyor.
- **Eksiklerin çoğu aynı yerde: v2'nin eklenti sürecinde (VS Code extension host) çalışan modüller.** v3'te eklenti süreci yok. plan/05 §10'daki taşıma tablosu oturumları, MCP'yi, Link'i ve `usage.js`'yi taşıyordu. Ama şunların v3'te evi yoktu:
  - `history.js`, `notes.js`, `backup.js`, `report.js`, `xlsx.js`, `tokenlog.js`, `usagedb.js`, `accountgroups.js`, `balance.js`;
  - `names.js`;
  - `workitems/*` (proje hizmeti) ve `jobs/*` zamanlayıcı kayıtları;
  - `devices/*`, `docker/*`, `resources/*`;
  - `computerstree.js` ve `machinesui.js`;
  - hesap başına tarayıcı profiliyle giriş (`agentbrowser.js`, `browser.js`).

## 3. Sonuç

| | Sayı |
|---|---|
| v2 özelliği (satır) | **142** |
| Zaten kapsanan (var) | 65 |
| Kısmi, mevcut maddeye ölçüt eklendi | 32 (20 maddeye 23 ölçüt) |
| Eksik, yeni maddeyle kapandı | 45 (11 yeni madde) |
| Eksik ya da kısmi toplam | **77 (%54)** |

Tur 4'ten sonra bütün satırlar en az bir maddeye bağlı. `acceptance/v2-parity.yaml` her satırı maddeleri, fazı ve denetimiyle listeler. CI `durum` alanını yazar. Yalnız sahip bir satırı "bırakıldı" yapabilir. Bu dosya G2, G3 ve G4 kapılarının listesidir.

## 4. Yeni maddeler (taslak)

| Id | Madde | Faz | Model · kip | Hesap → gözden geçiren | Bağımlılık | Ajan saati (olası) |
|---|---|---|---|---|---|---|
| j7br22 | Hesaplar hizmeti faustiand'da (kartlar, limitler, anahtar yenileme, gruplar, bakiye) | P1 | Opus · acceptEdits | altay-ea → Fable @ ravenbord | srgfc4 | 45 |
| btdpg3 | Ajan araçları ve girişler (bağdaştırıcılar, tarayıcı profili, MCP girişleri) | P1 | Opus · acceptEdits | altay-ea → Fable @ ravenbord | j7br22, xxn13c | 24 |
| dvvkc0 | Projeler ve iş maddeleri hizmeti faustiand'da | P1 | Opus · auto | altay-ea → Fable @ ravenbord | srgfc4, 6ywhky | 45 |
| 7mbds8 | Sohbet geçmişi, ⌘⌥J, Notlar, yedekle / geri yükle | P1 | Sonnet · auto | retrocket → Opus @ Altay Gmail | drtzqw, 6ywhky | 24 |
| 9m2nc5 | Sohbet girdisi ve sohbet içi davranışlar | P1 | Sonnet · auto | retrocket → Opus @ Altay Gmail | g3y7t7, d8514d | 24 |
| ffpya0 | İşler (zamanlanmış görevler) faustiand'da | P2 | Opus · acceptEdits | altay-ea → Fable @ ravenbord | srgfc4, vymb19 | 45 |
| va2qqd | Cihazlar, çalıştırma, Docker, Kaynaklar hizmetleri | P2 | Sonnet · auto | altay-ea → Opus @ ravenbord | srgfc4 | 45 |
| 6b969t | Kullanım raporu ve token günlüğü (PDF, Excel) | P2 | Sonnet · auto | retrocket → Opus @ Altay Gmail | j7br22 | 24 |
| 2fv6gv | Bilgisayarlar sayfası ve Link yönetimi | P2 | Opus · acceptEdits | altay-ea → Fable @ ravenbord | 6ywhky | 24 |
| m9v7bv | Kod alanı eşliği (Kod başlığı, dal, geçmiş, kartlar) | P2 | Sonnet · auto | ravenbord → Opus @ altay-ea | npw0wm, sfr5ta | 24 · **kritik yolda** |
| q80vmy | Ajan adları, hoş geldin, güvenilmeyen klasör | P2 | Haiku · auto | retrocket → Sonnet @ Altay Gmail | 6ywhky | 13 |

P1 maddeleri G1'i (`w8cq5q`), P2 maddeleri G2'yi (`dfcm3g`) bekletir. Her yeni maddenin ön bilgi alanları, `## Atama` bölümü, test edilebilir ölçütleri, bağımlılıkları ve dalgası var.

**Ölçüt eklenen maddeler (kısmi satırlar):** d8514d, kji5r2, g3y7t7, tyoqxi, 6ywhky, shb3jd, g19yb1, ptvskp, 3j15ct, 8638q4, c436nc, n0da5z, n7aczp, 1kbrgt, 415m81, gymy0f, 00fyzh, 4htd99, 2f13h8, tjxfh0.

## 5. Sahibe notlar

- **Ürün ile planın ajanları ayrı şeyler.** v2 ürünü Codex, Gemini CLI, Grok ve Antigravity'yi de çalıştırıyor; v3 bunları ürün özelliği olarak korur (`btdpg3`). Bu planın kendi ajanları yine yalnız Claude WORK hesapları ve DeepSeek ücretsizdir.
- **Hızlı tünel ve iroh.** plan/14 telefonu iroh'a taşıyor. v2'nin Cloudflare hızlı tünel ve adlı tünel davranışları c436nc ile korunuyor. **Sahip kararı (24 Aralık): ikisi de kalır; Cloudflare tüneli iroh'un yedeği** (plan/13).
- **Satır sayısı.** 142 satır özellik düzeyindedir. T-0.9 betiği v2'nin PASS adlarını satırların altına ekleyince plan/10'daki 250–350 aralığına çıkar.

## 6. Takvim etkisi

Ayrıntı: plan/15 §12.
- 11 yeni madde, toplamda ~300 ajan-saati ekliyor.
- Kritik yol 40,0'dan 41,0 kişi-haftaya çıktı: `m9v7bv`, G2'nin önünde editör zincirinin sonuna eklendi.
- Olası senaryoda, 8 yazarla:

| Kapı | Önce | Şimdi |
|---|---|---|
| G1 | ~57 gün | ~58 gün |
| G4 | ~150 gün | ~153 gün |

## 7. Alan alan tablo

`acceptance/v2-parity.yaml` ile aynı satırlar. "Denetim sonucu" Tur 4'teki bulgudur; bugün her satır en az bir maddeye bağlı.

### Sohbet (22 özellik: 7 var, 5 kısmi, 10 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| SOH-01 | Her sekmede seçilen araç ve hesapla sohbet; araç başına bağdaştırıcı | srgfc4, btdpg3 | kısmi → ölçüt eklendi | faustian start --tool <araç> --account <hesap> |
| SOH-02 | İzin kartları: izin ver / reddet / hep izin ver; bilgisayar, telefon ve CLI'den cevap | ptvskp | var | faustian allow / deny <sohbet>; faustian perm list |
| SOH-03 | Tur sürerken yazılan mesaj çalışan tura katılır; kuyruktaki mesaj ↑ ile hemen gider | 9m2nc5 | eksik → yeni madde | faustian send <sohbet> --now (çalışan tura katıl) → r88avc |
| SOH-04 | MCP araçlarını yenile düğmesi (/mcp reconnect), meşgulken kuyrukta bekler | 9m2nc5 | eksik → yeni madde | faustian chat mcp-refresh <sohbet> → r88avc |
| SOH-05 | Dosya bırak / yapıştır; kopya .faustian/attachments altında, git yok sayar | 9m2nc5 | eksik → yeni madde | faustian send <sohbet> --file <yol> (kopya .faustian/attachments) → r88avc |
| SOH-06 | HEIC resim bırakılınca gerçek JPEG olur (macOS) | 9m2nc5 | eksik → yeni madde | faustian send --file x.heic → JPEG'e çevrilir (macOS) → r88avc |
| SOH-07 | Düz yazılmış adresler bağlantı olur; tıklayınca tarayıcı / önizleme / pano sorulur | 9m2nc5 | eksik → yeni madde | İSTİSNA: terminal bağlantıları terminalin kendisi açar; TUI'de 'aç' tarayıcıya gönderir |
| SOH-08 | Kopyala düğmeleri, ⌘C/⌘X/⌘V/⌘A/⌘Z sohbet çerçevelerinde, seçim altında yeniden çizim yok | d8514d | kısmi → ölçüt eklendi | İSTİSNA: pano terminalin işi; `faustian chat show --raw / pbcopy` yolu yazılı |
| SOH-09 | Sıkıştırma (compaction) sohbette görünür | 9m2nc5 | eksik → yeni madde | faustian follow: 'sıkıştırılıyor' olayı satır olarak (event.state) |
| SOH-10 | Alt ajan kutuları: tam ad, etiketler, çalışan yeşil; alt ajan sohbetin model/kip listesini bozmaz | 9m2nc5 | eksik → yeni madde | faustian chat show --subagents; follow'da alt ajan satırları → j2czny |
| SOH-11 | Boştaki sohbet uyur, yarım saniyede uyanır (chats.sleepAfterMinutes) | srgfc4 | var | faustian chat wake <sohbet>; limit chats.sleepAfterMinutes → r88avc |
| SOH-12 | Gizli sekme bellek tutmaz; taslak, kaydırma, açık kutular geri gelir; taslak yeniden başlatmada korunur | g3y7t7 | kısmi → ölçüt eklendi | İSTİSNA: sekme ve taslak penceredeki görünüme ait; TUI taslağı kendisi saklar |
| SOH-13 | Sohbeti başka hesaba devret (özetle ya da transkriptle) | nn6yff | var | faustian chat handover <sohbet> --account <hesap> --from summary/transcript → r88avc |
| SOH-14 | Devirde eski sohbet kapanır | kji5r2 | var | faustian chat handover (eski sohbet kapanır) → r88avc |
| SOH-15 | Ajanların açtığı sohbetler başlatanın altında katlanır; chats.flatList düz listeyi geri getirir | kji5r2 | kısmi → ölçüt eklendi | faustian chats --tree / --flat; TUI sol listesi → j2czny |
| SOH-16 | Dürüst durumlar: alt işler, yarım kaldı + Devam et, limit doldu + başka hesapla | forgt9 | var | faustian chats --json state: children/interrupted/limit/done; faustian chat continue |
| SOH-17 | Uzun sohbet hızlı açılır (son önce, öncesi sayfalı, sıkıştırılmış) | srhsf7, vax89e | var | faustian chat show --tail N --page; follow seq ile |
| SOH-18 | Sohbet seçenekleri: model, efor, kip, otomatik onay | 79sv81 | var | faustian option set <sohbet> model/effort/mode/auto-approve |
| SOH-19 | Araç adımları tek satır, ```console satırı yok; yeniden başlatmada boş sekme kalmaz; çalışan ajanı kapatırken onay | g3y7t7 | kısmi → ölçüt eklendi | faustian close <sohbet> (çalışıyorsa --force ister) |
| SOH-20 | Sohbet geçmişi paneli: gün, hesap rengi, ara, süz, Devam et, Klasörü göster | 7mbds8 | eksik → yeni madde | faustian history [--account --folder --since]; faustian chat continue <eski> → r88avc |
| SOH-21 | Hızlı sohbet araması (⌘⌥J) | 7mbds8 | eksik → yeni madde | faustian chat search <metin>; TUI'de / ile arama → r88avc |
| SOH-22 | Notlar görünümü: ara, düzenle, yenile | 7mbds8 | eksik → yeni madde | faustian notes list/show/edit/search → r88avc |

### Ajanlar/hesaplar (15 özellik: 2 var, 3 kısmi, 10 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| HES-01 | Hesap kartları: ekle / kaldır, kullanım yüzdesi, 5 saat / haftalık / model limitleri ve sıfırlanma | j7br22, zrwa3g | eksik → yeni madde | faustian account list/add/remove; faustian usage |
| HES-02 | Kullanılmayan Claude hesabının anahtarı arka planda yenilenir (yarım saatte en çok bir) | j7br22 | eksik → yeni madde | faustian account refresh <hesap> (arka planda da) → r88avc |
| HES-03 | Hesap grupları; ajan yalnız kendi grubunun hesabıyla ajan başlatır | j7br22 | eksik → yeni madde | faustian account group <hesap> <grup> → r88avc |
| HES-04 | DeepSeek bakiyesi; sıfır bakiye engel değil, ücretsiz model kullanılır | j7br22, tyoqxi | eksik → yeni madde | faustian account list --json balance; faustian usage |
| HES-05 | Hesap başına varsayılan model | tyoqxi | var | faustian account default-model <hesap> <model> → r88avc |
| HES-06 | Hesaba giriş: hesap başına tarayıcı profili, Claude e-posta önerisi, Codex cihaz kodu | btdpg3, xxn13c | eksik → yeni madde | faustian account add <araç> --device-code / --link (ekransız) → 90xbrh |
| HES-07 | MCP sunucu girişleri hesap başına; gerektiğinde sorulur; sayfanın açılacağı yer sorulur | btdpg3 | eksik → yeni madde | faustian mcp login <sunucu> --account <hesap> --device-code → 90xbrh |
| HES-08 | Bağdaştırıcıları kur; OpenCode ücretsiz modeller; Zen anahtarı boş istekle denetlenir | btdpg3, tyoqxi | eksik → yeni madde | faustian tools install [araç]; faustian account check <hesap> → 90xbrh |
| HES-09 | Araç logoları; yönlendirici sohbetlerinde modelin sahibinin logosu; Hesaplar'da limit satırları tam genişlik | tyoqxi | kısmi → ölçüt eklendi | İSTİSNA: logo görseldir; CLI ve TUI araç/model sahibini adıyla yazar |
| HES-10 | Kullanım raporu: hesap ve gün seç, PDF (grafikli) ve Excel; gruplara göre tablo | 6b969t | eksik → yeni madde | faustian report --accounts … --days N --pdf/--xlsx <dosya> → z0a793 |
| HES-11 | Token kullanımı görünümü (tokenUsage) ve kullanım veritabanı | 6b969t | eksik → yeni madde | faustian usage --by model/day --json |
| HES-12 | Ajan adları: dil stilleri, mitoloji, özel liste; @Ad: ile hitap | q80vmy | eksik → yeni madde | faustian names style <stil>; faustian names custom <dosya> → r88avc |
| HES-13 | start_agent / Link / CLI model, efor, kip alır; set_chat_option | tyoqxi, 79sv81 | var | faustian start --model --effort --mode; faustian option set |
| HES-14 | Ajanlar sayfası, Pano kartları, zil (bekleyenler), alt ajan sayısı | 6ywhky | kısmi → ölçüt eklendi | faustian board (Pano: bekleyen, çalışan, boşta); TUI ana ekranı → j2czny |
| HES-15 | Çalışan ajan sayısı ve izin bekleyen sayısı durum çubuğunda; tıklayınca o sohbet | shb3jd | kısmi → ölçüt eklendi | faustian status (çalışan ve bekleyen sayısı) |

**HES-01, HES-02, j7br22'nin kararları (koordinatör, 2 Ocak 2027).**
- **Hesap ekle.** `accounts.add` v2'nin yedi aracının kartını v2 gibi yazar: id `<araç>-<ad>`, renk aracın kendi rengi, o alınmışsa v2'nin sıradaki rengi. Antigravity'nin tek girişi vardır, bu yüzden tek kartı olur: `antigravity-default`, isDefault, klasörü evdeki `.gemini`, kendi klasörü yok. Aracın programı kurulu değilse de kart eklenir; bunu girişte `sign_in_no_program` söyler. Sohbeti bugün yalnız Claude Code çalıştırır; öbür araçlar btdpg3'te gelir.
- **Dosyaya yazma.** v3, hesapları listelerken v2'nin `accounts.json` dosyasına yazmaz, rengi olmayan karta da renk yazmaz. v2 bunu yüklerken yapıyordu. Satır aracın rengini gösterir. Bunu tests/accounts.rs `an_account_of_each_tool_is_added_listed_changed_and_removed` sınar: listeledikten sonra dosya bayt bayt aynı kalır.
- **Bilerek farklı (HES-02).** Anahtar yenilemenin tetiği "4 saattir kullanılmadı"dır, v2'deki "anahtarın süresi geçti" değil. Nedeni, hub'ın anahtarı okumamasıdır.
- **Bilerek farklı (HES-01).** `accounts.usageInterval` limit kaydında durur ama bugün hiçbir şeyi yönetmez. Hub kullanım için servisi okumaz; kullanımı ajanların söylediğinden alır. Codex ve Antigravity kullanım okuyucuları, bu araçlar v3'te çalışınca btdpg3'te gelir.

### Projeler/işler (14 özellik: 1 var, 0 kısmi, 13 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| PRJ-01 | Proje ağacı; madde kendi worktree'sinde ajanla başlar; Kabul / Yeniden aç; ilerleme toplamı | dvvkc0, hsshy9 | eksik → yeni madde | faustian project list/new; faustian item start/accept/reopen |
| PRJ-02 | Plan, planı kabul / at, böl, alt ekle, taşı, bayrak, blockedBy, durum, id kopyala | dvvkc0 | eksik → yeni madde | faustian item plan/breakdown/add/move/flags/blocked-by/status/copy-id → z0a793 |
| PRJ-03 | İnceleme kuyruğu, gözden geçirene sor, inceleme sayfası | dvvkc0, 6ywhky | eksik → yeni madde | faustian review queue; faustian item ask-reviewer <id> → z0a793 |
| PRJ-04 | Ajan proje oluşturur (create_project): klasör kuralları, bildirim Aç/Sil, agentsMayCreate | dvvkc0 | eksik → yeni madde | faustian project new (ajanın açtığı proje bildirimi `faustian events`'te) |
| PRJ-05 | Ajan madde üstlenir (agentsMayClaim); ajan asla kabul etmez | dvvkc0 | eksik → yeni madde | faustian limit set projects.agentsMayClaim … |
| PRJ-06 | Bitmiş maddenin sohbeti kendiliğinden kapanır; Sohbeti aç devam ettirir | dvvkc0 | eksik → yeni madde | faustian limit set projects.closeFinishedChats …; faustian item chat <id> → z0a793 |
| PRJ-07 | Proje kaldırma | dvvkc0 | eksik → yeni madde | faustian project remove <proje> → z0a793 |
| JOB-01 | İşler (jobs): hesap, klasör, istem, sınırlar; panel; çalıştır / duraklat / sil / düzenle | ffpya0, d3yj51 | eksik → yeni madde | faustian job new/edit/run/pause/resume/delete → z0a793 |
| JOB-02 | Zamanlama (saat dilimi, yaz saati); uygulama kapalıyken launchd / systemd / Görev Zamanlayıcı; kaçırılan çalıştırma | ffpya0 | eksik → yeni madde | faustian job schedule <iş> "<zaman>" --tz → z0a793 |
| JOB-03 | İzin listesi; dışı 'seni bekliyor' + bildirim; ajan iş oluşturamaz | ffpya0 | eksik → yeni madde | faustian job allow <iş> <kural>; faustian runs --needs-you → z0a793 |
| JOB-04 | Sınırlar: süre, tur, token, maliyet, günlük; kalan kota ve yedek hesap; sessiz saatler | ffpya0 | eksik → yeni madde | faustian job limits <iş> … → z0a793 |
| JOB-05 | Çalıştırma görünümü, geçmiş, iptal, devam; sohbeti iş olarak kaydet | ffpya0, d3yj51 | eksik → yeni madde | faustian runs; faustian run show/follow/cancel/continue; faustian chat save-as-job |
| JOB-06 | İşler telefondan izlenir ve cevaplanır | 8638q4 | var | (telefon özelliği) CLI: faustian runs --needs-you |
| JOB-07 | Store güncellemesinde işler ve MCP sunucusu çalışmaya devam eder | ffpya0 | eksik → yeni madde | faustian job list (güncelleme sonrası); servis zaten editörsüz |

### Hub/Link/MCP (16 özellik: 5 var, 6 kısmi, 5 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| HUB-01 | Arka plan hub'ı; güncellemeden sonra yeni sürüm hemen devralır | vymb19, b353bx | var | faustian hub status/restart; faustian service install |
| HUB-02 | Ajanlar MCP ile mesajlaşır, bekler, başlatır | g19yb1 | var | faustian send / wait (ajan gibi); faustian mcp |
| HUB-03 | v2'nin 24 MCP aracı aynı ad ve şemayla (sohbet 8, iş 4, proje 2, hesap/bilgisayar 2, tarayıcı 8) | g19yb1 | kısmi → ölçüt eklendi | faustian call <op> (her MCP aracının CLI karşılığı) |
| HUB-04 | Aynı iştekiler serbestçe ulaşır, öbür sorular gruplu gelir | g19yb1 | kısmi → ölçüt eklendi | faustian limit set mcp.sameWorkFree … |
| HUB-05 | Olağan miktar aşılınca 'İzin verilsin mi?' (8 oto mesaj, saatte 30, 4 bekleyen, 3 başlatma, 50/200 madde) | ptvskp | kısmi → ölçüt eklendi | faustian perm list --asks; faustian allow/deny <soru> |
| HUB-06 | Dış MCP istemcileri: faustian-mcp, istemci bağla, istemci listesi | g19yb1, 460n92 | var | faustian mcp clients add/list/remove |
| HUB-07 | Her sohbetin MCP sunucusu ince boru; asılı hub'da 3 sn'de yerel cevap | g19yb1 | kısmi → ölçüt eklendi | faustian mcp (ince boru)  |
| HUB-08 | Link işlem tablosu ve şema | vbcdsh | var | faustian schema |
| LNK-01 | İki bilgisayarı eşle (altı hane), machine accept / add | 53q4cd, zzn1p8 | var | faustian machine accept / add |
| LNK-02 | Bilgisayarlar kenar çubuğu ve sayfası; sağ tık: yetki, ad, sürekli kabul, orada başlat, bağlantıyla yeniden bağlan, eşlemeyi kaldır | 2fv6gv | eksik → yeni madde | faustian machine grant/rename/keep/reconnect/unpair/start-there → z0a793 |
| LNK-03 | Öbür bilgisayarın sohbetini aç, izle, yaz, izin cevapla; Başlat yetkisiyle ajan başlat; giden kutusu | 53q4cd, 2fv6gv | kısmi → ölçüt eklendi | faustian chats --machine X; faustian send Masa:Temel … |
| LNK-04 | Güvenli varsayılanlar: yeni bağlantı başlatamaz, ajan ulaşamaz, hesaplar yalnız Başlat ile; uçtan uca şifre | 2fv6gv, bykmte | kısmi → ölçüt eklendi | faustian machine grants <bilgisayar> → z0a793 |
| LNK-05 | Bilgisayar erişimi 12 saatte kapanır; 'Faustian çalışırken kabul et' | 2fv6gv | eksik → yeni madde | faustian machine keep on/off; faustian limit set machines.expiryHours → z0a793 |
| LNK-06 | Sohbetler bilgisayara göre gruplu ve süzülür; sohbette bilgisayar adı | 2fv6gv | eksik → yeni madde | faustian chats --all-machines --machine |
| LNK-07 | machines.* ayarları: denyFiles, privateNetworks, discovery, outboxHours, agentReach | 2fv6gv | eksik → yeni madde | faustian limit set machines.* … |
| LNK-08 | Kabuk eşleme ve Bilgisayarlar sayfası artıkları; kaldırılan telefon listeden hemen düşer | 2fv6gv | eksik → yeni madde | faustian phone list/revoke; faustian machine unpair |

**HUB-03, g19yb1'in kararı.** v2'nin her MCP aracı `faustiand mcp`'de v2'nin adı ve şemasıyla listelenir. İşlemi v3'te henüz olmayanlar da listelenir: işler (`list_jobs`, `get_run`, `job_history`, `run_job`, `cancel_run`, `create_job`, `update_job`) ffpya0'da, `list_machines` 53q4cd'de, 8 tarayıcı aracı n7aczp'de. Bunlar çağrılınca "Unknown tool" demez. `not_yet {tool, item}` hatası verir ve hatada aracı getirecek madde yazar. Bu yol v2'ye daha yakındır, çünkü v2'nin sunucusu araçlarını op tablosundan listeliyordu ve "Unknown tool" yalnız v2'de hiç olmamış bir araç içindi. v2 için yazılmış bir ajan ya da istemci aracı bulur, açık bir cevap alır ve yeniden denemez. Hub yine önce yetkiyi ve argümanları denetler. Faustian kapalıyken her araç, ajana da dış istemciye de v2'nin metnini verir: "Faustian is not running. Open Faustian and try again." Hub yeniden başladıysa eski sohbet jetonu açılmaz; bunu sonraki çağrıdaki `team_off` söyler.

**Bilerek farklı:** v3 bir ajana v2'nin araçlarına ek olarak kendi araçlarını da listeler: `set_chat_flag`, `create_items`, `update_items`, `get_limits`, `set_limit`. Bu yüzden kâhinin mcp-server dosyasındaki "an agent is shown its tools without the hub" kontrolü, listenin v2'ninkiyle birebir aynı olmasını istediği için kırmızı kalır. Bunun v3 karşılığı `crates/faustiand/tests/mcp_pipe.rs` `with_faustian_closed_an_agent_lists_v2s_tools_and_each_says_it_is_not_running`. Bu test v2'nin 13 aracının tamamının ve yalnız bu 5 ekin listelendiğini sınar.

### CLI (11 özellik: 10 var, 1 kısmi, 0 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| CLI-01 | chats, follow, send, allow, start, stop, answer | b5s5ej, zzn1p8 | var | faustian chats/follow/send/allow/start/stop/answer |
| CLI-02 | machines, --all-machines, --machine, Masa:Temel | zzn1p8 | var | faustian machines; --all-machines; --machine |
| CLI-03 | usage, items, devices, close, reveal | gw19d6, rc0bns, hsshy9 | var | faustian usage/items/devices/close/reveal |
| CLI-04 | job run, jobs, runs, run | zzn1p8 | var | faustian job run; jobs; runs; run |
| CLI-05 | option show / set, auto-approve | 79sv81 | var | faustian option show/set; auto-approve |
| CLI-06 | project list / new, item add / status | hsshy9 | var | faustian project list/new; item add/status |
| CLI-07 | device screenshot | rc0bns | var | faustian device screenshot |
| CLI-08 | event.* akışı (madde, durum, izin, son) | 460n92, ktn3hv | var | faustian events |
| CLI-09 | Komut kurulumu yönetici parolasız; Windows PATH; Store'da yerleşik | 3j15ct | kısmi → ölçüt eklendi | curl … / sh; faustian service install |
| CLI-10 | start --model / --effort / --mode | tyoqxi | var | faustian start --model --effort --mode |
| CLI-11 | JSON çıktı ve çıkış kodları v2 ile aynı | rfmv8x, ap8j9e | var | --json, çıkış kodları |

### Telefon (12 özellik: 9 var, 3 kısmi, 0 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| TEL-01 | QR ile eşleme; yol seçimi (Aynı Wi-Fi, hızlı tünel, adlı tünel); kod tek yola | t76b31, bykmte, c436nc | var | faustian phone pair --route <yol> (terminalde QR) |
| TEL-02 | Sohbet listesi, canlı izleme, izin, mesaj, ajan başlat, dosya / fark / resim / PDF | 8638q4 | var | (telefon özelliği) CLI'de karşılığı chats/follow/allow |
| TEL-03 | Telefonda hesap limitleri | 8638q4 | var | (telefon özelliği) faustian usage |
| TEL-04 | 'İzin verilsin mi?' sorusu telefonda | ptvskp | kısmi → ölçüt eklendi | faustian perm list --asks |
| TEL-05 | Sohbet telefonun dilinde | 8638q4 | var | İSTİSNA: telefonun dili telefonundur; CLI LANG'a uyar |
| TEL-06 | Telefonda önizlemeler, projeler, işler, dosya açma | 8638q4 | var | (telefon özelliği) CLI: preview list, project list, runs |
| TEL-07 | Yerel uygulama (tasarım B): Face ID, iş süreleri, çevrimdışı kuyruk, yüzde | 8638q4 | var | İSTİSNA: Face ID ve telefon arayüzü yalnız telefonda |
| TEL-08 | Live Activity, Dynamic Island, widget'lar, yerel bildirimler | 8638q4 | kısmi → ölçüt eklendi | İSTİSNA: Live Activity ve widget yalnız iOS'ta |
| TEL-09 | Kopmayan bağlantı: resume, paralel adres, kalıcı giden kutusu | c436nc | kısmi → ölçüt eklendi | faustian phone list --json (oturum, resume, yol) |
| TEL-10 | Telefon kaldırma, tek taramada yeniden eşleme, hayalet telefon yok | c436nc | var | faustian phone revoke; faustian phone pair |
| TEL-11 | Telefona öğe sürümü bildirilir (eski uygulama uyarısı) | 8638q4 | var | faustian phone list --json api sürümü |
| TEL-12 | Telefon web sayfası ve ana ekran uygulaması (eski yol) | vax89e | var | faustian phone url (web sayfası adresi) |

### Önizleme/tarayıcı/simülatör (8 özellik: 0 var, 5 kısmi, 3 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| PRV-01 | Sohbetin yanında önizleme: dosya, fark, resim, PDF; devam eden sohbetin dosyaları; ajan önizlemeyi bilir | n0da5z | kısmi → ölçüt eklendi | faustian preview list/open <dosya> (yol çıktısı ya da `faustian ui preview`) |
| PRV-02 | HTML dosyası için Önizle / Kaynak | n0da5z | kısmi → ölçüt eklendi | faustian ui preview <dosya.html> (tarayıcıda) |
| PRV-03 | Tarayıcı kartları; ajanlar sohbetin önizlemesinde sayfa açar, okur, kullanır | n7aczp | kısmi → ölçüt eklendi | faustian browser open/read/screenshot --chat |
| PRV-04 | iOS / Android cihaz listesi; canlı ekran, dokunma (idb), Masaüstüne kaydet; yalnız seçilince | tfpc7q, d3yj51, va2qqd | kısmi → ölçüt eklendi | faustian device list/boot/screenshot/tap |
| PRV-05 | Çalıştırma yapılandırmaları (Xcode, Expo, RN, Gradle): çalıştır / durdur / yeniden yükle / kayıt | va2qqd | eksik → yeni madde | faustian device run <yapılandırma>/stop/reload/record → z0a793 |
| PRV-06 | Cihaz bellek bütçesi, açık cihaz sınırı, boşta kapanma, FPS, Android SDK yolu, PATH ara katmanları | va2qqd | eksik → yeni madde | faustian limit set devices.* … |
| PRV-07 | Docker: compose, konteyner, log, inspect, silmeden önce onay, motor seç, temizlik, terminal | va2qqd, d3yj51, xxn13c | kısmi → ölçüt eklendi | faustian docker ps/logs/inspect/rm/engine/clean/shell |
| PRV-08 | RAM göstergesi ve Kaynaklar görünümü (ajan, konteyner, simülatör; uyuyan sohbetler) | va2qqd | eksik → yeni madde | faustian resources [--json] → z0a793 |

### Kod/editör (10 özellik: 8 var, 0 kısmi, 2 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| KOD-01 | Metin editörü (VS Code'un yerine kendi editör) | 3j7e6v, epykpd, qkzqje | var | İSTİSNA: metin editörü penceredir; CLI `faustian open --wait` ile $EDITOR/Faustian açar |
| KOD-02 | Ajan değişiklik işaretleri: hesap rengi, ad, dosya rozeti, bir saatte solma | p7tnh0 | var | faustian changes list/show (ajan ve hesap adıyla) |
| KOD-03 | Kod alanında Sor / Düzelt / Test yaz / Açıkla | 30t1z4 | var | faustian changes ask <parça> "…"; faustian send |
| KOD-04 | Kod başlığı, dal görünümü, dosya geçmişi, Gezginde göster, süzgeç | m9v7bv | eksik → yeni madde | faustian reveal <yol>; git log/branch (terminalin kendi aracı) — İSTİSNA kısmı yazılı |
| KOD-05 | Kod'da Docker ve simülatör kartları; çizili alanın altındaki görünüm / terminal Kod'da açılır | m9v7bv | eksik → yeni madde | İSTİSNA: Kod alanı yerleşimi penceredir; Docker/simülatör CLI komutları var |
| KOD-06 | Fark görünümü ve hepsini incele | p7tnh0, a58qk6 | var | faustian diff; faustian changes diff |
| KOD-07 | Dosya ağacı, dosya bulucu, proje araması | npw0wm | var | İSTİSNA: dosya ağacı ve arama terminalin araçlarıdır (ls, rg) |
| KOD-08 | Terminal | b02v7z | var | faustian term open/attach |
| KOD-09 | Dil sunucusu özellikleri (tanı, hover, tanıma git, yeniden adlandır) | k848at, 8h49b6 | var | faustian check (başsız tanılar) |
| KOD-10 | VS Code ayar ve kısayollarını içe aktar | nxx60h, 11vxf7 | var | faustian import vscode |

### Güncelleme/yayın (11 özellik: 8 var, 2 kısmi, 1 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| GNC-01 | Yeni sürüm bildirimi; kanal (beta / kararlı); 6 saatte bir denetim; elle denetim | 6z0rqg, xgnyww | var | faustian update status/check/channel |
| GNC-02 | macOS'ta Kur ve Yeniden Başlat (aynı geliştirici imzası denetlenir) | 6z0rqg, 3r3s9w | var | faustian update apply |
| GNC-03 | Akışlı, sürdürülebilir indirme ve ilerleme | 6z0rqg | var | faustian update apply |
| GNC-04 | macOS imzalı ve noterli; Intel ve arm64 paketleri | gehhva | var | İSTİSNA: imza ve noter yayın hattının işidir; `faustian doctor` imzayı denetler |
| GNC-05 | Windows kurulumu (yönetici gerekmez, PATH) ve zip | k3mpm5 | var | install.ps1 / iex; winget |
| GNC-06 | Microsoft Store paketi (x64, arm64) | 2n1p85, 4htd99 | var | İSTİSNA: Store paketi pencereli uygulamadır; Store sürümünde komut yerleşik |
| GNC-07 | Linux arşivi ve install.sh | z3gr7n | var | curl … / sh; deb/rpm |
| GNC-08 | Yeniden yükle düğmesi; çalışan ajanları adlarıyla sorar | shb3jd | kısmi → ölçüt eklendi | faustian hub restart (çalışan ajanları sorar) |
| GNC-09 | Site, mağaza ve README metinleri; gizlilik sayfası | 4htd99 | kısmi → ölçüt eklendi | İSTİSNA: site ve mağaza metinleri ürün değil |
| GNC-10 | Yedekle / geri yükle | 7mbds8 | eksik → yeni madde | faustian backup / restore <dosya> → r88avc |
| GNC-11 | Ayarlar, sohbetler, hesaplar güncellemede korunur | nxx60h, tcyt4n | var | faustian doctor (devralınan veri denetimi) |

### Ses (6 özellik: 5 var, 1 kısmi, 0 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| SES-01 | Bitti ve izin sorusunu sesle söyler (Yelda, kısa kalıplar) | c5jpnq, gg70kv | var | faustian voice on/off (yerel TTS) |
| SES-02 | Cihazda konuşma tanıma, 8 sn cevap penceresi, bas-konuş komutu | knsxff, 2f13h8 | var | faustian voice listen (bas-konuş) |
| SES-03 | evet / hayır / sonra / tekrar, anlamadım; belirsizde işlem yok | 4s209w, gg70kv | var | faustian voice (aynı gramer) |
| SES-04 | Yalnız izin listesindeki onaylar sesle; gizli / yol süzgeci | 5j249t | var | faustian voice allowlist |
| SES-05 | Kuyruk, sonra / müsaitim; mikrofon izni yoksa bir kez söyler | e3zy5s, gg70kv | var | faustian voice queue |
| SES-06 | faustian-listen yardımcısı iki mimaride derlenir, imzayla kimliği korunur | 2f13h8 | kısmi → ölçüt eklendi | İSTİSNA: yardımcının imzası yayın hattının işi |

### Bağlantı (6 özellik: 4 var, 2 kısmi, 0 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| BAG-01 | Aynı Wi-Fi (LAN, .local); Windows'un ayırdığı portları atlar | 1kbrgt | kısmi → ölçüt eklendi | faustian phone route <id> wifi |
| BAG-02 | Hızlı tünel: adres yayımlanınca QR; 2 dk'da vazgeç; Cloudflare reddinde bekle | c436nc, b0ct5z | var | faustian phone route <id> cloudflare-quick |
| BAG-03 | Ölü tüneli 2 dk içinde fark edip yeniden başlatır; hub kapanınca tünel kapanır | c436nc | var | faustian phone list --json (tünel durumu) |
| BAG-04 | Adlı tünel (token, host adı); telefon erişimi süresi, süre bitince ne olacağı, uyanık tut | c436nc | kısmi → ölçüt eklendi | faustian phone tunnel set-token; faustian limit set remote.* |
| BAG-05 | 'Bilgisayara ulaşılamıyor' nedenini söyler; sayfa kendini yeniler | g95szh | var | faustian phone list --json last_error |
| BAG-06 | Meşgul bilgisayarda eşleme el sıkışması kaybolmaz | 53q4cd | var | faustian machine add (meşgulde de) |

### Ayarlar/i18n (8 özellik: 4 var, 3 kısmi, 1 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| AYR-01 | Ayarlar paneli | 415m81, pwfs1v | var | faustian settings get/set |
| AYR-02 | v2'nin 54 faustian.* ayarı karşılığıyla okunur | 415m81 | kısmi → ölçüt eklendi | faustian settings get/set (54 ayar) |
| AYR-03 | v2'nin 124 komutu v3'te karşılığıyla (komut çubuğunda) | gymy0f | kısmi → ölçüt eklendi | faustian help (her komutun CLI karşılığı ya da yazılı istisnası) |
| AYR-04 | Kısayollar: ⌘J / ⌘⇧J yeni sohbet, ⌘⌥J arama, ⌘K ve ⌘⇧P komut çubuğu | 00fyzh | kısmi → ölçüt eklendi | İSTİSNA: pencere kısayolları; TUI kendi tuşlarını `?` ile listeler |
| AYR-05 | Türkçe / İngilizce arayüz | v57vpn | var | faustian --lang tr/en; LANG |
| AYR-06 | Faustian Dark tema, logo, boş editörde filigran | v57vpn, 0mf43w | var | İSTİSNA: tema ve logo görseldir; TUI terminal renklerine uyar |
| AYR-07 | Hoş geldin sayfası ve 'Ajanlarını kur' rehberi; güvenilmeyen klasörde çalışır | q80vmy | eksik → yeni madde | faustian setup (ilk kurulum rehberi, terminalde) → 90xbrh |
| AYR-08 | Hiç telemetri yok; çökme raporu yalnız onayla | xq2je7 | var | faustian settings get crash.send |

### Erişilebilirlik (3 özellik: 2 var, 1 kısmi, 0 eksik)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| ERS-01 | Ekran okuyucu ağacı (v2'de VS Code'dan bedava geliyordu) | vzc23z, zna5th | var | İSTİSNA: ekran okuyucu terminal ile çalışır; TUI `--plain` kipi düz metin verir → j2czny |
| ERS-02 | Klavyeyle her yere ulaşma ve odak devri | h5mf9j | var | TUI tamamen klavyeyle → j2czny |
| ERS-03 | Yüksek karşıtlık teması ve yazı boyutu büyütme; telefonda VoiceOver etiketleri | tjxfh0 | kısmi → ölçüt eklendi | faustian --no-color; TUI yüksek karşıtlık → j2czny |

## 8. Tur 4b: seçiciler (sahip kararı, 24 Aralık 2026)

Sahibin ilkesi: her otomatik seçimin görünür bir elle seçeneği var ve kullanılan değer her zaman gösterilir (plan/00 §1, plan/13). v2’de zaten var olan seçiciler eşitlik listesine eklendi. Yeni maddeler: **k1szsc** Bağlantı · Yol seçimi (P2) ve **0tp3s2** Seçici sözleşmesi (P1). 11 maddeye seçici ölçütü eklendi.

| Satır | v2 seçicisi | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| SEC-01 | Eşleme yolu seçimi: Aynı Wi-Fi / hızlı tünel / adlı tünel / herhangi biri; kod yalnız seçilen yola | k1szsc, t76b31 | kısmi → ölçüt eklendi | faustian phone pair --route <yol> |
| SEC-02 | Telefon erişim yöntemleri ayarı (remote.methods) ve süre seçimi | k1szsc, c436nc | kısmi → ölçüt eklendi | faustian limit set remote.* ; faustian phone route |
| SEC-03 | Sohbet başına araç ve hesap seçimi (yeni ajan seçicisi; hesap limitleri satırda) | 0tp3s2, btdpg3 | kısmi → ölçüt eklendi | faustian start --tool --account |
| SEC-04 | Sohbet başına model, efor, kip, otomatik onay; değişince sonraki tur yeni değerle | 79sv81, 0tp3s2 | var | faustian option set |
| SEC-05 | start_agent / Link / CLI ile model, efor, kip; set_chat_option | tyoqxi | var | faustian start --model --effort --mode |
| SEC-06 | Hesap başına varsayılan model | tyoqxi | var | faustian account default-model → r88avc |
| SEC-07 | Hesap grubu seçimi (Grup bağlantısı) | j7br22 | var | faustian account group → r88avc |
| SEC-08 | Güncelleme kanalı (updateChannel: kararlı / beta) ve denetimi kapatma | 6z0rqg, xgnyww | kısmi → ölçüt eklendi | faustian update channel |
| SEC-09 | Bağlantı nerede açılsın: tarayıcı / önizleme / pano | 9m2nc5 | var | İSTİSNA: terminalde bağlantıyı terminal açar |
| SEC-10 | Ajan tarayıcısı açık / kapalı (browser.agents); sayfa önizlemede mi tarayıcıda mı | n7aczp | kısmi → ölçüt eklendi | faustian option set <sohbet> browser agent/preview |
| SEC-11 | MCP giriş sayfası nerede açılsın: hesabın penceresi / olağan tarayıcı / hiçbiri | btdpg3 | var | faustian mcp login --open account/browser/none → 90xbrh |
| SEC-12 | Docker motoru seçimi | va2qqd | var | faustian docker engine <motor> |
| SEC-13 | Ajan adı stili seçimi | q80vmy | var | faustian names style → r88avc |
| SEC-14 | Otomatik önizleme açık / kapalı (autoPreview) | n0da5z | kısmi → ölçüt eklendi | faustian settings set autoPreview |
| SEC-15 | Ses modu: Türkçe ses ve cevap; izin listesi; ses aç / kapa | ftzhrg, 2f13h8 | kısmi → ölçüt eklendi | faustian voice engine/voice/allowlist |

## 9. Tur 4d: CLI sütunu (editörsüz Faustian kararı)

Sahibin kararları (plan/13):
- "Faustian editörsüz, yalnız CLI ile tam çalışır."
- "Sunucuya yalnız CLI kurmak yeter."

Bu kararlarla §7 ve §8'deki her satıra bir **CLI** sütunu eklendi. `acceptance/v2-parity.yaml` dosyasında da her satırda `cli` ve `cli_durum` alanları var.

**167 satırın durumu**

| Durum | Satır |
|---|---|
| CLI biçimi planda zaten var | 107 |
| CLI biçimi yeni maddelerle geliyor | 43 |
| Gerekçeli istisna | 17 |

Yeni maddelerle gelen 43 satırın dağılımı:

| Madde | Satır |
|---|---|
| r88avc | 18 |
| z0a793 | 14 |
| j2czny | 6 |
| 90xbrh | 5 |

**İstisnalar:** CLI'de karşılığı olmayan ya da terminalin kendi işi olan özellikler. Her birinin gerekçesi yaml'daki `cli` alanında yazılı.
- **Telefona özgü:** telefonun dili (TEL-05), Face ID ve telefon arayüzü (TEL-07), Live Activity ve widget'lar (TEL-08).
- **Penceredeki görsel ya da yerleşim:**
  - sohbetteki bağlantının nerede açılacağı (SOH-07, SEC-09);
  - pano (SOH-08);
  - sekme ve taslak (SOH-12);
  - logolar (HES-09);
  - metin editörü (KOD-01; CLI'de `faustian open --wait`);
  - Kod alanı yerleşimi (KOD-05);
  - dosya ağacı ve arama (KOD-07);
  - pencere kısayolları (AYR-04; TUI kendi tuşlarını `?` ile listeler);
  - tema ve logo (AYR-06).
- **Yayın hattının işi:** imza ve noter (GNC-04), Store paketi (GNC-06), site ve mağaza metinleri (GNC-09), ses yardımcısının imzası (SES-06).

Yeni maddeler CLI kolu (`gwwwkc`) altında:

| Id | Madde | Kapı |
|---|---|---|
| j2czny | TUI | G2 |
| 90xbrh | Ekransız sunucu: hesap, araç kurulumu, günlük, kurulum rehberi | G2 |
| 6nq8bx | Docker'da ekransız sunucu kabul hattı, her PR'da | G2 |
| r88avc | CLI eşliği III-a | G1 |
| z0a793 | CLI eşliği III-b | G2 |

## 10. Tur 4e: Docker · Git · Worktree (sahip kararı)

Yeni akış kapsayıcısı **vrgd9z** (kökün altında). v2 taraması: `extension/docker/*`, `dockerui.js`, `faustian.docker.*` ayarları ve komutları, `workitems/git.js` (madde worktree ve dalı, değişen dosyalar, commit listesi, dala göre fark, kabulde commit), `shell/kod.js` (Bu dalda, dal görünümü, dosya geçmişi, git farkı), `projects.openWorktree`. Mevcut maddeler çoğaltılmadı; `dgw` bayrağıyla bağlandı.

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| DGW-01 | Docker işlemleri üç katmanlı: okuma / işletme / yıkıcı; yıkıcı işlem her zaman onay ister | e6tthf, va2qqd | kısmi → ölçüt eklendi | faustian docker <işlem> (yıkıcı işlem onay kartı bekler; --yes yalnız sahip TTY'sinde) |
| DGW-02 | Konteynerde terminal ve terminalin açılacağı yer (docker.terminalLocation) | by65mt, xxn13c | kısmi → ölçüt eklendi | faustian docker shell <konteyner> |
| DGW-03 | Docker eklentilerini kur (VS Code Docker eklentisi) | by65mt | eksik → yeni madde | İSTİSNA: v3'te VS Code eklentisi yok |
| DGW-04 | Log ve incelemede sırlar gizlenir | zzkypd | kısmi → ölçüt eklendi | faustian docker logs/inspect (sırlar gizli) → zzkypd |
| DGW-05 | Docker bölümü açık / kapalı (docker.enabled) | zzkypd | kısmi → ölçüt eklendi | faustian settings set docker.enabled |
| DGW-06 | Proje maddesi kendi worktree'sinde ve dalında başlar (dal adı maddeden) | dvvkc0, frab1w | kısmi → ölçüt eklendi | faustian item start <id> (worktree + dal); faustian worktree list → frab1w |
| DGW-07 | Maddenin değişen dosyaları, commit'leri ve dala göre farkı (inceleme sayfası) | dvvkc0, c2yqgm | kısmi → ölçüt eklendi | faustian item diff/commits <id>; faustian git diff → c2yqgm |
| DGW-08 | Kabulde commit; ajan commit'inde ortak yazar satırı | dvvkc0, 5szx1c | kısmi → ölçüt eklendi | faustian item accept <id> (commit) |
| DGW-09 | Maddenin worktree'sini aç (projects.openWorktree) | frab1w | eksik → yeni madde | faustian worktree open <id> → frab1w |
| DGW-10 | Kod 'Bu dalda': ana dala göre ajan başına değişen dosyalar | m9v7bv, tna78z | var | faustian git diff --base main --by-agent → c2yqgm |
| DGW-11 | Dosya geçmişi ve git farkını açma (viewHistory, viewDiff) | m9v7bv, tna78z | var | faustian git log --follow <dosya>; faustian diff → c2yqgm |
| DGW-12 | Hoş geldin sayfasında klasörün git durumu | q80vmy, c2yqgm | kısmi → ölçüt eklendi | faustian git status → c2yqgm |

## 11. Tur 4h: takip (yıldız) ve Önemli bayrağı (v2 beta.22)

| Satır | v2 özelliği | v3 maddeleri | Denetim sonucu | CLI |
|---|---|---|---|---|
| SOH-23 | Sohbeti takibe al; "Takipte" grubu listenin en üstünde | kji5r2, j2czny | kısmi → ölçüt eklendi | faustian chat star\|unstar → r88avc |
| SOH-24 | Önemli bayrağı; önemli sohbetler önce sıralanır | kji5r2, j2czny | kısmi → ölçüt eklendi | faustian chat flag\|unflag → r88avc |
| SOH-25 | Yıldız ve Önemli telefonla eşitlenir | 8638q4, c436nc | kısmi → ölçüt eklendi | faustian chats --json → r88avc |
| SOH-26 | Link işlemleri, `list_chats` alanları, MCP `set_chat_flag` | g19yb1, r88avc | kısmi → ölçüt eklendi | faustian call chat.setFlag → r88avc |
