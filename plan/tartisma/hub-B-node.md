# Hub tartışması · B: alfa, kanıtlanmış Node hub ile çıkar

*24 Aralık 2026. Sayılar bugün v2 deposunda ölçüldü; "tahmin" yazan yerler yargıdır.*

## Ölçümler

| Ölçü | Değer |
|---|---|
| Pencere gerektirmeyen hub çekirdeği: `remote/hub.js`, `session.js`, `mcp-server/server.js`, `cli/faustian.js` ve `jobs`, `workitems`, `docker`, `devices` servisleri, `sleep`, `usage` (require grafiği) | **77 dosya, 23.299 satır, `require('vscode')` sayısı 0** |
| Yalnız `remote/hub.js` grafiği (bugün ayrı süreç olarak çalışıyor) | 53 dosya, 13.984 satır, vscode 0 |
| `require('vscode')` olan dosyalar | 38 dosya, 15.178 satır. `shell/` hariç 10.476 satır; en büyüğü `extension.js` (3.201) |
| npm bağımlılığı | **0.** Yalnız Node'un kendi modülleri; en yenisi `node:sqlite` (Node ≥ 22.5) |
| Hub test dosyası (arayüz ve paketleme testleri hariç) | **48 dosya, 2.348 doğrulama; bugün düz Node 24'te 2.348 geçti, 0 kaldı** |
| `v2-parity.yaml` | 179 satır; **115'i denetim olarak bir v2 testini gösteriyor** ("faustiand'a karşı") |
| Node SEA boyutu (arm64, tek mimari) | **121 MB açık, 38,8 MB gzip** |

## Neden Node

1. **Sahip "her şey çalışsın" diyor; çalışan kod bu.** v2'nin 106 PR'ının %34'ü düzeltmeydi. Uyku/uyanma (155 doğrulama), limit, Cloudflare ve şifreleme kenar durumlarının bilgisi bu 23 bin satırda. Yeniden yazılan hub bu hataları yeniden yaşar.
2. **Kabul testleri ilk gün çalışır.** 115 eşitlik satırı v2 testleriyle denetleniyor. Node hub'da hepsi olduğu gibi koşar; Rust hub'da önce protokol düzeneği yazılıp 48 dosya ona taşınmalı.
3. **İstemciler sahte hub'a değil gerçek hub'a yazılır.** Rust CLI, `faustian-mcp`, `faustian-term` ve GPUI uygulaması ilk haftadan uçtan uca test edilir.
4. **Kritik yol kısalır.** plan/15'e göre darboğaz kota değil, bağımlılık zinciri ve gözden geçirme. G1 zinciri hub'dan geçiyor (protokol → oturumlar → transkript → sayfalama → MCP/terminal/CLI). Rust'a çevirmek için ~23 bin satır JS, Rust'ta ~33 bin satır kod ve ~15 bin satır test eder. §11 yöntemiyle bu ~500–650 ajan-saatidir (tahmin; 2,5× v3 çarpanı ve %34 düzeltme payı dahil). Toplamın yalnız %7–9'u, ama tamamı G1'in önüne düşer. Gözden geçirme editör çekirdeğiyle yarışır. Tahminim: G1 **15–25 gün** gecikir.

## Kendi pozisyonumun riskleri (dürüstçe)

