---
id: srhsf7
parent: sks0er
order: zn
title: "Transkript deposu ve sayfalama: chat.subscribe/page/body/find, deltalar, devam"
status: todo
flags: [p1, hub]
blockedBy: [b353bx]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: L
---
Hub her sohbetin transkriptini kendi deposunda tutar (bellekte hafif öğeler, diskte gövdeler). İstemci son 50 öğeyi hafif biçimde alır, yukarı kaydırınca sayfa ister, farkı ancak açınca çeker, sonra yalnız değişiklikleri (akan metinde yalnız yeni harfleri) alır. Kopunca halka arabellekten devam eder.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,6 kişi-hafta):
- **HUB-16** Transkript deposu ve günlük (hafif/tam biçim, items.log, gövdeler) — L, P1; bağlı: HUB-14
- **HUB-17** Sayfalama işlemleri: chat.subscribe/page/body/find ve deltalar — L, P1; bağlı: HUB-16
- **HUB-18** Akan metin deltaları ve abone başına birleştirme — M, P1; bağlı: HUB-17
- **HUB-19** Yeniden bağlanmada devam (halka, resume jetonu) — M, P1; bağlı: HUB-17

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] HUB-16: 1,800-item chat: light store ≤ 2 MB; journal reloads in ≤ 100 ms; property test: light + bodies = full item
- [ ] HUB-17: Ops per schema; no op builds more than one page (assert in debug); `open_cards` shown for cards above the page
- [ ] HUB-18: Property test: applying text deltas equals the final text; bytes sent ≤ 2 × text rate
- [ ] HUB-19: Resume from any seq in the ring equals a fresh subscribe; beyond the ring → `reset`
