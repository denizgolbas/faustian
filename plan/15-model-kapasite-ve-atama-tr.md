# 15 · Model kapasitesi ve iş ataması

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
| DeepSeek (OpenCode hesabı "Retrocket") | Retrocket WORK | ücretsiz model, bakiye gerekmez | — | — |
| ~~Codex (ChatGPT Plus)~~ | Orbitmice | kullanılmıyor (başka grup) | — | — |
| ~~Antigravity~~ | Orbitmice | kullanılmıyor (başka grup) | — | — |

- Kotanın mutlak büyüklüğü (bir hesap haftada kaç token) **bilinmiyor**. Faustian yalnız yüzde gösteriyor.
- retrocket'in Fable kotası %0 ama genel haftalık kota dolu. Bu durumda Fable'ın çalışıp çalışmadığı **bilinmiyor**. Cuma sabahı sıfırlanınca sorun kalmıyor.
- DeepSeek, Faustian'da "Retrocket" adlı OpenCode hesabıyla, Retrocket WORK grubunda eklendi (24 Aralık 2026). Model sorun çıkarırsa yedek **Haiku 5.5**.
- `faustian` CLI bu makinede kurulu değil. Sayılar Faustian'ın MCP hesap listesinden alındı.

## 2. Modeller

Göreli maliyet için API fiyatlarını vekil olarak kullandık: Fable $8/$40, Opus $4/$20, Sonnet $2/$10, Haiku $0,10/$0,50 (milyon token başına). Abonelik kotası aynı oranda harcanır mı, **bilinmiyor**. Tablo yalnız sıralamayı gösterir.

| Model | Bu projede güçlü yanı | Zayıf yanı | Hız | Kota maliyeti (göreli, tahmin) | Aldığı işler |
|---|---|---|---|---|---|
| **Fable 5.2** | En güçlü model. Uzun, çok adımlı mimari işler: editör çekirdeği (rope, geri alma, defter), protokol temeli, kapı raporları. En sıkı gözden geçiren. | Ayrı ve sınırlı haftalık kota. Uzun turlar, yavaş. Kısa ve basit işte israf. | yavaş | 2× Opus, ama **ayrı kota** | 12 iş: S4, S4-b, protokol crate'leri, faustiand, inceleme defteri, tampon M1, yeniden oynatma, 5 kapı raporu. Ayrıca 28 kritik gözden geçirme. |
| **Opus 5.5** | Rust/GPUI, hub mimarisi, güvenlik (imzalama, güncelleyici, soket), ilk tasarım, zor UI denemeleri. Güvenilir varsayılan. | Sonnet'ten pahalı. Mekanik işte gereksiz. | orta | 1× (birim) | 50 iş (12'si ses ve bağlantı). Ayrıca 88 gözden geçirme (Sonnet ve Fable işlerinin çoğu). |
| **Sonnet 5.5** | Gündelik kod: CLI komutları, hub/TS, ekranlar, testler, paketleme, Expo. Hızlı ve iyi. | Yeni mimaride ve ince güvenlik kararlarında Opus'un gerisinde (tahmin). | hızlı | ½ Opus | 76 iş (10'u ses ve bağlantı). Ayrıca Opus işlerinin bir kısmı ve bütün Haiku/DeepSeek işleri için gözden geçirme (32). |
| **Haiku 5.5** | Çok ucuz. İskelet listeler, ekran görüntüleri, gramer ve lisans listeleri, çeviri, duman testleri. DeepSeek'in yedeği. | Zayıf akıl yürütme. Mimari, güvenlik ve çekirdek işe verilmez. | çok hızlı | ~1/20 Sonnet | 7 iş |
| **DeepSeek V4.1 Flash Free** (OpenCode, `opencode/deepseek-v4.1-flash-free`) | Ücretsiz, küçük işte neredeyse sınırsız. Dal ve çalışma ağacı temizliği, rebase/merge düzeni, CHANGELOG, sürüm notları, sürüm numarası, fmt/lint, basit belge. | Akıl yürütmesi en zayıf model. **Mimari, güvenlik ve editör çekirdeğinde asla kullanılmaz.** Çıktısını her zaman bir Claude modeli okur. | hızlı | 0 $ | 5 bakım işi (her aşamaya bir tane) |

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
| Bakım | DeepSeek (OpenCode "Retrocket", WORK) → yedek Haiku @ Altay Gmail | Sonnet @ retrocket |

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
