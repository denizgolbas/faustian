# S3 raporu: bugünkü kabuk ve altı sohbet, bölme başına ayrı web görünümünde (psd1cs)

Madde: psd1cs (üst: 37fmyg, P0 denemeleri). Alt işler UI-S3.1 … UI-S3.6. Kod: `crates/s3-chats` (köprü v0, `crates/s1-bridge`, üzerine). CI: `.github/workflows/s3-chats.yml`. PR: denizgolbas/faustian #169. Ek: [`v2-sayfa-notlari.md`](v2-sayfa-notlari.md) (v2 sayfalarının tek başına ne okuduğu, ne yolladığı). Windows kökeni kararı sonradan ayrı PR'la (`fix/origin-localhost`) uygulandı; #169'daki yama dosyası (`origin-localhost.patch`) o PR'da kaldırıldı (§1, "Karar ve uygulama").

**macOS sonradan ölçüldü: [`RAPOR-macos.md`](RAPOR-macos.md)** (ikinci adım, PR #173; bir GitHub macOS koşucusunda). Aşağıda "macOS ölçülmedi" diyen her yer bu raporun yazıldığı anı anlatır.

Bütün sayılar tek bir CI koşusundan: `s3-chats` koşusu 51790580213, commit c6f1388 (GitHub'ın barındırdığı koşucular: `ubuntu-24.04`, `ubuntu-24.04-arm`, `windows-2025`, `windows-11-arm`). **macOS'ta hiçbir şey ölçülmedi ve koşulmadı**: bu denemenin macOS barındırıcısı yok (aşağıda "Ölçülmeyenler"). Bu Mac'te yalnız derleme, birim testleri ve ekransız Linux kapsayıcısında işlev denemesi yapıldı; oradan hiçbir sayı bu rapora girmedi.

**Düzeltmeler (#169'un bağımsız incelemesinden; `fix/origin-localhost` PR'ında yapıldı, sayılar yine 51790580213 koşusunun kayıtlarından):**

1. §7: kaydırmanın ilk 20 s'lik geçişinde sayfanın "200 öğe daha çiz" yolu **hiç çalışmadı** (kayıtlarda `turns 0`, çizili öğe 200'de kaldı); rapor çalıştığını söylüyordu. O yol yalnız ikinci adımda, topluca çalıştı. §7 buna göre yeniden yazıldı.
2. Donuktan canlıya Windows aralığı **229–255 ms** (236–255 değil): 236,0 arm64'ün ortancasıydı, en küçük değer 229,4 ms.
3. §5 özet tablosundaki "2.–6. ada" sütunu **toplamın** artışıdır (uygulama dahil), yalnız yeni adanın süreçlerinin belleği değil; başlık düzeltildi ve bir not eklendi.
4. §11 "Sınırlar": sahte hub'ın hız denetimi kendi sabitlerine karşı ölçüyordu; sınır olarak yazıldı ve bir birim testiyle kapatıldı.

Koşucular referans makine değil: GPU'ları yok (WebKitGTK ve GPUI Mesa'nın yazılım sürücüsüyle, WebView2 yazılım GPU süreciyle çiziyor), 4 sanal çekirdekliler, her değer tek koşudan ve koşudan koşuya oynar. Bütçelerle (R-mac) karşılaştırma bu yüzden yön gösterir, kapı ölçümü değildir.

## Kısa yanıt

1. **Windows kökeni (ilk iş): `https://faustian-island.<tür>.localhost` olmalı.** Köprü v0'ın bugünkü yazımı (`https://faustian-island.chat/`) CI'da ölçüldü: ada sayfası, adanın kendi sıkı CSP'siyle yalnız yüklenirken bile WebView2 `faustian-island.chat` adını DNS sunucusuna soruyor (paket yakalamada görüldü, iki mimaride). `.invalid`, `.test` ve `.example` son ekleri de DNS'e gidiyor. Hiçbir kipte DNS'e gitmeyen tek aday `.localhost`. Bu deneme `.localhost` üzerinde koştu; #169'da `s1-bridge` değiştirilmedi. **Karar verildi (plan/13, 25 Aralık 2026): `.localhost` benimsendi** ve `fix/origin-localhost` PR'ıyla köprüye uygulandı (§1).
2. **UI-S3.1: v2'nin kabuk ve sohbet sayfaları, tek satırı değişmeden, ada olarak çiziliyor.** Dört koşucuda betik hatası, yüklenemeyen kaynak ya da reddedilme yok. Planın CSP'si yalnız bir şeyi durduruyor: `style="…"` öznitelikleri (sohbet sayfasında 2 yer, kabukta 6 yer; liste §3). CSP'ye `style-src-attr 'unsafe-inline'` eklenince konsolda gösterilecek hiçbir şey kalmıyor.
3. **UI-S3.2: altı sohbet aynı anda akarken WebView2 rahat yetişiyor; WebKitGTK CI koşucularında yalnız yazılım bileşikleştirme kapalıyken yetişiyor.** Windows'ta 6/6 sohbet yetişti (en kötü p95 gecikme 10 ms'nin altında, düşen kare yok). Linux'ta yazılım bileşikleştirme açıkken hiçbir kipte yetişmiyor (p95 gecikme 1,9–6,9 s). Kapalıyken ada başına web süreciyle iki koşucuda da 6/6; tek web süreciyle x64'te 6/6, arm64'te 0/6 (altı sayfa tek ana iş parçacığını paylaşıyor) (§4). 29 Aralık yeniden ölçümünde tek süreç kapalı kipte tersi çıktı (x64 0/6, arm64 6/6) ve arm64'te ada başına süreçle açıkken de 6/6; iki ayrı darboğaz var: açıkken bileşikleştirme, x64'te kapalıyken tek süreçte paylaşılan ana iş parçacığı (§4, "Yeniden ölçüm").
4. **UI-S3.3 ve `chats-5`: ada bütçesi (195 MB) ölçülen hiçbir kipte tutmuyor.** WebView2'de her sohbet adası kendi işleyici sürecinde; 300 öğelik sohbetle ada başına 56–66 MB, neredeyse boş sohbetle 22–29 MB. `chats-5`'te adalar 386–397 MB, uygulamayla birlikte 409–418 MB (hub ve `faustian-mcp` hariç). WebKitGTK'da koşucunun GPU'su olmadığı için yazılım GL belleği sayıları kat kat şişiriyor; o kapalıyken ortak süreçte ada başına 14–23 MB (§5).
5. **UI-S3.4: donuktan canlıya (web görünümü yeniden yaratılıp sohbet çizilip yazı kutusu girdi alana kadar) Windows koşucularında 229–255 ms**; Linux koşucularında 0,4–1,4 s. B2 (≤ 500 ms) R-mac için tanımlı; macOS ölçülmedi (§6).
6. **UI-S3.5: son 200 öğe çiziliyken (belge değişmeden) kaydırmada Windows'ta düşen kare yok; 5.000 öğenin hepsi çizilince (108 bin düğüm) var.** Okurun yukarı kaydırırken yaşadığı "200 öğe daha çiz" adımının kare maliyeti ölçülmedi. v2 sayfası çizilen öğe sayısını sınırlamıyor; planın "en çok ~2.000 öğe düğümü" sınırı gerekli (§7).
7. **G0 için öneri (UI-S3.6, §8):** bölme başına ada işlev olarak çalışıyor; ama bellek bütçesi WebView2'de tutmuyor ve macOS'ta (kapının asıl ölçütü, ada başına ≤ 35 MB) hiç ölçülmedi. Bu deneme yedeğe geçişi ne tetikliyor ne eliyor; G0 macOS ölçümünü beklemeli. Karar sahibin.

## 1. İlk iş: Windows'ta ada kökeni

### Sorun

Köprü v0 (wqeph2) WebView2'de `faustian-island://<tür>/` kökenini `https://faustian-island.<tür>/` diye sunuyor. Bunu wry yapıyor: WebView2'de özel şemayı, `<şema>://<ana makine>/…` adresini `https://<şema>.<ana makine>/…` adresine çevirip `https://<şema>.*` isteklerini yakalayarak taklit ediyor (wry 0.58.2, `custom_protocol_workaround.rs`). Ana makine yerine çıplak tür yazınca tür, genel bir alan adının en üst düzeyi (TLD) oluyor.

- `chat`, `shell` ve `web` gerçek, devredilmiş TLD'ler (IANA kök bölge veritabanı, 25 Aralık 2026): `.chat` Binky Moon, LLC (2015-02-04'ten beri), `.shell` Shell Information Technology International Inc (2015-12-15), `.web` VeriSign, Inc. (2026-07-23). Yani `faustian-island.chat` herkesin kaydedebileceği bir ad; `faustian-island.shell` ve `faustian-island.web` üçüncü tarafların elinde.
- Planın öbür türleri (`viewer`) ve köprü testinin türleri (`bridge`, `probe`, `stranger`) bugün TLD değil (aynı tarihli IANA listesi, 1.435 TLD). Yeni TLD turu açıldığında olabilirler; kural türe değil biçime bağlı olmalı.

### Neden önemli

1. **Yakalanamayan istek, adanın kendi kökeninde üçüncü tarafa gider.** WebView2'nin `WebResourceRequested` olayı WebSocket'i yakalamaz. Adanın sayfası `wss://faustian-island.chat/…` açarsa bunu barındırıcı cevaplayamaz; motor adı DNS'te arar ve o adı kim kaydettiyse ona bağlanır. Bugün bunu yalnız CSP (`connect-src 'none'`) durduruyor. Bir tür için CSP `connect-src 'self'` yapılırsa (`'self'` aynı ana makinedeki `wss:`'i de kapsar) kapı açılır.
2. **Sızıntı.** DNS sorgusu ve TLS bağlantı denemesi, alan adının sahibine "bu IP'de Faustian çalışıyor" der.
3. **İtibar hizmetleri.** O adı kötü amaçla kaydeden biri adı kara listeye sokarsa, URL itibarına bakan bir bileşen adanın sayfasını engelleyebilir. wry varsayılan olarak `msSmartScreenProtection`'ı kapatıyor (`webview2/mod.rs`, `--disable-features=…`); ama `with_additional_browser_args` kullanan bir barındırıcı bu varsayılanı kaybeder. Ölçülmedi, kaynak okumasıdır.

### Adaylar ve kaynaklar

| Aday (WebView2'de ana makine) | Ayrılmış mı | Çözümleyici ne yapmalı | Not |
|---|---|---|---|
| `faustian-island.<tür>` (bugün) | hayır; tür TLD ise genel ad | DNS'e sorar | sorun bu |
| `faustian-island.<tür>.localhost` | evet, RFC 6761 §6.3 | "Name resolution APIs SHOULD NOT send queries for localhost names to their configured caching DNS server(s)"; geri döngü adresi döner | Chromium bunu kendi içinde yapıyor: `host_resolver_manager.cc` `ResolveLocalHostname`, önbellek ve DNS görevlerinden önce; `url_util.cc` `IsLocalHostname` `.localhost` ile biten her adı sayar. W3C Secure Contexts §3.1: `.localhost` ile biten ana makine "potentially trustworthy". wry'nin kendi örneği (`{protocol}://localhost/abc` → `https://{protocol}.localhost/abc`) ve Tauri'nin belgesi (`https://<scheme>.localhost`) aynı biçim. |
| `faustian-island.<tür>.invalid` | evet, RFC 6761 §6.4 | "SHOULD NOT send queries for 'invalid' names"; ama Chromium'da buna özel kod yok | Microsoft'un sanal ana makine belgesi `.example`, `.test`, `.invalid` öneriyor |
| `faustian-island.<tür>.test` | evet, RFC 6761 §6.2 | "SHOULD send queries for test names": DNS'e gider | |
| `faustian-island.<tür>.example` | evet, RFC 6761 | DNS'e gider | Microsoft belgesindeki örnek |
| gerçek özel şema (`CoreWebView2CustomSchemeRegistration`, `TreatAsSecure`, `HasAuthorityComponent`) | ana makine adı yok | DNS yok | plan/03 §4.2 tablosundaki asıl tasarım; wry kullanmıyor; köken her işletim sisteminde `faustian-island://<tür>` olur. Bu denemede denenmedi. |

Kaynaklar: RFC 6761 (rfc-editor.org/rfc/rfc6761.txt); IANA (iana.org/domains/root/db/chat.html, shell.html, web.html; data.iana.org/TLD/tlds-alpha-by-domain.txt); Chromium `net/dns/host_resolver_manager.cc`, `net/base/url_util.cc`; W3C Secure Contexts §3.1; Microsoft Learn `ICoreWebView2_3::SetVirtualHostNameToFolderMapping` ("You should typically choose virtual host names that are never used by real sites", "using `.local` as the top-level domain name will work but can cause a delay during navigations") ve `ICoreWebView2CustomSchemeRegistration`; Tauri yapılandırma başvurusu (`useHttpsScheme`); wry 0.58.2 kaynağı.

### Deney (CI, Windows, koşu 51790580213, `ci/origin-dns.ps1`'in o günkü hâli)

Bu başlık kararın dayandığı deneyi olduğu gibi anlatır. Betik kararla birlikte bir CI denetimine çevrildi: artık adayları karşılaştırmıyor, benimsenen kökende hiçbir ada adının sorulmadığını denetliyor ("Karar ve uygulama").

Her aday için uygulama tek bir ada açıyor: `https://faustian-island.chat<son ek>/` üzerinde küçük bir sonda sayfası. Sayfa nerede olduğunu bildiriyor, sonra şema işleyicisinin cevaplayamayacağı tek isteği deniyor: kendi ana makinesine WebSocket. İki kip: adanın kendi CSP'siyle (`connect-src 'none'`) ve `connect-src` açıkken. Bu sırada iki bağımsız tanık DNS trafiğini kaydediyor: `pktmon` (53 numaralı kapıdaki her paket; Chromium'un kendi çözümleyicisi de sistem çözümleyicisi de) ve DNS İstemcisi olay günlüğü. Adlar yakalamadan DNS tel biçiminde okunuyor.

