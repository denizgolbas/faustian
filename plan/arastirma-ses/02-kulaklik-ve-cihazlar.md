# Ses modu araştırması 02: Kulaklık, cihazlar ve ses yönlendirme

Yalnız araştırma ve öneri; henüz kod yok. Tarih: Aralık 2026. Kaynak numaraları [n] en alttaki listede.
Konuşmayı yazıya ve yazıyı sese çevirme (STT/TTS) ile Türkçe motorlar başka belgelerin konusu. Bu belge sesin **nereden girip nereden çıktığı** ile ilgili.

## 1. Kısa sonuç

1. **Tek ses oturumu hub'da yaşar.** PC ve telefon yalnız "ses uçları"dır. Aynı anda mikrofonu yalnız bir uç tutar ("uç kirası"). Uç değişince konuşma hub'da kaldığı için hiçbir şey kaybolmaz.
2. **Telefon ucu, sesi Opus olarak mevcut şifreli WebSocket üzerinden hub'a yollar.** Bu yol hem LAN'da hem Cloudflare tünelinde çalışır. WebRTC şimdilik gerekmez; tünel UDP taşımadığı için zaten oradan geçmez [24][25].
3. **Bluetooth'ta mikrofon açılınca ses kalitesi düşer** (HFP). Bunun tek gerçek çözümü LE Audio. Ama 2026 sonunda Apple hâlâ LE Audio desteklemiyor [3][4]. Pratik çözüm: PC'de **USB alıcılı (dongle) kulaklık** kullanmak ya da kaliteyi dert etmemek. Konuşma ve kısa özetler için HFP'nin 16 kHz sesi yeterli.
4. **En sert sınır iOS.** Uygulama arka plandayken mikrofon sıfırdan açılamaz [14][20]. Masadan kalkınca telefona geçiş için **bir dokunuş** gerekir: Live Activity düğmesi, Action Button ya da uygulamayı açmak. Oturum bir kez açıldıktan sonra kilitli ekranda da sürer.
5. **Önerilen etkileşim: bas-konuş (toggle).** Sürekli açık mikrofon varsayılan olmaz. Kulaklıktaki "sustur" hareketi (AirPods sap basışı) konuş/bitir düğmesi olarak kullanılır [9][10].

## 2. Bluetooth sesi

### 2.1 Mikrofon açılınca neden kalite düşer?
- Klasik Bluetooth'ta iki ayrı profil var. **A2DP** stereo ve yüksek kaliteli ama tek yönlü (mikrofon yok). **HFP/HSP** çift yönlü ama mono ve dar bantlı.
- Bir uygulama kulaklık mikrofonunu açınca kulaklık HFP'ye geçer. Müzik ve TTS sesi "telefon sesi" gibi olur [1][5].
- HFP sürümleri: dar bant 8 kHz (CVSD), geniş bant 16 kHz (mSBC). Microsoft'a göre geniş bant bile "CD değil, AM radyo" kalitesinde [1].
- **Faustian için anlamı:** Mikrofon açıkken yapılan TTS de HFP'den çıkar. Türkçe konuşma anlaşılır kalır ama tını kötüleşir. Bas-konuş modunda mikrofon yalnız konuşurken açılırsa, geri kalan zamanda A2DP kalitesi geri gelir. Bedeli şu: her geçişte yaklaşık 0,5–2 sn boşluk ve "tık" sesi olur (cihaza göre değişir, ölçülmeli).
- Linux'ta PipeWire mSBC'yi destekliyor ama bazı yongalarda cızırtı raporları var [5][7].

### 2.2 LE Audio / LC3 (BAP, HAP, TMAP)
- LE Audio yeni codec'i **LC3** ile hem medya hem konuşmayı taşır. **BAP** temel ses profilidir. **HAP** işitme cihazı profilidir. **TMAP** ise kulaklıklardan konuşma sırasında 32 kHz "süper geniş bant" ister [1][8].

