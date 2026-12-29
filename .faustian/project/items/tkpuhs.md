---
id: tkpuhs
parent: hexhor
order: "d5"
title: "Sohbetin ayarları kapat-aç ve hub yeniden başlayınca kalıyor"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/944
created: 2026-12-27T23:56:44Z
updated: 2026-12-28T00:06:41Z
rev: 2
account: claude-retrocket
---
v3'te birleşti (#944). Sohbet kapatılıp yeniden açılınca ya da hub yeniden başlayınca ayar çipleri (mod, model, düşünme) kullanıcının seçtiği gibi geri geliyor. Onaysız çalışan mod (bypassPermissions) yalnız aynı hub'da geri geliyor (#953). Otomatik onay hub yeniden başlayınca kapalı.

#953 ile: kullanıcının onaylayarak seçtiği onaysız mod (bypassPermissions) aynı hub'da uykudan ve kapat-aç'tan sonra geri geliyor; hub yeniden başlayınca geri gelmiyor, çip ajanın kendi modunu gösteriyor. Bu mod diske yazılmıyor.
