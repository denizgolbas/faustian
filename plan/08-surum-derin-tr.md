## 08 (derin): Taşıma, sürüm hattı, güncelleyici, çökme raporu, CLI dağıtımı (sade Türkçe)

Bu, [08-platforms-release-deep.md](08-platforms-release-deep.md) belgesinin kısa özeti. Yalnız plan; hiçbir şey yapılmadı.

**Beş cümlede**
1. **Taşıma:** P5'e kadar v3, v2'nin de okuduğu dosyalara yalnız ekleme yapar. Yeni veri yeni dosyaya gider. Böylece geri dönüş ucuz olur.
2. **Sürüm:** Her platform kendi başına yayınlanır. Mac için 3 havuz aynı anda çalışır, ilk biten kazanır. Artık bir havuz için beklenmez.
3. **Güncelleyici:** 8 MB parçalarla indirir, kesilince kaldığı yerden sürer, ilerlemeyi gösterir. Delta ile indirme hotfix'te tam boyutun %12'sine, haftalık güncellemede %40'ına iner.
4. **MSIX:** Önce "breakaway" yolu denenir (S9). Olmazsa bugünkü çalışan paket kalır.
5. **CLI:** Uygulamanın gittiği her yere gider, ayrıca uygulamasız da gelir (`faustian-server`). Taşıma, güncelleme ve çökme komutları `--json` ile çalışır.

**Öneri:** P0'a REL-0.1, REL-0.4 ve S9 ile başlayın. Herkese açık bir v3 derlemesinden önce v2 koruma sürümünü (V2G-1..5) çıkarın.

## Kararlar

| # | Karar |
|---|---|
| D1 | P5'e kadar v2'nin okuduğu dosyalara yalnız ekleme. v3'e özel veri yeni dosyalara ya da `*.v3.json` yan dosyalarına gider. |
| D2 | Hesap klasörleri kopyalanmaz, yerinde kullanılır. Sebep: Claude'un macOS anahtarlık adı klasör yolunun hash'i. Kopya olursa bütün Claude kartlarından çıkış yapılır. |
| D3 | Platform başına yayın. Mac dosyası hazırsa Mac'e güncelleme sunulur. Stable için 6 hedefin hepsi gerekir, Preview için gerekmez. |
| D4 | Üç Mac havuzu, ilk biten kazanır. Her havuz iki Mac mimarisini de derler. |
| D5 | Kaldığı yerden süren, ilerleme gösteren güncelleyici, artı dosya başına bsdiff türü delta. Paketler gzip yerine zstd olur. |
| D6 | İki katlı anahtar: çevrimdışı kök anahtar `keys.json`'u imzalar; her yıl yenilenen sürüm anahtarları akışı (feed) imzalar. |
| D7 | `~/.faustian/browser/<id>/` giriş profilleri taşınabilir. Taşınamayan, önizleme tarayıcısının çerezleri. |
| D8 | MSIX bayrakları düzeltildi: `BREAKAWAY_OVERRIDE` süreci paketin *içinde* tutar; çocukları dışarı çıkaran `ENABLE_PROCESS_TREE`. |

## Bugün v2'de olan (önemli kısım)
- macOS ve Windows güncellemesi tüm zip'i tek seferde belleğe indirir. İlerleme yok, sürdürme yok, 15 dakika toplam süre var.
- Bu makinede hız yaklaşık 2 Mbit/s. 209 MB zip 11–15 dakika sessiz bekletiyor.
- Sürüm iş akışı 6 hedefin hepsi bitmeden yayınlamaz. beta.17–beta.20 sırasıyla 6, 4, 6, 4 deneme sürdü.
- GitHub'ın dosya sunucusu `Range` isteğine `206` ve ETag ile yanıt veriyor (ölçüldü). Yani sürdürme mümkün.

## Taşıma
**Kurallar**
- **R1:** P1–P3 arasında v2 dosyalarına hiç yazılmaz. Preview kendi kökünü kullanır: `~/.faustian-preview`. G1 bunu hash testiyle denetler.
- **R2:** P4'ten P5'e kadar yalnız ekleme. Dizi dizi kalır, alan adı ve türü değişmez. "Katı" dosyalar (`jobs/<id>.json`, iş öğesi durumları) için yan dosya kullanılır.
- **R3:** Ajan hesap klasörleri hiç taşınmaz. v3 yalnız kendi yarattığı (`createdBy: "v3"`) klasörü silebilir.
- **R4:** Bir dosyaya aynı anda tek yazan olur.
- **R5:** İçe aktarma yarıda kesilse de tekrar çalışır, üzerine yazmaz, birleştirir (`import.json`).
- **R6:** Her adımın `--json` ve `--dry-run` destekli bir `faustian migrate …` komutu var.