| İşletim sistemi | 2026 durumu |
|---|---|
| Windows 11 | Destekliyor. 24H2+ ve fabrikadan LE Audio destekli PC'de mikrofon açıkken bile **stereo 32 kHz** ses var. Eski PC'ler mono'ya düşer [1][2]. |
| Android | Android 13'ten beri LE Audio var; LC3, HFP'deki mSBC'nin yerini alıyor [8]. Pixel 8+ ve yeni Galaxy'lerde Auracast da var [6]. |
| iOS / macOS | Tüketici kulaklıkları için **yok**. AirPods dahil hâlâ AAC/SBC ve HFP kullanılıyor. Apple resmî bir açıklama yapmadı; bunu forumlar ve işitme cihazı kullanıcıları doğruluyor [3][4]. |
| Linux | PipeWire BAP'ı destekliyor ama mikrofon için hâlâ HFP'ye dönüyor. BlueZ'de deneysel ayar ve kernel 6.4+ gerekiyor [7]. |

- **Sonuç:** Mikrofon açıkken iyi sesi 2026'da yalnız Windows (yeni PC) ve Android verir. Mac/iPhone'da HFP ile yaşamak gerekir.

### 2.3 Multipoint (PC + telefon aynı anda)
- Kulaklık iki kaynağa aynı anda bağlı kalır. Ses yalnız birinden akar. Arama (HFP) her zaman önceliklidir [11].
- Sorunlar: bir uygulamanın kendiliğinden çaldığı ses kulaklığı "çalabilir". Bildirim sesi araya girer. Pil daha çabuk biter [11].
- **Faustian için:** PC ve telefon aynı anda mikrofon açmamalı. Hub'daki "uç kirası" bunu çözer: kirası olmayan uç mikrofonu kapatır ve ses çalmaz.

### 2.4 AirPods otomatik geçiş (Mac ↔ iPhone)
- Aynı Apple hesabındaki cihazlar arasında, sesi **yeni başlatan** cihaza geçer. Arama gelince iPhone'a geçer [12].
- 2025–2026'da macOS 26 ve firmware güncellemelerinden sonra "geçiş bozuldu" şikâyetleri çok. Bu davranışa güvenilmez [13].
- **Faustian için iki etki:** (a) iPhone'da Faustian ses çalmaya başlarsa AirPods telefona kayar. Bu, geçişi tetiklemek için kullanılabilir. (b) Mac tarafı "çıkış aygıtı değişti" olayını görür ve hub'a "kulaklık gitti" diye haber verir.

### 2.5 Uzun ses kullanımı için cihaz sınıfları
Reklam değil; her sınıftan bir iki örnek. Fiyatlar ve sürümler değişir.

