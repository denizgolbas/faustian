# 14 · Sesli mod ve kopmayan bağlantı (iki yeni akış)

*24 Aralık 2026. Yalnız plan; hiçbir şey başlamadı. Kaynaklar: `arastirma-ses/01–03`, `arastirma-baglanti/01`, `13-sahip-kararlari.md`, `tartisma/hakem-karari.md`. Projedeki taslak maddeler: "Ses · …" ve "Bağlantı · …" akışları.*

## Beş satırda

1. **Ses:** Sahip kulaklık takar, Türkçe konuşur. Faustian ajanların ne bitirdiğini ve ne istediğini söyler, izin kartlarını sesle sorar. "Tekrar sor" ve "anlamadım" her an çalışır. Belirsiz cevapla **hiçbir işlem yapılmaz**, soru da hiç kaybolmaz.
2. **Yalnız ücretsiz:** Ses tamamen cihazda işlenir (Apple dikte, whisper.cpp, Vosk, sistem sesleri). Bağlantıda yalnız LAN, n0'ın ücretsiz iroh röleleri ve Cloudflare'in ücretsiz katmanı kullanılır. Aylık maliyet **0 $**.
3. **Mimari:** PC'de tek bir beyin var: `faustian-voice`, hub'ın `voice` rollü istemcisi. Ses uçları (PC kulaklığı, telefon) yalnız duyar ve konuşur. Ağda `faustian-net` (iroh) taşır; v2'nin şifreli WSS rölesi yedekte kalır.
4. **Güvenlik:** dört kat (T0–T3), 13'e ve hakem kararına uygun. Sahibe yeni soru yok. Sesle verilen her karar denetim günlüğüne yazılır.
5. **Emek:** Ses ~5 ka, Bağlantı ~3 ka, toplam ~8 ka (plan ~65 → ~73 ka). Ses işleri P0 denemesiyle başlar, telefon P3'te gelir. v2 prototipleri (`feature/voice-prototype`, `feature/never-drop`) P0 denemelerinin girdisidir.

## 1. Kararlar

