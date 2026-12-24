# CLI-0.5: pipe squatting. A second Windows user creates the hub's pipe name first; the Rust client must
# refuse to talk to it (owner check) and must send nothing. The control run, with the check switched off,
# shows the same client sending its `hello` to the squatter.
#   squat-check.ps1 -Exe <faustian.exe> -Repo <repo root> -V2 <v2 extension dir> -Out <dir>   (needs administrator)
param(
  [Parameter(Mandatory)] [string] $Exe,            # a build with --features test-hooks (for the control run)
  [Parameter(Mandatory)] [string] $ReleaseExe,     # the plain release build: this one must refuse the squatted pipe
  [Parameter(Mandatory)] [string] $Repo,
  [Parameter(Mandatory)] [string] $V2,
  [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$Exe = (Resolve-Path $Exe).Path
$ReleaseExe = (Resolve-Path $ReleaseExe).Path
$results = New-Object System.Collections.ArrayList
function Record([string] $name, [bool] $ok, [string] $detail) {
  [void]$results.Add([pscustomobject]@{ check = $name; ok = $ok; detail = $detail })
  Write-Host ("{0,-5} {1}  {2}" -f $(if ($ok) { 'PASS' } else { 'FAIL' }), $name, $detail)
}
$node = (Get-Command node).Source
$h = 'C:\nf7h\sq'
New-Item -ItemType Directory -Force $h | Out-Null
$pipe = & $node -e "console.log(require(process.argv[1] + '/platform').hubSocket(process.argv[2]))" $V2 $h
Write-Host "pipe name: $pipe"

# A second, standard user
$u = 'sqt'
$pw = 'Sq!' + [guid]::NewGuid().ToString('N').Substring(0, 24)
New-LocalUser -Name $u -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires | Out-Null
$inf = Join-Path $env:RUNNER_TEMP 'sq-rights.inf'
secedit /export /cfg $inf /areas USER_RIGHTS | Out-Null
$lines = @(Get-Content $inf)
if ($lines -match '^SeBatchLogonRight') { $lines = $lines -replace '^(SeBatchLogonRight\s*=.*)$', "`$1,$u" } else { $lines = $lines -replace '^\[Privilege Rights\]$', "[Privilege Rights]`r`nSeBatchLogonRight = $u" }
Set-Content -Path $inf -Value $lines -Encoding Unicode
secedit /configure /db (Join-Path $env:RUNNER_TEMP 'sq-rights.sdb') /cfg $inf /areas USER_RIGHTS | Out-Null
$dir = 'C:\sqt'
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item "$Repo\spikes\nf7db4\windows\squat.js" "$dir\squat.js"
icacls $dir /grant "${u}:(OI)(CI)F" | Out-Null
$log = "$dir\squat.log"
$action = New-ScheduledTaskAction -Execute $node -Argument "$dir\squat.js `"$pipe`" $log 150"
Register-ScheduledTask -TaskName 'NF7Squatter' -Action $action -User $u -Password $pw -RunLevel Limited | Out-Null
Start-ScheduledTask -TaskName 'NF7Squatter'
for ($i = 0; $i -lt 60; $i++) { if ((Test-Path $log) -and ((Get-Content $log -Raw) -match 'listening')) { break }; Start-Sleep -Milliseconds 500 }
$up = (Test-Path $log) -and ((Get-Content $log -Raw) -match 'listening')
Record 'the squatter (another user) holds the hub pipe name' $up ((Get-Content $log -Raw -ErrorAction SilentlyContinue) -replace '\r?\n', ' ')

$env:USERPROFILE = $h
$null = & $ReleaseExe status --json 2>&1 | Tee-Object -Variable refused
$code = $LASTEXITCODE
$squatLog = Get-Content $log -Raw
Record 'CLI-0.5 the client refuses the squatted pipe: exit 5, wrong-owner' ($code -eq 5 -and "$refused" -match 'wrong-owner') "exit $code; $("$refused")"
Record 'CLI-0.5 and sent nothing: the squatter saw no bytes' ($squatLog -notmatch 'received') ($squatLog -replace '\r?\n', ' ')
$ctl = & $Exe status --json 2>&1 | Out-String
$env:FAUSTIAN_TEST_SKIP_OWNER_CHECK = '1'
$null = & $Exe status --json 2>&1
Start-Sleep -Milliseconds 800
Remove-Item Env:\FAUSTIAN_TEST_SKIP_OWNER_CHECK
$squatLog2 = Get-Content $log -Raw
Record 'control: with the owner check off, the same client hands its hello to the squatter' ($squatLog2 -match 'received') ($squatLog2 -replace '\r?\n', ' ')
Remove-Item Env:\USERPROFILE

Unregister-ScheduledTask -TaskName 'NF7Squatter' -Confirm:$false -ErrorAction SilentlyContinue
Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -match 'squat\.js' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Copy-Item $log (Join-Path $Out 'squat.log') -ErrorAction SilentlyContinue
$results | ConvertTo-Json -Depth 4 | Out-File -Encoding utf8 (Join-Path $Out 'squat-results.json')
$md = "| check | result | detail |`n|---|---|---|`n" + (($results | ForEach-Object { "| $($_.check) | $(if ($_.ok) { 'PASS' } else { 'FAIL' }) | $(($_.detail -replace '\|', '/' -replace "`r?`n", ' ')) |" }) -join "`n")
$md | Out-File -Encoding utf8 (Join-Path $Out 'squat-summary.md')
if ($env:GITHUB_STEP_SUMMARY) { $md | Out-File -Append -Encoding utf8 $env:GITHUB_STEP_SUMMARY }
$failed = @($results | Where-Object { -not $_.ok }).Count
Write-Host "squat checks: $($results.Count - $failed) passed, $failed failed"
exit $(if ($failed) { 1 } else { 0 })
