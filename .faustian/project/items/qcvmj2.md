---
id: qcvmj2
parent: pwfs1v
order: "y"
title: "Çoklu pencere, proje seçici, faustian-preview:// açma, tek örnek"
status: todo
flags: [p1, ui, opus]
blockedBy: [ydm9g7]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:59:21Z
rev: 3
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: M
tool: claude
---
Pencere, üst çubuk, komut çubuğu, ayarlar, tuşlar maddesinin alt işi.

Alt işler:
- **UI-1.30** Çoklu pencere, proje seçici, faustian-preview:// açma, tek örnek — M, P1; bağlı: UI-1.4

Kaynak: üst madde (pwfs1v); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Pencere, üst çubuk, komut çubuğu, ayarla alt işleri
- Önce bitmesi gerekenler: Uygulama, pencere, Workspace varlıkları; state… (ydm9g7)
- Bunu bekleyenler: Taşıma: VS Code durumu ve ayarları, Store ayar… (nxx60h); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 15 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] UI-1.30: ikinci açılış var olan uygulamayı öne getirip hedefi açıyor
- [ ] v2 üst çubuğundaki her düğme çalışıyor
- [ ] 52 faustian.* ayarı okunuyor
- [ ] Açık ve koyu temada bütün üst çubuk ekranlarının görünüm anlık görüntüsü var
