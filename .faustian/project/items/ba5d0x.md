---
id: ba5d0x
parent: 8h49b6
order: "n"
title: "Yeniden adlandırma, biçimlendirme, kod eylemleri (Author::Lsp)"
status: todo
flags: [p3, editor, cli, sonnet]
blockedBy: [9782w1, kr8nm0]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenbord
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
LSP özellikleri II: yeniden adlandırma, ipuçları, faustian check, gerçek sunucu testleri maddesinin alt işi.

Alt işler:
- **ED-M1-66** Yeniden adlandırma, biçimlendirme, kod eylemleri (`Author::Lsp`) — M, P3; bağlı: ED-M1-62, ED-M1-14

Kaynak: üst madde (8h49b6); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — LSP özellikleri II alt işleri
- Önce bitmesi gerekenler: MultiBuffer üzerinden düzenleme: tampon başına… (9782w1); LSP istemcisi ve dil sunucusu kaydı (kr8nm0)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb); 5 gerçek sunucuyla ve sahte sunucuyla LSP test… (xzqsk9)
- Dalga: 34 (P3) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-66: A workspace edit across 5 files gives one transaction per buffer, undoable with Cmd-Z. Format on save is optional
