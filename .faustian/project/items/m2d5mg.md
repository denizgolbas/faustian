---
id: m2d5mg
parent: zy2eac
order: zzzzznnnnnn
title: "Esnek arayüz · Özelleştirme: her kısayolu yeniden eşleme, yoğunluk (sıkı / rahat), yazı boyutu, tek token dosyasından kullanıcı teması"
status: todo
flags: [p2, ui, sonnet, secici]
blockedBy: [v57vpn, 00fyzh, 0tp3s2]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T11:51:23Z
updated: 2026-12-24T11:51:23Z
rev: 1
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Her kısayol yeniden eşlenir; yoğunluk ve yazı boyutu ayarlanır; kullanıcı temaları tasarım sisteminin token dosyası biçiminde tek dosyadan yüklenir.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Belirteç hattı, zorunlu a11y/test_id'li bileşe… (v57vpn); Eylem kaydı, VS Code tabanlı kısayol motoru ve… (00fyzh); Seçici sözleşmesi: her otomatik seçimin elle s… (0tp3s2)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 23 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Karar: esnek arayüz' ve plan/03 sahip kararı (Tur 4h). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Kısayol düzenleyici her eylemi listeliyor; çakışmayı gösteriyor; değişiklik keymap.json'a yazılıyor ve `faustian keys set` ile de yapılıyor (test)
- [ ] Yoğunluk sıkı / rahat ve yazı boyutu (`ui.fontSize`) bütün yerli panellerde ve adalarda aynı anda uygulanıyor (görünüm anlık görüntü testi)
- [ ] Kullanıcı teması tek token dosyasından yükleniyor; eksik token varsayılandan geliyor; geçersiz dosya nedenini söyleyerek reddediliyor (test)
- [ ] Tema, yoğunluk ve yazı boyutu seçicileri Ayarlar, CLI ve MCP'de; kullanılan değer görünüyor (0tp3s2 tablo testi)
