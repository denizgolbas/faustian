---
id: k1szsc
parent: zy2eac
order: zzzzzn
title: "Bağlantı · Yol seçimi: Otomatik / Wi-Fi / iroh / Cloudflare, telefonda ve masaüstünde"
status: todo
flags: [p2, hub, opus, secici]
blockedBy: [1kbrgt, c436nc, g95szh, b0ct5z]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:36:52Z
updated: 2026-12-24T10:48:25Z
rev: 2
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
Sahibin kararı (24 Aralık 2026): bağlantı yolu seçenekli olsun, "ne istersem oradan bağlanayım". Telefon başına ve bağlı bilgisayar başına yol: **Otomatik** (varsayılan: aynı Wi-Fi → iroh → Cloudflare yedek), **Yalnız aynı Wi-Fi**, **iroh**, **Cloudflare hızlı tünel**, **Cloudflare adlı tünel**. Masaüstünden (Bilgisayarlar / Telefon sayfası, `faustian phone route <id> <route>`) ve telefonun ayarlarından her an değişir. Kullanılan yol her zaman görünür: "Wi-Fi", "iroh doğrudan", "iroh röle", "Cloudflare". Zorlanan yol sessizce başka yola düşmez; başarısızsa söyler ve "Otomatik'e dön" önerir. Cloudflare tüneli kalır (plan/13). İlke: plan/13 "her otomatik seçimin elle seçeneği var". Güvenlik ve taşıma işi olduğu için acceptEdits. QR ve anahtar döndürme (bykmte) ile bilgisayarlar arası iroh (53q4cd) bu maddeyi bekler.

Kapsadığı eşitlik satırları: SEC-01, SEC-02 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · faustian-net üretim: uç nokta, yere… (1kbrgt); Bağlantı · v2 "kopma görünmesin" paketini v3 h… (c436nc); Bağlantı · Telefonda iroh yolu, WSS röle yedek… (g95szh); Bağlantı · Ücretsiz röle düzeni ve sınır davra… (b0ct5z)
- Bunu bekleyenler: Bağlantı · Bilgisayarlar arası (peers) iroh (53q4cd); Bağlantı · QR'da EndpointId, anahtar döndürme,… (bykmte); Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 24 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'İlke: her otomatik seçimin elle seçeneği var' ve plan/17 §8 (Tur 4b). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Telefon başına beş yol (Otomatik, Yalnız aynı Wi-Fi, iroh, Cloudflare hızlı tünel, Cloudflare adlı tünel) masaüstünde, telefonun ayarlarında ve `faustian phone route <id> <route>` ile seçiliyor; üçü de aynı değeri gösteriyor (E2E + CLI altın testi)
- [ ] Otomatik: aynı Wi-Fi → iroh → Cloudflare sırası; ağ değişince yol değişiyor ve rozet 2 sn içinde güncelleniyor (ağ benzetimi testi)
- [ ] Kullanılan yol rozeti her zaman görünür: "Wi-Fi", "iroh doğrudan", "iroh röle", "Cloudflare" (masaüstü, telefon, `faustian phone list --json`)
- [ ] Zorlanan yol başarısızsa başka yola sessizce düşme 0: hata nedeniyle söyleniyor ve "Otomatik'e dön" düğmesi çıkıyor (her yol için hata enjeksiyonu testi)
- [ ] Bağlı bilgisayar başına da aynı seçici ve rozet var (Bilgisayarlar sayfası, `faustian machine route`)
- [ ] Yol seçimi yeniden başlatmada ve güncellemede korunuyor; v2'nin eşleme yolu seçimi (pair-method) v3'te bu seçicinin bir hâli (v2 pair-method testi)
- [ ] Cloudflare yedeği önceden hazırlanıyor: "Cloudflare yedeğini önceden hazırla" ayarı (Kapalı / Yalnız telefon eşliyken / Her zaman) Ayarlar sayfasında, telefon ayarlarında, `faustian phone prewarm` ile ve MCP ile değişiyor. Açıkken yedeğe düşüşte bağlantı 5 sn içinde kuruluyor; v2'deki 20 sn–2 dk DNS bekleyişi yok (ağ benzetimi testi, plan/13 ek karar)
