# S17 · iroh ile `faustian-net` ve Expo modülü — Rapor

*Madde q2xhk8 (BAG-20). 24 Aralık 2026. Ölçümler gerçek ağlarda, n0'ın ücretsiz açık röleleriyle yapıldı. Ham veri: `data/run1`, `data/run2`. Tablolar `analyze.py` ile üretildi.*

## Beş satırda

1. **Yanıt (G0'a ek): iroh için geç, iki şartla.** Doğrudan yol bulunabilen her çiftte iroh 0,1–0,7 sn içinde rölelerden doğrudan yola geçti, veri hiç kaybolmadı. Şartlar: (a) yol boşta kalma süresi kısaltılmalı (varsayılan 15 sn çok uzun), (b) iOS'ta iroh'un `fast-apple-datapath` özelliği kapalı derlenmeli{{IOS_SHORT}}.
2. **Doğrudan yol oranı:** 28 ağ çiftinin 28'i bağlandı; **21'inde (%75) doğrudan yol** bulundu. Doğrudan yol bulunamayan 7 çiftin hepsinde bir uç, "zor NAT" arkasındaki Docker Desktop kabıydı. O çiftler rölede kaldı ama kopmadı. İkinci turda 15 bulut çiftinin 15'i yine doğrudana geçti.
3. **Geçiş boşluğu:** Doğrudan yol sessizce ölünce (UDP kesildi) akış, varsayılan ayarla **~15 sn** durdu (4/4 deneme). Yol boşta kalma süresi 1,5 sn yapılınca boşluk **1,7–1,8 sn**'ye indi (3/3). Arayüz ve ağ değişiminde (Wi-Fi → hücresel benzeri) röle yolunda boşluk **0,95–1,1 sn** (3/3), yüklü Mac'teki Docker'da 2,2–2,3 sn oldu. B39'un 300 ms hedefine bu haliyle **ulaşılmıyor**.
4. **Electron'suz çalışıyor:** Ölçümlerin hepsi tek başına çalışan Rust ikili dosyasıyla yapıldı (Linux x64/arm64, Windows, macOS). Aynı kütüphane C ABI ile iOS simülatöründe Swift'ten{{IOS_LINE}}; Android için JNI girişli `.so` {{ANDROID_LINE}}.
5. **Maliyet 0 $:** Yalnız n0'ın açık röleleri (`use1-1`, `usw1-1.relay.n0.iroh.link`) ve n0 DNS'i kullanıldı. Ölçüm düğümleri GitHub Actions'ın ücretsiz dakikalarından.

## 1. Ne kuruldu

| Parça | Yer | Ne yapar |
|---|---|---|
| `faustian-net` crate | `crates/faustian-net` | iroh 1.7 uç noktası; `EndpointId` ile arama; 10 ms'de bir 16 baytlık tik gönderip yankısını ölçen deneme; yol seçimi olayları (`PathEvent::Selected`); boşluk ve RTT özeti (`stats.rs`, birim testli); `--at SÜRE=KOMUT` ile akış ortasında komut (UDP kesme, arayüz değiştirme); `--path-idle-ms` ile yol boşta kalma süresi |
| CLI | `faustian-net id / listen / dial` | Her arama tek satır JSON rapor basar |
| C ABI | `src/ffi.rs`, `include/fnet.h` | `fnet_probe_dial(id, secs, relay_only)` → JSON; `fnet_string_free` |
| Android JNI | `src/android.rs` | `FaustianNetModule.nativeProbeDial` |
| Expo modülü | `spikes/q2xhk8/expo-faustian-net` | Swift (`FaustianNetModule`, `FaustianNetCore`) + Kotlin modülü, podspec, `build-native.sh ios|android` (xcframework / jniLibs) |
| iOS koşum aracı | `spikes/q2xhk8/ios-harness` | Expo modülünün Swift sarmalayıcısını, kendi oluşturup sildiği başsız simülatörde `simctl spawn` ile çalıştırır |
| Ölçüm düzeni | `.github/workflows/s17-iroh-probe.yml`, `probe-node.sh`, `netns.sh`, `local-nodes.sh`, `analyze.py` | Aşağıda |

Kimlik anahtarları denemeye özel ve atılabilir: `SHA-256(tohum)`'dan türetilir, böylece CI işleri birbirinin `EndpointId`'sini önceden bilir. Gerçek kullanımda böyle anahtar olmaz.

## 2. Nasıl ölçüldü

**Düğümler (her biri ayrı ağ ve NAT):**

| Düğüm | Nerede | Ağ |
|---|---|---|
| u1, u2, u3 | GitHub Actions Ubuntu 24.04 / 22.04 (x64) | Azure bulut NAT'ı |
| arm | GitHub Actions Ubuntu 24.04 arm64 | Azure, başka bölge (batı röleyi seçti) |
| w1, w2 | GitHub Actions Windows 2025 / 2022 | Azure, Windows güvenlik duvarı açık |
| mac | Sahibin Mac'i | Ev/ofis internet NAT'ı (Türkiye) |
| dock | Aynı Mac'te Docker Desktop kabı | Mac NAT'ının arkasında ikinci, kullanıcı alanı NAT'ı; "zor NAT" (hedefe göre değişen eşleme) |

**Yöntem:**
- Her düğüm kendi tohumundan bir dinleyici açar. Sonra öteki her düğümü bir kez arar (örgü). Arama 12 sn boyunca 10 ms'de bir tik gönderir. Dinleyici her tiki geri yollar.
- Kayıt edilenler: bağlanma süresi, ilk yol, doğrudana geçiş anı, her yankının hangi yoldan geldiği, iki yankı arası sessizlik (boşluk) ve RTT.
- **Geçiş denemeleri (40 sn akış):**
  - `handover-udp-cut`: 10. sn'de arayan Linux'ta UDP tamamen kesilir (iptables), 25. sn'de açılır. Doğrudan yolun sessizce ölmesini taklit eder (Wi-Fi bağlı görünür ama trafik geçmez).
  - `handover-netns`: Arayan, iki çıkışlı bir ağ ad alanında çalışır. 10. sn'de "Wi-Fi" arayüzü kapanır ve yol "hücresel" çıkışa döner, 25. sn'de geri gelir. İki çıkış farklı NAT portlarıyla çıkar. Bu, Wi-Fi → hücresel geçişine en yakın deneme.
  - `handover-net-swap`: Docker kabının ağı akış ortasında değiştirilir (yeni arayüz, yeni adres).
- **1. tur (4d1f0e8e):** 8 düğüm, iroh varsayılanları. Yerel düğümler CI'dan ~9 dk geç başladı, bu yüzden bulut → yerel aramaların çoğu eşi bulamadı. Bunlar aşağıda sayılmadı. Yerel → bulut yönü ölçüldü.
- **2. tur (3eee088e):** 6 bulut düğümü, her düğümde yol boşta kalma süresi 1,5 sn (`--path-idle-ms 1500`). Yerel düğümler bu tura yetişmedi.
- **3. tur yapılamadı.** Yerel düğümleri ayarlı (1,5 sn) olarak bulutla tekrar ölçecekti. GitHub Actions işleri başlatmadı: "recent account payments have failed or your spending limit needs to be increased". Ücretsiz dakikalar bitmiş görünüyor, ücretli bir şey açılmadı.

## 3. Sonuçlar

### 3.1 Doğrudan yol oranı

| | 1. tur (varsayılan) | 2. tur (1,5 sn) |
|---|---|---|
| Ölçülen ağ çifti | 28 | 15 |
| Bağlanan çift | 28 (%100) | 15 (%100) |
| Doğrudan yol bulunan çift | **21 (%75)** | **15 (%100)** |
| Yönlü arama / doğrudana geçen | 44 / 36 | 30 / 30 |
| Bağlanma süresi p50 / p95 | 356 / 909 ms | 399 / 467 ms |
| Doğrudana geçiş p50 / p95 (bağlandıktan sonra) | 136 / 544 ms | 143 / 188 ms |

- Bütün bağlantılar **önce röleden** başladı, sonra delik açmayla doğrudana geçti. Kullanıcı ilk mesajı röle üstünden, yaklaşık 0,4 sn'de gönderebilir.
- **Doğrudan yol bulunamayan 7 çiftin hepsi `dock`'tu.** Docker Desktop'ın NAT'ı hedefe göre değişen eşleme yapıyor ("zor NAT"). iroh bu çiftlerde rölede kaldı. Bağlantı kopmadı ama RTT 200–465 ms'ydi.
- Mac (ev NAT'ı) ↔ bulut: 5/5 çift doğrudan, geçiş 485–734 ms, RTT p50 doğrudan 157–217 ms, rölede 197–311 ms. Mac'in uzaklığı (Türkiye → ABD Azure) RTT'nin çoğunu açıklıyor.
- Bulut ↔ bulut RTT p50 (aynı aramada her iki yol ölçüldüyse): doğrudan 24 ms, röle 58 ms (ortanca). Röle ortalama +32 ms ekledi.
- `use1`/`usw1` röleleri seçildi. Mac'in Avrupa rölesi (`euc1`) yerine ABD doğuyu seçmesi ilginç. Röle gecikmelerini BAG-22'de kaydetmek gerekir.

### 3.2 Geçiş boşluğu

| Deneme | Ayar | Örnek | Boşluk (en uzun sessizlik) | Kayıp tik |
|---|---|---|---|---|
| UDP kesildi (doğrudan yol sessizce öldü) | iroh varsayılanı (yol boşta 15 sn) | 4 | **15,2 / 15,3 / 15,3 / 15,9 sn** | 0 |
| UDP kesildi | yol boşta 1,5 sn | 3 | **1,67 / 1,76 / 1,81 sn** | 0 |
| Arayüz kapandı, yol hücresele döndü (netns, röle yolunda) | yol boşta 1,5 sn | 3 | **0,95 / 1,00 / 1,08 sn** | 0 |
| Docker ağ değişimi (röle yolunda, Mac çok yüklü) | varsayılan | 2 | 2,16 / 2,32 sn | 0 |

- **Veri hiç kaybolmadı.** Bütün denemelerde gönderilen ve dönen tik sayısı eşit (QUIC akışı yeniden gönderir). Boşluk "gecikme"dir, "kayıp" değil. Oturum katmanı (HUB-19, `resume`) yine gerekir, çünkü iOS askıya almayı hiçbir taşıma aşamaz.
- **15 sn'nin nedeni:** iroh 1.7'de yol boşta kalma süresi varsayılan ve azami 15 sn (`PATH_MAX_IDLE_TIMEOUT`). Ölü doğrudan yol 15 sn dolmadan bırakılmıyor, o sürede trafik o yoldan gidip kayboluyor. `QuicTransportConfig::default_path_max_idle_timeout(1,5 sn)` ve yol keepalive'ı (0,5 sn) bunu 1,7–1,8 sn'ye indirdi.
- **Bedeli:** Kısa süreyle ölü yol çabuk bırakılıyor. Ama UDP geri gelince doğrudana dönüş de yavaşladı. Varsayılanda 4 denemenin 3'ünde UDP açıldıktan 0,4–0,9 sn sonra dönüyordu (yol henüz bırakılmamıştı). 1,5 sn ayarında 3 denemenin birinde 10 sn sonra döndü, ikisinde 15 sn içinde hiç dönmedi (rölede sürdü). Ayrıca her yolda 0,5 sn'de bir keepalive gider (telefonda pil). Ayar BAG-22'de 1,5–3 sn arasında ve pil ölçümüyle seçilmeli.
- **netns denemesinde doğrudan yol yoktu.** İki katlı NAT (Azure + rastgele port) zor NAT gibi davrandı ve arayan rölede kaldı. Yani 0,95–1,08 sn, *röle yolunun* arayüz değişiminden sonra yeniden kurulma süresi. Doğrudan yolda arayüz değişimi ayrıca ölçülmedi (aşağıda "Kalanlar").
- **B39 (≤ 300 ms) ve B40 (≤ 300 ms) bu haliyle tutmuyor.** En iyi ölçülen boşluk ~1 sn. Hedefe yaklaşmanın yolları (BAG-22 için):
  1. Telefonda işletim sisteminin ağ değişikliği bildirimi (`NWPathMonitor` / `ConnectivityManager`) gelince eski yolu beklemeden hemen yol taraması tetiklemek ("make-before-break").
  2. Yol boşta kalma süresini 1–1,5 sn'ye indirmek, keepalive'ı ağ değişince sıklaştırmak.
  3. Ses gibi gecikmeye duyarlı akışlarda kısa bir süre röle ve doğrudan yoldan **çift gönderim** (çoklu yol zaten açık). Bu, iroh'un kendi API'siyle değil, uygulama katmanında yapılır.
  4. Ses tamponu 60–120 ms (plan 14'te yazılı) boşluğun bir kısmını örter.

### 3.3 v2 ile karşılaştırma

`feature/never-drop` dalında BAG-01…13'ün kodu var (paralel adres yarışı, ağ değişince hemen yeniden bağlanma, `resume`). Ama yazılı bir BAG-13 ölçüm raporu yok. Karşılaştırma bu yüzden araştırma belgesinin 4.3 tablosundaki tahminlerle yapılabildi:

| Adım | v2 + öneriler (tahmin) | v3 iroh (ölçülen) |
|---|---|---|
| Kopuşu fark etme | ≤ 1 sn (ağ dinleyici) | Sessiz ölümde yol boşta süresi kadar: 15 sn (varsayılan) / 1,5 sn (ayarlı) |
| Yeni yolu bulma ve bağlanma | ~0,2–0,8 sn, yeni TLS+WS el sıkışması | Aynı bağlantıda: röle yolu zaten açık, yeni el sıkışma yok |
| Kaçanları alma | `resume` ile eksikler | Gerek yok, aynı QUIC akışı; kayıp 0 |
| Toplam boşluk | ~0,5–1,5 sn (tahmin) | 0,95–1,8 sn (ayarlı, ölçüldü) |

Kısacası iroh'un asıl kazancı **boşluk süresi değil, bağlantının hiç kopmaması**: aynı akış, aynı şifreli kanal, kayıp yok. Boşluk süresi v2'nin hedefiyle aynı aralıkta. 300 ms için 3.2'deki ek iş gerekir.

## 4. Telefon: Expo modülü

{{IOS_SECTION}}

## 5. Ücretsiz katman

- Yalnız `presets::N0`: n0'ın açık röleleri ve n0 DNS / pkarr ile adres yayımı. Ücretli hiçbir servis, hesap ya da anahtar yok.
- Ölçüm boyunca rölelerde hız sınırına takılmadık (her akış ~3 KB/sn). Gerçek kullanımda doğrudan yol bulunan çiftlerde röle yalnız ilk ~0,4 sn taşır.
- `dock` gibi zor NAT'lı ağlarda trafiğin tamamı rölede kalır. n0'ın açık röleleri "üretim için değil" ve hız sınırlı. Plan 14'teki yedek (WSS röle) ya da P3 sonrası kendi `iroh-relay`'imiz bu durum için gerekli kalıyor.

## 6. Dürüst sınırlar

- **Ağ çeşitliliği dar.** 7 düğümün 6'sı Azure veri merkezinde (kolay NAT), biri ev NAT'ı, biri yapay zor NAT. Hücresel ağ, CGNAT, otel/kafe Wi-Fi'ı ve kurumsal UDP yasağı **yok**. Gerçek dünyadaki doğrudan oranı bizim %75'imizden farklı olacaktır. n0 kendi ölçümünde "~10 ağdan 9'u" diyor.
- **Gerçek telefon yok.** iOS yalnız simülatörde, simülatör de Mac'in ağını kullanır. Android'de cihaz ve emülatör olmadığı için yalnız derleme denendi.
- **Wi-Fi → hücresel geçişi taklit edildi.** Gerçek telefonda ölçülmedi. Doğrudan yoldayken arayüz değişimi ölçülemedi (netns iki katlı NAT yüzünden rölede kaldı).
- **Mac çok yüklüydü** (yük ortalaması 160–240, başka ajanların derlemeleri). Mac ve Docker satırlarındaki RTT ve boşluklar bu yüzden kötüleşmiş olabilir. Bulut düğümleri etkilenmedi.
- Dinleyici günlüklerinde her başarılı bağlantı için 3–5 "accept failed: authentication failed" satırı var. Bunlar büyük olasılıkla el sıkışma paketlerinin iki yoldan (röle + doğrudan) birden gelmesi. Bağlantıları etkilemedi. BAG-22'de nedeni doğrulanmalı.

## 7. Öneri (G0 ve BAG-22 için)

1. **iroh ile devam (geç).** Doğrudan yol bulunan her yerde çalıştı, bağlantı hiç kopmadı, kurulum gerektirmedi, maliyet 0.
2. `faustian-net` üretiminde yol boşta kalma süresi **1,5–3 sn** olsun. Değer telefonda pil ölçümüyle seçilsin.
3. Telefonda ağ değişikliği bildirimiyle anında yol taraması (B39 için şart). Ses akışında geçiş sırasında çift gönderim denensin.
4. iOS derlemesi `fast-apple-datapath` olmadan{{IOS_REC}}.
5. Zor NAT ağları için röle şart. P1–P2'de n0 açık röleleri yeter, sonrası için plan 14'teki seçim (kendi röle ya da WSS yedek) geçerli.
6. Gerçek telefon ve hücresel ağla küçük bir ölçüm (10–20 geçiş) P2'deki telefon işine eklensin.

## 8. Kalanlar

- **Gerçek telefonda ölçüm:** iPhone ve Android cihazda, hücresel ağda, Wi-Fi ↔ hücresel geçişiyle 10–20 deneme. Simülatör ve netns bunun yerini tutmaz.
- **Doğrudan yoldayken arayüz değişimi:** netns denemesi iki katlı NAT yüzünden rölede kaldı. Tek katlı NAT'lı iki çıkışla (ör. iki ayrı bulut çıkışı) tekrarlanmalı.
- **Yerel düğümlerle ayarlı tur (3. tur):** Actions dakikaları açılınca `local-nodes.sh` önce başlatılıp iş akışı yeniden koşulmalı (Mac ↔ bulut, iki yön, 1,5 sn).
- **Android çalıştırma:** `.so` derlemesi denendi (aşağıda), cihazda/emülatörde çalıştırılmadı. `ndk-context` gibi bir Android başlatması gerekip gerekmediği bilinmiyor.
- **Expo uygulamasına bağlama:** Modül bir Expo uygulamasına kurulup `expo prebuild` ile derlenmedi. v3'te henüz telefon uygulaması yok. Kurulum P2'deki telefon işinde yapılır.
- **Pil ve keepalive bedeli:** 1,5 sn yol süresi ve 0,5 sn keepalive'ın telefonda pil etkisi ölçülmedi.
- **"authentication failed" günlük satırlarının nedeni** doğrulanmadı (bkz. 6).

## Ek: yeniden üretme

```bash
# CI düğümleri: dala push (iş akışı: s17-iroh-probe)
# yerel düğümler (CI işleri aramaya başlamadan önce):
TUNE="--path-idle-ms 1500" spikes/q2xhk8/local-nodes.sh s17-<sha8> <mac-ikili> <linux-arm64-ikili> /tmp/s17-out
# sonuçlar:
for n in u1 u3 w1; do gh run download <run> -n result-$n -D /tmp/s17-out/$n; done
python3 spikes/q2xhk8/analyze.py /tmp/s17-out
# iOS simülatörü (başsız, kendi aygıtını açıp siler):
spikes/q2xhk8/ios-harness/run.sh <ENDPOINT_ID> 10
```
