---
id: took1v
parent: hexhor
order: "d9"
title: "Çalışan tura mesajla araya girmek"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/973
created: 2026-12-28T00:44:23Z
updated: 2026-12-28T06:54:59Z
rev: 2
account: claude-retrocket
---
v3'te birleşti (#973). Ajan çalışırken yazılan mesaj kuyrukta beklemeden çalışan tura katılıyor, v2'deki gibi. Ajan mesajı alamıyorsa ya da tur o arada bittiyse mesaj eskisi gibi sırasını bekliyor.

#1082: ajan çalışırken yazılan mesaj sohbette ajanın ona verdiği cevaptan önce görünüyor; yük altında cevabın mesajın üstüne düşmesi düzeldi.
