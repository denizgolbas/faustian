# nf7db4 RAPOR: CLI denemeleri

Kapsam: CLI-0.1 (Rust istemci), CLI-0.3 (v2 altın derlemi), CLI-0.4 (Windows borusu, MSIX takma adı, Ctrl+C, Türkçe), CLI-0.5 (yerel kimlik çerezi).
Atılacak deneme kodu; üretim koduna dokunulmadı. v2 başvurusu: bu deponun `main` dalı, `824d0c72e2be5b9f705423630369596fed6bf4ba` (uygulama 0.1.79).
Tüm sayılar `logs/` altındaki günlüklere dayanır (macOS yerel, Linux ve Windows GitHub Actions yapıtları).

## Özet

| Ölçüt | Sonuç |
|---|---|
| CLI-0.1 bağlantı: macOS, Linux, Windows (x64 + arm64) | Geçti. Rust istemci v2 hub'ına bağlanır; `status` ve `chats` çıktısı v2 CLI'siyle bayt bayt aynı (42 denetim, her platformda). |
| CLI-0.1 `--version` ≤ 5 ms, `chats --json` ≤ 30 ms (bu Mac) | Geçti. Yük ≈ 10'da ortanca 2,71 ms ve 2,81 ms (aşağıda). |
| CLI-0.3 altın derleme | Kayıt ve şema dönüşümü tamam. 377 vaka v2 CLI'sinden, **bizim yazdığımız sahte hub'a** karşı kaydedildi (gerçek bir v2 penceresine karşı değil). "377/377" **v2'nin kendi kaydını yeniden oynatmasıdır**: kaydın belirleyici olduğunu ve şemayla uyuştuğunu gösterir, Rust'ı değil. **Rust istemci yalnızca 16 vakalık alt kümeyi koşar** (`status`, `chats`, `chats-empty`, `version`). 191 JSON belgesi şemaya uyuyor; şema JSON Schema 2020-12'ye çevrildi. |
| CLI-0.4 MSIX takma adı, boru sahibi denetimi, Ctrl+C, Türkçe | Geçti (x64 ve arm64 gerçek Windows'ta). Hub'ın takma addan başlatılması: kopuk (aşağıda). |
| CLI-0.5 çerez, nonce, HMAC, boru kapma | Geçti (Node örnek hub'ı; gerçek v2 hub'ına yama yapılmadı). |

CI: son tam koşuda `ubuntu-24.04`, `windows-2025` (x64) ve `windows-11-arm` (arm64) yeşil. `macos-15` işi GitHub'ın ücretsiz kuyruğunda uzun süre beklediği için bu raporu yazarken tamamlanmamıştı; macOS sonuçları bu Mac'te yerel koşudan geliyor (`logs/macos/`).

## CLI-0.1: Rust istemci

`cli/`: tek başına (kendi `[workspace]`'i olan) Rust crate, `faustian` ikilisi. Bağımlılıklar küçük: `serde_json`, `hmac`, `sha2`, Unix'te `libc`, Windows'ta `windows-sys`.
Desteklenen: `--version`, `status`, `chats` (metin ve `--json`), `--home`. Hub'a Link protokolüyle (NDJSON, `hello` → `welcome` → `call` → `result`/`bye`) konuşur; hata çıkış kodları v2 ile aynı (0/1/2/3/4/5/6/7/8/124, Ctrl+C 130).

**Doğruluk.** `harness/parity.js` Rust CLI'sini ve v2'nin `cli/faustian.js`'ini aynı hub'a karşı koşar; çıkış kodu, stdout ve stderr bayt bayt eşit, `--json` belgeleri v2'nin `matches()` kurallarıyla denetlenir. 42/42, şu hub'larla:
macOS Node hub, macOS Node SEA hub, Linux Node hub, Linux Node SEA hub, Windows (adlı boru) Node hub'ı, hem x64 hem arm64. Windows'ta SEA ikilisi kurulmadı; orada `remote/hub.js` kullanıldı.

**Süre (bu Mac, yük ortalaması ≈ 10, Node SEA hub, 100 koşu, `spawnSync`; son kodla, `faustian-proto` bağımlılığı dahil):**

| Komut | min | ortanca | p90 | v2 JS (ortanca) |
|---|---|---|---|---|
| `--version` | 1,82 ms | **2,71 ms** | 3,77 ms | 34,1 ms |
| `status --json` | 2,39 ms | 3,06 ms | 4,30 ms | |
| `chats --json` | 2,15 ms | **2,81 ms** | 3,83 ms | 36,4 ms |

Eşikler: `--version` ≤ 5 ms ve `chats --json` ≤ 30 ms: ikisi de altında (günlük: `logs/macos/bench-sea.txt`). Aynı makinede aynı yükte `faustian-proto` bağımlılığından önceki koşu ortanca 1,55 ms ve 2,13 ms vermişti; iki koşu arasındaki fark makinenin gürültüsü (başka işlemler) ile bağımlılığın etkisini ayıramıyor; ikisi de eşiklerin rahat altında. Makine çok yüklüyken (yük 30–50) ortanca `--version` 5,2 ms, `chats --json` 6,8 ms çıkmıştı (en küçük değerler 2,4 ve 2,6 ms): yüklü makinede 5 ms sınırı ortancada aşılabilir.
Karşılaştırma için hosted koşucular (bilgi amaçlı): Linux ortanca 1,32 / 1,87 / 1,73 ms; Windows x64 4,4 / 5,6 / 5,4 ms; Windows arm64 7,7 / 10,1 / 9,7 ms. Windows'ta süreç başlatma maliyeti yüksek ve ölçüm `node`'dan `spawnSync` ile yapılıyor; sınır Mac için konmuştu, Windows sayıları yalnızca kayıt.

## CLI-0.3: v2 altın derlemi

`corpus/`: v2 CLI'si bizim yazdığımız sahte bir hub'a karşı, aşağıdaki dışlananlar hariç her komut × metin/JSON × her hata için koşturuldu; stdout, stderr ve çıkış kodu `cases/*.case.json` olarak depoda.

- `fake-hub.js` deterministik sahte Link hub'ı: `fail{ops,error,code}`, `silent`, `emptyChats`, `states`, `followScript`, `down` senaryoları. Sohbet okuma sayfaları için v2'nin `link/transcript.js`'ini kullanır.
- 96 temel komut tanımından 377 vaka çıkar (usage, çalışmıyor, sohbet yok, belirsiz, izin yok, başarısız, çevrimdışı, zaman aşımı, izin ve diğerleri).
- Ortam sabit: `TZ=UTC`, `LANG=en_US.UTF-8`, `NO_COLOR=1`, `FAUSTIAN_*` silinmiş. `$TMP` ve `$HOME` yolları ve zamana bağlı `resetsAt` normalleştirilir.
- `verify.js` v2'yi yeniden oynatır: 377/377, iki kez koşuldu, aynı sonuç. **Bu, v2'nin kendi kaydını yeniden oynatmasıdır**; Rust'ın 377 vakayla sınandığı anlamına gelmez. JSON belgeleri `cli-output.v1.schema.json` (JSON Schema 2020-12, 39 `$defs`, `convert-schema.js` ile v2 `cli/schema.json`'dan üretildi) ile ajv 2020'de doğrulanır: 191 belge geçerli; 21 çıktı şemada karşılığı olmayan olay satırı ya da adsız belge.
- Rust'ın desteklediği alt küme (`status`, `chats`, boş liste, `--version`): **16/377 vaka**, 16/16 geçti; Windows'ta da (x64 ve arm64). Kalan 361 vaka Rust istemciye karşı koşulmadı (istemcide o komutlar yok).
- Derlem, bizim sahte hub'ımızın cevaplarına karşı v2 CLI'sinin çıktısını sabitler; gerçek hub'ın cevaplarını sabitlemez. Gerçek hub'a karşı karşılaştırma `harness/parity.js` ile yalnızca `status`, `chats`, `--version` ve bilinmeyen komut için yapıldı (42 denetim).

**Bilerek dışarıda bırakılanlar:**
- `open` ve `--launch`: uygulamayı başlatırdı (kural gereği koşulmaz).
- `machine accept`, `--machine/-m`, `--until`'siz `follow`: uzak makine ya da sonsuz akış.
- Hub'a gereksinim duyan komutların "çalışmıyor" varyantı: v2 gerçekten ayrık bir hub başlatır.

**v2 tuhaflığı (olduğu gibi kaydedildi):** `faustian --json` (komutsuz) "unknown command --json" verir.

## CLI-0.4: Windows

Gerçek GitHub koşucularında (x64: `windows-2025`; arm64: `windows-11-arm`):

- **Boru ve v2 hub'ı:** parite 42/42, derlem alt kümesi 16/16 (bkz. `logs/windows-*/checks/`).
- **Ctrl+C:** ConPTY içinde 0x03 yazılarak denendi. Doğrudan: çıkış 130. `cmd.exe`, Windows PowerShell 5.1 ve PowerShell 7 altında da exe 130 yazıp çıkıyor; `cmd /c` 130'u olduğu gibi bildiriyor, PowerShell kabuğu kendi `$LASTEXITCODE`'unu 1 gösteriyor (kabuk yutuyor, exe'den değil).
- **Türkçe metin:** cmd, PS 5.1 ve pwsh 7 konsollarında doğru (`Çalışıyor: şğüöıİ — Türkçe sohbet, öğleden sonra`). stdout dosyaya yönlendirilince 65 bayt UTF-8, BOM yok, LF.
  - **Bulgu:** Windows PowerShell 5.1'in, yerel exe çıktısını değişkene almasında çıktı kod sayfası (koşucuda 437) belirleyici: `├çal─▒┼ƒ…` bozuk çıkar. Exe'nin yazarken kod sayfasını 65001'e çekmesi düzeltmez (PowerShell kodlamayı önceden önbelleğe alır). Betiklerin `[Console]::OutputEncoding`'i kendisi ayarlaması gerekir; CLI tarafında yapılacak bir şey yok.
- **MSIX takma adı** (`uap5:AppExecutionAlias`, `faustian.exe`, `Subsystem="console"`): paket kuruldu, takma ad `WindowsApps` altında, `faustian --version` 0.1.79 verdi; `--version --json` doğru belge; takma addan başlayan exe paket kimliğine sahip. Paketin içinden dışarıdaki hub'a `status --json` ve `chats --json` çalıştı (boru sahibi denetimi geçer; Türkçe takma adlar bozulmadan geçer).
- **Hub'ın takma addan başlatılması: kopuk mu?** Paketin kendi exe'sinin çocukları (düz ya da `BREAKAWAY_ENABLE_PROCESS_TREE` ile) kopmaz: paket kimliğini korur, `%APPDATA%` yazıları pakete sanallaştırılır. Paket dışındaki `node.exe` ise (hub'ın kendisi) çocuk olarak başlatılınca varsayılan olarak paket dışında kalır, gerçek `%APPDATA%`'ya yazar. Sonuç: takma addan başlatılan Node hub'ı paketten kopuk ve gerçek `%APPDATA%` ile çalışır; ama bunu bayrak sağlamaz, hub'ın paket dışı bir exe olması sağlar. Bu S9 bulgusuyla (`plan/p0/s9-msix-breakaway.md`) uyumlu. Hub'ı paketin kendi exe'sine (ör. SEA) çevirirsek durum değişir: o zaman çocuğu paket kimliğini korur ve yazıları sanallaşır. Bu karar verilmeden Windows'ta hub'ın takma addan başlatılması tasarlanmamalı.
- **Boru sahibi denetimi (kapma testi):** `squat-check.ps1` başka bir yerel kullanıcıyla (`sqt`) boru adını kapar. İstemci `GetNamedPipeServerProcessId` → süreç belirteci → SID karşılaştırmasıyla sahibi görür, çıkış 5 ve `wrong-owner` verir; kapan taraf hiçbir bayt almaz. Kontrol: denetim kapatılınca aynı istemci `hello`'sunu (82 bayt) kapana verir. x64 ve arm64'te geçti. Denetim kapalı hataya düşer (SID okunamazsa bağlanmaz) ve hiçbir şey yazmadan önce çalışır.

### Windows'ta öğrenilenler (sonraki işler için)

1. **Eşzamanlı (overlapped olmayan) boru tutamacı G/Ç'yi sıraya sokar:** `ReadFile`'da bekleyen bir okuyucu iş parçacığı yazmayı kilitler. İlk CI koşusu bu yüzden takıldı. Çözüm: tek iş parçacığı, zaman aşımlı okuma (`PeekNamedPipe` yoklaması); Unix'te `set_read_timeout`.
2. **ConPTY:** çocuk `STARTF_USESTDHANDLES` ile ve boş tutamaçlarla yaratılmalı, yoksa üst sürecin yönlendirilmiş stdout'unu devralır ve sahte konsol boş kalır. `CreatePseudoConsole`'dan sonra `in_read` ve `out_write` kapatılmalı. ConPTY ekranı eşzamansız boyar; `ClosePseudoConsole`'dan önce kısa bir bekleme gerekir.
3. **`~` kısaltması** Windows'ta `\` ile gelir; `chats` metin çıktısında v2 ile aynı kalması için ayırıcı yazıldığı gibi korunuyor (birim sınaması var).

## CLI-0.5: yerel kimlik çerezi

`auth/`:
- `link-auth.js`: hub'a alınacak parça. `<home>/.faustian/remote/local.cookie` (32 rastgele bayt; 0600 dosya, 0700 klasör; Windows'ta `icacls /inheritance:r /grant:r` ile yalnızca kullanıcı). Nonce 32 bayt, hex. `mac = hex(HMAC-SHA256(çerez, nonce || client.name))`, `timingSafeEqual` ile doğrulanır. Çerez her hub başlangıcında yenilenir.
- `proto-hub.js`: `welcome`'a nonce ekleyen, `auth{mac}` bekleyen Node örnek hub'ı. Yanlış ya da eksik MAC, ya da `auth`'tan önce gelen `call`: `bye{code:"unauthenticated"}` → istemci çıkışı 5. Reddedilenler `audit.log`'a yazılır (sır içermez).
- Rust tarafı `src/auth.rs`: çerezi okur, MAC'i üretir (birim sınaması Node'un `createHmac` çıktısıyla sabitlenmiş: `5aa156b0…cadab`). Çerez yoksa çıkış 5.
- `test.js`: 18 denetim (Windows'ta 17: kip denetimleri yerine `icacls`): çerez boyu ve kipi, doğru MAC kabul, yanlış çerez, eksik çerez, `auth`'tan önce `call`, başka istemci adına bağlı MAC, tekrar oynatılan MAC, her seferinde yeni nonce, çerez yenilenmesi, denetim kaydında sır yok. macOS, Linux, Windows x64, Windows arm64: hepsi geçti. Windows'ta `icacls local.cookie` yalnızca koşucu kullanıcısını (F) gösteriyor.
- **Boru kapma:** CLI-0.4'teki `wrong-owner` testi.

## Şemada gerekenler (needed in schema)

Rust istemci çıkış kodlarını, hata sözcüklerini ve op adlarını `faustian-proto`'dan (#140) alıyor; `schema/` bu PR'da değiştirilmedi. Şemada olmayan, istemcide `cli/src/codes.rs` içinde adlı duran şeyler:

- **`welcome.nonce` ve `auth{mac}` iletileri** (CLI-0.5) ve `bye{code:"unauthenticated"}`; `bye` için kod değerleri.
- **`not-running`, çıkış 3:** hub yokken istemcinin kendi durumu; şemada bir `ErrorCode` değil (`DRAINING` de 3 verir ama başka anlamda). `status` bu durumda hata değil `{"v":1,"running":false}` ve çıkış 3 yazıyor.
- **`not-allowed` sözcüğü:** v2'nin REFUSED karşılığı `not-allowed`; şemadaki sözcük `refused`. Çıkış aynı (5). v2 uyumluluğu mu, şemadaki ad mı kalacak, karar gerekir. Derlemin ve parite denetiminin dayandığı v2 çıktısı `not-allowed`.
- **`wrong-owner` (çıkış 5):** istemcinin başkasının borusunu reddetmesi; istemci içi, `REFUSED`'ın çıkışını kullanıyor.
- İletişim kuralı sürümü (`protocol`) şemada 4, `MIN_PROTOCOL` 3; istemci `welcome.protocol`'ü şimdilik denetlemiyor.

## Kapsam dışı / yapılmadı

- Gerçek v2 hub'ına yama yapılmadı; `link-auth.js`'in girmesi gereken yer `remote/hub.js` içindeki `join()` (≈ satır 1060). Üretim hub'ında entegrasyon bir sonraki iş.
- Windows'ta hub'ın boru DACL'ini kendisinin kurması (yalnızca sahibi bağlanabilsin) bu işte yok; hub Node olduğu için yalnızca çerez ACL'i denendi, boru sahipliğini istemci denetliyor.
- Unix'te eş kimliği denetimi (`SO_PEERCRED` / `getpeereid`) yok. Yolu koruyan şey 0700 `~/.faustian` klasörü ve çerez; ama MAC hub'ı doğrulamıyor.
- Rust CLI yalnızca `status`, `chats`, `--version`; `follow`, `send --wait` vb. ve `--machine` yok.
- Windows'ta Node SEA hub'ı denenmedi (Node hub kullanıldı); SEA macOS ve Linux'ta denendi.
- Süre ölçümü macOS için yerel ve makine yüklüyken değişken; kayıtlı olan yük ≈ 10'daki koşu. Windows ve Linux sayıları paylaşımlı koşucudan.

## Üretim için gerekenler (for production)

1. Hub'a `link-auth.js`'in girmesi (`remote/hub.js` `join()`) ve çerezin her başlangıçta yenilenmesi.
2. **Unix eş kimliği denetimi** (`getpeereid` / `SO_PEERCRED`): hub, bağlananın aynı kullanıcı olduğunu soketten doğrulamalı; istemci de karşıdaki hub'ın aynı kullanıcıya ait olduğunu doğrulamalı.
3. **İstemcinin hub'ı doğrulaması:** MAC yalnızca istemciyi kanıtlar. Soket adını önceden yaratabilen bir süreç gerçek hub'ın nonce'unu iletebilir. Windows'ta boru sahibi denetimi bunu kapatıyor; Unix'te karşılığı eş kimliği denetimi (yukarıdaki madde) ve hub'ın kendini tanıtması.
4. Hub'ın Windows boru DACL'ini kendisinin kurması.
5. Test kancaları (`FAUSTIAN_TEST_*`) yalnızca `--features test-hooks` derlemesinde var; üretim derlemesi onları hiç içermiyor (cookie testi bunu denetliyor).
6. Windows CI adımları `continue-on-error`; ürün CI'ında en azından parite ve çerez adımları işi kırmalı.

## Başka işlere not

- `faustian --json` komutsuz "unknown command --json" veriyor (v2 tuhaflığı, derlemde kayıtlı). Yeni CLI'de karar gerekir: korunsun mu, düzeltilsin mi.
- Hub gerektiren komutlar hub yokken gerçek bir ayrık hub başlatıyor; test düzeneğinde bu yüzden "çalışmıyor" varyantları dışarıda. Rust CLI'de bu davranışın korunup korunmayacağı karar bekliyor.
- Bir sohbetin (ajanın) içinden koşulan CLI `FAUSTIAN_CHAT_TOKEN`'ı devralır ve hub onu ajan sayar (çıkış 5). Düzeneklerde `FAUSTIAN_*` silinmeli.
- Windows PowerShell 5.1 bozuk Türkçe: CLI'nin değil betik ortamının sorunu (yukarıda).

## Nasıl yeniden üretilir

`README.md`. Kullanılan günlükler: `logs/macos/`, `logs/linux/`, `logs/windows-x64/`, `logs/windows-arm64/`.
