---
id: v57vpn
parent: sks0er
order: zzn
title: "Belirteç hattı, zorunlu a11y/test_id'li bileşenler, tema ve i18n"
status: todo
flags: [p1, ui]
blockedBy: [yz9pm4, 3d71k6]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
Crate düzeni ve erişilebilir adı ve `test_id`'si olmayan bileşeni reddeden lint; `tokens.json` → Rust ve CSS, karşıtlık denetimi; açık/koyu/yüksek karşıtlık tema geçişi (adalara da); Rust'ta TR/EN metin tabloları ve sözde dil. Onaylanan tasarıma göre (Kapı D-G).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,2 kişi-hafta):
- **UI-1.1** Crate düzeni ve zorunlu a11y/test_id'li fa-ui bileşenleri — M, P1; bağlı: G0
- **UI-1.2** Belirteç hattı: tokens.json → tokens.rs + tokens.css + karşıtlık denetimi — M, P1; bağlı: G0
- **UI-1.3** Tema çalışma zamanı: açık/koyu/yüksek karşıtlık, sistemi izleme, adalara canlı geçiş — S, P1; bağlı: UI-1.2, UI-1.14
- **UI-1.29** i18n: Rust'ta TR/EN tabloları, adalara locale.set, sözde dil — S, P1; bağlı: UI-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] UI-1.1: a11y/test_id'siz bileşende lint kırılıyor
- [ ] UI-1.2: `xtask tokens --check` CI'da; bütün çiftler WCAG AA'yı geçiyor
- [ ] UI-1.3: geçiş yerelde 1 karede, adalarda 1 mesajda
- [ ] UI-1.29: sözde dil ekran görüntülerinde kesilen metin yok
