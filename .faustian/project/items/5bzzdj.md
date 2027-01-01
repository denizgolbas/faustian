---
id: 5bzzdj
parent: sks0er
order: "zzzzzzzzzzq"
title: "Hub SIGTERM'i (Windows'ta Ctrl+C'yi) yutabiliyor: sinyal dinleyicisi her turda yeniden kuruluyor"
status: accepted
flags: [p1, hub, opus]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T15:09:16Z
updated: 2026-12-30T16:43:22Z
rev: 2
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1264
---
dvvkc0 yazarı (30 Ara) koddan buldu: daemon.rs:414 `terminated()` wait_for_stop döngüsünün her turunda `signal(SignalKind::terminate())` ile yeni dinleyici kuruyor. tokio'nun dinleyicisi yalnız kurulduktan sonra gelen sinyali görür; döngü başka kolu işlerken gelen SIGTERM kayboluyor, tokio işleyiciyi kurduğu için varsayılan "öl" de çalışmıyor. Ajanı çalışan sohbet varken döngü 150 ms'de bir uyandığı için olasılık yüksek. Gözlem: 8 test hub'ından biri iki TERM'i yuttu, KILL gerekti. Windows'ta `ctrl_c()` da her turda kuruluyor. Etki: Mac kapanırken / oturum kapanırken / güncellemede hub açık kalabilir. Beklenen kapanış ~2 sn (stop_agents 1 sn paralel, close_terminals 1 sn, rt.shutdown_timeout 500 ms).

- [x] Sinyal dinleyicileri döngüden önce bir kez kuruluyor, döngü yalnız recv() bekliyor (Unix SIGTERM ve SIGINT, Windows ctrl_c/ctrl_close)
- [x] Ajanı çalışan bir hub'a tek SIGTERM gönderilince birkaç saniyede kapanıyor; döngünün meşgul olduğu anda gönderilen sinyal de (test, eski hâlde kırmızı; Unix ve Windows)
