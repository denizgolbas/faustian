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

**Ayrılmış tuşlar** (web adası, editör ya da terminal odaktayken de uygulamanındır; plan 03): ⌘K, ⌘⇧P, ⌘N, ⌘I, ⌘1…9, ⌃⌘1…7, ⌘W, ⌘,, F6, ⇧F6, ⌘Q, ⌃\`.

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

<!-- EKRAN-TUSLARI -->

## Bölgeler ve F6 sırası

Pencere dört bölgedir. F6 sırayla gezer, ⇧F6 geri:

1. **Üst çubuk** (`banner`): proje seçici → dal → komut alanı → telefon → bildirimler → ayarlar.
2. **Ray** (`navigation`, "Ray"): Yeni ajan → sohbet ara → sayfalar (Pano … Önizleme) → Takipte → proje grupları (her grupta sohbetler, Önemli önce) → hesap ölçerleri.
3. **Tuval** (`main`): düzen çubuğu → bölmeler soldan sağa, yukarıdan aşağı. Bölmenin içinde: başlık (ad, durum, eylemler) → içerik (kartlar, eylemleri) → yazma kutusu → yazma kutusunun seçicileri → gönder.
4. **Katman** (açıksa): palet, diyalog ya da menü. Açıkken odak içinde kalır (`aria-modal`); Esc ile kapanınca odak açan öğeye döner.

Ray sağdaysa F6 sırası ekrandaki gibi olur: üst çubuk → tuval → ray. Ray gizliyse atlanır.

**Tab sırası** her bölgenin içinde DOM sırasıdır; hiçbir ekranda pozitif `tabindex` yok. Ekran başına tam sıra, `denetim/ADLAR.md`'deki tablolardır (her etkileşimli öğe, rolü ve TR/EN adıyla, Tab sırasıyla). Liste ve kuyrukta ok tuşları öğeler arasında gezer (bir liste tek Tab durağıdır, "roving tabindex").

**Odak halkası:** 2 px `--focus`, 2 px boşluk; her zeminde ≥ 3:1 (belirteç denetimi, `non-text` çiftleri).

<!-- EKRAN-ODAK -->
