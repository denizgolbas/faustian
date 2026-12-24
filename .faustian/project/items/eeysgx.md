---
id: eeysgx
parent: 3r3s9w
order: t
title: Delta üretimi CI'da ve istemcide uygulama
status: todo
flags: [p1, release, opus]
blockedBy: [wbs1te, k3mpm5]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenboard
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-retrocket
reviewModel: sonnet
size: M
tool: claude
---
Hazırla-değiştir kurulumu ve delta güncellemeleri maddesinin alt işi.

Alt işler:
- **REL-1.8** Delta üretimi CI'da ve istemcide uygulama — M, P1; bağlı: REL-0.5, REL-1.7

Kaynak: üst madde (3r3s9w); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-retrocket` (retrocket); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: sıralı — Hazırla-değiştir kurulumu ve delta günce alt işleri
- Önce bitmesi gerekenler: Deneme: sürdürülebilir güncelleyici, dosya baş… (wbs1te); Hazırla ve değiştir: macOS, Windows zip (sürüm… (k3mpm5)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 17 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] REL-1.8: The `deltas` job publishes deltas below 60% of full for the last 2 versions. The client uses a delta when the installed manifest matches and falls back to full on any mismatch (tamper test).

- **wbs1te incelemesinden şart (24 Aralık 2026):** delta uygulama sembolik bağ üzerinden yazmamalı (hedef yolun her parçası denetlenir), ve delta arşivi imzalı feed ile bağlanmalı (feed, delta dosyasının özetini taşır; özet tutmayan delta uygulanmaz). Ayrıntı: PR #122 inceleme yorumu.
