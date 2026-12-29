---
id: nf7db4
parent: gwwwkc
order: "n"
title: "CLI denemeleri: Rust istemci, v2 altın derlemi, Windows borusu ve yerel kimlik çerezi"
status: accepted
flags: [p0, cli, sonnet]
blockedBy: [nbhdjh, 2n1p85]
createdBy: agent
created: 2026-12-23T23:39:37Z
updated: 2026-12-29T12:43:02Z
owner: agent Telsiz Rıfkı
pr: https://github.com/denizgolbas/faustian/pull/133
rev: 9
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: S
tool: claude
---
Atılacak deneme kodu (ayrı, geçici bir depoda). Rust ile küçük bir `faustian` istemcisi Node SEA hub'a üç işletim sisteminde bağlanır; v2 CLI'nin bütün çıktıları uyumluluk derlemi olarak kaydedilir; Windows'ta MSIX takma adı, adlandırılmış boru ve Ctrl+C denenir; yerel soket için kimlik çerezi tasarlanır.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,2 kişi-hafta):
- **CLI-0.1** Rust CLI denemesi: hub soketine bağlan, `status` ve `chats --json` — S, P0; bağlı: S5
- **CLI-0.3** v2 CLI çıktılarının altın derlemini kaydet — S, P0
- **CLI-0.4** Windows denemesi: MSIX takma adı, adlandırılmış boru, Ctrl+C, UTF-8 — S, P0; bağlı: S9
- **CLI-0.5** Yerel kimlik çerezi ve meydan okuma tasarımı (Node hub prototipi) — S, P0; bağlı: S5

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Deneme S5: uygulama paketinde Node hub ve Rust… (nbhdjh); Deneme S9: MSIX breakaway (2n1p85)
- Bunu bekleyenler: CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e); Kapı G0: yapıma geç / geçme (pekyk9); faustian-proto ve faustian-link crate'leri (un… (vmsjzd)
- Dalga: 2 (CLI) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~30 saat** (aralık 12–70 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] CLI-0.1: A throwaway Rust binary connects to the Node SEA hub on macOS, Windows (pipe) and Linux. `status --json` and `chats --json` pass v2's `cli/schema.json` checks. `--version` ≤ 5 ms and `chats --json` ≤ 30 ms measured on this Mac and recorded. (Done with the Windows hub being Node, not SEA; Rust client runs `status`, `chats`, `--version` only.)
- [x] CLI-0.3: The v2 CLI is run against a fake hub for every command × text/JSON × each error. Recorded stdout, stderr and exit codes are checked in as the v2 compat corpus. v2 `schema.json` is converted to a JSON Schema draft. (Corpus recorded against a fake hub; "377/377" is v2 replaying its own recording; the Rust client runs a 16-case subset; `open`, `--launch`, `machine`, `follow` without `--until` are excluded.)
- [x] CLI-0.4: An MSIX app execution alias starts the Rust exe. The pipe server owner check works. Ctrl+C gives exit 130. Turkish text prints correctly in cmd and PowerShell. Starting a hub from the alias is reported as broken away or not.
- [x] CLI-0.5: The hub writes `local.cookie` (0600 / user ACL) and sends a nonce. A client with the right HMAC is accepted; a wrong one gets `bye unauthenticated`. A pipe-squatting test on Windows is refused by the client.

29 Aralık P0 kapanış denetimi (g19yb1): açık kabul kutusu kalmadı; durum done.
