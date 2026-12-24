# 03 (derin) · Arayüz, tur 2: özet (sade Türkçe)

*[03-ui-stack-deep.md](03-ui-stack-deep.md) belgesinin kısa özeti. Yalnız plan, ürün kodu yok.*

**Ada** = uygulama penceresinin içinde duran, sistemin web görünümüyle açılan küçük bir web sayfası (sohbet, kabuk sayfaları, görüntüleyiciler, önizleme).

## Kısaca

1. **Uygulama:** tek Rust süreci, GPUI ile. Her pencerede bir `Workspace` var: üst çubuk, ray (Filo), tuval, alt çekmece, üstte açılanlar. Tuvaldeki bölme sayısı kullanıcının ayarladığı bir limittir (`ui.maxPanes`); paneller serbestçe yerleştirilir (aşağıdaki sahip kararı). Düzen: Grid, Stack, Focus. Asıl veri hub'da (`faustiand`); uygulama yalnız kopyasını tutar.
2. **Eylemler:** tek eylem kaydı. Kısayollar, komut paleti (⌘K), adalar ve CLI hep bunu kullanır. Kısayol tabanı VS Code'dan (MIT) gelir, üstüne tasarımın tuşları, en üste kullanıcının `keymap.json` dosyası. Zed'in kısayol dosyaları alınmaz (GPL).
3. **Tema:** tek kaynak `design/tokens/tokens.json`. Bundan `tokens.rs`, `tokens.css`, `hljs-theme.css` üretilir.
4. **Adalar:** her ada kendi web görünümünde, **en üst belge olarak** açılır. İç içe çerçeve yok. v2'deki bozuk kopyala/yapıştırı bu düzeltir. Tek, sürümlü bir köprü var (`schema/island-bridge.json`). Ağ yok, dışarı gezinme yok, sıkı CSP.
5. **Ölçüm (M5, WKWebView):** ayrı web görünümündeki her sohbet ~**28 MB**, tek görünümdeki iframe ~**15 MB**. Yine de karar: **görünen her sohbet bölmesine bir web görünümü, en çok 6 canlı.** S3 bunu üç işletim sisteminde gerçek sohbet sayfasıyla doğrulayacak.
6. **CLI:** uygulama hub'a `ui` istemcisi olarak bağlanır. `faustian ui …` ile pencere açılır, odak değişir, eylem çalışır, ağaç okunur, ekran görüntüsü alınır.

**Öneri:** S1–S3'e başla. D-G kapısından önce P1 arayüz işine başlama. S3'te gerçek sohbet adası R-mac'te **35 MB**'ı geçmezse bölme başına adayı kabul et.

## Tur 1'e göre ne değişti

- **Sohbet:** tek ortak web görünümü yerine, görünen her sohbet bölmesine bir web görünümü. Bir web görünümü tek dikdörtgendir, 6 bölmeye yayılamaz.
- **Yazma kutusu:** v3.0'da adanın içinde kalır (`media/chat.js`). Adanın üstüne açılan pencerede ada gizlenmez, **dondurulur**: son görüntüsü resim olarak gösterilir.
- **Linux:** X11 çocuk görünümü; Wayland'da adalar açıkken XWayland. S1'de WPE denemesi. **CLI:** yeni `ui` işlem grubu.

## Önemli kurallar ve sayılar

