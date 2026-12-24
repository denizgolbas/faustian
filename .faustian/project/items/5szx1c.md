---
id: 5szx1c
parent: vrgd9z
order: mnnnnnn
title: "Git · MCP araçları ve onay kuralı: push, force push, dal silme, geçmişi yeniden yazma onaylı; ajan commit'lerinde ortak yazar ve sohbet satırı"
status: todo
flags: [p2, hub, opus, dgw, guvenlik]
blockedBy: [c2yqgm]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:58:00Z
updated: 2026-12-24T10:58:00Z
rev: 1
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Push, force push, branch silme ve geçmişi yeniden yazma her zaman onay ister; ajan bunları sorarak yapar. Onay kuralı hub'da tek yerdedir. Ajan commit'leri ortak yazar satırı ve sohbet kimliği taşır.

Kapsadığı eşitlik satırları: DGW-08 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Git · Hizmet ve CLI: durum, fark, hunk stage, … (c2yqgm)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Git · PR: aç, durum ve CI kontrolleri, yorumla… (qqwtgt)
- Dalga: 26 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Docker, Git ve worktree yönetimi birinci sınıf'; plan/17 §10 (Tur 4e). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] MCP git araçları: okuma onaysız; push, force push, dal silme, rebase/amend ile yayımlanmış geçmişi değiştirme kart açıyor; kural CLI ile aynı (test)
- [ ] Ajanın commit'inde `Co-Authored-By` satırı ve `Faustian-Chat: <sohbet>` satırı var (test)
- [ ] Onay kuralı limit kaydında G sınıfı (git.pushNeedsApproval); ajan gevşetemiyor (test)
- [ ] Editör, CLI (`--json`), MCP ve telefon aynı hub işlemlerini kullanıyor; ekransız sunucuda (6nq8bx hattı) da çalışıyor (yüzey tablo testi)