| Risk | Ölçü | Sınırlama |
|---|---|---|
| **"Kanıtlanmış hub" oturumların sahibi değil.** v2'de oturumları pencere açıyor: `extension.js` içinde 9 yerde `new AgentSession`. Hub bugün aracı. | `extension.js` 3.201 satır, vscode'a bağlı | HUB-14 iki seçenekte de şart. Burada JS'den JS'e taşınıyor: `session.js` (1.213 satır) zaten vscode'suz, yalnız ~1.500–2.000 satırlık düzenleme kodu çıkarılır. Testleri hazır. |
| **Başsız sunucuda ~40 MB indirme.** Karar "tek statik ikili" diyor. | SEA 38,8 MB gzip, diskte 121 MB | (a) `faustian` tek statik Rust ikilisidir; yalnız uzak istemci olan kurulum Node indirmez. (b) `faustian service install` hub'ı tek dosya olarak indirir ve imzasını doğrular. (c) Sistemde Node ≥ 22.5 varsa `--node system` ile yalnız ~1 MB'lık paket iner. (d) Gerçek sunucuda 125 MB disk önemsiz, ana bellek hub için 11–15 MB (plan). |
| **Alpine/musl'da resmî Node yok** | — | deb/rpm/tarball glibc'tir. Alpine için unofficial-builds musl derlemesi kullanılır ve temiz konteynerde CI hattına girer. Olmazsa açıkça yazılı istisna olur. |
| Node SEA hâlâ "geliştiriliyor"; macOS imzası ve noter onayı | — | HUB-05 P0'da 5 hedef (mac arm64/x64, linux x64/arm64, win x64) imzalanıp 48 test dosyası **SEA ikilisine karşı** koşar. Başarısız olursa Node dosyası ile JS paketi yan yana durur. |
| Olay döngüsü kilitlenmesi (ölçülmüş: `deflateSync` 11,8 sn, karesel satır okuyucu) | H-B5 ≤ 20 ms | Kodda düzeltilir: sıkıştırma eşzamansız ya da worker'da, okuyucu doğrusal. Her PR'da H-B5 ölçülür. |
| İki dil ve iki tür kod | — | Tek şema (`schema/hub/`), JS ve Rust ondan üretilir. Yeni yerel ve yalıtılabilir işler baştan Rust yardımcısı olur (term, mcp). Durumu paylaşanlar ise port bitene kadar JS'te kalır. |
| Node güvenlik yamaları | — | Node LTS yamaları aylık sürüm hattına bağlanır; yeniden derleme otomatik yapılır. |
| "Sonra taşınır" hiç gelmeyebilir | — | Port, G4'ten sonraki bir P5 maddesidir ve kapısı vardır. Her modül için aynı v2 testleri, protokol düzeneğinde iki hub'a karşı da yeşil olmalıdır. Bir hafta gölge çalışma yapılır, sonra JS dosyası silinir. |

## Alfaya giden iş sırası (8 ajan, olası senaryo)

1. **1. hafta (P0).**
   - HUB-05: SEA derlemesi, imza, tek kopya kilidi.
   - 48 test dosyası CI'da SEA'ya karşı koşar.
   - HUB-06: şema hattı.
   - Ekransız Linux konteynerinde kurulum → servis → `hub status` iskeleti.
2. **2–3. hafta.**
   - HUB-14: oturumlar `extension.js`'ten `faustiand`'a taşınır.
   - `role:ui` eklenir.
   - Üç ölçülmüş performans hatası düzeltilir.
   - HUB-16/17: transkript ve sayfalama.
   - **Her PR'da 2.348 doğrulama yeşil kalır.**
3. **Aynı anda.**
   - Rust CLI (HUB-35/36), `faustian-mcp` (HUB-31) ve `faustian-term` (HUB-33) gerçek hub'a karşı yazılır.
4. **3–6. hafta.**
   - vscode'a bağlı kalan servis parçaları ayrılır: `remote/client` (652 satır), cihaz ve docker arayüz kancaları, onay pencereleri hub kartı olur.
   - Docker (`docker/`, 1.863 satır, zaten vscode'suz) yerleşik sayfaya ve `faustian docker`'a bağlanır.
   - Git/worktree ve limit kaydı şemadan yazılır.
5. **Her PR.** Ekransız uçtan uca hat üç işletim sisteminde koşar: kurulum → servis → hesap → ajan sohbeti → telefon eşleme → masaüstünden bağlanma. 179 eşitlik satırının CLI sütunu da denetlenir.
6. **G4'ten sonra (P5).** Rust'a geçiş şu sırayla: tel katmanı ve transkript (performans) → oturum durum makinesi → işler ve proje maddeleri → docker ve cihazlar → telefon şifrelemesi en son (`remote-vectors.json` test vektörleriyle). Bu ~500–650 ajan-saatlik iş artık kritik yolda değildir.

**Özet:** 23 bin satır vscode'suz kod, 0 bağımlılık ve bugün yeşil 2.348 doğrulama, tam çalışan alfaya en kısa yol. Bedeli ~39 MB indirme ve geçici iki dil.
