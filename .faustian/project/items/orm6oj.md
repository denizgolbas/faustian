---
id: orm6oj
parent: sks0er
order: zzzzzzzze
title: Test · Uygulama ve simülatör testleri pencere açmadan (offscreen GPUI)
status: todo
flags: [p1, test, opus]
blockedBy: [615h7m, yf99c9, c1ef6v]
createdBy: agent Kayıkçı Nuri
draft: true
created: 2026-12-24T09:42:41Z
updated: 2026-12-24T10:59:21Z
rev: 4
account: claude-ravenboard
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: M
tool: claude
---
Ajanların testleri sahibin önüne pencere çıkarmaz: GPUI için offscreen/headless kip, web adaları için görünmez tarayıcı, simülatör headless. Kısayol ve pano testleri gerçek klavye/fare olmadan.

Kaynak: plan/16-sahip-istekleri-beta22-tr.md (v2 beta.22'de yapılan sahip istekleri). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test T-0.2: GPUI başsız (headless) çizim yanıtı (615h7m); Test T-0.1: sürücü (driver) denemesi (yf99c9); Rust çalışma alanı, lisans kuralları ve perfor… (c1ef6v)
- Bunu bekleyenler: Test T-1.4: E2E Harness, sahneler ve ilk işlev… (amv2br); Test T-1.7: görünüm anlık görüntüleri ve ada s… (eaaknp); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 12 (P1) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün test takımı koşarken açılan pencere sayısı 0 ve odak değişimi 0 (CI'da pencere sayacıyla denetlenir)
- [ ] Simülatör testleri yalnız headless simctl ile; Simulator.app açılmıyor (süreç listesi denetimi)
- [ ] Cmd/Ctrl+Shift+P ve kopyala/kes/yapıştır/tümünü seç testleri gerçek klavye ve fare olmadan headless koşuyor ve geçiyor
