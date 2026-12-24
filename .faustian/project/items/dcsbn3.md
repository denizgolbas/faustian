---
id: dcsbn3
parent: zy2eac
order: zt
title: Paketli 20 dilin gramerleri ve lisans manifesti
status: todo
flags: [p2, editor, haiku]
blockedBy: [xk8jwj]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-ravenbord
effort: high
mode: auto
model: haiku
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: M
tool: claude
---
İlk 10 dil (Rust, TS/TSX/JS, Python, Go, JSON, YAML, TOML, Markdown, Bash, HTML/CSS) ve kalan 10 dil için gramer ve sorgular; her sorgu dosyasının kaynağı ve lisansı kayıtlı, CI kaynaksız dosyayı reddeder.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **ED-M1-18** İlk 10 dilin grameri ve sorguları, lisans manifestiyle — M, P2; bağlı: ED-M1-17
- **ED-M1-20** Kalan 10 dilin grameri ve sorguları — M, P2; bağlı: ED-M1-18

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: haiku` (Haiku 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve … (xk8jwj)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 26 (P2) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~36 saat** (aralık 13–91 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-18: Rust, TS/TSX/JS, Python, Go, JSON, YAML, TOML, Markdown, Bash, HTML/CSS have highlight snapshots. CI refuses a query file without a recorded origin
- [ ] ED-M1-20: Java, Kotlin, Swift, C/C++, C#, Ruby, PHP, SQL, Dockerfile, and one more have snapshots, and the licence manifest is complete
