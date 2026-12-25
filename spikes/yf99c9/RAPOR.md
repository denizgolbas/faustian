# T-0.1 raporu: test sürücüsü (driver) denemesi

Madde: yf99c9 (üst: 37fmyg; plan/10-testing.md §2.4 "yol A", §8 T-0.1; UI-S1.10). Kod: `crates/t01-driver`. CI: `.github/workflows/t01-driver.yml`. Temel: köprü v0 (wqeph2, `crates/s1-bridge`); Linux adası `s1_island_linux::host` olduğu gibi kullanıldı. PR #166; iki bağımsız inceleme turu (Uşak 102) bu sürümü biçimlendirdi.

## Soru

Ürün (yerel GPUI kabuğu + web adası) testlerden, gerçek fare ve klavye olmadan ve hiçbir pencere öne gelmeden sürülebilir mi? Bir otomasyon soketi `query`, `click`, `type`, `wait_for`, `island.eval` yapabiliyor mu; `wait_for` yoklamadan (polling) uygulama olayını bekleyebiliyor mu; web adasına köprü üzerinden ulaşılabiliyor mu; macOS, Windows ve Linux'ta?

## Ne yapıldı

- **Demo uygulama `faustian-t01`**: bir GPUI penceresi; üstte yerel çubuk (düğme `top.start`, sayaç `top.count`, durum `top.status`, metin alanı `top.input`, adanın yazdığı etiket `top.island`), altında web adası (`faustian-island://demo/`, köprü v0, plan CSP'si). `top.start` uygulamanın kendi saatiyle 300 ms süren bir iş başlatır, bitince `job.done` olayını yayar. Adadaki "Selam" düğmesi köprüden `demo.greet` yollar; uygulama bunu yerel etikete yazar. Adadaki `#echo`, `#name`'i yalnız `input` olaylarıyla izler.
- **Sürücü** (cargo özelliği `automation`): `--automation <adres> --automation-home <dizin>`. Adres yalnız loopback olabilir (başka adres: çıkış 2). Uygulama koşucuya (runner) tek bir TCP bağlantısı açar, hiçbir şey dinlemez. İki yön de kendini kanıtlar: uygulama merhabasında geçici evdeki `driver-token`'ı yollar; koşucunun ilk satırı `{"auth": …}` olmalı, içinde koşucunun her başlatmada geçici eve bıraktığı tek kullanımlık belirteç (`runner-token`). Uygulama o dosyayı açılışta okur ve siler; belirteç asla komut satırında ya da ortam değişkeninde değil (aynı kullanıcının başka süreci `ps eww` ile ortamı `remove_var`'dan sonra da görebiliyor). Yanlış ya da eksik belirteç, işaretsiz ev, gerçek `~/.faustian` (`HOME` ve `USERPROFILE`): uygulama hiçbir pencere açmadan çıkar (çıkış 3). Geçici ev macOS/Linux'ta yaratılırken `0700`, dosyaları `0600`; Windows'ta kip yok, çıktı klasörünün erişim listesini miras alır.
- **Çağrılar**: `query`/`tree` (son çizilen karenin öğeleri: `test_id`, rol, metin, pencere koordinatında sınırlar, odak; `tree` adanın penceredeki kökenini de verir), `click` (öğenin ortasına `Window::dispatch_event` ile MouseMove/Down/Up), `type` ve `key` (`Window::dispatch_keystroke`), `wait_for` (koşul: uygulama olayı, öğe metni, öğenin varlığı), `events`, `quit`; ada için `island.query`, `island.click`, `island.type`, `island.wait_for`, `island.eval`.
- **Kayıt**: her yerel öğe `tagged(...)` ile sarılı; içindeki bir `canvas` her karede öğenin sınırlarını kayda yazar. Kökün son çocuğu bir `canvas`; onun boyaması karenin bitişidir (`Core::end_frame`).
- **Yoklamasız bekleme**: uygulamanın tek ön plan görevi bir kanalda uyur. Bir olay neyi değiştirdiğiyle bildirilir: `job.done` bekleyişini yalnız `job.done` adlı olay değiştirebilir, öyleyse yalnız o olayla denetlenir; öğe bekleyişleri yalnız çizilen kareyle. Tek zamanlayıcı son tarihtir; çağrı yanıtlanınca iptal edilir. Yanıt `evals`, `relevant` (koşulu değiştirebilecek uyanmalar), `events` ve `frames` (bekleyiş boyunca tüm olaylar ve kareler) taşır. Senaryo `evals == 1 + relevant` ister ve adımdaki olay ve kare sayısına üst sınır koyar: olay yoluyla yoklayan ya da kare yeniden çizen bir yoklayıcı da kırmızı.
- **Kare hızı sınırı kapalı (yalnız sürücü altında)**: GPUI 0.3.0 etkin olmayan pencereyi (`inactive_frame_interval`), Düşük Güç kipini ve ısınmayı 33,3 / 33,3 / 16,7 ms'de bir kareyle sınırlar. Otomasyon derlemesi bunları `None` yapar (aşağıda Bulgu 3).
- **Ada yolu**: sürücü isteği köprü v0 isteğine (`drv.query`, `drv.click`, `drv.type`, `drv.wait`) çevrilir, barındırıcı → sayfa yoluyla (wry `evaluate_script`) gider; yanıt `window.ipc` → `Session::receive` → sürücü. Sayfa tarafı `assets/driver.js`; yalnız otomasyon derlemesinde ve `sys.hello` `test: true` ile yanıtlandıktan sonra konur. `island.wait_for` sayfada `MutationObserver` ve `input` olaylarıyla bekler; `evals`, `changes` sayar. `island.eval`: CSP `eval`'i yasaklıyor; kod `evaluate_script` ile girer, sonuç `drv.evalResult` olarak, her çağrıya özgü rastgele bir nonce ile döner. Her ada çağrısının uygulamada bir son tarihi var (öntanımlı 10 s; `deadline_ms` ile kısaltılabilir): yanıt gelmezse `island_timeout`. Köprünün hız sınırı (saniyede 500 sayfa iletisi) bir iletiyi okumadan atarsa o an uçuştaki her ada çağrısı `rate_limited` hatasıyla biter, sessizce kaybolmaz; sınır gevşetilmedi.
- **Koşucu `t01-drive`** (özellik `runner`): geçici ev + belirteçler, dinleyici, uygulamayı başlatır (macOS'ta `open -g -j -n` ile), senaryoyu koşar, `report.json` yazar. Dinleyici yanlış merhabalı ya da sessiz bağlantıları atlar ve uygulama girince kapanır. `--repeat N` her turda yeni bir uygulama. `quit` denetimi sürecin bittiğini okur (doğrudan başlatmada çıkış kodu 0; `open` ile başlatılan uygulama koşucunun çocuğu değil, orada kqueue `NOTE_EXIT` ile yalnız bitiş). `--refusals` beş ret denetimi koşar.
- **Her denetimin süre sınırı var** (`scenario::limit`; çoğu 2,5 s, uygulamadaki 10 s son tarihlerin çok altında): bir son tarihin kurtardığı adım geçti sayılmaz.
- **Öz sınama** (`test-hooks`, `--mutate`): 17 kasıtlı hata; `ci/mutations.sh` her birinde o hatayı koruyan denetimin kırmızı olduğunu ister.
- **İşaret denetimi** (`ci/marker.sh`): 19 dize; özelliksiz derlemede hiçbiri yok, otomasyon derlemesinde hepsi var.

## Kısa yanıt

**Evet: Linux ve Windows'ta CI'da, macOS'ta yalnız yerel gizli koşuda.**

- **macOS: yalnız yerel, gizli koşu (bu Mac, Apple M5); CI yok.** Koşu `ci/drive-macos.sh` ile, RULES.md UPDATE 2 yöntemiyle, 8d95ee0'ın koduyla: 3 × 22/22, ret denetimleri 5/5, öz sınama 16/16 (`auth-off` macOS'ta koşulmuyor, aşağıda). LaunchServices örneklerinin hepsi `UIElement` (senaryoda 301 örnek); uygulama hiç öne gelmedi. Kanıt: `spikes/yf99c9/macos-yerel/8d95ee0/`.
- **Linux ve Windows (x64, arm64), CI koşusu 51816771947, baş a3d7245:** dört işte senaryo 3 × 22/22, ret denetimleri 5/5, öz sınama 16/16 (`paced` yalnız macOS'ta), birim testleri yeşil. İşler yine de kırmızı bitti, iki nedenle; ikisi de denetimin kendi hatası, sürücünün değil, ve bir sonraki başta düzeltildi:
  - **clippy (yalnız Windows):** `client.rs`'te iki değişken yalnız unix kodunda değiştiriliyordu (`unused_mut`).
  - **işaret denetimi (dört işte):** özelliksiz derleme temizdi; aranan iki dize yanlış seçilmişti. `TcpStream` bir Rust tür adı: Windows'ta tür adları yalnız `.pdb`'de, `.exe`'de değil, bu yüzden otomasyon derlemesinde "yok" çıktı. Linux'ta ikili gömülü hata ayıklama bilgisi taşır; `TcpStream` ve s1-bridge'in `rate_limited` sayaç alanı özelliksiz derlemede de bu bilgide var. İkisi yerine bu sandığın kendi metin sabitleri aranıyor (`driver-write`, "did not prove itself", ada son tarihinin ve hız sınırı hatasının iletileri); macOS'ta yerel olarak doğrulandı.
  - Düzeltmenin başında (bu raporla aynı itme) yeni bir CI koşusu sonucu gösterecek.

## Sayılar

CI koşusu 51816771947 (baş a3d7245; senaryo, uygulama ve koşucu kodu bir sonraki başla aynı, o baş yalnız iki lint özniteliğini ve `marker.sh`'ı değiştiriyor). Her satır üç tur; aralık en az–en çok. Bağlanma artık pencereden önce (uygulama açılışı + bağlantı + iki yönlü doğrulama); ada hazır ilk turda soğuk açılış (1. tur / 2.–3. tur).

| İşletim sistemi | Denetim | bağlanma (ms) | ada hazır (ms) | `query` ortanca / p95 (ms) | `island.query` ortanca / p95 (ms) | yerel olay bekleyişi: denetim / ilgili olay / tüm olay / kare, ms | öğe bekleyişi: denetim / kare, ms | `island.wait_for`: denetim / değişiklik, ms | art arda, en yavaş tur (ms) | 700'lük patlama: yanıt / `rate_limited` / başka |
|---|---|---|---|---|---|---|---|---|---|---|
| Linux x64 (Xvfb, WebKitGTK) | 3 × 22/22 | 22–58 | 3448 / 477–479 | 0,10–0,18 / 0,16–0,97 | 0,56–0,61 / 2,4–2,6 | 2 / 1 / 1 / 0, 282,8–291,9 | 3 / 2, 315,7–316,0 | 2 / 1, 299,0–300,0 | 16,5–17,6 | 356 / 344 / 0 |
| Linux arm64 (Xvfb, WebKitGTK) | 3 × 22/22 | 25–75 | 3669 / 718–724 | 0,26–0,30 / 0,50–0,52 | 0,91–1,42 / 4,5–6,4 | 2 / 1 / 1 / 0, 273,4–279,1 | 3 / 2, 314,4–315,1 | 2 / 1, 300,0 | 16,4 | 356 / 344 / 0 |
| Windows x64 (WebView2) | 3 × 22/22 | 23–35 | 6800 / 583–676 | 0,32–0,34 / 0,68–0,86 | 0,87–0,90 / 1,5–2,2 | 2 / 1 / 1 / 0, 287,3–294,6 | 3 / 2, 313,3–330,4 | 2 / 1, 299,8–302,1 | 16,5–17,2 | 356 / 344 / 0 |
| Windows arm64 (WebView2) | 3 × 22/22 | 37–41 | 1459 / 587–662 | 0,33–0,43 / 0,44–0,68 | 0,91–0,97 / 1,7–1,9 | 2 / 1 / 1 / 0, 262,9–299,3 | 3 / 2, 298,9–313,6 | 2 / 1, 308,3–311,4 | 30,4–31,2 | 363–371 / 329–337 / 0 |

- Yerel olay bekleyişi her işte her turda 2 denetim, 1 ilgili olay, 1 olay, 0 kare; öğe bekleyişi 3 denetim / 2 kare (`evals == 1 + frames`). 300 ms'lik işin kısa yanı tıklamanın işten önce gelmesi.
- Görünen pencerede (Linux, Windows) `island.query` 1 ms civarı; macOS gizli kipteki ~25 ms Bulgu 4'teki GPUI davranışı.
- Her değer barındırılan koşuculardan; koşudan koşuya oynama beklenir (gnqk3g). Bütçe ölçümü değil.

macOS, yerel gizli koşu, 8d95ee0 (CI değil); üç tur, aralık en az–en çok:

| Ölçü | Değer |
|---|---|
| bağlanma (ms; 1. tur / 2.–3. tur) | 621 / 41–42 |
| ada hazır (ms) | 993 / 229–255 |
| `query` ortanca / p95 (ms) | 0,07–0,17 / 0,10–0,46 |
| `island.query` ortanca (ms) | 24,4–24,7 (yazmadan hemen sonra; Bulgu 4) |
| yerel olay bekleyişi: denetim / ilgili olay / tüm olay / kare, ms | 2 / 1 / 1 / 0, 306–313 |
| öğe bekleyişi (başka çağrı sürerken): denetim / kare, ms | 2 / 1, 314–315 |
| `island.wait_for`: denetim / DOM değişikliği, ms | 2 / 1, 275–276 |
| art arda girdi + bekleyiş, en yavaş tur (ms) | 67,8–76,4 |
| 700 eşzamanlı `island.query`: yanıt / `rate_limited` / başka | 421–423 / 277–279 / 0 |

Önceki baş 62de177'nin CI sayıları (koşu 51792758617) o başın senaryosuna aittir (18 denetim, eski sayaçlar) ve PR geçmişinde duruyor; burada yeniden kullanılmıyor. Bir düzeltme: o raporda Windows arm64 yerel bekleyişin en kısası "262 ms" yazıyordu; ölçülen 261,47 ms'dir.

## Öz sınama

`ci/mutations.sh` her hatayla senaryoyu bir kez koşar; o hatayı koruyan denetim kırmızı değilse ya da raporda her denetim yoksa adım düşer. Ret hataları `t01-drive --refusals` ile koşar.

| Kasıtlı hata | Kırmızı olması gereken denetim | macOS yerel (8d95ee0) |
|---|---|---|
| `poll-wait`: bekleyişler ayrıca 5 ms'de bir denetleniyor | "wait_for app event without polling", "wait_for does not block other calls" | yakalandı |
| `no-wake`: kareler ve olaylar bekleyişleri uyandırmıyor | aynı iki denetim | yakalandı |
| `click-off`: tıklama öğenin 400 px solunda | "native click" | yakalandı |
| `island-mute`: barındırıcı sayfanın yanıtlarını atıyor | "island query", "island type", "island eval" | yakalandı |
| `redraw-poll`: bekleyiş açıkken 5 ms'de bir yeniden çizim | iki yerel bekleyiş denetimi (kare sınırı) | yakalandı |
| `island-poll`: sayfa bekleyişi 40 ms'de bir yokluyor | "island wait_for without polling" | yakalandı |
| `island-poll-counted`: aynı yoklayıcı her yoklamayı DOM değişikliği sayıyor | aynı | yakalandı (8 denetim / 7 değişiklik) |
| `tick-poll`: bekleyiş açıkken 5 ms'de bir `tick` uygulama olayı | "wait_for app event without polling" (olay sınırı) | yakalandı (50 olay) |
| `paced`: kare hızı sınırı açık, son tarihler iptal edilmiyor (inceleme B1'deki eski davranış) | "wait right after input answers at once" | yakalandı (3 s son tarihe kadar açık) |
| `no-shift`: ada dikdörtgenleri pencere koordinatına kaydırılmıyor | "island query" (tam kaydırma) | yakalandı |
| `type-no-events`: `island.type` `input`/`change` olayı yollamıyor | "island type" (`#echo`) | yakalandı |
| `quit-stays`: `quit` yanıtlanıyor, süreç kalıyor | "quit" | yakalandı |
| `eval-any`: açık eval'e nonce'suz yanıt kabul ediliyor | "island eval ignores blind answers" | yakalandı |
| `no-island-deadline`: ada çağrısına son tarih kurulmuyor | "island call without an answer fails by name" | yakalandı |
| `loopback-off` | "non-loopback address refused" | yakalandı |
| `real-home-off` | "real home refused" | yakalandı |
| `auth-off`: uygulama koşucunun belirtecini denetlemiyor | "runner without the app's token refused" | macOS'ta koşulmuyor: hata açıkken uygulama penceresini açar ve bu başlatma `open -g -j`'den geçmez. Linux/Windows CI'da koşar; denetim her işletim sisteminde aynı kod. İnceleyici bunu macOS'ta `open` ile koştu ve yakaladı. |

`paced` yalnız macOS'ta koşulur: kayıp kare bir macOS hatası. Gizli pencereye sistem kare istemez, GPUI'nin ertelediği kareyi başka bir şey uygulamayı uyandırmadıkça kimse çizmez. Linux ve Windows'ta platform bir sonraki kareyi kendisi ister (en geç 33 ms sonra); orada sınır kare kaybettirmez.

Koşucu tarafında iki hata birim testleriyle yakalanıyor (uygulama hatası değil, `--mutate` ile ekilemez): merhaba işaretinin denetlenmemesi (`wrong_token_or_marker_is_refused`) ve geçici evin herkese okunur olması (kip denetimi, `calls_match_replies_by_id_in_any_order`). İlki etkide eşdeğer: işaret denetimi kalksa da belirteç denetimi yabancı bağlantıyı reddeder.

## Bulgular (sayıdan bağımsız)

1. **GPUI 0.3.0'ın genel API'si yetiyor.** `Window::dispatch_event` ve `dispatch_keystroke` herkese açık; olay, işletim sistemi olayının çeviriden sonraki yolundan giriyor. Öğe ağacı için genel yol yok (`debug_selector` yalnız `test-support` ile); her öğe bir `canvas` ile kendi sınırlarını yazıyor. Ürün için: her denetimin `test_id`'si aynı yardımcıdan geçmeli.
2. **Girdi kök görünüme kira (lease) olmadan verilmeli**: `AsyncApp::update_window` (kök `AnyView` olarak); `WindowHandle<V>::update` içinden verilirse görünüm kendini yeniden kiralar.
3. **Etkin olmayan pencerede kare kaybı (inceleme B1).** GPUI 0.3.0 etkin olmayan pencerenin karelerini 33,3 ms aralıkla sınırlar ve sınırın içine düşen kareyi erteler. Gizli macOS penceresine sistem kare istemediği için ertelenen kare, başka bir şey uygulamayı uyandırana kadar çizilmez. Eski sürümde bazı adımlar ancak önceki bir bekleyişin iptal edilmemiş son tarihi uygulamayı uyandırınca, ~8,4 s sonra geçiyordu. Düzeltme: sürücü altında üç sınır `None`; son tarihler yanıtla iptal; her denetimin süre sınırı; art arda girdi + bekleyiş denetimi ve eski davranışı geri getiren `paced` hatası.
   - **UI kabuğu maddesi için not:** gizli ya da hiç etkin olmamış bir **ürün** penceresinde de aynı erteleme var. Ürün o pencerede bir değişikliği çizdirecekse bir sonraki kareyi kendisi istemeli ya da sınırı o pencere için açmalı.
   - **Ölçüm için sonuç:** sürücü altında sınır kapalı. Etkin olmayan bir ürün penceresi saniyede en çok ~30 kare çizer ve değişiklikleri birleştirir; otomasyon derlemesi her değişikliği hemen çizer, Düşük Güç kipinde ve ısınmada da. Bu yüzden sürücü altında ölçülen kare sayıları ve değişiklikten kareye süreler etkin olmayan pencerede ürünün değil, ve kare hızı sınırının hataları sürücü altında görünmez. İnceleyicinin ölçümü: aynı yazılan metne sınır açıkken 15., sürücü altında 17. karede ulaşılıyor.
4. **macOS'ta `island.query` ~25 ms: GPUI'nin yazılan girdiden sonra 1 s boyunca her kareyi sunması** (InputRateTracker'ın sürdürmesi), WebKit değil. İnceleyicinin ölçümü: hiç girdi yokken 0,48 ms (ikinci turda 0,84), yazmadan sonraki 0,9 s içinde 24,9 ms (24,7), sonra 0,2 ms (0,4). Senaryo `island.query`'yi yerel yazmanın hemen ardından ölçtüğü için o pencereyi ölçüyor. Önceki rapordaki "ilk çağrı hızlı, sonrakiler yavaş" yorumu ters ve yanlıştı.
5. **Gizli adanın sayfası, barındırıcıdan bir süre ileti gelmeyince duruyor (macOS).** İnceleyicinin denemesinde sayfadaki 8 s'lik bir zamanlayıcı ancak barındırıcı yeniden konuşunca çalıştı. Dondurma ve zamanlayıcılarla ilgili maddeler (8vqsp0) için önemli: gizli bir adada sayfa saatine güvenilemez. Senaryodaki 300 ms'lik sayfa zamanlayıcısı bundan etkilenmiyor (ada o sırada trafik alıyor).
6. **Özelliksiz derlemede ne var, ne yok.**
   - **Yok:** soket ve bağlantı, sürücü komutları, sayfa betiği (`driver.js`), belirteç ve geçici ev denetimleri, öğe kaydı (`tagged` canvas'ları ve kare sonu canvas'ı), olay kaydı, bekleme motoru, ada son tarihleri. `ci/marker.sh` bunu 19 dizeyle gösteriyor (yalnız bu sandığın metin sabitleri; ilk sürümdeki iki tür adı dizesinin neden yanlış olduğu yukarıda, Kısa yanıt). İnceleyicinin `nm`'si: `core`, `conn`, `proto`, `mutate` modüllerinden simge yok.
   - **Kalan, etkisiz:** `page::policy`'deki `drv` dizesi (otomasyonsuz dalda kullanılmıyor), test kimlikleri ve olay adları (`top.start`, `job.done`; `tagged` ve `emit` otomasyonsuz derlemede hiçbir şey yapmayan işlevler, dizeleri yine de ikilide). `--automation` tanınmıyor (çıkış 2).
7. **`island.eval` ve CSP:** sayfanın CSP'si `eval`'i yasakladığı için kod köprünün barındırıcı → sayfa yolunun kendisiyle (`evaluate_script`) girer; sonuç köprüden döner. Bu yol yalnız otomasyon derlemesinde var.
8. **Sayfa sürücünün yanıtlarını değiştirebilir (sınır; koordinatörün kararıyla yeniden kapsamlandı).** Sürücü betiği sayfanın kendi JavaScript dünyasında çalışıyor. Nonce, sayfanın körlemesine (istenmemiş) yolladığı eval yanıtlarını reddediyor; "island eval ignores blind answers" denetimi yalnız bunu gösteriyor. Ama `JSON.stringify`'ı ya da `window.webkit.messageHandlers.ipc.postMessage`'ı saran bir sayfa nonce'u görür ve **her** `island.*` yanıtını değiştirebilir; inceleyici iki yolla da eval yanıtını "FORGED" yaptı. Bu denemede kapatılmadı.
   - **Ürünün sürücüsü için gereksinim (bu denemeden sonraki madde):** sürücü betiği yalıtılmış bir JavaScript dünyasında çalışmalı (WKWebView içerik dünyası, WebView2 ve WebKitGTK karşılıkları), ve testler güvenmedikleri bir sayfayı asla sürmemeli.
9. **Ada girdisi DOM düzeyinde:** `island.click` `el.click()`, `island.type` `InputEvent` yollar (`isTrusted` false). Gerçek klavye, IME ve yerel ↔ ada odak geçişi bu yolla sınanamaz; plan/10'un C takımına kalır.
10. **Bağlantı yönü:** uygulama koşucunun loopback adresine bağlanıyor; koşucu dosya yoklamıyor, `open -g -j` ile başlatılan uygulama da aynı yoldan ulaşıyor. Plan "yerel soket ya da adlandırılmış boru" diyordu; Rust std'de Windows için ikisi de yok. Ürüne geçerken değerlendirilmeli.
11. **Windows'ta kopyalanmış soket tutamacı**, özgün tutamaçta kaldırılan okuma süresini tutuyordu; öz sınama buldu, süre artık okuyucunun kendi tutamacında kurulup kaldırılıyor.
12. **Linux adası olduğu gibi kullanıldı** (`s1_island_linux::host`); macOS ve Windows için wry çocuk web görünümü (`build_as_child`).

## PR #154 (rmt1nm) ve PR #156 (c1ef6v) için

- **#154'ün uyku lint'i** (`ci/sleep_lint.py`, artık v3'te): bu sandıkta bulgu yok. Uygulamanın 300 ms işi, son tarih zamanlayıcıları ve kasıtlı hataların 5 ms zamanlayıcıları uygulama kodunda, test kodunda değil.
- **#156, T-1.8 B2/B3:** gerçek ürün penceresi ister (sohbet adası, hub, ilk açılış). Sürücü ölçüm yollarını veriyor, ama demo uygulama o ürün değil; B2/B3 burada ölçülmedi. Bulgu 3'ün ölçüm sonucu B2/B3 için de geçerli: etkin olmayan pencerede kareden kareye süreler sürücü altında ürünün değil.
- **#156'nın `RepeatGate`'i için koşucu:** evet, `t01-drive --repeat N` o koşucu olabilir (her turda yeni uygulama, tur başına `report-N.json`). Eksik: uygulamanın içinde `faustian-watchdog` ve sürücünün duraklamaları vermesi (ör. `watchdog.stalls`).

## Açık kalanlar

- **macOS CI'da hiç koşmadı.** İş akışının macOS işi yalnız v3'e itmede ya da elle koşuyor; birleşmeden önce macOS kanıtı yalnız yerel gizli koşu. Bu yüzden "macOS, Windows ve Linux'ta çalışıyor" ve "üç işletim sisteminde denemenin kendi testleri geçiyor" kutuları açık.
- Sürücü betiğinin yalıtılmış JS dünyası (Bulgu 8): ürünün sürücüsüne gereksinim olarak bırakıldı.
- İncelemenin engellemeyen notları, açık: sessiz bir yabancı bağlantı koşucunun kabul döngüsünü 5 s, uygulamanın auth satırı beklemesini 10 s tutar; ikisi uygulamadan önce gelirse koşu düşebilir. Hız sınırı denetimi en az bir `rate_limited` ister; çok yavaş bir koşucuda 700 çağrı bir saniyeden uzun sürerse hiç düşmez ve denetim kırmızı olur. Köprüyü taşıran bir sayfa uçuştaki her ada çağrısını `rate_limited` yapar (açık, sessiz değil).
- `screenshot`, `scroll`, `drag`, `clock.advance` yapılmadı; kabul ölçütlerinde yok.
- Linux'ta yalnız X11 (Xvfb, pencere yöneticisi yok); mutter/kwin ve XWayland koşulmadı.
- Gerçek ürün penceresi yok: sürücünün ürüne taşınması T-1.4'ün (amv2br) işi.
