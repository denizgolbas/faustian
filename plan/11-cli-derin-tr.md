# 11 · `faustian` komutu (CLI), derin plan, sade Türkçe özet

*Bu bir plan. Henüz hiçbir şey yazılmadı. Sahibin isteği: "cliye çok önem ver".*

## Kısaca

- **Her özelliğin bir CLI komutu olacak.** `schema/ops.json` içindeki her işlemin ya bir komutu olur ya da neden olmadığı yazılır. Bunu bir CI testi denetler (`ops_coverage`).
- **Tek, küçük bir Rust programı:** yaklaşık 4–6 MB, arayüz kodu yok. Uygulama ile aynı parçaları (`faustian-proto`, `faustian-link`) kullanır. MCP yardımcısı da aynı programdır (`faustian mcp serve` ya da `faustian-mcp`).
- **v2'nin bütün komutları çalışmaya devam eder.** Bayraklar, çıkış kodları ve `--json` çıktıları aynı kalır.
- **Pencere olmadan da çalışır:** sunucuda, CI'da ve SSH üzerinden yalnız `faustiand` ile.
- **CLI, ekran gerektirmeyen her şeyin test aracıdır.** Bu testler her PR'da 3 işletim sisteminde çalışır.

## v2'den öğrendiklerimiz

- v2 CLI'si (`cli/faustian.js`, 1026 satır) zaten hızlı: hızlı bir Mac'te 0,05–0,13 sn. Rust'ın faydası yavaş makinelerde (R-mac, R-win) ve CLI'yi yüzlerce kez çağıran ajanlarda görülür. Ayrıca v3'te Electron olmadığı için zaten gerekli.
- **F1:** İsimler iki yerde çözülüyordu. v3'te bu işi yalnız hub yapar.
- **F2:** Hatalar İngilizce metne bakılarak tanınıyordu. v3'te hub bir hata kodu döndürür, CLI bu kodu bir tabloyla çıkış koduna çevirir.
- **F3:** Windows'ta borunun adı tahmin edilebiliyor ve başka bir kullanıcı onu önceden açabiliyor. Çözüm: bir yerel çerez ve borunun sahibini denetlemek.
- **F4:** Komut listesi elle 4 dosyaya kopyalanıyordu. Tek program olunca bu sorun kalkar. **F5:** "Herhangi bir izin kartını bekle" için hub genelinde bir olay akışı gerekir (`events.subscribe`).

## Temel kurallar

1. Her işlemin bir CLI karşılığı var. Komutu henüz olmayan işlemler `faustian call <op> --args '<json>'` ile çağrılabilir.
2. CLI yalnız komutu okur, hub'a sorar, sonucu yazar ve çıkış kodunu verir. İsim çözme, yetki, onay ve Docker kuralları hub'dadır. Böylece CLI, MCP, telefon ve uygulama aynı davranır.
3. Yeni bir işlem tek PR'da gelir: şema satırı, hub kodu, CLI komutu ve altın test birlikte.
4. Pencere yalnız şunlar için gerekir: `open`, `preview`, `chat reveal`, `driver`, `settings edit --ui`. Pencere yoksa çıkış kodu 9 olur.

## Komut ağacı

- Düzen: `faustian <isim> <fiil>`, örneğin `faustian chat send` ya da `faustian docker logs`. Fiil yazılmazsa `list` çalışır.
- Ana gruplar: `chat`, `perm`, `agent`, `account`, `usage`, `project`, `item`, `plan`, `review`, `changes`, `job`, `run`, `browser`, `preview`, `device`, `docker`, `computer`, `phone`, `mcp`, `settings`, `update`, `daemon`, `status`, `whoami`, `doctor`, `events`, `call`, `schema`, `version`, `open`, `completion`, `driver`, `bench`.
- Önemli genel bayraklar: `--json`, `--json-version N`, `--fields a,b`, `-q`, `-m` (eşleştirilmiş bilgisayar), `-H ssh://host`, `--home`, `--timeout`, `--launch`, `--no-start`, `-y`.
- v2 komutları (`chats`, `show`, `send`, `allow`, `machines`, `jobs` …) kalıcı takma ad olarak kalır ve hiç kaldırılmaz.
- Yeni isimlerle aynı adı taşıyan bir klasörü açmak için `./` gerekir (`faustian ./docker`). CLI bunu stderr'e bir ipucuyla yazar.

