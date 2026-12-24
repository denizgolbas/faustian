---
id: wvqdbr
parent: zy2eac
order: zz
title: "kod_diff: belirlenimli diff, artımlı diff ve git tabanları"
status: todo
flags: [p2, editor, opus, dgw]
blockedBy: [cbw89k]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:58:00Z
rev: 5
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: M
tool: claude
---
imara-diff histogram ile belirlenimli diff (üç işletim sisteminde aynı hunk kimlikleri), artımlı yeniden diff ve ekrandaki hunk'lar için kelime farkı (B20, B21), gix ile HEAD, index, ref ve merge-base tabanları.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **ED-M1-26** `kod_diff`: imara-diff histogram, belirlenimli `diff_texts`, yalnız satır sonu algılama — M, P2; bağlı: ED-M1-01
- **ED-M1-27** Artımlı yeniden diff ve görünür hunk'lar için kelime farkı — M, P2; bağlı: ED-M1-26
- **ED-M1-28** Git tabanları (gix): HEAD, index, ref, merge-base, blob önbelleği — M, P2; bağlı: ED-M1-26

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: kod_rope'u üretime hazırla: belgeler, sınır du… (cbw89k)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); faustian diff, open --wait, proje maddesi komu… (hsshy9); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Test T-2.3: tampon için özellik testleri ve fu… (tk0f9a); Yeniden oynatma: defter zinciri → tampon işlem… (xk18c4); Git · Hizmet ve CLI: durum, fark, hunk stage, … (c2yqgm)
- Dalga: 24 (P2) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~53 saat** (aralık 19–134 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-26: The determinism golden on 3 OSes is green. K13 is one hunk. The fuzz target runs nightly
- [ ] ED-M1-27: B20 bench: main-thread cost ≤ 0.05 ms. The result of `update` equals a full `compute` (proptest)
- [ ] ED-M1-28: Fixture repo tests for each `DiffBase`. Changed paths equal the output of `git diff --name-status` for 20 cases