**Yeni dosyalar:** `R/schema.json` (kök düzeni sürümü, P4'te `v: 3`), `R/owner.json` (genel yuvaların sahibi olan uygulama), `import.json` (ne nereden geldi).

**Dosyalar ne olur (yaklaşık 40 v2 yolu + depolardaki 6 yol):**
- Kopyalanır: `accounts.json`, `hidden.json`, `defaults.json`, `projects.json`, `mcp.json` (0600 kalır), `logos/`, proje dosyaları.
- Akışla kopyalanır, tekrarlar atılır: `usage/*.jsonl`.
- Yeniden kurulur, kopyalanmaz: `usage.db`, `usage-cache.json`, `chats.json`.
- Dönüştürülür: `open-chats.json` → `sessions/index.json`. Preview'da "Son, açık değil" olarak görünür.
- Yerinde kullanılır: `accounts/<id>/`, worktree'ler, depodaki `.faustian/project/` (P5'e kadar `v: 1` donuk).
- Preview'da yeni anahtar: `remote/key.json`. Telefonlar Preview ile yeniden eşleşir. P4'te v3 aynı dosyayı alır, eşleşmeler kalır.
- `bin/faustian-mcp` P4'te aynı yolda yeniden yazılır, dış istemcilerin ayarları çalışmaya devam eder.
- VS Code durumu: `state.vscdb` kopyası salt okunur açılır. `faustian.*` ayarları `R/settings.json`'a gider (`beta`→`preview`, `build`→`auto`). Preview v2'nin 47321 portunu görünce `phone.lanPort = 47322` yapar. Sekme rengi anahtarları atılır.
- Tünel jetonu yalnız V2G-1 dışa aktarması ve kullanıcı onayıyla gelir. Yoksa kullanıcı yeniden yapıştırır.
- Bir CI testi, satırı olmayan bir v2 dosyası bulursa kırılır (`migrate/v2-files.toml`).

**İşler (jobs):** V2G-4 `jobs/owners.json` ve `owners.lock` ekler (kilit 30 s sonra bayat sayılır). Her işin tek sahibi olur. `lastOccurrence` taşınır, iş iki kez çalışmaz. Test: iki hub, 7 sanal gün, her tetik tam bir kez.

**Akışlar**
- **A. Preview ilk açılış:** Plan çıkar, sayıları gösterir ("Faustian 2'den getirelim mi?"). v2 açıksa ve koruma sürümü varsa önce `export/<ts>/` alınır. Değişen dosya en çok 3 tur yeniden aktarılır.
- **B. Devir (P4):** v2 penceresi kapalı olmalı. Boş disk ≥ 2 × yedek boyutu. `R/backups/pre-v3-<ts>/` tam yedek alınır. Sonra `schema.json`, `owner.json` yazılır, yuvalar tek tek alınır: hub, iş alarmı, MCP başlatıcı, CLI bağı, URL şeması, Windows PATH.
- **C. Geri dönüş:** `faustian migrate rollback [--yes] [--json]`. Yuvalar ters sırayla geri verilir. Yalnız v3'ün yeniden yazdığı 3 dosya geri yüklenir: `bin/faustian-mcp`, `bin/faustian-jobs`, `jobs/alarm-task.xml`. Kullanıcının yeni işi kaybolmaz.

**Uç durumlar (kısaca):** dev kullanım dosyası 1 MB bloklarla okunur; disk dolarsa hiçbir şey yerine konmaz, sonraki çalıştırma sürer; eksik hesap klasörü `missing: true` ile gelir; `hub.sock` 104 bayt sınırını aşarsa `$TMPDIR` kullanılır; daha yeni `schema.json` görülürse salt okunur açılır.