Dedektörün kendisi sınanıyor: sistemin sorduğu, kimsenin cevaplamadığı bir ad (`s3-origin-os-control.example.com`) iki kipte de görülmeli; `connect-src` açıkken sayfanın getirmeye çalıştığı ad (`s3-origin-control.example.com`) görülmeli. Bunlar görülmezse "görülmedi" hiçbir şey demez ve adım düşer. Seçilen adayın adı görülürse de düşer.

**Windows x64** (sorunlar: [])

| Kip | Ana makine | DNS'te arandı | Paketlerde | DNS İstemcisi günlüğünde | Sayfa çalışıyor | hello ms | Kendi ana makinesine WebSocket | CSP raporu |
|---|---|---|---|---|---|---|---|---|
| ada CSP'si | `faustian-island.chat` | evet | evet | hayır | evet | 8274 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 270,7 | error event, 0 ms | 2 |
| ada CSP'si | `faustian-island.chat.invalid` | evet | evet | evet | evet | 260,6 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.test` | evet | evet | evet | evet | 253,3 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.example` | evet | evet | evet | evet | 281,3 | error event, 1 ms | 2 |
|  | denetim adları | sistem: evet, motor: hayır | evet |  |  |  | pcapng 41404 bayt |  |
| `connect-src` açık | `faustian-island.chat` | evet | evet | evet | evet | 2220 | error event, 49 ms | 0 |
| `connect-src` açık | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 7783 | error event, 566 ms | 0 |
| `connect-src` açık | `faustian-island.chat.invalid` | evet | evet | evet | evet | 393,9 | error event, 59 ms | 0 |
| `connect-src` açık | `faustian-island.chat.test` | evet | evet | evet | evet | 283,7 | error event, 46 ms | 0 |
| `connect-src` açık | `faustian-island.chat.example` | evet | evet | evet | evet | 300,2 | error event, 16 ms | 0 |
|  | denetim adları | sistem: evet, motor: evet | evet |  |  |  | pcapng 68668 bayt |  |

**Windows arm64** (sorunlar: [])

| Kip | Ana makine | DNS'te arandı | Paketlerde | DNS İstemcisi günlüğünde | Sayfa çalışıyor | hello ms | Kendi ana makinesine WebSocket | CSP raporu |
|---|---|---|---|---|---|---|---|---|
| ada CSP'si | `faustian-island.chat` | evet | evet | evet | evet | 996,1 | error event, 0 ms | 2 |
| ada CSP'si | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 219,0 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.invalid` | evet | evet | evet | evet | 220,3 | error event, 1 ms | 2 |
| ada CSP'si | `faustian-island.chat.test` | evet | evet | evet | evet | 232,7 | error event, 0 ms | 2 |
| ada CSP'si | `faustian-island.chat.example` | evet | evet | hayır | evet | 225,6 | error event, 0 ms | 2 |
|  | denetim adları | sistem: evet, motor: hayır | evet |  |  |  | pcapng 51180 bayt |  |
| `connect-src` açık | `faustian-island.chat` | evet | evet | evet | evet | 320,9 | error event, 270 ms | 0 |
| `connect-src` açık | `faustian-island.chat.localhost` | hayır | hayır | hayır | evet | 228,0 | error event, 2 ms | 0 |
| `connect-src` açık | `faustian-island.chat.invalid` | evet | evet | evet | evet | 231,3 | error event, 82 ms | 0 |
| `connect-src` açık | `faustian-island.chat.test` | evet | evet | evet | evet | 226,6 | error event, 20 ms | 0 |
| `connect-src` açık | `faustian-island.chat.example` | evet | evet | evet | evet | 212,2 | error event, 49 ms | 0 |
|  | denetim adları | sistem: evet, motor: evet | evet |  |  |  | pcapng 99564 bayt |  |

Linux x64: `faustian-island://chat`, çalışıyor: evet, hello 278,7 ms

Linux arm64: `faustian-island://chat`, çalışıyor: evet, hello 502,3 ms

Okuma:

- **Bugünkü yazım sızdırıyor.** `faustian-island.chat`, sayfa yalnız yüklenirken, WebSocket'i CSP durdurmuşken bile DNS paketlerinde. Yani sorun yalnız "CSP gevşerse" değil: adanın açıldığı her bilgisayar bu adı çözümleyicisine soruyor.
- `.invalid`, `.test`, `.example` de DNS'e gidiyor (RFC 6761 `.invalid` için "sorulmasın" dese de Chromium soruyor). Ayrılmış oldukları için kimse kaydedemez; ama sorgu yine makineden çıkıyor.
- **`.localhost` hiçbir kipte, hiçbir tanıkta yok**; sayfa çalışıyor, güvenli bağlam (`isSecureContext`), köken `https://faustian-island.chat.localhost`. `connect-src` açıkken kendi ana makinesine WebSocket geri döngü adresine gidiyor ve reddediliyor (dinleyen yok; 2 ms ve 566 ms).
- "hello ms" adayları karşılaştırmaz: her adayda tek ada kapanınca WebView2'nin tarayıcı süreci de kapanıyor ve bir sonrakinde yeniden açılıyor; süre soğuk açılışa bağlı. x64'te iki kez ~8 s sürdü: sıkı kipte ilk adayda, açık kipte `.localhost` adayında (aynı koşuda `.localhost` sıkı kipte 271 ms; arm64'te iki kipte 219–228 ms). S1'in gördüğü soğuk açılışla aynı büyüklük; nedeni ölçülmedi.
- Sıkı kipte motorun denetim adı beklenmez (CSP sayfanın getirmesini durduruyor; tabloda "motor: hayır"); sistemin denetim adı iki kipte de paketlerde.
- Linux'ta ve macOS'ta ana makine adı yok (`faustian-island://chat`), DNS'e gidecek bir şey yok; Linux koşusu kayıt için: sayfa kendi kökeninde çalışıyor.

### Öneri (#169'daki hâliyle)

**Öneri: WebView2'de ana makine `<tür>.localhost` olsun** (köken `https://faustian-island.<tür>.localhost`). Türler ayrı köken ve ayrı "site" kalır (`chat.localhost` ≠ `shell.localhost`).

- #169'da köprüye dokunulmadı; deneme `crates/s3-chats/src/safe_origin.rs` adlı bir uyarlayıcıyla koştu (motorun verdiği gerçek adresi son ekli kökenle karşılaştırıp köprü oturumuna onun bildiği yazımla veriyordu) ve köprü değişikliği yama olarak eklendi. İnceleme yamanın eksik olduğunu gösterdi: yama uygulanıp uyarlayıcı yerinde kalınca son ek iki kez ekleniyordu (`…chat.localhost.localhost`), 5 birim testi düşüyordu ve Windows'ta her sayfa iletisi reddedilecekti.
- **Asıl tasarım hâlâ açık**: plan/03 §4.2 Windows için `CoreWebView2CustomSchemeRegistration` diyor (gerçek özel şema; köken üç işletim sisteminde aynı, ana makine adı ve DNS yok). wry bunu kullanmıyor; ortamı kendimiz kurup wry'ye `with_environment` ile vermek ve kaynak isteklerini kendimiz cevaplamak gerekir. Denenmedi; karar bunu sonraki bir denemeye bıraktı.
- Android'de wry aynı geçici çözümü kullanıyor; orada da aynı kural geçerli olmalı (denenmedi).

### Karar ve uygulama (`fix/origin-localhost`)

Karar (plan/13, "ada kaynak adresi `.localhost` altına taşınır", 25 Aralık 2026): WebView2'de köken `https://faustian-island.<tür>.localhost`. Şartları: her ada türünde `connect-src 'none'` (barındırıcının yakalayamadığı bir WebSocket 127.0.0.1:443'e gider); adalar çerez koymaz ve bir türün `Domain=localhost` çerezini öbür türün okuyamadığı (ya da motorun onu reddettiği) testle gösterilir; DNS yakalama CI'da kalır ve bir ada adı sorulursa kırmızı olur.

Ne değişti:

