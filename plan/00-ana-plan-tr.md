# 00 · Faustian v3: ana plan (Türkçe)

*plan/01–10 dosyalarının özeti. Yalnız plan: hiçbir şey yapılmadı. Sahibi G0 kapısında "başla" demeden kimse yapmaya başlamaz. Ayrıntılı İngilizce sürüm: `plan/00-master-plan.md`.*

## Beş satırda

1. **Karar:** v3, **Rust** ile yazılmış ve **GPUI** (Zed'in Apache-2.0 lisanslı arayüz kütüphanesi) ile çizilen yerel bir uygulama olacak. Web yalnız **adalarda** kalır: önizleme tarayıcısı ve ilk sürümde bugünkü kabuk ekranları ile sohbetler (neredeyse olduğu gibi).
2. **Çatallamak mı, yapmak mı:** **hiçbir editörü çatallamıyoruz; serbest lisanslı parçalarla kendimiz yapıyoruz.** Zed'in editör parçaları GPL-3.0; kullanırsak Faustian'ın MIT lisansı biter. GPUI, tree-sitter, terminal ve ACP gibi Apache/MIT parçaları alıyoruz; editörü, ajan incelemesini, kabuğu ve hub köprüsünü biz yazıyoruz.
3. **Eklentiler:** v3.0'da dışarıdan eklenti sistemi yok; VS Code eklentilerini çalıştıran bir katman **hiç** olmayacak. Dil desteği içeride (tree-sitter + LSP). Ajanlar MCP ile genişler. VS Code temaları, ayarları ve tuşları veri olarak içe aktarılır. WASM eklenti sistemi v3.1'de.
4. **Süreçler:** hub (`faustiand`) tek uzun ömürlü süreç olur. Bütün ajan oturumları, terminaller, sohbet kayıtları ve ajanların değişiklikleri onda durur. Uygulama, telefon gibi bir istemcidir. **`faustian` komutu da (CLI) birinci sınıf bir istemcidir:** her özellik pencere açmadan, JSON ile ve sabit çıkış kodlarıyla komut satırından çalışır (§11). Alfa ve v3.0 hub'ı kanıtlanmış Node hub'dır (Node SEA, uygulamayla gelen sabit Node). **Rust hub ilk günden paralel yazılır**; kâhin testleri %100 yeşil olunca hub tek seferde Rust'a geçer. Karışık (Rust + Node çocuk) hub hiçbir zaman çıkmaz (plan/13 'Karar: hub dili').
5. **Yol:** altı aşama (P0 denemeler → P1 iskelet → P2 Kod ve kapalı beta → P3 açık beta → P4 3.0'a geçiş → P5 v2'nin emekliliği). Her aşamanın sonunda yazılı bir "geç / geçme" kapısı var. v3 önce v2'nin yanında **"Faustian Preview"** adıyla çıkar; v2'nin yerini yalnız geçişte alır. Emek (09'un tahmini, 2. turun iş listeleriyle güncellendi, plan/12 §8): **ajanlarla yaklaşık 65 kişi-ay (50–80 arası); 3 mühendisle 21–22 ay, 4 mühendisle yaklaşık 17 ay.** *Tur 3b (plan/15 §11), v2'de ölçülmüş ajan hızıyla: ~6.700 ajan-saati (2.400–16.500). 8 paralel ajanla iç kullanım (G1) olası ~57 gün (19–143), herkese 3.0 (G4) olası ~150 gün, ~5 ay (58–335). Bunun ~75 günü sahibin kapı ölçütlerindeki bekleme süreleridir (2 hafta kullanım, betalar, kademeli dağıtım). Tur 4 (plan/17, v2 eşitlik denetimi): 142 v2 özelliğinden 77'si eksik ya da kısmiydi; 11 yeni madde açıldı, 20 maddeye ölçüt eklendi. Yeni toplam ~7.700 ajan-saati (seçiciler, limit kaydı, editörsüz CLI ve Docker · Git · Worktree dahil); G1 ~59 gün, G4 ~157 gün (60–357). Kişi-ay sayıları insan ölçeğidir; takvim için §11'deki ajan ölçeği geçerlidir.* Buna ek olarak v2'nin bakımı paralel yürür (5–8 kişi-ay). **v3, v2'nin yerini ancak "her v2 özelliği hâlâ çalışıyor" listesi (`acceptance/v2-parity.yaml`) yeşilken alabilir** (10).

**2. tur.** Beş konu derinleştirildi: [11-cli-deep.md](11-cli-deep.md) (yeni), [04-editor-core-deep.md](04-editor-core-deep.md), [05-agents-terminal-hub-deep.md](05-agents-terminal-hub-deep.md), [03-ui-stack-deep.md](03-ui-stack-deep.md), [08-platforms-release-deep.md](08-platforms-release-deep.md). Aralarındaki çelişkiler **[12-round2-decisions.md](12-round2-decisions.md)** dosyasında çözüldü; bu plan o kararları içeriyor. Ana değişiklikler:
- CLI ayrı ve önemli bir iş akışı oldu (§11).
- Tek bir çıkış kodu tablosu ve tek bir protokol şeması var.
- B4 bölündü; B19–B29 eklendi.
- 1. turun yedi kararı değişti (§3, C15–C21).
- Emek ~65 kişi-ay oldu.

---

## 1. Kararlar

> **İlke (sahip, 24 Aralık 2026): her otomatik seçimin elle seçeneği var.** Bağlantı yolu, sohbet ve iş maddesi başına araç/hesap/model/efor/kip, hesap başına varsayılan model, ses motoru ve sesi, ajan tarayıcısı ya da önizleme, güncelleme kanalı ve bildirim kanalları elle seçilebilir. Kullanılan değer her zaman görünür, zorlanan seçim sessizce düşmez. Seçiciler UI, CLI, MCP ve telefonda ölçütlü ve testli birinci sınıf özelliklerdir (plan/13, maddeler 0tp3s2 ve k1szsc).

> **İlke (sahip, 24 Aralık 2026): her limit her yerden ayarlanır.** Bütün limitler tek kayıttadır (plan/18) ve Ayarlar, `faustian limit`, telefon ve MCP `get_limits` / `set_limit` ile değişir; değer ve varsayılan görünür, aralık dışı değer reddedilir. Ajan MCP'den sıkılaştırabilir; sahibi koruyan bir limiti gevşetmek sahibin kartta onayını ister. Her değişiklik geçmişe yazılır ve geri alınabilir (madde 0zx3k0).

| Soru | Karar | Yedek seçenek | Kaynak |
|---|---|---|---|
| Dil | **Rust**: uygulama, editör, terminal, güncelleyici ve her yeni yerel parça. TypeScript yalnız web adalarında, telefon uygulamasında ve geçişe kadar Node SEA hub'ında kalır; Rust hub paralel yazılır, kâhin %100 olunca tek seferde geçilir. | C# + Avalonia (GPUI denemeleri başarısız olursa) | 02 |
| Arayüz | **GPUI**: pencere, üst çubuk, sekmeler, editör, terminal, simülatör kareleri. **Sistem web görünümü** (WKWebView, WebView2, WebKitGTK): kabuk ekranları, sohbetler (**görünen her sohbet paneline bir web görünümü, en çok 6 canlı**, 03-deep), kullanıcının önizlemesi. | **Tauri v2**, en son Electron + Rust | 03 |
| Çatal / göm / yap | **Yap**, Apache/MIT parçalarla. Zed'i yalnız tasarım için oku, GPL kodu asla kopyalama. | Sahip GPL'i kabul ederse Zed çatalı | 07 |
| Editör çekirdeği | `gpui_sum_tree` üstünde kendi rope'umuz, çapalar (anchor), **her düzenlemenin yazarı** (kullanıcı / hangi ajan / LSP / disk), parça parça kabul · ret · sor. Ajanların değişiklikleri **hub'daki inceleme defterinde** durur (P1'de ilk sürüm); uygulama kapalıyken de incelenebilir. 50 MB'tan büyük dosyalar mmap ile değil **`pread`** ile okunur. | Ropey (deneme yavaş kalırsa) | 04, 04-deep |
| Ajanlar ve hub | Oturumlar, **sayfa sayfa yüklenen sohbet kayıtları**, **terminaller (`faustian-term`)** ve inceleme defteri hub'da; **tek ortak `faustian-mcp`**; uygulama `ui` rolüyle bağlanır; ACP tek ajan yolu; telefon ve bilgisayar protokolleri **değişmez** | Hub'ı baştan Rust'ta yazmak (paralel kolda yürür; geçiş kâhin ölçütüyle) | 05, 05-deep |
| CLI | **Birinci sınıf istemci** (Rust, tek dosya; aynı dosya `faustian-mcp` olarak da çalışır). Her işlemin bir komutu var, CI denetler; her v2 komutu çalışmaya devam eder; `faustiand` sunucuda ve CI'da pencere olmadan çalışır; tek çıkış kodu tablosu (11 §4.4) | — | 11-deep, plan/12 |
| Ajan tarayıcısı | Hub'ın başlattığı bir Chromium, CDP ile; sohbet başına bellekte profil. Kullanıcının önizlemesi sistem web görünümü; ajanlar onu sürmez. | Önizleme için gömülü CEF (+100 MB) | 05, 03 |
| Eklentiler | v3.0'da yok; v3.1'de WASM; VS Code eklenti katmanı asla | — | 06 |
| Yayın | Önce yan yana "Faustian Preview", sonra yerinde geçiş. **Her platform ayrı yayınlanır** (üç Mac makine havuzu; yedek olarak Linux'ta imza). Ed25519 imzalı, **kaldığı yerden devam eden, ilerleme gösteren ve fark indiren** kendi güncelleyicimiz; isteğe bağlı çökme raporları. Herkese açık ilk v3'ten önce **v2 koruma sürümü (V2G)**. Linux Preview P4'e kadar tarball ile | — | 08, 08-deep |
| Kabuk | **Kesin:** arayüz kabuktur. v2'de PR #79 ile varsayılan olarak açık (`faustian.shell.enabled` = true, v2.0.0-beta.20). Eski ağaçlar, durum çubuğu ve menüler taşınmaz. | — | koordinatör |

**"En hızlı" neden sağlanıyor:** açılış, bellek ve kare süresini yerel uygulama belirler (Rust, çöp toplayıcı yok, GPU ile metin). Hub küçük (bugün 11–15 MB) ve G/Ç'ye bağlı; belleğin çoğunu ajanların kendi süreçleri yiyor. Kullanıcı için en büyük bellek kazancı: sohbet başına ~50 MB'lık Node yardımcılarının ve pencere başına eklenti sunucularının kalkması.

## 2. Mimari tek resimde

```
 ┌──────────────── Faustian uygulaması (Rust, tek süreç, çok pencere) ────────────────┐
 │ GPUI: pencere · üst çubuk · sekmeler · komut çubuğu · ayarlar · tuşlar             │
 │ ┌──────── Kod (yerel) ─────────┐  ┌──────── web adaları (sistem web görünümü) ─┐ │
 │ │ editör · fark · hepsini incele│  │ Pano, Ajanlar, Projeler, İşler             │ │
 │ │ rope + yazarlı günlük + çapa  │  │ sohbetler: görünen her panele bir görünüm  │ │
 │ │ tree-sitter · LSP · arama     │  │ kullanıcının önizleme tarayıcısı           │ │
 │ │ ajanı tanıyan dosya izleyici  │  └──────────── postMessage köprüsü ──────────┘ │
 │ └───────────────────────────────┘  terminal görünümü (faustian-term'den çizer)   │
 └───────────────────────────────┬───────────────────────────────────────────────────┘
                                 │ hub.sock, UI protokolü v4 (rol "ui")
 telefon (Expo) ── WS :47321 ────┤
 diğer bilgisayarlar ── WIRE 1 ──┤
 faustian komutu, MCP ───────────┤
 ┌───────────────────────────────┴───────────────────────────────────────────────────┐
 │ faustiand (hub; alfa Node SEA · Rust hub paralel, kâhin)                           │
 │ ajan oturumları · izin kartları · sohbet kayıtları · inceleme defteri · işler    │
 │ docker · cihazlar · kullanım · telefon                                            │
 └──────┬──────────────────┬────────────────────┬────────────────────┬──────────────┘
        │ ACP (stdio)      │ ACP / HTTP / röle  │ CDP                │ araçlar, PTY
  ajan CLI'ları       faustian-mcp (Rust,   ajan tarayıcısı     faustian-term (her PTY),
  (claude, codex, …)  tek ortak sunucu)     için Chromium       cloudflared, simctl, adb
```

Kurallar:
- **Editör tamponu ile arayüz aynı süreçte ve aynı iş parçacığı modelinde** (Xi projesinin dersi). Ajanlar, LSP sunucuları ve hub ayrı süreçler.
- **Uygulama asla ajan başlatmaz;** yalnız hub başlatır.
- **Metne işaret eden her şey bir çapadır; her düzenlemenin bir yazarı vardır.**
- **Her protokol için tek şema kaynağı** (`schema/hub/` ve `schema/chat-items.json`, plan/12 §6); JS, Rust ve TypeScript kodu bundan üretilir. **Her işlemin bir CLI komutu var**; CLI'ın çıkış kodları tek tablodan gelir (11 §4.4).
- **Veri `~/.faustian` içinde, aynı biçimde kalır.**

## 3. Dosyalar arasındaki çelişkiler ve çözümleri

| # | Çelişki | Çözüm |
|---|---|---|
| C1 | **İlk gün editör ne kadar?** 01 ve 07 önce "çoğunlukla okuma" kod görünümü diyor; 04 ilk sürümde LSP'li tam editör istiyor. | Kapıya göre bölündü: **kapalı beta (P2)** = sade Kod **+** ajan incelemesi (ürünün kalbi). **Geçiş (P4)** = temel LSP özellikleri de, çünkü v2 kullanıcıları bugün VS Code üzerinden LSP kullanıyor. Kaçış yolu: "VS Code / Zed'de aç". |
| C2 | **Hata ayıklayıcı:** 06 v3.0'da DAP diyor, 04 çıkarıyor. | **v3.0'da DAP yok** (04). |
| C3 | **Gramerler:** 04 ~20 dil, TextMate yok; 06 ~30 dil + WASM indirme + TextMate yedeği. | **P2'de ~20 dil paketli, geçişten önce WASM ile uzun kuyruk. v3.0'da TextMate yok.** |
| C4 | **Önizleme tarayıcısı:** 03 sistem web görünümü ya da CEF diyor; 05 hub'ın yönettiği Chromium'u öneriyor. | **05'in ayrımı:** ajan tarayıcısı = hub'ın Chromium'u (CDP); kullanıcının önizlemesi = sistem web görünümü. CEF yok (Linux sorun çıkarmazsa). |
| C5 | **Aynı makinede v2 ve v3:** 05 aynı `hub.sock`'u paylaşmayı öneriyor; 08 her şeyi ayırıyor. | **P1–P3 için 08 kazanır:** ayrı `~/.faustian-preview`, ayrı soket; paylaşma yok, içe aktarma var. 05'in protokol kuralları geçişte ve uzak v2 cihazları için geçerli. |
| C6 | **Kabuk açık mı kapalı mı:** 01 "varsayılan kapalı" diyor. | **Eskimiş bilgi.** PR #79 ile varsayılan açık. Soru kapandı. |
| C7 | **Node'un boyutu:** 05 "233 MB / 100+ MB", 08 "39 MB sıkıştırılmış / 121 MB diskte" (ölçülmüş). | **08'in ölçümü** kullanılır; P0'da Node SEA ile doğrulanır. |
| C8 | **Terminal kütüphanesi:** libghostty-vt (Zig) mı, alacritty_terminal mı? | **alacritty_terminal.** Derlemeye Zig eklenmez. |
| C9 | **Emek:** 01 "24–42 kişi-hafta" (gömülü web editörü varsayımıyla); 04 yalnız editör için 4–5 ay × 2–3 mühendis; 09 ajanlarla ~55 kişi-ay, 3 kişiyle 18–20 ay. Bu planın ilk taslağı akışları toplayıp 12–16 ay bulmuştu. | **09'un tahmini benimsendi.** İlk taslak her konunun kendi tahminini topladı; entegrasyon, gözden geçirme, cihaz testi, Store işi ve ölçüm düzeneği yoktu, ajanların verimi iki katına çıkardığı örtük olarak varsayılmıştı. 09 bunların hepsini sayıyor, ajan kazancını ölçülmüş 1,25× ile ve yalnız kod yazma işine uyguluyor, v2 bakımını ayrı tutuyor. **Plan: 3 mühendisle 18–20 ay (4 ile 14–16).** *2. tur bunu ~65 ka'ya çıkardı: 3 mühendisle 21–22 ay, 4 ile ~17 ay (§5, plan/12 §8).* Hızlanmanın dürüst yolu daha çok ajan değil, kapsamı küçültmek: P2'yi okuma ağırlıklı kod görünümüyle çıkarıp editör M1'i 3.1'e bırakmak ~8–10 kişi-ay kazandırır. |
| C10 | **Metin yapısı:** 04 `gpui_sum_tree` + kendi rope; 07 "04 karar versin". | 04'ün kararı; P0 editör denemesi sayılarla doğrular. |
| C11 | **Windows Store ne zaman:** 03 soruyor; 08 ana kanal diyor. | Geçişte **ana Windows kanalı Store** (bu yayıncı için tek ücretsiz imza yolu). Öncesinde ayrı "Faustian Preview" ürünü. |
| C12 | **Erişilebilirlik:** 01 zamanla şart diyor; 03 GPUI'de kanıtlanmadığını söylüyor. | P0'da denenir. Web adaları tam destekli. Yerel parçalar geçişe kadar en az odak ve metni okutmalı; tam destek 3.0 sonrası (sahip başka karar vermezse). |
| C13 | **Test maliyeti:** 10, testleri "00 §5'teki ~36 mühendis-ayın %12–15'i" diye hesaplıyor; o sayı bu planın ilk taslağıydı, şimdi 09'un ~55 ka'sı geçerli. | 55 ka'nın %12–15'i **~7–8 ka**; çoğu zaten her özelliğin içinde (09'un aşama sayılarına dahil). 10 §9'daki **ayrı test araçları** (sürücü ve Harness, v2 testlerinin yeniden yönlendirilmesi, CI ve kararsız test araçları, platform ve kurulum testleri; ~3–4 ka) 09'da yalnız kısmen var. **~3 ka ekle: toplam ~58 ka**, yine 09'un 40–70 aralığında. Test sorumlusu P0'dan itibaren 3 mühendisten biriyse takvim değişmez. |
| C14 | **Sahte ajan:** 09 ölçüm için Rust'a taşınmış bir sahte ajan istiyor; 10 Node sahte ajanı tutuyor. | **10 kazanır:** tek yazılı senaryo dili; önce Node sahte ajan; Rust sürümü ancak ölçüm düzeneği Node açılış maliyetinden kaçmak isterse. İkisi de aynı şartnameye karşı sınanır. |
| C15 | **Çıkış kodları (2. tur):** dosyalar 9, 10 ve 11'i farklı anlamlarda kullanıyordu; 03'ün ayrı bir tablosu vardı. | **Tek tablo, sahibi 11 §4.4:** 9 pencere yok, 10 protokol, 11 çakışma, **12 sınır, 13 giriş**, 124 bekleme süresi doldu (ayrı bir "bekliyor" kodu yok). Diğer dosyalar ona işaret ediyor (plan/12 §1). |
| C16 | **Bütçe numaraları (2. tur):** 11 ve 04 aynı B19'u kullanıyordu. | **B19 = CLI, B20–B24 = editör, B25–B29 = hub sayfalama; B4 ve B5 a/b/c olarak bölündü** (plan/12 §3, 09). |
| C17 | **Sohbet web görünümleri:** 1. tur tek ortak görünüm diyordu; 03-deep görünen her panele bir görünüm diyor (ızgara için gerekli; iç içe çerçeveler kopyala/yapıştırı bozuyordu; sohbet başına ~+13 MB). | **03-deep kazanır:** en çok 6 canlı, ılık ve dondurulmuş hâller, B14 içinde 195 MB'lık ada bütçesi. S3 doğrular; olmazsa yerel sohbet listesine geçilir. |
| C18 | **Terminaller ve MCP:** 1. tur terminali uygulamaya, sohbet başına küçük bir MCP yardımcısı koyuyordu. | **05-deep kazanır:** terminaller hub'ın yanındaki `faustian-term`'de, tek ortak `faustian-mcp`. Terminaller uygulama çökünce ya da hub güncellenince kapanmaz; CLI'dan ve P3'te telefondan (salt okunur) erişilir. |
| C19 | **Değişiklik kümeleri nerede:** 1. tur M2'de, uygulama tarafında diyordu. | **P1'de hub'daki defterin ilk sürümü** (`changes.*` işlemleri; v2'de `review.*` proje işleri için kullanılıyor). |
| C20 | **Çok büyük dosyalar:** 1. tur mmap diyordu. | **`pread` ile blok önbelleği** (deneme aynı hızı ~16 MB ile ve mmap'in hata türleri olmadan verdi). |
| C21 | **Preview için snap:** 11-deep P1'de snap diyordu; 08-deep P4'e kadar tarball. | **P4'e kadar tarball** (P3'ten deb); snap P3'ten CI'da derlenip denenir, P4'te `faustian` adıyla yayınlanır (plan/12 §5). |

## 4. Performans bütçeleri

*09-performance-budgets.md dosyasından.* Bu bütçeler **G2'de kesin kapı değerleridir**. Referans makineler: **R-mac** (MacBook Air M1, 8 GB), **R-win** (4 çekirdekli x64 dizüstü, 16 GB, Windows 11), **R-linux** (aynı sınıf, Ubuntu LTS, Intel iGPU, Wayland). v2 sayıları çok daha hızlı bir M5'te ölçüldü.

| # | Ölçü | v2 bugün (M5) | v3 kapısı (R-mac) | Win / Linux |
|---|---|---|---|---|
| B1 | Soğuk açılış → son düzenle ilk tam kare | 791 ms / ajan arayüzü 1294 ms | **≤ 300 ms** | ≤ 450 ms |
| B2 | Görünen sohbet canlı (hub açıkken) | ~1,3–1,9 sn | ≤ 500 ms | ≤ 700 ms |
| B3 | Kurulumdan sonra ilk açılış | 1203 ms | ≤ 600 ms | ≤ 900 ms |
| B4a/B5a | Editörde yazma (küçük ve 100 bin satırlık dosya): tuş → GPU'ya gönderim, işlemci süresi | — | **p95 ≤ 2 ms** | aynı |
| B4b/B5b | Aynısı, tuş → ekrana gelen kare, **120 Hz'de** | p95 12 / 15 ms | **p95 ≤ 10 ms**, en çok 25 ms | — (60 Hz ekranlar) |
| B4c/B5c | Aynısı, 60 Hz'de: bir yenileme + 2 ms | — | p95 ≤ 18,7 ms | p95 ≤ 18,7 ms |
| B6 | Sohbet kutusunda yazma | ölçülmedi | p95 ≤ 16 ms | ≤ 16 ms |
| B7/B8 | 100 bin satır / 5.000 öğelik sohbet kaydırma | 1 kare > 25 ms | **120 Hz'de 0 kare kaybı** | 60 Hz'de 0 kayıp |
| B9–B11 | 1 GB log (`pread` ile): ilk ekran / sona atlama, tam arama / eklenen bellek | 7,8 sn / — / +1,5 GB | **≤ 500 ms** / ≤ 300 ms, ≤ 2 sn / **≤ 100 MB** | ≤ 800 ms |
| B12 | Düzenlenebilir sınır (50 MB), renkli ilk kare | — | ≤ 300 ms, bellek ≤ 2× dosya | — |
| B13 | Boşta bellek (hub dahil bütün ağaç) | 642 MB | **≤ 150 MB** | ≤ 200 MB |
| B14 | 5 uyanık sohbet, yalnız editörün kendi süreçleri | ~1,4 GB | **≤ 400 MB** | ≤ 500 MB |
| B15 | 5 uyanık Claude sohbeti, bütün ağaç | ~3,5 GB | ≤ 2,3 GB | — |
| B16 | Boşta CPU, 5 boş sohbet, arka planda | — | ≤ bir çekirdeğin %0,5'i | aynı |
| B17 | Arayüz iş parçacığının en uzun takılması | sınırsız (anahtar zinciri donması) | ≤ 50 ms (yazarken/kaydırırken ≤ 16 ms) | aynı |
| B18 | Mimari başına indirme | 210–230 MB | ≤ 130 MB | — |
| B19 | CLI: dosya boyutu; hub açıkken `chat list --json` (hedef olarak ayrıca `--version` ≤ 5 ms, 5 sohbette ortak MCP ≤ 25 MB) | komut başına 0,05–0,13 sn | **≤ 6 MB; p95 ≤ 30 ms** | p95 ≤ 50 ms |
| B22 | Hepsini incele, 500 dosya / 10.000 parça: ilk kare; kaydırma; bellek | — | **≤ 200 ms; 120 Hz'de 0 kayıp; ≤ 150 MB** | 60 Hz'de 0 kayıp |
| B23 | ACP düzenleme olayı → parça ekranda | — | **≤ 100 ms** | aynı |
| B27 | Telefon 1.800 öğelik bir sohbeti açar: yerel ağda / tünel üstünden ilk kare | 15–20 sn | **≤ 1,0 sn / ≤ 2,0 sn** | aynı |

Kapı değil, hedef olanlar (09 §3): B20 (tuş başına parça hesabı ≤ 0,05 ms), B21 (tam fark ≤ 100 ms), B24 (`changes list` / `diff --stat`), B25–B26 ve B28–B29 (hub sayfa boyutu, işlemci, akış baytları, olay döngüsü takılmaları). B14'ün riski: görünen her sohbet paneline bir web görünümü; en çok 6 canlı, 195 MB ada bütçesi; S3 ölçer, olmazsa yerel sohbet listesi.

Nasıl denetlenir:
- **Uygulamaya gömülü bir ölçüm düzeneği** (`faustian --bench`), sahte ajanlarla ve işletim sistemi zaman damgalarıyla; **P0'da, ürün kodundan önce** kurulur. Aynı senaryolar v2'ye karşı da çalışır.
- **T1** her PR'da: komut sayısıyla mikro ölçümler (+%5'te düşer) ve kaba bir süre denetimi (+%50'de düşer). **T2** her gece ayrılmış referans makinelerde (bütçe aşılırsa ya da 7 günlük ortalamaya göre +%10'da düşer; aşım bir sonraki sürümü durdurur). **T3** her kapıdan önce tuştan ekrana gecikme (Typometer ya da 240 fps kamera).
- **G2 için her kapı değeri üç referans makinede art arda 7 gece tutmalı.**
- **İlk günden kural:** arayüz iş parçacığı diski, anahtar zincirini, ağı ya da bir alt süreci asla beklemez; debug derlemelerde 50 ms'de testi düşüren bir bekçi (watchdog) var. 09'un ölçümlerinde v2 bir anahtar zinciri penceresinde sonsuza kadar dondu.

## 5. Aşamalar, teslimatlar, kapılar ve emek

Varsayım: koding ajanlarıyla çalışan **3 mühendis** (biri iyi bir Rust gözden geçireni). Her kapıyı sahip imzalar. Emek, 09'dan, **ajanlarla** kişi-ay (ka) olarak.

### P0 · Karar ve denemeler (3–3,5 ay, ~9 ka, kullanıcı yok)

Yalnız atılacak deneme kodu, ayrı bir depoda:
- **S1** GPUI penceresinde web adası (boyut, odak, IME, DPI, Linux X11 + Wayland)
- **S2** GPUI ile ekran okuyucu (VoiceOver, Narrator/NVDA, Orca)
- **S3** Bugünkü kabuk ve altı sohbet, **görünen her panele bir web görünümü** (gerçek bir sohbet adası R-mac'te ≤ 35 MB, yoksa yerel sohbet listesi; B14; ilk çizim)
- **S4** Editör çekirdeği (100 MB dosya, 10 imleç, tree-sitter, seçerek geri alma, defteri yeniden oynatma, **`pread` ile 1 GB görüntüleyici**, **120 ve 60 Hz'de yazma ölçümü B4a–B4c**)
- **S5** Uygulama paketinde Node SEA hub (tek kopya kilidi), **tek ortak Rust `faustian-mcp`** (ACP, HTTP ve stdio röle) ve **kâhin düzeneği**: v2'nin hub'a soketten bağlanan kara kutu testleri değiştirilmeden `--hub=node|rust` ile koşar
- **S6** **`faustian-term`** içinde PTY ile giriş kartı; PTY, sahibi yeniden başlayınca da yaşar
- **S7** CDP ile ajan tarayıcısı
- **S8** İmzalı yayın hattı (6 hedef, **her platform ayrı yayınlanır**, üç Mac havuzu ve Linux'ta imza yedeği, MSIX WACK, snap yalnız CI'da derlenir, güncelleyici)
- **S9** MSIX breakaway (`npm i -g`, `setx` paketin dışına yazıyor mu)
- **S10** Simülatör kareleri GPU dokusu olarak
- **S11** Türkçe ve CJK yazma
- **S12** Ölçüm düzeneği, v2 temel ölçümü ve referans makineler
- **S13** **Rust CLI**, Node SEA hub'a karşı; v2 CLI altın çıktıları; Windows boru hattı, MSIX takma adı, Ctrl+C; yerel giriş çerezi (`--version` ≤ 5 ms, `chats --json` ≤ 30 ms)
- **S14** **Sayfalama denemesi ve tek şema hattı** (1.800 öğelik gerçek sohbet ≤ 64 KB'lık ilk sayfayla açılır; `link/ops.js` → `schema/hub/` → Rust, TS, JS)
- **S15** **Kaldığı yerden devam eden güncelleyici, dosya başına fark, çökme yakalama** (kesintide ≤ 8 MB kayıp; 250 ms'de bir ilerleme; fark tam boyutun ≤ %15–45'i)

**v2 tarafında, paralel (G0'ı beklemez):** **V2G koruma sürümü** (ana sürüm atlamaz, `owner.json`'a uyar, dışa aktarma kancası, işlerin sahipliği, **v2 güncelleyicisinde ilerleme ve kaldığı yerden devam**) ve taşıma için v2 dosya listesi. Herkese açık ilk v3'ten önce yayında olmalı; G1'e kadar planlanır.

**P0'daki testler (10 §8):** sürücü denemesi (yalnız test derlemesinde açılan otomasyon soketi), GPUI'nin başsız çizim yanıtı, S4 ile özellik testi ve fuzz hedefi, kâhin düzeneği `--hub=node|rust` (S5), sahte ajanın senaryo dili, ölçüm düzeneği ve v2 temel ölçümü (S12), kurulum duman betikleri ile WACK ve breakaway denetimleri (S8, S9), erişilebilirlik ağacı yoklaması (S2) ve `acceptance/v2-parity.yaml` iskeleti.

**Kapı G0:** S1, S4, S5, S8, S12, S13 ve S14 bütün hedeflerde geçti; S3 B14'ün altında ya da yakınında (gerçek bir sohbet adası R-mac'te ≤ 35 MB ya da yedek seçildi); S4 raporu her bütçe için (B4a/B4b dahil) geç/geçme diyor; S2 için sahibin kabul ettiği yazılı yanıt var; MSIX WACK testini geçti; breakaway yanıtı belli; her Mac havuzunda derleme süresi ölçüldü; §7'deki ve plan/12 §10'daki ★ sorular yanıtlandı. **Geçmezse:** GPUI kötü kalırsa Tauri v2'ye geçilir; sahip GPL isterse Zed çatalı yeniden düşünülür.

### P1 · İskelet, yalnız sahip (~7,5 ay, ~22 ka)

1. Rust çalışma alanı, sabit sürümler, `cargo-deny` lisans denetimi, ilk commit'ten "GPL kopyası yok" kuralı.
2. Pencere, üst çubuk, sekmeler, komut çubuğu, bildirimler, ayarlar, tuş haritası, açık/koyu tema.
3. Bugünkü kabuk ve sohbetler web adalarında (**görünen her sohbet paneline bir görünüm**, canlı/ılık/dondurulmuş hâlleri ve bütçesi olan ada yöneticisi, köprü şeması v1, çökmeden kurtulma).
4. `faustiand`: oturumlar hub'da; UI protokolü v4; **tek şema kaynağı** ve kod üretimi; `faustian-proto` ve `faustian-link`; **sayfa sayfa yüklenen sohbet kayıtları**; oturum durum makinesi, izin kartları v3, kalıcı kuyruk, sınır ve bakiye; devir, çökmeden kurtulma ve yerinde güncelleme.
5. **Tek ortak Rust `faustian-mcp`** ve **CLI akışının P1 işleri**: her v2 komutu, pencere olmadan `faustiand`, servis kurulumu, term/mcp/call/events, hesaplar, ayarlar, güncellemeler, tamamlama, PATH kurulumu, v2 sözleşme testleri ve pencere olmadan E2E şeridi (§11).
6. **`faustian-term`**: bütün PTY'ler hub'ın yanında, giriş kartı ve terminal çekmecesi.
6a. **İnceleme defterinin ilk sürümü** hub'da ve şemada `changes.*` işlemleri; P2'nin incelemesi, CLI ve MCP aynı biçimi kullanır.
7. "Faustian Preview" kimliği ve v2 dosyalarına hiç yazmayan içe aktarıcı.
8. **Her platformu ayrı yayınlayan yayın hattı** ve üç Mac havuzu; iki katlı Ed25519 anahtar zinciriyle kendi güncelleyicimiz (**kaldığı yerden devam, ilerleme, aşamalı değiştirme, fark**); isteğe bağlı, temizlenmiş çökme raporları ve sembol yükleme; Preview paketleri (Linux tarball, MSIX) ve sürüm duman testleri.
9. **V2G koruma sürümü** (P0'da başlar, **G1'den önce yayında olmalı**): güncelleyici ana sürüm atlamaz, `owner.json`'a uyar, dışa aktarma kancası, işlerin sahipliği, v2 güncelleyicisinde ilerleme.
9a. **Taşıma şartnamesi:** v2 dosyalarına yalnız ekleme kuralı, hesap klasörleri yerinde kullanılır, `faustian migrate plan|import|status`, VS Code durumunun içe aktarılması, işlerin bir kez çalışacak şekilde taşınması, prova iskeleti.
10. **Performans CI katmanları T1 ve T2** ve debug derlemelerde arayüz bekçisi.
11. **Test sistemi (10 §8, T-1.x):** CI şeritleri (PR hızlı ≤ 8 dk, PR tam ≤ 25 dk, gece ≤ 3 sa); ilk ürün commit'inden ajan test kuralları, sleep yasağı, "testsiz birleştirme yok" ve karantina; kâhin kümesi (v2 kara kutu hub testleri `--hub=node|rust`, ekransız uçtan uca hat, `v2-parity.yaml` CLI sütunu) Node hub'da yeşil, Rust hub'da her gece koşar; JS, Rust ve TypeScript'te şema altın testi; E2E Harness, sahneler ve ilk işlevsel senaryolar; görünüm anlık görüntüleri ve ada sayfaları için Playwright; içe aktarma, güncelleyici, çökme raporu ve PTY testleri.

**Kapı G1:** sahip Preview'ı 2 hafta her gün kullandı; içe aktarma v2 dosyalarını değiştirmedi; çökme raporu uçtan uca çalışıyor; güncelleme 3 sürümde çalıştı, kesintiden sonra kaldığı yerden devam etti; B1, B3 ve B13 R-mac'te tutuyor; T3 gecikme raporu yazıldı; P1 test şeritleri yeşil ve ilk işlevsel senaryolar üç sistemde geçiyor; **v2'nin `cli.test.js` ve `machines-cli.test.js` testleri Rust CLI'a karşı üç sistemde geçiyor, pencere olmadan CLI şeridi ve `ops_coverage` yeşil**; bir terminal uygulama çökmesinden ve hub güncellemesinden sağ çıkıyor; telefon 1.800 öğelik sohbeti yerel ağda ≤ 1 sn'de açıyor; **V2G yayında**.

### P2 · Kod ve kapalı beta (~5,5 ay, ~17,5 ka, davetliler)

1. Editör çekirdeği M1 (yazara göre geri alma, çoklu imleç, ~20 dil, bul/değiştir, IME, satır kaydırma).
2. **Ajan incelemesi:** değişiklikler hub'ın defterine yazılır ve tamponlara yeniden oynatılır; satır içi renkli parçalar, Kabul · Ret · Sor, hepsini incele görünümü, yan yana fark.
2a. **CLI P2:** `faustian changes …` ve `faustian diff` (uygulama kapalıyken inceleme), proje işi komutları, cihazlar, Docker, ajan tarayıcısı ve önizleme komutları, terminalde QR ile telefon eşleştirme, test sürücüsü, CI'da B19, `faustian-server` paketi ve konteyner imajı (§11).
3. Dosya ağacı, dosya bulucu, proje araması.
4. Ajan tarayıcısı (8 araç).
5. İşler, Docker, Cihazlar ve Kullanım ekranları; işlerin bir kez çalışması testi.
6. İzin kartları işletim sistemi bildirimi olarak.
7. Kapalı beta dağıtımı (GitHub ön sürümleri, gizli Store ürünü).
8. **Testler (10 §8, T-2.x):** eşdeğerlik listesinin `phase: P2` satırları yeşil (v2 dondurulur); inceleme/fark kabulü, projeler, işler, sahte telefon, iki v3 hub, önizleme ve ajan tarayıcısı için işlevsel senaryolar; tampon için özellik testleri ve her gece fuzz; piksel karşılaştırmaları; Linux E2E X11 ve Wayland'de; 8 saatlik dayanıklılık testi; paket duman testleri ve Türkçe yerel ayar gecesi; IME, odak ve bildirim için işletim sistemi girdi paketi; erişilebilirlik paketi ya da elle betik.

**Kapı G2:** ilk gün listesi tamam; her P2 özelliği pencere olmadan CLI'dan `--json` ile çalışıyor; 2 hafta çökmesiz oturum ≥ %99,5; **§4'teki her kapı değeri üç referans makinede art arda 7 gece tutuyor**; veri kaybı bildirimi yok; Linux web adaları çalışıyor; **eşdeğerlik listesinin her P2 satırı yeşil**; dayanıklılık testi 7 gece yeşil; çökmesiz oran yalnız en az örnekle sayılır (işletim sistemi başına ≥ 1.000 oturum, ≥ 30 kurulum), yoksa tekrarlayan çökme yok + 7 yeşil dayanıklılık gecesi.

### P3 · Açık beta (~3,5 ay, ~10 ka)

1. LSP istemcisi ve dil sunucusu kaydı.
2. WASM ile uzun kuyruk gramerleri.
3. İçe aktarma sihirbazı (VS Code, Cursor, VSCodium, Windsurf, Faustian v2) ve kapsam raporu.
4. Telefon API 3, uyumluluk testleri.
5. deb deposu (uygulama ve `faustian-server`), Store başvurusu, v2'nin `~/.faustian` dışına yazdığı yerlerin listesi.
5a. **CLI dağıtımı:** Homebrew (cask ve formül), winget, Türkçe CLI mesajları, yayın hattında `cli-output.v1.json` uyumluluk denetimi, CLI'dan `settings import` (§11).
6. **Testler (10 §8, T-3.x):** beş gerçek sunucu ve sahte sunucuyla LSP testleri; CI'da uyumluluk matrisi (telefon vektörleri, sabit etiketli bir v2 hub'ı diğer bilgisayar olarak, gerçek v3 hub'a karşı Maestro akışları); içe aktarma sihirbazı anlık görüntü testleri; **betikli geçiş provası** üç sistemde (v2 verisi → v3 → denetim → geri dönüş → denetim; MSIX 2.x → 3.x veriyi koruyor).

**Kapı G3:** **eşdeğerlik listesinin her satırı yeşil ya da sahip tarafından bırakılmış, elle olanlar ≤ %5**; `faustian` Homebrew, winget ve apt ile kuruluyor ve şema uyumluluk denetimini geçiyor; 4 hafta veri/giriş kaybı yok; bugünkü telefon uygulaması güncellemesiz çalışıyor; geçiş provası (güncelleme + geri dönüş) gerçek v2 verisiyle geçti.

### P4 · 3.0'a geçiş (~1,5 ay, ~3,5 ka)

v3, v2'nin kimliklerini devralır (paket kimliği, Store ürünü, snap `faustian` (ilk kez burada yayınlanır; Preview'ın snap'i yoktu), `faustian` komut adı ve PATH bağlantıları, `~/.faustian` önce yedeklenerek, hub anahtarı; telefonlar yeniden eşleşmez). %10 → %50 → %100 kademeli dağıtım, acil durdurma denenmiş. **Testler (10 §8, T-4.x):** her dağıtım derlemesinde tam sürüm şeridi; **"her v2 özelliği hâlâ çalışıyor" kabul paketi sürüm adayında yeniden**, elle satırlar üç sistemde yeniden; kimlik devralma testleri (telefonlar eşleşmesini korur, iş alarmı taşınır ve bir kez çalışır, kalan v2 penceresi durur); deneme akışına karşı kademeli dağıtım ve acil durdurma.
**Kapı G4:** sürüm adayında eşdeğerlik raporu yeşil; her adımda çökmesiz ≥ %99,5 (en az örnek kuralıyla); v2'ye dönen < %2; açık P0 hata yok.

### P5 · 3.0 sonrası

v2'ye 3 ay güvenlik düzeltmesi; editör M2–M3 (çoklu LSP, 3 yollu birleştirme, vim kipi…; kalıcı değişiklik kümeleri artık P1'de hub defterinde, büyük dosyalar `pread` ile); hub'ın Rust'a geçişi bir P5 işi değildir: Rust hub P0'dan beri paralel yürür ve geçiş kriteri (kâhin %100, iletim tablosu boş, H-B5 ve bellek bütçeleri, 3 Preview sürümü gölgede sıfır gerileme) tutunca tek seferde yapılır; v3.1'de WASM eklentileri; sohbetlerin ve diğer ekranların yavaş yavaş yerelleşmesi.

### Emek özeti

| Aşama | Süre (3 mühendis) | Ajanlarla kişi-ay (09) | Kapı |
|---|---|---|---|
| P0 | 3–3,5 ay (1. tur: 2,5–3) | ~9 (1. tur: ~6) | G0 |
| D (tasarım) | G0'dan sonra 6–8 hafta, P1'in başıyla paralel | ~2 | D-G |
| P1 | ~7,5 ay (1. tur: ~6) | ~22 (1. tur: ~18) | G1 |
| P2 | ~5,5 ay (1. tur: ~5) | ~17,5 (1. tur: ~16) | G2 |
| P3 | ~3,5 ay | ~10,5 (1. tur: ~10) | G3 |
| P4 | ~1,5 ay | ~3,5 | G4 |
| P5 | 3 ay, yarı zamanlı | ~1,5 | — |
| *bunun içinde CLI akışı (§11)* | *P0–P4 içinde* | *~6,5* | |
| **3.0'a kadar** | **3 mühendisle ≈ 21–22 ay; 4 ile ≈ 17** (1. tur: 18–20 / 14–16) | **≈ 65 (50–80)**, test araçları ve tasarım akışı dahil (1. tur: ~60) | |
| v2 bakımı, paralel | P4'e kadar | 5–8 | |

Aralığın çoğu editörün kapsamından (R1) ve web adalarının belleğinden geliyor. Bu plan LSP'yi P2 yerine P3'e koyuyor (C1); bu iki aşama arasında ~3–4 ka kaydırır, toplamı değiştirmez.

**2. tur sayıları değiştirdi** (plan/12 §8). Yalnız 2. turun iş listeleri P0 için ~38, P1 için ~85 kişi-hafta tutuyor; 1. turda bütün aşamalar ~26 ve ~78'di. Artış CLI akışından, sayfalamadan, `faustian-term`'den, ortak MCP'den, defterin P1'e gelmesinden ve yayın ile taşıma ayrıntısından geliyor.

**Öneri:** P1'den itibaren CLI ve hub istemcisi akışına sahip olacak **4. bir mühendis**; geçiş ~17 aya iner. G0'da deneme sayılarıyla yeniden hesaplanır. Daha hızlı = daha az kapsam, daha çok ajan değil. Kesilebilecekler: WPE denemesi, GA'ya kadar fark indirme, 3.0'a kadar Homebrew ve winget.

## 6. En büyük riskler

| # | Risk | Ne yapıyoruz |
|---|---|---|
| R1 | Editör planlanandan uzun sürer | Kapılara bölündü (C1), önce S4 denemesi, "VS Code / Zed'de aç" kaçış yolu |
| R2b | Görünen her sohbet paneline bir web görünümüyle adalar bellek bütçesini aşar | S3 üç sistemde; en çok 6 canlı, 2 ılık, dondurulmuş görüntüler, 195 MB ada bütçesi; yedek: yerel sohbet listesi (C17) |
| R18 | Hub, CLI, MCP, telefon ve adalar arasında sözleşmeler kayar (adlar, çıkış kodları, alanlar) | Tek şema kaynağı ve üretilen kod; CI'da `ops_coverage`, şema uyumluluğu ve altın testler; tek çıkış kodu tablosu (plan/12 §1, §6) |
| R19 | Mac makineleri yayınları geciktirir (beta.17–20 her biri 4–6 deneme sürdü) | Her platform ayrı yayınlanır, üç Mac havuzu, Linux'ta imza yedeği, yayın için bir Mac mini |
| R2 | GPUI API'si kırılır ya da sahibi yön değiştirir (Zed'in kapalı Delta ürünü rakibimiz) | Sürümü sabitle, ince bir ara katman, gerekirse GPUI'yi çatalla (Apache izin veriyor); yedek: Tauri |
| R3 | Ekran okuyucular yerel parçalarda çalışmaz | P0'da S2; çıtayı sahip belirler |
| R4 | Web adaları sorun çıkarır (odak, IME, Linux'ta WebKitGTK) | S1 denemesi; yerel hiçbir şey web görünümünün üstüne çizilmez; Linux için CEF yedeği |
| R5 | v2 ve v3 çakışır (güncelleyici v3'ü v2 kullanıcılarına sunar, hub'lar birbirini durdurur, işler iki kez çalışır) | P2'den önce v2 koruma sürümü; ayrı Preview kimliği; bir kez çalışma testi |
| R6 | Zed'in GPL kodu sızar (bir ajan kopyalar) | Ajan talimatlarında kural, `cargo-deny`, büyük eklemelerin gözden geçirilmesi |
| R7 | Ajan tarayıcısı ve Playwright kaybı | Hub'ın Chromium'u + CDP (S7) |
| R8 | MSIX: breakaway yetmez ya da Store reddeder | S9; bugünkü dışlamalara dönüş (Windows Terminal örneği var) |
| R9 | Rust derleme süreleri ekibi yavaşlatır | Küçük crate'ler, hızlı debug ayarları, ortak önbellek |
| R10 | Microsoft eklentilerinden gelen dil kalitesi kaybolur | basedpyright, clangd, Roslyn LSP için iyi varsayılanlar, CI'da sınanmış |
| R11 | ACP v2, istemci `fs` ve `terminal` yöntemlerini kaldırır | `terminal: false`; araç çağrıları + dosya izleyici |
| R12 | "Daha hızlı bir editör" tek başına ürün değildir (Fleet'in dersi) | Ürünün merkezi: sekme başına hesap, telefon ve çok makineli hub, tarayıcılı ve simülatörlü önizleme, Docker, işler |
| R13 | Arayüz iş parçacığı takılır (anahtar zinciri, disk, alt süreç); v2 bir anahtar zinciri penceresinde dondu | Mimari kural + bekçi (B17); anahtar zinciri ve süreç başlatma ayrı iş parçacığında; kilitli anahtar zinciri ve yavaş disk testleri |
| R14 | Performans CI'ı gürültülü olur, kimse önemsemez | PR'larda komut sayısı, süre ölçümü yalnız ayrılmış makinelerde, kayan ortalama, adı belli bir sorumlu |
| R15 | Ajan verimi beklenenden düşük; küçük ekip riski | 2× değil 1,25× ile planla; her ajan PR'ında testler ve performans kapıları; her çekirdek alanı iki kişi bilir |
| R17 | Kararsız (flaky) testler: v2 testlerinde 239 sabit bekleme ve 138 kısa yoklama var | Sabit bekleme yasak (lint); itilen olayları bekle; sahte saat; yeniden deneme yalnız tespit için; en çok 10 test, 7 gün karantina, karantinadaki test bir kapıyı kanıtlayamaz; 200 çalışmada 1'den çok kararsızlıkta üretimi durdur |
| R16 | v2 ve v3'ün uzun süre birlikte bakımı | P2'de v2'ye yeni özellik yok; koruma sürümü; kapılar |

## 7. Sahibe sorular (on dosyadan toplandı, tekrarlar birleştirildi, her birine önerilen yanıt)

★ = G0'dan önce yanıtlanmalı.

**Ürün ve kapsam**
1. ★ **v3 MIT lisanslı kalmalı mı?** → **Evet.** Ücretli ya da kapalı modüller mümkün kalır, Store/GPL sorusu ortadan kalkar. Yalnız "GPL olur" yanıtı Zed çatalını yeniden açar.
2. ★ **3.0'da ne kadar düzenleme olmalı?** → Kapalı betada inceleme + tree-sitter'lı düzenleme; geçişten önce temel LSP; hata ayıklayıcı yok.
3. **3.0'da hata ayıklayıcı?** → **Hayır**; "VS Code / Zed'de aç".
4. **Vim kipi?** → **3.0'dan sonra, isteğe bağlı.** Önce talebi ölç; Neovim kipi daha da sonra, istenirse.
5. **Docker ve simülatörler ilk günde mi?** → **Evet, P2'de** (hub kodu hazır, yalnız ekranlar yeni).
6. **Ajan tarayıcısı ilk günde şart mı?** → **Evet, P2'de**, CDP ile.
7. **3.0'da dışarıdan eklenti?** → **Hayır.** Ajanlar + MCP + veri içe aktarma; WASM eklentileri v3.1'de.
8. **Birinci sınıf diller hangileri?** → Rust, TS/JS/TSX, Python, Go, Java, Kotlin, Swift, C/C++, C#, Ruby, PHP, HTML, CSS, JSON, YAML, TOML, Markdown, Bash, SQL, Dockerfile.
9. **VS Code tuş ve ayar adları korunsun mu?** → **Tuşlarda evet** (varsayılan tuş haritası VS Code); ayarlar için içe aktarma tablosu.
10. **Eklenti kaydı şimdi mi?** → **Sonra**, v3.1 ile.
11. **Open VSX'ten uygulama içinden `.vsix` indirilsin mi?** → **3.0'da hayır**; yalnız kullanıcının elindeki dosyalar.
12. **Eklenti panelleri v2'nin webview mesaj protokolünü kullansın mı?** → **Evet**, v3.2'de.

**Dil ve arayüz**
13. ★ **"En hızlı" kullanıcının gördüğü uygulama mı, ilk günden bütün ürün mü?** → **Kullanıcının gördüğü uygulama; ama "her şey çalışsın" için alfa kanıtlanmış Node SEA hub ile çıkar.** Rust hub ilk günden paralel yazılır ve kâhin %100 yeşil olunca tek seferde geçilir; kriter alfadan önce tutarsa alfa Rust ile çıkar (plan/13 'Karar: hub dili').
14. ★ **v3.0 sabit bir Node ile gelsin mi?** → **Evet** (~39 MB sıkıştırılmış). Kullanıcının Node kurması gerekmez. Ekransız kurulumda alfa "tek komut, iki dosya"dır: statik Rust `faustian` ve imzası denetlenen `faustiand` SEA; adaptörler aynı Node'u paylaşır. Geçişten sonra hub da statik Rust olur.
15. ★ **Rust kodunu kim gözden geçirecek?** → **P1'den önce deneyimli bir Rust gözden geçireni işe al ya da anlaş.**
16. ★ **GPUI (1.0 öncesi, Zed yönetiyor) kabul mü?** → **Evet, sürümü sabitlenmiş**; yedek Tauri.
17. ★ **İlk sürümde yerel parçalarda ekran okuyucu?** → **Geçişe kadar temel (odak ve metin), tam destek 3.0 sonrası**; S2 ucuz gösterirse daha erken.
18. **İlk sürümde sohbetler yerel mi?** → **Hayır**, önce web adası; 3.0'dan sonra ilk yerelleşecek parça.
19. **Önizleme: sistem web görünümü mü, gömülü Chromium mu?** → Kullanıcı önizlemesi için sistem web görünümü, ajan tarayıcısı için hub'ın Chromium'u, **CEF yok**. Hedef indirme ~80–130 MB.
20. **Chrome/Edge yoksa ajan tarayıcısı?** → **İlk kullanımda onayla Chrome for Testing indir.**
21. **Terminal Zig ile yapılmış bir kütüphaneye dayanabilir mi?** → **3.0'da hayır.**
22. **GPUI'ye düzeltme gönderelim mi?** → **Evet, küçük düzeltmeler**; yerel yamaları az tut.
23. **"GPL kopyası yok" kuralı ve `cargo-deny` ilk commit'ten mi?** → **Evet.**

**Platformlar ve yayın**
24. ★ **v3 geçişe kadar ayrı depoda mı, açık mı kapalı mı?** → **Ayrı depo; P0–P1'de kapalı, P2'den itibaren açık** (CI ücretsiz olur, v2'nin güncelleme akışı temiz kalır).
25. **Ayrı "Faustian Preview" Store ürünü?** → **Evet.** Paket uçuşları (flights) yalnız geçişten hemen önceki sürüm adayları için.
26. **Intel macOS hâlâ gerekli mi?** → **3.0 için evet**; P5'te yeniden bak.
27. **Windows 10?** → **Yalnız breakaway denemesi başarılı olursa**; yoksa bugünkü gibi yalnız Windows 11.
28. **İlk gün Linux kurulumları ve biçimleri?** → **P2'de Intel/AMD ile X11 ve Wayland (adalar açıkken XWayland), P3'e kadar NVIDIA. Preview için tarball, P3'te deb, P4'te classic snap `faustian` (2. tur: Preview snap'i yok, C21), rpm yalnız istenirse.**
29. **Sonra bir Windows kod imzalama sertifikası?** → **Şimdilik hayır**; MSIX'i Store imzalıyor.
30. **Çökme raporu nereye?** → **Sentry ücretsiz katman, isteğe bağlı**; yalnız Preview ve iç sürümlerde varsayılan açık; göndermeden önce gösterilir.
31. **Dil ölçümleri boş bir makinede, Windows ve Linux'ta yeniden yapılsın mı?** → **Evet, P0'da.**

**Geçiş ve uyumluluk**
32. ★ **v2'nin üstüne mi, yanına mı kurulsun?** → **P3'e kadar yanına ("Faustian Preview"), geçişte yerine**, onay penceresi ve yedekle.
33. **Preview için telefonlar yeniden eşleşsin mi?** → **Evet**; eşleşmeler yalnız geçişte taşınır.
34. **İlk açılışta tek seferlik otomatik taşıma?** → **Önerilsin** ("Faustian 2'den getir?"); v2 dosyalarına asla yazılmasın.
35. **Geçişten sonra v2'ye ne kadar güvenlik düzeltmesi?** → **3 ay.**
36. **Telefon web sayfası (`media/remote/`) kalsın mı?** → **3.0 boyunca kalsın**; Expo uygulaması herkesi karşılayınca kalkar.
37. **Telefonlar el sıkışma v2'ye (ileri gizlilik) geçsin mi?** → **Sonra, isteğe bağlı**; asla zorunlu değil.
38. **Claude/Codex npm adaptörleri?** → **Paketteki Node üzerinde kalsın**; CLI'lar doğrudan ACP konuşunca geçilir.
39. **Telefonda terminal?** → *2. tur:* **P3'te izinle salt okunur, yazma 3.0'dan sonra**; çünkü PTY'ler artık hub'ın yanındaki `faustian-term`'de (C18; plan/12 §10 soru 26).
40. **ACP `terminal` yeteneği?** → **3.0'da hayır** (`terminal: false`).
41. **Belgelenmemiş uç noktaları kullanan kullanım okuyucuları kalsın mı?** → **Evet**, tek bir modülde, kayıtlı örneklerle sözleşme testleri ile.

**Editör davranışı**
42. **"Parçayı kabul et" `git add` de yapsın mı?** → **Varsayılan hayır**, bir ayar; incelenmemiş değişiklikler commit'i engellemesin.
43. **Ajanlardan yazmayı Faustian araçları üzerinden yapmaları istensin mi?** → **Destekleyen ajanlarda evet, ama dosya izleyici yolu hep kalsın.**
44. **"50 MB'a kadar tam, 1 GB üstü salt okunur" yeterli mi?** → **Evet.**
45. **Gramerler ilk günden WASM ile mi?** → **P2'de ~20 paketli, geçişten önce WASM ile uzun kuyruk.**
46. **Telefonda parça kabul/ret?** → **3.0'da yok**, ama inceleme modeli seri hâle getirilebilir tutulsun.

**Performans ve ekip (09'dan)**
47. ★ **Referans makine: M1, 8 GB taban mı?** → **Evet**; ayrıca 4 çekirdekli x64 Windows 11 dizüstü ve aynı sınıfta Ubuntu LTS (Wayland, Intel iGPU).
48. **Ayrılmış ölçüm makineleri (~2.000–3.000 USD) alınsın mı?** → **Evet, P0'da**; yalnız `main` ve etiketler için çalışsınlar, çatal PR'lar için asla.
49. **"Açılış" ne demek?** → **Son düzenle pencere (B1 ≤ 300 ms)**; mesaj almaya hazır sohbet (B2 ≤ 500 ms) ikinci bir bütçe.
50. **50 MB üstü salt okunur görüntüleyici?** → **Evet** (44 ile aynı).
51. **Ajanların kendi belleği bütçe dışı mı?** → **Evet**; yalnız editörün payı (B14) kapıdır, sohbet başına bellek Kaynaklar görünümünde gösterilir.
52. **Bütçeler kesin kapı mı, hedef mi?** → **G2'de kesin kapı**; tek bir bütçe için sahibin imzaladığı yazılı istisna olabilir.
53. ★ **Ekip: kaç mühendis, ne zamandan, sahip ne kadar yazacak?** → **P0'dan itibaren 3 tam zamanlı (biri Rust gözden geçireni) ve P1'den itibaren CLI ve hub istemcisi akışına sahip 4. bir mühendis** (2. tur: ~65 ka; 3 mühendisle ≈ 21–22 ay, 4 ile ≈ 17; plan/12 §10 soru 44).
54. **v2'deki anahtar zinciri donması şimdi düzeltilsin mi?** → **Ucuzsa koruma sürümünde evet**; değilse v2'de koruma sürümü dışında değişiklik yok.

**Testler (10'dan)**
55. ★ **Emeğin ~%12–15'i testlere; sürücü, sahte ajan ve eşdeğerlik listesi özelliklerden önce P0–P1'de kurulsun mu?** → **Evet** (C13: toplam ~58 ka).
56. ★ **Eşdeğerlik listesi kesin kapı olsun, satırı yalnız sahip bıraksın mı?** → **Evet.**
57. **İsteğe bağlı derlemelerde anonim "oturum temiz bitti" sayacı, gizlilik sayfasında yazılı olarak?** → **Preview için evet**; yoksa G2/G4 "tekrarlayan çökme yok + dayanıklılık testi" kuralına düşer.
58. **Gerçek ajan CLI'ları için gece canlı testlerine test hesabı?** → **P2'de bir Claude Code ve bir Codex hesabı**; gerisini sahte ajan ve kayıtlı oturumlar karşılar.
59. **P3'ten itibaren ek makineler (NVIDIA'lı Linux, Windows arm64 cihaz)?** → **Evet** (48'i genişletir).
60. **Testlerde ekran okuyucu çıtası: betikli ağaç denetimi + G2 ve G4'te işletim sistemi başına 30 dakikalık elle betik?** → **Evet** (ürün çıtası 17. soruda).
61. **Kararsız test 200 çalışmada 1'i geçince yeni özellik birleştirmeyi durdur?** → **Evet**; tek istisna sahibin yazılı izni.
62. **Rust gözden geçireni (15) kripto, güncelleyici, taşıma, `unsafe` ve büyük PR'ları da okusun mu?** → **Evet, Rust dışı parçalar için bir mühendis daha.**
63. **v2 testlerindeki sabit beklemeler şimdi temizlensin mi?** → **Yalnız bugün kararsız olan dosyalar**; gerisi P1'de taşınırken.
64. **G3 ve G4'te gerçek mağaza/TestFlight telefon sürümüyle elle denetim?** → **Evet, her biri 15 dakika.**

**2. tur (45 soru daha, sade Türkçe ile plan/12 §10'da).** ★ olanlar:

65. ★ **Ajan değişiklikleri hub'da dursun** (CLI'dan, telefondan ve pencere olmadan inceleme için)? (plan/12 soru 1) → **Evet.**
66. ★ **B4 bölünsün mü:** işlemci ≤ 2 ms, 120 Hz'de ≤ 10 ms, 60 Hz'de ≤ 18,7 ms? (plan/12 soru 13) → **Evet.**
67. ★ **Tek ortak görünüm yerine görünen her sohbet paneline bir web görünümü** (en çok 6)? (plan/12 soru 29) → **Evet**, S3 doğrular.
68. ★ **P0'da yayın için bir Mac mini alınsın mı?** (plan/12 soru 37) → **Evet.**
69. ★ **~65 ka ile ekip ve takvim?** (plan/12 soru 44) → **P1'den itibaren CLI akışı için 4. mühendis**; B19 ve B27 G2 kapısında.

## 8. Testler ve işlevsel testler

*10-testing.md dosyasından.*

**Piramit.** Binlerce Rust birim testi (`cargo nextest`); tampon, fark, ayrıştırıcılar ve güncelleyici için **özellik testleri ve fuzzing**. Entegrasyon testleri: **kâhin kümesi**: v2'nin hub'a soketten bağlanan bütün kara kutu testleri (en az 29 dosya) değiştirilmeden `--hub=node|rust` ile koşar; kalan ~30 birim test Rust testine ya da altın dosyaya çevrilir; Rust `faustian-mcp` ve CLI için kara kutu sözleşme testleri; gerçek LSP sunucuları, PTY, ajan tarayıcısı, güncelleyici ve içe aktarma. GPUI'nin belirlenimci test yürütücüsünde yüzlerce **görünüm testi**: PR kapısı çizilen karenin metin anlık görüntüsü, piksel karşılaştırması yalnız geceleri referans makinelerde. Gerçek uygulamayı ve gerçek hub'ı sahte ajanlarla başlatan yaklaşık **40 uçtan uca işlevsel senaryo**. Her paket için bir kurulum duman testi.

**Uygulama nasıl sürülür.** Yalnız test derlemesinde açılan bir **otomasyon soketi** (`faustian-driver`; dağıtılan sürümde asla yok, CI bunu denetler): yerel öğeleri `test_id` ile bulur, girdiyi GPUI'nin olay yolundan gönderir, yoklama yerine uygulama olayını bekler, web adalarına `postMessage` köprüsünden ulaşır. Yalnız işletim sisteminin kanıtlayabildikleri için iki küçük paket daha: erişilebilirlik ağacı paketi (S2 geçerse) ve IME, ölü tuşlar, yerel ↔ web odak, pencereler, bildirimler, sürükle-bırak için girdi paketi.

**İşlevsel senaryolar (ilk küme).** Sohbetler (6), izin kartları (5), projeler (4), işler (4), **inceleme/fark kabulü** (6), Kod (4), **sahte telefonla eşleşme** (4), **iki hub ile bilgisayardan bilgisayara** (4; biri sabit etiketli v2 hub'ına karşı), önizleme ve ajan tarayıcısı (3), hesaplar (2), yaşam döngüsü (4). Her senaryo hem kullanıcının gördüğünü hem sistemin yaptığını denetler (hub günlüğü, sahte ajan günlüğü, disk). Telefon uygulamasının altı Maestro akışı her gece gerçek v3 hub'ına karşı da koşar.

**"Her v2 özelliği hâlâ çalışıyor".** `acceptance/v2-parity.yaml` her v2 özelliğini listeler (v2'nin `docs/features.md` dosyası, 01 §6 ve P2'de dondurulan v2 etiketindeki her `PASS` adı); her satırın v3 kanıtı (test kimliği ya da elle betik) ve aşaması vardır. Durumu CI hesaplar; silinen ya da karantinadaki test satırı kırmızıya çevirir. Satırı yalnız sahip "dropped" yapabilir. **G2: her P2 satırı yeşil. G3: her satır yeşil ya da bırakılmış, elle olanlar ≤ %5. G4: sürüm adayında yeniden, elle satırlar üç sistemde yeniden.** Beklenen büyüklük: 250–350 satır.

**Performans** aynı sürücüyü, sahneleri ve sahte ajanları kullanır: her B1–B18 bütçesinin §4'teki katmanlarda bir senaryosu var; ayrıca her gece **8 saatlik dayanıklılık testi** (çökme yok, ilk saatten sonra bellek artışı < %10, sızıntı yok).

**Platformlar.** macOS arm64, Windows x64 ve Linux x64'te (Wayland ve X11) her PR'da birim, entegrasyon, görünüm ve E2E testleri; arm64 için derleme ve birim testleri; MSIX (WACK, geçici sertifikayla kurulum, breakaway, 2.x → 3.x yükseltme), snap, deb ve tarball kurulumları; her gece Türkçe yerel ayarla bir çalışma. **Çökmesiz oran yalnız işletim sistemi başına ≥ 1.000 oturum ve ≥ 30 kurulumla sayılır.**

**CI şeritleri.** PR hızlı ≤ 8 dk; PR tam ≤ 25 dk; gece ≤ 3 sa; sürüm; kapı (T3, elle betikler ve sahibin imzaladığı eşdeğerlik raporu eklenir).

**Koding ajanları için kurallar** (ilk commit'ten ajan talimatlarında): önce başarısız olduğu gösterilen bir test olmadan davranış değişikliği yok; test, hatanın yakalanabileceği en alt düzeyde; yeni özellik → eşdeğerlik satırı; her yerel denetimin bir `test_id`'si var; insan onayı olmadan test gevşetilmez; anlık görüntüler toplu kabul edilmez, gözden geçirilir; testlerde ağ, gerçek hesap ya da gerçek ev klasörü yok; yazan ≠ gözden geçiren; kripto, güncelleyici, taşıma, `unsafe`, CI ve büyük PR'ları bir insan okur.

**Kararsız testler.** Sabit bekleme yok (lint engeller); itilen olaylar beklenir; zamana bağlı her şeyde sahte saat (hub ve sahte ajan dahil); basılan ve yeniden oynatılabilen tohumlar; 2 yeniden deneme yalnız kararsızlığı *bulmak* için; en çok 10 test, en çok 7 gün karantina, ve **karantinadaki bir test hiçbir kapıyı kanıtlayamaz**; yeni testler birleştirmeden önce CPU yükü altında 30 kez koşar; 200 çalışmada 1'den çok kararsızlıkta üretim durur.

**Emek ve sorumlu.** Toplam emeğin ~%12–15'i, çoğu özelliklerin içinde; ayrı araçlar ~3–4 ka (C13). **P0'dan itibaren test sisteminin ve kararsız test raporunun adı belli bir sorumlusu olur** (ölçüm düzeneğinin sorumlusu da olabilir).

## 9. Sırada ne var

1. Sahip ★ soruları yanıtlar (ya da önerilen yanıtları kabul eder).
2. Sahip P0 için "başla" der. Ancak o zaman denemeler, ayrı ve geçici bir depoda başlar.
3. G0'da plan deneme sayılarıyla yeniden hesaplanır. "Faustian v3: kendi editörümüz" projesindeki taslak işler o zaman planlanmış işlere dönüşür. 2. tur 56 yeni taslak iş ekledi (her biri ~1–3 kişi-haftalık bir küme; içinde alt işler ve kabul ölçütleri var) ve 28 mevcut işe görev ekledi. Eşleme plan/12 §9'da.

## 10. Tasarım

**Sahibin isteği:** bir tasarım ajanı v3 editörünü **sıfırdan, bugünkünden çok daha iyi** tasarlar. Bu planlanmış bir iştir; başlamadı.

- **Ne zaman:** P0 kararlarından (G0) sonra, **P1'de herhangi bir arayüz yapılmadan önce**. P1'in arayüz işleri (pencere ve üst çubuk, web adasındaki kabuk) tasarım kapısını bekler. Arayüz dışı P1 işleri (hub, `faustian-mcp`, PTY, güncelleyici, CI) hemen başlar; akış yalnız arayüz yolunda ~6–8 hafta ve ~2 kişi-ay tutar.
- **Teslimatlar:**
  1. **Bütün ana ekranların ve durumlarının yeniden tasarımı** (boş, yükleniyor, hata, çok dolu): ilk açılış ve içe aktarma, Pano, Ajanlar (yan yana ve odak), yeni ajan, Kod (canlı ajan değişiklikleri, inceleme, fark), bekleyen izinler, Projeler, İşler, hesaplar, önizleme (tarayıcı ve telefon), terminal, komut paleti, eşleştirme, ayarlar. **Açık ve koyu; klavye öncelikli** (her eylemin kısayolu, yazılı odak sırası); **Türkçe ve İngilizce** (uzun Türkçe metinler sığar); **erişilebilirlik** (WCAG AA kontrast, odak halkası, erişilebilir adlar, büyük yazı).
  2. **Tasarım sistemi:** renk, yazı, boşluk, köşe, gölge ve hareket belirteçleri (açık, koyu, yüksek kontrast) ve bütün durumlarıyla bir bileşen kütüphanesi. Tek belirteç kaynağı hem GPUI'ye (Rust) hem web adalarına (CSS) üretilir; her bileşenin rol ve `test_id` kuralı var (§8).
  3. **Kapı D-G: sahip inceler ve onaylar**; arayüz yapımı ancak ondan sonra başlar. "Hayır" ise tasarım ajanı sahibin notlarıyla yeni tur yapar. Onaydan sonraki tasarım değişiklikleri de sahibin onayıyla olur.
  4. **Kapalı beta için prototip ekran görüntüleri** (davetler, "Faustian Preview" Store listesi), açık/koyu ve TR/EN; P2'de gerçek görüntülerle değiştirilir.
- **Olası girdi:** `design/` klasöründe bir tasarım taslağı var (yaklaşık 22 ekran HTML'i ve ekran görüntüleri, `tokens.css`, `ui.css`, README). **Yarıda kaldı** ve gözden geçirilmedi; tasarım ajanı bunu başlangıç malzemesi olarak kullanabilir ama neyi aldığını ve neyi attığını yazmalıdır. Bitmiş iş sayılmaz.
- **Gerisiyle ilişkisi:** P1'deki web adası kabuğu, olduğu gibi taşınmak yerine yeni tasarıma göre yeniden yapılır; 03'ün *kod* yeniden kullanımı (çerçevesiz DOM, `postMessage` köprüsü) kalır, bugünkü görünüş kalmayabilir. Yerel görünümler (editör, terminal, üst çubuk) aynı belirteçleri kullanır. Tasarım, üst üste çizim kuralına (web görünümünün üstüne yerel bir şey çizilmez, 03) ve §4'teki bütçelere (örneğin sohbet için B6/B8) uyar.

## 11. CLI (birinci sınıf iş akışı)

**Sahibin isteği:** "cliye çok önem ver". `faustian` komutu, uygulama ve telefonla eşit bir istemcidir. Faustian'ın yaptığı her şey terminalden, betikten, CI'dan, bir ajandan ya da başka bir bilgisayardan yapılabilir: `--json` ile, 11 §4.4'teki çıkış kodlarıyla, pencere açmadan. Ayrıntılı plan [11-cli-deep.md](11-cli-deep.md); diğer dosyalarla çelişkileri plan/12 §1–2'de çözüldü.

- **Kurallar:**
  - `schema/hub/ops/` içindeki her işlemin bir CLI komutu ya da yazılı bir gerekçesi var (CI'da `ops_coverage`). `faustian call <op>` her işleme ilk günden ulaşır.
  - CLI hub'ın işini yapmaz (adlar, izinler, onaylar, Docker katmanları hub'da).
  - Yeni bir işlem tek PR'da gelir: şema satırı, hub kodu, CLI komutu, altın test, eşdeğerlik satırı.
  - Her v2 komutu aynı bayraklar, çıkış kodları ve `--json` v1 belgeleriyle çalışmaya devam eder.
  - Pencere yalnız `open`, `preview`, `ui`, `driver` ve `bench` için gerekir.
- **Biçim:** küçük tek bir Rust dosyası (≤ 6 MB, GPUI yok), `faustian-proto` ve `faustian-link` üstünde. Aynı dosya `faustian-mcp` olarak da çalışır. Uzak kullanım SSH (`-H ssh://`) ya da eşleşmiş bilgisayarlar (`-m`) üzerinden. `faustiand` pencere olmadan çalışır: CI'da `faustian daemon run --ephemeral -- ./test.sh`, sunucuda launchd, systemd `--user` ya da Görev Zamanlayıcı. `faustian-server` paketi CLI, `faustiand` ve Node'u arayüz olmadan getirir.
- **Aşamalara göre iş:**
  - **P0:** S13 denemesi ve şemanın dışa aktarılması (S14).
  - **P1:** bütün v2 komutları, daemon ve servis, term/mcp/call/events, hesaplar, ayarlar, güncellemeler, tamamlama ve man sayfaları, PATH kurulumu, yerel soket güvenliği, v2 sözleşme testleri ve üç sistemde pencere olmadan E2E şeridi.
  - **P2:** `changes` ve `diff`, proje işleri, cihazlar, Docker, tarayıcı ve önizleme, QR ile telefon eşleştirme, test sürücüsü, B19, `faustian-server` ve konteyner imajı.
  - **P3:** Homebrew, winget, apt, Türkçe mesajlar, yayın hattında şema uyumluluğu.
  - **P4:** `faustian` adı, PATH bağlantıları, iş alarmı ve MCP sarmalayıcısı v3'e geçer.
- **Kapılar:**
  - G0: S13.
  - G1: v2 CLI testleri, pencere olmadan şerit ve `ops_coverage`.
  - G2: her P2 özelliği pencere olmadan çalışıyor, B19.
  - G3: paket yöneticileriyle kurulum ve şema uyumluluğu.
  - G4: ad devri sınandı.
- **Sahip ve emek:**
  - Adı belli bir mühendis (önerilen 4. kişi, §7 soru 69) sahip olur; `faustian-link` ve `faustian-mcp` da onda.
  - P0–P4 boyunca ~6,5 ka.
  - Projede akış "CLI · `faustian` komutu…" işidir ve altında 14 küme var.
  - Diğer akışlardaki CLI işlerinde `cli` bayrağı var.

Kaynaklar: `plan/01` … `plan/10` ve 2. tur dosyaları `plan/11-cli-deep.md`, `plan/04-editor-core-deep.md`, `plan/05-agents-terminal-hub-deep.md`, `plan/03-ui-stack-deep.md`, `plan/08-platforms-release-deep.md`, `plan/12-round2-decisions.md` (her dosya kendi kaynaklarını ve okuduğu v2 dosyalarını listeler); kabuk varsayılanı için v2 PR #79 (koordinatörün bildirdiği).

> Sahibin kararları: `plan/13-sahip-kararlari.md` (45 soru karara bağlandı).

> **Tartışma sonucu / Debate outcome** (24 Aralık 2026): Rahatlık ve güvenlik ekiplerinin tartışmasından sonra bazı kararlar değişti. Gerekçe: `plan/tartisma/hakem-karari.md`; son liste: `plan/13-sahip-kararlari.md`. Bu belgenin metni değiştirilmedi; şu noktalarda hakem kararı geçerlidir:
> - Fark indirme (delta) GA'dan sonra (§5 emek özetindeki "kesilebilecekler" uygulandı).
> - Homebrew ve winget 3.0'dan sonra; G3'te yalnız apt kurulumu aranır (§5 P3, §11). WPE denemesi de 3.0'dan sonra.
> - Yayın için önce geçici bulut Mac; Mac mini yalnız P0 ölçümü kötüyse (§7 soru 68, R19).
> - Çökme raporları Preview ve nightly dahil varsayılan kapalı, ilk çökmede bir kez sorulur (§7 soru 30).
> - `faustian changes record` P3'te. Hub ajanı süreç ağacıyla tanır (P1, varsayılan açık). Preview yalnız sahibin imzalı etiketiyle, Preview ve Stable anahtarları ayrı.

## 12. Ses ve Bağlantı (iki yeni akış, 24 Aralık 2026)

*Ayrıntı: [14-sesli-mod-ve-baglanti-tr.md](14-sesli-mod-ve-baglanti-tr.md). Sahibin kuralı: yalnız ücretsiz yöntemler (13, "Ek karar"). Bu bölüm yalnız ekler; yukarıdaki metin değişmedi.*

- **Ses akışı ("önce ses" kipi):** Sahip kulaklıkla Türkçe konuşur. Üç öncelik var: (1) ajan ne bitirdi, ne istiyor; (2) izin kartını sesle onayla ya da reddet; (3) "tekrar sor" ve "anlamadım" gürültüde de çalışır, belirsiz cevapla işlem yapılmaz, soru kaybolmaz.
  - **Biçim:** PC'de tek beyin olan `faustian-voice` (hub'ın `voice` rollü istemcisi). Ses uçları PC kulaklığı ve telefondur. Ses cihazda işlenir: Apple dikte ya da whisper.cpp, sabit cevaplar için Vosk, sistem sesleri. Bulut ses servisi kullanılmaz.
  - **Güvenlik:** T0–T3 katları. T2'de geri okuma ve ayrı bir "evet" gerekir. T3'ü ve hassas dosyaları ses yapamaz, iş ekrana ya da telefona bırakılır. Sahibe yeni soru yok.
  - **Aşamalar:** P0'da S16 ses denemesi (v2'deki `feature/voice-prototype` dersleriyle). P1'de PC'de üç öncelik ve güvenlik. P2'de kodu ve farkı sesle anlatma. P3'te telefon ses ucu.
  - **Bütçeler:** B30–B37. B34 (T2–T3'te yanlış işlem, kaybolan soru ve çift bildirim = 0) G2'de kesin kapı.
  - **Emek:** ~5 ka.
- **Bağlantı akışı (kopmayan bağlantı):** v2 betalarında şifreli WSS röle ve oturum sürdürme var (`feature/never-drop`). v3'te iroh tabanlı `faustian-net` gelir: LAN, delik açma, n0'ın ücretsiz röleleri. Cloudflare'in ücretsiz Worker rölesi yedekte kalır.
  - **Aşamalar:** P0'da S17 iroh denemesi. P1'de v2 bağlantı paketi v3 hub'a taşınır, protokol 4'te `resume` gelir, `faustian-net` üretime çıkar. P2'de telefonda iroh ve ücretsiz röle düzeni. P3'te bilgisayarlar arası iroh, ses taşıması ve `EndpointId`. P4'te iroh varsayılan olur.
  - **Bütçeler:** B38–B40. B38 (kopuşta kayıp olay 0) G2'de kesin kapı.
  - **Emek:** ~3 ka.
- **Toplam:** ~8 ka; plan ~65'ten ~73 ka'ya çıkar, 4 mühendisle takvim ~1,5–2 ay uzar. Kesilebilecekler 14 §8 S7'de (~2,5 ka).
- **Projede:** "Ses · …" (13 madde) ve "Bağlantı · …" (9 madde) akış maddeleri. Hepsi taslak, hiçbiri başlamadı.
