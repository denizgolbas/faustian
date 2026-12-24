# Araştırma 01 · Kopmayan küresel bağlantı (telefon ve öteki bilgisayarlar)

Tarih: 24 Aralık 2026. Yalnız araştırma ve plan; v2 deposunda hiçbir şey değişmedi.

## Beş satırda
1. **Bugün v2 ancak aynı Wi-Fi'de güvenilir.** Telefon evden çıkınca bağlantı kopar. Hızlı tünel kapalı, adlı tünel ise alan adı ve hesap ister.
2. **Kopmamanın iki ayağı var.** (a) **Her yerden ulaşılan bir yol** gerekir. (b) Yol değişince **oturum kaldığı yerden sürmeli**: `seq`, tekrar gönderme, kuyruk. Yalnız (a) yetmez, çünkü iOS uygulamayı askıya alınca her yol zaten kopar.
3. **v2 için öneri:** Kendi **şifreli metin rölemizi** kuralım: Cloudflare Worker + Durable Object, yani bir "posta kutusu". Yanına **oturum sürdürme** gelsin. Kullanıcı hiçbir şey kurmaz. Bilgisayarda yeni açık kapı olmaz, hub dışarıya bağlanır. Röle yalnız şifreli çerçeve görür.
4. **v3 için öneri:** Rust tarafında **iroh 1.0** kullanalım. QUIC, delik açma ve çoklu yol sağlar; yol yoksa röle yedekte olur. Wi-Fi'den hücresele geçişte bağlantı kopmaz, ses modu da kesilmez. v2'nin WSS rölesi, UDP kapalı ağlar için yedek olarak kalır.
5. **Sahibin kararı gerekiyor:** 05'teki "röle 3.0'dan sonra" yanıtı (05-S3, 13'te kabul edildi) bu istekle çelişiyor. Bu belge rölenin **v2 betalarına** alınmasını öneriyor. Ayrıca bir Cloudflare hesabı (ücretsiz) ve ileride ayda yaklaşık 5–19 $ gerekir.

## 1. Bugün v2'de ne var (kodda okundu)
- **Yollar:** `methods/lan.js` yalnız özel IPv4 adreslerinde dinler ve adresleri 30 sn'de bir yeniden tarar. `methods/cloudflare.js` iki tünel çalıştırır. Hızlı tünel rastgele bir `trycloudflare` adresi alır. Adlı tünel kullanıcının jetonu ve alan adıyla çalışır. `mdns.js` bilgisayarlar arası keşif yapar; servis adı her gün değişir. Tailscale adresleri yalnız `privateNetworks` açıksa kullanılır.
- **Şifreleme:** Telefon el sıkışması (`hub.js` `handshake`, `crypto.js`) sabit X25519 anahtarı + iki nonce + HKDF ile yapılır. Sonrası ChaCha20-Poly1305'tir; sayaçlı kanal tekrar ve sıra bozma saldırılarını reddeder. **Telefon el sıkışmasında ileri gizlilik yok.** Bilgisayarlar arası el sıkışmada (`handshake.js`, Noise KK benzeri) var. Röle gelince bu fark önemli olur; bkz. §5.
- **Telefon tarafı** (`mobile/src/link/connection.ts`): adresleri **sırayla** dener ve her birine 5 sn tanır. Üç ölü LAN adresi varsa tünele 15 sn sonra geçer. Kopunca 3 sn, başarısız olunca 5 sn sonra sabit aralıkla yeniden dener. Yalnız uygulama öne gelince (`AppState`) yoklar; **ağ değişimi dinlenmiyor.** Kopuşta bekleyen istekler `offline` hatası alır.
- **Sürdürme yok:** Her bağlantı yeni bir oturumdur. Hub yeniden `chats` ve açık izin kartlarını (`openAsks`) gönderir, bu iyi. Ama aradaki `update` olayları kaybolur. Telefonun giden kutusu (`chat/outbox.ts`) yalnız bellekte durur; uygulama öldürülünce bekleyen mesajlar gider.
- **Ölü bağlantıyı fark etme:** Hub 25 sn'de bir ping atar, yani ölü bağlantıyı ~50 sn'de fark eder. Telefon tarafında ping yok.
- **İptal:** `revoke` cihazı listeden siler ve soketini kapatır. Kayıp telefon için bu temel yeterli; eksikler §5'te.

## 2. Yolların karşılaştırması

**Bu tabloyu okurken:** "Röle okuyamaz" sütunu iki şeyi birlikte gösterir. Yolun kendi şifresi uçtan uca mı, ve bizim kanalımız (`crypto.js`) içeride çalıştığı için aracının yalnız şifreli çerçeve görüp görmediği.

