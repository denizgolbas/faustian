# T-0.9 raporu: "her v2 özelliği hâlâ çalışıyor" listesinin iskeleti

Madde: 73tcpn (üst: 37fmyg). Kod: `crates/faustian-parity/`, `acceptance/tools/`. CI: `.github/workflows/v2-parity.yml`. Kullanım: `acceptance/README.md`.

## Sonuç

Üç kabul ölçütü de karşılandı.

1. Betik v2'nin PASS adlarını listeliyor. v2.0.0-beta.21'de 74 test dosyasından 3.461 ayrı PASS adı ve 291 toplu assert denetimi çıktı.
2. plan/01'in 27 özellik başlığının (§3.1–3.17, §6.1–6.10) her biri en az bir satıra bağlı. Şema denetimi yeşil.
3. 187 satırın hepsinde `cli` alanı var. Alan eksik ya da boşsa denetim kırılıyor; bunu test kanıtlıyor.

Denetim yazılınca veride gerçek hatalar çıktı. Düzeltmeleri aşağıda.

## Ne kuruldu

- `acceptance/tools/v2-pass-names.mjs` (Node, bağımlılık yok).
  - v2'nin bir commit'ini `git archive` ile geçici klasöre çıkarır. v2 kopyasına yazmaz.
  - `node test/run.js`'i orada, HOME ve TMPDIR geçici klasördeyken koşar. Kullanıcının `~/.faustian` klasörüne dokunmaz.
  - Çıktıyı test dosyasına göre `acceptance/v2-pass-names.json`'a yazar. Liste sıralıdır, tekrarlar sayılır, FAIL adları da yazılır.
  - `--log` seçeneğiyle kaydedilmiş bir koşu çıktısını okur. Node testi: `v2-pass-names.test.mjs`.
- `crates/faustian-parity` (Rust, kök çalışma alanının üyesi; serde, serde_yaml, serde_json, regex; cargo-deny temiz).
  - `check`: şema, CLI sütunu, maddelerin varlığı, envanter kapsamı, PASS dosyasının güncelliği. Bütün sorunları birlikte listeler.
  - `expand --write`: `acceptance/v2-parity-pass.md` dosyasını üretir. Her satırın gösterdiği v2 test dosyaları bir tabloda, her dosyanın PASS adları kendi başlığı altında.
  - 14 test. Bunlardan biri depodaki gerçek dosyaların yeşil olduğunu denetler.
- `acceptance/v2-parity-envanter.yaml`: plan/01 başlığı → satırlar.
  - Başlık adı plan/01 ile birebir aynı olmalı. plan/01'e başlık eklenir ya da bir başlığın adı değişirse CI kırılır.
  - §2 okunmuyor, çünkü orada özellikler değil API grupları var.
- CI: `v2-parity.yml`, `check` ve Node testini koşar. `acceptance/**`, `plan/01-inventory.md`, madde dosyaları, `Cargo.lock` ya da crate değişince tetiklenir. Crate'in fmt, clippy `-D warnings` ve testlerini üç işletim sisteminde `crates.yml` koşar; cargo-deny de orada.

## Ölçümler

| Koşu | Ortam | Süre | PASS adı | FAIL | Not |
|---|---|---|---|---|---|
| 1 | macOS arm64, Node 24.18, geçici kök `/var/folders/…/T` | 972 sn | 2.406 | 84 | Hub testleri socket açamadı. `connect EINVAL`: yol macOS'un 104 baytlık sınırını aştı |
| 2 | Aynı makine, geçici kök `/tmp/v2p-…` | 865 sn | 3.461 | 6 | Commit'lenen liste bu koşudan |

- 2. koşudaki 6 FAIL süre ölçen denetimler:
  - `cli` "--launch … waits for a window", "chats answers quickly (1930 ms …)";
  - `jobs` "cron: fast enough … 4677 ms";
  - `jobs-hub` "the reloaded window follows it again";
  - `remote-paging` iki denetim (200 ms sınırı).
- Makine koşu sırasında aşırı yüklüydü: 1 dakikalık yük ortalaması 114 ile 207 arasında, çok sayıda paralel ajan çalışıyordu. Bu denetimlerin v2 CI'ında geçtiği varsayılıyor; bu makinede doğrulanmadı.
- FAIL olan denetimler de bir v2 denetimidir. Bu yüzden listeye `fail` olarak girdiler ve `v2-parity-pass.md`'de **FAIL** işaretiyle görünüyorlar.
- Ad kararlılığı: PASS adlarının yalnız 4'ünde sayı ya da ms var, hepsi sabit eşik ("within 300 ms"), yani koşudan koşuya değişmiyor. Ölçülen değeri adına yazan tek denetim `cli` "chats answers quickly (N ms …)". O denetim bu koşuda FAIL oldu; geçtiğinde adı her koşuda değişir.
- `remote-crypto` ad basmıyor; 291 assert denetimi tek sayı olarak geçiyor.
- `devices-live` ve `docker-live` canlı testler. `run.js` onları koşmuyor, JSON'da `kosulmayan_canli_testler` altında yazılı.

## Veride bulunan ve düzeltilen hatalar

