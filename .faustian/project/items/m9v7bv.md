---
id: m9v7bv
parent: zy2eac
order: zzzzy
title: "Kod alanı eşliği: Kod başlığı, dal görünümü, dosya geçmişi, Gezginde göster, Docker ve simülatör kartları"
status: todo
flags: [p2, editor, sonnet, dgw]
blockedBy: [npw0wm, sfr5ta]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-24T10:58:00Z
rev: 3
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
v2'nin Kod alanında (`shell/kod.js`) Kod başlığı, dal, sohbet, Docker ve simülatör görünümleri ile viewHistory, revealInExplorer, filter komutları var. v3 editör maddeleri bunları adıyla kapsamıyordu.

Kapsadığı eşitlik satırları: KOD-04, KOD-05 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — kritik yolda
- Önce bitmesi gerekenler: Dosya ağacı, dosya bulucu ve proje araması (npw0wm); Editör görünümü (GPUI): imleçler, seçimler, ka… (sfr5ta)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Git · Editör: kaynak denetimi paneli, log graf… (tna78z)
- Dalga: 32 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Kod başlığı, dal görünümü ve dosya geçmişi v2'deki bilgileri gösteriyor (E2E)
- [ ] Gezginde göster, süzgeç ve simülatörü yenile / cihazı göster çalışıyor (v2 shell-kod ve shell-reveals testleri v3 kabuğunda)
- [ ] Çizili bir alanın altında açılan görünüm ya da terminal Kod'da açılıyor (E2E)
