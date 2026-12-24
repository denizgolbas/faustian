---
id: c2yqgm
parent: vrgd9z
order: mnnnnn
title: "Git · Hizmet ve CLI: durum, fark, hunk stage, commit, amend, branch, checkout, merge, rebase, cherry-pick, stash, tag, log, blame, dosya geçmişi"
status: todo
flags: [p2, hub, sonnet, dgw]
blockedBy: [srgfc4, wvqdbr, egt6g1]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: L
tool: claude
---
Git işlemleri hub'da tek yerde; editör, CLI (`faustian git …`), MCP ve telefon bunları kullanır. v2'nin madde dalı farkı, commit listesi ve 'Bu dalda' görünümü (workitems/git.js, shell/kod.js) bu hizmete taşınır.

Kapsadığı eşitlik satırları: DGW-07, DGW-12 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); kod_diff: belirlenimli diff, artımlı diff ve g… (wvqdbr); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Git · MCP araçları ve onay kuralı: push, force… (5szx1c); Git · Editör: kaynak denetimi paneli, log graf… (tna78z); Git · PR: aç, durum ve CI kontrolleri, yorumla… (qqwtgt); Telefon · Git ve worktree görünümleri: durum, … (ak6fgc); Worktree · Hizmet ve CLI: liste (sohbet, dal, … (frab1w)
- Dalga: 25 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `faustian git status/diff/stage --hunk/commit/amend/branch/checkout/merge/rebase/cherry-pick/stash/tag/log --graph/blame/log --follow` `--json` ile çalışıyor; sonuçlar düz git ile aynı (altın test, geçici depolar)
- [ ] Satır ve hunk seçerek stage kısmi değişikliği doğru yazıyor (özellik testi)
- [ ] v2 workitems git yardımcılarının (changedFiles, commits, branchDiff, status) davranışı aynı (v2 testleri faustiand'a karşı)
- [ ] Log boyu ve grafik sınırı limit kaydından (git.logLimit)
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
