---
id: cnbfp6
parent: sks0er
order: zzzzzn
title: "Bakım (P1): dalga sonu dal ve çalışma ağacı temizliği, CHANGELOG, sürüm notları, biçim/lint düzeltmeleri"
status: todo
flags: [bakim, deepseek]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:54:00Z
updated: 2026-12-24T07:54:00Z
rev: 1
size: S
---
Her dalganın sonunda yapılan ufak bakım işleri. Mimari, güvenlik ya da editör çekirdeği kararı içermez.

- Birleşmiş dalları ve artık çalışma ağaçlarını temizlemek (`git worktree prune`, birleşmiş dalları silmek; sahibin dallarına dokunmadan).
- Rebase ve merge düzeni: dalga dallarını `main` ile güncel tutmak, çakışma çıkarsa durup bildirmek.
- CHANGELOG ve sürüm notlarını dalgada biten işlerden yazmak; sürüm numarasını artırmak (Preview etiketi yalnız sahibin imzasıyla, 13 §44).
- `cargo fmt`, `clippy --fix`, eslint ve prettier düzeltmeleri; basit belge güncellemeleri.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (ucuz model kuralı). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: DeepSeek V4.1 Flash Free (OpenCode) · efor: low
- Hesap: yeni DeepSeek hesabı (Retrocket WORK grubu, ücretsiz model). Hesap eklenene kadar yedek: Haiku 5.5, Altay Gmail.
- Gözden geçiren: Sonnet 5.5 (efor: low), retrocket. Çıktısı her zaman bir Claude modeline okutulur.
- İş türü: bağımsız
- Dalga: her dalganın sonunda (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Birleşmiş dallar ve artık çalışma ağaçları temizlendi; sahibin dalları yerinde
- [ ] CHANGELOG ve sürüm notları dalgada biten işleri listeliyor
- [ ] fmt/lint temiz; bir Claude modeli (Sonnet 5.5) çıktıyı gözden geçirdi
