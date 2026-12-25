---
id: vmsjzd
parent: vbcdsh
order: "y"
title: "faustian-proto ve faustian-link crate'leri (unix, boru, ssh)"
status: toReview
flags: [p1, hub, cli, opus]
blockedBy: [vs799w, nf7db4]
createdBy: agent Planlayıcı
owner: agent Uşak 77
created: 2026-12-24T10:00:56Z
updated: 2026-12-25T02:56:25Z
rev: 5
pr: https://github.com/denizgolbas/faustian/pull/164
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Protokol crate'leri ve faustiand yaşam döngüsü: faustian-proto, faustian-link, tek kopya maddesinin alt işi.

Alt işler:
- **CLI-1.1** `faustian-proto` ve `faustian-link` crate'leri (unix, boru, ssh) — M, P1; bağlı: CLI-0.2, CLI-0.5

Kaynak: üst madde (vbcdsh); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Deneme: sohbet sayfalama prototipi ve tek prot… (vs799w); CLI denemeleri: Rust istemci, v2 altın derlemi… (nf7db4)
- Bunu bekleyenler: CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1); Ortak faustian-mcp (Rust) ve tek ikili: `faust… (g19yb1); Kapı G1: iç kullanım tamam (w8cq5q); Bağlantı · Protokol 4'te resume ve seq, taşıma… (z5s6ps); CLI v2 eşliği II: izin kartları, işler ve bilg… (zzn1p8); Rust hub iskeleti ve paralel port (`hub-*` cra… (2mwct1)
- Dalga: 11 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-1.1: `Link::connect/call/subscribe/follow` work over the Unix socket, named pipe and `ssh … dial-stdio`. Reconnect with seq resume. Unit and integration tests pass against the Node hub on 3 OSes.
