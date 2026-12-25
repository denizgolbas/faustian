---
id: s0dggk
parent: vbcdsh
order: "n"
title: "faustian-proto crate'i: zarf, hata kodları, NDJSON ve çerçeveli codec"
status: accepted
pr: https://github.com/denizgolbas/faustian/pull/152
owner: agent Uşak 65
flags: [p1, hub, cli, opus]
blockedBy: [vs799w]
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-25T01:06:44Z
rev: 11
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
- **HUB-10** faustian-proto crate'i: zarf, hata kodları, NDJSON ve çerçeveli codec — M, P1; bağlı: HUB-06

Kaynak: üst madde (vbcdsh); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Protokol crate'leri ve faustiand yaşam d alt işleri
- Önce bitmesi gerekenler: Deneme: sohbet sayfalama prototipi ve tek prot… (vs799w)
- Bunu bekleyenler: faustian-hub-client: bağlan, ensure_running, c… (c98tv5); Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss); Kapı G1: iç kullanım tamam (w8cq5q); Bağlantı · Protokol 4'te resume ve seq, taşıma… (z5s6ps); faustiand tel katmanı ve gözlem: çerçeveler, ş… (zzweap); Rust hub iskeleti ve paralel port (`hub-*` cra… (2mwct1)
- Dalga: 11 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## nf7db4'ten taşınan: şemada gerekenler

Kaynak: `spikes/nf7db4/RAPOR.md`, "Şemada gerekenler" (PR #133). Rust istemcide şimdilik `cli/src/codes.rs` içinde adlı duruyor; şemaya ve `faustian-proto`'ya girmeli:

- `welcome.nonce` ve `auth{mac}` iletileri; `bye{code:"unauthenticated"}` ve `bye` için kod değerleri.
- `not-running` (çıkış 3): hub yokken istemcinin kendi durumu; bir `ErrorCode` değil. `status` bu durumda `{"v":1,"running":false}` yazar ve 3 ile çıkar (`DRAINING` de 3 verir ama başka anlamda).
- `not-allowed` / `refused`: v2 çıktısı `not-allowed`, şemadaki sözcük `refused`; çıkış aynı (5). Hangisinin kalacağı bu maddede karara bağlanır; v2 derlemi ve parite denetimi `not-allowed`'a dayanıyor.
- `wrong-owner` (çıkış 5): istemcinin başkasının borusunu reddetmesi; istemci içi, `REFUSED`'ın çıkışını kullanır.
- `protocol` şemada 4, `MIN_PROTOCOL` 3; istemci `welcome.protocol`'ü henüz denetlemiyor.

## Acceptance

- [x] HUB-10: Round-trip tests for every message; fuzz targets for both codecs run 60 s in CI with no crash; NDJSON v2 Link hello is accepted
