---
id: 2fv6gv
parent: zy2eac
order: zzzzz
title: "Bilgisayarlar sayfası ve Link yönetimi: yetkiler, ad, sürekli kabul, orada başlat, giden kutusu, ayarlar"
status: todo
flags: [p2, guvenlik, opus]
blockedBy: [6ywhky]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-24T10:58:00Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
v2'nin Bilgisayarlar kenar çubuğu ve sayfası (`computerstree.js`, `machinesui.js`, `remote/machines-window.js`) v3'te `machines.*` işlemleri üstünde yeniden kurulacak (plan/05 §10), ama maddesi yoktu. Yetkiler güvenlik işidir.

Kapsadığı eşitlik satırları: LNK-02, LNK-03, LNK-04, LNK-05, LNK-06, LNK-07, LNK-08 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kabuk adası: sayfaların taşınması ve yeni tasa… (6ywhky)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); CLI v2 eşliği III-b: proje, iş, bilgisayar, ci… (z0a793); Docker · MCP araçları, hub'da onay kuralı ve m… (e6tthf)
- Dalga: 23 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] v2 machines-ui, computers-tree, machines-hub, machines-agents testleri v3'e karşı geçiyor
- [ ] Yeni bağlantı varsayılanı: görür ve yönlendirir, ajan başlatamaz; ajanlar ulaşamaz; hesaplar yalnız Başlat yetkisiyle görünür (test)
- [ ] Bilgisayar erişimi 12 saatte kapanıyor; 'çalışırken kabul et' açıkken kapanmıyor (sahte saat testi)
- [ ] machines.denyFiles, privateNetworks, discovery, outboxHours, agentReach ayarları uygulanıyor (birim testi)
- [ ] Kaldırılan telefon ve bilgisayar listelerden hemen düşüyor (pair-leftovers, remove-phone testleri)
- [ ] Bilgisayar limitleri (erişim süresi, giden kutusu saati, dakikada okuma 60, saatte ajan başlatma 6, dosya ve yükleme boyutu) limit kaydından okunuyor (test)
- [ ] Yalnız CLI kurulu sunucu Bilgisayarlar altında görünüyor; oradaki sohbetler yerel gibi açılıyor, yazılıyor, izin veriliyor (E1 hattıyla aynı senaryo, masaüstü tarafı)
