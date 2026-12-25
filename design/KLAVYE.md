# Klavye haritası ve odak sırası

*k4asqg. Her eylemin bir kısayolu var; hepsi eylem kaydında durur (plan 03: tek eylem kaydı; kısayol, palet, adalar ve CLI aynı kaydı kullanır). Her kısayol yeniden eşlenebilir (m2d5mg). Ekranlardaki `aria-keyshortcuts` değerleri bu tabloyla aynıdır. v2 kısayolları (plan/17 AYR-04, SOH-21; madde 00fyzh) aynen korunur: ⌘J ve ⌘⇧J yeni sohbet, ⌥⌘J sohbet araması, ⌘K ve ⌘⇧P komut çubuğu.*

**Kural: bir tuşun tek anlamı vardır.** Aynı tuş her ekranda aynı işi yapar; ekrana özgü tuşlar başka bir ekranın tuşunu başka anlamda kullanmaz.

## Yazım ve Windows/Linux karşılıkları

Tablolar macOS tuşlarıyla yazıldı. Windows ve Linux'ta:

| macOS | Windows / Linux | Örnek |
|---|---|---|
| ⌘ | Ctrl | ⌘J → Ctrl+J, ⌘⇧J → Ctrl+Shift+J |
| ⌥ (tek başına, ⌘'siz) | Alt | ⌥↵ → Alt+Enter, ⌥Y → Alt+Y |
| ⇧ | Shift | her yerde |
| ⌃ (tek başına) | Ctrl | ⌃Tab → Ctrl+Tab, ⌃\` → Ctrl+\` |
| **⌥⌘ + tuş** | **Alt+Shift + tuş** | ⌥⌘1 → Alt+Shift+1, ⌥⌘J → Alt+Shift+J, ⌥⌘T → Alt+Shift+T |
| **⌃⌘ + rakam** | **Ctrl+Shift + rakam** | sayfa tuşları: ⌃⌘1 → Ctrl+Shift+1 |
| **⌃⌘ + ok** | **Ctrl+Alt+Shift + ok** | bölmeyi taşı (plan 03) |

⌃⌘ yalnız rakam ve oklarla kullanılır; ⌘⇧ + rakam hiçbir yerde kullanılmaz, bu yüzden Ctrl+Shift + rakam çakışmaz. ⌥⌘ + X ile ⌥⇧ + X aynı Windows tuşuna düşeceği için ⌥⇧ birleşimi kullanılmaz.

**Neden Ctrl+Alt hiç kullanılmıyor (oklar dışında):**
- Türkçe Q klavyede (ve Almanca, Fransızca, Lehçe… çoğu Avrupa düzeninde) sağ Alt, yani AltGr, Windows'ta Ctrl+Alt'tır. AltGr+2…0 `£ # $ ½ { [ ] }`, AltGr+Q `@`, AltGr+E `€`, AltGr+T `₺` yazar. Bir Ctrl+Alt kısayolu bu karakterleri yazmayı bozar.
- Linux masaüstleri Ctrl+Alt'ı kendine ayırır: Ctrl+Alt+T terminal açar, Ctrl+Alt+L ekranı kilitler, Ctrl+Alt+Del oturum menüsünü açar.
- Bu yüzden plan 03'ün `layout.set` için yazdığı Ctrl+Alt+1/2/3 yerine **Alt+Shift+1/2/3** kullanılır (planla fark; kaydı bu belgedir).

**Oklar istisnası:** ⌃⌘ + ok (bölmeyi taşı) plan 03'teki gibi Ctrl+Alt+Shift + ok olur. Okların AltGr karakteri yoktur. Bazı Linux masaüstleri (eski GNOME, Xfce) bu tuşla pencereyi çalışma alanına taşır; orada m2d5mg ile değiştirilir ve Ayarlar › Klavye çakışmayı gösterir.

**Neden ⌘⇧ harf ya da ⌘0 değil:** Kod ekranının tabanı VS Code tuş haritası (plan 03, MIT). ⌘⇧E/F/G/D/X/H/P ve ⌘0 orada dolu. ⌘⇧3/4/5 macOS ekran görüntüsü.

## Katmanlar

1. **Taban:** VS Code tuş haritası (yalnız Kod'da ve editör/terminal odaktayken anlamlı olanlar).
2. **Faustian tuşları:** bu belge.
3. **Kullanıcı:** `keymap.json`; çakışma denetimi Ayarlar › Klavye'de (ekran 19, durum "klavye").

**Ayrılmış tuşlar** (web adası, editör ya da terminal odaktayken de uygulamanındır; plan 03): ⌘K, ⌘⇧P, ⌘N, ⌘J, ⌘⇧J, ⌥⌘J, ⌘I, ⌘L, ⌘1…9, ⌃⌘1…7, ⌥⌘1…3, ⌘W, ⌘\\, ⌘⇧↵, ⌘., ⌘,, F6, ⇧F6, ⌘Q, ⌃\`.

**Tek harfli tuşlar** (Y, A, N, S, R, J, K, O, M, 1…9): yalnız bir kart ya da liste odaktayken çalışır; yazı alanında asla. Yeni izin kartı odağı çalmaz, ekran okuyucuya duyurulur.

**İpucu kipi:** ⌘ (Windows/Linux'ta Ctrl) 400 ms basılı tutulunca görünen her hedefin kısayolu üstünde belirir (ekran 04, durum "ipucu").

## Her yerde

| Tuş | Eylem |
|---|---|
| ⌘K | Komut paleti: ara, komut, ajana iş ver. Önekler: `>` eylem, `@` ajan, `#` dosya, `!` iş |
| ⌘⇧P | Komut çubuğu: palet `>` kipinde (yalnız eylemler) |
| ⌘N | Yeni ajan (diyalog: araç, hesap, model, worktree seçilir) |
| ⌘J | Yeni sohbet: bu projede, varsayılanlarla, odaktaki bölmenin sekme grubunda; yazma kutusuna odak (v2) |
| ⌘⇧J | Yeni sohbet, yeni bölmede: odaktaki bölmenin yanına böler (v2) |
| ⌥⌘J | Sohbetlerde ara (raydaki ara; v2 hızlı sohbet araması) |
| ⌘I | Bekleyenler |
| ⌥⌘U | Bildirim merkezi aç/kapat (üst çubuktaki zil) |
| ⌘1 … ⌘9 | Sol listedeki 1.–9. sohbete git (sıra listedeki sıradır) |
| ⌃⌘1 … ⌃⌘7 | Sayfalar: Pano · Ajanlar · Kod · İnceleme · Projeler · İşler · Önizleme |
| ⌘, | Ayarlar |
| ⌘O | Proje aç |
| ⌘⇧N | Yeni pencere (plan 03 `window.new`) |
| ⌃\` | Terminal çekmecesi aç/kapat |
| F6 / ⇧F6 | Sonraki / önceki bölge (aşağıda) |
| ⌘W | Odaktaki bölmeyi ya da sekmeyi kapat |
| ⌘. | Odaktaki ajanı durdur |
| Esc | Açık katmanı (palet, menü, diyalog, bildirim merkezi) kapat; odak açanın üstüne döner |

## Ajanlar ve düzen

| Tuş | Eylem |
|---|---|
| ⌥⌘1 / ⌥⌘2 / ⌥⌘3 | Şablon: Izgara / Yığın / Odak |
| ⌥⌘→ / ⌥⌘← | Sonraki / önceki bölmeye odak (plan 03 `pane.focusNext/Prev`) |
| ⌃⌘ + ok | Odaktaki bölmeyi o yöne taşı (sürükle bırakın klavye karşılığı; plan 03 `pane.move`) |
| ⌘\\ | Odaktaki bölmeyi böl |
| ⌘⇧↵ | Odaktaki bölmeyi Odak'ta aç / Odak'tan geri dön (yalnız bu anlam) |
| ⌃Tab / ⌃⇧Tab | Sekme grubunda sonraki / önceki sekme |
| ⌘⇧R | Çöken bölmeyi yeniden yükle |
| ⌘R | Yenile / yeniden dene (bağlantı yokken: hub'a şimdi yeniden bağlan) |
| ↵ | Yazma kutusunda gönder (çalışırken sıraya girer) |
| ⌘↵ | Birincil eylem; yazma kutusunda: çalışan ajanın araya girmesini iste (sıraya almadan) |

## Kartlar ve kuyruk (Bekleyenler, sohbetteki kartlar, İnceleme)

| Tuş | Eylem |
|---|---|
| J / K | Sonraki / önceki kart ya da parça |
| Y | Kabul et / bir kez izin ver |
| A | Hep izin ver (bu komut, bu dosya, bu alan adı) |
| N | Reddet |
| S | Ajana sor (gerekçe iste) |
| R | Cevap yaz (yazma kutusuna odak) |
| 1 … 9 | Sorunun 1.–9. seçeneği |

## Ekrana özgü tuşlar

Aynı tuş her ekranda aynı anlamı taşır: **⌘L = ajana ver** (seçim, adres, hata, ekran görüntüsü), **⌘R = yenile / yeniden dene**, **⌘↵ = birincil eylem** (devam, başlat, içe aktar, şimdi çalıştır, dene ve kaydet), **⌥⌘N = bu listede yeni öğe**, **Esc = kapat / vazgeç**.

| Ekran | Tuş | Eylem |
|---|---|---|
| 01 İlk açılış, 02 İçe aktarma | ⌘↵ · Esc · ⌘R | Devam et / içe aktar · vazgeç · yeniden dene (içe aktarmada dosyayı yeniden oku) |
| 03 Pano | Y · N · R · J/K (bekleyen satırı odaktayken) | Bir kez izin ver · reddet · cevapla · satırlar arası |
| 03 Pano | ⌘N · ⌘O · ⌘I | Ajana iş ver · proje aç (boş Pano) · "N tane daha" → Bekleyenler |
| 05 Odak | ⌘. · ⌘⇧↵ · 1/2 · ↵ · R · ⌘↵ | Durdur · Odak'tan çık · seçenek · seçimi gönder · kendi cevabını yaz · devam et (Yarım kaldı) |
| 06 Yeni ajan | ⌘↵ · Esc · @ · # | Başlat · kapat · dosya an · iş maddesi bağla (görev alanında) |
| 07 Kod (VS Code tabanı) | ⌘P · ⌘⇧F · ⌘\\ · ⌃⌥⌘N | Dosyaya git · dosyalarda ara · editörü böl · yeni dosya (VS Code) |
| 07 Kod | ⌘L · ⌥⌘B · ⌥⌘D · ⌘⇧. | Seçimi ajana gönder · yan sohbeti aç/kapat · çakışmada disk/editör farkı · bu dosyadaki ajanı duraklat |
| 07 Kod, 08 İnceleme (parça odakta) | Y · N · S · ⇧Y · ⌥Y · O · J/K · ⌘Z | Kabul · ret · sor · dosyanın hepsini kabul · bu ajanın hepsini kabul · Kod'da aç · sonraki/önceki · kararı geri al |
| 08 İnceleme | ⌥⌘Y | Hepsini kabul et (onay sorar) |
| 08 İnceleme (uygulanamayan parça) | R · M | Ajandan yeniden uygulamasını iste · üç yönlü birleştir |
| 08 İnceleme (ret uyarısı) | ↵ · Esc | Yine de reddet · vazgeç |
| 09 Fark | F7 / ⇧F7 · ⌘⇧D | Sonraki / önceki parça (VS Code) · başka sürümle karşılaştır |
| 10 Bekleyenler (liste odakta) | J/K · Y · A · N · S · R · ↵ | Gez · bir kez · hep · ret · sor · cevap yaz · sohbeti aç |
| 10 Bekleyenler | ⌘⇧Y · ⌘R | Düşük riskli hepsine izin ver · hub'a yeniden bağlan |
| 11 Projeler, 12 İşler | ⌥⌘N · ⌘↵ | Yeni madde / yeni iş (bu listede yeni öğe) · başka ajana ver / şimdi çalıştır |
| 13 Hesaplar | ⌘R · ⌘↵ | Kullanımı yenile · (DeepSeek) anahtarı dene ve kaydet |
| 14 Önizleme · tarayıcı | ⌘[ / ⌘] · ⌘R · ⌘⇧C · ⌥⌘I · ⌘L · ⌘T | Geri / ileri · yenile · öğe seç · konsol · adresi ajana ver · yeni sekme |
| 15 Önizleme · telefon | ⌘← · ⌘⇧H · ⌘L · ⌥⌘L · ⌘R | Döndür · ana ekran · odaktaki cihazın görüntüsünü ajana ver · bütün cihazların görüntüsü · cihazları yenile |
| 16 Terminal | ⌃\` · ⌃⇧\` · ⌘\\ | Çekmece aç/kapat · yeni terminal · böl (VS Code) |
| 16 Terminal | ⌥⌘T · ⇧Esc · ⌘R · ⌘L | Ajan terminalini devral · çekmeceyi büyüt · yeniden çalıştır · hatayı ajana ver |
| 17 Komut paleti | ↑/↓ · ↵ · ⌘↵ · ⌥↵ · Tab · Esc | Gez · aç · iş olarak ver · bölmede aç · önizleme · kapat |
| 19 Ayarlar | ⌘F · Esc · ⌘B | Ayarlarda ara · aramayı temizle · rayı gizle/göster |
| 20 Bildirim merkezi | ⌥⌘U · Y · N · R · ⌘L · ⌘R · Esc | Aç/kapat · bir kez izin ver · reddet · cevap yaz · ajana ver · yeniden gönder · kapat (odak zile döner) |

Paletteki kullanıcı görevleri ("Testleri çalıştır" gibi) varsayılan tuş almaz; kullanıcı `keymap.json` ile verir (VS Code'da ⌘⇧T "kapatılan editörü aç"tır, ona dokunulmaz).

## VS Code tabanıyla çakışmalar ve çözüm

| Tuş | VS Code'da | Faustian'da | Çözüm |
|---|---|---|---|
| ⌘I | Satır içi sohbet / öneri | Bekleyenler | Faustian'ın (ayrılmış). Kod'da satır içi sohbet ⌃I (Ayarlar › Klavye'de çakışma şeridi) |
| ⌘L | Satırı seç | Ajana ver | Faustian'ın; satır seçimi Ayarlar'dan eşlenebilir |
| ⌘N | Yeni dosya | Yeni ajan | Faustian'ın; yeni dosya ⌃⌥⌘N (VS Code'un "New File…") |
| ⌘J | Paneli aç/kapat | Yeni sohbet (v2) | Faustian'ın (ayrılmış); alt panelin karşılığı terminal çekmecesi ⌃\` |
| ⌘⇧J | Arama ayrıntıları | Yeni sohbet, yeni bölmede (v2) | Faustian'ın |
| ⌥⌘J | — | Sohbetlerde ara (v2) | Çakışma yok |
| ⌘⇧K | Satırı sil | — | VS Code'un kalır (önceki sürümde sohbet aramasıydı; v2 tuşu ⌥⌘J'ye geçti) |
| ⌘1…9 | Editör grubuna odak | Sohbete git | Faustian'ın; editör grupları ⌥⌘→ / ← ile |
| ⌥⌘→ / ← | Sonraki / önceki editör sekmesi | Sonraki / önceki bölme | Faustian'ın (plan 03); editör sekmeleri ⌃Tab / ⌃⇧Tab ile |
| ⌃⌘ + ok | Editörü yandaki gruba taşı | Bölmeyi taşı | Aynı anlam |
| ⌘K | Akor başlangıcı | Palet | Palet hemen açılır; palet boşken ikinci tuş bir VS Code ⌘K akorunu tamamlarsa palet kapanır, akor çalışır (plan 03) |
| ⌘⇧N | Yeni pencere | Yeni pencere | Aynı anlam |
| ⌥⌘I | Geliştirici araçları | Önizleme'de konsol | Aynı anlam (sayfanın geliştirici konsolu) |
| ⌘B | Kenar çubuğu | Rayı gizle/göster | Aynı anlam |
| ⌘. | Hızlı düzeltme | Ajanı durdur | Kod'da editör odaktayken VS Code'unki; ajan durdurma bölme başlığından ya da ⌘⇧. |

## Bölgeler ve F6 sırası

Pencere en çok dört bölgedir. F6 sırayla gezer, ⇧F6 geri. **F6 sırası DOM sırasıdır ve ekrandaki okuma sırasıyla aynıdır** (yukarıdan aşağı, soldan sağa); `check.mjs` her sayfada bunu denetler.

1. **Üst çubuk** (`banner`): proje seçici → dal → komut alanı → telefon → bildirimler → ayarlar.
2. **Ray** (`navigation`, "Ray"): Yeni ajan → sohbet ara → sayfalar (Pano … Önizleme) → Takipte → proje grupları (her grupta sohbetler, Önemli önce) → hesap ölçerleri.
3. **Tuval** (`main`): düzen çubuğu → bölmeler soldan sağa, yukarıdan aşağı. Bölmenin içinde: başlık (ad, durum, eylemler) → içerik (kartlar, eylemleri) → yazma kutusu → yazma kutusunun seçicileri → gönder.
4. **Yan bölge** (varsa): Odak'ta bağlam rafı, terminal çekmecesi (`data-region="4"`).

**Ray sağdaysa** DOM'da da tuvalden sonra gelir: F6 ve Tab sırası üst çubuk → tuval → ray. Ray gizliyse yoktur.

**Katmanlar bölge değildir:** palet, diyalog, menü ve bildirim merkezi açıkken odak içlerinde kalır (`aria-modal`), arkadaki pencere `inert`tir (odak almaz, ekran okuyucuya görünmez; adalar donuk görüntüdür). Esc ile kapanınca odak açan öğeye döner. Bir seçicinin açılır listesi seçiciye `aria-controls` ile bağlıdır ve kipin parçası sayılır.

**Tab sırası** her bölgenin içinde DOM sırasıdır; hiçbir ekranda pozitif `tabindex` yok. Ekran başına tam sıra, `denetim/ADLAR.md`'deki tablolardır (her etkileşimli öğe, rolü ve TR/EN adıyla, Tab sırasıyla).

**Bileşik denetimler tek Tab durağıdır** (roving tabindex): sekme listesi, bölümlü seçici (radyo grubu), liste, ağaç ve menüde yalnız seçili öğe (yoksa ilki) Tab ile gelinir; içinde oklarla gezilir.

**Odak halkası:** 2 px `--focus`, 2 px boşluk; kabını dolduran ya da kesen bir kabın içindeki öğelerde (sekme, editör, ağaç öğesi, liste satırı) içeride çizilir. Her zeminde ≥ 3:1: belirteç denetimi (`non-text` çiftleri) ve `check.mjs`'in ekran görüntüsünden ölçtüğü gerçek halka.

**Denetlenenler** (`check.mjs`; kural ihlali CI'ı kırmızı yapar, `selftest.mjs` her kuralın gerçekten kırmızı verdiğini sınar): pozitif tabindex yok; kip açıkken arkası inert; bileşik denetimde tek Tab durağı; F6 bölgeleri DOM'da ekrandaki sırayla; her etkileşimli öğenin adı var; türü başına bir denetimde odak halkası görünür ve ≥ 3:1.

## Ekrana özgü odak notları

- **01 İlk açılış, 02 İçe aktarma:** adım listesi yalnız durum gösterir (Tab durağı değil) → ana içerik yukarıdan aşağı → alt çubuk (Vazgeç, Devam).
- **03 Pano:** olağan bölgeler; tuvalde: bekleyen satırlar (karar düğmeleri, sonra "sohbete git") → değişenler → çalışanlar → hesaplar → son 24 saat.
- **04 Ajanlar:** bölmeler soldan sağa, yukarıdan aşağı; sekme grubunda sekme listesi tek durak (oklarla gezilir), sonra "+".
- **05 Odak:** üst çubuk → ray → sohbet sütunu (başlık eylemleri, mesajlar, soru seçenekleri — tek durak, oklarla —, yazma kutusu) → bağlam rafı (dördüncü bölge).
- **06 Yeni ajan:** arkadaki pencere `inert`. Başlık (proje, kapat) → görev → araç → hesap → model → efor → kip → çalıştığı yer → worktree (tek durak) → Vazgeç, Başlat. Hata varsa hata kutusu ilk. Hesap listesi açıkken: arama → liste (seçiciye bağlı).
- **07 Kod:** dosya ağacı (`role=tree`, seçili öğe tek durak) → editör sekmeleri (tek durak) → editör (tek textbox; parça çubuğunun düğmeleri DOM'da ondan sonra) → yan sohbet.
- **08 İnceleme:** sol liste (ajan → "hepsini kabul" → dosyalar) → parça akışı (her parça bir durak, eylemleri ardından) → tuş açıklaması (`aria-hidden`).
- **10 Bekleyenler:** kuyruk tek liste (gruplu `listbox`), bir Tab durağı; içinde J/K ve oklar. Sonra ayrıntı: sohbeti aç → Y/A/N → S/R.
- **11 Projeler:** ağaç → tablo (başlık düğmeleri) → ayrıntı (ölçütler → seçiciler → eylemler).
- **13 Hesaplar:** kartlar soldan sağa; DeepSeek ekleme diyaloğu açıkken arkası `inert`, odak diyalogda.
- **14 Önizleme · tarayıcı:** kullanıcının bölmesi (araç çubuğu, sonra sayfa) → ajanın bölmesi (başlık eylemleri). Ajanın tarayıcısı ajanın gördüğünün görüntüsüdür (`role=img`, adı ne gösterdiğini söyler) ve Tab durağı değildir; ajana ver, devral gibi eylemler bölme başlığındadır.
- **16 Terminal:** çekmece dördüncü bölge (tuvalden sonra). İçinde: sekmeler (tek durak) → çekmece eylemleri → terminaller (her biri textbox; ajan terminali `aria-readonly`).
- **17 Komut paleti:** odak diyalogda kapalı: giriş → önek çipleri → liste (`aria-activedescendant` ile; odak girişte kalır). Altındaki pencere `inert`. Uyarı ve durum satırları listenin üstünde, içinde değil.
- **18 Eşleştirme:** sol sütun (QR, yeni kod, ön hazırlık seçicisi) → cihaz listesi; her cihaz satırında yol seçici → menü → izin anahtarları.
- **19 Ayarlar:** ara → bölüm listesi (geçerli bölüm `aria-current`) → içerik satır satır; her satır ayar adıyla gruplanmış.
- **20 Bildirim merkezi:** zil (⌥⌘U) açar; arkası `inert`. Başlık (kapat) → dikkat durumu seçicisi (tek durak) → süzgeçler (tek durak) → liste (her bildirim, eylemleri ardından). Esc odağı zile döndürür. Panel kapalıyken gelen kısa duyuru üst çubukta durum satırıdır (`role=status`), odağı çalmaz.
