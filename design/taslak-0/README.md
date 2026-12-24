# Faustian v3 · Editör tasarımı

*Yalnız tasarım. Ürün kodu yok. Ekranlar statik HTML + CSS; GPUI ile çizilecek uygulamanın nasıl görüneceğini ve nasıl davranacağını gösterir.*

- Bütün ekranlar: [`index.html`](index.html)
- Ortak değişkenler: [`tokens.css`](tokens.css) · bileşenler: [`ui.css`](ui.css) · ikonlar: [`icons.css`](icons.css)
- Ekranlar: `screens/NN-ad.html` (1440 × 900, pencerenin kendisi) · görüntüler: `shots/NN-ad.png`

## Beş satırda

1. **Ürünün kalbi ajan filosu.** Solda her zaman görünen bir ray (Filo): her ajan tek satırda, canlı durumu ve son adımıyla. Sekme aramak yok.
2. **Her şey bir bölme.** Sohbet, kod, fark, önizleme, terminal aynı tuvalde yan yana durur. Üç düzen: **Izgara**, **Yığın**, **Odak**.
3. **Senden ne bekleniyorsa tek yerde:** **Bekleyenler** (⌘I). Bütün izinler, sorular, hatalar ve dolan hesaplar tek kuyrukta; Y / A / N ile klavyeden karara bağlanır.
4. **Her satırın bir yazarı var.** Editörde ajanın yazdığı satırlar kendi rengindeki şeritle görünür; parça parça kabul, ret ya da "sor".
5. **Tek anlamlı renk:** kor (turuncu) yalnız "burada sen davranırsın" demek. Çalışan ajan kendi rengini taşır, bitti yeşil, hata kırmızı, odak halkası mavi.

---

## 1. İlkeler

1. **Ajan önce, dosya sonra.** v2'de ajanlar ayrı bir alandaydı, kod VS Code'un içindeydi. v3'te açılış ekranı ajanların kendisi; kod, ajanın yaptığı işin bir görünümü.
2. **Sakin ama canlı.** Yalnız değişen şey hareket eder: çalışan ajanın noktası ve yazdığı satır. Akan metin titremez, düzen zıplamaz.
3. **Karar anı ön planda.** İzin ve soru kartları, ajanın kendi bölmesinde *ve* Bekleyenler'de aynı anda görünür; hangisinden cevaplarsan öbürü kapanır.
4. **Klavye birinci sınıf.** Her eylemin kısayolu düğmenin üstünde yazılı. ⌘ basılı tutunca her hedefin kısayolu görünür (ipucu kipi).
5. **Durum asla yalnız renk değildir.** Her durum ikon + yazı + renk. Gri tonlamada da okunur (bkz. ekran 25).
6. **Türkçe önce.** Ekranlar Türkçe metinle çizildi; İngilizce ve %40 uzatılmış sözde dille denetlenir (ekran 24).
7. **Yerel his.** Sistem yazı tipi, sistem pencere düğmeleri, durum çubuğu yok, büyük harf etiket yok, gölgeler az ve tek yönlü.
8. **Ürün kendi resmini çizer.** İlk açılışta bile görsel, ürünün kendi parçalarından oluşur; jenerik çizim yok.

## 2. Düzen sistemi

```
┌──────────────────────────── üst çubuk 40 px ─────────────────────────────┐
│ ●●●  [proje ▾]  dal         [ Ara, komut, ajana iş ver… ⌘K ]   📱 🔔 ⚙ │
├───────────── ray 248 px ─┬─────────────── tuval ──────────────────────────┤
│ + Yeni ajan        ⌘N   │ başlık çubuğu 40 px: ad · sayaçlar · düzen   │
│ Bekleyenler         2   ├──────────────────────┬───────────────────────┤
│ Ajanlar · İnceleme · Kod│ bölme (başlık 36 px)  │ bölme                 │
│ Projeler · İşler · Önizl.│ sohbet / kod / fark   │                       │
│ ── proje ──             │ yazma kutusu          │                       │
│ ● Ödeme akışı      ⌘1   ├──────────────────────┼───────────────────────┤
│ ◆ Test onarımı  izin    │ bölme                 │ bölme                 │
│ ✓ Erişilebilirlik       │                       │                       │
│ ── hesaplar, makineler ─│                       │                       │
└─────────────────────────┴──────────────────────┴───────────────────────┘
                         ⌃` ile alttan terminal çekmecesi
