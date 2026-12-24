---
id: mdzfkp
parent: kf6mbg
order: "n"
title: "MultiBuffer: alıntılar, anlık görüntü, MultiAnchor"
status: todo
flags: [p2, editor, opus]
blockedBy: [e1yyhy, a8g8xb, xk18c4, mx7ft0, 30t1z4]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: L
tool: claude
---
Ajan incelemesi: parça parça kabul · ret · sor maddesinin alt işi.

Alt işler:
- **ED-M1-13** `MultiBuffer`: alıntılar, anlık görüntü, `MultiAnchor` — L, P2; bağlı: ED-M1-02

Kaynak: üst madde (kf6mbg); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Ajan incelemesi alt işleri
- Önce bitmesi gerekenler: kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb); Yeniden oynatma: defter zinciri → tampon işlem… (xk18c4); ReviewStore: durumlar, kararlar, çakışmalar, ü… (mx7ft0); Red bildirimi (kuyruğa alınmış) ve Sor / Düzel… (30t1z4)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); MultiBuffer üzerinden düzenleme: tampon başına… (9782w1); Tümünü incele çoklu tampon görünümü (tembel yü… (a58qk6); Inlay ipuçları ve semantik token katmanı (me8rks) ve 5 madde daha
- Dalga: 29 (P2) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-13: proptest: multi offsets map to buffer offsets and back. Removing an excerpt makes its anchors resolve to `None`
