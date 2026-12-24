---
id: nn6yff
parent: sks0er
order: zy
title: "Hesap devri, çökme kurtarma ve yerinde güncelleme"
status: todo
flags: [p1, hub, opus]
blockedBy: [drtzqw, vymb19, fpbz85]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:07:40Z
rev: 5
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: sonnet
size: M
tool: claude
---
`chat.handover` (özet ya da transkriptle başka hesaba geçiş); hub çökünce sohbetler "uyuyor" olarak transkriptiyle geri gelir, üst üste çökmede güvenli kip; yerinde güncelleme: boşalt → uyut → günlüğe yaz → devret, terminaller faustian-term sayesinde yaşar.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **HUB-27** Hesap değiştirme: chat.handover (özet/transkript) — M, P1; bağlı: HUB-16
- **HUB-28** Çökme kurtarma ve güvenli mod — M, P1; bağlı: HUB-16, HUB-12
- **HUB-29** Yerinde güncelleme: boşalt, uyut, devret; terminalleri geri al — M, P1; bağlı: HUB-28, HUB-33

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve günlük (hafif/tam biçim, … (drtzqw); faustiand yaşam döngüsü: kilit, hub.json, boşt… (vymb19); faustian-term üretim: term.* işlemleri, ikili … (fpbz85)
- Bunu bekleyenler: Sohbet · Gerçek durumlar: alt işler, yarım kal… (forgt9); Sohbet · Sol listede yalnız sahibin sohbetleri… (kji5r2); Kapı G1: iç kullanım tamam (w8cq5q); LLM niyet katmanı ve ayrı özetleyici (istem en… (7mjda6); Hazırla ve değiştir: macOS, Windows zip (sürüm… (k3mpm5)
- Dalga: 15 (P1) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~53 saat** (aralık 19–134 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-27: UI, CLI and phone hand over; a blocked chat uses the transcript mode; the old chat gets a notice
- [ ] HUB-28: `kill -9` mid-turn → chats come back sleeping with transcript; 3 crashes in 5 min → safe mode shown in `hub status`
- [ ] HUB-29: Upgrade with a running turn and an open terminal: the turn ends, the terminal survives, nothing queued is lost
