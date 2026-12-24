---
id: e5c8ag
parent: gwwwkc
order: zy
title: "faustian changes: ajan değişikliklerini CLI'den listele, kabul et, reddet, sor, bekle"
status: todo
flags: [p2, cli, editor]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:01:40Z
rev: 5
account: claude-ravenbord
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Ajan değişiklik kümeleri hub'da (inceleme defteri) olduğu için inceleme uygulama kapalıyken de yapılır: `faustian changes list|show|watch|accept|reject|ask|wait|record`. 04'teki `faustian review …` / `accept` / `reject` adları `changes` altında toplandı (v2'nin `faustian reject` komutu izin kartını reddeder; plan/12 §2). Çakışma = çıkış 11; bekleyen hunk'larla zaman aşımı = 124.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,2 kişi-hafta):
- **CLI-2.1** Ajan değişiklikleri: changes list/show/diff/accept/reject/ask — M, P2; bağlı: hub change-set service (04/05-deep), Q1
- **ED-M1-41** `faustian changes list/show/watch` — M, P2; bağlı: ED-M1-34, ED-M1-39
- **ED-M1-42** `faustian changes accept/reject/ask`: dry-run, çıkış kodları, kiralama — M, P2; bağlı: ED-M1-35, ED-M1-41
- **ED-M1-44** `faustian changes record` ve `changes wait` (CI) — M, P2; bağlı: ED-M1-41

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md, plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (4 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 4 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenbord` (ravenbord). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