- **Arayüz iş parçacığı (B17):** web görünümü çağrıları hep eşzamansız. Web görünümü açmak ≤ **8 ms**, karede en çok **1** açılış. Hub olayları karede en çok **2 ms**. Hata ayıklama derlemesinde **50 ms** bekçisi var.
- **Ölçüler:** üst çubuk 40 px, ray 248 px, bölme başlığı 36 px. Pencere 960 px'ten darsa ray 56 px'e iner. Bölme en az 360 px genişlikte.
- **Bölme kuralları:** bir sohbet bir pencerede tek bölmede görünür. Grid hiç kaymaz; 7. bölme gelince Stack'e geçilir ve kullanıcıya söylenir. Bölme başlığı yereldir; ajan adı ve durumu hiç gizlenmez.
- **`ui/state.json`:** 1 sn gecikmeli ve çıkışta yazılır, `.bak` yedeği tutulur. Bozuksa `.bak`, o da yoksa varsayılan. Daha yeni sürümün dosyasıysa üstüne yazılmaz. Her ada için son görüntü `ui/snap/` altında (en çok 6 dosya, her biri ≤ 2 MB). Açılışta ada hazır olana kadar bu görüntü gösterilir.
- **Palet:** 640 px, öneklerle (`>` eylem, `@` ajan, `#` dosya, `!` iş). Son satır hep "Ajana iş ver". Açılış ≤ **16 ms**; 50.000 dosyada sonuç ≤ **30 ms**.
- **⌘K çakışması:** ⌘K paleti hemen açar. Palet boşken ikinci tuş bir VS Code ⌘K akorunu tamamlarsa palet kapanır, akor çalışır. Bekleme yok.
- **Ayrılmış kısayollar:** ada odaktayken de uygulamanın olan tuşlar (palet, ⌘N, ⌘I, ⌘1…9, ⌘W, F6, ⌘Q vb.).
- **İpucu kipi:** ⌘ (Windows/Linux'ta Ctrl) 400 ms basılı tutulunca tuşlar gösterilir.
- **Tek harfli tuşlar** (Y/A/N/J/K/S) yalnız kart ya da liste odaktayken çalışır, yazı alanında asla.
- **Kontrast:** WCAG 2.2 AA; yazı 4.5:1, odak halkası 3:1. CI'da `--check` denetler.

## Köprü (ada ↔ uygulama)

- Her adanın kendi dinleyicisi var; mesajda ada kimliği yok, bu yüzden başka ada taklit edilemez.
- Mesaj sınırı **1 MiB** (`chat.update` en çok 4 MiB, büyükse 256 öğelik parçalar). Ada başına saniyede en çok **500** mesaj.
- Sürüm içinde yalnız ekleme yapılır. `xtask bridge --check` sapma olursa CI'yi kırar.
- Türe göre izin listesi: `chat.*` yalnız sohbet adası ve yalnız kendi sohbeti için. `web` türünün (kullanıcının önizleme tarayıcısı) hiç köprüsü yok. `test.*` yalnız `automation` derlemesinde.
- Ada türleri: `chat` (≤ 6 canlı), `shell` (pencere başına 1), `viewer` (pencere başına ≤ 4), `web` (≤ 24).
- **Güvenlik:** köken `faustian-island://<tür>/`, sayfalar ikilinin içinde. `connect-src 'none'` (ağ yok), satır içi betik yok, dışarı gezinme iptal, kamera/mikrofon/konum kapalı. Ajan resimleri yalnız `faustian-file://<token>` ile gelir.
- **Pano:** kopyala düğmesi `clip.write` gönderir; son **1 sn** içinde kullanıcı tıkı yoksa yok sayılır. Bırakılan dosyalar toplam ≤ **50 MB**.
- **IME:** yazı birleştirme tamamen motorda kalır. Birleştirme sürerken hiçbir tuş iletilmez.

## Bellek (6 sohbet adası)

- Ölçüm: 1 görünüm ~48 MB, 3 görünüm ~105 MB, 6 görünüm ~**189 MB**; v2 modeli (1 görünüm, 6 iframe) ~**124 MB**. Fark ~65 MB.
- **Bütçe (R-mac, B14):** uygulama ≤ 110 MB, hub ≤ 70 MB, `faustian-mcp` 5 × 5 MB, **adalar ≤ 195 MB**. Ayar: `islands.chat.budgetMb` (R-mac'te 195).
- **Yaşam döngüsü:** CANLI → gizlenince ILIK → 120 sn sonra ya da bütçe aşılınca DONUK (web görünümü kapanır, yalnız resim kalır). Geri açılış B2 ≤ **500 ms**.
- **Sınırlar:** CANLI ≤ 6, ILIK ≤ 2. Odaktaki ada hiç dondurulmaz.
- **Uzun sohbet:** en çok 200 öğe yüklü, DOM ≤ ~2.000 öğe; eskiler `chat.fetchEarlier` ile gelir.
- **Yedek plan:** S3 başarısızsa (ada > 35 MB ya da B14 bozuk) yerel sohbet günlüğü öne alınır.

## Çökme ve hata

- Ada çökerse son resim + "Yeniden yükleniyor", bir kez hemen yeniden yüklenir; 60 sn içinde ikinci çökmede elle "Yeniden yükle". Taslak son `chat.draft`'tan gelir. 3 sn yanıt yoksa ada kapatılıp yeniden açılır.
- Hub koparsa yazma kutusu salt okunur ("Bağlantı yok"), kendiliğinden yeniden bağlanır.

## Önizleme, ajan tarayıcısı, simülatör

- **Kullanıcının önizlemesi:** sistem web görünümü, ayrı kalıcı depo, köprü yok, ajan onu asla sürmez. "Ajana ver" yalnız URL'yi verir, çerezi değil.
- **Ajan tarayıcısı:** hub'daki Chromium. Uygulama onu `FrameSurface` ile JPEG kareleri olarak gösterir. Kare onayı gelmeden yenisi gelmez. Bütçe (S10): 15 fps'te R-mac'te tek çekirdeğin ≤ %3'ü, R-win'de ≤ %6'sı. Gizli bölme 1 sn içinde aboneliği bırakır. Simülatörler de aynı `FrameSurface` ile gösterilir.

## Erişilebilirlik

- AccessKit kullanılır. GPUI'nin kendi desteği doğrulanmadı, o yüzden ağaç bizim `fa-ui` verimizden kurulur. Her etkileşimli öğe `A11y` ve `test_id` olmadan derlenmez.
- Tek ağaç üç işe yarar: ekran okuyucu, `faustian ui tree --json`, test sürücüsü.
- F6 / ⇧F6 bölgeler arası gezer. Yeni izin kartı odağı çalmaz, sesli duyurulur. Ajan bitişleri 5 sn'de en çok bir duyuru.
- Sistem ayarlarına uyulur: az hareket, yüksek kontrast, yazı boyutu.

## CLI komutları

Hepsi `--json`, `--machine <ad>`, `--window <id|proje>`, `--timeout` alır.

- `faustian ui status`, `faustian ui tree [--pane P] [--role R] [--test-id T]`
- `faustian ui open chat|file|diff|preview|device|terminal …` (`--start` uygulamayı açar)
- `faustian ui focus|close <pane>`, `faustian ui layout [grid|stack|focus]`
- `faustian ui run <action> [--args JSON]` (`Confirm::Ask` için `--yes` gerekir)
- `faustian ui actions`, `faustian ui keymap [check <file>]`, `faustian ui theme [list|set <name>]`
- `faustian ui preview open|back|reload|shot`, `faustian ui screenshot --out f.png`
- `faustian ui wait <event>` (betiklerde `sleep` yerine), `faustian open <path>[:line]`

**Çıkış kodları** (11 §4.4 tablosu): 9 pencere yok, 4 bulunamadı, 5 izin yok, 124 zaman aşımı, 10 protokol, 2 kullanım, 3 çalışmıyor.
Ajanlar (MCP) yalnız `ui_open`, `ui_focus`, `ui_status` alır; ekran görüntüsü ve ağaç okuma sohbet başına izinle. Başka bilgisayarlar için `ui` izinleri varsayılan kapalı. Test sürücüsü: `faustian --automation <sock>`, yalnız `automation` derlemesinde.

## İşler

Boy: S = 1–2 gün, M = 3–4 gün, L = 5 gün. P1 işleri D-G kapısından sonra başlar.

| id | iş | boy | faz |
|---|---|---|---|
| UI-S1.1 | GPUI sürümünü sabitle, 6 hedefte merhaba penceresi | S | P0 |
| UI-S1.2 | macOS ada barındırıcısı; gecikme ≤ 1 kare | M | P0 |
| UI-S1.3 | Windows ada barındırıcısı; gecikme ≤ 2 kare | M | P0 |
| UI-S1.4 | Linux ada barındırıcısı (X11 + XWayland) | M | P0 |
| UI-S1.5 | WPE → GPUI dokusu denemesi (Wayland) | L | P0 |
| UI-S1.6 | Köprü v0, CSP, gezinme engeli | M | P0 |
| UI-S1.7 | Odak devri, ayrılmış kısayollar, F6 | M | P0 |
| UI-S1.8 | IME ve pano testi (iç içe ve düz) | M | P0 |
| UI-S1.9 | Dondurma: ada üstünde yerel pencere | S | P0 |
| UI-S1.10 | Test sürücüsü denemesi | M | P0 |
| UI-S1.11 | S1 raporu, işletim sistemi başına karar | S | P0 |
| UI-S2.1 | Anlamsal ağaç + VoiceOver | M | P0 |
| UI-S2.2 | Windows: Narrator, NVDA | M | P0 |
| UI-S2.3 | Linux: Orca | M | P0 |
| UI-S2.4 | Ada ağacının birleşmesi, odak sırası | S | P0 |
| UI-S2.5 | Editör satırının okunması denemesi | M | P0 |
| UI-S2.6 | Ekran okuyucu kararı + CI yoklaması | S | P0 |
| UI-S3.1 | v2 sohbet ve kabuk sayfalarını paketle | M | P0 |
| UI-S3.2 | Kayıtlı sohbetleri besleyen sahte hub | S | P0 |
| UI-S3.3 | Bellek ölçümü: 1/3/6 sohbet adası | L | P0 |
| UI-S3.4 | Donuktan canlıya geçiş; B2 ≤ 500 ms | M | P0 |
| UI-S3.5 | 5.000 öğelik sohbette kaydırma (B8) | M | P0 |
| UI-S3.6 | S3 raporu: ada mı, yerel sohbet mi | S | P0 |
| UI-1.1 | Crate düzeni, zorunlu a11y/test_id'li bileşenler | M | P1 |
| UI-1.2 | Tema dosyası üretimi + kontrast denetimi | M | P1 |
| UI-1.3 | Açık/koyu/yüksek kontrast tema, adalara canlı geçiş | S | P1 |
| UI-1.4 | Pencere, `Workspace`, `state.json` geri yükleme | L | P1 |
| UI-1.5 | İşletim sistemine göre pencere çerçevesi | M | P1 |
| UI-1.6 | Üst çubuk ve rozetler | M | P1 |
| UI-1.7 | Ray (Filo): canlı ajan satırları, ⌘1…9 | M | P1 |
| UI-1.8 | Tuval: Grid/Stack/Focus şablonları ve bölme işlemleri (sabit 6 sınırı kalktı; serbest yerleştirme ayrı maddede) | L | P1 |
| UI-1.9 | Eylem kaydı ve `ui actions` dökümü | M | P1 |
| UI-1.10 | Kısayol motoru (VS Code tabanı, akorlar) | L | P1 |
| UI-1.11 | Kullanıcı `keymap.json`, çakışma denetimi, ipucu kipi | M | P1 |
| UI-1.12 | Komut paleti; açılış ≤ 16 ms | L | P1 |
| UI-1.13 | Bildirim, onay, seçim, ilerleme, dosya pencereleri | M | P1 |
| UI-1.14 | Ada yöneticisi: canlı/ılık/donuk, bütçe | L | P1 |
| UI-1.15 | Ada çökme ve donma kurtarması | M | P1 |
| UI-1.16 | Köprü v1 şeması, kod üretimi, izin listeleri | M | P1 |
| UI-1.17 | Sohbet bölmesi: yerel başlık + sohbet adası | L | P1 |
| UI-1.18 | Kabuk adası: sayfaları taşı, tasarıma uyarla | L | P1 |
| UI-1.19 | Pano hizmeti, dosya yapıştırma | M | P1 |
| UI-1.20 | Dondurma hizmeti (palet, bildirim, sürükleme) | M | P1 |
| UI-1.21 | Bekleyenler (⌘I), Y/A/N/J/K/S | M | P1 |
| UI-1.22 | Kullanıcı önizleme bölmesi, ayrı depo | M | P1 |
| UI-1.23 | `FrameSurface`: kare çözme, onay, dokunma | M | P1 |
| UI-1.24 | `UiControl` ve hub `ui.*` işlemleri | M | P1 |
| UI-1.25 | CLI `faustian ui …`, çıkış kodları | M | P1 |
| UI-1.26 | Otomasyon sürücüsü (yayında yok) | L | P1 |
| UI-1.27 | Ada test yoklayıcısı (`test.*`) | M | P1 |
| UI-1.28 | İskelet için AccessKit, canlı duyurular | L | P1 |
| UI-1.29 | TR/EN metin tabloları, sözde dil testi | S | P1 |
| UI-1.30 | Çoklu pencere, tek örnek, URL ile açma | M | P1 |
| UI-1.31 | Ada çağrılarını da izleyen bekçi; kare ≤ 16 ms | S | P1 |
| UI-1.32 | Terminal çekmecesi kabı | S | P1 |

## Sahibe açık sorular

1. Görünen her sohbet bölmesine bir web görünümü (sohbet başına ~+13 MB)? → **Evet.** Yedek: yerel sohbet günlüğü.
2. Wayland'da v3.0 için bütün uygulama XWayland'da çalışsın mı? → **Evet.** Yerel Wayland (WPE) kararı G0'da, S1.5'e göre.
3. En düşük macOS sürümü? → **macOS 13.** 13'te önizleme için tek ayrı depo. Son kararı 08 verir.
4. ⌘K = palet, VS Code ⌘K akorları boş paletten tamamlansın mı? → **Evet.**
5. Ajanlar (MCP) ekran görüntüsü alabilsin, ağacı okuyabilsin mi? → **Varsayılan hayır**, sohbet başına izinle.
6. Başka bilgisayarlar için `ui` izinleri varsayılan kapalı mı? → **Evet.**
7. v3.0'da yerel yazma kutusu? → **Hayır**, S1.8 ya da S3 testi başarısız olmazsa.
8. MPL-2.0 crate'leri (ör. `nucleo-matcher`) izin listesine girsin mi? → **Evet**, `cargo-deny`'de listelenerek.

## Sahip kararı: esnek arayüz (24 Aralık 2026)

Sahip: arayüz bugünkü planda fazla katı; "en çok 6 bölme", yalnız Izgara/Yığın/Odak ve sabit boyutlar kalkar. Bu bölüm önceki bölüm sınırlarını geçersiz kılar (plan/13 "Karar: esnek arayüz").

- **Serbest yerleştirme.** Her panel (sohbet, editör, terminal, önizleme, Docker, Git, işler, Pano, Bilgisayarlar…) sürüklenip her yere bırakılır. Yatay ve dikey bölme ile sekme grupları vardır. Panel yeni pencereye ya da ikinci monitöre koparılabilir. Ray solda, sağda ya da gizli olabilir. Alt çekmece taşınabilir. Izgara/Yığın/Odak bu düzenin hazır şablonları olarak kalır.
- **Sabit 6 bölme sınırı yok.** Bölme sayısı limit kaydında kullanıcının ayarladığı bir limittir (`ui.maxPanes`, plan/18). Canlı ada sayısı (`ui.liveIslands`) ayrı kalır. Görünmeyen sohbetler uyur, yani bellek yine sınırlıdır: fazladaki adalar ılık ya da donuk duruma geçer.
- **Kayıtlı düzenler.** Adlı düzenler, proje başına varsayılan düzen ve tek tuşla geçiş vardır.
- **Düzen betiklenebilir.** `faustian ui layout save/load/list/apply` ve MCP araçları (`list_layouts`, `apply_layout`, `save_layout`) vardır. Ajan arayüzü yeniden düzenleyebilir; sahibin düzenini silmek kart ister.
- **Özelleştirme.** Her kısayol yeniden eşlenir. Yoğunluk sıkı ya da rahat olabilir. Yazı boyutu ayarlanır. Kullanıcı temaları tek bir token dosyasından yüklenir.
- **Yüzey seçimi değiştirilebilir.** Düzen panelleri kararlı kimlik ve türle kaydeder (`chat`, `editor`, `docker`…), çizim yolunu (web adası ya da GPUI) kaydetmez. Bir yüzey ileride web adasından GPUI'ye (ya da tersine) geçse de kayıtlı düzenler bozulmaz.