- **Köprü** (`crates/s1-bridge/src/origin.rs`): `WIN_HOST_SUFFIX = ".localhost"`; `origin()`'in Windows kolu; `start_url()` (wry'ye verilen başlangıç adresi Windows'ta `faustian-island://<tür>.localhost/…`); `request_path()` (şema işleyicisi Windows'ta bu ana makineyi görür, çıplak türü reddeder). Son ikisinin işletim sistemini parametre alan biçimleri eklendi (`start_url_on`, `request_path_on`): testler üç yazımı her koşucuda sınayabilsin diye. CSP ve gezinme kuralı değişmedi.
- **Sabit dizgiler**: `s1-bridge` `session.rs` ve `assets.rs` testleri, `s1-island-win/src/lib.rs` testleri ve belge yorumu, `s1-island-win/src/host.rs` yorumu. `s1-island/src/page.rs` ve `s1-island-linux/src/page.rs` kendi işletim sistemlerinin yazımını açıkça istiyor (`request_path_on(…, Platform::Mac)` / `Platform::Linux`); yoksa bu iki crate'in birim testleri Windows'ta başka yazımı beklerdi. `golden.rs` ve `s1-island-linux/ci/matrix.sh` yalnız Linux yazımını kullanıyor, değişmedi. Bu PR hazırlanırken `v3`'e giren üç crate de köprünün kökenini kullanıyordu: `s1-freeze/src/page.rs` ve `t01-driver/src/page.rs` testleri istek adresini elle Linux yazımıyla kuruyordu (Windows'ta düşerdi; artık `origin::start_url` ile kuruyorlar), `fa-islands-e2e/src/app.rs` ise `s3-chats` denetleyicisini boş son ekle çağırıyordu (iki satır; yeni bir test başlangıç adresi ile denetleyicinin aynı kökeni kastettiğini üç yazımda sınıyor). Çıplak tür (`https://faustian-island.probe/…`; Windows'ta `faustian-island://chat/…`) artık yalnız "reddedilmeli" testlerinde geçiyor.
- **`s3-chats`**: `safe_origin.rs` silindi; denetleyici, sayfa sunucusu ve senaryolar köprünün işlevlerini kullanıyor (`--suffix` argümanı kalktı). Böylece son ek tek yerde.
- **Şartların testleri**:
  - `connect-src 'none'`: `pages.rs` birim testi sunulan her dosyayı (iki tür, üç sunum kipi) dolaşıp başlıkta `connect-src 'none'` arıyor. Tek istisna köken senaryosunun ağa çıkabilen iki sonda sayfası; onlar yalnız `--scenario origin` koşarken sunuluyor, öbür senaryolarda 404 (aynı test). Windows'ta köken senaryosu ayrıca sayfanın kendi ana makinesine açmayı denediği WebSocket'i CSP'nin durdurduğunu denetliyor.
  - Çerez: hiçbir yanıt `Set-Cookie` taşımıyor (birim testi); `render` senaryosunda yedi sayfanın her birinin `document.cookie`'si boş olmalı (yeni denetim). Köken senaryosu üç adayı birlikte açık tutuyor (sohbet, kabuk, ikinci sohbet); her sonda sayfası önce bulduğu çerezleri bildiriyor, sonra kendi ana makinesi ve her üst alan adı için (`<tür>.localhost`, `localhost`) birer çerez koymayı deniyor. Denetimler: kabuk adası sohbetin koyduğu hiçbir çerezi görmemeli, ikinci sohbet adası kabuğunkini görmemeli; Windows'ta ayrıca ikinci sohbet adası birincinin çerezini **görmeli** (yoksa "görmedi" yalnız hiçbir çerezin tutulmadığını gösterirdi). Motorun `Domain=localhost` çerezini tutup tutmadığı veri olarak yazılıyor.
- **DNS denetimi** (`ci/origin-dns.ps1`, Windows işinde): kural "ilk etiketi `faustian-island` olan bir ad paketlerde ya da DNS İstemcisi günlüğünde görülürse kırmızı". Dört geçiş: `strict` (sonda sayfaları ada CSP'siyle), `open` (`connect-src` açık; sayfa kendi ana makinesine WebSocket deniyor), `pages` (`render` senaryosu: v2'nin gerçek sohbet ve kabuk sayfaları) ve `planted`. `planted` kasıtlı hata: sayfa ada adı gibi başlayan bir adı (`faustian-island.s3-planted.example.com`, IANA'nın örnek alanı altında) getirmeye çalışıyor; bu geçişte ad **görülmezse** betik düşer, çünkü o zaman denetim hiç kırmızı olamazdı. Sistem ve motor denetim adları eskisi gibi aranıyor.

## 2. Ne yapıldı

`crates/s3-chats` (yeni, kendi crate'i; #169'da `s1-bridge`'e ve üç S1 barındırıcısına dokunulmadı, köken kararı sonradan ayrı PR'la uygulandı: §1):

- **v2 sayfaları kopyalanmadı.** CI, aynı deponun `main` dalının 824d0c7 commit'inden yalnız `extension/media` ile dizgi dosyalarını `v2/` altına alıyor (bu Mac'teki v2 kopyasıyla aynı commit). İkili bu dosyaları açılışta okuyup belleğe alıyor (`--pages`, 75 dosya, ~1,08 MB) ve ada kökeninde `/v2/…` altında, köprünün `assets::response` işleviyle (CSP başlığıyla) sunuyor. Hiçbir v2 dosyası değiştirilmedi.
- **VS Code web görünümünün verip adanın vermediği şeyler** ada kökeninde ayrı dosya olarak eklendi:
  - sayfa iskeleti: v2 bunu `extension.js` `html()` ve `media/shell/areas/ajanlar.js` `openFrame()` içinde satır içi betik ve nonce ile kuruyor; burada her betik bir dosya (`pages.rs` `chat_html`, `shell_html`). Sohbet sayfasının dosyaları v2 kabuğunun sohbet çerçevesine verdikleri: `shared/tokens.css`, `steps.css`, `chat.css`, `shell/chat-skin.css`; `md.js`, `steps.js`, `chat.js`, `shell/chat-skin.js`, `shell/chat-clip.js`. Kabuk sayfası `shell/window.js` `html()` sırasıyla: `states.js`, `shell.js`, `clip.js`, sonra alanlar (`isler`, `ajanlar`, `projeler`), paneller (6) ve sayfalar (`notlar`, `ilk-acilis`).
  - `compat-vscode.js`: `acquireVsCodeApi()` köprü zarfı üzerinden. Sayfa → barındırıcı: `vscode.postMessage({type:'ready'})` → `{t:'chat.ready', b:{…}}`. Barındırıcı → sayfa: `{t:'chat.update', b:{type:'update',…}}` → `window`'da `message` olayı. Olayın `origin`'i sayfanın kendi kökeni olmalı: v2 kabuk sayfası eklentinin iletilerini yalnız kendi kökeninden kabul ediyor (`shell.js:664`). `chat-skin.js` ve `chat-clip.js` kabuğun çerçevesi için yazılmış; `window.parent`'a `{faustianChat:true,msg}` yolluyorlar (adada bu, sayfanın kendisi); şim bunu da köprüye aktarıyor.
  - `theme.css`: v2 stil dosyalarının okuduğu 13 `--vscode-*` değişkeni ve gövde varsayılanları (koyu tema; v3 bunları kendi belirteçlerinden verecek, 0mf43w).
  - `boot.js`: `window.STR` (v2'nin kendi dizgi tablosu, `ci/prepare.sh` ile v2'nin `i18n.js`'inden; 1.444 anahtar) ve `window.AGENT`.
  - `probe.js`: bu denemenin test sondası (plan/03 §4.1: yalnız otomasyon derlemelerinde). Betik hatalarını, yüklenemeyen kaynakları, yakalanmamış reddedilmeleri, `securitypolicyviolation` olaylarını ve `console.error` çağrılarını kaydeder; kare aralıklarını ölçer; sohbet günlüğünü kaydırır.
- **Sahte hub** (`hub.rs`, `synth.rs`): tohumlu üreteçle, sabit bir sözcük listesinden kurulan **sentetik** sohbetler (gerçek sohbet içeriği yok; her koşuda aynı sohbetler). v2'nin sohbet sayfasına yolladığı iletilerin aynısı: önce bütün sohbet (`update`, `full`), sonra 40 ms'de bir yalnız değişen öğeler (v2'nin `setTimeout(flush, 40)`'ı). Akan metin saniyede yaklaşık 240 karakter (60 jeton kadar), araç çağrısı "çalışıyor" görünüp 0,4–1,5 s sonra sonuçlanıyor. Sohbet başına 300 öğe (sayfa son 200'ü çizer, v2'nin `PAGE`'i); kaydırma senaryosunda 5.000 öğe. Kabuk için uydurma verili bir `state` iletisi ve kabuğun kendi çizdiği her alan, sayfa ve panel için 34 ileti daha (`assets/fixtures/`).
- **Barındırıcılar**: Linux (WebKitGTK, GPUI penceresinin X11 çocuk pencereleri, tek GTK iş parçacığında ada haritası) ve Windows (WebView2). S1 barındırıcıları örnek alındı; fark, tek ada yerine kimlikle tutulan ada haritası. Bölme başına bir web görünümü, iç içe çerçeve yok. İki paylaşım kipi: Linux'ta bütün adalar ilk adanın web sürecinde (`related-view`) ya da ada başına web süreci; Windows'ta tek `CoreWebView2Environment` ya da ada başına kullanıcı veri klasörü.
- **Pencere**: GPUI'nin çizdiği üst çubuk; altında solda kabuk (320 px), sağda 3 × 2 sohbet ızgarası. Linux'ta 1280 × 760 (sohbet bölmesi 318 × 359 px). Windows koşucularının ekranı 1024 × 768 olduğu için pencere 1024 × 720 açıldı (bölme 233 × 339 px).
- **Bellek** (`mem.rs`): uygulamanın süreç ağacı (motorun yardımcı süreçleri iki işletim sisteminde de uygulamanın torunları). Süreç başına tek sayı: Linux'ta PSS (`smaps_rollup`; paylaşılan sayfalar kullananlara bölünür), Windows'ta özel çalışma kümesi (`PROCESS_MEMORY_COUNTERS_EX2`; Görev Yöneticisi'nin "Bellek" sütunu). Süreç türü komut satırından (`--type=renderer`, `WebKitWebProcess` …).

Koşucular (koşu 51790580213): `ubuntu-24.04` ve `ubuntu-24.04-arm` (4 çekirdek, 16 GB; WebKitGTK 2.52.6, Mesa 25.2.8 yazılım sürücüsü, Xvfb, pencere yöneticisi yok), `windows-2025` ve `windows-11-arm` (imaj `windows-2025-vs2026` 20261213.340.1 ve `windows-11-vs2026-arm64` 20261213.244.1; WebView2 sürümü bu koşuda kaydedilmedi: sonda kullanıcı aracısını raporlamıyor; aynı imajlarda S1 raporu Edge 158 ve 159 yazıyor). Linux'ta akış, geçiş, kaydırma ve bellek senaryoları iki kez koşuyor: olduğu gibi ve `WEBKIT_DISABLE_COMPOSITING_MODE=1` ile ("bileşikleştirme kapalı"). Nedeni §5'te: GPU'suz koşucuda WebKit'in hızlandırılmış bileşikleştirmesi Mesa'nın yazılım sürücüsüyle web sürecinin içinde çalışıyor ve hem belleği hem süreleri belirliyor.

## 3. UI-S3.1: sayfalar çiziliyor mu, konsolda hata var mı

Senaryo `render`: kabuk adası ve altı sohbet adası açılır. Her sohbete 300 öğelik sentetik sohbet verilir; ilkine ayrıca v2 sayfasının çizebildiği her öğe türünden ve her durumundan birer örnek (40 öğe: kullanıcı, yanıt, düşünce, plan, araç türleri, alt ajan, izin, MCP, oturum açma, bakiye, sıkıştırma, bildirim). Kabuğa Pano durumu, ardından kabuğun kendi çizdiği her alan, sayfa ve panel için birer `state` iletisi yollanır (35 durum: Ajanlar 4, Projeler 9, İşler 2, Notlar, İlk açılış 3, Hesaplar, Bildirimler, Komut 2, Bilgisayarlar, Eşleştirme 5, Ayarlar 2, Pano 4). Her adadan sondanın raporu alınır.

İki koşu: planın CSP'siyle (plan/03 §4.5, olduğu gibi) ve aynı CSP'ye yalnız `style-src-attr 'unsafe-inline'` eklenerek.

| Koşucu | CSP | Denetim | Betik hatası | CSP raporu (yalnız stil özniteliği) | Başka CSP raporu | Kabuk durumu (çizilen / gönderilen) |
|---|---|---|---|---|---|---|
| Linux x64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Linux x64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |
| Linux arm64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Linux arm64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |
| Windows x64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Windows x64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |
| Windows arm64 | plan | 37/37 | 0 | 190 | 0 | 35 / 35 |
| Windows arm64 | plan + `style-src-attr 'unsafe-inline'` | 30/30 | 0 | 0 | 0 | 35 / 35 |

CSP raporlarının kaynağı (plan CSP'si):

| Koşucu | Sayfa | Kaynak satır | Rapor sayısı |
|---|---|---|---|
| Linux x64 | chat | `chat.js:455` | 6 |
| Linux x64 | shell | `shell/shell.js:30` | 184 |
| Linux arm64 | chat | `chat.js:455` | 6 |
| Linux arm64 | shell | `shell/shell.js:30` | 184 |
| Windows x64 | chat | `chat.js:455` | 6 |
| Windows x64 | shell | `shell/shell.js:30` | 184 |
| Windows arm64 | chat | `chat.js:455` | 6 |
| Windows arm64 | shell | `shell/shell.js:30` | 184 |

- Dört koşucuda da: her sohbet sayfası sohbetini çizdi (son 200 öğe belgede, yazı kutusu açık), kabuk 35 durumun 35'ini çizdi; her sayfa kendi kökeninde en üst belge, güvenli bağlam, bütün stil dosyaları yüklü; köprü sayfaların hiçbir iletisini reddetmedi.
- **Betik hatası yok.** v2 dosyaları değişmeden çalışıyor.
- **Planın CSP'si yalnız stil özniteliklerini durduruyor** (`style-src-attr`). Motor raporu çağrı satırına bağlıyor (`chat.js:455` çubuğun şablonunun başı; `shell.js:30` kabuğun `svg()` yardımcısı). Kaynak okumasıyla yerleri (ek, §3):
  - sohbet: `chat.js:463` (hesabın logosu yokken renkli nokta; sayfa ilk açılırken bir kez) ve `chat.js:524` (menü satırlarında renk);
  - kabuk: `shell.js:66`, `:73` (Pano'nun dört küçük çizimi), `panels/accounts.js:64`, `:76` (tahmin çizimi), `areas/projeler.js:1264`, `:1265` (akış kipi çizimleri). Hepsi `setAttribute('style', …)`; CSP işaretlemedeki öznitelik gibi durduruyor. Görünen etkisi: bu çizimler renksiz kalıyor.
  - veri: gerçek `media/tools/*.svg` logolarının `<svg style=…>` özniteliği var; `logoSvg` olarak sayfaya gömülünce o da durur (bu denemenin sentetik logosunda yok).
- **`style-src-attr 'unsafe-inline'` ile hiçbir rapor kalmıyor** (dört koşucuda 0). Bu, planın "stil için `'unsafe-inline'` gerekirse yalnız kabukta, borç olarak" dediği şeyin daha dar hâli: yalnız öznitelikler açılır, `<style>` öğeleri ve satır içi betik kapalı kalır. Sohbet sayfası için ise iki satırlık düzeltme yeter (öznitelik yerine sınıf ya da CSSOM); v3 bu dosyaları `islands/chat/` altına alırken yapılabilir.
- Sondanın göremediği: motorun kendi yazdığı konsol satırları (olay olarak gelmeyenler). Bilinen bir tane var: kabuk sayfası üst pencereye `vscode-file://vscode-app` hedef kökeniyle `postMessage` deniyor (21 kez); adada üst pencere kendisi olduğu için ileti sessizce düşüyor, çizim buna bağlı değil.

**v2 sayfalarının adada çalışmayan ya da eksik kalan yanları** (çizim hatası değil; ek §1–§2):

- Kabuğun üst çubuğu (alan sekmeleri, hesap halkaları, zil) v2'de çalışma tezgâhının çerçevesinde; ada sayfasında yok. v3'te yerel.
- Kabuğun Ajanlar alanı sohbeti, bütün CSS ve betikleri satır içi olan korumalı bir `srcdoc` çerçevesinde açıyor. Bu, planın CSP'siyle çalışamaz (`frame-src 'none'`, satır içi betik yok) ve tur 2 kararına da aykırı (iç içe çerçeve yok). Bu denemede sohbet zaten ayrı bir ada. Ajanlar alanının çerçeve kuran kısmı v3'te kalkmalı.
- `chat-clip.js` macOS'ta ⌘V'yi kendisi yakalayıp üst sayfadan pano içeriğini istiyor; cevap gelmezse yapıştırma olmuyor. Odak ve pano devri h5mf9j'nin konusu; burada denenmedi.
- Köprünün ileti sınırı (1 MiB) sayfa → barındırıcı yönünde; barındırıcı → sayfa yönünde 5.000 öğelik tam güncelleme 4,6 MB'lık tek betik olarak üç motorda da gitti (§7). Plandaki 4 MiB'lık `chat.update` yolu bunu karşılamaz; v2'nin sayfalama mantığı (son 200 öğe, gerisi istenince) kullanılmalı.

## 4. UI-S3.2: altı sohbet aynı anda akıyor

Senaryo `stream`: altı sohbet (her biri 300 öğe) açılır; her birinde iki tur akar: kullanıcı iletisi, düşünce, 1–3 araç çağrısı, 900–1.800 karakterlik yanıt. Altı akış 150 ms arayla başlar. Barındırıcı her güncellemeyi numaralar; sayfa uyguladıktan sonra cevap verir (şim `probe.applied`). "Uygulama gecikmesi": barındırıcının güncellemeyi yolladığı andan cevabın geldiği ana. "Sayfa işleyicisi": sayfanın kendi saatiyle v2 kodunun o güncellemeyi işleme süresi. Sayfalar bu sırada kendi animasyon karelerini sayar. "Yetişti": güncellemelerin 100'de 95'i yarım saniye içinde sayfada.

| Koşucu | Güncelleme (giden / planlanan), 6 sohbet | Karakter/sn (sohbet başına) | Uygulama gecikmesi ms: ortanca / p95 / en çok (en kötü sohbet) | Sayfa işleyicisi ms: ortanca / p95 / en çok (en kötü) | Yetişen sohbet (p95 ≤ 500 ms) | Kare aralığı ms (ortanca; en kötü p95; en çok) | Düşen kare (6 sohbet toplamı) |
|---|---|---|---|---|---|---|---|
| Linux x64 · tek web süreci | 2294 / 2294 | 167–214 | 4269 / 6877 / 6918 | 10,0 / 16,0 / 26,0 | 0 / 6 | 49; 2354; 5951 | 2914 |
| Linux x64 · tek web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 61,2 / 197,0 / 213,4 | 4,0 / 6,0 / 11,0 | 6 / 6 | 18; 96; 212 | 3397 |
| Linux x64 · ada başına web süreci | 2294 / 2294 | 167–214 | 595,3 / 1879 / 2080 | 33,0 / 75,0 / 110,0 | 0 / 6 | 32; 886; 1794 | 3898 |
| Linux x64 · ada başına web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 6,1 / 9,3 / 25,8 | 5,0 / 7,0 / 21,0 | 6 / 6 | 16; 20; 44 | 37 |
| Linux arm64 · tek web süreci | 2294 / 2294 | 167–214 | 2961 / 3921 / 3982 | 8,0 / 13,0 / 25,0 | 0 / 6 | 57; 3005; 4021 | 2371 |
| Linux arm64 · tek web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 419,6 / 1053 / 1154 | 7,0 / 9,0 / 16,0 | 0 / 6 | 29; 408; 1146 | 3302 |
| Linux arm64 · ada başına web süreci | 2294 / 2294 | 167–214 | 779,7 / 1855 / 1929 | 34,0 / 64,0 / 89,0 | 0 / 6 | 35; 628; 1897 | 3393 |
| Linux arm64 · ada başına web süreci · bileşikleştirme kapalı | 2294 / 2294 | 167–214 | 8,7 / 12,9 / 17,6 | 7,0 / 10,0 / 16,0 | 6 / 6 | 16; 22; 34 | 220 |
| Windows x64 | 2294 / 2294 | 167–214 | 3,2 / 7,4 / 23,1 | 2,1 / 3,3 / 7,7 | 6 / 6 | 15,6; 15,7; 15,8 | 0 |
| Windows arm64 | 2294 / 2294 | 167–214 | 3,7 / 4,5 / 7,6 | 2,2 / 2,5 / 6,9 | 6 / 6 | 15,6; 15,7; 15,8 | 0 |

- Her kipte her güncelleme sırayla sayfaya ulaştı (2.294'ün 2.294'ü); hub v2'nin hızını tuttu.
- **Windows (WebView2): 6/6 yetişiyor**; her ada kendi işleyici sürecinde, kare kaybı yok.
- **Linux (WebKitGTK, 4 çekirdekli GPU'suz koşucular)**: yazılım bileşikleştirme açıkken iki paylaşım kipinde de 0/6 (p95 gecikme 1,9–6,9 s). Kapalıyken ada başına web süreciyle iki koşucuda 6/6 (p95 9–13 ms). Tek web sürecinde (`related-view`) altı sayfa tek ana iş parçacığını paylaşıyor: saniyede 150 güncelleme o iş parçacığından geçiyor; x64 koşucusunda (güncelleme başına ortanca 4 ms) yetişiyor (p95 197 ms), arm64 koşucusunda (7 ms) yetişmiyor (p95 1,05 s). Gerçek bir GPU'da bileşikleştirmenin maliyeti ölçülmedi.
- Sonuç: plan/03 §4.8'in Linux için önerdiği "bütün sohbet adaları tek web sürecinde" bellek kazandırıyor (§5) ama altı canlı akışı tek iş parçacığına bağlıyor; pay kalmıyor (bir koşucuda yetişti, öbüründe yetişmedi).

### Yeniden ölçüm (29 Aralık 2026): Linux'ta darboğaz ne

Yukarıdaki tablo 51790580213 koşusundan. Aynı senaryo 29 Aralık'ta yeniden koşuldu: `s3-chats` koşusu 52467144041 (commit a181a389, aynı koşucu türleri, WebKitGTK 2.52.6, Mesa 25.2.8, 4 çekirdek). Ek olarak 52482704218 koşusunda bileşikleştirme açık/kapalı ve tek/ayrı süreç kipleri, Skia'nın GL ve CPU çizimiyle ikişer tur koşuldu (CPU çizimi: `WEBKIT_SKIA_ENABLE_CPU_RENDERING=1`).

Sütunlar: altı sohbetin p95 uygulama gecikmesi aralığı; sayfa işleyicisinin ortanca / p95 aralığı; sohbet başına 23 s akışta sayfanın saydığı kare. "İşleyici yükü": altı sohbette güncelleme sayısı × işleyici ortancası, akış süresine bölünmüş. Tek web sürecinde bu, altı sayfanın paylaştığı tek ana iş parçacığının yalnız v2 koduna giden payı (yerleşim ve çizim hariç). Ayrı süreçte altı iş parçacığına dağılır.

| Koşucu · kip (52467144041) | Yetişen | p95 gecikme ms | İşleyici ms: ortanca / p95 | Kare / sohbet | İşleyici yükü |
|---|---|---|---|---|---|
| Linux x64 · tek web süreci | 0 / 6 | 7238–8596 | 10–11 / 16–18 | 49–62 | %104 |
| Linux x64 · tek web süreci · bileşikleştirme kapalı | 0 / 6 | 798–898 | 5–6 / 7–8 | 443–475 | %59 |
| Linux x64 · ada başına web süreci | 0 / 6 | 1792–3048 | 34–37 / 72–83 | 83–233 | (6 sürece dağılı) |
| Linux x64 · ada başına web süreci · bileşikleştirme kapalı | 6 / 6 | 14–17 | 6–8 / 11–13 | 1505–1609 | (6 sürece dağılı) |
| Linux arm64 · tek web süreci | 0 / 6 | 734–745 | 4–5 / 7–8 | 186–239 | %48 |
| Linux arm64 · tek web süreci · bileşikleştirme kapalı | 6 / 6 | 83–85 | 3 / 4–5 | 811–867 | %30 |
| Linux arm64 · ada başına web süreci | 6 / 6 | 53–73 | 10–13 / 28–31 | 402–506 | (6 sürece dağılı) |
| Linux arm64 · ada başına web süreci · bileşikleştirme kapalı | 6 / 6 | 5–6 | 3 / 4–5 | 1640–1723 | (6 sürece dağılı) |

İki ayrı darboğaz var; ikisi ayrı tutulmalı:

1. **Bileşikleştirme açıkken: bileşikleştirme.** GPU'suz koşucuda WebKit'in hızlandırılmış bileşikleştirmesi Mesa'nın yazılım GL'siyle çalışıyor. Tek süreçte sayfa 23 s'de 49–239 kare çizebiliyor; kapalıyken 443–867. x64'te ada başına süreçle de açıkken 83–233 kare ve 0/6. Sayfanın v2 kodu bu sırada hızlı (işleyici p95 7–18 ms); güncellemeler kare bekliyor. 52482704218'de Skia'yı CPU'ya almak bunu değiştirmedi: x64 tek süreçte GL ile p95 6,9–8,9 s, CPU ile 6,9–9,2 s (iki tur, 0/6); arm64 tek süreçte GL 1,5–1,8 s, CPU 1,6–1,9 s (0/6). Yani yük Skia'nın çiziminde değil, bileşikleştiricinin yazılım GL'sinde. Bileşikleştirme kapatılınca arm64 iki kipte de 6/6 yetişiyor (52482704218'in iki turunda da tek süreç 6/6).
2. **x64'te bileşikleştirme kapalıyken de tek süreçte 0/6 (p95 0,80–0,90 s; 52482704218'in dört turunda 0,84–1,02 s): darboğaz bileşikleştirme değil, altı sayfanın paylaştığı tek ana iş parçacığı.** Kare sayısı burada yeterli (443–475, aralık ~20 ms), ama işleyici ortancası x64'te 5–6 ms, arm64'te 3 ms. Saniyede ~100 güncelleme tek iş parçacığından geçince x64'te yalnız v2 kodu iş parçacığının %59'unu alıyor; yerleşim ve altı sayfanın çizimi üstüne binince gecikme birikiyor. arm64'te aynı yük %30, pay kalıyor. Aynı x64 koşucusunda ada başına web süreciyle (iş altı iş parçacığına dağılınca) 6/6 ve p95 14–17 ms.

51790580213 ile fark: orada tek süreç kapalı kipte x64 yetişmiş (işleyici ortancası 4 ms), arm64 yetişmemişti (7 ms). 29 Aralık'ta ikisi yer değiştirdi: x64 5–6 ms, arm64 3 ms. Koşucuların işlemcisi kaydedilmiyor; neden yer değiştirdiği ölçülmedi. Sonuç değişmiyor: tek web sürecinde altı canlı akışın payı koşucudan koşucuya ya var ya yok; ada başına web süreci ve bileşikleştirme kapalıyken iki koşucuda da her ölçümde 6/6.

## 5. UI-S3.3 ve `chats-5`: bellek

Senaryo `memory` (her kip ayrı süreçte): pencere açılır (örnek), sonra sohbet adaları birer birer eklenir; her biri sohbetini çizdikten 3 s sonra örnek alınır. Beşinci adadan sonra beş sohbetin her biri bir tur akıtır, 30 s beklenir ve `chats-5` örneği alınır (plan/09: "5 uyanık sohbet, 30 s sonra sakin bellek"). Sonra altıncı sohbet ve kabuk eklenir; üç bölme gizlenir (ılık; WebView2'de `MemoryUsageTargetLevel = Low`), sonra o üç bölmenin web görünümü yok edilir (donuk).

Özet (ayrıntılı adım tabloları aşağıda):

| Koşucu | Paylaşım | Öğe | İlk ada MB (motor) | 2.–6. ada eklenince **toplamın** artışı MB (uygulama dahil; en az–en çok) | Yeni web süreci olan ada | chats-5 sakin: uygulama / adalar / toplam MB | 6 sohbet + kabuk MB | 3'ü ılık MB (düşük bellek düzeyi) | 3'ü donuk MB |
|---|---|---|---|---|---|---|---|---|---|
| Linux x64 | ortak | 300 | 274,8 | 35,6–113,5 | 1 / 6 | 193,9 / 907,9 / 1102 | 1262 | 1265 (0) | 1175 |
| Linux x64 | ayrı | 300 | 272,8 | 166,2–181,2 | 6 / 6 | 168,5 / 1301 / 1470 | 1829 | 1826 (0) | 1190 |
| Linux x64 | ortak | 4 | 242,3 | 74,1–93,0 | 1 / 6 | 188,8 / 790,6 / 979,4 | 1147 | 1150 (0) | 1074 |
| Linux x64 · bileşikleştirme kapalı | ortak | 300 | 147,4 | 14,4–22,7 | 1 / 6 | 193,5 / 289,1 / 482,6 | 507,0 | 507,8 (0) | 498,5 |
| Linux x64 · bileşikleştirme kapalı | ayrı | 300 | 147,5 | 55,8–64,9 | 6 / 6 | 172,5 / 458,8 / 631,3 | 736,8 | 734,5 (0) | 546,4 |
| Linux x64 · bileşikleştirme kapalı | ortak | 4 | 123,3 | 2,7–4,9 | 1 / 6 | 188,8 / 185,3 / 374,1 | 387,4 | 388,3 (0) | 387,2 |
| Linux arm64 | ortak | 300 | 282,4 | 46,2–115,8 | 1 / 6 | 196,5 / 901,8 / 1098 | 1273 | 1276 (0) | 1196 |
| Linux arm64 | ayrı | 300 | 284,2 | 180,6–203,2 | 6 / 6 | 171,4 / 1362 / 1533 | 1917 | 1917 (0) | 1252 |
| Linux arm64 | ortak | 4 | 249,8 | 73,5–85,8 | 1 / 6 | 191,7 / 798,8 / 990,5 | 1185 | 1188 (0) | 1111 |
| Linux arm64 · bileşikleştirme kapalı | ortak | 300 | 151,7 | 14,3–22,4 | 1 / 6 | 196,5 / 292,9 / 489,4 | 515,0 | 515,1 (0) | 509,7 |
| Linux arm64 · bileşikleştirme kapalı | ayrı | 300 | 151,5 | 62,4–84,1 | 6 / 6 | 177,4 / 516,0 / 693,4 | 808,3 | 808,5 (0) | 597,2 |
| Linux arm64 · bileşikleştirme kapalı | ortak | 4 | 124,6 | 3,3–6,1 | 1 / 6 | 190,7 / 211,9 / 402,6 | 416,8 | 417,0 (0) | 415,8 |
| Windows x64 | ortak | 300 | 99,8 | 57,6–65,1 | 6 / 6 | 22,9 / 385,8 / 408,7 | 497,8 | 301,4 (3) | 297,0 |
| Windows x64 | ayrı | 300 | 99,9 | 97,2–104,1 | 6 / 6 | 23,0 / 547,6 / 570,5 | 731,4 | 542,8 (3) | 407,9 |
| Windows x64 | ortak | 4 | 67,6 | 21,8–27,1 | 6 / 6 | 18,7 / 247,1 / 265,8 | 312,8 | 206,6 (3) | 204,2 |
| Windows arm64 | ortak | 300 | 103,5 | 56,3–65,7 | 6 / 6 | 21,6 / 396,6 / 418,2 | 505,5 | 304,5 (3) | 300,2 |
| Windows arm64 | ayrı | 300 | 104,4 | 97,7–109,0 | 6 / 6 | 21,6 / 578,1 / 599,7 | 763,6 | 555,9 (3) | 418,5 |
| Windows arm64 | ortak | 4 | 69,1 | 24,5–28,9 | 6 / 6 | 17,4 / 258,1 / 275,5 | 325,6 | 213,1 (3) | 211,9 |

"2.–6. ada" sütunu ne ölçüyor: ada eklenmeden önceki ve eklendikten sonraki iki örneğin **toplamlarının** farkı (uygulama süreci + motorun bütün süreçleri). Yani yalnız yeni adanın süreçlerinin belleği değil; uygulamanın kendi değişimi de içinde. Aşağıda "ada başına" diye geçen sayılar (56–66, 22–29, 14–23 MB …) bu sütundandır. Uygulamanın payı adım tablolarındaki "Uygulama MB" sütununun farkıdır: Windows'ta ada başına +0,1…+1,2 MB; Linux'ta ortak süreçte +0,1…+2,8 MB, ada başına süreçte −11,6…+2,0 MB (PSS: her yeni süreç paylaşılan sayfaların bir payını uygulamadan devralıyor, uygulamanın sayısı düşüyor).

"Ortak": Linux'ta bütün adalar tek web sürecinde, Windows'ta tek tarayıcı ortamında. "Ayrı": Linux'ta ada başına web süreci, Windows'ta ada başına kullanıcı veri klasörü (ada başına tarayıcı süreci de). "Yeni web süreci olan ada": ada yaratılırken tam bir yeni web süreci beliren ada sayısı.

**Windows (WebView2)**

- Ortak ortamda bile **her ada kendi işleyici sürecinde** (6/6). İşleyici paylaşılmıyor; ortak olan tarayıcı, GPU, ağ ve yardımcı süreçler.
- İlk ada ~100 MB (tarayıcı süreci 25–35, GPU 6–10, ağ 6–7, yardımcılar ~5, işleyici ~57 MB). Sonraki her ada **56–66 MB** (300 öğelik sohbet, 200'ü çizili, ~4.500 düğüm; JS yığını 3,7 MB).
- Neredeyse boş sohbetle (4 öğe) ada başına **22–29 MB**: WebView2 işleyicisinin kendi tabanı. Aradaki ~35 MB v2 sayfasının içeriği.
- **`chats-5`: adalar 386–397 MB, uygulama 22–23 MB, birlikte 409–418 MB.** Ada bütçesi 195 MB (R-mac); B14 toplamı 400 MB (R-mac) / 500 MB (öbür platformlar) ve buna hub (70) ile `faustian-mcp` (25) de dahil. Yani WebView2'de adalar tek başına bütçenin iki katı; hub ve MCP paylarıyla toplam 500 MB sınırının hemen üstünde.
- Ada başına veri klasörü ("ayrı") her adaya bir tarayıcı süreci daha ekliyor (ada başına ~100 MB): kullanılmamalı.
- Bir tur akıtmak işleyici başına 8–17 MB ekliyor (x64, beş ada: 290 → 333 MB; 4 öğelik sohbetlerle 108 → 194 MB).
- **Ilık durum donuk kadar geri veriyor**: gizli + düşük bellek düzeyiyle üç ada 505 → 304 MB (arm64) ve 498 → 301 MB (x64), yok edilince 300 ve 297 MB. Ölçü özel çalışma kümesi; düşük düzey sayfaları çalışma kümesinden çıkarıyor, ayrılan bellek (commit) ölçülmedi. Yine de: WebView2'de görünmeyen adayı yok etmek yerine düşük düzeye almak, fiziksel bellekte neredeyse aynı kazancı veriyor ve geri dönüş anında (§6: gizliden görünüre ~30 ms).

**Linux (WebKitGTK)**

- **GPU'suz koşucuda yazılım GL belleği her şeyi örtüyor.** Bileşikleştirme açıkken ada başına artış ortak süreçte 36–116 MB, ayrı süreçlerde 166–203 MB; kapalıyken 14–23 ve 56–84 MB. Web sürecinin belleği anonim bellek ve süreçte Mesa'nın LLVM tabanlı yazılım sürücüsü yüklü (bu Mac'teki kapsayıcıda `smaps` ile bakıldı; sayı değil, neden). Gerçek GPU'lu bir makinede bu payın ne olacağı ölçülmedi; iki sütun alt ve üst sınır gibi okunmalı.
- Bileşikleştirme kapalı, ortak süreç: ilk ada ~150 MB (web süreci ve ağ süreci; paylaşılan kitaplıkların payı tek süreç olduğu için ona yazılıyor), sonraki her ada **14–23 MB** (300 öğe), neredeyse boş sohbetle 3–6 MB. Ada başına süreçle 56–84 MB.
- `chats-5` (bileşikleştirme kapalı, ortak): adalar 289–293 MB. Uygulamanın kendisi 169–197 MB: GPUI de yazılım Vulkan sürücüsüyle çiziyor; Windows'ta aynı pencere 16–23 MB.
- Ortak süreçte web görünümünü yok etmek belleği geri vermiyor (arm64: 515 → 510 MB; x64: 507 → 499 MB); ayrı süreçlerde veriyor (808 → 597 ve 737 → 546 MB). WebKitGTK'da ılık için bir bellek düzeyi yok; gizlemek bir şey değiştirmiyor.

**Ada başına bellek ölçme yöntemi (seçilen)**

- **Yaratılırken süreç listesinin farkı**: ada yaratılmadan önce ve sonra uygulamanın süreç ağacı örneklenir; arada beliren web süreci o adanındır. WebView2'de her kipte 6/6 adada tam bir yeni işleyici süreci verdi; WebKitGTK'da ada başına süreç kipinde 6/6. Sonra o sürecin belleği doğrudan okunur.
- WebKitGTK'da ortak süreç kipinde ada başına süreç yok; ölçülebilen yalnız toplamdaki artış. Ada yöneticisi orada sabit bir ada tahmini kullanmalı (bu koşuda 300 öğelik sohbet için 14–23 MB) ve toplamı izlemeli.
- WebView2'nin onaylı yolu `GetProcessExtendedInfos` (süreç türü ve ilişkili çerçeveler); fark yöntemi aynı sonucu daha az kodla verdiği için burada kullanılmadı. Ada yöneticisinde (3d71k6) süreç bir kez eşlenip sonra `GetProcessExtendedInfos` ile doğrulanabilir.
- macOS'ta WebKit süreçleri uygulamanın torunu değil (XPC hizmetleri, launchd başlatır); fark yöntemi orada ad ile yapılmalı (`com.apple.WebKit.WebContent`), plan/03'teki ilk ölçümün yaptığı gibi. Bu denemede denenmedi.

Adım tabloları (Windows x64 ve Linux x64, ortak kip; öbürleri CI çıktısında, `s3-chats-<hedef>` eserlerinde `runs/memory-*/report.json`):

**Windows x64, ortak** (ölçü: private_ws; sohbet başına 300 öğe)

| Adım | Toplam MB | Uygulama MB | Motor MB | Web süreci MB (adet) | Tarayıcı MB | GPU MB | Ağ MB | Öbür MB |
|---|---|---|---|---|---|---|---|---|
| window only | 15,5 | 15,5 | 0,0 | 0,0 (0) | 0,0 | 0,0 | 0,0 | 0,0 |
| 1 chat island(s) | 118,4 | 18,6 | 99,8 | 56,8 (1) | 26,3 | 5,8 | 6,4 | 4,5 |
| 2 chat island(s) | 179,2 | 19,5 | 159,7 | 114,8 (2) | 27,7 | 6,0 | 6,7 | 4,5 |
| 3 chat island(s) | 244,3 | 20,6 | 223,7 | 176,2 (3) | 29,9 | 6,2 | 6,8 | 4,6 |
| 4 chat island(s) | 302,9 | 21,7 | 281,2 | 231,2 (4) | 32,1 | 6,4 | 6,9 | 4,6 |
| 5 chat island(s) | 364,8 | 22,6 | 342,2 | 290,5 (5) | 33,4 | 6,5 | 7,0 | 4,6 |
| chats-5 steady | 408,7 | 22,9 | 385,8 | 332,8 (5) | 34,1 | 6,9 | 6,9 | 5,1 |
| 6 chat island(s) | 466,3 | 23,7 | 442,6 | 391,5 (6) | 32,7 | 6,8 | 6,8 | 4,9 |
| six chats and the shell | 497,8 | 24,1 | 473,6 | 413,5 (7) | 37,4 | 10,7 | 7,2 | 4,9 |
| three chats warm (hidden) | 301,4 | 24,1 | 277,2 | 223,4 (7) | 34,7 | 7,5 | 6,8 | 4,9 |
| three chats frozen (web views destroyed) | 297,0 | 21,9 | 275,1 | 222,1 (4) | 33,9 | 7,5 | 6,8 | 4,9 |

**Windows x64, ortak, 4 öğelik sohbetler** (ölçü: private_ws; sohbet başına 4 öğe)

| Adım | Toplam MB | Uygulama MB | Motor MB | Web süreci MB (adet) | Tarayıcı MB | GPU MB | Ağ MB | Öbür MB |
|---|---|---|---|---|---|---|---|---|
| window only | 15,4 | 15,4 | 0,0 | 0,0 (0) | 0,0 | 0,0 | 0,0 | 0,0 |
| 1 chat island(s) | 85,2 | 17,6 | 67,6 | 21,7 (1) | 26,4 | 8,6 | 6,4 | 4,5 |
| 2 chat island(s) | 107,0 | 17,7 | 89,3 | 43,3 (2) | 28,9 | 6,0 | 6,6 | 4,6 |
| 3 chat island(s) | 130,5 | 17,9 | 112,5 | 64,6 (3) | 30,4 | 6,2 | 6,7 | 4,6 |
| 4 chat island(s) | 154,2 | 18,2 | 136,0 | 86,3 (4) | 32,0 | 6,3 | 6,8 | 4,6 |
| 5 chat island(s) | 181,3 | 18,3 | 162,9 | 108,2 (5) | 33,6 | 9,6 | 6,9 | 4,6 |
| chats-5 steady | 265,8 | 18,7 | 247,1 | 194,2 (5) | 34,0 | 6,9 | 6,9 | 5,1 |
| 6 chat island(s) | 289,7 | 18,8 | 270,9 | 216,5 (6) | 35,4 | 7,0 | 7,0 | 5,1 |
| six chats and the shell | 312,8 | 19,2 | 293,6 | 236,4 (7) | 34,8 | 10,5 | 7,0 | 4,9 |
| three chats warm (hidden) | 206,6 | 19,2 | 187,4 | 133,6 (7) | 34,9 | 7,4 | 6,7 | 4,9 |
| three chats frozen (web views destroyed) | 204,2 | 18,9 | 185,3 | 131,3 (4) | 35,0 | 7,4 | 6,7 | 4,9 |

**Linux x64 · bileşikleştirme kapalı, ortak** (ölçü: pss; sohbet başına 300 öğe)

| Adım | Toplam MB | Uygulama MB | Motor MB | Web süreci MB (adet) | Tarayıcı MB | GPU MB | Ağ MB | Öbür MB |
|---|---|---|---|---|---|---|---|---|
| window only | 168,5 | 168,5 | 0,0 | 0,0 (0) | 0,0 | 0,0 | 0,0 | 0,0 |
| 1 chat island(s) | 337,0 | 189,6 | 147,4 | 129,7 (1) | 0,0 | 0,0 | 17,7 | 0,0 |
| 2 chat island(s) | 357,6 | 191,2 | 166,5 | 148,7 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 3 chat island(s) | 380,3 | 192,8 | 187,5 | 169,8 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 4 chat island(s) | 399,7 | 194,1 | 205,7 | 187,9 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 5 chat island(s) | 418,0 | 195,6 | 222,4 | 204,6 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| chats-5 steady | 482,6 | 193,5 | 289,1 | 271,3 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 6 chat island(s) | 497,0 | 197,6 | 299,4 | 281,6 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| six chats and the shell | 507,0 | 202,1 | 304,9 | 287,1 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| three chats warm (hidden) | 507,8 | 203,3 | 304,5 | 286,7 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| three chats frozen (web views destroyed) | 498,5 | 202,3 | 296,2 | 278,4 (1) | 0,0 | 0,0 | 17,8 | 0,0 |

**Linux x64, ortak** (ölçü: pss; sohbet başına 300 öğe)

| Adım | Toplam MB | Uygulama MB | Motor MB | Web süreci MB (adet) | Tarayıcı MB | GPU MB | Ağ MB | Öbür MB |
|---|---|---|---|---|---|---|---|---|
| window only | 168,8 | 168,8 | 0,0 | 0,0 (0) | 0,0 | 0,0 | 0,0 | 0,0 |
| 1 chat island(s) | 462,4 | 187,6 | 274,8 | 257,1 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 2 chat island(s) | 573,4 | 189,1 | 384,3 | 366,5 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 3 chat island(s) | 686,5 | 190,6 | 495,9 | 478,2 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 4 chat island(s) | 785,6 | 191,9 | 593,6 | 575,9 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 5 chat island(s) | 899,0 | 193,3 | 705,7 | 687,9 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| chats-5 steady | 1102 | 193,9 | 907,9 | 890,1 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| 6 chat island(s) | 1137 | 195,8 | 941,6 | 923,8 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| six chats and the shell | 1262 | 200,6 | 1061 | 1043 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| three chats warm (hidden) | 1265 | 204,4 | 1061 | 1043 (1) | 0,0 | 0,0 | 17,8 | 0,0 |
| three chats frozen (web views destroyed) | 1175 | 203,0 | 971,9 | 954,2 (1) | 0,0 | 0,0 | 17,8 | 0,0 |

Adım adları: "window only" yalnız pencere; "N chat island(s)" N sohbet adası; "chats-5 steady" beş sohbet birer tur akıttıktan 30 s sonra; "six chats and the shell" altı sohbet ve kabuk; "three chats warm (hidden)" üçü gizli; "three chats frozen" üçünün web görünümü yok edilmiş.

## 6. UI-S3.4: ilk çizim, donuktan canlıya, v2 ile yan yana

Senaryo `switch`: altı sohbet adası birer birer yaratılır; her biri için adanın yaratılma isteğinden itibaren: sayfanın `sys.hello`'su, v2 sayfasının "sohbet çizildi" iletisi (`rendered`), iki animasyon karesi sonra "ekranda". Sonra 3 numaralı bölme beş kez dondurulup canlandırılır: web görünümü yok edilir, yeniden yaratılır, sohbet (300 öğe) yeniden verilir; süre yaratma isteğinden yazı kutusunun metin kabul ettiği ana kadar. Öbür beş ada bu sırada canlı. Son olarak aynı bölme beş kez gizlenip gösterilir (ılık).

| Koşucu | Süreçteki ilk ada: hello / sohbet çizildi / ekranda (ms) | Sonraki 5 ada, ortanca: hello / sohbet çizildi / ekranda (ms) | Sayfanın kendi çizim süresi ms (v2 `rendered.ms`), 6 ada ortancası | Donuktan canlıya, girdi alana kadar ms: ortanca / p95 / en çok (5 tur) | Gizliden görünüre ms: ortanca / p95 / en çok |
|---|---|---|---|---|---|
| Linux x64 · tek web süreci | 219,8 / 495,1 / 626,5 | 370,8 / 521,7 / 611,4 | 155 | 876,8 / 908,6 / 908,6 | 17,7 / 17,9 / 17,9 |
| Linux x64 · tek web süreci · bileşikleştirme kapalı | 121,5 / 377,0 / 449,0 | 311,0 / 439,8 / 497,3 | 124 | 702,5 / 719,7 / 719,7 | 17,4 / 17,8 / 17,8 |
| Linux x64 · ada başına web süreci | 177,4 / 438,8 / 553,9 | 112,9 / 408,7 / 512,1 | 236 | 658,5 / 860,8 / 860,8 | 17,7 / 19,9 / 19,9 |
| Linux x64 · ada başına web süreci · bileşikleştirme kapalı | 111,8 / 357,4 / 420,1 | 75,9 / 337,2 / 408,1 | 206 | 417,6 / 431,3 / 431,3 | 17,2 / 17,2 / 17,2 |
| Linux arm64 · tek web süreci | 189,4 / 589,7 / 776,5 | 577,3 / 822,4 / 963,6 | 242 | 1329 / 1369 / 1369 | 18,1 / 24,8 / 24,8 |
| Linux arm64 · tek web süreci · bileşikleştirme kapalı | 133,1 / 527,6 / 657,4 | 540,8 / 773,0 / 881,1 | 238 | 1221 / 1235 / 1235 | 17,6 / 18,0 / 18,0 |
| Linux arm64 · ada başına web süreci | 183,5 / 589,7 / 784,9 | 125,6 / 567,0 / 756,2 | 367 | 817,7 / 905,1 / 905,1 | 18,2 / 18,2 / 18,2 |
| Linux arm64 · ada başına web süreci · bileşikleştirme kapalı | 130,2 / 521,8 / 648,5 | 91,2 / 514,6 / 648,2 | 349 | 634,9 / 640,5 / 640,5 | 17,8 / 17,8 / 17,8 |
| Windows x64 | 584,1 / 778,4 / 818,4 | 71,5 / 209,7 / 258,5 | 103 | 241,9 / 255,4 / 255,4 | 29,3 / 31,3 / 31,3 |
| Windows arm64 | 278,7 / 424,0 / 468,2 | 72,0 / 189,1 / 231,7 | 87 | 236,0 / 237,1 / 237,1 | 29,4 / 30,3 / 30,3 |

- **Donuktan canlıya, Windows: 229–255 ms** (iki mimari, 5'er tur; x64 236,9–255,4, arm64 229,4–237,1). Bu, anlık görüntü çizimi olmadan, sıfırdan web görünümüyle. B2 bütçesi (≤ 500 ms) R-mac için; macOS ölçülmedi, kutu açık.
- Linux koşucularında ortanca 0,4–1,3 s: ada başına süreçle ve bileşikleştirme kapalıyken en kısa (x64: 418 ms, arm64: 635 ms). Ortak süreçte yeni sayfa, öbür beş sayfayla aynı iş parçacığında kuruluyor.
- Süreçteki ilk ada motoru da başlatıyor (Windows'ta 0,5–0,8 s'de ekranda; S1'in gördüğü gibi WebView2'nin ilk açılışı koşudan koşuya saniyelerce oynuyor, bkz. §1'deki 7–8 s'lik iki soğuk açılış).
- Gizliden görünüre (ılık) ~30 ms (Windows), ~18 ms (Linux): bir-iki kare.

**v2 ile yan yana** (v2 sayıları bu koşuda ölçülmedi; kaynakları yanında, başka makinede):

| Ölçü | v2 | Bu deneme (CI koşucuları) |
|---|---|---|
| Görünür sohbet canlı (B2: süreç başından, sohbet çizilip yazı kutusu girdi alana kadar; hub çalışıyor) | ~1,3–1,9 s (plan/09 B2, "bugün"; Apple M5) | donuktan canlıya 229–255 ms (Windows), 0,4–1,4 s (Linux); süreçteki ilk ada ekranda 0,5–0,8 s (Windows), 0,4–0,8 s (Linux) |
| Sayfanın sohbeti çizme süresi (v2'nin kendi `rendered.ms` ölçüsü, son 200 öğe) | 3.000 öğelik sohbet: ilk seferde 24 ms, sekme yeniden gösterilince 13–15 ms (v2 `docs/plans/memory.md`, uygulamada); 5.000 öğe, ekransız Chrome: 16 ms | 300 öğe: ortanca 87–103 ms (Windows), 124–367 ms (Linux); 5.000 öğe: 81–104 ms (Windows) |
| Akan güncelleme başına sayfa süresi | 0,3–0,4 ms (aynı belge, ekransız Chrome, son 200 öğe çizili) | ortanca 2,1–2,2 ms (Windows), 4–10 ms (Linux, ortak süreç) |
| Sohbet sekmesinin belleği | sekme başına ~130 MB (sahibin Mac'i, `retainContextWhenHidden`); 6 sohbette editörün işleyicileri 561–663 MB (aynı belge) | ada başına 56–66 MB (WebView2), 14–23 MB (WebKitGTK ortak süreç, yazılım GL'siz) |

Aynı ölçü, farklı makine ve farklı içerik: v2 sayıları Apple silikonunda, v2'nin kendi uydurma sohbetiyle; buradakiler 4 çekirdekli GPU'suz sanal makinelerde, 318 ya da 233 px genişliğinde bölmede, diff ve kod bloklu sentetik sohbetle (`chat-skin.js` de her çizimden sonra çalışıyor). Sayfa süresindeki fark bunların toplamı; hangisinin payı ne, ölçülmedi.

## 7. UI-S3.5: 5.000 öğelik sohbette kaydırma

Senaryo `scroll`: bir bölmede 5.000 öğelik sohbet (yanında beş sıradan sohbet canlı). Sayfa v2'deki gibi son 200 öğeyi çizer. Sonda üç şey yapar: (1) sondan yukarı 20 s boyunca saniyede 3.000 px hızla, her animasyon karesinde bir adım kaydırır; (2) günlüğü en üstte tutup sayfanın 5.000 öğenin hepsini çizmesini sağlar (v2 sayfası üste varılınca 200 öğe daha çizer; bu adım onu art arda 24 kez tetikler); (3) bütün sohbet belgedeyken 20 s daha kaydırır.

**Birinci geçiş ne yaptı, ne yapmadı (düzeltme).** Bu raporun ilk hâli birinci geçişte sayfanın "üste yaklaştıkça 200'er öğe daha çizdiğini" söylüyordu. Kayıtlar öyle demiyor: altı koşunun altısında birinci geçiş 60,0–60,1 bin px yol aldı (20 s × 3.000 px), hiç dönmedi (`turns 0`) ve geçişin sonunda çizili öğe sayısı hâlâ 200'dü. Yani geçiş, son 200 öğenin oluşturduğu günlüğün üstüne 20 s'de varamadı ve "200 öğe daha çiz" yolu bu geçişte **hiç çalışmadı**. (200 öğeli günlüğün yüksekliği kaydedilmedi; 5.000 öğeli günlük 1,58–2,15 milyon px olduğuna göre orantıyla 63–86 bin px eder, 60 bin px'lik yoldan uzun. Bu bir tahmin, ölçüm değil.) O yol yalnız ikinci adımda çalıştı, topluca: 4.800 öğe 46 karede, 3,4–15,4 s'de çizildi; o adımın kare aralıkları ayrıca kaydedilmedi.

- Birinci geçişin gösterdiği: belge değişmezken (200 öğe çizili) betikle kaydırmada ana iş parçacığının kare üretimi.
- Göstermediği: geçmişe doğru kaydıran okurun yaşadığı şey, yani kaydırma sürerken 200 öğenin belgeye eklenmesinin kareye maliyeti. Bunu bu denemede hiçbir sayı ölçmüyor. İkinci adım (46 kare, 3,4–15,4 s) o eklemelerin pahalı olduğunu düşündürür ama kaydırma sırasındaki tek bir eklemeyi ölçmez. Kare aralıkları `requestAnimationFrame` zaman damgalarından; "düşen": ortanca aralığın 1,5 katını aşan aralıkların yuttuğu kare sayısı.

| Koşucu | Tam güncelleme (bayt) | Sohbet çizildi ms (sayfanın kendi süresi) | En üste gidince 5.000 öğe çizildi (ms) | Belgedeki düğüm | Son 200 öğe çiziliyken: kare, ortanca aralık / p95 / en çok ms, düşen | 5.000 öğe çiziliyken: kare, ortanca aralık / p95 / en çok ms, düşen |
|---|---|---|---|---|---|---|
| Linux x64 | 4638305 | 866,7 (105) | 5000 öğe, 10918 ms | 108401 | 1188; 17 / 19 / 84; 19 | 92; 218 / 244 / 271; 0 |
| Linux x64 · bileşikleştirme kapalı | 4638305 | 1711 (100) | 5000 öğe, 6174 ms | 108401 | 1307; 16 / 17 / 17; 0 | 962; 20 / 28 / 47; 12 |
| Linux arm64 | 4638305 | 2106 (195) | 5000 öğe, 15385 ms | 108401 | 1143; 17 / 23 / 151; 55 | 68; 301 / 318 / 335; 0 |
| Linux arm64 · bileşikleştirme kapalı | 4638305 | 2248 (198) | 5000 öğe, 9078 ms | 108401 | 1306; 16 / 17 / 17; 0 | 956; 21 / 24 / 35; 1 |
| Windows x64 | 4638305 | 502,1 (104) | 5000 öğe, 3749 ms | 108401 | 1281; 15,6 / 15,7 / 15,8; 0 | 1265; 15,6 / 15,7 / 203,2; 16 |
| Windows arm64 | 4638305 | 472,4 (81) | 5000 öğe, 3358 ms | 108401 | 1281; 15,6 / 15,7 / 15,8; 0 | 1264; 15,6 / 15,7 / 249,9; 17 |

- 5.000 öğelik tam güncelleme 4,6 MB'lık tek ileti; sayfa yine yalnız son 200'ü çizdiği için ilk çizim 300 öğelik sohbetle aynı büyüklükte.
- **Son 200 öğe çiziliyken, belge değişmeden**: Windows'ta 20 s'de düşen kare yok (64 Hz; koşucunun sanal ekranı). Linux'ta bileşikleştirme kapalıyken de yok; yazılım bileşikleştirmeyle var (19 ve 55).
- **5.000 öğenin hepsi çiziliyken** (108.401 düğüm, 1,6–2,2 milyon px yüksekliğinde günlük): Windows'ta 20 s'de 16–17 kare düşüyor, en uzun aralık 0,2–0,25 s; Linux'ta bileşikleştirme kapalıyken 1 ve 12 kare düşüyor, kare aralığı 16'dan 20–21 ms'ye çıkıyor; yazılım bileşikleştirmeyle saniyede 3–5 kare.
- **Yazılı açık (B8):** B8 "R-mac'te 120 Hz'de düşen kare yok" diyor. Burada 120 Hz ekran yok, R-mac yok, macOS koşusu yok; ölçülen, koşucuların 60–64 Hz sanal ekranında ana iş parçacığının kare üretimi. Kaydırma betikle (`scrollTop`) yapıldı; gerçek tekerlek ya da dokunmatik yüzey kaydırması motorun bileşikleştirici iş parçacığında yürür ve burada ölçülmedi. Sonuç B8'i ne doğrular ne çürütür; gösterdiği şu: v2 sayfası çizilen öğe sayısını sınırlamıyor ve bütün sohbet belgeye girince WebView2'de bile kare düşüyor. Plan/03 §4.8'in sınırı (en çok ~2.000 öğe düğümü, `content-visibility: auto`) v3 sohbet adasında uygulanmalı ve B8 onunla, gerçek ekranda ölçülmeli.

## 8. UI-S3.6: G0 için karar önerisi

Soru: bölme başına ada mı, erken yerel sohbet günlüğü mü? Planın kuralı (plan/12 R2-1, plan/03 §4.8): gerçek sohbet adası R-mac'te 35 MB'ı aşarsa ya da B14 bozulursa yedek, yerel sohbet günlüğü.

Bu denemenin gösterdikleri:

| | Sonuç | Kaynak |
|---|---|---|
| v2 sayfaları ada olarak çalışıyor mu | evet, değişmeden; CSP için 8 küçük yer | §3 |
| Altı canlı akış | WebView2: evet. WebKitGTK: yazılım GL'siz ve ada başına süreçle evet; tek süreçte bir koşucuda evet, öbüründe hayır | §4 |
| Donuktan canlıya | WebView2: ~0,25 s; WebKitGTK: 0,4–1,4 s (CI) | §6 |
| Ada başına bellek, 300 öğelik sohbet | WebView2: 56–66 MB. WebKitGTK (yazılım GL'siz): ortak süreçte 14–23 MB, ada başına süreçle 56–84 MB | §5 |
| Ada başına taban (neredeyse boş sayfa) | WebView2: 22–29 MB | §5 |
| `chats-5`, adalar | WebView2: 386–397 MB; WebKitGTK (yazılım GL'siz): ortak 289–293 MB, ayrı 459–516 MB. Bütçe 195 MB | §5 |
| macOS (WKWebView) | **ölçülmedi** | – |

Önerim (karar sahibin):

1. **Yedeğe (yerel sohbet günlüğü) geçip geçmemek bu denemeyle kararlaştırılamaz: ölçüt R-mac'te, macOS ise ölçülmedi.** İşlev, akış ve geçiş süreleri bölme başına adayı destekliyor. Bellek desteklemiyor: Windows'ta ada başına 56–66 MB ölçütün (35 MB) üstünde ve `chats-5`, hub ile MCP paylarıyla, B14'ün öbür platformlar sınırının (500 MB) ucunda. G0 kararı macOS ölçümünü beklemeli: sahibin Mac'inde, elle, makine sakinken (plan/13'ün ölçüm kararı). Bunun için `s3-chats`'e bir macOS barındırıcısı gerekiyor; bu maddede yazılmadı (§11). Önerim: o ölçüm ada başına ≤ 35 MB çıkarsa bölme başına adayla devam edilsin ve Windows 2. maddedeki önlemlerle tutulsun; çıkmazsa planın yedeği.
2. **Windows için ada bütçesi 195 MB'ta tutulamaz; bütçe ya da canlı ada sayısı Windows'a göre ayarlanmalı.** WebView2'de işleyicinin tabanı ada başına 22–29 MB ve sabit pay ~45 MB: beş canlı ada, sayfa bedavaya çizilse bile ~160–190 MB. v2 sayfasıyla 386–397 MB. Seçenekler: (a) Windows'ta B14'ün "öbür platformlar" sınırı (500 MB) esas alınır ve ada bütçesi ~400 MB yazılır; hub ve MCP paylarıyla sınırda kalır; (b) canlı ada sayısı görünür bölmelerle sınırlanır, öbürleri düşük bellek düzeyinde ılık tutulur (ölçüldü: fiziksel bellekte donuk kadar kazandırıyor, geri dönüş ~30 ms); (c) sohbet sayfası hafifletilir (çizilen öğe sınırı, §7; tabanla arasındaki ~35 MB'ın ne kadarının DOM olduğu ölçülmedi).
3. **Linux'ta "tek web süreci" kararı yeniden düşünülmeli**: belleği düşürüyor (ada başına 14–23 MB'a karşı 56–84 MB) ama altı canlı akışı tek iş parçacığına bağlıyor (§4). Orta yol denenmedi (ör. görünür ve akan adalar ayrı süreçte, öbürleri ortak).
4. **Çizilen öğe sınırı v3 sohbet adasına girmeli** (§7); B8 onunla ölçülür.
5. **Windows kökeni `.localhost`** (§1), köprüde üç işlevlik değişiklik.

## 9. Denetimlerin öz sınaması

Her senaryonun denetimleri raporda ad ad listelenir; biri kırmızıysa süreç 1 ile çıkar. Bu denetimlerin gerçekten düşebildiği CI'da kasıtlı hatalarla gösterildi (`src/mutate.rs`; yalnız `test-hooks` cargo özelliğiyle derleniyor, özelliksiz derlemede `--mutate` reddedilir). `ci/mutations.sh` her hatayla ilgili senaryoyu bir kez koşar; o hatayı koruyan denetim kırmızı değilse, süreç 1 ile çıkmadıysa ya da rapor yazılmadıysa adım düşer.

| Kasıtlı hata | Senaryo | Kırmızıya dönen denetim |
|---|---|---|
| `page-error`: sohbet sayfasına hata fırlatan bir betik eklenir | `render` (plan CSP'si) | "no script error, failed resource or unhandled rejection" (6 sohbet) |
| `page-error` | `render-style-attr` | "nothing a console would show as an error" (6 sohbet) |
| `no-full-update`: hub sayfanın `ready`'sine cevap vermez | `render` | "every chat page drew its chat" |
| `drop-updates`: hub her beşinci akış güncellemesini atlar | `stream` | "every streamed update reached the page, in order" (6 sohbet) |
| `short-chat`: uzun sohbet 5.000 yerine 150 öğe | `scroll` | "… every item was drawn" |
| `blind-sampler`: bellek örnekleyici yalnız kendi sürecini görür | `memory` | "the sampler sees the engine's processes" |

CI çıktısı (Linux, x64 ve arm64 aynı):

```
Linux x64
CAUGHT page-error in render: "no script error, failed resource or unhandled rejection" is red (6 check(s)), exit 1
CAUGHT page-error in render-style-attr: "nothing a console would show as an error" is red (6 check(s)), exit 1
CAUGHT no-full-update in render: "every chat page drew its chat" is red (1 check(s)), exit 1
CAUGHT drop-updates in stream: "every streamed update reached the page" is red (6 check(s)), exit 1
CAUGHT short-chat in scroll: "every item was drawn" is red (1 check(s)), exit 1
CAUGHT blind-sampler in memory-shared: "the sampler sees the engine's processes" is red (1 check(s)), exit 1

Linux arm64
CAUGHT page-error in render: "no script error, failed resource or unhandled rejection" is red (6 check(s)), exit 1
CAUGHT page-error in render-style-attr: "nothing a console would show as an error" is red (6 check(s)), exit 1
CAUGHT no-full-update in render: "every chat page drew its chat" is red (1 check(s)), exit 1
CAUGHT drop-updates in stream: "every streamed update reached the page" is red (6 check(s)), exit 1
CAUGHT short-chat in scroll: "every item was drawn" is red (1 check(s)), exit 1
CAUGHT blind-sampler in memory-shared: "the sampler sees the engine's processes" is red (1 check(s)), exit 1
```

Köken deneyinin dedektörü ayrıca kendi denetim adlarıyla sınanıyor (§1): ilk CI koşusunda betiğin kendisi hatalıydı (paketlerde görülen adları "görülmedi" sayıyordu) ve adım bu yüzden düştü; düzeltildi. Kararla birlikte denetime çevrilen betikte bir de kasıtlı hata geçişi var (`planted`, §1 "Karar ve uygulama"): ada adı gibi başlayan bir ad bilerek sorduruluyor ve görülmezse adım düşüyor.

Öz sınama yalnız Linux'ta koşuyor; Windows'ta aynı ikili ve aynı denetimler var ama kasıtlı hatalar orada koşulmadı.

## 10. CI koşuları

| Koşu | Commit | Sonuç | Ne gösterdi |
|---|---|---|---|
| 51784174497 | 395846e | iptal | ilk itme; yerine a338d7b geldi (kendi itmem iptal etti) |
| 51784664753 | a338d7b | kırmızı / iptal | Windows x64 ve arm64: derleme, testler ve altı senaryo koştu; köken adımı betik hatasıyla düştü (adlar paketlerdeydi, betik göremedi), `render` o sürümün "konsolda hiçbir şey yok" denetimiyle düştü (CSP stil raporları). Linux arm64: aynı `render` ve kare hızına bağlı bir `scroll` denetimi düştü; öz sınama beş hatanın beşini yakaladı. Linux x64 koşucu alamadan yerine yeni itme geldi |
| 51789804519, 51790156325 | 9dc2971, 0d34ad0 | iptal | kuyrukta beklerken yerlerine yeni itme geldi |
| **51790580213** | **c6f1388** | **yeşil** | Bu raporun bütün sayıları. Linux x64 ve arm64: fmt, clippy (özellikli ve özelliksiz), testler, 19 senaryo koşusu, öz sınama (6/6). Windows x64 ve arm64: clippy, testler, köken deneyi (iki kip), 8 senaryo koşusu |

Aynı PR `Cargo.lock`'a dokunduğu için 15 iş akışı daha tetikleniyor (`crates`, `oracle`, `s1-*`, …). Yerine yenisi gelen kendi koşularımı iptal ettim; başkasının koşusuna dokunmadım.

## 11. Ölçülmeyenler, sınırlar, başka maddelere notlar

**Ölçülmeyenler**

- **macOS (WKWebView): hiçbir şey.** Bu denemenin macOS barındırıcısı yok. Neden: bellek ve açılış sayıları yalnız CI koşucularından alınabiliyor, macOS CI ücretsiz kuyrukta koşucu almıyor, gizli pencerede WKWebView kare üretmiyor (S1). R-mac'e bağlı üç kutu (UI-S3.3'ün R-mac sayısı, UI-S3.4, B14 karşılaştırması) bu yüzden açık. Barındırıcı yazılırsa (S1'in `mac.rs`'i örnek; WebKit süreçleri ad ile eşlenir) ölçüm sahibin Mac'inde elle yapılabilir.
- Gerçek GPU'lu Linux ve Windows makinesi; 120 Hz ekran; gerçek tekerlek kaydırması; gerçek ajan ve gerçek hub (sahte hub uygulamanın içinde, ayrı süreç değil); `hljs` ile kod renklendirme (v2 sohbet çerçevesinde de yok); odak, pano, IME (h5mf9j); anlık görüntüyle dondurma (8vqsp0); WebView2'de ayrılan bellek (commit).
- Her sayı tek koşudan. Yayılım ölçülmedi.

**Sınırlar**

- Bölmeler dar (318 × 359 ve 233 × 339 px): metin daha çok satıra bölünüyor, sayfa daha uzun.
- Sentetik sohbet gerçek sohbetten farklı: araç çıktıları kısa (en çok 40 satır), görsel yok.
- Linux'ta PSS, Windows'ta özel çalışma kümesi: iki işletim sistemi arasında sayı sayıya karşılaştırma yapılmamalı.
- **Sahte hub'ın hız denetimi kendine karşı ölçüyordu.** `stream` senaryosunun "the hub kept v2's rate (one update per 40 ms when text arrives)" denetimi ve `hub.rs`'in birim testi, akışı `hub.rs`'teki iki sabite (`CADENCE`, `CHARS_PER_SECOND`) göre kuruyor ve yine o sabitlere göre ölçüyordu. İnceleme bunu sabitleri değiştirerek gösterdi: 40 ms yerine başka bir aralık ve saniyede 240 yerine başka bir karakter hızı birim testlerinden de CI denetiminden de geçiyordu. Yani #169'un akış sayıları "40 ms'de bir, saniyede ~240 karakter" varsayımına dayanıyor ama o koşuda bunu sabitlerden bağımsız doğrulayan bir şey yoktu (sabitler o commit'te 40 ms ve 240'tı; kaynakta okunabilir). `fix/origin-localhost` PR'ında bir birim testi iki sayıyı yazıyla sabitliyor (40 ms, 240) ve akışın bir güncellemede 40 ms'lik payın izin verdiğinden (9,6; en çok 10 karakter) fazla metin eklemediğini sabitlerden bağımsız sayıyor. Senaryodaki denetim hâlâ sabitlere göre ölçüyor: o, koşucunun zamanlayıcısının planı tutup tutmadığını gösterir, planın doğru olduğunu değil.
- Bellek ölçüsünün adı da sabitlenmemişti: Linux'ta `smaps_rollup` okunamazsa süreç sessizce RSS ile ölçülürdü (toplamı şişirir). Bu koşunun kayıtlarında her örnek `pss` (Linux) ve `private_ws` (Windows); `fix/origin-localhost` PR'ında `memory` senaryosu bunu denetime çevirdi.

**Başka maddelere notlar**

- **3d71k6 (ada yöneticisi)**: WebView2'de ılık = gizli + `MemoryUsageTargetLevel = Low` fiziksel bellekte donuk kadar kazandırıyor; WebKitGTK ortak süreçte yok etmek belleği geri vermiyor; ada başına süreç eşlemesi için yaratılırken fark yöntemi çalışıyor; Linux'ta ortak süreç ile altı canlı akış birlikte tutmuyor.
- **Köprü (wqeph2 sonrası)**: Windows kökeni (§1); barındırıcı → sayfa yönünde ileti sınırı yok (4,6 MB gitti); v2 kabuk sayfası iletilerin `origin`'ine bakıyor, sohbet eklentileri `window.parent`'a yazıyor: v3'ün şimi ikisini de karşılamalı (`assets/compat-vscode.js`).
- **Sohbet adası (P1)**: `chat.js:463`, `:524` stil öznitelikleri; çizilen öğe sınırı; `chat-clip.js`'in macOS'ta ⌘V'yi üst sayfaya sorması.
- **Kabuk adası (P1)**: 6 `setAttribute('style')` yeri ya da `style-src-attr 'unsafe-inline'` borcu; Ajanlar alanının `srcdoc` çerçevesi kalkmalı; üst çubuk yerel.
- `s1-island-linux` x86_64 işi bu PR'ın son commit'inde yeşil (koşu 51790580300, iki mimari).

## Yerel koşular (CI değil; hiçbir sayısı bu raporda yok)

- Bu Mac: `cargo test -p s3-chats` (28 test; barındırıcı ve sürücü macOS'ta derlenmez), `cargo clippy` macOS için ve, GPUI'nin derleme betiği için boş çıktı üreten bir `llvm-rc` vekiliyle, Windows hedefi için (depoda yok).
- Bu Mac'te ekransız Linux kapsayıcısı (S1'in `ci/Dockerfile` imajı, arm64, Xvfb): senaryoların işlev denemesi ve öz sınama (6/6 yakalandı). Makine başka işlerle doluydu; süreler anlamsızdı. Yazılım GL'nin bellekteki payı ilk burada görüldü, sonra CI'da ölçüldü.
- v2 sayfa betikleri jsdom'da sahte barındırıcıyla (şim ve sonda dahil): akış doğru, 40 öğe ve 35 kabuk durumu çizildi. Tarayıcı açılmadı.
- `fix/origin-localhost` için (25 Aralık 2026), yine yalnız işlev denemesi: bu Mac'te değişen beş crate'in birim testleri (`s1-bridge` 30, `s1-island` 9, `s1-island-linux` 18, `s1-island-win` 21, `s3-chats` 33) ve `clippy` (macOS; Windows hedefi için aynı `llvm-rc` vekiliyle). Aynı ekransız Linux kapsayıcısında `s3-chats` için fmt, clippy (özellikli ve özelliksiz), testler (35), `origin`, `render`, `render-style-attr` ve `memory-small-nocomp` senaryoları ile öz sınama (6/6 yakalandı). Orada WebKitGTK özel şemalı sayfaya hiç çerez tutmadı (`document.cookie` koyduktan sonra da boş); bu yerel bir gözlem, CI sonucu §1'de. **Windows'ta hiçbir şey yerelde koşmadı**: yeni kökenin WebView2'deki davranışı (çerezler, DNS) yalnız CI'dan biliniyor; `origin-dns.ps1` yerelde yalnız sözdizimi için ayrıştırıldı.
- Hiçbir pencere bu Mac'te gösterilmedi; macOS uygulaması hiç çalıştırılmadı.

## Kabul kutuları

| Kutu | Durum | Gerekçe |
|---|---|---|
| chats-5 senaryosunda editörün kendi belleği ölçüldü ve B14 (≤ 400 MB) ile karşılaştırıldı | **açık** | Windows ve Linux CI'da uygulama + adalar ölçüldü ve bütçeyle karşılaştırıldı (§5). Açık kalan: macOS ölçümü yok (B14 R-mac için); hub ve `faustian-mcp` daha yazılmadı, payları bütçe sayısı |
| İlk çizim süresi v2 ile yan yana yazıldı | işaretli | §6 tablosu; v2 sayıları kaynaklarıyla, bu koşuda ölçülmedi |
| UI-S3.1: sayfalar konsol hatası olmadan çiziliyor | **açık** | Betik hatası yok; planın CSP'siyle stil özniteliği raporları var (8 yer). `style-src-attr 'unsafe-inline'` ile dört koşucuda sıfır. Planın CSP'siyle sıfır olması için v2 dosyalarında 8 küçük düzeltme ya da kabuk için borç kararı gerekiyor |
| UI-S3.2: 6 sohbet gerçekçi hızda akıyor | **açık** | Windows'ta evet (6/6). Linux CI'da yalnız yazılım GL'siz kiplerde (ada başına süreçle iki koşucuda, tek süreçle birinde); macOS ölçülmedi |
| UI-S3.3: R-mac/R-win/R-linux rakamları; ada başına bellek ölçme yöntemi seçildi | **açık** | Windows ve Linux CI rakamları ve yöntem var (§5). R-mac rakamı yok |
| UI-S3.4: R-mac'te donuktan B2 ≤ 500 ms | **açık** | macOS ölçülmedi. Windows CI'da 229–255 ms, Linux CI'da 0,4–1,4 s |
| UI-S3.5: B8: R-mac'te 120 Hz'de düşen kare yok, ya da yazılı açık | işaretli | yazılı açık, §7 |
| UI-S3.6: G0 için karar yazıldı; sahip okudu | **açık** | öneri yazıldı (§8); sahibin okuması bekleniyor |
