---
id: b0ct5z
parent: zy2eac
order: zzzw
title: "Bağlantı · Ücretsiz röle düzeni ve sınır davranışı (Cloudflare Workers Free, n0 röleleri)"
status: todo
flags: [p2, baglanti, hub, opus]
blockedBy: [1kbrgt, c436nc]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:36:52Z
rev: 5
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Araştırmadaki BAG-24 "üretim röleleri, aylık ≤ 25 $" önerisi yalnız-ücretsiz kararıyla düştü (13). Yerine: Cloudflare Workers Free + Durable Objects rölesi, el sıkışma v2 (röle ve iroh yolunda zorunlu, K9), kayıp telefon iptali, kota sayacı ve "kendi ücretsiz Worker'ını kur" seçeneği. Kota dolunca röle o gün durur, LAN ve iroh sürer (14 §5).

Alt işler:
- **BAG-24 (ücretsiz)** Ücretsiz röle düzeni: Workers Free, n0 açık röleleri, sınır davranışı, %80 rozeti — M, P2; bağlı: BAG-22
- **BAG-09…12** (v2'den taşıma): Worker + DO rölesi, hub `relay` yöntemi, el sıkışma v2, kayıp telefon — M, P2

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Bağlantı · faustian-net üretim: uç nokta, yere… (1kbrgt); Bağlantı · v2 "kopma görünmesin" paketini v3 h… (c436nc)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Bağlantı · Yol seçimi: Otomatik / Wi-Fi / iroh… (k1szsc)
- Dalga: 23 (P2) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~36 saat** (aralık 13–91 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Aylık maliyet 0 $; ücretli plan ya da VPS yok
- [ ] Kota dolunca telefon LAN ve iroh ile sürer; durum satırında "uzak bağlantı bugün sınırda", bildirim yok
- [ ] İptalden ≤ 2 sn sonra eski anahtar LAN'dan da röleden de reddedilir