```

- **Izgara:** 6 bölmeye kadar kendiliğinden dizilir (1, 2, 2×2, 3×2). Bölme en az 360 px genişlikte; daha darsa bir sonraki düzene geçer.
- **Yığın:** bir büyük bölme + sağda canlı şeritler (her ajan için ad, durum, son adım). Çok ajan, tek dikkat.
- **Odak:** tek ajan; okuma genişliği en çok 760 px, sağda bağlam rafı (Plan · Dosyalar · Önizleme · Terminal).
- **4 px ızgarası.** Boşluklar 4, 8, 12, 16, 20, 24, 32, 40, 48.
- **Yükseklikler:** denetim 28 px (küçük 24, büyük 34), liste satırı 30 px, ray ajan satırı 44 px (iki satır), bölme başlığı 36 px.
- **Köşeler:** 4 rozet · 6 düğme ve alan · 8 kart · 12 bölme, panel, diyalog.
- **Dar bölmede gizlenme sırası:** önce dal adı, sonra hesap, sonra araç adı. Ajan adı ve durum hiç gizlenmez.
- **Pencere en küçük:** 960 × 600. Altında ray ikon şeridine (56 px) iner.
- **Web adaları kuralı (03-ui-stack'ten):** web görünümünün (önizleme tarayıcısı, ilk sürümde sohbetler) üstüne yerel bir şey çizilemez. Bu yüzden palet, menü ya da diyalog bir web adasının üstünde açılınca o ada son karesinin donuk görüntüsüyle yer değiştirir. Tasarımdaki bütün katmanlar buna göre: hiçbir kalıcı yerel öğe bir web adasının üstüne binmez.

## 3. Yazı ölçeği

Yazı tipi: sistemin kendi yazı tipi (macOS SF Pro, Windows Segoe UI Variable, Linux Noto/Ubuntu). Kod: SF Mono / Cascadia Code / JetBrains Mono, hangisi varsa. Dışarıdan yazı tipi indirilmez.

| Ad | Boyut / satır | Ağırlık | Nerede |
|---|---|---|---|
| `--t-micro` | 10,5 / 14 | 500–700 | rozet sayıları, kısayol tuşları |
| `--t-meta` | 11,5 / 16 | 400–600 | zaman, yol, ikincil bilgi, bölüm etiketi |
| `--t-ui` | **13 / 18** | 400–510 | arayüzün temeli: düğme, liste, menü |
| `--t-read` | 14 / 22 | 400 | okunacak metin: sohbet, açıklamalar |
| `--t-h3` | 15 / 20 | 600 | kart ve bölüm başlığı |
| `--t-h2` | 18 / 24 | 600 | sayfa başlığı |
| `--t-h1` | 26 / 32 | 600 | yalnız ilk açılış |
| `--t-code` | 12,5 / 20 | 400 | editör, terminal, fark |

Kurallar: büyük harf etiket yok (Türkçe İ/I sorunu ve uzunluk). Sayılar tablolarda eşit genişlikte (`tabular-nums`). Yazı ölçeği ayarı 12–18 px; düzen onunla büyür.

## 4. Renk değişkenleri

Tek kaynak `tokens.css`; GPUI tarafında aynı adlardan bir Rust tema yapısı üretilir. Ekranlar renk yazmaz, yalnız değişken kullanır.

| Değişken | Koyu | Açık | Anlamı |
|---|---|---|---|
| `--bg-0` … `--bg-4` | #0a0a0c → #25252b | #e9e7e2 → #ecebe6 | 0 kabuk · 1 tuval · 2 bölme · 3 yükseltilmiş · 4 denetim |
| `--tx-1` / `--tx-2` / `--tx-3` | #ededf1 / #a9a9b3 / #85858f | #1b1a1f / #4f4e57 / #66656f | ana / ikincil / üçüncül metin (hepsi ≥ 4,5:1) |
| `--ember` | #ff6a3d | #ff6a3d | **yalnız**: birincil eylem ve "seni bekliyor" |
| `--ember-ink` | #ff8a62 | #b63c0d | kor renkli metin |
| `--focus` | #7fb0ff | #2962c7 | odak halkası; hiçbir durum rengine benzemez |
| `--ok` | #3fd69a | #0e754e | bitti, eklendi, bağlı |
| `--err` | #ff5d73 | #c02b42 | hata, silindi, durdu |
| `--info` | #7fb0ff | #2962c7 | sırada, zamanlanmış |
| `--a1` … `--a8` | 8 ajan rengi | koyulaştırılmış 8 renk | her ajanın kimliği: avatar, bölme üst çizgisi, yazar şeridi |
| `--diff-add` / `--diff-del` | yeşil / kırmızı %11 | yeşil / kırmızı %8 | fark satırları |

Ölçülen kontrastlar (bölme zemininde): metin 1 15,6 · metin 2 7,8 · metin 3 5,0 · kor metin 7,9 · ajan renkleri 6,7–10,9 (koyu); açık temada her metin rengi en koyu zeminde bile ≥ 4,6. Ölçüm betiği: `/tmp/v3-design-tools/contrast.py`.

**v2'den en önemli renk farkı:** v2'de kor (#ff6a3d), "bekliyor" sarısı (#ffb547) ve hata kırmızısı (#ff6b6b) birbirine çok yakındı; üçü de "sıcak" ve ilk bakışta karışıyordu. v3'te bekliyor = kor (tek anlam: senin sıran), hata pembe-kırmızıya kaydı, çalışan ajan yeşil değil kendi rengini taşır, yeşil yalnız "bitti/eklendi".

## 5. Hareket

| Değişken | Süre | Ne için |
|---|---|---|
| `--d-hover` | 80 ms | üzerine gelme, basma |
| `--d-state` | 140 ms | durum değişimi, odak halkası |
| `--d-panel` | 200 ms | palet, bildirim, panel girişi |
| `--d-layout` | 240 ms | Izgara ↔ Yığın ↔ Odak geçişi |
| `--d-pulse` | 1600 ms | çalışan ajanın noktası (yalnız o) |

Kurallar:
- Yalnız konum ve saydamlık canlandırılır (GPU dostu). Metin boyutu, yazı akışı canlandırılmaz.
- Akan ajan metni parça parça "solarak" gelmez; satır olduğu gibi belirir, sonda bir imleç durur.
- Girişler `ease-out`, çıkışlar daha kısa. Hiçbir canlandırma girdiyi bekletmez (tuş → kare ≤ 10 ms bütçesi, plan 09).
- "Hareketi azalt" açıkken bütün süreler 0, nabız durur.

## 6. Klavye

Varsayılan tuş haritası VS Code düzenine yakın (plan kararı); Faustian'a özgü olanlar:

| Tuş | İş |
|---|---|
| ⌘K | komut paleti (ajan, komut, dosya, iş, ayar; `>` `@` `#` `!` önekleri) |
| ⌘N | yeni ajan (⌥3 ile aynı işi üç ajana ver) |
| ⌘I | Bekleyenler |
| ⌘1…⌘9 · ⌘0 | ajana git · Ajanlar |
| ⌥⌘1 / 2 / 3 | Izgara / Yığın / Odak |
| ⌘⇧↵ · ⌘\ · ⌘W | odak aç/kapat · böl · bölmeyi kapat |
| ⌘⇧R | İnceleme |
| ⌘L | koddaki seçimi ajana gönder |
| ⌘. | ajanı durdur |
| F6 | bölgeler arası: üst çubuk → ray → bölmeler → yazma kutusu |
| J / K · Y / A / N · S / R | kuyrukta ve incelemede: sonraki/önceki · kabul-izin / hep / ret · sor / cevap yaz |

