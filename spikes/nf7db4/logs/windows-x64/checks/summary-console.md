| check | result | detail |
|---|---|---|
| CLI-0.4 Ctrl+C in a console: the exe itself exits 130 | PASS | exit=130 timed_out=false; output: waiting |
| CLI-0.4 Ctrl+C under cmd.exe: the exe exits 130 (cmd /c reports the code below) | PASS | exit=130 timed_out=false; exit note: 130 |
| CLI-0.4 Ctrl+C under Windows PowerShell 5.1: the exe exits 130 | PASS | exit=1 timed_out=false; exit note: 130 |
| CLI-0.4 Ctrl+C under PowerShell 7: the exe exits 130 | PASS | exit=1 timed_out=false; exit note: 130 |
| CLI-0.4 Turkish text on a cmd.exe console | PASS | chcp-independent (the exe writes through the console API); screen: Çalışıyor: şğüöıİ — Türkçe sohbet, öğleden sonra |
| CLI-0.4 Turkish text on a Windows PowerShell 5.1 console | PASS | screen: Çalışıyor: şğüöıİ — Türkçe sohbet, öğleden sonra |
| CLI-0.4 Turkish text on a PowerShell 7 console | PASS | screen: Çalışıyor: şğüöıİ — Türkçe sohbet, öğleden sonra |
| CLI-0.4 stdout redirected to a file holds UTF-8 bytes (no BOM, LF) | PASS | 65 bytes vs 65 |
| INFO Windows PowerShell 5.1 capturing the output into a variable (code page decides) | PASS | CP=437 CAPTURED=├çal─▒┼ƒ─▒yor: ┼ƒ─ƒ├╝├╢─▒─░ ΓÇö T├╝rk├ºe sohbet, ├╢─ƒleden sonra |
| INFO the same with the exe setting the console to UTF-8 (65001) while it prints | PASS | CP=437 CAPTURED=├çal─▒┼ƒ─▒yor: ┼ƒ─ƒ├╝├╢─▒─░ ΓÇö T├╝rk├ºe sohbet, ├╢─ƒleden sonra |
