# 15 · Model kapasitesi ve iş ataması

> **Güncel sayılar §12'de (Tur 4); yöntem §10 ve §11'de.** §1–§9 Tur 1–2'nin kaydıdır. Tur 3'te maddeler bölündü, süreler yeni yöntemle hesaplandı; eski dalga ve kritik yol sayıları artık geçerli değil.

*24 Aralık 2026. Yalnız plan: hiçbir iş başlamadı, hiçbir madde kabul edilmedi, taslaklar taslak kaldı. Kota sayıları Faustian'ın hesap listesinden (24 Aralık sabahı). "Tahmin" yazan yerler ölçüm değil, yargıdır.*

## Beş satırda

1. Bütün işi **Claude** yapar: Fable 5.2, Opus 5.5, Sonnet 5.5, Haiku 5.5, dört "Retrocket WORK" hesabında. Ufak bakım işleri ücretsiz **DeepSeek V4.1 Flash Free** modelinde.
2. **Codex ve Antigravity kullanılmaz**, çünkü başka hesap grubundalar (Orbitmice). Sahip ikisini de dışarıda bıraktı.
3. 159 maddenin hepsine model, efor, gözden geçiren ve iş türü yazıldı. Bunların 22'si plan 14'ün Ses ve Bağlantı maddeleri, yeni eklendi. Dağılım: Sonnet 76, Opus 50, Fable 12, Haiku 7, DeepSeek 5. Kalan 9 madde kapsayıcı.
4. Bağımlılıklardan **31 dalga** çıktı. Kritik yol 31 madde, G4'e kadar 30 madde (~69 kişi-hafta, kaba). P1'de artık ses zincirinden geçiyor.
5. Darboğaz kota değil, **bağımlılık zinciri ve gözden geçirme**. Kota aynı anda 6–8 ajana yeter.

## 1. Hesaplar ve kotalar (bugün)

| Hesap | Grup | Haftalık kullanım | Fable kotası | Sıfırlanma |
|---|---|---|---|---|
| Altay Gmail (Claude Ultra) | Retrocket WORK | %34,6 | %8,7 | Cmt 26 Ara 07:00 |
| Altay EA Claude (Claude Ultra) | Retrocket WORK | %12,4 | %5,9 | Sal 29 Ara 23:00 |
| ravenbord (Claude Ultra) | Retrocket WORK | %8,5 (5 saatlik: %0) | %2,6 | Pzt 28 Ara 22:00 |
| retrocket (Claude Ultra) | Retrocket WORK | **%100**, dolu | %0 | Cum 25 Ara 07:00 |
| DeepSeek retrocket (`deepseek-retrocket`, DeepSeek aracı) | Retrocket WORK | ücretsiz model, bakiye 0 $ yeterli | — | — |
| ~~Codex (ChatGPT Plus)~~ | Orbitmice | kullanılmıyor (başka grup) | — | — |
| ~~Antigravity~~ | Orbitmice | kullanılmıyor (başka grup) | — | — |

- Kotanın mutlak büyüklüğü (bir hesap haftada kaç token) **bilinmiyor**. Faustian yalnız yüzde gösteriyor.
- retrocket'in Fable kotası %0 ama genel haftalık kota dolu. Bu durumda Fable'ın çalışıp çalışmadığı **bilinmiyor**. Cuma sabahı sıfırlanınca sorun kalmıyor.
- DeepSeek işleri Faustian'daki **DeepSeek aracı hesabı `deepseek-retrocket`** ile çalışır (Retrocket WORK grubu, 24 Aralık 2026). Bu hesap eski OpenCode notunun yerini alır. Model `opencode/deepseek-v4.1-flash-free`. Model sorun çıkarırsa yedek **Haiku 5.5**. Orbitmice grubundaki eski DeepSeek hesabı kullanılmaz.
- `faustian` CLI bu makinede kurulu değil. Sayılar Faustian'ın MCP hesap listesinden alındı.

## 2. Modeller

Göreli maliyet için API fiyatlarını vekil olarak kullandık: Fable $8/$40, Opus $4/$20, Sonnet $2/$10, Haiku $0,10/$0,50 (milyon token başına). Abonelik kotası aynı oranda harcanır mı, **bilinmiyor**. Tablo yalnız sıralamayı gösterir.

| Model | Bu projede güçlü yanı | Zayıf yanı | Hız | Kota maliyeti (göreli, tahmin) | Aldığı işler |
|---|---|---|---|---|---|
| **Fable 5.2** | En güçlü model. Uzun, çok adımlı mimari işler: editör çekirdeği (rope, geri alma, defter), protokol temeli, kapı raporları. En sıkı gözden geçiren. | Ayrı ve sınırlı haftalık kota. Uzun turlar, yavaş. Kısa ve basit işte israf. | yavaş | 2× Opus, ama **ayrı kota** | 12 iş: S4, S4-b, protokol crate'leri, faustiand, inceleme defteri, tampon M1, yeniden oynatma, 5 kapı raporu. Ayrıca 28 kritik gözden geçirme. |
| **Opus 5.5** | Rust/GPUI, hub mimarisi, güvenlik (imzalama, güncelleyici, soket), ilk tasarım, zor UI denemeleri. Güvenilir varsayılan. | Sonnet'ten pahalı. Mekanik işte gereksiz. | orta | 1× (birim) | 50 iş (12'si ses ve bağlantı). Ayrıca 88 gözden geçirme (Sonnet ve Fable işlerinin çoğu). |
| **Sonnet 5.5** | Gündelik kod: CLI komutları, hub/TS, ekranlar, testler, paketleme, Expo. Hızlı ve iyi. | Yeni mimaride ve ince güvenlik kararlarında Opus'un gerisinde (tahmin). | hızlı | ½ Opus | 76 iş (10'u ses ve bağlantı). Ayrıca Opus işlerinin bir kısmı ve bütün Haiku/DeepSeek işleri için gözden geçirme (32). |
| **Haiku 5.5** | Çok ucuz. İskelet listeler, ekran görüntüleri, gramer ve lisans listeleri, çeviri, duman testleri. DeepSeek'in yedeği. | Zayıf akıl yürütme. Mimari, güvenlik ve çekirdek işe verilmez. | çok hızlı | ~1/20 Sonnet | 7 iş |
| **DeepSeek V4.1 Flash Free** (DeepSeek aracı, `opencode/deepseek-v4.1-flash-free`) | Ücretsiz, küçük işte neredeyse sınırsız. Dal ve çalışma ağacı temizliği, rebase/merge düzeni, CHANGELOG, sürüm notları, sürüm numarası, fmt/lint, basit belge. | Akıl yürütmesi en zayıf model. **Mimari, güvenlik ve editör çekirdeğinde asla kullanılmaz.** Çıktısını her zaman bir Claude modeli okur. | hızlı | 0 $ | 5 bakım işi (her aşamaya bir tane) |

