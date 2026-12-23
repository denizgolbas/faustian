---
id: avj5r5
parent: zy2eac
order: zzt
title: "Yeniden oynatma, ReviewStore, atıf ve red bildirimi"
status: todo
flags: [p2, editor]
blockedBy: [z8sqwq, kyppq9, 3j7e6v, wvqdbr]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: L
---
Defter zinciri + disk farkı → yazarlı tampon işlemleri (canlı, başsız ve yeniden başlatmada tek yol, kararlı hunk kimlikleri); durumlar, kararlar ve üst üste binen yığınlar; kabuk aracıyla yazan ajanın atfı; red bildirimi ajana kuyrukla gider; Sor / Düzelt / Test yaz / Açıkla.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,1 kişi-hafta):
- **ED-M1-32** Uygulamada izleyici atfı: hub araç çağrısı olaylarıyla eşleştirme, çiftleri ayıklama — M, P2; bağlı: ED-M1-31, ED-M1-25
- **ED-M1-33** Yeniden oynatma: defter zinciri → tampon işlemleri (canlı ve başsız), kararlı `HunkId` — L, P2; bağlı: ED-M1-29, ED-M1-04, ED-M1-26
- **ED-M1-34** `ReviewStore`: durumlar, kararlar, çakışmalar, üst üste binen yığınlar — L, P2; bağlı: ED-M1-33
- **ED-M1-36** Red bildirimi (kuyruğa alınmış) ve Sor / Düzelt / Test yaz / Açıkla — S, P2; bağlı: ED-M1-34

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] ED-M1-32: E2E: a stub agent writes through a shell tool, and the hunk carries that chat's colour. Two chats in the same cwd give "one of: A, B". A and C paths are deduplicated
- [ ] ED-M1-33: proptest: replay(chain, decisions) == disk. Live and headless produce identical bytes. 50 links on a 10k-line file take ≤ 50 ms
- [ ] ED-M1-34: Unit tests for every row K1–K18 that the store can see. `plan` has no side effects. `execute` returns the ledger records
- [ ] ED-M1-36: F-REV-3 (Ask goes to the right chat). The reject notice is queued and delivered after the turn with the stub agent
