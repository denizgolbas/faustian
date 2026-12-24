---
id: kr8nm0
parent: bgrx3g
order: ds
title: LSP istemcisi ve dil sunucusu kaydı
status: todo
flags: [p3, editor, opus]
blockedBy: [3j7e6v]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 4
size: L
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

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — LSP zinciri: **bu iş** → LSP özellikleri I → LSP özellikleri II
- Önce bitmesi gerekenler: Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v)
- Bunu bekleyenler: LSP özellikleri II: yeniden adlandırma, ipuçla… (8h49b6); Kapı G3: açık beta tamam, geçişe hazır (k6wbhb); LSP özellikleri I: tanılar, hover, tanıma git,… (k848at)
- Dalga: 24 (P3)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] basedpyright, rust-analyzer, typescript-language-server, gopls ve clangd örnek depolarda CI içinde sınandı
- [ ] T-3.2: beş gerçek sunucu ve betikli sahte sunucuyla (yavaş, çöken, bozuk JSON) LSP testleri; F-KOD-4 yeşil
- [ ] ED-M1-59: The fake server round-trips initialize and shutdown. No LSP work runs on the main thread (watchdog)
- [ ] ED-M1-60: Merge tests: bundled ⊕ user ⊕ project. A missing binary gives an actionable error with the install hint
- [ ] ED-M1-61: Fake-server tests: crash → backoff 1/2/4/8/16 s (fake clock) → `Failed` after 5 crashes in 3 minutes. Shutdown kills after 2 s
- [ ] ED-M1-62: Fake-server tests: UTF-8 is chosen when offered, else UTF-16. Ranges are correct with emoji and CJK. Stale requests are cancelled
