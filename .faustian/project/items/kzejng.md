---
id: kzejng
parent: sks0er
order: zz
title: İnceleme defteri v1 (hub yazar) ve changes.* işlemleri şemada
status: toReview
flags: [p1, editor, hub, cli, fable]
blockedBy: [mnn733]
createdBy: agent
owner: agent kzejng yazarı (Fable 5.2)
created: 2026-12-23T23:39:37Z
updated: 2026-12-25T02:59:02Z
rev: 6
account: claude-ravenbord
effort: high
mode: auto
model: fable
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
pr: https://github.com/denizgolbas/faustian/pull/159
---
Ajan değişiklik kümeleri hub'daki ek-yalnız, sürümlü defterde durur; tek yazıcı hub'dır (plan/12 §4). Defter biçimi v1 şeması, Node yazıcı, Rust okuyucu, yırtık satır kurtarma. Editör ve inceleme işlemleri ops şemasında `changes.*` adıyla ve `changes` / `changesDecide` yetkileriyle (ajanlar varsayılan olarak karar veremez). Hub, CLI, MCP ve uygulama bunlara dayandığı için P1'de.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,3 kişi-hafta):
- **ED-M1-29** Defter biçimi v1: şema, hub'da yazıcı (Node), Rust okuyucu, yırtık satır kurtarma — L, P1; bağlı: ED-S4-12
- **ED-M1-39** Editör ve inceleme için Link ops şeması ve yetkiler (`edit`, `changes`, `changesDecide`) — S, P1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Deneme S4-b: seçmeli geri alma, apply_at, deft… (mnn733)
- Bunu bekleyenler: faustian diff, open --wait, proje maddesi komu… (hsshy9); Test T-2.3: tampon için özellik testleri ve fu… (tk0f9a); Kapı G1: iç kullanım tamam (w8cq5q); Hub tarafı inceleme: blob deposu, ACP gözlem k… (z8sqwq); Yeniden oynatma: defter zinciri → tampon işlem… (xk18c4); faustian changes list/show/watch (kjexwx)
- Dalga: 11 (P1) · süre: ~1,9 kişi-hafta (insan ölçeği) · **ajan ~56 saat** (aralık 19–140 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Notlar

- PR: https://github.com/denizgolbas/faustian/pull/159 — baş `c8e82a5`; kod başı `f7eda64` (#152'nin üstüne yeniden tabanlı), üstünde yalnız rapor commit'i (`[skip ci]`). Rapor: `spikes/kzejng/RAPOR.md`.
- CI, kod başı `f7eda64`: `review-ledger` (51702959845), `crates` (51702959810) Ubuntu 24.04 ve Windows 2025'te yeşil; `schema` (51702959815) Ubuntu'da yeşil. macOS CI'da koşmadı.
- ED-M1-29 kutusu: şema üretimi (sapma denetimi), altın defter (JS yazdı, Rust okur) ve canlı çapraz test, 75 durumluk yırtık satır derlemi, "daha yüksek `v` salt okunur" iki tarafta; hepsi CI'da iki sistemde yeşil.
- ED-M1-39 kutusu bir kayıtla işaretli: satırlar ve yetkiler hub'ın tablosuna (`proto.js`) ve CLI ile `faustian-mcp`'nin kurulacağı Rust tablosuna (`faustian_proto::OPS`) üretiliyor; depoda henüz CLI ya da `faustian-mcp` ikilisi yok, "CLI'a ve MCP'ye üretildi" bugün o tablo demek. "Ajanlar varsayılan olarak `changesDecide` taşımaz" testi Rust, JS ve TS'te CI'da koşuyor.
- İlk CI koşusu gerçek bir hata buldu (Windows'ta ekleme kipinde açılan dosya kısaltılamıyor; yarım küme geri alınamıyordu); düzeltildi.
- `oracle` iş akışı bu PR'da da koşar: `--hub=node` işleri `f7eda64`'te Linux ve Windows'ta yeşil (Windows yeniden koşuda; v2'nin `cli-audit.test.js` testi orada iki kez erken çıktı, başka dalda da görülüyor). O koşudaki iptal edilmiş işler ve düşen `oracle report`, o işi yeniden koşturmak için koşuyu iptal etmemden; test sonucu değil.
- Koordinatör kararı isteyen yorumlarım raporun §2'sinde **K** ile işaretli (yeni enum değeri `v` 2 ister; `\` içeren yol reddedilir; `edit` ajanlarda varsayılan; `editor.apply` aralığı bayt ofseti).

## Acceptance

- [x] ED-M1-29: `schema/review-ledger.json` is checked in and generated to JS and Rust. Golden records cross-test (JS writes, Rust reads). The torn-line corpus passes. A higher `v` opens read-only
- [x] ED-M1-39: The rows from §4.4 (as `changes.*`, plan/12 §6) are in the ops schema and generated to the hub, the CLI and MCP. A test proves agents lack `changesDecide` by default
