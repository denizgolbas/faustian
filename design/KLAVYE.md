# Klavye haritası ve odak sırası

*k4asqg. Her eylemin bir kısayolu var; hepsi eylem kaydında durur (plan 03: tek eylem kaydı; kısayol, palet, adalar ve CLI aynı kaydı kullanır). Her kısayol yeniden eşlenebilir (m2d5mg). Ekranlardaki `aria-keyshortcuts` değerleri bu tabloyla aynıdır.*

## Yazım

- Tablolar macOS tuşlarıyla yazıldı. Windows ve Linux'ta: **⌘ → Ctrl**, **⌥ → Alt**, **⌃⌘ → Ctrl+Shift** (sayfa tuşları), ⌃ → Ctrl.
- Neden Ctrl+Alt değil: Türkçe Q klavyede sağ Alt (AltGr) = Ctrl+Alt'tır; AltGr+2…0 `£ # $ ½ { [ ] }` yazar. Ctrl+Alt+rakam bunları bozar.
- Neden ⌘⇧ harf ya da ⌘0 değil: Kod ekranının tabanı VS Code tuş haritası (plan 03, MIT). ⌘⇧E/F/G/D/X/H/P ve ⌘0 orada dolu. ⌘⇧3/4/5 macOS ekran görüntüsü.

## Katmanlar

