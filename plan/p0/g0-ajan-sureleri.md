# P0 alt işlerinin gerçek süreleri (G0 için ilk ayar)

1 Ocak 2027, pekyk9 (G0 kapanış denetimi), cfurxf. plan/15 §11 şunu istiyor: "P0 denemeleri bittiğinde her alt işin
gerçek ajan-saati (başlangıç–kabul) ölçülür." Bu dosya o ölçüm. plan/20'nin "G0 kararı" bölümü buna dayanıyor.

## Nasıl ölçüldü

- Kaynak: `.faustian/project/items/<id>.log.jsonl`. Dosyalar yalnız okundu.
- Kapsam: 37fmyg (P0) altında, durumu `done` ya da `accepted` olan ve `## Atama` satırında "ajan ~X saat"
  tahmini bulunan 27 madde.
- **Başlangıç:** durumun `running` olduğu ilk kayıt. Bu, durum alanını "başladı" ya da "devralındı" notuyla
  değiştiren düzenleme ya da ilk günlerdeki geçersiz `doing` durumu da olabilir.
- **İlk teslim:** başlangıçtan sonra `pr` alanının ya da durumun (`toReview`, `done`, `accepted`) değiştiği ilk
  kayıt. Bu, yazanın işi bitirip PR'ı açtığı an.
- **Kapanış:** son `done` ya da `accepted` kaydı.
- Süreler duvar saatidir, ajan sayısıyla çarpılmadı.
- Tahmin: maddenin plan/15 Tur 3b satırı. Bu satır CI ve inceleme payını da içeriyor.

## Sonuç

| | Ortanca | p75 | Toplam |
|---|---:|---:|---:|
| Tahmin (ajan-saat) | 20 sa | — | 861 sa |
| Başlangıç → ilk teslim | 2,0 sa | 3,7 sa | 160 sa |
| Başlangıç → kapanış | 97 sa | — | — |

- İlk teslim, tahminin ortancada **%6,5'i**. 27 maddenin 24'ü iyimser alt sınırın da altında.
- Kapanış, tahminin ortancada **2,2 katı**. 27 maddenin 14'ü tahmini aşıyor.
- Aradaki farkın çoğu yazma değil, bekleme:
  - bağımsız inceleme ve düzeltme turu;
  - CI, özellikle macOS kuyruğu;
  - kabul. 24 Aralık'ta başlayan maddelerin çoğu 29 Aralık'ta, sahip onayları koordinatöre devredilince toplu
    kabul edildi. ~110–136 saatlik kapanışlar buradan geliyor.
- P0'ın takvimi: ilk başlangıç 24 Aralık 13:11, son kabul 30 Aralık, G0 kararı 1 Ocak. Yani **8 gün**.
  plan/00'ın emek tablosunda P0 "3–3,5 ay" (insan ölçeği) yazıyor.
- plan/15 §11'in "madde başına ek süre" varsayımı (olası 3 sa) kabul beklemesini karşılamıyor. Yazma süresi
  varsayımı ise çok kötümser.
- Sınır: 27 madde, tek dönem ve çoğu deneme. Deneme kodu üretim kodundan kısa; P1 maddeleri daha uzun
  sürebilir. Düzeltme oranı ölçülmedi, çünkü PR başlıkları "fix" ayrımını güvenilir biçimde taşımıyor.

## Madde madde

"Teslim" ve "kapanış" başlangıçtan bu yana geçen saattir.

