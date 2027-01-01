# UI-S1.8 raporu: IME ve pano matrisi (derinlik 0)

Madde: y78ybh (üst: p62aa8, Deneme S1-b); S1 raporu: d264ax. Plan: plan/03-ui-stack-deep.md §4.6.

Kod:
- `crates/faustian-app/tests/ime.rs`: IME matrisi.
- `tests/ime/clip.rs`: pano.
- `tests/ime/plan.rs`: tuş planı.
- `tests/ime/field.rs` ve `crates/s11-ime/src/bin/field.rs`: GPUI alanı.
- `tests/ime/nested.rs` ve `ci/ime/webpage.py`: iç içe çerçeve.
- Linux: `tests/ime/xkeys.rs` ve `ci/ime/reference.py`.
- Windows: `tests/ime/winkeys.rs`, `tests/ime/winclip.rs` ve `ci/ime/setup-windows.ps1`.
- `crates/s11-ime/src/corpus.rs`: cümleler.

CI: `.github/workflows/s1-ime.yml` (Linux) ve `.github/workflows/faustian-app.yml` içindeki `ime-windows` işi (Windows, yalnız elle başlatılır).

PR'lar (denizgolbas/faustian):
- Matris: #1186 (A), #1213 (B), #1233 (C), #1246 (Pinyin), #1249 (Windows pano).
- İç içe çerçeve: #1251 (E1).
- GPUI alanı: #1248 (D1), #1265 (D2), #1268 (D3).
- Sonradan sınıflanan kırmızılar: #1271 (lc6y6p), #1275 (8ibi5f), #1278 (0f6oi8), #1281 (969eq8), #1282 (cd5cck).

## Soru

Derinlik 0'daki bir ada, yerel bir metin denetiminin aldığını alıyor mu? Derinlik 0: belgesi web görünümünün ana çerçevesi olan sayfa. Denenen girişler:
- gerçek giriş yöntemleri: Türkçe Q ve F, Japonca, Çince Pinyin, Korece 2-set;
- kopyala, kes, yapıştır, geri al.

Yerler: kabuk adasındaki yeni ajan iletişim kutusu, sohbet adasının yazma kutusu ve GPUI'nin kendi metin alanı.

## Kısa yanıt

İşletim sistemi başına karar:

- **Linux (X11):** derinlik 0 tutar. İki adada IME ve pano hücrelerinin hepsi yeşil. Tek kırmızılar GPUI alanının ja ve zh iptali: IBus'un XIM sunucusu iptali bildirmiyor (platform, 8ibi5f). Koşul: Wayland ve XWayland P2'de ölçülecek.
- **Windows:** derinlik 0 tutar. Adalardaki kırmızılar yalnız WebView2'nin iki platform sınırı:
  - Microsoft Pinyin'de SendInput ile bir anda gelen tuşlar düşüyor.
  - Microsoft IME'de Esc Japonca okumayı iptal etmiyor. Bu, işleyicisi olmayan düz bir textarea'da da böyle.

  GPUI alanı ve pano tam yeşil. Koşul: Japonca Esc için uygulama tarafındaki azaltma (jncu5t).
- **macOS:** açık. Gerçek IME ve pano insan oturumunda sınanacak, çünkü ajana verilemiyor (plan/13). Adımlar Kabul'de.

Bu matris derinlik 0'ı kanıtlamıyor. Linux'ta iç içe çerçevenin IME ve pano hücrelerine bir etkisi ölçülmedi (0 hücre farklı, E1). Derinlik 0 kararının gerekçesi plan/03-ui-stack-deep'teki öteki nedenler: bölme başına web görünümü, odak ve bütçe.

### UI-S1.8 sonuç tablosu

Sayılar v3'ün bugünkü hâlinden: Linux 53133630261 (9c946011), Windows 52993432323 (40b825a0, #1281'in başı, v3'e 9c946011 olarak girdi).