1. **Taban:** VS Code tuş haritası (yalnız Kod'da ve editör/terminal odaktayken anlamlı olanlar).
2. **Faustian tuşları:** bu belge.
3. **Kullanıcı:** `keymap.json`; çakışma denetimi Ayarlar › Klavye'de (ekran 19, durum "klavye").

**Ayrılmış tuşlar** (web adası, editör ya da terminal odaktayken de uygulamanındır; plan 03): ⌘K, ⌘⇧P, ⌘N, ⌘I, ⌘L, ⌘1…9, ⌃⌘1…7, ⌘W, ⌘,, F6, ⇧F6, ⌘Q, ⌃\`.

**Tek harfli tuşlar** (Y, A, N, S, R, J, K, 1…9): yalnız bir kart ya da liste odaktayken çalışır; yazı alanında asla. Yeni izin kartı odağı çalmaz, ekran okuyucuya duyurulur.

**İpucu kipi:** ⌘ (Windows/Linux'ta Ctrl) 400 ms basılı tutulunca görünen her hedefin kısayolu üstünde belirir (ekran 04, durum "ipucu").

## Her yerde

| Tuş | Eylem |
|---|---|
| ⌘K | Komut paleti: ara, komut, ajana iş ver. Önekler: `>` eylem, `@` ajan, `#` dosya, `!` iş |
| ⌘⇧P | Komut paleti `>` kipinde (yalnız eylemler) |
| ⌘N | Yeni ajan |
| ⌘I | Bekleyenler |
| ⌘1 … ⌘9 | Sol listedeki 1.–9. sohbete git (sıra listedeki sıradır) |
| ⌃⌘1 | Pano |
| ⌃⌘2 | Ajanlar |
| ⌃⌘3 | Kod |
| ⌃⌘4 | İnceleme |
| ⌃⌘5 | Projeler |
| ⌃⌘6 | İşler |
| ⌃⌘7 | Önizleme |
| ⌘, | Ayarlar |
| ⌃\` | Terminal çekmecesi aç/kapat |
| ⌘⇧K | Sol listede sohbet ara |
| F6 / ⇧F6 | Sonraki / önceki bölge (aşağıda) |
| ⌘W | Odaktaki bölmeyi ya da sekmeyi kapat |
| ⌘. | Odaktaki ajanı durdur |
| Esc | Açık katmanı (palet, menü, diyalog) kapat; odak açanın üstüne döner |

## Ajanlar ve düzen

| Tuş | Eylem |
|---|---|
| ⌥⌘1 / ⌥⌘2 / ⌥⌘3 | Şablon: Izgara / Yığın / Odak |
| ⌘\\ | Odaktaki bölmeyi böl |
| ⌘⇧↵ | Odaktaki bölmeyi Odak'ta aç / geri dön |
| ⌘⌥ + ok | Odaktaki bölmeyi o yöne taşı (sürükle bırakın klavye karşılığı) |
| ⌃Tab / ⌃⇧Tab | Sekme grubunda sonraki / önceki sekme |
| ⌘⇧R | Çöken bölmeyi yeniden yükle |
| ⌘R | Hub'a şimdi yeniden bağlan (bağlantı yokken) |
| ↵ | Yazma kutusunda gönder (çalışırken sıraya girer) |
| ⌘↵ | Çalışan ajanın araya girmesini iste (sıraya almadan) |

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

Aynı tuş her ekranda aynı anlamı taşır: **⌘L = ajana ver** (seçim, adres, hata, ekran görüntüsü), **⌘R = yenile / yeniden dene**, **⌘↵ = birincil eylem** (devam, başlat, içe aktar, şimdi çalıştır), **Esc = kapat / vazgeç**.

| Ekran | Tuş | Eylem |
|---|---|---|
| 01 İlk açılış, 02 İçe aktarma | ⌘↵ · Esc · ⌘R | Devam et / içe aktar · vazgeç · yeniden dene (içe aktarmada dosyayı yeniden oku) |
| 03 Pano | Y · N · R · J/K (bekleyen satırı odaktayken) | Bir kez izin ver · reddet · cevapla · satırlar arası |
| 03 Pano | ⌘N · ⌘O · ⌘I | Ajana iş ver · proje aç (boş Pano) · "N tane daha" → Bekleyenler |
| 05 Odak | ⌘. · ⌘⇧↵ · 1/2 · ↵ · R · ⌘↵ | Durdur · Odak'tan çık · seçenek · seçimi gönder · kendi cevabını yaz · devam et (Yarım kaldı) |
| 06 Yeni ajan | ⌘↵ · Esc · @ · # | Başlat · kapat · dosya an · iş maddesi bağla (görev alanında) |
| 07 Kod (VS Code tabanı) | ⌘P · ⌘O · ⌘⇧F · ⌘\\ | Dosyaya git · klasör aç · dosyalarda ara · editörü böl |
| 07 Kod | ⌘L · ⌥⌘B · ⌥⌘D · ⌘⇧. | Seçimi ajana gönder · yan sohbeti aç/kapat · çakışmada disk/editör farkı · bu dosyadaki ajanı duraklat |
| 07 Kod, 08 İnceleme (parça odakta) | Y · N · S · ⇧Y · ⌥⇧Y · O · J/K · ⌘Z · ⌘⇧↵ | Kabul · ret · sor · dosyanın hepsini kabul · bu ajanın hepsini kabul · Kod'da aç · sonraki/önceki · kararı geri al · hepsini kabul |
| 08 İnceleme (uygulanamayan parça) | R · M | Ajandan yeniden uygulamasını iste · üç yönlü birleştir |
| 08 İnceleme (ret uyarısı) | ↵ · Esc | Yine de reddet · vazgeç |
| 09 Fark | F7 / ⇧F7 · ⌘⇧D | Sonraki / önceki parça (VS Code) · başka sürümle karşılaştır |
| 10 Bekleyenler (liste odakta) | J/K · Y · A · N · S · R · ↵ | Gez · bir kez · hep · ret · sor · cevap yaz · sohbeti aç |
| 10 Bekleyenler | ⌘⇧Y · ⌘R | Düşük riskli hepsine izin ver · hub'a yeniden bağlan |
| 11 Projeler, 12 İşler | ⌘⇧N · ⌘↵ | Yeni madde / yeni iş · başka ajana ver / şimdi çalıştır |
| 13 Hesaplar | ⌘R · ⌘↵ | Kullanımı yenile · (DeepSeek) anahtarı dene ve kaydet |
| 14 Önizleme · tarayıcı | ⌘[ / ⌘] · ⌘R · ⌘⇧C · ⌥⌘J · ⌘L · ⌘T | Geri / ileri · yenile · öğe seç · konsol · adresi ajana ver · yeni sekme |
| 15 Önizleme · telefon | ⌘← · ⌘⇧H · ⌘L · ⌥⌘L · ⌘R | Döndür · ana ekran · odaktaki cihazın görüntüsünü ajana ver · bütün cihazların görüntüsü · cihazları yenile |
| 16 Terminal | ⌃\` · ⌃⇧\` · ⌘\\ | Çekmece aç/kapat · yeni terminal · böl (VS Code) |
| 16 Terminal | ⌥⌘T · ⇧Esc · ⌘R · ⌘L | Ajan terminalini devral · çekmeceyi büyüt · yeniden çalıştır · hatayı ajana ver |
| 17 Komut paleti | ↑/↓ · ↵ · ⌘↵ · ⌥↵ · Tab · Esc | Gez · aç · iş olarak ver · bölmede aç · önizleme · kapat |
| 19 Ayarlar | ⌘F · Esc · ⌘B | Ayarlarda ara · aramayı temizle · rayı gizle/göster |

## VS Code tabanıyla çakışmalar ve çözüm

| Tuş | VS Code'da | Faustian'da | Çözüm |
|---|---|---|---|
| ⌘I | Satır içi sohbet / öneri | Bekleyenler | Faustian'ın (ayrılmış). Kod'da satır içi sohbet ⌃I (Ayarlar › Klavye'de çakışma şeridi) |
| ⌘L | Satırı seç | Ajana ver | Faustian'ın; satır seçimi ⌘⇧L'nin yanında Ayarlar'dan eşlenebilir |
| ⌘N | Yeni dosya | Yeni ajan | Faustian'ın; yeni dosya ⌥⌘N (VS Code'da da var) |
| ⌘1…9 | Editör grubuna odak | Sohbete git | Faustian'ın; editör grupları ⌃⌘← / → ile |
| ⌘K | Akor başlangıcı | Palet | Palet hemen açılır; palet boşken ikinci tuş bir VS Code ⌘K akorunu tamamlarsa palet kapanır, akor çalışır (plan 03) |
| ⌘B | Kenar çubuğu | Rayı gizle/göster | Aynı anlam |
| ⌘. | Hızlı düzeltme | Ajanı durdur | Kod'da editör odaktayken VS Code'unki; ajan durdurma bölme başlığından ya da ⌘⇧. |



## Bölgeler ve F6 sırası

Pencere dört bölgedir. F6 sırayla gezer, ⇧F6 geri:

1. **Üst çubuk** (`banner`): proje seçici → dal → komut alanı → telefon → bildirimler → ayarlar.
2. **Ray** (`navigation`, "Ray"): Yeni ajan → sohbet ara → sayfalar (Pano … Önizleme) → Takipte → proje grupları (her grupta sohbetler, Önemli önce) → hesap ölçerleri.
3. **Tuval** (`main`): düzen çubuğu → bölmeler soldan sağa, yukarıdan aşağı. Bölmenin içinde: başlık (ad, durum, eylemler) → içerik (kartlar, eylemleri) → yazma kutusu → yazma kutusunun seçicileri → gönder.
4. **Katman** (açıksa): palet, diyalog ya da menü. Açıkken odak içinde kalır (`aria-modal`); Esc ile kapanınca odak açan öğeye döner.

Ray sağdaysa F6 sırası ekrandaki gibi olur: üst çubuk → tuval → ray. Ray gizliyse atlanır.

**Tab sırası** her bölgenin içinde DOM sırasıdır; hiçbir ekranda pozitif `tabindex` yok. Ekran başına tam sıra, `denetim/ADLAR.md`'deki tablolardır (her etkileşimli öğe, rolü ve TR/EN adıyla, Tab sırasıyla). Liste ve kuyrukta ok tuşları öğeler arasında gezer (bir liste tek Tab durağıdır, "roving tabindex").

**Odak halkası:** 2 px `--focus`, 2 px boşluk; her zeminde ≥ 3:1 (belirteç denetimi, `non-text` çiftleri).

## Ekrana özgü odak notları

- **01 İlk açılış, 02 İçe aktarma:** adım listesi yalnız durum gösterir (Tab durağı değil) → ana içerik yukarıdan aşağı → alt çubuk (Vazgeç, Devam).
- **03 Pano:** olağan bölgeler; tuvalde: bekleyen satırlar (karar düğmeleri, sonra "sohbete git") → değişenler → çalışanlar → hesaplar → son 24 saat.
- **04 Ajanlar:** bölmeler soldan sağa, yukarıdan aşağı; sekme grubunda sekme listesi tek durak (oklarla gezilir), sonra "+".
- **05 Odak:** üst çubuk → ray → sohbet sütunu (başlık eylemleri, mesajlar, soru seçenekleri, yazma kutusu) → bağlam rafı. Raf dördüncü F6 bölgesidir (`data-region="4"`).
- **06 Yeni ajan:** arkadaki pencere `inert`. Başlık (proje, kapat) → görev → araç → hesap → model → efor → kip → çalıştığı yer → worktree → Vazgeç, Başlat. Hata varsa hata kutusu ilk.
- **07 Kod:** dosya ağacı (`role=tree`, seçili öğe tek durak) → editör sekmeleri → editör (tek textbox; parça çubuğunun düğmeleri DOM'da ondan sonra) → yan sohbet.
- **08 İnceleme:** sol liste (ajan → "hepsini kabul" → dosyalar) → parça akışı (her parça bir durak, eylemleri ardından) → tuş açıklaması (`aria-hidden`).
- **10 Bekleyenler:** kuyruk tek liste (gruplu `listbox`), bir Tab durağı; içinde J/K ve oklar. Sonra ayrıntı: sohbeti aç → Y/A/N → S/R.
- **11 Projeler:** ağaç → tablo (başlık düğmeleri) → ayrıntı (ölçütler → seçiciler → eylemler).
- **14 Önizleme · tarayıcı:** kullanıcının bölmesi (araç çubuğu, sonra sayfa) → ajanın bölmesi; ajanın tarayıcısı tek bir görüntü durağıdır (`role=img`).
- **16 Terminal:** çekmece dördüncü F6 bölgesi (tuvalden sonra). İçinde: sekmeler → çekmece eylemleri → terminaller (her biri textbox; ajan terminali `aria-readonly`).
- **17 Komut paleti:** odak diyalogda kapalı: giriş → önek çipleri → liste (`aria-activedescendant` ile; odak girişte kalır). Altındaki pencere `inert`. Uyarı ve durum satırları listenin üstünde, içinde değil.
- **18 Eşleştirme:** sol sütun (QR, yeni kod, ön hazırlık seçicisi) → cihaz listesi; her cihaz satırında yol seçici → menü → izin anahtarları.
- **19 Ayarlar:** ara → bölüm listesi → içerik satır satır; her satır ayar adıyla gruplanmış.

