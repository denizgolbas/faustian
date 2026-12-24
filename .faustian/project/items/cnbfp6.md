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
updated: 2026-12-24T10:00:56Z
rev: 3
account: deepseek-retrocket
effort: low
mode: build
model: opencode/deepseek-v4.1-flash-free
reviewAccount: claude-retrocket
reviewModel: sonnet
size: S
tool: deepseek
---
Her dalganın sonunda yapılan ufak bakım işleri. Mimari, güvenlik ya da editör çekirdeği kararı içermez.

- Birleşmiş dalları ve artık çalışma ağaçlarını temizlemek (`git worktree prune`, birleşmiş dalları silmek; sahibin dallarına dokunmadan).
- Rebase ve merge düzeni: dalga dallarını `main` ile güncel tutmak, çakışma çıkarsa durup bildirmek.
- CHANGELOG ve sürüm notlarını dalgada biten işlerden yazmak; sürüm numarasını artırmak (Preview etiketi yalnız sahibin imzasıyla, 13 §44).
- `cargo fmt`, `clippy --fix`, eslint ve prettier düzeltmeleri; basit belge güncellemeleri.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (ucuz model kuralı). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: deepseek` · `model: opencode/deepseek-v4.1-flash-free` (DeepSeek V4.1 Flash Free) · `effort: low` · `mode: build`
- Hesap: `deepseek-retrocket` (DeepSeek retrocket). Model sorun çıkarırsa yedek: Haiku 5.5, `claude-ravenboard`.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-retrocket` (retrocket); yazandan farklı model ve hesap.
- Kip notu: build: DeepSeek'in yazma kipi.
- İş türü: bağımsız
- Dalga: her dalganın sonunda (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] `git branch --merged main` çıktısında sahibin dalları dışında dal yok; `git worktree list` yalnız etkin işlerin ağaçlarını gösteriyor
- [ ] CHANGELOG'da dalgada kabul edilen her madde kimliğiyle bir satır var
- [ ] `cargo fmt --check`, `cargo clippy -D warnings` ve `npm run lint` sıfır hatayla geçiyor; Sonnet 5.5 incelemesi maddenin log'unda