| Yol | NAT geçişi | Röle yedeği | Maliyet (2026) | Kullanıcı hesabı | Röle okuyamaz mı | Gömme: Rust / Node / RN | Ağ değişince |
|---|---|---|---|---|---|---|---|
| Aynı Wi-Fi (bugün) | Yok, yalnız aynı ağ | Yok | 0 | Yok | Evet (bizim kanal) | Hazır | Kopar |
| CF hızlı tünel | Sorun yok (giden TCP 443) | Yolun kendisi röle | 0, SLA yok, 200 eşzamanlı istek [1] | Yok | TLS CF'de açılır, içerisi bizim şifremiz | `cloudflared` yan süreç / düz WSS | Adres süreçle birlikte değişir |
| CF adlı tünel (kullanıcının) | Sorun yok | Yolun kendisi röle | 0 + alan adı (~10 $/yıl) [2] | **CF hesabı + alan adı** | Aynı | Aynı | Adres sabit, `cloudflared` yeniden bağlanır |
| CF adlı tünel (Faustian açar) | Sorun yok | Aynı | Hesap başına 1.000 tünel ücretsiz, sonra **4,50 $/tünel/ay** [3] | Yok (alan adı bizim) | Aynı | Aynı + bizim hazırlama API'miz | Aynı |
| Cloudflare Access | Yol değil, kapı katmanı | — | 50 kullanıcıya kadar ücretsiz [4] | Kullanıcı girişi ister | — | Telefonda giriş akışı zor | — |
| Tailscale (uygulama kurulu) | Çok iyi, doğrudan bağlantı + DERP + eş röleler (GA, Şubat 2026) [5] | DERP, eş röle | Kişisel plan ücretsiz, 6 kullanıcı [6] | **Tailscale hesabı + iki cihazda uygulama** | Evet (WireGuard) | Kod gerekmez (v2 `privateNetworks`) | WireGuard dolaşımı iyi |
| tsnet / libtailscale gömülü | Aynı | Aynı | Aynı | **Yine bir tailnet gerekir** (giriş URL'si ya da auth key) [7] | Evet | Go/C; RN bağlaması yok, yalnız topluluk Flutter paketleri [8] | İyi |
| Headscale | Aynı (DERP) | Kendi DERP'imiz | Sunucu bizde | Bizim kontrol sunucumuz (çok kiracılı, ağır) | Evet | Aynı | İyi |
| Düz WireGuard | **Yok** | **Yok** | 0 | Yok | Evet | iOS'ta VPN izni | Dolaşım iyi [9], ama açık UDP kapısı ister (13/5'e aykırı) |
| **iroh 1.0** (Haziran 2026) [10] | "Yaklaşık 10 ağdan 9'unda doğrudan" [11] | HTTPS röle (n0 ya da bizim) | n0 açık röleleri ücretsiz ama hız sınırlı; Pro 19 $/ay, adanmış 199 $/bölge/ay [12]; kendi rölemiz VPS fiyatına | Yok | Evet (uç anahtarlarıyla QUIC/TLS 1.3) | **Rust yerli**, Node (`@number0/iroh`, napi) [13], Swift/Kotlin (iroh-ffi); **RN için kendi Expo modülümüz gerekir** | Çoklu yol, yol "sıcak değişimi" |
| libp2p | DCUtR %70 ± 7 (büyük ölçüm) [14] | Circuit relay v2; varsayılan 2 dk / 128 KiB sınırlı [15], kendi rölemiz şart | Kendimiz barındırırız | Yok | Evet (Noise) | Rust/JS iyi, RN zayıf | Bizim işimiz |
| WebRTC + STUN/TURN | ICE, iroh'a yakın | TURN: CF'de 1.000 GB/ay ücretsiz, sonra 0,05 $/GB; STUN ücretsiz [16] | Düşük | Yok (ama bir **sinyal sunucusu** gerekir) | Evet (DTLS) | Node: `node-datachannel`; RN: `react-native-webrtc` [17] | ICE restart, ~1–3 sn (tahmin) |
| **Kendi rölemiz** (CF Worker + Durable Object, WSS) | Sorun yok (giden TCP 443, kurumsal ağ dahil) | Hep röle, doğrudan yol yok | Ücretsiz katman: 100.000 istek/gün; gelen WS mesajı 20:1 sayılır, yani ~2 milyon mesaj/gün; Paid 5 $/ay'dan [18] | Yok | **Evet** (bizim kanal; röle boyut ve zaman görür) | Hub: Node'un WebSocket'i; telefon: **bugünkü WebSocket, yerli kod yok** | Yeniden bağlanma + sürdürme |
| ngrok | Sorun yok | Yolun kendisi | Ücretsiz: tek atanmış alan, ~1 GB/ay [19] | **Kullanıcı başına ngrok hesabı** | TLS ngrok'ta açılır | Ajan ikili dosyası | — |

**Ölçüt puanları** (Faustian için; 5 en iyi):