Alanlara göre (✓ = ilk seçim, ○ = olur, — = verilmez):

| Alan | Fable | Opus | Sonnet | Haiku | DeepSeek |
|---|---|---|---|---|---|
| Editör çekirdeği (rope, geri alma, defter, diff) | ✓ | ✓ | ○ (gözden geçirmeyle) | — | — |
| Rust/GPUI arayüz, ada yöneticisi | ○ | ✓ | ✓ (M işler) | — | — |
| Hub (Node/TS) ve protokol | ✓ (temel) | ✓ | ✓ | — | — |
| CLI | — | ✓ (çekirdek) | ✓ | ○ (çeviri) | — |
| Mobil (Expo/Swift) | — | ○ | ✓ | — | — |
| Yayın, imzalama, güncelleyici | ○ (gözden geçirme) | ✓ | ✓ (paketleme) | ○ (duman testi) | ○ (sürüm notu) |
| Tasarım ve belge | — | ✓ (ilk tasarım) | ✓ | ✓ (ekran görüntüsü) | ○ (basit belge) |
| Testler | — | ○ | ✓ | ✓ (iskelet) | — |
| Gözden geçirme | ✓ (kritik) | ✓ | ○ (ucuz işler) | — | — |
| Bakım (git, lint, changelog) | — | — | — | ○ (yedek) | ✓ |

## 3. Haftalık kapasite (kaba tahmin)

Birim: **1 L iş** = bir L boy taslak madde (≈ 2–3 kişi-haftalık bir alt iş kümesi; plan/12 §8). M ≈ ⅔ L, S ≈ ⅓ L.

| Model, dolu bir Ultra hesabında | Haftada kaç L iş (tahmin) | Not |
|---|---|---|
| Fable 5.2 (ayrı kota) | 1–2 | Kapı raporları ve en zor çekirdek işler için saklanır |
| Opus 5.5, efor high | 3–4 | Hesabın genel kotasını en hızlı bitiren |
| Sonnet 5.5, efor medium/high | 6–8 | |
| Haiku 5.5 | 20+ | Sınır kota değil, işin kalitesi |
| DeepSeek Flash Free | sınırsıza yakın (küçük işte) | Hesap başına hız sınırı **bilinmiyor** |

