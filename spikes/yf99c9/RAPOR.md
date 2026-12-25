# T-0.1 raporu: test sürücüsü (driver) denemesi

Madde: yf99c9 (üst: 37fmyg; plan/10-testing.md §2.4 "yol A", §8 T-0.1; UI-S1.10). Kod: `crates/t01-driver`. CI: `.github/workflows/t01-driver.yml`. Temel: köprü v0 (wqeph2, `crates/s1-bridge`); Linux adası `s1_island_linux::host` olduğu gibi kullanıldı.

## Soru

Ürün (yerel GPUI kabuğu + web adası) testlerden, gerçek fare ve klavye olmadan ve hiçbir pencere öne gelmeden sürülebilir mi? Bir otomasyon soketi `query`, `click`, `type`, `wait_for`, `island.eval` yapabiliyor mu; `wait_for` yoklamadan (polling) uygulama olayını bekleyebiliyor mu; web adasına köprü üzerinden ulaşılabiliyor mu; macOS, Windows ve Linux'ta?

## Ne yapıldı

- **Demo uygulama `faustian-t01`**: bir GPUI penceresi; üstte yerel çubuk (düğme `top.start`, sayaç `top.count`, durum `top.status`, metin alanı `top.input`, adanın yazdığı etiket `top.island`), altında web adası (`faustian-island://demo/`, köprü v0, plan CSP'si). `top.start` uygulamanın kendi saatiyle 300 ms süren bir iş başlatır, bitince `job.done` olayını yayar. Adadaki "Selam" düğmesi köprüden `demo.greet` yollar; uygulama bunu yerel etikete yazar.
- **Sürücü** (cargo özelliği `automation`): `--automation <adres> --automation-home <dizin>` ile uygulama koşucuya (runner) loopback TCP üzerinden bağlanır, ilk satırda belirteci (token) yollar. Belirteç ve `.faustian-scratch` işareti koşucunun kurduğu geçici evde durur; işaret yoksa ya da ev gerçek `~/.faustian` ise uygulama otomasyonu reddeder.
- **Çağrılar**: `query`/`tree` (son çizilen karenin öğeleri: `test_id`, rol, metin, pencere koordinatında sınırlar, odak), `click` (öğenin ortasına `Window::dispatch_event` ile MouseMove/Down/Up), `type` ve `key` (`Window::dispatch_keystroke`), `wait_for` (koşul: uygulama olayı, öğe metni, öğenin varlığı), `events`, `quit`; ada için `island.query`, `island.click`, `island.type`, `island.wait_for`, `island.eval`.
- **Kayıt**: her yerel öğe `tagged(...)` ile sarılı; içindeki bir `canvas` her karede öğenin sınırlarını kayda yazar. Kökün son çocuğu bir `canvas`; onun boyaması karenin bitişidir (`Core::end_frame`).
- **Yoklamasız bekleme**: uygulamanın tek ön plan görevi bir kanalda uyur; koşucudan gelen istek, adanın iletisi ve uygulamanın işi aynı kanala düşer. Bir `wait_for` kurulurken bir kez, sonra yalnız bir kare çizildiğinde ya da uygulama olayı yayıldığında yeniden denetlenir. Tek zamanlayıcısı son tarihtir. Yanıt `evals` (denetim sayısı) ve `wakes` (bekleme süresince gelen kare + olay) taşır; yoklama yoksa `evals == 1 + wakes` tam olarak tutar. Senaryo bunu denetliyor.
- **Ada yolu**: sürücü isteği köprü v0 isteğine (`drv.query`, `drv.click`, `drv.type`, `drv.wait`) çevrilir, sayfaya köprünün barındırıcı → sayfa yoluyla (wry `evaluate_script`, `window.__faustian.receive`) gider; yanıt sayfadan `window.ipc` → `Session::receive` → sürücü. Sayfa tarafı `assets/driver.js`; yalnız otomasyon derlemesinde ve sayfanın `sys.hello`'su `test: true` ile yanıtlandıktan sonra barındırıcı onu sayfaya koyar. `drv` alanı yalnız otomasyon derlemesinin izin listesinde. `island.wait_for` sayfada `MutationObserver` ve `input` olaylarıyla bekler, zamanlayıcısı yalnız son tarih. `island.eval`: CSP `eval`'i yasaklıyor; kod barındırıcının `evaluate_script`'iyle girer, sonucu köprüden `drv.evalResult` olarak döner.
- **Koşucu `t01-drive`** (özellik `runner`): geçici ev + belirteç, dinleyici, uygulamayı başlatır (macOS'ta `open -g -j -n` ile), senaryoyu koşar, `report.json` yazar. `--repeat N` her turda yeni bir uygulamayla aynı senaryoyu koşar.
- **Öz sınama** (`test-hooks`, `--mutate`): dört kasıtlı hata; `ci/mutations.sh` her birinde o hatayı koruyan denetimin kırmızı olduğunu ister.
- **İşaret denetimi** (`ci/marker.sh`): özelliksiz derlenen uygulamada sürücünün işareti (`faustian-driver-v0`), `__faustianDriver` ve `drv.evalResult` yok; otomasyon derlemesinde üçü de var.


## Kısa yanıt

**Evet: Linux ve Windows'ta CI'da, macOS'ta yalnız yerel gizli koşuda.** Aynı 18 denetimlik senaryo her işletim sisteminde üç turda (her tur yeni bir uygulama) 18/18 geçti; dört kasıtlı hatanın dördü de kendi denetimini kırmızıya çevirdi; özelliksiz derlemede sürücü yok.

- **Linux** (Xvfb, pencere yöneticisi yok; WebKitGTK), x64 ve arm64: CI koşusu 51792758617, commit 62de177.
- **Windows** (WebView2), x64 (windows-2025) ve arm64 (windows-11-arm): aynı koşu.
- **macOS: yalnız yerel, gizli koşu (bu Mac, Apple M5); CI yok.** İş akışının macOS işi pull_request'te koşmuyor (yalnız v3'e itmede ya da elle). Yerel koşu `ci/drive-macos.sh` ile, RULES.md UPDATE 2 yöntemiyle, 62de177'nin koduyla: 3 × 18/18, öz sınama 4/4. LaunchServices örneklerinin hepsi `UIElement`; uygulama hiç öne gelmedi (346 örnek; öz sınama turlarında 45–2948 örnek). Kanıt: `spikes/yf99c9/macos-yerel/62de177/`.
- **Yoklama yok:** yerel bekleyiş her işletim sisteminde, her turda 2 denetim / 1 uyanma (`evals == 1 + wakes`) ile bitti; 300 ms'lik işin bitişini bekledi (261–314 ms; iş tıklamayla başladığı için 300'ün biraz altı olabiliyor). Yoklayan hata (`poll-wait`, 5 ms'de bir denetim) aynı bekleyişte 38–58 denetim / 1 uyanma verdi ve denetim kırmızı oldu. Ada bekleyişi (`MutationObserver`) her yerde 2 denetimle 285–313 ms bekledi.
- **Ada köprü üzerinden:** `island.query/click/type/wait_for/eval` köprü v0 üstünden geçti; adadaki tıklamanın yolladığı `demo.greet` yerel etikete ulaştı ve uygulama olayı olarak beklendi.

## Sayılar

Kaynak: CI koşusu 51792758617 (commit 62de177, dört iş de bitti ve yeşil); macOS bu Mac'te yerel gizli koşu, aynı commit (CI değil). Her satır üç tur; aralık üç turun en azı–en çoğu. Bağlanma ve ada hazır ilk turda soğuk açılış (1. tur / 2.–3. tur).

| İşletim sistemi | Yer | Denetim | bağlanma (ms) | ada hazır (ms) | `query` ortanca / p95 (ms) | `island.query` ortanca / p95 (ms) | yerel `wait_for`: denetim / uyanma, ms | `island.wait_for`: denetim, ms |
|---|---|---|---|---|---|---|---|---|
| Linux x64 (Xvfb, WebKitGTK) | CI ubuntu-24.04 | 3 × 18/18 | 2348 / 442–450 | 3000 / 699–706 | 0,30–0,35 / 0,33–0,65 | 0,72–0,75 / 3,2–3,4 | 2 / 1, 281–285 | 2, 298–300 |
| Linux arm64 (Xvfb, WebKitGTK) | CI ubuntu-24.04-arm | 3 × 18/18 | 2903 / 509–511 | 3741 / 701–703 | 0,22–0,30 / 0,35–0,87 | 0,80–0,82 / 3,9–4,4 | 2 / 1, 283–286 | 2, 299–300 |
| Windows x64 (WebView2) | CI windows-2025 | 3 × 18/18 | 217 / 115–123 | 7424 / 597–636 | 0,33–0,35 / 0,63–0,95 | 0,85–0,91 / 1,5–1,9 | 2 / 1, 278–305 | 2, 300–301 |
| Windows arm64 (WebView2) | CI windows-11-arm | 3 × 18/18 | 137 / 98–101 | 1489 / 493–568 | 0,30–0,34 / 0,43–0,59 | 0,90–0,94 / 1,8–1,9 | 2 / 1, 262–291 | 2, 306–313 |
| macOS 26.5.1 (WKWebView), gizli | **yerel, CI değil** (Apple M5) | 3 × 18/18 | 1425 / 225–333 | 2189 / 458–607 | 0,28–1,13 / 2,9–6,3 | **22,7–24,7 / 27–38** | 2 / 1, 309–314 | 2, 285–301 |

- **bağlanma**: koşucunun başlangıcından uygulamanın merhaba satırına (uygulama açılışı, pencere, bağlantı).
- **ada hazır**: koşucunun başlangıcından `island.attached` olayına (sayfa yüklendi, `sys.hello`, `driver.js` kondu). Windows x64'ün ilk turu WebView2 ortamının ilk kurulumu (wqeph2 sorun 9 ile aynı).
- **`query`**: koşucu ↔ uygulama gidiş-dönüş, 50 örnek. **`island.query`**: koşucu ↔ uygulama ↔ sayfa, 50 örnek.
- **macOS gizli kipte `island.query` ~25 ms**: ilk çağrı 0,3–0,6 ms, sonrakiler 22–25 ms ortanca. Aynı turlarda yerel `query` 1 ms altında; fark ada yolunda. Neden ölçülmedi (gizli pencerede WebKit kısıtlaması olabilir, doğrulanmadı). Linux ve Windows'ta görünen pencerede ortanca 1 ms altı.
- Her değer barındırılan koşuculardan; koşudan koşuya oynama beklenir (gnqk3g). Bütçe ölçümü değil.

## Öz sınama (CI, dört iş; macOS yerel)

`ci/mutations.sh` her hatayla senaryoyu bir kez koşuyor; o hatayı koruyan denetim kırmızı değilse ya da raporda 18 denetim yoksa adım düşüyor. Dört işte de dördü yakalandı:

| Kasıtlı hata | Beklenen kırmızı | CI'da gerçekte kırmızı olanlar (dört işte) |
|---|---|---|
| `poll-wait`: bekleyişler ayrıca 5 ms'de bir denetleniyor | "wait_for app event without polling" | yalnız o (38–58 denetim / 1 uyanma) |
| `no-wake`: kareler ve olaylar bekleyişleri uyandırmıyor | "wait_for app event without polling", "wait_for does not block other calls" | ikisi + "island attached", "native click", "island click reaches host over bridge", 1–2 yazma denetimi |
| `click-off`: tıklama öğenin 400 px solunda | "native click" | o + ona bağlı 4 denetim |
| `island-mute`: barındırıcı sayfanın sürücü yanıtlarını atıyor | "island query", "island type", "island eval" | altı ada denetimi |

İşaret denetimi (`ci/marker.sh`, dört işte): özelliksiz derlemede `faustian-driver-v0`, `__faustianDriver`, `drv.evalResult` 0 kez; otomasyon derlemesinde 1, 3 ve 2 kez. İlk CI koşusunda (7b9adaa) bu denetim gerçek bir sızıntı buldu: `drv.evalResult` özelliksiz derlemede bir `match` kolunda kalmıştı; düzeltildi.

Öz sınama bir koşucu hatası da buldu: koşucu merhaba için konduğu 10 s okuma süresini özgün soket tutamacında kaldırıyordu; Windows'ta okuyucu iş parçacığının kopya tutamacı süreyi tutuyordu ve 10 s sessiz kalan ilk bekleyişte bağlantı "kapandı" sanılıyordu (yalnız `no-wake` ile görüldü). 62de177'de süre okuyucunun kendi tutamacında kuruluyor ve kaldırılıyor; bağlantı kapandıktan sonraki çağrılar beklemeden düşüyor.

## CI koşuları (yalnız t01-driver, bitmiş koşular)

| Koşu | Commit | Sonuç | Ne gösterdi |
|---|---|---|---|
| 51780338442 | 7b9adaa | kırmızı | Windows x64/arm64: işaret denetimi `drv.evalResult`'u özelliksiz derlemede buldu (senaryo bu adım yüzünden koşmadı); Linux: clippy (`Parent` kullanılmıyor) |
| 51785578448 | 31e104b | kırmızı | Windows x64 ve arm64 yeşil (3 × 18/18, öz sınama 4/4); Linux arm64 clippy (kullanılmayan içe aktarma), senaryo 3 × 18/18; Linux x64 iptal (yeni itme) |
| **51792758617** | **62de177** | **yeşil** | Dört iş: clippy, birim testleri, işaret, 3 × 18/18, öz sınama 4/4 |

Aynı commit'te `s1-island-linux` (x86_64 dahil) yeşil.

## Bulgular (sayıdan bağımsız)

1. **GPUI 0.3.0'ın genel API'si yetiyor.** `Window::dispatch_event` ve `dispatch_keystroke` herkese açık; olay, işletim sistemi olayının çeviriden sonraki yolundan giriyor (vuruş kutuları, odak yolu, `on_click`, `on_key_down`). Öğe ağacı için GPUI'nin genel bir yolu yok (`debug_selector` yalnız `test-support` özelliğiyle); burada her öğe bir `canvas` ile kendi sınırlarını yazıyor. Ürün için: her denetimin `test_id`'si aynı yardımcıdan geçmeli (plan/10 §2.4 kuralı).
2. **Girdi kök görünüme kira (lease) olmadan verilmeli.** `WindowHandle<V>::update` içinden `dispatch_event` çağrılırsa görünümün kendi dinleyicileri aynı varlığı yeniden kiralamaya çalışır; sürücü `AsyncApp::update_window` (kök `AnyView` olarak) kullanıyor.
3. **macOS gizli kip:** gösterilmeyen pencere kendiliğinden kare çizmiyor (wqeph2 sorun 4 ile aynı kök). Sürücü her işten sonra bir kareyi elle çizdiriyor (`mac_pump.rs`, wqeph2'nin `FramePump`'ının iki çağrısı). Bu olmadan `click` son karenin vuruş kutularına düşer, metin bekleyişleri bir sonraki kareyi hiç görmez.
4. **`island.eval` ve CSP:** sayfanın CSP'si `eval`'i yasakladığı için kod sayfaya köprü iletisiyle değil, köprünün barındırıcı → sayfa yolunun kendisiyle (`evaluate_script`) girer; sonuç köprüden döner. Bu yol yalnız otomasyon derlemesinde var.
5. **Ada girdisi DOM düzeyinde:** `island.click` `el.click()`, `island.type` `InputEvent` yollar (`isTrusted` false). Gerçek klavye, IME ve yerel ↔ ada odak geçişi bu yolla sınanamaz; plan/10'un C takımına (işletim sistemi girdisi) kalır.
6. **Bağlantı yönü:** soket dosyası yerine uygulama koşucunun loopback adresine bağlanıyor. Böylece koşucu hiçbir dosyayı yoklamıyor ve macOS'ta `open -g -j` ile başlatılan uygulama da aynı yoldan ulaşıyor. Plan "yerel soket ya da adlandırılmış boru" diyordu; Rust std'de Windows için ikisi de yok, loopback TCP + sahibine özel geçici evdeki belirteç seçildi. Ürüne geçerken değerlendirilmeli.
7. **Linux adası olduğu gibi kullanıldı** (`s1_island_linux::host`); macOS ve Windows için wry çocuk web görünümü (`build_as_child`) yeniden yazıldı (~120 satır). macOS'ta `NativeView` kullanılmadı; sürücü için gerekmedi.

## PR #154 (rmt1nm) ve PR #156 (c1ef6v) için

- **#154'ün uyku lint'i:** bu sandığın test kodunda sabit uyku yok; bekleyişler kanal `recv_timeout` / soket okuması. Uygulamanın kendi 300 ms işi ve son tarih zamanlayıcıları uygulama kodunda (test kodu değil). `ci/drive-macos.sh` örnekleme döngüsündeki 50 ms bekleme bir CI betiği, Rust/JS test kodu değil.
- **#156, T-1.8 B2/B3:** B2 (görünen sohbet canlı: başlatmadan sohbet çizilip yazı kutusu girdi kabul edene kadar) ve B3 (ilk açılıştan ilk kareye) gerçek ürün penceresi ister: sohbet adası, hub, ilk açılış. Sürücü ölçüm yollarını veriyor (uygulama olayına `wait_for`, kareye bağlı metin/varlık bekleyişi, `island.wait_for`; `connect_ms`/`attached_ms` gibi zaman damgaları), ama demo uygulama o ürün değil; B2/B3 bu maddede ölçülmedi.
- **#156'nın `RepeatGate`'i için koşucu:** evet, `t01-drive` o koşucu olabilir. `--repeat N` aynı senaryoyu her turda yeni bir uygulamayla N kez koşuyor ve tur başına `report-N.json` yazıyor. Eksik olan tek parça: uygulamanın içinde `faustian-watchdog`'un çalışması ve sürücünün onun duraklamalarını vermesi (ör. `quit`'ten önce bir `watchdog.stalls` çağrısı); koşucu turların duraklama listelerini `RepeatGate`'e verir. #156 birleşmediği ve ürün arayüz sandığı olmadığı için bağlanmadı.

## Açık kalanlar

- **macOS CI'da hiç koşmadı.** İş akışında macOS işi var ama yalnız v3'e itmede ya da elle koşuyor; birleşmeden önce macOS kanıtı yalnız yerel gizli koşu. Bu yüzden "macOS, Windows ve Linux'ta çalışıyor" ve "üç işletim sisteminde denemenin kendi testleri geçiyor" kutuları açık.
- `screenshot`, `scroll`, `drag`, `clock.advance` (plan/10 §2.4'ün listesi) yapılmadı; kabul ölçütlerinde yok.
- Linux'ta yalnız X11 (Xvfb, pencere yöneticisi yok) oturumu CI'da; mutter/kwin ve XWayland oturumları (wqeph2'nin `matrix.sh`'ı) bu maddede koşulmadı.
- Gerçek ürün penceresi yok: sürücü demo uygulamada; ürün sandığına taşınması T-1.4'ün (amv2br) işi.
