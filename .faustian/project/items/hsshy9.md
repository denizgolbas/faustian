---
id: hsshy9
parent: gwwwkc
order: zz
title: "faustian diff, open --wait, proje maddesi komutları ve editör CLI sözleşme testleri"
status: todo
flags: [p2, cli, editor, sonnet]
blockedBy: [wvqdbr, kjexwx, 8q00hq, 6s5pts, w8cq5q, kzejng, egt6g1]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:52:21Z
rev: 5
account: claude-ravenbord
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: L
tool: claude
---
`faustian diff` hub olmadan çalışır (git tabanları, `--stat`, `--json`, `--exit-code`); `faustian open yol:satır:sütun --wait --diff --viewer`; proje, madde, plan ve inceleme (proje maddeleri) işlemlerinin hepsine komut; editör ve inceleme komutlarının her biri için JSON altın dosyası ve çıkış kodu testi.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,7 kişi-hafta):
- **ED-M1-40** `faustian diff` (hub gerekmez): patch, stat, JSON — M, P2; bağlı: ED-M1-28, ED-M1-39
- **ED-M1-43** `faustian open yol:satır:sütun --wait --diff --viewer` — S, P2; bağlı: ED-M1-39
- **ED-M1-45** CLI sözleşme testleri: JSON altın dosyaları, çıkış kodları — M, P2; bağlı: ED-M1-40…44
- **CLI-2.2** Proje maddeleri, plan ve inceleme komutları — M, P2; bağlı: CLI-1.19

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md, plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: kod_diff: belirlenimli diff, artımlı diff ve g… (wvqdbr); faustian changes list/show/watch (kjexwx); faustian changes accept/reject/ask: dry-run, ç… (8q00hq); faustian changes record ve changes wait (CI) (6s5pts) ve 3 madde daha
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); CLI v2 eşliği III-b: proje, iş, bilgisayar, ci… (z0a793)
- Dalga: 30 (CLI) · süre: ~2,8 kişi-hafta (insan ölçeği) · **ajan ~60 saat** (aralık 22–150 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-40: Contract tests: the output applies cleanly with `git apply --check`; JSON golden; `--exit-code` semantics; runs with no hub
- [ ] ED-M1-43: E2E: `git commit` with `core.editor="faustian open --wait"` completes when the tab closes. `--diff head` opens the diff view
- [ ] ED-M1-45: Every editor/review command × `--json` × each exit code has a black-box test with a scratch `FAUSTIAN_HOME` (10 §7.1). It runs in the PR full lane
- [ ] CLI-2.2: Every `project.* item.* plan.* review.*` op has a command (generated or hand-written). Golden cases cover the accept/reopen/drop flows.
