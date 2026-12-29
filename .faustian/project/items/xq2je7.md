---
id: xq2je7
parent: sks0er
order: zzzzt
title: "Çökme raporlama (onaylı, temizlenmiş) ve sembol yükleme"
status: todo
flags: [p1, release, cli, sonnet]
blockedBy: [gehhva, wbs1te]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-29T15:01:19Z
rev: 6
account: claude-ravenboard
effort: high
mode: acceptEdits
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: S
tool: claude
---
Uygulama, hub (Node raporu), faustian-term ve faustian-mcp çökmeleri temizlenmiş raporlar üretir; gönderim yalnız onayla; `faustian crash list/show/send/delete --json`; her sürümde sembol yükleme ve isteğe bağlı çökmesiz oran sayacı.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,1 kişi-hafta):
- **REL-1.9** Çökme raporlama: uygulama, hub (Node raporu), term/mcp; onay ve temizleme — M, P1; bağlı: REL-0.6
- **REL-1.10** Sembol yükleme ve sürüm sağlığı sayaçları — S, P1; bağlı: REL-1.9, REL-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Üretim sürüm hattı: hedef başına yayın, üç Mac… (gehhva); Deneme: sürdürülebilir güncelleyici, dosya baş… (wbs1te)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 12 (P1) · süre: ~1,2 kişi-hafta (insan ölçeği) · **ajan ~26 saat** (aralık 10–64 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] REL-1.9: Panic, native crash, hub crash loop and hang each produce a scrubbed report in `R/crashes`. Upload only with consent. `faustian crash list/show/send/delete --json` works. A redaction test finds no home path, token or chat text.
- [ ] REL-1.10: dSYM/PDB/DWARF and hub source maps upload per release. A test crash in a release build is symbolicated. Opt-in session start/end events give a crash-free rate per channel.
- [ ] Çökme raporu gönderme seçimi (sor / her zaman / asla) limit kaydında; ajan 'her zaman'a çeviremiyor (test)

29 Aralık, REL-0.6 bulgusu (wbs1te, #1212): Windows'ta süreç içi panik geri izlemesi adları PDB'den okur; üründe PDB dağıtılmaz. Bu yüzden Windows'ta panik raporu da ad yerine minidump ya da adres + debug id taşımalı, adlar sunucu tarafında sembol dosyasından çözülmeli (bu maddenin sembol yükleme kısmı).
