---
id: e5c8ag
parent: gwwwkc
order: zy
title: "faustian changes: ajan değişikliklerini CLI'den listele, kabul et, reddet, sor, bekle"
status: todo
flags: [p2, cli, editor, sonnet]
blockedBy: [580fxe, avj5r5, z8sqwq, w8cq5q, kzejng]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:58:44Z
rev: 3
size: L
---
Ajan değişiklik kümeleri hub'da (inceleme defteri) olduğu için inceleme uygulama kapalıyken de yapılır: `faustian changes list|show|watch|accept|reject|ask|wait|record`. 04'teki `faustian review …` / `accept` / `reject` adları `changes` altında toplandı (v2'nin `faustian reject` komutu izin kartını reddeder; plan/12 §2). Çakışma = çıkış 11; bekleyen hunk'larla zaman aşımı = 124.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,2 kişi-hafta):
- **CLI-2.1** Ajan değişiklikleri: changes list/show/diff/accept/reject/ask — M, P2; bağlı: hub change-set service (04/05-deep), Q1
- **ED-M1-41** `faustian changes list/show/watch` — M, P2; bağlı: ED-M1-34, ED-M1-39
- **ED-M1-42** `faustian changes accept/reject/ask`: dry-run, çıkış kodları, kiralama — M, P2; bağlı: ED-M1-35, ED-M1-41
- **ED-M1-44** `faustian changes record` ve `changes wait` (CI) — M, P2; bağlı: ED-M1-41

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md, plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — changes zinciri: **bu iş** → faustian diff, open --wait, pr
- Önce bitmesi gerekenler: Sahibin ★ kararları (580fxe); Yeniden oynatma, ReviewStore, atıf ve red bild… (avj5r5); Hub tarafı inceleme: blob deposu, ACP gözlem k… (z8sqwq); Kapı G1: iç kullanım tamam (w8cq5q); İnceleme defteri v1 (hub yazar) ve changes.* i… (kzejng)
- Bunu bekleyenler: Ses · Kod, fark ve hatayı sesle anlatma (392tnq); Kapı G2: kapalı beta tamam (dfcm3g); faustian diff, open --wait, proje maddesi komu… (hsshy9)
- Dalga: 21 (CLI)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] CLI-2.1: With no app open, accept and reject work. Reject on a changed file gives 11 and leaves the file intact. With the app open and unsaved edits, the reject goes through the app buffer. `diff` prints a valid unified diff.
- [ ] ED-M1-41: JSON matches the §6.2 schema (golden). Works with the hub down (direct ledger read). `watch` streams NDJSON events from the stub agent
- [ ] ED-M1-42: F-REV-7 (new, §9) passes. Exit 11 on K11 with conflicts listed. Exit 5 from an agent without the grant. `--dry-run` writes nothing (hash check)
- [ ] ED-M1-44: Contract test: `changes record -- ./gen.sh` creates one change set with the expected hunks. `wait --until idle` returns when the stub chats go idle and exits 124 on timeout with pending hunks