Bugünkü boş yerle (Altay Gmail ~%65, Altay EA ~%88, ravenbord ~%91; retrocket Cuma'dan sonra %100) bu hafta toplam **~3,4 hesap-haftası** var. Bu da yaklaşık 10–14 Opus-L ya da 20–27 Sonnet-L eder.

Bütün planın ajan emeği (L karşılığı, tahmin): Opus ~41 L, Sonnet ~48 L, Fable ~8 L, Haiku ~3 L. Gözden geçirmeye bunun ~¼'ü kadar daha eklenir. Kota, planın 17–22 aylık takviminin çok altında kalıyor. Yani hızı **zincirler, kapılar ve insan gözden geçirmesi** belirler, token değil.

**Ayarlama:** Dalga 1'de her işin başlangıç ve bitişindeki haftalık yüzde not edilir (Faustian kullanım ekranı). "L başına %" ilk ölçümle bu tablo yeniden yazılır.

## 4. Atama kuralları

1. **En zor mimari → Fable.** Editör çekirdeğinin temeli, protokol temeli, inceleme defteri, kapı raporları.
2. **Güvenlik ve yeni mimari → Opus.** İmzalama, güncelleyici, soket sertleştirme, gizli değerler, kimlik devri, GPUI denemeleri, hub durum makinesi. Gözden geçiren: Fable.
3. **Gündelik kod ve testler → Sonnet.** Gözden geçiren: Opus.
4. **Mekanik işler → Haiku**, gözden geçiren Sonnet. **Bakım işleri → DeepSeek** (yedek Haiku), gözden geçiren Sonnet.
5. **Gözden geçiren her zaman başka model ve başka hesap.** Başka sağlayıcıdan çapraz göz yok (Codex ve Antigravity dışarıda). Bu yüzden kritik işlerde model sırası çaprazlanır: Opus yazar, Fable okur; Fable yazar, Opus okur.
6. **Kapı maddeleri** (G0–G4, D-G, sahibin kararları): ajan yalnız kanıt raporunu hazırlar. Geç / geçme kararı sahibindir.
7. **Hesaplar akışlara bölünür.** Böylece kotalar eşit harcanır ve gözden geçiren başka hesapta olur:

| Akış | Yazan hesap | Gözden geçiren hesap |
|---|---|---|
| Editör | ravenbord | Altay EA Claude |
| Hub ve CLI | Altay EA Claude | ravenbord |
| Arayüz ve tasarım | retrocket | Altay Gmail |
| Yayın, test, diğer | Altay Gmail | retrocket |
| Bakım | `deepseek-retrocket` (WORK) → yedek Haiku @ Altay Gmail | Sonnet @ retrocket |

Hesap, maddeye yazılan bir öneridir. Faustian hesabı iş başlatılırken seçer. Başlatan kişi o anki kotaya bakar.

## 5. Maddelere nasıl yazıldı

- Faustian v2'nin madde biçiminde **model, araç, hesap ya da efor alanı yok** (`extension/workitems/service.js`, `PUBLIC_FIELDS`). Hesap, iş başlarken bilgisayara özel `runtime.json`'a yazılır. Araç ise başlatınca `owner: agent <araç>` olur. Projenin `defaults.tool` değeri `claude`; bu doğru, değiştirilmedi.
- Bu yüzden:
  - **`flags`** alanına bir model bayrağı eklendi: `fable`, `opus`, `sonnet`, `haiku` ya da `deepseek`. Uygulama bunu ağaçta gösterir.
  - **Gövdeye `## Atama` bölümü** eklendi: model, efor, hesap önerisi, gözden geçiren, iş türü, önce bitmesi gerekenler, bunu bekleyenler ve dalga. Bölüm `## Acceptance`'tan önce durur; ayrıştırıcı onu açıklamanın parçası sayar.
  - **`blockedBy`** planın "bağlı:" satırlarına göre tamamlandı: 34 maddeye **46 yeni bağ** eklendi. Kapılara da ses ve bağlantı maddeleri bağlandı (14 §7): G0'a 2, G1'e 13, G2'ye 3, G3'e 4 bağ; "v2 kimliklerini devral" maddesine 1 bağ. Döngü yok (uygulamanın `makesCycle` denetimiyle).
  - Her değişiklikte `rev` bir arttı, `updated` yazıldı ve `.log.jsonl` dosyasına bir satır eklendi: `{"by":"agent Planlayıcı","kind":"edit","fields":[…]}`.
- **5 yeni taslak bakım maddesi** eklendi (P0–P4'e birer tane): dal ve çalışma ağacı temizliği, CHANGELOG, sürüm notları, fmt/lint. Hiçbir kapıyı bloklamaz.
- **Plan 14'ün 22 maddesi** taslak olarak eklendi (§9): "Ses ·" 13 ve "Bağlantı ·" 9 madde. Alt işler ve kabul ölçütleri araştırma tablolarından alındı. Bayraklar `ses` ve `baglanti`.
- Doğrulama: 159 dosyanın hepsi uygulamanın kendi `readItem` ayrıştırıcısıyla okundu. Hata 0, döngü 0, olmayan maddeye bağ 0. Bütün maddeler `todo`, kök dışında hepsi taslak.

**İş türleri:**

| Tür | Anlamı | Sayı |
|---|---|---|
| sıralı | Kardeşleriyle aynı dosyalarda, sırayla. 13 zincir: S4, S1, CLI çekirdeği, changes, LSP, tampon, inceleme, hub çekirdeği, güncelleyici, ada, kısayol, ses beyni, faustian-net. | 39 |
| bağımlı | Başka maddeleri bekler (`blockedBy`). | 78 |
| bağımsız | Bekleyeceği madde yok, dalgasında paralel çalışır. | 42 |

## 6. Paralellik

- Hesap başına aynı anda **en çok 2 yazan ajan + 1 gözden geçiren**. Fable aynı anda hesap başına en çok 1.
- Bugün 3 hesap boşta: **6 yazan ajan**. Cuma'dan sonra retrocket da gelir: **8**. DeepSeek bakım işleri bu sayıya girmez.
- Dalga 1'de 17 iş var. 1a (kritik yoldakiler ve L'ler önce) ve 1b diye ikiye bölünür.
- Kural: kritik yoldaki iş beklemez. Boş yer kalırsa aynı aşamanın bağımsız işleri doldurur.

## 7. Dalgalar

Dalga = en uzun bağımlılık zincirindeki sıra. Aşamanın bütün işleri, üst maddesinin beklediği kapıyı da bekler. Bakım işleri her dalganın sonunda çalışır, sayıma girmez.

| Dalga | Aşama | İş | Modeller | Örnek işler |
|---|---|---|---|---|
| 1 | P0 | 17 | Sonnet 8, Opus 7, Haiku 1, Fable 1 | S1, S4, S5, S8, S9, S12, **S16 ses**, **S17 iroh**, sahibin kararları, testler +8 |
| 2 | P0, CLI | 6 | Sonnet 3, Opus 2, Fable 1 | S4-b, S3, CLI denemeleri, sayfalama prototipi, V2G, T-0.1 |
| 3 | P0 | 1 | Opus 1 | S1-b |
| 4 | P0 | 2 | Opus 2 | S4-c, S2 |
| 5 | P0 | 1 | Fable 1 | **Kapı G0** |
| 6 | D, P1 | 10 | Opus 4, Sonnet 3, Fable 2, Haiku 1 | Tasarım, tasarım sistemi, protokol crate'leri, inceleme defteri, güncelleyici, ada yöneticisi +4 |
| 7 | P1, CLI, D | 6 | Sonnet 3, Opus 3 | Kapı D-G, CLI çekirdeği, faustian-mcp, tel katmanı, çökme raporlama, ada kurtarma |
| 8 | CLI, P1, D | 4 | Sonnet 2, Fable 1, Haiku 1 | faustiand, belirteç hattı, CLI açma, prototip ekranları |
| 9 | P1, CLI | 7 | Opus 4, Sonnet 3 | Pencere, eylem kaydı, transkript deposu, CLI eşliği I, T-1.3, **faustian-net üretim**, **v2 bağlantı paketi** |
| 10 | P1, CLI | 7 | Sonnet 5, Opus 2 | Ray, komut paleti, UiControl, oturum durum makinesi, CLI eşliği II, Preview kimliği, **resume/seq** |
| 11 | P1, CLI | 5 | Sonnet 4, Opus 1 | faustian-term, kabuk web adasında, T-1.4, CLI yönetim, erişilebilirlik |
| 12 | CLI, P1 | 6 | Sonnet 4, Opus 2 | Daemon, bekleyenler, hesap devri, sayfalama istemcileri, **faustian-voice**, **bitti cümlesi** |
| 13 | P1, CLI | 6 | Opus 3, Sonnet 3 | Hazırla-değiştir kurulumu, CLI güvencesi, **ses durum makinesi**, **gramer**, **soru kuyruğu**, **dikkat durumu** |
| 14 | P1 | 5 | Sonnet 3, Opus 2 | Taşıma güvencesi, Preview paketleri, **izin sorusu ve cevap**, **kalabalık kip/LLM**, **ses ölçümü** |
| 15 | P1 | 2 | Opus 2 | Taşıma (VS Code durumu, gizli değerler), **ses güvenlik katları** |
| 16 | P1 | 1 | Fable 1 | **Kapı G1** |
| 17 | P2, CLI | 15 | Sonnet 9, Opus 3, Haiku 2, Fable 1 | Tampon M1, hub tarafı inceleme, ajan tarayıcısı, sunucu paketi, **ücretsiz röle**, **telefonda iroh**, testler +9 |
| 18 | P2, CLI | 4 | Opus 3, Sonnet 1 | Tampon dayanıklılığı, sözdizimi, kod_diff, CLI cihaz |
| 19 | P2 | 4 | Sonnet 3, Haiku 1 | Çoklu imleç, büyük dosya, DiskSync, gramerler |
| 20 | P2 | 2 | Fable 1, Opus 1 | Yeniden oynatma, görüntü haritası |
| 21 | CLI, P2 | 3 | Sonnet 2, Opus 1 | Ajan incelemesi, faustian changes, T-2.3 |
| 22 | CLI, P2 | 5 | Sonnet 5 | Yan yana diff, dosya ağacı, faustian diff, ölçüm senaryoları, **kodu sesle anlatma** |
| 23 | P2 | 1 | Fable 1 | **Kapı G2** |
| 24 | P3, CLI | 11 | Sonnet 8, Opus 2, Haiku 1 | LSP istemcisi, içe aktarma, telefon API 3, deb, **telefon ses ucu**, **peers iroh**, **EndpointId** +4 |
| 25 | P3 | 2 | Sonnet 1, Opus 1 | LSP özellikleri I, **ses taşıması** |
| 26 | P3 | 1 | Sonnet 1 | LSP özellikleri II |
| 27 | P3 | 1 | Fable 1 | **Kapı G3** |
| 28 | P4 | 3 | Sonnet 2, Opus 1 | v2 kimliklerini devral, T-4.1, T-4.2 |
| 29 | P4 | 2 | Sonnet 2 | Kademeli dağıtım, geri dönüş yolu |
| 30 | P4 | 1 | Fable 1 | **Kapı G4** |
| 31 | P5 | 4 | Opus 3, Sonnet 1 | Hub'ı Rust'a taşı, eklenti sistemi, editör M2–M3, v2 emekliliği |

## 8. Kritik yol

Ağırlık: S = 1, M = 2, L = 3 kişi-hafta (kaba). G4'e kadar **30 madde, ~69 kişi-hafta**. P5 dahil 31 madde, ~72. Ses ve Bağlantı maddeleri eklenmeden önce bu sayı 29 madde ve ~65 kişi-haftaydı.

S1 → T-0.1 → S1-b → S2 → **G0** → Protokol crate'leri → faustiand tel katmanı → faustiand → CLI eşliği I → CLI eşliği II → CLI yönetim komutları → **Ses · faustian-voice** → Ses · gramer → Ses · izin sorusu ve cevap → Ses · güvenlik katları → **G1** → Tampon M1 → Tampon dayanıklılığı → DiskSync → Yeniden oynatma → faustian changes → faustian diff → **G2** → LSP istemcisi → LSP I → LSP II → **G3** → v2 kimliklerini devral → Kademeli dağıtım → **G4** (→ Hub'ı Rust'a taşı)

Çıkarımlar:
- P0'da yol **GPUI ve web adası** denemelerinden (S1, S1-b, S2) geçiyor. Bu üçü Opus high ile ve ilk sırada başlar.
- P1'de yol artık **hub → CLI → ses** zincirinden geçiyor. Sebep: ses kapısı G1'e ek (14 §7), ve `faustian-voice` hem protokol crate'lerini hem CLI iç gözlemini (CLI-1.18) bekliyor. Önceki yol (tasarım, arayüz, güncelleyici, taşıma) ~4 kişi-hafta geride kaldı. Ses takvimi uzatmasın denirse 14 §8 S7'deki kesintiler uygulanır (LLM katmanı P2'ye).
- P2'de yol **editör çekirdeği** (Fable/Opus) zinciri. P3'te LSP zinciri sıralı.

## 9. Eşlenemeyenler ve açık noktalar

- **Plan 14'ün Ses ve Bağlantı maddeleri oluşturuldu** (22 taslak). Araştırmadaki görevler maddelere şöyle toplandı:
  - **Ses, 13 madde:** S16 denemesi (P0); SES-08, 09, 10, 01; 02+03+05; 04+14; 07+17; 12; 06+11; 16 (P1); SES-13 (P2); SES-15 (P3).
  - **Bağlantı, 9 madde:** S17/BAG-20 (P0); v2 paketinin taşınması (BAG-01…08, 13), BAG-21, BAG-22 (P1); ücretsiz röle düzeni, BAG-23 (P2); BAG-25, 26, 27 (P3).
  - v2 işleri (SES-V0, SES-V1, BAG-01…13) v3 maddesi değildir. P0 denemelerine girdi olarak yazıldı.
  - Araştırmadaki **BAG-24 "üretim röleleri, aylık ≤ 25 $"** yalnız-ücretsiz kararıyla düştü. Yerine "ücretsiz röle düzeni ve sınır davranışı" maddesi yazıldı (Workers Free, n0 röleleri, kota dolunca LAN ve iroh).
  - P4'teki "iroh varsayılan" adımı ayrı madde olmadı. EndpointId maddesinin gövdesinde duruyor ve "v2 kimliklerini devral" maddesini blokluyor.
  - Atama (§4 kurallarıyla): `faustian-voice`, durum makinesi, izin cevabı, güvenlik katları, LLM katmanı, `faustian-net`, `resume`, röle ve anahtarlar → Opus high; gözden geçirme güvenlikte Fable. Gramer, bitti cümlesi, kuyruk, dikkat durumu, ölçüm, telefon ucu ve telefonda iroh → Sonnet, gözden geçiren Opus.
- Planda madde karşılığı olmayan bazı "bağlı:" girdileri bağa çevrilmedi: "Q1", "08 deb", "T-1.x stub agent", "hub `phone.*` ops", "P5 hub port" gibi. Bunlar kapılarla ya da üst maddeyle zaten karşılanıyor.
- Kota mutlak değerleri ve DeepSeek ücretsiz modelinin hız sınırı **bilinmiyor**. Kapasite tablosu ilk dalgadan sonra yeniden yazılır.
- Bütün atamalar taslaktır. Sahip G0'da "başla" demeden hiçbir iş başlatılmaz.

## 10. Tur 3 (24 Aralık 2026, öğleden sonra)

### Ne değişti

1. **Her maddede makine okunur atama alanları var.** Faustian v2 beta.22'de `start_agent` model, efor ve kip alıyor. Alanlar madde ön bilgisinde duruyor. Uygulama bilmediği alanları `extra` içinde saklıyor; 249 maddenin hepsi uygulamanın `readItem` ayrıştırıcısıyla hatasız okundu.

| Alan | Claude Code | DeepSeek |
|---|---|---|
| `tool` | `claude` | `deepseek` |
| `model` | `fable` · `opus` · `sonnet` · `haiku` | `opencode/deepseek-v4.1-flash-free` |
| `effort` | `low` · `medium` · `high` (`xhigh`/`max` kullanılmadı) | `low` |
| `mode` | `plan` · `auto` · `acceptEdits` (`bypassPermissions` asla) | `build` |
| `account` | `claude-ravenbord` · `claude-altay-ea-claude` · `claude-ravenboard` (Altay Gmail) · `claude-retrocket` | `deepseek-retrocket` |
| `reviewModel` / `reviewAccount` | gözden geçirenin modeli ve hesabı; yazandan farklı | `sonnet` / `claude-retrocket` |

   `## Atama` bölümü bu alanların okunur kopyası. İkisi aynı betikle yazıldı.

2. **Kip kuralı.**

| Kip | Hangi maddeler | Sayı |
|---|---|---|
| `plan` | Kapılar, sahibin kararları, D-G. Kapsayıcılarda da yalnız planlayıcı için. | 7 (+ 31 kapsayıcı) |
| `auto` | Kod, test, belge işleri: Claude Code'un otomatik onayıyla komut da çalıştırır, hassas dosyalar yine bekler. | 181 |
| `acceptEdits` | Güvenlik, imza, anahtar, güncelleyici, kurulum, taşıma, PATH/kabuk dosyası işleri ve ilk tasarım: düzenleme serbest, komut sahibin onayıyla. | 25 |
| `build` | DeepSeek bakım işleri | 5 |

3. **Yeni P0 maddesi: "Proje koşucusu: maddedeki model/efor/kip alanlarıyla ajan başlatma"** (`7yk7kf`). Sonnet high, `auto`, `claude-altay-ea-claude`. Önce v2'de, sonra v3 hub'ında aynı sözleşme. `bypassPermissions` maddeden asla alınmaz. G0 bu maddeyi bekler; v3'teki "Ajan · Başlatırken model, efor, kip" maddesi de.

4. **22 L madde bölündü, 85 alt madde oldu.** Bölünen madde kapsayıcı oldu; her alt iş kendi maddesinde, kendi kabul ölçütü ve atamasıyla. Bağlar alt iş düzeyinde kuruldu ("bağlı:" satırları), bu yüzden bir iş artık bütün bir L maddeyi değil, yalnız gerçekten beklediği alt işi bekliyor. Hangi maddelerin bölüneceği kritik yolu en çok kısaltana göre seçildi; ≤ 0,5 hafta kazandıranlar bölünmedi.
   - Bölünenler: S1, S1-b, S4, S4-c, protokol crate'leri, faustiand, transkript deposu, faustian-term, CLI eşliği I, CLI yönetim, kabuk ve sohbetler, pencere/üst çubuk, hazırla-değiştir, tampon M1, tampon dayanıklılığı, yeniden oynatma, ajan incelemesi, görüntü haritası, faustian changes, LSP I, LSP II, ses kalabalık kip/LLM.
   - Fable'ın L alt işi Fable'da kaldı, M ve S alt işleri Opus'a geçti. Opus'un S alt işleri (güvenlik dışı) Sonnet'e geçti.

5. **Eşlenmeyen "bağlı:" girdileri çözüldü.**

| Girdi | Karşılığı |
|---|---|
| Q1 (CLI-2.1: inceleme hub'da mı) | Hub tarafı inceleme maddesi (`z8sqwq`); 04/05-deep'te hub'da kalması kararlaştırıldı |
| Q1 (REL-1.2: sürüm Mac'i) | Sahibin kararları (`580fxe`); karar 37: önce geçici bulut Mac |
| 08 deb (CLI-3.3) | Aynı madde: deb deposu (`4htd99`) |
| T-1.x stub agent (CLI-1.21) | Sahte ajanın senaryo dili (`kvwprf`); bağ eklendi |
| hub `phone.*` ops (CLI-2.6) | faustiand / UI protokolü v4 (`b353bx`, HUB-15 pencere protokolünü kaldırır); bağ eklendi |
| P1-2, P1-4, P1-8, P2-4, P3-3, G0, D-G, T-0.1, T-0.9, 09 harness | Pencere/ayarlar, faustiand, güncelleyici, ajan tarayıcısı, içe aktarma, G0, D-G, sürücü, eşdeğerlik listesi, ölçüm düzeneği maddeleri |
| SES-V0, BAG-04 | v2 işleri; v3 maddesi değil, P0 denemelerine girdi |

6. **Plan 16'nın 4 maddesi bağlandı.** Sol liste → faustiand, hesap devri, kabuk. Gerçek durumlar → oturum durum makinesi, hesap devri; "bitti" cümlesi ve OS bildirimleri onu bekler (aynı dil). Başlatırken model/efor/kip → faustiand, CLI eşliği I, hesap komutları, proje koşucusu. Pencere açmadan testler → T-0.2, sürücü, Rust çalışma alanı; E2E düzeneği ve görünüm anlık görüntüleri onu bekler. Dördü de G1'e bağlandı.

7. **Kabul ölçütleri sınanabilir yapıldı.** Belirsiz 53 ölçüt sayı, komut ya da testle yeniden yazıldı. Örnekler: "Kısayol ve pano testleri headless" → "Cmd/Ctrl+Shift+P ve kopyala/kes/yapıştır/tümünü seç testleri gerçek klavye ve fare olmadan koşuyor ve geçiyor"; "Acil durdurma gerçekten denendi" → "akış geri çekildikten sonra 1 saat içinde yeni kurulum 0". Kod önekli ölçütler (ör. `ED-M1-02: …`) araştırma tablolarından geldiği için zaten ölçülebilirdi.

### Sayılar

**Süre yöntemi değişti.** Tur 2'de her madde S=1, M=2, L=3 hafta sayılıyordu. Tur 3'te bir maddenin süresi alt işlerinin toplamı: S 0,4, M 0,8, L 1,5 kişi-hafta (araştırma tablolarındaki "S ≤ 2 gün, M 3–5 gün, L 1–2 hafta"). Alt işi olmayan madde S 0,5, M 1, L 2; kapı 0,2. Tur 2'nin yapısı bu yöntemle **67,0 kişi-hafta** tutuyor; karşılaştırma bu sayıyla.

| | Tur 2 yapısı | Tur 3 |
|---|---|---|
| Madde (kök dahil) | 163 | **249** (85 alt madde, 1 koşucu) |
| Kritik yol, G4'e kadar | 67,0 kişi-hafta | **40,0 kişi-hafta** (33 madde) |
| G1'e kadar | — | 20,7 |
| Dalga | 32 | **40** (alt işler zincir olunca dalga sayısı artar, süre kısalır) |

Model ve hesap dağılımı (31 kapsayıcı hariç, 218 iş maddesi):

| Model | Madde | | Hesap | Madde | Toplam süre (kişi-hafta) |
|---|---|---|---|---|---|
| Sonnet 5.5 | 104 | | `claude-altay-ea-claude` (hub, diğer) | 72 | 77,9 |
| Opus 5.5 | 89 | | `claude-ravenbord` (editör) | 56 | 70,8 |
| Fable 5.2 | 13 | | `claude-retrocket` (arayüz, tasarım, test) | 49 | 60,2 |
| Haiku 5.5 | 7 | | `claude-ravenboard` / Altay Gmail (CLI, yayın) | 36 | 57,1 |
| DeepSeek free | 5 | | `deepseek-retrocket` (bakım) | 5 | 2,5 |

İş türü: sıralı 82, bağımlı 98, bağımsız 38. Altay Gmail'in kotası en dolu hesap olduğu için (%41,9) en az yük ona verildi. CLI ve yayın ona geçti; hub ve "diğer" en boş hesaba (Altay EA, %14,8) kaldı.

**Paralellik.** Bugün 6 yazan ajan var (3 hesap × 2). Cuma 07:00'de retrocket açılınca 8 olur. DeepSeek bakım işleri bu sayıya girmez. En geniş dalga 18 iş (dalga 1). 40 dalganın 12'si 6'dan, 9'u 8'den geniş. Kritik yola öncelik veren sıralama ile süre:

| Yazan ajan | G0 | G1 | G2 | G4 |
|---|---|---|---|---|
| 6 | 8,3 | 28,7 | 41,2 | **48,4** hafta |
| 8 | 8,0 | 23,1 | 35,2 | **42,4** hafta |
| sınırsız (= kritik yol) | 7,3 | 20,7 | 32,8 | **40,0** hafta |

Sayılar takvim değil, iş hattı süresi: insan gözden geçirmesi, sahibin kapı kararı ve kota molası dahil değil. 6'dan 8'e çıkmak G4'ü ~6 hafta öne çekiyor. 8'in üstü yalnız ~2,4 hafta kazandırıyor.

**Kritik yol (G4'e kadar, 33 madde).**
- **P0:** S4 alt işleri. kod_* çalışma alanı → kod_rope → kod_text → S4-b → ölçüm takımı → S4 raporu → **G0**. S1 artık kritik yolda değil.
- **P1:** faustian-proto → tel katmanı → oturumları hub'a taşı → transkript deposu → hesap devri → hazırla-değiştir (macOS/Windows/Linux) → Preview paketleri → taşıma (VS Code durumu) → **G1**.
- **P2:** kod_rope üretim → Buffer API → seçmeli geri alma → yeniden oynatma → ReviewStore → red bildirimi → MultiBuffer → MultiBuffer düzenleme → dosya ağacı → **G2**.
- **P3–P4:** LSP istemcisi → tamamlama → gerçek sunucu testleri → **G3** → v2 kimliklerini devral → kademeli dağıtım → **G4**.

### Sahibe açık soru: ses LLM katmanı P2'ye kaysın mı?

Ses LLM niyet katmanı (SES-11) ayrı bir alt madde oldu (`7mjda6`). İki değişken hesaplandı:

| | A: P1'de, G1'i bekletir (bugünkü) | B: P2'ye kayar, G2'yi bekletir |
|---|---|---|
| Kritik yol, G4'e kadar | 40,0 | 40,0 (kazanç **0**) |
| G1'e kadar | 20,7 | 20,7 |
| 6 yazanla G1 / G4 | 28,7 / 48,4 | 28,6 / 48,3 |
| 8 yazanla G1 / G4 | 23,1 / 42,4 | 23,0 / 42,3 |
| P1 emeği | — | ~0,8 kişi-hafta azalır |

Katman G1'den 2,3 hafta önce bitiyor; bu kadar boşluğu var. Bu yüzden Tur 3 yapısında kaydırmanın kritik yola etkisi yok. Tur 2 yapısında da yoktu: o yapıda ses zincirinin kritik yoldaki parçası güvenlik katlarıydı, LLM katmanı değil. "~4 kişi-hafta" kazanç ancak katman kritik yoldaki bir zincire bağlıysa oluşur. Plan 14 §8 S7'deki "~2,5 ka" ise toplam emek kazancı, kritik yol değil. **Karar sahibin.** Madde şimdilik P1'de ve G1'e bağlı.

## 11. Tur 3b: ölçülmüş ajan hızı

Tur 3'ün 40–48 haftası **insan ölçeğiyle** hesaplanmıştı (S ≤ 2 gün, M 3–5 gün, L 1–2 hafta). Sahip bunu inandırıcı bulmadı. Bu bölüm süreyi, v2'nin ajanlarla nasıl yapıldığını ölçerek yeniden hesaplıyor.

### v2'de ne ölçüldü

Kaynak: Faustian v2 deposu (`git log`, `gh pr list --state merged`). Ölçüm 8–24 Aralık 2026 arası; kod yalnız okundu.

| Ölçü | Değer |
|---|---|
| Commit | 664 (ilk commit 8 Aralık). Asıl hız 19 Aralık'tan sonra: 99 / 74 / 25 / 40 / 295 / 52 commit/gün |
| Birleşen PR | 106 (19–24 Aralık): 28 / 12 / 10 / 14 / 39 / 3 PR/gün, ortalama ~18/gün |
| PR boyu (eklenen + silinen satır) | medyan 396; p75 1.100; p90 3.048. Medyan 12 dosya |
| Dalın ilk commit'inden birleşmeye | medyan 0,6 sa; p75 1,3 sa; p90 4,5 sa |
| PR açılışından birleşmeye | medyan 28 dk; p90 ~1,8 sa |
| PR başına commit | medyan 4; p90 22 |
| Aynı anda açık dal | günlük ortalama 6–12, en çok 16. Uzun yaşayan dallar sayıyı şişiriyor; gerçek eşzamanlı ajan sayısı muhtemelen 5–8 |
| Satır değişimi | 19–23 Aralık günde ~30 bin satır (belge ve üretilmiş dosyalar dahil) |
| Düzeltme ve yeniden iş | 106 PR'ın 36'sı `fix/` (%34). Geri alınan (revert) commit 0 |

### Yöntem

1. **İki yoldan ajan-saat.**
   - PR yolu: medyan PR ~400 satır ve ~0,6–1,3 saat.
   - Akış yolu: günde ~28–30 bin satır, 5–8 eşzamanlı ajan, günde ~14 saat çalışma. Bu da ajan başına saatte ~250–400 satır eder.
   - İki yol aynı aralığı veriyor. Bir alt iş S ≈ 400, M ≈ 1.000, L ≈ 2.500 satır (testler dahil) sayıldı. %34 düzeltme payı eklendi.
2. **v3 çarpanı.** v3, v2'den yavaş ilerler (aşağıda). Çarpan iyimser 1,5×, olası 2,5×, kötümser 3,5×.
3. **Kota.** Haftalık limitler var; bu hafta bir hesap tükendi. Yazanların kullanılabilir zamanı iyimser %90, olası %75, kötümser %65.
4. **Madde başına ek süre.** CI (Rust üç işletim sistemi ~30–60 dk; iOS ~50 dk) ve sahibin toplu incelemesi (günde birkaç kez, ortalama bekleme ~2 sa). Madde başına iyimser 1,5 sa, olası 3 sa, kötümser 5 sa.
5. **Takvim günü.** Bağımlı iş sahibin kabulünü bekler (`depsNeed: accepted`). Bu yüzden gece ilerleme yavaşlar. Etkin gün iyimser 18, olası 14, kötümser 12 saat.
6. **Kapı bekleme süreleri** kapı ölçütlerinden geliyor. Bunlar takvime bağlı, ajan hızıyla kısalmıyor:

| Kapı | Ölçüt | İyimser / olası / kötümser (gün) |
|---|---|---|
| G0 | sahibin kararı, referans makine ölçümleri | 1 / 2 / 5 |
| D-G | sahibin tasarım incelemesi | 1 / 2 / 5 |
| G1 | sahip Preview'ı 2 hafta her gün kullanır; ses kapısı 2 hafta | 7 / 14 / 21 |
| G2 | 2 hafta çökmesiz kapalı beta, 7 gece art arda yeşil | 7 / 14 / 21 |
| G3 | 4 hafta açık beta, veri kaybı yok | 14 / 28 / 42 |
| G4 | kademeli dağıtım | 7 / 14 / 21 |

**Alt iş başına ajan süresi** (madde başına ek süre dahil, tek alt işli madde için):

| Boy | İyimser | Olası | Kötümser |
|---|---|---|---|
| S | ~4 sa | ~10 sa | ~21 sa |
| M | ~7 sa | ~20 sa | ~48 sa |
| L | ~17 sa | ~50 sa | ~124 sa |

Bütün plan: iyimser ~2.400, olası ~6.700, kötümser ~16.500 ajan-saati. Her maddenin `## Atama` bölümüne "ajan ~X saat (aralık)" yazıldı.

### Sonuç (takvim günü, G0 "başla" gününden itibaren)

| | İyimser | **Olası** | Kötümser |
|---|---|---|---|
| G1, 8 yazan | 19 gün | **57 gün (~8 hafta)** | 143 gün |
| G1, 6 yazan | 22 | **67 (~9,5 hafta)** | 172 |
| G4, 8 yazan | 58 gün | **150 gün (~5 ay)** | 335 gün |
| G4, 6 yazan | 61 | **161 (~5,3 ay)** | 365 |
| Kritik yol, sınırsız yazan (G1 / G4) | 19 / 57 | 54 / 148 | 136 / 329 |
| …bunun kapı bekleme kısmı | 38 | **75** | 118 |
| Yalnız iş, kapı beklemesiz (8 yazan, G1 / G4) | 11 / 22 | **40 / 78** | 117 / 225 |
| G1 ve G2 beklemesi sırasında sonraki aşama işi sürerse (8 yazan, G4) | 44 | **122** | 293 |

Okuma:
- **Olası durum: iç kullanım (G1) ~2 ay, herkese 3.0 (G4) ~5 ay.** Tur 3'ün insan ölçeğindeki 42–48 haftası bunun ~2 katıydı.
- G4'e kadarki olası sürenin **~yarısı (75 gün) kapı bekleme süresi.** Bunlar sahibin kendi koyduğu ölçütler: 2 hafta kullanım, 2 hafta kapalı beta, 4 hafta açık beta, kademeli dağıtım. Ajan sayısı bunları kısaltmaz. Takvimi asıl kısaltan şeyler:
  - Kapı beklerken sonraki aşamanın işine izin vermek: olası G4 150 → **122 gün**.
  - Açık beta süresini (G3: 28 gün) kısaltmak.
- 6 yerine 8 yazan, olası durumda G4'ü ~11 gün öne çekiyor.
- Kötümser sütun, her yavaşlatıcının aynı anda kötü gittiği durum. Gerçekleşmesi düşük ama editör çekirdeği ve platform işleri beklenenden zor çıkarsa bu yöne kayar.
- Kritik yolun sırası değişmedi (Tur 3 §10). Yalnız süreler değişti.

### v3'ü v2'den yavaş yapan şeyler (dürüst liste)

- **Sıfırdan Rust/GPUI.** v2 hazır bir VS Code/VSCodium tabanını genişletti: pencere, editör, terminal, eklenti yüzeyi hazırdı. v3'te pencere, ada, odak, IME, pano ve erişilebilirlik sıfırdan yazılıyor.
- **Derleme ve test döngüsü.** Rust'ta artımlı derleme saniyeler-dakikalar sürer, JS'de anında. Ajan döngüsü uzar.
- **Editör çekirdeğinin doğruluğu.** Rope, çapalar, seçmeli geri alma ve defter yeniden oynatma özellik testi ve fuzz ister. "Çalışıyor gibi" yetmez; yeniden iş oranı v2'nin %34'ünden yüksek olabilir.
- **Performans bütçeleri.** B1–B40 referans makinelerde art arda gecelerce yeşil olmalı. Bu da takvime bağlı.
- **Platform ve dağıtım.** İmza, noter, MSIX/WACK, Store incelemesi ve iOS CI kuyruğu (~50 dk) dış beklemedir.
- **Daha az örnek kod.** GPUI için ajanların gördüğü örnek, VS Code eklentilerine göre çok az.
- **v2 ölçümünün sınırları.** 6 günlük bir dönem ve tek proje; büyük kısmı mevcut koda ekleme. Sayılar kaba; G0'da S4 ve S1 denemelerinin gerçek ajan saatleriyle yeniden ayarlanmalı.

**G0'da ilk ayar:** P0 denemeleri bittiğinde her alt işin gerçek ajan-saati (başlangıç–kabul) ve düzeltme oranı ölçülür. v3 çarpanı ve madde süreleri bu ölçümle yeniden yazılır.

## 12. Tur 4: v2 eşitlik denetimi sonrası

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md ve `acceptance/v2-parity.yaml`.

**Ne değişti**
- v2'nin 142 özelliği tarandı. 77'si eksik ya da kısmiydi.
- 45 eksik özellik için **11 yeni taslak madde** açıldı:
  - P1: j7br22, btdpg3, dvvkc0, 7mbds8, 9m2nc5;
  - P2: ffpya0, va2qqd, 6b969t, 2fv6gv, m9v7bv, q80vmy.
- 32 kısmi özellik için 20 mevcut maddeye 23 ölçüt eklendi.
- Yeni maddelerin modelleri: Opus 5 (dördü acceptEdits: hesap, giriş, iş zamanlayıcısı, bilgisayar yetkileri), Sonnet 5, Haiku 1. Fable ya da DeepSeek'e yeni iş verilmedi.
- Hesap akışları §10'daki kurala göre.
- Hiçbir madde başlatılmadı; hepsi `draft: true`, `todo`.

**Sayılar (Tur 4)**
- 260 madde: 229 iş maddesi, 31 kapsayıcı.
- 41 dalga.
- Kritik yol G4'e kadar 41,0 kişi-hafta (önce 40,0). G1'e kadar 20,7 (değişmedi).
- Kritik yola giren yeni madde: `m9v7bv` (Kod alanı eşliği). Editör zincirinin sonunda, G2'nin önünde duruyor.
- 41 maddenin dalga satırı güncellendi.

**Ölçülmüş hızla takvim (§11 yöntemi, gün)**

| Senaryo | Toplam ajan-saati | G1 (8 / 6 yazar) | G2 (8 yazar) | G4 (8 / 6 yazar) |
|---|---|---|---|---|
| iyimser | 2.514 | 20 / 23 | 34 | 59 / 62 |
| **olası** | **7.004** | **58 / 69** | **99** | **153 / 164** |
| kötümser | 17.312 | 147 / 178 | 245 | 344 / 375 |

- Yalnız iş, kapı beklemesi yok (olası, 8 yazar): G1 42 gün, G4 81 gün.
- Kapı beklemesi bir sonraki fazla örtüşürse: G4 125 gün.
- Fark Tur 3b'ye göre küçük (G4 +3 gün): yeni maddelerin çoğu paralel kollarda ve kritik yolun dışında.
- Asıl yük toplam ajan-saatinde: +~300 saat, yani her hesabın haftalık kotasından pay.

**Tur 4b (seçiciler, sahip ilkesi)**
- 2 yeni taslak madde:
  - `k1szsc` Bağlantı · Yol seçimi: P2, Opus, acceptEdits, ~45 ajan-saati. Bekledikleri: 1kbrgt, c436nc, g95szh, b0ct5z. Onu bekleyenler: bykmte, 53q4cd.
  - `0tp3s2` Seçici sözleşmesi: P1, Sonnet, ~24 ajan-saati.
- 11 maddeye seçici ölçütü eklendi.
- Kritik yol değişmedi: 41,0 kişi-hafta, 41 dalga. Bu yüzden takvim yeniden yazılmadı.
- Liste planlamasıyla kontrol (olası, 8 yazar): G1 58 gün, G4 154 gün. Toplam ~7.070 ajan-saati.

**Tur 4c (limit kaydı, sahip ilkesi)**
- Yeni taslak madde `0zx3k0` "Limit kaydı": P1, Opus · acceptEdits, altay-ea → Fable @ ravenbord, ~45 ajan-saati.
  - Bekledikleri: 0tp3s2, srgfc4, g19yb1, 415m81.
  - G1'i bekletir.
- 18 maddeye "limit kaydından okunuyor" ölçütü eklendi.
- Kritik yol değişti, takvim yeniden hesaplandı:
  - Kişi-hafta ölçeğinde kritik yol 41,0 → 41,3; G1'e kadar 20,7 → 21,0. `0zx3k0` artık kritik yolda.
  - Toplam ajan-saati: 2.555 / **7.117** / 17.596 (iyimser / olası / kötümser).

| Kapı (olası) | 8 yazar | 6 yazar |
|---|---|---|
| G1 | 59 gün | 69 gün |
| G2 | 100 gün | — |
| G4 | 154 gün | 165 gün |

- G4 aralığı (iyimser–kötümser): 59–347 gün.

**Tur 4d (editörsüz Faustian, yalnız CLI ile sunucu)**

5 yeni taslak madde, hepsi CLI kolu `gwwwkc` altında:

| Id | Madde | Model · kip | Hesap → gözden geçiren | Kapı |
|---|---|---|---|---|
| j2czny | TUI | Sonnet · auto | ravenboard → Opus @ altay-ea | G2 |
| 90xbrh | Ekransız sunucu | Opus · acceptEdits | ravenboard → Fable @ altay-ea | G2 |
| 6nq8bx | Docker ekransız kabul hattı | Sonnet · auto | retrocket → Opus @ ravenboard | G2 |
| r88avc | CLI eşliği III-a | Sonnet · auto | ravenboard → Opus @ altay-ea | G1 |
| z0a793 | CLI eşliği III-b | Sonnet · auto | ravenboard → Opus @ altay-ea | G2 |

- 6 maddeye ölçüt eklendi: 5xfp0y, 460n92, ap8j9e, 2fv6gv, 73tcpn, wvzzye.
- Sayılar:
  - 268 madde: 237 iş maddesi (kapılar dahil), 31 kapsayıcı.
  - Modeller: Sonnet 114, Opus 97, Fable 13, Haiku 8, DeepSeek 5.
- Kritik yol değişti:
  - Kişi-hafta ölçeğinde G4'e kadar 41,3 → 42,3; G1'e kadar 21,0 → 21,7.
  - r88avc ve z0a793 artık kritik yolda.
- Takvim (olası, 8 / 6 yazar):
  - G1: 59 / 70 gün.
  - G2: 99 / 111 gün.
  - G4: 154 / 165 gün.
  - G4 aralığı: 59–348 gün (iyimser–kötümser).
  - Toplam ajan-saati: 2.628 / **7.319** / 18.106 (iyimser / olası / kötümser).

**Tur 4e (Docker · Git · Worktree akışı)**

Kökün altına yeni kapsayıcı **vrgd9z** açıldı ve altına 11 taslak madde eklendi:

| Alan | Madde | Faz | Model |
|---|---|---|---|
| Docker | zzkypd | P2 | Sonnet |
| Docker | e6tthf | P2 | Opus, acceptEdits |
| Docker | 6mzdqh | P3 | Opus, acceptEdits |
| Docker | by65mt | P2 | Sonnet |
| Git | c2yqgm | P2 | Sonnet |
| Git | 5szx1c | P2 | Opus, acceptEdits |
| Git | tna78z | P2 | Sonnet |
| Git | qqwtgt | P3 | Sonnet |
| Telefon | ak6fgc | P3 | Sonnet |
| Worktree | frab1w | P2 | Opus |
| Worktree | tn8v3t | P2 | Sonnet |

- **Bağlantılar:** 11 mevcut madde `dgw` bayrağıyla bağlandı, çoğaltma yapılmadı.
- **Ölçüt eklenenler:** 0tp3s2 (yeni seçiciler), 6nq8bx (ekransız hatta Docker, Git, worktree), 0zx3k0 (yeni limitler).
- **Hesap değişikliği:** retrocket'in haftalık kotası Cuma 07:00'ye kadar dolu. Bu yüzden 6nq8bx, 7mbds8, 9m2nc5 ve 0tp3s2 `claude-ravenbord` hesabına alındı.
  - Önceki turlardan retrocket'te hâlâ 18 P0, 4 D ve 22 P1 maddesi var. Bunların taşınması koordinatörün kararına bırakıldı.

**Sayılar**
- 280 madde: 248 iş maddesi (kapılar dahil), 32 kapsayıcı.
- Modeller: Sonnet 121, Opus 101, Fable 13, Haiku 8, DeepSeek 5.

**Kritik yol ve takvim**
- Kritik yol G4'e kadar 42,3 → 44,0 kişi-hafta; tna78z kritik yolda. 42 dalga.
- Olası senaryo:

| Kapı | 8 yazarla | 6 yazarla |
|---|---|---|
| G1 | 59 gün | 70 gün |
| G2 | 103 gün | — |
| G4 | 157 gün | 169 gün |

- Toplam ajan-saati: iyimser 2.762, **olası 7.686**, kötümser 19.022.

**Tur 4g (hub dili kararı)**
- Hakem kararı uygulandı: alfa Node SEA hub ile çıkar, Rust hub paralel yazılır, geçiş tek seferdir.
- Yeni maddeler:

| Id | Madde | Faz | Model · kip | Hesap → gözden geçiren | Bekledikleri | Bekleyenler |
|---|---|---|---|---|---|---|
| `w0mzyq` | Kâhin düzeneği | P0 | Opus · auto | altay-ea → Fable @ ravenbord | nbhdjh | G0 ve j66e58 |
| `2mwct1` | Rust hub iskeleti ve paralel port | P1 | Opus · auto | altay-ea → Fable @ Altay Gmail | — | hx3jx4 |
| `hx3jx4` | Gölge çalışma | P2 | Opus | altay-ea → Fable @ Altay Gmail | 2mwct1 | prjv9c |
| `prjv9c` | Kapı H: hub geçişi | — | Fable · plan | altay-ea → Opus @ ravenbord | hx3jx4 | 638v8a |

- 2mwct1 ve hx3jx4 kritik yol dışında kalır ve hiçbir faz kapısını bekletmez. Gözden geçirenleri editör akışının gözden geçiren hesabı değildir.
- `638v8a` artık "geçişin yayını ve Node hub'ın kaldırılması" maddesidir ve prjv9c'yi bekler.
- Kritik yol değişmedi.
