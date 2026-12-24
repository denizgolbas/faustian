---
id: n0da5z
parent: sks0er
order: zzzt
title: "Bekleyenler (⌘I), kullanıcı önizleme bölmesi ve FrameSurface"
status: todo
flags: [p1, ui, sonnet]
blockedBy: [9k7wqw, g3y7t7, 3d71k6]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:59:21Z
rev: 7
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Bekleyen izinler paneli (Y/A/N/J/K/S), sohbetteki kartla eşli (biri karar verince öbürü kapanır); kullanıcının önizleme bölmesi (sistem web görünümü, ayrı çerez deposu, köprüsüz); simülatör ve ajan tarayıcısı kareleri için `FrameSurface`.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **UI-1.21** Bekleyenler (⌘I) ve Y/A/N/J/K/S, sohbetteki kartlarla eşli — M, P1; bağlı: UI-1.8, UI-1.17
- **UI-1.22** Kullanıcı önizleme bölmesi: sistem web görünümü, ayrı depo, köprüsüz — M, P1; bağlı: UI-1.14
- **UI-1.23** FrameSurface öğesi: çözme, onay, dokunma eşleme, döndürme — M, P1; bağlı: UI-1.8

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölm… (9k7wqw); Sohbet bölmesi: yerel başlık + sohbet adası, c… (g3y7t7); Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 17 (P1) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~53 saat** (aralık 19–134 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] UI-1.21: bir yerde verilen karar öbürünü kapatıyor (F-PERM)
- [ ] UI-1.22: çerezlerin adalardan ve ajan tarayıcısından ayrı olduğu denetlendi
- [ ] UI-1.23: 15 fps sahte akış; onaylı geri basınç; dokunma ±1 px kesire eşleniyor
- [ ] Önizlemede dosya, fark, resim, PDF ve HTML için Önizle / Kaynak; devam ettirilen sohbetin dosyaları yeniden bulunuyor (v2 shell-preview ve html-preview testleri)
- [ ] Otomatik önizleme açık / kapalı (autoPreview) seçimi v2 ile aynı ve görünür (v2 shell-preview testi)
