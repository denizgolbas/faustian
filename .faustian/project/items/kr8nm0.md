---
id: kr8nm0
parent: bgrx3g
order: ds
title: LSP istemcisi ve dil sunucusu kaydı
status: todo
flags: [p3, editor, opus]
blockedBy: [e1yyhy]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:58:00Z
rev: 8
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: L
tool: claude
---
Tanılar, üzerine gelme, tanıma git, başvurular, tamamlama, imza yardımı, yeniden adlandırma, biçimlendirme, kod eylemleri, semboller, satır içi ipuçları, anlamsal belirteçler; dil başına sunucu tablosu.

Kaynak: plan/00-master-plan.md §5 P3 madde 1 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/04-editor-core.md §3.6. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 3,2 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-M1-59** `kod_lsp` taşıma katmanı: async-lsp + sabitlenmiş LSP tipleri çatalı — M, P3; bağlı: ED-M1-02
- **ED-M1-60** Sunucu kayıt defteri: `servers.toml` şeması, PATH keşfi, proje bazlı geçersiz kılma — M, P3; bağlı: ED-M1-59
- **ED-M1-61** Yaşam döngüsü: başlatma, initialize, yetenekler, kapatma, çökmede geri çekilmeli yeniden başlatma — M, P3; bağlı: ED-M1-60
- **ED-M1-62** Belge eşitleme: artımlı değişiklik, konum kodlaması pazarlığı, iptal — M, P3; bağlı: ED-M1-61

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy)
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb); Yeniden adlandırma, biçimlendirme, kod eylemle… (ba5d0x); Inlay ipuçları ve semantik token katmanı (me8rks); 5 gerçek sunucuyla ve sahte sunucuyla LSP test… (xzqsk9) ve 3 madde daha
- Dalga: 35 (P3) · süre: ~3,2 kişi-hafta (insan ölçeği) · **ajan ~70 saat** (aralık 25–177 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] basedpyright, rust-analyzer, typescript-language-server, gopls ve clangd örnek depolarda CI içinde sınandı
- [ ] T-3.2: beş gerçek sunucu ve betikli sahte sunucuyla (yavaş, çöken, bozuk JSON) LSP testleri; F-KOD-4 yeşil
- [ ] ED-M1-59: The fake server round-trips initialize and shutdown. No LSP work runs on the main thread (watchdog)
- [ ] ED-M1-60: Merge tests: bundled ⊕ user ⊕ project. A missing binary gives an actionable error with the install hint
- [ ] ED-M1-61: Fake-server tests: crash → backoff 1/2/4/8/16 s (fake clock) → `Failed` after 5 crashes in 3 minutes. Shutdown kills after 2 s
- [ ] ED-M1-62: Fake-server tests: UTF-8 is chosen when offered, else UTF-16. Ranges are correct with emoji and CJK. Stale requests are cancelled
