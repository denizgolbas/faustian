---
id: avj5r5
parent: zy2eac
order: zzt
title: "Yeniden oynatma, ReviewStore, atıf ve red bildirimi"
status: todo
flags: [p2, editor, fable]
blockedBy: [z8sqwq, kyppq9, 3j7e6v, wvqdbr, kzejng]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Defter zinciri + disk farkı → yazarlı tampon işlemleri (canlı, başsız ve yeniden başlatmada tek yol, kararlı hunk kimlikleri); durumlar, kararlar ve üst üste binen yığınlar; kabuk aracıyla yazan ajanın atfı; red bildirimi ajana kuyrukla gider; Sor / Düzelt / Test yaz / Açıkla.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,1 kişi-hafta):
- **ED-M1-32** Uygulamada izleyici atfı: hub araç çağrısı olaylarıyla eşleştirme, çiftleri ayıklama — M, P2; bağlı: ED-M1-31, ED-M1-25
- **ED-M1-33** Yeniden oynatma: defter zinciri → tampon işlemleri (canlı ve başsız), kararlı `HunkId` — L, P2; bağlı: ED-M1-29, ED-M1-04, ED-M1-26
- **ED-M1-34** `ReviewStore`: durumlar, kararlar, çakışmalar, üst üste binen yığınlar — L, P2; bağlı: ED-M1-33
- **ED-M1-36** Red bildirimi (kuyruğa alınmış) ve Sor / Düzelt / Test yaz / Açıkla — S, P2; bağlı: ED-M1-34

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Fable 5.2 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — inceleme zinciri: **bu iş** → Ajan incelemesi → Yan yana diff, ajan işaretleri
- Önce bitmesi gerekenler: Hub tarafı inceleme: blob deposu, ACP gözlem k… (z8sqwq); Dosya izleyici ve DiskSync: diskten yeniden yü… (kyppq9); Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v); kod_diff: belirlenimli diff, artımlı diff ve g… (wvqdbr); İnceleme defteri v1 (hub yazar) ve changes.* i… (kzejng)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); faustian changes: ajan değişikliklerini CLI'de… (e5c8ag); Ajan incelemesi: parça parça kabul · ret · sor (kf6mbg); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Test T-2.3: tampon için özellik testleri ve fu… (tk0f9a)
- Dalga: 20 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-32: E2E: a stub agent writes through a shell tool, and the hunk carries that chat's colour. Two chats in the same cwd give "one of: A, B". A and C paths are deduplicated
- [ ] ED-M1-33: proptest: replay(chain, decisions) == disk. Live and headless produce identical bytes. 50 links on a 10k-line file take ≤ 50 ms
- [ ] ED-M1-34: Unit tests for every row K1–K18 that the store can see. `plan` has no side effects. `execute` returns the ledger records
- [ ] ED-M1-36: F-REV-3 (Ask goes to the right chat). The reject notice is queued and delivered after the turn with the stub agent
