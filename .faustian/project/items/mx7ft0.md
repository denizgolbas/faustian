---
id: mx7ft0
parent: avj5r5
order: w
title: "ReviewStore: durumlar, kararlar, çakışmalar, üst üste binen yığınlar"
status: todo
flags: [p2, editor, fable]
blockedBy: [cbw89k, e1yyhy, 5pe3xf, egez71, xk18c4]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenbord
effort: high
mode: auto
model: fable
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: L
tool: claude
---
Yeniden oynatma, ReviewStore, atıf ve red bildirimi maddesinin alt işi.

Alt işler:
- **ED-M1-34** `ReviewStore`: durumlar, kararlar, çakışmalar, üst üste binen yığınlar — L, P2; bağlı: ED-M1-33

Kaynak: üst madde (avj5r5); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Yeniden oynatma, ReviewStore, atıf ve re alt işleri
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k); kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Kullanıcı geri al/yinele: 300 ms gruplama, yaz… (5pe3xf); Seçmeli geri alma: undo_transaction, undo_ops,… (egez71); Yeniden oynatma: defter zinciri → tampon işlem… (xk18c4)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Test T-2.3: tampon için özellik testleri ve fu… (tk0f9a); Red bildirimi (kuyruğa alınmış) ve Sor / Düzel… (30t1z4) ve 8 madde daha
- Dalga: 27 (P2) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-34: Unit tests for every row K1–K18 that the store can see. `plan` has no side effects. `execute` returns the ledger records
