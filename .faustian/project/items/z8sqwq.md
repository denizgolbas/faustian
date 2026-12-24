---
id: z8sqwq
parent: zy2eac
order: zzn
title: "Hub tarafı inceleme: blob deposu, ACP gözlem kaydı, yol talebi ve kiralama"
status: todo
flags: [p2, editor, hub, opus]
blockedBy: [kzejng]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: L
tool: claude
---
Defterin blob deposu, çöp toplama ve boyut sınırları; ACP araç çağrısı farklarından değişiklik kaydı (çift yazma yarışı dahil); uygulama açıkken yol talebi (claim), kapalıyken CLI için kiralama (lease).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,6 kişi-hafta):
- **ED-M1-30** Blob deposu, çöp toplama ve boyut sınırları — M, P2; bağlı: ED-M1-29
- **ED-M1-31** ACP araç çağrısı farklarından gözlem kaydı: snippet'i tersine çevirme, çift yazma yarışı — L, P2; bağlı: ED-M1-29
- **ED-M1-35** Hub'da yol talebi (claim) ve kiralama (lease) — M, P2; bağlı: ED-M1-29, ED-M1-39

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: İnceleme defteri v1 (hub yazar) ve changes.* i… (kzejng)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb); Ajan değişiklikleri: changes list/show/diff/ac… (8wdysy); faustian changes accept/reject/ask: dry-run, ç… (8q00hq)
- Dalga: 23 (P2) · süre: ~3,1 kişi-hafta (insan ölçeği) · **ajan ~83 saat** (aralık 28–210 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-30: Tests: blobs over 8 MB are not stored; GC keeps pending sets and blobs that are still referenced; 1 GB cap with the oldest closed sets dropped first
- [ ] ED-M1-31: Hub tests with the stub agent (10 T-0.5): Edit with a snippet gives the correct `before`; Write gives `before` = previous after; K16 race splits correctly in 5 scripted cases
- [ ] ED-M1-35: Hub tests: a claimed path forwards to the ui; an expired lease is refused; the ui disconnecting drops its claims