Tek harfli tuşlar yalnız bir kart ya da liste odaktayken çalışır, metin alanında asla. Yeni bir izin kartı gelince odak çalınmaz.

## 7. Dil

- Türkçe metinler ortalama %20–35 uzun. Düğmeler sabit genişlikte değil; sığmazsa satır alta kayar, eylem adı "…" ile kesilmez.
- Kesme yalnız kullanıcı verisinde (yol, ad, dal) ve ortadan: `src/…/sepet.ts`.
- Ekler ve kesme işareti ICU mesaj biçimiyle: "Kişisel'e devret", "İş'ten yap".
- Yüzde, ondalık, tarih ve saat sistemin yerel ayarından: %62 ↔ 62%, 1,5 GB ↔ 1.5 GB.

## 8. Erişilebilirlik

- WCAG 2.2 AA: her metin ≥ 4,5:1, odak halkası ≥ 3:1, tıklama hedefi ≥ 24 × 24 px.
- Odak sırası ekranda nasıl okunuyorsa öyle: üst çubuk → ray → bölme başlığı → kart eylemleri → yazma kutusu (ekran 25).
- Ekran okuyucu akan metni satır satır okumaz; ajan bir adımı bitirince tek cümle duyurulur ("Ödeme akışı bitti. 2 dosya, 24 satır.").
- Yüksek kontrast kipi, hareketi azalt, yazı ölçeği.
- Not (plan 03, R3): GPUI'de ekran okuyucu desteği henüz kanıtlanmadı. Tasarım her yerel öğe için ad, rol ve durum metnini şimdiden tanımlıyor; P0 denemesi S2 bunu sınar.

