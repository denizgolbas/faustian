# Faustian v3 · Ekran tasarımı (k4asqg)

*Yalnız tasarım; ürün kodu değil. Ekranlar HTML + CSS maketidir; GPUI ile çizilecek uygulamanın ve web adalarının nasıl görüneceğini ve davranacağını gösterir. Taste kararları sahibindir (Kapı D-G, yz9pm4); burada seçenekler ve öneriler var.*

## Nereden bakılır

- **Bütün ekranlar ve durumlar:** [`index.html`](index.html) (görüntüler + her birleşimin canlı bağlantısı).
- **Görüntüler:** `shots/<ekran>/<durum>.<tema>.<dil>.webp` (1440 × 900, pencerenin kendisi). Her durum koyu·TR ve açık·EN; normal durum dört birleşimin hepsi. Öteki birleşimler canlı açılır.
- **Tasarım PR'ı (16a8m4):** `design/` değiştiyse PR metnine şu satır girer: "design/ değiştiyse `node design/tools/check-shots.mjs` Mac'te koşuldu; sonuç: … blok" (eski olmayanlarda en çok kaç farklı blok, hata sayısıyla). Pull request'te bu denetimi koşan bir iş yok (macOS runner'ı PR'da yok); v3'te `design-shots` yakalar.
- **Canlı:** `view.html?screen=<ekran>&state=<durum>&theme=dark|light&lang=tr|en`. Ek: `&density=compact`, `&scale=125` (büyük yazı), `&rail=left|right|hidden|mini`, `&notes=off` (tasarım notlarını gizle), `&theme=dark-warm` (renk varyantı B).
- **Neler çizildi, neler çizilmedi:** aşağıda "Kapsam".
- **Belgeler:** [KLAVYE.md](KLAVYE.md) (kısayollar, F6 bölgeleri, odak sırası) · [TASLAK.md](TASLAK.md) (eski taslaktan alınan / atılan) · [VARYANTLAR.md](VARYANTLAR.md) (sahibin seçeceği iki konu) · [DEVIR.md](DEVIR.md) (0mf43w'nin devralacakları) · [denetim/OZET.md](denetim/OZET.md) (kontrast ve ad denetimi) · [denetim/ADLAR.md](denetim/ADLAR.md) (her denetimin erişilebilir adı, TR/EN).

## Yapı

```
design/
  tokens/tokens.json   tek belirteç kaynağı (renk, yazı, boşluk, köşe, boy, hareket, yoğunluk, kontrast çiftleri)
  tokens.css           üretilir: node design/tools/tokens.mjs (aynı komut crates/faustian-tokens/src/generated.rs ve catalogue/components.data.js'i de üretir)
  catalogue/           bileşen tanımı (components.json: rol, ad, test_id, altı durum) · components.md: kural
  ui.css, icons.css    bileşen sınıfları ve ikonlar (maket katmanı; ikonlar Lucide'den üretilir, icons/KAYNAK.md)
  icons/               ikon kaynak eşlemesi (kaynak.json), lisans (LICENSE-lucide.txt), KAYNAK.md
  view.html            tek çizici; app/render.js istenen ekranı çizer
  app/core.js          iki dil (t), düğme, seçici, durum hapı, avatar, boş/yükleniyor kalıpları
  app/shell.js         üst çubuk, ray, tuval, bölme, yazma kutusu
  app/data.js          uydurma veri (gerçek kişi, makine, yol yok)
  app/screens/*.js     ekran başına bir dosya; her biri durumlarını kendisi çizer
  tools/               shoot.mjs (görüntü), check.mjs (denetim), selftest.mjs (denetimin sınanması), probes.mjs ve pixels.mjs (sayfa ve piksel ölçümleri),
                       pack.py (webp), gallery.mjs (index.html), icons.mjs (ikonlar)
  denetim/             check.mjs'in ürettiği özet ve ad tablosu
  taslak-0/            eski taslak, olduğu gibi
```

Komutlar (`design/tools` içinde, bir kez `npm ci`):

| Komut | Ne yapar |
|---|---|
| `node tokens.mjs [--check]` | tokens.json → tokens.css, Rust `generated.rs`; components.json → components.data.js ve Rust bileşen tablosu |
| `node lint-components.mjs` | bileşen tanımı kuralları (test_id, rol, ad, durumlar, zna5th) |
| `node shoot.mjs [--screen a,b] [--state …] [--theme …] [--lang …]` | görünmez Chromium'da çizer, `shots-raw/` altına PNG (git dışı) |
| `python3 pack.py` | `shots-raw` → `shots/*.webp` |
| `node gallery.mjs` | `index.html` |
| `node check.mjs [--screen a,b] [--quick]` | denetim (tuşlar dahil: aşağıda); hata varsa çıkış 1. CI: `.github/workflows/design.yml` |
| `node selftest.mjs` | denetimin sınanması: bilinen 29 bozukluğun her biri kırmızı vermeli; CI'da da koşar |
| `node regen-screenshots.mjs` | cbs19b: beta ekran görüntüleri, tek komut: `screenshots.txt`'teki ekranlar, koyu·TR ve açık·EN, macOS / Windows / Linux pencere çerçevesiyle (çerçeve HTML/CSS/SVG, kendi çizimimiz), ≥ 2560 px, `design/screenshots/<ekran>.<tema>.<dil>.<os>.webp`; sonunda girdi damgasını (`INPUT.sha256`) yazar. İçinde: `frame.mjs` (çizim), `pack-screenshots.py` (WebP, Pillow) |
| `node check-screenshots.mjs [--selftest]` | listede karar verilmemiş ekran, eksik görüntü, 2560 px'ten dar, ad uyuşmazlığı, fazladan dosya ya da **eski görüntü** (girdi özeti damgayla aynı değil) ise kırmızı; `--selftest` bilerek bozar (WebP türleri, 2559/2560 sınırı, boş liste, çıkış kodu dahil) |
| `node check-shots.mjs [--screen a,b] [--out dir]` | 16a8m4: `shots/`'taki her görüntü (dark-warm dahil) ekranın bugünkü çizimiyle karşılaştırılır (4×4 blok ortalaması); eskiyen görüntü kırmızı, `--out` farkı PNG olarak yazar. Kırmızıda eskiyen her görüntüyü adıyla, yeniden çekme komutunu tam olarak ve ekranın dosyasını en son değiştiren commit'i yazar. Görüntüler macOS'ta çekildiği için macOS'ta koşar; CI'da `.github/workflows/design-shots.yml`, yalnız v3'te (v3-heavy, `design/**` değişince) ve elle, pull request'te koşmaz. `shoot.mjs`'in varsayılan temaları dark ve light'tır: bir ekranı değiştirince `--theme dark-warm --state normal --lang tr` ile sıcak koyuyu da yeniden çek |
| `node icons.mjs <lucide-static/icons>` | `icons/kaynak.json` → `icons.css` |

**Beta ekran görüntüleri (cbs19b) nasıl çizilir.**
- macOS karelerinin yazısı macOS'un sistem yazı tipidir (SF); görüntüler macOS'ta çizildiği için `--font-ui` yığınının ilk karşılığı odur ve bu kareler için istenen budur. Aynı makine ve sürümde aynı baytlar çıkar; başka macOS sürümünde yumuşatma farkı olabilir.
- Windows ve Linux kareleri macOS'un yazı tipini göstermez: serbest lisanslı Noto Sans ve Noto Sans Mono (SIL OFL 1.1) ile çizilir (`tools/fonts/`, kaynak ve lisans `tools/fonts/KAYNAK.md`), Segoe UI ya da Apple yazı tipi yoktur. Bu iki işletim sistemi için tuş yazımı da KLAVYE.md'nin karşılık tablosundan çevrilir (⌘K → Ctrl+K; `tools/keymap-os.mjs`, tablonun örnekleri selftest'te kurallarla karşılaştırılır).
- Görüntüler girdilerin özetiyle damgalıdır; tasarımda (listedeki ekranlar, `core.js`, `ui.css`, belirteçler, `KLAVYE.md`) ya da çerçeve aracında değişiklik olunca `check-screenshots.mjs` kırmızı olur. Düzeltme tek komut: `node design/tools/regen-screenshots.mjs`, çıkan dosyaları commit et.
- Mağaza notu: Microsoft Store ekran görüntüsünü PNG ister; bu görüntüler WebP. Mağaza maddesi gelince araca bir PNG dışa aktarma seçeneği eklenir (PNG'ler depoya konmaz).
- Görüntülerde Claude, Codex, DeepSeek, iPhone, Pixel gibi ürün adları yalnız düz yazı olarak geçer; logo ya da marka çizimi yoktur.

Hiçbir araç pencere açmaz ve öne gelmez (Playwright headless).

**Tuş denetimi ne görür, ne göremez.** `check.mjs` her sayfada şunları okur: tuş kapakları (`kbd`, `.kbd`), `aria-keyshortcuts`, ve görünen her yazıdaki (düğme yazısı, düz cümle, `title`, `placeholder`) ⌘ ⌥ ⌃ ⇧ dizilerini ya da Ctrl/Alt/Shift yazımlarını. Her biri `KLAVYE.md`'nin **tuş tablolarında** olmalıdır ("Her yerde", "Ajanlar ve düzen", "Kartlar…", "Ekrana özgü tuşlar"ın Tuş sütunu, ayrılmış ve tek harfli tuş listeleri). Belgede yalnız "kullanılmaz", "VS Code'un kalır" ya da plan farkı olarak geçen tuş (⌘0, ⌥⌘D) kırmızıdır. Görünen tuşu olan öğenin `aria-keyshortcuts`'u o tuşun karşılığı olmalıdır. Sınırları:
- **Anlamı denetlemez.** Tabloda olan bir tuş başka bir eyleme konursa (Y ile N'nin yer değiştirmesi, ⌘⇧D'nin Pano'da bir düğmede çıkması) yeşil kalır.
- **Değiştiricisiz tuşlar yalnız tuş kapağında görülür.** Düz yazıda tek harf (X, Q), F tuşları ve Esc gibi adlar tuş sayılmaz; tuş kapağındaki bir tek harf de tabloda bir yerde geçiyorsa (Y, A, N…) geçer.
- **Görünür tuşu olmayan `aria-keyshortcuts`** (raydaki sayfalar, sohbet satırları) yalnız tabloda var mı diye denetlenir; başka geçerli bir tuşla değiştirilirse fark edilmez.
- **Yazım birebir karşılaştırılır:** ⌥⌘ ile ⌘⌥ ya da ⇧Esc ile ⇧⎋ ayrı tuş sayılır; belge ve ekranlar aynı yazımı kullanmalıdır (⌘⇧J, ⌥⌘J, ⌃⌘1, ⇧Esc).

**Görüntüler neredeyse, ama tam değil, bayt bayt aynı çıkar.** Aynı makinede yeniden çizilen durum görüntülerinin hemen hepsi kayıtlıyla aynı baytlardır. Üç ekranda (Ayarlar/çok ve Ayarlar/hata'daki sayı alanı, Yeni ajan/çok'taki odaklı arama alanı) yuvarlak köşelerde 4–5 piksellik yumuşatma farkı çalıştırmadan çalıştırmaya değişebilir. "Farklı olan her görüntüyü işle" yapılırsa bu üçü değişmiş görünür; içerik değişmediyse kayıtlı görüntü geri alınır (`git checkout -- design/shots/…`).

## İlkeler

1. **Ajan önce, dosya sonra.** Açılış ajanların kendisi; kod, ajanın işinin bir görünümü.
2. **Senden ne bekleniyorsa tek yerde.** Bekleyenler (⌘I): izin, soru, hata, dolan hesap, alt ajanın isteği. Kart, ajanın bölmesinde ve kuyrukta aynı anda; hangisinden cevaplanırsa öbürü kapanır.
3. **Durum asla yalnız renk değil.** Her durum ikon + yazı + renk.
4. **Kullanılan değer her zaman görünür** (seçici ilkesi, plan/13). Otomatik seçim ne seçtiğini yazar; elle seçim hep yanında; zorlanan seçim düşerse sessizce başka şeye geçilmez, nedeni yazılır ve "Otomatik'e dön" önerilir.
5. **Bitti, yalnız gerçekten bitince** (plan/16). Durum adları: Çalışıyor · İzin istiyor · Soru soruyor · Alt işler yürütülüyor (sayısıyla) · Yarım kaldı ("Devam et") · Limit doldu (açılış saatiyle, "Başka hesapla devam et") · Bitti · Hata.
6. **Klavye birinci sınıf.** Her eylemin kısayolu var; ⌘ basılı tutunca görünür.
7. **Türkçe önce.** Ekranlar Türkçe yazıldı, İngilizcesi yanında. Eylem adı asla kesilmez; yalnız kullanıcı verisi (ad, yol, dal) "…" ile kesilir. Büyük harf etiket yok.
8. **Yerel his.** Sistem yazı tipi, sistem pencere düğmeleri, durum çubuğu yok, az ve tek yönlü gölge.
9. **Tek anlamlı renk.** Kor (turuncu) yalnız "burada sen davranırsın". Çalışan ajan kendi rengini taşır; yeşil yalnız bitti/eklendi; kırmızı hata; mavi odak ve bilgi; toprak sarısı (`--halt`) yarım kalan.

## Düzen

```
┌──────────────────────────── üst çubuk 40 px ─────────────────────────────┐
│ ●●●  [proje ▾]  dal        [ Ara, komut, ajana iş ver… ⌘K ]  📱 🔔 ⚙ │
├──── ray 256 px ─────┬──────────────────── tuval ─────────────────────────┤
│ + Yeni ajan    ⌘N   │ düzen çubuğu: ad · sayaçlar · kapsam · düzen · şablon│
│ Pano · Bekleyenler  ├───────────────────────┬────────────────────────────┤
│ Ajanlar · Kod …     │ bölme (başlık 36 px)  │ sekme grubu               │
│ ☆ Takipte           │ sohbet / kod / fark   │ [sohbet][sohbet][+]        │
│ ── proje ──         │ yazma kutusu          ├────────────────────────────┤
│ ● Ödeme akışı  ⌘1   │                       │ bölme                      │
│ ◆ Test onarımı ⚑    │                       │                            │
│   › 2 alt ajan      │                       │                            │
│ ── hesap ölçerleri  │ ⌃` ile alttan terminal çekmecesi (taşınabilir)     │
└─────────────────────┴───────────────────────┴────────────────────────────┘
```

- **Serbest düzen** (sahip kararı): her panel sürüklenip bırakılır; kenar = böl, orta = sekme grubuna ekle, pencere dışı = yeni pencere. Izgara, Yığın, Odak yalnız hazır şablon. Bölme sayısı `ui.maxPanes` limiti; canlı ada sayısı ayrı (`ui.liveIslands`); fazladaki adalar uyur, odaklanınca ≤ 0,5 sn'de canlanır.
- **Ray** sol, sağ, gizli ya da dar (56 px). Pencere 960 px'ten darsa kendiliğinden dar olur.
- **Ölçüler:** üst çubuk 40, bölme başlığı 36, sekme 34, denetim 28 (küçük 24, büyük 34), liste satırı 30, ray sohbet satırı 44. Sıkı yoğunlukta 36/32/30/24/26/32. Bölme en az 360 px.
- **Web adası kuralı** (plan 03): bir web adasının (sohbet, kabuk sayfası, önizleme) üstüne yerel bir şey çizilemez. Palet, menü ya da diyalog açılınca altındaki ada son karesinin donuk görüntüsüne geçer. Hiçbir kalıcı yerel öğe adanın üstüne binmez.
- **Büyük yazı:** yazı ölçeği 12–18 px; düzen onunla büyür (`&scale=125` ile denenir).

## Kapsam

**Çizilenler (21 ekran):** 01 ilk açılış · 02 içe aktarma · 03 Pano (iki varyant) · 04 Ajanlar · 05 Odak · 06 yeni ajan · 07 Kod · 08 İnceleme · 09 Fark · 10 Bekleyenler · 11 Projeler · 12 İşler · 13 Hesaplar · 14 Önizleme tarayıcı · 15 Önizleme telefon · 16 terminal · 17 komut paleti · 18 eşleştirme · 19 Ayarlar (Görünüm, Klavye, Limitler ve yedi bölüm: Ajanlar ve hesaplar, Bağlantı ve telefon, Güncellemeler, Bildirimler, Ses, Gizlilik ve güvenlik, Gelişmiş) · 20 bildirim merkezi · 21 sahip kartı (98k3ly: pencerenin dışından gelen MCP sunucusu değişikliğine sahibin onayı; kendi katmanında, her sayfada). Her ekranda normal, boş, yükleniyor, hata, çok veri; ekrana özgü ek durumlar `index.html`'de.

**Çizilmeyenler, bilerek:**
- Projeler'in pano ve plan görünümü, İşler'in takvimi: sekmeleri var, içleri yok. Plan bunları istemiyor; tasarımın kendi eklemesi. Sahip isterse sonraki tur.

**Maddenin listesi dışında, sahibin 24 Aralık kararlarında olup henüz çizilmeyenler** (bu maddeye sayılmaz, sahip görsün diye burada): Docker sayfası; Git görünümleri (üç yönlü çakışma ekranı, sohbet başına değişiklik özeti); worktree listesi; Bilgisayarlar; sesli kip ekranı (ayarı Ayarlar › Ses'te var).

## Belirteçler

Tek kaynak `tokens/tokens.json`. Ekranlar ham renk yazmaz. Kontrast çiftleri aynı dosyada (`contrastPairs`): düz metin, kod, yumuşak zemin üstünde metin (rozet, fark satırı), ajan rengi kendi tonunda, dolu zemin üstünde metin, metin dışı öğe (odak halkası, durum noktası). Hepsi iki temada (ve varyant B'de) WCAG 2.2 AA'yı geçer; sonuç [denetim/OZET.md](denetim/OZET.md).

**0mf43w:** belirteçler aynı kaynaktan Rust'a da üretilir (`crates/faustian-tokens`, bağımlılıksız; `generated.rs`'in güncelliğini CI denetler), bileşen kataloğu ve test_id/rol kuralı [components.md](components.md)'de. Açık kalanlar: yüksek kontrast takımı (0mf43w'nin kutularına gerekmedi; plan/13 ve taslağın 5. sorusu), `hljs-theme.css`, ekranlardaki mevcut denetimlere `test_id` verilmesi, Ayarlar'daki kilitli onay kutusunun (ikonlu) devre dışı görünümünün katalogdakiyle birleştirilmesi. Ekranların görünüşü değişmedi (yeniden çizilen görüntüler kayıtlılarla aynı; bilinen üç yumuşatma oynaması dışında).

## Lisanslar

- İkonlar: [Lucide](https://lucide.dev) 1.96.0 (`lucide-static`), ISC; Feather'dan türeyenler ayrıca MIT. Lisans metni [icons/LICENSE-lucide.txt](icons/LICENSE-lucide.txt), ikon başına kaynak [icons/KAYNAK.md](icons/KAYNAK.md). Kaynağı bilinmeyen ikon yok. Yazı tipi: sistemin kendi yazı tipi; hiçbir yazı tipi eklenmedi.
- Araçlar (yalnız geliştirme, ürünle dağıtılmaz): Playwright (Apache-2.0), axe-core (MPL-2.0; plan 03 soru 8 MPL-2.0'ı izin listesine aldı), pngjs (MIT), Pillow (HPND). Hepsi `npm ci` ya da pip ile kurulur, depoya girmez. GPL yok.
