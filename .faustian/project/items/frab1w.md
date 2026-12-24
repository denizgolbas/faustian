---
id: frab1w
parent: vrgd9z
order: mnnnnnnnnnn
title: "Worktree · Hizmet ve CLI: liste (sohbet, dal, kirli, önde/geride), birleştir, PR, sil; kapanışta Sor/Tut/Temizle; worktree başına port ve önizleme"
status: todo
flags: [p2, hub, opus, dgw, secici]
blockedBy: [dvvkc0, c2yqgm]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-altay-ea-claude
effort: medium
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
v2'de her proje maddesi kendi worktree'sinde başlıyordu (ensureWorktree). v3'te worktree her sohbet için yönetilen bir varlık olur: liste, birleştir, PR, sil; sohbet kapanınca ya da devredilince ne olacağı seçicidir (varsayılan Sor); aynı projedeki paralel ajanlar birbirinin sunucusunu ezmez.

Kapsadığı eşitlik satırları: DGW-06, DGW-09 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Projeler ve iş maddeleri hizmeti faustiand'da:… (dvvkc0); Git · Hizmet ve CLI: durum, fark, hunk stage, … (c2yqgm)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Telefon · Git ve worktree görünümleri: durum, … (ak6fgc); Worktree · Başlangıç seçicisi (Aynı klasör / Y… (tn8v3t)
- Dalga: 26 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `faustian worktree list/new/open/merge/pr/rm --json`: hangi sohbet, dal, kirli mi, ana dalın kaç commit önünde / gerisinde (altın test)
- [ ] Silmeden önce kaydedilmemiş iş ve itilmemiş commit uyarısı; MCP'den silme ve birleştirme kart istiyor (test)
- [ ] Sohbet kapanınca ya da devredilince Sor / Tut / Temizle seçicisi uygulanıyor; varsayılan Sor (test)
- [ ] Worktree başına port aralığı ve önizleme ayrı; aynı projede iki ajanın sunucusu çakışmıyor (test)
- [ ] Proje başına worktree sınırı limit kaydından (worktree.maxPerProject); aşılınca neden söyleniyor
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