| # | Karar | Neden |
|---|---|---|
| K1 | **Yalnız ücretsiz yöntemler** (sahibin ek kararı, 13'e yazıldı). Ses yerelde işlenir. Bağlantı: LAN, n0 açık röleleri, Cloudflare Workers ücretsiz planı (`*.workers.dev`). Ücretli plan gerektiren hiçbir şey seçilmez. | Sahibin kuralı |
| K2 | Bulut ses servisleri (Soniox, Deepgram, Azure, ElevenLabs, OpenAI/Gemini gerçek zamanlı) **kullanılmaz**. Araştırmada adları geçer, o kadar. | K1 |
| K3 | **Tek beyin, birden çok ses ucu.** Anlam, kuyruk ve güvenlik PC'deki `faustian-voice`'ta durur. Uçlar yalnız ses alır ve verir. | Uç değişince bir şey kaybolmaz (02 §5.3) |
| K4 | **Telefon ucu önce metin taşır:** STT ve TTS telefonda yapılır, hub'a metin ve güven puanı gider. Telefonun Türkçe dikte motoru P0 testinde yetersiz kalırsa, P3'te Opus sesi iroh üstünden PC'ye gider ve PC'deki motor çalışır. | 01 ile 03'ü uzlaştırır; ağda küçük ve gizli veri taşınır |
| K5 | **Varsayılan bas-konuş.** Mikrofon yalnız tuşla, kısayolla ya da Faustian soru sorduktan sonraki 8 sn'lik cevap penceresinde açılır. Sürekli açık mikrofon yok. Uyandırma kelimesi isteğe bağlıdır ve sonra gelir. | Gürültü, gizlilik, App Store 2.5.4 |
| K6 | **Güvenlik kelimeleri yalnız sabit gramerden anlaşılır:** onayla, evet, reddet, hayır, sonra, tekrar, anlamadım, dur, iptal. İki motor (Vosk gramer + ana STT) aynı sonucu vermeli. LLM bu kelimelere hiç dokunmaz. | Sahibin 3. önceliği |
| K7 | **LLM gerekmez.** Bitti ve izin cümleleri şablondan gelir. Serbest komut ve "ne oldu" özeti isteğe bağlıdır, varsayılan kapalıdır (§7 S3). | K1, hız, istem enjeksiyonu |
| K8 | **Röle v2 betalarında** (13'teki ek karar). v3'te iroh tabanlı `faustian-net` gelir, WSS röle UDP kapalı ağlar için yedek kalır. | Konum değişse de bağlantı kopmasın |
| K9 | Telefon el sıkışması v2 (ileri gizlilik) **röle ve iroh yolunda zorunlu**, LAN'da isteğe bağlı. Bu, ana plandaki 37. sorunun ("asla zorunlu değil") yalnız LAN için geçerli kalması demektir. | Röle şifreli trafiği kaydedebilir |

## 2. Mimari

```
 kulaklık @ PC ──USB alıcı / BT──┐
                                 ▼
 ┌──────────── faustiand (PC) ────────────────────────────────────────────────┐
 │ faustian-voice (Rust yardımcı; faustian-term / faustian-mcp deseni)        │
 │  PC ses ucu: cpal · AEC (WebRTC APM) · RNNoise · Silero VAD · Smart Turn  │
 │  STT: Apple dikte | whisper.cpp · kapalı küme: Vosk gramer · TTS: sistem  │
 │  beyin: gramer → (isteğe bağlı LLM) → güvenlik kapısı → hub işlemi        │
 │         durum makinesi · söz kuyruğu · bekleyen sorular · uç kirası       │
 │        │ hub.sock, protokol 4, rol "voice" (süreç ağacı denetimli)        │
 │ Node hub: olaylar · kartlar (risk sınıfı) · tur özeti · dikkat · teslim   │
 │        │ yerel soket                                                      │
 │ faustian-net (Rust, iroh 1.0): LAN keşfi → delik açma → iroh-relay (443)  │
 │        └─ yedek: giden WSS → Cloudflare Worker + Durable Object (ücretsiz) │
 └────────┬───────────────────────────────────────────────────────────────────┘
          │ uçtan uca şifreli kanal; oturum katmanı sid/seq/ack/cid + resume
 ┌────────▼───────────────────────┐
 │ Telefon (Expo) ses ucu          │  iOS: AVAudioSession playAndRecord + voiceChat,
 │ STT/TTS cihazda, metin + güven  │       Live Activity düğmeleri; Android: FGS microphone
 │ modules/faustian-net (iroh-ffi) │  kulaklık @ telefon (HFP / LE Audio)
 └─────────────────────────────────┘
```

- **`faustian-voice`:** `faustiand` ile birlikte yaşar, uygulama kapalıyken de çalışır. Ses kipi kapalıyken hiç çalışmaz. CLI gibi `hello` ile bağlanır ve `events.subscribe` ile `ask`, `ask.resolved`, `chat.state`, `turn.end`, `item.ask`, `job.end` ve `limit` olaylarına abone olur. Kopunca `seq` ile kaldığı yerden devam eder (HUB-19).
- **`voice` rolünün yetkileri:** read, message, start, permissions, items. Olmayanlar: control, Docker'ın yıkıcı katı, `device erase`, terminale yazma. Bağlanan süreç bir ajanın süreç ağacındaysa hub rolü reddeder (karar 3).
- **Hub'a eklenenler:** tur sonu özeti (`turn.end.summary`, LLM'siz), kartta risk sınıfı (T1/T2/T3) ve kısa başlık, dikkat durumu (`attention.get/set`), bildirim yönlendirici ve teslim kaydı (`notice.ack`). Her yeni işlemin bir CLI komutu var: `faustian voice …` ve `faustian attention` (`ops_coverage`).
- **Uç kirası:** Mikrofonu aynı anda yalnız bir uç tutar. Kira değişince konuşma, onaylanmamış ilk cümleden sürer. Komut yarım sesle asla çalışmaz. iOS'ta telefona geçmek için bir dokunuş gerekir (Live Activity düğmesi).
- **Bağlantı katmanları:** *yol* (LAN, iroh, WSS röle; değişebilir), *kanal* (uçtan uca şifre, her bağlantıda yeniden kurulur), *oturum* (`sid` + `seq`, bağlantıdan uzun yaşar). Kullanıcı yalnız oturumu görür: 4 sn'den kısa kopuşta hiçbir şey göstermez.

## 3. Önerilen yığın (hepsi ücretsiz)

| Parça | PC | Telefon |
|---|---|---|
| Tetik | Bas-konuş: `global-hotkey` (Wayland'de XDG portalı), kulaklık medya tuşu, AirPods susturma hareketi | Kulaklık tuşu, Live Activity / bildirim düğmesi |
| Ön işleme | İşletim sisteminin ses işlemesi, WebRTC APM (AEC); Silero VAD; Smart Turn v3.2. RNNoise (`nnnoiseless`) STT önünde **varsayılan kapalı**: S16'da hiçbir motora kazanç vermedi. DeepFilterNet3 denenmedi | iOS ses işleme birimi + Voice Isolation önerisi; Android `VOICE_COMMUNICATION` |
| Açık dikte | macOS: Apple `DictationTranscriber` (cihaz üstü tr-TR, ölçüldü). Windows/Linux: whisper.cpp + large-v3-turbo (MIT), Türkçe ince ayarlı model lisansı uygunsa | iOS: `DictationTranscriber` (iPhone'da doğrulanacak). Android: yalnız cihaz üstü tanıma (ML Kit GenAI tr-TR beta ya da `createOnDeviceSpeechRecognizer`) |
| Kapalı küme | Vosk small-tr gramer kipi (35 MB, Apache-2.0) | Aynı |
| Terim listesi | `contextualStrings` / whisper `initial_prompt`: ajan adları, proje ve dal adları, merge, commit, push, PR, build, test… + ek normalizasyonu (PR'ı, push'la) | Aynı |
| Konuşmacı | Yakın mikrofon kapısı (enerji + VAD) her zaman. Yazma işlerinde sherpa-onnx konuşmacı gömmesi (açık lisans), yalnız zayıf işaret olarak | — |
| TTS | macOS: Yelda (geliştirilmiş sürüm). Windows: yerleşik Türkçe ses. Linux: speech-dispatcher üstünden sistem sesi | Sistem TTS'i |
| Kullanılmayanlar | Piper tr_TR ve XTTS (ticari olmayan lisans), Picovoice (ticari anahtar), bütün bulut STT/TTS ve gerçek zamanlı API'ler | |

**Bedeli:** Ses robotik olabilir. Whisper gerçek akış yapmaz (0,5–1 sn ek gecikme). Gürültüde doğruluk bulutun gerisinde kalır. Bunu dört şey karşılar: iyi mikrofon (USB alıcılı boom kulaklık ya da AirPods Pro), kapalı küme, iki motorun uyuşması ve "belirsizse işlem yok" kuralı. Modeller pakette gelmez, ses kipi ilk açılınca indirilir (B18 değişmez).

## 4. Güvenlik katları (13 ve hakem kararıyla uyumlu)

| Kat | Örnek | Ses kuralı |
|---|---|---|
| **T0 okuma** | özetle, ne oldu, son hatayı oku | Onay yok. |
| **T1 iç, geri alınabilir** | sıradan izin kartı, ajana mesaj, ajan aç/durdur, yerel commit, değişiklik kabulü (hassas dosyalar hariç) | Sorunun kendisi onaydır, ikinci soru yok (hakem ilkesi 2). Sonra tek kelime: "Verdim." Mesaj 2 sn içinde "dur" ile geri alınır. |
| **T2 dışa dönük** | push, PR, main'e merge, riskli kart (zorla push, `rm -rf`, deploy), "hepsine evet", otomatik kabulü açmak | Faustian işi geri okur, sahip **okuma bittikten sonra** ayrı bir "evet" der. Okuma sırasında söylenen "evet" sayılmaz. Ekranda tek tıklık iş seste de tek "evet"tir; geri okuma yanlış duymaya karşıdır, ek soru değildir. Otomatik kabul sesle açılırsa masaüstüne bildirim gider ve denetim günlüğüne yazılır (telefon kuralıyla aynı). |
| **T3 yıkıcı, para, sürüm** | sürüm yayını, Docker silme, `device erase`, veri silme, **hassas dosya değişikliği** | Ses yapamaz. Faustian "Ekrana / telefona bıraktım" der. Kart orada her zamanki gibi durur, biyometri istenmez (13'te biyometri yalnız terminale yazmada). |

Değişmeyen sınırlar: ajan sahip kılığına giremez (`voice` rolü süreç ağacıyla korunur). Ajan metni komut ayrıştırıcısına girmez; özetleyici ajan metnini görür ama işlem öneremez. Hassas dosyalar her zaman bekler. Sesle terminale yazılmaz. Kartın riskini hub belirler, ses istemcisi düşüremez. Ham ses saklanmaz. Karar `decidedBy: {client: "voice", transcript, güven}` olarak yalnız yerel denetim günlüğüne yazılır ve panodaki "son 24 saatte uzaktan yapılanlar" listesinde görünür. **Bir öğe tek kanaldan gider:** sesle duyulan öğe için telefon bildirimi gitmez, duyulmayan öğe 10 dk sonra tek bildirim olur. **Sahibe yeni soru yok.** Mikrofon izni işletim sisteminin kendi istemidir; ses kipi ilk açılınca tek bir bilgi cümlesi söylenir.

**Bağlantı güvenliği:** Röle yalnız şifreli çerçeve, IP, boyut ve zaman görür; kayıt tutmaz. Hub hiç dinlemez, dışarı bağlanır. iroh bir UDP soketi açar ama yalnız eşli anahtarlardan gelen doğrulanmış QUIC'i kabul eder. Bu bir TCP dinlemesi değildir; 13 §5'e not olarak düşülür. Kayıp telefonda iptal, rölede posta kutusunu siler ve iroh `EndpointId`'sini reddeder (≤ 2 sn). 90 gün kuralı ve yeni cihaz bildirimi aynen geçerli.

## 5. Ücretsiz katman sınırları ve sınıra gelince ne olur

| Yol | Sınır | Sınıra gelince |
|---|---|---|
| LAN | Yok | — |
| n0 açık iroh röleleri | Ücretsiz ama hız sınırlı, üretim için tasarlanmamış | Doğrudan yol (delik açma, ağların ~9/10'u) etkilenmez. Röle gerekiyorsa WSS röleye düşülür. |
| Cloudflare Workers Free + Durable Objects | Hesap başına günde 100.000 istek; gelen WS mesajı 20:1 sayılır (~2 milyon mesaj/gün). DO süresi günlük sınırlı, hibernation ile boşta harcanmaz. Kesin sayılar BAG-09'da ölçülüp yazılır. | O gün röle hata verir (UTC 00:00'da sıfırlanır). Telefon LAN ve iroh ile sürer. Durum satırında "uzak bağlantı bugün sınırda" yazar, bildirim gitmez. Hub kullanımı sayar; %80'de panoda rozet çıkar. Cihaz başına 2 GB/gün sınırı vardır. |
| APNs / FCM push | Ücretsiz | — |
| Kullanıcı sayısı artınca | Tek hesabın kotası paylaşılır | "Kendi ücretsiz Worker'ını kur" düğmesi: her kullanıcı kendi kotasını kullanır. Ücretli plana geçilmez. |

## 6. Bütçeler (09'a B30–B40 olarak eklendi)

| # | Ölçü | Hedef | Kapı mı |
|---|---|---|---|
| B30 | Ajan bitti (`turn.end`) → kulakta ilk ses, PC | p50 ≤ 1,5 sn, p95 ≤ 3 sn | Ses kapısı (P1 sonu) |
| B31 | İzin kartı → kulakta ilk ses, PC | p50 ≤ 1,0 sn, p95 ≤ 2,5 sn | Ses kapısı |
| B32 | Söz bitti → sonuç: kapalı küme / gramer komutu / LLM | p95 ≤ 0,8 / ≤ 1,8 / ≤ 3 sn | hedef |
| B33 | Barge-in: sahip konuşmaya başladı → ses sustu | ≤ 300 ms | hedef |
| **B34** | Yanlış işlem T2–T3; kaybolan soru; aynı öğe için ses + telefon bildirimi | **0; 0; 0** (T1 ≤ 1/1000) | **G2 kapısı** |
| B35 | İlk denemede başarı, 200 sözlük set (S16), SNR kulaklık mikrofonunda. **B35a cevaplar** (kapalı küme, iki motor kuralı): sessiz / kafe 10 dB / sessizde bir "tekrar" ile. **B35b komutlar**: aynı üç koşul. Kafe 5 dB'de hedef yok: ses kipi kalabalık kipine geçer | a ≥ %95 / ≥ %75 / ≥ %97; b ≥ %85 / ≥ %50 / ≥ %90 | hedef. S16'da yerel yığınla ölçülen (yapay ses): a 94,6 / 73,9 / 95,7; b 71,3 / 35,2 / 73,1; 5 dB'de 35,9 / 9,3. Sahibin kaydıyla yeniden bakılır (`spikes/2f13h8/RAPOR.md`) |
| B36 | `faustian-voice` beklerken (VAD + Vosk): işlemci / bellek (STT modeli ayrı raporlanır); ses kipi kapalıyken | ≤ %3 bir çekirdek / ≤ 150 MB; 0 | hedef (B13–B14 dışında) |
| B37 | Telefon ucu: bitti → kulakta ses | p95 ≤ 3,5 sn | G3 kapısı |
| **B38** | Kopuşta oturum: 30 sn kopuklukta üretilen 500 olay; 4 sn'den kısa kopuşta ekranda iz | **kayıp 0**; iz yok | **G2 kapısı** |
| B39 | Wi-Fi → hücresel, telefon ön planda: akan metindeki boşluk (iroh / WSS röle); uyanıştan sonra bağlanma | ≤ 300 ms / ≤ 1,5 sn; ≤ 5 sn | G3 kapısı |
| B40 | Ses taşıması: ağ geçişinde duyulan boşluk (iroh / WSS) | ≤ 300 ms / ≤ 1,5 sn | hedef |

## 7. Aşamalar ve kapılar

- **v2 (şimdi, paralel):** `feature/voice-prototype` (SES-V0: CLI yoklama, `say -v Yelda`, yerel STT, sabit gramer) ve `feature/never-drop` (BAG-01…08 "kopma görünmesin", sonra BAG-09…12 röle ve el sıkışma v2). Çıktıları gerçek Türkçe söz örnekleri, B30/B31/B35 ilk değerleri ve geçiş ölçümleri (BAG-13).
- **P0:** S16 ses denemesi (sahibin sesi ve kulaklığı, 200 cümle, kafe gürültüsü; Apple dikte / whisper.cpp / Vosk; RNNoise açık ve kapalı; HFP geçiş boşluğu; yardımcı süreçte macOS mikrofon izni). S17 iroh denemesi (20 gerçek ağ çifti, Expo modülü). **G0'a ek:** yerel yığın seçildi ve B35 yeniden yazıldı; iroh için geç/geçme yanıtı var.
- **P1:** `faustian-voice`, hub eklemeleri, PC ses ucu, yerel yığın ve gürültü katmanları, üç öncelik, güvenlik katları, gramer, kalabalık kipi, ölçüm. Bağlantıda: v2 bağlantı paketi v3 hub'a taşınır, protokol 4'te `resume`, `faustian-net` üretime çıkar. **Ses kapısı (G1'e ek):** sahip sesli modu 2 hafta kullandı; B30, B31 ve B34 tutuyor; gece testi yeşil.
- **P2:** kod, fark ve hatayı sesle anlatma; telefonda iroh yolu; ücretsiz röle düzeni ve sınır davranışı. **G2:** B34 ve B38 kesin kapı.
- **P3:** telefon ses ucu ve uç kirası; ses taşıması iroh üstünde; bilgisayarlar arası iroh; QR'da `EndpointId`. **G3:** B37 ve B39.
- **P4:** iroh varsayılan, WSS röle yedekte; eşleşmeler korunur (`remote/key.json`).

**Emek:** Ses ~5 ka (13 madde), Bağlantı ~3 ka (9 madde). Toplam ~8 ka, plan ~73 ka olur. Ses editörün kritik yolunda değildir; hub protokolü (HUB-10/11/14/24) hazır olunca P1'in ikinci yarısında başlar. 4 mühendisle takvim ~1,5–2 ay uzar. Uzamasın denirse §8 S7'deki kesintiler uygulanır.

## 8. Açık sorular ve önerilen yanıtlar

1. **Masa başı kulaklık?** → USB alıcılı boom kulaklık (B sınıfı) masada, AirPods Pro yolda. Mikrofon kalitesi gürültüdeki en büyük kazanç.
2. **Telefon ucu metin mi, ses mi?** → Önce metin (K4). P0'da iPhone dikte testi kötü çıkarsa P3'te Opus sesi iroh üstünden.
3. **LLM katmanı açık mı?** → Varsayılan kapalı. Sahip isterse hub'daki gizli "ses yardımcısı" oturumu sahibin zaten kullandığı hesapla çalışır: yeni ücret ve yeni anahtar yok, limit dolunca gramer kipine düşer. API anahtarıyla doğrudan istek kullanılmaz. *Sahip "mevcut abonelik de ücretli sayılır" derse katman tamamen çıkar.*
4. **PushToTalk framework'ü mü, `audio` arka plan modu mu?** → `audio` modu + Live Activity. PushToTalk P3'te inceleme notuyla denenir.
5. **Çıkış yolu kulaklık değilse?** → Yalnız titreşim ve tek cümlelik özet; kod adı ve yol okunmaz.
6. **Uyandırma kelimesi?** → 3.0'da yok. Gelirse kendi modelimiz, eğitim verisinin lisansı denetlenerek.
7. **Takvim uzamasın mı?** → Kesilecekler: S3 LLM katmanı P2'ye, bilgisayarlar arası iroh (BAG-25) P5'e, telefon ses ucu 3.0 sonrasına. Kazanç ~2,5 ka.
8. **Röleyi kim işletir?** → Faustian projesinin ücretsiz Cloudflare hesabı (kurulum sahibe bir kez, 13). Ayrıca "kendi ücretsiz Worker'ını kur" seçeneği.
9. **Aynı Wi-Fi'deyken röle sıcak tutulsun mu?** → Yalnız uygulama ön plandayken.
10. **Eski uygulama röleyi kullanamasın mı (el sıkışma v2 zorunlu)?** → Evet. Eski uygulama LAN'da çalışmaya devam eder.
11. **Kısıtlı ağlarda (UDP ya da Cloudflare engelli)?** → Kendi röle adresini girme seçeneği yeterli.
12. **CarPlay sesli sohbet izni?** → 3.0'dan sonra. Başvuru ücretsizse yapılır.
