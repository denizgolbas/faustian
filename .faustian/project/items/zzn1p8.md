---
id: zzn1p8
parent: gwwwkc
order: "y"
title: "CLI v2 eşliği II: izin kartları, işler ve bilgisayarlar (-m, ssh://)"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [erfmnc, egt6g1, vmsjzd, pekyk9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:52:21Z
rev: 6
account: claude-ravenboard
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
İzin kartları (perm allow/reject/decide/wait/watch; ilk yanıt kazanır, çift yanıtta çıkış 11), işler ve çalıştırmalar (v2 `jobs/cli.js` uyumlu), bilgisayarlar ve uzak kullanım: eşli bilgisayarlar için `-m`, doğrudan uzak kullanım için yalnız SSH (`-H ssh://`).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **CLI-1.7** İzin kartları: perm allow/reject/decide/wait/watch, çakışma — M, P1; bağlı: CLI-1.6, `events.subscribe` in hub
- **CLI-1.9** İşler: job/run komutları (v2 uyumlu) — M, P1; bağlı: CLI-1.3
- **CLI-1.10** Bilgisayarlar: computer komutları, `-m` yönlendirme, `-H ssh://` — M, P1; bağlı: CLI-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — CLI çekirdek zinciri
- Önce bitmesi gerekenler: Yönlendirme: chat send/start/stop/wait, --wait… (erfmnc); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1); faustian-proto ve faustian-link crate'leri (un… (vmsjzd); Kapı G0: yapıma geç / geçme (pekyk9)
- Bunu bekleyenler: CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e); Ses · İzin sorusu ve sesli cevap; tekrar, anla… (gg70kv); İç gözlem: whoami, doctor, events, call, schem… (ktn3hv); Kapı G1: iç kullanım tamam (w8cq5q); CLI v2 eşliği III-b: proje, iş, bilgisayar, ci… (z0a793)
- Dalga: 16 (CLI) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~53 saat** (aralık 19–134 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.7: `perm wait` returns the first card across chats. A double answer gives exit 11 with the winner. `perm watch` answers on a TTY and never prompts without one. Golden cases for every path.
- [ ] CLI-1.9: All `jobs/cli.js` behaviours pass in the compat corpus. `job run --wait` maps outcomes to 0/1/7. `job edit --set` works non-interactively.
- [ ] CLI-1.10: `machines-cli.test.js` passes against the Rust bin. `-m` routes `ROUTABLE` ops and gives 8 when offline. `-H ssh://localhost` runs every command on a second test home.
