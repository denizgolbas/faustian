---
id: ak6fgc
parent: vrgd9z
order: mnnnnnnnnn
title: "Telefon · Git ve worktree görünümleri: durum, fark, commit, worktree listesi, birleştir/PR (onaylı)"
status: todo
flags: [p3, ui, sonnet, dgw]
blockedBy: [c2yqgm, frab1w, 8638q4]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Telefon uygulamasında git ve worktree görünümleri hub işlemleri üstünden.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Git · Hizmet ve CLI: durum, fark, hunk stage, … (c2yqgm); Worktree · Hizmet ve CLI: liste (sohbet, dal, … (frab1w); Telefon API 3 ve uyumluluk matrisi (8638q4)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 36 (P3) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Telefonda sohbetin dalı, durum ve fark görünüyor; commit ve stash yapılabiliyor (sahte telefon testi)
- [ ] Worktree listesi rozetleriyle; birleştir, PR aç, sil onaylı (test)
- [ ] Push ve dal silme telefondan da onay kartıyla (test)
