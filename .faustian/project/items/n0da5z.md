---
id: n0da5z
parent: sks0er
order: zzzt
title: "Bekleyenler (⌘I), kullanıcı önizleme bölmesi ve FrameSurface"
status: todo
flags: [p1, ui]
blockedBy: [9k7wqw, wzrxzy, 3d71k6]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
Bekleyen izinler paneli (Y/A/N/J/K/S), sohbetteki kartla eşli (biri karar verince öbürü kapanır); kullanıcının önizleme bölmesi (sistem web görünümü, ayrı çerez deposu, köprüsüz); simülatör ve ajan tarayıcısı kareleri için `FrameSurface`.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **UI-1.21** Bekleyenler (⌘I) ve Y/A/N/J/K/S, sohbetteki kartlarla eşli — M, P1; bağlı: UI-1.8, UI-1.17
- **UI-1.22** Kullanıcı önizleme bölmesi: sistem web görünümü, ayrı depo, köprüsüz — M, P1; bağlı: UI-1.14
- **UI-1.23** FrameSurface öğesi: çözme, onay, dokunma eşleme, döndürme — M, P1; bağlı: UI-1.8

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] UI-1.21: bir yerde verilen karar öbürünü kapatıyor (F-PERM)
- [ ] UI-1.22: çerezlerin adalardan ve ajan tarayıcısından ayrı olduğu denetlendi
- [ ] UI-1.23: 15 fps sahte akış; onaylı geri basınç; dokunma ±1 px kesire eşleniyor
