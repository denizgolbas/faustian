---
id: nbhdjh
parent: 37fmyg
order: lc
title: "Deneme S5: uygulama paketinde Node hub ve Rust faustian-mcp"
status: done
owner: agent Uzun Hasan
flags: [p0, hub, opus]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-29T10:50:31Z
rev: 22
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: M
tool: claude
pr: https://github.com/denizgolbas/faustian/pull/116
---
Atılacak deneme kodu (ayrı, geçici bir depoda). Hub Node SEA olarak uygulama paketinden çalışır; Rust ile yazılmış faustian-mcp, test/link-hub.test.js akışlarını geçer. Tur 2: bütün sohbetlere tek bir ortak `faustian-mcp serve` süreci (MCP-over-ACP, yerel HTTP ya da ince stdio rölesi); hub tek kopya kilidiyle çalışır.

Kaynak: plan/00-master-plan.md §5 P0, S5 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/05-agents-terminal-hub.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 1,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **HUB-01** Ajanların MCP yeteneklerini yokla (acp/http/stdio) — S, P0
- **HUB-02** Ortak faustian-mcp spike'ı: serve + stdio röle + acp röle — M, P0; bağlı: HUB-01
- **HUB-05** faustiand Node SEA açılışı ve tek kopya kilidi — S, P0

Kaynak (tur 2): plan/12-round2-decisions.md; plan/05-agents-terminal-hub-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: faustian-server paketi, imzalı kurulum betikle… (5xfp0y); Ortak faustian-mcp (Rust) ve tek ikili: `faust… (g19yb1); CLI denemeleri: Rust istemci, v2 altın derlemi… (nf7db4); Kapı G0: yapıma geç / geçme (pekyk9) ve 3 madde daha
- Dalga: 1 (P0) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~33 saat** (aralık 12–80 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] Hub paketten başlıyor
- [x] Rust faustian-mcp akış testlerini geçiyor
- [x] Paketli Node + hub boyutu MB olarak raporda ve B18 ile karşılaştırıldı
- [ ] T-0.4: v2 hub testleri Node SEA hub'a karşı yeşil
- [ ] HUB-01: A script runs `initialize` on all seven tools and records `mcpCapabilities` and versions in a table in the plan folder
- [x] HUB-02: `link-hub` and `mcp-agents` flows pass over all three transports with one `serve` process; RSS of `serve` with 20 chats and of one relay recorded
- [x] HUB-05 (Rust hub için yeniden yazıldı, koordinatör kararı 29 Aralık): hub uygulama paketinden 3 işletim sisteminde başlıyor; 10 paralel başlatıcı → tam bir hub; `hub.json` yazılıyor; bayat soketi yalnız kilidi tutan temizliyor. Eski metin Node SEA içindi; v3 Rust hub kullanıyor.

29 Aralık P0 kapanış denetimi (g19yb1): HUB-05 Rust hub'a göre yeniden yazıldı ve karşılandı (crates/faustiand/tests/start_stop.rs:231).

29 Aralık, koordinatör kararı (Uşak 93 ölçümü, run 52491532115, macos-15-intel): macOS x86_64'te `--hub=node` oracle 29 dosyanın 0'ı yeşil; SEA hub ikilisi JS koşmadan açılışta çöküyor (dyld: unsupported thread-local, larger than 4GB). Derleme adımları eksiksiz (remove-signature, postject, adhoc imza). Node macOS x64'te SEA'yı desteklemiyor (Node belgesi; nodejs/node#62893). macOS x86_64 P0 kapsamı dışı; Linux ve Windows sonuçları geçerli. Intel'de hub gerekirse yol SEA değil (paketli node + hub.js), P0 dışı tasarım kararı. arm64 karşılaştırması runner kapasitesi yüzünden koşmadı.