| İşletim sistemi | Matris | Hücre | Yeşil | Beklenen kırmızı (uygulama) | Platform | Beklenmeyen |
|---|---|---|---|---|---|---|
| Linux X11 (IBus) | IME | 98 | 96 | 0 | 2 | 0 |
| Linux X11 | Pano | 59 | 59 | 0 | 0 | 0 |
| Windows (TSF, WebView2) | IME | 101 | 97 | 0 | 4 | 0 |
| Windows | Pano | 59 | 59 | 0 | 0 | 0 |
| macOS | IME ve pano | insan oturumunda | | | | |

## Sonuçlar

Her hücre önce bir referansa yazılıyor: Linux'ta GTK metin görünümü, Windows'ta RichEdit denetimi. Sonra aynı tuşlar OS üzerinden her yere gidiyor (XTest, SendInput). Bir hücre iki koşulla yeşil:
- Yerin tuttuğu metin referansınkiyle aynı.
- Hücrenin kendi kuralı tutuyor: Return yazım sırasında göndermez, iptal metin bırakmaz.

Beklenen kırmızılar `EXPECTED_RED` tablolarında. Listede olmayan bir kırmızı da, yeşile dönen listeli bir hücre de testi düşürüyor. Yer başına sayılar her koşunun `matrix.summary.json` ve `clip.summary.json` dosyalarında.

### IME

| İşletim sistemi | Yer | Hücre | Yeşil | Beklenen kırmızı (uygulama) | Platform | Beklenmeyen | Koşu (baş) |
|---|---|---|---|---|---|---|---|
| Linux X11 (IBus) | İletişim kutusu | 31 | 31 | 0 | 0 | 0 | 53133630261 (9c946011) |
| Linux X11 (IBus) | Yazma kutusu | 31 | 31 | 0 | 0 | 0 | 53133630261 (9c946011) |
| Linux X11 (IBus) | Yazma kutusundan gönderim (ja) | 5 | 5 | 0 | 0 | 0 | 53133630261 (9c946011) |
| Linux X11 (IBus) | GPUI alanı | 31 | 29 | 0 | 2 | 0 | 53133630261 (9c946011) |
| Windows (TSF) | İletişim kutusu | 32 | 30 | 0 | 2 | 0 | 52993432323 (40b825a0) |
| Windows (TSF) | Yazma kutusu | 32 | 30 | 0 | 2 | 0 | 52993432323 (40b825a0) |
| Windows (TSF) | Yazma kutusundan gönderim (ja) | 5 | 5 | 0 | 0 | 0 | 52993432323 (40b825a0) |
| Windows (TSF) | GPUI alanı | 32 | 32 | 0 | 0 | 0 | 52993432323 (40b825a0) |
| macOS | hepsi | insan oturumunda | | | | | |

Windows'ta aynı başın ikinci koşusu (52993441556) aynı sayıları verdi. Üçüncüsünde (52993423213) IME aynıydı; panoda GPUI alanı ilk hücrede takıldı (qlbceb, aşağıda).

"Yazma kutusundan gönderim" yeri: Japonca yazılıp Return'le gönderilen iletinin sohbet günlüğüne tam geldiğini ölçüyor (#1271).

### Pano

| İşletim sistemi | Yer | Hücre | Yeşil | Beklenen kırmızı (uygulama) | Platform | Beklenmeyen | Koşu (baş) |
|---|---|---|---|---|---|---|---|
| Linux X11 | İletişim kutusu | 18 | 18 | 0 | 0 | 0 | 53133630261 (9c946011) |
| Linux X11 | Yazma kutusu | 25 | 25 | 0 | 0 | 0 | 53133630261 (9c946011) |
| Linux X11 | GPUI alanı | 16 | 16 | 0 | 0 | 0 | 53133630261 (9c946011) |
| Windows | İletişim kutusu | 18 | 18 | 0 | 0 | 0 | 52993432323 (40b825a0) |
| Windows | Yazma kutusu | 25 | 25 | 0 | 0 | 0 | 52993432323 (40b825a0) |
| Windows | GPUI alanı | 16 | 16 | 0 | 0 | 0 | 52993432323 (40b825a0) |
| macOS | hepsi | insan oturumunda | | | | | |

