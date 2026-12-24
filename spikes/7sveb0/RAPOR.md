# S12 · Ölçüm düzeneği, v2 temel ölçümü ve referans makineler (7sveb0)

## Kısaca

- **Düzenek kuruldu ve çalışıyor.** `faustian --bench <senaryo>` altı senaryoyu koşuyor: start-cold, type-200, scroll-100k, open-1gb, chats-5, idle-cpu. Sahte ajanlarla çalışıyor, belleği ve CPU'yu dışarıdan, işletim sisteminin kendi sayacıyla okuyor. Sonucu `faustian-bench/1` biçiminde JSON'a yazıyor ve bütçeyle karşılaştırıyor. Hedef henüz GPUI penceresi değil, başsız bir yedek.
- **v2 sürücüsü yazıldı ve sekiz senaryonun hepsi v2'ye karşı koştu:** yukarıdaki altısı ile first-launch ve scroll-chat-5000. Ölçülmemiş dört bütçe (B6, B8, B10, B16) dahil.
- **Ama bugünkü v2 sayıları GEÇERSİZ.** Makine ağır yük altındaydı: takas ~22 / 23,5 GB, yük ~300. Ölçümler ayrıca bir derlemeyle çakıştı. Sayılar yalnız düzeneğin çalıştığını gösteriyor. Gerçek temel ölçüm sakin bir makinede, mümkünse referans makinede alınmalı.
- **Kural ihlali oldu.** v2'nin test kopyası ~6 sn en öne geldi. Nedeni ve düzeltmesi aşağıda (§4). Bundan sonra kopya hiç başlatılmadı.
- **Referans makineler bağlı değil.** Donanım yok. CI tanımı (`bench-nightly.yml`, yalnız main ve etiketler için) ve kurulum adımları hazır. Makineleri sahibin alıp bağlaması gerekiyor.

## 1. Ne kuruldu

