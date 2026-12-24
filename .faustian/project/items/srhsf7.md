---
id: srhsf7
parent: sks0er
order: zn
title: "Transkript deposu ve sayfalama: chat.subscribe/page/body/find, deltalar, devam"
status: todo
flags: [p1, hub, opus]
blockedBy: [b353bx]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Hub her sohbetin transkriptini kendi deposunda tutar (bellekte hafif öğeler, diskte gövdeler). İstemci son 50 öğeyi hafif biçimde alır, yukarı kaydırınca sayfa ister, farkı ancak açınca çeker, sonra yalnız değişiklikleri (akan metinde yalnız yeni harfleri) alır. Kopunca halka arabellekten devam eder.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,6 kişi-hafta):
- **HUB-16** Transkript deposu ve günlük (hafif/tam biçim, items.log, gövdeler) — L, P1; bağlı: HUB-14
- **HUB-17** Sayfalama işlemleri: chat.subscribe/page/body/find ve deltalar — L, P1; bağlı: HUB-16
- **HUB-18** Akan metin deltaları ve abone başına birleştirme — M, P1; bağlı: HUB-17
- **HUB-19** Yeniden bağlanmada devam (halka, resume jetonu) — M, P1; bağlı: HUB-17

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — hub çekirdek zinciri: Protokol crate'leri ve faustia → faustiand tel katmanı ve gözle → faustiand → **bu iş** → Oturum durum makinesi, izin ka
- Önce bitmesi gerekenler: faustiand: oturumlar hub'a taşınır, UI protoko… (b353bx)
- Bunu bekleyenler: Faustian Preview kimliği ve içe aktarıcı (057pss); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff); Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); Sayfalama istemcilerde: telefon, sohbet adası,… (vax89e); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 9 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] HUB-16: 1,800-item chat: light store ≤ 2 MB; journal reloads in ≤ 100 ms; property test: light + bodies = full item
- [ ] HUB-17: Ops per schema; no op builds more than one page (assert in debug); `open_cards` shown for cards above the page
- [ ] HUB-18: Property test: applying text deltas equals the final text; bytes sent ≤ 2 × text rate
- [ ] HUB-19: Resume from any seq in the ring equals a fresh subscribe; beyond the ring → `reset`
