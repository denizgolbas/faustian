---
id: nf7db4
parent: gwwwkc
order: "n"
title: "CLI denemeleri: Rust istemci, v2 altın derlemi, Windows borusu ve yerel kimlik çerezi"
status: todo
flags: [p0, cli, sonnet]
blockedBy: [nbhdjh, 2n1p85]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: S
---
Atılacak deneme kodu (ayrı, geçici bir depoda). Rust ile küçük bir `faustian` istemcisi Node SEA hub'a üç işletim sisteminde bağlanır; v2 CLI'nin bütün çıktıları uyumluluk derlemi olarak kaydedilir; Windows'ta MSIX takma adı, adlandırılmış boru ve Ctrl+C denenir; yerel soket için kimlik çerezi tasarlanır.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,2 kişi-hafta):
- **CLI-0.1** Rust CLI denemesi: hub soketine bağlan, `status` ve `chats --json` — S, P0; bağlı: S5
- **CLI-0.3** v2 CLI çıktılarının altın derlemini kaydet — S, P0
- **CLI-0.4** Windows denemesi: MSIX takma adı, adlandırılmış boru, Ctrl+C, UTF-8 — S, P0; bağlı: S9
- **CLI-0.5** Yerel kimlik çerezi ve meydan okuma tasarımı (Node hub prototipi) — S, P0; bağlı: S5

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Deneme S5: uygulama paketinde Node hub ve Rust… (nbhdjh); Deneme S9: MSIX breakaway (2n1p85)
- Bunu bekleyenler: CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e); Kapı G0: yapıma geç / geçme (pekyk9); Protokol crate'leri ve faustiand yaşam döngüsü… (vbcdsh)
- Dalga: 2 (CLI)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] CLI-0.1: A throwaway Rust binary connects to the Node SEA hub on macOS, Windows (pipe) and Linux. `status --json` and `chats --json` pass v2's `cli/schema.json` checks. `--version` ≤ 5 ms and `chats --json` ≤ 30 ms measured on this Mac and recorded.
- [ ] CLI-0.3: The v2 CLI is run against a fake hub for every command × text/JSON × each error. Recorded stdout, stderr and exit codes are checked in as the v2 compat corpus. v2 `schema.json` is converted to a JSON Schema draft.
- [ ] CLI-0.4: An MSIX app execution alias starts the Rust exe. The pipe server owner check works. Ctrl+C gives exit 130. Turkish text prints correctly in cmd and PowerShell. Starting a hub from the alias is reported as broken away or not.
- [ ] CLI-0.5: The hub writes `local.cookie` (0600 / user ACL) and sends a nonce. A client with the right HMAC is accepted; a wrong one gets `bye unauthenticated`. A pipe-squatting test on Windows is refused by the client.
