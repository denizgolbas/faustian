---
id: tn8v3t
parent: vrgd9z
order: mnnnnnnnnnnn
title: Worktree · Başlangıç seçicisi (Aynı klasör / Yeni worktree / Var olan) ve sol liste ile Pano'da dal rozeti
status: todo
flags: [p2, ui, sonnet, dgw, secici]
blockedBy: [frab1w, 0tp3s2, kji5r2]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T11:02:50Z
rev: 2
account: claude-retrocket
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
Ajan başlatırken worktree seçicisi: yeni ajan penceresi, `start_agent`, `faustian start --worktree`, telefon aynı seçeneği taşır. Sohbetin worktree ve dalı sol listede ve Pano'da rozetle görünür.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Worktree · Hizmet ve CLI: liste (sohbet, dal, … (frab1w); Seçici sözleşmesi: her otomatik seçimin elle s… (0tp3s2); Sohbet · Sol listede yalnız sahibin sohbetleri… (kji5r2)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 27 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Yeni ajan penceresi, `faustian start --worktree auto|same|new|<yol>`, start_agent `worktree` alanı ve telefon aynı dört seçeneği sunuyor; varsayılan `auto` (0tp3s2 tablo testi)
- [ ] `auto`: klasörde başka ajan yoksa aynı klasör; varsa ya da iş ayrı dal istiyorsa yeni worktree ve dal soru sormadan açılıyor; sohbette ve rozette nerede açıldığı yazıyor; kullanıcıdan hiçbir onay ya da adım istenmiyor (test, plan/13)
- [ ] Sol listede ve Pano'da sohbetin dal ve worktree rozeti; tıklayınca worktree listesi (E2E)
- [ ] Yeni worktree yeni dal açıyor, dal adı sohbet adından (test)
