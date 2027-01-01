---
id: r4qmvk
parent: hexhor
order: "dt"
title: "Windows: WinGet ile kurulan node ve claude bulunuyor"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-30T11:29:19Z
updated: 2026-12-30T11:29:19Z
rev: 1
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1244
---
go33ir (#1244): Windows'ta hub programları v2 gibi buluyor. WinGet ile kurulan ve yalnız `%LOCALAPPDATA%\Microsoft\WinGet\Links`'te duran node ya da claude, PATH'te olmasa da bulunuyor; bulunamayınca "baktığım yerler" listesinde bu klasör de geçiyor. PATHEXT'teki uzantılar sırasıyla deneniyor.

- [x] WinGet Links'teki sahte program PATH'te değilken bulunuyor (Windows CI, run 52737073568)