| Madde | Başlık | Tahmin sa (aralık) | Teslim sa | Kapanış sa |
|---|---|---:|---:|---:|
| 2f13h8 | Ses · Deneme S16: yerel ses yığını (sahibin sesi ve kulaklığı) | 50,0 (17,0–123,0) | 5,1 | 5,1 |
| nbhdjh | Deneme S5: uygulama paketinde Node hub ve Rust faustian-mcp | 33,0 (12,0–80,0) | 2,6 | 6,8 |
| q2xhk8 | Bağlantı · Deneme S17: iroh ile faustian-net ve Expo modülü | 50,0 (17,0–123,0) | 3,7 | 5,2 |
| gnqk3g | GPUI sürümünü sabitle; 6 hedefte merhaba penceresi | 10,0 (4,0–21,0) | 0,7 | 119,5 |
| 7yk7kf | Proje koşucusu: maddedeki model/efor/kip alanlarıyla ajan başlatma | 30,0 (12,0–70,0) | 0,1 | 119,3 |
| 7sveb0 | Deneme S12: ölçüm düzeneği, v2 temel ölçümü ve referans makineler | 24,0 (9,0–59,0) | 2,5 | 119,3 |
| gqmexy | Deneme deposunda kod_* çalışma alanını kur, gpui_sum_tree'yi içe al, cargo- | 10,0 (4,0–21,0) | 0,2 | 119,3 |
| wbs1te | Deneme: sürdürülebilir güncelleyici, dosya başına delta ve çökme yakalama | 43,0 (16,0–107,0) | 2,8 | 121,9 |
| y92dkr | Deneme S8: imzalı yayın hattı | 63,0 (22,0–156,0) | 2,0 | 3,6 |
| sf8c2j | Deneme S7: CDP ile ajan tarayıcısı | 13,0 (5,0–32,0) | 1,6 | 2,1 |
| 6gk242 | kod_rope: parçalı rope, TextSummary, bayt/karakter/UTF-16/satır dönüşümleri | 20,0 (7,0–48,0) | 1,4 | 117,3 |
| 2n1p85 | Deneme S9: MSIX breakaway | 26,0 (10,0–64,0) | 1,3 | 2,0 |
| 615h7m | Test T-0.2: GPUI başsız (headless) çizim yanıtı | 13,0 (5,0–32,0) | 0,7 | 1,9 |
| a155pd | Linux ada barındırıcısı (X11 çocuk + XWayland kipi) | 20,0 (7,0–48,0) | 0,8 | 116,7 |
| 4q2zwf | Windows ada barındırıcısı (WebView2) | 20,0 (7,0–48,0) | 0,7 | 116,7 |
| esk68f | macOS ada barındırıcısı (WKWebView, özel şema, köprü v0) | 20,0 (7,0–48,0) | 0,4 | 116,6 |
| tfpc7q | Deneme S10: simülatör kareleri GPU dokusu olarak | 13,0 (5,0–32,0) | 96,8 | 116,5 |
| n1h102 | Deneme S11: Türkçe ve CJK yazma | 13,0 (5,0–32,0) | 0,2 | 0,5 |
| w0mzyq | Kâhin düzeneği: v2 kara kutu hub testleri değiştirilmeden `--hub=node/rust` | 24,0 (9,0–59,0) | 1,9 | 2,9 |
| vpqs1k | kod_text: fragment ağacı, Anchor, yazar etiketli işlemler, Lamport saati | 50,0 (17,0–123,0) | 1,9 | 136,3 |
| zna5th | Deneme S2: GPUI ile ekran okuyucu | 83,0 (30,0–210,0) | 2,9 | 4,5 |
| jb9f44 | Ölçüm takımı: criterion + komut sayımı, 04 §8 listesi | 20,0 (7,0–48,0) | 3,8 | 110,2 |
| wqeph2 | Köprü v0: zarf, hello/init/ready/ping, CSP, gezinme engeli | 20,0 (7,0–48,0) | 4,1 | 12,1 |
| wsy7bt | WPE WebKit dmabuf → GPUI dokusu denemesi (Wayland) | 50,0 (17,0–123,0) | 2,0 | 109,7 |
| psd1cs | Deneme S3: bugünkü kabuk ve altı sohbet, bölme başına ayrı web görünümünde | 113,0 (39,0–285,0) | 3,4 | 5,2 |
| 8vqsp0 | Dondurma: anlık görüntü önbelleği, ada üstünde yerel açılır pencere | 10,0 (4,0–21,0) | 6,8 | 7,2 |
| h5mf9j | Odak devri: focus.enter/leave, ayrılmış kısayollar, F6 | 20,0 (7,0–48,0) | 9,0 | 97,5 |

- 7yk7kf: başlangıç ile ilk teslim arasında birkaç dakika var; yazan, durumu PR'la neredeyse aynı anda
  değiştirmiş.
- Kapanışı ~110–136 saat olanlar 29–30 Aralık'taki toplu kabulü bekledi. Kapanışı kısa olanlar birleşince
  (`done`) ya da incelemeden hemen sonra kapandı.

## Yeniden tahmin (plan düzeyinde)

1 Ocak 2027, cfurxf. plan/15 §11–12'nin takvimi, yukarıdaki ölçümle yeniden hesaplandı. Madde dosyalarındaki
"ajan ~X saat" satırları değişmedi; oran bütün plana uygulanır. Hesap G0'dan (1 Ocak) başlar.

### Girdiler

