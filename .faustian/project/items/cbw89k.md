---
id: cbw89k
parent: 3j7e6v
order: "n"
title: "kod_rope'u üretime hazırla: belgeler, sınır durumları, panik yok"
status: todo
flags: [p2, editor, opus]
blockedBy: [z68jk3]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T20:25:30Z
rev: 3
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: M
tool: claude
---
Editör çekirdeği M1: tampon API'si, kullanıcı geri alma ve seçmeli geri alma maddesinin alt işi.

Alt işler:
- **ED-M1-01** `kod_rope`'u üretime hazırla: belgeler, sınır durumları, panik yok — M, P2; bağlı: ED-S4-14

Kaynak: üst madde (3j7e6v); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Editör çekirdeği M1 alt işleri
- Önce bitmesi gerekenler: S4 raporu ve karar: sum-tree mi Ropey mi; eşik… (z68jk3)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); kod_diff: belirlenimli diff, artımlı diff ve g… (wvqdbr); kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb) ve 10 madde daha
- Dalga: 23 (P2) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## zw4cd2 incelemesinden taşınan küçük bulgular

Kaynak: PR #134 bağımsız incelemesi (iki tur, kabul). `kod_rope` paralel yükleyicisi (`load.rs`) üretime girmeden kapatılmalı:

- `Token::drop`, `failed` bayrağını `std::thread::panicking()` ile kuruyor. Bir görev zaten çözülmekte olan bir iş parçacığında normal biterse işlev kısa kesilmiş bir rope ile `Ok` dönebilir. Gerçekçi bir erişim yolu bulunmadı; kapsam bittikten sonra "`failed` kurulu ama bozuk ofset yok" durumunu hata saymak bunu kapatır.
- `Rope::from_reader_parallel_with_block` gizli belgeli ama açık (`#[doc(hidden)] pub`); yalnız blok boyunu seçtiriyor. Depoda tek kullanıcısı kod parçasının kendi testleri: `pub(crate)` yapılmalı.
- Havuz içinden çağrıda boşta 1 ms bekleme dalının testi yok.
- Her bloğun son parçası `CHUNK_MIN`'den kısa olabilir (raporda not var).
- Bellek: varsayılan ayarda (256, satır içi) rope dosyanın 1,82 katı; 1,5 katın altına inen tek düzen 1024 + `no-wide-bits` (Linux 1,449×, macOS 1,463×). Seçim z68jk3'te.

## Acceptance

- [ ] ED-M1-01: No `unwrap` on input paths (clippy lint). The S4 proptests and fuzz pass. Public docs exist for each item in §2.1
