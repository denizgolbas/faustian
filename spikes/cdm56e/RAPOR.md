# Deneme S6 / HUB-03: `faustian-term` ile PTY ve giriş kartı

Madde: `cdm56e`. Atılacak deneme kodu bu klasörde, kendi Cargo çalışma alanıyla duruyor (`crates/` altına girmez, üretim işi HUB-33 / `fpbz85`).

## Soru

1. `portable-pty` + `alacritty_terminal` ile hub'ın yanındaki tek bir Rust yan süreci (`faustian-term`) bütün PTY'leri tutabilir mi?
2. Sahibi olan süreç (faustiand / uygulama) ölüp yeniden gelince terminal yaşıyor mu? Yeni sahip ekran görüntüsünü (snapshot) ve yeni çıktıyı görüyor mu?
3. Bir hesabın giriş komutu küçük bir terminalde (giriş kartı, 80×24) çalışıp çıkış koduyla kartı kapatabiliyor mu?

## Ne yapıldı

| Parça | Dosya | Ne yapar |
|---|---|---|
| Yan süreç | `src/bin/faustian-term.rs` | Yerel sokette dinler (Unix soketi / Windows adlı borusu, `interprocess`). Her terminal: `portable-pty` ile açılır, okuyucu iş parçacığı baytları sunucu tarafı ızgaraya (`alacritty_terminal`), 8 MB'lık bayt halkasına ve bağlı izleyicilere verir. İşlemler: `open`, `attach`, `write`, `resize`, `list`, `close`, `shutdown`. Son istemci gidince terminaller "sahipsiz" kalır ve `--orphan-secs` (varsayılan 1800 = plan'daki 30 dk) boyunca çalışmaya devam eder. `FAUSTIAN_*` değişkenleri terminale geçmez. |
| Ortak | `src/lib.rs` | Satır başına bir JSON kablo biçimi (PTY baytları base64), `Screen` (ızgara + snapshot + terminal sorgularına yanıt), istemci. |
| Sahip | `src/bin/owner.rs` | faustiand'ın yerine geçen test istemcisi. `hold` yan süreci ayrık başlatır (Unix: ayrı süreç grubu; Windows: `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB`, izin yoksa breakaway'siz yeniden dener ve bunu yazar). `attach` yeniden bağlanır, snapshot'ı basar, komut yazar, yeni çıktıyı bekler. `signin` giriş kartıdır. `peek` gerçek bir giriş ekranına bakar. |
| Sahte giriş | `src/bin/fake-login.rs` | `claude login` yerine geçer: gerçek TTY ister, kod sorar, doğru kodda 0, yanlışta 1 ile çıkar. |
| Testler | `tests/restart.rs`, `src/lib.rs` | Aşağıdaki senaryolar, gerçek süreçlerle, her işletim sisteminde aynı kod. |

Kablo, plan/05-deep §6.2'deki şekle yakındır (`{"t":"out","term":"t1","at":<u64>,"data":…}`, `{"t":"exit",…}`); üretimde ikili çerçeveye geçer (HUB-33).

### Test senaryoları

1. **`pty_survives_owner_restart`**: sahip yan süreci ayrık başlatır, kabuk açar, `echo A${FT_MARK}A; sleep 1; echo O${FT_MARK}O` yazar. `A42A` görülünce sahip öldürülür: **Unix'te** sahibin bütün süreç grubu `SIGKILL` ile; **Windows'ta** yalnız sahip sürecin kendisi `TerminateProcess` ile (çocuklarını öldürmez, iş nesnesi yok). Yan süreç ve kabuk yaşıyor mu bakılır. 2,5 sn sonra yeni sahip bağlanır: snapshot'ta hem öldürmeden önceki `A42A` hem de `O42O` olmalı; sonra yazılan komutun çıktısı `C42C` canlı gelmeli.
   - **Zamanlama varsayımı:** `O42O`'nun sahipsizken basıldığı ölçülmüyor, varsayılıyor. Kabuk iki işaret arasında 1 sn uyur (`restart.rs:92`); sahip `A42A`'yı görür görmez öldürülür ve test yalnız `O42O`'nun snapshot'ta olduğuna bakar (`restart.rs:149-152`). Kayıtlı aralıklar: yeniden bağlanma öldürmeden ~2,5 sn sonra (macOS 2549–2621 ms, Linux 2510 ms, Windows 2672 ms).
