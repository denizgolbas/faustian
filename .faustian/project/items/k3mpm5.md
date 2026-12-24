---
id: k3mpm5
parent: 3r3s9w
order: "n"
title: "Hazırla ve değiştir: macOS, Windows zip (sürüm klasörleri + stub), setup, Linux tar"
status: todo
flags: [p1, release, opus]
blockedBy: [6z0rqg, nn6yff]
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
size: L
tool: claude
---
Hazırla-değiştir kurulumu ve delta güncellemeleri maddesinin alt işi.

Alt işler:
- **REL-1.7** Hazırla ve değiştir: macOS, Windows zip (sürüm klasörleri + stub), setup, Linux tar — L, P1; bağlı: REL-1.6, HUB-29

Kaynak: üst madde (3r3s9w); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-retrocket` (retrocket); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: sıralı — Hazırla-değiştir kurulumu ve delta günce alt işleri
- Önce bitmesi gerekenler: Güncelleyici: imzalı akış, kanallar, sürdürüle… (6z0rqg); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff)
- Bunu bekleyenler: Taşıma güvencesi: iş taşıma, ek-yalnız kural d… (f49pby); Kapı G1: iç kullanım tamam (w8cq5q); Preview paketleri ve sürüm duman testleri: Lin… (z3gr7n); Delta üretimi CI'da ve istemcide uygulama (eeysgx)
- Dalga: 16 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] REL-1.7: On each install kind, three releases in a row update in place (G1). A swap killed mid-way leaves a runnable app. Failing the health check twice rolls back to the previous version and marks the bad one.
