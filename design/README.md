# Faustian v3 · Ekran tasarımı (k4asqg)

*Yalnız tasarım; ürün kodu değil. Ekranlar HTML + CSS maketidir; GPUI ile çizilecek uygulamanın ve web adalarının nasıl görüneceğini ve davranacağını gösterir. Taste kararları sahibindir (Kapı D-G, yz9pm4); burada seçenekler ve öneriler var.*

## Nereden bakılır

- **Bütün ekranlar ve durumlar:** [`index.html`](index.html) (görüntüler + her birleşimin canlı bağlantısı).
- **Görüntüler:** `shots/<ekran>/<durum>.<tema>.<dil>.webp` (1440 × 900, pencerenin kendisi). Her durum koyu·TR ve açık·EN; normal durum dört birleşimin hepsi. Öteki birleşimler canlı açılır.
- **Canlı:** `view.html?screen=<ekran>&state=<durum>&theme=dark|light&lang=tr|en`. Ek: `&density=compact`, `&scale=125` (büyük yazı), `&rail=left|right|hidden|mini`, `&notes=off` (tasarım notlarını gizle), `&theme=dark-warm` (renk varyantı B).
- **Belgeler:** [KLAVYE.md](KLAVYE.md) (kısayollar, F6 bölgeleri, odak sırası) · [TASLAK.md](TASLAK.md) (eski taslaktan alınan / atılan) · [VARYANTLAR.md](VARYANTLAR.md) (sahibin seçeceği iki konu) · [DEVIR.md](DEVIR.md) (0mf43w'nin devralacakları) · [denetim/OZET.md](denetim/OZET.md) (kontrast ve ad denetimi) · [denetim/ADLAR.md](denetim/ADLAR.md) (her denetimin erişilebilir adı, TR/EN).

## Yapı

```
design/
  tokens/tokens.json   tek belirteç kaynağı (renk, yazı, boşluk, köşe, boy, hareket, yoğunluk, kontrast çiftleri)
  tokens.css           üretilir: node design/tools/tokens.mjs
  ui.css, icons.css    bileşen sınıfları ve ikonlar (maket katmanı)
  view.html            tek çizici; app/render.js istenen ekranı çizer
  app/core.js          iki dil (t), düğme, seçici, durum hapı, avatar, boş/yükleniyor kalıpları
  app/shell.js         üst çubuk, ray, tuval, bölme, yazma kutusu
  app/data.js          uydurma veri (gerçek kişi, makine, yol yok)
  app/screens/*.js     ekran başına bir dosya; her biri durumlarını kendisi çizer
  tools/               shoot.mjs (görüntü), check.mjs (denetim), pack.py (webp), gallery.mjs (index.html)
  denetim/             check.mjs'in ürettiği özet ve ad tablosu
  taslak-0/            eski taslak, olduğu gibi
```

Komutlar (`design/tools` içinde, bir kez `npm ci`):

| Komut | Ne yapar |
|---|---|
| `node tokens.mjs` | tokens.json → tokens.css |
| `node shoot.mjs [--screen a,b] [--state …] [--theme …] [--lang …]` | görünmez Chromium'da çizer, `shots-raw/` altına PNG (git dışı) |
| `python3 pack.py` | `shots-raw` → `shots/*.webp` |
| `node gallery.mjs` | `index.html` |
| `node check.mjs [--screen a,b] [--quick]` | denetim; hata varsa çıkış 1. CI: `.github/workflows/design.yml` |

Hiçbir araç pencere açmaz ve öne gelmez (Playwright headless).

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

## Belirteçler

Tek kaynak `tokens/tokens.json`. Ekranlar ham renk yazmaz. Kontrast çiftleri aynı dosyada (`contrastPairs`): düz metin, kod, yumuşak zemin üstünde metin (rozet, fark satırı), ajan rengi kendi tonunda, dolu zemin üstünde metin, metin dışı öğe (odak halkası, durum noktası). Hepsi iki temada (ve varyant B'de) WCAG 2.2 AA'yı geçer; sonuç [denetim/OZET.md](denetim/OZET.md).

Rust'a üretim, yüksek kontrast takımı ve bileşen kataloğu 0mf43w'nin işi: [DEVIR.md](DEVIR.md).

## Lisanslar

- İkonlar: projenin kendi çizimi (eski taslaktan; 6 yenisi aynı çizgide). Yazı tipi: sistemin kendi yazı tipi; hiçbir yazı tipi eklenmedi.
- Araçlar (yalnız geliştirme, ürünle dağıtılmaz): Playwright (Apache-2.0), axe-core (MPL-2.0; plan 03 soru 8 MPL-2.0'ı izin listesine aldı), Pillow (HPND). GPL yok.
