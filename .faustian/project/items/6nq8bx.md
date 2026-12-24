---
id: 6nq8bx
parent: gwwwkc
order: zzynnn
title: "CLI · Ekransız sunucu kabul hattı: Docker'da temiz Linux, kurulumdan masaüstü bağlantısına, her PR'da"
status: todo
flags: [cli, p2, test, sonnet, dgw]
blockedBy: [90xbrh, 5xfp0y, ap8j9e]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:52:21Z
updated: 2026-12-24T10:58:00Z
rev: 2
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Sahibin kararı: kabul testi temiz bir Linux sunucusunda (Docker, ekransız) koşar ve her PR'da çalışır. Akış: kurulum → servis → hesap → ajan sohbeti → telefon eşleme → masaüstünden bağlanma. Pencere paketi hiç kurulmaz.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4e: retrocket haftalık sınırda (Cuma 07:00), P0/P1 ve 6nq8bx ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: CLI · Ekransız sunucu: hesap ekleme (cihaz kod… (90xbrh); faustian-server paketi, imzalı kurulum betikle… (5xfp0y); CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 25 (CLI) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Faustian editörsüz, yalnız CLI ile tam çalışır' ve 'Sunucuya yalnız CLI kurmak yeter'; plan/17 §9 CLI sütunu (Tur 4d). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Temiz Debian ve Ubuntu kapsayıcısında `curl … | sh` → `faustian service install` → `faustian account add` (sahte giriş) → `faustian start` (sahte ajan) → mesaj ve izin kartı → `faustian phone pair` (sahte telefon QR'ı çözüp eşleşiyor) adımları geçiyor
- [ ] İkinci kapsayıcı 'masaüstü' rolünde (yalnız CLI) sunucuyu `faustian machine add` ile Bilgisayarlar'a ekliyor, oradaki sohbeti okuyup mesaj gönderiyor ve izin veriyor
- [ ] Hat her PR'da çalışıyor, ≤ 12 dk; açık port gerekmiyor (yalnız dışa bağlantı); kırmızıysa birleştirme yok (CI kuralı)
- [ ] macOS ve Windows'ta aynı akış pencere paketi kurulmadan her PR'da (ap8j9e şeridi) geçiyor
- [ ] Ekransız hatta Docker, Git ve worktree adımları: `faustian docker ps`, `faustian git status/commit`, `faustian worktree new/list/rm` sunucuda geçiyor
