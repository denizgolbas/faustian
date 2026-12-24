---
id: egez71
parent: 3j7e6v
order: "y"
title: "Seçmeli geri alma: undo_transaction, undo_ops, redo_ops, bağımlılık kuralı"
status: todo
flags: [p2, editor, fable]
blockedBy: [e1yyhy]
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
Editör çekirdeği M1: tampon API'si, kullanıcı geri alma ve seçmeli geri alma maddesinin alt işi.

Alt işler:
- **ED-M1-04** Seçmeli geri alma: `undo_transaction`, `undo_ops`, `redo_ops`, bağımlılık kuralı — L, P2; bağlı: ED-M1-02

Kaynak: üst madde (3j7e6v); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Editör çekirdeği M1 alt işleri
- Önce bitmesi gerekenler: kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Dosya izleyici ve DiskSync: diskten yeniden yü… (kyppq9); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb); Yeniden oynatma: defter zinciri → tampon işlem… (xk18c4) ve 10 madde daha
- Dalga: 25 (P2) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-04: proptest of §3.4. Unit tests K3–K5 and K15. `UndoConflict` lists the dependants
- [ ] B4/B5: yazma p95 ≤ 10 ms (R-mac), ≤ 16 ms (Win/Linux)
- [ ] B7: 100 bin satırda 120 Hz'de 0 kare kaybı
- [ ] B9–B11: 1 GB log ≤ 500 ms, ≤ 100 MB ek bellek (salt okunur görüntüleyici)
- [ ] B12: 50 MB dosya ≤ 300 ms
- [ ] Türkçe ve CJK yazma çalışıyor
- [ ] Satır sonları ve BOM aynen geri yazılıyor