| Sınıf | Örnek | Pil (üretici / test) | Artısı | Eksisi |
|---|---|---|---|---|
| A. Apple kulak içi | AirPods Pro 3 | ANC ile 8 sa; testte 5,5–9 sa [16] | Mac↔iPhone geçişi, sap basışıyla susturma, iOS 26 yüksek kaliteli kayıt [10][15] | Kulak yorulur; gün içinde kutuya koyup şarj etmek gerekir; mikrofon kalitesi cihaza bağlı [16] |
| B. Ofis kulaklığı, uzun mikrofon kolu (boom) | Jabra Evolve2 65, Poly Voyager 4320 | ~37 sa / 24 sa konuşma [17] | **USB alıcı** PC'de Bluetooth yığınını atlar; boom mikrofon Türkçe STT için en temiz ses; telefona da bağlanır | Görünüşü "çağrı merkezi"; ANC yok ya da zayıf |
| C. Açık kulak + boom | Shokz OpenComm2 (2025) | 16 sa konuşma; testte ~18 sa [18] | 35 g, kulağı kapatmaz, saatlerce takılabilir, multipoint, boom mikrofon | Ses dışarı sızar; kalabalıkta kod duyulabilir; bas yok |
| D. ANC kulak üstü, LE Audio | Sony WH-1000XM6; Jabra Evolve3 85 | 30 sa ANC [19]; 55 sa ANC [21] | Uzun pil, LE Audio (Windows/Android'de iyi mikrofon sesi), multipoint | Sony'nin mikrofonu dışarıda zayıf [19]; Evolve3 çok pahalı |
| E. Araba | Aracın kendi HFP sistemi | — | Eller serbest | Dar bant; Android Auto'da üçüncü taraf asistan yok [23] |

**Öneri (sahip için):**
- Masa başında uzun oturumlar için **B sınıfı** (USB alıcılı boom kulaklık). PC'ye alıcı ile, telefona Bluetooth ile bağlanır. Mikrofon kalitesi STT doğruluğunu doğrudan etkiler; en büyük kazanç bu.
- Hareket halinde, Apple ekosisteminde **AirPods Pro 3**. Mac→iPhone geçişi ve sap hareketi işi kolaylaştırır.
- Bütün gün rahatlık önemliyse **C sınıfı**. Ama kamusal yerde ses düzeyi kısık olmalı.

## 3. Telefon tarafı

### 3.1 iOS
- **AVAudioSession:** kategori `playAndRecord`, mod `voiceChat` (yankı giderme + susturma hareketi), seçenekler `allowBluetooth` (HFP) ve iOS 26'daki `bluetoothHighQualityRecording` [15]. Bu seçenek H2 yongalı AirPods'ta daha geniş bantlı kayıt verir.
- **Arka plan:** `UIBackgroundModes: audio`. Oturum **ön planda başlatılırsa** kilitli ekranda sürer. Arka planda sıfırdan başlatılamaz [14][20]. iOS 26.5'te bazı uygulamaların ~50 sn sonra kapatıldığı raporları var; prototipte mutlaka denenmeli [14].
- **App Store (2.5.4):** Arka plan sesi yalnız "kullanıcının gördüğü, sürekli ses gerektiren" özellik için kabul edilir. İnceleme notunda özellik açıkça anlatılmalı ve kapatma anahtarı konmalı [14]. "Hep dinleyen" bir uygulama reddedilme riski taşır. Bas-konuş tasarımı bu riski azaltır.
- **CallKit / PushToTalk:** CallKit gerçek "arama" içindir; Faustian'ı sistemde arama gibi göstermek yanlış olur ve incelemede sorun çıkarabilir. Apple'ın **PushToTalk** framework'ü (iOS 16+) bas-konuş uygulamalarına kilit ekranında sistem arayüzü ve arka planda konuşma hakkı verir [22]. Kanala katılmak ön planda olmalı; sonrası arka planda da çalışır. Faustian için ciddi bir seçenek, ama "telsiz uygulaması" sayılıp sayılmayacağı belirsiz (açık soru).
- **LiveKit tarzı:** LiveKit'in Expo eklentisi aynı `audio` arka plan modunu kullanır. Ekstra bir izin vermez. expo-audio ile aynı anda kullanılınca ses oturumu kavgası bilinen bir sorun [20].
- **Kilit ekranı:** Live Activity ile "Faustian dinliyor / 2 ajan çalışıyor" kartı gösterilir. `LiveActivityIntent` düğmeleri (Konuş, Sustur, Bitir) eklenir. **`AudioRecordingIntent`** Action Button ya da Control Center'dan kayıt başlatmaya izin verir ama kayıt süresince bir Live Activity açık kalmak zorunda. Kilit ekranından başlatmanın iOS 26'da hata verdiği raporlar var [26].
- **Kulaklık düğmeleri:** (a) `voiceChat` modunda AirPods sap basışı = **susturma hareketi** (iOS 17+, `AVAudioApplication` mute bildirimi) [9]. Bunu "konuş/bitir" olarak yorumlarız. (b) Yalnız dinleme (playback) modunda tek basış `MPRemoteCommandCenter` play/pause olarak gelir (AVRCP). (c) Basılı tutma ANC/Siri'ye gider, uygulamaya gelmez. iOS 26'daki "kamera kumandası" basılı tutma hareketi yalnız kamera API'sine bağlı [10].
- **Araba:** iOS 26.4 ile CarPlay'de **"ses tabanlı sohbet uygulaması"** kategorisi geldi. Özel izin (entitlement) gerekiyor, ekranda metin gösterilemiyor [27]. Faustian buna çok uygun ama başvuru gerekir. CarPlay olmadan da araç HFP'si telefonun ses yolu olarak çalışır.

### 3.2 Android
- Mikrofon için `foregroundServiceType="microphone"` + `FOREGROUND_SERVICE_MICROPHONE` + `RECORD_AUDIO` gerekir. Servis **uygulama görünürken** başlatılmalı. Arka plandan başlatılan servis mikrofonu alamaz [28].
- Kalıcı bildirim zorunlu ve kilit ekranında kontrol olarak kullanılır (Konuş / Sustur / Bitir).
- Kulaklık düğmesi: `MediaSession` üzerinden `KEYCODE_MEDIA_PLAY_PAUSE` / `HEADSETHOOK`. HFP yolunu seçmek için `AudioManager.setCommunicationDevice`; LE Audio kulaklıkta mikrofon kalitesi iyi [8].
- Araba: Android Auto'da üçüncü taraf sohbet uygulaması yok (izin listesinde değil) [23]. Yalnız araç HFP'si üzerinden "telefon ses yolu" olarak çalışır.

## 4. PC tarafı (Rust)

- **Yakalama/çalma:** `cpal` 0.18: Windows'ta WASAPI, macOS'ta CoreAudio, Linux'ta ALSA; isteğe bağlı yerli PipeWire arka ucu var [29]. Basit akış için yeterli.
- **Yankı giderme (AEC):** Kulaklıkta yankı az ama sıfır değil; açık kulak (C sınıfı) ve hoparlör kullanımında şart. Ajan konuşurken sahibin sözünü kesebilmesi (barge-in) için de gerekli.
  - macOS: `VoiceProcessingIO` (AVAudioEngine `setVoiceProcessingEnabled`). Diğer uygulamaların sesini kısar (ducking); macOS 14+ ile en aza indirilebilir ama tamamen kapanmıyor [30].
  - Windows: yakalama akışını `AudioCategory_Communications` olarak işaretleyip `IAcousticEchoCancellationControl` ile referans çıkışı vermek. `wasapi` crate'inde örnek var [31]. Bu işaret arka plandaki müziği de durdurabilir.
  - Linux: PipeWire `module-echo-cancel` ya da uygulama içinde **`webrtc-audio-processing`** (C++ sarmalayıcı) veya saf Rust **`sonora`** / **`aec3`** [32].
  - Öneri: Her platformda tek davranış için uygulama içinde WebRTC APM (sonora ya da webrtc-audio-processing). Kalite yetmezse macOS'ta VPIO'ya geçilir.
- **Global bas-konuş kısayolu:** `global-hotkey` crate'i macOS/Windows/X11'de basma ve bırakma olaylarını verir; macOS'ta ana iş parçacığında çalışmalı [33]. Wayland'de çalışmaz. Orada XDG **GlobalShortcuts portalı** (GNOME 48+, KDE 5.27+) kullanılır; tuşu masaüstü seçer, Sway'de yok [33]. Kulaklık medya tuşu: macOS'ta `MPRemoteCommandCenter`, Windows'ta SMTC, Linux'ta MPRIS. HFP açıkken düğmeler "arama kontrolü" olur. macOS 14+'ta AirPods basışı `AVAudioApplication` susturma olayı olarak gelir; ama macOS'ta güvenilmez olduğu raporlanıyor [9].
- **Mikrofon izni:** macOS'ta `NSMicrophoneUsageDescription` + imzalı paket; izin TCC'de uygulamaya yazılır. Mikrofon bir yardımcı süreçte açılırsa izin isteminin hangi uygulama adına çıkacağı test edilmeli. Windows'ta şimdilik tek "masaüstü uygulamaları mikrofona erişsin" anahtarı var; uygulama başına istem Insider'da test ediliyor [34]. Linux'ta (Flatpak dışı) istem yok.
- **Nerede çalışmalı?** Hub, uygulama kapalıyken de yaşıyor [plan 05]. Bu yüzden PC ses ucu `faustiand` içinde küçük bir Rust yardımcısı (`faustian-voice`) olmalı, GPUI uygulamasında değil. `faustian-term` ve `faustian-mcp` ile aynı desen.

## 5. Masadan kalkınca: telefona geçiş

### 5.1 Seçenekler
| | A. PC sesi tutar | B. Telefon ses ucu olur, Opus'u hub'a yollar (öneri) | C. Telefon yerel STT/TTS yapar, metin yollar |
|---|---|---|---|
| Menzil | Bluetooth menzili (~10 m, duvarla daha az) | Sınırsız (LAN / tünel) | Sınırsız |
| Gecikme (konuşma → hub) | BT ~100–250 ms | BT + Opus 20 ms + ağ: LAN ~5–20 ms, tünel ~30–150 ms (tahmin, ölçülmeli) | Ağ gecikmesi önemsiz, ama telefon motoru yavaş olabilir |
| Telefon pili | Yok | Bir VoIP araması gibi; VAD ile yalnız konuşma gönderilirse azalır (ölçülmeli) | En düşük ağ; motorlar işlemciyi yorar |
| Ses kalitesi/tutarlılık | Aynı | Aynı motor, aynı ses, her yerde | Türkçe STT/TTS kalitesi telefona göre değişir |
| Gizlilik | Ses PC'de kalır | Ses uçtan uca şifreli link içinde | Ses telefonda kalır |

**Öneri: B birincil, C yedek** (tünel çok kötüyse ya da çevrimdışıysa). A zaten "masada" durumudur.

### 5.2 Mevcut link sesi nasıl taşır?
- v2'deki link: WebSocket + X25519 + HKDF + ChaCha20-Poly1305 çerçeveleri (`extension/remote/crypto.js`, `ws.js`). Cloudflare Tunnel WebSocket'i tam destekliyor [24].
- v3 hub'ında `bin` özelliği var [plan 05, D5]. Ses için yeni bir kanal: `voice.frame` ikili çerçevesi = `{oturum, yön, sıra no, zaman damgası, Opus 20 ms}`. Her çerçeve var olan anahtarla şifrelenir.
- Bit hızı: konuşma 16 kHz mono Opus ~16–24 kbps. Şifre ve başlık eki dahil ~3–4 KB/sn. Telefonun 4 MB bağlantı sınırının çok altında.
- **WebSocket'in zayıflığı:** TCP'de bir paket kaybolursa arkasındaki her şey bekler (head-of-line). Bunu karşılamak için alıcıda 60–120 ms'lik küçük bir titreşim tamponu (jitter buffer) kullanılır. Geç kalan çerçeve atılır. Ölçümlere göre ses ajanlarında asıl gecikme LLM'den gelir, taşıma katmanından değil [35][36].
- **WebRTC ne zaman?** Yalnız LAN'da ölçümler kötü çıkarsa. Tünelin genel adresi UDP taşımaz [25]. WebRTC için TURN ya da üçüncü taraf bir medya sunucusu gerekir; bu da yeni bir bağımlılık ve yeni bir güven noktası demek.
- Hub (Node) yalnız çerçeve aktarır; ağır işler (Opus, AEC, STT) Rust yardımcısında yapılır. Böylece H-B5 (20 ms kilit bütçesi) korunur.

### 5.3 Kayıpsız geçiş kuralları
1. **Konuşma hub'da yaşar.** Her söylenecek cümlenin bir kimliği vardır. Uç "X cümlesini şu ms'ye kadar çaldım" diye onay yollar.
2. **Uç kirası:** Aynı anda bir "aktif uç". Kira değişince eski uç mikrofonu kapatır; yeni uç onaylanmamış ilk cümleden devam eder ("Devam ediyorum: …").
3. **Yarım kalan söz:** Eski uçta konuşma ortasında kopma olursa, hub gelen kısmı tutar. Anlamsızsa "Son cümleni alamadım, tekrar eder misin?" der. Komut asla yarım sesle çalıştırılmaz.
4. **Tetikleyiciler:**
   - Elle: telefonda Live Activity / bildirim düğmesi "Sesi buraya al".
   - Yarı otomatik: PC ucu kulaklığın gittiğini görür (çıkış aygıtı değişti, BT koptu) ve hub telefona bildirim yollar: "Telefonda devam edilsin mi?" iOS'ta bir dokunuş şart.
   - Otomatik: telefonda oturum zaten açıksa (beklemede) kira hemen geçer.
5. **Geri dönüş:** PC ucu kulaklığı tekrar görünce kirayı geri ister. Telefon "PC'ye geçti" sesi çalar ve kapanır.

## 6. Önerilen mimari

```
                    ┌──────────────────── faustiand (PC) ─────────────────────┐
                    │  Node hub: Ses Oturumu (tek)                              │
                    │   • konuşma geçmişi, cümle kimlikleri, onaylar            │
                    │   • uç kirası: aktif = pc | telefon                       │
                    │   • ajan olaylarından kısa özet kuyruğu                   │
                    │        ▲ yerel soket (bin)                                │
                    │  faustian-voice (Rust): cpal + AEC + Opus + STT/TTS köprüsü│
                    └────────┬───────────────────────────────┬────────────────┘
                             │ USB alıcı / BT                │ şifreli WS (X25519 + ChaCha20)
                             │                               │ LAN (mDNS)  veya  Cloudflare tüneli
                    ┌────────▼────────┐             ┌────────▼──────────────────────┐
                    │ Kulaklık @ PC   │             │ Telefon ses ucu (Expo native)  │
                    │ (boom / AirPods)│             │ iOS: AVAudioSession playAndRec │
                    └─────────────────┘             │      + Live Activity + PTT?    │
                             ▲    multipoint /      │ Android: FGS microphone        │
                             └──── AirPods geçişi ──┤ Opus 20 ms, jitter tamponu    │
                                                    └────────▲──────────────────────┘
                                                             │ BT (HFP / LE Audio) / araç HFP
                                                    ┌────────┴────────┐
                                                    │ Kulaklık @ tel. │
                                                    └─────────────────┘
```

## 7. Gizlilik ve güvenlik

- **Sürekli açık mikrofon varsayılan değil.** Varsayılan bas-konuş (toggle). "Açık dinleme" ayrı bir anahtar olur, oturum başına açılır ve 10 dk sessizlikten sonra kendiliğinden kapanır.
- **Göstergeler:** İşletim sisteminin kendi göstergeleri (iOS/macOS turuncu nokta, Android yeşil çip, Windows görev çubuğu simgesi) kapatılamaz; bu iyi bir şey. Ek olarak kendi işaretlerimiz: kısa "dinliyorum" ve "bitti" tonları (iOS susturma hareketinde zaten sistem tonu çalar [9]), Live Activity / bildirimde kırmızı "Mikrofon açık" yazısı, PC'de durum çubuğu simgesi.
- **Sesli kod sızıntısını önleme:**
  - Varsayılan "özet sesi": kod, gizli değer, URL, token ve tam dosya yolu **asla okunmaz**. "auth modülünde 3 dosya değişti" gibi konuşulur.
  - Çıkış yolu kuralı: Ses yolu kulaklık değilse (telefon hoparlörü, araba, AirPlay) yalnız titreşim ve bildirim olur, ya da yalnız tek cümlelik özet okunur. Yol bilgisi `AVAudioSession.currentRoute` / Android `AudioDeviceInfo` ile okunur.
  - "Kamusal mod" düğmesi: yalnız "bitti / onay bekliyor" gibi tek kelimelik bildirimler.
  - Açık kulak kulaklıkta (C sınıfı) düşük ses düzeyi uyarısı.
- **Komut güvenliği:** Yakındaki birinin sesi de komut gibi algılanabilir. Bu yüzden:
  - Komutlar yalnız bas-konuş penceresinde kabul edilir.
  - Yıkıcı işlemler (silme, push, para harcayan iş) sesle tek başına onaylanmaz. Sesli onay için tekrar et ("Evet, push et") + telefonda dokunuş gerekir.
  - Ajan kuralları (v3 kararı 3) sesli komutlar için de aynen geçerli.
- **Ses kaydı saklanmaz.** Yalnız metin dökümü sohbet geçmişine girer. Ham ses bellekte işlenip atılır. Ayarlarla değiştirilebilir ama varsayılan kapalı.

## 8. Özellikleri engelleyen platform sınırları

| Sınır | Etkisi | Çare |
|---|---|---|
| iOS: arka planda mikrofon sıfırdan açılamaz [14][20] | Telefona otomatik geçiş tam otomatik olamaz | Bir dokunuş (Live Activity / Action Button / PushToTalk) |
| iOS: "hep dinleyen" uygulama App Review riski [14] | Sürekli dinleme modu reddedilebilir | Bas-konuş varsayılan, açık inceleme notu |
| iOS/macOS: LE Audio yok [3][4] | Mikrofon açıkken HFP kalitesi | Bas-konuş (mikrofon yalnız konuşurken açık); PC'de USB alıcı |
| Android: arka plandan mikrofon servisi başlatılamaz [28] | iOS ile aynı | Bildirim düğmesi, uygulamayı bir kez açmak |
| Android Auto: üçüncü taraf asistan yok [23] | Araba ekranında Faustian yok | Yalnız araç HFP'si üzerinden ses |
| CarPlay: özel izin ve ekranda metin yasağı [27] | Başvuru gerekiyor | Başvuru (para/kişi kararı) |
| Cloudflare tüneli UDP taşımaz [25] | WebRTC medyası tünelden geçmez | Opus-over-WebSocket |
| Windows: stereo + mikrofon yalnız fabrikadan LE Audio'lu PC'de [1][2] | Eski PC'lerde mono | USB alıcılı kulaklık |
| Wayland: global kısayol yalnız portalla, Sway'de yok [33] | PTT tuşu her masaüstünde yok | Kulaklık medya tuşu / ekrandaki düğme |
| macOS VPIO diğer sesleri kısar [30] | Müzik sesi düşer | Uygulama içi WebRTC APM |

## 9. Açık sorular

1. PushToTalk framework'ü Faustian gibi "insan ↔ ajan" bas-konuş için App Review'dan geçer mi? Yoksa yalnız `audio` arka plan modu mu kullanılmalı? (Prototip + inceleme notu ile denenmeli.)
2. iOS 26.5'teki "~50 sn sonra arka plan kaydı öldürülüyor" raporları genel bir değişiklik mi, yoksa yanlış yapılandırma mı? [14]
3. Masa başı cihazı: sahip USB alıcılı boom kulaklık kullanmaya razı mı, yoksa tek cihaz (AirPods) mı istiyor?
4. HFP ↔ A2DP geçişindeki boşluk, bas-konuşta can sıkıcı mı? Yoksa oturum boyunca mikrofonu açık tutup HFP kalitesine razı mı olmalı? (Cihaz başına ölçülmeli.)
5. Mikrofonu `faustian-voice` yardımcısı açınca macOS izin istemi kimin adına çıkıyor? Hub uygulama kapalıyken açılırsa izin geçerli mi?
6. Tünelde gerçek gecikme ve kayıp oranı nedir (Türkiye'den, mobil veri üzerinde)? 120 ms jitter tamponu yetiyor mu?
7. Telefon ses ucu, ön planda değilken "beklemede oturum" tutarsa pil ne kadar gider? Hiç tutmamak daha mı iyi?
8. CarPlay "sesli sohbet uygulaması" izni için başvuru yapılacak mı (v3 para/kişi kararları listesine)?
9. Çıkış yolu kulaklık değilken ses tamamen kapalı mı olmalı, yoksa "tek cümle özet" serbest mi?

## Kaynaklar

1. Microsoft, "Cutting the wire without cutting the audio quality" — https://techcommunity.microsoft.com/blog/windowsosplatform/cutting-the-wire-without-cutting-the-audio-quality/4447942
2. Microsoft Destek, Windows 11 LE Audio kalite ayarları — https://support.microsoft.com/windows/hardware/bluetooth/configuring-bluetooth-le-audio-quality-settings-on-windows-11
3. Apple Developer Forums, "iOS and macOS support of Bluetooth LC3" — https://developer.apple.com/forums/thread/829759
4. Apple Topluluk, iPhone 17 Pro'da LE Audio yok — https://discussions.apple.com/thread/256293988
5. Gcore SSS, BT kulaklıkta görüşmede kalite düşüşü — https://docs.gcore.com/streaming/faq/real-time-video-issues/audio-quality-is-reduced-when-using-bluetooth-headsets-in-video-call-apps
6. Google, LE Audio ve Auracast Android'de — https://blog.google/products/android/le-audio-auracast-support
7. Collabora, Linux'ta LE Audio ve Auracast (Kas. 2025) — https://www.collabora.com/news-and-blog/blog/2025/11/24/implementing-bluetooth-le-audio-and-auracast-on-linux-systems/
8. Android Developers, BLE Audio genel bakış — https://developer.android.com/develop/connectivity/bluetooth/ble-audio/overview
9. WWDC23 10233, AirPods ile ses deneyimi (susturma hareketi) — https://developer.apple.com/videos/play/wwdc2023/10233
10. Apple Newsroom, AirPods stüdyo kalitesi kayıt ve kamera kumandası — https://www.apple.com/newsroom/2025/06/airpods-now-more-versatile-with-studio-quality-audio-recording-and-camera-remote/
11. SoundGuys, Bluetooth multipoint — https://www.soundguys.com/what-is-bluetooth-multipoint-28601/
12. Apple Destek, AirPods'u başka cihaza geçirme — https://support.apple.com/104988
13. Apple Topluluk, AirPods 4 otomatik geçiş sorunu — https://discussions.apple.com/thread/256219837
14. Apple Developer Forums, arka planda ses kaydı — https://developer.apple.com/forums/thread/776949 ve https://developer.apple.com/forums/thread/826849
15. Apple, `bluetoothHighQualityRecording` — https://developer.apple.com/documentation/avfaudio/avaudiosession/categoryoptions-swift.struct/bluetoothhighqualityrecording ; WWDC25 251 — https://developer.apple.com/videos/play/wwdc2025/251/
16. RTINGS, AirPods Pro 3 — https://www.rtings.com/headphones/reviews/apple/airpods-pro-3 ; TechRadar — https://www.techradar.com/audio/earbuds-airpods/apple-airpods-pro-3-review
17. TechRadar, en iyi Bluetooth kulaklıklar 2026 — https://www.techradar.com/au/news/the-best-bluetooth-headsets
18. Shokz OpenComm2 2025 — https://shokz.com/pages/opencomm2-2025-upgrade ; SoundGuys — https://www.soundguys.com/shokz-opencomm2-uc-review-103856/
19. SoundGuys, Sony WH-1000XM6 — https://www.soundguys.com/sony-wh1000xm6-review-137397/ ; GSMArena — https://m.gsmarena.com/sony_wh1000xm6_review-amp-68566.php
20. LiveKit topluluk, RN ses oturumu arka planda — https://community.livekit.io/t/react-native-voice-session-terminating-in-background/945 ; Expo + LiveKit — https://docs.expo.dev/guides/using-livekit
21. SoundGuys, Jabra Evolve3 85 — https://www.soundguys.com/jabra-evolve3-85-review-155550/
22. Apple, PushToTalk — https://developer.apple.com/documentation/pushtotalk
23. Android Authority, Android Auto'da asistan seçimi yok — https://www.androidauthority.com/android-auto-voice-assistants-choice-3578184/
24. Cloudflare Tunnel SSS (WebSocket) — https://developers.cloudflare.com/cloudflare-one/faq/cloudflare-tunnels-faq/
25. Cloudflare, Tunnel UDP iyileştirmeleri (yalnız özel ağ) — https://developers.cloudflare.com/changelog/2025-07-15-udp-improvements/
26. Apple, `AudioRecordingIntent` — https://developer.apple.com/documentation/appintents/audiorecordingintent ; forum — https://developer.apple.com/forums/thread/836958
27. MacRumors, iOS 26.4 CarPlay sesli AI uygulamaları — https://www.macrumors.com/2026/02/18/ios-26-4-carplay-support/
28. Android Developers, ön plan servisi arka plan kısıtları — https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start ; servis türleri — https://developer.android.com/develop/background-work/services/fgs/service-types
29. cpal 0.18 — https://docs.rs/crate/cpal/latest
30. WWDC23 10235, ses işleme ve ducking — https://developer.apple.com/videos/play/wwdc2023/10235/ ; forum — https://developer.apple.com/forums/thread/839831
31. `wasapi` crate AEC örneği — https://docs.rs/crate/wasapi/0.23.0/source/examples/aec.rs ; WASAPI — https://learn.microsoft.com/windows/win32/coreaudio/wasapi
32. webrtc-audio-processing — https://docs.rs/webrtc-audio-processing ; sonora — https://docs.rs/crate/sonora/0.1.0 ; aec3 — https://github.com/rubybit/aec3-rs
33. global-hotkey — https://docs.rs/global-hotkey ; hotkey-listener (Wayland/evdev) — https://docs.rs/hotkey-listener ; GlobalShortcuts portal notu — https://pub.dev/packages/system_hotkeys
34. Windows Latest, masaüstü uygulamalar için mikrofon istemi (Insider, Ağu. 2026) — https://windowslatest.com/2026/08/19/windows-11-is-getting-a-major-privacy-upgrade-blocks-apps-spying-on-your-camera-and-mic-with-new-controls
35. LiveKit, WebRTC ve WebSocket — https://livekit.com/blog/why-webrtc-beats-websockets-for-voice-ai-agents
36. DEV, WebSocket ses hattı ölçümü — https://dev.to/nick_lackman/i-tested-our-websocket-audio-pipeline-with-webrtc-heres-why-i-switched-it-back-3g1j
