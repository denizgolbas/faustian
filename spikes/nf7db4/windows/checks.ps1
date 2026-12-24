# CLI-0.1 / 0.3 / 0.4 / 0.5 on Windows: the Rust client against the real v2 hub over a named pipe, the corpus
# replay, the cookie challenge, Ctrl+C (exit 130) and Turkish text under a real console (ConPTY).
#   checks.ps1 -Exe <faustian.exe> -Repo <repo root> -V2 <v2 extension dir> -Out <dir>
param(
  [Parameter(Mandatory)] [string] $Exe,
  [Parameter(Mandatory)] [string] $Repo,
  [Parameter(Mandatory)] [string] $V2,
  [Parameter(Mandatory)] [string] $Out,
  [string] $ReleaseExe = '',     # the plain release build; -Exe is the build with --features test-hooks
  [ValidateSet('parity', 'corpus', 'auth', 'console')] [string] $Part = 'parity'
)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Exe = (Resolve-Path $Exe).Path
$results = New-Object System.Collections.ArrayList
function Record([string] $name, [bool] $ok, [string] $detail) {
  [void]$results.Add([pscustomobject]@{ check = $name; ok = $ok; detail = $detail })
  Write-Host ("{0,-5} {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
$node = (Get-Command node).Source
$h = "C:\nf7h"                       # short scratch HOME: pipe name and paths stay small
Remove-Item -Recurse -Force $h -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$h\a", "$h\down" | Out-Null
$harness = Join-Path $Repo 'spikes\nf7db4\harness'

if ($Part -in 'parity', 'corpus') {
# ------------------------------------------------------------------ CLI-0.1: the real v2 hub, over the pipe
$hubLog = Join-Path $Out 'hub.out.txt'
$hubProc = Start-Process -FilePath $node -ArgumentList @("$harness\serve.js", '--home', "$h\a", '--hub', 'node', '--v2', $V2) -RedirectStandardOutput $hubLog -RedirectStandardError (Join-Path $Out 'hub.err.txt') -PassThru -WindowStyle Hidden
for ($i = 0; $i -lt 100; $i++) { if ((Test-Path $hubLog) -and ((Get-Content $hubLog -Raw) -match 'READY')) { break }; Start-Sleep -Milliseconds 200 }
Record 'hub up (v2 remote/hub.js, named pipe)' ((Get-Content $hubLog -Raw) -match 'READY') ((Get-Content $hubLog -Raw).Trim())

$parity = & $node "$harness\parity.js" --rust $Exe --v2 $V2 --home "$h\a" --down-home "$h\down" 2>&1
$parity | Out-File -Encoding utf8 (Join-Path $Out 'parity.txt')
$summary = ($parity | Select-Object -Last 1)
Record 'CLI-0.1 parity with v2 cli/faustian.js (status, chats, --json against schema.json) over the pipe' ($LASTEXITCODE -eq 0) $summary
$parity | Where-Object { $_ -match '^FAIL' } | ForEach-Object { Write-Host "  $_" }

if ($Part -eq 'parity') {
# --version and chats --json timing on this runner (a hosted VM: informational)
& $node "$harness\bench.js" --rust $Exe --home "$h\a" --runs 50 --out (Join-Path $Out 'bench.json') | Out-File -Encoding utf8 (Join-Path $Out 'bench.txt')
Get-Content (Join-Path $Out 'bench.txt') | Write-Host

}
if ($Part -eq 'corpus') {
# ------------------------------------------------------------------ CLI-0.3: the corpus, Rust subset
Remove-Item Env:\CORPUS_TMP -ErrorAction SilentlyContinue   # run-case.js makes its own mkdtemp directory
Push-Location "$Repo\spikes\nf7db4\corpus"
npm ci --silent 2>&1 | Out-Null
$replay = & $node verify.js --v2 $V2 --cli $Exe --groups status,chats,chats-empty,version 2>&1
Pop-Location
$replay | Out-File -Encoding utf8 (Join-Path $Out 'corpus-rust.txt')
Record 'CLI-0.3 the Rust client replays its subset of the v2 corpus (fake hub on a named pipe)' ($LASTEXITCODE -eq 0) ($replay | Select-Object -Last 1)

}
Stop-Process -Id $hubProc.Id -Force -ErrorAction SilentlyContinue
Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'remote\\hub.js' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

}
if ($Part -eq 'auth') {
# ------------------------------------------------------------------ CLI-0.5: the cookie challenge
$authHome = Join-Path ([IO.Path]::GetTempPath()) 'nf7h-auth'   # the test refuses a HOME outside the temp dir
New-Item -ItemType Directory -Force $authHome | Out-Null
$auth = & $node "$Repo\spikes\nf7db4\auth\test.js" --rust $Exe --release-exe $ReleaseExe --v2 $V2 --home $authHome 2>&1
$auth | Out-File -Encoding utf8 (Join-Path $Out 'auth.txt')
Record 'CLI-0.5 cookie challenge (file ACL, right/wrong MAC, replay, rotation, audit log)' ($LASTEXITCODE -eq 0) ($auth | Select-Object -Last 1)
$auth | Where-Object { $_ -match '^FAIL|icacls' } | ForEach-Object { Write-Host "  $_" }

}
if ($Part -eq 'console') {
# ------------------------------------------------------------------ CLI-0.4: a console, as a person has one (ConPTY)
function Pty([string] $name, [string] $cmdline, [int] $ctrlcAfter = 0) {
  $bin = Join-Path $Out "$name.pty.bin"
  $a = @('__conpty', '--out', $bin, '--timeout', '60')
  if ($ctrlcAfter -gt 0) { $a += @('--ctrlc-after', "$ctrlcAfter") }
  $a += @('--', $cmdline)
  $line = & $Exe @a
  $text = if (Test-Path $bin) { [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($bin)) } else { '' }
  $plain = [regex]::Replace($text, '\x1b\[[0-9;?]*[A-Za-z]|\x1b\][^\a]*\a|\x1b[=>]', '')
  [pscustomobject]@{ line = "$line"; text = $plain; code = $(if ("$line" -match 'exit=(\d+)') { [int]$Matches[1] } else { -1 }) }
}
$tr = "$([char]0x00C7)al$([char]0x0131)$([char]0x015F)$([char]0x0131)yor: $([char]0x015F)$([char]0x011F)$([char]0x00FC)$([char]0x00F6)$([char]0x0131)$([char]0x0130) $([char]0x2014) T$([char]0x00FC)rk$([char]0x00E7)e sohbet, $([char]0x00F6)$([char]0x011F)leden sonra"

# Ctrl+C: the byte 0x03 typed into the console after the program is waiting
$mark = Join-Path $Out 'exitfile-direct.txt'; Remove-Item $mark -ErrorAction SilentlyContinue; $env:FAUSTIAN_TEST_EXITFILE = $mark
$r = Pty 'ctrlc-direct' "`"$Exe`" __wait 60" 1500
Record 'CLI-0.4 Ctrl+C in a console: the exe itself exits 130' ($r.code -eq 130 -and $r.text -match 'waiting') "$($r.line); output: $($r.text.Trim())"
$mark = Join-Path $Out 'exitfile-cmd.txt'; Remove-Item $mark -ErrorAction SilentlyContinue; $env:FAUSTIAN_TEST_EXITFILE = $mark
$r = Pty 'ctrlc-cmd' "cmd.exe /d /c `"`"$Exe`" __wait 60`"" 1500
Record 'CLI-0.4 Ctrl+C under cmd.exe: the exe exits 130 (cmd /c reports the code below)' ((Test-Path $mark) -and ((Get-Content $mark -Raw).Trim() -eq '130')) "$($r.line); exit note: $(if (Test-Path $mark) { Get-Content $mark -Raw } else { 'none' })"
$mark = Join-Path $Out 'exitfile-ps.txt'; Remove-Item $mark -ErrorAction SilentlyContinue; $env:FAUSTIAN_TEST_EXITFILE = $mark
$r = Pty 'ctrlc-ps5' "powershell.exe -NoProfile -Command `"& '$Exe' __wait 60`"" 2500
Record 'CLI-0.4 Ctrl+C under Windows PowerShell 5.1: the exe exits 130' ((Test-Path $mark) -and ((Get-Content $mark -Raw).Trim() -eq '130')) "$($r.line); exit note: $(if (Test-Path $mark) { Get-Content $mark -Raw } else { 'none' })"
$pwsh = Get-Command pwsh -ErrorAction SilentlyContinue
if ($pwsh) {
  $mark = Join-Path $Out 'exitfile-pwsh.txt'; Remove-Item $mark -ErrorAction SilentlyContinue; $env:FAUSTIAN_TEST_EXITFILE = $mark
  $r = Pty 'ctrlc-pwsh' "`"$($pwsh.Source)`" -NoProfile -Command `"& '$Exe' __wait 60`"" 2500
  Record 'CLI-0.4 Ctrl+C under PowerShell 7: the exe exits 130' ((Test-Path $mark) -and ((Get-Content $mark -Raw).Trim() -eq '130')) "$($r.line); exit note: $(if (Test-Path $mark) { Get-Content $mark -Raw } else { 'none' })"
}
Remove-Item Env:\FAUSTIAN_TEST_EXITFILE -ErrorAction SilentlyContinue

# Turkish text on the screen of cmd.exe and PowerShell
$r = Pty 'utf8-cmd' "cmd.exe /d /c `"`"$Exe`" __tr`""
Record 'CLI-0.4 Turkish text on a cmd.exe console' ($r.text.Contains($tr)) "chcp-independent (the exe writes through the console API); screen: $($r.text.Trim())"
$r = Pty 'utf8-ps5' "powershell.exe -NoProfile -Command `"& '$Exe' __tr`""
Record 'CLI-0.4 Turkish text on a Windows PowerShell 5.1 console' ($r.text.Contains($tr)) "screen: $($r.text.Trim())"
if ($pwsh) {
  $r = Pty 'utf8-pwsh' "`"$($pwsh.Source)`" -NoProfile -Command `"& '$Exe' __tr`""
  Record 'CLI-0.4 Turkish text on a PowerShell 7 console' ($r.text.Contains($tr)) "screen: $($r.text.Trim())"
}
# Redirected: the bytes on the pipe are UTF-8 (what v2's Node CLI writes)
$f = Join-Path $Out 'tr-redirect.bin'
cmd.exe /d /c "`"$Exe`" __tr > `"$f`""
$bytes = [IO.File]::ReadAllBytes($f)
$want = [Text.Encoding]::UTF8.GetBytes("$tr`n")
Record 'CLI-0.4 stdout redirected to a file holds UTF-8 bytes (no BOM, LF)' (([BitConverter]::ToString($bytes)) -eq ([BitConverter]::ToString($want))) "$($bytes.Length) bytes vs $($want.Length)"
# What a script sees when it captures the output: Windows PowerShell 5.1 decodes with the console's output code page
$cap = Pty 'utf8-ps5-capture' "powershell.exe -NoProfile -Command `"`$s = & '$Exe' __tr; [Console]::Out.WriteLine('CP=' + [Console]::OutputEncoding.CodePage); [Console]::Out.WriteLine('CAPTURED=' + (`$s -join ''))`""
Record 'INFO Windows PowerShell 5.1 capturing the output into a variable (code page decides)' $true ($cap.text.Trim() -replace '\s+', ' ')
$cap2 = Pty 'utf8-ps5-capture-cp' "powershell.exe -NoProfile -Command `"`$s = & '$Exe' __tr-utf8cp; [Console]::Out.WriteLine('CP=' + [Console]::OutputEncoding.CodePage); [Console]::Out.WriteLine('CAPTURED=' + (`$s -join ''))`""
Record 'INFO the same with the exe setting the console to UTF-8 (65001) while it prints' $true ($cap2.text.Trim() -replace '\s+', ' ')

}
$results | ConvertTo-Json -Depth 4 | Out-File -Encoding utf8 (Join-Path $Out "results-$Part.json")
$md = "| check | result | detail |`n|---|---|---|`n" + (($results | ForEach-Object { "| $($_.check) | $(if ($_.ok) { 'PASS' } else { 'FAIL' }) | $(($_.detail -replace '\|', '/' -replace "`r?`n", ' ').Substring(0, [Math]::Min(300, $_.detail.Length))) |" }) -join "`n")
$md | Out-File -Encoding utf8 (Join-Path $Out "summary-$Part.md")
if ($env:GITHUB_STEP_SUMMARY) { $md | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
$failed = @($results | Where-Object { -not $_.ok }).Count
Write-Host "checks: $($results.Count - $failed) passed, $failed failed"
exit $(if ($failed) { 1 } else { 0 })