Hücreler:
- **İletişim kutusu:** dört dilde yapıştır, kopyala, kes, geri al; Shift+Insert; Shift+F10 menüsü.
- **Yazma kutusu:** iletişim kutusununkiler, artı zengin metin, resim, dosya ve günlükten kopya.
- **GPUI alanı:** iletişim kutusununkiler, menü hariç.

### Beklenen kırmızılar

| İşletim sistemi | Yer | Hücre | Sınıf | Neden | Madde |
|---|---|---|---|---|---|
| Linux X11 | GPUI alanı | ja ve zh "cancel" | platform | IBus 1.5.29'un XIM sunucusu Esc ile iptal edilen okumayı XIM istemcisine bildirmiyor (boş PreeditDraw da PreeditDone da yok). GTK görünümü ve iki ada IBus'un GTK modülüyle boş bitiyor (52949832171). | 8ibi5f (#1275) |
| Windows | İletişim kutusu, yazma kutusu | zh "at once" | platform | WebView2 ile Microsoft Pinyin, SendInput ile bir anda gelen tuşları düşürüyor; RichEdit ve GPUI alanı düşürmüyor (52734369159). İnsan bu hızda yazmaz. | AT_ONCE_WEBVIEW2 |
| Windows | İletişim kutusu, yazma kutusu | ja "cancel" | platform | WebView2 ile Microsoft IME'de Esc okumayı iptal etmiyor; işleyicisi olmayan düz bir textarea'da da aynı (52974419363, 52974423205, 52974427161). Aynı Esc RichEdit'te ve GPUI alanında iptal ediyor. | 969eq8 (#1281); uygulama tarafı jncu5t |

### Derinlik: iç içe çerçeve (E1, yalnız Linux X11, yazma kutusu)

v2'nin sohbeti, `ajanlar.js`'te olduğu gibi, srcdoc'lu ve opak kökenli bir iframe içindeydi. Aynı belge bir test sayfasında düz ve iç içe açıldı (`ci/ime/webpage.py`, WebKitGTK). Belge repodaki v2 kopyasından: v2'nin chat.js, chat-skin.js ve chat-clip.js dosyaları ve CSS'i. Hücreler aynı. Sayfa yalnız test kodunda.

| Yer | IME | Pano | Koşu (baş) |
|---|---|---|---|
| uygulama (derinlik 0) | 31/31 | 25/25 (18'i sayfadakiyle aynı hücre: 18/18) | 52756755296 (ad4edd00) |
| test sayfası düz | 29/31 | 17/18 | 52756755296 (ad4edd00) |
| test sayfası iç içe | 29/31 | 17/18 | 52756755296 (ad4edd00) |

Sayfanın kendi çıktısı (her giriş yöntemi için ayrı sayfa, beşi de aynı):
- düz: `{"below_another":false,"origin":"https://flat.test"}`
- iç içe: `{"below_another":true,"origin":"null"}`

`below_another`, `window.top !== window` demek.

Düz ve iç içe arasında hücre hücre fark yok; bugünkü v3'te de aynı sonuç (53133630261, 9c946011). Kırmızılar iki kipte de aynı: IME'de ja ve zh "cancel", panoda "menu". Menü hücresinde kırmızının gerekçesi kipe göre farklı yazılıyor ama davranış aynı: v2'nin chat-clip.js'i menüyü engelleyip üst pencereden kendi menüsünü istiyor. Düz sayfada üst pencere sayfanın kendisi olduğu için bu istek de görünüyor; iç içe sayfada istek çerçevenin dışına gidiyor.

### CI koşuları

| Koşu | Baş | Ne |
|---|---|---|
| 53133630261 | 9c946011 (v3) | Linux IME ve pano, bugünkü v3; E1 de aynı sonuç (0 hücre farklı) |
| 52993432323, 52993441556 | 40b825a0 (#1281) | Windows IME ve pano, bugünkü v3'ün içeriği |
| 52993423213 | 40b825a0 (#1281) | Windows, aynı baş; GPUI pano ilk hücresi takıldı (qlbceb) |
| 53020570078 | 966ed037 (v3) | Windows, #1281'den önce: ja cancel henüz listede değildi ve yeşil çıktı |
| 52756755296 | ad4edd00 (#1251) | Linux, E1: düz ve iç içe sayfa |
| 52746450889, 52747602693 | 40c625bd, 7d176e3d (#1251) | Linux, E1'in önceki koşuları: 0 hücre farklı |

## Düzenek

- **Linux:** s1-ime işi, ubuntu-24.04 üzerinde Xvfb, D-Bus oturumu ve IBus ile koşuyor. Giriş yöntemleri: Mozc, libpinyin, Hangul ve Türkçe Q/F düzenleri. Tuşlar XTest ile gidiyor. Referans, `ci/ime/reference.py`'nin GTK metin görünümü; panonun öbür ucu da o. İlk hücreden önce test, IBus'un pencereyi aldığını Pause ile görüyor (#1251).
- **Windows:** `ime-windows` işi, windows-2025 üzerinde TSF ile koşuyor. Giriş yöntemleri: Microsoft IME (Japonca), Microsoft Pinyin, Microsoft Korece IME ve Türkçe Q/F. Tuşlar SendInput ile gidiyor. Referans bir RichEdit denetimi; pano Win32 ile yazılıp okunuyor.
- **Yazım kuralları:**
  - Pinyin ve Japonca hücreler adalara tuş tuş gidiyor; her tuş, sayfa bir öncekinin olayını aldıktan sonra (#1246, #1281).
  - Bir hücrenin işareti, okuma kapandıktan sonra alınıyor.
  - Dil değişimi, pencerenin iş parçacığı düzeni aldıktan sonra dönüyor (#1278).
- **Adalar:** uygulamanın kendisi, otomasyon sürücüsüyle (`driven`). İletişim kutusu kabuk adasında, yazma kutusu sohbet adasında.
- **GPUI alanı:** `faustian-ime-field`, GPUI'nin kendi metin alanı ayrı bir pencerede. Panoda Pause ile temizleniyor, Shift+Pause ile okunuyor.

## Bulgular

1. **Windows, WebView2 ile Microsoft Pinyin (platform, bilinen).** SendInput ile bir anda gelen tuşların bir kısmı düşüyor; RichEdit'te düşmüyor (52734369159). Hücreler tuşlar tek tek yazılınca yeşil; "at once" hücresi bunu her koşuda platform kırmızısı olarak tutuyor. İnsan bu hızda yazmaz. Tuşları SendInput ile üreten ileride bir özellik (örneğin sesle yazma) aynı sınırın altında kalır.
2. **GPUI alanı Windows'ta tuş düşürmüyor; sınır WebView2'nin.** GPUI alanı 32/32 yeşil, "at once" hücresi de dahil (52787381350, 52993432323). Aynı koşularda iki web yerinde "at once" platform kırmızısı. Yani bir anda gelen tuşları düşüren, Microsoft Pinyin ile WebView2'nin birleşimi; uygulamanın kendi alanı düşürmüyor.
3. **Windows'ta Japonca: aynı WebView2 sınırı (platform).** Tuşlar bir anda gelince ja'da seyrek bir tuş kayboluyor ya da karışıyor ("私ｈ", "今日はい", "私は東京ｎ"). Görüldüğü koşular: 52742713101, 52752183995, 52756459956, 52931877486, 52944676474. zh'de aynı kayıp her koşuda görülüyor; RichEdit'te kayıp yok. ja hücreleri artık iki adada tuş tuş yazılıyor: her tuş, IME'nin girdisi sayfaya vardıktan sonra (#1281). ja için ayrı bir "at once" hücresi yok; sınırın kanıtı zh "at once" hücresi.
4. **Windows'ta Japonca okuma Esc ile iptal edilmiyor (platform, uygulama tarafında azaltılacak).** Bu WebView2 ile Microsoft IME'nin davranışı: sayfaya yalnız keydown ve keyup (Process 229, code Escape) geliyor. Bizim işleyicisi olmayan düz bir iframe textarea'sında da aynı. Aynı SendInput Esc, RichEdit'te ve GPUI alanında okumayı iptal ediyor. Kullanıcı için görünür bir kusur: Esc'ten sonra okuma kutuda kalıyor. Sonraki hızlı bir tuş onu commit edebiliyor. Azaltma adayları jncu5t'de:
   - sayfada okumayı bitirip değeri geri koymak;
   - yerelde IME'ye iptal bildirmek;
   - WebView2'ye rapor.
5. **Windows'ta Japonca commit bazen iki adımda geliyor (test, düzeldi).** Microsoft IME, WebView2'de Enter'daki commit'i önce metinsiz bir okuma sonu, sonra ayrı bir insertText olarak verebiliyor. Matris kutuyu arada boşalttığı için metin bir sonraki hücreye yazılıyordu (52776273157). Matris artık borçlu commit'i olayla bekliyor. Japonca'nın yazma kutusundan gönderimi de ayrı bir yer olarak ölçülüyor (lc6y6p, #1271).
6. **Linux'ta GPUI alanının ja ve zh iptali (platform).** Önce GPUI'nin XIM istemcisine, sonra test aracına bağlanmıştı; ikisi de yanlış çıktı. Gerçek neden IBus 1.5.29'un XIM sunucusu: Esc ile iptal edilen okumayı XIM istemcisine hiç bildirmiyor. GTK görünümü ve adalar IBus'un GTK modülünü kullandığı için boş bitiyor (8ibi5f, #1275).
7. **GPUI alanı bir dosya yapıştırınca yolunu metin yapıyordu (uygulama, düzeldi).** Alan artık yalnız panonun kendi metnini yapıştırıyor. Dosya bir ek; ekleri yalnız adalar alıyor, v2'de olduğu gibi (cd5cck, #1282).
8. **Windows'ta dil değişiminden hemen sonraki ilk tuş kaybolabiliyordu (test, düzeldi).** Değişim isteği gönderilir gönderilmez dönüyordu. İlk Pause, düzen değişirken pencerenin kuyruğunda kayboluyordu (0f6oi8, #1278).
9. **Korece IME referansta İngilizce kipte başlıyor (test).** RichEdit'e Korece seçilince ilk tuşlar Latin geliyor. Test Hangul tuşuyla kipi açıyor ve bunu sayıyor (AGAIN_REFERENCE, AGAIN_APP). Uygulamayla ilgili değil.
10. **GTK referansında IBus pencereyi geç alıyordu (test, düzeldi).** #1213'ten beri, IBus pencereyi almadan gelen ilk yapıştırma referansı boş bırakabiliyordu (52748646674). #1251'den beri test ilk hücreden önce Pause ile IBus'un tuşları aldığını görüyor. Beş denemede de almazsa açık bir iletiyle düşüyor.
11. **Test sayfası uygulamadan farklı (E1).** Düz sayfa uygulamanın yazma kutusundan 3 hücrede ayrılıyor:
    - ja ve zh "cancel": Esc'ten sonra okuma kutuda kalıyor. Uygulamanın adalarında bu iki hücre yeşil.
    - pano "menu": v2'nin chat.js'i tarayıcı menüsünü engelliyor; menüyü v2'de ev sahibi açıyordu. Uygulamanın yazma kutusunun #1241'den beri kendi menüsü var.

    Bu fark derinlikten değil, v2'nin sayfasından.
12. **Düz ve iç içe arasında fark yok (E1).** Opak kökenli bir iframe içine konmak bu hücrelerin hiçbirini değiştirmedi. 31 IME ve 18 pano hücresi düz ve iç içe aynı sonucu verdi (52746450889, 52747602693, 52756755296).

### Bilinen ara sıra kırmızılar (açık)

Bunlar matrisin beklenen kırmızıları değil. Ara sıra bir koşuyu düşürüyorlar; sınıflanmaları ya da düzeltilmeleri kendi maddelerinde.

| Madde | Ne | Görüldüğü koşu |
|---|---|---|
| qlbceb | Windows pano: GPUI alanı ilk hücrede ilk tuşa 90 sn satır vermiyor. Düzen değişimi yok, 0f6oi8'in kökü açıklamıyor. | 52969078189, 52810928981, 52993423213 |
| 6oc9ly | Windows IME: GPUI alanı ja sentence 1'de son parçanın commit'i gelmeden işaret alınıyor ("今日はいい天気"). Tek görülme. | 52969040483 |
| 44mkbl ailesi | Windows: bir adanın sayfası hiç başlamıyor ya da bekleme 20 sn'de dolmuyor (`island_timeout`). Teşhis (#1262) ve yeni iş parçacığında sayfayı yeniden kurma (#1272) birleşti; madde açık. | 52762473946, 52804113036 |

## Kırmızı kanıtlar

Her beklenen kırmızı, listeye girmeden önce kendi koşusunda kırmızı görüldü. Listeli bir hücre yeşile dönerse test düşüyor; sınır kalkınca bu görünür.

- **Linux GPUI ja/zh cancel:** 52760230536 (ilk görülme), 52949832171 (IBus XIM sunucusu teşhisi, #1275).
- **Windows zh "at once":** 52734369159 (niao/nihao; RichEdit aynı tuşlarda tam), sonra her Windows koşusu.
- **Windows ja cancel:** 52932052434, 52762358093 (matrisin içinde); 52974419363, 52974423205, 52974427161 (düz textarea).

## Denenmeyenler

- **macOS:** gerçek IME ve pano ajana verilemiyor (plan/13). İnsan oturumunda yapılacak; adımlar Kabul'de.
- **Linux Wayland ve XWayland:** P2'de. Tam matris P2'nin işletim sistemi giriş paketinin işi; burada yalnız X11 (Xvfb) koşuldu.
- **Windows'ta iç içe çerçeve:** ölçülmedi. WebView2'yi test kodundan açmak ayrı bir düzenek ister; WebKitGTK'nin Python bağı gibi hazır bir yol yok. E1 kapsamı Linux X11 olarak kondu.
- **İç içe sayfada ev sahibi isteyen pano hücreleri:** zengin metin, resim, dosya, günlükten kopya ve tuşsuz okuma. Bunlar iç içe ölçülmedi, çünkü ev sahibi gerekiyor ve test sayfasında ev sahibi yok.

## Kabul

Linux ve Windows satırları CI koşularıyla kanıtlı. macOS satırı açık. Sahibin bir oturumda yapacakları:

1. **Giriş yöntemleri:** Türkçe Q, Türkçe F, Japonca (Romaji), Çince Pinyin (Basitleştirilmiş), Korece 2-Set.
2. **IME hücreleri:** her giriş yönteminde `crates/s11-ime/src/corpus.rs`'teki beş cümle. Besteleyen yöntemlerde ayrıca:
   - "return": yazım sırasında Return göndermez;
   - "cancel": Esc metin bırakmaz.

   Hepsi iletişim kutusunda, yazma kutusunda ve GPUI alanında yazılır.
3. **Pano hücreleri:** her yerde dört dilde yapıştır, kopyala, kes, geri al ve Shift+F10 menüsü. Yazma kutusunda ayrıca zengin metin, resim, dosya ve günlükten kopya.
4. **Kayıt:** `spikes/y78ybh/macos.md` dosyasına, bu rapordaki tablolar biçiminde. Her hücre için yeşil ya da kırmızı; kırmızıysa kutuda kalan metin. Kırmızı hücrelerin ekran kaydı dosyanın yanına.

## Yeniden koşmak için

Hücreler yalnız pencereyi öne getirebilen ve giriş yöntemleri kurulu bir CI makinesinde koşuyor (`CI=true`, `FAUSTIAN_TEST_MAY_ACTIVATE=1`, `FAUSTIAN_TEST_IME=1`). Sahibin makinesinde değil.

- **Linux:** `gh workflow run s1-ime.yml --ref v3`. İş `ci/ime/run-linux.sh`'i koşuyor; tablolar çıktı dosyaları arasında (`matrix.json`, `clip.json`, `nested.json` ve `*.summary.json`).
- **Windows:** `gh workflow run faustian-app.yml --ref v3 -f jobs=ime-windows`. Çıktı dosyaları `faustian-app-ime-windows` adıyla.
