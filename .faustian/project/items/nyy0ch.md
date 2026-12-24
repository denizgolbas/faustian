---
id: nyy0ch
parent: 37fmyg
order: jg
title: "Deneme S4: editör çekirdeği (rope, çapalar, çoklu imleç)"
status: todo
flags: [p0, editor, fable]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 4
size: L
---
Atılacak deneme kodu (ayrı, geçici bir depoda). sum-tree rope + çapa (anchor) + yazarlı işlem günlüğü; 100 MB dosya; 10 imleç; anlık görüntüde tree-sitter yeniden ayrıştırma.

Kaynak: plan/00-master-plan.md §5 P0, S4 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/04-editor-core.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,7 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-S4-01** Deneme deposunda `kod_*` çalışma alanını kur, `gpui_sum_tree`'yi içe al, `cargo-deny` lisans denetimini ekle — S, P0
- **ED-S4-02** `kod_rope`: parçalı rope, `TextSummary`, bayt/karakter/UTF-16/satır dönüşümleri — M, P0; bağlı: ED-S4-01
- **ED-S4-03** Rope'u dosyadan paralel kur; 1 MB / 100 MB açılış ve bellek ölçümü, parça boyu ayarı — S, P0; bağlı: ED-S4-02
- **ED-S4-04** `kod_text`: fragment ağacı, `Anchor`, yazar etiketli işlemler, Lamport saati — L, P0; bağlı: ED-S4-02
- **ED-S4-07** Çoklu imleç: 10 ve 100 imleçte tek işlemle yazma, ölçüm — S, P0; bağlı: ED-S4-04

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

## Atama

- Model: Fable 5.2 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — S4 zinciri: **bu iş** → Deneme S4-b → Deneme S4-c
- Bunu bekleyenler: Deneme S4-c: tree-sitter, 1 GB görüntüleyici (… (8s4v35); Deneme S4-b: seçmeli geri alma, apply_at, deft… (mnn733); Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 1 (P0)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Sayılar 09 bütçeleriyle karşılaştırıldı
- [ ] gpui_sum_tree mi Ropey mi kararı yazıldı
- [ ] T-0.3: proptest model testi ve bir fuzz hedefi denemeyle birlikte var
- [ ] ED-S4-01: `cargo build` passes on macOS, Windows and Linux. `cargo deny check licenses` is green with the §1 allow-list. A NOTICE file exists for the vendored crate. `cargo tree -i gpui` is empty for every core crate
- [ ] ED-S4-02: proptest against a `String` model (10,000 cases) is green for every conversion in §2.1. A bench shows conversions grow O(log n) between 1 MB and 100 MB
- [ ] ED-S4-03: Report: open time and memory at CHUNK_MAX 64/128/256/512. 100 MB opens in ≤ 1 s on R-mac. Rope memory is ≤ 1.5× the file at the chosen size
- [ ] ED-S4-04: proptest: after 1,000 random edits, each anchor stays next to the same character (the model tracks it). Resolving 10,000 anchors takes ≤ 2 ms on R-mac
- [ ] ED-S4-07: A 100-cursor keystroke is one op and one undo step. An instruction-count bench is recorded, with a target ≤ 3 ms on R-mac
