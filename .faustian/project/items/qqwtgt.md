---
id: qqwtgt
parent: vrgd9z
order: mnnnnnnnn
title: "Git · PR: aç, durum ve CI kontrolleri, yorumlar, birleştir (gh; GitHub dışı uzaklarda düz git)"
status: todo
flags: [p3, cli, sonnet, dgw]
blockedBy: [c2yqgm, 5szx1c]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-ravenboard
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
PR akışı `gh` üzerinden; GitHub dışı uzaklarda düz git (dal it, bağlantıyı göster).

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Git · Hizmet ve CLI: durum, fark, hunk stage, … (c2yqgm); Git · MCP araçları ve onay kuralı: push, force… (5szx1c)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 27 (P3) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `faustian pr open/status/checks/comments/merge` `gh` ile çalışıyor; birleştirme onay kartı istiyor (sahte gh testi)
- [ ] Editörde ve telefonda PR durumu, CI kontrolleri ve yorumlar görünüyor (E2E)
- [ ] GitHub dışı uzakta dal itiliyor ve ne yapılacağı söyleniyor (test)
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
