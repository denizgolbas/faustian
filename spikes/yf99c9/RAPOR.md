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

(Sonuçlar ve sayılar CI koşusundan sonra.)
