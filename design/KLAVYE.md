# Klavye haritası ve odak sırası

*k4asqg. Her eylemin bir kısayolu var; hepsi eylem kaydında durur (plan 03: tek eylem kaydı; kısayol, palet, adalar ve CLI aynı kaydı kullanır). Her kısayol yeniden eşlenebilir (m2d5mg). Ekranlardaki `aria-keyshortcuts` değerleri bu tabloyla aynıdır. v2 kısayolları (plan/17 AYR-04, SOH-21; madde 00fyzh) Kod'daki dört fark dışında korunur: ⌘J ve ⌘⇧J aynı yeni sohbet komutu, ⌥⌘J sohbet araması (Windows/Linux'ta v2'deki gibi Ctrl+Alt+J), ⌘K komut paleti, ⌘⇧P komut çubuğu. **v2'den dört fark** ("Plandan ayrılanlar" satır 10, 17, 18, 19): Kod'da ⌘J (v2: VS Code'un panel tuşu), ⌘⇧P (v2: VS Code'un listesi) ve editör ya da terminal odaktayken ⌘K (v2: VS Code'un akor başlangıcı) da uygulamanındır; v2'nin F1'inin (Kod dışında komut çubuğu) karşılığı yoktur. Plan dosyalarından ayrılan her yer en sondaki "Plandan ayrılanlar" tablosundadır; o tablodaki hiçbir şey karar değildir.*

**Kural: bir tuşun tek anlamı vardır.** Aynı tuş her ekranda aynı işi yapar; ekrana özgü tuşlar başka bir ekranın tuşunu başka anlamda kullanmaz.

## Yazım ve Windows/Linux karşılıkları

Tablolar macOS tuşlarıyla yazıldı. Windows ve Linux'ta:

| macOS | Windows / Linux | Örnek |
|---|---|---|
| ⌘ | Ctrl | ⌘J → Ctrl+J, ⌘⇧J → Ctrl+Shift+J, ⌘K D → Ctrl+K D |
| ⌥ (tek başına, ⌘'siz) | Alt | ⌥↵ → Alt+Enter, ⌥Y → Alt+Y |
| ⇧ | Shift | her yerde |
| ⌃ (tek başına) | Ctrl | ⌃Tab → Ctrl+Tab, ⌃\` → Ctrl+\`; yalnız ⌘ + aynı tuş hiçbir yerde kullanılmıyorsa |
| **⌥⌘ + tuş** | **Alt+Shift + tuş** | ⌥⌘1 → Alt+Shift+1, ⌥⌘T → Alt+Shift+T, ⌥⌘U → Alt+Shift+U |
| ⌥⌘J (tek istisna) | **Ctrl+Alt+J** | v2'nin Windows/Linux tuşu (plan/17 AYR-04, SOH-21; 00fyzh) |
| **⌃⌘ + rakam** | **Ctrl+Shift + rakam** | sayfa tuşları: ⌃⌘1 → Ctrl+Shift+1 |
| **⌃⌘ + ok** | **Ctrl+Alt+Shift + ok** | bölmeyi taşı (plan 03) |

⌃⌘ yalnız rakam ve oklarla kullanılır; ⌘⇧ + rakam hiçbir yerde kullanılmaz, bu yüzden Ctrl+Shift + rakam çakışmaz. ⌥⌘ + X ile ⌥⇧ + X aynı Windows tuşuna düşeceği için ⌥⇧ birleşimi kullanılmaz. Tek başına ⌃ de Ctrl'e düştüğü için ⌃ + X yalnız ⌘ + X boşsa kullanılır (⌃Tab, ⌃\`); bu belgede başka ⌃ + harf yoktur. VS Code'un ⌃⌥⌘ tuşları (yeni dosya ⌃⌥⌘N) VS Code'daki Windows/Linux karşılıklarıyla kalır (Ctrl+Alt+Windows+N).

**Neden Ctrl+Alt hiç kullanılmıyor (oklar dışında):**
- Türkçe Q klavyede (ve Almanca, Fransızca, Lehçe… çoğu Avrupa düzeninde) sağ Alt, yani AltGr, Windows'ta Ctrl+Alt'tır. AltGr+2…0 `£ # $ ½ { [ ] }`, AltGr+Q `@`, AltGr+E `€`, AltGr+T `₺` yazar. Bir Ctrl+Alt kısayolu bu karakterleri yazmayı bozar.
- Linux masaüstleri Ctrl+Alt'ı kendine ayırır: Ctrl+Alt+T terminal açar, Ctrl+Alt+L ekranı kilitler, Ctrl+Alt+Del oturum menüsünü açar.
- Bu yüzden plan 03'ün `layout.set` için yazdığı Ctrl+Alt+1/2/3 yerine **Alt+Shift+1/2/3** önerilir (planla fark, sahibin onayına: "Plandan ayrılanlar" satır 1, bedeliyle birlikte).
- Tek istisna v2'den gelen sohbet araması Ctrl+Alt+J'dir: v2 kullanıcıları onu bilir ve plan/17 "her v2 özelliği çalışır" der. Bir düzende AltGr+J karakter yazıyorsa Ayarlar › Klavye bunu çakışma olarak gösterir; tuş m2d5mg ile değiştirilir.

**Oklar istisnası:** ⌃⌘ + ok (bölmeyi taşı) plan 03'teki gibi Ctrl+Alt+Shift + ok olur. Okların AltGr karakteri yoktur. GNOME (bugünkü sürümler de, dört okta varsayılan olarak) ve Xfce bu tuşla pencereyi başka çalışma alanına taşır; masaüstü tuşu önce yakaladığı için orada bölme taşıma bu tuşla çalışmaz. Ayarlar › Klavye bunu çakışma olarak gösterir, tuş m2d5mg ile değiştirilir; sürükle bırak ve palet ("Bölmeyi taşı") her zaman çalışır. Windows'ta aynı tuş VS Code'da sütun seçimidir (aşağıdaki Windows/Linux tablosu).

**Neden ⌘⇧ harf ya da ⌘0 değil:** Kod ekranının tabanı VS Code tuş haritası (plan 03, MIT). ⌘⇧E/F/G/D/X/H/P ve ⌘0 orada dolu. ⌘⇧3/4/5 macOS ekran görüntüsü. Ekrana özgü ⌘⇧ tuşları (Fark'ta ⌘⇧D, Önizleme'de ⌘⇧C ve ⌘⇧H) yalnız o ekranda çalışır; Kod'un editörü odaktayken VS Code'unkiler geçerlidir.

## Katmanlar

1. **Taban:** VS Code tuş haritası (yalnız Kod'da ve editör/terminal odaktayken anlamlı olanlar).
2. **Faustian tuşları:** bu belge.
3. **Kullanıcı:** `keymap.json`; çakışma denetimi Ayarlar › Klavye'de (ekran 19, durum "klavye").

**Ayrılmış tuşlar** (web adası, editör ya da terminal odaktayken de uygulamanındır; plan 03 yalnız ada odağını sayar, genişletme "Plandan ayrılanlar" satır 6): ⌘K, ⌘⇧P, ⌘N, ⌘J, ⌘⇧J, ⌥⌘J, ⌘I, ⌘L, ⌘1…9, ⌃⌘1…7, ⌥⌘1…3, ⌘W, ⌘\\, ⌘⇧↵, ⌘., ⌘,, F6, ⇧F6, ⌘Q, ⌃\`. **Bu listedeki bir tuş Kod'da editör ya da terminal odaktayken de uygulamanındır; tek istisnası aşağıdaki "Terminal odaktayken" kuralıdır.** VS Code'un aynı tuştaki komutu "çakışmalar" tablosunda yazan yere taşınır.

**Terminal odaktayken (Windows/Linux).** Terminalde çalışan program Ctrl + harfi okur: Ctrl+I Tab'dır, Ctrl+J yeni satır, Ctrl+W sözcük siler, Ctrl+L ekranı temizler, Ctrl+\\ programı durdurur. Bu yüzden terminal odaktayken Ctrl+I, Ctrl+J, Ctrl+K, Ctrl+L, Ctrl+N, Ctrl+Q, Ctrl+W ve Ctrl+\\ programındır; uygulamanın aynı eylemleri orada Shift eklenince çalışır: Ctrl+Shift+K palet, **Ctrl+Shift+N yeni ajan**, Ctrl+Shift+J yeni sohbet, Ctrl+Shift+I Bekleyenler, Ctrl+Shift+L ajana ver, Ctrl+Shift+W bölmeyi kapat, Ctrl+Shift+Q çık, Ctrl+Shift+\\ böl. Terminaldeyken yeni pencere menüden açılır (Ctrl+Shift+N orada yeni ajandır). Listedeki öteki ayrılmış tuşlar (Ctrl+Shift+P, Ctrl+1…9, Ctrl+Shift+1…7, Alt+Shift + rakam/ok, Ctrl+., Ctrl+,, F6, ⇧F6, Ctrl+\`) terminalde de uygulamanındır. macOS'ta değişen yoktur: ⌘ uygulamanın, ⌃ programındır. Uygulamada `faustian-app/src/focus.rs` `TERM_KEYS`.

**Tek harfli tuşlar** (Y, A, N, S, R, J, K, O, M, T, 1…9): yalnız bir kart ya da liste odaktayken çalışır; yazı alanında asla. Yeni izin kartı odağı çalmaz, ekran okuyucuya duyurulur.

**İpucu kipi:** ⌘ (Windows/Linux'ta Ctrl) 400 ms basılı tutulunca görünen her hedefin kısayolu üstünde belirir (ekran 04, durum "ipucu" ve "ipucuYan"; rozet `.kbd.hint`). Başka bir tuş, bırakmak, fare tıklaması, kaydırma ya da pencerenin odağı kaybetmesi kipi kapatır. Windows/Linux'ta Ctrl+Alt (AltGr) kipi açmaz. Bölmeye sığmayan rozet çizilmez; bir bölmede rozetler birbirine değerse yalnız bölmenin kendi rozeti kalır. Süreyi uygulama tutar (sayfanın zamanlayıcısı gizli pencerede uyur).

## Her yerde

| Tuş | Eylem |
|---|---|
| ⌘K | Komut paleti: ara, komut, ajana iş ver. Önekler: `>` eylem, `@` ajan, `#` dosya, `!` iş |
| ⌘⇧P | Komut çubuğu: palet `>` kipinde (yalnız eylemler) |
| ⌘N | Yeni ajan (diyalog: araç, hesap, model, worktree seçilir) |
| ⌘J | Yeni sohbet: bu projede, varsayılanlarla, odaktaki bölmenin sekme grubunda; yazma kutusuna odak (v2) |
| ⌘⇧J | Yeni sohbet: ⌘J ile aynı komut (v2'de iki tuş aynı komuttur) |
| ⌥⌘J | Sohbetlerde ara (raydaki ara; v2 hızlı sohbet araması; Windows/Linux Ctrl+Alt+J) |
| ⌘I | Bekleyenler |
| ⌥⌘U | Bildirim merkezi aç/kapat (üst çubuktaki zil) |
| ⌘1 … ⌘9 | Sol listedeki 1.–9. sohbete git (sıra listedeki sıradır) |
| ⌃⌘1 … ⌃⌘7 | Sayfalar: Pano · Ajanlar · Kod · İnceleme · Projeler · İşler · Önizleme |
| ⌘, | Ayarlar |
| ⌘O | Proje aç |
| ⌘⇧N | Yeni pencere (plan 03 `window.new`); Windows/Linux'ta terminal odaktayken Ctrl+Shift+N yeni ajandır, yeni pencere menüden |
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
| — | Yeni sohbet, yeni bölmede: varsayılan tuşu yok. Palette "Yeni sohbet" satırında ⌥↵ (bölmede aç) bunu yapar; kullanıcı `keymap.json` ile tuş verebilir |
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
| 07 Kod (VS Code tabanı) | ⌘P · ⌘⇧F · ⌘\\ · ⌃⌥⌘N · ⌘K ⌘← / ⌘K ⌘→ | Dosyaya git · dosyalarda ara · editörü böl · yeni dosya · soldaki / sağdaki editör grubuna odak (VS Code) |
| 07 Kod | ⌘L · ⌥⌘B · ⌘K D | Seçimi ajana gönder · yan sohbeti aç/kapat · çakışmada disk/editör farkı (VS Code'un "kaydedilenle karşılaştır" akoru; ⌥⌘D macOS'ta Dock'u gizler, kullanılmaz) |
| 07 Kod, 08 İnceleme (parça odakta) | Y · N · S · ⇧Y · ⌥Y · O · J/K · ⌘Z | Kabul · ret · sor · dosyanın hepsini kabul · bu ajanın hepsini kabul · Kod'da aç · sonraki/önceki · kararı geri al |
| 08 İnceleme | ⌥⌘Y | Hepsini kabul et (onay sorar) |
| 08 İnceleme (uygulanamayan parça) | T · M | Ajana tekrar uygulat · üç yönlü birleştir (R her yerde "cevap yaz"dır) |
| 08 İnceleme (ret uyarısı) | ↵ · Esc | Yine de reddet · vazgeç |
| 09 Fark | F7 / ⇧F7 · ⌘⇧D | Sonraki / önceki parça (VS Code) · başka sürümle karşılaştır |
| 10 Bekleyenler (liste odakta) | J/K · Y · A · N · S · R · ↵ | Gez · bir kez · hep · ret · sor · cevap yaz · sohbeti aç |
| 10 Bekleyenler | ⌘⇧Y · ⌘R | Düşük riskli hepsine izin ver · hub'a yeniden bağlan |
| 11 Projeler, 12 İşler | ⌥⌘N · ⌘↵ | Yeni madde / yeni iş (bu listede yeni öğe) · başka ajana ver / şimdi çalıştır |
| 13 Hesaplar | ⌘R · ⌘↵ | Kullanımı yenile · (DeepSeek) anahtarı dene ve kaydet |
| 14 Önizleme · tarayıcı | ⌘[ / ⌘] · ⌘R · ⌘⇧C · ⌥⌘I · ⌘L · ⌘T | Geri / ileri · yenile · öğe seç · konsol · adresi ajana ver · yeni sekme |
| 15 Önizleme · telefon | ⌘← · ⌘⇧H · ⌘L · ⌥⌘L · ⌘R | Döndür · ana ekran · odaktaki cihazın görüntüsünü ajana ver · bütün cihazların görüntüsü · cihazları yenile |
| 16 Terminal | ⌃\` · ⌃⇧\` · ⌘\\ | Çekmece aç/kapat · yeni terminal · böl (VS Code) |
| 16 Terminal | ⌥⌘T · ⇧Esc · ⌘R · ⌘L | Ajan terminalini devral (dazsx9'u bekliyor; o gelene kadar ekranda yok, ajan sekmesi salt okunur) · çekmeceyi büyüt · yeniden çalıştır · hatayı ajana ver |
| 17 Komut paleti | ↑/↓ · ↵ · ⌘↵ · ⌥↵ · Tab · Esc | Gez · aç · iş olarak ver · bölmede aç · önizleme · kapat |
| 19 Ayarlar | ⌘F · Esc · ⌘B | Ayarlarda ara · aramayı temizle · rayı gizle/göster |
| 20 Bildirim merkezi | ⌥⌘U · Y · N · R · ⌘L · ⌘R · Esc | Aç/kapat · bir kez izin ver · reddet · cevap yaz · ajana ver · yeniden gönder · kapat (odak zile döner) |
| 21 Sahip kartı | Esc · Tab | Odaktaki kartı reddet (bitmiş kartı kapat) · kartlar ve düğmeler arasında gez. Onayla'nın kısayolu yoktur; odak Reddet'te başlar |

Paletteki kullanıcı görevleri ("Testleri çalıştır" gibi) varsayılan tuş almaz; kullanıcı `keymap.json` ile verir (VS Code'da ⌘⇧T "kapatılan editörü aç"tır, ona dokunulmaz).

## VS Code tabanıyla çakışmalar ve çözüm

| Tuş | VS Code'da | Faustian'da | Çözüm |
|---|---|---|---|
| ⌘I | Satır içi sohbet / öneri | Bekleyenler | Faustian'ın (ayrılmış). Satır içi sohbet varsayılan tuş almaz (⌃I Windows/Linux'ta Ctrl+I olup Bekleyenler'le çakışırdı); aynı işi ⌘L (seçimi ajana ver) görür. Ayarlar › Klavye çakışma şeridinde gösterir |
| ⌘L | Satırı seç | Ajana ver | Faustian'ın; satır seçimi Ayarlar'dan eşlenebilir |
| ⌘N | Yeni dosya | Yeni ajan | Faustian'ın; yeni dosya ⌃⌥⌘N (VS Code'un "New File…") |
| ⌘J | Paneli aç/kapat | Yeni sohbet (v2) | Faustian'ın (ayrılmış); alt panelin karşılığı terminal çekmecesi ⌃\` |
| ⌘⇧J | Arama ayrıntıları | Yeni sohbet (v2, ⌘J ile aynı) | Faustian'ın (ayrılmış) |
| ⌥⌘J | — | Sohbetlerde ara (v2) | Çakışma yok (Windows/Linux Ctrl+Alt+J; VS Code'da boş) |
| ⌘⇧K | Satırı sil | — | VS Code'un kalır (önceki sürümde sohbet aramasıydı; v2 tuşu ⌥⌘J'ye geçti) |
| ⌘1…9 | Editör grubuna odak | Sohbete git | Faustian'ın; editör grupları arasında VS Code'un ⌘K ⌘← / ⌘K ⌘→ akoruyla (⌘K kuralıyla çalışır) |
| ⌥⌘→ / ← | Sonraki / önceki editör sekmesi | Sonraki / önceki bölme | Faustian'ın (plan 03); editör sekmeleri ⌃Tab / ⌃⇧Tab ile |
| ⌃⌘ + ok | Editörü yandaki gruba taşı | Bölmeyi taşı | Aynı anlam |
| ⌘K | Akor başlangıcı | Palet | Palet hemen açılır; palet boşken ikinci tuş bir VS Code ⌘K akorunu tamamlarsa palet kapanır, akor çalışır (plan 03) |
| ⌘⇧N | Yeni pencere | Yeni pencere | Aynı anlam |
| ⌥⌘I | Geliştirici araçları | Önizleme'de konsol | Aynı anlam (sayfanın geliştirici konsolu) |
| ⌘K D | Kaydedilenle karşılaştır | Çakışmada disk/editör farkı | Aynı anlam (VS Code akoru, ⌘K kuralıyla çalışır) |
| ⌘B | Kenar çubuğu | Rayı gizle/göster | Aynı anlam |
| ⌘⇧↵ | Üste satır ekle | Odak'ta aç / Odak'tan dön | Faustian'ın (ayrılmış, plan 03). Üste satır ekleme Kod'da varsayılan tuş almaz; `keymap.json` |
| ⌃⌘1 | Editörü ilk gruba taşı | Pano sayfası | Faustian'ın (ayrılmış). Editörü gruba taşımak ⌃⌘ + ok ile (yukarıdaki satır, aynı anlam) |
| ⌘K (terminal odakta) | Terminali temizle | Palet | Faustian'ın (ayrılmış). Terminal `clear` ile ya da kabuğun ⌃L'siyle temizlenir |
| ⌘Q | Çık | Çık | Aynı anlam |
| ⌘. | Hızlı düzeltme | Ajanı durdur | Faustian'ın (ayrılmış, editör odaktayken de). Hızlı düzeltme menüsü ampul düğmesinden açılır; tercih edilen düzeltmeyi uygulayan ⌥⌘. (VS Code "Auto Fix") değişmeden çalışır |

**Windows/Linux'ta.** Yukarıdaki tablo macOS içindir. Karşılık kuralı Windows/Linux'ta VS Code'un şu varsayılanlarına da değer:

| Tuş (Windows/Linux) | VS Code'da | Faustian'da (macOS tuşu) | Çözüm |
|---|---|---|---|
| Alt+Shift+→ / ← | Seçimi genişlet / daralt | Sonraki / önceki bölme (⌥⌘→ / ←) | Faustian'ın (macOS'takiyle aynı kural). Seçimi genişlet/daralt Kod'da varsayılan tuş almaz; `keymap.json` ile verilir, Ayarlar › Klavye çakışmayı gösterir |
| Ctrl+Shift+5 | Terminali böl | Projeler sayfası (⌃⌘5) | Faustian'ın (ayrılmış). Terminal macOS'taki gibi ⌘\\ ile bölünür: Ctrl+\\ |
| Ctrl+Alt+Shift + ok (Windows) | Sütun (kutu) seçimi, dört yön | Bölmeyi taşı (⌃⌘ + ok, plan 03) | Faustian'ın (plan 03'ün tuşu). Kod'da sütun seçimi Shift+Alt+sürükle ile (VS Code'un fare yolu) ya da `keymap.json` ile |
| Ctrl+Alt+Shift+↑ / ↓ (Linux) | Satırı yukarı / aşağı kopyala | Bölmeyi taşı (⌃⌘↑ / ↓, plan 03) | Faustian'ın. Satır kopyalama Linux'ta `keymap.json` ile verilir (Windows'ta VS Code'unki Shift+Alt+↑/↓; ⌥⌘↑/↓ bu belgede kullanılmaz) |
| Alt+Shift+1 (Windows/Linux) | Editörü ilk gruba taşı | Şablon: Izgara (⌥⌘1) | Faustian'ın (ayrılmış). Editörü yandaki gruba taşımak VS Code'un kendi Ctrl+Alt+→ / ← tuşuyla (Faustian onu almaz) |
| Ctrl+Q (Windows) | Görünümü hızlı aç | Çık (⌘Q) | Faustian'ın (ayrılmış, plan 03). Görünüm açmak paletten (⌘K, `>`) |

Bu iki tablo örnektir, tam liste değildir: ayrılmış bir tuşun gölgelediği her VS Code tuşunu `faustian ui keymap check` listeler (plan 03 §3.5; madde 00fyzh).

## Bölgeler ve F6 sırası

Pencere en çok dört bölgedir. F6 sırayla gezer, ⇧F6 geri. **F6 sırası DOM sırasıdır ve ekrandaki okuma sırasıyla aynıdır** (yukarıdan aşağı, soldan sağa); `check.mjs` her sayfada bunu denetler.

1. **Üst çubuk** (`banner`): proje seçici → dal → komut alanı → telefon → bildirimler → ayarlar.
2. **Ray** (`navigation`, "Ray"): Yeni ajan → sohbet ara → sayfalar (Pano … Önizleme) → Takipte → proje grupları (her grupta sohbetler, Önemli önce) → hesap ölçerleri.
3. **Tuval** (`main`): düzen çubuğu → bölmeler soldan sağa, yukarıdan aşağı. Bölmenin içinde: başlık (ad, durum, eylemler) → içerik (kartlar, eylemleri) → yazma kutusu → yazma kutusunun seçicileri → gönder.
4. **Yan bölge** (varsa): Odak'ta bağlam rafı, terminal çekmecesi (`data-region="4"`).

**Yan yana bölmeler tuvalin içindedir:** F6 ve ⇧F6 onlara tuvalin durakları olarak soldan sağa uğrar; her bölme bir duraktır ve bu sıra ekran okuyucunun okuma sırasıyla aynıdır (ekran 04, durum "ipucuYan"; uygulamada `faustian-app/src/focus.rs` halkası).

**Ray sağdaysa** DOM'da da tuvalden sonra gelir: F6 ve Tab sırası üst çubuk → tuval → ray. Ray gizliyse yoktur.

**Katmanlar bölge değildir:** palet, diyalog, menü ve bildirim merkezi açıkken odak içlerinde kalır (`aria-modal`), arkadaki pencere `inert`tir (odak almaz, ekran okuyucuya görünmez; adalar donuk görüntüdür). Esc ile kapanınca odak açan öğeye döner. Bir seçicinin açılır listesi seçiciye `aria-controls` ile bağlıdır ve kipin parçası sayılır.

**Tab sırası** her bölgenin içinde DOM sırasıdır; hiçbir ekranda pozitif `tabindex` yok. Ekran başına tam sıra, `denetim/ADLAR.md`'deki tablolardır (her etkileşimli öğe, rolü ve TR/EN adıyla, Tab sırasıyla).

**Bileşik denetimler tek Tab durağıdır** (roving tabindex): sekme listesi, bölümlü seçici (radyo grubu), liste, ağaç ve menüde yalnız seçili öğe (yoksa ilki) Tab ile gelinir; içinde oklarla gezilir.

**Odak halkası:** 2 px `--focus`, 2 px boşluk; kabını dolduran ya da kesen bir kabın içindeki öğelerde (sekme, editör, ağaç öğesi, liste satırı) içeride çizilir. Her zeminde ≥ 3:1: belirteç denetimi (`non-text` çiftleri) ve `check.mjs`'in ekran görüntüsünden ölçtüğü gerçek halka.

**Denetlenenler** (`check.mjs`; kural ihlali CI'ı kırmızı yapar, `selftest.mjs` her kuralın gerçekten kırmızı verdiğini sınar): pozitif tabindex yok; kip açıkken arkası inert; bileşik denetimde tek Tab durağı; F6 bölgeleri DOM'da ekrandaki sırayla; her etkileşimli öğenin adı var; türü başına bir denetimde odak halkası görünür ve ≥ 3:1; **ekranda gösterilen her tuş (`kbd`, `aria-keyshortcuts`, düğme yazısı ve düz yazıdaki ⌘ ⌥ ⌃ ⇧ dizileri) bu belgenin tuş tablolarında yazılı** (yalnız "kullanılmaz" ya da çakışma olarak geçen tuş sayılmaz) **ve `aria-keyshortcuts` görünen tuşun karşılığı** (akorlar, ör. ⌘K D, bu niteliğe yazılmaz). Denetimin göremediği şeyler `README.md`'de yazılı.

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

## Plandan ayrılanlar (sahibin D-G onayına)

Bu tablodaki hiçbir şey karar değildir. Tasarım bunları önerir; sahip D-G kapısında her satır için ya öneriyi ya planı seçer. Plan seçilirse ekranlardaki tuş ve bu belge plana döner. "Yer" sütunu plan dosyasını ve içindeki yeri gösterir.

| # | Plan ne diyor (yer) | Tasarım ne öneriyor | Neden (tek satır) |
|---|---|---|---|
| 1 | `layout.set` Windows/Linux'ta Ctrl+Alt+1/2/3 (plan/03-ui-stack-deep §3.4 tablo) | Genel kural ⌥⌘ → **Alt+Shift**; şablonlar Alt+Shift+1/2/3 (⌥⌘J hariç, o v2'deki gibi Ctrl+Alt+J) | Ctrl+Alt, Türkçe Q ve çoğu Avrupa düzeninde AltGr'dir (`@ € ₺ { [ ] }` yazılamaz) ve Linux masaüstleri Ctrl+Alt'ı kendine ayırır. **Bedeli:** (a) Windows'ta Alt ve Shift'e basıp üçüncü tuşa basmadan bırakmak klavye düzenini sessizce değiştirir (Türkçe/İngilizce kuran kullanıcıda fark edilir); Alt+Shift+1 gibi tam bir birleşim değiştirmez. (b) Linux X11'de düzen değiştirme Alt+Shift'e bağlıysa (`grp:alt_shift_toggle`) birleşimi o yutabilir; orada m2d5mg ile değiştirilir |
| 2 | `area.agents` = ⌘0 ve ⌘0 ayrılmış (plan/03-ui-stack-deep §3.4 tablo, §3.5 "Reserved chords") | ⌘0 kullanılmaz; sayfalar ⌃⌘1…7 (Windows/Linux Ctrl+Shift+1…7), Ajanlar ⌃⌘2 | ⌘0 VS Code tabanında dolu (kenar çubuğuna odak) ve yedi sayfa tek sıralı tuş ailesi ister |
| 3 | `review.open` = ⌘⇧R (plan/03-ui-stack-deep §3.4 tablo) | İnceleme ⌃⌘4; ⌘⇧R = çöken bölmeyi yeniden yükle (⌘R "yenile" ailesi) | Sayfalar tek ailede (⌃⌘1…7); ⌘⇧R "yeniden yükle" anlamına daha yakın |
| 4 | `preview.open` = ⌘⇧V (plan/03-ui-stack-deep §3.4 tablo) | ⌘⇧V kullanılmaz; Önizleme ⌃⌘7 | ⌘⇧V VS Code tabanında Markdown önizlemesidir; sayfalar tek ailede |
| 5 | `chat.focusComposer` = ⌘J (plan/03-ui-stack-deep §3.4 tablo) **ile** ⌘J / ⌘⇧J yeni sohbet (plan/17 AYR-04; madde 00fyzh): **plan dosyaları birbirini tutmuyor** | ⌘J = yeni sohbet (plan/17 ve 00fyzh izlendi); yazma kutusuna odağın kendi tuşu yok (yeni sohbet zaten yazma kutusuna odaklar; var olan sohbette F6 ya da tıklama) | plan/17 v2 eşitlik denetimidir ve daha yenidir; "her v2 özelliği çalışır" ilkesi ⌘J'nin v2 anlamını korur |
| 6 | Ayrılmış tuşlar: palet, ⌘N, ⌘I, ⌘1…9, ⌘0, ⌥⌘1–3, ⌘W, ⌘\\, ⌘⇧↵, ⌘., ⌃\`, F6, ⌘Q, ⌘, ; yalnız **ada** odaktayken (plan/03-ui-stack-deep §3.5 "Reserved chords") | ⌘0 çıkar; ⌘J, ⌘⇧J, ⌥⌘J, ⌘L, ⌃⌘1…7, ⇧F6 eklenir; **editör ve terminal** odaktayken de uygulamanındır | Bir tuşun tek anlamı olsun diye. **Bedeli:** Windows/Linux'ta terminal odaktayken kabuğun Ctrl+W (sözcük sil), Ctrl+L (temizle), Ctrl+K, Ctrl+N, Ctrl+J tuşları uygulamaya giderdi; bunun için "Terminal odaktayken" kuralı var: bu tuşlar programın, uygulamanın eylemleri orada Ctrl+Shift ile |
| 7 | F6 / ⇧F6 bölgeleri: üst çubuk, ray, bölmeler, çekmece, bildirimler (plan/03-ui-stack-deep §6 Accessibility, "Focus order" altında "F6 / ⇧F6 cycle the regions") | En çok dört bölge: üst çubuk, ray, tuval, yan bölge (bağlam rafı ya da çekmece); bildirimler bölge değil | Bildirim merkezi kipli bir katmandır (⌥⌘U, odak içinde kalır); kısa duyuru odak çalmayan durum satırıdır |
| 10 | ⌘⇧P kabukta komut çubuğu; Kod'da editör/terminal odaktayken VS Code'un listesi (plan/16-sahip-istekleri-beta22-tr "Klavye ve pano"; v2 böyle) | ⌘⇧P her yerde ayrılmış; her zaman palet `>` kipinde (VS Code eylemleri de bu listede) | Aynı tuşun odağa göre iki listesi olmasın; Kod'un VS Code eylemleri paletin `>` kipinde aranır |
| 11 | Palette "Ajana iş ver: ‹metin›" satırı: ↵ görevi başlatır, ⌘↵ yeni ajan diyaloğunu açar (plan/03-ui-stack-deep §3.6) | Palette ↵ aç, ⌘↵ iş olarak ver, ⌥↵ bölmede aç | ⌘↵ her ekranda "birincil eylem"; ↵ her satırda aynı işi (aç) yapar |
| 12 | ⌘. ayrılmış, ama yalnız ada odaktayken (plan/03-ui-stack-deep §3.5 "Reserved chords"); Kod'un editörü VS Code tabanındadır (§3.5 katman 1) | ⌘. editör odaktayken de ajanı durdurur | Tek anlam. **Bedeli:** Kod'da VS Code'un hızlı düzeltmesi tuşunu kaybeder; menü ampulden açılır, tercih edilen düzeltme ⌥⌘. (VS Code "Auto Fix") ile uygulanır |
| 13 | Taban VS Code tuş haritası (plan/03-ui-stack-deep §3.5 katman 1): satır içi sohbet ⌘I | Satır içi sohbetin varsayılan tuşu yok; aynı işi ⌘L (seçimi ajana ver) görür | ⌘I Bekleyenler'in (ayrılmış); ⌃I Windows/Linux'ta Ctrl+I olup onunla çakışırdı |
| 14 | — (plan dosyalarında "yeni bölmede yeni sohbet" eylemi yok; önceki öneri ⌘⇧J idi) | "Yeni sohbet, yeni bölmede" tuşsuz; palette "Yeni sohbet" satırında ⌥↵ | ⌘⇧J v2'deki anlamına döndü; çakışmasız bir tuş bulmak yerine paletin var olan "bölmede aç" yolu |
| 15 | Taban VS Code tuş haritası: ⌘K D "kaydedilenle karşılaştır" (plan/03-ui-stack-deep §3.5) | Kod'da kaydetme çakışmasında disk/editör farkı ⌘K D (önceki öneri ⌥⌘D) | ⌥⌘D macOS'ta Dock'u gizler; ⌘K D VS Code'un aynı anlamdaki akorudur |
| 16 | `crash.send`, `updates.check`, `worktree.onClose` plan/18-limitler-tr limit kaydında (satır "crash.send", "updates.check / updates.channel", "worktree.onClose"); ayarlar `faustian settings set` ile (plan/11-cli-deep, settings komutları tablosu), limitler `faustian limit set` ile (plan/18-limitler-tr, girişteki CLI satırı) | Ekranlar bu üçünü `faustian limit set` ile gösteriyor, öbür ayarları `faustian settings set` ile | Plan/18'de kayıtlı oldukları için; ayar mı limit mi olacakları sahibin kararı |
| 17 | v2'de ⌘J yalnız Kod dışında yeni sohbettir; Kod'da VS Code'un panel tuşu kalır (v2 `extension/package.json` › keybindings, `when: faustian.area != 'kod'`); plan/17 AYR-04 v2 tuşlarının korunmasını ister | ⌘J Kod'da da yeni sohbet (ayrılmış) | Tek anlam; alt panelin karşılığı terminal çekmecesi ⌃\` |
| 18 | v2'de F1 Kod dışında komut çubuğunu açar (v2 `extension/package.json` › keybindings); plan/17 AYR-04 | F1'in karşılığı yok; komut çubuğu ⌘⇧P ve ⌘K | F1 VS Code'da da komut paletidir; sahip isterse F1 = ⌘⇧P eklenir (çakışma yok) |
| 19 | v2'de ⌘K, Kod'da editör ya da terminal odaktayken VS Code'a kalır (v2 `extension/package.json` › keybindings, `when: … !(editorTextFocus \|\| terminalFocus)`); plan/03-ui-stack-deep §3.5 "⌘K conflict" paleti her yerde açar, ama aynı plan bunu §12 "Open questions for the owner" soru 4'te açık soru olarak sorar (önerisi: evet) | ⌘K her odakta paleti açar; boş paletten ikinci tuş VS Code'un ⌘K akorunu tamamlar | plan/03'ün önerisi izlendi; Kod'daki ⌘K akorları bu kuralla çalışmaya devam eder. Karar sahibin (plan/03 soru 4) |

8 ve 9 numaralar (⌥⌘J'nin Windows tuşu, ⌘⇧J'nin anlamı) bu turda v2'ye döndü; artık plandan ayrılmıyor.

**Plan dosyalarında olmayan yeni tuşlar** (bir şeyden ayrılmıyor ama onlar da öneridir):
- ⌥⌘Y: İnceleme'de hepsini kabul et (onay sorar). Önceki önerideki ⌘⇧↵ Odak tuşuyla çakışıyordu.
- ⌥Y: bu ajanın hepsini kabul et. Önceki öneri ⌥⇧Y, Alt+Shift kuralında ⌥⌘Y ile aynı tuşa düşüyordu.
- T: İnceleme'de uygulanamayan parçayı ajana tekrar uygulat (önceki R, kartlardaki "cevap yaz" ile çakışıyordu).
