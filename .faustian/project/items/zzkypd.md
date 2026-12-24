---
id: zzkypd
parent: vrgd9z
order: mn
title: "Docker · Hizmet genişletme: imaj, volume, ağ, olay akışı, compose servisleri, sağlık, portlar, gizli ortam"
status: todo
flags: [p2, hub, sonnet, dgw]
blockedBy: [va2qqd, rc0bns]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: L
tool: claude
---
v2'nin konteyner, compose, log, inspect ve temizlik işlemlerine (va2qqd ile taşınıyor) imaj, volume, ağ, olay akışı ve compose servis başına up/down/restart/build/pull eklenir. Ortam değişkenlerinde sırlar gizli.

Kapsadığı eşitlik satırları: DGW-04, DGW-05 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Cihazlar, çalıştırma yapılandırmaları, Docker … (va2qqd); CLI cihaz, Docker, ajan tarayıcısı ve önizleme… (rc0bns)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Docker · MCP araçları, hub'da onay kuralı ve m… (e6tthf); Docker · Ajan konteynerde çalışır: 'Bu bilgisa… (6mzdqh); Docker · Arayüz: editörde Docker sayfası (kont… (by65mt)
- Dalga: 25 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Konteyner, imaj, volume ve ağ için listele / başlat / durdur / yeniden başlat / sil / incele hub işlemleri var; v2 docker testi faustiand'a karşı geçiyor
- [ ] Compose: proje ve servis başına up, down, restart, build, pull; servis sağlığı ve portlar görünüyor (gerçek Docker gecelik testi)
- [ ] Canlı log (kuyruk boyu limit kaydından: docker.logTail), istatistik ve olay akışı `faustian docker events --json` ile akıyor (test)
- [ ] Ortam değişkenleri ve incelemede sır gibi görünen değerler her yüzeyde gizli (redact testi v2'den)
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