| Yol | Sıfır kurulum | Kopmama | Gizlilik | v2'ye eklenme kolaylığı | v3'e uyum | Toplam |
|---|---|---|---|---|---|---|
| Kendi rölemiz (WSS) | 5 | 3 (sürdürmeyle 4) | 4 | **5** | 4 (yedek olarak) | **21** |
| iroh | 5 | **5** | 5 | 2 (Electron + Expo modülü) | **5** | **22** |
| Faustian'ın açtığı CF tüneli | 5 | 3 | 3 | 4 | 2 | 17 |
| Tailscale (kurulu) | 1 | 5 | 5 | 5 (hazır) | 3 | 19, ama yalnız ileri kullanıcı için |
| WebRTC | 4 | 4 | 5 | 2 | 3 | 18 |
| libp2p, WireGuard, ngrok, tsnet | — | — | — | — | — | Elendi |

**Kısa yargı:**
- Tailscale kullanan biri için bugün de çalışır; ayarlarda "Tailscale adreslerini de kullan" açıkça önerilsin.
- Herkes için sıfır kurulum, **v2'de kendi rölemizle**, **v3'te iroh'la** gelsin.
- Faustian'ın açtığı CF tünelinin üç sorunu var: kullanıcı sayısı arttıkça tünel başına aylık ücret, alan adımızın kötüye kullanılma riski (biri bizim adımızla başka site sunabilir) ve `cloudflared` yan süreci. Bu yüzden ikinci sırada.

## 3. Hedef mimari (metin çizimi)

```
                          ┌───────────── uçtan uca kanal (X25519 + ChaCha20, v2: ileri gizlilikli) ─────────────┐
 TELEFON                  │                                                                                    │  BİLGİSAYAR (hub)
 ┌─────────────────────┐  │   ① Aynı Wi-Fi:  ws://192.168.x.y:47321  (en hızlı, önce denenir)                 │  ┌───────────────────┐
 │ Oturum katmanı      │──┼──────────────────────────────────────────────────────────────────────────────────┼──│ Oturum katmanı    │
 │  sid, seq, ack      │  │   ② Röle (v2):  wss://relay.<alan>/m/<posta-kutusu>  ◀── hub DIŞARI bağlanır      │  │  halka 4 MB/10 dk │
 │  giden kutusu(disk) │──┼────────▶ [ CF Worker + Durable Object: yalnız şifreli çerçeve aktarır ] ◀─────────┼──│  cid tekrarsızlık │
 │  ağ dinleyici       │  │   ③ iroh (v3):  QUIC çoklu yol  ── doğrudan UDP (delik açma) ──────────────────────┼──│  açık kartlar     │
 └─────────────────────┘  │                     └─ yol yoksa: iroh-relay (HTTPS 443) ─────────────────────────┘  └───────────────────┘
          ▲               └──────────── Hepsi yarışır (happy eyeballs); kazanan kullanılır, ötekiler yedekte ──────┘
          │ sessiz push (uyandı / kart var)  ◀── push rölesi (mobile-app.md, aynı Worker)
```

**Katmanlar:**
- **Yol:** LAN, röle ya da iroh. Değişebilir, kopabilir.
- **Kanal:** uçtan uca şifreleme. Her bağlantıda yeniden kurulur.
- **Oturum:** `sid` + `seq`. Bağlantıdan uzun yaşar. Kullanıcı yalnız bu katmanı görür.

## 4. Ağ değişimine dayanmak

