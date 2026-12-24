---
id: p7tnh0
parent: zy2eac
order: zzw
title: "Yan yana diff, ajan işaretleri ve satır içi çakışma bloğu"
status: todo
flags: [p2, editor, sonnet, dgw]
blockedBy: [wvqdbr, sfr5ta, mx7ft0, 0393tx, kyppq9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:58:00Z
rev: 5
account: claude-ravenbord
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
Her taban için yan yana diff görünümü; kaydırma çubuğunda ajan renginde işaretler ve dosya ağacında rozetler; kaydedilmemiş kullanıcı metniyle ajan yazısı çakışınca satır içi üç yollu blok.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **ED-M1-51** Yan yana diff görünümü — M, P2; bağlı: ED-M1-27, ED-M1-48
- **ED-M1-52** Kaydırma çubuğu ajan işaretleri ve dosya ağacı rozetleri — S, P2; bağlı: ED-M1-34
- **ED-M1-53** K2 satır içi 3 yollu çakışma bloğu: benimkini tut / ajanınkini al / ikisi — M, P2; bağlı: ED-M1-49, ED-M1-25

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: kod_diff: belirlenimli diff, artımlı diff ve g… (wvqdbr); Editör görünümü (GPUI): imleçler, seçimler, ka… (sfr5ta); ReviewStore: durumlar, kararlar, çakışmalar, ü… (mx7ft0); Satır içi inceleme arayüzü: ajan rengi, Kabul … (0393tx); Dosya izleyici ve DiskSync: diskten yeniden yü… (kyppq9)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Git · Editör: kaynak denetimi paneli, log graf… (tna78z)
- Dalga: 29 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~43 saat** (aralık 16–107 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-51: View snapshot for each `DiffBase`. Scrolling is synchronised. Word diff is shown on screen only
- [ ] ED-M1-52: Snapshot: markers at hunk rows in the agent's colour; badges show initials as in v2 `agentmarks.js`
- [ ] ED-M1-53: E2E: unsaved user edit + agent write on the same line → block shown; each choice gives the expected bytes; the save prompt appears while the conflict is open