## Pencere olmadan çalışma (headless)

- `faustian daemon start|stop|restart|status|logs|run|tick`, `faustian daemon service install [--linger]` (launchd, systemd `--user`, Task Scheduler).
- `faustian daemon run --ephemeral -- ./test.sh` geçici bir hub açar, betiği çalıştırır, hub'ı kapatır ve betiğin çıkış koduyla çıkar.
- Sadece okuyan komutlar hub'ı asla başlatmaz; hub kapalıysa çıkış kodu 3 olur. İş başlatan komutlar (`chat start`, `job run`, `phone pair` …) hub'ı sessizce başlatır.
- Sunucuda giriş: `faustian account login <hesap>` girişi kullanıcının kendi terminalinde yapar. `--env-pass ANTHROPIC_API_KEY` ile diske yalnız değişkenin adı yazılır, sırrın kendisi yazılmaz.
- `faustian-server` paketi: CLI, `faustiand` ve Node birlikte gelir, arayüz yoktur. Boyutu yaklaşık 40–45 MB. Tarball, deb, Homebrew ve konteyner olarak dağıtılır.
- Uzak bilgisayar için yalnız iki yol var, yeni bir ağ kapısı açılmıyor: eşleştirilmiş bilgisayarda `-m desktop`, doğrudan bağlantıda `-H ssh://user@host` (Docker'daki gibi `dial-stdio`).

## Çıktı ve çıkış kodları

- Her JSON belgesinde `v`, `type` ve `ok` alanları bulunur. Akan çıktı JSONL biçimindedir ve her satırda bir `seq` vardır. Son satır her zaman `event: "end"` olur.
- Şema dosyası `schema/cli-output.v1.json` Rust kodundan üretilir. Yeni alan eklemek serbesttir. Bir alanı silmek ya da türünü değiştirmek CI'da kırmızı yanar.
- Uyumu bozan bir değişiklik olursa eski biçim `--json-version 1` ile en az 12 ay ve 2 sürüm boyunca çalışmaya devam eder.
- Düz metin çıktısı bir sözleşme değildir. Betikler `--json` kullanmalı.

| Kod | Anlamı | Kod | Anlamı |
|---|---|---|---|
| 0 | tamam | 8 | öbür bilgisayar kapalı |
| 1 | hata | 9 | **yeni:** pencere gerekli |
| 2 | yanlış kullanım | 10 | **yeni:** CLI ile hub'ın sürümleri uyuşmuyor |
| 3 | hub'a ulaşılamıyor | 11 | **yeni:** çakışma, başkası daha önce davrandı |
| 4 | bulunamadı ya da birden fazla eşleşme (`ambiguous`) | 12 | **yeni:** hesabın kullanım limiti doldu |
| 5 | izin yok ya da onay verilmedi | 13 | **yeni:** hesaba yeniden giriş gerekli |
| 6 | bir izin kartı bekliyor | 124 | zaman aşımı |
| 7 | iş atlandı | 130 | **yeni:** beklerken Ctrl+C'ye basıldı |

## Güvenlik

- Unix'te soket `0600`. Windows'ta boruya yalnız o kullanıcı erişebilir ve CLI borunun sahibini denetler. Hub her açılışta yeni bir `local.cookie` yazar. Bağlanan istemci HMAC ile kimliğini kanıtlar; kanıtlayamazsa çıkış kodu 5 olur.
- Kimin ne yapabileceği v2'deki gibi: terminal, ajan, dış istemci, uzak bilgisayar. Yeni olarak SSH terminali eklendi.
- Bilinen açık: aynı kullanıcının çalıştırdığı her program çerezi okuyabilir. İsteğe bağlı sıkılaştırma için `faustian.cli.confirmControl` ayarı var.
- CI için `faustian mcp clients add --name ci --grant read …` ile kapsamı dar bir jeton alınır ve `FAUSTIAN_TOKEN` olarak kullanılır.
- `--on-permission reject` CI için güvenli bir seçenek. Bilerek `allow` seçeneği **yok**.
- Docker'da silme işlemleri ve `device erase` her seferinde bir insana sorulur. `--yes` vermek tek başına yetmez.

## Akışlar ve sınırlar

- `chat follow` bağlantı koparsa yeniden bağlanır (bekleme 0,5 sn'den 10 sn'ye çıkar) ve kaldığı `seq`'ten devam eder.
- Hub son 10.000 olayı (ya da 5 MB'ı) saklar. Daha eskisi istenirse `resync` gönderir.
- Komutların varsayılan süre sınırı 60 sn. Yanıtlar 1 saat saklanır. `chat show --last` en fazla 100 öğe gösterir. Metinler `show`'da 4000, `follow`'da 20000 karakterde kesilir.
- Hub her istemci için en çok 1 MB tampon tutar. Terminal için çağrı sınırı 10 sn'de 120 (v2'de 30'du).
- Kabuk tamamlama hub'a en çok 300 ms sorar. Hub kapalıysa boş döner.
- Ajanlar için `FAUSTIAN_AGENT=1` ayarlanır. Bu durumda CLI hiçbir şey sormaz ve hiç takılmaz. `faustian help --agents` en çok 60 satırlık bir sayfadır.

## Bütçe (B19)

- Program boyutu ≤ 6 MB. `faustian --version` ≤ 5 ms. `faustian-mcp` sohbet başına ≤ 8 MB bellek (v2'de ~50 MB).
- `chat list --json` (hub açıkken) R-mac'te ≤ 30 ms p95, R-win'de ≤ 50 ms.

## İnceleme (`changes`)

Ajanların yaptığı değişikliklerin kaydı **hub'da** tutulursa CLI, telefon ve sunucu da kabul/ret yapabilir. `changes reject` dosya değiştiyse kod 11 verir ve dosyaya dokunmaz. Kayıt yalnız uygulamada kalırsa pencere olmadan inceleme yapılamaz.

## Dağıtım ve kimlik

- P1: macOS'ta `~/.local/bin` bağlantısı, Windows'ta MSIX takma adı ve zip, Linux'ta tarball. P2: konteyner. P3: Homebrew, winget, apt. P4: snap. P1–P3 arasında programın adı `faustian-preview`, veri klasörü `~/.faustian-preview`. P4'te `faustian` adını devralır.

## Görevler

Boyutlar: S ≤ 2 gün, M 3–5 gün, L 1–2 hafta.

| id | iş | boyut | faz |
|---|---|---|---|
| CLI-0.1 | Rust CLI denemesi: hub'a bağlan, `status` ve `chats --json` | S | P0 |
| CLI-0.2 | İşlem tablosunu `schema/ops.json`'a dök, Rust tiplerini üret | M | P0 |
| CLI-0.3 | v2 CLI çıktılarını altın test olarak kaydet | S | P0 |
| CLI-0.4 | Windows denemesi: MSIX takma adı, boru, Ctrl+C, UTF-8 | S | P0 |
| CLI-0.5 | Yerel çerez ve kimlik kanıtı tasarımı | S | P0 |
| CLI-1.1 | `faustian-proto` ve `faustian-link` (unix, boru, ssh) | M | P1 |
| CLI-1.2 | Komut ağacı, genel bayraklar, yardım, çıkış kodları | M | P1 |
| CLI-1.3 | Çıktı katmanı: tablo, renk, JSON, JSONL, `--fields` | S | P1 |
| CLI-1.4 | Okuma komutları (status, chat list/show …) | S | P1 |
| CLI-1.5 | `chat follow`: `seq` ile devam, yeniden bağlanma | M | P1 |
| CLI-1.6 | chat send/start/stop/wait, `--on-permission` | M | P1 |
| CLI-1.7 | İzin kartları: perm allow/reject/decide/wait/watch | M | P1 |
| CLI-1.8 | Sohbet seçenekleri: mode/model/effort/auto-approve | S | P1 |
| CLI-1.9 | İşler: job/run komutları | M | P1 |
| CLI-1.10 | Bilgisayarlar: computer, `-m`, `-H ssh://` | M | P1 |
| CLI-1.11 | Daemon komutları ve servis kurulumu | L | P1 |
| CLI-1.12 | Hesaplar ve kullanım: account, usage | M | P1 |
| CLI-1.13 | Tek program: `faustian mcp serve`, MCP jetonları | M | P1 |
| CLI-1.14 | Uygulamayı açma: `open`, `--launch`, Preview adı | S | P1 |
| CLI-1.15 | Kabuk tamamlama (5 kabuk) ve man sayfaları | S | P1 |
| CLI-1.16 | Ayarlar: settings komutları | M | P1 |
| CLI-1.17 | Güncelleme: update komutları | S | P1 |
| CLI-1.18 | whoami, doctor, events, call, schema, version | M | P1 |
| CLI-1.19 | Altın test düzeneği: sahte hub, trycmd, insta, şema | M | P1 |
| CLI-1.20 | v2 sözleşme testleri Rust CLI'ye karşı | M | P1 |
| CLI-1.21 | Pencere olmadan senaryo testleri, 3 işletim sistemi | M | P1 |
| CLI-1.22 | PATH'e kurulum (macOS, Linux, Windows) | M | P1 |
| CLI-1.23 | Yerel soket güvenliği: çerez, DACL, sahip denetimi | M | P1 |
| CLI-2.1 | Ajan değişiklikleri: `changes` komutları | M | P2 |
| CLI-2.2 | Proje maddeleri, plan, inceleme komutları | M | P2 |
| CLI-2.3 | Cihaz ve cihazda çalıştırma komutları | M | P2 |
| CLI-2.4 | Docker komutları ve `docker shell` | M | P2 |
| CLI-2.5 | Ajan tarayıcısı ve önizleme komutları | M | P2 |
| CLI-2.6 | Telefon eşleme: terminalde QR kodu | M | P2 |
| CLI-2.7 | `faustian driver` ve CLI+arayüz senaryoları | M | P2 |
| CLI-2.8 | CLI performans bütçesi (B19) testleri | S | P2 |
| CLI-2.9 | Ajanlar için rehber: `help --agents`, `help --json` | S | P2 |
| CLI-2.10 | `faustian-server` paketi ve konteyner imajı | M | P2 |
| CLI-3.1 | Homebrew: cask ve formula | S | P3 |
| CLI-3.2 | winget: Store ürünü ve taşınabilir zip | S | P3 |
| CLI-3.3 | apt deposu: deb'ler, tamamlama, systemd birimi | M | P3 |
| CLI-3.4 | CLI mesajlarının Türkçesi | S | P3 |
| CLI-3.5 | Yayında şema uyumluluk denetimi | S | P3 |
| CLI-3.6 | `settings import --from vscode…` | S | P3 |
| CLI-4.1 | Ad devri: `faustian` adı v3'e geçer | M | P4 |
| CLI-5.1 | v2 hub uyum kipini kaldır | S | P5 |

## Açık sorular (önerilen yanıtlarla)

1. Değişiklik kaydı hub'da mı tutulsun? → **Evet.** Yoksa pencere olmadan inceleme yapılamaz.
2. `faustian-server` ne zaman çıksın? → **Tarball ve konteyner P2'de, Homebrew/apt/winget P3'te.**
3. `faustian.cli.confirmControl` ayarı olsun mu? → **Evet.** Varsayılan `never`; ortak makineler için `always` önerilsin.
4. CI için `--on-permission reject` olsun, `allow` olmasın mı? → **Evet.**
5. Doğrudan uzak bağlantı yalnız SSH ile mi olsun? → **Evet.** `-m` kalır.
6. İsim–fiil düzeni ve v2 komutlarının kalıcı takma ad olması? → **Evet**, stderr ipucuyla birlikte.
7. CLI ile MCP tek program mı olsun? → **Evet.**
8. Terminal, ajanın tarayıcısını sürebilsin mi (`--chat`)? → **Evet.** Kartta "terminalden sürülüyor" yazar.
9. CLI mesajları Türkçe olsun mu? → **Evet, P3'ten itibaren.** JSON ve kodlar çevrilmez.
10. Sahte ajan (`stub`) dağıtılan sürümde de olsun mu? → **3.0'da hayır**, yalnız test derlemelerinde.