### 4.1 Gerçekler (platform sınırları)
- **iOS:** Önemli olan uygulamanın arka planda olması değil, **askıya alınmasıdır.** Askıdaki uygulamanın soketleri yaşamaz. `beginBackgroundTask` en çok ~30 sn verir. WebSocket, arka plan `URLSession` türleri arasında yok [20]. Sonuç: arka planda bağlantı tutmayı denemeyiz. Bunu push bildirimleri yapar (mobile-app.md'deki şifreli push rölesi). Öne gelince sürdürme 1 sn altında olmalı.
- **İstisna, ses modu:** `audio` arka plan modunda ses oturumu açık oldukça uygulama çalışır, yani soket yaşar [21]. Bu sürede Wi-Fi'den hücresele geçiş **bağlantı açıkken** olur ve sürdürme katmanı bunu kapatmalıdır.
- **QUIC göçü:** Apple, göç olmadan Wi-Fi'den hücresele geçişte yeni bağlantı kurulduğunu ve uygulamanın takıldığını söylüyor. Bunun çaresi göç ya da çoklu yol (`multipathServiceType = .handover`) [22]. Ama bunun için sunucu da MPTCP ya da QUIC göçünü desteklemeli. iOS 26'da QUIC göçü sırasında `libquic` çökmesi bildirilmiş [23]. Bu yüzden v3'te iroh'un **kendi** QUIC'i (quinn tabanlı) güvenli seçimdir, sistem QUIC'i değil.
- **Android:** Doze ağı ve işlemciyi kısar. Zamanı kritik işler için yüksek öncelikli FCM önerilir. Bildirim üretmeyen yüksek öncelikli mesajlar zamanla düşürülür [24]. Android 15+'ta `dataSync` ön plan servisi günde en çok 6 saat çalışabilir [25]. Bu yüzden Android'de de "bildirim + öne gelince sürdür" yolunu izleriz. Ses modunda `mediaPlayback` ya da `phoneCall` türü servis kullanılır.
- **Ağ değişimini fark etme:** `expo-network` içindeki `addNetworkStateListener` Wi-Fi/hücresel değişimini bildirir [26]. Arkada iOS'ta NWPathMonitor çalışır. v2 telefonu bunu bugün dinlemiyor; en ucuz kazanç bu.
- **Dizüstü uyku:** Uykuda bütün yollar ölür, hiçbir teknik bunu aşamaz. Yapılacaklar:
  1. Uykudan hemen önce telefona `{t:'sleeping'}` gönder. Electron `powerMonitor` pencereden hub'a iletir.
  2. Telefon "Bilgisayar uyuyor (son görülme 14:02)" yazsın, "çevrimdışı" değil.
  3. Uyanınca hub 30 sn'lik tarama zamanlayıcısını beklemeden yolları hemen yeniden kursun. Röleye bağlansın ve telefona **sessiz push** göndersin.
  4. Hub'ın bugünkü `keepAwake` özelliği (telefon bağlıyken 1 saat uyumama) kalsın.

### 4.2 Oturum sürdürme tasarımı (05'teki `seq` ve HUB-19 ile aynı)
- **Kimlik:** `ready` cevabı `sid` (oturum kimliği, cihaza bağlı) ve `epoch` taşır. Hub her olaya artan bir `s` verir.
- **Onay:** Telefon her 1 sn'de ya da 64 olayda bir `ack s` gönderir.
- **Halka:** Hub cihaz başına **4 MB / 10 dk** saklar; bu, 05'teki telefon bayt sınırıyla aynı.
- **Yeniden bağlanınca:** Önce yeni el sıkışma yapılır, sonra `resume {sid, epoch, last: s}` gönderilir.
  - Halkada varsa eksik olaylar sırayla gelir. Kart, metin ve durum hiçbiri kaybolmaz.
  - Yoksa (hub yeniden başlamış, epoch değişmiş, halka taşmış) `resync` olur: `chats`, açık kartlar ve izlenen sohbetin son 50 öğesi (05'teki sayfalama).
- **Güvenlik:** `resume` taşıyıcı jeton (bearer) değildir. Yalnız yeni ve doğrulanmış kanal içinde, aynı cihaz kimliğiyle kabul edilir. Sayaçlı kanal her bağlantıda sıfırdan başlar, bu yüzden tekrar koruması bozulmaz.
- **Telefondan giden çağrılar:**
  - Her çağrının bir `cid` kimliği olur. Hub son 256 `cid`'i 10 dk boyunca hatırlar; tekrar gelen çağrı yeniden çalışmaz, eski sonucu döner. Böylece tekrar gönderilen bir mesaj ajana iki kez gitmez.
  - Giden kutusu **diske** yazılır (dosya, 0600). İzin kartı cevapları en öncelikli şeritte gider.
  - Kart cevabı `ask-id` ile tekrarsızdır ve "ilk cevap kazanır" kuralı korunur.
- **Ölü bağlantı:**
  - Telefon ön plandayken 10 sn'de bir ping atar ve 2 cevapsız ping'de bağlantıyı ölü sayar.
  - Ağ değiştiği anda eski bağlantıyı beklemez, **hemen** yeni bağlantıyı yarıştırır. Yeni bağlantı kazanınca eskisi kapatılır (make-before-break).
- **Adres yarışı:** Bütün adresler 250 ms arayla aynı anda denenir (happy eyeballs). Sıra: LAN → röle → (v3) iroh. Yeniden deneme üstel artar ve rastgele sapma (jitter) eklenir: 0,5 → 1 → 2 … 30 sn.
- **Arayüz (kopma görünmesin):**
  - İlk **4 sn** hiçbir şey gösterilmez. Mesaj yazılabilir, kart cevaplanabilir; ikisi de "gönderiliyor" diye işaretlenir.
  - 4–30 sn arası ince bir "yeniden bağlanıyor" gösterilir.
  - 30 sn'den sonra sebebiyle birlikte gösterilir: uyuyor, ağ yok ya da bilgisayara ulaşılamıyor.
  - Kart ekranı açık kalır, kart hiç kaybolmaz.
- **Ses modu:**
  - Ses çerçevelerinin ayrı bir `seq`'i ve 2 sn'lik halkası olur. Opus FEC ve 60–120 ms titreşim tamponu (jitter buffer) kullanılır.
  - v2'de (TCP/WSS) geçişte ~0,5–1,5 sn boşluk beklenir. Bu, tampon ve kısa bir "bağlanıyor" tonuyla örtülür.
  - v3'te (iroh çoklu yol) hedef ≤ 300 ms boşluktur.

### 4.3 Yeniden bağlanma pratikte ne sürer (tahmin; BAG-13 ölçecek)
| Adım | v2 bugün | v2 + öneriler | v3 iroh |
|---|---|---|---|
| Değişimi fark etme | 25–50 sn (ping) ya da öne gelme | ≤ 1 sn (ağ dinleyici) | Aynı bağlantıda yol değişir |
| Yeni yol bulma | Sıralı, ölü adres başına 5 sn | Paralel yarış, ~0,2–0,5 sn | Yollar zaten sıcak |
| Bağlantı kurma | TCP+TLS+WS+el sıkışma+auth ≈ 4–5 RTT | Aynı, hücreselde ≈ 0,3–0,8 sn | Göç: 0 RTT, kopma yok |
| Kaçanları alma | Tüm liste yeniden, aradakiler kayıp | `resume`: yalnız eksikler | Gerek yok (aynı akış) |
| **Kullanıcının gördüğü** | "Çevrimdışı", 15+ sn | **Hiçbir şey** (< 4 sn) | Hiçbir şey |

## 5. Güvenlik
- **Eşleme uçtan uca kalır.** QR kodu ve 6 haneli karşılaştırma aynen sürer. Röle eşlemeye katılmaz.
- **Posta kutusu kimliği** her iki taraf tarafından türetilir: `HKDF(paylaşılan_sır, "faustian-mailbox-1")`, 128 bit. Bu sırrı yalnız iki taraf hesaplayabilir; röle kimin kiminle konuştuğunu bilmez.
  - Her rolün (hub ya da telefon) ayrıca türetilmiş bir **rol jetonu** olur. Röle ilk kayıtta jetonun özetini saklar ve sonraki bağlantılarda yalnız doğru jetonu kabul eder.
- **Röle neyi görür, neyi görmez:**
  - Görür: IP adresleri, çerçeve boyutları, zamanlama.
  - Görmez: içerik.
  - Kural: kayıt (log) yok, depolama yok, yalnız bellekte hız sınırı. Kaynak kodu açık olur (push rölesiyle aynı ilke).
- **Telefon el sıkışması v2 (ileri gizlilik):** Röle bütün trafiği şifreli olarak kaydedebilir. Bugün telefon anahtarı çalınırsa kayıtlı **geçmiş** trafik çözülebilir. Bu yüzden telefon el sıkışmasını bilgisayarlar arası el sıkışmaya (`handshake.js`, KK benzeri, geçici anahtar) eşitleyelim. Eski telefonlar v1 ile LAN'da çalışmaya devam etsin. **Röle yolu v2 el sıkışmasını şart koşsun.**
- **Kayıp telefon:**
  1. Bilgisayardan **ya da başka bir eşli telefondan** iptal edilir. Bu, `revoke` işlemini telefona açmak demek; Face ID onayıyla.
  2. İptal edilince hub o posta kutusunu rölede siler; röle soketleri kapatır ve kutuyu reddeder. Böylece eski anahtarla röleden de girilemez.
  3. Cihaz listesinde "son görülme, yol (LAN/röle), ülke" gösterilir. Tanımadığın bir bağlantı görürsen tek dokunuşla iptal edersin.
  4. Telefonda "uygulama kilidi" (Face ID, `prefs.lockOpen`) uzaktan erişim açıkken önerilsin.
  5. Anahtar Keychain/Keystore'da "yalnız bu cihaz" seçeneğiyle tutulur.
- **13-sahip-kararlari §5 ile uyum:** "Yeni ağ kapısı yok." Röle yolunda hub **hiç dinlemez**, yalnız dışarıya bağlanır. Bu, bugünkü LAN dinlemesinden bile daha kapalıdır. iroh bir UDP soketi açar, ama yalnız eşli anahtarlardan gelen doğrulanmış QUIC'i kabul eder; TCP dinlemesi yoktur. Bu durum 13'e not olarak düşülmeli.

## 6. Öneri

### 6.1 v2 için (önümüzdeki 2–3 beta)
1. **beta.22: "kopma görünmesin" paketi, altyapısız.**
   - İçerik: ağ dinleyici, adres yarışı, üstel geri çekilme, telefonda ping, diskte giden kutusu, 4 sn sessiz arayüz, uyku bildirimi (BAG-01…08).
   - Sonuç: Evde Wi-Fi ↔ hücresel geçişi zaten kopuktu, ama oda değişimi, kısa kopmalar ve öne gelme görünmez hale gelir.
2. **beta.23: oturum sürdürme** (`sid`/`seq`/`ack`/`cid`, BAG-04/05). Hub ve telefon birlikte; eski telefonlar `features` içinde `resume` görmezse bugünkü gibi çalışır.
3. **beta.24: Faustian rölesi + telefon el sıkışması v2** (BAG-09…12).
   - Bu, evden çıkınca da bağlı kalmayı sağlayan adımdır.
   - Röle, ayarlarda `remote.methods` içinde yeni bir `relay` yöntemi olur. İlk eşlemede varsayılan açık olsun mu, sahip karar verecek (öneri: **açık**).
   - Hızlı tünel kapalı kalır. Kullanıcının kendi adlı tüneli ileri kullanıcılar için durur.
   - Röle, mobile-app.md'deki push rölesiyle **aynı Worker**'da (`relay/`) çalışır.
   - Bekleyen hub, Durable Object'in **WebSocket hibernation** ve otomatik ping cevabı özellikleriyle neredeyse sıfır maliyet tutar.
4. **Toplam emek:** yaklaşık 3–4 mühendis-haftası (S×8 + M×4; aşağıdaki tablo).

**Sahibin kurması gerekenler (v2):**
- Bir Cloudflare hesabı (ücretsiz) ve `wrangler deploy`. CI'dan da yapılabilir; gerekenler bir API jetonu ve hesap kimliği.
- Alan adı **şart değil:** `*.workers.dev` alt alanı ücretsizdir. İleride `relay.faustian.<tld>` gibi bir ad iyi olur.
- Kullanıcıya düşen: **hiçbir şey.**

### 6.2 v3 için (hedef)
- **Taşıma:** Rust yardımcısı **`faustian-net`** (iroh 1.0 uç noktası). `faustian-mcp` ve `faustian-term` ile aynı desende çalışır; Node hub ile yerel soketten konuşur. P4/P5'te Rust hub gelince doğrudan crate olarak kullanılır.
- **Telefon:** iroh-ffi'nin Swift/Kotlin bağlamalarını saran bir Expo modülü (`modules/faustian-net`). Uygulamada bunun için zaten yerli bir Swift modülü var: `faustian-crypto`.
- **Yollar:**
  - iroh yerel keşif (LAN) → delik açma (doğrudan UDP) → iroh-relay (HTTPS 443).
  - UDP tamamen kapalı ağlar için v2'nin WSS rölesi yedek olarak kalır; iroh'un rölesi de 443 üstünden çalışır.
- **Kimlik:** Eşleme QR'ı iroh `EndpointId`'sini (Ed25519) taşır. "Adrese değil anahtara bağlan" yaklaşımı v2'nin cihaz anahtarı modeliyle örtüşür.
- **Röleler:**
  - P1–P2 (iç ve kapalı beta): n0'ın açık röleleri. Ücretsiz ama hız sınırlı; üretim için tasarlanmadı.
  - P3'ten sonra: iki seçenek var.
    - (a) iroh Services Pro: 19 $/ay, dünyada 4 paylaşılan röle.
    - (b) Kendi `iroh-relay`'imiz: iki bölgede küçük VPS, ~10 $/ay.
  - Kullanıcı kendi röle adresini girebilir.
- **Oturum katmanı** (HUB-19 + bu belgedeki `resume`) taşımadan bağımsızdır. iroh'ta da aynen çalışır, çünkü iOS askıya alma her taşımayı keser.
- **Bilgisayarlar arası** (`peers.js`) de aynı iroh yoluna taşınır. multi-machine.md'deki "ikisi de NAT arkasında ve tünel yok, bağlantı yok" boşluğu kapanır.

### 6.3 Geçiş yolu
- **v2 beta.22–24:** LAN + WSS röle + sürdürme.
- **v3 P0:** iroh denemesi; ölçümler v2 rölesiyle karşılaştırılır.
- **v3 P1:** `faustian-net` ve protokol 4'te `resume`.
- **v3 P2:** Telefonda iroh. Eski telefonlar ve v2 hub'ı WSS röle ile çalışmaya devam eder; röle protokolü sürümlenir.
- **v3 P3:** Ses modu iroh üstünde; peers iroh'a taşınır.
- **v3 P4:** Varsayılan iroh, WSS röle yedekte. Eşleşmeler korunur, çünkü anahtarlar `remote/key.json`'da kalır (08'deki devir planıyla uyumlu).

## 7. Açık sorular (sahibe)
1. **05-S3 değişiyor mu?** "Röle 3.0'dan sonra" yerine "röle v2 betalarında". Öneri: **evet.** İstenen "her yerden, kopmadan" ancak böyle karşılanır.
2. Röleyi kim işletir? Faustian projesinin hesabı mı (öneri), yoksa her kullanıcı kendi Worker'ını mı kurar ("kendin barındır" düğmesi seçenek olarak dursun)?
3. Rölede cihaz başına günlük bayt sınırı olsun mu? Öneri: 2 GB/gün, aşılınca yalnız LAN.
4. Aynı Wi-Fi'deyken de röle bağlantısı sıcak tutulsun mu? Bu, geçişi anlık yapar ama biraz pil harcar. Öneri: yalnız uygulama ön plandayken.
5. Röle IP adreslerini görür; "Data Not Collected" etiketiyle uyum için kayıt tutmama yeterli mi? Hukuki göz gerekebilir.
6. iroh için RN bağlamasını biz yazıp bakımını üstleniyoruz. Bunun için 4. mühendis (13/44) mi ayrılsın?
7. Kısıtlı ülkelerde (CF ya da UDP engelli) ne yapılsın? Öneri: kendi röle adresini girme seçeneği yeterli.
8. Telefon el sıkışması v2 zorunlu olunca eski uygulama sürümleri röleyi kullanamaz. Kabul mü? (LAN'da çalışmaya devam ederler.)

## Kaynaklar
1. CF hızlı tünel sınırları: https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/trycloudflare/
2. Adlı tünel için alan adı gerekir: https://flaviocopes.com/cloudflare-tunnel/
3. Tunnels for Platforms (1.000 ücretsiz, 4,50 $/ek tünel): https://developers.cloudflare.com/tunnel/features/tunnels-for-platforms/
4. Cloudflare Zero Trust ücretsiz 50 kullanıcı: https://blog.cloudflare.com/teams-plans
5. Tailscale Peer Relays GA: https://tailscale.com/blog/peer-relays-ga · DERP: https://tailscale.com/docs/reference/derp-servers
6. Tailscale fiyat v4 (Nisan 2026): https://tailscale.com/blog/pricing-v4
7. tsnet kimlik doğrulama: https://tailscale.com/kb/1244/tsnet
8. libtailscale: https://github.com/tailscale/libtailscale · Flutter: https://pub.dev/packages/libtailscale
9. WireGuard (dolaşım, NAT geçişi yok): https://www.wireguard.com/
10. iroh 1.0: https://iroh.computer/blog/v1
11. iroh delik açma: https://docs.iroh.computer/concepts/holepunching
12. iroh fiyat: https://iroh.computer/pricing · https://docs.iroh.computer/iroh-services/relays/managed
13. iroh JS (Node) bağlaması: https://docs.iroh.computer/languages/javascript · Swift: https://github.com/n0-computer/iroh-swift
14. libp2p NAT geçişi ölçümü: https://arxiv.org/abs/2510.27500
15. Circuit relay v2 sınırları: https://pkg.go.dev/github.com/libp2p/go-libp2p/p2p/protocol/circuitv2/relay
16. CF TURN fiyatı: https://developers.cloudflare.com/realtime/turn/faq/
17. https://github.com/react-native-webrtc/react-native-webrtc · https://github.com/murat-dogan/node-datachannel
18. Durable Objects fiyatı (20:1, hibernation): https://developers.cloudflare.com/durable-objects/platform/pricing/
19. ngrok ücretsiz plan: https://ngrok.com/docs/pricing-limits/free-plan-limits
20. iOS arka plan soketleri (Apple DTS): https://developer.apple.com/forums/thread/716118 · https://developer.apple.com/documentation/uikit/extending-your-app-s-background-execution-time
21. Arka plan modları: https://developer.apple.com/documentation/xcode/configuring-background-execution-modes
22. WWDC22 10078 (QUIC göçü, handover): https://developer.apple.com/videos/play/wwdc2022/10078/
23. iOS 26 QUIC göçü çökmesi: https://developer.apple.com/forums/thread/829484
24. Doze: https://developer.android.com/training/monitoring-device-state/doze-standby · FCM öncelik: https://firebase.google.com/docs/cloud-messaging/android-message-priority
25. Ön plan servis süreleri: https://developer.android.com/develop/background-work/services/fgs/timeout
26. expo-network: https://docs.expo.dev/versions/latest/sdk/network/
27. Sürdürme örneği (Discord gateway resume, seq): https://discord.com/developers/docs/events/gateway#resuming

## Yeni proje görevleri
Boy: S ≤ 2 gün, M 3–5 gün, L 1–2 hafta (08 ile aynı).

| id | iş | boy | faz | bağlı | kabul ölçütü |
|---|---|---|---|---|---|
| BAG-01 | Telefonda ağ değişimi dinleyicisi, anında yeniden bağlanma | S | v2-beta | — | Wi-Fi kapatılınca ≤ 1 sn içinde yeni deneme başlar (birim testi + elle) |
| BAG-02 | Adres yarışı (happy eyeballs), make-before-break | S | v2-beta | — | 3 ölü LAN adresi + 1 çalışan adresle bağlantı ≤ 2 sn (bugün ≥ 15 sn) |
| BAG-03 | Üstel geri çekilme + jitter, telefonda 10 sn ping | S | v2-beta | — | Ölü bağlantı ön planda ≤ 25 sn'de fark edilir; 100 telefon aynı anda yüklenmez |
| BAG-04 | Oturum sürdürme: `sid`, `seq`, `ack`, hub halkası, `resume`/`resync` | M | v2-beta | — | 30 sn kopukluk sırasında üretilen 500 güncelleme kayıpsız ve sırayla gelir; halka taşarsa `resync` |
| BAG-05 | Çağrı kimliği (`cid`) ile tekrarsızlık | S | v2-beta | BAG-04 | Aynı `post` iki kez gelirse ajana tek mesaj gider; testte kanıtlı |
| BAG-06 | Giden kutusu diske (0600), kart cevapları öncelikli | S | v2-beta | BAG-05 | Uygulama öldürülüp açılınca bekleyen mesaj ve kart cevabı tam bir kez gider |
| BAG-07 | Arayüz: 4 sn sessizlik, sebepli durum (uyuyor / ağ yok / ulaşılamıyor) | S | v2-beta | BAG-01 | Wi-Fi ↔ hücresel geçişinde ekranda "çevrimdışı" görünmez; kart ekranı açık kalır |
| BAG-08 | Bilgisayar uyku/uyanma: `sleeping` bildirimi, uyanınca anında yollar + sessiz push | M | v2-beta | push rölesi (mobile-app M3) | Uyanıştan ≤ 5 sn sonra telefon (ön planda) bağlı; uykuda "uyuyor" yazar |
| BAG-09 | Faustian rölesi: Worker + Durable Object, posta kutusu, rol jetonu, hibernation | M | v2-beta | — | Röle hiçbir şey kaydetmez (kod incelemesi); boşta bekleyen hub ücretli süre üretmez; yük testi 1.000 kutu |
| BAG-10 | Hub'da `relay` yöntemi: giden WSS, yeniden bağlanma, cihaz başına kutu | M | v2-beta | BAG-09 | Hub hiç dinlemeden hücreseldeki telefon ≤ 2 sn'de bağlanır; dizüstü ağ değişince ≤ 5 sn'de geri gelir |
| BAG-11 | Telefon el sıkışması v2 (ileri gizlilik, KK benzeri), v1 LAN'da kalır | M | v2-beta | — | Kayıtlı trafik çalınan uzun ömürlü anahtarla çözülemez (test); eski uygulama LAN'da çalışır |
| BAG-12 | Kayıp telefon: başka cihazdan iptal, rölede kutu silme, son görülme / yol listesi | S | v2-beta | BAG-10 | İptalden ≤ 2 sn sonra eski anahtar LAN'dan da röleden de reddedilir |
| BAG-13 | Geçiş ölçüm düzeneği (Wi-Fi→hücresel, uyku, röle) p50/p95 | S | v2-beta | BAG-04 | Raporda 4.3 tablosu gerçek sayılarla; CI'da sahte ağ geçişi testi |
| BAG-20 | iroh denemesi: Rust `faustian-net` + iOS/Android Expo modülü | L | v3 P0 | — | 20 gerçek ağ çiftinde doğrudan bağlantı oranı ve geçiş boşluğu ölçülür; Electron'suz çalışır |
| BAG-21 | Protokol 4'te `resume`/`seq`, taşımadan bağımsız | M | v3 P1 | HUB-19, BAG-04 | Aynı test LAN, WSS röle ve iroh'ta geçer |
| BAG-22 | `faustian-net` üretim: uç nokta, yerel keşif, röle seçimi, hub soketi | L | v3 P1 | BAG-20 | Hub yeniden başlarken iroh uç noktası yaşar; 13/5 notu yazılı |
| BAG-23 | Telefonda iroh yolu, WSS röle yedek, yol göstergesi | L | v3 P2 | BAG-22 | Wi-Fi → hücreselde akan metin kesilmez (≤ 300 ms boşluk) |
| BAG-24 | Üretim röleleri: iroh Services ya da 2 bölgede kendi `iroh-relay`'imiz, izleme | M | v3 P2 | BAG-22 | Röle düşerse ötekine ≤ 5 sn'de geçilir; aylık maliyet ≤ 25 $ |
| BAG-25 | Bilgisayarlar arası (peers) iroh'a | M | v3 P3 | BAG-22 | İki NAT arkası bilgisayar tünelsiz bağlanır |
| BAG-26 | Ses modu taşıması: QUIC datagram, Opus FEC, ayrı ses `seq`'i | L | v3 P3 | BAG-23, ses araştırması | Geçişte duyulur boşluk ≤ 300 ms; v2 rölesinde ≤ 1,5 sn |
| BAG-27 | QR'da `EndpointId`, anahtar döndürme, eşleşmelerin v2→v3 korunması | S | v3 P3 | BAG-23 | v2'de eşlenen telefon v3'e yeniden taranmadan geçer |
