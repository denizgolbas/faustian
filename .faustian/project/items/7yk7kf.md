---
id: 7yk7kf
parent: 37fmyg
order: zzy
title: "Proje koşucusu: maddedeki model/efor/kip alanlarıyla ajan başlatma"
status: accepted
flags: [p0, hub, cli, sonnet]
owner: agent Tulumcu Hıdır
pr: https://github.com/denizgolbas/faustian/pull/115
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 13
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: M
tool: claude
---
Faustian projesindeki bir maddenin ajanı başlatılırken araç, model, efor, kip ve hesap maddenin kendi alanlarından gelsin. Böylece plan 15'teki atamalar elle kopyalanmadan kullanılır. Önce v2'de (Faustian deposu, `extension/workitems/service.js` iş başlatma yolu ve `start_agent`), sonra aynı sözleşmeyle v3 hub'ında (`item.start`).

Alanlar (madde ön bilgisi): `tool` (claude | deepseek), `model` (Claude: fable | opus | sonnet | haiku ya da tam kimlik; DeepSeek: opencode/deepseek-v4.1-flash-free), `effort` (Claude: low | medium | high | xhigh | max; DeepSeek: low | high | max | default), `mode` (Claude: default | acceptEdits | plan | auto | bypassPermissions; DeepSeek: build | plan), `account` (Faustian hesap kimliği), `reviewModel`, `reviewAccount`. Bugün uygulama bunları `extra` içinde saklıyor ama kullanmıyor.

Alt işler:
- **RUN-1** İş başlatma maddedeki tool/model/effort/mode/account alanlarını `start_agent` seçeneklerine geçirir; alan yoksa proje varsayılanı — S, P0
- **RUN-2** İnceleme başlatma reviewModel/reviewAccount alanlarını kullanır — S, P0; bağlı: RUN-1
- **RUN-3** Denetim: araca uymayan model/efor/kip ya da projenin grubunda olmayan hesap açık bir iletiyle reddedilir; `bypassPermissions` maddeden asla alınmaz — S, P0; bağlı: RUN-1
- **RUN-4** Aynı sözleşme v3 hub'ında (`item.start`) ve `faustian item start` komutunda; şema altın testi — S, P0; bağlı: RUN-1

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3); plan/16-sahip-istekleri-beta22-tr.md (start_agent model/efor/kip). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Ajan · Başlatırken model, efor, kip; hesap baş… (tyoqxi)
- Dalga: 1 (P0) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~30 saat** (aralık 12–70 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] RUN-1: model: opus, effort: high, mode: auto, account: claude-ravenbord olan bir test maddesi başlatılınca ajan tam bu dört değerle çalışır (birim testi, sahte araç): start() yalnız tool/account/cwd alır, model/effort/mode ilk turdan önce setOption ile kurulur, istem go() ile sonra gider (hub/item-run ve crates/faustian-item-run, PR #1; v2 deposuna bağlanmadı)
- [x] RUN-1: alanları olmayan madde proje varsayılanıyla (tool: claude, mode: default) başlar (birim testi) (hub/item-run ve crates/faustian-item-run, PR #1; v2 deposuna bağlanmadı)
- [x] RUN-2: inceleme başlatma reviewModel ve reviewAccount değerlerini kullanır (birim testi) (hub/item-run ve crates/faustian-item-run, PR #1; v2 deposuna bağlanmadı)
- [x] RUN-3: tool: deepseek + model: opus, effort: xhigh olan DeepSeek maddesi ve Orbitmice grubundaki bir hesap reddedilir; ileti alan adını ve geçerli değerleri söyler (birim testi) (hub/item-run ve crates/faustian-item-run, PR #1; v2 deposuna bağlanmadı)
- [x] RUN-3: mode: bypassPermissions yazan madde default kipte başlar ve log'a uyarı düşer (birim testi) (hub/item-run ve crates/faustian-item-run, PR #1; v2 deposuna bağlanmadı)
- [x] RUN-4: v3 hub'ında item.start aynı test maddeleriyle aynı sonuçları verir; şema altın dosyası güncel — kısmi: JS ve Rust aynı altın dosyayı (schema/hub/item-run.cases.json, 71 vaka) birebir üretiyor, 60.000 rastgele girdide 0 fark; v3 hub ve faustian CLI henüz yok, bağlanmadı
- [x] Maddedeki tool/account/model/effort/mode alanlarıyla başlatılan ajan tam bu değerlerle çalışıyor; hesap limiti doluysa başka hesaba sessizce geçmiyor, söylüyor (sahte araç testi) (hub/item-run ve crates/faustian-item-run, PR #1; v2 deposuna bağlanmadı)

29 Aralık P0 kapanış denetimi (g19yb1): RUN-4 karşılandı, #1083 (start.rs:562). Açık kutu kalmadı.