## 9. v2'den neden daha iyi

| Konu | v2 | v3 | Neden daha iyi |
|---|---|---|---|
| Ajanları görmek | Ajanlar alanında **tek sohbet** ortada; ötekiler listede | Ray hep görünür + 6 bölmeye kadar yan yana | Birden çok ajanı aynı anda izlemek ürünün asıl işi |
| Bekleyen kararlar | Pano'da kartlar, sohbetin içinde kartlar, ayrı yerler | Tek kuyruk (⌘I), klavyeyle karara bağlama | Bir ajanın sessizce beklemesi en pahalı hata |
| Kod | VS Code çalışma alanı ayrı bir dünya; ajan izi süsleme ile | Yerel editörde satır başına yazar, canlı ajan imleci, parça parça kabul | Kod ve ajan aynı yerde; kimin neyi yazdığı hep belli |
| İnceleme | `vscode.diff` + ayrı inceleme sayfası | Bütün ajanların değişiklikleri tek akışta, parça başına Y/N/S, ajanın "neden"i yanında | Hızlı ve gerekçeli karar |
| Renk | Kor, bekliyor sarısı ve hata kırmızısı birbirine yakın; büyük harf etiketler | Kor tek anlamlı, ajan renkleri kimlik, mavi odak; büyük harf yok | Bir bakışta okunur; Türkçede doğru |
| Düzen | Pano / Ajanlar / Projeler / İşler alanları arasında gidip gelme | Tek tuval, her şey bölme; alanlar raydan bir tık | Bağlam kaybolmaz |
| Hız hissi | Web görünümleri, iframe'ler, eklenti sunucusu | GPU ile çizilen yerel pencere; web yalnız adalarda | Plan bütçeleri: açılış ≤ 300 ms, tuş → kare ≤ 10 ms |
| Klavye | Bazı kısayollar; çoğu iş fareyle | Her eylemin kısayolu üstünde yazılı, ipucu kipi, F6 bölgeleri | Çok ajanı fare olmadan yönetmek |
| Hesaplar | Pano'da yüzde | Her hesapta 5 saat ve hafta ölçeri, "bu hızla … dolar" tahmini, devretme kuralları | Sınır dolmadan önce haber |
| Açık tema ve dil | Açık tema VS Code temasından; TR uzunluğu denetlenmiyor | İki tema aynı değişkenlerden, ölçülmüş kontrast; TR/EN/sözde dil testi | Her iki temada ve dilde aynı kalite |

