---
id: c82jnn
parent: nyy0ch
order: z
title: "Çoklu imleç: 10 ve 100 imleçte tek işlemle yazma, ölçüm"
status: accepted
flags: [p0, editor, opus]
blockedBy: [vpqs1k]
owner: agent Uykucu Bekir
pr: https://github.com/denizgolbas/faustian/pull/145
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-30T09:56:55Z
rev: 13
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: S
tool: claude
---
Deneme S4: editör çekirdeği (rope, çapalar, çoklu imleç) maddesinin alt işi.

Alt işler:
- **ED-S4-07** Çoklu imleç: 10 ve 100 imleçte tek işlemle yazma, ölçüm — S, P0; bağlı: ED-S4-04

Kaynak: üst madde (nyy0ch); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S4 alt işleri
- Önce bitmesi gerekenler: kod_text: fragment ağacı, Anchor, yazar etiket… (vpqs1k)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Ölçüm takımı: criterion + komut sayımı, 04 §8 … (jb9f44); S4 raporu ve karar: sum-tree mi Ropey mi; eşik… (z68jk3)
- Dalga: 4 (P0) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-S4-07: A 100-cursor keystroke is one op and one undo step. An instruction-count bench is recorded, with a target ≤ 3 ms on R-mac
  - Koordinatör notu: "tek işlem ve tek geri alma adımı" yarısı karşılandı (PR #148, f266d96): 10 ve 100 imleçte yazma ve geri silme tek `Buffer::undo()` ile geri alınıyor, tek `redo()` ile geri geliyor; Linux ve Windows CI yeşil. Komut sayımı kayıtlı. Kutu açık kalıyor: "R-mac'te ≤ 3 ms" ölçülemez (referans makine yok) ve ücretsiz CI'da p95 1,02–4,84 ms.
- [x] Sayılar 09 bütçeleriyle karşılaştırıldı
- [ ] gpui_sum_tree mi Ropey mi kararı yazıldı
- [x] T-0.3: proptest model testi ve bir fuzz hedefi denemeyle birlikte var
  - yalnız kod_select kısmı: proptest model testi ve fuzz hedefi var; derlem (corpus) depoda (#1198, 974 girdi); T-0.3'ün asıl sahibi ED-S4-10 (mnn733)

## Notlar

- Ek PR (geri alma testi, #146'dan sonra): https://github.com/denizgolbas/faustian/pull/148. 10 ve 100 imleçte bir tuş ve bir geri silme tek `Buffer::undo()` ile geri alınıyor, tek `redo()` ile geri geliyor; `EditStep` artık işlemin `TransactionId`'sini taşıyor.

29 Aralık, #1198 (a93804cc) birleşti: kod_select fuzz korpusu (974 girdi, 34 KB, kaynak s4-kod-select 52505963065, cmin) depoda; her koşuda önce bir kez yeniden oynatılıyor (panik, modelle fark ya da boş korpus kırmızı), sonra 60 s fuzz. Fuzz adımındaki pipefail deliği kapandı (çökme işi yeşil bırakıyordu). Kırmızı kanıt 52510424227 / 52512092446. T-0.3'ün kod_select kısmı tamam; kutu işaretlendi.
