---
id: qzfs1y
parent: 8h49b6
order: w
title: faustian check (başsız tanılar) ve ajanlar için MCP araçları
status: todo
flags: [p3, editor, cli, sonnet]
blockedBy: [mdzfkp, 9782w1, 0393tx, a58qk6, 540jf7]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:24:03Z
rev: 3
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
- **ED-M1-68** `faustian check` (başsız tanılar) ve ajanlar için MCP araçları — M, P3; bağlı: ED-M1-63

Kaynak: üst madde (8h49b6); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: MultiBuffer: alıntılar, anlık görüntü, MultiAn… (mdzfkp); MultiBuffer üzerinden düzenleme: tampon başına… (9782w1); Satır içi inceleme arayüzü: ajan rengi, Kabul … (0393tx); Tümünü incele çoklu tampon görünümü (tembel yü… (a58qk6); Tanılar (push + pull) anchor'lara bağlı (540jf7)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 36 (P3) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-68: Contract test: `faustian check src/ --json` returns diagnostics without the app (exit 1 if there are errors). MCP `diagnostics`, `definition` and `references` tools work for a stub agent
