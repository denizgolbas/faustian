# S12 · Ölçüm düzeneği ve v2 temel ölçümü (7sveb0)

## Kısaca

- **Düzenek kuruldu ve çalışıyor.** `faustian --bench <senaryo>` altı senaryoyu koşuyor: start-cold, type-200, scroll-100k, open-1gb, chats-5, idle-cpu. Sahte ajanlarla çalışıyor, belleği ve CPU'yu dışarıdan, işletim sisteminin kendi sayacıyla okuyor. Sonucu `faustian-bench/1` biçiminde JSON'a yazıyor ve bütçeyle karşılaştırıyor. Hedef henüz GPUI penceresi değil, başsız bir yedek.
- **v2 sürücüsü yazıldı ve sekiz senaryonun hepsi v2'ye karşı koştu:** yukarıdaki altısı ile first-launch ve scroll-chat-5000. Ölçülmemiş dört bütçe (B6, B8, B10, B16) dahil.
- **Ama bugünkü v2 sayıları GEÇERSİZ.** Makine ağır yük altındaydı: takas ~22 / 23,5 GB, yük ~300. Ölçümler ayrıca bir derlemeyle çakıştı. Sayılar yalnız düzeneğin çalıştığını gösteriyor. Gerçek temel ölçüm, sahibin Mac'i sakinken elle bir kez alınacak.
- **Kural ihlali oldu.** v2'nin test kopyası ~6 sn en öne geldi. **Nedeni doğrulanmadı** (§4). Bundan sonra kopya hiç başlatılmadı. v2 sürücüsü şimdilik bir araç değil, belge: `FAUSTIAN_BENCH_FOCUS_TESTED=1` olmadan çalışmayı reddediyor.
- **Ölçüm küçük kalıyor (sahip kararı, 24.12.2026).** Ayrı ölçüm makinesi ve gece ölçüm hattı yok. Ölçümler sahibin Mac'inde, makine sakinken elle koşuyor. Windows ve Linux yalnız ücretsiz CI'da, elle başlatılan duman koşusuyla deneniyor.

## 1. Ne kuruldu

| Parça | Yer | Not |
|---|---|---|
| `faustian --bench` | `crates/faustian-bench/src/bin/faustian.rs` | `--bench-out`, `--runs`, `--quick`, `--data-dir`; çıkış kodu 0/1/2 |
| Senaryolar | `src/scenarios.rs` | aynı adlar ve ölçü kimlikleri v2 sürücüsünde de var |
| `Target` | `src/target.rs` | ürün penceresi bunu uygulayacak: giriş zamanı işletim sisteminin olayından (`NSEvent.timestamp`, `GetMessageTime`, Wayland), çizim zamanı birleştiriciden (`CAMetalDrawable` presented, DXGI, `wp_presentation`). Şimdilik `Headless`. |
| Dışarıdan ölçüm | `src/sample.rs`, `fbench-probe` | macOS `phys_footprint`, CPU ve uyanma (`proc_pid_rusage`), süreç başlangıcı (`proc_pidinfo`); Linux PSS (`smaps_rollup`) ve bağlam geçişleri; Windows private bytes (**hiç derlenmedi, hiç koşmadı**; ilk derlemesi ücretsiz CI duman koşusu olacak) |
| 1 GB günlük görüntüleyici çekirdeği | `src/viewer.rs` | `pread`, seyrek satır dizini (her 1024 satırda bir konum), blok blok arama; mmap yok |
| Sahte ajan | `testing/stub-agent/stub-agent.js` | T-0.5 sahte ajanı (v2 sahte ajanının aynısı); plan/00 C14: önce Node |
| v2 sürücüsü | `bench/v2/bench.mjs`, `guard.mjs`, `prepare.sh`, `cdp.mjs` | CDP; aynı JSON biçimi; ayrı süreçte öne gelme gözcüsü; şimdilik çalışmayı reddediyor (§4) |
| CI | `.github/workflows/bench-smoke.yml` | ücretsiz barındırılan makinelerde (macOS, Linux, Windows) duman koşusu; yalnız elle (`workflow_dispatch`) |
| Belge | `bench/README.md` | çalıştırma, sonuç biçimi, ölçüm yöntemi, güvenlik, bilinen kusurlar |

Denetimler (macOS, yerel): `cargo fmt --check`, `cargo clippy -p faustian-bench --all-targets -D warnings` ve 11 test geçti. Windows ve Linux kod yolları hiç derlenmedi: çapraz `clippy` yük yüzünden yarıda kesildi. GitHub Actions faturalama yüzünden kapalı, CI'da kırmızı görünmesi kod hatası değil.

## 2. Başsız düzenek sonuçları (`v3-headless`, geçersiz yük altında)

Bunlar ürün ölçümü değil. Pencere ve GPU yok, bu yüzden hiçbir kapı denetlenmiyor (`pass` yok). Bu artık open-1gb için de geçerli: ilk sürümde open-1gb B9–B11'i "geçti" gösteriyordu, düzeltildi.

