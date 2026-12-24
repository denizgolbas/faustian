---
id: w0b4ev
parent: k848at
order: t
title: "Hover, tanıma git, referanslar, semboller"
status: todo
flags: [p3, editor, sonnet]
blockedBy: [mdzfkp, kr8nm0]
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
LSP özellikleri I: tanılar, hover, tanıma git, başvurular, tamamlama maddesinin alt işi.

Alt işler:
- **ED-M1-64** Hover, tanıma git, referanslar, semboller — M, P3; bağlı: ED-M1-62, ED-M1-13

Kaynak: üst madde (k848at); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: MultiBuffer: alıntılar, anlık görüntü, MultiAn… (mdzfkp); LSP istemcisi ve dil sunucusu kaydı (kr8nm0)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb); 5 gerçek sunucuyla ve sahte sunucuyla LSP test… (xzqsk9)
- Dalga: 34 (P3) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-64: F-KOD-4 subset against rust-analyzer and typescript-language-server in nightly. References open in a multibuffer