- **`faz` boş, 4 satır:** DGW-03, DGW-04, DGW-05, DGW-09. YAML bunları `null` okuyordu. Hepsine P2 yazıldı; kaynak bağlı maddelerin dalgası: by65mt ve zzkypd "Dalga 25/26 (P2)", frab1w "Dalga 26 (P2)".
- **`faz: CLI`, 12 satır:** hata değil. plan/11'in CLI dalgaları ("Dalga 13–16 (CLI)") için kullanılıyor, şemaya izinli değer olarak eklendi.
- **Envanterde karşılığı olmayan başlıklar.** 4 satır eklendi, hepsi `tur4_bulgu: t09-eklendi`:
  - KOD-11: üçüncü taraf VS Code eklentileri (01 §3.3). Bağlı maddeler içe aktarma maddeleri (nxx60h, 11vxf7). v3.0'da eklenti sistemi yok (00 §1).
  - KOD-12: not defterleri (01 §3.13). Madde yok; `sahip_karari_bekliyor` alanında: 01 bırakmayı öneriyor.
  - KOD-13: hata ayıklayıcı (01 §3.14). Madde yok; `sahip_karari_bekliyor` alanında. **Plan çelişkili:** 01 §3.14 "Drop" diyor, 06 özet 2 "yerleşik DAP istemcisi" diyor. DAP için madde yok.
  - AYR-09: pencere, yerel menüler, çoklu pencere, pencere durumunun geri gelmesi (01 §3.17, §6.1). Maddeler: pwfs1v, qcvmj2, ydm9g7.
- **ERS-01:** `cli` alanı "İSTİSNA:" diyor, `cli_durum` ise `yeni-madde j2czny`. Bu bir hata değil: ekran okuyucu kısmı pencereye ait, TUI'nin `--plain` kipini ise yeni madde getiriyor. Kural buna göre yazıldı: "İSTİSNA" ile `var` birlikte olamaz, "İSTİSNA" ile `yeni-madde` olabilir.

## Şemaya eklenen iki isteğe bağlı alan

- `sahip_karari_bekliyor`: bağlı madde yoksa zorunlu, gerekçeyi yazar. Satır yine kırmızı sayılır. Satırı bırakma kararı yalnız sahibindir (plan/10 §3.2).
- `birakma: {sahip, tarih, gerekce}`: `durum: birakildi` olan satırda zorunlu. plan/10 "dropped needs the owner's name and a reason" diyor.

## Açık kalanlar (başka maddelerin işi)

- **Satırı olmayan 8 v2 test dosyası:** link-terminal, platform, remote-lines, session-crash, shell-fixes, shell-isler, shell-pair, snap. Denetim bunlarda kırılmıyor, yalnız uyarı veriyor. Bunları satırlara bağlamak T-2.1'in (jgysjx) işi.
- **Bu v2 koşusunda olmayan 13 atıf.** Satırlar şu testleri gösteriyor ama beta.21'de bu dosyalar yok:
  - handover-close, chat-tree, chat-outcome, opencode-signin, vendors, voice (6 satır);
  - bu dosyalar beta.22 ya da açık PR'lar (`v2_kaynak`) ile geliyor.
  - devices-live ise canlı test, `run.js` onu koşmuyor.
  - v2 P2'de dondurulunca (00 R9) betik o etiketle yeniden koşulmalı.
- **Satır sayısı:** 187 satır özellik düzeyinde. plan/10'un 250–350 tahmini PASS adlarının satırlara açılmasıyla tutacaktı. Bu iskelet adları dosya düzeyinde bağlıyor. Ad başına satır kırılımı T-2.1'e kaldı.
- **KOD-13 için sahip kararı gerekiyor:** DAP olacak mı, bırakılacak mı? Karar DAP ise bir madde açılmalı.
- **Kapsam dışı bırakılan iş:** `docs/features.md` başlıklarını envanter gibi otomatik denetlemek. Kabul ölçütü yalnız plan/01'i istiyor; satırların `kaynak` alanı features.md'yi zaten gösteriyor.
- **serde_yaml 0.9:** crate artık bakımda değil (sürüm etiketi `+deprecated`), ama RUSTSEC kaydı yok. Repo bir YAML kütüphanesinde karar verirse buraya da uygulanır.

## Kaptan Hamdi incelemesi sonrası düzeltmeler

- **Başlatma koruması.** Betik artık `cli.test.js` (`--launch`, gerçek uygulamayı açabilir), `device-shims.test.js` (Simulator penceresi) ve `mac-update.test.js` (güncelleme betiği uygulamayı yeniden açar) dosyalarını koşmaz; `EXCLUDED` içinde gerekçeleriyle. Bu üç dosya listeden 97 + 61 + 17 = 175 PASS adı götürüyor; bu adlar mevcut listede hâlâ var, yeniden üretimde gitmeleri beklenir. Koruma kuralları: boş liste, gerekçesiz giriş, bayat giriş ya da koşulacak hariç dosya varsa betik reddeder. Koşuda `FAUSTIAN_LAUNCH` boştur. `--dry-run` yalnızca listeler; bu makinede v2 testleri **koşturulmadı**, kontrol okuyarak ve kuru koşuyla yapıldı (80 dosya koşar, 3 atlanır). Kuru koşu v2'nin HEAD'ini kullandığı için beta.21 değil, o anki HEAD'i gösterdi; bu da `--ref` açıkça verilmesi gerektiğini gösteriyor.
- **Ölçümlü adlar.** `stableName` ölçüm değerini (`(N ms,`) ve dökülmüş nesneyi (`{"…"}`) keser, rastgele kimlikleri (`j-LnEVGYAclx`) `<id>` yapar. Eşikler (`within 300 ms`) ve `(500 ms)` gibi sabitler kalır. Mevcut listede bu kuralın değiştirdiği 4 ad var; hepsi FAIL satırı (ölçüm ya da dökülmüş nesne taşıyor). PASS adlarında ölçüm değeri yok. Liste yeniden üretilmeden bu adlar eski hâlleriyle duruyor.
- **Yük notu.** Mevcut liste (v2 beta.21, `a4adc54`) yüklü bir makinede üretildi: 1 dakikalık yük ortalaması 114–207 idi, 6 zamanlama denetimi FAIL oldu. Liste sakin bir makinede ya da CI'da yeniden üretilmeli.
