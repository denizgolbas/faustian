---
id: x1j6ew
parent: k848at
order: w
title: "Tamamlama, snippet'ler ve imza yardımı"
status: todo
flags: [p3, editor, sonnet]
blockedBy: [mdzfkp, 9782w1, 0393tx, a58qk6, kr8nm0]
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
size: L
tool: claude
---
LSP özellikleri I: tanılar, hover, tanıma git, başvurular, tamamlama maddesinin alt işi.

Alt işler:
- **ED-M1-65** Tamamlama, snippet'ler ve imza yardımı — L, P3; bağlı: ED-M1-62

Kaynak: üst madde (k848at); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: MultiBuffer: alıntılar, anlık görüntü, MultiAn… (mdzfkp); MultiBuffer üzerinden düzenleme: tampon başına… (9782w1); Satır içi inceleme arayüzü: ajan rengi, Kabul … (0393tx); Tümünü incele çoklu tampon görünümü (tembel yü… (a58qk6); LSP istemcisi ve dil sunucusu kaydı (kr8nm0)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb); 5 gerçek sunucuyla ve sahte sunucuyla LSP test… (xzqsk9)
- Dalga: 35 (P3) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-65: Typing never waits for completion (B4a gate holds with the server attached). Snippet tab stops work in view tests