Eski sonuç dosyaları silindi: eski derlemeden kalmışlardı, `pass: true` taşıyor ve bir mutlak yol içeriyorlardı. Bunun yerine bir birim testi (`scenarios::tests::headless_results_claim_no_pass`) başsız sonuçların kapı iddia etmediğini ve yol taşımadığını denetliyor.

Silinen dosyaların gösterdiği değerler, bilgi için ve geçersiz:
- open-1gb (1 GiB, 9,6 M satır, önbellek sıcak): ilk ekran 0,7 ms; son ekran 0,1 ms; bütün dosyada arama 645 ms; satır dizini 1,6 sn ve 73 KB.
- Ek bellek o sürümde "0" çıkmıştı, çünkü tamponlar serbest kaldıktan sonra okunuyordu. Artık görüntüleme sırasındaki tepe değer ölçülüyor, ama yeniden ölçülmedi.
- chats-5: 5 Node sahte ajan toplam ~62 MB.

## 3. v2 temel ölçümü: GEÇERSİZ (yük altında)

Ölçüm koşulları:
- Faustian 2.0.0-beta.21'in gizli kopyası; sahibin Mac'i (Apple M5, 32 GB).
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
- **Bütün satırlar geçersiz.** Çoğu 23 Aralık sayılarının 1,5–3 katı. Ajan arayüzü satırı ~7 katı (9,1 sn / 1,3 sn). Aradaki fark büyük ölçüde makinenin yükü.
- **Kareler.** Kopyanın penceresi hiç öne gelmediği için macOS kareleri ~75 Hz'de (13,3 ms) veriyor. 120 Hz'e göre "düşen kare" anlamsız olurdu. Düşen kare görülen hıza göre sayıldı, kare işi ayrıca ölçüldü. Gerçek 120 Hz B7/B8 için öndeki pencere gerekir; bu, "öne gelmesin" kuralıyla çelişiyor, bu yüzden B7/B8 kare işi ve görülen hıza göre düşen kareyle izleniyor.
- **B14/B15 sahte ajanla.** Gerçek `claude` CLI ve bağdaştırıcı yok. Ayrıca `STUB_AGENT_MCP=1` ile sahte ajanın `faustian-mcp` başlatıp başlatmadığı (B14'ün bir parçası) bu koşuda doğrulanmadı.
- **Üç senaryonun şimdiki yolu hiç koşmadı.** type-200'ün sohbet kısmı ve scroll-chat-5000 `faustian reveal` ile, open-1gb `cli.js --reuse-window` ile ölçüldü. Sürücü artık bunların yerine satır tıklaması ve Quick Open kullanıyor; bu yollar hiç çalıştırılmadı.

Dosyalar: `results/v2-*.json`. Her dosyanın ilk notu "INVALID (under load)".

## 4. Olay: test kopyası öne geldi

Başka bir ajan, `/private/tmp/s12/v2/Faustian.app` kopyasının ~6 sn en öndeki uygulama olduğunu gördü. Kopyada `LSUIElement=true` vardı, ad hoc imzalıydı ve `open -g -j -n` ile başlatılmıştı. Kendi kontrollerimde öndeki uygulama hep başka bir uygulamaydı, ama bu kanıt sayılmaz.

**Neden: DOĞRULANMADI.** v2 kaynağında paneller `preserveFocus: false` ile öne çıkarılıyor:
- kabuk açılırken (`extension/shell/window.js:254`);
- her alan geçişinde (`window.js:357`, `setArea('ajanlar')` → `panel.reveal(viewColumn, false)`).

Bu satırlara birçok yol varıyor: `faustian reveal`, `faustian start`, kabukta bir sohbet satırına tıklamak (`{op:'show'}` → `show(host, true)`). `cli.js --reuse-window` ile dosya açmak da pencereyi odaklıyor. macOS, uygulama kendisi isterse LSUIElement uygulamasını da öne getirebiliyor.

Sürücü `reveal`'i ve CLI'dan dosya açmayı bıraktı. Ama `faustian start` (openChat, fiveChats) ve satır tıklaması hâlâ aynı satıra varıyor. Ya neden o `reveal`'dir ve senaryoların çoğu kopyayı yine öne getirebilir, ya da neden başka bir şeydir. İkisi de dışlanmadı.

Yapılanlar (yalnız düzenleme; hiçbir şey başlatılmadı):
- **Sürücü çalışmayı reddediyor.** `FAUSTIAN_BENCH_FOCUS_TESTED=1` yoksa çıkış kodu 4 ile çıkıyor. Bu değişken yalnız sahip makinenin başındayken yapılan yalıtılmış bir odak testinden sonra verilebilir (`bench/README.md`). O zamana kadar v2 sürücüsü bir araç değil, belge.
- **Gözcü ayrı süreçte** (`guard.mjs`). Sürücü `execFileSync` ile beklerken de (cli start, 20 sn boşta ölçümü, büyük dosyada `wc`) izliyor. Kopya öne gelirse ya da sürücü ölürse kopyayı öldürüyor.
- **Sinyal işleyicileri.** SIGINT, SIGTERM ve SIGHUP gelince kopya ve gözcü öldürülüyor.
- **`V2_APP` denetimi.** Yalnız `prepare.sh`'in yaptığı kopya kabul ediliyor: paket kimliği `dev.faustian.s12bench`, `LSUIElement` açık, /Applications altında değil. Öldürme kalıbı da yalnız o kopyanın `Contents/` yolu.
- `-ApplePersistenceIgnoreState YES`, `window.dialogStyle: custom`, `--disable-crash-reporter` ve `window.restoreWindows: none` eklendi.
- **Gerçek ~/Library'de kalıntı.** `~/Library/Preferences/dev.faustian.s12bench.plist` var. `prepare.sh` ve sürücünün kapanışı, bu paket kimliğine ait kalıntıları siliyor; yalnız bu adları.
- Önceden yapılmıştı: kopya `env -i` ile temiz ortamda başlıyor. Bu ajanın kabuğu `ELECTRON_RUN_AS_NODE` ve `VSCODE_IPC_HOOK` taşıyor; temiz ortam olmadan kopya gerçek uygulamayla konuşabilirdi.

## 4a. Bilinen kusurlar (şimdilik düzeltilmedi)

- v2 open-1gb: ilk ekran süresine Quick Open'ın beklemesi ve Enter'dan önceki sabit `sleep(500)` giriyor.
- Boşta ve bellek ölçümleri (B13, B14, B16) arka plan kısıtlaması kapalıyken alınıyor (`--disable-renderer-backgrounding`, `--disable-background-timer-throttling`). v2'nin boşta CPU'su ve uyanmaları olduğundan yüksek çıkabilir.
- JS ve Rust bütçe tabloları farklı. JS'te `B7:frame_ms` 8,33 var ve `frame_work_ms` denetleniyor; Rust'ta `frame_cpu_ms` 4,0.

## 5. Ölçüm nerede koşuyor

Sahip kararı (24.12.2026, plan/13): ayrı ölçüm makinesi yok, ölçüm küçük kalıyor.
- **Gerçek sayılar:** sahibin Mac'inde, makine sakinken (ağır derleme yok, takas dolu değil) elle koşuluyor. `faustian --bench all` ve `node bench/v2/bench.mjs all` çalıştırılıyor, JSON dosyaları `spikes/<iş>/results` altına konuyor.
- **Windows ve Linux:** yalnız ücretsiz GitHub barındırılan makinelerinde, `bench-smoke.yml` elle başlatılarak. Bu koşu senaryoların orada çalıştığını gösterir, zaman ölçüsü değildir.
- Gece ölçüm hattı ve kendi CI makinesi tanımı kaldırıldı.

## 6. Kalan iş

1. **Önce yalıtılmış odak testi, sahip makinenin başındayken** (`bench/README.md`). Sonra, sahibin Mac'i sakinken bir kez v2 temel ölçümü (T-0.6): `bench/v2/prepare.sh`, ardından `FAUSTIAN_BENCH_FOCUS_TESTED=1 node bench/v2/bench.mjs all`.
2. GPUI penceresinin `Target`'ı uygulaması, OS zaman damgalarıyla (j42x8a yazma gecikmesi sondası ve S1 ile birlikte).
3. v3 tarafında first-launch, start-restore, scroll-chat-5000 ve open-50mb; UI iş parçacığı gözcüsü (B17).
4. Windows/Linux kod yollarının ücretsiz CI duman koşusunda derlenip koşması (Actions açılınca).

## Kabul maddeleri

- [x] start-cold, type-200, scroll-100k, open-1gb, chats-5, idle-cpu senaryoları çalışıyor. v3 düzeneğinde başsız hedefle çalışıyor; ürün penceresi henüz yok. v2 tarafında type-200'ün sohbet kısmı ve open-1gb'nin şimdiki yolları hiç çalışmadı, ve v2 sürücüsü odak testi yapılana kadar çalışmayı reddediyor.
- [ ] ~~v2 temel sayıları referans makinelerde aynı senaryolarla ölçüldü~~: sahip kararı 2026-12-24: referans makine alınmayacak.
- [ ] ~~Üç referans makine yalnız main ve etiketler için CI makinesi olarak bağlı~~: sahip kararı 2026-12-24: referans makine alınmayacak.
- [ ] T-0.6: B6, B8, B10 ve B16 dahil bütün B bütçelerinin v2 temel ölçümü alındı. Hepsi ölçüldü ama geçersiz; sahibin Mac'i sakinken bir kez yeniden alınacak.