| Parça | Yer | Not |
|---|---|---|
| `faustian --bench` | `crates/faustian-bench/src/bin/faustian.rs` | `--bench-out`, `--runs`, `--quick`, `--data-dir`; çıkış kodu 0/1/2 |
| Senaryolar | `src/scenarios.rs` | aynı adlar ve ölçü kimlikleri v2 sürücüsünde de var |
| `Target` | `src/target.rs` | ürün penceresi bunu uygulayacak: giriş zamanı işletim sisteminin olayından (`NSEvent.timestamp`, `GetMessageTime`, Wayland), çizim zamanı birleştiriciden (`CAMetalDrawable` presented, DXGI, `wp_presentation`). Şimdilik `Headless`. |
| Dışarıdan ölçüm | `src/sample.rs`, `fbench-probe` | macOS `phys_footprint`, CPU ve uyanma (`proc_pid_rusage`), süreç başlangıcı (`proc_pidinfo`); Linux PSS (`smaps_rollup`) ve bağlam geçişleri; Windows private bytes (derleniyor, R-win'de koşmadı) |
| 1 GB günlük görüntüleyici çekirdeği | `src/viewer.rs` | `pread`, seyrek satır dizini (her 1024 satırda bir konum), blok blok arama; mmap yok |
| Sahte ajan | `bench/stub-agent/stub-agent.js` | v2 `extension/test/stub-agent.js` (MIT); plan/00 C14'e göre önce Node |
| v2 sürücüsü | `bench/v2/bench.mjs`, `prepare.sh`, `cdp.mjs` | CDP; aynı JSON biçimi |
| CI | `.github/workflows/bench-smoke.yml`, `bench-nightly.yml` | T1 duman (barındırılan makineler); T2 gece (kendi makinelerimiz, yalnız main ve etiketler) |
| Belge | `bench/README.md` | çalıştırma, sonuç biçimi, ölçüm yöntemi, güvenlik, makine kurulumu |

Denetimler (macOS, yerel): `cargo fmt --check`, `cargo clippy --all-targets -D warnings` ve 10 test geçti. Windows ve Linux için çapraz `clippy` yük yüzünden yarıda bırakıldı; o kod yolları derlenmiş olarak doğrulanmadı. GitHub Actions faturalama yüzünden kapalı, CI'da kırmızı görünmesi kod hatası değil.

## 2. Başsız düzenek sonuçları (`v3-headless`, geçersiz yük altında)

Bunlar ürün ölçümü değil. Pencere ve GPU yok, bu yüzden hiçbir kapı denetlenmiyor (`pass` yok).

- open-1gb (1 GiB, 9,6 M satır, önbellek sıcak): ilk ekran 0,7 ms; son ekran 0,1 ms; bütün dosyada arama 645 ms; tam satır dizini 1,6 sn ve 73 KB; ek bellek ~0. B9, B10 ve B11 için doğru yaklaşım bu, plan/09 §2.3'teki ölçümle uyumlu.
- chats-5: 5 Node sahte ajanın ayak izi toplam ~62 MB (sahte ajan başına ~12 MB).
- start-cold, type-200, scroll-100k: yalnız düzeneğin kendi CPU tabanı (mikrosaniyeler).

Dosyalar: `results/v3-headless-*.json`.

## 3. v2 temel ölçümü: GEÇERSİZ (yük altında)

Ölçüm koşulları:
- Faustian 2.0.0-beta.21'in gizli kopyası; Apple M5, 32 GB. Referans makine değil, sahibin kendi çalışma makinesi.
- Takas dolu, yük ~300. start-cold ve type-200'ün ilk koşusu bir derlemeyle çakıştı. Aşağıdaki değerler ikinci koşudan, ama makine yine yüklüydü.

| # | Ölçü | v2 p50 / p95 | n | 23 Aralık (plan/09 §2.1) |
|---|---|---|---|---|
| B1 | süreç başlangıcı → workbench | 1646 / 2482 ms | 5 | 791 ms |
| B1/B2 | süreç başlangıcı → Faustian kabuğu yazılı çizildi | 9112 / 12985 ms | 5 | 1294 ms (durum çubuğu) |
| B3 | ilk açılış (boş profil) → workbench | 2612 / 2764 ms | 3 | 1203 ms |
| B4b | yazma, küçük dosya, tuş → sonraki kare | 10,6 / 19,1 ms | 200 | 8,1 / 12,0 |
| B5b | yazma, 100k satır | 12,8 / 20,5 ms | 200 | 10,5 / 15,0 |
| **B6** | **sohbet kutusunda yazma** | **3,5 / 5,1 ms** | 200 | ölçülmemişti |
| B7 | 100k satırda kaydırma: kare işi; düşen kare | 7,0 / 11,0 ms; 14 | 2031 kare | 117 fps |
| **B8** | **5.000 öğelik sohbette kaydırma: kare işi; düşen kare** | **0,2 / 0,5 ms; 3** | 2283 kare | ölçülmemişti |
| | 5.000 öğelik sohbetin açılması | 11,9 sn | 1 | |
| B9 | 1 GB günlük → ilk satır | 14,6 / 17,7 sn | 3 | 7,8 sn |
| **B10** | **1 GB: son satıra atlama / bütün dosyada arama** | **874 / 1120 ms; 3,6 / 3,7 sn** | 3 | ölçülmemişti |
| B11 | 1 GB: eklenen bellek | +1168 / +1207 MB | 3 | +1,5 GB |
| B13 | boşta bellek (ağaç, footprint) | 908 MB (ilk koşuda 644) | 1 | 642 MB |
| B14 | 5 sohbet, editörün payı | 702 MB | 1 | ~1,4 GB (gerçek ajanlarla) |
| B15 | 5 sohbet, bütün ağaç | 829 MB | 1 | ~3,5 GB (gerçek Claude ile) |
| **B16** | **5 boşta sohbet, pencere arkada: CPU / uyanma** | **%2,4 / 38 sn⁻¹** | 20 sn | ölçülmemişti |

Okurken dikkat:
- **Bütün satırlar geçersiz.** 23 Aralık sayılarının 1,5–5 katı; aradaki fark büyük ölçüde makinenin yükü.
- **Kareler.** Kopyanın penceresi hiç öne gelmediği için macOS kareleri ~75 Hz'de (13,3 ms) veriyor. 120 Hz'e göre "düşen kare" anlamsız olurdu. Düşen kare görülen hıza göre sayıldı, kare işi ayrıca ölçüldü. Gerçek 120 Hz B7/B8 için öndeki pencere ya da T3 (kamera) gerekiyor. Bu, sahibin "öne gelmesin" kuralıyla çelişiyor; referans makinede o makinenin kendi kuralı olur.
- **B14/B15 sahte ajanla.** Gerçek `claude` CLI ve bağdaştırıcı yok. Ayrıca `STUB_AGENT_MCP=1` ile sahte ajanın `faustian-mcp` başlatıp başlatmadığı (B14'ün bir parçası) bu koşuda doğrulanmadı.
- **İki senaryo artık farklı yoldan.** type-200'ün sohbet kısmı ve scroll-chat-5000 `faustian reveal` ile, open-1gb `cli.js --reuse-window` ile ölçüldü. Bunlar öne gelmenin nedeni (§4). Sürücü artık başka yol kullanıyor ve yeni yol henüz denenmedi.

Dosyalar: `results/v2-*.json`. Her dosyanın ilk notu "INVALID (under load)".

## 4. Olay: test kopyası öne geldi

Başka bir ajan, `/private/tmp/s12/v2/Faustian.app` kopyasının ~6 sn en öndeki uygulama olduğunu gördü. Kopyada `LSUIElement=true` vardı, ad hoc imzalıydı ve `open -g -j -n` ile başlatılmıştı. Kendi kontrollerimde öndeki uygulama hep başka bir uygulamaydı, ama bu kanıt sayılmaz.

Neden (v2 kaynağından):
- `faustian reveal`, `panel.reveal(column, preserveFocus=false)` çağırıyor (`extension.js` `shellOpenChat`).
- `cli.js --reuse-window` ile dosya açmak VS Code'a penceresini odaklatıyor.
- macOS, uygulama kendisi isteyince LSUIElement uygulamasını da öne getiriyor.

Düzeltme (`bench/v2/bench.mjs`):
- `reveal` kaldırıldı. Sohbet, kabuğun DOM'unda satırına `click()` ile açılıyor.
- 1 GB günlük CDP ile yazılan Quick Open'dan (Cmd+P) açılıyor.
- Her 100 ms'de `lsappinfo front` denetleniyor. Kopya öne gelirse anında öldürülüyor ve koşu çıkış kodu 3 ile duruyor.
- `--disable-crash-reporter`, `window.restoreWindows: none` ve çalışma alanı güveni kapalı eklendi.
- İlk koşulardaki bir başka tehlike de giderildi: bu ajanın kabuğu Faustian'ın `ELECTRON_RUN_AS_NODE` ve `VSCODE_IPC_HOOK` değişkenlerini taşıyor. Kopya artık `env -i` ile temiz ortamda başlıyor, gerçek uygulamayla konuşamıyor.

Yeni yollar olaydan sonra denenmedi; koordinatör başlatmayı durdurdu.

## 5. Referans makineler

Bağlı değil, bağlanamazdı: R-mac (M1, 8 GB), R-win ve R-linux donanımı yok. Hazır olanlar:
- `bench-nightly.yml`: `runs-on: [self-hosted, r-mac | r-win | r-linux]`; tetikleyiciler yalnız gece zamanlaması, elle başlatma ve `v*` etiketleri; ek olarak `if: main || tags`. Fork PR'ları bu makinelere hiç ulaşamaz.
- `bench/README.md` "Reference machines": donanım, ayrı kullanıcı, uyku/indeksleme/güncelleme kapalı, Rust + Node + (R-mac) v2 kurulumu, runner etiketi, dış katkıcı onayı.
- 7 günlük kayan ortalama ve +%10 denetimi henüz yok. Birkaç gecelik geçmiş birikince yazılmalı.

Sahibe sorular:
- Donanım alınacak mı (plan/09 §7 soru 2, ~2.000–3.000 USD)? Ücret yalnız donanım; plan/13'teki "yalnız ücretsiz" kuralı ses ve bağlantı içindi, yine de onay gerekli.
- Bu arada bir R-mac yedeği olarak ikinci, boş bir Mac kullanılabilir mi?

## 6. Kalan iş

1. **Sakin makinede v2 temel ölçümü:** `bench/v2/prepare.sh`, sonra `node bench/v2/bench.mjs all`. Yeni sohbet açma ve Quick Open yolları önce ayrı ayrı denenmeli, gözcü açıkken.
2. **Referans makinelerin alınıp runner olarak bağlanması**, sonra aynı ölçüm üç makinede.
3. GPUI penceresinin `Target`'ı uygulaması, OS zaman damgalarıyla (j42x8a yazma gecikmesi sondası ve S1 ile birlikte).
4. v3 tarafında first-launch, start-restore, scroll-chat-5000 ve open-50mb; T2'de 7 günlük kayan karşılaştırma; UI iş parçacığı gözcüsü (B17).
5. Windows/Linux kod yollarının kendi makinelerinde derlenip koşması.

## Kabul maddeleri

- [x] start-cold, type-200, scroll-100k, open-1gb, chats-5, idle-cpu senaryoları çalışıyor. Düzenek tarafında başsız hedefle çalışıyor, v2 tarafında da. Ürün penceresi henüz yok.
- [ ] v2 temel sayıları referans makinelerde aynı senaryolarla ölçüldü. Referans makine yok; bugünkü M5 sayıları yük altında, geçersiz.
- [ ] Üç referans makine yalnız main ve etiketler için CI makinesi olarak bağlı. Tanım hazır, donanım yok.
- [ ] T-0.6: B6, B8, B10 ve B16 dahil bütün B bütçelerinin v2 temel ölçümü alındı. Hepsi ölçüldü ama geçersiz; yeniden alınmalı.
