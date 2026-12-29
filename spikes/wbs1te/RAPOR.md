# Deneme wbs1te: sürdürülebilir güncelleyici, dosya başına delta, çökme yakalama

Tarih: 2026-12-24 · Madde: `wbs1te` (REL-0.4, REL-0.5, REL-0.6) · Kaynak: `plan/08-platforms-release-deep.md` §3.9, §3.10

Bu, atılacak deneme kodudur. Üç soruya ölçümle cevap arar; ürün kodu değildir.

## Sonuç

| Alt iş | Soru | Sonuç |
|---|---|---|
| **REL-0.4** | 8 MiB'lik Range parçalarıyla indirme GitHub'ın varlık sunucusunda kesintiden, öldürülmeden ve takılmadan sonra sürüyor mu? | **Evet.** Kesintide 0 bayt, `kill -9` sonrası 0,40 MiB kayıp (sınır 8 MiB). 1 Mbit/s'de ilerleme satırı 4 ms'de, olaylar en çok 234 ms arayla. 30 sn takılma yeniden denemeyi tetikliyor. Bozuk imzalı akış reddediliyor, tek bayt indirilmiyor. |
| **REL-0.5** | Rust'ta bsdiff türü delta, plandaki Python ölçümünü tutturuyor mu? | **Evet.** Zed düzeltme çifti tam indirmenin **%11,1**'i (sınır %15), haftalık çift **%38,3**'ü (sınır %45). Her dosyanın sha256'sı tutuyor. Deltadan kurulan imzalı macOS uygulaması `codesign --verify` ve `spctl`'den geçiyor. |
| **REL-0.6** | Panik, segfault ve takılma üç işletim sisteminde süreç dışı minidump ile yakalanıyor mu? | **Yakalama: evet, beş hedefte.** macOS arm64, Linux x64 ve arm64, Windows x64 ve **Windows arm64** (yedeğe gerek kalmadan). Sembolleri hepsinde çözüldü. **29 Aralık (PR #1212):** raporlar yerel sahte bir Sentry uç noktasına gönderiliyor. Uç noktaya ulaşan baytlarda ev yolu, giriş adı, belirteç ve hesap yok. Temizlenmiş döküm hata ayıklama kimliğiyle yerel sembollerden çözülüyor. Koordinatör kararıyla gerçek Sentry projesi yerine yerel çözme yeterli; gerçek projeye bağlamak sürümle birlikte sahipte. |

**Öneri:** REL-0.4 ve REL-0.5 kapanabilir. REL-0.6 açık kalmalı: Windows arm64'teki temizleme düzeltmesinin CI'da bir kez daha koşması ve Sentry adımı eksik. İlki için PR'daki iş akışını yeniden çalıştırmak yeter; ikincisi için bir Sentry hesabı gerekiyor.

## Ne yazıldı

`spikes/wbs1te/` altında kendi `Cargo.toml`'u olan ayrı bir çalışma alanı, üç crate:

| Crate | İçerik |
|---|---|
| `crates/upd` (`wbs_upd`) | İmzalı akış (Ed25519, ayrık imza), parçalı indirme, günlük (journal), ilerleme olayları. `wbs-upd` komutu ve kötü bağlantı üreten `wbs-netem` vekili. |
| `crates/delta` (`wbs_delta`) | Ağaç bildirimi (yol, boyut, sha256, kip, sembolik bağ), delta üretme ve hazırlık klasörüne uygulama. `wbs-delta` komutu. |
| `crates/crash` (`wbs_crash`) | Süreç dışı minidump sunucusu, panik kancası, takılma bekçisi, temizleme. Deneme uygulaması `crashy` ve denetleyici `wbs-dumpcheck`. |

Betikler `scripts/` altında, ham ölçüm çıktıları `bench/` altında (`bench/NOTES.md` ortamı ve alanları anlatır).

Yerelde (macOS) `cargo test --release --workspace`: 27 test, hepsi geçti. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` ve `cargo deny check licenses bans sources` geçti.

## Ölçüm ortamı ve güvenilirlik

- **Yerel makine** ölçüm boyunca aşırı yüklüydü: yük ortalaması 165–300, takasın 24 GB'ından 23 GB'ı dolu. Yereldeki **süre ölçümleri güvenilmez**. Bayt sayıları, boyutlar ve geçti/kaldı sonuçları yükten etkilenmez.
- **Zed delta ölçümü** bu yüzden GitHub Actions'ta temiz bir makinede yapıldı (`ubuntu-24.04`, 4 vCPU, 15 GB). Yerelde 3+ GB isteyen süreç 35 dakikada bitmedi.
- **CI üç kez kesildi; sonuçlar tek bir tam koşudan geliyor.**
  - Özel depoda (`faustian-v3`) ilk koşu derleme ve test hatalarını gösterdi; ikincisi "recent account payments have failed or your spending limit needs to be increased" ile hiç başlamadı.
  - Çalışma sırasında v3, herkese açık `denizgolbas/faustian` deposunun `v3` dalına taşındı (PR #122). Orada commit `e19b699` için koşu **tamamlandı**: `wbs1te-spike` #51621750331 ve `wbs1te-delta-bench` #51621750354. Bu rapordaki Linux x64, Windows ve Zed sayıları o koşudandır.
  - Sonraki commit'lerin (`185d18c`, `cd75e89`, `4cc6955`) koşuları başladıktan bir dakika sonra elle iptal edildi; aynı anda bütün `item/*` dallarının koşuları iptal ediliyordu ve v2.0.0-beta.22 sürüm işi çalışıyordu. Zorlanmadı. **`e19b699`'dan sonraki değişiklikler (aşağıda işaretli) yalnızca yerelde, macOS ve Linux arm64'te doğrulandı.**

## REL-0.4: sürdürülebilir güncelleyici

### Nasıl çalışıyor

1. **Akış:** `feed.json` ve yanında `feed.json.sig`. Önce imza doğrulanır (`verify_strict`), sonra JSON okunur. İmza tutmazsa hiçbir istek atılmaz; imzasız akışa geri dönüş yok.
2. **İndirme:** `Range: bytes=a-b` ve `If-Range: <etag>` ile 8 MiB'lik parçalar, aynı anda en çok 2. Baytlar geldikçe `<dosya>.part` içine kendi yerine yazılır.
3. **Günlük:** `<dosya>.part.json`, saniyede bir. Önce veri diske eşitlenir, sonra günlük yazılır; günlüğün söylediği her bayt diskte vardır.
   - **Plandan sapma:** plan "bit haritası" diyor. Günlük her parça için **geçerli bayt sayısını** tutuyor. Tam parça bit haritasıyla aynı bilgidir; yarım parça da kaldığı bayttan sürer. Bu yüzden kesintide kayıp 8 MiB değil, 0'a yakın.
4. **Takılma:** 30 sn boyunca bayt gelmezse parça yeniden denenir. Bekleme 1, 2, 4 … 60 sn. Art arda 10 başarısız denemeden sonra `stalled` hatası; baytlar diskte kalır. Deneme ilerleme kaydettiyse sayaç sıfırlanır. Toplam süre sınırı yok.
5. **İlerleme:** hemen bir olay, sonra her 200 ms'de bir; bayt gelse de gelmese de. `wbs-upd fetch` bunları JSONL olarak basar (bayt, toplam, hız, kalan süre, yeniden deneme sayısı).
   - **Plandan sapma:** plan 250 ms diyor. Zamanlayıcı 250 ms'ye kurulunca yük altında aralık 308 ms'ye çıktı. 200 ms ile en uzun aralık 250 ms'nin altında kalıyor.
6. **Doğrulama:** bitince bütün dosyanın sha256'sı. Tutmazsa `.part` ve günlük silinir.
7. **Özel durumlar** (yerel sahte sunucuyla test edildi): ETag değişirse dosya baştan başlar; sunucu `Range`'i yok sayarsa (`200`) tek akışa düşer, takılma algılama sürer.

### Ölçüm: GitHub'ın varlık sunucusu

Hedef: Zed v1.29.3 `zed-remote-server-linux-x86_64.gz`, 39 358 506 bayt, 5 parça. Ham sonuçlar `bench/rel04/`.

| Senaryo | Ne yapıldı | Sonuç |
|---|---|---|
| Bozuk imza | İmzadan sonra akışın bir baytı değişti | Çıkış kodu 3, `bad-signature`. Vekilden geçen bayt: **0** |
| 1 Mbit/s | Vekil 125 000 bayt/sn ile kısıyor, 40 sn | İlk ilerleme olayı **4 ms**. İlk saniyede 5 olay. İlk bayt **1005 ms**. Olaylar arası en uzun boşluk **234 ms**, ortanca 201 ms; 250 ms'yi aşan yok (197 aralık). Ölçülen hız 115–128 kB/sn |
| %50'de kesinti | 19,68 MB'ta bütün bağlantılar kapandı, 20 sn yenileri reddedildi | 1, 2, 4, 8, 16 sn beklemelerle 10 yeniden deneme. Bağlantı dönünce sürdü. sha256 tuttu. **Kayıp: 0 bayt** |
| %50'de `kill -9` | 21,12 MB'ta süreç öldürüldü, yeniden başlatıldı | İkinci koşu günlükten **20 700 096 bayt** ile başladı, 18 658 410 bayt indirdi. sha256 tuttu. **Kayıp: 419 648 bayt (0,40 MiB)** |
| 30 sn takılma | 8 MB'ta vekil 45 sn hiçbir bayt geçirmedi, soketler açık | Son bayttan 30 sn sonra iki parça için de `stall: no byte for 30 s`. 1 sn bekleme, yeniden deneme, tamamlandı. sha256 tuttu. Kayıp: 0 bayt |

Notlar:
- **Kayıp** = bütün koşuların aldığı gövde baytı − dosya boyutu. Vekil tarafında (TLS ve HTTP başlıkları dahil) fark: kesintide 0,13 MiB, öldürmede 1,59 MiB, takılmada 0,20 MiB.
- **İlk bayt** kısıtlamasız koşularda da 0,8–2,4 sn. Sebep kısıtlama değil: `github.com` → `302` → varlık sunucusu, iki TLS el sıkışması. İlerleme satırı ("0 / 39 MB") ise ilk milisaniyelerde çıkıyor. Kabul ölçütündeki "1 sn içinde ilerleme" bu satırla sağlanıyor; **ilk baytın 1 sn'nin altına inmesi ağa bağlı ve garanti değil.**
- Kesinti koşusunda 403 aralıktan biri 263 ms oldu (makine yükü). Kısıtlamalı koşuda 250 ms'yi aşan yok.
- GitHub her parça isteğinde `302` veriyor; imzalı adres kısa ömürlü olduğu için her parça `github.com` adresinden istenir. Parça başına bir tur ek gecikme.

**Kabul ölçütünden sapma:** ölçüt `tc`/`pfctl` diyor. İkisi de `root` ister ve bütün makinenin ağını kısar; makinede sahibi çalışıyordu. Kısıtlama, kesinti ve takılma yalnızca bu istemcinin geçtiği yerel `CONNECT` vekili (`wbs-netem`) ile yapıldı. "Ağı kes" de arayüzü kapatmak değil, vekilin bütün bağlantıları kapatıp yenilerini reddetmesi.

### Denemede olmayanlar (bilerek)

Disk alanı denetimi, `mirrors[]`, ölçülü ağ, iki pencere için kilit, düşük G/Ç önceliği, yer değiştirme ve geri alma, anahtar zinciri (kök → sürüm anahtarı; REL-1.4). Hash durumu günlüğe yazılmıyor; doğrulama sonda bütün dosya üzerinde.

## REL-0.5: dosya başına ikili delta

### Nasıl çalışıyor

- **Üretim:** iki ağacın bildirimi karşılaştırılır. sha256'sı aynı dosya `keep`. Değişen ve 1 MiB'tan büyük dosya `patch`. Küçük ya da yeni dosya bütün olarak, zstd -19 ile. Sonuç tek bir tar: `index.json` ve blob'lar.
- **Uygulama:** yamalanacak her kurulu dosyanın sha256'sı önce delta tabanıyla karşılaştırılır; tutmazsa hata (çağıran tam indirmeye düşer). Değişmeyenler macOS'ta `clonefile`, başka yerde sabit bağ. Sonunda hazırlık ağacının bütün bildirimi (yol, boyut, sha256, kip, sembolik bağ) yeni bildirimle karşılaştırılır.
- Bildirimdeki yol ağacın dışına çıkamaz (`..`, mutlak yol, `\`, `:` reddedilir).

### Ölçüm: Zed Linux x64 sürümleri

Plandaki çiftler. Makine: GitHub Actions `ubuntu-24.04`, 4 vCPU, 15 GB (koşu #51621750354, commit `e19b699`). Ham çıktı `bench/rel05/`.

| | Düzeltme: 1.29.2 → 1.29.3 | Haftalık: 1.32.0 → 1.33.0 |
|---|---|---|
| GitHub `tar.gz` | 91 505 000 | 99 311 926 |
| Tam ağaç, zstd -19 | 71 281 741 | 76 997 797 |
| **`bidiff` + zstd -19** | **7 934 464 (%11,1)** | **29 499 392 (%38,3)** |
| `qbsdiff` (bzip2) | 8 889 856 (%12,5) | 31 438 848 (%40,8) |
| Kabul sınırı | %15 | %45 |
| Plandaki Python ölçümü (`bsdiff4`) | 8,6 MB (%12) | 32,0 MB (%40) |

Yüzdeler "tam ağaç, zstd -19" satırına göre (plandaki tabloyla aynı payda). GitHub `tar.gz`'ye göre: `bidiff` %8,7 ve %29,7.

| | `bidiff` + zstd | `qbsdiff` |
|---|---|---|
| Üretim süresi (düzeltme / haftalık) | 141 sn / 180 sn | 27 sn / 34 sn |
| Üretimde tepe bellek | 1,62 GB / 1,69 GB | 1,41 GB / 1,52 GB |
| Uygulama süresi | 0,64 sn / 0,87 sn | 1,82 sn / 4,06 sn |
| Uygulamada tepe bellek | 467 MB / 518 MB | 248 MB / 279 MB |
| Doğrulama (bütün ağacın sha256'sı) | 0,17 sn / 0,16 sn | 0,21 sn / 0,16 sn |

- Her iki çiftte ağaçta 27 girdi var (15 dosya, kalanı klasör ve sembolik bağ); 3 dosya yamalandı, 12 dosya aynen kaldı. Boyutun tamamına yakını tek dosya: `libexec/zed-editor` (233–250 MB).
- Altı koşunun hepsinde hazırlık ağacı yeni sürümle birebir aynı çıktı (araç içi sha256 denetimi ve `diff -r`).
- `bidiff`'in paralel ayarı (8 bölüm, 4 MiB tarama parçası) 4 vCPU'da da işe yaramadı: 154 sn ve 290 sn, boyut aynı (%11,2 ve %38,2).
- Plandaki "üretim 4 dakika, 3,6 GB" Rust'ta 2,5–3 dakika ve 1,7 GB.
- Aynı ölçüm iki ayrı makinede (2 vCPU / 7 GB ve 4 vCPU / 15 GB) ve iki commit'te yapıldı; delta boyutları bayt bayt aynı çıktı.


### Ölçüm: imzalı macOS uygulaması

İki sürümü de Developer ID ile imzalı ve noter onaylı açık kaynak bir uygulama: Maccy 2.7.1 → 2.8.0 (556 girdi, 6 sembolik bağ).

| Adım | Sonuç |
|---|---|
| Delta | 3 716 096 bayt (sürümün zip'i 5 288 775). 213 dosya aynen, 2 yama, 176 bütün |
| Uygulama | 556 girdinin 556'sı bildirimle tutuyor |
| `codesign --verify --deep --strict` | geçerli; "satisfies its Designated Requirement" |
| `spctl -a -t exec -vv` | `accepted`, `source=Notarized Developer ID` |
| `TeamIdentifier` | özgün uygulamayla aynı |
| Karşı denetim: hazırlık kopyasında 1 bayt değişti | `codesign` reddetti (çıkış 1) |

Sembolik bağlar ve dosya kipleri bildirimde olduğu için imza bozulmuyor. Uzantı öznitelikleri (xattr) taşınmıyor; bu uygulamada imza için gerekmedi.

### Bulgular

1. **Öneri: `bidiff` + zstd.** Daha küçük (%11,1'e %12,5; %38,3'e %40,8), uygulaması 3–4 kat hızlı, lisansı temiz (`Apache-2.0 OR MIT`). Üretimi 3–4 kat yavaş; bu CI'da ödenir, kullanıcıda değil.
2. **`qbsdiff`'in lisans pürüzü var.** Kendisi MIT, ama bzip2 bağımlılığı (`libbz2-rs-sys`) `bzip2-1.0.6` lisanslı ve izin listesinde yok.
3. **zstd penceresi belleği belirler.** İlk sürümde pencere sabit 2 GiB'tı; 5 MB'lık bir dosyanın yaması için bile GB'larca bellek ayırıyordu. Pencere girdinin boyutuna göre seçilince Maccy deltasında tepe bellek 111 MB oldu.
4. **Uygulama belleği** eski dosyanın tamamı kadar (bellekte okunuyor) artı zstd penceresi. Plandaki gibi bellek eşlemeyle düşer; denemede yapılmadı.
5. **`codesign`'a göreli yol verme.** Rakamla başlayan göreli yolu süreç numarası sanıyor ve "No such process" diyor. Güncelleyici hep mutlak yol vermeli.

## REL-0.6: çökme yakalama

### Nasıl çalışıyor

- Uygulama açılışta kendini `<exe> --crash-handler <soket> <klasör>` olarak ikinci kez başlatır. O süreç `minidumper` sunucusudur.
- **Segfault ve benzeri:** `crash-handler` sinyali ya da istisnayı yakalar, sunucudan döküm ister. Sunucu `minidump.dmp` ve `report.json` yazar.
- **Panik:** panik kancası süreç içinde `report.json` yazar (ileti, iş parçacığı adı, geri izleme).
- **Takılma:** ana iş parçacığı döngüsünde `beat()` çağırır. Bekçi iş parçacığı 2 sn'dir çağrı görmezse sunucuya "takılma" der ve bütün iş parçacıklarının dökümünü ister.
- **Temizleme, diske yazmadan önce:**
  - `report.json`: ev klasörü `~`, yollardaki kullanıcı adı `<user>`, belirteç biçimleri (`sk-…`, `ghp_…`, JWT, 40 karakterden uzun base64) `<redacted>`, URL sorguları silinir.
  - `minidump.dmp`: ev klasörü yolu ve klasörün kendi adı UTF-8 ve UTF-16 olarak aranır, **aynı uzunlukta** dolguyla ezilir. Dosyadaki hiçbir konum kaymaz; döküm okunmaya devam eder.

### Ölçüm

`scripts/rel06-check.sh` her tür için iki koşu yapar:
- **Temizleme koşusu:** `crashy` uydurma bir ev klasörünün (`…/home-zz9test`) içinden çalışır; panik iletisine o yol ve belirteç biçiminde uydurma bir değer konur. Rapor ve dökümde ikisi de aranır (UTF-8 ve UTF-16).
- **Sembol koşusu:** `crashy` derlendiği yerden çalışır; döküm yereldeki hata ayıklama bilgisiyle çözülür ve işaret işlevinin adı yığında aranır.

**macOS 26 (arm64), yerel** — ham çıktı `bench/rel06/*.macos-arm64.json`:

| Tür | Yakalandı | Temizlendi | Semboller |
|---|---|---|---|
| Panik | `report.json`, 49 satır geri izleme | Ev yolu ve belirteç yok | Geri izlemede `panic_site` |
| Segfault | `minidump.dmp` (20,7 kB), `EXC_BAD_ACCESS / KERN_INVALID_ADDRESS`; çöken iş parçacığının en üst çerçevesi işaret işlevinde | Ev yolu yok; dökümde **6** yer ezildi | `crashy::crash_site` → `crashy::main` → … |
| Takılma | `minidump.dmp` (42,3 kB), 2 iş parçacığı; takılan iş parçacığı bekçi değil, ana iş parçacığı | Ev yolu yok; **6** yer ezildi | `crashy::hang_site` → `crashy::main` → … |

Temiz çıkışta (`crashy ok`) rapor oluşmuyor ve işleyici süreç kendiliğinden kapanıyor.

**Linux 7.0 (arm64), yerel Docker (`rust:1`)** — ham çıktı `bench/rel06/*.linux-arm64.json`:

| Tür | Yakalandı | Temizlendi | Semboller |
|---|---|---|---|
| Panik | `report.json`, 52 satır geri izleme | Ev yolu ve belirteç yok | Geri izlemede `panic_site` |
| Segfault | `minidump.dmp` (22,3 kB), `SIGSEGV / SEGV_MAPERR`; çöken iş parçacığının en üst çerçevesi işaret işlevinde | Ev yolu yok; **14** yer ezildi. 25 tekrarın 25'i temiz | `crashy::crash_site` → `crashy::main` → … |
| Takılma | `minidump.dmp` (35,9 kB), `SIGALRM`, 2 iş parçacığı; takılan ana iş parçacığı | Ev yolu yok; **13** yer ezildi | `crashy::hang_site` → `crashy::main` → … |

Bu, CI'daki `ubuntu-24.04` (x64) değil, aynı makinede bir Linux arm64 kapsayıcısıdır. Kapsayıcı `--cap-add=SYS_PTRACE --security-opt seccomp=unconfined` ile başlatıldı; işleyici süreç uygulamayı `ptrace` ile okur.

**Linux x64, Windows x64, Windows arm64 — GitHub Actions, commit `e19b699`** (koşu #51621750331; ham çıktı `bench/rel06/ci-*.e19b699.txt`):

| Hedef | Panik | Segfault | Takılma |
|---|---|---|---|
| Linux x64 (`ubuntu-24.04`) | geçti | geçti: `SIGSEGV / SEGV_MAPERR`, 14 yer ezildi | geçti: `SIGALRM`, 2 iş parçacığı |
| Windows x64 (`windows-2025`) | geçti | geçti: `EXCEPTION_ACCESS_VIOLATION_WRITE`, 4 iş parçacığı | geçti: 5 iş parçacığı |
| **Windows arm64** (`windows-11-arm`) | geçti | **yakalandı ve sembolleri çözüldü; temizleme denetimi kaldı** | geçti: 5 iş parçacığı |

"Geçti" = temizleme koşusu ve sembol koşusu, ikisi de. Sembol koşularının hepsinde yığında `crashy::crash_site` ya da `crashy::hang_site` adı çıktı (Windows'ta PDB'den).

- **Windows arm64'te boşluk yok.** Plan `crash-handler`, `minidumper` ve `minidump-writer`'ın bu hedefi listelemediğini, gerekirse Sentry SDK'sının minidump kipine düşüleceğini söylüyordu. Üçü de `aarch64-pc-windows-msvc` için yerel olarak derlendi ve panik, segfault ve takılmayı yakaladı. **Yedek gerekmedi ve denenmedi.**
- **Windows arm64'teki tek hata temizlemede:** segfault dökümünde `home-zz9test` (UTF-8) kaldı. Bu, aşağıdaki 2. bulgudaki yol parçacığı sorunudur. Düzeltme sonraki commit'te (`185d18c`); macOS'ta ve Linux arm64'te doğrulandı, **Windows arm64'te doğrulanamadı** (koşular iptal edildi).
- `e19b699` koşusu, macOS için yazılan `ping()` düzeltmesinden (4. bulgu) de önceydi; Linux ve Windows'ta o olmadan da geçti.

### Bulgular

1. **Minidump ev yolunu taşıyor.** İkili ev klasörünün altındaysa modül listesinde yolu geçer (macOS'ta 6, Linux'ta 13–14 yer). İkili başka yerde olsa bile **yığın belleğinden** çıkıyor (macOS'ta 2, Linux'ta 4–5 yer).
2. **Tam yolu aramak yetmiyor: yığında yolun parçaları da kalıyor.** Linux'ta ilk sürüm 25 segfault koşusunun en az 6'sında ev klasörünün adını dökümde bıraktı. Kalıntı şuydu: `on-the-stack.txt06/home-zz9test/bin/crashy` — yolu tutmuş bir yığın arabelleğinin başı başka bir dizgiyle ezilmiş, sonu kalmış. Düzeltme: ev klasörünün **adı** (kullanıcı adı) tek başına da aranıp eziliyor (en az 4 karakterse). Sonra 25 koşunun 25'i temiz. Bu yine de bir garanti değil: yığında kullanıcının yazdığı başka metin de olabilir. Plandaki "minidump yalnızca rapor başına açık onayla gönderilir" kuralı bu yüzden gerekli; ezme onu tamamlar, yerini tutmaz.
3. **Modül yolu ezilince yola göre sembol çözme çalışmaz.** Denetleyici bu yüzden iki ayrı koşu yapıyor. Sentry modülü yola göre değil hata ayıklama kimliğine göre bulur; orada sorun olmaması beklenir ama **ölçülmedi**.
4. **macOS'ta ileti ve çökme olayı farklı kanallardan gider.** Açılıştan hemen sonraki çökme, sürüm bilgisini taşıyan iletiyi geçebiliyor: ilk denemede segfault raporu sürüm bilgisi olmadan çıktı. İletiden sonra `ping()` beklemek düzeltti. Ürün kodu aynı şeyi yapmalı.
5. **Takılma dökümü** iki iş parçacıklı bir süreçte denendi. Çok iş parçacıklı gerçek uygulamada döküm boyutu ve süresi ölçülmedi.

### 29 Aralık: gönderme, sahte uç nokta, temizlenmiş dökümde sembol (PR #1212)

Koordinatör kararı (29 Aralık): Sentry hesabı beklenmiyor. Yakalama ve temizleme yerel sahte bir uç noktaya karşı kanıtlanıyor. Sembol çözme yerel sembollerle yapılıyor.

- **Gönderme:** `crashy send <klasör> <dsn>` deneme uygulamasının onay adımı. Her rapor bir Sentry zarfı olarak gönderilir: olay JSON'u ve `attachment_type: event.minidump` eki. Gönderim düz HTTP ile `/api/<proje>/envelope/` adresine, `X-Sentry-Auth` başlığıyla yapılır (`envelope.rs`). Zarf, protokolün herkese açık tanımından yazıldı; SDK ya da yeni bağımlılık yok. Gönderici yeniden temizlemiyor: diske yazılmadan önce temizlenen baytlar olduğu gibi gider.
- **Sahte uç nokta:** `wbs-fake-sentry <out> -- <komut>` şöyle çalışır:
  - 127.0.0.1'de boş bir portu bağlar ve `ready <dsn>` basar;
  - göndereni alt süreç olarak çalıştırır;
  - her zarfı 200 cevabından önce diske yazar;
  - yanlış yol ya da anahtarı reddeder.
- **Temizleme genişledi:**
  - giriş adı (`USER`/`USERNAME`), ev klasörünün adından ayrı;
  - uygulamanın bildirdiği hesaplar (`with_secret`);
  - metinde e-posta biçimleri;
  - **minidump içinde** belirteç ve e-posta biçimindeki diziler, UTF-8 ve UTF-16LE olarak, aynı uzunlukta ezilerek. Önceden dökümde yalnızca ev yolu ve ev klasörünün adı eziliyordu.
- **Sembol, temizlenmiş dökümde:** ezilen modül yolu artık bir yere götürmüyor. `wbs-dumpcheck --symbols-from <ikili>` yerel ikilinin hata ayıklama kimliğini okur (`wholesym`, zaten lock'taydı). Aynı kimliği taşıyan modülü o ikiliden çözer; bir sembol sunucusu da dosyayı böyle bulur. Önceki iki koşulu yönteme (temizlenmemiş dökümü ayrıca çözmek) gerek kalmadı; 3. bulgu böylece kapandı.
- **Kırmızı koşu:** aynı koşu temizleme kapalıyken yapılır (`WBS_TEST_NO_SCRUB=1`; anahtar yalnızca `crashy`'de var, yakalama crate'inde yok). Dört gizli değerin her biri gelen zarfta görülmek zorunda. Görülmeyen bir değer için yeşil sonuç bir şey kanıtlamaz; bu da FAIL sayılır.
- **Denetleyicinin kendi çıktısı da temiz:** yasak metinleri değeriyle değil sırasıyla adlandırıyor. Betik, özetlerde ve hata iletilerinde de dört değeri arıyor.
- **Bulgu (Windows, panik):** panik geri izlemesi süreç içinde PDB'den çözülüyor. PDB ikilinin yanında yoksa çerçeveler adsız kalıyor; bu, windows-2025 ve windows-11-arm'da görüldü. Denemede PDB, kopyalanan ikilinin yanına konuyor. **Üründe PDB dağıtılmaz:** Windows'ta panik raporu da adres ve hata ayıklama kimliği ya da bir minidump taşımalı (xq2je7).
- **Yerel, macOS 26 (arm64):** üç türün yeşil koşusu geçti:
  - segfault: `EXC_BAD_ACCESS / KERN_INVALID_ADDRESS`, temizlenmiş dökümden kimlikle `crashy::crash_site` → `crashy::main` …;
  - takılma: 2 iş parçacığı, `crashy::hang_site` → `crashy::main` …;
  - panik: 48 satır geri izleme, `panic_site`.
  Kırmızı koşu her türde 4/4 değeri gördü. Temiz çıkışta istek gelmedi.
- **CI:** Linux x64, macOS (`macos-15`), Windows x64 ve Windows arm64 koşuları ile numaraları PR #1212'de. macOS işi yalnızca elle başlatılan koşuda var (`workflow_rules.rb` MACOS listesi, koordinatör kararı).

## Lisans denetimi

`cargo deny check licenses bans sources` geçiyor. İzin listesi `spikes/s4/deny.toml` ile aynı; listede olmayan üç lisans, her biri tek bir crate'e bağlı **istisna** olarak `deny.toml`'a yazıldı. Bunlar denemenin bulgusudur, politika değişikliği değildir:

| Lisans | Crate | Nereden geliyor | Ürüne girer mi |
|---|---|---|---|
| `CDLA-Permissive-2.0` | `webpki-root-certs`, `webpki-roots` | rustls (Mozilla'nın kök sertifika listesi, veri olarak) | **Evet**, güncelleyici rustls kullandıkça |
| `bzip2-1.0.6` | `libbz2-rs-sys` | `qbsdiff` | `bidiff` seçilirse hayır |
| `0BSD` | `yaxpeax-arch`, `yaxpeax-x86` | `minidump-processor` (yalnızca `wbs-dumpcheck` test aracı) | Hayır |

**Güvenlik uyarısı:** `RUSTSEC-2026-0344` (`ruzstd` 0.7, açma bombası). Yalnızca `wbs-dumpcheck` test aracının zincirinde (`minidump-unwind` → `wholesym` → `object` 0.36); güncellenemiyor, çünkü `object` 0.36 `ruzstd ^0.7` istiyor. Araç yalnızca kendi ürettiği dökümleri okuyor. `deny.toml`'da gerekçesiyle yok sayıldı. **Ürün için sonuç:** denetleyici (ve `minidump-processor`) ürünün çökme crate'ine bağımlılık olarak girmemeli; denemede ikisi aynı crate'te.

Ayrıca: rustls 0.23.49 `ring` sağlayıcısını **kullanımdan kalkmış** işaretliyor (kuantum sonrası anahtar değişimi yok). Yerine geçen `aws-lc-rs` OpenSSL lisansını getiriyor; o da izin listesinde yok. Deneme `ring`'de kaldı.

## Sahibin karar vermesi gerekenler

1. **`CDLA-Permissive-2.0` izin listesine girsin mi?** rustls ile kaçınılmaz. Öneri: evet; bu bir veri lisansı ve serbest.
2. **TLS sağlayıcısı:** `ring` (kullanımdan kalkıyor, lisansı temiz) mı, `aws-lc-rs` (güncel, OpenSSL lisansı ister) mı? Öneri: `aws-lc-rs` ve OpenSSL lisansını listeye eklemek; ama bu bir politika kararı.
3. **Delta crate'i:** öneri `bidiff` + zstd.
4. **CI önceliği:** `item/*` koşuları sürüm işi sırasında iptal ediliyor. Bu PR'ın iş akışı sürüm bittikten sonra bir kez yeniden çalıştırılmalı (Windows arm64 temizleme doğrulaması).
5. **Sentry test projesi:** bir hesap ve DSN gerekiyor (aşağıda).

## Duraklatma anındaki açık noktalar (2026-12-24)

v3, beta.22 çıkana kadar sahibin kararıyla duraklatıldı. Bu madde şu hâlde bırakıldı:

1. **Windows arm64'te temizleme doğrulanmadı.** Düzeltme `185d18c`'de. O commit'ten sonraki dört koşunun hepsi (`185d18c`, `cd75e89`, `4cc6955`) başladıktan kısa süre sonra iptal edildi. Yapılacak: PR #122'de `wbs1te-spike` iş akışını bir kez çalıştırmak. Geçerse REL-0.6'nın "yakalama ve temizleme" kısmı kapanır. *(29 Aralık: v3'teki 52491688359 koşusunda geçti; PR #1212'nin koşuları da kapsıyor.)*
2. **Sentry'de sembol çözme denenmedi.** Bir Sentry test projesi ve DSN gerekiyor. Yapılacak: `rel06-check.sh`'ın ürettiği bir dökümü ve hata ayıklama dosyalarını oraya yüklemek, yığında `crashy::crash_site` adını görmek. *(29 Aralık: koordinatör kararıyla yerel sembolle çözme yeterli; temizlenmiş döküm kimlikle çözülüyor, PR #1212. Gerçek proje sürümle birlikte sahipte.)*
3. **Son kod hâli Linux x64 ve Windows'ta koşmadı.** `e19b699`'dan sonraki değişiklikler (ilerleme aralığı 200 ms, `ping()`, parçacık temizleme, lisans ve uyarı istisnaları) yalnızca macOS'ta, çökme denetimi ayrıca Linux arm64'te doğrulandı. Aynı iş akışı bunu da kapatır.
4. **Sahibin kararları** ("Sahibin karar vermesi gerekenler" bölümü): `CDLA-Permissive-2.0`, TLS sağlayıcısı, delta crate'i.
5. **Gözden geçirme:** bu işi Fable 5.2 yazdı; atamadaki gözden geçiren de fable. Yazandan farklı model kuralı için başka bir model atanmalı.

Kabul kutuları: REL-0.4 ve REL-0.5 işaretli, REL-0.6 işaretsiz.

## Yapılamayanlar

| Ne | Neden | Hazır olan |
|---|---|---|
| Windows arm64'te temizleme düzeltmesinin doğrulanması | Düzeltmeyi içeren commit'lerin CI koşuları elle iptal edildi (sürüm işi önceliği). | PR #122'de `wbs1te-spike` iş akışını yeniden çalıştırmak yeter. |
| Sentry'de sembol çözme | Bu oturumda Sentry bağlantısı yetkili değil; hesap ve DSN yok. Ücretli hizmet kullanılmadı. | Dökümler geçerli minidump; yerelde `minidump-processor` ile sembolleri çözülüyor. |
| Windows arm64 için Sentry SDK yedeği | Gerekmedi: stok crate'ler o hedefte çalışıyor. | — |
| Son iki commit'in Linux x64 / Windows'ta test ve lint koşusu | Aynı iptal. `e19b699`'da testler Linux x64 ve Windows x64'te geçti; lint işi `cargo deny`'da kaldı (o zaman istisnalar yoktu), yani `fmt` ve `clippy` Linux'ta geçmişti. Son hâli yerelde (macOS) geçti. | Aynı iş akışı. |
| `tc`/`pfctl` ile kısıtlama | `root` ister, bütün makineyi kısar. | Yerel vekil ile aynı ölçüm yapıldı. |

## Yeniden çalıştırma

```sh
cd spikes/wbs1te && source ~/.cargo/env
cargo build --release --workspace && cargo test --release --workspace

# REL-0.4 (GitHub'a gerçek indirme; senaryo: badsig | throttle | cut | kill | stall)
scripts/rel04-bench.sh target/release /tmp/rel04 cut

# REL-0.5 (Zed ağaçları <dizin>/1.29.2 … altında açılmış olmalı; ~2 GB bellek ister)
scripts/rel05-zed-bench.sh target/release/wbs-delta <dizin> /tmp/rel05 hotfix-bidiff

# REL-0.6 (pencere açmaz)
scripts/rel06-check.sh target/release /tmp/rel06
```