2. **`signin_card_success_and_failure`**: 80×24 kart, sahte giriş istemi görülünce kod yazılır. Doğru kod → çıkış 0, kart "kapandı, kullanım okuyucusu yeniden çalışır". Yanlış kod → çıkış 1, kart "Try again" ile açık kalır.
3. **`orphan_timeout_closes_terminals`**: yan süreç `--orphan-secs 1` ile başlar, **hiç terminal açılmaz** ve hiç istemci bağlanmaz; test yalnız yan sürecin süre dolunca kendiliğinden 0 ile çıktığına bakar. Süre dolunca açık terminallerin öldürüldüğü (`kill_all`) test edilmedi.
4. Birim: ızgara metni ve imleç; `ESC[6n` sorgusuna `ESC[1;3R` yanıtı; kablo gidiş-dönüş.

## Sonuçlar

### macOS (arm64, Darwin 25.5)

- 3/3 uçtan uca test ve 3/3 birim testi geçti (yerelde ve CI macos-15'te).
- Sahibin süreç grubu (Unix) öldürüldükten sonra yan süreç ve kabuk yaşadı. Yeniden bağlanınca snapshot (öldürmeden önceki ve sahipsizken gelen çıktı dahil) ve yeni çıktı göründü.
- Ölçümler (release, makinede başka derlemeler de çalışırken). **Elle gözlendi, PR'da kaydı/çıktısı yok** (komutlar ve sayılar yalnız bu raporda):

| Ölçüm | Değer |
|---|---|
| Yeniden bağlanma: snapshot + yazılan komutun çıktısı, 6,3 MB sahipsiz çıktıdan sonra | 20–63 ms (süreç dahil toplam 50–140 ms, 3 deneme) |
| Yan süreç bellek ayak izi (`footprint`), boşta | 976 KB |
| 1 kabukla | 1,5 MB |
| Bir terminal 6,3 MB çıktı bastıktan sonra | **30 MB** |
| 20 kabuk (biri dolu, 19'u boş) | 37 MB |

Not: `ps` RSS'si macOS bellek sıkıştırması yüzünden yanıltıcı (6,3 MB sonrası 2,2 MB gösterdi), bu yüzden `footprint` kullanıldı.

### Linux

- **CI, ubuntu-24.04 (x86_64):** fmt, clippy `-D warnings`, 3/3 birim + 3/3 uçtan uca geçti (run 51606780376, iş akışı daraltılmadan önceki koşu). Sahip öldürüldükten 2,5 sn sonra yeniden bağlanınca snapshot'ta `A42A` ve sahipsizken gelen `O42O` var; yeni komutun çıktısı 0 ms içinde geldi.
- **Yerel Docker, Debian (arm64):** ilk koşuda giriş kartı takıldı (Bulgu 3: istem snapshot'taydı). Düzeltmeden sonra kart çıkış 0 ile kapandı.
- Tam Linux paketi CI'da geçti; tam paketin yerel Docker koşusu makine belleği yüzünden durduruldu (takas alanı dolmak üzereydi, derleme ilerlemiyordu).

### Windows

- **CI, windows-2025 (Windows Server 2025, 10.0.26100, 24H2), ConPTY:** fmt, clippy, 3/3 birim + 3/3 uçtan uca geçti (run 51606780376; koordinatörün sınırlarıyla daraltılmış iş akışında yeniden: run 51608882394, yeniden bağlanmada yeni çıktı 21 ms). Kabuk `cmd.exe`. Sahip `TerminateProcess` ile öldürüldü (yalnız o süreç), yan süreç ve kabuk yaşadı, yeniden bağlanınca snapshot (Windows başlığı, `A42A`, sahipsizken gelen `O42O`) ve 11 ms içinde yeni çıktı `C42C` geldi. Giriş kartı: doğru kod → 0, kart kapandı; yanlış kod → 1, "Try again".
- **Windows CI'ın kanıtladığı:** gerçek ConPTY çalışıyor; sahip süreç sonlandırılınca kabuk ve yan süreç yaşıyor; yeniden bağlanınca snapshot ve yeni çıktı geliyor; giriş kartı çıkış koduyla kapanıyor.
- **Kanıtlamadığı:** sahibin **iş nesnesi (job) ya da süreç ağacı** öldürülünce yan sürecin ayrık kaldığı. `TerminateProcess` çocukları zaten öldürmez, test iş nesnesi kurmaz; `owner.rs`'deki oluşturma bayrakları (`DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB`) olmasa da test geçerdi. Runner'ın işinin breakaway'e izin verip vermediği de ölçülmedi (sahip bir işte olmayabilir; geri düşüş satırının basılmaması bunu göstermez). Windows'ta ayrıklık HUB-33'te `KILL_ON_JOB_CLOSE` işiyle sınanmalı.
- **MSIX altında ConPTY: ölçülmedi, not düşüldü.** Paketli uygulamanın süreçleri paketin işi (job) içinde çalışır. Yan sürecin sahibinden ayrı yaşaması için ya iş "breakaway"e izin vermeli ya da yan süreç uygulamadan değil, paket dışındaki bir başlatıcıdan (faustiand) doğmalı. Deneme kodu breakaway reddedilirse breakaway'siz yeniden dener ve `SIDECAR-BREAKAWAY false` basar; MSIX paketiyle gerçek ölçüm 08 S9 / HUB-33'ün işi. Ayrıca kullanıcı kabuklarının paket ortamını (sanallaştırılmış AppData/kayıt) görüp görmediği orada ölçülmeli.

### CI iş akışı

`.github/workflows/s6-faustian-term.yml` koordinatörün sınırlarıyla: yalnız `item/cdm56e`'ye push ve elle çalıştırma, tek `windows-latest` işi, `permissions: contents: read`, gizli değer yok, üçüncü taraf eylem yok (yalnız `actions/checkout`). Daraltmadan önceki koşu (51606780376) üç işletim sisteminde de çalıştı; Linux ve macOS sonuçları o koşudan ve yerel koşulardan geliyor. Bundan sonra Linux ve macOS yerelde çalıştırılır.

## Bulgular

1. **Terminal sorgularına yan süreç yanıt vermeli.** İlk sürümde ızgara `VoidListener` ile kuruldu. Gerçek `claude` (boş HOME ile) **0 bayt** bastı ve bekledi. `opencode auth login` ilk satırı çizip takıldı. Nedeni: TUI'ler imleç konumu (`ESC[6n`), aygıt özellikleri ve renk sorar, yanıt gelene kadar durur. macOS `script` altında da `claude` 0 bayt bastı (orada da yanıt veren yok), yani sorun PTY değil, yanıtsız sorgu. `alacritty_terminal`'in `PtyWrite` / `ColorRequest` olaylarını PTY'ye geri yazınca `claude`'un ilk açılış ekranı (tema seçimi) ve `opencode auth login`'in sağlayıcı listesi kartta çizildi. **Elle gözlendi (yalnız macOS, `owner peek`), PR'da kaydı yok.** Kodda kalan kanıt yalnız `ESC[6n` birim testi.
   - **Üretim için karar gerekiyor (HUB-33):** uygulamanın kendi `alacritty_terminal`'i de yanıt verirse bir sorguya iki yanıt gider. Öneri: yanıtı yalnız yan süreç verir, istemci emülatörlerinin yanıtları atılır. Ya da yalnız `rw` izleyici yokken yan süreç yanıtlar.
2. **Sunucu tarafı ızgaranın belleği büyük (elle gözlendi, kaydı yok).** 10.000 satır × 100 sütun ızgara + 8 MB halka, dolu bir terminalde ~30 MB. Üstelik denemede ikisi de **hiç sunulmuyor**: 8 MB halkaya yalnız yazılıyor, okuyan yok; snapshot yalnız görünen satırları veriyor, 10.000 satırlık geri kaydırma hiç gönderilmiyor. Plan'daki varsayılanlarla 10 dolu terminal ~300 MB eder. Öneri (HUB-33): ızgara geri kaydırmasını 1.000–2.000 satıra indirmek (eski çıktı zaten bayt halkasında), ya da sahipsiz/boşta terminalin ızgarasını atıp gerektiğinde halkadan yeniden kurmak.
3. **Snapshot ile abonelik tek kilit altında** alınınca boşluk ya da tekrar olmuyor (`at` ofseti snapshot'ın kapsadığı bayt sayısı). Yarış testte görüldü: istem, istemci bağlanmadan basılırsa yalnız snapshot'ta olur. Giriş kartı istemi snapshot'ta da aramalı (sahipte düzeltildi; Linux'ta bu yüzden ilk koşu takılmıştı).
4. **Ayrık başlatma şart.** Unix'te yan süreç kendi süreç grubunda başlamazsa sahibin grubuna giden sinyal (ör. Ctrl-C, grup öldürme) onu da öldürür. Test, sahibin bütün grubunu öldürerek bunu **yalnız Unix'te** sınıyor; Windows'ta sınanmadı (yukarıya bakın).
5. **Kapatma çıkış kodu:** `close` ile öldürülen kabuk `portable-pty` üzerinden 1 olarak raporlandı; sinyal bilgisi kayboluyor. Kart "kullanıcı kapattı" ile "başarısız"ı ayırmak için yan süreç kapatmayı kendisi işaretlemeli.
6. **Windows ConPTY:** ConPTY'de okuyucu, çocuk çıkınca EOF almaz (master açık kaldıkça). Yan süreç bu yüzden çıkışı `wait()` ile ayrı iş parçacığında bekleyip en çok 2 sn okuyucunun boşalmasını bekliyor.

7. **Soket güvenliği yok.** Denemede soket ya da boru için hiçbir koruma yok (`faustian-term.rs:322-325`): dosya izni ayarlanmıyor, karşı tarafın kimliğine (peer credentials) bakılmıyor, jeton yok. Bağlanabilen her süreç `open`, `attach`, `write`, `close` ve `shutdown` yapabilir, yani kullanıcının kabuklarına yazabilir. Plan/05-deep (satır 244-245) yalnız sahibe açık soket (0600) ve Windows'ta boru ACL'si istiyor. Bu HUB-33'te **zorunlu**.

## Gerçek giriş

- Gerçek bir hesabın girişi tamamlanmadı: tarayıcıda OAuth ister ve sahibin hesabına dokunur. Bunun yerine:
  - sahte giriş ile kartın bütün yolu (istem → kod → çıkış 0 → kart kapanır; yanlış kod → 1 → "Try again") her işletim sisteminde test edildi;
  - gerçek `claude` ve `opencode auth login` ayrık bir HOME ile kartta açılıp ilk ekranları çizildi, tarayıcı açılmadan kapatıldı (`BROWSER=/usr/bin/false`). Bu elle, yalnız macOS'ta gözlendi; PR'da kaydı yok.

## Kabul

- [ ] macOS, Windows ve Linux üzerinde giriş tamamlanıyor: **kısmen.** Giriş kartı yolu (istem → kod → çıkış 0 → kart kapanır, yanlışta "Try again") üç işletim sisteminde **sahte giriş aracıyla** tamamlanıyor. Gerçek bir hesap girişi yapılmadı (tarayıcıda OAuth, sahibin hesabı). Gerçek `claude` ve `opencode auth login` ilk ekranları yalnız macOS'ta kartta çizildi. Kutu bu yüzden işaretlenmedi; gerçek giriş sahibin bir kez elle denemesiyle kapanır.
- [x] HUB-03: macOS, Windows ve Linux'ta kabuk açıldı, sahip süreç öldürülüp yeniden başlatıldı, yeniden bağlanınca snapshot ve yeni çıktı görüldü. Sınırlar: Windows'ta yalnız sahip süreç öldürüldü (iş/ağaç ayrıklığı kanıtlanmadı); sahipsizken çıktı zamanlama varsayımına dayanıyor. MSIX altında ConPTY not düşüldü (yukarıda), ölçülmedi.

## Kalanlar (başka maddeler)

- HUB-33 (`fpbz85`): ikili çerçeveler, `gap`, yavaş izleyici, süreç ağacı öldürme (SIGHUP → 3 sn → SIGKILL; Windows Job), sorgu yanıtı kararı, ızgara bellek sınırı.
  - **Zorunlu:** soket/boru güvenliği: yalnız sahibe açık (0600, dizin 0700), karşı taraf kimlik denetimi (Unix peer credentials / Windows boru ACL'si), yalnız faustiand bağlanabilir (Bulgu 7).
  - Windows ayrıklığını `KILL_ON_JOB_CLOSE` işi içindeki sahiple sınamak; sahipsiz çıktıyı zamanlamaya değil olaya bağlı test etmek; süre dolunca açık terminallerin öldürüldüğünü test etmek.
  - Gözden geçirenin kod notları: `process_group(0)` yorumu "own process group / session" diyor, ama `setsid` yapılmıyor (oturum ayrı değil); sahipsiz zamanlayıcıda bağlanma/kopma yarışı var (`clients` sayacı ile `last_client_gone` ayrı güncelleniyor); okuyucu iş parçacığı sorgu yanıtını PTY'ye engelleyici yazarken terminal kilidini tutuyor; `unb64` bozuk base64'ü sessizce boş bayta çeviriyor; yan süreç çıkarken soket dosyasını silmiyor.
- Hesap ortamı (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, …) ve kullanım okuyucusunu yeniden çalıştırma hub'ın işi (accounts.signin).

## Çalıştırma

```sh
cd spikes/cdm56e
cargo test                       # 3 birim + 3 uçtan uca
cargo build --release
S=/tmp/ft.sock
target/release/faustian-term $S &
target/release/owner hold $S 'echo A${FT_MARK}A\r' A42A &   # TERM t1
kill -9 %2
target/release/owner attach $S t1 'echo C${FT_MARK}C\r' C42C
target/release/owner signin $S 'paste code:' 'ok-code\r' -- target/release/fake-login
target/release/owner shutdown $S
```