**v2 koruma sürümü (herkese açık v3'ten önce):** ana sürüm atlamama (`<!-- faustian-cutover -->` işareti yoksa), v2 güncelleyicisine ilerleme + sürdürme + 30 s takılma süresi (5 tekrar), `owner.json`'a uyma, dışa aktarma kancası, iş sahipliği, `~/.faustian-preview/accounts/` kabulü.

## Sürüm hattı
- **Depo:** ayrı v3 deposu. P0–P1 gizli, P2'den itibaren açık. Akış ve kurulum betikleri GitHub Pages'te.
- **Sürümler:** `v3.0.0-beta.N`, `v3.0.0-rc.N`, `v3.x.y`. Gecelik: `3.0.0-nightly.<YYYYMMDD>.<run>`, mağazaya gitmez. MSIX sürüm eşlemesi: `3.0.(patch×1000+stage).0`.
- **Kanallar:** `nightly` (sahip ve ekip), `preview` (P1 iç → P2 kapalı → P3 açık beta, GA'dan sonra Insiders), `stable` (P4'ten herkese).
- **İş akışları:** `release.yml` (Linux, Windows, taslak), `mac.yml` (3 havuz), `finalize.yml` (duman testi, semboller, delta, akış, yayın).
- **Süre:** ılık önbellekle ilk platform 45–60 dk, altısı yaklaşık 70 dk. Linux ve Windows Mac'i beklemeden ~35 dk'da canlı.
- **İş bütçeleri:** Linux 15–25 dk, Windows 20–30 dk, Mac havuz başına 25–40 dk, delta 8–10 dk, duman 5–10 dk.
- **Mac havuzları:** `macos-latest` (arm64), Intel (`macos-15-intel`/`macos-26-intel`, 2027'de bitiyor), kendi Mac'imiz (`self`). Kazanan `mac.claim` dosyasını ilk yükleyen; GitHub ikincisini reddeder (422). 45 dk'dan eski bayat iddia silinir. 60 dk'da hiç başlayan yoksa sahip `gh workflow run mac.yml -f pool=self` çalıştırabilir ya da Linux'ta `rcodesign` ile imzalatabilir. Linux'ta Apple SDK ile derleme lisans yüzünden yok.
- **macOS imza:** içten dışa imza, `--options runtime --timestamp`. Noter: `xcrun notarytool submit --wait --timeout 60m`. Noter çökerse 5, 15, 30 dk arayla 3 deneme; Preview Mac'siz çıkar, Stable bekler. `faustiand` yalnız JIT yetkilerini alır; Electron'a ait iki eski yetki kalkar.
- **Windows:** MSIX imzasız derlenir, mağaza imzalar. Zip imzasız; Smart App Control engellediği için indirme sayfası önce mağazaya yönlendirir, zip "ileri düzey" diye etiketlenir.
- **Linux:** snap mağaza imzalı, deb deposu Ed25519 GPG ile, tarball `SHA256SUMS.minisig` ile.
- **MSIX ve S9:** 8 kontrol (`npm i -g`, `pip install --user`, `setx`, `gh auth status`, ConPTY, yoldan çalıştırma, güncelleme sonrası çalışma, WACK). Sonuç A: breakaway çalışır, istisnasız manifest, Windows 10 1809 geri gelir. B: v2'nin manifesti (4 klasör + `HKCU\Environment`). C: tam sanallaştırma. `faustian.exe` takma adı doğrudan Rust CLI'ye gider; `launcher.cs` kalkar.
- **Linux paketleri:** tar.gz (P1), deb (P3), snap `faustian` (P4), rpm (istek olursa). WebKitGTK yoksa tam kurulum satırı basılır, çıkış kodu 1.

## Akış (feed) ve güncelleyici
- **Akış:** `feed/v1/<channel>.json`, en çok 20 sürüm, Ed25519 imzalı. Alanlar: `rollout`, `pulled` (öldürme anahtarı), `critical`, `min_from`, `major_gate`, hedef başına dosya ve deltalar.
- **İstemci:** açılıştan 15 s sonra, sonra 6 saatte bir bakar. Kimlik göndermez. Yayılım kovası `install_id`'den hesaplanır, makineden çıkmaz. Ana sürüm değişikliği onaysız kurulmaz (CLI: `--yes` + `--allow-major`). Mağaza, snap, deb, Homebrew, winget kurulumunda güncelleyici kenara çekilir, CLI 5 `managed` ile çıkar.
- **Stable yayılımı:** `0.1` → `0.5` → `1.0`; her adım ≥ 48 saat, çökmesiz oran ≥ %99,5, P0 hata yok. Geri çekme: `xtask feed pull 3.0.2`.
- **İndirme:** boş alan ≥ 2,5 × dosya. 8 MiB parça, aynı anda en çok 2. 30 s bayt gelmezse tekrar (1, 2, 4 … 60 s), parça başına 10 tekrar. Toplam süre sınırı yok. İlerleme en çok 250 ms'de bir. Ölçülü ağda 20 MB üstü için sorar.
- **Delta:** 1 MB üstü değişen dosyalar için bsdiff türü yama; yalnız tam indirmenin %60'ından küçükse yayınlanır. Uymayan bir şey olursa tam indirmeye düşer. `zstd --patch-from` yalnız %10 kazandırdı; gzip→zstd tek başına ~%20. 2 Mbit/s'de haftalık güncelleme ~2 dakikaya iner.
- **Değiştirme:** macOS'ta eski uygulama `.Faustian.app.prev` olarak saklanır. Windows zip'te sürüm klasörleri + küçük `Faustian.exe` stub. Linux'ta `current` bağı. Yeni sürüm 30 s çökmeden çalışırsa onaylanır; iki kez çökerse eskiye döner.

## Çökme raporu
- Rust: panik kancası + süreç dışı minidump. Windows arm64'te gerekirse Sentry SDK. `faustiand`: Node tanı raporu. Donma: ana iş parçacığı > 2 s.
- `crash.upload: ask | always | never`. Stable'da varsayılan `ask`. Diske yazmadan önce temizlenir: ev klasörü `~`, jetonlar atılır, sohbet metni yok. Minidump her rapor için ayrı onayla gider.
- Sentry SaaS, en çok 20 rapor / 50 MB saklanır. Komut: `faustian crash list|show|send|delete`.

## CLI dağıtımı
- Her uygulama paketinde `faustian`. Ayrıca `faustian-server-<v>-<target>.tar.gz` / `.zip`: CLI, `faustiand`, Node, `faustian-term`.
- Kurulum: `curl -fsSL https://<pages>/v3/install.sh | sh -s -- --channel preview`. İmza denetler, `curl -C -` ile sürer, root istemez (`--system` ile `/opt`).
- `faustian update apply`: uygulama içindeyse uygulamayı günceller; sunucu paketinde `current` değişir, `--restart-daemon` hub'ı yeniden başlatır; yönetilen kurulumda 5 `managed`.
- Yeni komutlar: `faustian migrate plan|import|status|adopt|rollback`, `faustian job move <id> --to preview|v2`, `faustian update status|check|apply|channel|pause|resume|cancel`, `faustian crash …`. Ajanlar `adopt`, `rollback`, `update apply`, `crash send` çalıştıramaz (`control` izni gerekir).

## Görevler
Boy: S ≤ 2 gün, M 3–5 gün, L 1–2 hafta.

| id | iş | boy | faz |
|---|---|---|---|
| REL-0.1 | Altı hedefli deneme sürüm hattı, Mac havuzları, hedef başına yayın | L | P0 |
| REL-0.2 | Linux'ta `rcodesign` ile imza, noter, zımba | S | P0 |
| REL-0.3 | MSIX breakaway denemesi S9: 8 kontrol, A/B/C sonucu | M | P0 |
| REL-0.4 | Sürdürülebilir güncelleyici prototipi (Range, ilerleme, takılma, Ed25519) | M | P0 |
| REL-0.5 | Dosya başına delta: CI üretimi, istemcide kurma | M | P0 |
| REL-0.6 | Çökme yakalama denemesi (minidump, panik, Windows arm64) | S | P0 |
| REL-0.7 | Derleme sürelerini havuz başına ölç | S | P0 |
| REL-0.8 | "Faustian Preview" mağaza adı, WACK'ten geçen MSIX | S | P0 |
| MIG-0.1 | v2 dosya envanteri (`migrate/v2-files.toml`) ve v2 biçimli ev üretici | M | P0 |
| V2G-1 | v2: v3 için dışa aktarma kancası | S | P0 |
| V2G-2 | v2: `owner.json`'a uy, v3 hub'ını değiştirme | S | P0 |
| V2G-3 | v2: ana sürüm atlamama, geniş hesap kökleri | S | P0 |
| V2G-4 | v2: iş sahipliği (`owners.json`, kilit, `*.v3.json`) | M | P0 |
| V2G-5 | v2: güncelleyicide ilerleme, sürdürme, takılma süresi | S | P0 |
| REL-1.1 | Üretim sürüm hattı: ortamlar, sccache, taslak, hedef başına yayın | L | P1 |
| REL-1.2 | Kendi sürüm Mac'imiz: kurulum, güvenlik kuralları | S | P1 |
| REL-1.3 | macOS imza ve noter: yetkiler, DMG, noter çökmesi yolu | M | P1 |
| REL-1.4 | Akış biçimi, şema, imza zinciri, `xtask feed` | M | P1 |
| REL-1.5 | `faustian-update` crate: kanal kuralları, yayılım kovası, ana sürüm kapısı | M | P1 |
| REL-1.6 | Sürdürülebilir indirme ve ilerleme (uygulama, CLI JSONL, hub olayı) | M | P1 |
| REL-1.7 | Hazırla ve değiştir: macOS, Windows zip, setup, Linux tar | L | P1 |
| REL-1.8 | Delta üretimi CI'da, istemcide uygulama | M | P1 |
| REL-1.9 | Çökme raporlama: onay ve temizleme | M | P1 |
| REL-1.10 | Sembol yükleme, sürüm sağlığı sayaçları | S | P1 |
| REL-1.11 | Linux tar.gz ve `install.sh` | S | P1 |
| REL-1.12 | MSIX Preview paketi CI'da, takma ad doğrudan Rust CLI | M | P1 |
| REL-1.13 | `faustian-server` paketi, imza denetimli `install.sh`/`install.ps1` | M | P1 |
| REL-1.14 | Sürüm duman testleri (kur, başlat, güncelle, kaldır) | M | P1 |
| MIG-1.1 | `faustian-migrate` crate: plan, içe aktarma, sürdürme | M | P1 |
| MIG-1.2 | Dönüştürücüler (hesaplar, kullanım, projeler, mcp, docker, cihazlar); 500 MB log < 50 MB RSS | M | P1 |
| MIG-1.3 | `open-chats.json` → `sessions/index.json`, "v2'de açık" uyarısı | S | P1 |
| MIG-1.4 | VS Code durumu ve ayar tablosu | M | P1 |
| MIG-1.5 | Windows: mağaza v2'nin sanal AppData'sından ayar okuma | S | P1 |
| MIG-1.6 | Tünel jetonunu anahtarlığa taşı | S | P1 |
| MIG-1.7 | `job move` ve iki zamanlayıcıyla bir kez çalışma testi | M | P1 |
| MIG-1.8 | Yalnız-ekleme denetimi: v2 okuyucularıyla gidiş-dönüş | M | P1 |
| MIG-1.9 | `faustian migrate plan/import/status`, `job move`, JSON şeması | S | P1 |
| MIG-1.10 | Devir provası: `migrate adopt` ve `migrate rollback` | M | P1 |

## Açık sorular
1. Sürüm için Mac mini alınsın mı, bulut Mac mi? → Öneri: P0'da bir Apple-silicon Mac mini alın.
2. Delta P1'de mi, GA'dan sonra mı? → Öneri: P1.
3. Yalnız GitHub mı, ek CDN (Cloudflare R2) da mı? → Öneri: yalnız GitHub, `mirrors[]` hazır dursun.
4. Kök anahtar: sahipte donanım anahtarı + kasada kâğıt yedek olsun mu?
5. Çökme raporları Sentry SaaS'a gitsin mi? Minidump her rapor için ayrı onayla. Kabul mü?
6. Beta sırasında `faustian-preview` snap'i mi, P4'e kadar yalnız tarball mı? → Öneri (plan/12 §5): P4'e kadar yalnız tarball.
7. `install.sh | sh` resmî yol olsun mu? → Öneri: evet, imza denetimiyle.
8. Windows zip "ileri düzey" diye etiketlenip mağazaya yönlendirilsin mi? → Öneri: evet.
9. S9 sonucu A çıkarsa mağazada Windows 10 (1809+) geri gelsin mi?
