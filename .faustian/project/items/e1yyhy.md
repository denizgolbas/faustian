---
id: e1yyhy
parent: 3j7e6v
order: t
title: "kod_text Buffer API'sini sabitle: Patch, Subscription, edits_since"
status: todo
flags: [p2, editor, fable]
blockedBy: [cbw89k]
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
- **ED-M1-02** `kod_text` Buffer API'sini sabitle: `Patch`, `Subscription`, `edits_since` — L, P2; bağlı: ED-M1-01

Kaynak: üst madde (3j7e6v); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Editör çekirdeği M1 alt işleri
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k)
- Bunu bekleyenler: Seçimler ve çoklu imleç komutları (43wc51); Kapı G2: kapalı beta tamam (dfcm3g); LSP istemcisi ve dil sunucusu kaydı (kr8nm0); Dosya ağacı, dosya bulucu ve proje araması (npw0wm) ve 16 madde daha
- Dalga: 24 (P2) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-02: Every §2.2 signature exists. A patch composition proptest is green. Subscription patches equal `edits_since`