## 10. Ekranlar

| # | Ekran | Ne gösterir |
|---|---|---|
| 01 | İlk açılış | Dil, tema, yoğunluk; v2 bulunduysa taşıma önerisi |
| 02 | İçe aktarma | VS Code / Cursor / VSCodium / Windsurf / Faustian 2'den tema, tuş, ayar; kapsam raporu |
| 03 | Yan yana | Ana pencere, Izgara: 4 ajan, biri düzenliyor, biri izin istiyor, biri bitti |
| 04 | Yığın | Bir büyük ajan + sağda canlı şeritler |
| 05 | Odak | Tek ajan, plan, soru, bağlam rafı |
| 06 | Yeni ajan | ⌘N: görev, araç, hesap, çalışma yeri, izin kipi; aynı işi ×3 |
| 07 | Kod, canlı | Ajanın aynı dosyada canlı yazması, yazar şeritleri, yan sohbet |
| 08 | İnceleme | Parça başına kabul / ret / sor, ajanın gerekçesi |
| 09 | Bekleyenler | İzin, soru, ağ, dosya yazma; klavyeyle karar |
| 10 | Projeler | İş öğeleri, plan şeridi, bağımlılıklar, ajanlara dağıtma |
| 11 | İşler | Zamanlanmış işler, geçmiş çalışmalar, kurallar |
| 12 | Hesaplar | Kullanım sınırları, tahmin, devretme kuralları, maliyet |
| 13 | Önizleme · tarayıcı | Sayfa, öğe seçip ajana gönderme |
| 14 | Önizleme · telefon | iOS ve Android simülatör çerçeveleri |
| 15 | Terminal | Alt çekmece, ajanın terminali (salt okunur, devral), uzak makine |
| 16 | Komut paleti | ⌘K, gruplu sonuçlar, önizleme, ajana iş verme |
| 17 | Ayarlar | Görünüm: tema, yoğunluk, yazı, dil, hareket |
| 18 | Bildirimler | Bildirim merkezi, iki tost, işletim sistemi bildirimi |
| 19 | Eşleştirme | Telefon (QR + kod) ve bilgisayar (yerel ağ) eşleştirme, izinler |
| 20 | Durumlar | Boş, yükleniyor, hata durumları |
| 21 | Açık tema | 03'ün açık teması |
| 22 | Açık tema · inceleme | 08'in açık teması |
| 23 | Klavye | İpucu kipi, kısayollar, üç fare-siz akış |
| 24 | Türkçe / İngilizce | Aynı bileşenler iki dilde, uzunluk kuralları |
| 25 | Erişilebilirlik | Odak sırası, kontrast tablosu, renksiz okuma, ekran okuyucu |

## 11. Açık sorular (sahibe)

1. **Ajan renkleri kim seçer?** Öneri: Faustian sırayla verir, kullanıcı değiştirebilir; aynı proje içinde iki ajan aynı rengi almaz.
2. **Aynı işi üç ajana verme (×3) ilk sürümde olsun mu?** Öneri: evet, hub zaten çok oturumu taşıyor; karşılaştırma görünümü İnceleme'nin bir sekmesi.
3. **Çalışırken yazılan mesaj:** varsayılan "sıraya al" mı, "hemen araya gir" mi? Öneri: sıraya al, ⌘↵ araya girer.
4. **Pano kalksın mı?** Öneri: evet; yerini ray + Bekleyenler + Hesaplar alır. Günlük özet bir bildirim olarak kalabilir.
5. **Yüksek kontrast teması** ilk sürümde ayrı bir tema mı, yoksa iki temaya ek bir kip mi? Öneri: kip.