| | İyimser | Olası | Kötümser | Kaynak |
|---|---:|---:|---:|---|
| Yazma oranı (gerçek süre / plan/15 tahmini) | 0,065 | 0,19 | 0,45 | P0 ölçümü: ortanca, toplam oranı (160 / 861), p90 |
| Dalga başına kabul beklemesi | 2,7 sa | 8,1 sa | 53 sa | P0 ölçümü, ilk teslimden kapanışa (29 madde) |
| Etkin gün (ajan başına) | 18 sa | 14 sa | 12 sa | plan/15 §11 |
| Kapı beklemeleri (D-G, G1–G4) | 36 gün | 72 gün | 110 gün | plan/15 §11, değişmedi |

- Kalan iş: tahmini olan 188 açık madde, toplam **6.080 ajan-saati** (aralık 2.170–14.996). 231 açık maddenin 43'ünde
  tahmin yok; hesapta değiller.
- Paralel ajan: 9.
- Kabul beklemesinin dağılımı ikiye ayrılıyor. 29 P0 maddesinin 16'sı 24 saatten kısa bekledi (ortalama 2,7 sa,
  koordinatörün incelemesi). 13'ü 24 saatten uzun bekledi (ortanca 116 sa). Bunlar sahibin kabulünü bekledi; sahip
  onaylarını 29 Aralık'ta koordinatöre devredince toplu kabul edildiler. Ortanca 8,1 sa, ortalama 53 sa.
  Kötümser sütun, sahibin kabulünün yeniden yolda olduğu durum.

### Yöntem

- **Yazma:** her dalga, ya en uzun maddesi kadar sürer ya da 9 ajanın kapasitesi kadar; hangisi uzunsa. Süre =
  tahmin × oran.
- **Kabul:** her dalga bir sonrakinden önce bir kez kabul bekler. Dalga sayısı × dalga başına bekleme.
- **Kapı:** plan/15'in kapı beklemeleri (2 hafta kullanım, betalar, kademeli dağıtım). Bunlar ajan hızıyla
  kısalmaz.
- G1'e kadar 13 dalga (P1'in son dalgası 22). G4'e kadar 32 dalga (P4'ün son dalgası 41).

### Sonuç (takvim günü, 1 Ocak 2027'den)

| | İyimser | **Olası** | Kötümser |
|---|---:|---:|---:|
| Yazma, ajan-saati (6.080 × oran) | 395 | **1.131** | 2.736 |
| **G1** · yazma | 1,8 | **5,2** | 13,1 |
| G1 · kabul beklemesi (13 dalga) | 1,5 | **4,4** | 28,7 |
| G1 · kapı beklemesi (D-G + G1) | 8 | **16** | 26 |
| **G1 toplam** | **11 gün** | **26 gün (~4 hafta)** | **68 gün** |
| **G4** · yazma | 3,8 | **11,4** | 28,6 |
| G4 · kabul beklemesi (32 dalga) | 3,6 | **10,8** | 70,7 |
| G4 · kapı beklemesi (D-G + G1…G4) | 36 | **72** | 110 |
| **G4 toplam** | **43 gün** | **94 gün (~3 ay)** | **209 gün** |

Karşılaştırma: plan/15 §12 (Tur 4, 8 yazan) olası G1'i 58 gün, G4'ü 153 gün buluyordu.

Okuma:
- **Olası durumda G1 ~4 hafta, G4 ~3 ay.** Tur 4'ün olası sayısının G1'de ~%45'i, G4'te ~%60'ı.
- **Yazma artık takvimin küçük parçası.** Olası G4'ün 11 günü yazma, 11 günü kabul beklemesi, 72 günü kapı
  beklemesi.
- **Kabul beklemesi yazma kadar tutuyor.** Kötümser durumda, yani sahibin kabulü yeniden yolda olursa, G4'te
  yazmanın 2,5 katı (71 gün). Takvimi en çok kısaltan şey, kabulün koordinatörde kalması.
- Kapı beklemeleri sahibin ölçütleri (plan/15 §11). Kısaltmanın tek yolu onları değiştirmek. Örneğin G3'ün 4
  haftalık açık betası tek başına olası G4'ün ~%30'u.

Sınırlar:
- Oran 27 P0 maddesinden. Bunların çoğu deneme; üretim kodu daha uzun sürebilir. Kötümser oran (p90) bunun
  için.
- Kritik yol dalga sırasıyla yaklaşık alındı; madde madde bağımlılık çizilmedi.
- Dalgasız 28 madde (941 sa) yalnız toplam kapasiteye girdi.
- İlk teslimden sonraki inceleme ve düzeltme turları kabul beklemesinin içinde sayıldı. Ayrı bir düzeltme oranı
  ölçülmedi.
