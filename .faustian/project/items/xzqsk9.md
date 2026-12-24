---
id: xzqsk9
parent: 8h49b6
order: "y"
title: 5 gerçek sunucuyla ve sahte sunucuyla LSP testleri
status: todo
flags: [p3, editor, cli, sonnet]
blockedBy: [mdzfkp, 9782w1, 0393tx, a58qk6, kr8nm0, 540jf7, w0b4ev, x1j6ew, ba5d0x]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:58:00Z
rev: 4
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
- **ED-M1-69** 5 gerçek sunucuyla ve sahte sunucuyla LSP testleri — M, P3; bağlı: ED-M1-61…66

Kaynak: üst madde (8h49b6); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — LSP özellikleri II alt işleri
- Önce bitmesi gerekenler: MultiBuffer: alıntılar, anlık görüntü, MultiAn… (mdzfkp); MultiBuffer üzerinden düzenleme: tampon başına… (9782w1); Satır içi inceleme arayüzü: ajan rengi, Kabul … (0393tx); Tümünü incele çoklu tampon görünümü (tembel yü… (a58qk6) ve 5 madde daha
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 37 (P3) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-69: 10 T-3.x is met: rust-analyzer, typescript-language-server, basedpyright, gopls and clangd pinned in nightly, plus the scripted fake server on PRs
